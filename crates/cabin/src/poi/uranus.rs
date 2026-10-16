//! **Uranus** — the Tipped Works (docs/HOSTS.md). Its net, and the plan
//! of it, is `space_trucking::sim::hosts::uranus`.
//!
//! Uranus makes the system's cold and cans it: water, salt, the complex
//! chemicals, reactor fuel, the gems that come off its broken moons, the
//! paint that glows (docs/ECONOMY.md 4.2). Its planet lies on its side,
//! and so does the works. It was built as a tower, it fell over with
//! everything bolted in it, and the crew laid a new deck across what had
//! been a wall and went on working. So the hall has two ups:
//!
//! - **The one you stand in**: a pale, bright, cold hall, quilted in blue
//!   insulation and rimed along every low edge, with a frost porch inside
//!   the airlock (pressure suits on hooks, sleds, skis, a snowman somebody
//!   built out of what they scraped off the lock), the cold well sunk into
//!   the port side where the goods are kept, the weigh plate in the middle,
//!   a tank farm under a side gallery, and the foreman's counter and the
//!   canning line under a gallery across the back, whose great window
//!   looks out at the planet.
//! - **The one the station remembers**: the high port wall is the old
//!   floor — deck plates, a desk and a chair and a locker still bolted to
//!   it, standing out sideways into the air over the well. The roof is an
//!   old wall, with a door in it. The starboard wall was the old ceiling,
//!   and its lamps still hang from it, sideways.
//!
//! Its switches: the defroster (the rime melts and the hall goes warm),
//! the gyro (the old lamps swing round to hang the way the crew stands),
//! the storm shutter over the great window, and the cold well's chillers
//! (the well glows cyan). Its presses: the doorbell (the snowman hops),
//! the canning press (it stamps a tin), and the frost horn.
//!
//! Everything is in Uranus's frame, in metres: the mouth at the origin,
//! the depth to −Z, port at −X.

// A floor plan reads as `start + i × module`; `mul_add` would hide it.
#![allow(clippy::suboptimal_flops)]

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::{Color, Quat, Vec3};
use space_trucking::sim::hosts::uranus::verbs;

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

// ---- The plan, in metres (the net's cells × 0.625) ----

/// The hall's half-width, its depth, its roof.
const HX: f32 = 7.5;
const D: f32 = 25.0;
const ROOF: f32 = 7.5;
/// The galleries' deck.
const LOFT: f32 = 3.0;
/// The cold well's floor, and its extent: x −7.5..−2.5, z −7.5..−17.5,
/// its steps from z −5.
const PIT: f32 = -1.25;
const WELL_X: f32 = -2.5;
const WELL_Z0: f32 = -7.5;
const WELL_Z1: f32 = -17.5;
/// The side gallery's inner edge, and where both galleries begin.
const SIDE_X: f32 = 5.0;
const BACK_Z: f32 = -20.0;
/// A small plate's stretch to one cell deep (2.5 m to 0.625 m).
const QUARTER_Z: Vec3 = Vec3::new(1.0, 1.0, 0.25);
/// The structural kit's module, and half a wall's thickness.
const M: f32 = 2.5;
const WALL_HALF: f32 = 0.11;

/// Uranus's look, built once.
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

/// The old station's turn: its up is the hall's +X.
fn tipped() -> Quat {
    Quat::from_rotation_z(-FRAC_PI_2)
}

fn props() -> Vec<Prop> {
    let mut out = Vec::new();
    deck(&mut out);
    walls(&mut out);
    porch(&mut out);
    well(&mut out);
    hall(&mut out);
    tank_farm(&mut out);
    galleries(&mut out);
    back(&mut out);
    old_station(&mut out);
    fittings(&mut out);
    out
}

// ---- The fabric ----

