//! **The air**: the haze the eye looks through and the dust that hangs in
//! it, both belonging to wherever the eye is standing.
//!
//! Both used to be the starter cabin's. The haze was one fixed density on
//! the camera, tuned so a room a few metres across softened in its far
//! corners — and a station is not a few metres across, nor any longer is
//! the ship. Saturn's charts span thirty-four metres corner to corner and
//! the ship's twenty-one; at the cabin's density anything past a dozen
//! metres was more hull-grey than itself, and every big space read as a
//! room full of smoke. The dust was three clouds hung at the cabin's
//! old light pools, metres that meant nothing once the ship was rebuilt
//! round a hold and a bridge: a puff of glitter in the middle of the hold
//! and none anywhere else.
//!
//! So both are derived, like everything else about a space:
//!
//! - **The haze is sized to the space.** [`Air::of`] measures the space's
//!   charts and sets the density so its far end greys by the same
//!   fraction ([`FAR_HAZE`]) whatever its size: a closet is as hazy as a
//!   closet should be, a hangar as a hangar, and both read as *air*, not
//!   as weather. It takes the hue of the place's own lamps, held to the
//!   hull's darkness, so a red-lit bar hazes a little red and the ship's
//!   own air is the hull tone it always was. The camera eases to the air
//!   of whichever space the body stands in ([`crate::room::Occupancy`]),
//!   so walking through the airlock is a breath, not a cut.
//! - **The dust rides with the eye.** A fixed swarm of motes is laid in a
//!   box round the camera that wraps as it moves ([`MOTE_BOX`]): each mote
//!   holds still in the world, and one the eye walks away from comes back
//!   in at the far side of the box. So the dust is everywhere the player
//!   is and nowhere they are not, at one density in every space, at one
//!   cost wherever they stand. Following each space's lamp list instead
//!   would put clouds where the look's author put lamps but none where
//!   the player carried a cargo lamp, and would cost more the bigger the
//!   place. The old "where the light pools" survives as a law of its own:
//!   each mote's size reads the light at it ([`lit`]), so the dust is
//!   thick under a lamp and thins to a few flecks in the dark — and it
//!   follows the lamps there are, cargo or the place's, as they are.
//!   A mote outside every space's charts is not drawn at all: no dust in
//!   the vacuum past an open door.

use bevy::prelude::*;

use crate::palette;
use crate::rig::CabinCamera;
use crate::room::{Occupancy, Placed, Plan};
use crate::{Phase, Shell};

/// **How grey the far end of a space goes**: the fraction of the haze's
/// colour laid over a surface one space-reach away ([`Air::of`]). The
/// old cabin, four metres corner to corner at its fixed density, greyed
/// its far corners by about half; a little more than that here, because
/// a space's reach is its longest line and most of what the eye sees in
/// it is nearer. It is what "the far corners soften; panels up close stay
/// crisp" means at any size.
const FAR_HAZE: f32 = 0.6;

/// The haze can never be thicker than this, so a closet's air does not
/// become a wall of grey across a metre.
const DENSEST: f32 = 0.16;

/// How far the haze colour may lean from the hull's tone toward the hue
/// of the place's own lamps, `0..=1`.
const TINT: f32 = 0.55;

/// How quickly the haze eases to a new space's air, per second.
const EASE: f32 = 2.5;

/// **One space's air**: how thick the haze is and what it greys to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// Exponential fog density, per metre.
    pub density: f32,
    pub color: Color,
}

impl Air {
    /// The ship's air when there is nothing to measure yet: the hull's
    /// haze, at the old cabin's density.
    pub const DEFAULT: Self = Self {
        density: DENSEST,
        color: palette::HULL,
    };

    /// **The air of a placed space.** Its density is set from the box
    /// round its charts — the longest sight line the space has, near
    /// enough — so that box's far corner greys by [`FAR_HAZE`]; its colour
    /// is [`haze_tone`] of the lamps its look burns.
    #[must_use]
    pub fn of(placed: &Placed) -> Self {
        if placed.is_scenery() {
            return Self::DEFAULT;
        }
        let (lo, hi) = placed.bounds();
        Self {
            density: density_for(reach(lo, hi)),
            color: haze_tone(crate::look::of(placed.host).lamps),
        }
    }

    /// Ease toward `to` by `dt` seconds.
    #[must_use]
    pub fn toward(self, to: Self, dt: f32) -> Self {
        let t = 1.0 - (-EASE * dt).exp();
        Self {
            density: (to.density - self.density).mul_add(t, self.density),
            color: palette::mix(self.color, to.color, t),
        }
    }
}

