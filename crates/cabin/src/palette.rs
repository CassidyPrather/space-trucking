//! All color lives here, by role — the cabin restates the 2D console's
//! palette discipline in 3D terms (`docs/ART_DIRECTION_3D.md`). The hex
//! values are the 2D prototype's, verbatim: retuning still happens in one
//! place. What changes is the physics: in 3D a role is either a *surface*
//! (a lit material — worn metal family) or a *phosphor* (an emissive —
//! screens, lamps, glows), and light itself is real, so the omen dims the
//! cabin by dimming actual lights instead of multiplying draw calls.
//!
//! No raw color constructors outside this file — the purity test at the
//! bottom greps the crate the same way the 2D `palette.rs` does.

// Hex colors read as `0xRRGGBB`, the same spelling as the art doc's
// tables; separators would break the correspondence.
#![allow(clippy::unreadable_literal)]

use bevy::prelude::*;

/// Build a full-alpha sRGB color from `0xRRGGBB`, the shared idiom.
const fn hex(rgb: u32) -> Color {
    Color::srgb_u8(
        ((rgb >> 16) & 0xff) as u8,
        ((rgb >> 8) & 0xff) as u8,
        (rgb & 0xff) as u8,
    )
}

// ---- Material families (values from docs/ART_DIRECTION.md) ----

/// Space, behind everything; the window clear color.
pub const VOID: Color = hex(0x0a0d10);
/// Cabin walls between plates.
pub const HULL: Color = hex(0x1a1f1d);
/// Riveted plate faces, green-gray metal.
pub const PLATE: Color = hex(0x242b27);
/// Bevel edge toward the light.
pub const PLATE_LIT: Color = hex(0x3a443d);
/// Bevel edge away from it.
pub const PLATE_SHADE: Color = hex(0x121614);
/// Inset wells: hold sockets, lever tracks.
pub const SOCKET: Color = hex(0x151a17);
/// Unlit CRT glass.
pub const SCREEN: Color = hex(0x0a120c);
/// CRT foreground: POI readings, routes, rings, sweep.
pub const PHOSPHOR: Color = hex(0x7fd962);
/// CRT furniture: range rings, grids, trails.
pub const PHOSPHOR_DIM: Color = hex(0x2c4a2a);
/// Hottest trace: the ship, arrival pulses.
pub const PHOSPHOR_HOT: Color = hex(0xbdf29b);
/// Invitation and warning lamps, ETA arc, want pips.
pub const AMBER: Color = hex(0xe8a33d);
/// The burner's firebox: banked fire behind the hatch glass, feeding
/// flares. Hotter than [`AMBER`], redder than any lamp.
pub const EMBER: Color = hex(0xe0662a);
/// Lever handles and hardware accents.
pub const BRASS: Color = hex(0xb08d57);
/// Ready/go lamps.
pub const LAMP_OK: Color = hex(0x59c135);
/// Refusal flashes, violation glyphs.
pub const LAMP_NO: Color = hex(0xd84a35);
/// The suspicious violet: crate glow, omen cast, hangar lamps.
pub const EERIE: Color = hex(0x8f5fd6);
/// The jump flash, crate hot core, ??? toll.
pub const EERIE_BRIGHT: Color = hex(0xb388ea);
/// Warm off-white: needles, glints. Pure white is banned.
pub const GLINT: Color = hex(0xe7e3d1);
/// Near-black: wells and shadows. Pure black is banned.
pub const SHADOW: Color = hex(0x05070a);
/// Off-lamp glass: dark but visibly still a lamp.
pub const GLASS: Color = hex(0x101512);
/// Etched icon lines while the function sleeps.
pub const ICON: Color = hex(0x5b665e);
/// Icon lines while live but not lamp-hot.
pub const ICON_LIT: Color = hex(0xa7b3a9);

// ---- Barter furniture trims ----

/// The shelf's stencil strokes: lighter than a panel would be, since a
/// stroke has far less area to read with.
pub const TRIM_SHELF: Color = hex(0xa092cc);
pub const TRIM_GIVE: Color = hex(0x76714f);

