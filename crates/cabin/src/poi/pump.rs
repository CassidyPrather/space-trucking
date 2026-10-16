//! **The pump** — the All-Night (docs/HOSTS.md). Its net, and the plan of
//! it, is `space_trucking::sim::hosts::pump`.
//!
//! *Fuel, snacks, flickering sign. Nobody knows who runs it.* The old
//! pump bay was the smallest box in the game, and its design rule was a
//! refusal: nobody is here, so nothing is arranged. The rule stands; the
//! box does not. This is a whole roadside service stop somebody built
//! inside a pressurised hangar on a road nobody drew, and walked away
//! from with every light on:
//!
//! - **The forecourt**: grey asphalt under one green-rimmed canopy, one
//!   island, two old pumps, and the tubes overhead burning the pale
//!   green-white a cheap strip fitting throws — one of them dead. The bin
//!   bay by the airlock, where rubbish goes in as a trade. The air line,
//!   the tyres, the ice chest. A ribbon of window high on the port wall,
//!   with the road going by outside it. Against the shop's glass, the
//!   oil bench: the cans for sale on its lid, a can of every grade under
//!   it for a legend.
//! - **The shop**, behind glass: two walls of fridges humming, the
//!   gondola down the middle with the goods for sale on top at hand
//!   height and a snack rack for its endcap, aisles all round it from the
//!   door, the slush machine, and the booth window with its bell and its
//!   tray and nobody behind it. A lit vending machine outside.
//! - **The restroom**, round the side, its light off until you try it.
//! - **The office**, up the outside stair, whose lamp has never once been
//!   switched off: a desk facing the forecourt, a chair pushed back, the
//!   camera screens dark until somebody switches them on to watch the
//!   crew watching them.
//!
//! Wordless everywhere: the sign is a pump, the shop's windows a cup and
//! a slush, the arrows point. The switches: the sign, the restroom's
//! light, the night shutter over the booth window, the office's screens.
//! The presses: the vending machine drops a can, the dead tube flares
//! when its leg is thumped, the pump's counter spins, and the booth's
//! bell, which nobody answers.
//!
//! Everything is in the pump's frame, in metres: the mouth at the origin,
//! the depth to −Z, port at −X.

// A floor plan reads as `start + i × module`; `mul_add` would hide it.
#![allow(clippy::suboptimal_flops)]

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::{Color, Quat, Vec3};
use space_trucking::sim::hosts::pump::verbs;

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

// ---- The plan, in metres (the net's cells × 0.625) ----

/// The hangar's half-width, the forecourt's depth (the building's face),
/// the hangar's depth, and its roof.
const HX: f32 = 7.5;
const FACE: f32 = -15.0;
const D: f32 = -22.5;
const ROOF: f32 = 7.5;
/// The office's deck (the shop's ceiling) and its ceiling.
const LOFT: f32 = 3.0;
const OFFICE_ROOF: f32 = 6.0;
/// The building's partitions: the shop's starboard wall, the restroom's
/// port wall, the restroom's back.
const SHOP_X: f32 = 2.5;
const LOO_X: f32 = 5.0;
const LOO_Z: f32 = -20.0;
/// The gondola's middle, and the oil bench's.
const GONDOLA_X: f32 = -5.0;
const GONDOLA_Z: f32 = -18.75;
const BENCH_X: f32 = -6.24;
const BENCH_Z: f32 = -14.66;
/// The island's middle.
const ISLAND_X: f32 = -2.5;
const ISLAND_Z: f32 = -8.125;
/// The structural kit's module, and half a wall's thickness.
const M: f32 = 2.5;
const WALL_HALF: f32 = 0.11;
/// The sign's middle, hung under the canopy's nose.
const SIGN_Y: f32 = 3.75;
const SIGN_Z: f32 = -2.0;
/// The canopy's underside, and its nose toward the airlock.
const CANOPY_Y: f32 = 4.6;
const CANOPY_Z0: f32 = -1.25;
/// Where its tubes hang.
const UNDER: f32 = CANOPY_Y - 0.01;

/// The pump's look, built once.
pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| Look {
        hides_shell: true,
        hides_fixtures: false,
        lamps: leak(lamps()),
        props: leak(props()),
        switches: leak(switches()),
        flashes: leak(flashes()),
        windows: leak(windows()),
    })
}

fn leak<T>(v: Vec<T>) -> &'static [T] {
    Box::leak(v.into_boxed_slice())
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, Vec3::new(x, y, z))
}

/// Turned face down: a floor tile hung as a ceiling (its origin is then
/// its +Z edge).
fn over() -> Quat {
    Quat::from_rotation_x(PI)
}

/// Yaws that turn a prop's front (+Z) to face these ways.
const FACE_POS_X: f32 = FRAC_PI_2;
const FACE_NEG_X: f32 = -FRAC_PI_2;
const FACE_NEG_Z: f32 = PI;

fn props() -> Vec<Prop> {
    let mut out = Vec::new();
    ground(&mut out);
    walls(&mut out);
    shop_front(&mut out);
    forecourt(&mut out);
    island(&mut out);
    bin_bay(&mut out);
    shop(&mut out);
    restroom(&mut out);
    office(&mut out);
    out
}

// ---- The fabric ----

