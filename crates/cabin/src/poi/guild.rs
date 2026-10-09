//! **The Spacing Guild Station's look** (docs/HOSTS.md). Its net is
//! `space_trucking::sim::hosts::guild`; this is what stands on it.
//!
//! Every prop is in the Guild's own frame, in metres: the mouth at the
//! origin, Y up, the depth running to −Z. Everything is built at compile
//! time (`poi::look` is a `const fn`), so the loops below are `while`
//! loops filling a fixed [`Kit`].

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

use bevy::prelude::*;

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::palette;
use crate::prop::Prop;

/// The Guild's look.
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

// The switch bits and press numbers: the net's (`sim::hosts::guild`).
const FLOODS: u8 = 0;
const LOCKDOWN: u8 = 1;
const BLINDS: u8 = 2;
const TICKET: u8 = 0;
const BELL: u8 = 1;
const KLAXON: u8 = 2;
const TUBE: u8 = 3;

// ---- The grid ----

/// The structural module, metres.
const M: f32 = 2.5;
/// One storey.
const UP: f32 = 3.0;
/// Half a kit wall's thickness: its centre line stands this far behind
/// the chart, so its face is the chart.
const WALL_HALF: f32 = 0.11;

/// The yaws that run a kit piece's own +X along a wall, named for the
/// way the wall faces (its inward normal).
const FACE_NEG_Z: f32 = 0.0;
const FACE_POS_Z: f32 = PI;
const FACE_POS_X: f32 = -FRAC_PI_2;
const FACE_NEG_X: f32 = FRAC_PI_2;

/// The yaws that turn a bought prop's front (its own +Z) to look along
/// an axis.
const LOOK_NZ: f32 = PI;
const LOOK_PX: f32 = FRAC_PI_2;
const LOOK_NX: f32 = -FRAC_PI_2;

/// Half a turn about X: a floor-standing thing hung from a deckhead.
const UPSIDE_DOWN: Quat = Quat::from_xyzw(1.0, 0.0, 0.0, 0.0);
/// A quarter turn about X, its own +Y onto −Z: a panel laid flat, or
/// (the same turn) a pipe's own +Z stood up.
const QUARTER_X: Quat = Quat::from_xyzw(-FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2);
/// A quarter turn about Z, its own +X down: a cable hung plumb.
const PLUMB: Quat = Quat::from_xyzw(0.0, 0.0, -FRAC_1_SQRT_2, FRAC_1_SQRT_2);
/// The seizure line's pitch: its −Z end down, about 20°.
const DOWNHILL: Quat = Quat::from_xyzw(-0.174_1, 0.0, 0.0, 0.984_7);

const fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

// ---- The const builder ----

const MAX: usize = 1400;

/// A fixed-size list of props, filled at compile time.
struct Kit {
    props: [Prop; MAX],
    n: usize,
}

impl Kit {
    // Only ever evaluated at compile time, into a static: the big array
    // never touches a runtime stack.
    #[allow(clippy::large_stack_arrays)]
    const fn new() -> Self {
        Self {
            props: [Prop::new("", Vec3::ZERO); MAX],
            n: 0,
        }
    }

    const fn put(&mut self, prop: Prop) {
        self.props[self.n] = prop;
        self.n += 1;
    }

    /// A kit wall facing −Z, its run from `x` toward +X.
    const fn wall_nz(&mut self, asset: &'static str, x: f32, y: f32, z: f32) {
        self.put(Prop::new(asset, p(x, y, z + WALL_HALF)).yaw(FACE_NEG_Z));
    }

    /// A kit wall facing +Z, its run from `x` toward +X.
    const fn wall_pz(&mut self, asset: &'static str, x: f32, y: f32, z: f32) {
        self.put(Prop::new(asset, p(x + M, y, z - WALL_HALF)).yaw(FACE_POS_Z));
    }

    /// A kit wall facing +X, its run from `z` toward +Z.
    const fn wall_px(&mut self, asset: &'static str, x: f32, y: f32, z: f32) {
        self.put(Prop::new(asset, p(x - WALL_HALF, y, z)).yaw(FACE_POS_X));
    }

    /// A kit wall facing −X, its run from `z` toward +Z.
    const fn wall_nx(&mut self, asset: &'static str, x: f32, y: f32, z: f32) {
        self.put(Prop::new(asset, p(x + WALL_HALF, y, z + M)).yaw(FACE_NEG_X));
    }

    /// Kit tiles over `[x0, x0 + nx·M] × [z0, z0 + nz·M]` at height `y`.
    const fn tiles(&mut self, asset: &'static str, x0: f32, y: f32, z0: f32, nx: u32, nz: u32) {
        self.tiles_scaled(asset, (x0, y, z0), nx, nz, 1.0);
    }

