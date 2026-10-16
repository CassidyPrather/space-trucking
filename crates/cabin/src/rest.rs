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
//! It is a law now (`cargo test -p cabin`). A neon sign stood off its
//! wall, a lamp hung on a flex the box does not reach, a mirror ball on
//! its cable all rest on nothing a box can see, and they are meant to:
//! each is named, by mesh, in [`HUNG`], with why, and how far off its
//! wall it may stand. What hangs in the derelict past the jammed door,
//! where the gravity failed, is let off by the place's own box for it
//! (`poi::wreck_weightless`). Anything else in mid-air is a defect.
//!
//! What it found the first time it ran as a law, and fixed: pipe bundles
//! and strip lamps a hand's breadth under their deckheads (the ship, the
//! Guild, Jupiter's gallery), cable swags at head height over the bridge,
//! mirrors, strips, cameras, banners, screens and floods a few
//! centimetres to a foot proud of the walls they were meant to be on,
//! Uranus's gallery rails stood off the gallery's edge three metres up,
//! dive suits hanging in Neptune's open floor, Earth's office partitions
//! a finger's width over the carpet, a gong and its cable that met
//! neither each other nor the deckhead, and a comet's line that stopped
//! in the air a metre short of the light it was made off to.
//!
//! **Nor is anything sunk through its floor.** The other way round: a
//! prop whose foot is under the deck it stands on (more than [`SINK`])
//! while it stands up out of it is through the floor — a wheelbarrow's
//! wheel, a trolley's castors, a flight recorder half under the plate.
//! What is meant to be set in (a plant's roots in its bed, a rock in the
//! ground, a rail's posts in the deck) is named in [`SET_IN`].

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

/// How a thing hung on purpose hangs.
#[derive(Clone, Copy, Debug)]
enum Hang {
    /// On a flex, a cable, a chain or a cord the mesh does not include:
    /// held by nothing a box can see.
    Free,
    /// Stood off a wall or a deckhead on standoffs, brackets or a rail,
    /// and so never further than this, metres, from something.
    Off(f32),
}

/// **What hangs on purpose**, by mesh: how it hangs, and why. A mesh
/// named here is let off only as far as its [`Hang`] says; every other
/// prop rests on something.
const HUNG: &[(&str, Hang, &str)] = &[
    (
        "venus_disco",
        Hang::Free,
        "the mirror ball, let down out of Venus's ceiling on its cable while the disco is thrown",
    ),
    (
        "hermitage_pot_02",
        Hang::Free,
        "the clay-pot chimes at the Hermitage's tunnel mouth, each on its cord",
    ),
    (
        "neptune_fish_a",
        Hang::Free,
        "Neptune's catch, strung up to dry: each fish on its own string",
    ),
    (
        "wreck_shutter",
        Hang::Free,
        "the Guild hangar's shutter: its leaves hang from the header in a stack, with the seams the hum bleeds through between them",
    ),
    (
        "parlor_neon_star_gold",
        Hang::Off(0.12),
        "neon: the tubes stand off the parlor's walls on their standoffs",
    ),
    ("parlor_neon_zap", Hang::Off(0.12), "neon, on standoffs"),
    ("parlor_neon_heart", Hang::Off(0.12), "neon, on standoffs"),
    ("parlor_neon_clover", Hang::Off(0.12), "neon, on standoffs"),
    ("parlor_crown", Hang::Off(0.12), "neon, on standoffs"),
    (
        "parlor_curtain",
        Hang::Off(0.2),
        "a curtain on its track under the lintel, its hem clear of the floor",
    ),
    (
        "venus_drape",
        Hang::Off(0.12),
        "the Wanderer's drapes, on their rods off the wall, their hems clear of the floor",
    ),
    (
        "venus_drape_shut",
        Hang::Off(0.12),
        "the same drapes, drawn",
    ),
];

/// How `asset` is let hang, if it is.
fn hung(asset: &str) -> Option<Hang> {
    HUNG.iter()
        .find(|(id, ..)| *id == asset)
        .map(|&(_, how, _)| how)
}

