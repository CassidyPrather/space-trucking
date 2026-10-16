//! **Jupiter** — the outer ring's frontier, where matter extraction and
//! processing went once the inner ring was exhausted (DESIGN.md).
//!
//! Jupiter's row of the ledger has one zero in it, and a zero is where a
//! kind enters the world: the oxygen bottle. So Jupiter is not a market
//! and not an office. It is a **works** — the thing at the far end of a
//! pipe — and the room you trade in is its dispatch floor, with the
//! plant audibly next door. It buys food, water and metal; it is
//! furnished in bottles, pipework and burnt paint, and there is not one
//! decorative object in it except the bell.
//!
//! **A gas giant has no surface**, which is the whole difficulty with a
//! space elevator. You cannot anchor a ribbon to weather, so Jupiter's
//! hangs the other way up: the **riser** drops out of the middle of this
//! floor, through a square well, to a buoyed aerostat in the cloud deck
//! with the ram scoop under it — held up by the air it is drinking, tied
//! to nothing at the bottom. Look down the well and the clouds are
//! there. An elevator that would fall if it ever stopped working is the
//! most Jovian thing in the system.
//!
//! - **The cradle** in front of the well is the offer: what you sell is
//!   set out where the riser car loads. **The meter valve** on the
//!   parapet is the handshake (you do not shake hands at a works; you
//!   crack a valve and the meter runs), and the lever beside it sends the
//!   car down the well and back.
//! - **The bottle rack** down the starboard aisle is the stock: the hull,
//!   the deck at its foot, and the pipe rack slung over it.
//! - **The pump bay** under the port gallery is the plant itself: a
//!   bullet tank, a receiver, a compressor, all of it hot.
//! - **The back gallery** is the dispatchers' desk, under the great window
//!   onto the cloud deck. Its valve **vents the flare**: everything a
//!   works cannot sell, it burns, and the whole hall goes orange.
//! - **The shift bell** by the mouth, **the blowdown** behind the well,
//!   and **the bottling filler** on the port gallery are presses.
//!
//! Its net is `space_trucking::sim::hosts::jupiter`; everything here is in
//! its frame, in metres (the mouth at the origin, the depth to −Z, Y up).

// Layout arithmetic reads as `start + i * step`; fused forms would hide it.
#![allow(clippy::suboptimal_flops)]

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::{Color, Quat, Vec3};

use space_trucking::sim::hosts::jupiter::{BELL, BLOWDOWN, FILLER, FLARE, RISER};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

/// Jupiter's look, built once.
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

// ---- The frame ----

/// The hull's inner faces: port, starboard, the back wall.
const X0: f32 = -7.5;
const X1: f32 = 7.5;
const Z1: f32 = -20.0;
/// A storey: the gallery and the pipe rack stand one up.
const UP: f32 = 3.0;
/// The roof, three storeys up.
const ROOF: f32 = 9.0;
/// The kit's module.
const M: f32 = 2.5;
/// Half a kit wall plate's thickness.
const HALF: f32 = 0.11;
/// The riser well: x −2.5..2.5, z −7.5..−12.5, and how deep its shaft
/// runs before the clouds.
const WELL_NEAR: f32 = -7.5;
const WELL_FAR: f32 = -12.5;
const WELL_Z: f32 = -10.0;
const SHAFT: f32 = -6.0;
/// Where the riser's trunk runs (the well's back half), and where the
/// car rides (its front half, against the parapet).
const TRUNK_Z: f32 = -11.4;
const CAR_Z: f32 = -8.85;
/// The car's own origin stands this far behind its middle (its pivot is
/// off at one end; turned to lie across the well, that end is −Z).
const CAR_PIVOT: f32 = 1.99;

/// The yaws that run a kit piece's own +X along a wall, named for the
/// way the wall faces.
const FACE_NEG_Z: f32 = 0.0;
const FACE_POS_Z: f32 = PI;
const FACE_POS_X: f32 = -FRAC_PI_2;
const FACE_NEG_X: f32 = FRAC_PI_2;

/// A long piece's own +Z turned straight down.
fn plumb_z() -> Quat {
    Quat::from_rotation_x(FRAC_PI_2)
}
/// A piece's own +X turned straight up (a cable hung plumb).
fn plumb_x() -> Quat {
    Quat::from_rotation_z(FRAC_PI_2)
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, v(x, y, z))
}

// ---- Assets ----

const FLOOR: &str = "sm_bld_base_floor_combined_01";
const CEILING: &str = "sm_bld_base_ceiling_01";
const WALL: &str = "sm_bld_base_wall_01";
const QUARTER: &str = "sm_bld_base_wall_quarter_01";
const BAY: &str = "sm_bld_wall_window_02";
const RAIL: &str = "sm_bld_railing_01";
const POST: &str = "sm_prop_industrialwalkway_beam_01";
const BUNDLE: &str = "sm_prop_pipe_large_bundle_01";
const PIPE: &str = "sm_prop_pipe_straight_full_01";
const CABLE: &str = "sm_prop_cable_01";
const BAR_LIGHT: &str = "sm_prop_light_03";
const GREEBLE: &str = "sm_prop_greeble_06";

