//! **The derelict** — somebody's grave that drifted into your path.
//!
//! A station's room is its premises: swept, painted, lit, and there next
//! time. A derelict is a crew tender that stopped in the middle of supper,
//! and the whole look is written off that one sentence:
//!
//! - **It has no light of its own.** What you see is what three things
//!   reach: your own ship's light spilling through the seam behind you;
//!   the emergency circuit, which is red, thin and nearly flat; and the
//!   radium paint on the safety hardware — the ladder's rungs, the cargo
//!   ring — which is the one warm-green thing that outlived the crew.
//!   One panel over the table is failing rather than dead. Thump the box
//!   under it and it sputters. Throw the breaker beside it and the power
//!   comes back, cold and thin, all through the ship.
//! - **It is intact and wrong.** The ship lurched, the deck over the hold
//!   gave way, and everything loose went to port: chairs shoved after it,
//!   a locker on its side at the brink, a cup on its side on
//!   the table. A deck plate hangs from the edge into the hold below, and
//!   it is the way down. Supper is still on the trays and still in the
//!   microwave. Beyond the jammed door at the corridor's end the gravity
//!   failed too, and a chair and a mug hang in the dark, quite still.
//! - **Nothing is symmetrical.** The lock is off-centre on the mess, the
//!   collapse is in one corner, the railings round it are bent one way.
//! - **Rime, not violet.** The only accent is the ice of the cryo bay,
//!   where the air froze on its way out. `EERIE` is the game's portent,
//!   and nothing in here is signalling: nobody is watching.
//!
//! What a player meets, mouth first: the lock, with two suits on their
//! hooks and an empty third, and the **cargo ring** you hook salvage to
//! (the handshake). The mess beyond — **the galley** to port, its
//! microwave still holding supper (press: it dings), the long table
//! lit by the failing panel, **the breaker** and **the junction box** on
//! the back bulkhead, the lounge to starboard under a shuttered
//! **viewport** (its lever raises the shutter onto the stars and your own
//! hull). The collapse in the port aft corner drops to **the hold**, red
//! from below, where the cryo pods stand along the hull (the one sealed
//! pod's **purge valve** makes it hiss), and the cargo it was carrying is
//! strapped down forward. The hatch and its ladder are the other way
//! down. Aft, the corridor runs off past your light to **the flight
//! recorder** at its end (it plays), past the one cabin anyone slept in.
//!
//! Its net is `space_trucking::sim::hosts::wreck`; everything here is in
//! its frame, in metres (the mouth at the origin, the depth to −Z, Y up).

// Layout arithmetic reads as `start + i * step`; fused forms would hide it.
#![allow(clippy::suboptimal_flops)]

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::*;

use space_trucking::sim::hosts::ship::STOREY;
use space_trucking::sim::hosts::wreck::{BLACKBOX, CRYO, DING, POWER, SHUTTER, THUMP};
use space_trucking::sim::room::{Chart, Plane};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;
use crate::room::{chart_frame, metres};

/// The derelict's look, built once.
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

/// The kit's module.
const M: f32 = 2.5;
/// Half a kit wall plate's thickness.
const HALF: f32 = 0.11;
/// The hold's deck, a storey down.
fn down() -> f32 {
    -metres(i64::from(STOREY))
}
/// The deckhead over the mess and the corridor.
const ROOF: f32 = 3.0;
/// The galley counter's worktop.
const COUNTER_TOP: f32 = 0.92;

/// The mess's hull: port, starboard, the near bulkhead and the back.
const X0: f32 = -7.5;
const X1: f32 = 5.0;
const ZN: f32 = -2.5;
const ZB: f32 = -12.5;
/// The collapse: no deck over x −7.5..−2.5, z −12.5..−7.5.
const HOLE_X: f32 = -2.5;
const HOLE_Z: f32 = -7.5;
/// The fallen plate: x −6.25..−3.75, from the hole's near edge down to
/// the hold's deck at z −11.25.
const PLATE_X: f32 = -6.25;
const PLATE_FOOT: f32 = -11.25;
/// The hatch: x 2.5..3.75, z −11.25..−10.
const HATCH_X: f32 = 2.5;
const HATCH_Z: f32 = -11.25;
/// The corridor: x 2.5..5, from the back bulkhead to its jammed door.
const CX: f32 = 3.75;
const CORRIDOR_END: f32 = -22.5;
/// The viewport's module on the starboard hull, z −7.5..−5.
const VIEW_Z: f32 = -6.25;

/// The yaws that run a kit piece's own +X along a wall, named for the
/// way the wall faces.
const FACE_NEG_Z: f32 = 0.0;
const FACE_POS_Z: f32 = PI;
const FACE_POS_X: f32 = -FRAC_PI_2;
const FACE_NEG_X: f32 = FRAC_PI_2;
/// The yaws that turn a prop's own front (+Z) to look the named way.
const LOOK_POS_X: f32 = FRAC_PI_2;
const LOOK_NEG_X: f32 = -FRAC_PI_2;

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, v(x, y, z))
}

/// A piece's own +Y laid along `dir` — a ladder leant, a cable hung.
fn lean(dir: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, dir.normalize())
}

// ---- Assets ----

// The structural kit (the ship's own).
const FLOOR: &str = "sm_bld_base_floor_combined_01";
const FLOOR_HALF: &str = "sm_bld_base_floor_half_01";
const FLOOR_QUARTER: &str = "wreck_floor_quarter";
const CEILING: &str = "sm_bld_base_ceiling_01";
const CEILING_HALF: &str = "sm_bld_base_ceiling_half_01";
const CEILING_QUARTER: &str = "wreck_ceiling_quarter";
const WALL: &str = "sm_bld_base_wall_01";
const QUARTER: &str = "sm_bld_base_wall_quarter_01";
const BAY: &str = "sm_bld_wall_window_02";
const RAIL: &str = "sm_bld_railing_01";
const RAIL_HALF: &str = "sm_bld_railing_half_01";
const PIPE: &str = "sm_prop_pipe_straight_full_01";
const BUNDLE: &str = "sm_prop_pipe_large_bundle_01";
const BAR_LIGHT: &str = "sm_prop_light_03";
const PANEL: &str = "sm_bld_light_ceiling_02";
const SUIT: &str = "sm_prop_space_suit_01";
const LOCKER: &str = "sm_prop_locker_01";
const BUNK: &str = "sm_prop_bunk_bed_01";
const LEVER: &str = "sm_prop_lever_01";
const GREEBLE: &str = "sm_prop_greeble_06";
const EXTINGUISHER: &str = "sm_prop_extinguisher_02";
const REACTOR: &str = "sm_bld_wall_reactor_02";
const PLUSH: &str = "plush_crab";

