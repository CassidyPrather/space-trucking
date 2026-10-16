//! **The Hermitage** — a hollowed rock in the asteroid belt. The hermits
//! do not trade with strangers; they remember gifts, forever, and shelves
//! slowly grow things for people who gave first. Nobody has seen more
//! than one lit window (DESIGN.md).
//!
//! So the room a ship docks into is not a shop. It is the one chamber of
//! the rock a stranger is let into, and everything in it is somebody's
//! handiwork: a tunnel bored in from the airlock, timbered at its mouth;
//! a cave with a runner down its middle to a round rug, which is where a
//! gift is left; a bell on a frame behind the rug, which is what you ring
//! when you have; and down the starboard rock, **the growing shelves**,
//! where what they grow for people who gave comes up in pots under a
//! trellis of hanging herbs.
//!
//! - **The gift rug** is the offer, **the bell** the handshake, **the
//!   growing shelves** the stock (the wall, the planks at its foot, the
//!   trellis over them).
//! - **The windows.** Three hermits' cells are built into the rock high
//!   up — masonry fronts patched into the cave — and only ever one is
//!   lit. The cord by the bell moves the light: the lit window's
//!   shutters close and another's open (Toggle `WINDOW`).
//! - **The stove** in the front corner, with somebody's gift of an
//!   armchair drawn up to it (Toggle `HEARTH`).
//! - **The votives** up the stair: every remembered gift's candle (Toggle
//!   `VIGIL`).
//! - **The door on the ledge** that nobody opens, and its knocker (Press
//!   `KNOCK`): a light behind the peephole, and nobody.
//! - **The watering can** at the shelves (Press `WATER`): the sprouts
//!   jump.
//! - **The clay-pot chimes** at the mouth (Press `CHIMES`).
//! - **The grotto**, through a gap in the far wall and a drop below the
//!   floor: glowing caps, a ladder the hermits use, and at its back a
//!   crack open to the belt. You can see it; you cannot go.
//!
//! Nothing here is electric. The light is fire, and the green of
//! luminous paint on the shelves. Its net is
//! `space_trucking::sim::hosts::hermitage`; everything here is in its
//! frame, in metres (the mouth at the origin, the depth to −Z, Y up).

// Layout arithmetic reads as `start + i * step`; fused forms would hide it.
#![allow(clippy::suboptimal_flops)]

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::{Color, Quat, Vec3};

use space_trucking::sim::hosts::hermitage::{CHIMES, HEARTH, KNOCK, VIGIL, WATER, WINDOW};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

/// The Hermitage's look, built once.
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

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, v(x, y, z))
}

// ---- The frame ----

/// The tunnel's half-width and its end.
const TUN: f32 = 1.875;
const TUN_END: f32 = -5.0;
/// The tunnel's roof.
const TUN_ROOF: f32 = 2.5;
/// Half the airlock's doorway, where the boards either side of it start.
const DOOR_HALF: f32 = 1.255;
/// The chamber's walls: port, starboard, the far wall.
const X0: f32 = -7.5;
const X1: f32 = 7.5;
const Z1: f32 = -17.5;
/// The chamber's roof.
const ROOF: f32 = 6.3;
/// The ledge: its height, and its starboard edge.
const UP: f32 = 2.5;
const LEDGE_X: f32 = -3.75;
const LEDGE_Z: f32 = -10.0;
/// The grotto's mouth in the far wall, its height, its floor, its back.
const GAP0: f32 = 1.25;
const GAP1: f32 = 5.0;
const GAP_H: f32 = 3.125;
const PIT: f32 = -1.5;
const GROTTO_Z: f32 = -20.5;
/// The bell's line: the gift rug's middle, across.
const BELL_X: f32 = -1.56;

// ---- Assets ----

const WALL_A: &str = "hermitage_cave_wall_01";
const WALL_B: &str = "hermitage_cave_wall_02";
const ROOF_ROCK: &str = "hermitage_cave_roof_01";
const SPIRE: &str = "hermitage_rock_013";
const BOULDER: &str = "hermitage_rock_05";
const STONE: &str = "hermitage_rock_011";
const FLOOR: &str = "hermitage_floor";
const PLANKS: &str = "hermitage_ground_planks_01";
const PLANK: &str = "hermitage_plank_01";
const BEAM: &str = "hermitage_beam_01";
const POST: &str = "hermitage_beam_04";
const STEP: &str = "hermitage_path_step_01";
const FACADE: &str = "hermitage_facade";
const CURTAIN: &str = "hermitage_curtain_small_01";
const DOOR: &str = "hermitage_hutdoor_01";
const BELL: &str = "jup_bell";
const FLAGS: &str = "hermitage_path_rock_group_02";
const RUG: &str = "hermitage_rug_02_round";
const RUNNER: &str = "cargo_rug_2";
const SHELF: &str = "hermitage_shelf_04";
const STOVE: &str = "hermitage_stove_01";
const FLUE: &str = "hermitage_stove_01_flue";
const BED: &str = "hermitage_bed_04";
const PILLOW: &str = "hermitage_pillow_01";
const ORRERY: &str = "hermitage_planetarium_01_preset";
const SIDE_TABLE: &str = "hermitage_side_table_01";
const BOOKS: &str = "hermitage_books_01";
const CANDLE: &str = "hermitage_candle_01";
const VOTIVES: &str = "hermitage_candle_melted_group_01";
const VOTIVE: &str = "hermitage_candle_melted_01";
const LANTERN: &str = "hermitage_lantern_01";
const CHAIN: &str = "hermitage_chain_hanging_04";
const FLAME: &str = "jup_flame";
const POT: &str = "hermitage_pot_02";
const BOWL: &str = "hermitage_pot_03";
const SPROUT: &str = "hermitage_plant_03";
const BUSH: &str = "hermitage_plant_05";
const FLOWER: &str = "hermitage_flower_03";
const GARLIC: &str = "hermitage_garlic_rope_01";
const HERBS: &str = "hermitage_herb_bunch_01";
const BUCKET: &str = "hermitage_bucket_01";
const BASKET: &str = "hermitage_basket_02";
const FOOTSTOOL: &str = "hermitage_footstool_01";
const DREAMCATCHER: &str = "hermitage_dreamcatcher_01";
const LADDER: &str = "hermitage_ladder_01";
const CAP_BIG: &str = "hermitage_mushroom_large_03";
const CAP_MID: &str = "hermitage_mushroom_medium_01";
const CAP_SMALL: &str = "hermitage_mushroom_small_01";
const CAP_PATCH: &str = "hermitage_mushroom_patch_01";
const STALAGMITE: &str = "hermitage_stalagmite_03";
const ARMCHAIR: &str = "cargo_couch_2";
const HEARTH_RUG: &str = "cargo_rug_3";
const PAINTING: &str = "cargo_painting_3";
const CHEESE: &str = "cargo_cheese_wheel_1";
const PAINT: &str = "cargo_luminous_paint_1";
const TABLE: &str = "hermitage_table_wood_03";
const CHAIR: &str = "hermitage_chair_wood_01";
const BOOK: &str = "hermitage_book_01";
const CAULDRON: &str = "hermitage_cauldron_01";
const FAIRY_DOOR: &str = "hermitage_fairy_house_02";
const TRACK: &str = "hermitage_mine_track_straight_01";