    /// The same, each tile `s` times life size.
    const fn tiles_scaled(
        &mut self,
        asset: &'static str,
        (x0, y, z0): (f32, f32, f32),
        nx: u32,
        nz: u32,
        s: f32,
    ) {
        let mut i = 0;
        while i < nx {
            let mut j = 0;
            while j < nz {
                let at = p(x0 + i as f32 * M * s, y, z0 + j as f32 * M * s);
                self.put(Prop::new(asset, at).scale(s));
                j += 1;
            }
            i += 1;
        }
    }

    /// A run of railing from `at` along a wall direction, whole pieces
    /// then a half where the length runs over.
    const fn rail(&mut self, at: Vec3, yaw: f32, halves: u32) {
        let (dx, dz) = step(yaw);
        let mut k = 0;
        while k < halves / 2 {
            let s = k as f32 * M;
            self.put(
                Prop::new("sm_bld_railing_01", p(at.x + dx * s, at.y, at.z + dz * s)).yaw(yaw),
            );
            k += 1;
        }
        if halves % 2 == 1 {
            let s = (halves / 2) as f32 * M;
            self.put(
                Prop::new(
                    "sm_bld_railing_half_01",
                    p(at.x + dx * s, at.y, at.z + dz * s),
                )
                .yaw(yaw),
            );
        }
    }

    /// A stepped heap of `asset` (each cell `wide` by `tall` by `deep`
    /// metres) on a base `nx` by `nz`, its middle at `at`, every crate
    /// turned `skew` and then a little more.
    const fn heap(
        &mut self,
        asset: &'static str,
        (wide, tall, deep): (f32, f32, f32),
        at: Vec3,
        (nx, nz): (u32, u32),
        skew: f32,
    ) {
        let (mut ax, mut az, mut layer) = (nx, nz, 0);
        while ax > 0 && az > 0 {
            let mut i = 0;
            while i < ax {
                let mut j = 0;
                while j < az {
                    let x = at.x + (i as f32 - (ax - 1) as f32 * 0.5) * wide;
                    let z = at.z + (j as f32 - (az - 1) as f32 * 0.5) * deep;
                    // Set down by a machine that does not care.
                    let wobble = ((i * 7 + j * 3 + layer * 5) % 5) as f32 * 0.06 - 0.12;
                    let spot = p(x, at.y + layer as f32 * tall, z);
                    self.put(Prop::new(asset, spot).yaw(skew + wobble));
                    j += 1;
                }
                i += 1;
            }
            ax -= 1;
            az -= 1;
            layer += 1;
        }
    }
}

/// Where a piece's own +X goes under one of the four wall yaws.
const fn step(yaw: f32) -> (f32, f32) {
    if yaw == FACE_NEG_Z {
        (1.0, 0.0)
    } else if yaw == FACE_POS_Z {
        (-1.0, 0.0)
    } else if yaw == FACE_POS_X {
        (0.0, 1.0)
    } else {
        (0.0, -1.0)
    }
}

static BUILT: Kit = build();
const N: usize = BUILT.n;
static PROPS: [Prop; N] = trim(&BUILT);

const fn trim<const K: usize>(kit: &Kit) -> [Prop; K] {
    let mut out = [Prop::new("", Vec3::ZERO); K];
    let mut i = 0;
    while i < K {
        out[i] = kit.props[i];
        i += 1;
    }
    out
}

const fn build() -> Kit {
    let mut kit = Kit::new();
    fabric(&mut kit);
    vestibule(&mut kit);
    hall(&mut kit);
    armoury(&mut kit);
    counter(&mut kit);
    gallery(&mut kit);
    hangar(&mut kit);
    kit
}

// ---- The fabric ----

const WALL: &str = "sm_bld_base_wall_01";
const WINDOW: &str = "sm_bld_wall_window_02";
const QUARTER: &str = "sm_bld_base_wall_quarter_01";
const HALF: &str = "sm_bld_base_wall_half_01";
const FLOOR: &str = "sm_bld_base_floor_combined_01";
const CEILING: &str = "sm_bld_base_ceiling_01";
const PILLAR: &str = "sm_bld_base_pillar_01";

/// Which modules of the gallery's starboard wall are glass, far end
/// (z −20..−17.5) first.
const GALLERY_GLASS: [bool; 6] = [false, true, false, true, false, false];

