//! **Jupiter's space** (docs/HOSTS.md): the dispatch floor of a gas works
//! at the top of an upside-down space elevator.
//!
//! A gas giant has no ground to anchor a ribbon to, so Jupiter's riser
//! hangs the other way: down from the station, through a hole in this
//! floor, to a buoyed aerostat drinking the cloud deck. The hall is built
//! round that hole. On the structural kit's grid (a 2.5 m module is four
//! cells, a storey is 3 m), with the mouth at the origin and the depth to
//! −Z, in cells:
//!
//! ```text
//!   z   0 ┌────┬─────┤mouth├────────────┐
//!         │foot│                   │rack│   stair: up the port hull,
//!   z  −6 │stair      front floor  │    │   rising away from the mouth
//!         │  ▲ │     ┌─cradle─┐    │stock
//!   z −12 ├────┼──┬──┴parapet┴┬───┤    │   the riser well: x −4..4,
//!         │pump│  │  the well  │   │    │   z −12..−20, no floor; the
//!         │bay │  │  (riser)   │   │    │   car rides down it
//!   z −20 │(gal│  ├────────────┤   │    │
//!         │lery│  │ back floor │   │    │
//!   z −28 │over│──┴─────── back gallery (up) ┤  over the back floor
//!   z −32 └────┴───────────────────────────┘
//!        −12  −8 −4         4   8   12
//! ```
//!
//! - **The cradle** (offer) is the deck in front of the well, where what
//!   goes down the riser is set out; **the meter valve** (handshake) is
//!   on the parapet between the cradle and the drop, beside the lever
//!   that sends the car down.
//! - **The bottle rack** (stock) is the starboard aisle: the hull, the
//!   deck along it, and the pipe rack slung over it a storey up.
//! - **The pump bay** under the port gallery is machinery, not deck.
//! - **The gallery** (a storey up, port and back) is the dispatchers':
//!   the flare's valve, and the bottling filler.

use std::sync::OnceLock;

use super::ship::STOREY;
use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The flare stack's valve, on the back gallery: vent the flare.
pub const FLARE: u8 = 0;
/// The riser car's lever, on the parapet: send the car down the well.
pub const RISER: u8 = 1;
/// The shift bell's pull, by the mouth.
pub const BELL: u8 = 0;
/// The blowdown valve on the back wall, behind the well.
pub const BLOWDOWN: u8 = 1;
/// The bottling filler on the port gallery: it thunks out a full bottle.
pub const FILLER: u8 = 2;

/// Wall charts are four cells tall on either storey.
const H: u8 = 4;

/// Clear air over the decks.
const REACH: u8 = 4;

/// Jupiter's net.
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
    // The front floor, mouth to well, starboard of the stair.
    let front = staging(&mut b, Chart::floor([c(-8), 0, c(-12)], 20, 12, REACH));
    // The stair's foot, by the mouth.
    staging(&mut b, Chart::floor([c(-12), 0, c(-6)], 4, 6, REACH));
    // The walk beside the well, port, in front of the pump bay.
    staging(&mut b, Chart::floor([c(-8), 0, c(-32)], 4, 20, REACH));
    // The starboard aisle behind the cradle, to the back wall.
    let aisle = staging(&mut b, Chart::floor([c(4), 0, c(-32)], 8, 20, REACH));
    // The back floor, behind the well, under the back gallery.
    staging(&mut b, Chart::floor([c(-4), 0, c(-32)], 8, 12, REACH));

    // ---- The hull ----
    let port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-32)], 32, H, REACH),
    );
    let rack = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), 0, c(-32)], 32, H, REACH),
    );
    let back = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), 0, c(-32)], 24, H, REACH),
    );
    // The mouth wall, the airlock's doorway in its middle.
    for id in b.wall(
        Dir::NegZ,
        [c(-12), 0, 0],
        24,
        H,
        REACH,
        &[Gap {
            along: 10,
            w: 4,
            h: H,
        }],
    ) {
        b.base(id, Tile::Staging);
    }
    // The parapet: a waist-high wall along the well's near edge, facing
    // the cradle. Its first cell is its starboard end.
    let parapet = staging(&mut b, Chart::wall(Dir::PosZ, [c(-4), 0, c(-12)], 8, 2, 6));

    // ---- The gallery, a storey up ----
    staging(&mut b, Chart::floor([c(-12), up, c(-32)], 4, 20, REACH));
    staging(&mut b, Chart::floor([c(-8), up, c(-32)], 20, 4, REACH));
    let control = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), up, c(-32)], 24, H, REACH),
    );
    let filler = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), up, c(-32)], 20, H, REACH),
    );
    // The pipe rack slung over the starboard aisle: what hangs is hung
    // from it. Its first row is at the back.
    let overhead = staging(&mut b, Chart::ceiling([c(8), up, c(-28)], 4, 26, REACH));

    // ---- The trade ----
    // The bottle rack: goods hung on the starboard hull (its first cell
    // is at the mouth), the deck along its foot, and the pipe rack over
    // both.
    b.paint(rack, Rect::new(3, 0, 24, 2), Tile::Stock);
    b.paint(front, Rect::new(17, 2, 3, 10), Tile::Stock);
    b.paint(aisle, Rect::new(5, 0, 3, 14), Tile::Stock);
    b.paint(overhead, Rect::new(2, 2, 2, 22), Tile::Stock);
    // The cradle, in front of the well: what goes down the riser.
    b.paint(front, Rect::new(4, 5, 8, 7), Tile::Offer);

    // ---- The hardware ----
    // The meter valve and the riser's lever, on the parapet.
    b.fixture(parapet, Rect::new(2, 0, 1, 1), Verb::Handshake);
    b.fixture(parapet, Rect::new(5, 0, 1, 1), Verb::Toggle(RISER));
    // The shift bell's pull, on the port hull by the stair's foot (the
    // wall's first cell is at the back).
    b.fixture(port, Rect::new(29, 1, 1, 1), Verb::Press(BELL));
    // The blowdown valve, on the back wall behind the well (its first
    // cell is at starboard).
    b.fixture(back, Rect::new(11, 1, 1, 1), Verb::Press(BLOWDOWN));
    // The flare's valve, on the back gallery by the control desk.
    b.fixture(control, Rect::new(2, 1, 1, 1), Verb::Toggle(FLARE));
    // The bottling filler, on the port gallery.
    b.fixture(filler, Rect::new(6, 1, 1, 1), Verb::Press(FILLER));

    // ---- Walks ----
    // The stair up the port hull, rising away from the mouth to the
    // gallery at z −12.
    b.walk([c(-12), 0, c(-12)], [c(-8), up, c(-6)], Some(Dir::NegZ));
    b.footing(super::footing::JUPITER);
    b.finish()
}
