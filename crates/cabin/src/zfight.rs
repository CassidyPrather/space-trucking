//! **Z-fighting, found by arithmetic.** Two surfaces in one plane, facing
//! the same way and overlapping, flicker as the eye moves: whichever the
//! depth buffer happens to round nearer wins, pixel by pixel. A rug laid
//! twice, a poster sunk flush into the wall it hangs on, two wall tiles
//! that overrun each other.
//!
//! Every look's props (the ship's and each host's, with each switch's
//! `on` and `off` sets laid over the standing props in turn) are boxed by
//! their measured bounds (`art/bounds.toml`) and turned into place, and
//! every face of every box is compared with every other's. A pair is
//! flagged when two faces look the same way, lie within [`EPS`] of one
//! plane, overlap by more than [`MIN_AREA`], and at least one of the two
//! boxes is a sheet along that normal ([`SHEET`] thick or less: a rug, a
//! decal, a panel). A box's face is only the extreme of its mesh, so two
//! bulky boxes sharing a plane (a chair pushed under a desk, both feet on
//! the deck) say nothing; a sheet's face *is* its mesh, so a sheet in a
//! plane another face shares is the failure.

use std::fmt::Write as _;

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;

use crate::look::Look;
use crate::prop::{Prop, bounds};

/// How near two parallel faces must be to fight, in metres. Depth
/// precision at a few metres off is well under this; anything nearer is
/// the same plane to the eye.
const EPS: f32 = 0.002;
/// How much two faces must overlap to be worth a word, in square metres:
/// a shared edge, or a corner's sliver, is not a flicker anyone sees.
const MIN_AREA: f32 = 0.005;
/// How narrow a shared patch may be and still say nothing: the kit's
/// wall modules are a few millimetres over their 2.5 × 3 m pitch (a
/// bevelled lip), so neighbours share a sliver along every seam — a
/// sliver that grows with the props' scale.
const SEAM: f32 = 0.02;
/// How thin a box is, along a face's normal, to count as a sheet.
const SHEET: f32 = 0.05;
/// How thin a box is to be one flat quad, its two faces one plane.
const FLAT: f32 = 0.002;

/// One face of a placed box: its corners in order, its outward normal,
/// how thick the box is along that normal, and whether it is one of the
/// box's two broad faces (its thinnest extent at most half each other's:
/// a wall's front and back, a tile's top) rather than an edge or an end.
struct Face {
    corners: [Vec3; 4],
    normal: Vec3,
    depth: f32,
    broad: bool,
}

/// The six faces of `prop`'s measured box, in place.
fn faces(prop: &Prop) -> Vec<Face> {
    let Some((mid, half)) = bounds(prop.asset) else {
        return Vec::new();
    };
    let pose = prop.transform();
    let size = (half * 2.0 * pose.scale).abs();
    let mut out = Vec::new();
    for axis in 0..3 {
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        let e = |k: usize| Vec3::AXES[k];
        for s in [-1.0_f32, 1.0] {
            let centre = mid + e(axis) * half[axis] * s;
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j)| {
                pose.transform_point(centre + e(a) * half[a] * i + e(b) * half[b] * j)
            });
            let normal =
                (pose.rotation * (e(axis) * s * pose.scale[axis].signum())).normalize_or_zero();
            let depth = size[axis];
            let broad = depth <= 0.5 * size[a].min(size[b]);
            out.push(Face {
                corners,
                normal,
                depth,
                broad,
            });
        }
    }
    out
}