const fn fabric(kit: &mut Kit) {
    // Decks.
    kit.tiles(FLOOR, -3.75, 0.0, -5.0, 3, 2); // the vestibule
    kit.tiles(FLOOR, -7.5, 0.0, -20.0, 6, 6); // the hall
    kit.tiles(FLOOR, -2.5, 0.0, -22.5, 2, 1); // the overlook
    kit.tiles(FLOOR, 2.5, UP, -20.0, 2, 6); // the gallery
    kit.tiles(FLOOR, 0.0, UP, -20.0, 1, 1); // the landing
    // Deckheads.
    kit.tiles(CEILING, -3.75, UP, -5.0, 3, 2);
    kit.tiles(CEILING, -7.5, 2.0 * UP, -20.0, 6, 6);
    kit.tiles(CEILING, 2.5, UP - 0.01, -20.0, 2, 6);
    kit.tiles(CEILING, 0.0, UP - 0.01, -20.0, 1, 1);

    // The mouth: plate either side of the airlock's width, a header over.
    kit.wall_nz(WALL, -3.75, 0.0, 0.0);
    kit.wall_nz(WALL, 1.25, 0.0, 0.0);
    kit.wall_nz(HALF, -1.25, 2.5, 0.0);
    // The vestibule's flanks.
    kit.wall_px(WALL, -3.75, 0.0, -5.0);
    kit.wall_px(WALL, -3.75, 0.0, -2.5);
    kit.wall_nx(WALL, 3.75, 0.0, -2.5);
    kit.wall_nx(WALL, 3.75, 0.0, -5.0);

    // The hall's near wall: either side of the vestibule's opening below,
    // whole above; one pane of the gallery's stretch looks back at the
    // ship.
    kit.wall_nz(WALL, -7.5, 0.0, -5.0);
    kit.wall_nz(QUARTER, -5.0, 0.0, -5.0);
    kit.wall_nz(QUARTER, -5.0, 1.5, -5.0);
    kit.wall_nz(QUARTER, 3.75, 0.0, -5.0);
    kit.wall_nz(QUARTER, 3.75, 1.5, -5.0);
    kit.wall_nz(WALL, 5.0, 0.0, -5.0);
    kit.wall_nz(WALL, -7.5, UP, -5.0);
    kit.wall_nz(WALL, -5.0, UP, -5.0);
    kit.wall_nz(WALL, -2.5, UP, -5.0);
    kit.wall_nz(WALL, 0.0, UP, -5.0);
    kit.wall_nz(WINDOW, 2.5, UP, -5.0);
    kit.wall_nz(WALL, 5.0, UP, -5.0);

    // The long walls: plate below; above, the port clerestory's windows
    // to space, and the gallery's own.
    let mut k = 0;
    while k < 6 {
        let z = -20.0 + k as f32 * M;
        kit.wall_px(WALL, -7.5, 0.0, z);
        kit.wall_nx(WALL, 7.5, 0.0, z);
        let clerestory = k > 0 && k < 5;
        kit.wall_px(if clerestory { WINDOW } else { WALL }, -7.5, UP, z);
        kit.wall_nx(if GALLERY_GLASS[k] { WINDOW } else { WALL }, 7.5, UP, z);
        k += 1;
    }

    // The proscenium over the hangar: a header from the deckhead down.
    let mut k = 0;
    while k < 6 {
        kit.wall_pz(HALF, -7.5 + k as f32 * M, 4.5, -20.0);
        k += 1;
    }

    // Railings: the hall's edge either side of the overlook, the
    // overlook's three sides, the gallery's two open edges, the landing.
    kit.rail(p(-7.5, 0.0, -20.0), FACE_NEG_Z, 4);
    kit.rail(p(2.5, 0.0, -20.0), FACE_NEG_Z, 4);
    kit.rail(p(-2.5, 0.0, -20.0), FACE_NEG_X, 2);
    kit.rail(p(2.5, 0.0, -20.0), FACE_NEG_X, 2);
    kit.rail(p(-2.5, 0.0, -22.5), FACE_NEG_Z, 1);
    kit.rail(p(1.25, 0.0, -22.5), FACE_NEG_Z, 1);
    // The overlook's console: a stub of plate the floods and the klaxon
    // are set into, a warning lamp on top.
    kit.put(Prop::new(QUARTER, p(1.25, 0.0, -22.5 - WALL_HALF)).yaw(FACE_POS_Z));
    kit.put(Prop::new(QUARTER, p(0.0, 0.0, -22.5 - WALL_HALF)).yaw(FACE_POS_Z));
    kit.put(Prop::new("guild_beacon", p(0.0, 1.5, -22.62)));
    kit.rail(p(0.0, UP, -20.0), FACE_NEG_Z, 6);
    kit.rail(p(2.5, UP, -5.0), FACE_NEG_X, 10);
    kit.rail(p(0.0, UP, -17.5), FACE_NEG_X, 2);

    // The posts the gallery stands on, and the landing's.
    let posts = [
        (2.5, -5.3),
        (2.5, -9.4),
        (2.5, -13.75),
        (2.5, -17.5),
        (0.2, -17.6),
        (0.2, -19.8),
        (2.5, -19.8),
        (7.3, -19.8),
    ];
    let mut i = 0;
    while i < posts.len() {
        kit.put(Prop::new(PILLAR, p(posts[i].0, 0.0, posts[i].1)).scale(0.7));
        i += 1;
    }

    // The stair, the ship's own pattern: its head on the landing.
    let s = 1.031;
    kit.put(
        Prop::new(
            "sm_bld_walkway_stairs_01",
            p(0.0, UP - 0.29 * s, -17.5 - 0.31),
        )
        .scale(s),
    );
}

