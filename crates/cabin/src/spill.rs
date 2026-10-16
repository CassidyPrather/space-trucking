//! **What a host's lamps put on the ship.** Listings, not laws.
//!
//! There are no shadow maps aboard (`docs/ART_DIRECTION_3D.md`, "A light
//! is sized to the room that owns it"), so a lamp's `range` is its only
//! occluder: whatever lies inside its sphere is lit, hull or no hull. A
//! station hall's work lamp hung a few metres in, with the reach to
//! light the hall's far end, lights the ship's hold as far again through
//! its flank while docked. Three cures were tried and measured in the
//! cabin and refused on sight: cutting each such lamp at the mouth
//! (Jupiter's counter went black), splitting it into a pair of spots
//! leaning either way of the door (a hard band across Saturn's mouth
//! wall), and re-hanging it as a lamp cut at the door and a brighter one
//! deeper (the deck inside the door and the plates beside it lost up to
//! nine tenths of their light, and each cut sphere's edge drew a ring on
//! the wall). No lamp can light a mouth wall and stop at the hull an
//! arm's length behind it, so this is a listing to read with shots, not
//! a law — until something in the cabin occludes.

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{PORT, STARBOARD};

use crate::look::{Lamp, Look};
use crate::room::{chart_frame, frame};

/// How far past its mouth a host's light reached when it was held to the
/// ship's side: through the open airlock to its sill and a step beyond.
const SILL: f32 = 1.25;

/// Bevy's point-light falloff (`getDistanceAttenuation` in `bevy_pbr`'s
/// `lighting.wgsl`): inverse square, windowed to nothing at `range`.
fn falloff(d: f32, range: f32) -> f32 {
    let d2 = d * d;
    let factor = d2 / (range * range);
    let smooth = factor.mul_add(-factor, 1.0).clamp(0.0, 1.0);
    smooth * smooth / d2.max(1e-4)
}

/// Lux `lamp` puts on `p`, both in the host's frame.
fn lux(lamp: &Lamp, p: Vec3) -> f32 {
    lamp.lumens / (4.0 * std::f32::consts::PI) * falloff(p.distance(lamp.at), lamp.range)
}

/// Every lamp a look can burn: the standing ones, each switch's, each
/// press's.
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

/// Points over every chart of the ship, a quarter metre apart and a hand
/// in off the surface, in the frame of a host docked at either flank —
/// the mouth at the origin, its depth to −Z — past the sill.
fn ship_points() -> Vec<Vec3> {
    let mut out = Vec::new();
    for slot in [PORT, STARBOARD] {
        let into_host = frame(slot).compute_affine().inverse();
        for chart in space_trucking::sim::hosts::ship().charts {
            let (corner, u, v) = chart_frame(&Transform::IDENTITY, chart);
            let inward = u.cross(v).normalize() * 0.1;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (nu, nv) = (
                (u.length() / 0.25).ceil().max(1.0) as u32,
                (v.length() / 0.25).ceil().max(1.0) as u32,
            );
            for i in 0..=nu {
                for j in 0..=nv {
                    let p =
                        corner + u * (i as f32 / nu as f32) + v * (j as f32 / nv as f32) + inward;
                    let p = into_host.transform_point3(p);
                    if p.z > SILL {
                        out.push(p);
                    }
                }
            }
        }
    }
    out
}

/// **Which host lamps light the ship**, and how much at most: a listing,
/// `cargo test -p cabin spill -- --ignored --nocapture`. Not a law: with
/// no shadow maps a lamp's range is its only occluder (the module says
/// what holding a host's lamps to the sill cost).
#[test]
#[ignore = "a listing to read: with no shadows, range is the only occluder"]
fn no_host_lamp_lights_the_ship() {
    let ship = ship_points();
    let mut all = Vec::new();
    for host in HOSTS {
        for (kind, lamp) in every_lamp(crate::poi::look(host)) {
            let most = ship.iter().map(|p| lux(&lamp, *p)).fold(0.0_f32, f32::max);
            if most > 0.5 {
                all.push((
                    most,
                    format!(
                        "{host:?} {kind} @ {:.2} {:.0} lm r {:.1}: up to {most:.0} lx on the ship",
                        lamp.at, lamp.lumens, lamp.range
                    ),
                ));
            }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, line) in all {
        println!("{line}");
    }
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
