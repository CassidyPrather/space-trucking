//! **Stairs, found by arithmetic.** A stair is two things drawn in one
//! place: a ramp in the net (a [`Walk`] with a `rise`), which is where
//! the body's feet go, and a flight among the look's props, which is what
//! the eye sees them go up. Nothing ties the two together but the numbers
//! each was written with, so they drift: a flight scaled to fit a run
//! sinks its foot through the deck it stands on, a flight cut for a
//! deeper pit buries its first tread under the pit's floor, a flight
//! turned the wrong way climbs where the ramp falls, and the body walks
//! up air beside treads that run into the floor.
//!
//! So every ramp in every net (the ship's and each host's) is checked
//! against the flights drawn over it, by their measured bounds
//! (`art/bounds.toml`), in the space's own frame:
//!
//! - **It is drawn**: some flight, or a run of treads, stands over it.
//! - **The flight climbs the way the ramp does**, and spans it: its foot
//!   at the ramp's low edge, its head at the high one.
//! - **Its foot rests on the floor below** and **its head meets the
//!   landing above**: the heights the ramp runs between, to a few
//!   centimetres.
//! - **A deck is drawn under it**: every flight in the game is open
//!   (stringers and treads, or a folded plate), and no chart runs under a
//!   ramp, so a look that tiles its decks off the charts leaves a hole
//!   there the stair's foot runs down into.
//! - **The ramp leads somewhere**: ground at its low height off its foot,
//!   and at its high height off its head — straight on, or beside its
//!   end, for a stair come at from the side.
//! - **Nothing runs through it**: no floor chart inside its footprint at
//!   a height it passes (a body stands on whichever ground is nearest its
//!   feet, so a deck left under a ramp is walked along instead of up),
//!   and no floor or deckhead over it lower than a head.
//! - **It is climbed**: a body walked up it from the foot stands on the
//!   landing, and walked back down stands on the floor.
//!
//! And every flight drawn upright stands over some ramp: a stair nobody
//! can climb is a stair the body walks straight through.

use bevy::prelude::*;
use space_trucking::sim::hosts::{self, HOSTS};
use space_trucking::sim::room::{Net, Plane, SHIP, Walk};

use crate::look::Look;
use crate::prop::{Prop, bounds};
use crate::rig::{EYE_HEIGHT, RUN_SPEED, WALK_SPEED, stride};
use crate::room::{Envelope, HEAD, Placed, axis, chart_frame, world};

/// **A flight of stairs, as its mesh is cut**: every one climbs along its
/// own −Z, from the foot at the high-Z end of its box to the head at the
/// low-Z end. Its foot's height is the bottom of its box, where the
/// first riser stands, unless the mesh runs below the floor it stands on
/// (`foot`); its head's is the top of its box, the landing its last tread
/// meets or its lip lies on.
struct Flight {
    asset: &'static str,
    /// The floor its first riser stands on, in the mesh's own units, where
    /// that is not the bottom of its box.
    foot: Option<f32>,
}

/// Every mesh drawn as a flight.
const FLIGHTS: &[Flight] = &[
    // The kit walkway's stair: stringers to the floor, a lip at the top
    // that lies on the walkway it hangs from.
    Flight {
        asset: "sm_bld_walkway_stairs_01",
        foot: None,
    },
    Flight {
        asset: "parlor_stair",
        foot: None,
    },
    // The casino's short flight: a wedge of soffit runs a third of a
    // metre under the floor its first riser stands on, at its own y = 0.
    Flight {
        asset: "parlor_steps",
        foot: Some(0.0),
    },
    Flight {
        asset: "uranus_plate_stairs",
        foot: None,
    },
    Flight {
        asset: "venus_stair_carpet",
        foot: None,
    },
    Flight {
        asset: "wanderer_stairs",
        foot: None,
    },
];

/// **Treads laid one by one** rather than cut as a flight: each one's top
/// is a step of the stair.
const TREADS: &[&str] = &["hermitage_path_step_01"];

/// How far a flight's heights may stand off the ramp's, in metres: a
/// carpet's pile, a lip's thickness — not a buried tread.
const HEIGHT: f32 = 0.06;
/// How far a flight's ends may stand off the ramp's in plan: the kit
/// stair's lip laps 0.31 m onto the walkway it hangs from.
const REACH: f32 = 0.35;
/// How far a ramp may stand off a floor chart it laps and still be one
/// ground with it: a sill the body steps over without noticing.
const SILL: f32 = 0.12;
/// How much of a ramp's width the flights over it must cover.
const COVER: f32 = 0.8;
/// How long the eye may trail the floor under a body walking a stair, in
/// seconds: what the highest step a body takes (`room::STEP`) eases over
/// at `rig::CLIMB_RATE`, and a frame. An eye that trails longer is not
/// easing onto a step, it is losing a flight — sunk into the treads, and
/// bobbing up at the landing.
const CLIMB_LAG: f32 = 0.17;

