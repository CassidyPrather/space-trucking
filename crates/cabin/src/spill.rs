//! **A lamp lights its own space.** There are no shadow maps aboard
//! (`docs/ART_DIRECTION_3D.md`, "A light is sized to the room that owns
//! it"), so a lamp's `range` is the only wall it has: whatever lies
//! inside that sphere is lit, hull or no hull. A host's work lamp hung
//! high in a hangar with a range long enough to reach the hangar's far
//! corner from the middle reaches as far again the other way — out of
//! the mouth, through the ship's flank, and across the hold.
//!
//! So a host's lamp that would reach the ship is cut at the mouth or
//! burns as a spot leaning into the host, whichever keeps more of its
//! light where the crew works (`doorlight::fit`), and two laws hold every lamp of
//! every look to it — the standing ones, each switch's, each press's —
//! by the same falloff and cone Bevy draws with:
//!
//! - **the ship is dark**: no host lamp, docked either side, puts light
//!   on any floor, wall or deckhead of the ship deeper than
//!   `doorlight::MOUTH_SPILL` past the mouth;
//! - **the host is not**: at every place the crew works in a host — the
//!   offer and stock paint, every fixture, the floor just inside the
//!   mouth — the light is what the same lamps burning all round put
//!   there, within [`KEEP`], bar the few in [`KNOWN`].
//!
//! Beside them are three listings: what the places on each host's mouth
//! wall keep, the light each lamp still puts on the ship, and fittings
//! with no lamp and lamps with no fitting.

use std::fmt::Write as _;

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::Host;

use crate::doorlight::{Fit, all_round, fit, lux, on_the_mouth, places, ship_points};
use crate::look::{Lamp, Look};

/// How much of its light a place in a host must keep with its lamps held
/// out of the ship: all but a seventh, a step the eye takes for the
/// same lamp. The arrival deck and Jupiter's counter keep more than nine
/// tenths; what loses more is in [`KNOWN`].
const KEEP: f32 = 0.85;

/// **Places that cannot keep their light**, by host and name, each
/// still found (so a fix strikes it from here). Each stands in front of
/// a lamp toward the door, at an angle from it that also falls on the
/// ship through the open door, so only that lamp's half cut at the sill
/// reaches it — or on the soft seam where an aimed lamp's two halves
/// meet. The cure is re-hanging that lamp, in the host's own module.
const KNOWN: &[(&str, &str)] = &[
    // The lamp at (−6.6, 4.8, −9), deep behind the desk's handshake.
    ("Venus", "the Handshake fixture"),
    // The mouth lamp at (0, 2.6, −2.5), behind the plate at the door.
    ("Guild", "the Press(0) fixture"),
    // The hall's middle lamp at (1.5, 4, −7), behind the switch at the
    // jewellery wall's mouth end.
    ("Saturn", "the Toggle(0) fixture"),
    // The racks by the lock: in front of the lamp at (−2, 2.7, −5), and
    // beside the one over the table at (0.1, 2.1, −8.8), on its seam.
    ("Wreck", "Stock on chart 10"),
    ("Wreck", "Stock on chart 14"),
];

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

/// Every lamp a host can burn, each with the fit the cabin draws it with.
fn fitted(host: Host) -> Vec<(&'static str, Lamp, Fit)> {
    let at: Vec<Vec3> = host
        .net()
        .map(|net| places(net).into_iter().map(|(_, p)| p).collect())
        .unwrap_or_default();
    every_lamp(crate::poi::look(host))
        .into_iter()
        .map(|(kind, lamp)| (kind, lamp, fit(&lamp, &at)))
        .collect()
}

