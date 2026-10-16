//! **No view into the void.** A look that hides the derived whitebox
//! (`Look::hides_shell`) promises to be the whole of its space: every
//! wall, every deckhead, every floor a body can see from where it can
//! stand. A wall panel left out of a run, a ceiling that stops a module
//! short of the wall, a gap between a gallery's floor and the wall it
//! meets: from inside, each is a slot of black, the void the space hangs
//! in, and none of them is anything `holes.rs` can see, because none of
//! them is under the feet.
//!
//! So eyes are stood all over the ground the sim lets a body stand on
//! (every floor chart and every walk, at eye height), and from each a
//! fan of rays is cast. Every ray must strike something before it leaves
//! the space: a prop's measured box, or a window's pane (the sky behind
//! glass is meant). The ship is berthed at the mouth as it is in play,
//! its props turned into the host's frame, so a ray out through the
//! airlock strikes the ship's own fabric and the lintel over the doorway
//! may be the ship's as well as the host's. A ray that gets out found a
//! hole, and the report says where it left the space's box.
//!
//! The boxes are the meshes' extremes, so the law is lenient: a wall
//! panel's box is solid where the panel has a window cut in it, and a
//! turned prop's box is bigger than the prop. What it catches is a hole
//! no box covers at all. Each look is checked twice: with every switch
//! as it stands at dock (the `off` sets), and with every switch thrown
//! (the `on` sets), since a curtain drawn back can open a hole.

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{Net, Plane, RoomId, Rooms};

use crate::look::Look;
use crate::prop::Prop;
use crate::rig::EYE_HEIGHT;
use crate::room::{chart_frame, metres};

/// How far apart the eyes stand, metres.
const PITCH: f32 = 1.25;
/// How many rays each eye casts.
const RAYS: usize = 600;
/// How far every box is grown before a ray is cast at it, metres.
const GRAZE: f32 = 0.005;
/// The airlock's doorway in a host's mouth: half its width, and its
/// height.
const DOOR: Vec2 = Vec2::new(1.25, 2.5);

/// The ship's props, turned into the frame of a host berthed at `slot`.
fn ship_in(slot: RoomId) -> Vec<Prop> {
    let to_host =
        Transform::from_matrix(crate::room::frame(slot).compute_affine().inverse().into());
    let (axis, angle) = to_host.rotation.to_axis_angle();
    crate::ship::look()
        .props
        .iter()
        .map(|prop| Prop {
            at: to_host.transform_point(prop.at),
            yaw: angle.mul_add(axis.y.signum(), prop.yaw),
            ..*prop
        })
        .collect()
}

