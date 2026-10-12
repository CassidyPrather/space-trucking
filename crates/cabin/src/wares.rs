//! **The wares: how every cargo kind looks**, by asset id (docs/ECONOMY.md,
//! Appendix A).
//!
//! A kind is a rule-bearing thing and a look is how it is drawn: each
//! kind lists the bought props it may be drawn as, and a piece draws the
//! one its look lands on ([`look`]). The props are declared in
//! `art/manifest.toml` and `art/manifest.d/cargo.toml`, measured into
//! `art/bounds.toml`, and fitted into the kind's berth box from those
//! bounds by `pieces::fit` — so a new look is one id here, with nothing to
//! cut by hand and no second drawing to keep in step with it.
//!
//! **A look has a provenance** (docs/ECONOMY.md, 5, question 1). A piece
//! remembers where it was made (`cargo::Origin`), and each kind may give a
//! place its own pool: Earth's bland sofa, Saturn's mess bench, the
//! casino's velvet. A place with no pool of its own for a kind draws from
//! the kind's ordinary looks.
//!
//! **One table, read by kind.** An exhaustive `match` rather than an
//! array, so a kind the sim adds is a compile error here rather than a
//! piece drawn as somebody else's crate.

use bevy::math::Vec3;
use space_trucking::sim::cargo::{Look, Origin};

use crate::guise::Guise;
use crate::palette;
use space_trucking::sim::{COMET, HERMITAGE, Kind, PoiId, SATURN};

const NEPTUNE: PoiId = 5;

/// One place's own looks for a kind.
pub type Pool = (Origin, &'static [&'static str]);

/// **One kind's looks**: the ordinary pool, and the pools of the places
/// that make it their own way.
#[derive(Clone, Copy, Debug)]
pub struct Ware {
    /// The ordinary looks, by asset id: what a piece from anywhere
    /// without a pool of its own draws. Never empty.
    pub looks: &'static [&'static str],
    /// Each place's own looks, where it has some. Never an empty pool.
    pub from: &'static [Pool],
}

/// A kind with ordinary looks only.
const fn plain(looks: &'static [&'static str]) -> Ware {
    Ware { looks, from: &[] }
}

/// A kind whose makers draw it their own way.
const fn made(looks: &'static [&'static str], from: &'static [Pool]) -> Ware {
    Ware { looks, from }
}