/// A ramp, in the space's own frame, in metres.
struct Ramp {
    /// Its footprint in plan.
    lo: Vec2,
    hi: Vec2,
    /// The plan direction it rises along.
    rise: Vec2,
    /// The heights it runs between, foot and head.
    low: f32,
    high: f32,
}

impl Ramp {
    fn of(walk: &Walk) -> Option<Self> {
        let frame = Transform::IDENTITY;
        let rise = axis(&frame, walk.rise?).xz();
        let a = world(&frame, walk.lo.map(i64::from));
        let b = world(&frame, walk.hi.map(i64::from));
        Some(Self {
            lo: a.xz().min(b.xz()),
            hi: a.xz().max(b.xz()),
            rise,
            low: a.y.min(b.y),
            high: a.y.max(b.y),
        })
    }

    /// The ramp's plan coordinate along its rise: `(foot, head)`.
    fn run(&self) -> (f32, f32) {
        let (lo, hi) = (self.lo.dot(self.rise), self.hi.dot(self.rise));
        (lo.min(hi), lo.max(hi))
    }

    /// Its plan extent across the rise: `(min, max)`.
    fn across(&self) -> (f32, f32) {
        let side = self.rise.perp();
        let (lo, hi) = (self.lo.dot(side), self.hi.dot(side));
        (lo.min(hi), lo.max(hi))
    }

    /// The ramp's height at plan coordinate `along` (on its rise axis).
    fn height(&self, along: f32) -> f32 {
        let (foot, head) = self.run();
        let t = ((along - foot) / (head - foot)).clamp(0.0, 1.0);
        (self.high - self.low).mul_add(t, self.low)
    }

    /// Whether plan box `(lo, hi)` overlaps the footprint by more than a
    /// hair either way.
    fn overlaps(&self, lo: Vec2, hi: Vec2) -> bool {
        let hair = 0.02;
        lo.x < self.hi.x - hair
            && hi.x > self.lo.x + hair
            && lo.y < self.hi.y - hair
            && hi.y > self.lo.y + hair
    }
}

/// **Where a drawn flight's foot and head are**, in the space's frame:
/// `(foot, head)`, each the middle of that end at the height it meets.
fn ends(prop: &Prop, flight: &Flight) -> Option<(Vec3, Vec3)> {
    let (mid, half) = bounds(prop.asset)?;
    let pose = prop.transform();
    let foot_y = flight.foot.unwrap_or(mid.y - half.y);
    let foot = pose.transform_point(Vec3::new(mid.x, foot_y, mid.z + half.z));
    let head = pose.transform_point(Vec3::new(mid.x, mid.y + half.y, mid.z - half.z));
    Some((foot, head))
}

/// Whether `prop` stands upright (only turned about +Y): a flight laid on
/// its side is wreckage, not a way up.
fn upright(prop: &Prop) -> bool {
    prop.tilt.angle_between(Quat::IDENTITY) < 1e-3
}

/// Every space the game walks, by name: its net and its look.
fn spaces() -> Vec<(String, &'static Net, &'static Look)> {
    std::iter::once(("ship".to_owned(), hosts::ship(), crate::ship::look()))
        .chain(
            HOSTS.iter().filter_map(|&host| {
                Some((format!("{host:?}"), host.net()?, crate::poi::look(host)))
            }),
        )
        .collect()
}

/// The envelope of `net` alone, in its own frame.
fn envelope(net: &'static Net) -> Envelope {
    Envelope::of(&[Placed {
        id: SHIP,
        host: None,
        net,
        frame: Transform::IDENTITY,
        charts: Vec::new(),
    }])
}

/// **Ramps whose drawing is not a flight**, by space, with why: each is
/// still walked, led to and kept clear like any other.
const NOT_FLIGHTS: &[(&str, &str)] = &[
    // A fallen deck plate and a ladder leant on a hatch's lip, drawn as
    // a plate and a ladder (`crate::poi::wreck`).
    ("Wreck", "a fallen plate and a leant ladder"),
];

