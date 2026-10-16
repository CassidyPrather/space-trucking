//! **Nothing berths inside the furniture.** A space's furniture is its
//! look's: the counter, the bench, the bunk, the flight desk are props
//! the cabin places, and the sim cannot see a prop. The deck under one
//! is still deck to the sim, so until each net said otherwise the yard
//! stood ruined armchairs in the pilot's legroom, a trade's answer could
//! land in the middle of a counter, and a player could set a crate down
//! half inside a bench and leave it there.
//!
//! So the sim is told, and told by the props themselves. Every floor
//! cell of every space is tested against every prop that stands there by
//! default (the look's props, with each switch's `off` set: the state a
//! space docks in): a prop **stands on** a cell when its measured box
//! (`art/bounds.toml`), turned and scaled as it is placed, holds the
//! cell's middle anywhere from a hand's height to half a metre over the
//! deck. That is the band a crate, a bag, an armchair fills. A rug or a
//! floor tile lies under it, a lamp or a wall shelf hangs over it, and a
//! table or a bench, whose box runs from its feet to its top, stands in
//! it. A cell only half under a counter keeps its berth: its middle is
//! clear, and a piece can stand on the clear half.
//!
//! What the props cover is written down for the sim as a table of
//! `(chart, rect)` per space (`src/sim/hosts/footing.rs`), and each net
//! paints its table [`Tile::Fixture`] last (`hosts::Build::footing`), so
//! the arbiter refuses a berth there, and every scan that sets things
//! down for you — the yard, a shelf's stock, a trade's answer, the
//! casino's prize, a quick-move — passes over it. The table is derived,
//! never typed: [`the_written_footing_is_this_one`] fails when a prop
//! moves and the table does not, and `FOOTING_WRITE=1 cargo test -p
//! cabin footing` writes it again.
//!
//! A shelf (`Stock`) is no exception. The place sets its own goods out
//! there, a tile at a time, and a good set out inside a spire of rock,
//! a canister or the chair beside the hearth is as wrong as a crate in
//! a counter: the first sweep found a dozen of the Hermitage's growing
//! shelf under its rock spires, and the Wanderer's goods in its armchair.
//! Two kinds of ground are left as they are:
//!
//! - **the hopper** (`Consume`): the furnace stands in it, and what goes
//!   in it is meant to go into the fire;
//! - **an open frame** ([`OPEN`]): an arch, an awning, a gantry is a box
//!   of air with its structure round the edge, and the deck under it is
//!   as good as any. Its box would refuse ground nothing stands on.
//!
//! A switch's `on` set (the fountain's jets, the water down a channel, a
//! drape drawn) comes and goes with a press, and a net is fixed, so the
//! ground under it stays open.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use bevy::prelude::*;
use space_trucking::sim::hosts::HOSTS;
use space_trucking::sim::room::{Net, Plane, Rect, Tile};

use crate::look::Look;
use crate::prop::{Prop, bounds};
use crate::room::chart_frame;

/// The heights over a deck, metres, at which a prop is asked whether it
/// fills a cell: from a hand's height, clear of every rug, tile and
/// threshold, up to half a metre, under every wall shelf and hung lamp.
const BAND: [f32; 4] = [0.2, 0.3, 0.4, 0.5];

/// **The open frames**: props whose measured box is mostly air at deck
/// height, the structure round its edge. The deck under an arch, an
/// awning on four posts or a gantry is walked on and stood on.
const OPEN: &[&str] = &[
    // Venus's wedding arch round the mouth: the doorway is under it.
    "venus_arch",
    // The weighmaster's canvas awning at Neptune, on its posts; the
    // plank counter under it is its own prop, and refuses.
    "neptune_awning",
    // Neptune's gantry: a leg at each end and the beam overhead. What
    // hangs in it is its own prop, and refuses.
    "neptune_gantry",
];

/// Whether `prop`'s measured box, as placed, holds the point `at`.
fn holds(prop: &Prop, at: Vec3) -> bool {
    let Some((mid, half)) = bounds(prop.asset) else {
        return false;
    };
    let local = prop
        .transform()
        .compute_affine()
        .inverse()
        .transform_point3(at);
    ((local - mid).abs() - half).max_element() <= 0.0
}

/// Every prop that stands in `look` when its space docks.
fn standing(look: &Look) -> Vec<Prop> {
    look.props
        .iter()
        .chain(look.switches.iter().flat_map(|switch| switch.off))
        .filter(|prop| !OPEN.contains(&prop.asset))
        .copied()
        .collect()
}