// ---- The vestibule: take a number ----

const fn vestibule(kit: &mut Kit) {
    // The queue: posts either side of the way in.
    let posts = [
        (-1.7, -0.9),
        (-1.7, -2.45),
        (-1.7, -4.0),
        (1.7, -0.9),
        (1.7, -4.0),
    ];
    let mut i = 0;
    while i < posts.len() {
        kit.put(Prop::new(PILLAR, p(posts[i].0, 0.0, posts[i].1)).scale(0.34));
        i += 1;
    }
    // The ticket kiosk on the starboard flank, by its button.
    kit.put(Prop::new("guild_ticket_kiosk", p(3.0, 0.0, -3.0)).yaw(LOOK_NX));
    // The port flank: a bench for the wait, a plant for the wait after
    // that, and the Guild's filing, which has outgrown its office.
    kit.put(Prop::new("guild_bench", p(-3.25, 0.0, -2.6)).yaw(LOOK_PX));
    kit.put(Prop::new("plant_vase", p(-3.2, 0.0, -4.4)));
    kit.put(Prop::new("plant_vase", p(3.2, 0.0, -0.6)).yaw(1.3));
    kit.put(Prop::new("guild_crate_wide", p(-3.1, 0.0, -0.7)).yaw(LOOK_PX + 0.1));
    kit.put(Prop::new("guild_crate_wide", p(-3.1, 0.61, -0.75)).yaw(LOOK_PX - 0.08));
    // The work light.
    kit.put(
        Prop::new("hangar_strip", p(0.0, 2.88, -2.5))
            .tilt(UPSIDE_DOWN)
            .scale(2.0),
    );
}

// ---- The hall ----

const fn hall(kit: &mut Kit) {
    // The waiting benches, back to back: one row faces the counter, one
    // the cage.
    kit.put(Prop::new("guild_bench", p(-1.6, 0.0, -8.6)).yaw(LOOK_PX));
    kit.put(Prop::new("guild_bench", p(-1.6, 0.0, -11.4)).yaw(LOOK_PX));
    kit.put(Prop::new("guild_bench", p(-2.5, 0.0, -8.6)).yaw(LOOK_NX));
    kit.put(Prop::new("guild_bench", p(-2.5, 0.0, -11.4)).yaw(LOOK_NX));
    kit.put(Prop::new("plant_vase", p(-2.05, 0.0, -13.0)).yaw(0.4));
    kit.put(Prop::new("plant_vase", p(-6.9, 0.0, -5.7)).yaw(2.0));

    // The pendants, caged, hung from the high deckhead.
    let pendants = [
        (-4.0, -8.0),
        (-4.0, -14.5),
        (0.5, -9.0),
        (0.5, -15.0),
        (-1.75, -19.0),
    ];
    let mut i = 0;
    while i < pendants.len() {
        let at = p(pendants[i].0, 2.0 * UP - 0.12, pendants[i].1);
        kit.put(Prop::new("hangar_strip", at).tilt(UPSIDE_DOWN).scale(2.0));
        i += 1;
    }
    // The pipe runs along the deckhead, port side, toward the hangar.
    let mut k = 0;
    while k < 3 {
        let z = -20.0 + k as f32 * 5.0;
        kit.put(
            Prop::new("sm_prop_pipe_large_bundle_01", p(-6.6, 2.0 * UP - 0.6, z))
                .yaw(FACE_POS_X)
                .scale(0.8),
        );
        k += 1;
    }
    // The departures board over the way in: screens that never agree.
    let mut r = 0;
    while r < 2 {
        let mut c = 0;
        while c < 6 {
            let at = p(-1.4 + c as f32 * 0.56, 4.2 + r as f32 * 0.64, -5.12);
            kit.put(Prop::new("guild_wall_screen", at).yaw(LOOK_NZ));
            c += 1;
        }
        r += 1;
    }
}

// ---- The armoury: the stock, behind bars ----

/// The cage's span along the port wall, metres of z.
const CAGE: (f32, f32) = (-15.0, -10.0);
/// How far the cage's front stands out from the port wall.
const CAGE_X: f32 = -5.0;

