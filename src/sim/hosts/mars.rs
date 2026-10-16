//! **Mars's space** (docs/HOSTS.md): the Red Furrow, a farm co-operative's
//! market barn.
//!
//! Mars broke off in a rebellion and is a scrappy republic
//! now (DESIGN.md); it sells what it grows and buys what it cannot make —
//! water, metal, chemicals, guns (docs/cargo.md). Its look is
//! `crates/cabin/src/poi/mars.rs`.
//!
//! Laid out on the structural kit's 2.5 m module (four cells). The mouth
//! is the origin; the depth runs to −Z; x is −10..10 cells across.
//!
//! ```text
//!   z −32 ┌──────────┐
//!         │greenhouse│   the glasshouse: plant benches (Stock) along
//!         │  annex   │   its far wall, grow lights and sprinklers
//!   z −20 ┌───┘      └───┬─┐
//!         │ stalls   desk│L│   L: the militia loft, 3 m up, over the
//!         │ (Stock) ┌──┐ │o│      livestock pens; its stair climbs
//!         │         │of│ │f│      from the mouth end
//!         │         │fer │t│
//!   z  −2 │  sandbags    │/│
//!   z   0 └────┤mouth├───┴─┘
//!            x −2..2
//! ```
//!
//! The hall is two storeys (6 m) under one roof. The offer square is the
//! floor in front of the committee desk, whose front carries the
//! handshake. The goods are laid out down the port side in front of the
//! stalls, and the potted plants stand on the greenhouse benches.

use std::sync::OnceLock;

use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The loft's height, fine units: one storey, 3 m.
const LOFT: i32 = 1229;

/// The hall's wall charts, cells tall (5.6 m; the roof is at 6 m).
const HALL_H: u8 = 9;

/// The greenhouse's wall charts, cells tall (3.1 m).
const GLASS_H: u8 = 5;

/// Mars's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

fn build() -> Net {
    let mut b = Build::new();
    let staging = |b: &mut Build, chart: Chart| b.chart(chart.based(Tile::Staging));

    // ---- The hall ----
    // Floor: cell (x, y) is X = −10 + x, Z = −y.
    let hall = staging(&mut b, Chart::floor([c(-10), 0, c(-20)], 16, 20, HALL_H));
    // The starboard strip is broken by the loft's stair (z −2..−8), which
    // is its own ground: a strip at the mouth, and the pens beyond.
    staging(&mut b, Chart::floor([c(6), 0, c(-2)], 4, 2, HALL_H));
    staging(&mut b, Chart::floor([c(6), 0, c(-20)], 4, 12, 4));
    staging(
        &mut b,
        Chart::ceiling([c(-10), 2 * LOFT, c(-20)], 20, 20, HALL_H),
    );
    // The goods, laid out down the port side in front of the stalls.
    b.paint(hall, Rect::new(4, 3, 2, 13), Tile::Stock);
    // The offer square, before the committee desk.
    b.paint(hall, Rect::new(7, 6, 6, 6), Tile::Offer);
    // Port and starboard walls, whole.
    let port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-10), 0, c(-20)], 20, HALL_H, 20),
    );
    // A shelf row on the stalls' back wall, at hand height, for what is
    // sold hung rather than stood.
    b.paint(port, Rect::new(4, HALL_H - 4, 12, 2), Tile::Stock);
    // Starboard: cell x is Z = −x, row r tops out at 5.6 m − r cells.
    let stbd = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(10), 0, c(-20)], 20, HALL_H, 20),
    );
    // The mouth wall, the airlock's doorway in its middle.
    let mouth = b.wall(
        Dir::NegZ,
        [c(-10), 0, 0],
        20,
        HALL_H,
        20,
        &[Gap {
            along: 8,
            w: 4,
            h: 4,
        }],
    );
    for &id in &mouth {
        b.base(id, Tile::Staging);
    }
    // The far wall, open across the greenhouse's whole width.
    let far = b.wall(
        Dir::PosZ,
        [c(-10), 0, c(-20)],
        20,
        HALL_H,
        20,
        &[Gap {
            along: 4,
            w: 12,
            h: GLASS_H,
        }],
    );
    for &id in &far {
        b.base(id, Tile::Staging);
    }

    // ---- The committee desk ----
    // A counter's front facing the mouth, 1.25 m tall: cell x is
    // X = 3 − x. The handshake is in its top row, just to port of centre.
    let desk = staging(&mut b, Chart::wall(Dir::PosZ, [c(-3), 0, c(-14)], 6, 2, 6));
    b.fixture(desk, Rect::new(3, 0, 1, 1), Verb::Handshake);

    // ---- The militia loft ----
    // Over the starboard pens, from z −8 to the far wall.
    staging(&mut b, Chart::floor([c(6), LOFT, c(-20)], 4, 12, 4));
    let loft_under = staging(&mut b, Chart::ceiling([c(6), LOFT, c(-20)], 4, 12, 4));
    // The pens' lamp hooks, under the loft: what is sold hanging hangs here.
    b.paint(loft_under, Rect::new(0, 4, 4, 3), Tile::Stock);
    // Its stair climbs the starboard side from the mouth end.
    b.walk([c(6), 0, c(-8)], [c(10), LOFT, c(-2)], Some(Dir::NegZ));
    // On the loft wall, at hand height off the loft: the gramophone, the
    // mess gong, and the watch post's klaxon.
    b.fixture(stbd, Rect::new(12, 2, 1, 1), Verb::Toggle(2));
    b.fixture(stbd, Rect::new(15, 2, 1, 1), Verb::Press(1));
    // The klaxon a cell short of the watch post: a cell further on, the
    // rooster on its crate stood square in front of the plate.
    b.fixture(stbd, Rect::new(17, 2, 1, 1), Verb::Press(0));

    // ---- The greenhouse ----
    // Floor: cell (x, y) is X = −6 + x, Z = −20 − y.
    let glass = staging(&mut b, Chart::floor([c(-6), 0, c(-32)], 12, 12, GLASS_H));
    staging(
        &mut b,
        Chart::ceiling([c(-6), c(i32::from(GLASS_H)), c(-32)], 12, 12, GLASS_H),
    );
    // The plant benches along the far end.
    b.paint(glass, Rect::new(2, 9, 8, 3), Tile::Stock);
    // Port glass: cell x is Z = −32 + x.
    let glass_port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-6), 0, c(-32)], 12, GLASS_H, 12),
    );
    // Starboard glass: cell x is Z = −20 − x.
    let glass_stbd = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(6), 0, c(-32)], 12, GLASS_H, 12),
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-6), 0, c(-32)], 12, GLASS_H, 12),
    );
    // The grow lights and the sprinklers, either side of the way in.
    b.fixture(glass_port, Rect::new(10, 3, 1, 1), Verb::Toggle(0));
    b.fixture(glass_stbd, Rect::new(1, 3, 1, 1), Verb::Toggle(1));

    // ---- The checkpoint and the pump ----
    // The searchlights, on the mouth wall to port of the door: cell x is
    // X = −10 + x.
    b.fixture(mouth[0], Rect::new(6, 6, 1, 1), Verb::Toggle(3));
    // The irrigation hand pump, on the far wall to port of the opening:
    // cell x is X = −6 − x.
    // A cell out from the opening's post: on the cell beside it, the
    // plate stood half sunk in the greenhouse's corner post.
    b.fixture(far[0], Rect::new(1, 6, 1, 1), Verb::Press(2));

    b.footing(super::footing::MARS);
    b.finish()
}