/// The version string, one of the game's two pieces of text (the other
/// is the menu's new-run label).
pub const VERSION_TEXT: Color = Color::srgba(0.851, 0.851, 0.902, 0.75);

// ---- POI identity hues (enamel; the tank phosphorizes its readings) ----

pub const POI_VENUS: Color = hex(0xf0b38c);
pub const POI_EARTH: Color = hex(0x738ca6);
pub const POI_MARS: Color = hex(0xc25738);
pub const POI_JUPITER: Color = hex(0xdb9957);
pub const POI_URANUS: Color = hex(0x9ed9e0);
pub const POI_NEPTUNE: Color = hex(0x4266d9);
pub const POI_GUILD: Color = hex(0x6b618c);
pub const POI_SATURN: Color = hex(0xd6c28a);
pub const POI_HERMITAGE: Color = hex(0xa68a6b);
pub const POI_COMET: Color = hex(0xcfeaf2);
pub const POI_WANDERER: Color = hex(0x7de0c0);

/// Accent hues the glyphs spend on planet detail — Venus's halo,
/// Earth's smog, the ring systems — consumed by the faithful CRT port.
pub mod accent {
    use super::{Color, hex};
    pub const VENUS_HALO: Color = hex(0xffdb99);
    pub const SMOG: Color = hex(0x7a5c3d);
    pub const MARS_PATCH: Color = hex(0x943d2b);
    pub const URANUS_RING: Color = hex(0xb8d6e6);
    pub const GUILD_EDGE: Color = hex(0x9e8fc7);
    pub const SATURN_RING: Color = hex(0xa8936b);
}

/// **The post's stamps** (`crate::stamps`): one ground and one motif ink
/// per destination, chosen so no two stamps share a pair — the chart's
/// own hues put Venus, Jupiter and Saturn on three warm tans, and a stamp
/// has to tell them apart across a dim hold. The motif is the chart
/// glyph's shape; the ground is what separates them at a distance, so the
/// nine places that take post sit round the colour wheel (pink, red,
/// orange, gold, moss, ice, blue, violet, and Earth's grey).
pub mod stamp {
    use super::{Color, hex};
    /// The paper margin every stamp shares, and its perforations' shadow.
    pub const PAPER: Color = hex(0xefe6cc);
    pub const PERF: Color = hex(0x3a3428);

