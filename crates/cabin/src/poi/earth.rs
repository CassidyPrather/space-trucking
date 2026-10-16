//! **Earth** — a dystopia of some sort; pick a creative one (DESIGN.md).
//!
//! Earth is **one office**. The megastructure Cor asked about is a
//! building that covers the planet, every storey the same carpet, the
//! same partition, the same tube light, and every person on it employed
//! by it. Its ledger says the rest: it sells grey office furniture,
//! tools, the bland lamps it is lit by and posters of the Face; it buys
//! water and concrete, and no food goes either way. A building that
//! drinks. Its net is `space_trucking::sim::hosts::earth`; this is what
//! stands on it, in its own frame, in metres.
//!
//! - **The intake lane.** A queue maze for a queue that is not there, a
//!   chute down the middle for contractors, a ticket machine, and the
//!   water cooler — in a cage, on a meter. One cup a press.
//! - **The hall** is double height and lit like an operating table:
//!   drop-ceiling diffusers, tube lights hung in ranks, cameras in every
//!   corner and the Face over the door you came in by.
//! - **The well.** In the middle of the floor there is no floor: a
//!   railing round a drop through storey after storey of the same office,
//!   desks lined up at every balcony, down until the light gives out.
//!   Over it hangs the Broadcast, four screens back to back.
//! - **The allocation racks** (port) are the stock; **the receiving bay**
//!   (starboard), where the water drums wait, is the offer; **the time
//!   clock** beside it is the handshake. You do not shake hands with
//!   Earth. You clock in.
//! - **The gallery** a storey up: the overseers' walk over the racks,
//!   with the last plant on the planet on a rack of its own (the grow
//!   lamp is a switch), and across the back the supervisor's desk under
//!   a wall of monitors, with the shift bell, the Broadcast and the Audit
//!   to hand, and the only windows nobody has drawn the blinds on.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::*;

use space_trucking::sim::hosts::earth::{
    AUDIT, BELL, BLINDS, BROADCAST, COMPLAINT, GROW, TAP, TICKET,
};
use space_trucking::sim::room::{Chart, Host, Plane};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;
use crate::room::{chart_frame, metres};

/// Earth's look, built once.
pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| {
        let mut props = Vec::new();
        let mut windows = Vec::new();
        fabric(&mut props, &mut windows);
        intake(&mut props);
        hall(&mut props);
        well(&mut props);
        racks(&mut props);
        bay(&mut props);
        offices(&mut props);
        gallery(&mut props);
        Look {
            hides_shell: true,
            hides_fixtures: false,
            lamps: &LAMPS,
            props: leak(props),
            switches: leak(switches()),
            flashes: leak(flashes()),
            windows: leak(windows),
        }
    })
}

fn leak<T>(v: Vec<T>) -> &'static [T] {
    Box::leak(v.into_boxed_slice())
}

// ---- The frame ----

/// The structural module, metres.
const M: f32 = 2.5;
/// One storey: the gallery's deck.
const UP: f32 = 3.0;
/// The hall's roof.
const ROOF: f32 = 6.0;
/// The hall's walls: port, starboard, near (the intake's end), back.
const X0: f32 = -12.5;
const X1: f32 = 12.5;
const Z_NEAR: f32 = -7.5;
const Z_BACK: f32 = -27.5;
/// The well: x −5..5, z −22.5..−15.
const WELL_X: f32 = 5.0;
const WELL_Z0: f32 = -15.0;
const WELL_Z1: f32 = -22.5;
/// The gallery's edges: its port arm runs to x −7.5, its back to z −22.5.
const GAL_X: f32 = -7.5;
const GAL_Z: f32 = -22.5;
/// Half a kit wall's thickness.
const WALL_HALF: f32 = 0.11;

/// Yaws that turn a bought prop's front (its own +Z) to look along an
/// axis.
const LOOK_PZ: f32 = 0.0;
const LOOK_NZ: f32 = PI;
const LOOK_PX: f32 = FRAC_PI_2;
const LOOK_NX: f32 = -FRAC_PI_2;

/// Yaws that run a kit piece's own +X along an axis.
const RUN_PX: f32 = 0.0;
const RUN_NX: f32 = PI;
const RUN_PZ: f32 = -FRAC_PI_2;
const RUN_NZ: f32 = FRAC_PI_2;

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, v(x, y, z))
}

// ---- The bill of materials ----

const CARPET: &str = "earth_carpet";
const PANEL: &str = "earth_ceiling";
const WALL: &str = "earth_wall";
const GLASS: &str = "sm_bld_wall_window_02";
const TUBE: &str = "earth_tube";
const CUBICLE: &str = "earth_cubicle";
/// **How far the office pack's partition stands off its own origin**:
/// the mesh's lowest point is 0.022 m up, so a partition set on the
/// carpet hung a finger's width over it, a bright line under every one.
/// Each is set this far down.
const CUBICLE_FOOT: f32 = 0.022;
const DESK: &str = "earth_desk";
const CHAIR: &str = "cargo_chair_1";
const CRT: &str = "cargo_e_waste_1";
const FILING: &str = "earth_filing";
const FACE: &str = "earth_face";
/// The emblem alone, on notices.
const EMBLEM: &str = "earth_notice";
const CAMERA: &str = "earth_camera";
const CLOCK: &str = "earth_clock";
const TV: &str = "earth_tv";
const POST: &str = "earth_post";
const BELT: &str = "earth_belt";
const DRUM: &str = "cargo_water_drum_1";
const COOLER: &str = "cargo_water_drum_2";
const RAIL: &str = "sm_bld_railing_01";
const PILLAR: &str = "sm_bld_base_pillar_01";
const DUCT: &str = "sm_prop_pipe_large_bundle_01";
const PAPER: &str = "cargo_letters_2";
const BEACON: &str = "guild_beacon";

