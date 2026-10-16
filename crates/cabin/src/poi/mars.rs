//! **Mars** — the Red Furrow (docs/HOSTS.md). Its net, and the plan of
//! it, is `space_trucking::sim::hosts::mars`.
//!
//! Mars broke off in a rebellion and is a scrappy republic now
//! (DESIGN.md). What it has is what it grows: crates of carrots, grain
//! sacks, potted plants, the produce of a co-operative that farms under
//! glass because nothing grows outside. What it buys is what a republic
//! arming itself buys — guns, water, metal, chemicals (docs/cargo.md,
//! docs/ECONOMY.md: "Wooden crates of carrots. A republic arming itself").
//!
//! So the place is a **market barn that is also a barracks**. A
//! two-storey shed of rust-red container plate (the planet's own colour,
//! and the colour of everything salvaged), a sandbagged checkpoint just
//! inside the airlock, stalls of produce under corrugated canopies down
//! the port side, a committee's desk sandbagged like a gun position where
//! the deal is struck, the militia's loft over the livestock pens, and at
//! the far end the greenhouse: three walls of glass with the real sky
//! behind them, grow lights, sprinklers, the jury-rigged irrigation that
//! feeds it all. Banners everywhere, painted, wordless: red cloth and a
//! gold sun.
//!
//! Its switches are things a co-op does together: throw the grow lights
//! (the greenhouse goes magenta), open the sprinklers (the beds wet and
//! shine blue), wind the gramophone (the bunting goes up and the banner
//! is lit), light the checkpoint's searchlights. Its presses: the watch
//! post's klaxon (the rooster weathervane jumps), the mess gong, and the
//! irrigation hand pump.
//!
//! Everything is in Mars's frame, in metres: the mouth at the origin, the
//! depth to −Z, port at −X. Built at compile time (the look is `const`).

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::{Color, Vec3};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

// ---- The plan, in metres (the net's cells × 0.625) ----

/// The hall's half-width and depth.
const HX: f32 = 6.25;
const HD: f32 = 12.5;
/// The hall's roof.
const ROOF: f32 = 6.0;
/// The loft's deck.
const LOFT: f32 = 3.0;
/// The mess table's top on the loft (`sm_prop_table_02` stands 0.71 m):
/// where the pots stand. They stood at 1.06 m, a hand's span over it.
const TABLE_TOP: f32 = LOFT + 0.71;
/// The greenhouse: its half-width, its far end, its roof.
const GX: f32 = 3.75;
const GD: f32 = 20.0;
const GH: f32 = 3.125;
/// The kit's module.
const M: f32 = 2.5;

// ---- A const builder ----

/// Room for every prop the place stands.
const CAP: usize = 640;

struct Kit {
    props: [Prop; CAP],
    n: usize,
}

impl Kit {
    // Only ever evaluated at compile time (`BUILT`): the array never
    // touches a runtime stack.
    #[allow(clippy::large_stack_arrays)]
    const fn new() -> Self {
        Self {
            props: [Prop::new("", Vec3::ZERO); CAP],
            n: 0,
        }
    }

    const fn add(&mut self, prop: Prop) {
        self.props[self.n] = prop;
        self.n += 1;
    }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, v(x, y, z))
}

/// The props, built by the compiler; only `PROPS` reaches the binary.
#[allow(clippy::large_const_arrays)]
const BUILT: Kit = build();
static PROPS: [Prop; CAP] = BUILT.props;

/// Mars's look.
pub const fn look() -> &'static Look {
    &LOOK
}

static LOOK: Look = Look {
    hides_shell: true,
    hides_fixtures: false,
    lamps: &LAMPS,
    props: PROPS.split_at(BUILT.n).0,
    switches: &SWITCHES,
    flashes: &FLASHES,
    windows: &WINDOWS,
};

const fn build() -> Kit {
    let mut k = Kit::new();
    fabric(&mut k);
    seams(&mut k);
    checkpoint(&mut k);
    market(&mut k);
    desk(&mut k);
    loft(&mut k);
    pens(&mut k);
    greenhouse(&mut k);
    irrigation(&mut k);
    banners(&mut k);
    lights(&mut k);
    k
}

// ---- The fabric ----

/// A container-plate panel, 2.5 m along Z from `z0` toward −Z.
const fn plate_z(k: &mut Kit, asset: &'static str, x: f32, y: f32, z0: f32) {
    k.add(p(asset, x, y, z0));
}

/// A container-plate panel, 2.5 m along X from `x0` toward +X.
const fn plate_x(k: &mut Kit, asset: &'static str, x0: f32, y: f32, z: f32) {
    k.add(p(asset, x0, y, z).yaw(-FRAC_PI_2));
}