    /// Venus: gaudy gold on hot pink, a halo and glitter.
    pub const VENUS_GROUND: Color = hex(0xd8457f);
    pub const VENUS_GOLD: Color = hex(0xffc22e);
    pub const VENUS_RIM: Color = hex(0xc98612);
    /// Earth: a steel-blue globe gridded over like an office floor, under
    /// a smog arc, on concrete grey.
    pub const EARTH_GROUND: Color = hex(0x676b66);
    pub const EARTH_GLOBE: Color = hex(0x4a72a6);
    pub const EARTH_GRID: Color = hex(0x1f2b3a);
    /// Mars: the banner's gold sun rising red, over furrows and a sprout.
    pub const MARS_GROUND: Color = hex(0xb5361f);
    pub const MARS_FURROW: Color = hex(0x6e1d10);
    pub const MARS_SUN: Color = hex(0xf5c43a);
    pub const MARS_SPROUT: Color = hex(0x7fd04a);
    /// Jupiter: the banded ellipse and its spot, on deep brown.
    pub const JUPITER_GROUND: Color = hex(0x2e1c12);
    pub const JUPITER_BAND: Color = hex(0xe8862a);
    pub const JUPITER_CREAM: Color = hex(0xf6ddb0);
    pub const JUPITER_RUST: Color = hex(0xb2552a);
    pub const JUPITER_SPOT: Color = hex(0xa02818);
    /// Uranus: a teal disc under a ring stood on end, on ice.
    pub const URANUS_GROUND: Color = hex(0xc8f0f4);
    pub const URANUS_DISC: Color = hex(0x3fb0c2);
    pub const URANUS_RING: Color = hex(0x175e6c);
    /// Neptune: a white trident over the brine, on deep blue.
    pub const NEPTUNE_GROUND: Color = hex(0x1f3c9e);
    pub const NEPTUNE_TRIDENT: Color = hex(0xeef6ff);
    pub const NEPTUNE_WAVE: Color = hex(0x62d4ff);
    /// The Guild: an eye in the seven-sided mark, on violet.
    pub const GUILD_GROUND: Color = hex(0x5a4e92);
    pub const GUILD_EDGE: Color = hex(0xcdbcf6);
    pub const GUILD_CORE: Color = hex(0x2e2552);
    /// Saturn: the ringed planet in silhouette, on pale gold.
    pub const SATURN_GROUND: Color = hex(0xead492);
    pub const SATURN_BODY: Color = hex(0x7a5a30);
    pub const SATURN_RING: Color = hex(0x3a2814);
    /// The Hermitage: a lumpy rock with one lit window, on moss.
    pub const HERMITAGE_GROUND: Color = hex(0x456a2e);
    pub const HERMITAGE_ROCK: Color = hex(0x9a8062);
    pub const HERMITAGE_SHADE: Color = hex(0x463624);
    /// The comet: an ice head and its tail, on night.
    pub const COMET_GROUND: Color = hex(0x121828);
    pub const COMET_HEAD: Color = hex(0xeaf8ff);
    pub const COMET_TAIL: Color = hex(0x8cc8e0);
    /// ???: two diamonds, not entirely committed, on deep teal.
    pub const WANDERER_GROUND: Color = hex(0x0e3a36);
    pub const WANDERER_DIM: Color = hex(0x3f9a80);
}

// ---- Station character roles (crates/cabin/src/poi/) ----
//
// A station's character (`poi::Character`) composes from the roles above
// wherever it can, and most stations can. Where one genuinely needs a
// tone the palette does not carry, it lands HERE, documented at the
// constant, **appended at the end of the section** — this is the one
// shared file a per-station design agent touches, and appending is what
// keeps a dozen of them from landing on each other.
//
// **When to reach through [`kind_color`] instead.** A station may paint
// itself in the hue of a cargo kind, and across the chart most of them
// do: a station's walls can wear the hue of what it sells — the oxygen
// tank's orange at Jupiter, the reactor cell's ice at Uranus.
// That is not indirection, it is the story — *a station's paint is the
// colour of what it sells* — and it should stay coupled, so that
// retuning a good's hue moves the room that deals in it.
//
// The test is what the surface IS, not what it resembles. Frost on a
// dead hull is not comet ice and a fluorescent tube is not luminous
// paint; they merely land on the same value. Those are materials, and a
// material gets a role of its own down here — otherwise a cargo retune
// silently repaints somebody's architecture for reasons that have
// nothing to do with it.

/// **The comet's crust**: the black rind a comet wears everywhere the sun
/// has not just cracked it open — one of the darkest things in the solar
/// system round one of the brightest interiors (`poi::comet`). A material,
/// not a cargo hue: the ice inside it is `kind_color(CometIce)`'s, and
/// this is what it was cut out of. Warm-black rather than blue-black, so
/// it reads as dirt and not as shadow.
pub const SOOT: Color = hex(0x1c1814);

/// Identity hue per POI index, for the tank's readings and enamel badges.
#[must_use]
pub const fn poi_color(id: u8) -> Color {
    match id {
        0 => POI_VENUS,
        1 => POI_EARTH,
        2 => POI_MARS,
        3 => POI_JUPITER,
        4 => POI_URANUS,
        5 => POI_NEPTUNE,
        7 => POI_SATURN,
        8 => POI_HERMITAGE,
        9 => POI_COMET,
        10 => POI_WANDERER,
        _ => POI_GUILD,
    }
}

// ---- Cargo kind hues (one saturated identity hue per kind) ----

use space_trucking::sim::Kind;