const MAIN: &str = "jup_main";
const BULLET: &str = "jup_bullet";
const MANIFOLD: &str = "jup_manifold";
const VALVE: &str = "jup_valve";
const WHEEL: &str = "jup_wheel";
const ORANGE: &str = "jup_pipe_orange";
const CLUSTER: &str = "jup_pipe_cluster";
const PILLAR: &str = "jup_pipe_pillar";
const FLOOD: &str = "guild_flood_pair";
const BULBS: &str = "jup_bulbs";
const PENDANT: &str = "jup_pendant";
const FLAME: &str = "jup_flame";
const BELL_MESH: &str = "jup_bell";
const COMPRESSOR: &str = "jup_compressor";
const RECEIVER: &str = "jup_receiver";
const INTAKE: &str = "jup_vent";
const CAR: &str = "jup_car";
const TROLLEY: &str = "jup_trolley";
const GAUGES: &str = "sm_prop_greeble_pipe_01";
const PUMP: &str = "jup_pump";
const JERRYCAN: &str = "jup_jerrycan";
/// The jerrycan's size: as bought it stands 0.62 m, half again a real
/// one; at this it is the twenty-litre can (0.47 m).
const JERRY_SIZE: f32 = 0.75;
const STOOL: &str = "jup_stool";
const GUIDE: &str = "jup_guide";
const BOTTLE: &str = "cargo_oxygen_tank_2";
const SQUAT: &str = "cargo_oxygen_tank_3";
const DRUM: &str = "cargo_oil_drum_1";

// ---- The kit ----

/// A growing list of props, with the kit's own placement helpers.
struct Kit(Vec<Prop>);

impl Kit {
    fn put(&mut self, prop: Prop) {
        self.0.push(prop);
    }

    /// Kit tiles over `[x0, x0 + nx·M] × [z0, z0 + nz·M]` at height `y`.
    fn tiles(&mut self, asset: &'static str, (x0, y, z0): (f32, f32, f32), nx: u32, nz: u32) {
        for i in 0..nx {
            for j in 0..nz {
                self.put(p(asset, x0 + i as f32 * M, y, z0 + j as f32 * M));
            }
        }
    }

    /// A wall module facing −Z, its run from `x` toward +X.
    fn wall_nz(&mut self, asset: &'static str, x: f32, y: f32, z: f32) {
        self.put(p(asset, x, y, z + HALF).yaw(FACE_NEG_Z));
    }

    /// A wall module facing +Z, its run from `x` toward +X.
    fn wall_pz(&mut self, asset: &'static str, x: f32, y: f32, z: f32) {
        let len = if asset == QUARTER { M * 0.5 } else { M };
        self.put(p(asset, x + len, y, z - HALF).yaw(FACE_POS_Z));
    }

    /// A wall module facing +X, its run from `z` toward +Z.
    fn wall_px(&mut self, asset: &'static str, x: f32, y: f32, z: f32) {
        self.put(p(asset, x - HALF, y, z).yaw(FACE_POS_X));
    }

    /// A wall module facing −X, its run from `z` toward +Z.
    fn wall_nx(&mut self, asset: &'static str, x: f32, y: f32, z: f32) {
        self.put(p(asset, x + HALF, y, z + M).yaw(FACE_NEG_X));
    }

    /// `count` copies of `prop`, each `step` further on.
    fn run(&mut self, prop: Prop, step: Vec3, count: u32) {
        for i in 0..count {
            let mut next = prop;
            next.at += step * i as f32;
            self.put(next);
        }
    }
}

fn props() -> Vec<Prop> {
    let mut k = Kit(Vec::new());
    fabric(&mut k);
    well(&mut k);
    gallery(&mut k);
    great_window(&mut k);
    pump_bay(&mut k);
    rack(&mut k);
    mouth(&mut k);
    back_floor(&mut k);
    roof(&mut k);
    k.0
}

// ---- The fabric ----

/// Which flank modules of the gallery storey are glass, far end first.
/// The port gallery's plate is where the filler, its manifold and the
/// bell's bracket hang.
const PORT_GLASS: [bool; 8] = [true, false, false, true, false, true, true, false];