/// The forecourt's asphalt, the shop's tiles, the restroom's, the
/// office's carpet, and the ceilings over all of them.
fn ground(out: &mut Vec<Prop>) {
    // The forecourt: 5 m slabs (origin at the −X, −Z corner).
    for x0 in [-HX, -2.5, 2.5] {
        for z0 in [-5.0, -10.0, -15.0] {
            out.push(p("pump_ground", x0, 0.0, z0));
        }
    }
    // The shop (and the stair's foot beside it): 2.5 m tiles.
    for i in 0..5 {
        for z0 in [-17.5, -20.0, D] {
            out.push(p("pump_floor", -HX + i as f32 * M, 0.0, z0));
        }
    }
    // The restroom.
    for z0 in [-17.5, LOO_Z] {
        out.push(p("pump_floor_loo", LOO_X, 0.0, z0));
    }
    // The office's carpet, a storey up, round the stairwell.
    for i in 0..6 {
        let x0 = -HX + i as f32 * M;
        for z0 in [-17.5, -20.0, D] {
            // The stairwell is the fifth column's front two tiles.
            let stairwell = i == 4 && z0 > -20.5;
            if !stairwell {
                out.push(p("earth_carpet", x0, LOFT, z0));
            }
        }
    }
    // The shop's and the restroom's ceilings, under the office; the
    // office's own; the hangar's roof over everything.
    for i in 0..4 {
        for z1 in [FACE, -17.5, -20.0] {
            out.push(p("pump_ceiling", -HX + i as f32 * M, LOFT - 0.01, z1).tilt(over()));
        }
    }
    for z1 in [FACE, -17.5] {
        out.push(p("pump_ceiling", LOO_X, LOFT - 0.01, z1).tilt(over()));
    }
    for i in 0..6 {
        for z1 in [FACE, -17.5, -20.0] {
            out.push(p("pump_ceiling", -HX + i as f32 * M, OFFICE_ROOF, z1).tilt(over()));
        }
    }
    for x0 in [-HX, -2.5, 2.5] {
        for z1 in [0.0, -5.0, -10.0] {
            out.push(p("pump_ground", x0, ROOF, z1).tilt(over()));
        }
    }
}

/// One wall panel at `at` (its bottom corner), running along `along`.
fn panel(out: &mut Vec<Prop>, asset: &'static str, at: Vec3, along: Vec3) {
    let yaw = (-along.z).atan2(along.x);
    out.push(Prop::new(asset, at).yaw(yaw));
}

/// The hangar's walls, three rows of 3 m panels, and the building's.
fn walls(out: &mut Vec<Prop>) {
    let rows = [0.0, 3.0, 6.0];
    // The mouth, laid from outside the port wall so the doorway is
    // centred: whole panels in the middle, and at either end only the
    // part of one that reaches the flank walls' outer faces — a whole
    // one stood a metre past them, out through the hull.
    let edge = HX + 2.0 * WALL_HALF;
    for i in 0..7 {
        let x0 = -8.75 + i as f32 * M;
        let (lo, hi) = (x0.max(-edge), (x0 + M).min(edge));
        for (r, &y) in rows.iter().enumerate() {
            if i == 3 && r == 0 {
                continue;
            }
            out.push(
                Prop::new("pump_wall", Vec3::new(lo, y, WALL_HALF)).stretch(Vec3::new(
                    (hi - lo) / M,
                    1.0,
                    1.0,
                )),
            );
        }
    }
    // Port, the whole depth (along −Z), with the ribbon window in its
    // middle storey over the forecourt (z −2.5..−12.5).
    for j in 0..9 {
        let z0 = -(j as f32) * M;
        for (r, &y) in rows.iter().enumerate() {
            if r == 1 && (1..=4).contains(&j) {
                continue;
            }
            panel(
                out,
                "pump_wall",
                Vec3::new(-HX - WALL_HALF, y, z0),
                -Vec3::Z,
            );
        }
    }
    // Starboard, the whole depth.
    for j in 0..9 {
        let z0 = -(j as f32) * M;
        for &y in &rows {
            panel(out, "pump_wall", Vec3::new(HX + WALL_HALF, y, z0), -Vec3::Z);
        }
    }
    // The back, from starboard: the office's window in its middle storey.
    for i in 0..6 {
        let x0 = HX - i as f32 * M;
        for (r, &y) in rows.iter().enumerate() {
            if r == 1 && i == 2 {
                continue;
            }
            panel(out, "pump_wall", Vec3::new(x0, y, D - WALL_HALF), -Vec3::X);
        }
    }
    // The office's window out of the back, framed.
    for y in [0.08, 1.5, 2.9] {
        rail(out, 0.0, LOFT + y, D + 0.1);
    }
    for x in [0.0, 1.25, 2.5] {
        mullion(out, x, LOFT, D + 0.1);
    }
    // The building's face, over the shop's glass: the office's windows
    // onto the forecourt, the wall over the stair and the restroom, and
    // the band up to the roof.
    for i in 0..6 {
        let x0 = -HX + i as f32 * M;
        if i < 4 {
            for y in [0.08, 0.95] {
                rail(out, x0, LOFT + y, FACE);
            }
            rail(out, x0, OFFICE_ROOF - 0.12, FACE);
            mullion(out, x0, LOFT, FACE);
        } else {
            panel(out, "pump_wall", Vec3::new(x0, LOFT, FACE), Vec3::X);
        }
        panel(out, "pump_wall", Vec3::new(x0, OFFICE_ROOF, FACE), Vec3::X);
    }
    mullion(out, 2.5, LOFT, FACE);
    // The restroom's front, its doorway (x 5..6.25) and its pictograms.
    // One quarter panel over the doorway, stretched to its 1.25 m: two
    // side by side at a 0.31 m pitch fought over the overlap.
    out.push(
        p("pump_wall_quarter", LOO_X, 1.875, FACE)
            .scale(0.75)
            .stretch(Vec3::new(4.0 / 3.0, 1.0, 1.0)),
    );
    panel(out, "pump_wall_narrow", Vec3::new(6.25, 0.0, FACE), Vec3::X);
    out.push(p("pump_loo_sign", 6.9, 2.35, FACE + 0.62).yaw(FACE_POS_X));
    out.push(p("pump_loo_man", 7.1, 1.4, FACE + 0.02).scale(1.8));
    // The gas can over the oil bench, on the glass.
    out.push(p("pump_icon_can", BENCH_X, 2.65, FACE + 0.1).scale(2.0));
    // The shop's starboard wall (the stair's port side), the restroom's
    // port wall and its back.
    for z0 in [FACE, -17.5, -20.0] {
        panel(out, "pump_wall", Vec3::new(SHOP_X, 0.0, z0), -Vec3::Z);
    }
    for z0 in [FACE, -17.5] {
        panel(out, "pump_wall", Vec3::new(LOO_X, 0.0, z0), -Vec3::Z);
    }
    panel(out, "pump_wall", Vec3::new(LOO_X, 0.0, LOO_Z), Vec3::X);
}