const fn armoury(kit: &mut Kit) {
    // The cage's sides and roof.
    kit.put(Prop::new("cell_grille", p(-7.5, 0.0, CAGE.0)));
    kit.put(Prop::new("cell_grille", p(-7.5, 0.0, CAGE.1)));
    kit.put(Prop::new("cell_grille", p(-7.5, UP, CAGE.1)).tilt(QUARTER_X));
    kit.put(Prop::new("cell_grille", p(-7.5, UP, CAGE.1 - M)).tilt(QUARTER_X));
    // Its lamp, inside, and the warning light on its roof.
    kit.put(
        Prop::new("hangar_strip", p(-6.2, UP - 0.12, -12.5))
            .tilt(UPSIDE_DOWN)
            .scale(1.5),
    );
    kit.put(Prop::new("guild_beacon", p(CAGE_X - 0.3, UP + 0.02, -12.5)).scale(1.4));
    // Ammunition, stacked the way a quartermaster stacks it, either side.
    let crates = [
        (-7.0, 0.0, -17.6),
        (-7.0, 0.4, -17.6),
        (-6.4, 0.0, -17.7),
        (-7.0, 0.0, -18.3),
        (-6.95, 0.8, -17.6),
        (-7.0, 0.0, -6.0),
        (-7.0, 0.4, -6.05),
        (-7.0, 0.0, -6.6),
    ];
    let mut i = 0;
    while i < crates.len() {
        let c = crates[i];
        kit.put(Prop::new("guild_ammo_crate", p(c.0, c.1, c.2)).yaw(LOOK_PX + i as f32 * 0.07));
        i += 1;
    }
    kit.put(Prop::new("guild_crate_wide", p(-6.9, 0.0, -16.3)).yaw(LOOK_PX));
    kit.put(Prop::new("guild_crate_wide", p(-6.9, 0.61, -16.3)).yaw(LOOK_PX + 0.1));
    kit.put(Prop::new("guild_crate_wide", p(-5.6, 0.0, -18.9)).yaw(LOOK_PX));
}

// ---- The counter ----

/// The counter's face, metres of x.
const COUNTER_X: f32 = 5.625;
/// The counter's top.
const COUNTER_TOP: f32 = 1.28;

const fn counter(kit: &mut Kit) {
    // The long desk: cream top, maroon face, a brass crest every module.
    let mut k = 0;
    while k < 6 {
        let z = -20.0 + k as f32 * M;
        kit.put(Prop::new("guild_counter", p(COUNTER_X + 0.67, 0.0, z)).yaw(LOOK_NX));
        k += 1;
    }
    let top = COUNTER_TOP;
    // On it: the chit press's machine, and the clerks' screens.
    kit.put(
        Prop::new("guild_stamp_machine", p(6.3, top, -17.2))
            .yaw(LOOK_NX)
            .scale(0.8),
    );
    let screens = [-6.4, -8.6, -12.6, -15.6];
    let mut i = 0;
    while i < screens.len() {
        let at = p(6.55, top + 0.29, screens[i]);
        kit.put(Prop::new("guild_wall_screen", at).yaw(LOOK_PX + 0.2));
        i += 1;
    }
    // Behind it: the clerks' chairs, and the cabinets they file into.
    let chairs = [-7.4, -12.2, -16.6];
    let mut i = 0;
    while i < chairs.len() {
        kit.put(Prop::new("sm_bld_bridge_chair_01", p(7.0, 0.0, chairs[i])).yaw(LOOK_NX + 0.3));
        i += 1;
    }
    kit.put(Prop::new("guild_crate_wide", p(7.1, 0.0, -10.0)).yaw(LOOK_NX));
    kit.put(Prop::new("guild_crate_wide", p(7.1, 0.61, -10.05)).yaw(LOOK_NX + 0.1));
    kit.put(Prop::new("guild_crate_wide", p(7.1, 0.0, -14.4)).yaw(LOOK_NX));
    kit.put(Prop::new("guild_crate_wide", p(7.1, 0.0, -18.9)).yaw(LOOK_NX));
    kit.put(Prop::new("guild_crate_wide", p(7.1, 0.61, -18.85)).yaw(LOOK_NX - 0.1));
    // The strip lights under the gallery.
    let mut k = 0;
    while k < 3 {
        let at = p(4.6, UP - 0.06, -8.0 - k as f32 * 5.0);
        kit.put(Prop::new("hangar_strip", at).tilt(UPSIDE_DOWN).scale(2.0));
        k += 1;
    }
    // The line to the counter.
    kit.put(Prop::new(PILLAR, p(2.2, 0.0, -11.0)).scale(0.34));
    kit.put(Prop::new(PILLAR, p(2.2, 0.0, -8.6)).scale(0.34));
    // The "now serving" lamp over the counter.
    kit.put(Prop::new("guild_beacon", p(4.6, UP - 0.01, -16.6)).tilt(UPSIDE_DOWN));
}

