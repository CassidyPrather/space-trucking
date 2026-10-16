//! The omen, made physical: **the blackout**. Every electric
//! [`Dimmable`] cabin light follows `sim.light()` down to nothing, while
//! what never ran on the ship's power ([`Unpowered`]: the firebox, a
//! chandelier's candles, a luminous coat) burns on; an eerie violet source
//! swells with `sim.omen()`, and the jump lands as a bright violet flash
//! that decays inside half a second, with the lights coming back under
//! it.
//!
//! **The instruments die with the lights** (owner direction: "yes, they
//! should die too"). Everything electric aboard reads one level,
//! [`Mains`]: the chart and the preview tubes, the ETA gauge and the
//! lever's knob, the fixture lamps on the ship's own rooms, the furnace
//! beacon, monitors, lamps, the hull's running lights and lit ports. It
//! is the sim's `light()`, plus a stutter as the power comes back under
//! the jump ([`flicker`]) — presentation only: the sim's light, which is
//! what rules read, eases smoothly and replays exactly. Nothing needs
//! gating either: the dark only falls in transit, and the chart and the
//! lever answer a press only at a dock.

use bevy::prelude::*;

use space_trucking::sim::Cue;

use crate::palette;
use crate::rig::{Dimmable, Unpowered};
use crate::{Phase, Shell};

/// Peak intensity of the omen's violet source at full swell.
const OMEN_LUMENS: f32 = 90_000.0;

/// Peak intensity of the jump flash, gone in [`JUMP_LEN`] seconds.
const JUMP_LUMENS: f32 = 900_000.0;
const JUMP_LEN: f32 = 0.45;

/// How far the omen's light carries round the eye, metres: the room the
/// crew is standing in, wherever in the ship that is.
const OMEN_RANGE: f32 = 8.0;

/// Where the omen's source hangs relative to the eye: overhead, so it
/// washes the room round the crew rather than glaring out of the eye.
const OMEN_ABOVE: Vec3 = Vec3::new(0.0, 0.9, 0.0);

/// The eerie light that answers the omen, dark until the hum swells.
#[derive(Component)]
pub struct OmenLight;

/// The jump flash timer, wound by `Cue::Jump`.
#[derive(Resource, Default)]
pub struct JumpFlash {
    left: f32,
}

/// **The ship's mains**: the level every electric thing aboard burns at,
/// `0..=1`. The sim's light, stuttering as it comes back ([`flicker`]).
/// Updated first thing in [`Phase::View`], before anything reads it.
#[derive(Resource)]
pub struct Mains {
    /// What electric light burns at this frame.
    pub level: f32,
    /// The sim's light last frame, to see the power start coming back.
    light: f32,
    /// Seconds since the power started coming back, while it is.
    back: Option<f32>,
}

impl Default for Mains {
    fn default() -> Self {
        Self {
            level: 1.0,
            light: 1.0,
            back: None,
        }
    }
}

/// **A steady electric glow**: the emissive this entity's material wears
/// with the power on, scaled by [`Mains`] every frame. For glass whose
/// glow is fixed — a dial face, a needle, a knob, a running light; what
/// already writes its own emissive each frame multiplies by the level
/// itself. Entities sharing a material must share its `Powered` too.
#[derive(Component, Clone, Copy)]
pub struct Powered(pub LinearRgba);

/// **The ship's own dressing is wired to the mains**: everything a pack
/// lit under this entity — the flight desk's buttons, a reactor bank's
/// lamps — gets its own copy of the lit material as its scene lands
/// ([`wire`]) and a [`Powered`] reading the pack's own glow.
#[derive(Component)]
pub struct Wired;

/// A dressed part [`wire`] has looked at, lit or not, so it looks once.
#[derive(Component)]
struct Looked;

/// **Wire the ship's dressing as its scenes land.** A glTF material is
/// shared by every copy of its scene, a station's as much as the ship's,
/// so each lit one under a [`Wired`] root is copied once — one copy per
/// pack material, shared by the ship's parts that wore it — and the part
/// takes the copy and a [`Powered`] at the pack's own emissive.
#[allow(clippy::needless_pass_by_value)] // a system: its arguments are its queries
fn wire(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<Entity, With<Wired>>,
    kin: Query<&Children>,
    landed: Query<(), Added<MeshMaterial3d<StandardMaterial>>>,
    parts: Query<&MeshMaterial3d<StandardMaterial>, Without<Looked>>,
    mut copies: Local<
        std::collections::HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
    >,
) {
    if landed.is_empty() {
        return;
    }
    for root in &roots {
        for part in kin.iter_descendants(root) {
            let Ok(worn) = parts.get(part) else {
                continue;
            };
            let Some(pack) = materials.get(&worn.0).map(|m| m.emissive) else {
                continue;
            };
            commands.entity(part).insert(Looked);
            if pack.red + pack.green + pack.blue <= 0.0 {
                continue;
            }
            let own = if let Some(own) = copies.get(&worn.0.id()) {
                own.clone()
            } else {
                let Some(copy) = materials.get(&worn.0).cloned() else {
                    continue;
                };
                let own = materials.add(copy);
                copies.insert(worn.0.id(), own.clone());
                own
            };
            commands
                .entity(part)
                .insert((MeshMaterial3d(own), Powered(pack)));
        }
    }
}

/// How the power comes back: on, off, on — a relay catching and losing
/// it twice before it holds. Seconds since the light started rising, each
/// span's end and whether it burns; past the last, it holds.
const STUTTER: [(f32, bool); 6] = [
    (0.07, true),
    (0.17, false),
    (0.24, true),
    (0.38, false),
    (0.43, true),
    (0.52, false),
];