// The derelict's own.
const POD: &str = "wreck_cryopod";
/// How far a pod stood on end reaches under its origin: what it is set
/// up by to stand on the hold's deck rather than in it.
const POD_FOOT: f32 = 0.046;
const POD_OPEN: &str = "wreck_cryopod_broken";
const POD_RAIL: &str = "wreck_cryo_rail";
const TABLE: &str = "wreck_table";
const CHAIR: &str = "wreck_chair";
const STOOL: &str = "wreck_stool";
const TRAY: &str = "wreck_tray";
const MEAL: &str = "wreck_tray_food";
const CUP: &str = "wreck_cup";
const MUG: &str = "wreck_mug";
const BOWL: &str = "wreck_bowl";
const SPOON: &str = "wreck_spoon";
const DRINKS: &str = "wreck_drink";
const MICROWAVE: &str = "wreck_microwave";
const COUNTER: &str = "wreck_galley";
const STOVE: &str = "wreck_stove";
const LADDER: &str = "wreck_ladder";
const DEBRIS: &str = "wreck_floor_panel";
const BROKEN_PIPE: &str = "wreck_pipe_broken";
const CABLES: &str = "wreck_cable_pile";
const CABLE_LOOP: &str = "wreck_cable_hang";
const CABLE_DROOP: &str = "wreck_cable_droop";
const CABLE_LONG: &str = "wreck_cable_long";
const BOARD: &str = "wreck_board_game";
const SOFA: &str = "wreck_sofa";
const PHOTO: &str = "wreck_photo";
const BLANKET: &str = "wreck_blanket";
const RECORDER: &str = "power_cell";
const DECK: &str = "wreck_dock";
const SHUTTER_PLATE: &str = "wreck_shutter";
const DOOR_FRAME: &str = "wreck_door_frame";
const DOOR_L: &str = "wreck_door_l";
const DOOR_R: &str = "wreck_door_r";
const CABIN_DOOR: &str = "wreck_cabin_door";
const BULB: &str = "wreck_bulb";
const WALL_LIGHT: &str = "cargo_wall_lamp_3";
const TROLLEY: &str = "wreck_trolley";
const CRATE: &str = "wreck_crate";
const CRATE_SMALL: &str = "wreck_crate_small";
const STEREO: &str = "wreck_stereo";
const BOOK: &str = "wreck_book";
const BIN: &str = "wreck_bin";
const MEDKIT: &str = "cargo_medicine_2";
const ANCHOR: &str = "wreck_chain_anchor";
const CHAIN: &str = "wreck_chain";
const HOOK: &str = "wreck_hook";
const JUNCTION: &str = "wreck_junction";

// ---- The kit ----

/// A growing list of props, with the kit's own placement helpers.
struct Kit(Vec<Prop>);

impl Kit {
    fn put(&mut self, prop: Prop) {
        self.0.push(prop);
    }

    /// `count` copies of `prop`, each `step` further on.
    fn run(&mut self, prop: Prop, step: Vec3, count: u32) {
        for i in 0..count {
            let mut next = prop;
            next.at += step * i as f32;
            self.put(next);
        }
    }

    /// One flat tile over `[x, x + w] × [z, z + d]` at height `y`, `w`
    /// and `d` each a whole or a half module.
    fn flat(&mut self, floor: bool, at: (f32, f32, f32), width: f32, depth: f32) {
        let (x, y, z) = at;
        let (full, half, quarter) = if floor {
            (FLOOR, FLOOR_HALF, FLOOR_QUARTER)
        } else {
            (CEILING, CEILING_HALF, CEILING_QUARTER)
        };
        let (wide, deep) = (width > M * 0.75, depth > M * 0.75);
        match (wide, deep) {
            (true, true) => self.put(p(full, x, y, z)),
            (true, false) => self.put(p(half, x, y, z)),
            // A half tile turned a quarter: its run along −Z from its
            // far corner.
            (false, true) => self.put(p(half, x, y, z + M).yaw(FRAC_PI_2)),
            (false, false) => self.put(p(quarter, x, y, z)),
        }
    }

    /// Tile `[x0, x1] × [z0, z1]` at height `y`, whole modules from the
    /// low corner and a half where a run is two cells over.
    fn tiles(&mut self, floor: bool, (x0, x1): (f32, f32), y: f32, (z0, z1): (f32, f32)) {
        for (dx, wx) in spans(x1 - x0) {
            for (dz, wz) in spans(z1 - z0) {
                self.flat(floor, (x0 + dx, y, z0 + dz), wx, wz);
            }
        }
    }
}

/// **How a run of `length` metres is tiled**: whole modules from its
/// start, then a half module where it runs two cells over. Each entry is
/// an offset and that piece's length. Counted in half modules, so the
/// tiling is integer arithmetic and never a float walked to a bound.
fn spans(length: f32) -> Vec<(f32, f32)> {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    // a length is positive and small
    let halves = (length / (M * 0.5)).round() as u32;
    (0..halves / 2)
        .map(|i| (i as f32 * M, M))
        .chain((halves % 2 == 1).then_some(((halves / 2) as f32 * M, M * 0.5)))
        .collect()
}

/// The yaw that turns a kit piece's own +X onto `along` (horizontal).
fn yaw_onto(along: Vec3) -> f32 {
    (-along.z).atan2(along.x)
}