/// The shop's glass front, x −7.5..2.5: a kick wall, mullions and a
/// header, the booth window in it, and the door.
fn shop_front(out: &mut Vec<Prop>) {
    let z = FACE;
    // The booth window, x −5..−2.5, its tray toward the forecourt.
    panel(out, "pump_booth", Vec3::new(-5.0, 0.0, z), Vec3::X);
    // The glass either side of it and over the door: rails and
    // mullions.
    for x0 in [-HX, 0.0] {
        for y in [0.08, 0.55, 1.1] {
            rail(out, x0, y, z);
        }
    }
    for x0 in [-HX, -2.5, 0.0] {
        rail(out, x0, 2.45, z);
        rail(out, x0, 2.9, z);
    }
    for x in [-7.5, -6.25, -5.0, -2.5, -1.875, -0.625, 0.0, 1.25, 2.5] {
        mullion(out, x, 0.0, z);
    }
    // The vending machine's coin plate is on the glass to port of the
    // machine, between two rails; a bar of its own carries it, or it
    // hangs on nothing (`crate::plates`).
    mullion(out, 0.3125, 0.0, z);
    // A cup and a slush in the windows, facing out.
    out.push(p("pump_icon_cup", -6.25, 1.75, z + 0.05).scale(2.5));
    out.push(p("pump_icon_slush", 1.25, 1.75, z + 0.05).scale(2.5));
}

/// A glazing bar along +X from `x0`, 2.5 m, at height `y` in the plane
/// `z`.
fn rail(out: &mut Vec<Prop>, x0: f32, y: f32, z: f32) {
    out.push(
        p("pump_mullion", x0, y, z - 0.045)
            .tilt(Quat::from_rotation_z(-FRAC_PI_2))
            .scale(0.833),
    );
}

/// A glazing bar up from `y`, 3 m, at `x` in the plane `z`.
fn mullion(out: &mut Vec<Prop>, x: f32, y: f32, z: f32) {
    out.push(p("pump_mullion", x + 0.055, y, z - 0.055));
}

// ---- The forecourt ----