/// **The hall's plate**: decks round the well, the hull three storeys
/// tall, glass down both flanks over the gallery line.
fn fabric(k: &mut Kit) {
    // Decks. The port column runs the hall's length (the pump bay and the
    // stair stand on it); the rest round the well.
    k.tiles(FLOOR, (X0, 0.0, Z1), 1, 8);
    k.tiles(FLOOR, (-5.0, 0.0, Z1), 1, 8);
    k.tiles(FLOOR, (2.5, 0.0, Z1), 2, 8);
    k.tiles(FLOOR, (-2.5, 0.0, Z1), 2, 3);
    k.tiles(FLOOR, (-2.5, 0.0, WELL_NEAR), 2, 3);

    // The hull, ground storey.
    for i in 0..6 {
        k.wall_pz(WALL, X0 + i as f32 * M, 0.0, Z1);
    }
    for j in 0..8 {
        let z = Z1 + j as f32 * M;
        k.wall_px(WALL, X0, 0.0, z);
        k.wall_nx(WALL, X1, 0.0, z);
    }
    // The mouth wall, round the doorway (x −1.25..1.25).
    k.wall_nz(WALL, -7.5, 0.0, 0.0);
    k.wall_nz(WALL, -5.0, 0.0, 0.0);
    k.wall_nz(QUARTER, -2.5, 0.0, 0.0);
    k.wall_nz(QUARTER, -2.5, 1.5, 0.0);
    k.wall_nz(QUARTER, 1.25, 0.0, 0.0);
    k.wall_nz(QUARTER, 1.25, 1.5, 0.0);
    k.wall_nz(WALL, 2.5, 0.0, 0.0);
    k.wall_nz(WALL, 5.0, 0.0, 0.0);

    // The storeys over it.
    for s in 1..3 {
        let y = UP * s as f32;
        for (j, &glass) in PORT_GLASS.iter().enumerate() {
            let z = Z1 + j as f32 * M;
            let port = if s == 1 { glass } else { j % 2 == 0 };
            k.wall_px(if port { BAY } else { WALL }, X0, y, z);
            let stbd = if s == 1 { j % 3 != 2 } else { j % 2 == 1 };
            k.wall_nx(if stbd { BAY } else { WALL }, X1, y, z);
        }
        for i in 0..6 {
            k.wall_nz(WALL, X0 + i as f32 * M, y, 0.0);
        }
        // The back wall's two piers either side of the great window.
        k.wall_pz(WALL, X0, y, Z1);
        k.wall_pz(WALL, 5.0, y, Z1);
    }
    // The roof.
    k.tiles(CEILING, (X0, ROOF, Z1), 6, 8);
}

// ---- The well ----

/// **The riser well**: a square shaft through the deck, the riser's
/// trunk down its middle, the parapet and railings round its lip, and
/// the meter valve.
fn well(k: &mut Kit) {
    // The shaft's four sides, two storeys of plate down to the clouds.
    for s in 1..3 {
        let y = -UP * s as f32;
        for i in 0..2 {
            let x = -2.5 + i as f32 * M;
            k.wall_pz(WALL, x, y, WELL_NEAR + 2.0 * HALF);
            k.wall_nz(WALL, x, y, WELL_FAR - 2.0 * HALF);
            let z = WELL_FAR + i as f32 * M;
            k.wall_px(WALL, 2.5 + 2.0 * HALF, y, z);
            k.wall_nx(WALL, -2.5 - 2.0 * HALF, y, z);
        }
    }
    // Ribs down the shaft: girders where the plate meets.
    for x in [-2.35, 2.35] {
        for z in [WELL_NEAR - 0.15, WELL_FAR + 0.15] {
            k.run(p(POST, x, SHAFT, z).scale(1.06), v(0.0, 3.0, 0.0), 2);
        }
    }

    // The riser's trunk: down from the roof, through the well, out of the
    // bottom of the station.
    k.run(
        p(MAIN, 0.0, ROOF + 0.5, TRUNK_Z).tilt(plumb_z()).scale(0.5),
        v(0.0, -5.0, 0.0),
        4,
    );
    // Collars on the trunk where it passes the deck and the roof.
    for y in [0.3, 3.3, ROOF - 0.5] {
        k.put(
            p(WHEEL, 0.0, y, TRUNK_Z)
                .tilt(Quat::from_rotation_x(FRAC_PI_2))
                .scale(3.4),
        );
    }
    // The car's guide frames, up the shaft from the clouds to the roof.
    for x in [-2.0, 2.0] {
        k.run(p(GUIDE, x, SHAFT, CAR_Z), v(0.0, 5.0, 0.0), 3);
    }
    // The sheave at the top the car's cable runs over, on its beam.
    k.put(p(WHEEL, 0.0, ROOF - 0.7, CAR_Z).yaw(FRAC_PI_2).scale(4.0));
    k.put(p(BUNDLE, -2.5, ROOF - 0.35, CAR_Z));

    // The parapet: quarter plates along the near lip, facing the cradle.
    for i in 0..4 {
        k.wall_pz(QUARTER, -2.5 + i as f32 * 1.25, 0.0, WELL_NEAR);
    }
    // A cap pipe along its top.
    k.run(
        p(PIPE, -2.5, 1.5, WELL_NEAR - 0.1).yaw(FACE_NEG_X),
        v(2.5, 0.0, 0.0),
        2,
    );
    // Railings round the other three sides.
    k.run(
        p(RAIL, -2.5, 0.0, WELL_FAR).yaw(FACE_POS_X),
        v(0.0, 0.0, 2.5),
        2,
    );
    k.run(
        p(RAIL, 2.5, 0.0, WELL_FAR).yaw(FACE_POS_X),
        v(0.0, 0.0, 2.5),
        2,
    );
    k.run(p(RAIL, -2.5, 0.0, WELL_FAR), v(2.5, 0.0, 0.0), 2);

    // The meter valve, beside its plate on the parapet (x 0.6..1.25):
    // a riser with a gas-orange wheel, and the meter's gauge board.
    // Its wheel turned toward the plate, so the riser stands a hand clear
    // of it: at x 1.55 the wheel's rim lay over the plate's edge.
    k.put(p(VALVE, 1.75, 0.0, WELL_NEAR + 0.2).yaw(PI));
    k.put(p(GREEBLE, 2.2, 0.0, WELL_NEAR + 0.12).yaw(PI).scale(0.5));
    // The car's lever-stand, beside its plate (x −1.9..−1.25). It once
    // stood at x −0.95, square on the plate, and hid the knob that sends
    // the car down behind its own spokes.
    k.put(p(WHEEL, -1.6, 1.1, WELL_NEAR + 0.1).scale(1.3));
}

