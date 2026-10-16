//! **Saturn** — the planet the outer-ring roster never mentions, and the
//! ring-barons like it that way (DESIGN.md). The rings are a debris field
//! of a thousand failed hauling companies, ground fine and picked over;
//! salvage is the whole economy, scrap trades like treasure, and every
//! docking clamp on the station was pulled off a repossessed freighter —
//! including, possibly, yours.
//!
//! So the bazaar is a **breaking yard with a throne in it**. Its net is
//! `space_trucking::sim::hosts::saturn`; this is what stands on it, in its
//! own frame, in metres (the mouth at the origin, the depth to −Z).
//!
//! - **The hall is other people's ships.** The deck and the ground storey
//!   are the horror kit's plate, the same plate the crew's own hull is
//!   built of; the two storeys over it are window bays onto the ring, and
//!   a hulk's nose and engines are bolted up there as trophies.
//! - **The jewellery wall** (starboard) is where the yard shows what it
//!   sells: the wall, the deck along its foot, and the gallery deckhead
//!   over it are the shelf, ringed with the very ship-interior lights the
//!   yard exports. A switch by the mouth throws its display lights.
//! - **The pit** (port, mid-hall) is the yard itself: heaps of picked
//!   scrap a metre and a half under the deck, with the gantry crane's
//!   magnet and claw over it, both worked from the mezzanine. Press the
//!   magnet and its load drops; throw the claw and a hulk's nose comes up
//!   out of the heap.
//! - **The weighbridge** beside the pit is the offer; **the tally hopper**
//!   on the back wall is the handshake; **the baler** beside it crushes
//!   whatever the baron decides is not worth a chit (a red button).
//! - **The baron's balcony** across the back: a throne of scrap facing the
//!   hall, a gong to summon nobody, and behind it the great window onto
//!   the ring, with storm shutters a crew can roll down.
//! - **The repo siren** by the doorway washes the whole hall red.
//! - **The furniture yard** opens off the back of the jewellery aisle: a
//!   one-storey bay under work floods where the benches, desks and cots
//!   stripped from the hulks' crew decks stand in two lots — the shelf is
//!   too narrow for a couch, so the yard is where the bulky goods go
//!   (`barter::stock_tiles`).

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

use bevy::prelude::{Color, Quat, Vec3};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

/// Saturn's look.
pub const fn look() -> &'static Look {
    &LOOK
}

static LOOK: Look = Look {
    hides_shell: true,
    hides_fixtures: false,
    lamps: &LAMPS,
    props: &PROPS,
    switches: &SWITCHES,
    flashes: &FLASHES,
    windows: &WINDOWS,
};

// ---- The frame ----

/// The hull's inner faces: port, starboard, and the back wall.
const X0: f32 = -7.5;
const X1: f32 = 7.5;
const Z1: f32 = -20.0;
/// The storey: the mezzanine, the balcony and the gallery deckhead.
const UP: f32 = 3.0;
/// The roof, three storeys up.
const ROOF: f32 = 9.0;
/// The kit's module.
const M: f32 = 2.5;
/// The furniture yard off the starboard hull: its far wall, its front
/// wall, and the doorway into it from the hall (z −17.5..−15).
const YX1: f32 = 20.0;
const YZ0: f32 = -10.0;
const DOOR_Z0: f32 = -17.5;
const DOOR_Z1: f32 = -15.0;
/// Half a kit wall plate's thickness: its centre line stands this far
/// behind its chart.
const HALF: f32 = 0.11;
/// The pit's floor, under the deck. The pit is x −5..0, z −7.5..−15.
const PIT: f32 = -1.5;
/// The gantry's beam: its underside, and the line it runs along.
const BEAM: f32 = 7.18;
const BEAM_Z: f32 = -11.25;
/// Where the magnet and the claw hang off the beam.
const MAGNET_X: f32 = -3.6;
const CLAW_X: f32 = -1.3;

/// Yaws that turn a kit piece's own +X onto each axis.
const ALONG_Z: f32 = -FRAC_PI_2;
const ALONG_NEG_Z: f32 = FRAC_PI_2;

/// A quarter turn about the piece's own X: a long piece stood on its end.
const STOOD: Quat = Quat::from_xyzw(FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2);
/// A quarter turn about the piece's own Z: its length laid up the Y axis.
const LAID: Quat = Quat::from_xyzw(0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2);
/// Thirty degrees over about the piece's own X: a heap's slumped shell.
const TIPPED: Quat = Quat::from_xyzw(0.258_819, 0.0, 0.0, 0.965_926);

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, v(x, y, z))
}

// ---- Building the prop lists at compile time ----

/// Room for every prop the hall places.
const CAP: usize = 900;