fn forecourt(out: &mut Vec<Prop>) {
    // The air line by the port wall, its tyres stacked beside it.
    out.push(p("pump_compressor", -HX + 0.45, 0.0, -2.2).yaw(FACE_POS_X));
    // (A stack's foot is 0.021 m under its origin.)
    out.push(p("pump_tyres", -HX + 0.55, 0.021, -3.6));
    out.push(p("pump_tyres", -HX + 0.55, 0.941, -3.6).yaw(0.6));
    out.push(p("pump_tyres", -HX + 0.6, 0.021, -4.5).yaw(1.1));
    // The ice chest under the ribbon window.
    out.push(p("pump_freezer", -HX + 0.8, 0.0, -9.5).yaw(FACE_POS_X));
    oil_bench(out);
    // Cones, where somebody left them.
    out.push(p("pump_cone", -4.6, 0.0, -2.6));
    out.push(p("pump_cone", 4.2, 0.0, -12.8));
    // The vending machine to starboard of the shop's door, lit, and the
    // goods in it.
    out.push(p("pump_vend", 1.75, 0.0, FACE + 0.4));
    out.push(p("pump_vend_goods", 1.75, 0.0, FACE + 0.4));
    // A bin by the door.
    out.push(p("pump_bin", -2.25, 0.0, FACE + 0.4));
    // An arrow round the side to the restroom, and one up the stair.
    out.push(
        p("pump_icon_arrow", 4.95, 2.4, FACE + 0.15)
            .yaw(0.0)
            .scale(2.0),
    );
    // A bench by the stair's foot, for waiting for nobody.
    out.push(p("pump_bench", HX - 0.45, 0.0, -12.9).yaw(FACE_NEG_X));
    // Drains, and the litter the air handlers push about.
    out.push(p("pump_drain", 1.5, 0.0, -4.2));
    out.push(p("pump_drain", -5.6, 0.0, -12.2));
    for (x, z, r) in [
        (0.8, -2.2, 0.3),
        (-4.9, -6.4, 2.0),
        (3.6, -11.6, 1.1),
        (5.9, -14.2, 2.6),
    ] {
        // The litter's underside is 0.017 m over its origin: laid on
        // the slab, not a finger's width over it.
        out.push(p("pump_litter", x, -0.017, z).yaw(r));
    }
    // On its side, it lies on its flank (0.062 m off its axis), not half
    // a can deep in the slab.
    out.push(p("pump_litter_can", -0.6, 0.062, -12.4).tilt(Quat::from_rotation_z(FRAC_PI_2)));
    out.push(p("pump_litter_can", 5.2, 0.0, -2.9).yaw(1.0));
    // The cameras that watch it all for the office.
    // (Their brackets are 0.016 m behind their origins: on the plate.)
    out.push(p("earth_camera", -HX + 0.02, 4.4, -1.2).yaw(FACE_POS_X));
    out.push(p("earth_camera", HX - 0.02, 4.4, -14.0).yaw(FACE_NEG_X));
    out.push(p("earth_camera", -1.25, 2.95, FACE + 0.05));
    // The hangar's ribs, up both walls at every module.
    for j in 1..6 {
        let z = -(j as f32) * M;
        for y in [0.0, 3.0] {
            out.push(p("pump_post", -HX + 0.22, y, z - 0.11));
            out.push(p("pump_post", HX, y, z - 0.11));
        }
    }
    // Plant on the hangar's walls: gauges high up, the sign's fuse box
    // by the airlock, the pump's own orange cabinet in the corner.
    for z in [-3.75, -11.25] {
        out.push(p("pump_panel", HX, 4.6, z).yaw(FACE_NEG_X));
    }
    out.push(p("pump_panel", -HX, 1.7, -13.75).yaw(FACE_POS_X));
    // These two on the mouth's plate: the panel's back is 0.1 m in
    // front of its origin, the fuse box's 0.07 and its foot 0.38 under
    // it, so each is set back onto the wall (and the box down onto the
    // slab) rather than standing off them on nothing.
    out.push(p("pump_panel", 4.4, 4.6, 0.099).yaw(FACE_NEG_Z));
    out.push(p("pump_fusebox", -3.6, 0.384, 0.073).yaw(FACE_NEG_Z));
    out.push(p("pump_utility", HX - 0.5, 0.0, -0.6).yaw(FACE_NEG_X));
    // The hangar's own lamps, high: strip fittings on the roof.
    for x in [-4.5, 4.5] {
        for z in [-3.0, -13.0] {
            out.push(p("pump_tube", x, ROOF - 0.01, z).yaw(FACE_POS_X));
        }
    }
}

/// The island, the canopy over it, the two pumps, and the sign.
fn island(out: &mut Vec<Prop>) {
    out.push(p("pump_island", ISLAND_X, 0.0, ISLAND_Z));
    canopy(out);
    // The second pump (the first is its counter's flash, which jolts it).
    out.push(pump(PUMPS[1]));
    // Stickers over each face's header, a can and a pump, stuck over
    // whatever the last owner painted there. The two overlap, so the pump
    // is stuck a centimetre over the can rather than in its plane.
    for z in PUMPS {
        for (dx, yaw, side) in [(0.47, FACE_POS_X, 1.0), (-0.45, FACE_NEG_X, -1.0)] {
            out.push(
                p("pump_icon_can", ISLAND_X + dx, 2.1, z - 0.1 + 0.15 * side)
                    .yaw(yaw)
                    .scale(1.25),
            );
            out.push(
                p(
                    "pump_icon_pump",
                    ISLAND_X + dx + 0.01 * side,
                    2.1,
                    z - 0.1 - 0.15 * side,
                )
                .yaw(yaw)
                .scale(1.25),
            );
        }
    }
    // The sign, hung from the canopy's nose toward the airlock: a pump,
    // big and wordless.
    out.push(p("pump_icon_pump", ISLAND_X, SIGN_Y, SIGN_Z).scale(3.6));
    // Hung by two stout hangers from its top corners to the canopy's
    // underside: one thin post off its middle read as a sign floating.
    for dx in [-0.5, 0.5] {
        out.push(
            p(
                "pump_post",
                ISLAND_X + dx + 0.06,
                SIGN_Y + 0.65,
                SIGN_Z - 0.06,
            )
            .scale(0.55)
            .stretch(Vec3::new(1.0, 0.15, 1.0)),
        );
    }
    out.push(p("pump_bin", ISLAND_X, 0.1, ISLAND_Z));
    // A hose somebody did not put away, perished on the deck at the
    // island's tail.
    out.push(p("hose_coil_pump", ISLAND_X + 0.3, 0.0, -12.3).yaw(0.7));
    // The tubes under the canopy, along it. The last on the starboard
    // side is dead (the press flares it).
    for x in [ISLAND_X - 1.9, ISLAND_X + 1.9] {
        for z in TUBES {
            out.push(p("pump_tube", x, UNDER, z).yaw(FACE_POS_X));
        }
    }
}

