//! Coats: a colour and the way it is finished — what the few hand-cut
//! bodies left on cargo wear (a lamp's bulb, a plant's blossom, a coat of
//! paint). The 3D art direction's two material families.

use bevy::prelude::*;

/// How a surface is finished — the 3D art direction's two material
/// families.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    /// Painted enamel: a lit surface (`glow::enamel`).
    Enamel,
    /// A phosphor: near-black body, coloured glow, at this intensity
    /// (`glow::phosphor`). 1.0 reads as a lit indicator; 4.0 blooms.
    Phosphor(f32),
}

/// A colour and the way it is finished.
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

    /// A phosphor at `glow` intensity.
    #[must_use]
    pub const fn phosphor(color: Color, glow: f32) -> Self {
        Self {
            color,
            finish: Finish::Phosphor(glow),
        }
    }

    /// The material this coat asks for: its own instance, so a level
    /// written into one lamp's glass wakes that lamp alone.
    #[must_use]
    pub fn material(self, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        match self.finish {
            Finish::Enamel => crate::glow::enamel(materials, self.color),
            Finish::Phosphor(glow) => crate::glow::phosphor(materials, self.color, glow),
        }
    }
}
