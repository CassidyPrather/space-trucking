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
        ]),
        Kind::GrainSack => plain(&[
            "cargo_grain_sack_1",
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
                        "cargo_ration_bricks_11",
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
        ]),
        Kind::WaterDrum => made(
            &["cargo_water_drum_1", "cargo_water_drum_4"],
            &[(
                Origin::Station(SATURN),
                &["cargo_water_drum_2", "cargo_water_drum_3"],
            )],
        ),
        Kind::CometIce => plain(&["crystal_shard"]),
        Kind::MetalIngots => plain(&[
            "cargo_metal_ingots_1",
            "cargo_metal_ingots_2",
            "cargo_metal_ingots_3",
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
        Kind::Gemstones => plain(&[
            "cargo_gemstones_1",
            "cargo_gemstones_2",
            "egg_sack",
            "cargo_gemstones_3",
            "cargo_gemstones_4",
            "cargo_gemstones_5",
        ]),
        Kind::Salt => made(
            &["cargo_salt_1", "cargo_salt_4"],
            &[(
                Origin::Station(NEPTUNE),
                &["cargo_salt_2", "cargo_salt_3", "cargo_salt_5"],
            )],
        ),
        Kind::ChemicalDrum => plain(&[
            "cargo_chemical_drum_1",
            "cargo_chemical_drum_2",
            "cargo_chemical_drum_3",
            "cargo_chemical_drum_4",
            "cargo_chemical_drum_5",
            "cargo_chemical_drum_6",
            "cargo_chemical_drum_1+horror_green",
            "cargo_chemical_drum_1+horror_blue",
        ]),
        Kind::OilDrum => made(
            &[
                "cargo_oil_drum_1",
                "cargo_oil_drum_2",
                "cargo_oil_drum_3",
                "sm_prop_barrel_01",
                "cargo_oil_drum_4",
            ],
            &[(
                Origin::Pump,
                &["jup_jerrycan", "cargo_oil_drum_5", "cargo_oil_drum_1"],
            )],
        ),
        Kind::OxygenTank => plain(&[
            "oxygen_tank",
            "cargo_oxygen_tank_2",
            "cargo_oxygen_tank_3",
            "cargo_oxygen_tank_4",
        ]),
        Kind::ReactorCell => plain(&[
            "power_cell",
            "cargo_reactor_cell_2",
            "cargo_reactor_cell_3",
            "cargo_reactor_cell_4",
            "cargo_reactor_cell_5",
        ]),
        Kind::PaintTin => plain(&["paint_can", "cargo_paint_tin_2", "cargo_paint_tin_3"]),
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
            &[(
                Origin::Wreck,
                &["cargo_ship_part_1", "sm_prop_extinguisher_02"],
            )],
        ),
        Kind::LabGlassware => made(
            &[
                "beaker_small",
                "cargo_lab_glassware_4",
                "cargo_lab_glassware_5",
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
        ]),
        Kind::PowerTool => plain(&[
            "cargo_power_tool_1",
            "cargo_power_tool_2",
            "cargo_power_tool_3",
            "cargo_power_tool_4",
        ]),
        Kind::ToolCabinet => plain(&[
            "cargo_tool_cabinet_1",
            "cargo_tool_cabinet_3",
            "cargo_tool_cabinet_4",
            "cargo_tool_cabinet_5",
        ]),
        Kind::Couch => made(
            &[
                "cargo_couch_1",
                "cargo_couch_2",
                "cargo_couch_5",
                "cargo_couch_6",
                "cargo_couch_7",
            ],
            &[
                (Origin::Station(SATURN), &["bench_padded", "cargo_couch_8"]),
                (Origin::Casino, &["cargo_couch_4"]),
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
            ],
            &[(Origin::Casino, &["cargo_chair_4"])],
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
                    &["cargo_table_3", "sm_prop_desk_small_01", "cargo_table_6"],
                ),
                (Origin::Casino, &["cargo_table_4"]),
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
                &["cargo_bed_1", "cargo_bed_2", "cargo_bed_5"],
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
        Kind::CasinoChip => plain(&[
            "chip_stack",
            "cargo_casino_chip_2",
            "parlor_chips_tall",
            "cargo_casino_chip_3",
            "cargo_casino_chip_4",
        ]),
        Kind::SlotMachine => plain(&["parlor_bandit", "cargo_slot_machine_3"]),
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
            &["cargo_cable_pile_2", "cargo_cable_pile_1"],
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
pub const GUISES: &[(&str, Guise)] = &[
    (
        "cargo_chemical_drum_1+horror_green",
        Guise::of("cargo_chemical_drum_1").skin("horror_green"),
    ),
    (
        "cargo_chemical_drum_1+horror_blue",
        Guise::of("cargo_chemical_drum_1").skin("horror_blue"),
    ),
    (
        "cargo_toolbox_1+construction_orange",
        Guise::of("cargo_toolbox_1").skin("construction_orange"),
    ),
    (
        "cargo_toolbox_1+construction_green",
        Guise::of("cargo_toolbox_1").skin("construction_green"),
    ),
    // The one size the crate is not: real sizes are drawn (`pieces::fit`),
    // so a smaller crate is a smaller crate in its cell.
    ("crate_small+small", Guise::of("crate_small").size(0.7)),
    (
        "crate_small+tall",
        Guise::of("crate_small").stretch(Vec3::new(0.8, 1.3, 0.8)),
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