/// The canopy over the island: two legs, a pale panelled underside, a
/// lid, and a fat rim round it.
fn canopy(out: &mut Vec<Prop>) {
    let (x0, x1) = (ISLAND_X - 3.75, ISLAND_X + 3.75);
    let (z0, z1) = (CANOPY_Z0, CANOPY_Z0 - 12.5);
    for z in [-5.9, -10.4] {
        out.push(p("pump_post", ISLAND_X + 0.165, 0.0, z - 0.165).scale(1.5));
    }
    // The island's switches stand on columns. The net hangs them on the
    // island's walls — the tube's on its nose (z −5, x −2.5..−1.875, two
    // cells up), the counter's and the handshake's on its starboard face
    // (x −1.25) beside each pump — and the island's own curb stops short
    // of every one of them, so each plate hung in the air: from the
    // airlock's side a flat tan card on nothing, from the lane a sign
    // standing out beside the pump. A stub of the canopy's own post,
    // broadened to the plate's width and cut off just over it, stands
    // behind each (`crate::plates`).
    out.push(
        p("pump_post", -2.1875 + 0.277, 0.0, -5.0 - 0.326)
            .scale(1.5)
            .stretch(Vec3::new(1.7, 0.418, 1.0)),
    );
    for z in [-6.5625, -9.6875] {
        out.push(
            p("pump_post", -1.25, 0.0, z - 0.277)
                .scale(1.5)
                .stretch(Vec3::new(1.0, 0.297, 1.7)),
        );
    }
    for i in 0..3 {
        let x = x0 + i as f32 * M;
        for j in 0..5 {
            let z = z0 - j as f32 * M;
            out.push(p("pump_ceiling", x, CANOPY_Y, z).tilt(over()));
            out.push(p("pump_ceiling", x, CANOPY_Y + 0.4, z - M));
        }
    }
    // The rim: its long sides (along −Z) and its ends, each an even run
    // of 4 m boards stretched to fit, so no two share a stretch of face.
    let s = 1.6;
    let long = (z0 - z1) / 3.0;
    for k in 0..3 {
        let z = z0 - k as f32 * long;
        for x in [x0, x1] {
            out.push(
                p("pump_fascia", x, CANOPY_Y + 0.08, z)
                    .yaw(FRAC_PI_2)
                    .scale(s)
                    .stretch(Vec3::new(long / 4.0, 1.0, 1.0)),
            );
        }
    }
    let end = (x1 - x0) / 2.0;
    for x in [x0, x0 + end] {
        for z in [z0, z1] {
            out.push(
                p("pump_fascia", x, CANOPY_Y + 0.08, z)
                    .scale(s)
                    .stretch(Vec3::new(end / 4.0, 1.0, 1.0)),
            );
        }
    }
}

/// A pump on the island at `z`, its faces to the lanes.
const fn pump(z: f32) -> Prop {
    p("pump_pump", ISLAND_X, 0.1, z)
}

/// The pumps along the island.
const PUMPS: [f32; 2] = [-6.6, -9.65];
/// The canopy's tubes along it.
const TUBES: [f32; 4] = [-3.2, -6.6, -9.65, -13.0];

/// The bin bay, to starboard of the mouth: dumpsters along the wall, bags
/// beside them, cones round the painted bay.
fn bin_bay(out: &mut Vec<Prop>) {
    out.push(p("pump_dumpster", HX - 0.75, 0.0, -5.6));
    out.push(p("pump_dumpster", HX - 0.75, 0.0, -8.3));
    out.push(p("pump_bags", HX - 0.6, 0.0, -10.2).yaw(0.4));
    // What the bins have had today: a bag, a stack of boxes.
    out.push(p("cargo_trash_bag_2", HX - 0.55, 0.0, -11.3).yaw(1.2));
    out.push(p("cargo_empty_boxes_1", HX - 1.5, 0.0, -10.6).yaw(0.3));
    out.push(p("cargo_empty_boxes_2", HX - 1.45, 0.48, -10.55).yaw(0.5));
    out.push(p("pump_bin", 3.2, 0.0, -1.0));
    out.push(p("pump_bin", 3.2, 0.0, -4.3));
}

// ---- The shop ----

fn shop(out: &mut Vec<Prop>) {
    gondola(out);
    // Two walls of fridges along the back, humming.
    out.push(p("pump_fridges", -5.0, 0.0, D + 0.55));
    out.push(p("pump_fridges", -0.35, 0.0, D + 0.55));
    // A drinks cooler on the starboard wall.
    out.push(p("pump_cooler", SHOP_X - 0.6, 0.0, -18.6).yaw(FACE_NEG_X));
    out.push(p("pump_cooler_drinks", SHOP_X - 0.6, 0.0, -18.6).yaw(FACE_NEG_X));
    // A claw machine in the corner by the glass, lit, full of prizes
    // nobody has ever won.
    out.push(p("pump_claw", 1.55, 0.0, -15.95).yaw(FACE_NEG_Z));
    out.push(p("pump_claw_prizes", 1.55, 0.0, -15.95).yaw(FACE_NEG_Z));
    // An impulse rack at the till's end, facing the door.
    out.push(p("pump_rack", -2.35, 0.0, -16.75).yaw(FACE_POS_X));
    // The counter behind the booth window: the till, the slush machine,
    // and the stool nobody sits on.
    out.push(p("pump_checkout", -3.6, 0.0, -16.1).yaw(FACE_NEG_Z));
    out.push(p("pump_register", -3.3, 1.0, -16.2).yaw(FACE_NEG_Z));
    out.push(p("pump_slushie", -6.6, 0.0, -15.7).yaw(FACE_NEG_Z));
    out.push(p("cargo_chair_1", -4.2, 0.0, -15.75).yaw(0.4));
    // The shop's tubes.
    for x in [-5.5, -1.5] {
        for z in [-16.8, -20.3] {
            out.push(p("pump_tube", x, LOFT - 0.02, z));
        }
    }
}