/// One floor cell under furniture: its chart, its cell, and what stands
/// on it.
struct Covered {
    chart: u8,
    x: u8,
    y: u8,
    by: &'static str,
}

/// **Every floor cell of `net` some prop of `look` stands on**, but the
/// hopper's, in chart order and row-major within one.
fn covered(net: &Net, look: &Look) -> Vec<Covered> {
    let props = standing(look);
    let sheet = net.sheet();
    let mut out = Vec::new();
    for (id, chart) in net.charts.iter().enumerate() {
        if chart.plane != Plane::Floor {
            continue;
        }
        let id = u8::try_from(id).expect("a net's charts fit a byte");
        let (corner, across, down) = chart_frame(&Transform::IDENTITY, chart);
        let (u, v) = (across / f32::from(chart.w), down / f32::from(chart.h));
        let (sx, sy) = sheet.at[usize::from(id)];
        for y in 0..chart.h {
            for x in 0..chart.w {
                let tile = net.tile_of(sx + x, sy + y);
                if tile == Some(Tile::Consume) {
                    continue;
                }
                let mid = corner + u * (f32::from(x) + 0.5) + v * (f32::from(y) + 0.5);
                let by = props
                    .iter()
                    .find(|prop| BAND.iter().any(|&h| holds(prop, mid + Vec3::Y * h)));
                if let Some(prop) = by {
                    out.push(Covered {
                        chart: id,
                        x,
                        y,
                        by: prop.asset,
                    });
                }
            }
        }
    }
    out
}

/// `cells` of one chart as rects: each row's runs, and a run carried
/// down while the rows under it run the same.
fn rects(cells: &BTreeSet<(u8, u8)>) -> Vec<Rect> {
    let mut runs: Vec<Rect> = Vec::new();
    let rows: BTreeSet<u8> = cells.iter().map(|&(_, y)| y).collect();
    for y in rows {
        let mut xs: Vec<u8> = cells
            .iter()
            .filter(|&&(_, cy)| cy == y)
            .map(|&(x, _)| x)
            .collect();
        xs.sort_unstable();
        let mut i = 0;
        while i < xs.len() {
            let start = xs[i];
            let mut w = 1;
            while i + usize::from(w) < xs.len() && xs[i + usize::from(w)] == start + w {
                w += 1;
            }
            i += usize::from(w);
            // Carry a run down when the row above ran exactly the same.
            if let Some(open) = runs
                .iter_mut()
                .find(|r| r.x == start && r.w == w && r.y + r.h == y)
            {
                open.h += 1;
            } else {
                runs.push(Rect::new(start, y, w, 1));
            }
        }
    }
    runs.sort_by_key(|r| (r.y, r.x));
    runs
}

/// Every space with a net, as the table names it: the ship, then each
/// host in token order.
fn spaces() -> Vec<(String, &'static Net, &'static Look)> {
    let mut out = vec![(
        "SHIP".to_owned(),
        space_trucking::sim::hosts::ship(),
        crate::ship::look(),
    )];
    for host in HOSTS {
        if let Some(net) = host.net() {
            out.push((
                format!("{host:?}").to_uppercase(),
                net,
                crate::poi::look(host),
            ));
        }
    }
    out
}

/// **The table the sim reads**, as it must be written.
fn render() -> String {
    let mut out = String::from(
        "//! **Where each space's furniture stands**: the floor cells its look's\n\
         //! props fill, which its net paints `Tile::Fixture` (`Build::footing`)\n\
         //! so that nothing berths inside a counter, a bench or a bunk.\n\
         //!\n\
         //! Written by `FOOTING_WRITE=1 cargo test -p cabin footing` from the\n\
         //! looks' props and their measured boxes (`crates/cabin/src/footing.rs`,\n\
         //! which says what counts), and checked against them by the same test.\n\
         //! Do not edit by hand: move the prop, and write it again.\n\
         \n\
         use crate::sim::room::Rect;\n\
         \n\
         /// One space's footing: `(chart, rect)`, a rect of that chart's cells.\n\
         pub type Footing = &'static [(u8, Rect)];\n",
    );
    for (name, net, look) in spaces() {
        let found = covered(net, look);
        let charts: BTreeSet<u8> = found.iter().map(|c| c.chart).collect();
        let _ = write!(out, "\npub const {name}: Footing = &[");
        if charts.is_empty() {
            out.push_str("];\n");
            continue;
        }
        out.push('\n');
        for chart in charts {
            let cells: BTreeSet<(u8, u8)> = found
                .iter()
                .filter(|c| c.chart == chart)
                .map(|c| (c.x, c.y))
                .collect();
            for r in rects(&cells) {
                let _ = writeln!(
                    out,
                    "    ({chart}, Rect::new({}, {}, {}, {})),",
                    r.x, r.y, r.w, r.h
                );
            }
        }
        out.push_str("];\n");
    }
    out
}