/// The panel at module `i` of a run: mostly corrugated, every third the
/// flat-faced plate, so the run reads as patched rather than bought.
const fn panel(_i: usize) -> &'static str {
    "sm_bld_bunker_wall_container_x1_02"
}

const fn fabric(k: &mut Kit) {
    // The hall's deck, in planks, and its corrugated roof.
    let mut i = 0;
    while i < 5 {
        let mut j = 0;
        while j < 5 {
            k.add(p(
                "sm_bld_bunker_floor_wood_01",
                -HX + i as f32 * M,
                -0.25,
                -(j as f32) * M,
            ));
            // The roof, corrugated, at 6 m.
            k.add(p(
                "sm_bld_bunker_ceiling_corrugated_01",
                -HX + i as f32 * M,
                ROOF + 0.25,
                -(j as f32) * M,
            ));
            j += 1;
        }
        i += 1;
    }
    let mut i = 0;
    while i < 3 {
        let mut j = 0;
        while j < 3 {
            k.add(p(
                "sm_bld_bunker_ceiling_corrugated_01",
                -GX + i as f32 * M,
                GH + 0.25,
                -HD - j as f32 * M,
            ));
            j += 1;
        }
        i += 1;
    }
    // The greenhouse's deck: tilled dirt.
    let mut i = 0;
    while i < 2 {
        let mut j = 0;
        while j < 2 {
            k.add(
                p(
                    "sm_env_dirt_01",
                    -GX + i as f32 * GX,
                    -0.1,
                    -GD + j as f32 * GX,
                )
                .scale(0.75),
            );
            j += 1;
        }
        i += 1;
    }
    // The hall's walls, two storeys of plate.
    let mut i = 0;
    while i < 5 {
        let z0 = -(i as f32) * M;
        let x0 = -HX + i as f32 * M;
        let mut storey = 0;
        while storey < 2 {
            let y = storey as f32 * LOFT;
            // Port: the upper storey has two openings either side of the
            // tomato, with the sky in them.
            let port = if storey == 1 && (i == 1 || i == 3) {
                "sm_bld_bunker_wall_container_door_01"
            } else {
                panel(i + storey)
            };
            plate_z(k, port, -HX - 0.14, y, z0);
            plate_z(k, panel(i + storey + 1), HX + 0.14, y, z0);
            // The mouth: the airlock's frame in the middle module.
            let mouth = if storey == 0 && i == 2 {
                "sm_bld_bunker_wall_container_door_01"
            } else {
                panel(i + storey + 2)
            };
            plate_x(k, mouth, x0, y, 0.14);
            // The far wall: open below across the greenhouse.
            if storey == 1 || i == 0 || i == 4 {
                plate_x(k, panel(i + storey), x0, y, -HD - 0.14);
            }
            storey += 1;
        }
        i += 1;
    }
}

/// **The fabric's seams, closed.** The container plate stands a few
/// millimetres off the deck on a ragged foot, its top edge is ragged
/// under the corrugated roof, and two runs meeting at a corner leave the
/// square of their thicknesses open: from inside, each was a dark line
/// of the void, along every wall's foot and head and down every corner.
/// So the deck and the roof run on a module under and over every wall,
/// the greenhouse's dirt has the hall's planks under it, and the mouth
/// and far walls run a module on past either flank.
const fn seams(k: &mut Kit) {
    let mut j = 0;
    while j < 5 {
        let z = -(j as f32) * M;
        k.add(p("sm_bld_bunker_floor_wood_01", -HX - M, -0.25, z));
        k.add(p("sm_bld_bunker_floor_wood_01", HX, -0.25, z));
        k.add(p(
            "sm_bld_bunker_ceiling_corrugated_01",
            -HX - M,
            ROOF + 0.25,
            z,
        ));
        k.add(p("sm_bld_bunker_ceiling_corrugated_01", HX, ROOF + 0.25, z));
        j += 1;
    }
    let mut i = 0;
    while i < 5 {
        let x = -HX + i as f32 * M;
        // Behind the far wall, and over the mouth wall's head (a strip
        // only, inside the hull: the ship berths just beyond it).
        k.add(p(
            "sm_bld_bunker_ceiling_corrugated_01",
            x,
            ROOF + 0.25,
            -HD,
        ));
        k.add(
            p("sm_bld_bunker_ceiling_corrugated_01", x, ROOF + 0.25, 0.4)
                .stretch(v(1.0, 1.0, 0.16)),
        );
        // Under the greenhouse and its flanks, below the dirt.
        let mut j = 0;
        while j < 4 {
            k.add(p(
                "sm_bld_bunker_floor_wood_01",
                x,
                -0.4,
                -HD - j as f32 * M,
            ));
            j += 1;
        }
        i += 1;
    }
    // The greenhouse's roof, a module on past its glass.
    let mut j = 0;
    while j < 4 {
        let z = -HD - j as f32 * M;
        k.add(p(
            "sm_bld_bunker_ceiling_corrugated_01",
            -GX - M,
            GH + 0.25,
            z,
        ));
        k.add(p("sm_bld_bunker_ceiling_corrugated_01", GX, GH + 0.25, z));
        j += 1;
    }
    let mut i = 0;
    while i < 3 {
        k.add(p(
            "sm_bld_bunker_ceiling_corrugated_01",
            -GX + i as f32 * M,
            GH + 0.25,
            -GD,
        ));
        i += 1;
    }
    // The mouth and far walls on past the flanks, both storeys.
    let mut storey = 0;
    while storey < 2 {
        let y = storey as f32 * LOFT;
        plate_x(k, panel(0), -HX - M, y, 0.14);
        plate_x(k, panel(0), HX, y, 0.14);
        plate_x(k, panel(0), -HX - M, y, -HD - 0.14);
        plate_x(k, panel(0), HX, y, -HD - 0.14);
        storey += 1;
    }
}