fn props() -> Vec<Prop> {
    let mut k = Kit(Vec::new());
    fabric(&mut k);
    lock(&mut k);
    galley(&mut k);
    table(&mut k);
    lounge(&mut k);
    collapse(&mut k);
    back_bulkhead(&mut k);
    hatch(&mut k);
    hold(&mut k);
    pods(&mut k);
    corridor(&mut k);
    beyond(&mut k);
    cabin(&mut k);
    k.0
}

// ---- The fabric ----

/// **The fabric, off the net**: every deck and deckhead chart tiled with
/// the kit, every wall chart that stands on a deck plated, the hold's
/// deckhead hung under the mess's deck, and the lock roofed. The far end
/// of the corridor is a door, not a plate (see [`corridor`]).
fn fabric(k: &mut Kit) {
    let net = space_trucking::sim::hosts::wreck::net();
    let frame = Transform::IDENTITY;
    for chart in net.charts {
        match chart.plane {
            Plane::Floor | Plane::Ceiling => {
                let (corner, across, deep) = chart_frame(&frame, chart);
                let far = corner + across + deep;
                let (lo, hi) = (corner.min(far), corner.max(far));
                k.tiles(
                    chart.plane == Plane::Floor,
                    (lo.x, hi.x),
                    lo.y,
                    (lo.z, hi.z),
                );
                if chart.plane == Plane::Floor && lo.y.abs() < 0.05 && lo.z < ZN - 0.05 {
                    // Over the hold: its deckhead is this deck's underside.
                    if hi.z <= ZN + 0.05 && lo.z >= ZB - 0.05 && hi.x <= X1 + 0.05 {
                        k.tiles(false, (lo.x, hi.x), -0.1, (lo.z, hi.z));
                    }
                }
            }
            Plane::Wall => plate(k, chart, &frame),
        }
    }
    // The hold's deck under the plate and the ladder, where nobody can
    // stand.
    k.tiles(true, (PLATE_X, PLATE_X + M), down(), (PLATE_FOOT, HOLE_Z));
    k.tiles(
        true,
        (HATCH_X, HATCH_X + M * 0.5),
        down(),
        (HATCH_Z, HATCH_Z + M * 0.5),
    );
    // The lock's deckhead, which the net leaves out.
    k.tiles(false, (-2.5, 2.5), ROOF, (ZN, 0.0));
    // The cabin's.
    k.tiles(false, (5.0, 7.5), ROOF, (-20.0, -15.0));
}

/// Plate one wall chart, if it stands on a deck.
fn plate(k: &mut Kit, chart: &Chart, frame: &Transform) {
    let (corner, u, v) = chart_frame(frame, chart);
    let bottom = corner + v;
    let deck = bottom.y;
    if deck.abs() > 0.05 && (deck - down()).abs() > 0.05 {
        return;
    }
    let along = u.normalize();
    let inward = u.cross(v).normalize();
    // The corridor's far end is the jammed door.
    if inward.z > 0.5 && bottom.z < CORRIDOR_END + 0.05 {
        return;
    }
    let yaw = yaw_onto(along);
    let behind = -inward * HALF;
    for (s, len) in spans(u.length()) {
        let at = bottom + along * s + behind;
        if len > M * 0.75 {
            let mid = at + along * (M * 0.5);
            let glass = inward.x < -0.5 && deck.abs() < 0.05 && (mid.z - VIEW_Z).abs() < 0.1;
            k.put(Prop::new(if glass { BAY } else { WALL }, at).yaw(yaw));
        } else {
            for rise in [0.0, 1.5] {
                k.put(Prop::new(QUARTER, at + Vec3::Y * rise).yaw(yaw));
            }
        }
    }
}

// ---- The lock ----

/// **The lock**: two suits on their hooks and an empty third, the cargo
/// ring by the seam (the handshake, x 2.5, z −1.25..−0.6), and the inner
/// door's top leaf jammed in its slot overhead.
fn lock(k: &mut Kit) {
    // Suits on the port wall, facing in; the third hook bare.
    k.put(p(SUIT, -2.36, 0.85, -0.6).yaw(LOOK_POS_X));
    k.put(p(SUIT, -2.36, 0.85, -1.3).yaw(LOOK_POS_X + 0.12));
    k.put(p(HOOK, -2.45, 2.35, -2.0).yaw(LOOK_POS_X));
    // The cargo ring: an anchor plate on the hull, a chain off it, the
    // hook at its end, and a coil of slack on the deck.
    k.put(p(ANCHOR, 2.5, 2.05, -0.95).yaw(LOOK_NEG_X));
    k.put(p(CHAIN, 2.4, 2.0, -0.95).scale(0.88));
    k.put(p(HOOK, 2.4, 0.053, -0.95).yaw(LOOK_NEG_X + 0.5));
    k.put(p(EXTINGUISHER, 2.5, 0.55, -2.1).yaw(LOOK_NEG_X));
    // The inner door, x −1.25..1.25 at z −2.5: its top leaf stuck a hand
    // above head height.
    k.put(p(SHUTTER_PLATE, 0.0, 3.25, ZN));
}

// ---- The galley ----

/// **The galley** down the port hull, x −7.5, z −7.5..−2.5: the counter
/// and its sink, the stove, the ration hub, the drinks machine with its
/// glow, and the microwave (the press, z −4.4..−3.75), supper still in
/// it.
fn galley(k: &mut Kit) {
    k.put(p(COUNTER, X0 + 0.6, 0.0, -5.6).yaw(LOOK_POS_X));
    k.put(p(STOVE, X0 + 0.4, COUNTER_TOP, -6.3).yaw(LOOK_POS_X));
    // (The microwave is the press's kick, and stands with it.)
    k.put(p(DRINKS, X0 + 0.3, COUNTER_TOP, -5.55).yaw(LOOK_POS_X));
    k.put(p(LOCKER, X0 + 0.02, 0.0, -3.1).yaw(LOOK_POS_X));
    k.put(p(BIN, X0 + 0.3, 0.0, -7.2).yaw(1.0));
    // A pot on the stove, a tray abandoned on the counter.
    k.put(p(BOWL, X0 + 0.45, COUNTER_TOP + 0.2, -6.3));
    k.put(p(TRAY, X0 + 0.75, COUNTER_TOP, -5.1).yaw(0.3));
}

