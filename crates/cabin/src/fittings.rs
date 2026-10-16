//! **A lamp you can see is a lamp that lights.** A chandelier over the
//! hall, a sconce on the pier between two mirrors, a tube in the
//! ceiling, a flood on its bracket: each is drawn as a light, and the
//! eye takes it for the place the room's light comes from. A fitting
//! with no lamp anywhere near it is a picture of a light hung in a room
//! lit from somewhere else — Venus's side chandeliers and its sconces
//! were exactly that, gold and dark, while the hall's light came out of
//! the air between them.
//!
//! So every fitting a look stands (the ship's and each host's, with each
//! switch's `on` props; a switch's `off` props are the fitting unlit, on
//! purpose) has a lamp of that look within [`REACH`] of its middle: any
//! lamp the look can burn, standing, switched or pressed. That is looser
//! than "a lamp in every bulb" on purpose. A row of tubes is lit by one
//! lamp hung among them, as a stage lights a row of footlights, and a
//! lamp per fitting would cost a light per bulb for nothing the eye can
//! tell apart.
//!
//! What is let off is named: a neon is its own light (its emissive burns
//! at the bloom's level, `glow`), and the fittings in [`KNOWN`] still
//! stand off their lamps, each with how far, until their host's lighting
//! is hung again — a fix strikes it from the list, and a stale entry
//! fails the law.
//!
//! The other way round — a lamp with no fitting — is a listing and not a
//! law: most of a host's lamps are fills, washes in through a window, a
//! pit's glow or a hangar's high light standing where no fitting could
//! be, composed for the room rather than hung from anything
//! (`cargo test -p cabin fittings -- --ignored --nocapture`).

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;

use crate::look::{Lamp, Look};
use crate::prop::Prop;

/// How far a fitting's middle may stand from the nearest lamp, metres: a
/// couple of strides, the spacing of a row of tubes one lamp lights.
const REACH: f32 = 3.0;

/// **Fittings that still stand off their lamps**, by space and asset,
/// each instance by where its middle is (to a decimetre), with why.
/// Every one is a fitting the eye reads as a source and the room's
/// light does not come from. The cure is in the host's own module.
const KNOWN: &[(&str, &str, [f32; 3], &str)] = &[
    // Venus: the arch's two sconces, either side of the mouth. Lit by
    // the door lamp 4.8 m in, and the lamps right at a mouth are the
    // door-light experiment's to hang.
    ("Venus", "venus_sconce", [-4.6, 2.5, -0.1], "by the mouth"),
    ("Venus", "venus_sconce", [4.6, 2.5, -0.1], "by the mouth"),
    // Mars: the dome's high lamp over the port bay, 3.3 m above the
    // bay's own lamp.
    ("Mars", "sm_prop_light_04", [-4.5, 5.2, -5.0], "3.3 m"),
    // Jupiter: the floods along both walls and over the mouth, the
    // service lamps on the pump-room wall and the bulbs strung over the
    // bar. The hall is lit by fills hung in the open air 3 to 5 m off
    // them.
    ("Jupiter", "guild_flood_pair", [-3.0, 6.4, -0.1], "3.5 m"),
    ("Jupiter", "guild_flood_pair", [3.0, 6.4, -0.1], "5.1 m"),
    ("Jupiter", "guild_flood_pair", [-7.4, 8.0, -5.0], "3.7 m"),
    ("Jupiter", "guild_flood_pair", [7.4, 8.0, -5.0], "4.6 m"),
    ("Jupiter", "guild_flood_pair", [-7.4, 8.0, -11.0], "3.1 m"),
    ("Jupiter", "guild_flood_pair", [7.4, 8.0, -11.0], "3.3 m"),
    ("Jupiter", "guild_flood_pair", [-7.4, 8.0, -17.0], "3.5 m"),
    ("Jupiter", "guild_flood_pair", [7.4, 8.0, -17.0], "3.7 m"),
    ("Jupiter", "sm_prop_light_03", [5.2, 2.8, -2.0], "4.2 m"),
    ("Jupiter", "sm_prop_light_03", [5.2, 2.8, -8.9], "3.1 m"),
    ("Jupiter", "sm_prop_light_03", [5.2, 2.8, -11.2], "3.0 m"),
    ("Jupiter", "jup_bulbs", [-3.9, 2.4, -17.1], "3.8 m"),
    ("Jupiter", "jup_bulbs", [4.1, 2.4, -17.1], "3.8 m"),
    // Uranus: the post at the head of the port stair.
    ("Uranus", "uranus_light_post", [-7.5, 6.8, -10.9], "3.5 m"),
    // The Guild: the floods over the floor's far end and two of the
    // pendants over the hangar's lip.
    ("Guild", "guild_flood_pair", [3.3, 4.3, -20.1], "3.2 m"),
    ("Guild", "guild_flood_pair", [6.7, 4.3, -20.1], "4.9 m"),
    ("Guild", "guild_flood_pair", [-1.9, 1.3, -22.6], "3.1 m"),
    ("Guild", "cargo_ceiling_lamp_8", [-4.0, 2.2, -33.5], "4.7 m"),
    ("Guild", "cargo_ceiling_lamp_8", [-2.4, 2.2, -33.5], "3.4 m"),
    // The Hermitage: the candle on the high shelf and the melted ones on
    // the bench by the door. A candle's light is a few lumens; these
    // read as burning by their flame's emissive and nothing more.
    (
        "Hermitage",
        "hermitage_candle_01",
        [-5.6, 3.3, -17.0],
        "3.4 m",
    ),
    (
        "Hermitage",
        "hermitage_candle_melted_group_01",
        [-2.7, 1.0, -6.8],
        "4.4 m",
    ),
    // The pump: the canopy's high tubes, the shop's standing lamp.
    ("Pump", "pump_tube", [-4.5, 7.4, -3.0], "3.1 m"),
    ("Pump", "pump_tube", [-4.5, 7.4, -13.0], "5.0 m"),
    ("Pump", "pump_tube", [4.5, 7.4, -13.0], "5.7 m"),
    ("Pump", "cargo_floor_lamp_2", [2.2, 3.9, -22.1], "4.3 m"),
    // Earth: the office's ceiling tubes nearest the walls, lit by the
    // four big fills hung between the rows.
    ("Earth", "earth_tube", [-10.0, 5.7, -13.0], "3.6 m"),
    ("Earth", "earth_tube", [-5.0, 5.7, -13.0], "3.6 m"),
    ("Earth", "earth_tube", [5.0, 5.7, -13.0], "3.6 m"),
    ("Earth", "earth_tube", [10.0, 5.7, -13.0], "3.6 m"),
    ("Earth", "earth_tube", [10.0, 5.7, -17.0], "4.1 m"),
    ("Earth", "earth_tube", [-10.0, 5.7, -24.0], "4.1 m"),
    ("Earth", "earth_tube", [-5.0, 5.7, -24.0], "3.8 m"),
    ("Earth", "earth_tube", [5.0, 5.7, -24.0], "4.7 m"),
    ("Earth", "earth_tube", [10.0, 5.7, -24.0], "4.1 m"),
];