// ---- The checkpoint, inside the airlock ----

const fn checkpoint(k: &mut Kit) {
    // Sandbags either side of the way in, a chicane you walk round.
    k.add(p("sm_prop_sandbag_wall_01", -3.4, 0.19, -1.15).yaw(FRAC_PI_2));
    k.add(p("sm_prop_sandbag_wall_02", 2.9, 0.15, -3.1).yaw(FRAC_PI_2 + 0.25));
    // A crate of something somebody confiscated.
    k.add(p("sm_prop_crate_01", -5.6, 0.0, -2.6).yaw(0.2));
    k.add(p("sm_prop_crate_01", -4.8, 0.0, -2.9).yaw(-0.3));
    k.add(p("sm_prop_crate_01", -5.2, 0.82, -2.75).yaw(0.5));
}

// ---- The market, down the port side ----

const fn market(k: &mut Kit) {
    // Three stalls under corrugated canopies, open to the hall.
    k.add(
        p("sm_prop_market_stall_02", -4.95, 0.27, -2.9)
            .yaw(-FRAC_PI_2)
            .scale(0.92),
    );
    k.add(
        p("sm_prop_market_stall_02", -4.95, 0.27, -6.25)
            .yaw(-FRAC_PI_2)
            .scale(0.92),
    );
    k.add(
        p("sm_prop_market_stall_02", -4.95, 0.27, -9.6)
            .yaw(-FRAC_PI_2)
            .scale(0.92),
    );
    // Produce, under them and spilling out of them.
    k.add(p("sm_prop_box_carrot_01", -5.7, 0.0, -2.0).yaw(FRAC_PI_2));
    k.add(p("sm_prop_box_apple_01", -5.7, 0.0, -3.0).yaw(FRAC_PI_2));
    k.add(p("sm_prop_box_apple_01", -5.7, 0.48, -3.0).yaw(FRAC_PI_2 + 0.2));
    k.add(p("sm_prop_box_onion_01", -5.7, 0.0, -3.9).yaw(FRAC_PI_2));
    k.add(p("sm_prop_grainbag_01", -5.6, 0.15, -5.4).yaw(0.3));
    k.add(p("sm_prop_grainbag_01", -5.6, 0.45, -5.5).yaw(-0.2));
    k.add(p("sm_prop_grainbag_open_01", -4.8, 0.0, -5.3));
    k.add(p("sm_prop_box_onion_01", -5.7, 0.0, -6.6).yaw(FRAC_PI_2));
    k.add(p("sm_prop_box_apple_01", -5.7, 0.0, -7.5).yaw(FRAC_PI_2));
    k.add(p("sm_prop_pumpkin_01", -4.4, 0.0, -7.9));
    k.add(p("sm_prop_watermelon_01", -4.5, 0.18, -8.4).yaw(0.8));
    k.add(p("sm_prop_box_onion_01", -5.7, 0.0, -9.2).yaw(FRAC_PI_2));
    k.add(p("sm_prop_box_carrot_01", -5.7, 0.0, -10.1).yaw(FRAC_PI_2));
    k.add(p("sm_prop_cabbage_01_l", -4.6, 0.0, -10.6));
    k.add(p("sm_prop_cabbage_01_l", -4.3, 0.0, -10.2).yaw(1.1));
    // (The barrow's wheel is 0.176 m under its origin: stood on the
    // boards, not sunk through them.)
    k.add(p("sm_prop_wheelbarrow_metal_01", -4.0, 0.176, -11.5).yaw(2.6));
    // The co-op's sign: a tomato the size of a door. No words needed.
    k.add(p("sm_prop_sign_tomato_01", -6.46, 4.4, -6.25));
}

