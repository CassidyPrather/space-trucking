//! **Walked, not just walkable.** The envelope (`room::Envelope`) says
//! where a body may stand and what it bumps into; this walks it. From the
//! mouth of every host, berthed beside the ship, a body is stepped across
//! the ground on a grid by the envelope's own `step`, and what it reaches
//! is held to three laws:
//!
//! 1. **Nowhere is sealed off**: every floor chart and every walk has
//!    some patch a body walks onto from the mouth. Furniture that stands
//!    across a doorway or a stair's foot would cut a room off.
//! 2. **Everything there is to touch is in reach**: every fixture, every
//!    cell of stock and every cell of offer is within the crosshair's
//!    reach (`rig::REACH`) of somewhere a body stands. A counter drawn in
//!    front of a shelf leaves the goods on it where nobody can take them.
//!
//! And a third, listed rather than enforced, because it is the envelope's
//! own design and not any one host's slip: **where a body stands inside
//! the furniture**. The envelope bumps into wall charts and nothing else,
//! so a body walks through every counter, sofa, stall and supercomputer a
//! host stands on its floor, and the screen fills with the inside of the
//! mesh. The listing (`cargo test -p cabin reach::inside -- --ignored
//! --nocapture`) names every one; [`obstacles`] is the set of boxes that
//! would make the envelope bump into them, and putting their sides into
//! `Envelope::walls` is the fix, once the hosts whose shelves stand
//! behind their own stalls (law 2 then fails for them) are re-laid.

// Plan arithmetic reads as `start + i * step`; fused forms would hide it.
#![allow(clippy::suboptimal_flops)]

use std::collections::{HashSet, VecDeque};

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{Plane, Rooms, Tile};

use crate::rig::{EYE_HEIGHT, REACH};
use crate::room::{Envelope, HEAD, Placed, chart_frame, world};

/// How thin a prop's box may be, top to bottom, and still be no
/// obstacle: a deck tile, a rug, a ceiling panel, a decal.
const SLAB: f32 = 0.05;

/// **The boxes a body would bump into in a host**: every standing
/// prop's measured box, in the world, but a deck tile's or a rug's (no
/// height), a stair's (it is climbed) and a doorway's dressing (an arch
/// or a frame, whose box spans the way through).
fn obstacles(placed: &Placed) -> Vec<(Vec3, Vec3)> {
    let Some(host) = placed.host else {
        return Vec::new();
    };
    if placed.is_scenery() {
        return Vec::new();
    }
    let ramps: Vec<(Vec2, Vec2)> = placed
        .net
        .walks
        .iter()
        .filter(|walk| walk.rise.is_some())
        .map(|walk| {
            let lo = world(&placed.frame, walk.lo.map(i64::from));
            let hi = world(&placed.frame, walk.hi.map(i64::from));
            (lo.xz().min(hi.xz()), lo.xz().max(hi.xz()))
        })
        .collect();
    let doors = doorways(placed);
    crate::poi::look(host)
        .props
        .iter()
        .filter_map(|prop| world_box(&placed.frame, prop))
        .filter(|(lo, hi)| hi.y - lo.y > SLAB)
        .filter(|(lo, hi)| {
            let (lo, hi) = (lo.xz(), hi.xz());
            !ramps
                .iter()
                .any(|(rlo, rhi)| lo.cmplt(*rhi).all() && hi.cmpgt(*rlo).all())
        })
        .filter(|(lo, hi)| {
            // Spanning a doorway: its box, grown a little across the
            // door's line, holds the doorway's middle.
            !doors.iter().any(|(a, b)| {
                let mid = (*a + *b) * 0.5;
                let grow = if (a.x - b.x).abs() > (a.y - b.y).abs() {
                    Vec2::new(0.0, DOOR_NEAR)
                } else {
                    Vec2::new(DOOR_NEAR, 0.0)
                };
                mid.cmpge(lo.xz() - grow).all() && mid.cmple(hi.xz() + grow).all()
            })
        })
        .collect()
}

/// How near a doorway a prop's box may come and still be furniture: an
/// arch over a way in, a frame round it, a curtain drawn back from it,
/// is the doorway's dressing, and its box spans the way through.
const DOOR_NEAR: f32 = 0.3;

/// The widest gap between two wall charts in one line that is a doorway
/// and not two walls that happen to line up.
const DOOR_WIDE: f32 = 6.0;

/// One line wall charts may stand in: along x or z, where across, at
/// which deck, facing which way (all in centimetres or tenths).
type Line = (bool, i32, i32, i32);