/// A line per thing wrong with the stairs of space `name`.
#[allow(clippy::too_many_lines)] // one check after another, read in order
fn report(name: &str, net: &'static Net, look: &Look) -> Vec<String> {
    let mut out = Vec::new();
    let env = envelope(net);
    let drawn = !NOT_FLIGHTS.iter().any(|(space, _)| *space == name);
    let mut claimed = vec![false; look.props.len()];
    for (w, walk) in net.walks.iter().enumerate() {
        let Some(ramp) = Ramp::of(walk) else {
            continue;
        };
        let at = format!("{name}: ramp {w} ({:.2}..{:.2})", ramp.lo, ramp.hi);
        let (foot, head) = ramp.run();
        let (side0, side1) = ramp.across();
        let side = ramp.rise.perp();
        let centre = f32::midpoint(side0, side1);
        let plan = |along: f32, across: f32| ramp.rise * along + side * across;

        // ---- What is drawn over it ----
        let mut covered: Vec<(f32, f32)> = Vec::new();
        let mut treads = 0;
        for (i, prop) in look.props.iter().enumerate() {
            let Some((lo, hi)) = prop.extent() else {
                continue;
            };
            if !upright(prop) || !ramp.overlaps(lo.xz(), hi.xz()) {
                continue;
            }
            if let Some(flight) = FLIGHTS.iter().find(|f| f.asset == prop.asset) {
                claimed[i] = true;
                let Some((f, h)) = ends(prop, flight) else {
                    continue;
                };
                let way = (h - f).xz().normalize_or_zero();
                if way.dot(ramp.rise) < 0.99 {
                    out.push(format!(
                        "{at}: {} at {:.2} climbs {way:.2}, the ramp {:.2}",
                        prop.asset, prop.at, ramp.rise
                    ));
                    continue;
                }
                if (f.y - ramp.low).abs() > HEIGHT {
                    out.push(format!(
                        "{at}: {} at {:.2} stands its foot at {:.3} m, the floor is at {:.3}",
                        prop.asset, prop.at, f.y, ramp.low
                    ));
                }
                if (h.y - ramp.high).abs() > HEIGHT {
                    out.push(format!(
                        "{at}: {} at {:.2} meets {:.3} m at its head, the landing is at {:.3}",
                        prop.asset, prop.at, h.y, ramp.high
                    ));
                }
                let (fa, ha) = (f.xz().dot(ramp.rise), h.xz().dot(ramp.rise));
                if (fa - foot).abs() > REACH || (ha - head).abs() > REACH {
                    out.push(format!(
                        "{at}: {} at {:.2} runs {fa:.2}..{ha:.2} along its rise, the ramp {foot:.2}..{head:.2}",
                        prop.asset, prop.at
                    ));
                }
                let (a, b) = (lo.xz().dot(side), hi.xz().dot(side));
                covered.push((a.min(b).max(side0), a.max(b).min(side1)));
            } else if TREADS.contains(&prop.asset) {
                claimed[i] = true;
                treads += 1;
                let along = ((lo + hi) * 0.5).xz().dot(ramp.rise);
                let want = ramp.height(along);
                // A tread's top is a step of the stair; the ramp runs
                // through the steps' noses, so no top stands more than
                // half a riser (and a hair) off it.
                if (hi.y - want).abs() > 0.15 {
                    out.push(format!(
                        "{at}: tread {} at {:.2} tops out at {:.3} m where the ramp is at {want:.3}",
                        prop.asset, prop.at, hi.y
                    ));
                }
                let (a, b) = (lo.xz().dot(side), hi.xz().dot(side));
                covered.push((a.min(b).max(side0), a.max(b).min(side1)));
            }
        }
        if drawn {
            covered.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut width = 0.0;
            let mut reach = side0;
            for (a, b) in covered {
                let a = a.max(reach);
                if b > a {
                    width += b - a;
                    reach = b;
                }
            }
            if width < COVER * (side1 - side0) {
                out.push(format!(
                    "{at}: drawn over {width:.2} m of its {:.2} m width ({treads} treads)",
                    side1 - side0
                ));
            }
        }

        // ---- A deck is drawn under it ----
        // (Not under treads laid one by one: those are cut in the rock,
        // and the rock is heaped under them.)
        if drawn && treads == 0 {
            let (lo_a, hi_a) = (foot + 0.15, head - 0.15);
            let mut bare = 0;
            for i in 0..4 {
                for j in 0..4 {
                    let along = (hi_a - lo_a).mul_add((i as f32 + 0.5) / 4.0, lo_a);
                    let across = (side1 - side0).mul_add((j as f32 + 0.5) / 4.0, side0);
                    let p = plan(along, across);
                    // A deck: anything flat (no flight) whose top is
                    // the floor the ramp stands on, over that point.
                    let decked = look.props.iter().any(|prop| {
                        let Some((lo, hi)) = prop.extent() else {
                            return false;
                        };
                        !FLIGHTS.iter().any(|f| f.asset == prop.asset)
                            && p.cmpge(lo.xz()).all()
                            && p.cmple(hi.xz()).all()
                            && (hi.y - ramp.low).abs() < HEIGHT
                            && hi.y - lo.y < 0.6
                    });
                    if !decked {
                        bare += 1;
                    }
                }
            }
            if bare > 0 {
                out.push(format!(
                    "{at}: no deck drawn under {bare} of 16 points of it: the open flight stands over a hole"
                ));
            }
        }

        // ---- It leads somewhere ----
        // Ground at the ramp's own height off each end: straight on past
        // it, or beside its first (or last) stretch — a stair whose foot
        // stands against a bulkhead is come at from the side.
        let off = |out_along: f32, in_along: f32, height: f32| {
            [
                plan(out_along, centre),
                plan(in_along, side0 - 0.35),
                plan(in_along, side1 + 0.35),
            ]
            .into_iter()
            .find(|p| {
                env.ground_at(Vec3::new(p.x, height + EYE_HEIGHT, p.y), height)
                    .is_some_and(|(h, _)| (h - height).abs() < 0.02)
            })
        };
        let bottom = off(foot - 0.3, foot + 0.25, ramp.low);
        let top = off(head + 0.3, head - 0.25, ramp.high);
        if bottom.is_none() {
            out.push(format!("{at}: no ground at {:.2} m at its foot", ramp.low));
        }
        if top.is_none() {
            out.push(format!("{at}: no ground at {:.2} m at its head", ramp.high));
        }

        // ---- Nothing runs through it ----
        for chart in net.charts {
            if chart.plane == Plane::Wall {
                continue;
            }
            let (corner, across, down) = chart_frame(&Transform::IDENTITY, chart);
            let (near, far) = (corner.xz(), (corner + across + down).xz());
            let (lo, hi) = (near.min(far), near.max(far));
            if !ramp.overlaps(lo, hi) {
                continue;
            }
            // Over the overlap, the ramp's highest and lowest.
            let (olo, ohi) = (lo.max(ramp.lo), hi.min(ramp.hi));
            let (from, to) = (
                ramp.height(olo.dot(ramp.rise)),
                ramp.height(ohi.dot(ramp.rise)),
            );
            let (top, bottom) = (from.max(to), from.min(to));
            let y = corner.y;
            // A floor the ramp only grazes at its own height (its last
            // few centimetres of rise lapping a deck's edge) is a sill.
            let grazed = (top - y).abs().max((bottom - y).abs()) < SILL;
            if chart.plane == Plane::Floor && y > bottom - 0.01 && y < top + 0.01 && !grazed {
                out.push(format!(
                    "{at}: a floor at {y:.2} m runs under it ({lo:.2}..{hi:.2}): the body walks the floor, not the stair"
                ));
            } else if y > bottom && y - top < HEAD {
                out.push(format!(
                    "{at}: a {:?} at {y:.2} m over it ({lo:.2}..{hi:.2}) leaves {:.2} m of headroom",
                    chart.plane,
                    y - top
                ));
            }
        }

        // ---- It is climbed ----
        // From the ground at its foot onto it, up its middle, and off onto
        // the ground at its head; then back down the same way. Walked by
        // the body's own stride (`rig::stride`), at a walk and at a run,
        // at thirty frames a second and at a hundred and forty-four: the
        // eye must keep to its floor all the way — never left behind on a
        // flight steeper than it can climb, never adrift of the ground the
        // body is said to stand on — and stand at the landing, finished,
        // a moment after the key comes up, wherever the frame rate put
        // the frames.
        let walk = |legs: &[Vec2], feet: f32, pace: f32, dt: f32| {
            let mut eye = Vec3::new(legs[0].x, feet + EYE_HEIGHT, legs[0].y);
            // The longest the eye trails its floor, in seconds: a step
            // onto a sill is eased away in a few frames, a flight the eye
            // cannot keep up with is trailed the whole way up.
            let (mut trailing, mut lag): (f32, f32) = (0.0, 0.0);
            let mut adrift = false;
            let mut measure = |eye: Vec3| match env.ground_at(eye, eye.y - EYE_HEIGHT) {
                Some((floor, _)) if (eye.y - EYE_HEIGHT - floor).abs() > 0.02 => {
                    trailing += dt;
                    lag = lag.max(trailing);
                }
                Some(_) => trailing = 0.0,
                None => adrift = true,
            };
            for &to in &legs[1..] {
                for _ in 0..4000 {
                    let d = to - eye.xz();
                    if d.length() < 1e-3 {
                        break;
                    }
                    // The last frame of a leg walks only what is left of it.
                    let pace = pace.min(d.length() / dt);
                    eye = stride(&env, eye, Vec3::new(d.x, 0.0, d.y), pace, dt).0;
                    measure(eye);
                }
            }
            // The key comes up; a quarter of a second later the body has
            // finished whatever climb it was in the middle of.
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)] // a few frames
            let settle = (0.25 / dt).ceil() as u32;
            for _ in 0..settle {
                eye = stride(&env, eye, Vec3::ZERO, 0.0, dt).0;
            }
            (eye, lag, adrift)
        };
        if let (Some(bottom), Some(top)) = (bottom, top) {
            let (on, off) = (plan(foot + 0.25, centre), plan(head - 0.25, centre));
            for (legs, feet, goal, way) in [
                ([bottom, on, off, top], ramp.low, (top, ramp.high), "up"),
                (
                    [top, off, on, bottom],
                    ramp.high,
                    (bottom, ramp.low),
                    "down",
                ),
            ] {
                for (pace, gait) in [(WALK_SPEED, "walked"), (RUN_SPEED, "ran")] {
                    for hz in [30.0, 60.0, 144.0] {
                        let (got, lag, adrift) = walk(&legs, feet, pace, 1.0 / hz);
                        if (got.xz() - goal.0).length() > 0.05
                            || (got.y - EYE_HEIGHT - goal.1).abs() > 0.02
                        {
                            out.push(format!(
                                "{at}: {gait} {way} from {:.2} at {hz} fps, stopped at {:.2} with the eye {:.2} m over {:.2}",
                                legs[0],
                                got.xz(),
                                got.y - goal.1,
                                goal.1
                            ));
                        }
                        if adrift || lag > CLIMB_LAG {
                            out.push(format!(
                                "{at}: {gait} {way} at {hz} fps, the eye trailed its floor for {lag:.2} s{}",
                                if adrift { " and lost it" } else { "" }
                            ));
                        }
                    }
                }
            }
        }
    }

    // ---- Every upright flight is a way up ----
    for (prop, claimed) in look.props.iter().zip(claimed) {
        let flight = FLIGHTS.iter().any(|f| f.asset == prop.asset) || TREADS.contains(&prop.asset);
        if flight && upright(prop) && !claimed {
            out.push(format!(
                "{name}: {} at {:.2} stands over no ramp: the body walks straight through it",
                prop.asset, prop.at
            ));
        }
    }
    out
}