// ---- The gallery ----

/// **The gallery**: a storey up along the port hull and across the back,
/// on girders, railed over the hall, with the stair up the port hull.
fn gallery(k: &mut Kit) {
    let under = UP - 0.12;
    k.tiles(FLOOR, (X0, UP, Z1), 1, 5);
    k.tiles(CEILING, (X0, under, Z1), 1, 5);
    k.tiles(FLOOR, (-5.0, UP, Z1), 5, 1);
    k.tiles(CEILING, (-5.0, under, Z1), 5, 1);
    // Girders under the open edges.
    let girder = UP - 0.35;
    k.run(p(BUNDLE, -5.0, girder, -17.5).scale(0.5), v(M, 0.0, 0.0), 5);
    k.run(
        p(BUNDLE, -5.0, girder, -17.5).yaw(FACE_POS_X).scale(0.5),
        v(0.0, 0.0, M),
        4,
    );
    // Railings.
    k.run(p(RAIL, -5.0, UP, -17.5).yaw(FACE_POS_X), v(0.0, 0.0, M), 4);
    k.run(p(RAIL, -5.0, UP, -17.5), v(M, 0.0, 0.0), 5);
    // Posts.
    k.run(p(POST, -5.0, 0.0, -7.5).scale(1.06), v(0.0, 0.0, -5.0), 3);
    k.run(p(POST, -2.5, 0.0, -17.5).scale(1.06), v(M, 0.0, 0.0), 5);
    // The stair: up the port hull, rising away from the mouth.
    let s = 1.031;
    k.put(p("sm_bld_walkway_stairs_01", X0, UP - 0.29 * s, -7.81).scale(s));

    // Bulb strings under the gallery's edge: the string's top is 0.03 m
    // over its origin, so this hangs it level with the gallery's
    // underside, and along the girder's face (z −17.21), which it is
    // strung from. (It hung a metre out in front of the edge, held by
    // nothing.)
    k.run(
        p(BULBS, -4.2, under - 0.03, -17.135),
        v(M * 1.6, 0.0, 0.0),
        3,
    );
    k.run(
        p(BULBS, -5.2, under - 0.03, -15.5).yaw(FACE_NEG_X),
        v(0.0, 0.0, 4.0),
        2,
    );

    // The bottling filler on the port gallery: a manifold of bottles on
    // the hull either side of its plate (z −16.25..−15.6), the rack of
    // what it has filled.
    k.put(p(MANIFOLD, X0 + 0.25, UP, -13.4));
    k.put(p(PILLAR, X0 + 0.55, UP, -17.2));
    for i in 0..5 {
        k.put(p(BOTTLE, X0 + 0.4, UP, -11.0 + i as f32 * 0.38).yaw(i as f32));
    }
    for i in 0..3 {
        k.put(p(SQUAT, X0 + 0.35, UP, -9.9 + i as f32 * 0.5));
    }

    // The dispatchers' desk on the back gallery, facing the hall over the
    // well; the flare's valve on the starboard pier (x 5.6..6.25).
    k.put(p("sm_prop_workbench_03", 1.6, UP, -18.9));
    k.put(p("sm_prop_radio_01", 1.3, UP + 1.23, -19.0));
    k.put(p("sm_prop_supercomputer_01", -2.9, UP, Z1 + 1.2).scale(0.6));
    k.put(p(GREEBLE, 3.8, UP, Z1 + 0.1).scale(0.8));
    k.put(p(GREEBLE, -0.6, UP, Z1 + 0.1).scale(0.8));
    k.put(
        p("sm_prop_bunk_bed_01", 6.4, UP, -18.4)
            .yaw(FACE_NEG_X)
            .scale(0.85),
    );
}