/// **Every doorway of a space**, in plan: the gaps between wall charts
/// that stand in one line (one plane, one deck, facing one way), the
/// mouth among them. A prop's box near one is a frame, not a wall.
fn doorways(placed: &Placed) -> Vec<(Vec2, Vec2)> {
    let mut lines: Vec<(Line, Vec<(f32, f32)>)> = Vec::new();
    for chart in placed.net.charts.iter().filter(|c| c.plane == Plane::Wall) {
        let (corner, u, v) = chart_frame(&placed.frame, chart);
        let (a, b) = ((corner + v).xz(), (corner + v + u).xz());
        let along_x = (b.x - a.x).abs() > (b.y - a.y).abs();
        let inward = u.cross(v).normalize_or_zero();
        #[allow(clippy::cast_possible_truncation)]
        let key = (
            along_x,
            ((if along_x { a.y } else { a.x }) * 100.0).round() as i32,
            ((corner + v).y * 100.0).round() as i32,
            ((inward.x + inward.z * 2.0) * 10.0).round() as i32,
        );
        let span = if along_x {
            (a.x.min(b.x), a.x.max(b.x))
        } else {
            (a.y.min(b.y), a.y.max(b.y))
        };
        match lines.iter_mut().find(|(k, _)| *k == key) {
            Some((_, spans)) => spans.push(span),
            None => lines.push((key, vec![span])),
        }
    }
    let mut out = Vec::new();
    for ((along_x, at, _, _), mut spans) in lines {
        spans.sort_by(|p, q| p.0.total_cmp(&q.0));
        #[allow(clippy::cast_precision_loss)]
        let at = at as f32 / 100.0;
        for pair in spans.windows(2) {
            let (end, start) = (pair[0].1, pair[1].0);
            if start - end > 0.01 && start - end < DOOR_WIDE {
                out.push(if along_x {
                    (Vec2::new(end, at), Vec2::new(start, at))
                } else {
                    (Vec2::new(at, end), Vec2::new(at, start))
                });
            }
        }
    }
    out
}

/// `prop`'s measured box in the world, its space standing at `frame`.
fn world_box(frame: &Transform, prop: &crate::prop::Prop) -> Option<(Vec3, Vec3)> {
    let (mid, half) = crate::prop::bounds(prop.asset)?;
    let pose = frame.mul_transform(prop.transform());
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for corner in 0..8 {
        let sign = Vec3::new(
            if corner & 1 == 0 { -1.0 } else { 1.0 },
            if corner & 2 == 0 { -1.0 } else { 1.0 },
            if corner & 4 == 0 { -1.0 } else { 1.0 },
        );
        let p = pose.transform_point(mid + half * sign);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    Some((lo, hi))
}

/// The walking grid's pitch, metres.
const PITCH: f32 = 0.2;
/// How far inside a box a stance must be before it counts: a body's edge
/// may brush a prop's measured corner.
const BRUSH: f32 = 0.02;

/// Every eye position a body walks to from `mouth`, on the grid.
fn walked(envelope: &Envelope, mouth: Vec3) -> Vec<Vec3> {
    #[allow(clippy::cast_possible_truncation)]
    let key = |p: Vec3| {
        (
            (p.x / PITCH).round() as i32,
            (p.z / PITCH).round() as i32,
            (p.y * 10.0).round() as i32,
        )
    };
    let start = envelope.step(mouth, mouth, EYE_HEIGHT);
    let mut seen = HashSet::from([key(start)]);
    let mut queue = VecDeque::from([start]);
    let mut out = Vec::new();
    while let Some(at) = queue.pop_front() {
        out.push(at);
        for d in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let want = at + d * PITCH;
            let to = envelope.step(at, want, EYE_HEIGHT);
            if to.xz().distance(want.xz()) > 0.01 {
                continue;
            }
            // Back onto the grid, so a long walk does not drift.
            let snapped = Vec3::new(
                (to.x / PITCH).round() * PITCH,
                to.y,
                (to.z / PITCH).round() * PITCH,
            );
            if seen.insert(key(snapped)) {
                queue.push_back(snapped);
            }
        }
    }
    out
}