/// A growing list of props, filled by `const fn`s so the look can be a
/// `static` (a host's look is a `const fn`).
struct Buf {
    props: [Prop; CAP],
    n: usize,
}

impl Buf {
    // Only ever evaluated at compile time, so nothing here is on a stack.
    #[allow(clippy::large_stack_arrays)]
    const fn new() -> Self {
        Self {
            props: [p("", 0.0, 0.0, 0.0); CAP],
            n: 0,
        }
    }

    const fn put(&mut self, prop: Prop) {
        self.props[self.n] = prop;
        self.n += 1;
    }

    /// `count` copies of `prop`, each `step` further on.
    const fn run(&mut self, prop: Prop, step: Vec3, count: usize) {
        let mut i = 0;
        while i < count {
            let k = i as f32;
            let mut next = prop;
            next.at = v(
                prop.at.x + step.x * k,
                prop.at.y + step.y * k,
                prop.at.z + step.z * k,
            );
            self.put(next);
            i += 1;
        }
    }

    /// A grid of `nx × nz` copies of `prop`, a module apart along +X and
    /// +Z.
    const fn grid(&mut self, prop: Prop, nx: usize, nz: usize) {
        let mut j = 0;
        while j < nz {
            let mut row = prop;
            row.at = v(prop.at.x, prop.at.y, prop.at.z + M * j as f32);
            self.run(row, v(M, 0.0, 0.0), nx);
            j += 1;
        }
    }
}

/// The first `N` props of a built list, as an array of its own.
const fn trim<const N: usize>(buf: &Buf) -> [Prop; N] {
    let mut out = [p("", 0.0, 0.0, 0.0); N];
    let mut i = 0;
    while i < N {
        out[i] = buf.props[i];
        i += 1;
    }
    out
}

// A compile-time scratch list: only `PROPS`, trimmed from it, is kept.
#[allow(clippy::large_const_arrays)]
const BUILT: Buf = props();
static PROPS: [Prop; BUILT.n] = trim(&BUILT);

const fn props() -> Buf {
    let mut b = Buf::new();
    fabric(&mut b);
    walkways(&mut b);
    great_window(&mut b);
    pit(&mut b);
    crane(&mut b);
    jewels(&mut b);
    counter(&mut b);
    balcony(&mut b);
    stalls(&mut b);
    trophies(&mut b);
    yard(&mut b);
    b
}

// ---- The fabric ----
//
// A note on budget: every converted mesh carries its own copy of its
// pack's atlas (and the emissive beside it), so each *distinct* horror or
// wasteland id costs ~180 MB of video memory, and the ship already spends
// ~4 GB. The hall leans on the ship's own kit (loaded anyway) and on the
// Sci-Fi Space pack (2048 atlases), and keeps its 4096 ids to a handful.

const FLOOR: &str = "sm_bld_base_floor_combined_01";
const CEILING: &str = "sm_bld_base_ceiling_01";
const WALL: &str = "sm_bld_base_wall_01";
const QUARTER: &str = "sm_bld_base_wall_quarter_01";
const BAY: &str = "sm_bld_wall_window_02";
const PIPES: &str = "sm_prop_pipe_large_bundle_01";
const POST: &str = "sm_prop_industrialwalkway_beam_01";
const RAIL: &str = "sm_bld_railing_01";