fn written() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/sim/hosts/footing.rs")
}

/// **No floor cell under furniture takes a piece**: every cell a
/// standing prop fills is the furniture's (`Fixture`), in every space,
/// so neither the player's cargo nor the place's own goods berth there.
#[test]
fn nothing_berths_inside_the_furniture() {
    let mut found = Vec::new();
    for (name, net, look) in spaces() {
        let sheet = net.sheet();
        for cell in covered(net, look) {
            let (sx, sy) = sheet.at[usize::from(cell.chart)];
            let tile = net.tile_of(sx + cell.x, sy + cell.y);
            if tile != Some(Tile::Fixture) {
                found.push(format!(
                    "{name}: chart {} cell ({}, {}) is {tile:?} under {}",
                    cell.chart, cell.x, cell.y, cell.by
                ));
            }
        }
    }
    assert!(
        found.is_empty(),
        "{} floor cells under furniture still take a piece; \
         `FOOTING_WRITE=1 cargo test -p cabin footing` writes the footing:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// **`src/sim/hosts/footing.rs` is this table**, so a cell refuses
/// exactly while something stands on it: a prop moved off a cell gives
/// it back. `FOOTING_WRITE=1` writes it instead of checking it.
#[test]
fn the_written_footing_is_this_one() {
    let want = render();
    if std::env::var_os("FOOTING_WRITE").is_some() {
        std::fs::write(written(), &want).expect("src/sim/hosts/footing.rs");
        return;
    }
    let have = std::fs::read_to_string(written())
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        have == want,
        "src/sim/hosts/footing.rs is stale; `FOOTING_WRITE=1 cargo test -p cabin footing` writes it"
    );
}

/// The band is what decides: a rug under it, a bench in it, a wall
/// shelf over it, and only the bench fills the cell.
#[test]
fn only_what_stands_in_the_band_fills_a_cell() {
    let cell = Vec3::new(0.3, 0.0, 0.3);
    let fills = |prop: Prop| BAND.iter().any(|&h| holds(&prop, cell + Vec3::Y * h));
    assert!(!fills(Prop::new("cargo_rug_3", Vec3::ZERO)));
    assert!(fills(Prop::new("bench_padded", Vec3::new(0.3, 0.0, 0.3))));
    assert!(!fills(Prop::new("bench_padded", Vec3::new(0.3, 0.8, 0.3))));
    // Turned a quarter, the bench's long side runs along Z instead.
    assert!(!fills(
        Prop::new("bench_padded", Vec3::new(1.2, 0.0, 0.3)).yaw(std::f32::consts::FRAC_PI_2)
    ));
    assert!(fills(
        Prop::new("bench_padded", Vec3::new(0.3, 0.0, 1.2)).yaw(std::f32::consts::FRAC_PI_2)
    ));
}

#[test]
fn runs_merge_into_rects() {
    let cells: BTreeSet<(u8, u8)> = [(1, 0), (2, 0), (1, 1), (2, 1), (4, 1), (1, 2)]
        .into_iter()
        .collect();
    assert_eq!(
        rects(&cells),
        vec![
            Rect::new(1, 0, 2, 2),
            Rect::new(4, 1, 1, 1),
            Rect::new(1, 2, 1, 1)
        ]
    );
}

/// The dev listing: every covered cell and what covers it,
/// `cargo test -p cabin footing_listing -- --ignored --nocapture`.
#[test]
#[ignore = "a listing to read, not a law"]
fn footing_listing() {
    for (name, net, look) in spaces() {
        let found = covered(net, look);
        let mut by: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        for cell in &found {
            *by.entry(cell.by).or_default() += 1;
        }
        let floor: usize = net
            .charts
            .iter()
            .filter(|c| c.plane == Plane::Floor)
            .map(|c| usize::from(c.w) * usize::from(c.h))
            .sum();
        println!("{name}: {} of {floor} floor cells", found.len());
        for (asset, n) in by {
            println!("  {n:4} {asset}");
        }
    }
}