/// **The stutter on return**, `0..=1`: what fraction of the returning
/// light burns `back` seconds after the power started coming back.
#[must_use]
pub fn flicker(back: f32) -> f32 {
    STUTTER
        .iter()
        .find(|&&(end, _)| back < end)
        .map_or(1.0, |&(_, on)| if on { 1.0 } else { 0.06 })
}

/// Read the sim's light onto the mains: straight down as the lights die,
/// and back up through the [`flicker`], the filament catching harder than
/// the eased level (a square root) so each catch reads as a catch.
fn mains(time: Res<Time>, shell: Res<Shell>, mut mains: ResMut<Mains>) {
    let light = shell.bridge.sim.light();
    let rising = light > mains.light;
    mains.back = match mains.back {
        _ if light < mains.light => None,
        None if rising => Some(0.0),
        Some(back) if light >= 1.0 && back >= STUTTER[STUTTER.len() - 1].0 => None,
        Some(back) => Some(back + time.delta_secs()),
        None => None,
    };
    mains.light = light;
    mains.level = mains
        .back
        .map_or(light, |back| light.max(0.0).sqrt() * flicker(back));
}

/// Steady electric glass follows the mains.
fn power(
    mains: Res<Mains>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    glass: Query<(&Powered, &MeshMaterial3d<StandardMaterial>)>,
) {
    for (powered, mat) in &glass {
        let want = powered.0 * mains.level;
        if materials.get(&mat.0).is_some_and(|m| m.emissive != want)
            && let Some(mut m) = materials.get_mut(&mat.0)
        {
            m.emissive = want;
        }
    }
}

pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<JumpFlash>()
            .init_resource::<Mains>()
            .add_systems(Startup, spawn)
            .add_systems(Update, mains.in_set(Phase::Advance).after(crate::advance))
            .add_systems(
                Update,
                (wire, power, dim_cabin, omen_swell)
                    .chain()
                    .in_set(Phase::View),
            );
    }
}

fn spawn(mut commands: Commands) {
    // Hung where the eye is and moved with it (`omen_swell`): the omen is
    // something felt in whatever part of the ship the crew stands in, not
    // a lamp in the middle of the old cabin. A fixed source at the ship's
    // heart, at a cabin's range, left the bridge, the mezzanine and the
    // far end of the hold untouched by the swell and the flash alike.
    commands.spawn((
        PointLight {
            color: palette::EERIE,
            intensity: 0.0,
            range: OMEN_RANGE,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 1.7, 0.1),
        OmenLight,
    ));
}

/// Electric cabin lights obey the mains — the blackout takes them to
/// nothing — and the unpowered ones burn as they burn.
///
/// A host's lamp that would reach the ship burns as a spot
/// (`doorlight::fit`), and is dimmed exactly as a point lamp is.
fn dim_cabin(
    mains: Res<Mains>,
    mut lights: Query<(&mut PointLight, &Dimmable, Has<Unpowered>)>,
    mut spots: Query<(&mut SpotLight, &Dimmable, Has<Unpowered>)>,
) {
    let light = mains.level;
    let level = |dimmable: &Dimmable, unpowered: bool| {
        dimmable.intensity * if unpowered { 1.0 } else { light }
    };
    for (mut lamp, dimmable, unpowered) in &mut lights {
        lamp.intensity = level(dimmable, unpowered);
    }
    for (mut lamp, dimmable, unpowered) in &mut spots {
        lamp.intensity = level(dimmable, unpowered);
    }
}

/// The violet source swells with the omen and spikes on the jump, over
/// the crew's head wherever in the ship they stand.
fn omen_swell(
    time: Res<Time>,
    shell: Res<Shell>,
    mut flash: ResMut<JumpFlash>,
    eye: Single<&Transform, (With<crate::rig::CabinCamera>, Without<OmenLight>)>,
    light: Single<(&mut PointLight, &mut Transform), With<OmenLight>>,
) {
    let (mut light, mut at) = light.into_inner();
    at.translation = eye.translation + OMEN_ABOVE;
    if shell
        .bridge
        .sim
        .cues()
        .iter()
        .any(|c| matches!(c, Cue::Jump))
    {
        flash.left = JUMP_LEN;
    }
    flash.left = (flash.left - time.delta_secs()).max(0.0);
    let heat = flash.left / JUMP_LEN;
    // The flash squares in, matching the 2D full-screen bloom's falloff.
    light.intensity = shell
        .bridge
        .sim
        .omen()
        .mul_add(OMEN_LUMENS, JUMP_LUMENS * heat * heat);
    light.color = if heat > 0.0 {
        palette::EERIE_BRIGHT
    } else {
        palette::EERIE
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The power stutters back, then holds**: it catches at once, drops
    /// out at least twice, and burns steady after the last span.
    #[test]
    fn the_power_stutters_back_then_holds() {
        assert!((flicker(0.0) - 1.0).abs() < f32::EPSILON);
        let drops = STUTTER.iter().filter(|&&(_, on)| !on).count();
        assert!(drops >= 2, "a stutter drops out more than once");
        assert!(STUTTER.windows(2).all(|w| w[0].0 < w[1].0));
        let last = STUTTER[STUTTER.len() - 1].0;
        assert!(last < 1.0, "the stutter is over inside a second");
        assert!((flicker(last) - 1.0).abs() < f32::EPSILON);
        assert!((flicker(5.0) - 1.0).abs() < f32::EPSILON);
    }
}