/// **The hall's plate**: decks, the pit, the hull on every side for three
/// storeys, and the roof.
const fn fabric(b: &mut Buf) {
    // The deck, round the pit.
    b.grid(p(FLOOR, -5.0, 0.0, -7.5), 5, 3); // the front hall
    b.grid(p(FLOOR, 0.0, 0.0, Z1), 3, 5); // the back hall
    b.grid(p(FLOOR, X0, 0.0, Z1), 1, 8); // the port aisle
    b.grid(p(FLOOR, -5.0, 0.0, Z1), 2, 2); // the crusher's ground
    // The pit's own floor, and its four sides (whole plates, sunk so
    // their heads are the deck's edge).
    let sunk = PIT - UP + 1.5;
    b.grid(p(FLOOR, -5.0, PIT, -15.0), 2, 3);
    b.run(p(WALL, -5.0, sunk, -7.5 + HALF), v(M, 0.0, 0.0), 2);
    b.run(p(WALL, -5.0, sunk, -15.0 - HALF), v(M, 0.0, 0.0), 2);
    b.run(
        p(WALL, -5.0 - HALF, sunk, -15.0).yaw(ALONG_Z),
        v(0.0, 0.0, M),
        3,
    );
    b.run(p(WALL, HALF, sunk, -15.0).yaw(ALONG_Z), v(0.0, 0.0, M), 3);

    // The hull, ground storey.
    b.run(p(WALL, X0, 0.0, Z1 - HALF), v(M, 0.0, 0.0), 6); // back
    b.run(p(WALL, X0 - HALF, 0.0, Z1).yaw(ALONG_Z), v(0.0, 0.0, M), 8); // port
    // Starboard, round the yard's doorway (its second module).
    b.put(p(WALL, X1 + HALF, 0.0, Z1).yaw(ALONG_Z));
    b.run(
        p(WALL, X1 + HALF, 0.0, DOOR_Z1).yaw(ALONG_Z),
        v(0.0, 0.0, M),
        6,
    );
    // The mouth wall, round the doorway (x −1.25..1.25); the ship's own
    // airlock frames the hole.
    b.run(p(WALL, X0, 0.0, HALF), v(M, 0.0, 0.0), 2);
    b.run(p(QUARTER, -2.5, 0.0, HALF), v(0.0, 1.5, 0.0), 2);
    b.run(p(QUARTER, 1.25, 0.0, HALF), v(0.0, 1.5, 0.0), 2);
    b.run(p(WALL, 2.5, 0.0, HALF), v(M, 0.0, 0.0), 2);

    // The storeys over it: window bays down both flanks, plate on the
    // mouth wall, and the back wall's two piers either side of the great
    // window.
    let mut s = 1;
    while s < 3 {
        let y = UP * s as f32;
        b.run(p(BAY, X0 - HALF, y, Z1).yaw(ALONG_Z), v(0.0, 0.0, M), 8);
        b.run(
            p(BAY, X1 + HALF, y, 0.0).yaw(ALONG_NEG_Z),
            v(0.0, 0.0, -M),
            8,
        );
        b.run(p(WALL, X0, y, HALF), v(M, 0.0, 0.0), 6);
        b.put(p(WALL, X0, y, Z1 - HALF));
        b.put(p(WALL, 5.0, y, Z1 - HALF));
        s += 1;
    }
    // The roof, and the pipe runs along its ridge.
    b.grid(p(CEILING, X0, ROOF, Z1), 6, 8);
    b.run(
        p(PIPES, -2.5, ROOF - 0.6, Z1).yaw(ALONG_Z),
        v(0.0, 0.0, 5.0),
        4,
    );
}

// ---- The walkways ----

/// **The mezzanine, the balcony, the gallery and the stair**: kit deck
/// over kit deckhead, a pipe bundle for a girder under every open edge,
/// railed where it looks over the hall, and the stair up the port aisle.
const fn walkways(b: &mut Buf) {
    let under = UP - 0.12;
    // The mezzanine over the port aisle, z −20..−7.5.
    b.grid(p(FLOOR, X0, UP, Z1), 1, 5);
    b.grid(p(CEILING, X0, under, Z1), 1, 5);
    // The balcony across the back.
    b.grid(p(FLOOR, -5.0, UP, Z1), 5, 1);
    b.grid(p(CEILING, -5.0, under, Z1), 5, 1);
    // The gallery deckhead over the starboard aisle.
    b.grid(p(FLOOR, 5.0, UP + 0.02, -17.5), 1, 7);
    b.grid(p(CEILING, 5.0, under, -17.5), 1, 7);
    // The girders under the open edges.
    let girder = UP - 0.35;
    b.run(p(PIPES, -5.0, girder, -17.5).scale(0.5), v(M, 0.0, 0.0), 5);
    b.run(
        p(PIPES, -5.0, girder, -17.5).yaw(ALONG_Z).scale(0.5),
        v(0.0, 0.0, M),
        4,
    );
    b.run(
        p(PIPES, 5.0, girder, -17.5).yaw(ALONG_Z).scale(0.5),
        v(0.0, 0.0, M),
        7,
    );
    // Railings: the mezzanine's edge, the balcony's, and the pit's lip.
    b.run(p(RAIL, -5.0, UP, -17.5).yaw(ALONG_Z), v(0.0, 0.0, M), 4);
    b.run(p(RAIL, -5.0, UP, -17.5), v(M, 0.0, 0.0), 5);
    b.run(p(RAIL, 0.0, 0.0, -15.0).yaw(ALONG_Z), v(0.0, 0.0, M), 3);
    b.run(p(RAIL, -5.0, 0.0, -7.5), v(M, 0.0, 0.0), 2);
    b.run(p(RAIL, -5.0, 0.0, -15.0).yaw(ALONG_Z), v(0.0, 0.0, M), 3);
    // The posts.
    b.run(p(POST, -5.0, 0.0, -7.5).scale(1.06), v(0.0, 0.0, -5.0), 3);
    b.run(p(POST, 0.0, 0.0, -17.5).scale(1.06), v(2.5, 0.0, 0.0), 3);
    b.run(p(POST, 5.0, 0.0, -2.5).scale(1.06), v(0.0, 0.0, -5.0), 3);
    // The stair: up the port aisle, rising away from the mouth.
    let s = 1.031;
    b.put(p("sm_bld_walkway_stairs_01", X0, UP - 0.29 * s, -7.81).scale(s));
}