// ---- The gallery: dispatch ----

const fn gallery(kit: &mut Kit) {
    let deck = UP;
    // Three dispatchers' desks looking out over the hall.
    let desks = [-8.5, -12.5, -16.5];
    let mut i = 0;
    while i < desks.len() {
        let z = desks[i];
        kit.put(Prop::new("sm_prop_desk_small_01", p(5.0, deck, z)).yaw(LOOK_NX));
        kit.put(Prop::new("sm_bld_bridge_chair_01", p(6.1, deck, z + 0.2)).yaw(LOOK_NX + 0.25));
        let screen = p(4.85, deck + 0.82 + 0.29, z - 0.5);
        kit.put(Prop::new("guild_wall_screen", screen).yaw(LOOK_PX + 0.15));
        kit.put(Prop::new("guild_ammo_crate", p(5.0, deck + 0.82, z + 0.6)).yaw(0.3 * i as f32));
        i += 1;
    }
    // The cabinets along the starboard wall, and the contract boards.
    kit.put(Prop::new("guild_crate_wide", p(7.1, deck, -6.6)).yaw(LOOK_NX));
    kit.put(Prop::new("guild_crate_wide", p(7.1, deck + 0.61, -6.6)).yaw(LOOK_NX + 0.12));
    // The dispatch screens, in a block.
    let mut r = 0;
    while r < 2 {
        let mut c = 0;
        while c < 3 {
            let at = p(7.4, deck + 1.55 + r as f32 * 0.62, -13.2 - c as f32 * 0.55);
            kit.put(Prop::new("guild_wall_screen", at).yaw(LOOK_NX));
            c += 1;
        }
        r += 1;
    }
    // The pneumatic tube, floor to deckhead by the near wall.
    kit.put(Prop::new(PILLAR, p(7.05, deck, -5.3)).scale(0.5));
    kit.put(Prop::new(PILLAR, p(7.05, deck + 1.5, -5.3)).scale(0.5));
    // The PA desk at the hangar rail.
    kit.put(Prop::new("sm_prop_desk_small_01", p(5.0, deck, -19.0)));
    kit.put(Prop::new("sm_bld_bridge_chair_01", p(5.0, deck, -18.1)).yaw(LOOK_NZ));
    // Floods on the rails, aimed down into the hangar.
    kit.put(Prop::new("guild_flood_pair", p(3.3, deck + 1.12, -20.05)).yaw(LOOK_PX));
    kit.put(Prop::new("guild_flood_pair", p(6.7, deck + 1.12, -20.05)).yaw(LOOK_PX));
    kit.put(Prop::new("guild_flood_pair", p(-1.9, 1.12, -22.55)).yaw(LOOK_PX));
}

// ---- The hangar: look, do not enter ----

/// The hangar's floor, a long way down.
const PIT: f32 = -9.0;
/// A suspicious crate's own box (`crate_ribbed`), with a little air.
const CRATE: (f32, f32, f32) = (1.08, 0.73, 0.78);

const fn hangar(kit: &mut Kit) {
    // The floor, in tiles four times the hall's.
    kit.tiles_scaled(FLOOR, (-30.0, PIT, -75.0), 6, 5, 4.0);
    // The ribs of the far walls, receding, a strip light on each.
    let mut k = 0;
    while k < 5 {
        let z = -26.0 - k as f32 * 12.0;
        kit.put(Prop::new(PILLAR, p(-28.0, PIT, z)).scale(9.0));
        kit.put(Prop::new(PILLAR, p(28.0, PIT, z)).scale(9.0));
        kit.put(
            Prop::new("hangar_strip", p(-26.0, 9.0, z))
                .yaw(LOOK_PX)
                .scale(3.0),
        );
        kit.put(
            Prop::new("hangar_strip", p(26.0, 9.0, z))
                .yaw(LOOK_NX)
                .scale(3.0),
        );
        k += 1;
    }
    // The heaps. Every one of these was somebody's suspicious crate.
    kit.heap("crate_ribbed", CRATE, p(-10.0, PIT, -32.0), (6, 4), 0.1);
    kit.heap("crate_ribbed", CRATE, p(8.0, PIT, -38.0), (7, 5), -0.2);
    kit.heap("crate_ribbed", CRATE, p(-4.0, PIT, -50.0), (8, 6), 0.05);
    kit.heap("crate_ribbed", CRATE, p(15.0, PIT, -56.0), (5, 4), 0.3);
    kit.heap("crate_ribbed", CRATE, p(-17.0, PIT, -60.0), (6, 5), -0.1);
    kit.heap(
        "crate_small",
        (0.8, 0.62, 0.75),
        p(2.0, PIT, -27.0),
        (3, 3),
        0.5,
    );
    // The gantry over it all, on two legs.
    let mut k = 0;
    while k < 6 {
        let at = p(-15.0 + k as f32 * 5.0, 6.0, -36.0);
        kit.put(Prop::new("sm_prop_pipe_large_bundle_01", at));
        k += 1;
    }
    kit.put(Prop::new(PILLAR, p(-15.0, PIT, -36.0)).scale(5.0));
    kit.put(Prop::new(PILLAR, p(15.5, PIT, -36.0)).scale(5.0));
    // The seizure line: from a hatch by the counter's far end, down into
    // the dark, crates riding it.
    let mut k = 0;
    while k < 12 {
        let at = p(5.0, -0.7 - k as f32 * 0.684, -21.3 - k as f32 * 1.879);
        kit.put(Prop::new("guild_roller", at).tilt(DOWNHILL));
        if k % 3 == 1 {
            let on = p(at.x, at.y + 0.66, at.z);
            kit.put(
                Prop::new("crate_ribbed", on)
                    .yaw(0.02 * k as f32)
                    .tilt(DOWNHILL),
            );
        }
        k += 1;
    }
}

