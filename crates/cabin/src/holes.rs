//! **No hole in the floor.** Every look that hides the derived whitebox
//! (`Look::hides_shell`) promises to draw the ground itself, and the sim
//! says where the ground is: every floor chart, and every flat walk (the
//! thresholds and gangways a body crosses that no cargo stands on). A
//! patch of that ground with no mesh over it is a slot into the void: a
//! black strip under a doorway, a missing tile at a stair foot, seen
//! from wherever the crew can stand.
//!
//! So the ground of every space is sampled on a fine grid, and every
//! sample must lie under (or inside) some prop's measured box whose top
//! comes up to the ground: a deck tile, a rug, a counter's plinth, the
//! foot of a wall. Ramps are left out: a stair's own run is its tread,
//! and the stair is its own work. Where a host berths, the ship's mouth
//! and the host's are checked in one world, so a threshold either side
//! may cover it.

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{Net, Plane, Rooms};

use crate::look::Look;
use crate::prop::Prop;
use crate::room::{chart_frame, metres};

/// The sampling pitch, metres: finer than any gap worth seeing.
const PITCH: f32 = 0.05;
/// How far in from a patch's edges the samples start: a hair, so a
/// tile that meets the chart's edge exactly still covers its last row.
const INSET: f32 = 0.04;
/// How far under the ground a box's top may sit and still cover it: a
/// sunk tile is a step, not a hole, and the deck under a run of loose
/// boards is what their gaps show.
const SUNK: f32 = 0.12;

/// One flat patch of ground: its corners in plan and its height.
struct Patch {
    lo: Vec2,
    hi: Vec2,
    y: f32,
    name: String,
}

/// The flat ground of `net`, moved into the world by `frame`.
fn ground(net: &Net, frame: &Transform) -> Vec<Patch> {
    let mut out = Vec::new();
    for (i, chart) in net.charts.iter().enumerate() {
        if chart.plane != Plane::Floor {
            continue;
        }
        let (corner, across, down) = chart_frame(frame, chart);
        let far = corner + across + down;
        out.push(Patch {
            lo: corner.xz().min(far.xz()),
            hi: corner.xz().max(far.xz()),
            y: corner.y,
            name: format!("floor chart {i}"),
        });
    }
    for (i, walk) in net.walks.iter().enumerate() {
        if walk.rise.is_some() {
            continue;
        }
        let v = |p: [i32; 3]| {
            frame.transform_point(Vec3::new(
                metres(i64::from(p[0])),
                metres(i64::from(p[1])),
                metres(i64::from(p[2])),
            ))
        };
        let (a, b) = (v(walk.lo), v(walk.hi));
        out.push(Patch {
            lo: a.xz().min(b.xz()),
            hi: a.xz().max(b.xz()),
            y: a.y.min(b.y),
            name: format!("walk {i}"),
        });
    }
    out
}

/// `prop` moved into the world by `frame` (a turn about +Y and a shift).
fn into(frame: &Transform, prop: &Prop) -> Prop {
    let (axis, angle) = frame.rotation.to_axis_angle();
    Prop {
        at: frame.transform_point(prop.at),
        yaw: angle.mul_add(axis.y.signum(), prop.yaw),
        ..*prop
    }
}

/// A line per patch of `ground` with samples no box among `props`
/// covers: how many, and the plan box they fill.
fn holes(name: &str, ground: &[Patch], props: &[Prop]) -> Vec<String> {
    let boxes: Vec<(Vec3, Vec3)> = props.iter().filter_map(Prop::extent).collect();
    let mut out = Vec::new();
    for patch in ground {
        let size = patch.hi - patch.lo - Vec2::splat(2.0 * INSET);
        if size.min_element() <= 0.0 {
            continue;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = (size / PITCH).ceil().as_uvec2() + UVec2::ONE;
        let near: Vec<&(Vec3, Vec3)> = boxes
            .iter()
            .filter(|(lo, hi)| {
                lo.x <= patch.hi.x
                    && hi.x >= patch.lo.x
                    && lo.z <= patch.hi.y
                    && hi.z >= patch.lo.y
                    && hi.y >= patch.y - SUNK
                    && lo.y <= patch.y + SUNK
            })
            .collect();
        let mut missed = 0_usize;
        let (mut miss_lo, mut miss_hi) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for i in 0..steps.x {
            for j in 0..steps.y {
                #[allow(clippy::cast_precision_loss)]
                let p = patch.lo
                    + Vec2::splat(INSET)
                    + (Vec2::new(i as f32, j as f32) * PITCH).min(size);
                let covered = near
                    .iter()
                    .any(|(lo, hi)| p.cmpge(lo.xz()).all() && p.cmple(hi.xz()).all());
                if !covered {
                    missed += 1;
                    miss_lo = miss_lo.min(p);
                    miss_hi = miss_hi.max(p);
                }
            }
        }
        if missed > 0 {
            out.push(format!(
                "{name}: {} at y {:.2}: {missed} bare samples over x {:.2}..{:.2}, z {:.2}..{:.2}",
                patch.name, patch.y, miss_lo.x, miss_hi.x, miss_lo.y, miss_hi.y
            ));
        }
    }
    out
}

/// Every space that draws its own ground, and where a host berths, the
/// ship and the host together: `(name, ground, props)`, in the world.
fn scenes() -> Vec<(String, Vec<Patch>, Vec<Prop>)> {
    let ship_net = space_trucking::sim::hosts::ship();
    let ship: &Look = crate::ship::look();
    let mut out = vec![(
        "ship".to_owned(),
        ground(ship_net, &Transform::IDENTITY),
        ship.props.to_vec(),
    )];
    for host in HOSTS {
        let look = crate::poi::look(host);
        let Some(net) = host.net() else {
            continue;
        };
        if !look.hides_shell {
            continue;
        }
        let frame = crate::room::frame(Rooms::slot_for(host.role()));
        let mut patches = ground(net, &frame);
        patches.extend(ground(ship_net, &Transform::IDENTITY));
        let props = ship
            .props
            .iter()
            .copied()
            .chain(look.props.iter().map(|p| into(&frame, p)))
            .collect();
        out.push((format!("ship+{host:?}"), patches, props));
    }
    out
}

/// **Every patch of ground the sim lets a body stand on is drawn.**
#[test]
fn no_ground_is_bare() {
    let found: Vec<String> = scenes()
        .iter()
        .flat_map(|(name, ground, props)| holes(name, ground, props))
        .collect();
    assert!(
        found.is_empty(),
        "{} patches of ground have no floor drawn over them:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[test]
fn a_bare_threshold_is_caught() {
    let patch = Patch {
        lo: Vec2::new(0.0, 0.0),
        hi: Vec2::new(2.5, 2.5),
        y: 0.0,
        name: "floor".to_owned(),
    };
    let tile = Prop::new("sm_bld_base_floor_combined_01", Vec3::ZERO);
    assert_eq!(
        holes("t", std::slice::from_ref(&patch), &[tile]),
        Vec::<String>::new()
    );
    let half = Prop::new("sm_bld_base_floor_half_01", Vec3::ZERO);
    assert_eq!(holes("t", &[patch], &[half]).len(), 1);
}