// ---- The fabric, off the net ----

/// The kit window panel's opening: its middle's height off its own base,
/// and its size.
const WINDOW_MID: f32 = 1.55;
const WINDOW_W: f32 = 1.7;
const WINDOW_H: f32 = 1.1;

/// **The fabric**: every deck carpeted (and, a storey up, its underside
/// a drop ceiling), every wall that stands on a deck panelled, and the
/// glass where the plan wants it. Then the roofs, which are not charts.
fn fabric(out: &mut Vec<Prop>, windows: &mut Vec<Window>) {
    let net = Host::Earth.net().expect("Earth has a net");
    for chart in net.charts {
        match chart.plane {
            Plane::Floor => deck(out, chart),
            Plane::Wall => wall(out, windows, chart),
            Plane::Ceiling => {}
        }
    }
    // The carpet under the stair, which no chart covers (a body over it
    // stands on the stair, not the deck) but the eye sees through the
    // kit stair's open treads: left bare, it is a hole the stair's foot
    // runs down into.
    for walk in net.walks.iter().filter(|walk| walk.rise.is_some()) {
        let a = Vec3::from_array(walk.lo.map(|n| metres(i64::from(n))));
        let b = Vec3::from_array(walk.hi.map(|n| metres(i64::from(n))));
        let (lo, hi) = (a.min(b), a.max(b));
        tiles(out, CARPET, (lo.x, lo.y + 0.004, lo.z), (hi.x, hi.z));
    }
    // The hall's roof, and the intake's.
    tiles(out, PANEL, (X0, ROOF, Z_BACK), (X1, Z_NEAR));
    tiles(out, PANEL, (-5.0, UP, Z_NEAR), (5.0, 0.0));
    // The lintel over the mouth's doorway.
    for x in [-1.25, 0.0] {
        out.push(p(WALL, x, 2.5, 0.0).scale(0.5));
    }
}

/// **How a run of `length` metres is tiled**: whole modules from its
/// start, then a half where it runs two cells over. Each entry is an
/// offset and whether that piece is whole.
fn spans(length: f32) -> Vec<(f32, bool)> {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    // a length is positive and small
    let halves = (length / (M * 0.5)).round() as u32;
    (0..halves / 2)
        .map(|i| (i as f32 * M, true))
        .chain((halves % 2 == 1).then_some(((halves / 2) as f32 * M, false)))
        .collect()
}

/// `asset` tiled over `[x0, x1] × [z0, z1]` at height `y`: whole tiles,
/// and quarter tiles (half scale) where a run ends half a module over.
fn tiles(
    out: &mut Vec<Prop>,
    asset: &'static str,
    (x0, y, z0): (f32, f32, f32),
    (x1, z1): (f32, f32),
) {
    for (dx, wx) in spans(x1 - x0) {
        for (dz, wz) in spans(z1 - z0) {
            if wx && wz {
                out.push(p(asset, x0 + dx, y, z0 + dz));
                continue;
            }
            let (nx, nz) = (if wx { 2 } else { 1 }, if wz { 2 } else { 1 });
            for i in 0..nx {
                for j in 0..nz {
                    let at = v(
                        (i as f32 * M).mul_add(0.5, x0 + dx),
                        y,
                        (j as f32 * M).mul_add(0.5, z0 + dz),
                    );
                    out.push(Prop::new(asset, at).scale(0.5));
                }
            }
        }
    }
}

/// One deck chart: carpet on it, and a drop ceiling under it if it is
/// up a storey.
fn deck(out: &mut Vec<Prop>, chart: &Chart) {
    let (corner, across, down) = chart_frame(&Transform::IDENTITY, chart);
    let far = corner + across + down;
    let (lo, hi) = (corner.min(far), corner.max(far));
    tiles(out, CARPET, (lo.x, lo.y + 0.004, lo.z), (hi.x, hi.z));
    if lo.y > 1.0 {
        tiles(out, PANEL, (lo.x, lo.y - 0.03, lo.z), (hi.x, hi.z));
    }
}

/// The yaw that turns a piece's own +X onto `along` (horizontal).
fn yaw_onto(along: Vec3) -> f32 {
    (-along.z).atan2(along.x)
}