// ---- Rock ----

/// Which way a stretch of rock faces, into the room.
#[derive(Clone, Copy)]
enum Face {
    /// Faces +X (a port wall).
    PosX,
    /// Faces −X (a starboard wall).
    NegX,
    /// Faces +Z (a far wall).
    PosZ,
    /// Faces −Z (a near wall).
    NegZ,
}

impl Face {
    /// The yaw that turns a cave-wall slab's face (its own +Z) this way.
    const fn yaw(self) -> f32 {
        match self {
            Self::PosX => FRAC_PI_2,
            Self::NegX => -FRAC_PI_2,
            Self::PosZ => 0.0,
            Self::NegZ => PI,
        }
    }

    /// The inward normal.
    const fn normal(self) -> Vec3 {
        match self {
            Self::PosX => v(1.0, 0.0, 0.0),
            Self::NegX => v(-1.0, 0.0, 0.0),
            Self::PosZ => v(0.0, 0.0, 1.0),
            Self::NegZ => v(0.0, 0.0, -1.0),
        }
    }

    /// Whether a slab yawed this way runs along +X or +Z (else −X / −Z).
    const fn runs_up(self) -> bool {
        matches!(self, Self::PosZ | Self::NegX)
    }

    /// Whether the run is along X.
    const fn along_x(self) -> bool {
        matches!(self, Self::PosZ | Self::NegZ)
    }
}

/// A slab's own extent along its run (local x), and how far its face
/// stands in front of its origin (local z).
const SLAB_LO: f32 = -0.43;
const SLAB_HI: f32 = 3.86;
const SLAB_FACE: f32 = 0.55;

/// How many pieces it takes to cover `x` (a small, positive count).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
const fn count(x: f32) -> usize {
    x.ceil().max(1.0) as usize
}

/// A growing list of props.
struct Kit(Vec<Prop>);

impl Kit {
    fn put(&mut self, prop: Prop) {
        self.0.push(prop);
    }

    /// **A stretch of rock**: cave-wall slabs at `scale`, their faces on
    /// the plane `plane` (x for a side wall, z for an end wall), covering
    /// `a0..a1` along it, standing on `y`.
    fn rock(&mut self, face: Face, plane: f32, (a0, a1): (f32, f32), y: f32, scale: f32) {
        let len = (SLAB_HI - SLAB_LO) * scale;
        let span = a1 - a0;
        let n = if span <= len {
            1
        } else {
            count((span - len) / (len * 0.82)) + 1
        };
        let step = if n > 1 {
            (span - len) / (n - 1) as f32
        } else {
            0.0
        };
        let start = if n == 1 { a0 + (span - len) * 0.5 } else { a0 };
        for i in 0..n {
            let low = start + step * i as f32;
            let along = if face.runs_up() {
                low - SLAB_LO * scale
            } else {
                low + SLAB_HI * scale
            };
            // A little give, so no two slabs read as one tile.
            let jitter = ((i * 7 + count(plane.abs() * 3.0)) % 5) as f32 * 0.04 - 0.08;
            let sink = SLAB_FACE * scale * 0.85 - jitter;
            let n = face.normal();
            let at = if face.along_x() {
                v(along, y, plane - n.z * sink)
            } else {
                v(plane - n.x * sink, y, along)
            };
            let asset = if i % 2 == 0 { WALL_A } else { WALL_B };
            self.put(
                Prop::new(asset, at)
                    .yaw(face.yaw() + jitter * 0.6)
                    .scale(scale),
            );
        }
    }

    /// **A rock roof** over `x0..x1 × z0..z1` (z0 the far end), its
    /// lowest point at `y`.
    fn roof(&mut self, xs: (f32, f32), zs: (f32, f32), y: f32, scale: f32) {
        let ((x0, x1), (z0, z1)) = (xs, zs);
        let flip = Quat::from_rotation_x(PI);
        let wide = 4.19 * scale;
        let deep = 4.42 * scale;
        let nx = count((x1 - x0) / (wide * 0.85));
        let nz = count((z1 - z0) / (deep * 0.85));
        for i in 0..nx {
            for j in 0..nz {
                let x = x0
                    + 0.28 * scale
                    + i as f32 * (x1 - x0 - wide).max(0.0) / (nx.max(2) - 1) as f32;
                let z = z1
                    - 0.40 * scale
                    - j as f32 * (z1 - z0 - deep).max(0.0) / (nz.max(2) - 1) as f32;
                let lift = ((i + j) % 3) as f32 * 0.12;
                self.put(
                    Prop::new(ROOF_ROCK, v(x, y + 0.35 * scale + lift, z))
                        .tilt(flip)
                        .scale(scale),
                );
            }
        }
    }