// ---- The great window ----

/// **The great window** behind the throne: the back wall's upper two
/// storeys between the piers are glass, mullioned with girders.
const fn great_window(b: &mut Buf) {
    // Mullions, two posts high.
    let mut i = 0;
    while i < 4 {
        let x = -4.85 + 3.233 * i as f32;
        b.run(p(POST, x, UP, Z1 + 0.2).scale(1.06), v(0.0, 3.0, 0.0), 2);
        i += 1;
    }
    // The transoms: pipe bundles laid across, sill, middle and head.
    let mut j = 0;
    while j < 3 {
        let y = UP + 0.5 + 2.6 * j as f32;
        b.run(p(PIPES, -5.0, y, Z1 + 0.3).scale(0.5), v(M, 0.0, 0.0), 4);
        j += 1;
    }
}

// ---- The pit ----

const HEAP: &str = "sat_env_scrap_pile_02";

/// **The pit**: heaps of picked scrap, hulk shells, a broken strut.
const fn pit(b: &mut Buf) {
    let floor = PIT;
    b.put(p(HEAP, -2.8, floor + 0.26, -9.4).scale(0.42).yaw(0.6));
    b.put(p(HEAP, -1.6, floor + 0.2, -13.4).scale(0.33).yaw(2.6));
    b.put(p(HEAP, -4.0, floor + 0.15, -12.2).scale(0.26).yaw(-1.4));
    b.put(p("sat_env_debris_shell_04", -4.3, floor + 0.9, -8.4).yaw(1.0));
    b.put(
        p("sat_env_debris_shell_06", -0.7, floor + 1.4, -11.2)
            .yaw(2.4)
            .tilt(TIPPED),
    );
    b.put(p("sat_veh_part_misc_018", -3.0, floor + 0.7, -14.2).yaw(1.9));
}

// ---- The crane ----

const HOOK: &str = "sat_bld_crane_hook_wire_01";
const NOSE: &str = "sat_veh_part_cockpit_01";
const DISC: &str = "sat_prop_energyport_01";
const CABLE: &str = "sm_prop_cable_01";

/// **The gantry crane** over the pit: its beam wall to wall, the magnet
/// and the claw hanging off it, and the cab's desk on the mezzanine.
const fn crane(b: &mut Buf) {
    // The beam: three pipe bundles, wall to wall, and its two hangers.
    b.run(p(PIPES, X0, BEAM + 0.53, BEAM_Z), v(5.0, 0.0, 0.0), 3);
    b.put(p(POST, X0 + 0.3, BEAM + 1.0, BEAM_Z).scale(0.3));
    b.put(p(POST, X1 - 0.3, BEAM + 1.0, BEAM_Z).scale(0.3));
    // The magnet on its cable.
    b.put(p(CABLE, MAGNET_X, BEAM - 2.5, BEAM_Z).tilt(LAID));
    b.put(p(DISC, MAGNET_X, BEAM - 2.5 - 0.51, BEAM_Z));
    // The cab's desk on the mezzanine, by its levers.
    b.put(p("sm_prop_workbench_03", -6.75, UP, -18.4).yaw(ALONG_NEG_Z));
    b.put(p("sm_prop_radio_01", -6.9, UP + 1.23, -18.4).yaw(ALONG_NEG_Z));
    b.put(p("sat_prop_screen_small_02", X0 + 0.08, UP + 1.6, -16.2).yaw(FRAC_PI_2 + ALONG_Z));
}

// ---- The jewellery wall ----

/// **The jewellery wall**: the starboard aisle under the gallery. The
/// shelf itself is the stock paint; this is its setting — light panels
/// along the gallery's edge (the yard sells them) and a cog over each
/// bay.
const fn jewels(b: &mut Buf) {
    let mut i = 0;
    while i < 7 {
        let z = -1.6 - 2.3 * i as f32;
        b.put(p("sat_prop_light_panel_02", 5.3, UP - 0.26, z));
        i += 1;
    }
    let mut j = 0;
    while j < 3 {
        let z = -2.5 - 5.0 * j as f32;
        b.put(
            p("sat_signborder_cog_01", 5.0, 2.3, z - 0.26)
                .yaw(ALONG_Z)
                .scale(0.45),
        );
        j += 1;
    }
}

// ---- The counter ----

