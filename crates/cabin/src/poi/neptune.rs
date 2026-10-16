//! **Neptune** — the Sounding (docs/HOSTS.md). Its net, and the plan of
//! it, is `space_trucking::sim::hosts::neptune`.
//!
//! Neptune's moons have had chunks knocked out of them (docs/cargo.md), and
//! under the ice of one of them is brine. The Sounding is a dredge house
//! bolted over a hole cut down to it: what comes up the wire is metal
//! nodules (smelted into ingots in the cellar), the moon's own stone (cut
//! into slabs where it lands), and salt (boiled out of what drips off
//! both). What it wants is what a crew working the dark cannot make —
//! food, tools, and above all light (docs/ECONOMY.md, 4.2).
//!
//! The previous pass made Neptune a fishery with a moon pool in the deck
//! and a wire running out of it into the ceiling; that holds, and grew:
//!
//! - **The hall** is a deep-blue hull two modules tall (the Sci-Fi Space
//!   kit, nobody else's walls), lit the way a trawler is lit: big caged
//!   lanterns on long drops, cyan strips down both flanks, and warm pools
//!   where the work is. Windows to space in either flank over the pool,
//!   and a great one over the winch deck at the far end.
//! - **The moon pool** is the middle of the place: a square of black
//!   water lit from below, railed all round, with floats bobbing in it
//!   and the wire standing up out of it to a sheave under the roof. On the
//!   wire hangs **the bathysphere** — a mooring float the size of a bell
//!   with a washing machine's door bolted on for a port.
//! - **The racks** down the port side, under strip lights, are the goods;
//!   **the weighmaster's booth** to starboard, a plank counter under a
//!   canvas awning, takes the offer and strikes the deal.
//! - **The net loft**, port of the pool: nets drying overhead, an anchor,
//!   barrels, and a gantry hung with the catch — the strange blue things
//!   the brine sends up with the nodules, which nobody here will sell.
//! - **The cellar**, under the winch deck: the smelter and its moulds,
//!   a chunk of moon half cut into slabs, salt in sacks, and the cellar's
//!   own goods along its back wall and hung from its deckhead.
//! - **The winch deck**, up the stair: the ship's wheel that winds the
//!   wire, the foghorn, the great window, and **the pier** that runs out
//!   over the pool so you can look straight down the wire.
//!
//! Its toys: let the lanterns down (three more drop out of the dark over
//! the floor), light the deep lamps (the pool blazes), send the bell down
//! (it sinks to its port in the water), fire the smelter (the mould runs
//! with metal); and press the winch, the foghorn (the catch jumps on its
//! strings), and the weighmaster's scale.
//!
//! Everything is in Neptune's frame, in metres: the mouth at the origin,
//! the depth to −Z, port at −X. Built once, at run time.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::*;

use space_trucking::sim::hosts::neptune::{
    BELL_DOWN, CRUCIBLE, DEEP_LAMPS, FOGHORN, LANTERNS, SCALE, WINCH,
};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

// ---- The plan, in metres (the net's cells × 0.625) ----

/// The hall's half-width.
const HX: f32 = 7.5;
/// The far wall.
const FAR: f32 = -25.0;
/// The roof.
const ROOF: f32 = 10.0;
/// The winch deck, and its fore edge.
const DECK: f32 = 3.0;
const DECK_Z: f32 = -18.75;
/// The moon pool: x −2.5..2.5, z −10..−15, and its middle.
const POOL_Z0: f32 = -10.0;
const POOL_Z1: f32 = -15.0;
const POOL_X: f32 = 2.5;
const POOL_MID: f32 = -12.5;
/// The water, down the shaft.
const WATER: f32 = -1.6;
/// The kit's module.
const M: f32 = 5.0;
/// How far a kit wall reaches under its own origin.
const WALL_FOOT: f32 = 1.0;
/// The mouth wall's depth over the kit's (0.22 m of 0.83).
const MOUTH_SQUASH: f32 = 0.265;
/// The sheave the wire runs over, under the roof over the pool.
const SHEAVE: f32 = 9.2;

/// Neptune's look, built once.
pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| Look {
        hides_shell: true,
        hides_fixtures: false,
        lamps: Box::leak(lamps().into_boxed_slice()),
        props: Box::leak(props().into_boxed_slice()),
        switches: Box::leak(switches().into_boxed_slice()),
        flashes: Box::leak(flashes().into_boxed_slice()),
        windows: Box::leak(windows().into_boxed_slice()),
    })
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, Vec3::new(x, y, z))
}

fn leak<T>(items: Vec<T>) -> &'static [T] {
    Box::leak(items.into_boxed_slice())
}

/// The yaw that turns a kit piece's own +X onto `along` (horizontal).
fn yaw_onto(along: Vec3) -> f32 {
    (-along.z).atan2(along.x)
}

fn props() -> Vec<Prop> {
    let mut out = Vec::new();
    fabric(&mut out);
    pool(&mut out);
    deck(&mut out);
    booth(&mut out);
    racks(&mut out);
    nets(&mut out);
    cellar(&mut out);
    rigging(&mut out);
    out
}