/// **The table**: every kind's looks, in `Kind` order.
#[must_use]
#[allow(clippy::too_many_lines)] // a table, one line a kind
pub const fn ware(kind: Kind) -> Ware {
    match kind {
        Kind::ProduceCrate => plain(&[
            "cargo_produce_crate_1",
            "cargo_produce_crate_2",
            "cargo_produce_crate_3",
            "sm_prop_box_potato_01",
            "sm_prop_box_onion_01",
            "cargo_produce_crate_4",
            "cargo_produce_crate_2+small",
        ]),
        Kind::GrainSack => plain(&[
            "cargo_grain_sack_1",
            "cargo_grain_sack_1+small",
            "cargo_grain_sack_2",
            "sm_prop_grainbag_open_01",
            "cargo_grain_sack_3",
            "cargo_grain_sack_4",
        ]),
        Kind::RationBricks => made(
            &["cargo_ration_bricks_5", "cargo_ration_bricks_6"],
            &[
                (Origin::Wreck, &["ration_stack", "cargo_ration_bricks_4"]),
                (
                    Origin::Pump,
                    &[
                        "cargo_ration_bricks_7",
                        "cargo_ration_bricks_8",
                        "cargo_ration_bricks_9",
                        "cargo_ration_bricks_10",
                        // A ration pack. The vending machine's insert that
                        // stood here was its tiers of cans with no shelves
                        // under them: on a shelf it hung in the air.
                        "cargo_ration_bricks_3",
                    ],
                ),
            ],
        ),
        Kind::CheeseWheel => plain(&[
            "cargo_cheese_wheel_1",
            "cargo_cheese_wheel_2",
            "cargo_cheese_wheel_3",
            "cargo_cheese_wheel_4",
        ]),
        Kind::FineWine => plain(&[
            "cargo_fine_wine_1",
            "cargo_fine_wine_2",
            "bottle_small",
            "cargo_fine_wine_3",
            "cargo_fine_wine_4",
            "cargo_fine_wine_2+white",
            "cargo_fine_wine_2+port",
            "cargo_fine_wine_2+blue",
            "cargo_fine_wine_3+gold",
        ]),
        Kind::WaterDrum => made(
            &[
                "cargo_water_drum_1",
                "cargo_water_drum_4",
                "cargo_water_drum_1+small",
                "cargo_water_drum_1+tall",
            ],
            &[(
                Origin::Station(SATURN),
                &["cargo_water_drum_2", "cargo_water_drum_3"],
            )],
        ),
        Kind::CometIce => plain(&["crystal_shard"]),
        // Neptune's alone: nickel, copper and steel bars, gold plate and
        // dark iron (Appendix A's colour language). Not
        // `cargo_metal_ingots_1`: it is a gold table service, goblets and a
        // pitcher, which Neptune keeps as dressing.
        Kind::MetalIngots => plain(&[
            "cargo_metal_ingots_3",
            "cargo_metal_ingots_3+copper",
            "cargo_metal_ingots_2",
            "cargo_metal_ingots_3+steel",
            "cargo_metal_ingots_4",
            "cargo_metal_ingots_5",
        ]),
        Kind::StoneSlabs => plain(&[
            "cargo_stone_slabs_1",
            "cargo_stone_slabs_2",
            "cargo_stone_slabs_3",
            "cargo_stone_slabs_4",
            "cargo_stone_slabs_5",
        ]),
        Kind::ScrapAlloy => made(
            &["scrap_plate", "cargo_scrap_alloy_3", "cargo_scrap_alloy_5"],
            &[(
                Origin::Yard,
                &["cargo_scrap_alloy_4", "cargo_scrap_alloy_3"],
            )],
        ),
        // The crystal's colour is the stone: amethyst as bought, ruby,
        // quartz.
        Kind::Gemstones => plain(&[
            "cargo_gemstones_1",
            "cargo_gemstones_2",
            "egg_sack",
            "cargo_gemstones_3",
            "cargo_gemstones_4",
            "cargo_gemstones_5",
            "cargo_gemstones_3+ruby",
            "cargo_gemstones_4+quartz",
            "cargo_gemstones_5+ruby",
            "cargo_gemstones_5+quartz",
            "cargo_gemstones_1+ruby",
            "cargo_gemstones_3+quartz",
        ]),
        Kind::Salt => made(
            &["cargo_salt_1", "cargo_salt_4", "cargo_salt_1+pale"],
            &[(
                Origin::Station(NEPTUNE),
                &[
                    "cargo_salt_2",
                    "cargo_salt_3",
                    "cargo_salt_5",
                    "cargo_salt_1+pale",
                ],
            )],
        ),
        // Uranus's alone: the drum's colour is its hazard (Appendix A) —
        // red flammable, ochre oxidiser, green toxic, blue cryogenic,
        // violet exotic.
        Kind::ChemicalDrum => plain(&[
            "cargo_chemical_drum_1",
            "cargo_chemical_drum_2",
            "cargo_chemical_drum_3",
            "cargo_chemical_drum_4",
            "cargo_chemical_drum_5",
            "cargo_chemical_drum_6",
            "cargo_chemical_drum_1+horror_green",
            "cargo_chemical_drum_1+horror_blue",
            "cargo_chemical_drum_2+oxidiser",
            "cargo_chemical_drum_2+toxic",
            "cargo_chemical_drum_6+oxidiser",
            "cargo_chemical_drum_6+toxic",
            "cargo_chemical_drum_3+exotic",
            "cargo_chemical_drum_5+exotic",
        ]),
        Kind::OilDrum => made(
            &[
                "cargo_oil_drum_1",
                "cargo_oil_drum_2",
                "cargo_oil_drum_3",
                "sm_prop_barrel_01",
                "cargo_oil_drum_4",
                "jup_jerrycan+diesel",
                "jup_jerrycan+kerosene",
            ],
            // The pump's cans are its grades: red petrol, ochre diesel,
            // blue kerosene, olive lube.
            &[(
                Origin::Pump,
                &[
                    "jup_jerrycan",
                    "cargo_oil_drum_5",
                    "cargo_oil_drum_1",
                    "jup_jerrycan+diesel",
                    "jup_jerrycan+kerosene",
                    "jup_jerrycan+lube",
                ],
            )],
        ),
        // Jupiter's gases. The horror cylinder wears the gas colours
        // (Appendix A): white oxygen, black nitrogen, red hydrogen, green
        // argon, brown helium.
        Kind::OxygenTank => plain(&[
            "oxygen_tank",
            "cargo_oxygen_tank_2",
            "cargo_oxygen_tank_3",
            "cargo_oxygen_tank_4",
            "cargo_ship_part_1+oxygen",
            "cargo_ship_part_1+nitrogen",
            "cargo_ship_part_1",
            "cargo_ship_part_1+argon",
            "cargo_ship_part_1+helium",
        ]),
        Kind::ReactorCell => plain(&[
            "power_cell",
            "power_cell+horror_green",
            "power_cell+horror_blue",
            "power_cell+horror_red",
            "cargo_reactor_cell_2",
            "cargo_reactor_cell_3",
            "cargo_reactor_cell_4",
            "cargo_reactor_cell_5",
        ]),
        // The drip down the side is the paint inside.
        Kind::PaintTin => plain(&[
            "paint_can",
            "cargo_paint_tin_2",
            "cargo_paint_tin_3",
            "paint_can+green",
            "paint_can+pink",
            "paint_can+orange",
            "cargo_paint_tin_2+blue",
            "cargo_paint_tin_2+ochre",
        ]),
        Kind::LuminousPaint => plain(&[
            "cargo_luminous_paint_1",
            "cargo_luminous_paint_2",
            "cargo_luminous_paint_3",
        ]),
        Kind::CircuitBoards => plain(&[
            "cargo_circuit_boards_1",
            "cargo_circuit_boards_2",
            "cargo_circuit_boards_3",
            "cargo_circuit_boards_4",
        ]),
        Kind::Computer => plain(&[
            "cargo_computer_1",
            "cargo_computer_2",
            "cargo_computer_3",
            "cargo_computer_4",
        ]),
        Kind::Monitor => made(
            &["cargo_monitor_3", "sat_prop_screen_small_02"],
            &[(Origin::Wreck, &["cargo_monitor_4", "cargo_monitor_5"])],
        ),
        Kind::ShipPart => made(
            &[
                "cargo_ship_part_2",
                "cargo_ship_part_5",
                "cargo_ship_part_6",
            ],
            // The horror gas cylinder that was here is the oxygen tank's
            // now: one body for two kinds was a look-alike (section 2.1).
            &[(
                Origin::Wreck,
                &["sm_prop_extinguisher_02", "cargo_ship_part_5"],
            )],
        ),
        // The beaker's colour is its reagent.
        Kind::LabGlassware => made(
            &[
                "beaker_small",
                "cargo_lab_glassware_4",
                "cargo_lab_glassware_5",
                "beaker_small+horror_green",
                "beaker_small+horror_blue",
                "beaker_small+horror_teal",
                "beaker_small+horror_rust",
            ],
            &[(
                Origin::Wreck,
                &["cargo_lab_glassware_2", "cargo_lab_glassware_3"],
            )],
        ),
        Kind::LabCabinet => plain(&[
            "cargo_lab_cabinet_1",
            "cargo_lab_cabinet_2",
            "cargo_lab_cabinet_3",
            "cargo_lab_cabinet_4",
        ]),
        Kind::Toolbox => plain(&[
            "cargo_toolbox_1",
            "cargo_toolbox_2",
            "cargo_toolbox_3",
            "cargo_toolbox_4",
            "cargo_toolbox_5",
            "cargo_toolbox_1+construction_orange",
            "cargo_toolbox_1+construction_green",
            "cargo_toolbox_1+construction_grey",
        ]),
        Kind::PowerTool => plain(&[
            "cargo_power_tool_1",
            "cargo_power_tool_2",
            "cargo_power_tool_3",
            "cargo_power_tool_4",
            "cargo_power_tool_3+construction_grey",
            "cargo_power_tool_4+construction_orange",
        ]),
        Kind::ToolCabinet => plain(&[
            "cargo_tool_cabinet_1",
            "cargo_tool_cabinet_3",
            "cargo_tool_cabinet_4",
            "cargo_tool_cabinet_5",
            "cargo_tool_cabinet_1+racer_blue",
            "cargo_tool_cabinet_5+racer_blue",
        ]),
        Kind::Couch => made(
            &[
                "cargo_couch_1",
                "cargo_couch_2",
                "cargo_couch_5",
                "cargo_couch_6",
                "cargo_couch_7",
                "cargo_couch_1+office_oxblood",
                "cargo_couch_2+office_tan",
                "cargo_couch_5+office_oxblood",
            ],
            &[
                // The research ship's benches, in its decks' colours.
                (
                    Origin::Station(SATURN),
                    &[
                        "bench_padded",
                        "cargo_couch_8",
                        "bench_padded+horror_blue",
                        "cargo_couch_8+horror_green",
                        "cargo_couch_8+horror_teal",
                    ],
                ),
                (
                    Origin::Casino,
                    &["cargo_couch_4", "cargo_couch_4+rose", "cargo_couch_4+gold"],
                ),
            ],
        ),
        Kind::Chair => made(
            &[
                "cargo_chair_1",
                "cargo_chair_2",
                "cargo_chair_3",
                "cargo_chair_5",
                "cargo_chair_6",
                "cargo_chair_7",
                "cargo_chair_6+office_tan",
                "cargo_chair_3+construction_green",
            ],
            &[(
                Origin::Casino,
                &["cargo_chair_4", "cargo_chair_4+gold", "cargo_chair_4+red"],
            )],
        ),
        Kind::Table => made(
            &[
                "cargo_table_1",
                "cargo_table_2",
                "earth_desk",
                "cargo_table_5",
            ],
            &[
                (
                    Origin::Station(SATURN),
                    &[
                        "cargo_table_3",
                        "sm_prop_desk_small_01",
                        "cargo_table_6",
                        "cargo_table_3+horror_blue",
                    ],
                ),
                (Origin::Casino, &["cargo_table_4", "cargo_table_4+mahogany"]),
            ],
        ),
        Kind::Cabinet => plain(&[
            "shelf_tall",
            "cargo_cabinet_2",
            "cargo_cabinet_3",
            "cargo_cabinet_4",
            "cargo_cabinet_5",
            "cargo_cabinet_6",
        ]),
        Kind::WallShelf => plain(&[
            "cargo_wall_shelf_1",
            "cargo_wall_shelf_2",
            "cargo_wall_shelf_3",
            "cargo_wall_shelf_4",
        ]),
        Kind::Bed => made(
            &["cargo_bed_3", "cargo_bed_4"],
            &[(
                Origin::Wreck,
                &[
                    "cargo_bed_1",
                    "cargo_bed_2",
                    "cargo_bed_5",
                    "cargo_bed_1+horror_rust",
                    "cargo_bed_2+horror_rust",
                ],
            )],
        ),
        Kind::CeilingLamp => made(
            &[
                "cargo_ceiling_lamp_2",
                "cargo_ceiling_lamp_5",
                "cargo_ceiling_lamp_6",
                "cargo_ceiling_lamp_7",
                "cargo_ceiling_lamp_8",
            ],
            &[
                (
                    Origin::Station(SATURN),
                    &["cargo_ceiling_lamp_9", "pendant_shade"],
                ),
                (Origin::Casino, &["cargo_ceiling_lamp_4", "pendant_shade"]),
                (Origin::Wreck, &["guild_beacon", "cargo_ceiling_lamp_9"]),
                (
                    Origin::Yard,
                    &[
                        "jup_pendant",
                        "cargo_ceiling_lamp_10",
                        "cargo_ceiling_lamp_2",
                    ],
                ),
            ],
        ),
        Kind::WallLamp => made(
            &["sconce_arm", "cargo_wall_lamp_4"],
            &[
                (
                    Origin::Station(SATURN),
                    &["cargo_wall_lamp_2", "neptune_strip_cyan"],
                ),
                (Origin::Wreck, &["cargo_wall_lamp_3", "neptune_strip_cyan"]),
                (Origin::Yard, &["cargo_wall_lamp_5", "sconce_arm"]),
            ],
        ),
        Kind::FloorLamp => plain(&[
            "lamp_column",
            "cargo_floor_lamp_2",
            "cargo_floor_lamp_3",
            "cargo_floor_lamp_4",
        ]),
        Kind::Chandelier => plain(&[
            "cargo_chandelier_1",
            "cargo_chandelier_2",
            "cargo_chandelier_3",
            "cargo_chandelier_1+copper",
            "cargo_chandelier_1+steel",
        ]),
        Kind::Painting => made(
            &[
                "cargo_painting_2",
                "cargo_painting_3",
                "cargo_painting_6",
                "cargo_painting_9",
            ],
            &[(
                Origin::Casino,
                &[
                    "framed_art",
                    "cargo_painting_4",
                    "cargo_painting_5",
                    "cargo_painting_7",
                    "cargo_painting_8",
                    "venus_sunburst",
                ],
            )],
        ),
        Kind::Poster => made(
            &["cargo_poster_4", "cargo_poster_5", "cargo_poster_6"],
            &[(
                Origin::Station(SATURN),
                &["cargo_poster_3", "cargo_poster_7"],
            )],
        ),
        Kind::Rug => plain(&[
            "rug_woven",
            "cargo_rug_2",
            "cargo_rug_3",
            "cargo_rug_4",
            "cargo_rug_5",
            "cargo_rug_6",
            "cargo_rug_7",
            "cargo_rug_8",
            "cargo_rug_9",
            "cargo_rug_10",
            "cargo_rug_2+military_slate",
            "cargo_rug_5+military_pale",
        ]),
        Kind::GildedIdol => made(
            &[
                "bust_pharaoh",
                "cargo_gilded_idol_2",
                "cargo_gilded_idol_3",
                "cargo_gilded_idol_5",
                "cargo_gilded_idol_6",
                "cargo_gilded_idol_7",
            ],
            &[(
                Origin::Casino,
                &[
                    "cargo_gilded_idol_4",
                    "cargo_gilded_idol_8",
                    "cargo_gilded_idol_9",
                ],
            )],
        ),
        Kind::PottedPlant => made(
            &[
                "cargo_potted_plant_5",
                "sm_prop_plant_bush_02_tomato",
                "cargo_potted_plant_6",
                "cargo_potted_plant_2",
                "cargo_potted_plant_5+small",
            ],
            &[
                (
                    Origin::Station(HERMITAGE),
                    &[
                        "plant_vase",
                        "cargo_potted_plant_3",
                        "cargo_potted_plant_7",
                        "cargo_potted_plant_8",
                        "cargo_potted_plant_9",
                        "cargo_potted_plant_8+small",
                    ],
                ),
                (Origin::Casino, &["cargo_potted_plant_4"]),
            ],
        ),
        Kind::Medicine => plain(&[
            "cargo_medicine_1",
            "cargo_medicine_3",
            "cargo_medicine_4",
            "cargo_medicine_5",
            "cargo_medicine_6",
        ]),
        Kind::Firearm => plain(&[
            "cargo_firearm_1",
            "cargo_firearm_2",
            "cargo_firearm_3",
            "cargo_firearm_4",
            "cargo_firearm_5",
            "cargo_firearm_6",
            "cargo_firearm_7",
        ]),
        Kind::AmmoCrate => plain(&[
            "cargo_ammo_crate_1",
            "cargo_ammo_crate_2",
            "cargo_ammo_crate_3",
            "cargo_ammo_crate_4",
            "cargo_ammo_crate_5",
            "cargo_ammo_crate_6",
        ]),
        Kind::Letters => plain(&["cargo_letters_1", "cargo_letters_2", "cargo_letters_3"]),
        Kind::Parcel => plain(&["cargo_parcel_1", "cargo_parcel_2", "cargo_parcel_3"]),
        Kind::AuthChip => plain(&[
            "keycard",
            "cargo_auth_chip_2",
            "cargo_auth_chip_3",
            "cargo_auth_chip_4",
        ]),
        Kind::SuspiciousCrate => plain(&["crate_ribbed", "cargo_suspicious_crate_2"]),
        Kind::MysteriousCrate => plain(&["crate_small", "crate_small+small", "crate_small+tall"]),
        Kind::VeryMysteriousCrate => plain(&["specimen_chamber"]),
        Kind::Specimen => made(
            &["cargo_specimen_1", "cargo_specimen_4", "cargo_specimen_3"],
            &[(
                Origin::Station(COMET),
                &["cargo_specimen_5", "cargo_specimen_3"],
            )],
        ),
        Kind::Fluff => plain(&["plush_crab"]),
        // The chip's colour is its denomination: red, rose, violet, gold.
        Kind::CasinoChip => plain(&[
            "chip_stack",
            "cargo_casino_chip_2",
            "parlor_chips_tall",
            "cargo_casino_chip_3",
            "cargo_casino_chip_4",
            "chip_stack+casino_rose",
            "chip_stack+casino_violet",
            "chip_stack+casino_gold",
            "cargo_casino_chip_2+casino_gold",
        ]),
        // Both lettered marquees painted out (`unletter`); their screens
        // are on the games sheet, which no casino skin moves, so they
        // can wear the casino's schemes.
        Kind::SlotMachine => plain(&[
            "parlor_bandit",
            "cargo_slot_machine_3",
            "parlor_bandit+gilt",
            "cargo_slot_machine_3+sage",
        ]),
        Kind::TrashBag => plain(&[
            "cargo_trash_bag_1",
            "cargo_trash_bag_2",
            "cargo_trash_bag_3",
            "cargo_trash_bag_4",
        ]),
        Kind::RuinedArmchair => plain(&[
            "cargo_ruined_armchair_1",
            "cargo_ruined_armchair_2",
            "cargo_ruined_armchair_3",
        ]),
        Kind::OldMattress => made(
            &["cargo_old_mattress_1", "cargo_old_mattress_2"],
            &[(Origin::Wreck, &["cargo_old_mattress_4"])],
        ),
        Kind::EmptyBoxes => made(
            &[
                "cargo_empty_boxes_1",
                "cargo_empty_boxes_2",
                "cargo_empty_boxes_4",
                "cargo_empty_boxes_5",
                "cargo_scrap_alloy_2",
            ],
            &[(Origin::Wreck, &["cargo_empty_boxes_3"])],
        ),
        Kind::CablePile => made(
            &[
                "cargo_cable_pile_2",
                "cargo_cable_pile_1",
                "cargo_cable_pile_2+construction_orange",
            ],
            &[(
                Origin::Wreck,
                &[
                    "cargo_cable_pile_1",
                    "wreck_cable_pile",
                    "hose_coil_jupiter",
                ],
            )],
        ),
        Kind::BrokenPanel => plain(&[
            "cargo_broken_panel_1",
            "cargo_broken_panel_2",
            "cargo_broken_panel_3",
            "cargo_broken_panel_4",
            "cargo_broken_panel_5",
            "cargo_ship_part_4",
        ]),
        Kind::EWaste => made(
            &[
                "cargo_e_waste_1",
                "cargo_e_waste_2",
                "cargo_e_waste_5",
                "cargo_e_waste_6",
            ],
            &[(Origin::Wreck, &["cargo_e_waste_3"])],
        ),
        Kind::ScrapWood => plain(&[
            "cargo_scrap_wood_1",
            "cargo_scrap_wood_2",
            "cargo_scrap_wood_3",
        ]),
        // The Guild's fenced goods: a guitar case with no guitar in it, a
        // briefcase nobody opens.
        Kind::Contraband => plain(&[
            "cargo_contraband_1",
            "cargo_contraband_2",
            "cargo_contraband_3",
            "cargo_contraband_4",
        ]),
    }
}