/// **A space's reach**: the longest line inside the box round it, the
/// floor's diagonal with the height in it. The haze is sized to this.
#[must_use]
pub fn reach(lo: Vec3, hi: Vec3) -> f32 {
    (hi - lo).length()
}

/// The density that greys a surface `reach` metres off by [`FAR_HAZE`],
/// never thicker than [`DENSEST`].
#[must_use]
pub fn density_for(reach: f32) -> f32 {
    (-(1.0 - FAR_HAZE).ln() / reach.max(1.0)).min(DENSEST)
}

/// **The colour a place's air greys to**: the hull's tone, leaning
/// [`TINT`] of the way toward the hue its lamps burn (weighted by their
/// lumens) at the hull's own brightness. The haze is a dark thing in
/// every place — what changes is its hue — so a bright place does not
/// fill with milk and a dim one keeps its dark. No lamps, the hull.
#[must_use]
pub fn haze_tone(lamps: &[crate::look::Lamp]) -> Color {
    let hull = palette::HULL.to_linear();
    let mut sum = Vec3::ZERO;
    for lamp in lamps {
        let c = lamp.color.to_linear();
        sum += Vec3::new(c.red, c.green, c.blue) * lamp.lumens.max(0.0);
    }
    let light = LinearRgba::rgb(sum.x, sum.y, sum.z);
    let lum = light.luminance();
    if lum <= f32::EPSILON {
        return palette::HULL;
    }
    let hue = light * (hull.luminance() / lum);
    palette::mix(palette::HULL, Color::from(hue), TINT)
}

// ---- The dust ----

/// One drifting dust mote: where it rests in the world, before the box
/// round the eye wraps it, and its own phase in the drift.
#[derive(Component)]
struct Mote {
    base: Vec3,
    phase: f32,
}

/// The one material every mote shares — the air changes mood as one.
#[derive(Resource)]
struct MoteMat(Handle<StandardMaterial>);

/// How many motes hang in the box round the eye.
const MOTES: u64 = 420;

/// **The box of air round the eye the dust fills**, metres: wide enough
/// that a mote wrapping from one side to the other does so out where it
/// is a fleck in the haze, low enough to keep the count down. Centred on
/// the eye, so its floor is under the deck and its lid over a storey.
const MOTE_BOX: Vec3 = Vec3::new(9.0, 5.0, 9.0);

/// How far in from the box's walls a mote fades to nothing, as a
/// fraction of the half-box: the wrap happens where nothing is drawn.
const EDGE: f32 = 0.3;

/// The smallest a mote shrinks to in the dark, as a fraction of its
/// size under a lamp: the dust is still there, it only catches less.
const DARK: f32 = 0.3;

/// The light, in lux, that a mote catches all of. A cargo lamp gives
/// about this a metre and a half off; a station's tube lights from
/// overhead give it across most of their floor.
const LIT_FULL: f32 = 1_500.0;

pub struct AirPlugin;

impl Plugin for AirPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_motes)
            .add_systems(Update, (breathe, drift_motes).in_set(Phase::View));
    }
}

/// **The camera breathes the air of the space the body stands in**,
/// easing to it. Each space's air is measured once per plan (the plan
/// only changes when something docks or casts off). The drydock camera
/// has no haze and is left alone.
#[allow(clippy::needless_pass_by_value)] // a system: its arguments are its queries
fn breathe(
    time: Res<Time>,
    plan: Res<Plan>,
    occupancy: Res<Occupancy>,
    mut fog: Query<&mut DistanceFog, With<CabinCamera>>,
    mut now: Local<Option<Air>>,
    mut measured: Local<Vec<(space_trucking::sim::RoomId, Air)>>,
) {
    let Ok(mut fog) = fog.single_mut() else {
        return;
    };
    if plan.is_changed() || measured.is_empty() {
        *measured = plan
            .rooms
            .iter()
            .map(|placed| (placed.id, Air::of(placed)))
            .collect();
    }
    let want = measured
        .iter()
        .find(|(id, _)| *id == occupancy.0)
        .map_or(Air::DEFAULT, |&(_, air)| air);
    let air = now.map_or(want, |air| air.toward(want, time.delta_secs()));
    *now = Some(air);
    fog.falloff = FogFalloff::Exponential {
        density: air.density,
    };
    fog.color = air.color.with_alpha(fog.color.alpha());
}