// ---- The table ----

/// **The mess table**, mid-meal: two tables pushed end to end, five
/// trays with supper on them, cups, one on its side; the chairs shoved
/// to port when the ship lurched, two over, and one far back from where
/// somebody stood up and left.
fn table(k: &mut Kit) {
    let (x, z) = (0.0, -5.6);
    k.put(p(TABLE, x - 0.74, 0.48, z - 0.585));
    k.put(p(TABLE, x + 0.74, 0.48, z - 0.585));
    let top = 0.7;
    for (i, &(tx, tz, yaw)) in [
        (-1.1, -5.95, 0.1),
        (-0.2, -5.95, -0.06),
        (0.8, -5.95, 0.2),
        (-0.7, -5.25, PI + 0.1),
        (0.5, -5.25, PI - 0.15),
    ]
    .iter()
    .enumerate()
    {
        k.put(p(TRAY, tx, top, tz).yaw(yaw));
        if i != 2 {
            k.put(p(MEAL, tx, top + 0.01, tz).yaw(yaw));
        }
        k.put(p(SPOON, tx + 0.22, top + 0.03, tz + 0.05).yaw(yaw + 0.4));
    }
    k.put(p(CUP, -0.75, top, -5.6));
    k.put(p(MUG, 1.2, top, -5.45));
    // The one on its side, and what it spilled.
    k.put(
        p(CUP, 0.15, top + 0.06, -5.55)
            .yaw(2.2)
            .tilt(Quat::from_rotation_z(FRAC_PI_2)),
    );
    k.put(p(BOWL, 0.3, top, -5.95));
    // The chairs.
    k.put(p(CHAIR, -1.2, 0.0, -6.55).yaw(0.25));
    k.put(p(CHAIR, -0.15, 0.0, -6.65).yaw(-0.2));
    k.put(
        p(CHAIR, 1.0, 0.5, -6.9)
            .yaw(0.6)
            .tilt(Quat::from_rotation_x(-FRAC_PI_2)),
    );
    k.put(p(CHAIR, -0.9, 0.0, -4.55).yaw(PI + 0.3));
    k.put(
        p(CHAIR, -2.3, 0.31, -4.9)
            .yaw(PI - 0.9)
            .tilt(Quat::from_rotation_z(FRAC_PI_2)),
    );
    k.put(p(CHAIR, 1.9, 0.0, -3.4).yaw(PI - 0.6));
    k.put(p(STOOL, -3.2, 0.0, -6.8));
}

// ---- The lounge ----

/// **The lounge** to starboard, under the viewport: the corner sofa,
/// the board game abandoned, the boombox, somebody's crab.
fn lounge(k: &mut Kit) {
    k.put(p(SOFA, X1 - 0.46, 0.0, -4.3).yaw(LOOK_NEG_X));
    k.put(p(PLUSH, X1 - 0.6, 0.45, -3.6).yaw(-1.2).scale(0.5));
    k.put(p(STOOL, 3.3, 0.0, -4.6));
    k.put(p(BOARD, 3.3, 0.49, -4.6).yaw(0.4).scale(0.8));
    k.put(p(STEREO, 2.7, 0.0, -2.9).yaw(PI - 0.5));
    // Lockers aft of the viewport, under the wall lamps.
    k.put(p(LOCKER, X1 - 0.02, 0.0, -8.6).yaw(LOOK_NEG_X));
    k.put(p(LOCKER, X1 - 0.04, 0.0, -9.5).yaw(LOOK_NEG_X - 0.08));
    k.put(p(MEDKIT, X1, 1.5, -2.95).yaw(LOOK_NEG_X));
}

// ---- The collapse ----

/// **The collapse**: the mess's deck gave way over the port aft corner.
/// One plate hangs from the near edge down to the hold's deck — the way
/// down — and the rest lies at its foot. The railing round the drop is
/// bent out over it, a pipe from the deckhead snapped and hanging, and
/// the cables that ran under the deck dangle into the dark.
fn collapse(k: &mut Kit) {
    let drop = -down();
    let run = HOLE_Z - PLATE_FOOT;
    let slope = Vec3::new(0.0, drop, run).normalize();
    let tilt = Quat::from_rotation_x(-(drop / run).atan());
    let stretch = drop.hypot(run) / (2.0 * M);
    // The plate, as two tiles from its foot up to the hinge.
    for i in 0..2 {
        let at = v(PLATE_X, down() + 0.08, PLATE_FOOT) + slope * (i as f32 * M * stretch);
        k.put(Prop::new(FLOOR, at).tilt(tilt).scale(stretch));
    }
    // Debris at the plate's foot.
    k.put(
        p(DEBRIS, -6.9, down() + 0.02, -12.2)
            .yaw(0.4)
            .tilt(Quat::from_rotation_z(0.35)),
    );
    k.put(
        // Tipped up on one edge, which is 0.42 m under its origin at this
        // tilt: that edge on the deck, not buried in it.
        p(DEBRIS, -3.5, down() + 0.52, -12.0)
            .yaw(-0.5)
            .tilt(Quat::from_rotation_x(0.4)),
    );
    k.put(p(CABLES, -4.8, down(), -12.3).yaw(0.8));
    // The railing: one run along the starboard edge bent out over the
    // drop, the near edge's railing gone except a stub.
    k.put(
        p(RAIL, HOLE_X + 0.05, 0.0, HOLE_Z - 2.5)
            .yaw(FACE_POS_X)
            .tilt(Quat::from_rotation_z(0.0)),
    );
    k.put(
        p(RAIL, HOLE_X + 0.05, 0.0, ZB)
            .yaw(FACE_POS_X)
            .tilt(Quat::from_rotation_x(0.0))
            .tilt(Quat::from_rotation_z(0.55)),
    );
    k.put(p(RAIL_HALF, X0, 0.0, HOLE_Z + 0.05));
    k.put(p(RAIL_HALF, -3.75, 0.0, HOLE_Z + 0.05).tilt(Quat::from_rotation_x(0.6)));
    // The snapped pipe from the deckhead, and cables down into the hold.
    k.put(
        p(BROKEN_PIPE, -5.0, 2.2, -9.5)
            .yaw(0.3)
            .tilt(Quat::from_rotation_x(0.5)),
    );
    k.put(p(CABLE_LONG, -4.0, -1.0, -9.8));
    k.put(p(CABLE_LONG, -6.8, -0.6, -10.6).tilt(Quat::from_rotation_z(0.15)));
    // Its slack on the hold's deck, not through it.
    k.put(p(CABLE_LOOP, -3.0, -1.32, -8.0).yaw(FRAC_PI_2));
    // A locker, slid to the brink and on its side.
    k.put(
        p(LOCKER, -1.2, 0.43, -9.6)
            .yaw(0.45)
            .tilt(Quat::from_rotation_z(FRAC_PI_2)),
    );
}