/// Whether the wall module starting at `at` and running along `along`,
/// on a wall looking `inward`, is glass: the port clerestory over the
/// overseers' walk, the cubicle farm's high windows, and the
/// supervisor's view either side of the monitors.
fn glazed(at: Vec3, inward: Vec3) -> bool {
    if at.y < UP - 0.1 {
        return false;
    }
    let near = |a: f32, b: f32| (a - b).abs() < 0.05;
    if inward.x > 0.5 {
        [-22.5, -15.0, -10.0].iter().any(|&z| near(at.z, z))
    } else if inward.x < -0.5 {
        BLINDED.iter().any(|&z| near(at.z, z))
    } else if inward.z > 0.5 {
        [12.5, 10.0, 7.5, -5.0, -7.5, -10.0]
            .iter()
            .any(|&x| near(at.x, x))
    } else {
        false
    }
}

/// The starboard clerestory's windows (where each module starts; the
/// wall runs to −Z), the ones the blinds come down over.
const BLINDED: [f32; 3] = [-10.0, -15.0, -20.0];

/// One wall chart, if it stands on a deck.
fn wall(out: &mut Vec<Prop>, windows: &mut Vec<Window>, chart: &Chart) {
    let (corner, u, v) = chart_frame(&Transform::IDENTITY, chart);
    let bottom = corner + v;
    let on_deck = bottom.y.abs() < 0.05 || (bottom.y - UP).abs() < 0.05;
    if !on_deck {
        return;
    }
    let along = u.normalize();
    let inward = u.cross(v).normalize();
    let yaw = yaw_onto(along);
    for (s, whole) in spans(u.length()) {
        let at = bottom + along * s;
        if whole && glazed(at, inward) {
            out.push(Prop::new(GLASS, at - inward * WALL_HALF).yaw(yaw));
            windows.push(Window {
                at: at - inward * WALL_HALF + along * (M * 0.5) + Vec3::Y * WINDOW_MID,
                w: WINDOW_W,
                h: WINDOW_H,
                facing: inward,
            });
        } else if whole {
            out.push(Prop::new(WALL, at).yaw(yaw));
        } else {
            for rise in [0.0, 1.5] {
                out.push(Prop::new(WALL, at + Vec3::Y * rise).yaw(yaw).scale(0.5));
            }
        }
    }
}

// ---- The intake lane: take a number ----

/// Where the cooler and the ticket machine stand, along the lane.
const KIOSK_Z: f32 = -5.94;
/// The complaints slot, on the mouth wall.
const SLOT: Vec3 = v(-3.44, 2.2, -0.02);
/// The cooler, behind its bars beside the tap's button.
const COOLER_X: f32 = -4.65;
const COOLER_Z: f32 = -4.85;

/// The queue maze's posts: the contractors' chute either side of the
/// middle, and the citizens' switchbacks outside it.
const POSTS: [(f32, f32); 10] = [
    (-1.6, -1.0),
    (-1.6, -3.75),
    (-1.6, -6.5),
    (1.6, -1.0),
    (1.6, -3.75),
    (1.6, -6.5),
    (-4.4, -1.0),
    (-4.4, -3.75),
    (4.4, -1.0),
    (4.4, -3.75),
];

fn intake(out: &mut Vec<Prop>) {
    for (x, z) in POSTS {
        out.push(p(POST, x, 0.0, z));
    }
    // The chute's walls, and the switchbacks' first turns.
    for x in [-1.6, 1.6] {
        for z in [-2.375, -5.125] {
            out.push(p(BELT, x, 0.0, z).yaw(RUN_NZ));
        }
    }
    for (x, z) in [(-3.0, -3.75), (3.0, -3.75), (-3.0, -1.0), (3.0, -1.0)] {
        out.push(p(BELT, x, 0.0, z));
    }
    // The ticket machine, and the cooler in its cage across the lane.
    // Each stands beside its button, so the button shows.
    out.push(p("guild_ticket_kiosk", 4.2, 0.0, KIOSK_Z - 1.0).yaw(LOOK_NX));
    out.push(p(COOLER, COOLER_X, 0.0, COOLER_Z).yaw(LOOK_PX));
    // Its bars: the jug shows over them, which is the point.
    out.push(
        p("cell_grille", -4.15, 0.0, COOLER_Z + 0.65)
            .yaw(RUN_NZ)
            .scale(0.5),
    );
    out.push(
        p("cell_grille", -4.15 - 1.25, 0.0, COOLER_Z + 0.65)
            .yaw(RUN_PX)
            .scale(0.5),
    );
    // The complaints slot, and what is under it.
    out.push(Prop::new("earth_timeclock", SLOT).yaw(LOOK_NZ).scale(0.5));
    out.push(p("earth_shredder", SLOT.x, 0.0, -0.3).yaw(LOOK_NZ));
    // The Face, down both flanks.
    for (z, art) in [(-1.4, FACE), (-3.4, EMBLEM)] {
        out.push(p(art, -4.99, 1.7, z).yaw(LOOK_PX));
        out.push(p(art, 4.99, 1.7, z).yaw(LOOK_NX));
    }
    // The clock over the door, and the cameras in the far corners.
    out.push(p(CLOCK, 0.0, 2.7, -0.03).yaw(LOOK_NZ).scale(0.5));
    let down = Quat::from_rotation_x(0.45);
    out.push(p(CAMERA, -4.8, 2.75, -7.3).yaw(0.7).tilt(down));
    out.push(p(CAMERA, 4.8, 2.75, -7.3).yaw(-0.7).tilt(down));
}