/// One run of kit wall, `n` modules from `from` along `along`, its inner
/// face on the line and its thickness outboard; `pick` names each module.
fn wall_run(
    out: &mut Vec<Prop>,
    from: Vec3,
    along: Vec3,
    n: usize,
    pick: impl Fn(usize) -> Option<&'static str>,
) {
    let yaw = yaw_onto(along);
    for i in 0..n {
        if let Some(asset) = pick(i) {
            out.push(Prop::new(asset, from + along * (i as f32 * M)).yaw(yaw));
        }
    }
}

fn fabric(out: &mut Vec<Prop>) {
    // The deck: plate everywhere but the pool's own square.
    for i in 0..3 {
        for j in 0..5 {
            let (x, z) = ((i as f32).mul_add(M, -HX), -(j as f32 + 1.0) * M);
            if i == 1 && j == 2 {
                continue;
            }
            out.push(p("neptune_floor", x, 0.0, z));
        }
    }
    // And a ring of it under the walls' feet, flanks and far end: the
    // walls stand a few millimetres off the deck on a bevelled foot, and
    // the seam showed the void under it.
    for j in 0..6 {
        let z = -(j as f32 + 1.0) * M;
        out.push(p("neptune_floor", -HX - M, 0.0, z));
        out.push(p("neptune_floor", HX, 0.0, z));
    }
    for i in 0..3 {
        out.push(p("neptune_floor", (i as f32).mul_add(M, -HX), 0.0, FAR - M));
    }
    // The walls, two storeys of kit; the upper storey has a window bay
    // on each flank over the pool.
    for storey in 0..2 {
        let y = (storey as f32).mul_add(M, WALL_FOOT);
        wall_run(out, Vec3::new(-HX, y, FAR), Vec3::Z, 5, |i| {
            (storey == 0 || i != 2).then_some(if (i + storey) % 2 == 0 {
                "neptune_wall"
            } else {
                "neptune_wall_vent"
            })
        });
        wall_run(out, Vec3::new(HX, y, 0.0), Vec3::NEG_Z, 5, |i| {
            (storey == 0 || i != 2).then_some(if (i + storey) % 2 == 1 {
                "neptune_wall"
            } else {
                "neptune_wall_strip"
            })
        });
        // The mouth wall: the doorway in the middle module. Its
        // thickness is outboard, which here is toward the docked ship:
        // pressed to a plain wall's 0.22 m, not the kit's 0.83 through
        // the hull and into the airlock.
        for i in [0, 1, 2] {
            if storey == 1 || i != 1 {
                let x = (i as f32).mul_add(M, -HX);
                out.push(p("neptune_wall_vent", x, y, 0.0).stretch(Vec3::new(
                    1.0,
                    1.0,
                    MOUTH_SQUASH,
                )));
            }
        }
        // The far wall: the great window over the deck in the middle.
        wall_run(out, Vec3::new(HX, y, FAR), Vec3::NEG_X, 3, |i| {
            (storey == 0 || i != 1).then_some(if storey == 0 {
                "neptune_wall"
            } else {
                "neptune_wall_strip"
            })
        });
    }
    // The frame's opening starts at its own origin: stood on the deck
    // (not on the walls' foot, which left a metre of sill across the way
    // in) and drawn up to meet the storey over it.
    // Pressed thin like the wall it is set in: the kit's frame stands
    // 0.7 m proud of either face.
    out.push(p("neptune_mouth", -2.5, 0.0, 0.0).stretch(Vec3::new(1.0, 1.19, 0.3)));
    // The frame's opening is two modules wide and the airlock one: either
    // side of it, and over it, the ship's own hull showed through, its
    // porthole a black pane beside the door. Plate of the mouth wall's
    // own, set in the frame's opening to the airlock's frame and over its
    // head, so the door reads as a hatch let into the Sounding's wall.
    let infill = |x: f32, y: f32, w: f32, h: f32| {
        p("neptune_wall", x, y + WALL_FOOT * h / M, 0.0).stretch(Vec3::new(
            w / M,
            h / M,
            MOUTH_SQUASH,
        ))
    };
    out.push(infill(-2.5, 0.0, 1.0, 5.0));
    out.push(infill(1.5, 0.0, 1.0, 5.0));
    out.push(infill(-1.5, 3.0, 3.0, 2.0));
    course(out);
    // The roof.
    for i in 0..3 {
        for j in 0..5 {
            out.push(p(
                "neptune_ceiling",
                (i as f32).mul_add(M, -HX),
                ROOF - 3.49,
                -(j as f32 + 1.0) * M,
            ));
        }
    }
    // Pillars at the module joints of either flank; the pair at the
    // mouth stood back so they end flush with the mouth wall's face.
    for k in 0..6 {
        let z = if k == 0 { -0.5 } else { -(k as f32) * M };
        for (x, yaw) in [(-HX, -FRAC_PI_2), (HX, FRAC_PI_2)] {
            for storey in 0..2 {
                out.push(
                    p(
                        "neptune_pillar",
                        x,
                        (storey as f32).mul_add(M, WALL_FOOT),
                        z,
                    )
                    .yaw(yaw),
                );
            }
        }
    }
}