/// **The tally hopper and the crusher**, under the balcony. The hopper's
/// plate is the handshake (x 2.5..3.1 on the back wall); a chute comes
/// out of the wall over it, screens either side read the tally, and the
/// crusher stands on its own ground beside the pit.
const fn counter(b: &mut Buf) {
    b.put(p("sat_veh_part_misc_03", 2.8, 2.2, Z1 + 0.4).yaw(ALONG_NEG_Z));
    b.put(p("sat_prop_screen_small_02", 1.7, 1.6, Z1 + 0.08));
    b.put(p("sat_prop_screen_small_02", 3.9, 1.6, Z1 + 0.08));
    b.put(p("sm_prop_supercomputer_01", 5.6, 0.0, Z1 + 1.2).scale(0.7));
    b.put(p("sm_prop_locker_01", 6.9, 0.0, Z1 + 0.05));
    // The crusher, its maw to the hall.
    b.put(p("sat_prop_detail_struts_01", -2.5, 0.0, -19.4).scale(0.75));
    b.put(
        p("sat_prop_battery_03", -2.5, 0.32, -17.7)
            .scale(1.6)
            .yaw(ALONG_Z),
    );
    // On the back plate (it is 0.03 m deep either side of its origin).
    b.put(p("sat_signborder_warning_01", -1.0, 2.2, Z1 + 0.035).scale(0.45));
}

// ---- The balcony ----

/// **The baron's balcony**: the throne facing the hall over a heap of its
/// own, a strongbox, and the gong's cable on the port pier.
const fn balcony(b: &mut Buf) {
    b.put(p("sat_prop_throne_02", 1.25, UP, -18.4));
    b.put(p("sat_prop_detail_box_03", -3.2, UP, -19.4).yaw(-0.2));
    b.put(p("sat_prop_detail_box_03", 4.6, UP, -19.4).yaw(0.2));
    // The cable runs 2.5 m up from its origin: from the gong's rim
    // (6.5 m) to the deckhead (9 m). It hung a third of a metre clear of
    // both, and the gong on nothing.
    b.put(p(CABLE, -5.9, 6.5, Z1 + 0.3).tilt(LAID));
}

// ---- The stalls ----

/// **The stalls under the mezzanine** — ship parts set out like rings in a
/// case — and the junk by the mouth.
const fn stalls(b: &mut Buf) {
    b.put(p("sm_prop_cage_01", X0 + 0.7, 0.0, -18.3).yaw(ALONG_NEG_Z));
    b.put(p("sat_veh_part_engine_02", X0 + 1.0, 0.92, -13.2).scale(0.8));
    b.put(p("sat_veh_part_misc_018", X0 + 0.9, 0.88, -9.3).yaw(0.3));
    b.put(
        p("sat_signborder_rocket_01", X0 + 0.08, 2.3, -16.0)
            .yaw(FRAC_PI_2 + ALONG_Z)
            .scale(0.45),
    );
    // By the mouth: cargo, a cage, a tank, a heap nobody has sorted.
    b.put(p("sm_prop_cargo_01", -4.2, 0.0, -0.8).yaw(0.1));
    b.put(p("sat_prop_detail_box_03", -3.0, 0.0, -0.7).yaw(-0.3));
    b.put(p(HEAP, -6.3, 0.0, -1.2).scale(0.16).yaw(0.4));
    b.put(p("sm_prop_cage_01", 4.4, 0.0, -0.8).yaw(0.2));
    b.put(p("sm_prop_cargo_01", 5.8, 0.0, -0.6).yaw(-0.3));
    b.put(p("sat_prop_detail_box_03", 6.8, 0.0, -0.7).yaw(0.4));
}

// ---- The trophies ----

/// **What the yard is proudest of**, bolted high where everybody can see
/// it: engines on the flanks, a hulk's nose over the mouth.
const fn trophies(b: &mut Buf) {
    b.put(p("sat_veh_part_engine_02", X0 + 1.0, 7.4, -4.0));
    b.put(p("sat_veh_part_engine_02", X1 - 1.0, 7.4, -15.0));
    b.put(p("sat_env_debris_shell_06", X1 - 0.26, 5.0, -9.0).yaw(ALONG_NEG_Z));
    // Its tail bolted to the wall, its nose out over the hall (it was
    // turned the other way, five metres of it through the wall and into
    // the ship docked there).
    b.put(p(NOSE, 0.5, 6.6, -0.6).yaw(std::f32::consts::PI + 0.15));
}

// ---- The furniture yard ----

const FLOOD: &str = "guild_flood_pair";
const NET: &str = "neptune_net";