/// **The story colour of a cargo kind**: its tint and its outline's hue.
/// A kind is drawn by its bought props now (`crate::wares`); this is the
/// colour the cabin speaks about it in — a lamp's glow, a tin's coat, a
/// rule glyph.
#[must_use]
pub const fn kind_color(kind: Kind) -> Color {
    match kind {
        // Food and drink: harvest greens and browns, Venus's wine pink.
        Kind::ProduceCrate => hex(0x9cb04a),
        Kind::GrainSack => hex(0xc8a86a),
        Kind::RationBricks => hex(0x8f8f4e),
        Kind::CheeseWheel => hex(0xe8c35a),
        Kind::FineWine => hex(0xd987a6),
        // Water, metal, stone and gems.
        Kind::WaterDrum => hex(0x4f8fd0),
        Kind::CometIce => hex(0xbfe4ef),
        Kind::MetalIngots => hex(0xa9b0b8),
        Kind::StoneSlabs => hex(0x8c8a84),
        Kind::ScrapAlloy => hex(0xb06a45),
        Kind::Gemstones => hex(0x93a8cf),
        // Chemicals and fuel: hazard yellow, black oil, the tank's orange.
        Kind::Salt => hex(0xece6da),
        Kind::ChemicalDrum => hex(0xd8c22e),
        Kind::OilDrum => hex(0x3a3330),
        Kind::OxygenTank => hex(0xde8433),
        Kind::ReactorCell => hex(0x6cc4d9),
        Kind::PaintTin => hex(0x7a7d82),
        Kind::LuminousPaint => hex(0xd8f0c0),
        // Electronics, ship parts, science, tools.
        Kind::CircuitBoards => hex(0x3f9a5a),
        Kind::Computer => hex(0xc9bea0),
        Kind::Monitor => hex(0x5fd0c8),
        Kind::ShipPart => hex(0x8a9aa8),
        Kind::LabGlassware => hex(0xa8e0d8),
        Kind::LabCabinet => hex(0xd0d6d8),
        Kind::Toolbox => hex(0xc83c32),
        Kind::PowerTool => hex(0xe0b030),
        Kind::ToolCabinet => hex(0xa83a30),
        // Furniture: upholstery plum, oiled oak.
        Kind::Couch => hex(0x96566a),
        Kind::Chair => hex(0x6a6f80),
        Kind::Table => hex(0x8a6a4a),
        Kind::Cabinet => hex(0x8a6f4d),
        Kind::WallShelf => hex(0x9a7a56),
        Kind::Bed => hex(0x6a7f9a),
        // Lamp golds, cooling from ceiling to floor; the chandelier's
        // crystal white.
        Kind::CeilingLamp => hex(0xe8d06f),
        Kind::WallLamp => hex(0xd9a94e),
        Kind::FloorLamp => hex(0xc08d5a),
        Kind::Chandelier => hex(0xf4e6c0),
        // Decor: gallery violet, poster red, madder weave, gilt.
        Kind::Painting => hex(0x8f76c0),
        Kind::Poster => hex(0xc85a4a),
        Kind::Rug => hex(0x9c4a3a),
        Kind::GildedIdol => hex(0xe3bc4a),
        Kind::PottedPlant => hex(0x6fb85a),
        Kind::Medicine => hex(0xe8e8f0),
        Kind::Firearm => hex(0x4a4a50),
        Kind::AmmoCrate => hex(0x6a7a3a),
        // Mail, papers, mysteries, critters, the casino.
        Kind::Letters => hex(0xf0e6c8),
        Kind::Parcel => hex(0xb88a58),
        Kind::AuthChip => hex(0xc9d256),
        Kind::SuspiciousCrate => hex(0x16131c),
        Kind::MysteriousCrate => hex(0x5c5449),
        Kind::VeryMysteriousCrate => hex(0x241038),
        Kind::Specimen => hex(0x8fd06a),
        Kind::Fluff => hex(0xe0c9a8),
        Kind::CasinoChip => hex(0xd44f6f),
        Kind::SlotMachine => hex(0xd0303a),
        // Rubbish: bin-bag black, faded upholstery, cardboard, copper,
        // dead panels and plastics, raw wood.
        Kind::TrashBag => hex(0x2a2e2a),
        Kind::RuinedArmchair => hex(0x7a6658),
        Kind::OldMattress => hex(0xb0a690),
        Kind::EmptyBoxes => hex(0xa8865a),
        Kind::CablePile => hex(0xb87333),
        Kind::BrokenPanel => hex(0x6a7078),
        Kind::EWaste => hex(0x7a7a6a),
        Kind::ScrapWood => hex(0xa07a4a),
        // The Guild's fenced goods: case-black with the Guild's violet in it.
        Kind::Contraband => hex(0x3a2f4a),
    }
}