/// A course of plate over the second storey, all round: the roof's
/// panels are bevelled at their edges, and where they met the walls'
/// tops a ragged slot of the void ran round the whole hall.
fn course(out: &mut Vec<Prop>) {
    let top = 2.0 * M;
    let plate = |at: Vec3, yaw: f32, squash: f32| {
        Prop::new("neptune_wall", at + Vec3::Y * (top + 0.3))
            .yaw(yaw)
            .stretch(Vec3::new(1.0, 0.3, squash))
    };
    for i in 0..5 {
        let z = -(i as f32) * M;
        out.push(plate(
            Vec3::new(-HX, 0.0, (i as f32).mul_add(M, FAR)),
            yaw_onto(Vec3::Z),
            1.0,
        ));
        out.push(plate(Vec3::new(HX, 0.0, z), yaw_onto(Vec3::NEG_Z), 1.0));
    }
    for i in 0..3 {
        let x = (i as f32).mul_add(M, -HX);
        out.push(plate(Vec3::new(x, 0.0, 0.0), 0.0, MOUTH_SQUASH));
        out.push(plate(
            Vec3::new((i as f32).mul_add(-M, HX), 0.0, FAR),
            yaw_onto(Vec3::NEG_X),
            1.0,
        ));
    }
}

fn pool(out: &mut Vec<Prop>) {
    // The shaft's four walls, going down to the water and past it.
    let y = -M + WALL_FOOT;
    wall_run(out, Vec3::new(-POOL_X, y, POOL_Z1), Vec3::Z, 1, |_| {
        Some("neptune_wall_strip")
    });
    wall_run(out, Vec3::new(POOL_X, y, POOL_Z0), Vec3::NEG_Z, 1, |_| {
        Some("neptune_wall_strip")
    });
    wall_run(out, Vec3::new(-POOL_X, y, POOL_Z0), Vec3::X, 1, |_| {
        Some("neptune_wall_strip")
    });
    wall_run(out, Vec3::new(POOL_X, y, POOL_Z1), Vec3::NEG_X, 1, |_| {
        Some("neptune_wall_strip")
    });
    // The water.
    out.push(p("mars_water_plane", -POOL_X, WATER, POOL_Z1));
    // The rail round all four edges, just over the drop.
    for (from, along) in [
        (Vec3::new(-POOL_X, 0.0, POOL_Z0 - 0.08), Vec3::X),
        (Vec3::new(-POOL_X + 0.08, 0.0, POOL_Z1), Vec3::Z),
        (Vec3::new(POOL_X - 0.08, 0.0, POOL_Z0), Vec3::NEG_Z),
        (Vec3::new(POOL_X, 0.0, POOL_Z1 + 0.08), Vec3::NEG_X),
    ] {
        let yaw = yaw_onto(along);
        for k in 0..2 {
            out.push(Prop::new("sm_bld_railing_01", from + along * (k as f32 * 2.5)).yaw(yaw));
        }
    }
    // Floats bobbing on the water.
    for (x, z, yaw) in [(-1.6, -11.0, 0.3), (1.4, -14.1, 1.9), (1.8, -10.8, 4.0)] {
        out.push(p("neptune_buoy", x, WATER + 0.3, z).yaw(yaw).scale(0.6));
    }
    // Strip lights round the shaft, under the lip, shining into it. A
    // strip's back is its origin (its own +Y turned to face the way it
    // shines), so each stands on the shaft's wall; set 0.12 m in, they
    // hung that far off it on nothing.
    for (at, facing) in [
        (Vec3::new(0.0, -0.5, POOL_Z0), Vec3::NEG_Z),
        (Vec3::new(0.0, -0.5, POOL_Z1), Vec3::Z),
        (Vec3::new(-POOL_X, -0.5, POOL_MID), Vec3::X),
        (Vec3::new(POOL_X, -0.5, POOL_MID), Vec3::NEG_X),
    ] {
        out.push(strip("neptune_strip_cyan", at, facing).scale(2.0));
    }
}

/// A strip light on a wall at `at`, its glow facing `facing`, its length
/// along the wall.
fn strip(asset: &'static str, at: Vec3, facing: Vec3) -> Prop {
    Prop::new(asset, at)
        .tilt(Quat::from_rotation_z(-FRAC_PI_2))
        .yaw(yaw_onto(facing))
}