// ---- The back bulkhead ----

/// **The back bulkhead** behind the table: the breaker (the toggle, x
/// −1.9..−1.25) with its lever and its red lamp, the junction box (the
/// press, x 0..0.6), and the failing panel hanging by its cable over
/// them.
fn back_bulkhead(k: &mut Kit) {
    k.put(p(GREEBLE, -2.6, 0.0, ZB + 0.12).scale(0.8));
    k.put(p(JUNCTION, 0.95, 1.5, ZB));
    k.put(p(JUNCTION, -2.25, 1.5, ZB));
    // Its cage's back is its origin: on the bulkhead.
    k.put(p(BULB, -1.55, 2.35, ZB).tilt(Quat::from_rotation_x(FRAC_PI_2)));
    // The failing panel: one corner still on its bracket, the other end
    // hanging on its cable.
    k.put(p(CABLE_LOOP, 0.6, 2.2, -9.6).yaw(0.2));
    // The deckhead's own panels, dead, and one gone from its frame.
    for (x, z) in [(-5.6, -4.0), (2.6, -4.0), (2.6, -10.8)] {
        k.put(p(PANEL, x, ROOF - 0.01, z));
    }
    // Pipes along the bulkhead's top.
    k.run(
        p(PIPE, -2.5, 2.7, ZB + 0.25).yaw(FACE_NEG_X),
        v(2.5, 0.0, 0.0),
        2,
    );
}

// ---- The hatch ----

/// **The hatch** to the hold, x 2.5..3.75, z −11.25..−10: a railing on
/// its port side, radium on its lip, and the ladder leant from the
/// hold's deck to its aft edge.
fn hatch(k: &mut Kit) {
    let foot = v(HATCH_X + 0.62, down(), HATCH_Z + 1.2);
    let head = v(HATCH_X + 0.62, 0.0, HATCH_Z);
    let rise = head - foot;
    k.put(
        Prop::new(LADDER, foot)
            .tilt(lean(rise))
            .scale(rise.length() / 2.79),
    );
    k.put(p(RAIL_HALF, HATCH_X, 0.0, HATCH_Z).yaw(FACE_POS_X));
    k.put(p(BULB, HATCH_X + 0.15, 0.02, HATCH_Z - 0.1));
}

// ---- The hold ----

/// **The hold**, a storey down under the mess: the cargo it was carrying
/// strapped down forward round the two stock bays, the dead reactor in
/// the starboard hull, the main along the aft wall, and the debris of the
/// collapse at the plate's foot.
fn hold(k: &mut Kit) {
    let y = down();
    // Cargo forward, round the bays (x −5..−2.5 and 0..2.5, z −5..−3.75).
    k.put(p(CRATE, -7.0, y, -3.4).yaw(FACE_POS_X));
    k.put(p(CRATE, -7.0, y + 0.68, -3.4).yaw(FACE_POS_X + 0.1));
    k.put(p(CRATE_SMALL, -6.5, y, -4.6).yaw(0.3));
    k.put(p(CRATE, -1.4, y, -3.0).yaw(0.1));
    k.put(p(CRATE, -1.4, y + 0.68, -3.0).yaw(-0.15));
    k.put(p(CRATE_SMALL, -1.6, y + 1.36, -3.0).yaw(0.5));
    k.put(p(CRATE, 3.6, y, -3.4).yaw(FACE_NEG_X));
    k.put(p(CRATE_SMALL, 3.9, y, -4.7).yaw(-0.4));
    k.put(
        // On its side, its flank 0.316 m under its origin: on the deck.
        p(TROLLEY, -1.2, y + 0.316, -6.5)
            .yaw(1.9)
            .tilt(Quat::from_rotation_z(-FRAC_PI_2)),
    );
    // The reactor, cold, in the starboard hull.
    k.put(p(REACTOR, X1 + 2.52, y, -7.5).yaw(FRAC_PI_2));
    // Cargo chains hanging slack from the deckhead.
    k.put(p(CHAIN, -3.3, -0.15, -4.9));
    // (The shorter one's top is nearer its origin: set up to the plate.)
    k.put(p(CHAIN, 0.2, -0.13, -5.1).scale(0.8));
    // The main along the aft wall, its back on the plate (0.29 m behind
    // its origin at this size; at 0.6 it stood a foot off it on nothing).
    k.put(p(BUNDLE, -2.5, y + 2.3, ZB + 0.29).scale(0.5));
}

