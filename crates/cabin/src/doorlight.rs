//! **A host's light stays in the host, and stays as bright.**
//!
//! There are no shadow maps (`docs/ART_DIRECTION_3D.md`, "A light is
//! sized to the room that owns it"), so a lamp's range is the only wall
//! it has, and the ship lies wholly beyond every host's mouth. A hall's
//! work lamp hung a few metres in, with the reach to light the hall's far
//! end, lit the ship's hold as far again through its flank: the pump's
//! canopy tubes put more light on the hold's deck than the ship's own
//! ceiling lamp, and the lights-out economy (`docs/BAY.md`: lamps are
//! cargo, darkness is a legal state) was paid for by whoever was docked.
//! Cutting every such lamp's range at the mouth kept the ship dark and
//! the host dark with it: Jupiter's counter went black.
//!
//! A light can be held back two ways, and each lamp gets whichever keeps
//! more of its light where the crew works in the host ([`places`]):
//!
//! - **cut**: burned all round with its range ended [`MOUTH_SPILL`] past
//!   the mouth. Nearly free for a lamp hung deep with a reach only a
//!   little long; ruinous for one by the door.
//! - **aimed**: burned as a spot of the same light, range and brightness
//!   (Bevy draws a spot as a point light masked to its cone) whose cone
//!   is all but a hemisphere, leaning into the host. Its rim is a plane
//!   through the lamp, turned about the host's width, at any tilt that
//!   leaves every surface of the ship within its reach and past
//!   [`MOUTH_SPILL`] ([`ship_points`]), docked either side, on its dark
//!   side. A lamp by the door, aimed down until its rim meets the ship's
//!   deck at the sill, lights the host's floor exactly as before. Behind
//!   its rim burns its other half, a spot aimed the other way and cut at
//!   the sill, so the wedge between the lamp and the door — the host's
//!   own mouth wall — keeps what a cut lamp gives it. The two cones meet
//!   with soft edges, so the seam along the rim is a little dimmer.
//!
//! An aimed lamp with its other half keeps at least what a cut one
//! would everywhere, so the only choice left is the tilt. What none can
//! do is give the host's mouth wall more than the cut light without
//! lighting the ship through the door.

use bevy::prelude::*;
use space_trucking::sim::room::{Chart, Net, Plane, Rect, Tile};

use crate::look::Lamp;
use crate::rig::BAY_CELL;
use crate::room::chart_frame;

/// **How far past its mouth a host's light may carry**, metres: through
/// the open airlock to its sill and a step beyond (the ship's hull stands
/// 0.625 m inside the mouth), and no farther.
pub const MOUTH_SPILL: f32 = 1.25;

/// An aimed lamp's cone: a hair under a hemisphere, since Bevy's spot
/// culling wants a cone narrower than one, and a short soft edge inside
/// that. The rim is what keeps the ship dark, so it errs inward.
pub const SPOT_OUTER: f32 = std::f32::consts::FRAC_PI_2 - 0.03;
pub const SPOT_INNER: f32 = SPOT_OUTER - 0.05;

/// **How a host lamp burns**: all round to `range`, or aimed along `aim`
/// (in the host's frame) to its own range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub range: f32,
    pub aim: Option<Vec3>,
    /// An aimed lamp's other half: the hemisphere behind its rim, burned
    /// to this range — cut at the sill — so the host's mouth wall keeps
    /// the light a cut lamp would give it and the ship still gets none.
    pub back: f32,
}

/// **The ship as a host sees it**: points over every chart of the ship,
/// a quarter metre apart and a hand in off the surface, in the frame of
/// a host docked at either flank — the mouth at the origin, the host's
/// depth to −Z — keeping only those past [`MOUTH_SPILL`].
#[must_use]
pub fn ship_points() -> &'static [Vec3] {
    static POINTS: std::sync::OnceLock<Vec<Vec3>> = std::sync::OnceLock::new();
    POINTS.get_or_init(|| {
        let mut out = Vec::new();
        for slot in [
            space_trucking::sim::room::PORT,
            space_trucking::sim::room::STARBOARD,
        ] {
            let into_host = crate::room::frame(slot).compute_affine().inverse();
            for chart in space_trucking::sim::hosts::ship().charts {
                let (corner, u, v) = chart_frame(&Transform::IDENTITY, chart);
                let inward = u.cross(v).normalize() * 0.1;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (nu, nv) = (
                    (u.length() / 0.25).ceil().max(1.0) as u32,
                    (v.length() / 0.25).ceil().max(1.0) as u32,
                );
                for i in 0..=nu {
                    for j in 0..=nv {
                        let p = corner
                            + u * (i as f32 / nu as f32)
                            + v * (j as f32 / nv as f32)
                            + inward;
                        let p = into_host.transform_point3(p);
                        if p.z > MOUTH_SPILL {
                            out.push(p);
                        }
                    }
                }
            }
        }
        out
    })
}

/// Bevy's point-light falloff (`getDistanceAttenuation` in `bevy_pbr`'s
/// `lighting.wgsl`): inverse square, windowed to nothing at `range`.
fn falloff(d: f32, range: f32) -> f32 {
    let d2 = d * d;
    let factor = d2 / (range * range);
    let smooth = factor.mul_add(-factor, 1.0).clamp(0.0, 1.0);
    smooth * smooth / d2.max(1e-4)
}