    /// Floor tiles over `x0..x1 × z0..z1` at height `y` (a tile's origin is
    /// its −X, −Z corner).
    fn floor(&mut self, (x0, x1): (f32, f32), (z0, z1): (f32, f32), y: f32) {
        for i in 0..count((x1 - x0) / 2.5 - 0.01) {
            for j in 0..count((z1 - z0) / 2.5 - 0.01) {
                self.put(p(FLOOR, x0 + 2.5 * i as f32, y, z0 + 2.5 * j as f32));
            }
        }
    }
}

fn props() -> Vec<Prop> {
    let mut k = Kit(Vec::new());
    tunnel(&mut k);
    chamber(&mut k);
    stair(&mut k);
    ledge(&mut k);
    bell(&mut k);
    windows_in_the_rock(&mut k);
    shelves(&mut k);
    hearth(&mut k);
    votives(&mut k);
    grotto(&mut k);
    deep_rock(&mut k);
    k.0
}

// ---- The deep rock ----

/// How far behind the chamber's faces the deep rock stands.
const DEEP: f32 = 1.6;

/// **The rock behind the rock.** The chamber is cave-wall slabs and roof
/// slabs laid edge to edge, and a slab is a crumpled sheet, not a block:
/// where two meet at a corner, where a wall's top meets the roof, where a
/// wall's foot meets the floor tiles, the crumples leave a slot, and
/// through every slot showed the void the space hangs in (the mesh void
/// law found some fifteen hundred rays out, the box law none, since every
/// slot is inside some slab's box). So the rock goes on: a second skin
/// of the same slabs, bigger and a body's depth behind the first, all
/// round and over the top, and a floor under all of it. Seen through a
/// slot it is more rock in the dark, which is what a slot in a hollowed
/// asteroid is.
fn deep_rock(k: &mut Kit) {
    let foot = PIT - 0.4;
    let s = 2.2;
    // Each run goes on well past the next one's face: a slab's crumpled
    // sheet curls back at its ends, and two runs that only meet at a
    // corner leave a chink down it.
    let (x0, x1) = (X0 - DEEP - 3.5, X1 + DEEP + 3.5);
    let (z0, z1) = (GROTTO_Z - DEEP - 3.5, TUN_END + 3.0);
    k.rock(Face::PosX, X0 - DEEP, (z0, z1), foot, s);
    k.rock(Face::NegX, X1 + DEEP, (z0, z1), foot, s);
    k.rock(Face::PosZ, GROTTO_Z - DEEP, (x0, x1), foot, s);
    // The front, either side of the tunnel's own rock, and over it.
    k.rock(Face::NegZ, TUN_END + DEEP, (x0, -TUN - 1.0), foot, s);
    k.rock(Face::NegZ, TUN_END + DEEP, (TUN + 1.0, x1), foot, s);
    k.rock(
        Face::NegZ,
        TUN_END + DEEP,
        (-TUN - 1.5, TUN + 1.5),
        TUN_ROOF + 1.0,
        s,
    );
    k.roof((x0, x1), (z0, 0.0), ROOF + 1.4, 2.0);
    // The floor under everything, below the grotto's.
    k.floor((x0, x1), (z0, z1), foot);
}

// ---- The tunnel ----

/// **The tunnel** bored in from the airlock: a timber frame at the mouth,
/// planks down the floor, a lamp on a bracket.
fn tunnel(k: &mut Kit) {
    k.floor((-2.5, 2.5), (-5.0, 0.0), -0.01);
    k.put(p(PLANKS, -0.93, 0.03, -2.3));
    k.put(p(PLANKS, 0.93, 0.03, -2.3).yaw(PI));
    k.rock(Face::PosX, -TUN, (TUN_END - 0.5, 0.2), 0.0, 0.62);
    k.rock(Face::NegX, TUN, (TUN_END - 0.5, 0.2), 0.0, 0.62);
    k.roof((-2.2, 2.2), (TUN_END - 0.4, 0.3), TUN_ROOF, 0.55);
    // The frame at the mouth: two posts and a lintel.
    for x in [-1.32, 1.32] {
        k.put(p(POST, x, 0.0, -0.2).scale(0.5));
    }
    k.put(p(BEAM, -1.5, 2.42, -0.2).yaw(FRAC_PI_2).scale(0.6));
    // Boards stood up between the frame and the rock, either side of the
    // airlock. The tunnel is wider than the doorway, and the rock stops
    // at its own walls: looking back out of the tunnel, the strip of
    // mouth either side of the frame was the ship's own hull, seen from
    // outside, a dark pane in it and a slot of the void at its foot.
    // Three boards a side, edge to edge in the mouth's own plane (one
    // plane, so no two of them fight), from the doorway's edge on into
    // the rock, and up into the roof's: the rock's crumpled face stands
    // back of its nominal line by the mouth, and boards stopped at the
    // tunnel's nominal width and height left the hull showing past
    // their ends, a slot of the void at its foot and a sliver of hull
    // over the lintel's ends. The chimes' plate is screwed to the port
    // boards, so they stand just behind the plate's chart, not in front
    // of it.
    let stood = Quat::from_rotation_x(-FRAC_PI_2);
    let board = (TUN + 0.45 - DOOR_HALF) / 3.0;
    for side in [-1.0, 1.0] {
        for i in 0..3 {
            let x = side * (DOOR_HALF + board * (i as f32 + 0.5));
            k.put(p(PLANK, x, 0.0, 0.002).tilt(stood).stretch(v(
                board / 0.368,
                0.25,
                (TUN_ROOF + 0.7) / 5.0,
            )));
        }
    }
    // A lantern on its chain, off to the side.
    k.put(p(CHAIN, -1.2, TUN_ROOF + 0.1, -2.6).scale(0.3));
    k.put(p(LANTERN, -1.2, 1.55, -2.6));
    // A doormat, and a basket of somebody's shoes.
    k.put(p(BASKET, 1.35, 0.0, -1.1).yaw(0.4));
}

