//! **Every fixture's hardware can be seen and reached.** A host that keeps
//! the default fixture hardware (`Look::hides_fixtures` false) gets a brass
//! plate, a throwing knob and a lamp on each fixture's rect, standing a
//! few centimetres proud of its chart (`room::fixtures`). The look never
//! sees those rects: it lays its own props out by eye, and a column, a
//! frame, a cabinet or a chair can land on top of a plate — the plate
//! half sunk into a pilaster, the knob behind a chair's back, the lamp
//! that says whether the switch is thrown hidden in a wardrobe.
//!
//! So every plate is boxed where the hardware stands (its rect, from the
//! chart out to the knob's face) and, a little further out, where a hand
//! reaching for it passes, and no prop's measured box may take more than
//! a sliver of either. A prop's box is the mesh's extremes, so a turned
//! chair's box is bigger than the chair: a hit is a lead to shoot, and
//! the law holds the listing to the boxes that cover most of a plate.
//!
//! **And every plate is screwed to something.** The chart is where the
//! sim says the switch is; on a wall the bought wall stands behind it,
//! but on a chart the net stands in mid-floor — an island's nose, a
//! counter's face — what stands behind it is whatever prop the look put
//! there, and when that stops short the plate hangs in the air: from
//! behind, a flat tan card on nothing. The pump's four island and shop
//! plates did (the tube switch a quarter metre off the island's nose,
//! the counter's and the handshake's 0.8 m off the pumps' flanks, the
//! vending machine's coin plate between two glazing rails). So the
//! plate's middle must have a prop's box, or a pane of the look's glass,
//! within [`BACK`] behind it; a plate on a host's mouth wall has the
//! ship's own flank there.

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{Host, Verb};

use crate::prop::Prop;
use crate::rig::BAY_CELL;
use crate::room::chart_frame;

/// How far the hardware stands proud of its chart: the knob's face.
const HARDWARE: f32 = 0.09;
/// How far out from the chart a hand reaching for the knob passes.
const REACH: f32 = 0.45;
/// How much of a plate's face a box may cover before it hides it.
const HIDES: f32 = 0.3;

