//! **A space's look**: what the presentation lays over the derived
//! whitebox (docs/SHIP.md, "The host contract"; docs/HOSTS.md).
//!
//! The net says where the charts, the paint and the fixtures are; a look
//! says what the place looks like — the meshes it stands in, the light it
//! burns, what its switches do when they are thrown. Each host owns its
//! look in its own module under `crate::poi`, and the ship's is
//! `crate::ship`. Everything here is in the space's OWN frame, in metres:
//! for a host, its mouth is the origin and its depth runs to −Z.

use bevy::prelude::*;

use space_trucking::sim::Cue;
use space_trucking::sim::room::{Host, RoomId};

use crate::prop::Prop;
use crate::rig::{Dimmable, Skin};
use crate::room::{InRoom, Placed};
use crate::{Phase, Shell};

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

/// **What one toggle does to the look**: bit `bit` of the space's switch
/// word (`Verb::Toggle(bit)`). While it is thrown the `on` props stand and
/// the `lamps` burn; while it is not, the `off` props stand.
#[derive(Clone, Copy, Debug)]
pub struct Switch {
    pub bit: u8,
    pub on: &'static [Prop],
    pub off: &'static [Prop],
    pub lamps: &'static [Lamp],
}

/// **What one press does to the look** (`Verb::Press(n)`): the lamp
/// flares and dies away over `secs`, and the `kick` props jolt by
/// `travel` and settle back.
#[derive(Clone, Copy, Debug)]
pub struct Flash {
    pub n: u8,
    pub lamp: Option<Lamp>,
    pub kick: &'static [Prop],
    pub travel: Vec3,
    pub secs: f32,
}

/// **A window**: a hole in the space with the sky behind it (the
/// exterior, rendered through the glass by `crate::viewport`). `at` is
/// the middle of the glass, `w × h` its size in metres, and `facing` the
/// way it looks — into the space, where the crew stands.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub at: Vec3,
    pub w: f32,
    pub h: f32,
    pub facing: Vec3,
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
    pub props: &'static [Prop],
    pub switches: &'static [Switch],
    pub flashes: &'static [Flash],
    pub windows: &'static [Window],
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
        switches: &[],
        flashes: &[],
        windows: &[],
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

/// A part that stands only while a toggle is (or is not) thrown.
#[derive(Component, Clone, Copy, Debug)]
struct Switched {
    room: RoomId,
    bit: u8,
    on: bool,
}

/// A lamp that burns only while a toggle is thrown.
#[derive(Component, Clone, Copy, Debug)]
struct SwitchedLamp {
    room: RoomId,
    bit: u8,
    lumens: f32,
}

/// A part or lamp a press jolts.
#[derive(Component, Clone, Copy, Debug)]
struct Flashed {
    room: RoomId,
    n: u8,
    lumens: f32,
    rest: Vec3,
    travel: Vec3,
    secs: f32,
}

/// How long ago each space's presses last fired: `(room, n) → seconds`.
#[derive(Resource, Default)]
struct Presses(Vec<((RoomId, u8), f32)>);

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Presses>()
            .add_systems(Update, react.in_set(Phase::View));
    }
}

fn point_light(lamp: &Lamp, intensity: f32) -> PointLight {
    PointLight {
        color: lamp.color,
        intensity,
        range: lamp.range,
        shadow_maps_enabled: false,
        ..default()
    }
}