// ---- The great window ----

/// **The great window** onto the cloud deck: the back wall's upper two
/// storeys between the piers, mullioned with girders, and the flare
/// header coming in on the starboard side.
fn great_window(k: &mut Kit) {
    for i in 0..4 {
        let x = -4.85 + 3.233 * i as f32;
        k.run(p(POST, x, UP, Z1 + 0.2).scale(1.06), v(0.0, 3.0, 0.0), 2);
    }
    for j in 0..3 {
        let y = UP + 0.5 + 2.6 * j as f32;
        k.run(p(BUNDLE, -5.0, y, Z1 + 0.3).scale(0.5), v(M, 0.0, 0.0), 4);
    }
    // The flare header: up the starboard pier from the gallery to a
    // burner nozzle in front of the glass, where the pilot burns.
    k.put(p(PILLAR, 4.4, UP, Z1 + 0.6));
    k.put(
        p(ORANGE, 4.4, UP + 3.8, Z1 + 0.2)
            .yaw(FACE_NEG_X)
            .scale(0.8),
    );
}

// ---- The pump bay ----

/// **The pump bay** under the port gallery: the plant itself, railed
/// off from the walk beside the well.
fn pump_bay(k: &mut Kit) {
    k.put(p(BULLET, -6.15, 0.0, -14.2).yaw(FACE_NEG_X).scale(0.62));
    k.put(p(RECEIVER, -6.25, 0.0, -18.6).scale(0.55));
    k.put(p(COMPRESSOR, -6.3, 0.0, -9.6).yaw(FACE_NEG_X));
    k.put(p(DRUM, -6.9, 0.0, -10.9));
    k.put(p(DRUM, -6.2, 0.0, -11.1).yaw(0.7));
    // Pipe off the bullet into the hull.
    k.run(
        p(ORANGE, X0 + 0.25, 2.55, -20.0).scale(0.8),
        v(0.0, 0.0, 2.0),
        6,
    );
    k.put(p(INTAKE, X0 + 0.55, 1.4, -16.5).yaw(FACE_NEG_X).scale(0.55));
    // The rail between the bay and the walk.
    k.run(p(RAIL, -5.0, 0.0, -17.5).yaw(FACE_POS_X), v(0.0, 0.0, M), 4);
}

// ---- The rack ----

/// **The bottle rack** down the starboard aisle: the pipe rack slung
/// over it a storey up (the shelf's deckhead), lit along its edge.
fn rack(k: &mut Kit) {
    let under = UP - 0.12;
    k.tiles(CEILING, (5.0, under, -17.5), 1, 7);
    k.tiles(FLOOR, (5.0, UP + 0.02, -17.5), 1, 7);
    k.run(
        p(BUNDLE, 5.0, UP - 0.35, -17.5).yaw(FACE_POS_X).scale(0.5),
        v(0.0, 0.0, M),
        7,
    );
    k.run(p(POST, 5.0, 0.0, -2.5).scale(1.06), v(0.0, 0.0, -5.0), 3);
    // The rack's lights along its edge, and bottles stood on top of it.
    for i in 0..7 {
        let z = -2.0 - 2.3 * i as f32;
        k.put(p(BAR_LIGHT, 5.25, under - 0.12, z).yaw(FACE_POS_X));
        k.put(p(PENDANT, 6.25, under, z - 1.1));
    }
    for i in 0..12 {
        let z = -1.5 - 1.3 * i as f32;
        // On the rack's deck, whose plate is laid at `UP + 0.02` and
        // stands a centimetre over that.
        k.put(p(if i % 3 == 0 { SQUAT } else { BOTTLE }, 6.9, UP + 0.03, z).yaw(i as f32));
    }
    // Pipe along the hull over the shelf.
    k.run(
        p(ORANGE, X1 - 0.3, 2.62, -17.5).scale(0.8),
        v(0.0, 0.0, 2.0),
        8,
    );
}

// ---- The mouth ----