/// Earth's tower floors below the gallery, seen down the well: a tube in
/// each office on every storey, lit by the three shaft lamps hung down
/// its middle (6 to 10 m off). One entry for the lot rather than thirty.
const BELOW: (&str, &str, f32) = ("Earth", "earth_tube", -0.2);

/// Every lamp a look can burn: standing, each switch's, each press's.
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
        // Named for a light and not one: the airlock's walk-tube.
        && !asset.contains("spacewalk_tube")
}

/// Whether a fitting is its own light: a neon burns at the bloom's level.
fn self_lit(asset: &str) -> bool {
    asset.contains("neon")
}

/// A prop's middle, by its measured box.
fn middle(prop: &Prop) -> Vec3 {
    prop.extent().map_or(prop.at, |(lo, hi)| (lo + hi) * 0.5)
}

/// Every space's name and look: the ship's, then each host's.
fn looks() -> impl Iterator<Item = (String, &'static Look)> {
    std::iter::once(("ship".to_owned(), crate::ship::look())).chain(
        HOSTS
            .iter()
            .map(|&host| (format!("{host:?}"), crate::poi::look(host))),
    )
}

/// The fittings a look stands lit: its own props and each switch's `on`.
fn fittings(look: &Look) -> Vec<Prop> {
    let mut props: Vec<Prop> = look.props.to_vec();
    for switch in look.switches {
        props.extend_from_slice(switch.on);
    }
    props.retain(|prop| fitting(prop.asset));
    props
}

/// The nearest of `lamps` to `at`, metres.
fn nearest(lamps: &[(&str, Lamp)], at: Vec3) -> f32 {
    lamps
        .iter()
        .map(|(_, lamp)| lamp.at.distance(at))
        .fold(f32::INFINITY, f32::min)
}

/// **Every fitting has a lamp.**
#[test]
fn every_fitting_has_a_lamp() {
    let mut found = Vec::new();
    let mut known = vec![false; KNOWN.len()];
    for (space, look) in looks() {
        let lamps = every_lamp(look);
        for prop in fittings(look) {
            if self_lit(prop.asset) {
                continue;
            }
            let at = middle(&prop);
            let d = nearest(&lamps, at);
            if d <= REACH {
                continue;
            }
            if (space.as_str(), prop.asset) == (BELOW.0, BELOW.1) && at.y < BELOW.2 {
                continue;
            }
            if let Some(i) = KNOWN.iter().position(|(s, a, p, _)| {
                *s == space && *a == prop.asset && Vec3::from_array(*p).distance(at) < 0.15
            }) {
                known[i] = true;
                continue;
            }
            found.push(format!(
                "{space}: {} at {at:.2} has no lamp within {REACH} m (nearest {d:.1} m)",
                prop.asset
            ));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    let stale: Vec<_> = KNOWN
        .iter()
        .zip(&known)
        .filter(|(_, hit)| !**hit)
        .map(|(entry, _)| entry)
        .collect();
    assert!(
        stale.is_empty(),
        "these have their lamp now, or moved; strike them from KNOWN: {stale:?}"
    );
}

/// The listing: every fitting and how far its nearest lamp is, and every
/// lamp and how far its nearest fitting is,
/// `cargo test -p cabin fittings -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read"]
fn listing() {
    for (space, look) in looks() {
        let lamps = every_lamp(look);
        let fittings = fittings(look);
        for prop in &fittings {
            let at = middle(prop);
            println!(
                "{space}: fitting {} at {at:.2}, nearest lamp {:.1} m",
                prop.asset,
                nearest(&lamps, at)
            );
        }
        for (kind, lamp) in &lamps {
            let d = fittings
                .iter()
                .map(|prop| middle(prop).distance(lamp.at))
                .fold(f32::INFINITY, f32::min);
            println!(
                "{space}: {kind} at {:.2}, {:.0} lm, nearest fitting {d:.1} m",
                lamp.at, lamp.lumens
            );
        }
    }
}