/// The gondola down the shop's middle (the net's `GONDOLA` deck, x
/// −6.25..−3.75, z −18.125..−19.375): two long display counters back to
/// back, their lids the shelf the goods stand on, and a sloped snack
/// rack for an endcap at the door's end, low enough to see over. The
/// counters stand a centimetre apart, so their backs are not one plane.
fn gondola(out: &mut Vec<Prop>) {
    let (x, z) = (GONDOLA_X, GONDOLA_Z);
    out.push(p("pump_gondola", x, 0.0, z + 0.354));
    out.push(p("pump_gondola", x, 0.0, z - 0.354).yaw(FACE_NEG_Z));
    out.push(p("pump_rack", x + 1.51, 0.0, z).yaw(FACE_POS_X));
}

/// The oil bench outside the shop's glass (the net's `BENCH` deck, x
/// −7.5..−5, z −14.375..−15): a low rack, a can to a bay on its lid, and
/// under it, one small can of each grade in the cargo's own colourways
/// (`wares`) — red petrol, ochre diesel, blue kerosene, olive lube — so
/// the colours are a legend for the cans on top.
fn oil_bench(out: &mut Vec<Prop>) {
    out.push(p("pump_low_rack", BENCH_X, 0.0, BENCH_Z).stretch(Vec3::new(2.48 / 2.9, 1.0, 1.0)));
    let grades: [Option<&'static str>; 4] = [
        None,
        Some("construction_green"),
        Some("construction_orange"),
        Some("construction_grey"),
    ];
    for (k, skin) in grades.into_iter().enumerate() {
        let can = p("jup_jerrycan", -7.1875 + k as f32 * 0.625, 0.07, BENCH_Z).scale(0.6);
        out.push(skin.map_or(can, |skin| can.skin(skin)));
    }
    // Spare oil, stacked at the bench's end against the wall.
    out.push(p("pump_oilcan", -7.3, 0.0, -13.95).yaw(0.3));
    out.push(p("pump_oilcan", -7.25, 0.0, -13.6).yaw(1.2));
}

/// The door to the back, on the shop's port wall (the bell's flash, which
/// twitches it).
const fn back_door() -> Prop {
    p("pump_door", -HX + 0.12, 0.0, -16.5).yaw(FACE_POS_X)
}

// ---- The restroom ----

fn restroom(out: &mut Vec<Prop>) {
    out.push(p("pump_stall", HX, 0.0, LOO_Z));
    out.push(p("pump_sink", LOO_X + 0.12, 0.85, -16.4).yaw(FACE_POS_X));
    out.push(p("pump_bin", LOO_X + 0.4, 0.0, -19.5));
    out.push(p("pump_tube", 6.25, LOFT - 0.02, -17.5).yaw(FACE_POS_X));
}

// ---- The office, up the stair ----

fn office(out: &mut Vec<Prop>) {
    // The stair, up from the forecourt beside the shop.
    let s = 1.031;
    out.push(p("sm_bld_walkway_stairs_01", SHOP_X, LOFT - 0.29 * s, -20.31).scale(s));
    // The stairwell's rails, the second butted to the first (each runs
    // 2.74 m, end posts and all) rather than over its end.
    for x in [SHOP_X, LOO_X] {
        for z0 in [FACE, FACE - 2.75] {
            out.push(p("sm_bld_platform_railing_02", x, LOFT, z0 - 0.1));
        }
    }
    // The desk facing the forecourt through the windows, the chair
    // pushed back from it.
    out.push(p("earth_desk", -3.5, LOFT, -16.2));
    out.push(p("cargo_chair_1", -3.3, LOFT, -17.3).yaw(2.6));
    // The filing cabinets, the couch somebody sleeps on, and a plant
    // nobody waters.
    out.push(p("earth_filing", -HX + 0.35, LOFT, D + 0.4));
    out.push(p("earth_filing", -HX + 0.85, LOFT, D + 0.4));
    out.push(p("cargo_couch_1", 0.8, LOFT, D + 0.6));
    out.push(p("cargo_potted_plant_2", -1.2, LOFT, D + 0.4));
    // A lamp by the couch, a shredder, a toolbox under the desk.
    out.push(p("cargo_floor_lamp_2", 2.2, LOFT, D + 0.45));
    out.push(p("earth_shredder", -2.2, LOFT, -16.0));
    out.push(p("cargo_toolbox_1", -3.9, LOFT, -16.3).yaw(0.4));
    // The cot at the back, made, under the window.
    out.push(p("cargo_bed_1", -6.3, LOFT, -19.6).yaw(FACE_POS_X));
    // The office's tube.
    out.push(p("pump_tube", -3.5, OFFICE_ROOF - 0.01, -18.5));
}