/// **By the mouth**: the shift bell over the stair's foot, a cage of
/// empties, lockers, and the bell's pull rope.
fn mouth(k: &mut Kit) {
    // The bell, on a bracket off the port hull, its rope down to the
    // pull at z −1.9..−1.25.
    k.put(p(BUNDLE, X0, 5.75, -1.6).scale(0.28));
    k.run(
        p(CABLE, -7.3, 1.9, -1.55).tilt(plumb_x()),
        v(0.0, 2.5, 0.0),
        2,
    );
    // The empties, stood in rows against the mouth wall to go back down.
    for i in 0..4 {
        for j in 0..2 {
            let asset = if (i + j) % 3 == 0 { SQUAT } else { BOTTLE };
            let at = v(-4.6 + i as f32 * 0.45, 0.0, -0.4 - j as f32 * 0.45);
            k.put(Prop::new(asset, at).yaw((i * 2 + j) as f32));
        }
    }
    k.put(p(DRUM, -6.2, 0.0, -0.55).yaw(0.4));
    // Lockers on the starboard side of the door; the meter board and an
    // extinguisher on the port side.
    k.put(p("sm_prop_locker_01", 2.0, 0.0, -0.05).yaw(PI));
    k.put(p("sm_prop_locker_01", 2.9, 0.0, -0.05).yaw(PI));
    k.put(p(GREEBLE, -1.95, 0.0, -0.12).scale(0.62));
    k.put(p("sm_prop_extinguisher_02", -2.75, 1.0, -0.1).yaw(PI));
    // The intake over the door, and the main across the wall under it.
    // Its back on the mouth's bulkhead (it is 0.45 m deep either side of
    // its origin at this size).
    k.put(p(INTAKE, 0.0, 4.3, -0.45).yaw(PI).scale(0.85));
    k.run(
        p(ORANGE, X0 + 0.2, 2.8, -0.4).yaw(FACE_NEG_X).scale(0.8),
        v(2.0, 0.0, 0.0),
        8,
    );
    // Floods over the door, aimed into the hall, their bar (0.09 m behind
    // the origin) bolted to the bulkhead.
    k.put(p(FLOOD, -3.0, 6.2, -0.09).yaw(FRAC_PI_2));
    k.put(p(FLOOD, 3.0, 6.2, -0.09).yaw(FRAC_PI_2));
}

// ---- The back floor ----

/// **Behind the well**: the blowdown valve on the back wall (x 0..0.6),
/// manifolds either side, the pipe cluster up the wall.
fn back_floor(k: &mut Kit) {
    k.put(p(MANIFOLD, -1.6, 0.0, Z1 + 0.25).yaw(FRAC_PI_2));
    k.put(p(MANIFOLD, 2.0, 0.0, Z1 + 0.25).yaw(FRAC_PI_2));
    k.put(p(VALVE, 0.95, 0.0, Z1 + 0.25));
    k.put(p(CLUSTER, 3.9, 0.0, Z1 + 0.85).scale(0.75));
    k.put(p(DRUM, -2.0, 0.0, -18.6));
    k.put(p(DRUM, 6.6, 0.0, -19.2).yaw(1.1));
}

// ---- The roof ----

/// **The roof**: the plant's mains along the ridge, floods hung off them.
fn roof(k: &mut Kit) {
    for x in [-4.6, 4.6] {
        k.run(p(MAIN, x, ROOF - 0.9, Z1).scale(0.4), v(0.0, 0.0, 4.0), 5);
    }
    // The mains along both flanks, between the storeys' glass, with a
    // drop down to the plant at the back.
    for x in [X0 + 0.6, X1 - 0.6] {
        k.run(p(MAIN, x, 6.3, Z1).scale(0.45), v(0.0, 0.0, 4.5), 4);
    }
    k.put(p(MAIN, X0 + 0.6, 6.3, Z1 + 0.6).tilt(plumb_z()).scale(0.3));
    k.run(p(BUNDLE, X0, ROOF - 0.6, -4.0), v(5.0, 0.0, 0.0), 3);
    clutter(k);
    k.run(p(BUNDLE, X0, ROOF - 0.6, -15.5), v(5.0, 0.0, 0.0), 3);
    // Floods along the flanks, aimed down.
    for z in [-5.0, -11.0, -17.0] {
        // Bolted to the hull plate by the bar behind them.
        k.put(p(FLOOD, X0 + 0.09, 7.8, z).yaw(0.0));
        k.put(p(FLOOD, X1 - 0.09, 7.8, z).yaw(PI));
    }
}

// ---- The clutter ----