// ---- The chamber ----

/// **The chamber's rock**: walls all round, the roof, spires in the
/// corners, stalactites, and the floor.
fn chamber(k: &mut Kit) {
    k.floor((-5.0, 7.5), (-17.5, -5.0), -0.01);
    // Under the front rock either side of the tunnel, and the stair's
    // corner: no one stands there, but the rock's crumpled foot shows
    // what is under it, and that was the void.
    k.floor((X0, -2.5), (-5.0, -2.5), -0.01);
    k.floor((2.5, X1), (-5.0, -2.5), -0.01);
    k.floor((X0, -5.0), (LEDGE_Z, -5.0), -0.01);
    // The front wall either side of the tunnel, and over it.
    k.rock(Face::NegZ, TUN_END, (X0, -TUN), 0.0, 1.45);
    k.rock(Face::NegZ, TUN_END, (TUN, X1), 0.0, 1.45);
    k.rock(
        Face::NegZ,
        TUN_END,
        (-TUN - 0.2, TUN + 0.2),
        TUN_ROOF - 0.05,
        0.95,
    );
    // Port and starboard.
    k.rock(Face::PosX, X0, (Z1, TUN_END), 0.0, 1.45);
    k.rock(Face::NegX, X1, (Z1, TUN_END), 0.0, 1.45);
    // The far wall either side of the grotto's mouth, and over it.
    k.rock(Face::PosZ, Z1, (X0, GAP0), 0.0, 1.45);
    k.rock(Face::PosZ, Z1, (GAP1, X1 + 0.5), 0.0, 1.45);
    k.rock(Face::PosZ, Z1, (GAP0 - 0.3, GAP1 + 0.3), GAP_H - 0.1, 0.9);
    // The roof.
    k.roof((X0, X1), (Z1 - 1.0, TUN_END), ROOF, 1.4);
    // Spires in the corners.
    for (x, z, yaw) in [
        (X0 + 0.4, TUN_END - 0.4, 0.3),
        (X1 - 0.4, TUN_END - 0.4, 1.4),
        (X1 - 0.4, Z1 + 0.4, 0.9),
    ] {
        k.put(p(SPIRE, x, 2.03 * 1.5, z).yaw(yaw).scale(1.5));
    }
    // Stalactites.
    let down = Quat::from_rotation_x(PI);
    for (x, z, s) in [
        (2.8, -9.5, 0.28),
        (-3.2, -7.2, 0.22),
        (4.4, -14.6, 0.25),
        (-0.4, -10.6, 0.2),
        (3.4, -11.6, 0.18),
    ] {
        k.put(p(SPIRE, x, ROOF + 0.3 - 2.29 * s, z).tilt(down).scale(s));
    }
    // Flagstones laid where feet go most.
    for (x, z, yaw) in [
        (-2.6, -6.2, 0.3),
        (2.0, -10.5, 1.9),
        (-3.0, -9.8, 2.6),
        (0.9, -16.4, 0.8),
        (4.2, -12.2, 1.2),
        (-1.9, -11.0, 0.1),
        (3.6, -16.6, 2.2),
    ] {
        k.put(p(FLAGS, x, 0.0, z).yaw(yaw).scale(1.4));
    }
    // A runner down the middle, mouth to the gift rug.
    k.put(p(RUNNER, 0.0, 0.0, -8.0).scale(0.9));
    // Lanterns hung on chains from the roof.
    for (x, z, drop) in [
        (BELL_X + 1.7, -12.6, 2.9),
        (2.6, -7.6, 2.4),
        (-5.4, -13.8, 1.6),
    ] {
        k.put(p(CHAIN, x, ROOF - 0.1, z).scale(1.0));
        k.put(p(LANTERN, x, ROOF - 0.1 - drop, z).scale(1.4));
    }
    // Caps coming up where the rock meets the floor.
    k.put(p(CAP_PATCH, LEDGE_X + 0.8, 0.0, Z1 + 0.7).scale(0.8));
    // A door a hand high at the ledge's foot. Nobody has seen who uses it.
    k.put(p(FAIRY_DOOR, LEDGE_X + 0.1, 0.0, -15.2).yaw(FRAC_PI_2));
    k.put(
        p(CAP_SMALL, LEDGE_X + 0.4, 0.0, Z1 + 0.5)
            .yaw(0.7)
            .scale(0.6),
    );
    k.put(p(STALAGMITE, 6.9, 0.0, -9.9).scale(1.4));
    k.put(p(STALAGMITE, -4.4, 0.0, -10.4).yaw(1.0));
}

// ---- The stair ----

/// **The stair cut in the rock**, up the port wall from the front floor
/// to the ledge: stone treads, rock beside them.
fn stair(k: &mut Kit) {
    for i in 0..10 {
        let top = 0.25 * (i + 1) as f32;
        let z = TUN_END - 0.5 * i as f32 - 0.25;
        k.put(p(STEP, -6.25, top - 0.13, z).scale(1.2));
    }
    // The rock the treads are cut from, heaped under them.
    for (z, s) in [(-6.0, 0.55), (-7.4, 0.85), (-8.9, 1.1)] {
        let top = 0.5 * (TUN_END - z) - 0.15;
        k.put(p(STONE, -6.3, top - 0.75 * s, z).yaw(z).scale(s));
    }
}