// ---- The committee's desk, where the deal is struck ----

const fn desk(k: &mut Kit) {
    // Sandbagged like a gun position; the handshake's plate is on the
    // chart at z −8.75, just in front of the bags.
    k.add(p("sm_prop_sandbag_wall_02", -0.95, 0.15, -9.22).yaw(FRAC_PI_2));
    k.add(p("sm_prop_sandbag_wall_02", 1.0, 0.15, -9.24).yaw(FRAC_PI_2 + 0.03));
    k.add(p("sm_prop_table_02", 0.0, 0.0, -10.15).yaw(FRAC_PI_2));
    k.add(p("sm_prop_crate_01", 0.6, 0.71, -10.1).yaw(0.3).scale(0.4));
    k.add(p("sm_prop_chair_folding_01", 0.2, 0.0, -11.1).yaw(PI));
    k.add(p("sm_prop_chair_folding_01", -1.0, 0.0, -11.0).yaw(PI - 0.3));
    // The republic's flag behind the committee, hung from the lintel of
    // the greenhouse's doorway (its underside at 3.12 m, its face at the
    // far wall's line): a banner's cloth is 0.03 m under its origin and
    // 0.09 m in front of it. They hung a metre and a half in front of the
    // doorway, from nothing, reading as hung from it only from the desk.
    k.add(p("sm_prop_banner_03_e", -1.9, 3.09, -HD - 0.093));
    k.add(p("sm_prop_banner_03_e", 1.9, 3.09, -HD - 0.093));
}

// ---- The militia loft, over the pens ----

const fn loft(k: &mut Kit) {
    // Its deck, in checker plate, on three posts.
    let mut j = 0;
    while j < 3 {
        let z0 = -5.0 - j as f32 * M;
        k.add(p("sm_bld_bunker_floor_wood_01", HX - M, LOFT - 0.25, z0));
        k.add(p("sm_prop_fence_wood_01", HX - M + 0.05, LOFT, z0).yaw(FRAC_PI_2));
        j += 1;
    }
    k.add(p("sm_bld_bunker_beam_wood_01", HX - M + 0.15, 0.0, -5.15).scale(0.9));
    k.add(p("sm_bld_bunker_beam_wood_01", HX - M + 0.15, 0.0, -8.75).scale(0.9));
    k.add(p("sm_bld_bunker_beam_wood_01", HX - M + 0.15, 0.0, -12.3).scale(0.9));
    // The stair, up from the mouth end.
    let s = 1.031;
    k.add(p("sm_bld_walkway_stairs_01", HX - M, LOFT - 0.29 * s, -5.31).scale(s));
    // The mess: a trestle table and crates for stools, the grill, the
    // speaker, a radio, folding chairs.
    k.add(p("sm_prop_table_02", 5.0, LOFT, -9.2));
    k.add(p("sm_prop_crate_01", 5.85, LOFT, -9.6).scale(0.55));
    k.add(p("sm_prop_crate_01", 5.85, LOFT, -8.6).yaw(0.4).scale(0.55));
    k.add(p("sm_prop_grill_01", 4.3, LOFT, -11.0));
    k.add(p("sm_prop_gramophone_01", 5.55, LOFT, -6.6).yaw(PI + 0.4));
    k.add(p("sm_prop_chair_folding_01", 4.2, LOFT, -7.4).yaw(0.6));
    k.add(p("sm_prop_tool_bucket_01", 4.7, TABLE_TOP, -9.0));
    // The watch post at the far end: a crate stand with the rooster on
    // it, and the scarecrow on sentry in a militia's idea of a uniform.
    // (The rooster is the klaxon's kick, which stands it on the crate: it
    // stood here too, a second bird inside the first that stayed put
    // when the klaxon made the other jump.)
    k.add(p("sm_prop_crate_01", 5.75, LOFT, -12.0));
    k.add(
        p("sm_prop_scarecrow_01", 4.2, LOFT + 0.67, -12.0)
            .yaw(-0.5)
            .scale(0.8),
    );
    // The klaxon lamp, hung from the roof over the post.
    k.add(p("sm_prop_light_04", 5.0, ROOF, -11.8).scale(0.7));
}

// ---- The livestock pens, under the loft ----