/// **The cryo bay** along the hold's port hull, under the collapse: four
/// pods stood on end on their rail, the third broken open and empty,
/// the second sealed (its purge valve is the press, z −9.4..−8.75).
fn pods(k: &mut Kit) {
    let y = down();
    let stand = Quat::from_rotation_x(-FRAC_PI_2);
    for (i, z) in [-11.9, -10.6, -9.3, -6.4].into_iter().enumerate() {
        let asset = if i == 2 { POD_OPEN } else { POD };
        if i == 1 {
            continue;
        }
        // Stood on end, a pod's foot is 0.046 m under its origin.
        k.put(
            Prop::new(asset, v(X0 + 0.3, y + POD_FOOT, z))
                .yaw(FACE_POS_X)
                .tilt(stand),
        );
    }
    k.put(p(POD_RAIL, X0 + 0.1, y, -12.4));
    k.put(p(POD_RAIL, X0 + 0.1, y, -5.0));
    k.put(p(BLANKET, -6.0, y, -8.0).yaw(0.7));
}

// ---- The corridor ----

/// **The corridor** aft, x 2.5..5: emergency strips along its deckhead
/// fading out, cables down, a tipped trolley, the cabin's door slid half
/// open, and at its end the pressure door jammed a hand's width apart,
/// with the flight recorder in front of it (the toggle, x 4.4..5).
fn corridor(k: &mut Kit) {
    // A strip runs 0.12 m from its origin toward the port plate (x 2.5):
    // set so it meets it (at 2.65 they hung three centimetres off it).
    for z in [-14.0, -17.5, -21.0] {
        k.put(p(BAR_LIGHT, 2.62, 2.85, z).yaw(FACE_POS_X));
    }
    k.run(p(PIPE, 2.75, 2.5, ZB).yaw(0.0), v(0.0, 0.0, -2.5), 4);
    // A loop of cable down from the deckhead: its ends are its top, so
    // they are pinned at the deckhead (at 1.9 m the loop hung at chest
    // height with both ends in the air).
    k.put(p(CABLE_DROOP, 3.0, ROOF, -15.0).yaw(FACE_POS_X));
    k.put(p(CABLES, 4.2, 0.0, -19.5).yaw(1.3));
    // A suit, sat down against the wall where its wearer stopped.
    k.put(
        // (Leant back at this tilt, the suit is 0.75 m deep: set out from
        // the plate so its shoulders meet it, not a third of a metre
        // through it into the void.)
        p(SUIT, 3.07, 0.35, -20.4)
            .yaw(LOOK_POS_X + 0.3)
            .tilt(Quat::from_rotation_x(-0.25)),
    );
    // The cabin's door, slid most of the way into the wall.
    k.put(p(CABIN_DOOR, X1 + 0.05, 0.0, -15.85).yaw(FRAC_PI_2));
    // The far end: the pressure door, its two leaves jammed apart.
    k.put(p(DOOR_FRAME, 2.5, 0.0, CORRIDOR_END - 0.17).scale(0.97));
    k.put(p(DOOR_L, 3.66, 0.0, CORRIDOR_END - 0.17).scale(0.95));
    k.put(p(DOOR_R, 3.84, 0.0, CORRIDOR_END - 0.17).scale(0.95));
    // The flight recorder, dragged here on its cable, and its dock.
    k.put(
        // The cell is boxed about its middle: half its height up, so it
        // lies on the deck rather than half through it.
        p(RECORDER, 4.3, 0.294, CORRIDOR_END + 0.7)
            .yaw(0.3)
            .scale(0.6),
    );
    // The dock on the door's frame (whose face is 0.01 m short of the
    // door's line), its back 0.024 m behind its origin.
    k.put(p(DECK, 4.7, 1.0, CORRIDOR_END + 0.015));
    k.put(
        p(CABLE_DROOP, 4.4, 0.0, CORRIDOR_END + 0.3)
            .yaw(FACE_NEG_Z)
            .scale(0.35),
    );
}

/// **Where the gravity failed**: the corridor past the jammed door, as a
/// box in the derelict's frame, deck to deckhead. What is put here hangs
/// where it drifted, held by nothing, on purpose; `crate::rest` lets it.
#[cfg(test)]
#[must_use]
pub fn weightless() -> (Vec3, Vec3) {
    (
        v(2.5, 0.0, CORRIDOR_END - 2.0 * M),
        v(5.0, ROOF, CORRIDOR_END - 0.2),
    )
}

/// **Past your light**: through the jammed door the corridor goes on,
/// and the gravity did not. A chair and a mug hang in the dark.
fn beyond(k: &mut Kit) {
    // Two modules of it: as far as the hull goes (any further and the
    // corridor stood out of the derelict's side, in the void).
    let end = CORRIDOR_END - 2.0 * M;
    k.tiles(true, (2.5, 5.0), 0.0, (end, CORRIDOR_END));
    k.tiles(false, (2.5, 5.0), ROOF, (end, CORRIDOR_END));
    for i in 0..2 {
        let z = end + i as f32 * M;
        k.put(p(WALL, 2.5 - HALF, 0.0, z).yaw(FACE_POS_X));
        k.put(p(WALL, 5.0 + HALF, 0.0, z + M).yaw(FACE_NEG_X));
    }
    // The end plate faces back up the corridor, so its run is −X: from
    // the corridor's starboard side. Stood from its port side it ran off
    // beside the corridor, and the end through the jammed leaves was the
    // void.
    k.put(p(WALL, 5.0, 0.0, end - HALF).yaw(FACE_POS_Z));
    k.put(
        p(CHAIR, 3.5, 1.1, -26.0)
            .yaw(0.8)
            .tilt(Quat::from_rotation_x(0.9) * Quat::from_rotation_z(0.4)),
    );
    k.put(p(MUG, 4.1, 1.7, -24.2).tilt(Quat::from_rotation_z(1.2)));
    k.put(p(BOOK, 3.2, 0.6, -26.6).tilt(Quat::from_rotation_x(1.4)));
}

// ---- The cabin ----