fn spawn_motes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Tiny catch-the-light flecks, spread evenly through the box round
    // the eye. Deterministic like all decoration — the same air every
    // boot.
    let fleck = meshes.add(Cuboid::new(0.006, 0.006, 0.006));
    let mat = materials.add(StandardMaterial {
        base_color: palette::SHADOW,
        emissive: palette::GLINT.to_linear() * 0.6,
        perceptual_roughness: 1.0,
        ..default()
    });
    let unit = |h: u64, shift: u32| ((h >> shift) & 0xFFFF) as f32 / 65535.0;
    for i in 0..MOTES {
        let h = space_trucking::sim::splitmix(0x0D05_7A1E, i);
        let base = Vec3::new(unit(h, 0), unit(h, 16), unit(h, 32)) * MOTE_BOX;
        commands.spawn((
            Mesh3d(fleck.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(base).with_scale(Vec3::ZERO),
            Mote {
                base,
                phase: unit(h, 48) * std::f32::consts::TAU,
            },
        ));
    }
    commands.insert_resource(MoteMat(mat));
}

/// **Where a mote at rest at `p` hangs round the eye at `eye`**: the
/// box [`MOTE_BOX`] centred on the eye, tiled through the world, with the
/// mote's copy in the eye's own tile. Returns the mote's offset from the
/// eye, every axis within half the box.
#[must_use]
fn wrap(p: Vec3, eye: Vec3) -> Vec3 {
    let half = MOTE_BOX * 0.5;
    (p - eye + half).rem_euclid(MOTE_BOX) - half
}

/// How much of a mote at offset `local` from the eye is drawn as it
/// nears the box's walls: all of it inside, nothing at the wall.
#[must_use]
fn edge_fade(local: Vec3) -> f32 {
    let r = (local / (MOTE_BOX * 0.5)).abs().max_element();
    1.0 - ((r - (1.0 - EDGE)) / EDGE).clamp(0.0, 1.0)
}

/// **How much light falls at `p`**, `0..=1` of [`LIT_FULL`]: every lamp
/// burning, by the inverse square, windowed out to its range the way the
/// renderer windows it.
#[must_use]
fn lit(p: Vec3, lamps: &[(Vec3, f32, f32)]) -> f32 {
    let mut lux = 0.0;
    for &(at, intensity, range) in lamps {
        let d2 = at.distance_squared(p);
        if d2 >= range * range {
            continue;
        }
        let r = d2 / (range * range);
        let window = r.mul_add(-r, 1.0).max(0.0).powi(2);
        lux = (intensity / (4.0 * std::f32::consts::PI * d2.max(0.25))).mul_add(window, lux);
    }
    (lux / LIT_FULL).min(1.0)
}