/// How much of box `a`'s face across `(u, v)` box `b` covers, where `b`
/// also reaches into `a` along the third axis.
fn covered(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> f32 {
    let lo = a.0.max(b.0);
    let hi = a.1.min(b.1);
    let over = (hi - lo).max(Vec3::ZERO);
    if over.min_element() <= 0.0 {
        return 0.0;
    }
    let size = a.1 - a.0;
    // The plate's face is its two largest sides.
    let mut sides = [(size.x, over.x), (size.y, over.y), (size.z, over.z)];
    sides.sort_by(|p, q| q.0.total_cmp(&p.0));
    (sides[0].1 / sides[0].0) * (sides[1].1 / sides[1].0)
}

/// **One fixture's default hardware**, in its host's own frame: the
/// middle of its rect on the chart, the chart's inward normal, the
/// plate's two half extents across the chart (the hardware's 80% of the
/// rect, as `room::fixtures` draws it), and what to call it in a report.
/// Every law in this file reads plates through [`plates`].
struct Plate {
    host: Host,
    verb: String,
    mid: Vec3,
    inward: Vec3,
    hu: Vec3,
    hv: Vec3,
}

impl Plate {
    /// The box from `near` to `far` out from the chart, over the plate.
    fn slab(&self, near: f32, far: f32) -> (Vec3, Vec3) {
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for s in [-1.0, 1.0] {
            for t in [-1.0, 1.0] {
                for d in [near, far] {
                    let p = self.mid + self.hu * s + self.hv * t + self.inward * d;
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
        }
        (lo, hi)
    }
}

/// Every plate of every host that keeps the default hardware, each with
/// the props that stand by it in any state (the standing props, and
/// every switch's `on` and `off` sets).
fn plates() -> Vec<(Plate, Vec<&'static Prop>)> {
    let mut out = Vec::new();
    for host in HOSTS {
        let look = crate::poi::look(host);
        let Some(net) = host.net() else {
            continue;
        };
        if look.hides_fixtures {
            continue;
        }
        let props: Vec<&'static Prop> = look
            .props
            .iter()
            .chain(look.switches.iter().flat_map(|s| s.on.iter().chain(s.off)))
            .collect();
        for fixture in net.fixtures {
            let chart = net.chart(fixture.chart);
            let (corner, u, v) = chart_frame(&Transform::IDENTITY, chart);
            let (uh, vh) = (u.normalize(), v.normalize());
            let cell = |n: u8| f32::from(n) * BAY_CELL;
            let rect = fixture.at;
            let verb = match fixture.verb {
                Verb::Handshake => "handshake".to_owned(),
                Verb::Toggle(n) => format!("toggle {n}"),
                Verb::Press(n) => format!("press {n}"),
                Verb::Latch => "latch".to_owned(),
            };
            let plate = Plate {
                host,
                verb,
                mid: corner
                    + uh * cell(rect.w).mul_add(0.5, cell(rect.x))
                    + vh * cell(rect.h).mul_add(0.5, cell(rect.y)),
                inward: u.cross(v).normalize(),
                hu: uh * cell(rect.w) * 0.4,
                hv: vh * cell(rect.h) * 0.4,
            };
            out.push((plate, props.clone()));
        }
    }
    out
}

// ---- In reach: nothing in front of a plate ----

// ---- Screwed to something: a body behind every plate ----

/// How far behind its chart a plate may look for what holds it, metres:
/// a kit wall's body stands on the box face, a few centimetres back.
const BACK: f32 = 0.12;

/// A line per fixture plate with nothing behind its middle.
fn hanging_plates() -> Vec<String> {
    let mut out = Vec::new();
    for (plate, props) in plates() {
        // A plate on the mouth wall, facing in: the ship's flank, its hull
        // and its airlock frame, stand on the far side of every mouth.
        if plate.mid.z.abs() < 0.01 && plate.inward.z < -0.99 {
            continue;
        }
        let behind = plate.slab(-BACK, 0.0);
        // What a plate can be screwed to: a prop's box, or a pane of the
        // look's glass (a switch on a greenhouse's glass is on something).
        let panes = crate::poi::look(plate.host).panes();
        let boxes = props
            .iter()
            .filter_map(|prop| prop.extent())
            .chain(panes.iter().map(|pane| {
                let along = pane.facing.cross(Vec3::Y).normalize_or_zero();
                let half = (along * pane.w * 0.5).abs()
                    + Vec3::Y * pane.h * 0.5
                    + (pane.facing.normalize_or_zero() * 0.03).abs();
                (pane.at - half, pane.at + half)
            }));
        let middle = |(lo, hi): (Vec3, Vec3)| {
            (1..=12).any(|i| {
                let p = plate.mid - plate.inward * (BACK * i as f32 / 12.0);
                p.cmpge(lo.max(behind.0) - 0.005).all() && p.cmple(hi.min(behind.1) + 0.005).all()
            })
        };
        if !boxes.into_iter().any(middle) {
            out.push(format!(
                "{:?}: the {} plate at {:.2} (facing {:.0}) has nothing behind it",
                plate.host, plate.verb, plate.mid, plate.inward
            ));
        }
    }
    out
}

/// **No fixture plate hangs on nothing.**
#[test]
fn every_plate_is_screwed_to_something() {
    let found = hanging_plates();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// A line per fixture plate a prop's box covers: sunk into the plate's
/// hardware, or standing in the reach in front of it.
fn covered_plates() -> Vec<String> {
    let mut out = Vec::new();
    for (plate, props) in plates() {
        let places = [
            ("sunk in", plate.slab(0.01, HARDWARE)),
            ("hidden behind", plate.slab(HARDWARE, REACH)),
        ];
        for (place, b) in places {
            for prop in &props {
                let Some(p) = prop.extent() else {
                    continue;
                };
                let share = covered(b, p);
                if share > HIDES {
                    out.push(format!(
                        "{:?}: the {} plate at {:.2} is {place} {} @ {:.2} ({:.0}% of it)",
                        plate.host,
                        plate.verb,
                        (b.0 + b.1) * 0.5,
                        prop.asset,
                        prop.at,
                        share * 100.0
                    ));
                }
            }
        }
    }
    out
}

/// **Plates known to be covered, and left**, by host and asset: each must
/// still be found (so a fix strikes it from here), and nothing else may.
///
/// Neptune's awning is a four-post stall whose box is the whole booth;
/// its posts stand clear of both plates on the counter. The rest are in
/// the spaces another sweep owns (stations 6 to 11 and the rooms met in
/// transit) and are listed for it, not judged here.
const KNOWN: &[(&str, &str)] = &[
    ("Neptune", "neptune_awning"),
    ("Saturn", "sm_bld_wall_window_02"),
    ("Saturn", "sat_prop_detail_box_03"),
    ("Hermitage", "hermitage_cave_wall_01"),
    ("Hermitage", "hermitage_cave_wall_02"),
    ("Hermitage", "hermitage_rock_013"),
    ("Hermitage", "hermitage_plank_01"),
    ("Wreck", "wreck_cryopod_broken"),
    ("Parlor", "sm_prop_pot_plants_01"),
    ("Pump", "pump_booth"),
    ("Pump", "pump_shutter"),
    ("Pump", "pump_wall"),
    ("Pump", "pump_sink"),
    ("Pump", "sm_bld_walkway_stairs_01"),
    ("Pump", "earth_tv"),
];

/// Whether `line` is one of [`KNOWN`]'s.
fn known(line: &str, (host, asset): (&str, &str)) -> bool {
    line.starts_with(&format!("{host}:")) && line.contains(&format!(" {asset} @"))
}

/// The dev listing: `cargo test -p cabin plates::listing -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read with shots"]
fn listing() {
    for line in covered_plates() {
        println!("{line}");
    }
}

/// **No fixture's plate is buried in or walled off by a prop.**
#[test]
fn every_plate_is_in_reach() {
    let found = covered_plates();
    let new: Vec<&str> = found
        .iter()
        .map(String::as_str)
        .filter(|line| !KNOWN.iter().any(|&k| known(line, k)))
        .collect();
    assert!(
        new.is_empty(),
        "{} fixture plates are sunk in or hidden behind a prop:\n{}",
        new.len(),
        new.join("\n")
    );
    let stale: Vec<_> = KNOWN
        .iter()
        .filter(|&&k| !found.iter().any(|line| known(line, k)))
        .collect();
    assert!(
        stale.is_empty(),
        "known plates no longer covered; strike them from KNOWN: {stale:?}"
    );
}
