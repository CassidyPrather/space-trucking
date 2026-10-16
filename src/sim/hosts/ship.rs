//! The ship's net (docs/SHIP.md, "The ship").
//!
//! Laid out on the structural kit's own grid: a module is 2.5 m, four
//! cells, and a storey is 3 m. The ship's frame is Y-up with the bow at
//! −Z and starboard at +X; x runs −8..8 cells (four modules abeam) and z
//! −14..14 (bow to stern). Every wall is a whole number of modules.
//!
//! ```text
//!            z −14 ┌──nose──┐          upper deck: the bridge
//!            z −10 ┌┴────────┴┐
//!            z −6  │P│ well │S│        P/S: mezzanines over the aisles
//!   port airlock ▶ │ │      │ │ ◀ starboard airlock (z −6..−2)
//!     (z −2..2)    │ │      │/│        the stair climbs the starboard aisle
//!            z  6  └─┤furnace├─┘       aft loft over the furnace's fore half
//!            z 14    └───────┘
//! ```

use std::sync::OnceLock;

use super::{Build, CELL, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The upper deck's height, fine units: one storey, 3 m.
pub const STOREY: i32 = 1229;

/// Wall charts are four cells tall on either deck.
const H: u8 = 4;

/// Where the port airlock's mouth is, in the ship's fine units: where a
/// docked host's own origin stands, its depth running to −X.
pub const PORT_MOUTH: [i32; 3] = [-9 * CELL, 0, 0];

/// Where the starboard airlock's mouth is; a docked event runs to +X.
pub const STARBOARD_MOUTH: [i32; 3] = [9 * CELL, 0, -4 * CELL];

/// The ship's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

#[allow(clippy::too_many_lines)] // a floor plan, read top to bottom
fn build() -> Net {
    let mut b = Build::new();
    let up = STOREY;

    // ---- Lower deck ----
    // The hold: an aisle either side of the well, the well open to the
    // deckhead two storeys up.
    b.chart(Chart::floor([c(-8), 0, c(-6)], 4, 12, 4));
    b.chart(Chart::floor([c(-4), 0, c(-6)], 8, 12, 9));
    // The starboard aisle's aft half is the stair.
    b.chart(Chart::floor([c(4), 0, c(-6)], 4, 6, 4));
    b.chart(Chart::ceiling([c(-8), up, c(-6)], 4, 12, 4));
    b.chart(Chart::ceiling([c(4), up, c(-6)], 4, 6, 4));
    // The fore section, under the bridge.
    b.chart(Chart::floor([c(-4), 0, c(-10)], 8, 4, 4));
    b.chart(Chart::ceiling([c(-4), up, c(-10)], 8, 4, 4));
    b.chart(Chart::wall(Dir::PosZ, [c(-4), 0, c(-10)], 8, H, 4));
    b.chart(Chart::wall(Dir::PosX, [c(-4), 0, c(-10)], 4, H, 8));
    b.chart(Chart::wall(Dir::NegX, [c(4), 0, c(-10)], 4, H, 8));
    // The aisles' fore and aft ends.
    b.chart(Chart::wall(Dir::PosZ, [c(-8), 0, c(-6)], 4, H, 12));
    b.chart(Chart::wall(Dir::PosZ, [c(4), 0, c(-6)], 4, H, 12));
    b.chart(Chart::wall(Dir::NegZ, [c(-8), 0, c(6)], 4, H, 12));
    b.chart(Chart::wall(Dir::NegZ, [c(4), 0, c(6)], 4, H, 12));
    // The hull, port: the airlock in the middle.
    b.wall(
        Dir::PosX,
        [c(-8), 0, c(-6)],
        12,
        H,
        16,
        &[Gap {
            along: 4,
            w: 4,
            h: H,
        }],
    );
    // The hull, starboard: the airlock at the fore end, and the latch
    // that shuts it on whatever is alongside.
    let stbd = b.wall(
        Dir::NegX,
        [c(8), 0, c(-6)],
        12,
        H,
        16,
        &[Gap {
            along: 0,
            w: 4,
            h: H,
        }],
    );
    b.fixture(stbd[0], Rect::new(7, H - 2, 1, 1), Verb::Latch);
    // The furnace bulkhead, hold side, and its door.
    b.wall(
        Dir::NegZ,
        [c(-4), 0, c(6)],
        8,
        H,
        12,
        &[Gap {
            along: 2,
            w: 4,
            h: 3,
        }],
    );

    // ---- The furnace room ----
    let furnace = b.chart(Chart::floor([c(-4), 0, c(6)], 8, 8, 4));
    // The hopper is the aft half of its deck: the chart's first rows are
    // its aft end.
    b.paint(furnace, Rect::new(0, 0, 8, 4), Tile::Consume);
    b.chart(Chart::ceiling([c(-4), up, c(6)], 8, 8, 4));
    b.chart(Chart::wall(Dir::NegZ, [c(-4), 0, c(14)], 8, H, 8));
    b.chart(Chart::wall(Dir::PosX, [c(-4), 0, c(6)], 8, H, 8));
    b.chart(Chart::wall(Dir::NegX, [c(4), 0, c(6)], 8, H, 8));
    b.wall(
        Dir::PosZ,
        [c(-4), 0, c(6)],
        8,
        H,
        6,
        &[Gap {
            along: 2,
            w: 4,
            h: 3,
        }],
    );

    // ---- Upper deck ----
    // The bridge, forward, open aft over the well.
    let bridge = b.chart(Chart::floor([c(-8), up, c(-10)], 16, 4, 4));
    let nose = b.chart(Chart::floor([c(-4), up, c(-14)], 8, 4, 4));
    // The helm's footing: the flight desk fills the nose between its
    // wings, and the pilot's chair stands square to it with its back
    // over the bridge's fore row. Nothing berths there — the yard's
    // rubbish included, which used to stand ruined armchairs in the
    // pilot's legroom and crates half inside the desk. A floor chart's
    // first row is its aft edge.
    b.paint(nose, Rect::new(1, 0, 6, 4), Tile::Fixture);
    b.paint(bridge, Rect::new(7, 3, 2, 1), Tile::Fixture);
    b.chart(Chart::ceiling([c(-8), 2 * up, c(-10)], 16, 4, 4));
    b.chart(Chart::ceiling([c(-4), 2 * up, c(-14)], 8, 4, 4));
    b.chart(Chart::wall(Dir::PosZ, [c(-4), up, c(-14)], 8, H, 8));
    b.chart(Chart::wall(Dir::PosX, [c(-4), up, c(-14)], 4, H, 8));
    b.chart(Chart::wall(Dir::NegX, [c(4), up, c(-14)], 4, H, 8));
    b.chart(Chart::wall(Dir::PosZ, [c(-8), up, c(-10)], 4, H, 4));
    b.chart(Chart::wall(Dir::PosZ, [c(4), up, c(-10)], 4, H, 4));
    b.chart(Chart::wall(Dir::PosX, [c(-8), up, c(-10)], 4, H, 16));
    b.chart(Chart::wall(Dir::NegX, [c(8), up, c(-10)], 4, H, 16));
    // The mezzanines.
    b.chart(Chart::floor([c(-8), up, c(-6)], 4, 12, 4));
    b.chart(Chart::floor([c(4), up, c(-6)], 4, 6, 4));
    b.chart(Chart::ceiling([c(-8), 2 * up, c(-6)], 4, 12, 4));
    b.chart(Chart::ceiling([c(4), 2 * up, c(-6)], 4, 12, 4));
    b.chart(Chart::wall(Dir::PosX, [c(-8), up, c(-6)], 12, H, 16));
    b.chart(Chart::wall(Dir::NegX, [c(8), up, c(-6)], 12, H, 16));
    // The well's own deckhead.
    b.chart(Chart::ceiling([c(-4), 2 * up, c(-6)], 8, 12, 9));
    // The aft loft.
    b.chart(Chart::floor([c(-8), up, c(6)], 16, 4, 4));
    b.chart(Chart::ceiling([c(-8), 2 * up, c(6)], 16, 4, 4));
    b.chart(Chart::wall(Dir::NegZ, [c(-8), up, c(10)], 16, H, 4));
    b.chart(Chart::wall(Dir::PosX, [c(-8), up, c(6)], 4, H, 16));
    b.chart(Chart::wall(Dir::NegX, [c(8), up, c(6)], 4, H, 16));

    // ---- Walks ----
    // The airlock collars.
    b.walk([c(-9), 0, c(-2)], [c(-8), 0, c(2)], None);
    b.walk([c(8), 0, c(-6)], [c(9), 0, c(-2)], None);
    // The stair: up the starboard aisle, rising toward the bow.
    b.walk([c(4), 0, 0], [c(8), up, c(6)], Some(Dir::NegZ));
    // The lower deck's aft corners of the aisles, beside the bulkhead
    // door, are ordinary floor already; the stair head lands on the
    // mezzanine at z = 0.
    b.footing(super::footing::SHIP);
    b.finish()
}