// ---- The hall ----

fn hall(out: &mut Vec<Prop>) {
    // The Face over the way in, a storey high, with the clock beside it
    // and a camera on the other side.
    out.push(p(FACE, 0.0, 4.5, Z_NEAR - 0.01).yaw(LOOK_NZ).scale(2.5));
    out.push(p(CLOCK, -3.2, 4.6, Z_NEAR - 0.01).yaw(LOOK_NZ));
    out.push(
        p(CAMERA, 3.2, 5.2, Z_NEAR)
            .yaw(LOOK_NZ)
            .tilt(Quat::from_rotation_x(0.5)),
    );
    // Cameras in the far corners, a storey up.
    let down = Quat::from_rotation_x(0.6);
    out.push(p(CAMERA, X1, 5.5, Z_BACK + 0.3).yaw(-2.3).tilt(down));
    out.push(p(CAMERA, X0, 5.5, Z_BACK + 0.3).yaw(2.3).tilt(down));
    out.push(p(CAMERA, X1, 5.5, Z_NEAR - 0.3).yaw(-0.8).tilt(down));
    // The waiting benches, facing the Broadcast.
    for x in [-3.2, 3.2] {
        for z in [-10.2, -12.6] {
            out.push(p("guild_bench", x, 0.0, z).yaw(LOOK_NZ));
        }
    }
    // The Face between the cubicle farm's shuttered windows.
    for z in [-13.75, -18.75] {
        out.push(p(FACE, X1 - 0.01, UP + 1.5, z).yaw(LOOK_NX).scale(1.8));
    }
    out.push(p(FACE, X0 + 0.01, UP + 1.5, -11.25).yaw(LOOK_PX).scale(1.8));
    // Ranks of tube lights under the roof.
    for x in [-10.0, -5.0, 0.0, 5.0, 10.0] {
        for z in [-9.5, -13.0, -24.0] {
            out.push(p(TUBE, x, ROOF - 0.02, z));
        }
    }
    for x in [-10.0, 10.0] {
        for z in [-17.0, -20.5] {
            out.push(p(TUBE, x, ROOF - 0.02, z));
        }
    }
    // A duct the length of the roof, starboard.
    for k in 0..4 {
        out.push(p(DUCT, 10.8, ROOF - 0.7, (k as f32).mul_add(5.0, Z_BACK)).yaw(RUN_PZ));
    }
    // The Broadcast: four screens back to back over the well, hung on
    // cables from the roof.
    for (at, yaw) in broadcast_screens() {
        out.push(Prop::new(TV, at).yaw(yaw).scale(1.5));
    }
    for (x, z) in [(-1.1, -17.65), (1.1, -17.65), (-1.1, -19.85), (1.1, -19.85)] {
        out.push(p("sm_prop_cable_01", x, ROOF, z).tilt(PLUMB));
    }
}

/// A quarter turn about Z, the piece's own +X down: a cable hung plumb.
const PLUMB: Quat = Quat::from_xyzw(
    0.0,
    0.0,
    -std::f32::consts::FRAC_1_SQRT_2,
    std::f32::consts::FRAC_1_SQRT_2,
);

/// The Broadcast's middle, over the well.
const SCREENS: Vec3 = v(0.0, 4.3, -18.75);

/// The Broadcast's four screens: where each stands, and its yaw.
fn broadcast_screens() -> [(Vec3, f32); 4] {
    let r = 1.15;
    [
        (SCREENS + v(0.0, 0.0, r), LOOK_PZ),
        (SCREENS + v(0.0, 0.0, -r), LOOK_NZ),
        (SCREENS + v(r, 0.0, 0.0), LOOK_PX),
        (SCREENS + v(-r, 0.0, 0.0), LOOK_NX),
    ]
}

// ---- The well: the same office, all the way down ----

/// How many storeys of it show before the light gives out.
const STOREYS: u32 = 6;
/// The ring of floor round the well that each storey shows.
const RING_X: f32 = 10.0;
const RING_Z0: f32 = -10.0;
/// The ring's modules: across (x −10..10), and deep (z −27.5..−10).
const RING_ACROSS: u32 = 8;
const RING_DEEP: u32 = 7;

/// Every module of a storey's ring (the well's included), by its least
/// corner.
fn ring() -> impl Iterator<Item = (f32, f32)> {
    (0..RING_ACROSS).flat_map(|i| {
        (0..RING_DEEP).map(move |j| {
            (
                (i as f32).mul_add(M, -RING_X),
                (j as f32).mul_add(M, Z_BACK),
            )
        })
    })
}

