//! Shared light-emitting material helpers: phosphor readings, enamel
//! badges, lamp glass. The 2D console's two material families translate
//! to 3D as *lit metal* ([`crate::rig::Skin`]) versus *emissives* (here).
//!
//! Anything that changes brightness per frame needs its own material
//! instance — bevy materials are shared assets, and mutating a shared
//! handle would light every lamp on the ship at once.

use bevy::prelude::*;

use crate::palette;

/// A phosphor mark: near-black surface, colored glow. `glow` is emissive
/// intensity — 1.0 reads as a lit indicator, 4.0+ blooms.
pub fn phosphor(
    materials: &mut Assets<StandardMaterial>,
    color: Color,
    glow: f32,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: palette::SHADOW,
        emissive: color.to_linear() * glow,
        perceptual_roughness: 0.85,
        metallic: 0.0,
        ..default()
    })
}

/// Painted enamel: a full-color lit surface, for badges and identity
/// marks that are metal, not screens.
pub fn enamel(materials: &mut Assets<StandardMaterial>, color: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.7,
        metallic: 0.05,
        ..default()
    })
}

/// Etched hardware markings: enamel with a faint self-glow, the
/// lights-out floor — icons and instrument markings must stay legible
/// on technicality when every lamp aboard is gone (the lamps are
/// cargo). Dim enough to vanish under any real light.
pub fn etched(materials: &mut Assets<StandardMaterial>, color: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.7,
        metallic: 0.05,
        emissive: color.to_linear() * 0.35,
        ..default()
    })
}

/// **The long loop every decoration's clock is folded into**, seconds:
/// 1300 turns of a radian-a-second wheel, a little over two and a quarter
/// hours.
///
/// The game is built to be left running — launch it in the morning and
/// let the ship fly — and every breathing lamp, tube sweep and twinkle
/// used to read the clock since launch as an `f32`. An `f32` second
/// spends its precision as it grows: nine hours in it is a quarter of a
/// sixty-hertz frame coarse, eighteen hours in half of one, and every
/// animation aboard steps unevenly from frame to frame, a judder that
/// grows with the session. Folded into this loop the clock is never
/// coarser than a thousandth of a second.
///
/// The fold is a step back in time, once a loop, and it is chosen so most
/// of the steps land nowhere: every rate written to the hundredth of a
/// radian a second (`breathe(t, 2.2, …)`, `t * 0.35`) turns a whole number
/// of times in it, so its sine comes out of the fold exactly where it went
/// in. Anything else jumps its phase once every two hours and a quarter,
/// which nobody sees on a lamp and everybody sees in a juddering one.
pub const LOOP: f64 = std::f64::consts::TAU * 1300.0;

/// The decorations' clock: the game clock's seconds, folded into [`LOOP`].
/// Read this, never `Time::elapsed_secs`, for anything that loops.
#[must_use]
pub fn seconds(time: &Time) -> f32 {
    #[allow(clippy::cast_possible_truncation)] // folded under LOOP first
    let t = (time.elapsed_secs_f64() % LOOP) as f32;
    t
}

/// The calm sine loop every decoration breathes with; returns `0..=1`.
#[must_use]
pub fn breathe(t: f32, freq: f32, phase: f32) -> f32 {
    t.mul_add(freq, phase).sin().mul_add(0.5, 0.5)
}

/// A lamp's glass-and-glow, written into its own material each frame:
/// `level` 0 is dark glass, 1 is fully lit.
pub fn set_lamp(material: &mut StandardMaterial, color: Color, level: f32) {
    let level = level.clamp(0.0, 1.0);
    material.base_color = palette::GLASS;
    material.emissive = color.to_linear() * (level * 6.0);
}

/// How hard a bought fitting's lit faces burn at full level: the
/// emissive factor over the pack's own emissive atlas, which is black
/// everywhere the pack meant no light and the lamp's colour where it
/// did. The same order as a whitebox bulb's glass at full wake, so the
/// two lamps bloom alike; the hue stays the pack's, because repainting
/// a bought material is throwing away the thing that was bought.
const FITTING_GLOW: f32 = 6.0;

/// A bought lamp's glass, written into its own material each frame the
/// way [`set_lamp`] writes a whitebox bulb's: `level` 0 is the fitting
/// unlit, 1 is every face the pack lit burning. Only the emissive is
/// touched — the body keeps its atlas, and the atlas's black masks the
/// level to exactly the faces meant to glow.
pub fn set_fitting(material: &mut StandardMaterial, level: f32) {
    let level = level.clamp(0.0, 1.0);
    material.emissive = LinearRgba::WHITE * (level * FITTING_GLOW);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A long session animates as smoothly as a fresh one.** A day and
    /// a half in, a frame's step on the decorations' clock is still a
    /// frame's step to within a hair — it was half a frame out either way
    /// on the bare `f32` clock — and a breathing lamp's sine comes out of
    /// the fold where it went in.
    #[test]
    fn a_long_session_keeps_its_frames_even() {
        let step = std::time::Duration::from_nanos(16_666_667);
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_hours(36));
        let mut last = seconds(&time);
        for _ in 0..600 {
            time.advance_by(step);
            let now = seconds(&time);
            let took = (now - last).rem_euclid(LOOP as f32);
            assert!(
                (took - step.as_secs_f32()).abs() < 0.001,
                "a frame took {took} s on the decorations' clock"
            );
            last = now;
        }
        // Across the fold: the last instant before it and the first after
        // breathe alike for a two-decimal rate.
        let before = (LOOP - 1e-4) as f32;
        let after = 1e-4_f32;
        assert!((breathe(before, 2.2, 0.0) - breathe(after, 2.2, 0.0)).abs() < 0.01);
    }
}
