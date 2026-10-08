//! Coats: a colour and the way it is finished — what every visible thing
//! the code cuts wears. The 3D art direction's two material families, plus
//! the ship's own weathered metals.

use bevy::prelude::*;

use crate::palette;

/// The ship's own worn metals, from [`crate::rig::Skin`].
///
/// **Hazard striping is not on this list**, and its absence is the law:
/// stripes belong to `Consume` alone (`docs/ART_DIRECTION_3D.md`), no
/// calling room has a `Consume` tile, and a character that could reach the
/// hazard material would be a second claimant on the one idiom the game
/// reserves for *this will hurt you*.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Worn {
    Hull,
    Plate,
    PlateShade,
    Socket,
    /// Radium-painted hardware: findable with every lamp aboard sold.
    Brass,
    Rivet,
}

impl Worn {
    /// The palette role this metal is painted in — what the purity test
    /// and the character tests read.
    #[must_use]
    pub const fn color(self) -> Color {
        match self {
            Self::Hull => palette::HULL,
            Self::Plate => palette::PLATE,
            Self::PlateShade => palette::PLATE_SHADE,
            Self::Socket => palette::SOCKET,
            Self::Brass => palette::BRASS,
            Self::Rivet => palette::RIVET,
        }
    }
}

/// How a surface is finished — the 3D art direction's two material
/// families, plus the ship's own weathered metals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    /// Painted enamel: a lit surface (`glow::enamel`).
    Enamel,
    /// Enamel with the lights-out self-glow (`glow::etched`) — the floor
    /// that keeps hardware findable when every lamp aboard is cargo
    /// somebody sold.
    Etched,
    /// A phosphor: near-black body, coloured glow, at this intensity
    /// (`glow::phosphor`). 1.0 reads as a lit indicator; 4.0 blooms.
    Phosphor(f32),
    /// One of the ship's shared worn metals. The colour field of the
    /// [`Coat`] is the role it is painted in, for the record.
    Metal(Worn),
}

/// A colour and the way it is finished. Every visible thing a character
/// declares wears one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coat {
    pub color: Color,
    pub finish: Finish,
}

impl Coat {
    /// Painted enamel in a palette role.
    #[must_use]
    pub const fn enamel(color: Color) -> Self {
        Self {
            color,
            finish: Finish::Enamel,
        }
    }

    /// Enamel with the lights-out self-glow.
    #[must_use]
    pub const fn etched(color: Color) -> Self {
        Self {
            color,
            finish: Finish::Etched,
        }
    }

    /// A phosphor at `glow` intensity.
    #[must_use]
    pub const fn phosphor(color: Color, glow: f32) -> Self {
        Self {
            color,
            finish: Finish::Phosphor(glow),
        }
    }

    /// One of the ship's worn metals.
    #[must_use]
    pub const fn metal(worn: Worn) -> Self {
        Self {
            color: worn.color(),
            finish: Finish::Metal(worn),
        }
    }

    /// The material this coat asks for. `skin` is the ship's shared
    /// weathered metals where the caller has them (the interior does; the
    /// void layer builds its own).
    #[must_use]
    pub fn material(
        self,
        materials: &mut Assets<StandardMaterial>,
        skin: Option<&crate::rig::Skin>,
    ) -> Handle<StandardMaterial> {
        match self.finish {
            Finish::Enamel => crate::glow::enamel(materials, self.color),
            Finish::Etched => crate::glow::etched(materials, self.color),
            Finish::Phosphor(glow) => crate::glow::phosphor(materials, self.color, glow),
            Finish::Metal(worn) => match (skin, worn) {
                (Some(skin), Worn::Hull) => skin.hull.clone(),
                (Some(skin), Worn::Plate) => skin.plate.clone(),
                (Some(skin), Worn::PlateShade) => skin.plate_shade.clone(),
                (Some(skin), Worn::Socket) => skin.socket.clone(),
                (Some(skin), Worn::Brass) => skin.brass.clone(),
                (Some(skin), Worn::Rivet) => skin.rivet.clone(),
                // Out in the void there is no `Skin`; the role still is
                // the role, so the metal is rebuilt from it.
                (None, _) => materials.add(StandardMaterial {
                    base_color: worn.color(),
                    perceptual_roughness: 0.92,
                    metallic: if worn == Worn::Brass { 0.8 } else { 0.15 },
                    ..default()
                }),
            },
        }
    }
}