/// **What a shift leaves lying about**: gauge risers on the walls, the
/// dispensing pump by the cradle, a bottle trolley, jerrycans, stools.
fn clutter(k: &mut Kit) {
    // Gauge risers: on the back wall by the walk, in the pump bay, and on
    // the mouth wall over the rack's near end.
    k.put(p(GAUGES, -3.8, 0.0, Z1));
    k.put(p(GAUGES, X0, 0.0, -12.0).yaw(FRAC_PI_2));
    k.put(p(GAUGES, 5.0, 0.0, 0.0).yaw(PI));
    // The dispensing pump, beside the cradle at the parapet's end.
    k.put(p(PUMP, 3.4, 0.0, -7.1).yaw(PI));
    k.put(p(JERRYCAN, 3.0, 0.0, -6.5).yaw(0.4).scale(JERRY_SIZE));
    // A trolley with a bottle on it, left by the empties.
    // Its wheels are 0.15 m under its origin: on the deck, not through it.
    k.put(p(TROLLEY, -3.3, 0.151, -2.0).yaw(2.6));
    k.put(p(BOTTLE, -3.3, 0.12, -2.25).yaw(0.3));
    // Jerrycans by the compressor.
    k.put(
        p(JERRYCAN, -6.9, 0.0, -8.1)
            .yaw(FRAC_PI_2)
            .scale(JERRY_SIZE),
    );
    k.put(p(JERRYCAN, -6.4, 0.0, -8.0).yaw(1.2).scale(JERRY_SIZE));
    // Stools at the dispatchers' desk and the filler.
    k.put(p(STOOL, 1.0, UP, -17.9));
    k.put(p(STOOL, 2.3, UP, -18.0));
    k.put(p(STOOL, -6.3, UP, -14.9));
}

// ---- Light ----

const SODIUM: Color = Color::srgb(1.0, 0.76, 0.45);
const WORK: Color = Color::srgb(0.95, 0.9, 0.8);
const CLOUD: Color = Color::srgb(1.0, 0.55, 0.25);
const EMBER: Color = Color::srgb(1.0, 0.38, 0.12);
const GAUGE: Color = Color::srgb(0.55, 1.0, 0.7);
const STEAM: Color = Color::srgb(0.75, 0.85, 1.0);
const BRASS: Color = Color::srgb(1.0, 0.82, 0.45);

fn lamps() -> Vec<Lamp> {
    vec![
        // The mouth.
        Lamp::new(v(0.0, 2.7, -2.0), WORK, 350_000.0, 11.0),
        // The floods over the front floor and the cradle.
        Lamp::new(v(-2.0, 7.0, -4.0), SODIUM, 1_400_000.0, 20.0),
        Lamp::new(v(3.0, 7.0, -6.0), WORK, 900_000.0, 18.0),
        // High over the well and the back.
        Lamp::new(v(0.0, 7.8, -14.0), SODIUM, 1_400_000.0, 20.0),
        // The upper storeys, so the hall reads to its roof.
        Lamp::new(v(-5.0, 6.0, -3.0), SODIUM, 500_000.0, 12.0),
        Lamp::new(v(5.0, 6.0, -12.0), SODIUM, 500_000.0, 12.0),
        // Under the roof, so the plant's mains read.
        Lamp::new(v(-3.0, 8.4, -8.0), WORK, 500_000.0, 12.0),
        Lamp::new(v(4.0, 8.4, -15.0), WORK, 400_000.0, 12.0),
        // The clouds' glow up the well.
        Lamp::new(v(0.0, -5.2, -9.8), CLOUD, 1_200_000.0, 10.0),
        // The bottle rack, under its pipe rack.
        Lamp::new(v(6.3, 2.4, -6.0), WORK, 450_000.0, 11.0),
        Lamp::new(v(6.3, 2.4, -14.0), WORK, 350_000.0, 10.0),
        // The pump bay, under the gallery.
        Lamp::new(v(-6.0, 2.2, -13.0), EMBER, 350_000.0, 9.0),
        // The dispatchers' desk.
        Lamp::new(v(1.6, 5.4, -18.0), WORK, 400_000.0, 10.0),
        // Behind the well, under the back gallery.
        Lamp::new(v(0.0, 2.3, -17.5), SODIUM, 300_000.0, 9.0),
        // The pilot at the flare's nozzle.
        Lamp::new(NOZZLE + v(0.0, 0.4, 0.6), EMBER, 150_000.0, 7.0),
        // The port gallery.
        Lamp::new(v(-6.25, 5.3, -12.0), SODIUM, 350_000.0, 10.0),
    ]
}

// ---- The toys ----

/// Where the flare's flame burns: the header's nozzle.
const NOZZLE: Vec3 = v(4.4, UP + 3.95, Z1 + 0.25);