const fn pens(k: &mut Kit) {
    // A rail fence along the loft's edge, the gap the gate would be.
    k.add(p("sm_prop_fence_wood_01", HX - M - 0.05, 0.0, -6.0).yaw(FRAC_PI_2));
    k.add(p("sm_prop_fence_wood_01", HX - M - 0.05, 0.0, -10.0).yaw(FRAC_PI_2));
    k.add(p("sm_prop_fence_wood_pole_01", HX - M - 0.05, 0.34, -6.0));
    k.add(p("sm_prop_fence_wood_pole_01", HX - M - 0.05, 0.34, -8.5));
    k.add(p("sm_prop_fence_wood_pole_01", HX - M - 0.05, 0.34, -10.0));
    // Hay, a trough, the coop and its run.
    k.add(p("sm_prop_hay_bale_square_01", 5.3, 0.47, -6.0).yaw(0.1));
    k.add(p("sm_prop_hay_pile_01", 5.0, 0.0, -7.6).scale(0.7));
    k.add(
        p("sm_prop_trough_01", 5.6, 0.07, -8.7)
            .yaw(FRAC_PI_2)
            .scale(0.8),
    );
    // Its back to the far plate, not half a metre through it and out
    // past the greenhouse glass.
    k.add(p("sm_prop_chicken_coop_01", 5.1, 0.19, -10.64).scale(0.95));
    k.add(p("sm_prop_tool_pitchfork_01", 3.9, 1.5, -11.9).yaw(0.3));
    k.add(p("sm_prop_wheelbarrow_metal_01", 3.2, 0.176, -11.6).yaw(-2.4));
}

// ---- The greenhouse ----

const fn greenhouse(k: &mut Kit) {
    // Its frame: posts at every module, glass between them (`WINDOWS`).
    let mut j = 0;
    while j < 4 {
        let z = -HD - j as f32 * M;
        k.add(p("sm_bld_bunker_beam_wood_01", -GX, 0.0, z).scale(1.0));
        k.add(p("sm_bld_bunker_beam_wood_01", GX, 0.0, z).scale(1.0));
        j += 1;
    }
    k.add(p("sm_bld_bunker_beam_wood_01", -1.25, 0.0, -GD));
    k.add(p("sm_bld_bunker_beam_wood_01", 1.25, 0.0, -GD));
    // Hydroponic racks along the port glass, and a row of crops along
    // the starboard glass, in the dirt. Both start a pace in from the
    // way in: the grow lights' and the sprinklers' switches are on the
    // glass either side of it (z −13.2..−13.7), and a rack or a stalk of
    // corn stood square in front of each. The racks are a tenth smaller,
    // so the two of them still end short of the benches' stock.
    k.add(p("sm_prop_hydroponic_planter_02", -3.0, 0.0, -14.8).scale(0.9));
    k.add(p("sm_prop_hydroponic_planter_02", -3.0, 0.0, -16.98).scale(0.9));
    k.add(p("sm_prop_plant_corn_01_l", 3.0, 0.0, -14.2));
    k.add(p("sm_prop_plant_corn_01_l", 3.1, 0.0, -14.95).yaw(2.0));
    k.add(p("sm_prop_plant_bush_01_pepper", 3.0, 0.0, -15.7));
    k.add(p("sm_prop_plant_bush_02_tomato", 3.1, 0.0, -16.4).yaw(1.0));
    k.add(p("sm_prop_sunflower_01", 3.0, 0.0, -17.1));
    k.add(p("sm_prop_plant_corn_01_l", 3.0, 0.0, -17.8).yaw(0.6));
    k.add(
        p("sm_prop_hay_bale_square_01", 3.0, 0.47, -18.9)
            .yaw(FRAC_PI_2)
            .scale(0.8),
    );
    // The bed down the middle: corn, tomatoes, peppers, sunflowers.
    k.add(p("sm_prop_plantbox_large_01", 0.0, 0.06, -15.6).scale(0.5));
    k.add(p("sm_prop_plant_bush_01_pepper", -0.5, 0.25, -14.2));
    k.add(p("sm_prop_plant_bush_02_tomato", 0.5, 0.25, -14.6).yaw(1.3));
    k.add(p("sm_prop_plant_bush_02_tomato", -0.5, 0.25, -15.5));
    k.add(p("sm_prop_plant_bush_01_pepper", 0.5, 0.25, -15.6).yaw(0.7));
    k.add(p("sm_prop_plant_bush_02_tomato", 0.0, 0.25, -16.6).yaw(2.2));
    k.add(p("sm_prop_sunflower_01", -0.6, 0.25, -17.0).yaw(2.0));
    k.add(p("sm_prop_sunflower_01", 0.6, 0.25, -17.2).yaw(-0.4));
    // The sprinkler stands at the bed's corners.
    k.add(p("sm_prop_sprinkler_01", -1.25, 0.0, -13.6));
    k.add(p("sm_prop_sprinkler_01", 1.25, 0.0, -17.6).yaw(PI));
    // The potted plants for sale stand on the Stock benches by the far
    // glass; these two are the co-op's own and not for sale.
    k.add(p("sm_prop_sunflower_01", -3.2, 0.0, -19.2).yaw(0.5));
    k.add(p("sm_prop_sunflower_01", -2.8, 0.0, -19.5).yaw(2.5));
    // (A corn plant stood in the starboard corner too, growing up through
    // the hay bale at the row's end; the bale has the corner.)
    // Grow lamps hung from the roof beams.
    let mut j = 0;
    while j < 3 {
        let z = -14.0 - j as f32 * 1.6;
        k.add(p("sm_prop_light_04", -0.6, GH, z).scale(0.6));
        k.add(p("sm_prop_light_04", 0.6, GH, z - 0.4).scale(0.6));
        k.add(p("sm_prop_light_04", 2.9, GH, z - 0.2).scale(0.6));
        j += 1;
    }
    // Tools against a post.
    k.add(p("sm_prop_tool_pitchfork_01", 3.55, 1.5, -12.75).yaw(0.4));
    k.add(p("sm_prop_tool_pitchfork_01", -3.55, 1.5, -19.75).yaw(-0.5));
    k.add(p("sm_prop_watering_can_01", -1.9, 0.0, -13.2).yaw(0.9));
}

