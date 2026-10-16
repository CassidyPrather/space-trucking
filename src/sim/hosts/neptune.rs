//! **Neptune's space** (docs/HOSTS.md): the Sounding.
//!
//! A dredge house over a brine hole cut through a broken moon. Neptune
//! sells what comes up the
//! wire — metal nodules smelted into ingots, the moon's own stone in cut
//! slabs, salt boiled out of the brine — and buys what a crew working the
//! dark cannot make: food, tools, and light (docs/ECONOMY.md, 4.2: "Ingot
//! stacks and slab piles; dark, cold, and wants light"). Its look is
//! `crates/cabin/src/poi/neptune.rs`.
//!
//! Laid out on the Sci-Fi Space kit's 5 m module (eight cells). The mouth
//! is the origin; the depth runs to −Z; x is −12..12 cells across.
//!
//! ```text
//!   z −40 ┌───────────────────────┐
//!         │ the cellar: the goods,│   under the winch deck (a storey up,
//!         │ the smelter           │   z −30..−40, the whole width); the
//!   z −30 ├──────┬──┬──┬──┬───────┤   pier runs off it over the pool
//!         │ nets │  │pi│  │ stair │   the stair climbs the starboard
//!   z −24 │      ├──┴──┴──┼───────┤   side to the deck
//!         │      │  POOL  │       │   the moon pool: no ground at all,
//!   z −16 ├──────┴────────┴───────┤   x −4..4, z −16..−24
//!         │ racks        offer │B │   B: the weighmaster's booth, its
//!         │ (Stock)            │  │      counter facing port
//!   z   0 └────────┤mouth├─────┴──┘
//!         −12      −2   2      8  12
//! ```
//!
//! The hall stands two modules (10 m) to the roof. Nobody can walk into
//! the pool: there is no ground there, and a waist-high rail chart runs
//! round its edges. The goods are the racks down the port side of the hall and
//! the cellar's back wall, floor and deckhead; the offer square is the
//! deck in front of the booth, whose counter carries the handshake.

use std::sync::OnceLock;

use super::ship::STOREY;
use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

// ---- The switch bits and press numbers, read by the look too ----

/// Toggle: the string of trawler lanterns across the hall.
pub const LANTERNS: u8 = 0;
/// Toggle: the lamps under the moon pool's water.
pub const DEEP_LAMPS: u8 = 1;
/// Toggle: the bathysphere goes down the wire into the pool.
pub const BELL_DOWN: u8 = 2;
/// Toggle: the smelter in the cellar is fired and the crucible pours.
pub const CRUCIBLE: u8 = 3;

/// Press: the winch hauls the dredge bucket a turn.
pub const WINCH: u8 = 0;
/// Press: the foghorn on the winch deck.
pub const FOGHORN: u8 = 1;
/// Press: the weighmaster's scale thunks.
pub const SCALE: u8 = 2;

/// Wall charts, cells tall: one module, 5 m.
const H: u8 = 8;

/// Clear air over the hall's deck.
const HALL: u8 = 8;

/// Clear air in the cellar, under the winch deck.
const LOW: u8 = 4;

/// Neptune's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