/// The polygon two convex polygons in one plane share
/// (Sutherland–Hodgman), and its area.
fn shared(subject: &[Vec2], clip: &[Vec2]) -> (Vec<Vec2>, f32) {
    let wind = |poly: &[Vec2]| {
        let mut a = 0.0;
        for i in 0..poly.len() {
            a += poly[i].perp_dot(poly[(i + 1) % poly.len()]);
        }
        a
    };
    let sign = wind(clip).signum();
    let mut out: Vec<Vec2> = subject.to_vec();
    for i in 0..clip.len() {
        let (p, q) = (clip[i], clip[(i + 1) % clip.len()]);
        let inside = |x: Vec2| (q - p).perp_dot(x - p) * sign >= 0.0;
        let input = std::mem::take(&mut out);
        for j in 0..input.len() {
            let (c, n) = (input[j], input[(j + 1) % input.len()]);
            let cross = |c: Vec2, n: Vec2| {
                let (dc, dn) = ((q - p).perp_dot(c - p), (q - p).perp_dot(n - p));
                c + (n - c) * (dc / (dc - dn))
            };
            match (inside(c), inside(n)) {
                (true, true) => out.push(n),
                (true, false) => out.push(cross(c, n)),
                (false, true) => {
                    out.push(cross(c, n));
                    out.push(n);
                }
                (false, false) => {}
            }
        }
        if out.is_empty() {
            return (out, 0.0);
        }
    }
    let area = (wind(&out) * 0.5).abs();
    (out, area)
}

/// How much two faces fight: the area they share if they look the same
/// way from one plane, else nothing.
fn fight(f: &Face, g: &Face, seam: f32) -> Option<f32> {
    if f.normal.dot(g.normal) < 0.999 {
        return None;
    }
    if f.normal.dot(g.corners[0] - f.corners[0]).abs() > EPS {
        return None;
    }
    // Axes in the plane square to the world where the plane is.
    let up = if f.normal.y.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let u = up.reject_from_normalized(f.normal).normalize();
    let v = f.normal.cross(u);
    let flat = |face: &Face| face.corners.map(|c| Vec2::new(c.dot(u), c.dot(v)));
    let (poly, area) = shared(&flat(f), &flat(g));
    let lo = poly.iter().copied().fold(Vec2::INFINITY, Vec2::min);
    let hi = poly.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max);
    // The shared patch's narrow way, along the plane's axes (both faces
    // are boxes turned square to the world, near enough always).
    let narrow = (hi - lo).min_element();
    (area > MIN_AREA && narrow > seam).then_some(area)
}

/// Whether two props are turned alike, to a quarter turn: kit pieces laid
/// on one grid, rather than a scatter of one rock or one pile at odd
/// angles, whose boxes meet where their surfaces do not.
fn in_step(a: &Prop, b: &Prop) -> bool {
    let turn = (a.yaw - b.yaw).rem_euclid(std::f32::consts::FRAC_PI_2);
    (turn < 0.01 || turn > std::f32::consts::FRAC_PI_2 - 0.01)
        && a.tilt.angle_between(b.tilt) < 0.01
}

/// What kind of pair two coplanar faces make.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// Both sheets: two rugs, two decals, two tiles. Always a fight.
    Sheets,
    /// Two of one slab-like mesh (each [`SLAB`] thick or less, overlapping
    /// on its broad faces): a tile laid over its neighbour, a panel placed
    /// twice. Always a fight. Bulkier twins (rocks, piles) share a box
    /// face without their surfaces meeting, so they are not judged.
    Twins,
    /// A sheet in a plane a bulky box's face shares: a rug under a
    /// chair's feet (fine) or a poster sunk flush in its wall (not).
    /// Which, the boxes cannot say; the dev listing shows them.
    OnBox,
    /// Two different slabs (each [`SLAB`] thick or less along the
    /// normal) overlapping in one plane: wall panels run into each other.
    Slabs,
}

/// How thick a box is, along a face's normal, to count as a slab.
const SLAB: f32 = 0.3;

