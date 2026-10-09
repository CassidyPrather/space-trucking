//! **The wares: how every cargo kind looks**, by asset id (docs/ECONOMY.md,
//! Appendix A).
//!
//! A kind is a rule-bearing thing and a look is how it is drawn: each
//! kind lists the bought props it may be drawn as, and a piece draws the
//! one its variant roll lands on ([`look`]). The props are declared in
//! `art/manifest.toml` and `art/manifest.d/cargo.toml`, measured into
//! `art/bounds.toml`, and fitted into the kind's berth box from those
//! bounds by `pieces::fit` — so a new look is one id here, with nothing to
//! cut by hand and no second drawing to keep in step with it.
//!
//! **One table, read by kind.** An exhaustive `match` rather than an
//! array, so a kind the sim adds is a compile error here rather than a
//! piece drawn as somebody else's crate.

use space_trucking::sim::Kind;
use space_trucking::sim::cargo::CASINO_VARIANT;

/// **One kind's looks**: the props its rolls draw, and the one the casino
/// pays out in, where it has one.
#[derive(Clone, Copy, Debug)]
pub struct Ware {
    /// The ordinary looks, by asset id. Never empty.
    pub looks: &'static [&'static str],
    /// The casino's look (`cargo::casino_look`), drawn for a piece the
    /// casino paid out ([`CASINO_VARIANT`]).
    pub casino: Option<&'static str>,
}

/// A kind with ordinary looks only.
const fn plain(looks: &'static [&'static str]) -> Ware {
    Ware {
        looks,
        casino: None,
    }
}