fn deck(out: &mut Vec<Prop>) {
    // The winch deck: grating on top.
    for i in 0..6 {
        for j in 0..3 {
            let (x, z) = ((i as f32).mul_add(2.5, -HX), (j as f32).mul_add(2.5, FAR));
            out.push(p("neptune_grate", x, DECK, z));
        }
    }
    // Its fore edge: rails, either side of the pier and the stair head.
    for x in [-HX, -5.0, 1.25] {
        out.push(
            p("neptune_rail", x + 0.3, DECK, DECK_Z + 0.2)
                .yaw(-FRAC_PI_2)
                .scale(1.0),
        );
    }
    // The pillars it stands on, and strip lights under its lip.
    for x in [-5.0, -1.25, 1.25, 4.6] {
        out.push(p("sm_prop_industrialwalkway_beam_01", x, 0.0, DECK_Z - 0.3).scale(1.06));
    }
    for x in [-6.0, -3.2, 3.1] {
        out.push(
            p("neptune_strip_white", x, DECK - 0.22, DECK_Z - 0.3)
                .tilt(Quat::from_rotation_x(PI))
                .yaw(FRAC_PI_2),
        );
    }
    // The stair up the starboard side.
    let s = 1.031;
    out.push(
        p(
            "sm_bld_walkway_stairs_01",
            5.0,
            0.29f32.mul_add(-s, DECK),
            DECK_Z - 0.31,
        )
        .scale(s),
    );
    // The pier, out over the pool, with its rope rails. Drawn a twentieth
    // longer than the mesh, so its planks reach the walk's own end
    // (z −13.75): at life size they stopped twenty centimetres short,
    // and a body walked out onto air.
    out.push(
        p("neptune_pier", 0.0, DECK + 0.02, DECK_Z + 0.1)
            .yaw(PI)
            .scale(0.62)
            .stretch(Vec3::new(1.0, 1.0, 1.05)),
    );
    for x in [-0.7, 0.7] {
        // Butted end to end (each is 2.39 m), not one post over another.
        out.push(p("neptune_rope_rail", x, DECK, -15.31).scale(0.9));
        out.push(p("neptune_rope_rail", x, DECK, -17.7).scale(0.9));
    }
    // The winch: a ship's wheel on its A-frame, the drum behind it. (The
    // drum is the press's, which jolts it, and stands with the press: it
    // stood here as well, two drums in one place.)
    out.push(p("neptune_wheel", 0.0, DECK, -22.6).yaw(FRAC_PI_2));
    // The foghorn, at the port end of the deck, aimed down the hall.
    out.push(p("neptune_horn", -5.4, DECK, -22.8).scale(0.55));
    // Coils, a bucket, a stool.
    out.push(p("hose_coil_saturn", 3.8, DECK, -23.6));
    // At the size the press's bucket is: as bought it is a tub, 0.59 m
    // across.
    out.push(p("neptune_bucket", 2.9, DECK, -20.0).scale(0.7));
    out.push(p("neptune_barrel", -2.8, DECK, -24.0));
    out.push(p("neptune_barrel", -3.7, DECK, -24.2).yaw(1.0));
}

fn booth(out: &mut Vec<Prop>) {
    // The weighmaster's booth: a canvas awning over a plank counter.
    for z in [-3.9, -7.3] {
        out.push(p("neptune_awning", 6.35, 0.0, z).yaw(FRAC_PI_2));
    }
    // The counter's front stands on the chart's face (x 5), where the
    // scale's and the deal's plates are hung: half a desk further out,
    // both plates' knobs were inside the counter and only their lamps
    // showed through its top.
    for z in [-3.75, -6.25, -8.0] {
        out.push(p("neptune_desk", 5.88, 0.0, z).yaw(FRAC_PI_2).scale(1.2));
    }
    out.push(p("neptune_scrolls", 5.6, 1.02, -7.6).yaw(0.4));
    // Hung under the near stall's awning, at its eave: it hung in the
    // gap between two awnings, from nothing.
    out.push(p("neptune_lantern", 6.3, 2.15, -5.0).scale(0.16));
    out.push(p("cargo_metal_ingots_1", 5.6, 1.02, -4.6).scale(0.6));
    out.push(p("neptune_barrel", 7.0, 0.0, -2.4));
    out.push(p("neptune_barrel", 6.9, 0.0, -9.1).yaw(0.5));
}

fn racks(out: &mut Vec<Prop>) {
    // The offer square, framed in pale deck lights: the pearl band round
    // the deep, where the weighmaster looks. Its fourth side is the
    // counter.
    for k in 0..3 {
        let z = (k as f32).mul_add(-1.25, -3.75);
        out.push(p("neptune_strip_white", 1.12, 0.0, z));
    }
    for k in 0..3 {
        let x = (k as f32).mul_add(1.25, 1.875);
        for z in [-3.0, -7.0] {
            out.push(p("neptune_strip_white", x, 0.0, z).yaw(FRAC_PI_2));
        }
    }
    // And the racks' foot, the same.
    for k in 0..7 {
        let z = (k as f32).mul_add(-1.25, -1.875);
        out.push(p("neptune_strip_white", -6.1, 0.0, z));
    }
    // Dive suits on hooks by the door, their backs (0.12 m behind their
    // origins) on the mouth's plate. They hung one behind the other in
    // the open floor, two-thirds of a metre off any wall. They hang to
    // port of the lanterns' switch (x −3.7..−3.2 on the same plate),
    // which the nearer one covered when first hung there.
    for x in [-4.25, -4.95] {
        out.push(p("sm_prop_space_suit_01", x, 0.35, -0.125).yaw(PI));
    }
    // Stock past the racks' ends: ingot pallets and slab piles.
    out.push(p("sm_prop_pallet_01", -6.5, 0.0, -11.3));
    out.push(p("cargo_metal_ingots_2", -6.5, 0.24, -11.3));
    out.push(p("cargo_stone_slabs_2", -4.4, 0.0, -2.2).yaw(0.3));
    out.push(
        p("cargo_stone_slabs_2", -4.6, 1.05, -2.3)
            .yaw(0.1)
            .scale(0.8),
    );
    // A hand cart of salt left where it stopped.
    out.push(p("sm_prop_cart_01", -3.6, 0.029, -6.8).yaw(0.5));
    out.push(p("cargo_salt_2", -3.5, 0.45, -6.6).yaw(0.5));
    out.push(p("cargo_salt_1", -3.3, 0.66, -7.3).yaw(0.2));
    // Crates by the door, starboard.
    out.push(p("sm_prop_crate_01", 4.3, 0.0, -0.9).yaw(0.2));
    out.push(p("sm_prop_crate_01", 3.6, 0.0, -1.1).yaw(-0.3));
    out.push(p("sm_prop_crate_01", 4.0, 0.82, -1.0).yaw(0.6));
    // The dredge cage, back from the pool with its haul still in it.
    out.push(p("sm_prop_cage_01", 4.6, 0.0, -10.9).yaw(FRAC_PI_2));
    out.push(p("cargo_metal_ingots_1", 4.6, 0.1, -10.6));
    out.push(p("cargo_metal_ingots_1", 4.5, 0.1, -11.3).yaw(0.8));
    out.push(p("hose_coil_saturn", -3.4, 0.0, -9.4));
}