/// **The one cabin** anybody slept in: the bunk aft, a blanket kicked
/// off, a photograph on the shelf, a book face down, and the stock bay
/// by the door where the crew's mail was kept (x 6.25..7.5,
/// z −16.25..−15).
fn cabin(k: &mut Kit) {
    k.put(p(BUNK, 7.5 - 0.9, 0.0, -18.7));
    k.put(p(BLANKET, 6.4, 0.0, -17.0).yaw(-0.6));
    k.put(p(CRATE_SMALL, 5.35, 0.0, -19.6).yaw(0.2));
    k.put(p(PHOTO, 5.35, 0.49, -19.6).yaw(0.6));
    k.put(p(BOOK, 5.6, 0.0, -19.4).yaw(1.1));
    k.put(p(WALL_LIGHT, 7.5, 1.5, -17.1).yaw(LOOK_NEG_X));
}

// ---- Light ----

/// Your own ship's light, through the seam.
const SEAM: Color = Color::srgb(1.0, 0.82, 0.6);
/// The emergency circuit.
const EMERGENCY: Color = Color::srgb(1.0, 0.16, 0.1);
/// The corridor's strips, on the last of their charge.
const AMBER: Color = Color::srgb(1.0, 0.5, 0.18);
/// The failing panel.
const FAILING: Color = Color::srgb(0.72, 0.85, 1.0);
/// The power, back.
const MAINS: Color = Color::srgb(0.86, 0.92, 1.0);
/// Radium paint.
const RADIUM: Color = Color::srgb(0.55, 1.0, 0.35);
/// Rime: the cryo bay.
const RIME: Color = Color::srgb(0.55, 0.8, 1.0);
/// The flight recorder's playback.
const PLAYBACK: Color = Color::srgb(1.0, 0.68, 0.25);
/// The stars, through the viewport.
const STARLIGHT: Color = Color::srgb(0.65, 0.75, 1.0);
/// The bunk's reading lamp, on its battery.
const READING: Color = Color::srgb(1.0, 0.75, 0.45);

fn lamps() -> Vec<Lamp> {
    let y = down();
    vec![
        // The seam: your ship's light, in through the lock.
        Lamp::new(v(0.0, 2.2, 0.2), SEAM, 320_000.0, 11.0),
        Lamp::new(v(0.3, 1.4, -2.0), SEAM, 90_000.0, 6.0),
        // The failing panel over the table.
        Lamp::new(v(0.1, 2.1, -8.8), FAILING, 90_000.0, 7.0),
        // The emergency lamp over the breaker.
        Lamp::new(v(-1.55, 2.2, ZB + 0.4), EMERGENCY, 120_000.0, 7.0),
        // The hold, red, up through the collapse: one over the plate's
        // foot, one in the corner past the pods.
        Lamp::new(v(-3.0, y + 2.4, -11.6), EMERGENCY, 360_000.0, 10.0),
        Lamp::new(v(-6.8, y + 0.6, -12.0), EMERGENCY, 120_000.0, 6.0),
        // The drinks machine's last glow, in the galley.
        Lamp::new(v(X0 + 0.8, 1.5, -5.55), RADIUM, 40_000.0, 4.0),
        // The cargo bay forward in the hold.
        Lamp::new(v(-1.0, y + 2.4, -4.6), AMBER, 220_000.0, 9.0),
        // Rime in the cryo bay.
        Lamp::new(v(-6.3, y + 1.8, -8.0), RIME, 200_000.0, 6.0),
        // The corridor's strips, fading out.
        Lamp::new(v(3.0, 2.6, -14.0), AMBER, 70_000.0, 6.0),
        Lamp::new(v(3.0, 2.6, -18.0), AMBER, 45_000.0, 5.0),
        // Past the jammed door, far off.
        Lamp::new(v(3.75, 1.4, -30.0), EMERGENCY, 60_000.0, 8.0),
        // Radium: the hatch's lip, the cargo ring.
        Lamp::new(v(HATCH_X + 0.3, 0.35, HATCH_Z - 0.2), RADIUM, 30_000.0, 3.5),
        Lamp::new(v(2.2, 1.7, -0.95), RADIUM, 18_000.0, 2.5),
        // Radium on the ladder's rungs, down the hatch.
        Lamp::new(
            v(HATCH_X + 0.62, y + 1.4, HATCH_Z + 0.4),
            RADIUM,
            40_000.0,
            3.5,
        ),
        // The cabin's reading lamp.
        Lamp::new(v(7.0, 1.5, -17.1), READING, 70_000.0, 5.0),
    ]
}

// ---- The toys ----

/// The hanging panel, which the thump jolts.
fn hanging_panel() -> Prop {
    p(PANEL, -0.1, 2.9, -9.6)
        .yaw(0.2)
        .tilt(Quat::from_rotation_x(1.0))
}

fn switches() -> Vec<Switch> {
    let y = down();
    let lever = |up: bool| {
        p(LEVER, -2.25, 1.5, ZB + 0.1).tilt(if up {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_x(PI)
        })
    };
    let shutter = |raised: bool| {
        p(
            SHUTTER_PLATE,
            X1 - 0.08,
            if raised { 3.4 } else { 2.2 },
            VIEW_Z,
        )
        .yaw(FACE_NEG_X)
    };
    vec![
        // Toggle POWER: the mains come back, cold and thin.
        Switch {
            bit: POWER,
            on: leak(vec![lever(true)]),
            off: leak(vec![lever(false)]),
            lamps: leak(vec![
                Lamp::new(v(-2.0, 2.7, -5.0), MAINS, 380_000.0, 12.0),
                Lamp::new(v(1.5, 2.7, -9.8), MAINS, 260_000.0, 10.0),
                Lamp::new(v(0.0, 2.7, -1.2), MAINS, 90_000.0, 6.0),
                Lamp::new(v(CX, 2.7, -17.0), MAINS, 220_000.0, 10.0),
                Lamp::new(v(-1.0, y + 2.6, -8.0), MAINS, 360_000.0, 12.0),
            ]),
        },
        // Toggle SHUTTER: the viewport's shutter grinds up.
        Switch {
            bit: SHUTTER,
            on: leak(vec![shutter(true)]),
            off: leak(vec![shutter(false)]),
            lamps: leak(vec![Lamp::new(
                v(X1 - 0.5, 1.6, VIEW_Z),
                STARLIGHT,
                140_000.0,
                8.0,
            )]),
        },
        // Toggle BLACKBOX: the recorder plays.
        Switch {
            bit: BLACKBOX,
            on: leak(vec![p(BAR_LIGHT, CX, 2.2, CORRIDOR_END - 0.01)]),
            off: leak(vec![]),
            lamps: leak(vec![
                Lamp::new(v(4.3, 1.4, CORRIDOR_END + 0.6), PLAYBACK, 160_000.0, 6.0),
                Lamp::new(v(3.4, 0.5, CORRIDOR_END + 1.2), PLAYBACK, 50_000.0, 4.0),
            ]),
        },
    ]
}

