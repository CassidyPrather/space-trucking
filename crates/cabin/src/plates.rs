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

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::Verb;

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

/// The two boxes of one fixture: its hardware, and the air in front of it.
fn boxes(corner: Vec3, u: Vec3, v: Vec3, at: [f32; 4]) -> [(Vec3, Vec3); 2] {
    let (uh, vh) = (u.normalize(), v.normalize());
    let inward = u.cross(v).normalize();
    let mid = corner
        + uh * (at[2].mul_add(0.5, at[0]) * BAY_CELL)
        + vh * (at[3].mul_add(0.5, at[1]) * BAY_CELL);
    let (hu, hv) = (uh * at[2] * BAY_CELL * 0.4, vh * at[3] * BAY_CELL * 0.4);
    let slab = |near: f32, far: f32| {
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for s in [-1.0, 1.0] {
            for t in [-1.0, 1.0] {
                for d in [near, far] {
                    let p = mid + hu * s + hv * t + inward * d;
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
        }
        (lo, hi)
    };
    [slab(0.01, HARDWARE), slab(HARDWARE, REACH)]
}

/// A line per fixture plate a prop's box covers, in every host that keeps
/// the default hardware.
fn found() -> Vec<String> {
    let mut out = Vec::new();
    for host in HOSTS {
        let look = crate::poi::look(host);
        let Some(net) = host.net() else {
            continue;
        };
        if look.hides_fixtures {
            continue;
        }
        let props: Vec<&Prop> = look
            .props
            .iter()
            .chain(look.switches.iter().flat_map(|s| s.on.iter().chain(s.off)))
            .collect();
        for fixture in net.fixtures {
            let chart = net.chart(fixture.chart);
            let (corner, u, v) = chart_frame(&Transform::IDENTITY, chart);
            let at = [
                f32::from(fixture.at.x),
                f32::from(fixture.at.y),
                f32::from(fixture.at.w),
                f32::from(fixture.at.h),
            ];
            let verb = match fixture.verb {
                Verb::Handshake => "handshake".to_owned(),
                Verb::Toggle(n) => format!("toggle {n}"),
                Verb::Press(n) => format!("press {n}"),
                Verb::Latch => "latch".to_owned(),
            };
            for (place, b) in ["sunk in", "hidden behind"]
                .iter()
                .zip(boxes(corner, u, v, at))
            {
                for prop in &props {
                    let Some(p) = prop.extent() else {
                        continue;
                    };
                    let share = covered(b, p);
                    if share > HIDES {
                        out.push(format!(
                            "{host:?}: the {verb} plate at {:.2} is {place} {} @ {:.2} ({:.0}% of it)",
                            (b.0 + b.1) * 0.5,
                            prop.asset,
                            prop.at,
                            share * 100.0
                        ));
                    }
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

/// The dev listing: `cargo test -p cabin plates -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read with shots"]
fn listing() {
    for line in found() {
        println!("{line}");
    }
}

/// **No fixture's plate is buried in or walled off by a prop.**
#[test]
fn every_plate_is_in_reach() {
    let found = found();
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