/// Spawn a look's lamps, props, switches and flashes into `placed`'s
/// frame.
pub fn spawn(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    skin: &Skin,
    look: &Look,
    placed: &Placed,
    tag: InRoom,
    _dressed: Option<&crate::art::Dressed>,
) {
    let room = placed.id;
    for window in look.windows {
        let facing = placed.frame.rotation * window.facing.normalize();
        let across = Vec3::Y.cross(facing).normalize_or_zero();
        let rot = Quat::from_mat3(&Mat3::from_cols(across, Vec3::Y, facing));
        commands.spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(crate::viewport::pane_glass(materials)),
            Transform::from_translation(placed.frame.transform_point(window.at))
                .with_rotation(rot)
                .with_scale(Vec3::new(window.w, window.h, 0.01)),
            crate::viewport::SkyPane,
            tag,
        ));
    }
    for lamp in look.lamps {
        commands.spawn((
            point_light(lamp, lamp.lumens),
            Transform::from_translation(placed.frame.transform_point(lamp.at)),
            Dimmable {
                intensity: lamp.lumens,
            },
            tag,
        ));
    }
    let root = commands
        .spawn((placed.frame, Visibility::default(), tag))
        .id();
    crate::prop::spawn_props(commands, root, look.props);
    for switch in look.switches {
        for (props, on) in [(switch.on, true), (switch.off, false)] {
            let group = commands
                .spawn((
                    Transform::IDENTITY,
                    if on {
                        Visibility::Hidden
                    } else {
                        Visibility::Inherited
                    },
                    Switched {
                        room,
                        bit: switch.bit,
                        on,
                    },
                    ChildOf(root),
                ))
                .id();
            crate::prop::spawn_props(commands, group, props);
        }
        for lamp in switch.lamps {
            commands.spawn((
                point_light(lamp, 0.0),
                Transform::from_translation(placed.frame.transform_point(lamp.at)),
                Dimmable { intensity: 0.0 },
                SwitchedLamp {
                    room,
                    bit: switch.bit,
                    lumens: lamp.lumens,
                },
                tag,
            ));
        }
    }
    for flash in look.flashes {
        let marker = Flashed {
            room,
            n: flash.n,
            lumens: flash.lamp.map_or(0.0, |lamp| lamp.lumens),
            rest: Vec3::ZERO,
            travel: flash.travel,
            secs: flash.secs.max(0.05),
        };
        if let Some(lamp) = flash.lamp {
            commands.spawn((
                point_light(&lamp, 0.0),
                Transform::from_translation(placed.frame.transform_point(lamp.at)),
                Dimmable { intensity: 0.0 },
                marker,
                tag,
            ));
        }
        let group = commands
            .spawn((Transform::IDENTITY, Visibility::Inherited, marker, ChildOf(root)))
            .id();
        crate::prop::spawn_props(commands, group, flash.kick);
    }
}

/// Drive every look's switches and flashes from the sim.
#[allow(clippy::needless_pass_by_value)] // a system: its arguments are its queries
fn react(
    time: Res<Time>,
    shell: Res<Shell>,
    mut presses: ResMut<Presses>,
    mut parts: Query<(&Switched, &mut Visibility)>,
    mut lamps: Query<(&SwitchedLamp, &mut Dimmable), Without<Flashed>>,
    mut flashes: Query<(&Flashed, Option<&mut Dimmable>, &mut Transform), Without<SwitchedLamp>>,
) {
    let sim = &shell.bridge.sim;
    let dt = time.delta_secs();
    for age in &mut presses.0 {
        age.1 += dt;
    }
    for cue in sim.cues() {
        if let Cue::Press { room, n } = *cue {
            presses.0.retain(|(key, _)| *key != (room, n));
            presses.0.push(((room, n), 0.0));
        }
    }
    for (part, mut visibility) in &mut parts {
        let thrown = sim.switch(part.room, part.bit);
        *visibility = if thrown == part.on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (lamp, mut dim) in &mut lamps {
        dim.intensity = if sim.switch(lamp.room, lamp.bit) {
            lamp.lumens
        } else {
            0.0
        };
    }
    for (flash, dim, mut transform) in &mut flashes {
        let level = presses
            .0
            .iter()
            .find(|(key, _)| *key == (flash.room, flash.n))
            .map_or(0.0, |(_, age)| (1.0 - age / flash.secs).max(0.0));
        if let Some(mut dim) = dim {
            dim.intensity = flash.lumens * level;
        } else {
            transform.translation = flash.rest + flash.travel * level;
        }
    }
}