/// **Every stair in every space**: drawn, aligned, landed, clear, and
/// climbed.
#[test]
fn every_stair_is_a_way_up() {
    let mut out = Vec::new();
    let mut ramps = 0;
    for (name, net, look) in spaces() {
        ramps += net.walks.iter().filter(|w| w.rise.is_some()).count();
        out.extend(report(&name, net, look));
    }
    assert!(
        ramps >= 16,
        "only {ramps} ramps found: is the inventory reading the nets?"
    );
    assert!(
        out.is_empty(),
        "{} stair faults:\n{}",
        out.len(),
        out.join("\n")
    );
}

/// **The check sees what it is for**: a flight sunk a few centimetres,
/// one turned about, and one stood where there is no ramp are each
/// reported.
#[test]
fn a_sunk_or_turned_flight_is_caught() {
    let net = hosts::ship();
    let ship = crate::ship::look();
    let stair = *ship
        .props
        .iter()
        .find(|p| p.asset == "sm_bld_walkway_stairs_01")
        .expect("the ship has a stair");
    let with = |prop: Prop| {
        let props: Vec<Prop> = ship
            .props
            .iter()
            .map(|p| if p.asset == stair.asset { prop } else { *p })
            .collect();
        Look {
            props: Box::leak(props.into_boxed_slice()),
            ..*ship
        }
    };
    let sunk = Prop {
        at: stair.at - Vec3::Y * 0.15,
        ..stair
    };
    let turned = Prop {
        yaw: std::f32::consts::PI,
        at: stair.at + Vec3::new(2.5, 0.0, 3.75),
        ..stair
    };
    let astray = Prop {
        at: stair.at + Vec3::new(-6.0, 0.0, 0.0),
        ..stair
    };
    for (what, prop) in [("sunk", sunk), ("turned", turned), ("astray", astray)] {
        let look = with(prop);
        assert!(
            !report("ship", net, &look).is_empty(),
            "a {what} stair went unreported"
        );
    }
    assert!(
        report("ship", net, ship).is_empty(),
        "the ship's stair is not clean"
    );
}