fn well(out: &mut Vec<Prop>) {
    // The railing round the hall's own edge.
    railing_round(out, 0.0);
    for k in 1..=STOREYS {
        let y = -UP * k as f32;
        // The slab: carpet on it, the panels of the storey below's
        // ceiling under the one above.
        for (x, z) in ring() {
            let in_well =
                x > -WELL_X - 0.1 && x < WELL_X - 0.1 && z > WELL_Z1 - 0.1 && z < WELL_Z0 - 0.1;
            if !in_well {
                out.push(p(CARPET, x, y, z));
                out.push(p(PANEL, x, y + UP - 0.03, z));
            }
        }
        railing_round(out, y);
        // The ring's far walls.
        for i in 0..RING_ACROSS {
            let x = (i as f32).mul_add(M, -RING_X);
            out.push(p(WALL, x + M, y, Z_BACK).yaw(RUN_NX));
            out.push(p(WALL, x, y, RING_Z0).yaw(RUN_PX));
        }
        for j in 0..RING_DEEP {
            let z = (j as f32).mul_add(M, Z_BACK);
            out.push(p(WALL, -RING_X, y, z).yaw(RUN_PZ));
            out.push(p(WALL, RING_X, y, z + M).yaw(RUN_NZ));
        }
        // Desks at every balcony, facing the drop; partitions behind.
        for i in 0..4 {
            let x = (i as f32).mul_add(M, -3.75);
            workstation(out, v(x, y, WELL_Z0 + 1.6), LOOK_NZ);
            workstation(out, v(x, y, WELL_Z1 - 1.6), LOOK_PZ);
        }
        for i in 0..3 {
            let z = (i as f32).mul_add(-M, WELL_Z0 - 1.25);
            workstation(out, v(-WELL_X - 1.6, y, z), LOOK_PX);
            workstation(out, v(WELL_X + 1.6, y, z), LOOK_NX);
        }
        // Their tube lights.
        for (x, z) in [
            (-7.0, -13.0),
            (7.0, -13.0),
            (-7.0, -24.5),
            (7.0, -24.5),
            (0.0, -12.2),
            (0.0, -25.3),
        ] {
            out.push(p(TUBE, x, y + UP - 0.05, z));
        }
    }
    // **Where the light gives out.** Under the last storey the well went
    // on into nothing: looking straight down it from the rail, the eye
    // met the void the station hangs in. A storey further down, its
    // floor laid across the well's whole mouth in carpet gone black,
    // which is all the dark at the bottom of a well should be.
    let sump = -UP * (STOREYS + 1) as f32;
    for (x, z) in ring() {
        out.push(p(CARPET, x, sump, z).tint(Color::BLACK));
    }
}

/// One clerk's desk, `at` its middle, the clerk looking along `look`
/// (one of the four `LOOK_` yaws): the desk, its screen, its chair, and
/// a partition behind the chair.
fn workstation(out: &mut Vec<Prop>, at: Vec3, look: f32) {
    let fwd = v(look.sin(), 0.0, look.cos());
    out.push(Prop::new(DESK, at).yaw(look));
    out.push(Prop::new(CRT, at + Vec3::Y * 0.75 - fwd * 0.1).yaw(look + PI));
    out.push(Prop::new(CHAIR, at - fwd * 0.8).yaw(look));
    // The partition's own run is −X from its origin.
    let side = v(fwd.z, 0.0, -fwd.x);
    out.push(
        Prop::new(
            CUBICLE,
            at - fwd * 1.3 + side * 1.0 - Vec3::Y * CUBICLE_FOOT,
        )
        .yaw(look),
    );
}

/// The railing round the well at deck height `y`.
fn railing_round(out: &mut Vec<Prop>, y: f32) {
    for i in 0..4 {
        let x = (i as f32).mul_add(M, -WELL_X);
        out.push(p(RAIL, x, y, WELL_Z0));
        out.push(p(RAIL, x, y, WELL_Z1));
    }
    for i in 0..3 {
        let z = (i as f32).mul_add(-M, WELL_Z0);
        out.push(p(RAIL, -WELL_X, y, z).yaw(RUN_NZ));
        out.push(p(RAIL, WELL_X, y, z).yaw(RUN_NZ));
    }
}

// ---- The allocation racks: the stock, under the overseers' walk ----

fn racks(out: &mut Vec<Prop>) {
    // The gallery's posts, its edge's railing, and a duct under its lip.
    for z in [-8.0, -12.5, -17.5, GAL_Z + 0.25] {
        out.push(p(PILLAR, GAL_X - 0.2, 0.0, z));
    }
    for i in 0..6 {
        let z = (i as f32).mul_add(-M, Z_NEAR);
        out.push(p(RAIL, GAL_X, UP, z).yaw(RUN_NZ));
    }
    for k in 0..6 {
        out.push(
            p(DUCT, GAL_X - 0.4, UP - 0.3, (k as f32).mul_add(M, -22.5))
                .yaw(RUN_PZ)
                .scale(0.5),
        );
    }
    // The racks' uprights, either side of every bay of goods.
    for i in 0..5 {
        let z = (i as f32).mul_add(3.45, -22.6);
        out.push(p(PILLAR, X0 + 0.15, 0.0, z).scale(0.5));
        out.push(p(PILLAR, X0 + 0.15, 1.5, z).scale(0.5));
    }
    // Filing, where the racks run out: the paper the goods came with.
    for i in 0..4 {
        let x = (i as f32).mul_add(0.5, X0 + 0.4);
        out.push(p(FILING, x, 0.0, Z_BACK + 0.35).yaw(LOOK_PZ));
    }
    for i in 0..3 {
        let z = (i as f32).mul_add(-0.5, -23.3);
        out.push(p(FILING, X0 + 0.35, 0.0, z).yaw(LOOK_PX));
    }
    // Tonight's exports, waiting by the racks: desks with their chairs
    // upended on them, the way an office is left at night.
    for (x, z, turn) in [(-9.6, -9.0, 0.05), (-9.7, -10.9, -0.04)] {
        out.push(p(DESK, x, 0.0, z).yaw(LOOK_PX + turn));
        for dz in [-0.45, 0.45] {
            out.push(
                p(CHAIR, x, 0.75 + 0.97, z + dz)
                    .yaw(LOOK_NX + turn)
                    .tilt(Quat::from_rotation_x(PI)),
            );
        }
    }
    // A camera on the racks; the Face over them.
    out.push(
        p(CAMERA, X0, 2.6, -8.0)
            .yaw(2.4)
            .tilt(Quat::from_rotation_x(0.5)),
    );
    out.push(p(FACE, X0 + 0.01, 2.25, -15.5).yaw(LOOK_PX).scale(0.9));
}