/// **A potted plant's blossom** in lamplight: the bloom's pink.
pub const BLOSSOM: Color = hex(0xd987a6);

/// **Rot**: the sickly olive-brown a spoiled crate of food is pulled
/// toward, and the mould furring it (docs/ECONOMY.md, 5, question 5).
pub const ROT: Color = hex(0x5c6b2e);

/// **A placed prop with no art behind it** (`crate::prop`): the box its
/// measured bounds claim, in a light primer grey a step above [`PLATE`]
/// so the stand-ins read as objects standing in a room and not as more
/// room.
pub const WHITEBOX_PROP: Color = hex(0x6f7a72);

/// **A prop nobody measured**: the marker cube drawn where an id has no
/// bounds. Loud on purpose — it is a defect to be seen and fixed, and the
/// one colour no role in this file comes near.
pub const PROP_MISSING: Color = hex(0xd83ad8);

/// [`WHITEBOX_PROP`], nudged by a stable hash of the asset id, so two
/// different boxes side by side read as two things. The same id is the
/// same grey on every run and every machine.
#[must_use]
pub fn whitebox_prop(asset: &str) -> Color {
    // FNV-1a: stable across builds, which `std`'s hasher does not promise.
    let hash = asset.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let nudge = |shift: u32| f32::from(((hash >> shift) & 0xff) as u8) / 255.0 - 0.5;
    let base = WHITEBOX_PROP.to_srgba();
    let lift = nudge(0) * 0.16;
    Color::srgb(
        nudge(8).mul_add(0.05, base.red + lift).clamp(0.0, 1.0),
        nudge(16).mul_add(0.05, base.green + lift).clamp(0.0, 1.0),
        nudge(24).mul_add(0.05, base.blue + lift).clamp(0.0, 1.0),
    )
}

/// Ship enamel by the paint tin's variant roll, canon: oxide red, teal,
/// mustard, slate blue — the muted register, so a coated cell reads as
/// paintwork on a working hull rather than a highlight.
#[must_use]
pub const fn enamel_color(variant: u16) -> Color {
    match variant % 4 {
        0 => hex(0x8c3f2e),
        1 => hex(0x2e6b62),
        2 => hex(0xb08a3c),
        _ => hex(0x44586e),
    }
}

/// Channel-wise mix, alpha included — the dial ramp's helper.
#[must_use]
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let (a, b) = (a.to_srgba(), b.to_srgba());
    let t = t.clamp(0.0, 1.0);
    Color::srgba(
        (b.red - a.red).mul_add(t, a.red),
        (b.green - a.green).mul_add(t, a.green),
        (b.blue - a.blue).mul_add(t, a.blue),
        (b.alpha - a.alpha).mul_add(t, a.alpha),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dial_ramp_hits_its_landmarks() {
        let close = |a: Color, b: Color| {
            let (a, b) = (a.to_srgba(), b.to_srgba());
            (a.red - b.red).abs() < 1e-5
                && (a.green - b.green).abs() < 1e-5
                && (a.blue - b.blue).abs() < 1e-5
        };
        assert!(close(mix(LAMP_NO, AMBER, 0.0), LAMP_NO));
        assert!(close(mix(LAMP_NO, AMBER, 1.0), AMBER));
        assert!(close(mix(AMBER, LAMP_OK, 1.0), LAMP_OK));
    }
}