fn nets(out: &mut Vec<Prop>) {
    // Nets slung overhead in the port aisle, drying.
    for z in [-11.0, -15.5] {
        out.push(p("neptune_net", -7.4, 4.2, z).yaw(-FRAC_PI_2).scale(1.0));
    }
    // The gantry with the thing the wire brought up, which nobody has
    // named and nobody will sell.
    out.push(p("neptune_gantry", -5.0, 0.0, -15.2).yaw(FRAC_PI_2));
    out.push(p("neptune_whale", -5.0, 0.0, -15.2).yaw(FRAC_PI_2));
    // Barrels, the anchor, fish on strings.
    out.push(
        p("neptune_anchor", -6.4, 2.75, -11.2)
            .yaw(FRAC_PI_2)
            .scale(0.5),
    );
    out.push(p("neptune_barrel", -6.8, 0.0, -17.8));
    out.push(p("neptune_barrel", -5.9, 0.0, -18.2).yaw(0.7));
    out.push(p("neptune_barrel", -6.4, 1.04, -18.0).yaw(1.2));
    // The rest of the string: its first two fish are the press's kick,
    // and stand with it (they hung here as well, twice over).
    for (k, z) in [(2_usize, -13.2_f32), (3, -13.8)] {
        let asset = if k % 2 == 0 {
            "neptune_fish_a"
        } else {
            "neptune_fish_b"
        };
        out.push(p(asset, -3.4, 3.4, z).yaw(k as f32));
    }
}

fn cellar(out: &mut Vec<Prop>) {
    // The smelter, starboard under the deck, and its moulds.
    out.push(
        // (Its foot is 0.1 m under its origin at this size, and the
        // mould's 0.04: both stood on the floor, not through it.)
        p("neptune_smelter", 4.8, 0.1, -22.6)
            .yaw(-FRAC_PI_2)
            .scale(0.55),
    );
    out.push(
        p("neptune_mould", 2.3, 0.038, -21.5)
            .yaw(FRAC_PI_2)
            .scale(0.35),
    );
    // Ingots stacked, slabs piled, salt in sacks.
    for (x, z) in [(1.0, -19.6), (1.8, -19.4), (6.6, -19.5)] {
        out.push(p("cargo_metal_ingots_2", x, 0.0, z));
    }
    // A chunk of the moon, hauled up whole, half cut into slabs.
    out.push(p("neptune_moonrock", -3.4, 0.7, -21.0).yaw(0.7).scale(0.5));
    out.push(
        p("cargo_stone_slabs_1", -1.3, 0.0, -20.0)
            .yaw(0.2)
            .scale(0.6),
    );
    out.push(
        p("cargo_stone_slabs_2", -1.0, 0.0, -21.6)
            .yaw(-0.3)
            .scale(0.8),
    );
    for (x, z) in [(-6.6, -19.7), (-6.0, -19.4), (-6.4, -20.3)] {
        out.push(p("cargo_salt_1", x, 0.26, z));
    }
    out.push(p("cargo_salt_2", -5.2, 0.0, -19.6).yaw(0.5));
    // Brine canisters by the bathysphere's tank.
    for (x, z) in [(3.2, -13.6), (3.6, -14.2), (3.1, -14.6)] {
        out.push(p("sm_prop_barrel_01", x, 0.0, z).scale(1.4));
    }
}

/// **The bathysphere**, hung from the wire's hook at height `hook` over
/// the pool's middle: a black mooring float the size of a bell, with a
/// washing machine's door bolted on for a viewing port, facing the mouth.
fn bell(out: &mut Vec<Prop>, hook: f32) {
    const S: f32 = 2.3;
    out.push(p("neptune_buoy", 0.0, hook, POOL_MID).yaw(0.3).scale(S));
    out.push(p("neptune_porthole", 0.0, hook - 1.1, POOL_MID + 0.7).scale(1.5));
    out.push(
        p("neptune_porthole", 0.0, hook - 1.1, POOL_MID - 0.7)
            .yaw(PI)
            .scale(1.5),
    );
}