// ---- Light ----

static LAMPS: [Lamp; 14] = [
    // The vestibule's cold work light.
    Lamp::new(p(0.0, 2.6, -2.5), palette::POI_COMET, 320_000.0, 9.0),
    // The hall, under the high deckhead: the bureau's hard white.
    Lamp::new(p(-3.0, 4.6, -8.5), palette::GLINT, 900_000.0, 18.0),
    Lamp::new(p(-1.0, 4.6, -16.0), palette::GLINT, 800_000.0, 18.0),
    // The counter's strip lights, under the gallery, and the key over
    // the offer floor in front of the chit press.
    Lamp::new(p(4.6, 2.6, -9.0), palette::POI_COMET, 400_000.0, 10.0),
    Lamp::new(p(3.8, 2.7, -16.5), palette::GLINT, 650_000.0, 10.0),
    // The cage: the bonded stock, lit like evidence.
    Lamp::new(p(-6.2, 2.4, -11.0), palette::AMBER, 420_000.0, 9.0),
    Lamp::new(p(-6.2, 2.4, -15.5), palette::AMBER, 380_000.0, 9.0),
    // The gallery.
    Lamp::new(p(5.0, 5.3, -12.5), palette::AMBER, 300_000.0, 10.0),
    // The Guild's violet, washed up the port wall over the cage and
    // across the far end, where the hall gives onto the dark.
    Lamp::new(p(-6.6, 5.6, -9.0), palette::EERIE, 600_000.0, 12.0),
    Lamp::new(p(-4.0, 5.6, -18.0), palette::EERIE, 500_000.0, 12.0),
    Lamp::new(p(0.5, 2.8, -19.6), palette::EERIE_BRIGHT, 350_000.0, 8.0),
    // The hangar: whatever is out there has its own electricity.
    Lamp::new(p(-6.0, 0.0, -30.0), palette::EERIE, 9_000_000.0, 32.0),
    Lamp::new(p(8.0, 2.0, -40.0), palette::EERIE_BRIGHT, 9_000_000.0, 35.0),
    Lamp::new(p(-8.0, 4.0, -56.0), palette::EERIE, 12_000_000.0, 40.0),
];

static SWITCHES: [Switch; 3] = [
    // The floods: the hangar's heaps, lit white for once.
    Switch {
        bit: FLOODS,
        on: &[],
        off: &[],
        lamps: &[
            Lamp::new(p(-10.0, 0.0, -30.0), palette::GLINT, 10_000_000.0, 40.0),
            Lamp::new(p(8.0, 2.0, -42.0), palette::GLINT, 10_000_000.0, 40.0),
            Lamp::new(p(-6.0, 4.0, -55.0), palette::GLINT, 10_000_000.0, 40.0),
        ],
    },
    // Lockdown: the cage's gate swings shut, and its roof light burns red.
    Switch {
        bit: LOCKDOWN,
        on: &[
            Prop::new("cell_grille", p(CAGE_X, 0.0, CAGE.0)).yaw(FACE_POS_X),
            Prop::new("cell_grille", p(CAGE_X, 0.0, CAGE.0 + M)).yaw(FACE_POS_X),
        ],
        off: &[
            Prop::new("cell_grille", p(CAGE_X, 0.0, CAGE.0 - 0.05)),
            Prop::new("cell_grille", p(CAGE_X, 0.0, CAGE.1 + 0.05)),
        ],
        lamps: &[Lamp::new(
            p(CAGE_X - 0.3, UP + 0.4, -12.5),
            palette::LAMP_NO,
            300_000.0,
            9.0,
        )],
    },
    // The blinds come down over the gallery's windows.
    Switch {
        bit: BLINDS,
        on: &[
            Prop::new(HALF, p(7.5 - 0.22, UP + 0.8, -10.0)).yaw(FACE_NEG_X),
            Prop::new(HALF, p(7.5 - 0.22, UP + 0.8, -15.0)).yaw(FACE_NEG_X),
        ],
        off: &[],
        lamps: &[],
    },
];