/// The boxes of space `name` where nothing falls, in its own frame.
fn weightless(name: &str) -> Vec<(Vec3, Vec3)> {
    if name == "Wreck" {
        vec![crate::poi::wreck_weightless()]
    } else {
        Vec::new()
    }
}

/// One prop that rests on nothing.
struct Adrift {
    asset: &'static str,
    /// Its box.
    at: (Vec3, Vec3),
    /// How near the nearest thing comes, on its worst axis.
    nearest: f32,
    line: String,
}

/// Every prop in `scene` that rests on nothing among `scene` and
/// `ground`, before any allowance.
fn floating(name: &str, scene: &[Prop], ground: &[Body]) -> Vec<Adrift> {
    let boxes: Vec<Option<(Vec3, Vec3)>> = scene.iter().map(Prop::extent).collect();
    let mut out = Vec::new();
    for (i, prop) in scene.iter().enumerate() {
        let Some(p) = boxes[i] else {
            continue;
        };
        let nearest = boxes
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != i)
            .filter_map(|(_, q)| *q)
            .chain(ground.iter().map(|g| (g.lo, g.hi)))
            .map(|q| apart(p, q).max_element())
            .fold(f32::INFINITY, f32::min);
        if nearest <= TOUCH {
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
            "{name}: {} @ {:.3} spans {:.2}..{:.2}, {nearest:.3} m from anything",
            prop.asset, prop.at, p.0, p.1
        );
        match under {
            Some((gap, what)) => {
                let _ = write!(line, ", {gap:.3} m over {what}");
            }
            None => line.push_str(", nothing under it"),
        }
        out.push(Adrift {
            asset: prop.asset,
            at: p,
            nearest,
            line,
        });
    }
    out
}

/// Whether `drift`, in space `name`, is let off: hung on purpose within
/// its reach, or adrift where the space has no gravity.
fn excused(name: &str, drift: &Adrift) -> bool {
    match hung(drift.asset) {
        Some(Hang::Free) => return true,
        Some(Hang::Off(reach)) if drift.nearest <= reach => return true,
        _ => {}
    }
    weightless(name)
        .iter()
        .any(|z| drift.at.0.cmpge(z.0).all() && drift.at.1.cmple(z.1).all())
}

/// How far a prop's foot may sit under the floor it stands on, metres: a
/// couple of centimetres, a foot plate's bevel.
const SINK: f32 = 0.02;
/// How far under a floor a box's bottom may reach and still be a foot
/// standing on it, rather than something rising through it from below.
const STANDS: f32 = 0.45;

/// **What is meant to be set into the floor**, by mesh, with why.
const SET_IN: &[(&str, &str)] = &[
    // Rails and posts: their feet are bolted or dug in.
    (
        "venus_rail",
        "a balcony rail, its posts' feet let into the deck",
    ),
    (
        "sm_bld_railing_half_01",
        "a rail, its posts' feet let into the deck",
    ),
    (
        "sm_bld_platform_railing_02",
        "the pump loft's rail, side-mounted: its posts run down the platform's edge",
    ),
    (
        "sm_bld_bunker_beam_wood_01",
        "Mars's timber posts, dug into the floor",
    ),
    (
        "sm_prop_greeble_pipe_01",
        "pipework running down into the deck",
    ),
    // What grows, settles or is heaped: nothing with a flat foot.
    ("sm_prop_plant_corn_01_l", "rooted in the greenhouse bed"),
    (
        "sm_prop_plant_bush_01_pepper",
        "rooted in the greenhouse bed",
    ),
    (
        "sm_prop_plant_bush_02_tomato",
        "rooted in the greenhouse bed",
    ),
    ("venus_flamingo", "a lawn flamingo, on its stakes"),
    ("venus_fountain", "the fountain's basin, set into the floor"),
    ("venus_jets", "the fountain's jets, rising out of its water"),
    ("uranus_ice_slab", "ice, frozen into the floor"),
    ("uranus_icicle_a", "ice, grown up out of the floor"),
    ("uranus_icicle_b", "ice, grown up out of the floor"),
    ("uranus_snowman", "snow, packed down where it was built"),
    ("uranus_flag", "a flag, its pole driven in"),
    ("uranus_crystals", "salt crystals, grown out of the ground"),
    ("neptune_moonrock", "a rock, settled"),
    ("cargo_stone_slabs_1", "a pile of slabs, settled"),
    ("cargo_salt_2", "a sack, slumped"),
    ("cargo_trash_bag_2", "a bag, slumped"),
    ("sat_env_scrap_pile_02", "a heap of scrap"),
    ("hermitage_ground_planks_01", "planks laid into the mud"),
    ("hermitage_path_rock_group_02", "rocks in the cave floor"),
    (
        "hermitage_mushroom_patch_01",
        "mushrooms, growing out of the floor",
    ),
    (
        "hermitage_fairy_house_02",
        "a toadstool house, grown into the floor",
    ),
    (
        "hermitage_stalagmite_03",
        "a stalagmite, grown up out of the floor",
    ),
    ("jup_flame", "a flame, its root in the coals it burns from"),
    (
        "wreck_blanket",
        "a blanket kicked off onto the deck: only its crumpled top shows, the folds it was modelled with drape under the plate",
    ),
    (
        "neptune_gantry",
        "the catch's gantry, its footings sunk in the floor; the catch hangs from its beam at the height it was set for",
    ),
];