fn rigging(out: &mut Vec<Prop>) {
    // The wire, from the sheave under the roof down into the pool, and
    // the bathysphere is on its end (`switches`, BELL_DOWN).
    out.push(p("neptune_winch", 0.0, SHEAVE, POOL_MID).scale(2.0));
    // The crossbeams the sheave hangs from.
    for z in [POOL_MID - 0.4, POOL_MID + 0.4] {
        out.push(
            p("neptune_pole", -HX, SHEAVE + 0.4, z)
                .tilt(Quat::from_rotation_z(FRAC_PI_2))
                .scale(1.2),
        );
    }
    // Pipe runs along the roof.
    for x in [-5.5, 5.5] {
        for k in 0..5 {
            out.push(
                p(
                    "sm_prop_pipe_large_bundle_01",
                    x,
                    ROOF - 0.7,
                    (-(k as f32)).mul_add(M, -M),
                )
                .yaw(-FRAC_PI_2),
            );
        }
    }
    // The hall's trawler lanterns, each on its own drop from the roof.
    for (x, z) in [(-4.5, -5.5), (3.0, -4.5), (-4.5, -14.0), (5.2, -12.5)] {
        lantern(out, x, 4.6, z);
    }
    // Strip lights along both flanks, low and high, so the hull reads.
    for k in 0..5 {
        let z = (-(k as f32)).mul_add(M, -2.5);
        for y in [2.9, 7.6] {
            if y > 5.0 && k == 2 {
                continue;
            }
            // Nor the low row where the winch deck runs into the hull: a
            // strip there stood half through its plate.
            if y < 5.0 && z < DECK_Z {
                continue;
            }
            // On the hull plate, as the shaft's are on its wall.
            out.push(strip("neptune_strip_cyan", Vec3::new(-HX, y, z), Vec3::X).scale(2.2));
            out.push(strip("neptune_strip_cyan", Vec3::new(HX, y, z), Vec3::NEG_X).scale(2.2));
        }
    }
}

/// One lantern at `(x, y, z)` (its foot), on a wire to the roof.
fn lantern(out: &mut Vec<Prop>, x: f32, y: f32, z: f32) {
    const S: f32 = 0.4;
    out.push(p("neptune_lantern", x, y, z).scale(S));
    let top = 4.94f32.mul_add(S, y);
    out.push(p("sat_bld_crane_hook_wire_01", x, top, z - 0.3).scale((ROOF - top) / 6.85));
}

fn lamps() -> Vec<Lamp> {
    let warm = Color::srgb(1.0, 0.7, 0.4);
    let candle = Color::srgb(1.0, 0.82, 0.6);
    let cool = Color::srgb(0.7, 0.85, 1.0);
    let deep = Color::srgb(0.3, 0.85, 1.0);
    let ember = Color::srgb(1.0, 0.45, 0.2);
    let night = Color::srgb(0.35, 0.5, 1.0);
    vec![
        // The hall's key, over the offer square, low enough to pool.
        Lamp::new(Vec3::new(1.5, 4.8, -5.5), warm, 1_400_000.0, 16.0),
        // The booth.
        Lamp::new(Vec3::new(6.0, 2.4, -5.6), candle, 300_000.0, 7.0),
        // The racks, near and far.
        Lamp::new(Vec3::new(-5.6, 3.6, -4.0), warm, 900_000.0, 12.0),
        Lamp::new(Vec3::new(-5.6, 3.0, -9.0), cool, 400_000.0, 9.0),
        // The pool, from under the water and from over it.
        Lamp::new(Vec3::new(0.0, WATER + 0.5, POOL_MID), deep, 600_000.0, 10.0),
        Lamp::new(Vec3::new(0.0, 6.5, POOL_MID), cool, 450_000.0, 13.0),
        // The net loft.
        Lamp::new(Vec3::new(-5.0, 3.8, -14.0), warm, 380_000.0, 10.0),
        // The cellar's goods, and the smelter's mouth.
        Lamp::new(Vec3::new(-3.5, 2.5, -22.0), candle, 550_000.0, 11.0),
        Lamp::new(Vec3::new(2.0, 2.5, -23.6), candle, 350_000.0, 9.0),
        Lamp::new(Vec3::new(4.0, 1.4, -21.4), ember, 220_000.0, 8.0),
        // The winch deck.
        Lamp::new(Vec3::new(0.0, 6.8, -22.0), cool, 450_000.0, 12.0),
        // The stair.
        Lamp::new(Vec3::new(5.5, 4.4, -14.0), warm, 250_000.0, 9.0),
        // The deep blue: washes up either flank and over the pool's far
        // side, so the hull reads as the cold it is, not as nothing.
        Lamp::new(Vec3::new(-4.5, 7.0, -5.0), night, 1_300_000.0, 18.0),
        Lamp::new(Vec3::new(4.5, 7.0, -16.0), night, 1_300_000.0, 18.0),
        Lamp::new(Vec3::new(0.0, 8.5, -19.0), night, 900_000.0, 16.0),
        // The mouth.
        Lamp::new(Vec3::new(0.0, 3.2, -1.8), candle, 200_000.0, 8.0),
    ]
}