/// The air drifts — slow, unhurried, the pace of a parked freighter —
/// round wherever the eye is, thick where the light falls and only
/// inside the spaces; and takes the omen's color the way the lights do:
/// violet creeps in, brightness follows the console light level.
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)] // a system
fn drift_motes(
    time: Res<Time>,
    shell: Res<Shell>,
    plan: Res<Plan>,
    mote_mat: Res<MoteMat>,
    camera: Query<&Transform, (With<CabinCamera>, Without<Mote>)>,
    lights: Query<(&PointLight, &GlobalTransform)>,
    spots: Query<(&SpotLight, &GlobalTransform)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut motes: Query<(&Mote, &mut Transform)>,
) {
    let Ok(eye) = camera.single().map(|camera| camera.translation) else {
        return;
    };
    let t = crate::glow::seconds(&time);
    let rooms: Vec<(Vec3, Vec3)> = plan
        .rooms
        .iter()
        .filter(|placed| !placed.is_scenery())
        .map(Placed::bounds)
        .collect();
    // A host's lamp that would reach the ship burns as a spot
    // (`doorlight::fit`); the air pools under it all the same.
    let lamps: Vec<(Vec3, f32, f32)> = lights
        .iter()
        .map(|(light, at)| (at, light.intensity, light.range))
        .chain(
            spots
                .iter()
                .map(|(light, at)| (at, light.intensity, light.range)),
        )
        .filter(|(_, intensity, _)| *intensity > 0.0)
        .map(|(at, intensity, range)| (at.translation(), intensity, range))
        .collect();
    for (mote, mut transform) in &mut motes {
        let drift = Vec3::new(
            t.mul_add(0.11, mote.phase).sin() * 0.09,
            mote.phase.mul_add(2.0, t * 0.07).sin() * 0.06,
            mote.phase.mul_add(3.0, t * 0.09).cos() * 0.09,
        );
        let local = wrap(mote.base + drift, eye);
        let at = eye + local;
        let inside = rooms
            .iter()
            .any(|(lo, hi)| at.cmpge(*lo).all() && at.cmple(*hi).all());
        let size = if inside {
            edge_fade(local) * DARK.mul_add(1.0 - lit(at, &lamps), lit(at, &lamps))
        } else {
            0.0
        };
        transform.translation = at;
        transform.scale = Vec3::splat(size);
    }
    let sim = &shell.bridge.sim;
    if let Some(mut mat) = materials.get_mut(&mote_mat.0) {
        let tone = palette::mix(palette::GLINT, palette::EERIE_BRIGHT, sim.omen());
        mat.emissive = tone.to_linear() * (0.6 * sim.light().max(0.35));
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;
    use space_trucking::sim::hosts::HOSTS;
    use space_trucking::sim::room::{Rooms, SHIP};

    /// Every space there is, placed where it docks: the ship and each
    /// host with a net, at the slot its role docks at.
    fn spaces() -> Vec<(String, Placed)> {
        let ship = Placed {
            id: SHIP,
            host: None,
            net: space_trucking::sim::hosts::ship::net(),
            frame: crate::room::frame(SHIP),
            charts: Vec::new(),
        };
        let mut out = vec![("ship".to_owned(), ship)];
        for host in HOSTS {
            let Some(net) = host.net() else {
                continue;
            };
            let slot = Rooms::slot_for(host.role());
            out.push((
                format!("{host:?}"),
                Placed {
                    id: slot,
                    host: Some(host),
                    net,
                    frame: crate::room::frame(slot),
                    charts: Vec::new(),
                },
            ));
        }
        out
    }

    /// **The far end of every space greys alike.** The class of bug this
    /// module was written against is one density for every size of
    /// room: whatever the haze is, a surface across the space it is
    /// breathed in must not vanish into it. Every space with a net — the
    /// ship and every host — keeps at least [`FAR_HAZE`] of its far
    /// corner, so the biggest station's back wall is as visible as the
    /// ship's.
    #[test]
    fn every_space_sees_its_far_end() {
        let mut report = String::new();
        for (name, placed) in spaces() {
            let (lo, hi) = placed.bounds();
            let air = Air::of(&placed);
            let far = reach(lo, hi);
            let kept = (-air.density * far).exp();
            let _ = writeln!(
                report,
                "{name}: reach {far:.1} m, density {:.3}, far end keeps {:.0}%",
                air.density,
                kept * 100.0
            );
            assert!(
                kept >= 1.0 - FAR_HAZE - 1e-3,
                "{name}'s far end is lost in its own haze:\n{report}"
            );
        }
        println!("{report}");
    }

    /// The haze is a dark thing everywhere: tinted by a place's lamps, it
    /// keeps the hull's darkness, however bright or coloured the lamps.
    #[test]
    fn haze_keeps_the_hulls_darkness() {
        let hull = palette::HULL.to_linear().luminance();
        for host in HOSTS {
            let tone = haze_tone(crate::poi::look(host).lamps).to_linear();
            assert!(
                tone.luminance() <= hull * 1.6,
                "{host:?}'s haze is brighter than the hull's: {tone:?}"
            );
        }
        assert_eq!(haze_tone(&[]), palette::HULL);
    }

    /// The box wraps: every mote lands within half a box of the eye, and
    /// one at rest stays put in the world while the eye moves less than
    /// would carry it past the box's wall.
    #[test]
    fn the_dust_wraps_round_the_eye() {
        let p = Vec3::new(3.3, 1.2, -7.9);
        for eye in [
            Vec3::ZERO,
            Vec3::new(40.0, 4.0, -60.0),
            Vec3::new(-13.0, 0.0, 9.0),
        ] {
            let local = wrap(p, eye);
            assert!(local.abs().cmple(MOTE_BOX * 0.5 + 1e-4).all());
            let again = wrap(p, eye + Vec3::X * 0.5);
            if edge_fade(local) > 0.0 && edge_fade(again) > 0.0 {
                assert!((eye + local).distance(eye + Vec3::X * 0.5 + again) < 1e-3);
            }
        }
        assert!((edge_fade(Vec3::ZERO) - 1.0).abs() < f32::EPSILON);
        assert!(edge_fade(MOTE_BOX * 0.5).abs() < f32::EPSILON);
    }
}