// ---- The receiving bay: what Earth drinks, it takes in here ----

/// The time clock, on the starboard wall.
const TIME_CLOCK: Vec3 = v(X1 - 0.01, 2.25, -10.94);

fn bay(out: &mut Vec<Prop>) {
    out.push(Prop::new("earth_timeclock", TIME_CLOCK).yaw(LOOK_NX));
    out.push(p(EMBLEM, X1 - 0.01, 1.7, -9.3).yaw(LOOK_NX));
    out.push(p(EMBLEM, X1 - 0.01, 1.7, -12.6).yaw(LOOK_NX));
    out.push(
        p(CLOCK, X1 - 0.01, 3.0, TIME_CLOCK.z)
            .yaw(LOOK_NX)
            .scale(0.55),
    );
    // The drums, empty, stacked either side of the clock for the next
    // load.
    for (x, y, z) in [
        (11.6, 0.0, -8.3),
        (11.6, 1.05, -8.35),
        (10.8, 0.0, -8.3),
        (11.6, 0.0, -9.15),
        (11.6, 0.0, -12.9),
        (10.8, 0.0, -12.9),
        (11.6, 1.05, -12.85),
        (11.6, 0.0, -13.75),
        (10.8, 0.0, -13.75),
    ] {
        out.push(p(DRUM, x, y, z).yaw(f32::mul_add(x, 3.0, z)));
    }
    // The cubicle farm: six pods, the clerks' backs to the mouth.
    for x0 in [5.0, 7.5] {
        for z0 in [-15.0, -17.5, -20.0] {
            pod(out, x0, z0);
        }
    }
}

/// One cubicle pod on the hall floor, `(x0, z0)` its +Z, −X corner.
fn pod(out: &mut Vec<Prop>, x0: f32, z0: f32) {
    let mid = M.mul_add(0.5, x0);
    out.push(p(DESK, mid, 0.0, z0 - 1.95));
    out.push(p(CRT, mid, 0.75, z0 - 2.0));
    out.push(p(CUBICLE, x0 + 2.25, -CUBICLE_FOOT, z0 - 2.45));
    out.push(p(CUBICLE, x0 + 2.45, -CUBICLE_FOOT, z0 - 2.25).yaw(RUN_PZ));
}

/// Every clerk's chair the shift bell jolts: the pods', and the back
/// office's.
fn chairs() -> Vec<Prop> {
    let mut out = Vec::new();
    for x0 in [5.0, 7.5] {
        for z0 in [-15.0, -17.5, -20.0] {
            out.push(p(CHAIR, M.mul_add(0.5, x0), 0.0, z0 - 1.2).yaw(LOOK_NZ + 0.1));
        }
    }
    for x in BACK_DESKS {
        for z in BACK_ROWS {
            out.push(p(CHAIR, x, 0.0, z + 0.85).yaw(LOOK_NZ - 0.08));
        }
    }
    out
}

// ---- The back office, under the gallery ----

const BACK_DESKS: [f32; 6] = [-8.0, -5.0, -2.0, 1.0, 4.0, 7.0];
const BACK_ROWS: [f32; 2] = [-26.5, -24.1];

fn offices(out: &mut Vec<Prop>) {
    for x in BACK_DESKS {
        for z in BACK_ROWS {
            out.push(p(DESK, x, 0.0, z));
            out.push(p(CRT, x, 0.75, z - 0.05));
        }
        out.push(p(CUBICLE, x + 1.0, -CUBICLE_FOOT, BACK_ROWS[1] - 0.6));
    }
    // The Face they all look at.
    out.push(p(FACE, -0.5, 1.6, Z_BACK + 0.01).scale(1.4));
    out.push(p(CLOCK, 3.5, 2.2, Z_BACK + 0.01).scale(0.6));
    out.push(
        // Under the gallery's deck (3 m), not through it.
        p(CAMERA, -11.5, 2.69, Z_BACK + 0.2)
            .yaw(0.6)
            .tilt(Quat::from_rotation_x(0.5)),
    );
}