// ---- The ledge ----

/// **The ledge**: a planked terrace of rock along the port side, with a
/// rail, the guest bed, the orrery, and the door nobody opens.
fn ledge(k: &mut Kit) {
    // Its face, toward the back floor.
    k.rock(Face::PosX, LEDGE_X, (Z1, LEDGE_Z), 0.0, 0.57);
    for x in [-6.6, -4.7] {
        // The far row a few millimetres under the near one, whose end
        // it runs beneath: where they overlap, one face, not two.
        for (z, drop) in [(-12.1, 0.0), (-16.2, 0.006)] {
            k.put(p(PLANKS, x, UP - 0.03 - drop, z));
        }
    }
    // The terrace under the planks. The two rows of boards are ragged at
    // their edges and gapped between them, and with nothing beneath they
    // showed a black seam down the ledge's whole length and a black
    // chink between every board; a deck just under them (stretched to
    // the ledge's 3.75 m) gives the gaps a floor to show instead.
    for j in 0..3 {
        k.put(p(FLOOR, X0, UP - 0.1, Z1 + 2.5 * j as f32).stretch(Vec3::new(1.5, 1.0, 1.0)));
    }
    // The rail along its edge.
    for z in [-10.4, -13.8, -17.1] {
        k.put(p(POST, LEDGE_X - 0.2, UP, z).scale(0.2));
    }
    // Drawn short enough to meet the next rail, not run along it.
    k.put(
        p(PLANK, LEDGE_X - 0.2, UP + 1.0, -17.2)
            .scale(0.76)
            .stretch(v(1.0, 1.0, 3.2 / 3.8)),
    );
    k.put(p(PLANK, LEDGE_X - 0.2, UP + 1.0, -14.0).scale(0.72));
    // The guest bed at its far end, a pillow, a candle on a table.
    k.put(p(BED, -6.85, UP, -16.15));
    k.put(p(PILLOW, -6.85, UP + 0.62, -17.0));
    k.put(p(SIDE_TABLE, -5.6, UP, -17.0));
    k.put(p(CANDLE, -5.6, UP + 0.6, -17.0).scale(0.4));
    k.put(p(FLAME, -5.6, UP + 0.6 + 0.32, -17.0).scale(0.8));
    k.put(p(DREAMCATCHER, -7.25, UP + 2.2, -16.1).yaw(FRAC_PI_2));
    // An orrery somebody brought, and the books by it.
    k.put(p(ORRERY, -4.65, UP, -15.9).yaw(-0.5));
    k.put(p(BOOKS, -5.2, UP, -11.0).yaw(1.2));
    // A ladder up into the roof, to wherever the hermits go.
    k.put(
        p(LADDER, -4.35, UP, -10.7)
            .tilt(Quat::from_rotation_x(0.12))
            .scale(0.62),
    );
    // The door's frame in the rock (the door itself is the knocker's).
    for z in [-12.72, -13.68] {
        k.put(p(POST, X0 + 0.12, UP, z).scale(0.42));
    }
    k.put(p(BEAM, X0 + 0.12, UP + 2.1, -13.9).scale(0.25));
}

// ---- The bell ----

/// **The bell** on its frame behind the gift rug, the rug, two tall
/// candles, and gifts that were remembered.
fn bell(k: &mut Kit) {
    k.put(p(RUG, BELL_X + 0.3, 0.01, -13.75));
    // The bell's frame: two posts and a beam, the bell hung under it.
    for x in [BELL_X - 0.8, BELL_X + 0.8] {
        k.put(p(POST, x, 0.0, Z1 + 0.55).scale(0.6));
    }
    k.put(
        p(BEAM, BELL_X - 1.05, 2.85, Z1 + 0.55)
            .yaw(FRAC_PI_2)
            .scale(0.42),
    );
    k.put(p(BELL, BELL_X, 2.72, Z1 + 0.55).yaw(0.3).scale(0.75));
    for x in [BELL_X - 1.1, BELL_X + 1.1] {
        k.put(p(CANDLE, x, 0.0, Z1 + 0.55));
        k.put(p(FLAME, x, 0.76 + 0.24, Z1 + 0.55).scale(1.2));
    }
    // Remembered: a painting on the rock, a cheese on a little table.
    k.put(p(PAINTING, 0.45, 1.85, Z1 + 0.12));
    k.put(p(SIDE_TABLE, -3.1, 0.0, Z1 + 0.6));
    k.put(p(CHEESE, -3.1, 0.6, Z1 + 0.6));
}

// ---- The windows in the rock ----

/// A hermit's cell front: masonry patched into the rock, `at` its foot's
/// middle, facing `face`.
fn facade(k: &mut Kit, at: Vec3, face: Face) {
    let s = 0.85;
    let half = 1.25 * s;
    let origin = match face {
        Face::PosZ => at - v(half, 0.0, 0.0),
        Face::NegZ => at + v(half, 0.0, 0.0),
        Face::NegX => at - v(0.0, 0.0, half),
        Face::PosX => at + v(0.0, 0.0, half),
    };
    k.put(Prop::new(FACADE, origin).yaw(face.yaw()).scale(s));
    // The curtain behind the glass.
    let back = at - face.normal() * 0.25;
    let corigin = match face {
        Face::PosZ => back - v(half, 0.0, 0.0),
        Face::NegZ => back + v(half, 0.0, 0.0),
        Face::NegX => back - v(0.0, 0.0, half),
        Face::PosX => back + v(0.0, 0.0, half),
    };
    k.put(
        Prop::new(CURTAIN, corigin + v(0.0, 0.3, 0.0))
            .yaw(face.yaw())
            .scale(s),
    );
}