// ---- The irrigation: tank, pump, pipes ----

const fn irrigation(k: &mut Kit) {
    // The water drums in the far port corner, and the hand pump beside
    // the greenhouse's mouth.
    k.add(p("sm_prop_barrel_water_01", -5.5, 0.0, -10.4));
    k.add(p("sm_prop_barrel_water_01", -4.7, 0.0, -10.9).yaw(1.0));
    k.add(p("sm_prop_barrel_water_01", -5.5, 0.0, -11.3).yaw(2.0));
    k.add(p("sm_prop_barrel_water_01", -5.4, 1.05, -10.8).yaw(0.6));
    k.add(p("sm_prop_barrel_water_01", -5.8, 0.0, -9.1));
    // Pipe runs along the greenhouse's glass, at its sill and its eaves.
    k.add(p("sm_prop_pipes_rusted_01", -GX, 0.25, -16.25));
    k.add(p("sm_prop_pipes_rusted_01", GX - 0.5, 0.25, -16.25));
    k.add(p("sm_prop_pipes_rusted_01", -GX, GH - 0.3, -16.25));
    k.add(p("sm_prop_pipes_rusted_01", GX - 0.5, GH - 0.3, -16.25));
    k.add(p("sm_prop_pipes_rusted_01", 0.0, GH - 0.3, -GD + 0.05).yaw(FRAC_PI_2));
    // And the run that brings it from the tank, up the far wall.
    k.add(p("sm_prop_pipe_valve_01", -3.4, 0.0, -12.1).yaw(PI));
}

// ---- Banners, flags, bunting ----

const fn banners(k: &mut Kit) {
    // The long banner across the far wall over the greenhouse: red cloth,
    // a gold sun.
    // Its cloth is 0.05 m behind its origin: hung on the plate, not a
    // hand's breadth off it.
    k.add(p("sm_prop_banner_04", 0.0, 4.3, -HD + 0.06));
    // Tall banners down the starboard plate, above the loft.
    k.add(p("sm_prop_banner_03_e", HX - 0.2, 5.6, -3.0).yaw(-FRAC_PI_2));
    // Pennants strung across the hall.
    k.add(p("sm_prop_flags_rope_06", 0.0, 4.8, -2.5).scale(1.24));
    k.add(p("sm_prop_flags_rope_06", 0.0, 5.0, -7.5).scale(1.24));
}

// ---- Light fittings: what the lamps hang from ----

const fn lights(k: &mut Kit) {
    k.add(p("sm_prop_light_04", 0.0, ROOF, -5.5));
    k.add(p("sm_prop_light_04", -4.5, ROOF, -5.0));
    k.add(p("sm_prop_light_04", 0.0, ROOF, -9.0));
    k.add(p("sm_prop_light_04", 5.0, LOFT - 0.25, -8.5).scale(0.5));
    k.add(p("sm_prop_light_04", 5.0, ROOF, -9.5));
    k.add(p("sm_prop_light_04", 0.0, ROOF, -1.4));
}

// ---- Lamps ----

const AMBER: Color = Color::srgb(1.0, 0.62, 0.36);
const EMBER: Color = Color::srgb(1.0, 0.42, 0.22);
const CANDLE: Color = Color::srgb(1.0, 0.8, 0.58);
const LEAF: Color = Color::srgb(0.78, 1.0, 0.7);