/// Bevy's spot cone (`spot_light` in `lighting.wgsl`): one inside the
/// inner angle, nothing outside the outer, squared smooth between.
fn cone(aim: Vec3, to: Vec3) -> f32 {
    let (inner, outer) = (SPOT_INNER.cos(), SPOT_OUTER.cos());
    let scale = 1.0 / (inner - outer).max(1e-4);
    let cos = aim.dot(to.normalize_or_zero());
    let attenuation = cos.mul_add(scale, -outer * scale).clamp(0.0, 1.0);
    attenuation * attenuation
}

/// **Lux `lamp` puts on `p`** (both in the host's frame) burning as
/// `fit` says, by the falloff and the cone Bevy draws with.
#[must_use]
pub fn lux(lamp: &Lamp, fit: Fit, p: Vec3) -> f32 {
    let to = p - lamp.at;
    let candela = lamp.lumens / (4.0 * std::f32::consts::PI);
    let d = to.length();
    // An aimed lamp is its two halves: its own light ahead of the rim,
    // and behind it the same light cut at the sill.
    candela
        * fit.aim.map_or_else(
            || falloff(d, fit.range),
            |aim| {
                falloff(d, fit.back).mul_add(cone(-aim, to), falloff(d, fit.range) * cone(aim, to))
            },
        )
}

/// The lamp as its author wrote it: all round, its own range.
#[must_use]
pub const fn all_round(lamp: &Lamp) -> Fit {
    Fit {
        range: lamp.range,
        aim: None,
        back: 0.0,
    }
}

/// **Where the crew works in a host**, in its frame: the middle of every
/// painted offer and stock rect and of every fixture, a hand in off its
/// chart, and the deck just inside the mouth.
#[must_use]
pub fn places(net: &Net) -> Vec<(String, Vec3)> {
    let mid = |chart: &Chart, at: Rect| {
        let (corner, u, v) = chart_frame(&Transform::IDENTITY, chart);
        let inward = u.cross(v).normalize();
        let lift = if chart.plane == Plane::Floor {
            0.05
        } else {
            0.1
        };
        corner
            + u.normalize() * (f32::from(at.w).mul_add(0.5, f32::from(at.x)) * BAY_CELL)
            + v.normalize() * (f32::from(at.h).mul_add(0.5, f32::from(at.y)) * BAY_CELL)
            + inward * lift
    };
    let mut out = vec![(
        "the deck inside the mouth".to_owned(),
        Vec3::new(0.0, 0.05, -1.0),
    )];
    for (i, chart) in net.charts.iter().enumerate() {
        let whole = Rect::new(0, 0, chart.w, chart.h);
        let rects = std::iter::once((whole, chart.base))
            .chain(chart.paint.iter().map(|paint| (paint.at, paint.tile)));
        for (at, tile) in rects {
            if matches!(tile, Tile::Offer | Tile::Stock) {
                out.push((format!("{tile:?} on chart {i}"), mid(chart, at)));
            }
        }
    }
    for fixture in net.fixtures {
        out.push((
            format!("the {:?} fixture", fixture.verb),
            mid(net.chart(fixture.chart), fixture.at),
        ));
    }
    out
}

/// Whether a place stands on the host's own mouth wall, which no fit can
/// light from behind without lighting the ship through the door.
#[must_use]
pub fn on_the_mouth(p: Vec3) -> bool {
    p.z > -0.25
}

/// **How `lamp` burns in a host whose crew works at `places`**: all round
/// where its sphere stops short of [`MOUTH_SPILL`]; otherwise the cut or
/// the aim, of every tilt that keeps the ship dark, that keeps the most
/// of its light at those places (each counted as the share of its own
/// light it keeps, so a dim corner weighs as much as a bright counter).
#[must_use]
pub fn fit(lamp: &Lamp, places: &[Vec3]) -> Fit {
    let whole = all_round(lamp);
    let ahead = MOUTH_SPILL - lamp.at.z;
    if lamp.range <= ahead {
        return whole;
    }
    let cut = Fit {
        range: ahead.max(0.0),
        aim: None,
        back: 0.0,
    };
    // The ship within the lamp's reach, seen from the lamp: a rim with
    // all of it on its dark side lights none of the ship.
    let ship: Vec<Vec3> = ship_points()
        .iter()
        .map(|p| *p - lamp.at)
        .filter(|to| to.length() < lamp.range)
        .collect();
    let aimed = (-88..=88).map(|degrees| {
        let tilt = (degrees as f32).to_radians();
        Fit {
            range: lamp.range,
            aim: Some(Vec3::new(0.0, -tilt.sin(), -tilt.cos())),
            back: ahead.max(0.0),
        }
    });
    let dark = |fit: &Fit| {
        fit.aim
            .is_none_or(|aim| ship.iter().all(|to| aim.dot(*to) <= 0.0))
    };
    let kept = |fit: &Fit| -> f32 {
        places
            .iter()
            .filter(|p| !on_the_mouth(**p))
            .map(|p| {
                let had = lux(lamp, whole, *p);
                if had > 1e-3 {
                    (lux(lamp, *fit, *p) / had).min(1.0)
                } else {
                    1.0
                }
            })
            .sum()
    };
    std::iter::once(cut)
        .chain(aimed.filter(dark))
        .map(|fit| (kept(&fit), fit))
        .fold((f32::NEG_INFINITY, cut), |best, next| {
            if next.0 > best.0 + 1e-4 { next } else { best }
        })
        .1
}
