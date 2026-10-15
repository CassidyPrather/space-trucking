//! **Nothing hangs in the air by accident.** A crate a hand's width off
//! the deck, a lamp stood on nothing, a sign a few centimetres proud of
//! the wall it was meant to be screwed to: each looks wrong the moment
//! the eye finds it, and none of them is anything a look's author can
//! see in the numbers that put it there.
//!
//! Every look's props (the ship's and each host's, with each switch's
//! `on` and `off` sets laid over the standing props in turn) are boxed
//! by their measured bounds (`art/bounds.toml`), and the space's charts
//! (every floor, wall and deckhead the net declares) and walks are laid
//! in beside them as flat boxes. A prop **rests** when something holds
//! it: its underside on or inside something under it (a deck, a
//! table's top, a shelf's box), its side against something (a wall, a
//! post, the bench it leans on), or its top against something over it
//! (a deckhead, a beam it hangs from). A prop that rests on nothing is
//! flagged.
//!
//! The boxes are only the meshes' extremes, so the law is lenient on
//! purpose: a box that reaches into another's says nothing, since a
//! shelf's goods stand inside the shelf's box. What it catches is the
//! thing in mid-air with clear space all round it.
//!
//! It is a listing, not a law: a neon sign stood off its wall, a lamp
//! hung on a flex the box does not reach, a mirror ball on its cable all
//! rest on nothing a box can see. Read it with shots. What it found the
//! first time it ran — a mess-table pot at Mars a hand's span over the
//! table — is fixed; what is left reads as hung on purpose.

use std::fmt::Write as _;

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{Net, Plane};

use crate::look::Look;
use crate::prop::Prop;
use crate::room::{chart_frame, metres};

/// How near two boxes must come to touch, metres: a centimetre and a
/// half, the gap a modeller's pivot or a bevel leaves between two things
/// that are meant to meet.
const TOUCH: f32 = 0.015;

/// One thing a prop can rest against: an axis-aligned box in the
/// space's own frame, and what it is called in a report.
struct Body {
    lo: Vec3,
    hi: Vec3,
    name: String,
}

/// The charts and walks of `net`, as flat boxes.
fn ground(net: &Net) -> Vec<Body> {
    let mut out = Vec::new();
    for (i, chart) in net.charts.iter().enumerate() {
        let (corner, across, down) = chart_frame(&Transform::IDENTITY, chart);
        let far = corner + across + down;
        let plane = match chart.plane {
            Plane::Floor => "floor",
            Plane::Wall => "wall",
            Plane::Ceiling => "ceiling",
        };
        out.push(Body {
            lo: corner.min(far),
            hi: corner.max(far),
            name: format!("{plane} chart {i}"),
        });
    }
    for (i, walk) in net.walks.iter().enumerate() {
        let v = |p: [i32; 3]| {
            Vec3::new(
                metres(i64::from(p[0])),
                metres(i64::from(p[1])),
                metres(i64::from(p[2])),
            )
        };
        let (a, b) = (v(walk.lo), v(walk.hi));
        out.push(Body {
            lo: a.min(b),
            hi: a.max(b),
            name: format!("walk {i}"),
        });
    }
    out
}

/// How far apart two boxes stand, along each axis (zero or less where
/// they overlap on it).
fn apart(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> Vec3 {
    (a.0 - b.1).max(b.0 - a.1)
}

/// Whether box `p` is held by box `q`: `q` under it, beside it, or over
/// it, touching (or overlapping) on all three axes. A box inside another
/// — a can on a shelf, a lamp in its alcove — is held by that one, near
/// enough.
fn holds(p: (Vec3, Vec3), q: (Vec3, Vec3)) -> bool {
    apart(p, q).max_element() <= TOUCH
}

/// A line per prop in `scene` that rests on nothing among `scene` and
/// `ground`.
fn floating(name: &str, scene: &[Prop], ground: &[Body]) -> Vec<String> {
    let boxes: Vec<Option<(Vec3, Vec3)>> = scene.iter().map(Prop::extent).collect();
    let mut out = Vec::new();
    for (i, prop) in scene.iter().enumerate() {
        let Some(p) = boxes[i] else {
            continue;
        };
        let by_prop = boxes
            .iter()
            .enumerate()
            .any(|(j, q)| j != i && q.is_some_and(|q| holds(p, q)));
        let by_ground = ground.iter().any(|g| holds(p, (g.lo, g.hi)));
        if by_prop || by_ground {
            continue;
        }
        // The nearest thing under it, for the report: how far it hovers.
        let under = boxes
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != i)
            .filter_map(|(j, q)| q.map(|q| (scene[j].asset.to_owned(), q)))
            .chain(ground.iter().map(|g| (g.name.clone(), (g.lo, g.hi))))
            .filter(|(_, q)| {
                let gap = apart(p, *q);
                gap.x <= 0.0 && gap.z <= 0.0 && q.1.y <= p.0.y + TOUCH
            })
            .map(|(what, q)| (p.0.y - q.1.y, what))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let mut line = String::new();
        let _ = write!(
            line,
            "{name}: {} @ {:.3} spans {:.2}..{:.2}",
            prop.asset, prop.at, p.0, p.1
        );
        match under {
            Some((gap, what)) => {
                let _ = write!(line, ", {gap:.3} m over {what}");
            }
            None => line.push_str(", nothing under it"),
        }
        out.push(line);
    }
    out
}

/// Every set of props that stands at once in `look`.
fn scenes(look: &Look) -> Vec<Vec<Prop>> {
    let mut out = vec![look.props.to_vec()];
    for switch in look.switches {
        for set in [switch.on, switch.off] {
            if !set.is_empty() {
                out.push(look.props.iter().chain(set).copied().collect());
            }
        }
    }
    out
}

/// Every look with its net's ground, by name.
fn spaces() -> Vec<(String, &'static Look, Vec<Body>)> {
    let ship = (
        "ship".to_owned(),
        crate::ship::look(),
        ground(space_trucking::sim::hosts::ship()),
    );
    std::iter::once(ship)
        .chain(HOSTS.iter().map(|&host| {
            (
                format!("{host:?}"),
                crate::poi::look(host),
                host.net().map(ground).unwrap_or_default(),
            )
        }))
        .collect()
}

/// Every prop that rests on nothing, each once.
fn found() -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for (name, look, ground) in spaces() {
        for scene in scenes(look) {
            for line in floating(&name, &scene, &ground) {
                if seen.insert(line.clone()) {
                    out.push(line);
                }
            }
        }
    }
    out
}

/// The dev listing: `cargo test -p cabin rest -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read, not a law"]
fn hovering() {
    for line in found() {
        println!("{line}");
    }
}
