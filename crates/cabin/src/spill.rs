//! **A lamp lights its own space.** There are no shadow maps aboard
//! (`docs/ART_DIRECTION_3D.md`, "A light is sized to the room that owns
//! it"), so a lamp's `range` is the only wall it has: whatever lies
//! inside that sphere is lit, hull or no hull. A host's work lamp hung
//! high in a hangar with a range long enough to reach the hangar's far
//! corner from the middle reaches as far again the other way — out of
//! the mouth, through the ship's flank, and across the hold.
//!
//! So a host's lamp is drawn with its reach cut a step past the mouth
//! (`look::Lamp::reach`), and the law here holds every lamp of every
//! look to it — the standing ones, each switch's, each press's. Beside
//! it are two listings: the lamps the cut shortens hardest (hung too
//! near the door for what they light), and the light each still puts on
//! the ship's floors and walls, docked either side, by the same falloff
//! Bevy draws with; and a third, of fittings with no lamp and lamps with
//! no fitting.

use std::fmt::Write as _;

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{Host, Net, PORT, RoomId, STARBOARD};

use crate::look::{Lamp, Look};
use crate::room::{chart_frame, frame};

/// Bevy's point-light falloff (`getDistanceAttenuation` in
/// `bevy_pbr`'s `lighting.wgsl`): inverse square, windowed to nothing at
/// `range`. Times the lamp's candela, this is lux at `d`.
fn falloff(d: f32, range: f32) -> f32 {
    let d2 = d * d;
    let factor = d2 / (range * range);
    let smooth = factor.mul_add(-factor, 1.0).clamp(0.0, 1.0);
    smooth * smooth / d2.max(1e-4)
}

/// Lux a lamp of `lumens` puts on a point `d` metres off.
fn lux(lumens: f32, d: f32, range: f32) -> f32 {
    lumens / (4.0 * std::f32::consts::PI) * falloff(d, range)
}