/// Where the camera screens hang on the office's back wall.
/// The lower one overlaps the two above it, so it hangs 3 cm proud of
/// them (the third figure): their faces overlap, but not in one plane.
const SCREENS: [(f32, f32, f32); 3] = [(-4.9, 4.75, 0.0), (-3.2, 4.75, 0.0), (-4.05, 3.95, 0.03)];

/// The camera screens, dark: turned to the wall, as somebody left them.
fn screens_dark() -> Vec<Prop> {
    SCREENS
        .iter()
        .map(|&(x, y, proud)| p("earth_tv", x, y, D + 0.26 + proud).yaw(PI))
        .collect()
}

/// The camera screens lit: the forecourt, from every camera, empty.
fn screens_lit() -> Vec<Prop> {
    SCREENS
        .iter()
        .map(|&(x, y, proud)| p("earth_tv", x, y, D + 0.02 + proud))
        .collect()
}

// ---- Light ----

/// The cheap strip fitting's pale green-white.
const TUBE: Color = Color::srgb(0.84, 1.0, 0.86);
const SHOP: Color = Color::srgb(0.92, 0.97, 1.0);
const CYAN: Color = Color::srgb(0.4, 0.9, 1.0);
const WARM: Color = Color::srgb(1.0, 0.78, 0.5);
const SODIUM: Color = Color::srgb(1.0, 0.62, 0.28);
const SIGN: Color = Color::srgb(1.0, 0.38, 0.16);

fn lamps() -> Vec<Lamp> {
    let l =
        |x: f32, y: f32, z: f32, c: Color, lm: f32, r: f32| Lamp::new(Vec3::new(x, y, z), c, lm, r);
    vec![
        // The canopy's tubes: the forecourt over-lit, the way a forecourt
        // at three in the morning is lit for a camera nobody watches.
        l(0.0, 4.2, -5.0, TUBE, 2_200_000.0, 16.0),
        l(0.0, 4.2, -11.5, TUBE, 1_800_000.0, 16.0),
        // The hangar's high strips, dim: the bin bay and the air line.
        l(4.5, 6.6, -3.0, SODIUM, 700_000.0, 12.0),
        l(-4.5, 6.6, -6.0, SODIUM, 500_000.0, 11.0),
        // The shop, bright and cold behind its glass, and its fridges.
        l(-3.5, 2.6, -18.0, SHOP, 1_100_000.0, 11.0),
        l(-2.5, 1.4, -21.4, CYAN, 350_000.0, 6.0),
        // The shop's light spilling out through its glass.
        l(-3.5, 1.8, -13.2, SHOP, 450_000.0, 8.0),
        // The claw machine's glow through the glass.
        l(1.55, 2.0, -15.4, CYAN, 220_000.0, 4.5),
        // The vending machine's glow on the asphalt.
        l(1.75, 1.4, -14.0, CYAN, 260_000.0, 5.0),
        // The stair, lit from its head.
        l(3.75, 5.6, -18.5, WARM, 300_000.0, 7.0),
        // The office's lamp, which is never off.
        l(-3.5, 5.4, -17.5, WARM, 700_000.0, 9.0),
    ]
}

fn switches() -> Vec<Switch> {
    vec![
        // The sign: the pump over the canopy's front, buzzing on.
        Switch {
            bit: verbs::SIGN,
            on: leak(vec![
                p("pump_tube", ISLAND_X, SIGN_Y + 0.75, SIGN_Z + 0.08),
                p("pump_tube", ISLAND_X, SIGN_Y - 0.75, SIGN_Z + 0.08).tilt(over()),
            ]),
            off: &[],
            lamps: leak(vec![
                Lamp::new(
                    Vec3::new(ISLAND_X, SIGN_Y, SIGN_Z + 0.9),
                    SIGN,
                    1_200_000.0,
                    7.0,
                ),
                Lamp::new(Vec3::new(ISLAND_X, 4.0, -9.0), SIGN, 900_000.0, 14.0),
            ]),
        },
        // The restroom's light.
        Switch {
            bit: verbs::RESTROOM,
            on: &[],
            off: &[],
            lamps: leak(vec![Lamp::new(
                Vec3::new(6.25, 2.5, -17.5),
                TUBE,
                500_000.0,
                6.0,
            )]),
        },
        // The night shutter down over the booth window.
        Switch {
            bit: verbs::SHUTTER,
            on: leak(vec![p("pump_shutter", -5.0, 0.0, FACE + 0.3)]),
            off: &[],
            lamps: &[],
        },
        // The office's screens: the forecourt, from four angles, empty.
        Switch {
            bit: verbs::MONITORS,
            on: leak(screens_lit()),
            off: leak(screens_dark()),
            lamps: leak(vec![Lamp::new(
                Vec3::new(-3.8, 4.6, -21.6),
                CYAN,
                400_000.0,
                6.0,
            )]),
        },
    ]
}