/// Window A, over the bell; B, over the shelves; C, over the tunnel (never
/// lit).
const WIN_A: Vec3 = v(BELL_X, 3.3, Z1 + 0.3);
const WIN_B: Vec3 = v(X1 - 0.3, 3.55, -12.0);
const WIN_C: Vec3 = v(0.0, 2.75, TUN_END - 0.3);
/// Where the light stands in a window's opening, from its foot.
const PANE: f32 = 1.45;

fn windows_in_the_rock(k: &mut Kit) {
    facade(k, WIN_A, Face::PosZ);
    facade(k, WIN_B, Face::NegX);
    facade(k, WIN_C, Face::NegZ);
    shutters(k, WIN_C, Face::NegZ);
}

/// Closed shutters over a window's opening.
fn shutters(k: &mut Kit, at: Vec3, face: Face) {
    let mid = at + v(0.0, PANE - 0.55, 0.0) + face.normal() * 0.18;
    let yaw = face.yaw();
    let across = match face {
        Face::PosZ => v(1.0, 0.0, 0.0),
        Face::NegZ => v(-1.0, 0.0, 0.0),
        Face::NegX => v(0.0, 0.0, 1.0),
        Face::PosX => v(0.0, 0.0, -1.0),
    };
    k.put(Prop::new(DOOR, mid - across * 0.45).yaw(yaw).scale(0.55));
    k.put(Prop::new(DOOR, mid + across * 0.01).yaw(yaw).scale(0.55));
}

/// A candle burning in a window's opening.
fn lit(k: &mut Kit, at: Vec3, face: Face) {
    let mid = at + v(0.0, PANE - 0.5, 0.0) + face.normal() * 0.05;
    k.put(Prop::new(CANDLE, mid).scale(0.45));
    k.put(Prop::new(FLAME, mid + v(0.0, 0.34 + 0.2, 0.0)).scale(1.6));
}

// ---- The growing shelves ----

/// **The growing shelves**: plank boards above the stock wall with
/// seedlings on them, the trellis over the floor strip, hung with herbs
/// and garlic, and the planks along its foot.
fn shelves(k: &mut Kit) {
    // Boards up the rock, over the stock wall.
    for i in 0..6 {
        let z = -6.8 - 1.8 * i as f32;
        k.put(p(SHELF, X1 - 0.05, 2.95, z).yaw(-FRAC_PI_2));
        let asset = if i % 2 == 0 { BOWL } else { POT };
        k.put(p(asset, X1 - 0.27, 2.95, z + 0.4).scale(0.55));
        k.put(p(PAINT, X1 - 0.25, 2.95, z - 0.45).scale(0.8));
    }
    // The trellis: posts, two beams, battens across.
    for z in [-6.0, -11.0, -16.2] {
        k.put(p(POST, 5.7, 0.0, z).scale(0.66));
    }
    for z in [-16.4, -11.4] {
        k.put(p(BEAM, 5.7, 3.35, z));
        k.put(p(BEAM, X1 - 0.2, 3.35, z));
    }
    for i in 0..9 {
        let z = -7.0 - 1.15 * i as f32;
        k.put(p(PLANK, 5.5, 3.12, z).yaw(FRAC_PI_2).scale(0.42));
        // Tied under the plank, its top at the plank's underside (3.10):
        // the rope's top is 0.30 m over its origin, the bunch's 0.63. Hung
        // half a metre off the plank, they hung from nothing.
        let hang = if i % 2 == 0 { GARLIC } else { HERBS };
        let drop = if i % 2 == 0 { 2.8 } else { 2.47 };
        k.put(p(hang, 6.0 + 0.3 * (i % 3) as f32, drop, z).yaw(i as f32));
    }
    // The boards the stock wall is: planks stood on edge against the
    // rock over the painted rows (y 1.25..2.5, z −6.25..−16.25), their
    // faces just behind the chart, so the stencil sits on timber rather
    // than hanging in the air in front of the rock's hollows.
    let on_edge = Quat::from_rotation_z(FRAC_PI_2);
    for i in 0..4 {
        let y = 1.334 + 0.368 * i as f32;
        for z in [-16.45, -11.3] {
            k.put(
                p(PLANK, X1 + 0.03, y, z)
                    .tilt(on_edge)
                    .stretch(v(1.0, 1.0, 1.03)),
            );
        }
    }
    // The planks along the foot, where the pots stand: let into the floor
    // so the stencil over them still shows.
    for x in [6.45, 6.85, 7.25] {
        for z in [-17.0, -12.5, -8.0] {
            k.put(p(PLANK, x, -0.025, z).scale(0.9));
        }
    }
    // The watering can's bucket, under its pull.
    // The pack's bucket is a tub as bought (0.55 m across, 0.46 high);
    // at 0.6 it is a pail.
    k.put(p(BUCKET, 6.9, 0.0, -5.4).yaw(0.6).scale(0.6));
    // A bush in a basket between the two stretches of floor stock, clear
    // of the stalagmite (at z −9.9, which grew up through the basket
    // where they once stood in one place).
    k.put(p(BASKET, 6.9, 0.0, -10.8));
    k.put(p(BUSH, 6.9, 0.35, -10.8).scale(0.6));
    k.put(p(FLOWER, 5.9, 0.0, -10.3).scale(0.8));
}

// ---- The hearth ----