/// Whether two placed props fight anywhere: the worst kind, and its
/// worst shared area.
fn fights(a: &Prop, b: &Prop) -> Option<(Kind, f32)> {
    let (fa, fb) = (faces(a), faces(b));
    let seam = SEAM * a.scale.max(b.scale).max(1.0);
    let mut worst: Option<(Kind, f32)> = None;
    // An underside with any body over it rests on something (a rug on
    // the deck, a pile on the floor): nobody sees it. A flat quad's
    // underside is its top's plane, which is compared anyway.
    let resting = |f: &Face| f.normal.y < -0.9 && f.depth > FLAT;
    for f in fa.iter().filter(|f| !resting(f)) {
        for g in fb.iter().filter(|g| !resting(g)) {
            let kind = if f.depth <= SHEET && g.depth <= SHEET {
                Kind::Sheets
            } else if a.asset == b.asset
                && in_step(a, b)
                && f.broad
                && g.broad
                && f.depth.max(g.depth) <= SLAB
            {
                Kind::Twins
            } else if (f.depth <= SHEET || g.depth <= SHEET) && f.broad && g.broad {
                Kind::OnBox
            } else if f.depth <= SLAB && g.depth <= SLAB && f.broad && g.broad {
                Kind::Slabs
            } else {
                continue;
            };
            if let Some(area) = fight(f, g, seam) {
                let better = worst.is_none_or(|(k, w)| (kind, -area) < (k, -w));
                if better {
                    worst = Some((kind, area));
                }
            }
        }
    }
    worst
}

/// Every set of props that stands at once in `look`: the standing props
/// with each switch's `on` set, and with its `off` set.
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

/// A line per pair of props in `look` that fight as one of `kinds`,
/// each pair once.
fn report(name: &str, look: &Look, kinds: &[Kind]) -> Vec<String> {
    report_scenes(name, scenes(look), kinds)
}

/// A line per pair of props in any of `scenes` that fight as one of
/// `kinds`, each pair once.
fn report_scenes(name: &str, scenes: Vec<Vec<Prop>>, kinds: &[Kind]) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for scene in scenes {
        let boxes: Vec<Option<(Vec3, Vec3)>> = scene.iter().map(Prop::extent).collect();
        for (i, a) in scene.iter().enumerate() {
            for (j, b) in scene.iter().enumerate().skip(i + 1) {
                let (Some((alo, ahi)), Some((blo, bhi))) = (boxes[i], boxes[j]) else {
                    continue;
                };
                // Boxes apart by more than a hair share no plane.
                if (alo - bhi).max_element() > EPS || (blo - ahi).max_element() > EPS {
                    continue;
                }
                let Some((kind, area)) = fights(a, b).filter(|(k, _)| kinds.contains(k)) else {
                    continue;
                };
                if seen.insert(format!("{a:?} | {b:?}")) {
                    let mut line = String::new();
                    let _ = write!(
                        line,
                        "{name}: {kind:?}: {} @ {:.3} (yaw {:.2}, tilt {:.2}, x{:.2}) vs {} @ {:.3} (yaw {:.2}, tilt {:.2}, x{:.2}): {area:.3} m²",
                        a.asset,
                        a.at,
                        a.yaw,
                        a.tilt.to_axis_angle().1,
                        a.scale,
                        b.asset,
                        b.at,
                        b.yaw,
                        b.tilt.to_axis_angle().1,
                        b.scale
                    );
                    out.push(line);
                }
            }
        }
    }
    out
}

/// `prop` moved from its room's own frame into the world by `frame` (a
/// berth's: a turn about +Y and a shift).
fn into(frame: &Transform, prop: &Prop) -> Prop {
    let (axis, angle) = frame.rotation.to_axis_angle();
    Prop {
        at: frame.transform_point(prop.at),
        yaw: angle.mul_add(axis.y.signum(), prop.yaw),
        ..*prop
    }
}

/// **Every host berthed at either mouth, with the ship**: the ship's
/// props and the host's standing ones, in one world, so a host's floor
/// run under the ship's, or the ship's over a host's, is one scene.
fn berthed() -> Vec<(String, Vec<Prop>)> {
    use space_trucking::sim::{PORT, STARBOARD};
    let ship = crate::ship::look();
    let mut out = Vec::new();
    for host in HOSTS {
        for (side, room) in [("port", PORT), ("starboard", STARBOARD)] {
            let frame = crate::room::frame(room);
            let scene = ship
                .props
                .iter()
                .copied()
                .chain(crate::poi::look(host).props.iter().map(|p| into(&frame, p)))
                .collect();
            out.push((format!("ship+{host:?}@{side}"), scene));
        }
    }
    out
}