/// The decks, in the works' own pale plate, and the roof.
fn deck(out: &mut Vec<Prop>) {
    // The hall: 5 m plates (origin at the −X, −Z corner, top at the
    // origin). The two starboard columns run the whole depth.
    for x0 in [-2.5, 2.5] {
        for j in 1..=5 {
            out.push(p("uranus_plate_a", x0, 0.0, -5.0 * j as f32));
        }
    }
    // The port column: the porch, the strip behind the well, and under
    // the back gallery.
    out.push(p("uranus_plate_a", -HX, 0.0, -5.0));
    out.push(p("uranus_plate_small", -HX, 0.0, BACK_Z));
    out.push(p("uranus_plate_small", -5.0, 0.0, BACK_Z));
    out.push(p("uranus_plate_a", -HX, 0.0, -D));
    // The well's floor.
    out.push(p("uranus_plate_b", -HX, PIT, -12.5));
    out.push(p("uranus_plate_b", -HX, PIT, WELL_Z1));
    // And under its steps: open frames, which the eye looks through to
    // whatever is below them. Bare, it was a hole they stood over.
    for x0 in [-HX, -5.0] {
        out.push(p("uranus_plate_small", x0, PIT, WELL_Z0));
    }
    // The galleries.
    for x0 in [-HX, -2.5, 2.5] {
        out.push(p("uranus_plate_c", x0, LOFT, -D));
    }
    for z0 in [-11.875, -14.375, -16.875, -19.375] {
        out.push(p("uranus_plate_small", SIDE_X, LOFT, z0));
    }
    // The side gallery's deck runs a cell past its last whole plate, to
    // the back gallery's edge at z −20: a quarter plate floors it, or the
    // corner where the two galleries meet is a slot down into the hall.
    out.push(p("uranus_plate_small", SIDE_X, LOFT, BACK_Z).stretch(QUARTER_Z));
    // The roof, and the galleries' undersides: the same plate, face
    // down (turned over, its origin is its +Z edge).
    let over = Quat::from_rotation_x(PI);
    for x0 in [-HX, -2.5, 2.5] {
        for j in 0..5 {
            out.push(p("uranus_plate_a", x0, ROOF, -5.0 * j as f32).tilt(over));
        }
        out.push(p("uranus_plate_c", x0, LOFT - 0.26, BACK_Z).tilt(over));
    }
    for z1 in [-9.375, -11.875, -14.375, -16.875] {
        out.push(p("uranus_plate_small", SIDE_X, LOFT - 0.26, z1).tilt(over));
    }
    out.push(
        p("uranus_plate_small", SIDE_X, LOFT - 0.26, -19.375)
            .tilt(over)
            .stretch(QUARTER_Z),
    );
}

/// One wall panel at `at` (its bottom corner), running along `along`.
fn panel(out: &mut Vec<Prop>, asset: &'static str, at: Vec3, along: Vec3) {
    let yaw = (-along.z).atan2(along.x);
    out.push(Prop::new(asset, at).yaw(yaw));
}

