//! **No hole in the wall, nor in the deckhead.** The floor's own law
//! (`holes.rs`) has a sibling one plane over: a look that hides the
//! derived whitebox (`Look::hides_shell`) promises to draw every chart a
//! body can see, and a wall chart is a face the body bumps into and the
//! crew looks at from a step away. A patch of it with no mesh over it is
//! a window onto the void nobody glazed: a missing plate beside a
//! doorway, a header left off over an arch, a deckhead tiled up to its
//! own storey and not the next.
//!
//! So every wall and ceiling chart of every such host is sampled on a
//! grid, and every sample that lies inside (or within a plate's depth of)
//! no prop's measured box is listed: a kit plate, a counter's face, a
//! rock, a curtain all cover. The ship berthed alongside counts, so an
//! airlock collar that covers the mouth's own flanks covers them.
//!
//! A listing and not a law: glass is a chart with nothing drawn on it on
//! purpose (a shop front, a great window, a curtained bay whose drapes
//! are a switch's), and so is an invisible wall round a pump island or
//! a trellis of hung herbs. What is left after those is a hole. It found
//! the strips either side of the Hermitage's airlock, where the tunnel's
//! rock stopped short of the frame and the ship's own hull showed.

// Plan arithmetic reads as `start + i * step`; fused forms would hide it.
#![allow(clippy::suboptimal_flops)]

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{Net, Plane, Rooms};

use crate::look::Look;
use crate::prop::Prop;
use crate::room::chart_frame;

/// The sampling pitch, metres.
const PITCH: f32 = 0.1;
/// How far in from a chart's edges the samples start, so a plate that
/// meets the chart's edge exactly still covers its last row and a
/// neighbour's plate standing proud of the corner is not asked to.
const INSET: f32 = 0.06;
/// How far off the chart's plane a box may stand and still be its
/// surface: a plate set back in its frame, a panel hung proud of it.
const DEPTH: f32 = 0.2;

/// One sampled face: its corner and its two edges in the world.
struct Face {
    corner: Vec3,
    across: Vec3,
    down: Vec3,
    name: String,
}

fn faces(net: &Net, frame: &Transform) -> Vec<Face> {
    net.charts
        .iter()
        .enumerate()
        .filter(|(_, chart)| chart.plane != Plane::Floor)
        .map(|(i, chart)| {
            let (corner, across, down) = chart_frame(frame, chart);
            Face {
                corner,
                across,
                down,
                name: format!("{:?} chart {i}", chart.plane),
            }
        })
        .collect()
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

/// A line per face with samples no box among `props` covers.
fn bare(name: &str, faces: &[Face], props: &[Prop]) -> Vec<String> {
    let boxes: Vec<(Vec3, Vec3)> = props.iter().filter_map(Prop::extent).collect();
    let mut out = Vec::new();
    for face in faces {
        let normal = face.across.cross(face.down).normalize_or_zero().abs();
        let pad = normal * DEPTH;
        let (wide, tall) = (face.across.length(), face.down.length());
        let (du, dv) = (face.across / wide, face.down / tall);
        let (iw, ih) = (wide - 2.0 * INSET, tall - 2.0 * INSET);
        if iw <= 0.0 || ih <= 0.0 {
            continue;
        }
        let lo = face.corner.min(face.corner + face.across + face.down) - pad;
        let hi = face.corner.max(face.corner + face.across + face.down) + pad;
        let near: Vec<(Vec3, Vec3)> = boxes
            .iter()
            .filter(|(blo, bhi)| blo.cmple(hi).all() && bhi.cmpge(lo).all())
            .map(|(blo, bhi)| (*blo - pad, *bhi + pad))
            .collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (nu, nv) = (
            (iw / PITCH).ceil() as u32 + 1,
            (ih / PITCH).ceil() as u32 + 1,
        );
        let mut missed = 0_usize;
        let (mut miss_lo, mut miss_hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for i in 0..nu {
            for j in 0..nv {
                #[allow(clippy::cast_precision_loss)]
                let (a, b) = (
                    (INSET + i as f32 * PITCH).min(wide - INSET),
                    (INSET + j as f32 * PITCH).min(tall - INSET),
                );
                let p = face.corner + du * a + dv * b;
                if !near
                    .iter()
                    .any(|(blo, bhi)| p.cmpge(*blo).all() && p.cmple(*bhi).all())
                {
                    missed += 1;
                    miss_lo = miss_lo.min(p);
                    miss_hi = miss_hi.max(p);
                }
            }
        }
        if missed > 0 {
            out.push(format!(
                "{name}: {}: {missed} bare samples over x {:.2}..{:.2}, y {:.2}..{:.2}, z {:.2}..{:.2}",
                face.name, miss_lo.x, miss_hi.x, miss_lo.y, miss_hi.y, miss_lo.z, miss_hi.z
            ));
        }
    }
    out
}

/// Every host that draws its own shell, berthed at its slot with the ship
/// beside it: `(name, faces, props)`, in the host's frame.
fn scenes() -> Vec<(String, Vec<Face>, Vec<Prop>)> {
    let ship: &Look = crate::ship::look();
    let mut out = Vec::new();
    for host in HOSTS {
        let look = crate::poi::look(host);
        let Some(net) = host.net() else {
            continue;
        };
        if !look.hides_shell {
            continue;
        }
        // In the host's own frame, so a line reads in its look's metres.
        let frame = crate::room::frame(Rooms::slot_for(host.role()));
        let back = Transform::from_matrix(frame.to_matrix().inverse());
        let props = look
            .props
            .iter()
            .copied()
            .chain(ship.props.iter().map(|p| into(&back, p)))
            .collect();
        out.push((format!("{host:?}"), faces(net, &Transform::IDENTITY), props));
    }
    out
}

/// The listing: every bare patch of wall and deckhead, in each host's
/// own frame (`cargo test -p cabin walls -- --ignored
/// --nocapture`).
#[test]
#[ignore = "a listing, not a law"]
fn listing() {
    for (name, faces, props) in scenes() {
        for line in bare(&name, &faces, &props) {
            println!("{line}");
        }
    }
}