// ---- The gallery ----

/// The supervisor's desk, on the back gallery.
const DESK_AT: Vec3 = v(-0.3, UP, -25.2);
/// The last plant, on the overseers' walk.
const PLANT: Vec3 = v(-11.7, UP, -18.6);

fn gallery(out: &mut Vec<Prop>) {
    // The back gallery's railing, all but the stair's head.
    for i in 0..7 {
        out.push(p(RAIL, (i as f32).mul_add(M, GAL_X), UP, GAL_Z));
    }
    // The stair, up the starboard back corner, its head on the gallery.
    let s = 1.031;
    out.push(
        p(
            "sm_bld_walkway_stairs_01",
            10.0,
            0.29f32.mul_add(-s, UP),
            GAL_Z - 0.31,
        )
        .scale(s),
    );
    // The supervisor's desk, looking out over the hall, three screens on
    // it facing him; the wall of monitors behind.
    out.push(Prop::new(DESK, DESK_AT));
    for dx in [-0.6, 0.0, 0.6] {
        out.push(Prop::new(CRT, DESK_AT + v(dx, 0.75, 0.15)).yaw(f32::mul_add(dx, 0.4, LOOK_NZ)));
    }
    out.push(Prop::new(
        "sm_bld_bridge_chair_01",
        DESK_AT + v(0.0, 0.0, -0.95),
    ));
    for (x, y) in monitor_wall() {
        out.push(p(TV, x, y, Z_BACK + 0.01).scale(0.8));
    }
    out.push(p(FACE, -3.4, UP + 1.6, Z_BACK + 0.01));
    out.push(p(FACE, 2.8, UP + 1.6, Z_BACK + 0.01));
    // The overseers' posts at the port rail, looking down.
    for z in [-11.0, -15.5] {
        out.push(p("sm_bld_bridge_chair_01", GAL_X - 0.9, UP, z).yaw(LOOK_PX));
        out.push(p(CRT, GAL_X - 0.35, UP, z - 0.6).yaw(LOOK_NX + 0.3));
    }
    // The last plant on Earth, on a rack built for forty, and the camera
    // that watches it.
    out.push(Prop::new("cargo_cabinet_2", PLANT + v(-0.35, 0.0, -1.4)).yaw(LOOK_PX));
    out.push(Prop::new("cargo_potted_plant_3", PLANT).scale(0.55));
    out.push(
        p(CAMERA, X0, UP + 2.6, -16.6)
            .yaw(2.6)
            .tilt(Quat::from_rotation_x(0.6)),
    );
    // Filing along the walk's wall.
    for z in [-15.7, -16.2, -16.7] {
        out.push(p(FILING, X0 + 0.32, UP, z).yaw(LOOK_PX));
    }
    for x in [-12.0, -11.5, 11.0, 11.5] {
        out.push(p(FILING, x, UP, Z_BACK + 0.32));
    }
}

/// The supervisor's wall of monitors: each one's middle.
fn monitor_wall() -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for x in [-1.3, 0.0, 1.3] {
        for y in [UP + 1.75, UP + 2.6] {
            out.push((x - 0.3, y));
        }
    }
    out
}

// ---- Light ----

/// The tube lights' colour: white with the green left in.
const TUBE_WHITE: Color = Color::srgb(0.86, 0.95, 0.88);
/// The well's: the same, bled blue by depth.
const DEEP: Color = Color::srgb(0.55, 0.7, 0.9);
/// The supervisor's lamp: the only warm light on the planet.
const WARM: Color = Color::srgb(1.0, 0.78, 0.5);

static LAMPS: [Lamp; 12] = [
    // The intake.
    Lamp::new(v(0.0, 2.7, -3.75), TUBE_WHITE, 600_000.0, 10.0),
    // The hall, under the roof: lit like an operating table.
    Lamp::new(v(-7.5, 5.0, -10.5), TUBE_WHITE, 1_500_000.0, 18.0),
    Lamp::new(v(7.5, 5.0, -10.5), TUBE_WHITE, 1_500_000.0, 18.0),
    Lamp::new(v(0.0, 5.2, -12.0), TUBE_WHITE, 1_200_000.0, 16.0),
    Lamp::new(v(-8.0, 5.0, -20.5), TUBE_WHITE, 1_300_000.0, 18.0),
    Lamp::new(v(8.0, 5.0, -20.5), TUBE_WHITE, 1_300_000.0, 18.0),
    // The back office, under the gallery.
    Lamp::new(v(-3.0, 2.6, -25.0), TUBE_WHITE, 600_000.0, 12.0),
    // The racks, under the overseers' walk.
    Lamp::new(v(-10.0, 2.6, -15.0), TUBE_WHITE, 600_000.0, 11.0),
    // The supervisor's desk.
    Lamp::new(v(-0.3, 5.3, -25.5), WARM, 500_000.0, 10.0),
    // Down the well, storey by storey, bluer as it goes.
    Lamp::new(v(0.0, -1.5, -18.75), TUBE_WHITE, 1_400_000.0, 16.0),
    Lamp::new(v(0.0, -6.5, -18.75), DEEP, 1_400_000.0, 16.0),
    Lamp::new(v(0.0, -11.0, -18.75), DEEP, 700_000.0, 12.0),
];