/// The boxes a ray can strike in one state of a look: every prop's, and
/// every pane's, and the berthed ship's.
fn boxes(look: &Look, thrown: bool, ship: &[Prop]) -> Vec<(Vec3, Vec3)> {
    let mut props: Vec<Prop> = look.props.to_vec();
    props.extend_from_slice(ship);
    for switch in look.switches {
        props.extend_from_slice(if thrown { switch.on } else { switch.off });
    }
    // Each box a few millimetres proud of its mesh's extremes: two wall
    // modules meeting at a corner, or two deck tiles edge to edge, leave
    // a crack of no width between their boxes that one ray in a thousand
    // finds by grazing it exactly, and the eye never does.
    let mut out: Vec<(Vec3, Vec3)> = props
        .iter()
        .filter_map(Prop::extent)
        .map(|(lo, hi)| (lo - Vec3::splat(GRAZE), hi + Vec3::splat(GRAZE)))
        .collect();
    for pane in look.panes() {
        let pose = pane.pose(&Transform::IDENTITY);
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for corner in 0..8 {
            let sign = Vec3::new(
                if corner & 1 == 0 { -0.5 } else { 0.5 },
                if corner & 2 == 0 { -0.5 } else { 0.5 },
                if corner & 4 == 0 { -0.5 } else { 0.5 },
            );
            let p = pose.transform_point(sign);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        // A pane is a centimetre thick; give it a little more, so a ray
        // grazing its edge is not counted out between it and its frame.
        out.push((lo - Vec3::splat(0.03), hi + Vec3::splat(0.03)));
    }
    out
}

/// Where eyes stand: over every floor chart and every walk of `net`, at
/// eye height, a pitch apart and a body's width in from the edges.
fn eyes(net: &Net) -> Vec<Vec3> {
    let mut out = Vec::new();
    let mut patch = |lo: Vec3, hi: Vec3, rise: Option<Vec3>| {
        let size = (hi - lo).xz();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (size / PITCH).ceil().as_uvec2().max(UVec2::ONE);
        for i in 0..n.x {
            for j in 0..n.y {
                #[allow(clippy::cast_precision_loss)]
                let t = Vec2::new((i as f32 + 0.5) / n.x as f32, (j as f32 + 0.5) / n.y as f32);
                let p = lo.xz() + size * t;
                let y = rise.map_or(lo.y, |dir: Vec3| {
                    let along = if dir.x.abs() > 0.5 {
                        if dir.x > 0.0 { t.x } else { 1.0 - t.x }
                    } else if dir.z > 0.0 {
                        t.y
                    } else {
                        1.0 - t.y
                    };
                    (hi.y - lo.y).mul_add(along, lo.y)
                });
                out.push(Vec3::new(p.x, y + EYE_HEIGHT, p.y));
            }
        }
    };
    for chart in net.charts {
        if chart.plane != Plane::Floor {
            continue;
        }
        let (corner, across, down) = chart_frame(&Transform::IDENTITY, chart);
        let far = corner + across + down;
        patch(corner.min(far), corner.max(far), None);
    }
    for walk in net.walks {
        let v = |p: [i32; 3]| {
            Vec3::new(
                metres(i64::from(p[0])),
                metres(i64::from(p[1])),
                metres(i64::from(p[2])),
            )
        };
        let (a, b) = (v(walk.lo), v(walk.hi));
        let rise = walk.rise.map(|dir| {
            let d = crate::room::axis(&Transform::IDENTITY, dir);
            Vec3::new(d.x, 0.0, d.z)
        });
        patch(a.min(b), a.max(b), rise);
    }
    out
}

/// Where the ray from `o` along `d` first enters box `b`, if it does.
fn strike(o: Vec3, d: Vec3, b: &(Vec3, Vec3)) -> Option<f32> {
    let inv = d.recip();
    let t0 = (b.0 - o) * inv;
    let t1 = (b.1 - o) * inv;
    let near = t0.min(t1).max_element();
    let far = t0.max(t1).min_element();
    (far >= near.max(0.0)).then_some(near.max(0.0))
}

/// Directions spread evenly over the sphere.
fn fan() -> Vec<Vec3> {
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    (0..RAYS)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / RAYS as f32;
            let r = y.mul_add(-y, 1.0).sqrt();
            #[allow(clippy::cast_precision_loss)]
            let a = golden * i as f32;
            Vec3::new(r * a.cos(), y, r * a.sin())
        })
        .collect()
}