const LAMPS: [Lamp; 10] = [
    // The hall's key, high over the offer square.
    Lamp::new(v(0.0, 4.2, -5.5), AMBER, 480_000.0, 16.0),
    // The stalls.
    Lamp::new(v(-4.3, 2.3, -3.5), CANDLE, 150_000.0, 6.0),
    Lamp::new(v(-4.3, 2.3, -8.5), CANDLE, 150_000.0, 6.0),
    // The committee's desk.
    Lamp::new(v(0.0, 3.4, -8.4), CANDLE, 160_000.0, 7.0),
    // The loft's mess.
    Lamp::new(v(5.0, 5.0, -9.5), EMBER, 170_000.0, 8.0),
    // The pens under the loft.
    Lamp::new(v(5.0, 2.4, -8.5), AMBER, 90_000.0, 6.0),
    // The greenhouse, green-white.
    Lamp::new(v(0.0, 2.7, -15.0), LEAF, 220_000.0, 10.0),
    // The checkpoint, red.
    Lamp::new(v(0.0, 2.6, -1.4), EMBER, 130_000.0, 7.0),
    // The far port corner, the tank and the pump.
    Lamp::new(v(-4.5, 2.6, -11.0), AMBER, 80_000.0, 6.0),
    // The stair.
    Lamp::new(v(5.0, 3.6, -2.5), AMBER, 80_000.0, 6.0),
];

// ---- Switches ----

const MAGENTA: Color = Color::srgb(1.0, 0.25, 0.85);
const WATER: Color = Color::srgb(0.45, 0.72, 1.0);
const SEARCH: Color = Color::srgb(1.0, 0.95, 0.82);
const SPOT: Color = Color::srgb(1.0, 0.2, 0.12);

const SWITCHES: [Switch; 4] = [
    // 0: the grow lights. The greenhouse floods magenta.
    Switch {
        bit: 0,
        on: &[],
        off: &[],
        lamps: &[
            Lamp::new(v(0.0, 2.2, -14.4), MAGENTA, 230_000.0, 7.0),
            Lamp::new(v(0.0, 2.2, -16.8), MAGENTA, 230_000.0, 7.0),
            Lamp::new(v(0.0, 2.4, -19.0), MAGENTA, 150_000.0, 6.0),
        ],
    },
    // 1: the sprinklers. The beds wet over and shine.
    Switch {
        bit: 1,
        on: &[
            p("mars_water_plane", -0.9, 0.3, -17.3).scale(0.36),
            // Butted to the one before (each is 1.8 m), not laid over it.
            p("mars_water_plane", -0.9, 0.3, -15.5).scale(0.36),
            p("mars_water_plane", 1.0, 0.0, -13.8).scale(0.25),
        ],
        off: &[],
        lamps: &[
            Lamp::new(v(-1.25, 1.8, -13.6), WATER, 70_000.0, 5.0),
            Lamp::new(v(1.25, 1.8, -17.6), WATER, 70_000.0, 5.0),
        ],
    },
    // 2: the gramophone. The bunting goes up and the banner is lit.
    Switch {
        bit: 2,
        on: &[
            p("sm_prop_flags_rope_06", -3.75, 5.2, -6.0)
                .yaw(FRAC_PI_2)
                .scale(1.1),
            p("sm_prop_flags_rope_06", 3.0, 5.4, -6.0)
                .yaw(FRAC_PI_2)
                .scale(1.1),
            p("sm_prop_flags_rope_06", 0.0, 5.3, -10.0).scale(1.24),
            p("sm_prop_flags_rope_06", 0.0, 4.6, -11.0)
                .scale(1.24)
                .yaw(0.05),
            p("sm_prop_banner_03_e", 6.0, 5.8, -6.6).yaw(-FRAC_PI_2),
        ],
        off: &[],
        lamps: &[
            Lamp::new(v(0.0, 3.6, -11.0), SPOT, 120_000.0, 6.0),
            Lamp::new(v(5.2, 4.2, -6.6), EMBER, 60_000.0, 4.0),
        ],
    },
    // 3: the searchlights. The checkpoint goes white.
    Switch {
        bit: 3,
        on: &[],
        off: &[],
        lamps: &[
            Lamp::new(v(-4.8, 3.6, -1.6), SEARCH, 320_000.0, 12.0),
            Lamp::new(v(2.5, 3.0, -3.5), SEARCH, 160_000.0, 9.0),
        ],
    },
];

// ---- Presses ----