/// **The stove** in the front starboard corner, its flue up into the
/// rock, and a gift of an armchair drawn up to it.
fn hearth(k: &mut Kit) {
    k.put(p(STOVE, 5.4, 0.0, -5.9).yaw(PI));
    for i in 0..4 {
        k.put(p(FLUE, 5.47, 1.42 + 1.12 * i as f32, -5.75));
    }
    k.put(p(HEARTH_RUG, 4.4, 0.01, -7.6).yaw(0.3));
    k.put(p(ARMCHAIR, 3.7, 0.0, -8.0).yaw(0.74));
    k.put(p(FOOTSTOOL, 4.5, 0.0, -7.0).yaw(0.4));
    k.put(p(BASKET, 3.4, 0.0, -5.5).yaw(1.0));
    k.put(p(CAULDRON, 2.55, 0.0, -5.75).scale(0.8));
    // The hermits' table by the stair's foot: a chair, a book, a stub.
    k.put(p(TABLE, -3.4, 0.0, -6.7).yaw(FRAC_PI_2));
    k.put(p(CHAIR, -3.3, 0.0, -7.75).yaw(0.2));
    k.put(p(BOOK, -3.7, 0.92, -6.65).yaw(0.5));
    k.put(p(VOTIVES, -2.7, 0.92, -6.75));
}

// ---- The grotto ----

/// **The grotto** through the far wall: a drop to a lower floor, glowing
/// caps, a ladder, and a crack open to the belt at its back.
fn grotto(k: &mut Kit) {
    k.floor((GAP0 - 1.25, GAP1 + 1.25), (GROTTO_Z - 1.0, Z1), PIT);
    k.rock(Face::PosX, GAP0, (GROTTO_Z, Z1 - 0.3), PIT, 1.45);
    k.rock(Face::NegX, GAP1, (GROTTO_Z, Z1 - 0.3), PIT, 1.45);
    // The back round the crack: rock over it, spires either side.
    k.rock(Face::PosZ, GROTTO_Z, (GAP0 - 0.5, GAP1 + 0.5), 1.6, 1.0);
    for (x, yaw) in [(GAP0 + 0.3, 0.4), (GAP1 - 0.3, 2.0)] {
        k.put(p(SPIRE, x, PIT + 2.03, GROTTO_Z + 0.4).yaw(yaw));
    }
    k.put(p(BOULDER, 3.1, PIT - 0.3, GROTTO_Z + 0.6).scale(0.8));
    // The drop's lip: the floor's edge, broken.
    k.put(p(STONE, 3.1, PIT + 0.4, Z1 - 0.9).scale(0.7));
    // A track down the grotto's floor, running out to the crack.
    k.put(p(TRACK, 3.1, PIT + 0.02, GROTTO_Z + 0.9));
    // Caps.
    k.put(p(CAP_BIG, 1.9, PIT, -19.7).yaw(0.5));
    k.put(p(CAP_MID, 4.3, PIT, -19.0).yaw(2.0).scale(0.8));
    k.put(p(CAP_SMALL, 2.5, PIT, -18.6).yaw(1.0));
    k.put(p(CAP_SMALL, 4.5, PIT, -20.0).scale(1.3));
    k.put(p(CAP_PATCH, 3.2, PIT, -19.6));
    // The hermits' ladder down into it.
    k.put(
        p(LADDER, 4.3, PIT, -18.4)
            .tilt(Quat::from_rotation_x(-0.25))
            .scale(0.3),
    );
    // A rail across the mouth: you can see, you cannot go.
    for x in [GAP0 + 0.2, GAP1 - 0.2] {
        k.put(p(POST, x, 0.0, Z1 + 0.15).scale(0.2));
    }
    k.put(
        p(PLANK, GAP0 + 0.2, 0.95, Z1 + 0.15)
            .yaw(FRAC_PI_2)
            .scale(0.73),
    );
}

// ---- Light ----

const FIRE: Color = Color::srgb(1.0, 0.72, 0.42);
const AMBER: Color = Color::srgb(1.0, 0.8, 0.55);
const CANDLE_LIGHT: Color = Color::srgb(1.0, 0.62, 0.3);
const EMBER: Color = Color::srgb(1.0, 0.45, 0.15);
const LUMINOUS: Color = Color::srgb(0.75, 1.0, 0.72);
const GROTTO: Color = Color::srgb(0.35, 0.9, 0.85);

fn lamps() -> Vec<Lamp> {
    vec![
        // The tunnel's lantern.
        Lamp::new(v(-1.0, 1.9, -2.6), FIRE, 180_000.0, 7.0),
        // The lantern over the gift rug.
        Lamp::new(v(BELL_X + 1.7, 3.2, -12.6), AMBER, 900_000.0, 14.0),
        // The lantern over the front floor.
        Lamp::new(v(2.6, 3.6, -7.6), AMBER, 500_000.0, 12.0),
        // The luminous paint on the shelves.
        Lamp::new(v(6.2, 2.9, -11.0), LUMINOUS, 450_000.0, 9.0),
        // The ledge's lantern.
        Lamp::new(v(-5.4, 4.3, -13.8), FIRE, 260_000.0, 8.0),
        // The grotto's caps.
        Lamp::new(v(3.1, -0.4, -19.3), GROTTO, 380_000.0, 8.0),
        // The bell's candles.
        Lamp::new(v(BELL_X, 1.6, Z1 + 1.4), CANDLE_LIGHT, 160_000.0, 5.0),
        // The roof, so the rock reads to its top.
        Lamp::new(v(0.0, 5.4, -11.0), FIRE, 220_000.0, 12.0),
        // Window A's candle, behind its shutters when the light moves.
        window_lamp(WIN_A, Face::PosZ),
    ]
}