/// **The pool a piece of `kind` made at `origin` draws from**: the
/// place's own, or the kind's ordinary looks.
#[must_use]
pub fn pool(kind: Kind, origin: Origin) -> &'static [&'static str] {
    let ware = ware(kind);
    ware.from
        .iter()
        .find(|(from, _)| *from == origin)
        .map_or(ware.looks, |&(_, looks)| looks)
}

/// **The looks that are a bought mesh in a guise** (`crate::guise`): a
/// colourway (`art/manifest.d/skins.toml`), a tint, a size. A pool names
/// one by its id like any asset id, spelled `<asset>+<what changed>`, and
/// any id not in this table is its asset as bought.
///
/// **Colour means contents** (docs/ECONOMY.md, Appendix A, "The colour
/// language"): where a guise is named for what it holds — `+copper`,
/// `+oxidiser`, `+oxygen` — its colourway or tint is that contents' colour
/// in the table there, and a new guise of the kind keeps to it.
pub const GUISES: &[(&str, Guise)] = &[
    // Chemical drums: the hazard. Construction's red drum as bought is
    // flammable; its ochre (`construction_green`) oxidiser, its olive
    // (`construction_grey`) toxic. The horror canister in green is toxic,
    // in blue cryogenic; Cyber City's canisters with violet windows exotic.
    (
        "cargo_chemical_drum_1+horror_green",
        Guise::of("cargo_chemical_drum_1").skin("horror_green"),
    ),
    (
        "cargo_chemical_drum_1+horror_blue",
        Guise::of("cargo_chemical_drum_1").skin("horror_blue"),
    ),
    (
        "cargo_chemical_drum_2+oxidiser",
        Guise::of("cargo_chemical_drum_2").skin("construction_green"),
    ),
    (
        "cargo_chemical_drum_2+toxic",
        Guise::of("cargo_chemical_drum_2").skin("construction_grey"),
    ),
    (
        "cargo_chemical_drum_6+oxidiser",
        Guise::of("cargo_chemical_drum_6").skin("construction_green"),
    ),
    (
        "cargo_chemical_drum_6+toxic",
        Guise::of("cargo_chemical_drum_6").skin("construction_grey"),
    ),
    (
        "cargo_chemical_drum_3+exotic",
        Guise::of("cargo_chemical_drum_3").skin("cyber_violet"),
    ),
    (
        "cargo_chemical_drum_5+exotic",
        Guise::of("cargo_chemical_drum_5").skin("cyber_violet"),
    ),
    // Fuel cans: the grade, as forecourt cans are coloured. Red petrol as
    // bought, ochre diesel, blue kerosene, olive lube.
    (
        "jup_jerrycan+diesel",
        Guise::of("jup_jerrycan").skin("construction_green"),
    ),
    (
        "jup_jerrycan+kerosene",
        Guise::of("jup_jerrycan").skin("construction_orange"),
    ),
    (
        "jup_jerrycan+lube",
        Guise::of("jup_jerrycan").skin("construction_grey"),
    ),
    // Gas cylinders: the gas, in the cylinder colours (EN 1089-3). Red
    // hydrogen as bought, white oxygen, black nitrogen, dark green argon,
    // brown helium.
    (
        "cargo_ship_part_1+oxygen",
        Guise::of("cargo_ship_part_1").skin("horror_teal"),
    ),
    (
        "cargo_ship_part_1+nitrogen",
        Guise::of("cargo_ship_part_1").skin("horror_rust"),
    ),
    (
        "cargo_ship_part_1+argon",
        Guise::of("cargo_ship_part_1").skin("horror_red"),
    ),
    (
        "cargo_ship_part_1+helium",
        Guise::of("cargo_ship_part_1").skin("horror_yellow"),
    ),
    // Ingots: the alloy. The fantasy bar as bought is nickel-silver, the
    // military plate gold and the dark bar iron; the tints are palette
    // roles, as every tint is ("Two voices"): Mars's red for copper,
    // Uranus's pale cyan for blued steel. Brass and amber were tried for
    // bronze and a tinted gold, and at 480x270 the three were one brown;
    // Earth's blue-grey was tried for the steel, and on Neptune's racks it
    // read as the dark iron bar beside it. The bar is a hand's length, so
    // a smaller one (`+small`) was a speck on the shelf and is gone.
    (
        "cargo_metal_ingots_3+copper",
        Guise::of("cargo_metal_ingots_3").tint(palette::POI_MARS),
    ),
    (
        "cargo_metal_ingots_3+steel",
        Guise::of("cargo_metal_ingots_3").tint(palette::POI_URANUS),
    ),
    // Gemstones: the stone. Amethyst as bought, ruby, quartz.
    (
        "cargo_gemstones_1+ruby",
        Guise::of("cargo_gemstones_1").skin("dungeon_ruby"),
    ),
    (
        "cargo_gemstones_3+ruby",
        Guise::of("cargo_gemstones_3").skin("dungeon_ruby"),
    ),
    (
        "cargo_gemstones_3+quartz",
        Guise::of("cargo_gemstones_3").skin("dungeon_quartz"),
    ),
    (
        "cargo_gemstones_4+quartz",
        Guise::of("cargo_gemstones_4").skin("dungeon_quartz"),
    ),
    (
        "cargo_gemstones_5+ruby",
        Guise::of("cargo_gemstones_5").skin("dungeon_ruby"),
    ),
    (
        "cargo_gemstones_5+quartz",
        Guise::of("cargo_gemstones_5").skin("dungeon_quartz"),
    ),
    // Salt is pale (section 2.1): the military sack in its palest sand.
    (
        "cargo_salt_1+pale",
        Guise::of("cargo_salt_1").skin("military_pale"),
    ),
    // Paint: the drip down the side is the colour inside.
    (
        "paint_can+green",
        Guise::of("paint_can").skin("construction_orange"),
    ),
    (
        "paint_can+pink",
        Guise::of("paint_can").skin("construction_grey"),
    ),
    (
        "paint_can+orange",
        Guise::of("paint_can").skin("construction_green"),
    ),
    (
        "cargo_paint_tin_2+blue",
        Guise::of("cargo_paint_tin_2").skin("construction_orange"),
    ),
    (
        "cargo_paint_tin_2+ochre",
        Guise::of("cargo_paint_tin_2").skin("construction_green"),
    ),
    // Wine: the bottle. Dark red as bought; green white, violet port,
    // blue sparkling; the ice bucket in gold.
    (
        "cargo_fine_wine_2+white",
        Guise::of("cargo_fine_wine_2").skin("casino_gold"),
    ),
    (
        "cargo_fine_wine_2+port",
        Guise::of("cargo_fine_wine_2").skin("casino_violet"),
    ),
    (
        "cargo_fine_wine_2+blue",
        Guise::of("cargo_fine_wine_2").skin("casino_rose"),
    ),
    (
        "cargo_fine_wine_3+gold",
        Guise::of("cargo_fine_wine_3").skin("casino_gold"),
    ),
    // Casino chips: the denomination. Red, rose, violet, gold.
    (
        "chip_stack+casino_rose",
        Guise::of("chip_stack").skin("casino_rose"),
    ),
    (
        "chip_stack+casino_violet",
        Guise::of("chip_stack").skin("casino_violet"),
    ),
    (
        "chip_stack+casino_gold",
        Guise::of("chip_stack").skin("casino_gold"),
    ),
    (
        "cargo_casino_chip_2+casino_gold",
        Guise::of("cargo_casino_chip_2").skin("casino_gold"),
    ),
    // The casino's furniture and Venus's crystal, in the casino's other
    // schemes: variety, no meaning. Each is named for the colour it
    // shows, which is seldom the chip a skin is named for: the casino
    // schemes move every swatch their own way (skins.toml). The couches
    // are the house's two hues: gilt leather, and the palest leather
    // under the chips' rose (the pack has no rose leather; the rose
    // skin's is taupe and the gold skin's petrol blue, which the
    // parlor's rose fill turned dark green).
    (
        "cargo_couch_4+rose",
        Guise::of("cargo_couch_4")
            .skin("casino_pale")
            .tint(palette::kind_color(Kind::CasinoChip)),
    ),
    (
        "cargo_couch_4+gold",
        Guise::of("cargo_couch_4").skin("casino_gilt"),
    ),
    (
        "cargo_chair_4+gold",
        Guise::of("cargo_chair_4").skin("casino_violet"),
    ),
    (
        "cargo_chair_4+red",
        Guise::of("cargo_chair_4").skin("casino_gold"),
    ),
    (
        "parlor_bandit+gilt",
        Guise::of("parlor_bandit").skin("casino_rose"),
    ),
    (
        "cargo_slot_machine_3+sage",
        Guise::of("cargo_slot_machine_3").skin("casino_violet"),
    ),
    (
        "cargo_table_4+mahogany",
        Guise::of("cargo_table_4").skin("casino_gold"),
    ),
    (
        "cargo_chandelier_1+copper",
        Guise::of("cargo_chandelier_1").skin("casino_rose"),
    ),
    (
        "cargo_chandelier_1+steel",
        Guise::of("cargo_chandelier_1").skin("casino_violet"),
    ),
    // Reagents and reactor cells: the beaker's liquid and the cell's
    // bands, in the horror pack's schemes.
    (
        "beaker_small+horror_green",
        Guise::of("beaker_small").skin("horror_green"),
    ),
    (
        "beaker_small+horror_blue",
        Guise::of("beaker_small").skin("horror_blue"),
    ),
    (
        "beaker_small+horror_teal",
        Guise::of("beaker_small").skin("horror_teal"),
    ),
    (
        "beaker_small+horror_rust",
        Guise::of("beaker_small").skin("horror_rust"),
    ),
    (
        "power_cell+horror_green",
        Guise::of("power_cell").skin("horror_green"),
    ),
    (
        "power_cell+horror_blue",
        Guise::of("power_cell").skin("horror_blue"),
    ),
    (
        "power_cell+horror_red",
        Guise::of("power_cell").skin("horror_red"),
    ),
    // Saturn's benches and table in the research ship's deck colours, and
    // the derelict's cots gone to rust.
    (
        "bench_padded+horror_blue",
        Guise::of("bench_padded").skin("horror_blue"),
    ),
    (
        "cargo_couch_8+horror_green",
        Guise::of("cargo_couch_8").skin("horror_green"),
    ),
    (
        "cargo_couch_8+horror_teal",
        Guise::of("cargo_couch_8").skin("horror_teal"),
    ),
    (
        "cargo_table_3+horror_blue",
        Guise::of("cargo_table_3").skin("horror_blue"),
    ),
    (
        "cargo_bed_1+horror_rust",
        Guise::of("cargo_bed_1").skin("horror_rust"),
    ),
    (
        "cargo_bed_2+horror_rust",
        Guise::of("cargo_bed_2").skin("horror_rust"),
    ),
    // Earth's upholstery and paintwork: variety, no meaning.
    (
        "cargo_couch_1+office_oxblood",
        Guise::of("cargo_couch_1").skin("office_oxblood"),
    ),
    (
        "cargo_couch_2+office_tan",
        Guise::of("cargo_couch_2").skin("office_tan"),
    ),
    (
        "cargo_couch_5+office_oxblood",
        Guise::of("cargo_couch_5").skin("office_oxblood"),
    ),
    (
        "cargo_chair_6+office_tan",
        Guise::of("cargo_chair_6").skin("office_tan"),
    ),
    (
        "cargo_chair_3+construction_green",
        Guise::of("cargo_chair_3").skin("construction_green"),
    ),
    (
        "cargo_toolbox_1+construction_orange",
        Guise::of("cargo_toolbox_1").skin("construction_orange"),
    ),
    (
        "cargo_toolbox_1+construction_green",
        Guise::of("cargo_toolbox_1").skin("construction_green"),
    ),
    (
        "cargo_toolbox_1+construction_grey",
        Guise::of("cargo_toolbox_1").skin("construction_grey"),
    ),
    (
        "cargo_power_tool_3+construction_grey",
        Guise::of("cargo_power_tool_3").skin("construction_grey"),
    ),
    (
        "cargo_power_tool_4+construction_orange",
        Guise::of("cargo_power_tool_4").skin("construction_orange"),
    ),
    (
        "cargo_tool_cabinet_1+racer_blue",
        Guise::of("cargo_tool_cabinet_1").skin("racer_blue"),
    ),
    (
        "cargo_tool_cabinet_5+racer_blue",
        Guise::of("cargo_tool_cabinet_5").skin("racer_blue"),
    ),
    (
        "cargo_rug_2+military_slate",
        Guise::of("cargo_rug_2").skin("military_slate"),
    ),
    (
        "cargo_rug_5+military_pale",
        Guise::of("cargo_rug_5").skin("military_pale"),
    ),
    (
        "cargo_cable_pile_2+construction_orange",
        Guise::of("cargo_cable_pile_2").skin("construction_orange"),
    ),
    // Sizes: real sizes are drawn (`pieces::fit`), so a smaller crate is a
    // smaller crate in its cell. Only smaller, and only where a smaller one
    // is a thing that exists: a half sack, a short drum, a young plant.
    ("crate_small+small", Guise::of("crate_small").size(0.7)),
    (
        "crate_small+tall",
        Guise::of("crate_small").stretch(Vec3::new(0.8, 1.3, 0.8)),
    ),
    (
        "cargo_grain_sack_1+small",
        Guise::of("cargo_grain_sack_1").size(0.7),
    ),
    (
        "cargo_produce_crate_2+small",
        Guise::of("cargo_produce_crate_2").size(0.75),
    ),
    (
        "cargo_water_drum_1+small",
        Guise::of("cargo_water_drum_1").size(0.75),
    ),
    (
        "cargo_water_drum_1+tall",
        Guise::of("cargo_water_drum_1").stretch(Vec3::new(0.85, 1.25, 0.85)),
    ),
    (
        "cargo_potted_plant_5+small",
        Guise::of("cargo_potted_plant_5").size(0.65),
    ),
    (
        "cargo_potted_plant_8+small",
        Guise::of("cargo_potted_plant_8").size(0.65),
    ),
];