const FLASHES: [Flash; 3] = [
    // 0: the klaxon. Red, and the rooster jumps on its crate.
    Flash {
        n: 0,
        lamp: Some(Lamp::new(v(5.0, 5.3, -11.8), SPOT, 500_000.0, 14.0)),
        kick: &[p("sm_prop_weathervane_01", 5.75, LOFT + 0.82, -12.0)
            .yaw(-0.8)
            .scale(0.8)],
        travel: v(0.0, 0.35, 0.0),
        secs: 1.4,
    },
    // 1: the mess gong. The pot on the table jumps.
    Flash {
        n: 1,
        lamp: Some(Lamp::new(v(4.8, 4.2, -9.2), CANDLE, 180_000.0, 6.0)),
        kick: &[p("sm_prop_tool_bucket_01", 5.3, TABLE_TOP, -9.6).yaw(0.7)],
        travel: v(0.0, 0.25, 0.0),
        secs: 0.8,
    },
    // 2: the hand pump. Its handle drops and the greenhouse's mouth goes
    // blue with water.
    Flash {
        n: 2,
        lamp: Some(Lamp::new(v(-3.0, 1.2, -13.0), WATER, 200_000.0, 7.0)),
        kick: &[p("sm_prop_pipe_valve_01", -4.7, 0.0, -12.1).yaw(PI)],
        travel: v(0.0, -0.18, 0.0),
        secs: 1.2,
    },
];

// ---- Windows ----

const WINDOWS: [Window; 5] = [
    // The greenhouse: three walls of glass, from the dirt to the roof.
    // Nothing else stands in those walls but the posts, so a pane that
    // stopped short of either (it was 2.7 m tall, 0.3 m over the dirt
    // and 0.1 m under the corrugated roof) left a slot at the foot and
    // the head of every wall that looked straight out into the void.
    Window {
        at: v(-GX - 0.02, GH * 0.5, -16.25),
        w: 7.4,
        h: GH,
        facing: v(1.0, 0.0, 0.0),
    },
    Window {
        at: v(GX + 0.02, GH * 0.5, -16.25),
        w: 7.4,
        h: GH,
        facing: v(-1.0, 0.0, 0.0),
    },
    Window {
        at: v(0.0, GH * 0.5, -GD - 0.02),
        w: 7.4,
        h: GH,
        facing: v(0.0, 0.0, 1.0),
    },
    // The port clerestory, either side of the tomato. Each pane is the
    // door panel's whole opening and a little more, standing inside the
    // plate's thickness so the plate's face hides the overlap: at the
    // opening's nominal 1.6 by 2.2 it left a slot down either jamb and over
    // the head, where the opening flares.
    Window {
        at: v(-HX - 0.1, 4.35, -3.75),
        w: 2.4,
        h: 2.7,
        facing: v(1.0, 0.0, 0.0),
    },
    Window {
        at: v(-HX - 0.1, 4.35, -8.75),
        w: 2.4,
        h: 2.7,
        facing: v(1.0, 0.0, 0.0),
    },
];

#[cfg(test)]
mod tests {
    use bevy::prelude::Vec3;
    use space_trucking::sim::room::{Host, PORT, Rooms, SHIP};

    use crate::rig::EYE_HEIGHT;
    use crate::room::{Envelope, Placed, charts, frame};

    /// The ship, and Mars at its port airlock, as the body walks them.
    fn envelope() -> Envelope {
        let net = Host::Mars.net().expect("Mars brings a space");
        let mars = Placed {
            id: PORT,
            host: Some(Host::Mars),
            net,
            frame: frame(PORT),
            charts: charts(PORT, net),
        };
        let ship = Placed::of(&Rooms::new(), SHIP).expect("the ship");
        Envelope::of(&[ship, mars])
    }

    /// Walk the body through `legs` (plan points in Mars's frame), a small
    /// step at a time; answers where it got to, in Mars's frame.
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

    /// From the airlock to the desk, the stalls and the greenhouse's far
    /// end; and up the stair onto the loft.
    #[test]
    fn mars_is_walkable_from_the_mouth() {
        let env = envelope();
        let at = walk(&env, (0.0, 0.6), &[(0.0, -1.0), (0.0, -8.0)]);
        assert!(near(at, 0.0, -8.0), "stopped short of the desk at {at}");
        let at = walk(&env, (0.0, 0.6), &[(0.0, -3.0), (-3.0, -6.0)]);
        assert!(near(at, -3.0, -6.0), "stopped short of the stalls at {at}");
        let at = walk(&env, (0.0, 0.6), &[(-2.5, -11.0), (0.0, -19.4)]);
        assert!(near(at, 0.0, -19.4), "stopped short of the glass at {at}");
        let at = walk(&env, (0.0, 0.6), &[(2.0, -9.0), (5.0, -10.0)]);
        assert!(near(at, 5.0, -10.0), "stopped short of the pens at {at}");
        assert!(at.y < EYE_HEIGHT + 0.1, "the pens are on the floor: {at}");
        let at = walk(
            &env,
            (0.0, 0.6),
            &[(0.0, -0.6), (5.0, -0.7), (5.0, -6.0), (5.0, -11.5)],
        );
        assert!(near(at, 5.0, -11.5), "stopped short on the loft at {at}");
        assert!(
            (at.y - (3.0 + EYE_HEIGHT)).abs() < 0.1,
            "not up on the loft: {at}"
        );
    }
}
