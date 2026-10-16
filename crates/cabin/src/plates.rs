//! **Every fixture plate is screwed to something.** A host that keeps
//! the default fixture hardware (`look::Look::hides_fixtures` false)
//! draws each fixture as a brass plate, a knob and a lamp a few
//! centimetres proud of its chart (`room::fixtures`). The chart is
//! where the sim says the switch is; what the eye needs is something
//! under it. On a wall chart the bought wall is that; on a chart the
//! net stands in mid-floor — an island's nose, a counter's face — it is
//! whatever prop the look stands there, and when that prop stops short
//! of the chart the plate hangs in the air, and from behind it is a flat
//! tan card on nothing (the pump's tube switch, a quarter metre off the
//! island's nose).
//!
//! So for every fixture of every space whose look draws the default
//! hardware, some prop's measured box (or a pane of the look's glass)
//! must reach the plate's middle from behind: within [`BACK`] of the
//! chart, on the far side from the crew. A plate on a host's mouth wall
//! is held by the ship's own flank, which stands behind every mouth.
//!
//! The first run found the pump's four plates on its island — the tube's
//! switch off the island's nose, and the counter and the handshake
//! eight tenths of a metre off the pumps' flanks, out in the lane.

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::Net;

use crate::look::Look;
use crate::rig::BAY_CELL;
use crate::room::chart_frame;

/// How far behind its chart a plate may look for what holds it, metres:
/// a kit wall's body stands on the box face, a few centimetres back.
const BACK: f32 = 0.12;

/// The plates of `net` that nothing among `look`'s props stands behind.
fn hanging(name: &str, net: &Net, look: &Look) -> Vec<String> {
    if look.hides_fixtures {
        return Vec::new();
    }
    // What a plate can be screwed to: every prop's measured box, and
    // every pane of glass (a switch stuck on a greenhouse's glass is on
    // something, if a cold something).
    let boxes: Vec<(Vec3, Vec3)> = look
        .props
        .iter()
        .filter_map(crate::prop::Prop::extent)
        .chain(look.panes().iter().map(|pane| {
            let along = pane.facing.cross(Vec3::Y).normalize_or_zero();
            let half = (along * pane.w * 0.5).abs()
                + Vec3::Y * pane.h * 0.5
                + (pane.facing.normalize_or_zero() * 0.03).abs();
            (pane.at - half, pane.at + half)
        }))
        .collect();
    let mut out = Vec::new();
    for fixture in net.fixtures {
        let chart = net.chart(fixture.chart);
        let (corner, u, v) = chart_frame(&Transform::IDENTITY, chart);
        let (uh, vh) = (u.normalize(), v.normalize());
        let inward = u.cross(v).normalize();
        let at = fixture.at;
        let mid = corner
            + uh * (f32::from(at.w).mul_add(0.5, f32::from(at.x)) * BAY_CELL)
            + vh * (f32::from(at.h).mul_add(0.5, f32::from(at.y)) * BAY_CELL);
        // A plate on a host's mouth wall, facing in, has the ship's own
        // flank behind it: whatever docks, the hull and its airlock frame
        // stand on the far side of the mouth.
        let on_the_mouth = name != "ship" && mid.z.abs() < 0.01 && inward.z < -0.99;
        let held = on_the_mouth
            || (1..=12).any(|i| {
                let p = mid - inward * (BACK * i as f32 / 12.0);
                boxes
                    .iter()
                    .any(|(lo, hi)| p.cmpge(*lo - 0.005).all() && p.cmple(*hi + 0.005).all())
            });
        if !held {
            out.push(format!(
                "{name}: the {:?} plate at {mid:.2} (facing {inward:.0}) has nothing behind it",
                fixture.verb
            ));
        }
    }
    out
}

#[test]
fn every_fixture_plate_is_screwed_to_something() {
    let mut found = hanging(
        "ship",
        space_trucking::sim::hosts::ship(),
        crate::ship::look(),
    );
    for host in HOSTS {
        if let Some(net) = host.net() {
            found.extend(hanging(&format!("{host:?}"), net, crate::poi::look(host)));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