/// **The furniture yard**: a one-storey bay off the starboard hull,
/// through a doorway at the back of the jewellery aisle, where the yard
/// sets out what it stripped from the hulks' crew decks — benches, desks,
/// cots — in two lots either side of a cross aisle (the stock paint).
/// Work floods on the walls, light panels under the deckhead, cargo
/// netting slung on the far wall, and the yard's own unsold junk stacked
/// along its front and back walls.
const fn yard(b: &mut Buf) {
    // The plate: deck, deckhead, and the three walls of its own.
    b.grid(p(FLOOR, X1, 0.0, Z1), 5, 4);
    b.grid(p(CEILING, X1, UP - 0.12, Z1), 5, 4);
    b.run(p(WALL, YX1 + HALF, 0.0, Z1).yaw(ALONG_Z), v(0.0, 0.0, M), 4);
    b.run(p(WALL, X1, 0.0, Z1 - HALF), v(M, 0.0, 0.0), 5);
    b.run(p(WALL, X1, 0.0, YZ0 + HALF), v(M, 0.0, 0.0), 5);
    // The doorway's jambs: two girders stood up in the cut hull.
    b.put(p(POST, X1, 0.0, DOOR_Z0).scale(1.06));
    b.put(p(POST, X1, 0.0, DOOR_Z1).scale(1.06));
    // Light panels under the deckhead, over both lots.
    let mut i = 0;
    while i < 3 {
        let x = 11.0 + 3.5 * i as f32;
        b.put(p("sat_prop_light_panel_02", x, UP - 0.26, -12.8));
        b.put(p("sat_prop_light_panel_02", x, UP - 0.26, -17.2));
        i += 1;
    }
    // Work floods, high on the back and front walls.
    b.put(p(FLOOD, 11.0, 2.45, Z1 + 0.15).yaw(FRAC_PI_2));
    b.put(p(FLOOD, 17.0, 2.45, Z1 + 0.15).yaw(FRAC_PI_2));
    b.put(p(FLOOD, 11.0, 2.45, YZ0 - 0.15).yaw(FRAC_PI_2));
    b.put(p(FLOOD, 17.0, 2.45, YZ0 - 0.15).yaw(FRAC_PI_2));
    // Cargo netting slung down the far wall: on it, not a hand's breadth
    // off it (laid, the net reaches 0.71 m outboard of its origin).
    b.put(p(NET, YX1 - 0.72, 0.25, Z1 + 0.2).tilt(LAID).scale(0.95));
    b.put(p(NET, YX1 - 0.72, 0.25, -14.95).tilt(LAID).scale(0.95));
    // Along the back wall: stripped mess benches stacked two high, and a
    // rusted cot stood on its end.
    b.put(p("cargo_couch_8", 12.0, 0.0, -19.4));
    b.put(p("cargo_couch_8", 12.1, 1.05, -19.4).yaw(0.06));
    b.put(p("cargo_bed_1", 16.4, 1.35, -19.85).tilt(STOOD));
    // Along the front wall: crates and a cage of what is not sorted yet,
    // and the cart of what came in this morning, at the aisle's end.
    b.put(p("sm_prop_cargo_01", 11.0, 0.0, -10.6).yaw(0.1));
    b.put(p("sm_prop_cage_01", 17.6, 0.0, -10.65));
    b.put(p("sat_prop_cart_filled_01", 8.3, 0.0, -11.4));
}

// ---- Light ----

const SODIUM: Color = Color::srgb(1.0, 0.72, 0.38);
const WORK: Color = Color::srgb(0.95, 0.9, 0.8);
const RING: Color = Color::srgb(0.6, 0.78, 1.0);
const EMBER: Color = Color::srgb(1.0, 0.38, 0.12);
const GOLD: Color = Color::srgb(1.0, 0.8, 0.35);
const SIREN: Color = Color::srgb(1.0, 0.08, 0.05);
const ARC: Color = Color::srgb(0.55, 0.75, 1.0);