/// The light in a lit window: close to its glass, short of reach.
fn window_lamp(at: Vec3, face: Face) -> Lamp {
    Lamp::new(
        at + v(0.0, PANE, 0.0) + face.normal() * 0.06,
        CANDLE_LIGHT,
        120_000.0,
        2.4,
    )
}

fn switches() -> Vec<Switch> {
    let mut lit_a = Kit(Vec::new());
    lit(&mut lit_a, WIN_A, Face::PosZ);
    shutters(&mut lit_a, WIN_B, Face::NegX);
    let mut lit_b = Kit(Vec::new());
    lit(&mut lit_b, WIN_B, Face::NegX);
    shutters(&mut lit_b, WIN_A, Face::PosZ);

    // The votives: two boards up the rock beside the stair.
    let votive_boards = [(-5.9, 1.55), (-8.6, 2.95)];
    let mut flames = Vec::new();
    for &(z, y) in &votive_boards {
        for i in 0..4 {
            flames.push(
                p(
                    FLAME,
                    X0 + 0.22,
                    y + 0.17 + 0.22,
                    z - 0.55 + 0.37 * i as f32,
                )
                .scale(0.8),
            );
        }
    }

    let stove_mouth = v(5.4, 0.5, -6.45);
    vec![
        // Toggle WINDOW: the light moves from the window over the bell to
        // the one over the shelves. Only ever one.
        Switch {
            bit: WINDOW,
            on: leak(lit_b.0),
            off: leak(lit_a.0),
            lamps: leak(vec![window_lamp(WIN_B, Face::NegX)]),
        },
        // Toggle HEARTH: the stove roars.
        Switch {
            bit: HEARTH,
            on: leak(vec![
                Prop::new(FLAME, stove_mouth).scale(3.5),
                Prop::new(FLAME, stove_mouth + v(0.15, 0.0, 0.05))
                    .scale(2.6)
                    .yaw(1.0),
                Prop::new(FLAME, stove_mouth + v(-0.15, 0.0, 0.0))
                    .scale(2.8)
                    .yaw(2.0),
            ]),
            off: &[],
            lamps: leak(vec![Lamp::new(
                stove_mouth + v(-0.4, 0.6, -0.6),
                EMBER,
                500_000.0,
                10.0,
            )]),
        },
        // Toggle VIGIL: every remembered gift's candle, lit.
        Switch {
            bit: VIGIL,
            on: leak(flames),
            off: &[],
            lamps: leak(vec![
                Lamp::new(v(X0 + 0.7, 2.2, -5.9), CANDLE_LIGHT, 160_000.0, 5.0),
                Lamp::new(v(X0 + 0.7, 3.6, -8.6), CANDLE_LIGHT, 160_000.0, 5.0),
            ]),
        },
    ]
}

/// The votive boards and their candles (unlit; `VIGIL` lights them).
fn votives(k: &mut Kit) {
    for (z, y) in [(-5.9, 1.55), (-8.6, 2.95)] {
        k.put(p(SHELF, X0 + 0.05, y, z).yaw(FRAC_PI_2));
        for i in 0..4 {
            let asset = if i % 2 == 0 { VOTIVES } else { VOTIVE };
            k.put(p(asset, X0 + 0.22, y, z - 0.55 + 0.37 * i as f32));
        }
    }
}

fn flashes() -> Vec<Flash> {
    // The sprouts on the shelf boards, which the watering makes jump.
    let mut sprouts = Vec::new();
    for i in 0..6 {
        let z = -6.8 - 1.8 * i as f32;
        sprouts.push(p(SPROUT, X1 - 0.27, 3.05, z + 0.4).yaw(i as f32).scale(0.6));
        sprouts.push(
            p(FLOWER, X1 - 0.25, 2.95, z)
                .yaw(i as f32 * 2.0)
                .scale(0.45),
        );
    }
    // The clay-pot chimes, hung mouth-down at the tunnel's mouth.
    let down = Quat::from_rotation_x(PI);
    let chimes: Vec<Prop> = (0..4)
        .map(|i| {
            p(
                POT,
                -1.0 + 0.28 * i as f32,
                2.4 - 0.1 * (i % 2) as f32,
                -0.7,
            )
            .tilt(down)
            .scale(0.45 + 0.05 * (i % 3) as f32)
        })
        .collect();
    vec![
        // Press KNOCK: the door jumps in its frame, and a light comes and
        // goes behind its peephole. Nobody.
        Flash {
            n: KNOCK,
            lamp: Some(Lamp::new(
                v(X0 + 0.5, UP + 1.6, -13.2),
                CANDLE_LIGHT,
                220_000.0,
                4.0,
            )),
            kick: leak(vec![p(DOOR, X0 + 0.08, UP, -12.75).yaw(FRAC_PI_2)]),
            travel: v(0.05, 0.0, 0.0),
            secs: 1.6,
        },
        // Press WATER: the sprouts on the shelves jump up.
        Flash {
            n: WATER,
            lamp: Some(Lamp::new(v(6.6, 3.4, -10.5), LUMINOUS, 300_000.0, 7.0)),
            kick: leak(sprouts),
            travel: v(0.0, 0.3, 0.0),
            secs: 1.4,
        },
        // Press CHIMES: the pots swing.
        Flash {
            n: CHIMES,
            lamp: Some(Lamp::new(v(-0.6, 2.0, -1.0), FIRE, 80_000.0, 4.0)),
            kick: leak(chimes),
            travel: v(0.18, 0.0, 0.05),
            secs: 1.1,
        },
    ]
}

// ---- The window out ----

fn windows() -> Vec<Window> {
    vec![
        // The crack at the back of the grotto, open to the belt.
        Window {
            at: v(3.125, 0.2, GROTTO_Z + 0.1),
            w: 2.6,
            h: 2.6,
            facing: v(0.0, 0.0, 1.0),
        },
    ]
}