/// A kind with a casino look besides.
const fn won(looks: &'static [&'static str], casino: &'static str) -> Ware {
    Ware {
        looks,
        casino: Some(casino),
    }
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
        ]),
        Kind::GrainSack => plain(&["cargo_grain_sack_1", "cargo_grain_sack_2"]),
        Kind::RationBricks => plain(&[
            "ration_stack",
            "cargo_ration_bricks_2",
            "cargo_ration_bricks_3",
            "cargo_ration_bricks_4",
        ]),
        Kind::CheeseWheel => plain(&["cargo_cheese_wheel_1", "cargo_cheese_wheel_2"]),
        Kind::FineWine => plain(&["cargo_fine_wine_1", "cargo_fine_wine_2", "bottle_small"]),
        Kind::WaterDrum => plain(&["cargo_water_drum_1", "cargo_water_drum_2"]),
        Kind::CometIce => plain(&["crystal_shard"]),
        Kind::MetalIngots => plain(&["cargo_metal_ingots_1", "cargo_metal_ingots_2"]),
        Kind::StoneSlabs => plain(&["cargo_stone_slabs_1", "cargo_stone_slabs_2"]),
        Kind::ScrapAlloy => plain(&["scrap_plate", "cargo_scrap_alloy_2", "cargo_scrap_alloy_3"]),
        Kind::Gemstones => plain(&["cargo_gemstones_1", "cargo_gemstones_2", "egg_sack"]),
        Kind::Salt => plain(&["cargo_salt_1", "cargo_salt_2"]),
        Kind::ChemicalDrum => plain(&[
            "cargo_chemical_drum_1",
            "cargo_chemical_drum_2",
            "cargo_chemical_drum_3",
        ]),
        Kind::OilDrum => plain(&["cargo_oil_drum_1", "cargo_oil_drum_2"]),
        Kind::OxygenTank => plain(&["oxygen_tank", "cargo_oxygen_tank_2", "cargo_oxygen_tank_3"]),
        Kind::ReactorCell => plain(&["power_cell", "cargo_reactor_cell_2"]),
        Kind::PaintTin => plain(&["paint_can", "cargo_paint_tin_2", "cargo_paint_tin_3"]),
        Kind::LuminousPaint => plain(&["cargo_luminous_paint_1", "cargo_luminous_paint_2"]),
        Kind::CircuitBoards => plain(&["cargo_circuit_boards_1", "cargo_circuit_boards_2"]),
        Kind::Computer => plain(&["cargo_computer_1", "cargo_computer_2"]),
        Kind::Monitor => plain(&["cargo_monitor_1", "cargo_monitor_2", "cargo_monitor_3"]),
        Kind::ShipPart => plain(&[
            "cargo_ship_part_1",
            "cargo_ship_part_2",
            "sm_prop_extinguisher_02",
            "cargo_ship_part_4",
        ]),
        Kind::LabGlassware => plain(&[
            "beaker_small",
            "cargo_lab_glassware_2",
            "cargo_lab_glassware_3",
        ]),
        Kind::LabCabinet => plain(&["cargo_lab_cabinet_1"]),
        Kind::Toolbox => plain(&["cargo_toolbox_1", "cargo_toolbox_2", "cargo_toolbox_3"]),
        Kind::PowerTool => plain(&["cargo_power_tool_1", "cargo_power_tool_2"]),
        Kind::ToolCabinet => plain(&["cargo_tool_cabinet_1", "cargo_tool_cabinet_2"]),
        Kind::Couch => won(
            &["cargo_couch_1", "cargo_couch_2", "bench_padded"],
            "cargo_couch_4",
        ),
        Kind::Chair => plain(&[
            "cargo_chair_1",
            "cargo_chair_2",
            "cargo_chair_3",
            "cargo_chair_4",
        ]),
        Kind::Table => plain(&[
            "cargo_table_1",
            "cargo_table_2",
            "cargo_table_3",
            "cargo_table_4",
        ]),
        Kind::Cabinet => plain(&["shelf_tall", "cargo_cabinet_2", "cargo_cabinet_3"]),
        Kind::WallShelf => plain(&["cargo_wall_shelf_1", "cargo_wall_shelf_2"]),
        Kind::Bed => plain(&["cargo_bed_1", "cargo_bed_2", "cargo_bed_3"]),
        Kind::CeilingLamp => won(
            &["cargo_ceiling_lamp_2", "pendant_shade"],
            "cargo_ceiling_lamp_4",
        ),
        Kind::WallLamp => plain(&["sconce_arm", "cargo_wall_lamp_2", "cargo_wall_lamp_3"]),
        Kind::FloorLamp => plain(&["lamp_column", "cargo_floor_lamp_2"]),
        Kind::Chandelier => plain(&[
            "cargo_chandelier_1",
            "cargo_chandelier_2",
            "cargo_chandelier_3",
        ]),
        Kind::Painting => won(
            &[
                "framed_art",
                "cargo_painting_2",
                "cargo_painting_3",
                "cargo_painting_4",
            ],
            "cargo_painting_5",
        ),
        // Not `cargo_poster_2`: its sheet reads "WANT YOU!" up close, and
        // nothing in the game carries legible text.
        Kind::Poster => plain(&["cargo_poster_1", "cargo_poster_3"]),
        Kind::Rug => plain(&["rug_woven", "cargo_rug_2", "cargo_rug_3", "cargo_rug_4"]),
        Kind::GildedIdol => won(
            &["bust_pharaoh", "cargo_gilded_idol_2", "cargo_gilded_idol_3"],
            "cargo_gilded_idol_4",
        ),
        Kind::PottedPlant => plain(&[
            "plant_vase",
            "cargo_potted_plant_2",
            "cargo_potted_plant_3",
            "cargo_potted_plant_4",
        ]),
        Kind::Medicine => plain(&["cargo_medicine_1", "cargo_medicine_2", "cargo_medicine_3"]),
        Kind::Firearm => plain(&["cargo_firearm_1", "cargo_firearm_2", "cargo_firearm_3"]),
        Kind::AmmoCrate => plain(&["cargo_ammo_crate_1", "cargo_ammo_crate_2"]),
        Kind::Letters => plain(&["cargo_letters_1", "cargo_letters_2", "cargo_letters_3"]),
        Kind::Parcel => plain(&["cargo_parcel_1", "cargo_parcel_2", "cargo_parcel_3"]),
        Kind::AuthChip => plain(&["keycard", "cargo_auth_chip_2"]),
        Kind::SuspiciousCrate => plain(&["crate_ribbed", "cargo_suspicious_crate_2"]),
        Kind::MysteriousCrate => plain(&["crate_small"]),
        Kind::VeryMysteriousCrate => plain(&["specimen_chamber"]),
        Kind::Specimen => plain(&["cargo_specimen_1", "cargo_specimen_2"]),
        Kind::Fluff => plain(&["plush_crab"]),
        Kind::CasinoChip => plain(&["chip_stack", "cargo_casino_chip_2"]),
        Kind::SlotMachine => plain(&["cargo_slot_machine_1", "cargo_slot_machine_2"]),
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
        Kind::OldMattress => plain(&[
            "cargo_old_mattress_1",
            "cargo_old_mattress_2",
            "cargo_old_mattress_3",
        ]),
        Kind::EmptyBoxes => plain(&[
            "cargo_empty_boxes_1",
            "cargo_empty_boxes_2",
            "cargo_empty_boxes_3",
        ]),
        Kind::CablePile => plain(&[
            "cargo_cable_pile_1",
            "cargo_cable_pile_2",
            "hose_coil_jupiter",
        ]),
        Kind::BrokenPanel => plain(&[
            "cargo_broken_panel_1",
            "cargo_broken_panel_2",
            "cargo_broken_panel_3",
        ]),
        Kind::EWaste => plain(&[
            "cargo_e_waste_1",
            "cargo_e_waste_2",
            "cargo_e_waste_3",
            "cargo_e_waste_4",
        ]),
        Kind::ScrapWood => plain(&[
            "cargo_scrap_wood_1",
            "cargo_scrap_wood_2",
            "cargo_scrap_wood_3",
        ]),
    }
}

/// **The look a piece of `kind` rolled `variant` draws**: its casino look
/// for the casino's own variant where the kind has one, and otherwise its
/// ordinary looks in turn, `variant` modulo how many there are.
#[must_use]
pub fn look(kind: Kind, variant: u8) -> &'static str {
    let ware = ware(kind);
    match ware.casino {
        Some(casino) if variant == CASINO_VARIANT => casino,
        _ => ware.looks[usize::from(variant) % ware.looks.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A roll picks among the looks, and the casino's variant picks the
    /// casino's look** where there is one — and an ordinary look where
    /// there is not, rather than nothing.
    #[test]
    fn a_roll_picks_a_look_and_the_casino_its_own() {
        let couch = ware(Kind::Couch);
        assert_eq!(look(Kind::Couch, 0), couch.looks[0]);
        assert_eq!(look(Kind::Couch, 1), couch.looks[1 % couch.looks.len()]);
        assert_eq!(Some(look(Kind::Couch, CASINO_VARIANT)), couch.casino);
        assert!(ware(Kind::TrashBag).casino.is_none());
        assert!(
            ware(Kind::TrashBag)
                .looks
                .contains(&look(Kind::TrashBag, CASINO_VARIANT))
        );
    }
}