/// The walls: two storeys of quilted plate and a half one, and the
/// airlock's frame in the mouth.
fn walls(out: &mut Vec<Prop>) {
    let rows: [(&'static str, f32); 3] = [
        ("uranus_wall", 0.0),
        ("uranus_wall", 3.0),
        ("uranus_wall_half", 6.0),
    ];
    // The mouth, from outside the port wall so the doorway is centred.
    for i in 0..7 {
        let x0 = -8.75 + i as f32 * M;
        for (k, &(asset, y)) in rows.iter().enumerate() {
            let asset = if i == 3 && k == 0 {
                "uranus_wall_door"
            } else {
                asset
            };
            panel(out, asset, Vec3::new(x0, y, WALL_HALF), Vec3::X);
        }
    }
    // Starboard, the whole depth (along −Z).
    for j in 0..10 {
        let z0 = -(j as f32) * M;
        for &(asset, y) in &rows {
            // The porch has a window to starboard.
            let asset = if j == 1 && y == 0.0 {
                "sm_bld_base_wall_window_01"
            } else {
                asset
            };
            panel(out, asset, Vec3::new(HX + WALL_HALF, y, z0), -Vec3::Z);
        }
    }
    // The back: the ground storey whole, the upper ones either side of
    // the great window (x −3.75..3.75).
    for i in 0..6 {
        let x0 = HX - i as f32 * M;
        panel(
            out,
            "uranus_wall",
            Vec3::new(x0, 0.0, -D - WALL_HALF),
            -Vec3::X,
        );
    }
    for x0 in [8.75, 6.25, -3.75, -6.25] {
        for &(asset, y) in &rows[1..] {
            panel(out, asset, Vec3::new(x0, y, -D - WALL_HALF), -Vec3::X);
        }
    }
    // Port: the ground storey at the porch and behind the well; the
    // well's own wall from its floor; above the well, the old floor
    // (`old_station`).
    for z0 in [-2.5, -5.0, -20.0, -22.5, -25.0] {
        for &(asset, y) in &rows {
            panel(out, asset, Vec3::new(-HX - WALL_HALF, y, z0), Vec3::Z);
        }
    }
    for z0 in [-17.5, -15.0, -12.5, -10.0, -7.5] {
        panel(
            out,
            "uranus_wall",
            Vec3::new(-HX - WALL_HALF, PIT, z0),
            Vec3::Z,
        );
        // The well's wall stands a storey from the well's floor, so it
        // tops out at 1.75 m, and the old floor laid up the wall over it
        // starts at 2.5 m: between them, three quarters of a metre of
        // nothing, a black slot the whole length of the well that the
        // porch looked straight into. A half panel closes it, set a
        // centimetre behind the wall it overlaps so the two faces never
        // share a plane.
        panel(
            out,
            "uranus_wall_half",
            Vec3::new(-HX - WALL_HALF - 0.01, PIT + 2.5, z0),
            Vec3::Z,
        );
    }
    // The well's retaining walls, deck high, facing in.
    for z0 in [WELL_Z1, -15.0, -12.5, -10.0] {
        panel(
            out,
            "uranus_wall_half",
            Vec3::new(WELL_X + WALL_HALF, PIT - 0.26, z0),
            Vec3::Z,
        );
    }
    for x0 in [WELL_X, -5.0] {
        panel(
            out,
            "uranus_wall_half",
            Vec3::new(x0, PIT - 0.26, WELL_Z1 - WALL_HALF),
            -Vec3::X,
        );
    }
    // Beside the steps, and behind them under the porch's edge: their
    // risers are open, and the eye looks through them to the well's
    // near wall, which bare was the void under the porch.
    panel(
        out,
        "uranus_wall_half",
        Vec3::new(WELL_X + WALL_HALF, PIT - 0.26, WELL_Z0),
        Vec3::Z,
    );
    for x0 in [-HX, -5.0] {
        panel(
            out,
            "uranus_wall_half",
            Vec3::new(x0, PIT - 0.26, WELL_Z0 + M + WALL_HALF),
            Vec3::X,
        );
    }
}

// ---- The frost porch, inside the airlock ----

fn porch(out: &mut Vec<Prop>) {
    // Pressure suits on hooks either side of the door.
    for x in [-4.9, -4.1, 4.1, 4.9] {
        out.push(p("uranus_suit", x, 2.05, -0.12).yaw(PI));
    }
    // The snowman's drift, to starboard of the door. (The snowman is the
    // doorbell's kick, which stands him in it; he stood here as well,
    // and the bell made one of the two hop.)
    out.push(p("uranus_ice_slab", 3.7, 0.02, -1.5).scale(1.2));
    // Sleds stood against the port wall, skis racked over them.
    out.push(
        p("uranus_sled", -HX + 0.2, 0.7, -1.3)
            .tilt(Quat::from_rotation_x(-1.35))
            .yaw(FRAC_PI_2),
    );
    out.push(
        p("uranus_sled", -HX + 0.25, 0.7, -2.2)
            .tilt(Quat::from_rotation_x(-1.3))
            .yaw(FRAC_PI_2),
    );
    for k in 0..4 {
        out.push(
            p("uranus_skis", -HX + 0.075, 1.9, -3.0 - k as f32 * 0.22)
                .tilt(Quat::from_rotation_x(FRAC_PI_2)),
        );
    }
    // A bench to sit on and pull your boots on, a flag with a snowflake
    // on it, and a crate of water at the door, as a welcome.
    out.push(p("guild_bench", -4.6, 0.0, -0.7));
    out.push(p("uranus_flag", -6.6, 0.6, -4.3).yaw(0.4));
    out.push(p("cargo_water_drum_1", 4.9, 0.0, -0.7));
    out.push(p("cargo_water_drum_1", 5.6, 0.0, -0.9).yaw(1.0));
    out.push(p("cargo_water_drum_2", 6.6, 0.0, -0.6));
    // A broken-off piece of a moon, crystals and all, by the stair foot.
    out.push(p("uranus_crystals", 3.4, 0.9, -6.6).yaw(0.7));
    out.push(p("crystal_shard", 2.6, 0.0, -5.6).yaw(1.2));
    out.push(p("crystal_shard", 4.1, 0.0, -5.4).yaw(0.3).scale(0.7));
}

// ---- The cold well ----

fn well(out: &mut Vec<Prop>) {
    // Its steps, down from the porch, four flights across. A flight
    // climbs along its own −Z, so each is turned about to climb out of
    // the well toward the mouth, its head on the porch's edge: stood the
    // other way, the treads ran down into the porch's deck at the very
    // edge the body walks off it, and rose to deck height over the
    // well's floor.
    for k in 0..4 {
        out.push(
            p(
                "uranus_plate_stairs",
                -6.875 + k as f32 * 1.25,
                PIT,
                WELL_Z0 + M,
            )
            .yaw(PI)
            .scale(1.04),
        );
    }
    // The rail round its edge.
    for z0 in [-7.7, -12.4] {
        out.push(p("uranus_barrier", WELL_X + 0.05, 0.0, z0).yaw(-FRAC_PI_2));
    }
    out.push(p("uranus_barrier", -7.3, 0.0, WELL_Z1 - 0.05));
    // The cold bank: a pipe run along the top of it, rimed.
    out.push(p("sm_prop_pipe_large_bundle_01", -HX + 0.35, 1.9, -7.5).yaw(FRAC_PI_2));
    out.push(p("sm_prop_pipe_large_bundle_01", -HX + 0.35, 1.9, -12.5).yaw(FRAC_PI_2));
    // The chillers in its back corner.
    out.push(p("uranus_canister_tall", -3.4, PIT, -16.6));
    out.push(p("uranus_canister", -4.6, PIT, -16.8));
}

// ---- The hall ----

fn hall(out: &mut Vec<Prop>) {
    // The weigh plate's corner posts.
    for (x, z) in [(-1.25, -10.6), (2.5, -10.6), (-1.25, -14.4), (2.5, -14.4)] {
        out.push(p("uranus_barrier_post", x - 0.18, 0.0, z - 0.18));
    }
    // The weighing hook, down from the roof over it.
    // The wire is 6.85 m as modelled: drawn up to the roof and no
    // further (it ran on 1.75 m out through the roof into the night).
    out.push(
        p("sat_bld_crane_hook_wire_01", 0.6, 2.4, -12.5).stretch(Vec3::new(
            1.0,
            (ROOF - 2.4) / 6.85,
            1.0,
        )),
    );
    // Behind the well, what the works has dug and boiled: salt in sacks,
    // gems in their rock, a drum of the paint that glows.
    for (k, (x, z)) in [(-7.0, -18.0), (-6.5, -18.1), (-6.75, -18.6), (-7.1, -19.3)]
        .iter()
        .enumerate()
    {
        out.push(
            p(
                "cargo_salt_1",
                *x,
                0.26 + if k == 2 { 0.5 } else { 0.0 },
                *z,
            )
            .yaw(k as f32),
        );
    }
    out.push(p("cargo_gemstones_1", -5.3, 0.0, -18.4).yaw(0.6));
    out.push(p("cargo_gemstones_2", -4.6, 0.0, -18.9));
    out.push(p("crystal_shard", -3.8, 0.0, -18.3).yaw(2.0));
    out.push(p("cargo_luminous_paint_2", -3.2, 0.0, -19.4));
    out.push(p("cargo_luminous_paint_2", -2.8, 0.0, -19.2).yaw(0.8));
}

// ---- The tank farm, under the side gallery ----

fn tank_farm(out: &mut Vec<Prop>) {
    out.push(p("uranus_generator", 6.3, 0.0, -14.8));
    out.push(p("uranus_canister", 6.4, 0.0, -10.6));
    out.push(p("cargo_chemical_drum_1", 5.4, 0.0, -18.6));
    out.push(p("cargo_chemical_drum_2", 6.2, 0.0, -18.9).yaw(0.7));
    out.push(p("cargo_chemical_drum_3", 7.0, 0.0, -18.4));
    out.push(p("cargo_chemical_drum_1", 6.6, 0.0, -19.5).yaw(2.0));
}

// ---- The galleries ----

fn galleries(out: &mut Vec<Prop>) {
    // The stair up the starboard wall: the kit stair at the scale every
    // other host stands it at, its rise the 3 m storey, and drawn out
    // along its run to the seven cells it climbs, lip on the gallery's
    // edge and foot at the porch's. Scaled up whole to reach instead, its
    // stringers ran 14 cm down through the porch's deck.
    let s = 1.031;
    let run = 4.375 + 0.31;
    out.push(
        p(
            "sm_bld_walkway_stairs_01",
            SIDE_X,
            LOFT - 0.29 * s,
            -9.375 - 0.31,
        )
        .scale(s)
        .stretch(Vec3::new(1.0, 1.0, run / (3.944 * s))),
    );
    // Rails along the galleries' edges. A barrier's body runs 0.03 to
    // 0.45 m to its own +Z of its origin, which these turn toward the
    // well: set just inside the edge, each stands on its gallery, 0.02 m
    // in. (Set 0.05 m out, every one stood off the edge three metres up
    // with nothing under it.)
    for z0 in [-14.4, -19.0] {
        out.push(p("uranus_barrier", SIDE_X + 0.47, LOFT, z0).yaw(-FRAC_PI_2));
    }
    for x0 in [-7.3, -2.6, 2.1] {
        out.push(p("uranus_barrier", x0, LOFT, BACK_Z - 0.47));
    }
    // The big tank in the gallery's starboard corner.
    out.push(p("uranus_tank", 5.6, LOFT, -22.9).scale(0.9));
    // The foreman's chair at the window.
    out.push(p("uranus_chair", 2.4, LOFT, -23.4).yaw(PI));
    out.push(p("uranus_console", 2.4, LOFT, -24.4));
    // Benches to sit and watch the planet roll.
    out.push(p("bench_padded", -1.6, LOFT, -23.0).yaw(PI));
    out.push(p("bench_padded", -4.6, LOFT, -23.0).yaw(PI));
    // The frost horn, in the port corner.
    // On the hull plate.
    out.push(p("sm_prop_vent_01", -HX + 0.21, LOFT + 2.0, -21.6).yaw(FRAC_PI_2));
}

// ---- Under the back gallery: the counter and the canning line ----

fn back(out: &mut Vec<Prop>) {
    // The counter's front is the net's chart at z −19.375.
    // Its front: quilted plate, counter high.
    for x0 in [-2.08, 0.0] {
        out.push(p("uranus_wall_half", x0, 0.0, -19.375 - 0.1).scale(0.83));
    }
    // Chill tanks either side of it.
    out.push(p("uranus_canister_tall", -2.8, 0.0, -20.4));
    out.push(p("uranus_canister_tall", 2.8, 0.0, -20.4));
    // On it, the foreman's consoles, looking out over the hall.
    out.push(p("uranus_console", -0.95, 0.55, -20.0).yaw(PI));
    out.push(p("uranus_console", 0.95, 0.55, -20.0).yaw(PI));
    // The canning press, to port, and its tins.
    out.push(p("uranus_drill", -5.4, 0.0, -23.0).scale(0.66));
    for k in 0..5 {
        out.push(p(
            "cargo_luminous_paint_1",
            -3.4 + (k % 3) as f32 * 0.4,
            (k / 3) as f32 * 0.36,
            -21.0,
        ));
    }
    // The foreman's corner, to starboard.
    out.push(p("uranus_locker", 6.9, 0.0, -24.5));
    out.push(p("uranus_locker", 6.1, 0.0, -24.5));
    out.push(p("uranus_wall_unit", 3.6, 0.0, -24.5));
}

// ---- The old station, on its side ----

fn old_station(out: &mut Vec<Prop>) {
    let turn = tipped();
    // The old floor, up the port wall over the well.
    for z0 in [-10.0, -15.0, -20.0] {
        out.push(p("uranus_plate_a", -HX, ROOF, z0).tilt(turn));
    }
    // What is still bolted to it: a rug, and a desk and a chair on it, a
    // locker, a lamp, a pot plant, a flight of stairs up to nothing, and
    // the rail along what was its edge.
    out.push(p("rug_woven", -HX + 0.03, 4.3, -12.4).tilt(turn));
    out.push(p("uranus_desk", -HX + 0.1, 4.6, -12.0).tilt(turn));
    out.push(p("uranus_chair", -HX + 0.1, 4.0, -13.0).tilt(turn).yaw(0.0));
    out.push(p("uranus_locker", -HX, 6.6, -9.6).tilt(turn));
    out.push(p("uranus_light_post", -HX, 6.9, -11.0).tilt(turn));
    out.push(p("plant_vase", -HX, 3.4, -9.0).tilt(turn));
    out.push(p("sm_bld_walkway_stairs_01", -HX + 2.62, 7.3, -19.6).tilt(turn));
    let rail = turn * Quat::from_rotation_y(FRAC_PI_2);
    for z0 in [-5.2, -9.8, -14.4] {
        out.push(p("uranus_barrier", -HX, 2.55, z0).tilt(rail));
    }
    // The old wall is the roof now, and its door with it.
    out.push(
        p("uranus_door_double", 0.0, ROOF - 0.05, -6.0).tilt(Quat::from_rotation_x(-FRAC_PI_2)),
    );
}

/// The old ceiling's lamps, sideways off the starboard wall.
const PENDANTS: [f32; 4] = [-4.0, -9.0, -14.0, -19.0];

fn fittings(out: &mut Vec<Prop>) {
    // Ceiling panels for the hall's key lamps.
    for (x, z) in [(0.0, -6.0), (0.0, -12.5), (-5.0, -12.5), (0.0, -2.0)] {
        out.push(p("uranus_light_panel", x, ROOF, z));
    }
    // The galleries' underside lamps.
    for x in [-5.0, 0.0, 5.0] {
        out.push(p("uranus_light_panel", x, LOFT - 0.25, -22.5));
    }
    out.push(p("uranus_light_panel", 6.25, LOFT - 0.25, -14.5));
    // The works' signs, wordless: an ice lolly over the door (the cold,
    // canned), a gem over the well, a thermometer by the porch, the
    // trefoil over the tank farm.
    out.push(p("uranus_sign_lolly", 0.0, 4.6, -0.1).yaw(PI).scale(7.0));
    out.push(p("uranus_sign_gem", -5.0, 0.9, WELL_Z1 - 0.15).scale(3.0));
    out.push(
        p("uranus_sign_thermo", HX - 0.1, 3.4, -3.0)
            .yaw(-FRAC_PI_2)
            .scale(5.0),
    );
    out.push(
        p("uranus_sign_atom", HX - 0.1, 5.2, -14.5)
            .yaw(-FRAC_PI_2)
            .scale(6.0),
    );
}

fn pendant_sideways(z: f32) -> Prop {
    p("pendant_shade", HX, 5.6, z).tilt(tipped()).scale(1.5)
}

const fn pendant_hanging(z: f32) -> Prop {
    p("pendant_shade", 5.6, ROOF, z).scale(1.5)
}

// ---- Light ----

const ICE: Color = Color::srgb(0.86, 0.95, 1.0);
const PALE: Color = Color::srgb(0.95, 0.98, 1.0);
const CYAN: Color = Color::srgb(0.45, 0.95, 1.0);
const WARM: Color = Color::srgb(1.0, 0.72, 0.42);
const SNOW: Color = Color::srgb(1.0, 0.95, 0.88);

fn lamps() -> Vec<Lamp> {
    let l =
        |x: f32, y: f32, z: f32, c: Color, lm: f32, r: f32| Lamp::new(Vec3::new(x, y, z), c, lm, r);
    vec![
        // The hall's keys, high and white: the brightest room on the
        // chart, the way a chill store is lit so the frost shows.
        l(0.5, 6.8, -12.5, PALE, 4_500_000.0, 26.0),
        l(0.0, 6.8, -4.0, PALE, 2_500_000.0, 20.0),
        // The porch, by the door.
        l(0.0, 2.6, -1.8, SNOW, 700_000.0, 10.0),
        // The cold well, cold.
        l(-5.0, 2.2, -12.5, ICE, 1_200_000.0, 12.0),
        // Under the back gallery: the counter, the canning line, the
        // foreman's corner.
        l(0.0, 2.55, -21.0, PALE, 900_000.0, 10.0),
        l(-5.0, 2.55, -22.5, ICE, 600_000.0, 8.0),
        l(5.0, 2.55, -22.5, ICE, 500_000.0, 8.0),
        // The tank farm.
        l(6.2, 2.55, -14.5, ICE, 600_000.0, 9.0),
        // The galleries, and the window.
        l(0.0, 6.2, -22.5, PALE, 1_500_000.0, 14.0),
        l(6.2, 6.0, -14.0, ICE, 800_000.0, 11.0),
        // The old floor, washed from below; and the old lamps' glow.
        l(-5.5, 4.8, -13.0, ICE, 900_000.0, 10.0),
        l(6.4, 5.4, -11.5, SNOW, 500_000.0, 9.0),
    ]
}

fn switches() -> Vec<Switch> {
    let rime = leak(frost());
    let melt = leak(puddles());
    vec![
        Switch {
            bit: verbs::DEFROST,
            on: melt,
            off: rime,
            lamps: leak(vec![
                Lamp::new(Vec3::new(0.0, 4.0, -8.0), WARM, 3_000_000.0, 22.0),
                Lamp::new(Vec3::new(-5.0, 1.0, -12.0), WARM, 900_000.0, 10.0),
                Lamp::new(Vec3::new(0.0, 2.2, -22.0), WARM, 900_000.0, 10.0),
            ]),
        },
        Switch {
            bit: verbs::UPRIGHT,
            on: leak(PENDANTS.iter().map(|&z| pendant_hanging(z)).collect()),
            off: leak(PENDANTS.iter().map(|&z| pendant_sideways(z)).collect()),
            lamps: leak(
                PENDANTS
                    .iter()
                    .map(|&z| Lamp::new(Vec3::new(5.6, 5.9, z), SNOW, 260_000.0, 7.0))
                    .collect(),
            ),
        },
        Switch {
            bit: verbs::SHUTTER,
            on: leak(vec![
                p("uranus_plate_c", -5.0, ROOF, -D + 0.3).tilt(Quat::from_rotation_x(FRAC_PI_2)),
                p("uranus_plate_c", 0.0, ROOF, -D + 0.3).tilt(Quat::from_rotation_x(FRAC_PI_2)),
            ]),
            off: &[],
            lamps: &[],
        },
        Switch {
            bit: verbs::CHILL,
            on: leak(vec![
                p("uranus_icicles", -HX + 0.5, 1.8, -9.5).yaw(FRAC_PI_2),
                p("uranus_icicles", -HX + 0.5, 1.8, -13.0).yaw(FRAC_PI_2),
                p("uranus_icicles", -HX + 0.5, 1.8, -16.0).yaw(FRAC_PI_2),
            ]),
            off: &[],
            lamps: leak(vec![
                Lamp::new(Vec3::new(-5.0, 0.2, -10.0), CYAN, 400_000.0, 8.0),
                Lamp::new(Vec3::new(-5.0, 0.2, -15.0), CYAN, 400_000.0, 8.0),
            ]),
        },
    ]
}

/// The rime: icicles off every low edge, ice on the deck.
fn frost() -> Vec<Prop> {
    let mut out = Vec::new();
    // Off the well's rim, down its retaining wall.
    for (k, z) in [-8.2, -9.6, -11.3, -12.9, -14.4, -16.1].iter().enumerate() {
        let asset = if k % 2 == 0 {
            "uranus_icicle_b"
        } else {
            "uranus_icicle_a"
        };
        let prop = if asset == "uranus_icicle_a" {
            p(asset, WELL_X - 0.2, 0.0, *z).tilt(Quat::from_rotation_x(PI))
        } else {
            p(asset, WELL_X - 0.2, 0.0, *z)
        };
        out.push(prop.yaw(k as f32));
    }
    // Off the galleries' edges.
    for (k, x) in [-6.4, -4.1, -1.5, 1.8, 4.2].iter().enumerate() {
        out.push(p("uranus_icicle_b", *x, LOFT - 0.25, BACK_Z + 0.1).yaw(k as f32 * 1.3));
    }
    for z in [-11.0, -13.6, -17.2] {
        out.push(p("uranus_icicle_b", SIDE_X + 0.1, LOFT - 0.25, z).yaw(z));
    }
    // Off the cold bank's pipes.
    for z in [-8.5, -11.0, -14.5] {
        out.push(
            p("uranus_icicles", -HX + 0.4, 1.5, z)
                .yaw(FRAC_PI_2)
                .scale(0.6),
        );
    }
    // Ice on the deck, along the walls.
    for (x, z) in [
        (-6.4, -0.9),
        (6.5, -4.0),
        (-1.8, -18.6),
        (6.6, -21.0),
        (-6.2, PIT),
    ] {
        out.push(
            p(
                "uranus_ice_slab",
                x,
                if z == PIT { PIT + 0.02 } else { 0.02 },
                if z == PIT { -15.6 } else { z },
            )
            .yaw(x),
        );
    }
    out
}

/// What the rime leaves when it melts.
fn puddles() -> Vec<Prop> {
    vec![
        p("mars_water_plane", -6.5, 0.0, -2.0).scale(0.3),
        p("mars_water_plane", 5.5, 0.0, -5.0).scale(0.3),
        p("mars_water_plane", -7.0, PIT, -16.5).scale(0.5),
    ]
}

fn flashes() -> Vec<Flash> {
    vec![
        // The doorbell: the snowman hops.
        Flash {
            n: verbs::BELL,
            lamp: Some(Lamp::new(Vec3::new(3.0, 2.2, -1.5), SNOW, 300_000.0, 6.0)),
            kick: leak(vec![p("uranus_snowman", 3.6, 0.0, -1.4).yaw(-0.5)]),
            travel: Vec3::new(0.0, 0.45, 0.0),
            secs: 0.6,
        },
        // The canning press stamps.
        Flash {
            n: verbs::CAN,
            lamp: Some(Lamp::new(Vec3::new(-5.4, 1.6, -22.0), CYAN, 500_000.0, 7.0)),
            kick: leak(vec![p("uranus_canister", -5.4, 2.0, -23.0).scale(0.4)]),
            travel: Vec3::new(0.0, -0.6, 0.0),
            secs: 0.5,
        },
        // The frost horn: a cloud of white over the gallery.
        Flash {
            n: verbs::HORN,
            lamp: Some(Lamp::new(
                Vec3::new(-6.0, 5.5, -22.0),
                Color::WHITE,
                2_000_000.0,
                18.0,
            )),
            kick: &[],
            travel: Vec3::ZERO,
            secs: 1.6,
        },
    ]
}

fn windows() -> Vec<Window> {
    vec![
        // The great window over the back gallery.
        Window {
            at: Vec3::new(0.0, 5.25, -D - 0.02),
            w: 7.5,
            h: 4.5,
            facing: Vec3::Z,
        },
        // The porch's window, to starboard.
        Window {
            at: Vec3::new(HX + 0.02, 1.55, -3.75),
            w: 1.6,
            h: 1.1,
            facing: -Vec3::X,
        },
    ]
}

#[cfg(test)]
mod tests {
    use bevy::prelude::Vec3;
    use space_trucking::sim::room::{Host, PORT, Rooms, SHIP};

    use crate::rig::EYE_HEIGHT;
    use crate::room::{Envelope, Placed, charts, frame};

    /// The ship, and Uranus at its port airlock, as the body walks them.
    fn envelope() -> Envelope {
        let net = Host::Uranus.net().expect("Uranus brings a space");
        let uranus = Placed {
            id: PORT,
            host: Some(Host::Uranus),
            net,
            frame: frame(PORT),
            charts: charts(PORT, net),
        };
        let ship = Placed::of(&Rooms::new(), SHIP).expect("the ship");
        Envelope::of(&[ship, uranus])
    }

    /// Walk the body through `legs` (plan points in Uranus's frame), a
    /// small step at a time; answers where it got to, in Uranus's frame.
    fn walk(env: &Envelope, from: (f32, f32), legs: &[(f32, f32)]) -> Vec3 {
        let f = frame(PORT);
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

    /// From the airlock to the weigh plate and the counter; down the
    /// steps into the cold well; up the stair onto both galleries.
    #[test]
    fn uranus_is_walkable_from_the_mouth() {
        let env = envelope();
        let at = walk(&env, (0.0, 0.6), &[(0.0, -1.0), (0.5, -12.0)]);
        assert!(
            near(at, 0.5, -12.0),
            "stopped short of the weigh plate at {at}"
        );
        let at = walk(&env, (0.0, 0.6), &[(0.0, -3.0), (-1.5, -18.5)]);
        assert!(
            near(at, -1.5, -18.5),
            "stopped short of the counter at {at}"
        );
        let at = walk(
            &env,
            (0.0, 0.6),
            &[(0.0, -2.0), (-5.0, -4.0), (-5.0, -15.0)],
        );
        assert!(near(at, -5.0, -15.0), "stopped short in the well at {at}");
        assert!(
            (at.y - (-1.25 + EYE_HEIGHT)).abs() < 0.1,
            "not down in the well: {at}"
        );
        let at = walk(
            &env,
            (0.0, 0.6),
            &[
                (0.0, -2.0),
                (6.2, -4.0),
                (6.2, -15.0),
                (6.2, -22.0),
                (-5.0, -22.5),
            ],
        );
        assert!(
            near(at, -5.0, -22.5),
            "stopped short on the back gallery at {at}"
        );
        assert!(
            (at.y - (3.0 + EYE_HEIGHT)).abs() < 0.1,
            "not up on the gallery: {at}"
        );
    }
}