/// Every look the game draws, by name.
fn looks() -> Vec<(String, &'static Look)> {
    std::iter::once(("ship".to_owned(), crate::ship::look()))
        .chain(
            HOSTS
                .iter()
                .map(|&host| (format!("{host:?}"), crate::poi::look(host))),
        )
        .collect()
}

/// **Fights known and left to other work**, by look and asset: each must
/// still be found (so a fix strikes it from here), and nothing else may.
const KNOWN: [(&str, &str); 1] = [
    // The restroom front's two quarter panels (`poi::pump`'s walls),
    // 0.47 m wide at a 0.31 m pitch. Being reworked with the Pump's walls.
    ("Pump", "pump_wall_quarter"),
];

/// Whether `line` is one of [`KNOWN`]'s: its asset, in a scene named
/// for its look (`Pump`, or `ship+Pump@port`).
fn known(line: &str, (look, asset): (&str, &str)) -> bool {
    let scene = line.split(':').next().unwrap_or_default();
    (scene == look || scene.contains(&format!("+{look}@"))) && line.contains(asset)
}

/// The lines among `found` that are none of [`KNOWN`]'s, after checking
/// that each of [`KNOWN`] is still among them.
fn unknown(found: &[String]) -> Vec<&str> {
    for entry in KNOWN {
        assert!(
            found.iter().any(|line| known(line, entry)),
            "{}'s {} no longer fights: strike it from KNOWN",
            entry.0,
            entry.1
        );
    }
    found
        .iter()
        .filter(|line| !KNOWN.iter().any(|&entry| known(line, entry)))
        .map(String::as_str)
        .collect()
}

/// **No two sheets, and no two of one slab-like mesh, share a plane**
/// anywhere the game draws. Every pair this flags is a flicker.
#[test]
fn no_two_surfaces_share_a_plane() {
    let found: Vec<String> = looks()
        .iter()
        .flat_map(|(name, look)| report(name, look, &[Kind::Sheets, Kind::Twins]))
        .collect();
    let new = unknown(&found);
    assert!(
        new.is_empty(),
        "{} pairs of props fight for one plane:\n{}",
        new.len(),
        new.join("\n")
    );
}

/// **Nor where a host meets the ship**: each host berthed at either
/// mouth, in one world with the ship, so a host's deck run under the
/// ship's or a lintel over the ship's door is caught too.
#[test]
fn nor_where_a_host_meets_the_ship() {
    let found: Vec<String> = berthed()
        .into_iter()
        .flat_map(|(name, scene)| report_scenes(&name, vec![scene], &[Kind::Sheets, Kind::Twins]))
        .collect();
    let new = unknown(&found);
    assert!(
        new.is_empty(),
        "{} pairs fight across a mouth:\n{}",
        new.len(),
        new.join("\n")
    );
}

/// **The suspects the boxes cannot judge**: a sheet flush with a bulky
/// box's face, and two different slabs run into one plane. Most are a
/// rug on a floor or a scatter of piles; a few could be a poster sunk in
/// its wall. A dev listing, read with shots:
/// `cargo test -p cabin zfight -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read, not a law"]
fn suspects() {
    for (name, look) in looks() {
        for line in report(&name, look, &[Kind::OnBox, Kind::Slabs]) {
            println!("{line}");
        }
    }
    for (name, scene) in berthed() {
        for line in report_scenes(&name, vec![scene], &[Kind::OnBox, Kind::Slabs]) {
            println!("{line}");
        }
    }
}

#[test]
fn a_rug_laid_twice_is_caught() {
    let rug = Prop::new("earth_carpet", Vec3::ZERO);
    assert!(fights(&rug, &rug.clone()).is_some());
    assert!(fights(&rug, &Prop::new("earth_carpet", Vec3::new(2.5, 0.0, 0.0))).is_none());
    assert!(fights(&rug, &Prop::new("earth_carpet", Vec3::new(1.0, 0.001, 0.0))).is_some());
    assert!(fights(&rug, &Prop::new("earth_carpet", Vec3::new(1.0, 0.01, 0.0))).is_none());
}