static FLASHES: [Flash; 4] = [
    // A ticket, and the kiosk's lamp.
    Flash {
        n: TICKET,
        lamp: Some(Lamp::new(p(3.0, 2.0, -2.6), palette::AMBER, 200_000.0, 4.0)),
        kick: &[Prop::new("keycard", p(2.95, 1.0, -2.6)).yaw(LOOK_NX)],
        travel: Vec3::new(-0.3, 0.0, 0.0),
        secs: 1.2,
    },
    // The bell: a ding, and the clerk's lamp.
    Flash {
        n: BELL,
        lamp: Some(Lamp::new(
            p(5.8, 1.9, -15.0),
            palette::GLINT,
            150_000.0,
            4.0,
        )),
        kick: &[Prop::new("guild_beacon", p(5.95, COUNTER_TOP, -15.0))],
        travel: Vec3::new(0.0, 0.06, 0.0),
        secs: 0.5,
    },
    // The klaxon: the hangar flashes red and the hook drops a little.
    Flash {
        n: KLAXON,
        lamp: Some(Lamp::new(
            p(0.0, 3.0, -25.0),
            palette::LAMP_NO,
            3_000_000.0,
            40.0,
        )),
        kick: &[
            Prop::new("sm_prop_cable_01", p(3.0, 6.0, -36.0)).tilt(PLUMB),
            Prop::new("sm_prop_cable_01", p(3.0, 3.5, -36.0)).tilt(PLUMB),
            Prop::new("sm_prop_cable_01", p(3.0, 1.0, -36.0)).tilt(PLUMB),
            Prop::new("sm_prop_cable_01", p(3.0, -1.5, -36.0)).tilt(PLUMB),
            Prop::new("guild_crane_hook", p(3.0, -4.0 - 1.3, -36.0)).scale(1.6),
            Prop::new("crate_ribbed", p(3.0, -4.0 - 3.6, -36.0)).scale(1.5),
        ],
        travel: Vec3::new(0.0, -1.5, 0.0),
        secs: 2.5,
    },
    // The tube: a capsule shoots up to wherever the Guild keeps its mind.
    Flash {
        n: TUBE,
        lamp: Some(Lamp::new(
            p(7.0, UP + 1.5, -5.6),
            palette::EERIE,
            120_000.0,
            4.0,
        )),
        kick: &[Prop::new("guild_capsule", p(7.05, UP + 0.05, -5.6)).scale(0.5)],
        travel: Vec3::new(0.0, 2.6, 0.0),
        secs: 0.9,
    },
];

/// The kit window panel's opening: its middle's height off its own base,
/// and its size (the ship's numbers).
const WINDOW_MID: f32 = 1.55;
const WINDOW_W: f32 = 1.7;
const WINDOW_H: f32 = 1.1;

/// The pane in a kit window panel whose run starts at `start` and goes
/// along `along`, looking along `facing`.
const fn pane(start: Vec3, along: Vec3, facing: Vec3) -> Window {
    Window {
        at: p(
            start.x + along.x * M * 0.5,
            start.y + WINDOW_MID,
            start.z + along.z * M * 0.5,
        ),
        w: WINDOW_W,
        h: WINDOW_H,
        facing,
    }
}

static WINDOWS: [Window; 7] = [
    // The clerestory over the armoury.
    pane(p(-7.5 - WALL_HALF, UP, -17.5), Vec3::Z, Vec3::X),
    pane(p(-7.5 - WALL_HALF, UP, -15.0), Vec3::Z, Vec3::X),
    pane(p(-7.5 - WALL_HALF, UP, -12.5), Vec3::Z, Vec3::X),
    pane(p(-7.5 - WALL_HALF, UP, -10.0), Vec3::Z, Vec3::X),
    // The gallery's two.
    pane(p(7.5 + WALL_HALF, UP, -10.0), Vec3::NEG_Z, Vec3::NEG_X),
    pane(p(7.5 + WALL_HALF, UP, -15.0), Vec3::NEG_Z, Vec3::NEG_X),
    // The one that looks back at the ship.
    pane(p(2.5, UP, -5.0 + WALL_HALF), Vec3::X, Vec3::NEG_Z),
];