#[allow(clippy::too_many_lines)] // a floor plan, read top to bottom
fn build() -> Net {
    let mut b = Build::new();
    let up = STOREY;
    let staging = |b: &mut Build, chart: Chart| b.chart(chart.based(Tile::Staging));

    // ---- The deck ----
    // The hall, mouth to pool: cell (x, y) is X = −12 + x, Z = −y.
    let hall = staging(&mut b, Chart::floor([c(-12), 0, c(-16)], 24, 16, HALL));
    // Port of the pool, where the nets hang: X = −12 + x, Z = −18 − y.
    staging(&mut b, Chart::floor([c(-12), 0, c(-30)], 8, 14, HALL));
    // Starboard of the pool, to the stair's foot, and beside the stair.
    staging(&mut b, Chart::floor([c(4), 0, c(-24)], 8, 8, HALL));
    staging(&mut b, Chart::floor([c(4), 0, c(-30)], 4, 6, HALL));
    // Aft of the pool, under the pier.
    staging(&mut b, Chart::floor([c(-4), 0, c(-30)], 8, 6, HALL));
    // The cellar under the winch deck: X = −12 + x, Z = −30 − y.
    let cellar = staging(&mut b, Chart::floor([c(-12), 0, c(-40)], 24, 10, LOW));
    // Its deckhead, the winch deck's underside: X = −12 + x, Z = −40 + y.
    let cellar_roof = staging(&mut b, Chart::ceiling([c(-12), up, c(-40)], 24, 10, LOW));
    // The winch deck itself, a storey up across the whole back.
    staging(&mut b, Chart::floor([c(-12), up, c(-40)], 24, 10, HALL));

    // ---- The hull ----
    // Port: cell x is Z = −40 + x; row r tops out at 5 m − r cells.
    let port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-40)], 40, H, 20),
    );
    // Starboard: cell x is Z = −x.
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), 0, c(-40)], 40, H, 20),
    );
    // The mouth wall, the airlock's doorway in its middle: X = −12 + x.
    let mouth = b.wall(
        Dir::NegZ,
        [c(-12), 0, 0],
        24,
        H,
        20,
        &[Gap {
            along: 10,
            w: 4,
            h: 4,
        }],
    );
    for &id in &mouth {
        b.base(id, Tile::Staging);
    }
    // The far wall, behind the cellar and the winch deck: X = 12 − x.
    let far = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), 0, c(-40)], 24, H, 10),
    );

    // ---- The weighmaster's booth ----
    // Its counter, facing port across the offer square, 1.25 m tall:
    // cell x is Z = −4 − x.
    let counter = staging(&mut b, Chart::wall(Dir::NegX, [c(8), 0, c(-14)], 10, 2, 6));
    // Its two ends, so the booth is the weighmaster's and not a way
    // round the counter.
    staging(&mut b, Chart::wall(Dir::PosZ, [c(8), 0, c(-14)], 4, 4, 2));
    staging(&mut b, Chart::wall(Dir::NegZ, [c(8), 0, c(-4)], 4, 4, 2));
    // The glass float in the middle of the counter: the handshake.
    b.fixture(counter, Rect::new(5, 0, 1, 1), Verb::Handshake);
    // The scale at the counter's mouth end.
    b.fixture(counter, Rect::new(1, 0, 1, 1), Verb::Press(SCALE));
    // The offer square, the deck in front of the counter.
    b.paint(hall, Rect::new(14, 5, 6, 6), Tile::Offer);

    // ---- The pool rail ----
    // A waist-high rail along the pool's fore edge, facing the mouth: no
    // body leans over the drop. Cell x is X = 4 − x; its deep-lamp lever
    // is on the port end.
    let rail = staging(&mut b, Chart::wall(Dir::PosZ, [c(-4), 0, c(-16)], 8, 2, 4));
    b.fixture(rail, Rect::new(6, 0, 1, 1), Verb::Toggle(DEEP_LAMPS));
    // The same rail down its flanks and across its aft edge.
    staging(&mut b, Chart::wall(Dir::NegX, [c(-4), 0, c(-24)], 8, 2, 4));
    staging(&mut b, Chart::wall(Dir::PosX, [c(4), 0, c(-24)], 8, 2, 4));
    staging(&mut b, Chart::wall(Dir::NegZ, [c(-4), 0, c(-24)], 8, 2, 4));

    // ---- The goods ----
    // The racks: down the port hull of the hall, its foot and its face.
    b.paint(hall, Rect::new(0, 2, 2, 14), Tile::Stock);
    b.paint(port, Rect::new(24, 4, 14, 2), Tile::Stock);
    // The cellar: its back wall, the deck along its foot, and the winch
    // deck's underside over them, where the lamps hang.
    b.paint(cellar, Rect::new(1, 8, 12, 2), Tile::Stock);
    b.paint(far, Rect::new(13, 4, 10, 2), Tile::Stock);
    b.paint(cellar_roof, Rect::new(1, 1, 12, 2), Tile::Stock);

    // ---- The toys ----
    // The lantern lanyard, on the mouth wall to port of the door.
    b.fixture(mouth[0], Rect::new(6, 5, 1, 1), Verb::Toggle(LANTERNS));
    // The smelter's bellows, on the cellar's back wall by the furnace.
    b.fixture(far, Rect::new(4, 5, 1, 1), Verb::Toggle(CRUCIBLE));
    // On the winch deck, on the far wall at hand height off it: the bell's
    // brake, the winch, the foghorn's lanyard.
    b.fixture(far, Rect::new(10, 1, 1, 1), Verb::Toggle(BELL_DOWN));
    b.fixture(far, Rect::new(14, 1, 1, 1), Verb::Press(WINCH));
    b.fixture(far, Rect::new(20, 1, 1, 1), Verb::Press(FOGHORN));

    // ---- Walks ----
    // The stair up the starboard side, rising away from the mouth.
    b.walk([c(8), 0, c(-30)], [c(12), up, c(-24)], Some(Dir::NegZ));
    // The pier, off the winch deck out over the pool.
    b.walk([c(-1), up, c(-30)], [c(1), up, c(-22)], None);
    b.footing(super::footing::NEPTUNE);
    b.finish()
}