static LAMPS: [Lamp; 19] = [
    // The mouth.
    Lamp::new(v(0.0, 2.6, -2.0), WORK, 350_000.0, 11.0),
    // The work light over the weighbridge, slung under the beam, and the
    // hard key under it that the weighing is done by.
    Lamp::new(v(2.5, 6.2, -12.0), SODIUM, 900_000.0, 18.0),
    Lamp::new(v(2.5, 3.2, -11.5), WORK, 600_000.0, 10.0),
    // The jewellery wall, both ends.
    Lamp::new(v(6.2, 2.6, -8.0), WORK, 500_000.0, 11.0),
    Lamp::new(v(6.2, 2.6, -14.0), SODIUM, 400_000.0, 10.0),
    // The pit's own glow, from the crusher's maw.
    Lamp::new(v(-2.5, -0.6, -13.5), EMBER, 400_000.0, 10.0),
    // The ring's light through the great window.
    Lamp::new(v(0.0, 6.5, -17.0), RING, 500_000.0, 16.0),
    // The baron's balcony, and the back hall under it.
    Lamp::new(v(1.25, 5.2, -18.6), GOLD, 250_000.0, 9.0),
    Lamp::new(v(0.5, 2.6, -16.5), SODIUM, 400_000.0, 10.0),
    // The stalls under the mezzanine.
    Lamp::new(v(-6.25, 2.2, -13.0), SODIUM, 400_000.0, 10.0),
    Lamp::new(v(-6.25, 2.2, -17.5), SODIUM, 300_000.0, 9.0),
    // The hulk's nose over the mouth, lit like a trophy.
    Lamp::new(v(0.5, 5.2, -3.5), GOLD, 250_000.0, 10.0),
    // The hall's middle, at the storey line.
    Lamp::new(v(1.5, 4.0, -7.0), SODIUM, 600_000.0, 14.0),
    // Rust: a sodium wash high in the hulks' ribs, either side.
    Lamp::new(v(-4.0, 7.0, -6.0), SODIUM, 600_000.0, 16.0),
    Lamp::new(v(5.0, 7.0, -16.0), EMBER, 400_000.0, 14.0),
    // The furniture yard's floods, over both lots.
    Lamp::new(v(11.0, 2.4, -12.8), WORK, 450_000.0, 10.0),
    Lamp::new(v(17.0, 2.4, -12.8), SODIUM, 350_000.0, 9.0),
    Lamp::new(v(11.0, 2.4, -17.2), SODIUM, 350_000.0, 9.0),
    Lamp::new(v(17.0, 2.4, -17.2), WORK, 450_000.0, 10.0),
];

// ---- The toys ----

/// The storm shutters over the great window.
const SHUTTER: &str = "sat_bld_wall_04";

static SWITCHES: [Switch; 4] = [
    // Toggle 0: the jewellery wall's display lights.
    Switch {
        bit: 0,
        on: &[],
        off: &[],
        lamps: &[
            Lamp::new(v(6.5, 2.7, -3.5), WORK, 80_000.0, 6.0),
            Lamp::new(v(6.5, 2.7, -13.5), WORK, 80_000.0, 6.0),
        ],
    },
    // Toggle 1: the repo siren.
    Switch {
        bit: 1,
        on: &[],
        off: &[],
        lamps: &[
            Lamp::new(v(-3.0, 7.5, -6.0), SIREN, 700_000.0, 18.0),
            Lamp::new(v(4.0, 7.5, -15.0), SIREN, 700_000.0, 18.0),
        ],
    },
    // Toggle 2: the storm shutters over the great window — six hull
    // plates off some other ship, rolled down against the ring's grit.
    Switch {
        bit: 2,
        on: &[
            p(SHUTTER, -4.5, UP + 0.6, Z1 + 0.3).scale(0.6),
            p(SHUTTER, -1.5, UP + 0.6, Z1 + 0.3).scale(0.6),
            p(SHUTTER, 1.5, UP + 0.6, Z1 + 0.3).scale(0.6),
            p(SHUTTER, -4.5, UP + 3.6, Z1 + 0.3).scale(0.6),
            p(SHUTTER, -1.5, UP + 3.6, Z1 + 0.3).scale(0.6),
            p(SHUTTER, 1.5, UP + 3.6, Z1 + 0.3).scale(0.6),
        ],
        off: &[],
        lamps: &[],
    },
    // Toggle 3: the claw. Down, the nose lies in the heap and the hook
    // hangs high; thrown, the nose is hauled up out of the pit.
    Switch {
        bit: 3,
        on: &[
            p(HOOK, CLAW_X, 3.3, BEAM_Z),
            p(NOSE, CLAW_X, 2.25, BEAM_Z - 3.0).tilt(STOOD).yaw(0.4),
        ],
        off: &[
            p(HOOK, CLAW_X, BEAM - 2.2, BEAM_Z),
            p(NOSE, CLAW_X - 0.6, PIT + 0.9, -14.0).yaw(0.25),
        ],
        lamps: &[],
    },
];