/// A line per prop in `scene` whose foot is through the floor under it:
/// its bottom more than [`SINK`] under a floor patch that its middle
/// stands over, its top well up out of it.
fn sunk(name: &str, scene: &[Prop], ground: &[Body]) -> Vec<(&'static str, String)> {
    let floors: Vec<&Body> = ground
        .iter()
        .filter(|g| (g.hi.y - g.lo.y).abs() < 1e-4 && !g.name.starts_with("ceiling"))
        .collect();
    let mut out = Vec::new();
    for prop in scene {
        let Some((lo, hi)) = prop.extent() else {
            continue;
        };
        let mid = (lo + hi) * 0.5;
        let through = floors.iter().find(|floor| {
            let y = floor.lo.y;
            let depth = y - lo.y;
            mid.x >= floor.lo.x
                && mid.x <= floor.hi.x
                && mid.z >= floor.lo.z
                && mid.z <= floor.hi.z
                && depth > SINK
                && depth < STANDS
                && hi.y > y + 0.05
        });
        if let Some(floor) = through {
            out.push((
                prop.asset,
                format!(
                    "{name}: {} @ {:.3} foot {:.3} m under {} (y {:.2})",
                    prop.asset,
                    prop.at,
                    floor.lo.y - lo.y,
                    floor.name,
                    floor.lo.y
                ),
            ));
        }
    }
    out
}