/// **No host lamp lights the ship.** Every lamp of every host, docked at
/// either flank, against every surface of the ship deeper than the sill
/// a host's light may reach (`doorlight::MOUTH_SPILL`).
#[test]
fn no_host_lamp_lights_the_ship() {
    let ship = ship_points();
    let mut found = Vec::new();
    for host in HOSTS {
        for (kind, lamp, fit) in fitted(host) {
            let worst = ship
                .iter()
                .map(|p| (lux(&lamp, fit, *p), *p))
                .fold((0.0_f32, Vec3::ZERO), |a, b| if b.0 > a.0 { b } else { a });
            if worst.0 > 0.5 {
                found.push(format!(
                    "{host:?} {kind} @ {:.2}: {:.1} lx on the ship at {:.2}",
                    lamp.at, worst.0, worst.1
                ));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// **The host keeps its light where the crew works.** The light its
/// lamps put on each working place as the cabin draws them, against the
/// light the same lamps burning all round would: every lamp a look can
/// burn at once, standing, switched and pressed. A place on the host's
/// own mouth wall is listed apart (`doorlight::on_the_mouth`): no fit
/// lights it from behind without lighting the ship through the door.
#[test]
fn every_host_keeps_its_light_where_the_crew_works() {
    let mut found = Vec::new();
    let mut short = Vec::new();
    for host in HOSTS {
        let Some(net) = host.net() else { continue };
        let lamps = fitted(host);
        for (name, p) in places(net) {
            if on_the_mouth(p) {
                continue;
            }
            let before: f32 = lamps.iter().map(|(_, l, _)| lux(l, all_round(l), p)).sum();
            let after: f32 = lamps.iter().map(|(_, l, f)| lux(l, *f, p)).sum();
            if after >= before * KEEP {
                continue;
            }
            short.push((format!("{host:?}"), name.clone()));
            if KNOWN
                .iter()
                .any(|(h, n)| format!("{host:?}") == *h && name == *n)
            {
                continue;
            }
            let (lost, by) = lamps
                .iter()
                .map(|(_, l, f)| (lux(l, all_round(l), p) - lux(l, *f, p), l.at))
                .fold((0.0_f32, Vec3::ZERO), |a, b| if b.0 > a.0 { b } else { a });
            found.push(format!(
                "{host:?}: {name} at {p:.2} keeps {after:.0} of {before:.0} lx; most lost \
                 ({lost:.0}) to the lamp at {by:.2}"
            ));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    let stale: Vec<_> = KNOWN
        .iter()
        .filter(|(h, n)| !short.iter().any(|(sh, sn)| sh == h && sn == n))
        .collect();
    assert!(
        stale.is_empty(),
        "these keep their light now; strike them from KNOWN: {stale:?}"
    );
}

/// The places on a host's mouth wall, and what they keep: a listing,
/// `cargo test -p cabin spill -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read"]
fn on_the_mouth_walls() {
    for host in HOSTS {
        let Some(net) = host.net() else { continue };
        let lamps = fitted(host);
        for (name, p) in places(net).into_iter().filter(|(_, p)| on_the_mouth(*p)) {
            let before: f32 = lamps.iter().map(|(_, l, _)| lux(l, all_round(l), p)).sum();
            let after: f32 = lamps.iter().map(|(_, l, f)| lux(l, *f, p)).sum();
            println!("{host:?}: {name} at {p:.2} keeps {after:.0} of {before:.0} lx");
        }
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

/// The dev listing: `cargo test -p cabin spill -- --ignored --nocapture`:
/// the most light each host lamp puts anywhere on the ship, docked either
/// side, all round and as drawn.
#[test]
#[ignore = "a listing to read"]
fn spilling() {
    let ship = ship_points();
    let mut all = Vec::new();
    for host in HOSTS {
        for (kind, lamp, fit) in fitted(host) {
            let most = |fit: Fit| {
                ship.iter()
                    .map(|p| lux(&lamp, fit, *p))
                    .fold(0.0_f32, f32::max)
            };
            let (before, after) = (most(all_round(&lamp)), most(fit));
            let mut line = String::new();
            let _ = write!(
                line,
                "{host:?} {kind} @ {:.2} {:.0} lm r {:.1}: {before:.0} lx on the ship all round, \
                 {after:.0} as drawn ({fit:?})",
                lamp.at, lamp.lumens, lamp.range
            );
            all.push((before, line));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, line) in all {
        println!("{line}");
    }
}