fn flashes() -> Vec<Flash> {
    vec![
        // The vending machine drops a can into its tray.
        Flash {
            n: verbs::VEND,
            lamp: Some(Lamp::new(Vec3::new(1.75, 1.0, -14.2), CYAN, 300_000.0, 4.0)),
            kick: leak(vec![p("pump_can", 1.75, 0.35, FACE + 0.75).yaw(0.3)]),
            travel: Vec3::new(0.0, 0.9, 0.0),
            secs: 0.45,
        },
        // Thump the canopy's leg: the dead tube flares, and dies.
        Flash {
            n: verbs::TUBE,
            lamp: Some(Lamp::new(
                Vec3::new(ISLAND_X + 1.9, 4.3, TUBES[3]),
                TUBE,
                1_600_000.0,
                10.0,
            )),
            kick: &[],
            travel: Vec3::ZERO,
            secs: 0.35,
        },
        // The pump's counter spins: its face lights, the pump shudders.
        Flash {
            n: verbs::COUNTER,
            lamp: Some(Lamp::new(
                Vec3::new(ISLAND_X + 1.0, 1.9, PUMPS[0]),
                SODIUM,
                500_000.0,
                4.0,
            )),
            kick: leak(vec![pump(PUMPS[0])]),
            travel: Vec3::new(0.0, 0.04, 0.0),
            secs: 1.2,
        },
        // The booth's bell: a light in the back, and the back door
        // twitches. Nobody comes.
        Flash {
            n: verbs::BELL,
            lamp: Some(Lamp::new(Vec3::new(-6.8, 1.8, -17.0), WARM, 600_000.0, 5.0)),
            kick: leak(vec![back_door()]),
            travel: Vec3::new(0.12, 0.0, 0.0),
            secs: 1.4,
        },
    ]
}

fn windows() -> Vec<Window> {
    vec![
        // The ribbon window high on the port wall: the road going by.
        Window {
            at: Vec3::new(-HX - 0.02, 4.5, -7.5),
            w: 10.0,
            h: 3.0,
            facing: Vec3::X,
        },
        // The office's window, out of the back.
        Window {
            at: Vec3::new(1.25, 4.5, D - 0.02),
            w: 2.5,
            h: 3.0,
            facing: Vec3::Z,
        },
    ]
}

#[cfg(test)]
mod tests {
    use bevy::prelude::Vec3;
    use space_trucking::sim::room::{Host, Rooms, SHIP, STARBOARD};

    use crate::rig::EYE_HEIGHT;
    use crate::room::{Envelope, Placed, charts, frame};

    /// The ship, and the pump at its starboard airlock, as the body walks
    /// them.
    fn envelope() -> Envelope {
        let net = Host::Pump.net().expect("the pump brings a space");
        let pump = Placed {
            id: STARBOARD,
            host: Some(Host::Pump),
            net,
            frame: frame(STARBOARD),
            charts: charts(STARBOARD, net),
        };
        let ship = Placed::of(&Rooms::new(), SHIP).expect("the ship");
        Envelope::of(&[ship, pump])
    }

    /// Walk the body through `legs` (plan points in the pump's frame), a
    /// small step at a time; answers where it got to, in the pump's frame.
    fn walk(env: &Envelope, from: (f32, f32), legs: &[(f32, f32)]) -> Vec3 {
        let f = frame(STARBOARD);
        let mut eye = f.transform_point(Vec3::new(from.0, EYE_HEIGHT, from.1));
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

    /// From the airlock: to the bin bay, round the island, into the shop
    /// by its door, into the restroom, and up the stair into the office.
    #[test]
    fn the_pump_is_walkable_from_the_mouth() {
        let env = envelope();
        let at = walk(&env, (0.0, 0.6), &[(0.0, -1.0), (5.3, -2.5)]);
        assert!(near(at, 5.3, -2.5), "stopped short of the bin bay at {at}");
        let at = walk(
            &env,
            (0.0, 0.6),
            &[(0.0, -2.0), (-5.5, -4.0), (-5.5, -12.0), (0.0, -12.5)],
        );
        assert!(
            near(at, 0.0, -12.5),
            "stopped short round the island at {at}"
        );
        // In at the door, round the gondola's endcap, down the back aisle
        // along the fridges, up the port aisle and back along the front.
        let at = walk(
            &env,
            (0.0, 0.6),
            &[
                (0.0, -2.0),
                (-1.25, -13.5),
                (-1.25, -16.5),
                (-2.2, -20.2),
                (-6.9, -20.2),
                (-6.9, -17.3),
                (-2.2, -17.3),
            ],
        );
        assert!(near(at, -2.2, -17.3), "stopped short in the shop at {at}");
        // The gondola and the oil bench are solid: walking at them stops
        // a body's breadth short.
        let at = walk(&env, (-5.0, -17.3), &[(-5.0, -20.2)]);
        assert!(at.z > -18.0, "walked through the gondola to {at}");
        let at = walk(&env, (-6.2, -13.0), &[(-6.2, -15.0)]);
        assert!(at.z > -14.3, "walked through the oil bench to {at}");
        let at = walk(
            &env,
            (0.0, 0.6),
            &[(0.0, -2.0), (5.6, -13.5), (5.6, -16.0), (6.0, -18.0)],
        );
        assert!(
            near(at, 6.0, -18.0),
            "stopped short in the restroom at {at}"
        );
        let at = walk(
            &env,
            (0.0, 0.6),
            &[
                (0.0, -2.0),
                (3.75, -13.5),
                (3.75, -15.5),
                (3.75, -21.0),
                (-3.5, -21.0),
            ],
        );
        assert!(near(at, -3.5, -21.0), "stopped short in the office at {at}");
        assert!(
            (at.y - (3.0 + EYE_HEIGHT)).abs() < 0.1,
            "not up in the office: {at}"
        );
    }
}