fn switches() -> Vec<Switch> {
    // The riser car: home at the deck, or down the well with its cable
    // paid out after it.
    let car = |y: f32| p(CAR, 0.0, y, CAR_Z - CAR_PIVOT).yaw(FACE_NEG_X);
    let cable = |y: f32| p(CABLE, 0.0, y, CAR_Z).tilt(plumb_x());
    let car_home = vec![
        car(-0.02),
        cable(2.45),
        cable(4.95),
        p(SQUAT, -0.6, 0.0, CAR_Z),
        p(SQUAT, -0.1, 0.0, CAR_Z - 0.3),
        p(DRUM, 0.8, 0.0, CAR_Z + 0.1),
    ];
    let mut car_down = vec![car(-4.4), p(SQUAT, -0.6, -4.42, CAR_Z)];
    for i in 0..4 {
        car_down.push(cable(-1.95 + 2.5 * i as f32));
    }
    vec![
        // Toggle FLARE: the flare goes from a pilot to a roar, and the
        // hall goes orange.
        Switch {
            bit: FLARE,
            on: leak(vec![
                Prop::new(FLAME, NOZZLE).scale(6.0),
                Prop::new(FLAME, NOZZLE + v(-0.15, -0.1, 0.1))
                    .scale(4.5)
                    .yaw(1.0),
                Prop::new(FLAME, NOZZLE + v(0.15, -0.05, 0.0))
                    .scale(4.0)
                    .yaw(2.0),
            ]),
            off: leak(vec![Prop::new(FLAME, NOZZLE).scale(2.5)]),
            lamps: leak(vec![
                Lamp::new(NOZZLE + v(0.0, 0.7, 0.5), EMBER, 1_200_000.0, 22.0),
                Lamp::new(v(-3.0, 6.0, -15.0), EMBER, 500_000.0, 18.0),
                Lamp::new(v(0.0, 4.0, -4.0), EMBER, 300_000.0, 14.0),
            ]),
        },
        // Toggle RISER: the car goes down the well.
        Switch {
            bit: RISER,
            on: leak(car_down),
            off: leak(car_home),
            lamps: leak(vec![Lamp::new(v(0.0, -2.6, CAR_Z), GAUGE, 250_000.0, 7.0)]),
        },
    ]
}

fn flashes() -> Vec<Flash> {
    vec![
        // Press BELL: the shift bell swings.
        Flash {
            n: BELL,
            lamp: Some(Lamp::new(v(-6.0, 4.6, -2.2), BRASS, 300_000.0, 9.0)),
            kick: leak(vec![p(BELL_MESH, -6.4, 5.4, -1.6).yaw(0.3)]),
            travel: v(0.25, 0.0, -0.2),
            secs: 1.4,
        },
        // Press BLOWDOWN: the relief blows behind the well, in a white
        // flash, and its wheel jumps.
        Flash {
            n: BLOWDOWN,
            lamp: Some(Lamp::new(v(0.4, 1.8, -18.8), STEAM, 600_000.0, 12.0)),
            // On the back wall, over the valve's plate: the wheel is
            // 0.12 m deep behind its origin at this size.
            kick: leak(vec![p(WHEEL, 0.3, 1.55, Z1 + 0.12).scale(1.6)]),
            travel: v(0.0, 0.0, 0.5),
            secs: 0.8,
        },
        // Press FILLER: a full bottle thunks out of the filler.
        Flash {
            n: FILLER,
            lamp: Some(Lamp::new(v(-6.6, UP + 1.8, -15.9), GAUGE, 150_000.0, 6.0)),
            // Stood on the gallery's plate, it jumps out of the filler
            // and drops back; it hung at the top of the jump, 0.9 m over
            // the deck, the rest of the time.
            kick: leak(vec![p(BOTTLE, X0 + 0.5, UP + 0.01, -15.9)]),
            travel: v(0.0, 0.9, 0.0),
            secs: 0.7,
        },
    ]
}

// ---- The windows ----

/// The bay panel's opening: its middle's height off its foot, its size.
const BAY_MID: f32 = 1.55;
const BAY_W: f32 = 1.7;
const BAY_H: f32 = 1.1;

fn windows() -> Vec<Window> {
    let mut out = vec![
        // The great window onto the cloud deck.
        Window {
            at: v(0.0, 6.0, Z1 + 0.05),
            w: 10.0,
            h: 6.0,
            facing: v(0.0, 0.0, 1.0),
        },
        // The bottom of the well: the clouds, straight down.
        Window {
            at: v(0.0, SHAFT + 0.05, WELL_Z),
            w: 5.0,
            h: 5.0,
            facing: v(0.0, 1.0, 0.0),
        },
    ];
    for s in 1..3 {
        let y = UP * s as f32 + BAY_MID;
        for (j, &glass) in PORT_GLASS.iter().enumerate() {
            let z = Z1 + M * j as f32 + M * 0.5;
            let port = if s == 1 { glass } else { j % 2 == 0 };
            if port {
                out.push(Window {
                    at: v(X0 - HALF, y, z),
                    w: BAY_W,
                    h: BAY_H,
                    facing: v(1.0, 0.0, 0.0),
                });
            }
            let stbd = if s == 1 { j % 3 != 2 } else { j % 2 == 1 };
            if stbd {
                out.push(Window {
                    at: v(X1 + HALF, y, z),
                    w: BAY_W,
                    h: BAY_H,
                    facing: v(-1.0, 0.0, 0.0),
                });
            }
        }
    }
    out
}