/// Every lamp a look can burn.
fn every_lamp(look: &Look) -> Vec<(&'static str, Lamp)> {
    let mut out: Vec<(&'static str, Lamp)> = look.lamps.iter().map(|l| ("lamp", *l)).collect();
    for switch in look.switches {
        out.extend(switch.lamps.iter().map(|l| ("switch", *l)));
    }
    for flash in look.flashes {
        out.extend(flash.lamp.map(|l| ("flash", l)));
    }
    out
}

/// Points over every chart of `net` as it stands in slot `id`, a quarter
/// metre apart and a hand in off the surface.
fn samples(net: &Net, id: RoomId) -> Vec<Vec3> {
    let frame = frame(id);
    let mut out = Vec::new();
    for chart in net.charts {
        let (corner, u, v) = chart_frame(&frame, chart);
        let inward = u.cross(v).normalize() * 0.1;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (nu, nv) = (
            (u.length() / 0.25).ceil().max(1.0) as u32,
            (v.length() / 0.25).ceil().max(1.0) as u32,
        );
        for i in 0..=nu {
            for j in 0..=nv {
                out.push(corner + u * (i as f32 / nu as f32) + v * (j as f32 / nv as f32) + inward);
            }
        }
    }
    out
}

/// The brightest light any of `host`'s lamps puts on the ship, docked at
/// `slot`: `(lux, which lamp, where)`.
fn worst(host: Host, slot: RoomId, ship: &[Vec3]) -> Vec<(f32, String)> {
    let at = frame(slot);
    let mut out = Vec::new();
    for (kind, lamp) in every_lamp(crate::poi::look(host)) {
        let p = at.transform_point(lamp.at);
        let (best, near) = ship
            .iter()
            .map(|q| (lux(lamp.lumens, p.distance(*q), lamp.reach()), *q))
            .fold((0.0_f32, Vec3::ZERO), |a, b| if b.0 > a.0 { b } else { a });
        let mut line = String::new();
        let _ = write!(
            line,
            "{host:?} {kind} @ {:.2} {:.0} lm r {:.1} (drawn {:.1}): {:.1} lx on the ship at {:.2}",
            lamp.at,
            lamp.lumens,
            lamp.range,
            lamp.reach(),
            best,
            near
        );
        out.push((best, line));
    }
    out
}

/// Whether a prop's asset is a light fitting, by its name.
fn fitting(asset: &str) -> bool {
    [
        "lamp",
        "light",
        "sconce",
        "chandelier",
        "neon",
        "lantern",
        "candle",
        "tube",
        "bulb",
        "flood",
    ]
    .iter()
    .any(|word| asset.contains(word))
}

/// **Fittings and lamps that do not meet**: a fitting with no lamp
/// within `near` metres of it, and a lamp with no fitting within `near`.
/// A wash through a window, a pit's glow, a hangar's high strip all burn
/// with no fitting on purpose; read it with shots.
#[test]
#[ignore = "a listing to read"]
fn unmatched() {
    let near = 1.5;
    let looks = std::iter::once(("ship".to_owned(), crate::ship::look())).chain(
        HOSTS
            .iter()
            .map(|&host| (format!("{host:?}"), crate::poi::look(host))),
    );
    for (name, look) in looks {
        let lamps = every_lamp(look);
        let mut props: Vec<crate::prop::Prop> = look.props.to_vec();
        for switch in look.switches {
            props.extend_from_slice(switch.on);
        }
        let fittings: Vec<_> = props.iter().filter(|p| fitting(p.asset)).collect();
        for prop in &fittings {
            let mid = prop.extent().map_or(prop.at, |(lo, hi)| (lo + hi) * 0.5);
            let d = lamps
                .iter()
                .map(|(_, l)| l.at.distance(mid))
                .fold(f32::INFINITY, f32::min);
            if d > near {
                println!(
                    "{name}: fitting {} @ {:.2} has no lamp ({d:.1} m)",
                    prop.asset, mid
                );
            }
        }
        for (kind, lamp) in &lamps {
            let d = fittings
                .iter()
                .map(|p| {
                    p.extent()
                        .map_or(p.at, |(lo, hi)| (lo + hi) * 0.5)
                        .distance(lamp.at)
                })
                .fold(f32::INFINITY, f32::min);
            if d > near {
                println!(
                    "{name}: {kind} @ {:.2} {:.0} lm has no fitting ({d:.1} m)",
                    lamp.at, lamp.lumens
                );
            }
        }
    }
}

/// **No host's lamp is drawn reaching more than a step past its mouth**
/// ([`crate::look::Lamp::reach`]), the standing ones, each switch's and
/// each press's. The ship lies wholly on the far side of the mouth, so
/// this is the whole of "a host's light stays in the host".
#[test]
fn no_host_lamp_reaches_into_the_ship() {
    let mut found = Vec::new();
    for host in HOSTS {
        for (kind, lamp) in every_lamp(crate::poi::look(host)) {
            if lamp.at.z + lamp.reach() > crate::look::MOUTH_SPILL + 1e-4 {
                found.push(format!(
                    "{host:?} {kind} @ {:.2} reaches {:.2}",
                    lamp.at,
                    lamp.reach()
                ));
            }
        }
    }
    assert!(
        found.is_empty(),
        "{}",
        found.join(
            "
"
        )
    );
}

/// **The lamps the mouth cuts hardest**: a reach under half the range
/// its author wrote is a lamp hung too near the door for what it was
/// asked to light, and a candidate to move deeper in. A listing:
/// `cargo test -p cabin spill -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read"]
fn cut_short() {
    for host in HOSTS {
        for (kind, lamp) in every_lamp(crate::poi::look(host)) {
            if lamp.reach() < lamp.range * 0.5 {
                println!(
                    "{host:?} {kind} @ {:.2}: range {:.1} drawn {:.1}",
                    lamp.at,
                    lamp.range,
                    lamp.reach()
                );
            }
        }
    }
}

/// The dev listing: `cargo test -p cabin spill -- --ignored --nocapture`:
/// what light each host lamp still puts on the ship, docked either side.
#[test]
#[ignore = "a listing to read"]
fn spilling() {
    let ship = samples(
        space_trucking::sim::hosts::ship(),
        space_trucking::sim::SHIP,
    );
    let mut all = Vec::new();
    for host in HOSTS {
        for slot in [PORT, STARBOARD] {
            all.extend(worst(host, slot, &ship));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, line) in all {
        println!("{line}");
    }
}