static FLASHES: [Flash; 3] = [
    // Press 0: the magnet lets go. Its load shows under it and falls into
    // the pit, in a blue arc's flash.
    Flash {
        n: 0,
        lamp: Some(Lamp::new(v(MAGNET_X, 4.0, BEAM_Z), ARC, 400_000.0, 12.0)),
        kick: &[
            p(HEAP, MAGNET_X, PIT + 0.1, BEAM_Z).scale(0.2).yaw(1.1),
            p("sat_env_debris_shell_04", MAGNET_X, PIT + 0.9, BEAM_Z + 0.3).yaw(2.0),
        ],
        travel: v(0.0, 4.6, 0.0),
        secs: 0.9,
    },
    // Press 1: the crusher bales; a fresh bale is shoved out of its maw.
    Flash {
        n: 1,
        lamp: Some(Lamp::new(v(-1.0, 1.0, -16.0), EMBER, 300_000.0, 9.0)),
        kick: &[p("sm_prop_cargo_01", -0.9, 0.0, -15.6).scale(0.6).yaw(0.2)],
        travel: v(-1.4, 0.0, -0.6),
        secs: 1.4,
    },
    // Press 2: the baron's gong.
    Flash {
        n: 2,
        lamp: Some(Lamp::new(v(-5.9, 5.0, -19.0), GOLD, 250_000.0, 10.0)),
        // Hung from the cable: its rim at the cable's foot (6.5 m).
        kick: &[p(DISC, -5.9, 5.84, Z1 + 0.35).tilt(STOOD).scale(0.8)],
        travel: v(0.0, 0.0, 0.35),
        secs: 1.2,
    },
];

// ---- The windows ----

/// The bay panel's opening: its middle's height off its foot, its size.
const BAY_MID: f32 = 1.55;
const BAY_W: f32 = 1.7;
const BAY_H: f32 = 1.1;

/// Every pane: the flanks' bays on the two upper storeys, and the great
/// window.
const fn windows() -> [Window; 33] {
    let pane = Window {
        at: v(0.0, 6.0, Z1 + 0.05),
        w: 10.0,
        h: 6.0,
        facing: v(0.0, 0.0, 1.0),
    };
    let mut out = [pane; 33];
    let mut i = 0;
    while i < 16 {
        let storey = (i / 8 + 1) as f32;
        let k = (i % 8) as f32;
        let y = UP * storey + BAY_MID;
        out[1 + 2 * i] = Window {
            at: v(X0 - HALF, y, Z1 + M * k + M * 0.5),
            w: BAY_W,
            h: BAY_H,
            facing: v(1.0, 0.0, 0.0),
        };
        out[2 + 2 * i] = Window {
            at: v(X1 + HALF, y, -M * k - M * 0.5),
            w: BAY_W,
            h: BAY_H,
            facing: v(-1.0, 0.0, 0.0),
        };
        i += 1;
    }
    out
}

static WINDOWS: [Window; 33] = windows();

#[cfg(test)]
mod tests {
    use bevy::prelude::Vec3;
    use space_trucking::sim::room::{Host, PORT, Rooms, SHIP};

    use crate::rig::EYE_HEIGHT;
    use crate::room::{Envelope, Placed, charts, frame};

    /// The ship, and Saturn at its port airlock, as the body walks them.
    fn envelope() -> Envelope {
        let net = Host::Saturn.net().expect("Saturn brings a space");
        let saturn = Placed {
            id: PORT,
            host: Some(Host::Saturn),
            net,
            frame: frame(PORT),
            charts: charts(PORT, net),
        };
        let ship = Placed::of(&Rooms::new(), SHIP).expect("the ship");
        Envelope::of(&[ship, saturn])
    }

    /// Walk the body through `legs` (plan points in Saturn's frame), a
    /// small step at a time; answers where it got to, in Saturn's frame.
    fn walk(env: &Envelope, from: (f32, f32), legs: &[(f32, f32)]) -> Vec3 {
        let f = frame(PORT);
        let mut eye = f.transform_point(Vec3::new(from.0, EYE_HEIGHT, from.1));
        for &(x, z) in legs {
            for _ in 0..3000 {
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

    /// From the airlock down the jewellery aisle, through the doorway
    /// into the furniture yard and across its cross aisle; and the hull
    /// either side of the doorway still stops a body.
    #[test]
    fn the_yard_is_walkable_from_the_mouth() {
        let env = envelope();
        let into = [(0.0, -1.0), (4.0, -8.0), (6.5, -16.25), (8.5, -16.25)];
        let at = walk(&env, (0.0, 0.6), &into);
        assert!(near(at, 8.5, -16.25), "stopped short of the yard at {at}");
        let mut across = into.to_vec();
        across.extend([(8.5, -15.0), (19.0, -15.0)]);
        let at = walk(&env, (0.0, 0.6), &across);
        assert!(
            near(at, 19.0, -15.0),
            "stopped short of the far wall at {at}"
        );
        assert!(at.y < EYE_HEIGHT + 0.1, "the yard is on the deck: {at}");
        let at = walk(&env, (0.0, 0.6), &[(0.0, -1.0), (6.5, -8.0), (9.0, -8.0)]);
        assert!(at.x < 7.6, "walked through the starboard hull to {at}");
    }
}