/// **The guise look id `id` names**: its [`GUISES`] row, or the asset as
/// bought.
#[must_use]
pub fn guise_of(id: &'static str) -> Guise {
    GUISES
        .iter()
        .find(|(name, _)| *name == id)
        .map_or_else(|| Guise::of(id), |&(_, guise)| guise)
}

/// **The guise a piece of `kind` drawn in `look` wears** — what
/// `pieces` fits and places.
#[must_use]
pub fn guise(kind: Kind, look: Look) -> Guise {
    guise_of(self::look(kind, look))
}

/// **The look a piece of `kind` drawn in `look` wears**: its roll among
/// its origin's pool ([`pool`]), modulo how many looks the pool has.
#[must_use]
pub fn look(kind: Kind, look: Look) -> &'static str {
    let pool = pool(kind, look.origin);
    pool[usize::from(look.roll) % pool.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A roll picks among its origin's looks, and a place with no pool
    /// of its own draws the ordinary ones** — never nothing.
    #[test]
    fn a_roll_picks_from_its_origins_pool() {
        let casino = pool(Kind::Couch, Origin::Casino);
        assert_ne!(casino, ware(Kind::Couch).looks, "the casino has its sofa");
        assert_eq!(look(Kind::Couch, Look::new(Origin::Casino, 0)), casino[0]);
        let bags = ware(Kind::TrashBag).looks;
        assert_eq!(
            look(Kind::TrashBag, Look::new(Origin::Casino, 1)),
            bags[1 % bags.len()]
        );
    }

    /// **Nothing drawn carries legible text** (DESIGN.md): the looks
    /// retired for their lettering stay retired.
    #[test]
    fn no_look_carries_lettering() {
        const LETTERED: [&str; 10] = [
            "cargo_slot_machine_1", // "JACKPOT"
            "cargo_slot_machine_2", // an arcade marquee
            "parlor_video_poker",   // a lettered marquee and paytable
            "cargo_poster_1",       // "GET BACK TO WORK"
            "cargo_poster_2",       // "WE WANT YOU"
            "cargo_ration_bricks_2",
            "cargo_monitor_1",
            "cargo_monitor_2",
            "cargo_e_waste_4",
            "cargo_specimen_2",
        ];
        for kind in Kind::ALL {
            let ware = ware(kind);
            for id in ware
                .looks
                .iter()
                .chain(ware.from.iter().flat_map(|(_, looks)| looks.iter()))
            {
                let asset = guise_of(id).asset;
                assert!(!LETTERED.contains(&asset), "{kind:?} draws {id}");
            }
        }
    }

    /// **Every pool is drawable**: no kind and no place's pool is empty,
    /// no place is named twice for one kind, and every id is a measured
    /// prop (`art/bounds.toml`), so nothing is drawn as the magenta
    /// marker.
    #[test]
    fn every_pool_is_drawable() {
        for kind in Kind::ALL {
            let ware = ware(kind);
            assert!(!ware.looks.is_empty(), "{kind:?} has no looks");
            for (i, (origin, looks)) in ware.from.iter().enumerate() {
                assert!(
                    !looks.is_empty(),
                    "{kind:?} has an empty pool at {origin:?}"
                );
                assert!(
                    ware.from[..i].iter().all(|(other, _)| other != origin),
                    "{kind:?} names {origin:?} twice"
                );
            }
            for id in ware
                .looks
                .iter()
                .chain(ware.from.iter().flat_map(|(_, looks)| looks.iter()))
            {
                assert!(
                    guise_of(id).bounds().is_some(),
                    "{kind:?} draws {id}, which has no bounds"
                );
            }
        }
    }

    /// **Every guise is a measured mesh in a declared colourway**, under a
    /// name no asset has — so a guise id never shadows a bought mesh —
    /// and every one is drawn by some pool, so none is a dead row.
    #[test]
    fn every_guise_is_declared_and_drawn() {
        const SKINS: &str = include_str!("../../../art/manifest.d/skins.toml");
        for (id, guise) in GUISES {
            assert!(crate::prop::bounds(id).is_none(), "{id} is also an asset");
            assert!(
                crate::prop::bounds(guise.asset).is_some(),
                "{id}: no bounds"
            );
            if let Some(skin) = guise.skin {
                assert!(
                    SKINS.contains(&format!("[skin.{skin}]")),
                    "{id} wears `{skin}`, which skins.toml does not declare"
                );
            }
            assert!(
                Kind::ALL.iter().any(|&kind| {
                    let ware = ware(kind);
                    ware.looks
                        .iter()
                        .chain(ware.from.iter().flat_map(|(_, looks)| looks.iter()))
                        .any(|look| look == id)
                }),
                "{id} is in no pool"
            );
        }
    }
}