fn switches() -> Vec<Switch> {
    let warm = Color::srgb(1.0, 0.68, 0.36);
    let deep = Color::srgb(0.25, 0.9, 1.0);
    let ember = Color::srgb(1.0, 0.42, 0.15);
    // The bell: hung over the pool on a short wire, or down in the water
    // on a long one.
    let mut bell_up = vec![p("sat_bld_crane_hook_wire_01", 0.0, 3.0, POOL_MID).scale(0.9)];
    bell(&mut bell_up, 3.0);
    let mut bell_down = vec![
        p("sat_bld_crane_hook_wire_01", 0.0, -0.6, POOL_MID).scale(0.9),
        p("sat_bld_crane_hook_wire_01", 0.0, 5.55, POOL_MID).scale(0.54),
    ];
    bell(&mut bell_down, -0.6);
    vec![
        Switch {
            bit: LANTERNS,
            // Three more lanterns let down on their drops over the floor;
            // put away, they hang dark up under the roof.
            on: leak({
                let mut v = Vec::new();
                for (x, z) in [(-1.8, -2.6), (1.6, -6.8), (-2.2, -8.4)] {
                    lantern(&mut v, x, 3.4, z);
                }
                v
            }),
            off: leak({
                let mut v = Vec::new();
                for (x, z) in [(-1.8, -2.6), (1.6, -6.8), (-2.2, -8.4)] {
                    lantern(&mut v, x, 7.6, z);
                }
                v
            }),
            lamps: leak(vec![
                Lamp::new(Vec3::new(-1.8, 4.2, -2.9), warm, 220_000.0, 8.0),
                Lamp::new(Vec3::new(1.6, 4.2, -7.1), warm, 220_000.0, 8.0),
                Lamp::new(Vec3::new(-2.2, 4.2, -8.7), warm, 220_000.0, 8.0),
            ]),
        },
        Switch {
            bit: DEEP_LAMPS,
            on: &[],
            off: &[],
            lamps: leak(vec![
                Lamp::new(
                    Vec3::new(-1.5, WATER - 0.3, POOL_MID),
                    deep,
                    500_000.0,
                    10.0,
                ),
                Lamp::new(Vec3::new(1.5, WATER - 0.3, POOL_MID), deep, 500_000.0, 10.0),
                Lamp::new(Vec3::new(0.0, 4.0, POOL_MID), deep, 300_000.0, 12.0),
            ]),
        },
        Switch {
            bit: BELL_DOWN,
            on: leak(bell_down),
            off: leak(bell_up),
            lamps: leak(vec![Lamp::new(
                Vec3::new(0.0, WATER + 0.4, POOL_MID),
                deep,
                200_000.0,
                5.0,
            )]),
        },
        Switch {
            bit: CRUCIBLE,
            on: leak(vec![
                p("neptune_mould_metal", 2.3, 0.02, -21.5)
                    .yaw(FRAC_PI_2)
                    .scale(0.35),
            ]),
            off: &[],
            lamps: leak(vec![
                Lamp::new(Vec3::new(4.2, 1.2, -21.0), ember, 400_000.0, 9.0),
                Lamp::new(Vec3::new(2.3, 0.8, -21.5), ember, 150_000.0, 5.0),
            ]),
        },
    ]
}

fn flashes() -> Vec<Flash> {
    let pale = Color::srgb(0.75, 0.9, 1.0);
    let candle = Color::srgb(1.0, 0.82, 0.6);
    vec![
        Flash {
            n: WINCH,
            lamp: Some(Lamp::new(Vec3::new(0.0, 5.0, -21.0), pale, 200_000.0, 8.0)),
            // On the grating: its foot is 0.29 m under its origin at
            // this size (set 0.1 m up, it stood through the deck).
            kick: leak(vec![
                p("neptune_winch", 1.8, DECK + 0.292, -23.8).scale(2.2),
            ]),
            travel: Vec3::new(0.0, 0.3, 0.0),
            secs: 1.2,
        },
        Flash {
            n: FOGHORN,
            lamp: Some(Lamp::new(
                Vec3::new(-5.4, 5.0, -19.0),
                pale,
                900_000.0,
                22.0,
            )),
            kick: leak(vec![
                p("neptune_fish_a", -3.4, 3.4, -12.0),
                p("neptune_fish_b", -3.4, 3.4, -12.6).yaw(1.0),
            ]),
            travel: Vec3::new(0.0, 0.25, 0.0),
            secs: 1.6,
        },
        Flash {
            n: SCALE,
            lamp: Some(Lamp::new(Vec3::new(5.4, 1.8, -3.4), candle, 120_000.0, 4.0)),
            kick: leak(vec![p("neptune_bucket", 5.5, 1.02, -3.4).scale(0.7)]),
            travel: Vec3::new(0.0, -0.12, 0.0),
            secs: 0.7,
        },
    ]
}