/// What each host breaks, as lines in its own frame, berthed at its slot
/// beside the ship: the two laws', and where a body stands inside the
/// furniture.
#[allow(clippy::too_many_lines)] // two laws and a listing, read top to bottom
fn breaches() -> (Vec<String>, Vec<String>) {
    let mut out = Vec::new();
    let mut inside_out = Vec::new();
    for host in HOSTS {
        if host.net().is_none() {
            continue;
        }
        let mut rooms = Rooms::new();
        let id = rooms.dock(host).expect("the host docks");
        let plan: Vec<Placed> = [space_trucking::sim::SHIP, id]
            .into_iter()
            .filter_map(|i| Placed::of(&rooms, i))
            .collect();
        let envelope = Envelope::of(&plan);
        let placed = plan.iter().find(|p| p.id == id).expect("placed");
        let (frame, net) = (placed.frame, placed.net);
        let mouth = frame.transform_point(Vec3::new(0.0, EYE_HEIGHT, -0.3));
        let stances: Vec<Vec3> = walked(&envelope, mouth)
            .into_iter()
            .filter(|p| envelope.room_at(*p) == Some(id))
            .collect();
        let name = format!("{host:?}");
        let back = frame.to_matrix().inverse();
        let local = |p: Vec3| back.transform_point3(p);

        // 1. Every patch of ground is walked onto (but a shelf's top, a
        // chart that leans to one kind of goods: the pump's gondola and
        // oil bench are decks a body walks round, not over).
        let shelves: Vec<(Vec2, Vec2)> = net
            .charts
            .iter()
            .filter(|chart| chart.plane == Plane::Floor && chart.lean.is_some())
            .map(|chart| {
                let (corner, across, down) = chart_frame(&frame, chart);
                let far = corner + across + down;
                (corner.xz().min(far.xz()), corner.xz().max(far.xz()))
            })
            .collect();
        for ground in envelope.ground.iter().filter(|g| g.room == id) {
            if shelves
                .iter()
                .any(|(lo, hi)| lo.distance(ground.lo) < 0.01 && hi.distance(ground.hi) < 0.01)
            {
                continue;
            }
            let on = stances.iter().any(|p| {
                let q = p.xz();
                q.cmpge(ground.lo - Vec2::splat(0.05)).all()
                    && q.cmple(ground.hi + Vec2::splat(0.05)).all()
                    && (p.y - EYE_HEIGHT - ground.height(q)).abs() < 0.2
            });
            if !on {
                let (a, b) = (
                    local(Vec3::new(ground.lo.x, ground.y0, ground.lo.y)),
                    local(Vec3::new(ground.hi.x, ground.y0, ground.hi.y)),
                );
                out.push(format!(
                    "{name}: the ground over x {:.2}..{:.2}, z {:.2}..{:.2} at y {:.2} is never walked onto",
                    a.x.min(b.x),
                    a.x.max(b.x),
                    a.z.min(b.z),
                    a.z.max(b.z),
                    a.y
                ));
            }
        }

        // 2. Everything to touch is in reach.
        let within = |p: Vec3| stances.iter().any(|eye| eye.distance(p) <= REACH);
        let cell = |chart: usize, x: f32, y: f32| {
            let chart = &net.charts[chart];
            let (corner, across, down) = chart_frame(&frame, chart);
            corner + across * (x / f32::from(chart.w)) + down * (y / f32::from(chart.h))
        };
        for fixture in net.fixtures {
            let r = fixture.at;
            let at = cell(
                usize::from(fixture.chart),
                f32::from(r.x) + f32::from(r.w) * 0.5,
                f32::from(r.y) + f32::from(r.h) * 0.5,
            );
            if !within(at) {
                let l = local(at);
                out.push(format!(
                    "{name}: the {:?} at ({:.2}, {:.2}, {:.2}) is out of reach",
                    fixture.verb, l.x, l.y, l.z
                ));
            }
        }
        for (i, chart) in net.charts.iter().enumerate() {
            for paint in chart.paint {
                if !matches!(paint.tile, Tile::Stock | Tile::Offer) {
                    continue;
                }
                let r = paint.at;
                let mut missed = 0;
                let mut first = None;
                for x in r.x..r.x + r.w {
                    for y in r.y..r.y + r.h {
                        let at = cell(i, f32::from(x) + 0.5, f32::from(y) + 0.5);
                        if !within(at) {
                            missed += 1;
                            first.get_or_insert(at);
                        }
                    }
                }
                if let Some(at) = first {
                    let l = local(at);
                    out.push(format!(
                        "{name}: {missed} {:?} cells of {:?} chart {i} out of reach, first at ({:.2}, {:.2}, {:.2})",
                        paint.tile, chart.plane, l.x, l.y, l.z
                    ));
                }
            }
        }

        // And where a body stands inside the furniture.
        for (lo, hi) in obstacles(placed) {
            let inside = stances.iter().find(|eye| {
                let feet = eye.y - EYE_HEIGHT;
                eye.x > lo.x + BRUSH
                    && eye.x < hi.x - BRUSH
                    && eye.z > lo.z + BRUSH
                    && eye.z < hi.z - BRUSH
                    && hi.y > feet + 0.25
                    && lo.y < feet + HEAD
            });
            if let Some(eye) = inside {
                let (l, a, b) = (local(*eye), local(lo), local(hi));
                inside_out.push(format!(
                    "{name}: a body stands at ({:.2}, {:.2}) inside the box x {:.2}..{:.2}, z {:.2}..{:.2}",
                    l.x,
                    l.z,
                    a.x.min(b.x),
                    a.x.max(b.x),
                    a.z.min(b.z),
                    a.z.max(b.z)
                ));
            }
        }
    }
    (out, inside_out)
}

/// **Every host is walked from its mouth, and nothing in it is sealed
/// off or out of reach.**
#[test]
fn every_host_is_walked_end_to_end() {
    let (found, _) = breaches();
    assert!(
        found.is_empty(),
        "{} breaches:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The listing: every piece of furniture a body walks into and stands
/// inside, one line a piece.
#[test]
#[ignore = "a listing, not a law"]
fn inside() {
    let (_, inside) = breaches();
    for line in &inside {
        println!("{line}");
    }
    println!("{} pieces of furniture stood inside", inside.len());
}