fn flashes() -> Vec<Flash> {
    let y = down();
    vec![
        // Press CRYO: the sealed pod purges, in a cold flash.
        Flash {
            n: CRYO,
            lamp: Some(Lamp::new(v(-6.6, y + 1.4, -10.6), RIME, 700_000.0, 9.0)),
            kick: leak(vec![
                Prop::new(POD, v(X0 + 0.3, y + POD_FOOT, -10.6))
                    .yaw(FACE_POS_X)
                    .tilt(Quat::from_rotation_x(-FRAC_PI_2)),
            ]),
            travel: v(0.06, 0.02, 0.0),
            secs: 1.6,
        },
        // Press THUMP: the failing panel sputters bright and swings.
        Flash {
            n: THUMP,
            lamp: Some(Lamp::new(v(0.1, 2.1, -8.8), FAILING, 600_000.0, 11.0)),
            kick: leak(vec![hanging_panel()]),
            travel: v(0.0, 0.08, 0.18),
            secs: 0.9,
        },
        // Press DING: supper's ready.
        Flash {
            n: DING,
            lamp: Some(Lamp::new(v(X0 + 0.7, 1.3, -4.85), READING, 140_000.0, 4.0)),
            kick: leak(vec![
                p(MICROWAVE, X0 + 0.3, COUNTER_TOP, -4.85).yaw(LOOK_POS_X),
            ]),
            travel: v(0.0, 0.04, 0.0),
            secs: 0.6,
        },
    ]
}

// ---- The windows ----

fn windows() -> Vec<Window> {
    vec![Window {
        at: v(X1 + HALF, 1.55, VIEW_Z),
        w: 1.7,
        h: 1.1,
        facing: v(-1.0, 0.0, 0.0),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every prop's asset is one the manifest declares and resolve has
    /// measured, so nothing stands as a magenta cube.
    #[test]
    fn every_prop_is_measured() {
        let all = props()
            .into_iter()
            .chain(
                switches()
                    .into_iter()
                    .flat_map(|s| s.on.iter().chain(s.off).copied()),
            )
            .chain(flashes().into_iter().flat_map(|f| f.kick.iter().copied()));
        for prop in all {
            assert!(
                crate::prop::bounds(prop.asset).is_some(),
                "{} is not in art/bounds.toml",
                prop.asset
            );
        }
    }
    /// **The walk**: in at the mouth, through the mess, down the fallen
    /// plate into the hold, up the ladder, down the corridor to its jammed
    /// door, and into the cabin.
    #[test]
    fn the_derelict_is_walkable() {
        use crate::rig::EYE_HEIGHT;
        use crate::room::{Envelope, Placed};
        use space_trucking::sim::room::{Host, Rooms, STARBOARD};

        let mut rooms = Rooms::new();
        assert_eq!(rooms.dock(Host::Wreck), Some(STARBOARD));
        let plan: Vec<Placed> = (0..3).filter_map(|id| Placed::of(&rooms, id)).collect();
        let envelope = Envelope::of(&plan);
        let frame = plan
            .iter()
            .find(|placed| placed.id == STARBOARD)
            .expect("docked")
            .frame;
        let world = |x: f32, y: f32, z: f32| frame.transform_point(v(x, y + EYE_HEIGHT, z));
        let back = frame.compute_affine().inverse();
        let local = |p: Vec3| back.transform_point3(p) - Vec3::Y * EYE_HEIGHT;
        // Walk from `from` toward `to` (host frame) in small steps.
        let walk = |from: Vec3, to: (f32, f32)| {
            let mut eye = from;
            for _ in 0..2000 {
                let here = local(eye);
                let want = v(to.0, here.y, to.1) - here;
                if want.length() < 0.03 {
                    break;
                }
                let step = frame.rotation * (want.normalize() * 0.02);
                eye = envelope.step(eye, eye + step, EYE_HEIGHT);
            }
            local(eye)
        };
        let start = world(0.0, 0.0, -0.3);
        assert!(envelope.holds(start), "no floor at the mouth");
        let mess = walk(start, (0.0, -4.0));
        assert!(mess.z < -3.9, "stopped at the inner door at {mess}");
        let edge = walk(world(mess.x, mess.y, mess.z), (-5.0, -7.0));
        let foot = walk(world(edge.x, edge.y, edge.z), (-5.0, -12.0));
        assert!(
            foot.y < -2.9,
            "the fallen plate does not reach the hold: {foot}"
        );
        let ladder = walk(world(foot.x, foot.y, foot.z), (3.1, -9.6));
        assert!(ladder.y < -2.9, "the hold is not one floor: {ladder}");
        let top = walk(world(ladder.x, ladder.y, ladder.z), (3.1, -12.0));
        assert!(top.y.abs() < 0.05, "the ladder does not climb: {top}");
        let corridor = walk(world(top.x, top.y, top.z), (4.4, -12.2));
        let door = walk(world(corridor.x, corridor.y, corridor.z), (4.4, -16.9));
        let cabin = walk(world(door.x, door.y, door.z), (6.5, -16.9));
        assert!(cabin.x > 6.0, "the cabin door is shut: {cabin}");
        let end = walk(world(door.x, door.y, door.z), (3.75, -30.0));
        assert!(
            end.z > CORRIDOR_END - 0.05,
            "walked through the jammed door to {end}"
        );
        assert!(
            end.z < CORRIDOR_END + 0.5,
            "the corridor stops short at {end}"
        );
    }
}