/// A pane's height: the upper storey's 5 m bay, and a few centimetres
/// over at the head and the foot, behind the wall and the roof. A pane
/// cut to the bay exactly stood 5 cm out from the wall line while the
/// roof slab stopped on it, so looking up the glass there was a sliver
/// of nothing between the pane's head and the roof's edge.
const PANE_H: f32 = 5.1;

fn windows() -> Vec<Window> {
    vec![
        // The great window over the winch deck.
        Window {
            at: Vec3::new(0.0, 7.5, FAR + 0.05),
            w: 5.0,
            h: PANE_H,
            facing: Vec3::Z,
        },
        // The flank bays over the pool.
        Window {
            at: Vec3::new(-HX - 0.05, 7.5, POOL_MID),
            w: 5.0,
            h: PANE_H,
            facing: Vec3::X,
        },
        Window {
            at: Vec3::new(HX + 0.05, 7.5, POOL_MID),
            w: 5.0,
            h: PANE_H,
            facing: Vec3::NEG_X,
        },
    ]
}

#[cfg(test)]
mod tests {
    use bevy::prelude::Vec3;
    use space_trucking::sim::room::{Host, PORT, Rooms, SHIP};

    use crate::rig::EYE_HEIGHT;
    use crate::room::{Envelope, Placed, charts, frame};

    /// The ship, and Neptune at its port airlock, as the body walks them.
    fn envelope() -> Envelope {
        let net = Host::Neptune.net().expect("Neptune brings a space");
        let neptune = Placed {
            id: PORT,
            host: Some(Host::Neptune),
            net,
            frame: frame(PORT),
            charts: charts(PORT, net),
        };
        let ship = Placed::of(&Rooms::new(), SHIP).expect("the ship");
        Envelope::of(&[ship, neptune])
    }

    /// Walk the body from the airlock through `legs` (plan points in
    /// Neptune's frame), a small step at a time; answers where it got to,
    /// in Neptune's frame.
    fn walk(env: &Envelope, legs: &[(f32, f32)]) -> Vec3 {
        let f = frame(PORT);
        let mut eye = f.transform_point(Vec3::new(0.0, EYE_HEIGHT, 0.6));
        for &(x, z) in legs {
            for _ in 0..4000 {
                let mut d = f.transform_point(Vec3::new(x, 0.0, z)) - eye;
                d.y = 0.0;
                if d.length() < 0.05 {
                    break;
                }
                eye = env.step(eye, eye + d.normalize() * 0.02, EYE_HEIGHT);
            }
        }
        f.to_matrix().inverse().transform_point3(eye)
    }

    fn near(at: Vec3, x: f32, z: f32) -> bool {
        (at.x - x).abs() < 0.2 && (at.z - z).abs() < 0.2
    }

    /// The way from the airlock up the stair and along the winch deck to
    /// the pier's root.
    const UP: [(f32, f32); 5] = [
        (0.0, -1.0),
        (3.6, -9.5),
        (6.25, -14.5),
        (6.25, -20.0),
        (0.0, -20.5),
    ];

    /// From the airlock to the offer square, the racks, the net loft and
    /// the cellar; up the stair onto the winch deck and out along the
    /// pier; and never into the pool.
    #[test]
    fn neptune_is_walkable_from_the_mouth() {
        let env = envelope();
        let at = walk(&env, &[(0.0, -1.0), (3.0, -5.0)]);
        assert!(near(at, 3.0, -5.0), "stopped short of the offer at {at}");
        let at = walk(&env, &[(0.0, -1.0), (-5.8, -6.0)]);
        assert!(near(at, -5.8, -6.0), "stopped short of the racks at {at}");
        let at = walk(&env, &[(0.0, -1.0), (-4.0, -9.0), (-4.5, -16.0)]);
        assert!(near(at, -4.5, -16.0), "stopped short of the nets at {at}");
        let at = walk(
            &env,
            &[(0.0, -1.0), (-4.0, -9.0), (-4.0, -17.0), (-2.0, -23.0)],
        );
        assert!(near(at, -2.0, -23.0), "stopped short of the cellar at {at}");
        assert!(at.y < EYE_HEIGHT + 0.1, "the cellar is on the floor: {at}");
        // The pool: walking straight at it stops at the rail.
        let at = walk(&env, &[(0.0, -1.0), (0.0, -12.5)]);
        assert!(at.z > -10.0, "walked into the moon pool to {at}");
        // The stair, the deck, the pier.
        let mut legs = UP.to_vec();
        legs.push((0.0, -14.2));
        let at = walk(&env, &legs);
        assert!(
            near(at, 0.0, -14.2),
            "stopped short of the pier's end at {at}"
        );
        assert!(
            (at.y - (3.0 + EYE_HEIGHT)).abs() < 0.1,
            "not up on the pier: {at}"
        );
        // And off the pier's end is the drop, which is not a step.
        let mut legs = UP.to_vec();
        legs.push((0.0, -11.0));
        let at = walk(&env, &legs);
        assert!(at.z < -13.6, "walked off the pier into the air at {at}");
    }
}