/// Every set of props that stands at once in `look`.
fn scenes(look: &Look) -> Vec<Vec<Prop>> {
    // A press's kicked props stand all the time; they only jolt.
    let standing: Vec<Prop> = look
        .props
        .iter()
        .chain(look.flashes.iter().flat_map(|flash| flash.kick))
        .copied()
        .collect();
    let mut out = vec![standing.clone()];
    for switch in look.switches {
        for set in [switch.on, switch.off] {
            if !set.is_empty() {
                out.push(standing.iter().chain(set).copied().collect());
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

/// One finding: the mesh, the report, and whether it is let off.
type Finding = (&'static str, String, bool);

/// Every prop adrift, each once.
fn adrift() -> Vec<Finding> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for (name, look, ground) in spaces() {
        for scene in scenes(look) {
            for drift in floating(&name, &scene, &ground) {
                if seen.insert(drift.line.clone()) {
                    let ok = excused(&name, &drift);
                    out.push((drift.asset, drift.line, ok));
                }
            }
        }
    }
    out
}

/// Every prop through its floor, each once.
fn through() -> Vec<Finding> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for (name, look, ground) in spaces() {
        for scene in scenes(look) {
            for (asset, line) in sunk(&name, &scene, &ground) {
                if seen.insert(line.clone()) {
                    let ok = SET_IN.iter().any(|(id, _)| *id == asset);
                    out.push((asset, line, ok));
                }
            }
        }
    }
    out
}

/// The dev listing, allowances and all:
/// `cargo test -p cabin rest -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read"]
fn hovering() {
    for (_, line, ok) in adrift().into_iter().chain(through()) {
        println!("{}{line}", if ok { "(let off) " } else { "" });
    }
}

/// **Nothing hangs in the air by accident.**
#[test]
fn nothing_hangs_by_accident() {
    let found: Vec<String> = adrift()
        .into_iter()
        .filter(|(_, _, ok)| !ok)
        .map(|(_, line, _)| line)
        .collect();
    assert!(
        found.is_empty(),
        "{} props rest on nothing (hang each on something, or name it in rest::HUNG with why):\n{}",
        found.len(),
        found.join("\n")
    );
}

/// **Nothing stands through its floor.**
#[test]
fn nothing_is_sunk_through_its_floor() {
    let found: Vec<String> = through()
        .into_iter()
        .filter(|(_, _, ok)| !ok)
        .map(|(_, line, _)| line)
        .collect();
    assert!(
        found.is_empty(),
        "{} props stand with their feet through the floor (stand each on it, or name it in rest::SET_IN with why):\n{}",
        found.len(),
        found.join("\n")
    );
}

/// **Every allowance is still spent on something.** A mesh named in
/// [`HUNG`] or [`SET_IN`] that no longer hangs or sinks anywhere is a
/// stale excuse, waiting to let the next one off unread.
#[test]
fn every_allowance_is_in_use() {
    let hanging: std::collections::BTreeSet<&str> =
        adrift().into_iter().map(|(asset, ..)| asset).collect();
    let sinking: std::collections::BTreeSet<&str> =
        through().into_iter().map(|(asset, ..)| asset).collect();
    let stale: Vec<&str> = HUNG
        .iter()
        .map(|(id, ..)| *id)
        .filter(|id| !hanging.contains(id))
        .chain(
            SET_IN
                .iter()
                .map(|(id, _)| *id)
                .filter(|id| !sinking.contains(id)),
        )
        .collect();
    assert!(stale.is_empty(), "allowances nothing needs: {stale:?}");
}

#[test]
fn a_crate_in_the_air_or_through_the_deck_is_caught() {
    let deck = Body {
        lo: Vec3::new(-2.0, 0.0, -2.0),
        hi: Vec3::new(2.0, 0.0, 2.0),
        name: "floor chart 0".to_owned(),
    };
    let on = Prop::new("crate_small", Vec3::ZERO);
    let off = Prop::new("crate_small", Vec3::new(0.0, 0.1, 0.0));
    let down = Prop::new("crate_small", Vec3::new(0.0, -0.1, 0.0));
    let deck = std::slice::from_ref(&deck);
    assert_eq!(floating("t", &[on], deck).len(), 0);
    assert_eq!(floating("t", &[off], deck).len(), 1);
    assert_eq!(sunk("t", &[on], deck).len(), 0);
    assert_eq!(sunk("t", &[down], deck).len(), 1);
}

/// **Nothing is placed twice.** The same mesh at the same pose twice in
/// one scene is two bodies fighting for one set of pixels, and the
/// second is always an accident: Neptune's winch drum stood once as
/// dressing and again as the press's kick, so the press jolted one drum
/// out of the other. A kick, a switch's set and the standing props are
/// laid together here, as they stand.
#[test]
fn nothing_is_placed_twice() {
    let mut found = Vec::new();
    for (name, look, _) in spaces() {
        for scene in scenes(look) {
            for (i, a) in scene.iter().enumerate() {
                let twin = scene[i + 1..].iter().any(|b| {
                    a.asset == b.asset
                        && a.at.distance(b.at) < 0.01
                        && a.transform().rotation.angle_between(b.transform().rotation) < 0.01
                        && (a.stretch * a.scale).distance(b.stretch * b.scale) < 0.01
                });
                let line = format!("{name}: {} @ {:.3}", a.asset, a.at);
                if twin && !found.contains(&line) {
                    found.push(line);
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "{} props are placed twice over:\n{}",
        found.len(),
        found.join("\n")
    );
}