/// A line per place rays from the eyes over `net` get out of `look`'s
/// space in one state: where they leave its box (to half a metre), how
/// many rays, and one eye they were seen from.
fn leaks(name: &str, net: &Net, look: &Look, thrown: bool, ship: &[Prop]) -> Vec<String> {
    let boxes = boxes(look, thrown, ship);
    // The space's own box: its charts, and a margin.
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for chart in net.charts {
        let (corner, across, down) = chart_frame(&Transform::IDENTITY, chart);
        for p in [
            corner,
            corner + across,
            corner + down,
            corner + across + down,
        ] {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    let shell = (lo - Vec3::splat(1.0), hi + Vec3::splat(1.0));
    let mut found: std::collections::BTreeMap<[i32; 3], (usize, Vec3, Vec3)> =
        std::collections::BTreeMap::new();
    let fan = fan();
    for eye in eyes(net) {
        // A box the eye stands in hides nothing from it.
        let seen: Vec<&(Vec3, Vec3)> = boxes
            .iter()
            .filter(|b| !(eye.cmpgt(b.0).all() && eye.cmplt(b.1).all()))
            .collect();
        for &d in &fan {
            if seen.iter().any(|b| strike(eye, d, b).is_some()) {
                continue;
            }
            // Out through the airlock's own doorway, into the ship: what
            // it meets there is the airlock, which is drawn whole by its
            // own module and is no prop of the ship's look.
            if d.z > 0.0 {
                let at = eye + d * (-eye.z / d.z);
                if at.x.abs() <= DOOR.x && (0.0..=DOOR.y).contains(&at.y) {
                    continue;
                }
            }
            // Where it leaves the space's box.
            let inv = d.recip();
            let t = ((shell.0 - eye) * inv)
                .max((shell.1 - eye) * inv)
                .min_element();
            let out = eye + d * t;
            #[allow(clippy::cast_possible_truncation)]
            let key = (out * 2.0).round().as_ivec3().to_array();
            let entry = found.entry(key).or_insert((0, eye, d));
            entry.0 += 1;
        }
    }
    let state = if thrown { "thrown" } else { "at dock" };
    found
        .into_iter()
        .map(|(key, (n, eye, d))| {
            let at = IVec3::from_array(key).as_vec3() / 2.0;
            format!(
                "{name} ({state}): {n} rays out at {:.1},{:.1},{:.1}, e.g. from {:.2},{:.2},{:.2} along {:.3},{:.3},{:.3}",
                at.x, at.y, at.z, eye.x, eye.y, eye.z, d.x, d.y, d.z
            )
        })
        .collect()
}

/// Every hole, in every host that draws its own shell.
fn found() -> Vec<String> {
    let mut out = Vec::new();
    for host in HOSTS {
        let look = crate::poi::look(host);
        let Some(net) = host.net() else {
            continue;
        };
        if !look.hides_shell {
            continue;
        }
        let ship = ship_in(Rooms::slot_for(host.role()));
        for thrown in [false, true] {
            out.extend(leaks(&format!("{host:?}"), net, look, thrown, &ship));
        }
    }
    out
}

/// The dev listing: `cargo test -p cabin void -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read with shots"]
fn listing() {
    for line in found() {
        println!("{line}");
    }
}

/// A dev dump of one host's props and their boxes, for reading against
/// shots: `HOST=Venus cargo test -p cabin void::dump -- --ignored
/// --nocapture`.
#[test]
#[ignore = "a dump to read"]
fn dump() {
    let want = std::env::var("HOST").unwrap_or_default();
    for host in HOSTS {
        if format!("{host:?}") != want {
            continue;
        }
        let look = crate::poi::look(host);
        let all = look
            .props
            .iter()
            .map(|p| ("", p))
            .chain(look.switches.iter().flat_map(|s| {
                s.on.iter()
                    .map(|p| ("on ", p))
                    .chain(s.off.iter().map(|p| ("off", p)))
            }));
        for (state, prop) in all {
            match prop.extent() {
                Some((lo, hi)) => println!(
                    "{state} {} @ {:.2},{:.2},{:.2} yaw {:.2} s {:.2}: {:.2},{:.2},{:.2} .. {:.2},{:.2},{:.2}",
                    prop.asset,
                    prop.at.x,
                    prop.at.y,
                    prop.at.z,
                    prop.yaw,
                    prop.scale,
                    lo.x,
                    lo.y,
                    lo.z,
                    hi.x,
                    hi.y,
                    hi.z
                ),
                None => println!("{state} {} @ {:.2?}: no bounds", prop.asset, prop.at),
            }
        }
    }
}

/// **Spaces known to open on the void, and left**: each must still be
/// found to (so a fix strikes it from here), and no other space may. They
/// are the spaces another sweep owns (stations 6 to 11 and the rooms met
/// in transit), listed for it by `listing`, not judged here.
const KNOWN: &[&str] = &["Guild", "Hermitage", "Parlor", "Wanderer"];

/// **No space a body can stand in opens on the void.**
#[test]
fn no_view_into_the_void() {
    let found = found();
    let of = |line: &&String, host: &str| line.starts_with(&format!("{host} ("));
    let new: Vec<&str> = found
        .iter()
        .filter(|line| !KNOWN.iter().any(|host| of(line, host)))
        .map(String::as_str)
        .collect();
    assert!(
        new.is_empty(),
        "{} places where a ray from the ground gets out of its space:\n{}",
        new.len(),
        new.join("\n")
    );
    let stale: Vec<&&str> = KNOWN
        .iter()
        .filter(|host| !found.iter().any(|line| of(&line, host)))
        .collect();
    assert!(
        stale.is_empty(),
        "spaces no longer open on the void; strike them from KNOWN: {stale:?}"
    );
}

/// **Where a body walks into the furniture**, a listing: the envelope is
/// the hull and nothing else (`room::Envelope`), so a body may stand
/// inside a palm, a stack of drums or a bunk, and the eye, a body's
/// height up, sees the inside of the mesh or the black behind its
/// faces. Every place a body may stand (a fifth of a metre apart, a
/// body's width clear of every wall) is tried at chest and eye height
/// against every standing prop whose box is solid there; a prop is
/// listed once, with how much of the floor round it a body can stand in.
/// `cargo test -p cabin void::inside -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read with shots"]
fn inside() {
    use crate::room::{Envelope, Placed};
    use space_trucking::sim::room::SHIP;
    const STEP: f32 = 0.2;
    for host in HOSTS {
        let Some(net) = host.net() else {
            continue;
        };
        let look = crate::poi::look(host);
        let envelope = Envelope::of(&[Placed {
            id: SHIP,
            host: None,
            net,
            frame: Transform::IDENTITY,
            charts: Vec::new(),
        }]);
        let boxes: Vec<(&Prop, (Vec3, Vec3))> = look
            .props
            .iter()
            .filter_map(|p| Some((p, p.extent()?)))
            .collect();
        let mut hits = vec![0_usize; boxes.len()];
        for ground in &envelope.ground {
            let size = ground.hi - ground.lo;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let n = (size / STEP).ceil().as_uvec2();
            for i in 0..n.x {
                for j in 0..n.y {
                    #[allow(clippy::cast_precision_loss)]
                    let p = ground.lo + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * STEP;
                    let feet = ground.height(p);
                    let eye = Vec3::new(p.x, feet + EYE_HEIGHT, p.y);
                    let Some((floor, _)) = envelope.ground_at(eye, feet) else {
                        continue;
                    };
                    let walled = envelope.walls.iter().any(|w| {
                        let ab = w.b - w.a;
                        let t = ((p - w.a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                        w.y1 > floor + 0.25
                            && w.y0 < floor + 1.72
                            && (w.a + ab * t).distance(p) < crate::room::BODY
                    });
                    if walled {
                        continue;
                    }
                    for (k, (_, (lo, hi))) in boxes.iter().enumerate() {
                        let inside = |y: f32| {
                            let q = Vec3::new(p.x, y, p.y);
                            q.cmpgt(*lo).all() && q.cmplt(*hi).all()
                        };
                        if inside(floor + 1.1) && inside(floor + EYE_HEIGHT) {
                            hits[k] += 1;
                        }
                    }
                }
            }
        }
        for (k, (prop, (lo, hi))) in boxes.iter().enumerate() {
            if hits[k] > 0 {
                #[allow(clippy::cast_precision_loss)]
                let area = hits[k] as f32 * STEP * STEP;
                println!(
                    "{host:?}: {} @ {:.2}, box {:.2}..{:.2}: {area:.2} m² of standing room inside it",
                    prop.asset, prop.at, lo, hi
                );
            }
        }
    }
}