const RED: Color = Color::srgb(1.0, 0.12, 0.08);
const VIOLET: Color = Color::srgb(0.75, 0.3, 1.0);
const SCREEN_BLUE: Color = Color::srgb(0.55, 0.75, 1.0);

fn switches() -> Vec<Switch> {
    // The Broadcast: the Face on every screen, and the hall goes blue.
    let mut faces: Vec<Prop> = broadcast_screens()
        .into_iter()
        .map(|(at, yaw)| {
            let out = v(yaw.sin(), 0.0, yaw.cos());
            Prop::new(FACE, at + out * 0.27 - Vec3::Y * 0.02)
                .yaw(yaw)
                .scale(1.25)
        })
        .collect();
    // On the monitor wall's screens, half a centimetre proud of their
    // fronts (Z_BACK + 0.19): at 0.22 the Face hung three centimetres in
    // front of every set.
    for (x, y) in monitor_wall() {
        faces.push(p(FACE, x, y, Z_BACK + 0.195).scale(0.55));
    }
    // The Audit: a red light on every post, and the contractors' chute
    // shut.
    let mut audit: Vec<Prop> = POSTS.iter().map(|&(x, z)| p(BEACON, x, 1.03, z)).collect();
    audit.push(p(BELT, 0.0, 0.0, -6.5));
    audit.push(p(BEACON, TIME_CLOCK.x - 0.15, 2.95, TIME_CLOCK.z).scale(1.5));
    // The blinds, down until somebody pulls them.
    let blinds: Vec<Prop> = BLINDED
        .iter()
        // Hung against the window walls' frames (their inner face is
        // 0.09 m in from the line, the blind's slats 0.23 m out from its
        // origin); at 0.45 they hung a hand's breadth into the room.
        .map(|&z| p("earth_blinds", X1 - 0.32, UP - 0.18, z).yaw(RUN_NZ))
        .collect();
    vec![
        Switch {
            bit: BROADCAST,
            on: leak(faces),
            off: &[],
            lamps: leak(vec![
                Lamp::new(SCREENS, SCREEN_BLUE, 1_600_000.0, 20.0),
                Lamp::new(v(-0.3, 4.6, -26.0), SCREEN_BLUE, 300_000.0, 8.0),
            ]),
        },
        Switch {
            bit: AUDIT,
            on: leak(audit),
            off: &[],
            lamps: leak(vec![
                Lamp::new(v(0.0, 2.6, -3.0), RED, 500_000.0, 10.0),
                Lamp::new(v(0.0, 5.5, -14.0), RED, 1_500_000.0, 22.0),
            ]),
        },
        Switch {
            bit: BLINDS,
            on: &[],
            off: leak(blinds),
            lamps: &[],
        },
        Switch {
            bit: GROW,
            on: &[],
            off: &[],
            lamps: leak(vec![Lamp::new(
                PLANT + v(0.3, 2.2, 0.0),
                VIOLET,
                400_000.0,
                6.0,
            )]),
        },
    ]
}

fn flashes() -> Vec<Flash> {
    vec![
        // A ticket: the machine's lamp, and a slip out of its slot.
        Flash {
            n: TICKET,
            lamp: Some(Lamp::new(
                v(3.6, 1.8, KIOSK_Z - 1.0),
                crate::palette::AMBER,
                200_000.0,
                4.0,
            )),
            kick: leak(vec![
                p(PAPER, 3.6, 1.0, KIOSK_Z - 1.0).yaw(LOOK_NX).scale(0.5),
            ]),
            travel: v(-0.35, 0.0, 0.0),
            secs: 1.2,
        },
        // The tap: one drop, and the cooler's light.
        Flash {
            n: TAP,
            lamp: Some(Lamp::new(
                v(-4.2, 1.2, COOLER_Z),
                SCREEN_BLUE,
                150_000.0,
                3.5,
            )),
            kick: leak(vec![p(DRUM, COOLER_X + 0.25, 0.95, COOLER_Z).scale(0.06)]),
            travel: v(0.0, -0.6, 0.0),
            secs: 0.9,
        },
        // A complaint: the slip goes in the slot and straight down into
        // the shredder, which lights up red while it eats.
        Flash {
            n: COMPLAINT,
            lamp: Some(Lamp::new(v(SLOT.x, 0.6, -0.6), RED, 120_000.0, 3.0)),
            kick: leak(vec![Prop::new(PAPER, SLOT + v(0.0, 0.0, -0.15)).scale(0.6)]),
            travel: v(0.0, -1.7, 0.0),
            secs: 1.0,
        },
        // The shift bell: every chair on the floor jumps.
        Flash {
            n: BELL,
            lamp: Some(Lamp::new(
                v(-0.3, 4.6, -24.5),
                crate::palette::AMBER,
                300_000.0,
                10.0,
            )),
            kick: leak(chairs()),
            travel: v(0.0, 0.18, 0.0),
            secs: 0.6,
        },
    ]
}
