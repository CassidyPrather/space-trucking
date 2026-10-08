//! **A space's look**: what the presentation lays over the derived
//! whitebox (docs/SHIP.md, "The host contract").
//!
//! The net says where the charts, the paint and the fixtures are; a look
//! says what the place looks like — the meshes it stands in, the light it
//! burns, whether its own meshes replace the derived shell. Each host owns
//! its look in its own module under `crate::poi`, and the ship's is
//! `crate::ship`. Everything here is in the space's OWN frame, in metres:
//! for a host, its mouth is the origin and its depth runs to −Z.

use bevy::prelude::*;

use space_trucking::sim::room::Host;

use crate::glow;
use crate::rig::{Dimmable, Skin};
use crate::room::{InRoom, Placed};

/// One light a space burns, in its own frame.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: Vec3,
    pub color: Color,
    pub lumens: f32,
    pub range: f32,
}

impl Lamp {
    #[must_use]
    pub const fn new(at: Vec3, color: Color, lumens: f32, range: f32) -> Self {
        Self {
            at,
            color,
            lumens,
            range,
        }
    }
}

/// A space's whole look.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Whether the look's own meshes are the space's fabric, so the
    /// derived whitebox shell is not drawn. The charts, tiles and
    /// fixtures are drawn either way.
    pub hides_shell: bool,
    /// Whether the look draws its own fixture hardware over the
    /// fixtures' rects. Their pick faces are spawned either way.
    pub hides_fixtures: bool,
    pub lamps: &'static [Lamp],
    /// Meshes placed by asset id (`crate::prop`), in the space's frame.
    pub props: &'static [crate::prop::Prop],
}

impl Look {
    /// The look of a place nobody has dressed yet: the derived shell, the
    /// default fixtures, and one work light under the deckhead.
    pub const NEUTRAL: Self = Self {
        hides_shell: false,
        hides_fixtures: false,
        lamps: &[Lamp::new(
            Vec3::new(0.0, 2.2, -2.2),
            Color::srgb(0.95, 0.9, 0.8),
            90_000.0,
            8.0,
        )],
        props: &[],
    };
}

/// **The look of a space**: the ship's for `None`, the host's own
/// otherwise.
#[must_use]
pub fn of(host: Option<Host>) -> &'static Look {
    match host {
        None => crate::ship::look(),
        Some(host) => crate::poi::look(host),
    }
}

/// Spawn a look's lamps and props into `placed`'s frame.
pub fn spawn(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    skin: &Skin,
    look: &Look,
    placed: &Placed,
    tag: InRoom,
    _dressed: Option<&crate::art::Dressed>,
) {
    let _ = (materials, skin);
    for lamp in look.lamps {
        let intensity = lamp.lumens;
        commands.spawn((
            PointLight {
                color: lamp.color,
                intensity,
                range: lamp.range,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(placed.frame.transform_point(lamp.at)),
            Dimmable { intensity },
            tag,
        ));
    }
    if !look.props.is_empty() {
        let root = commands
            .spawn((placed.frame, Visibility::default(), tag))
            .id();
        crate::prop::spawn_props(commands, root, look.props);
    }
    let _ = glow::breathe;
}
