//! **Saturn's space** (docs/HOSTS.md): the breaking yard's bazaar.
//!
//! A hall welded out of freighter hulks, laid out on the structural kit's
//! own grid (a 2.5 m module is four cells, a storey is 3 m). Its mouth is
//! the origin; x runs −12..12 cells across, depth 0..−32 cells.
//!
//! ```text
//!   z   0 ┌──────┬──┤mouth├──────────────┐
//!         │ foot │                 │gal-│   stair: up the port aisle,
//!   z  −6 │stair │      front      │lery│   rising away from the mouth
//!   z −12 ├──────┼───────┬─────────┤    │
//!         │under │  the  │  back   │stock   mezzanine over the port
//!         │ the  │  pit  │  hall   │    │   aisle, z −12..−32, up a storey
//!         │mezz. │(no    │ (offer) │    │
//!   z −24 │      ├───────┤         │    │
//!   z −28 │      │crusher│         ├────┤   balcony across the back,
//!   z −32 └──────┴───────┴─────────┴────┘   z −28..−32, up a storey
//!        −12    −8       0         8   12
//! ```
//!
//! Off the starboard hull, through a doorway at z −28..−24, the
//! **furniture yard**: a one-storey bay, x 12..32 and z −32..−16, whose
//! two lots are stock sized for couches and beds. A piece is shelved by
//! its bulk (`barter::stock_tiles`), so the yard gets the furniture and
//! the jewellery wall keeps the small goods.
//!
//! The pit (x −8..0, z −12..−24) has no floor chart: it is a hole the
//! scrap heaps sit in, a metre and a half under the deck, and the crane
//! magnet works over it; behind it the crusher stands on ground that is
//! no chart either. The starboard aisle is the jewellery wall: the
//! wall, the deck along it, and the gallery deckhead over it are stock.
//! The weighbridge in the back hall is the offer, and the tally hopper on
//! the back wall under the baron's balcony is the handshake.

use std::sync::OnceLock;

use super::ship::STOREY;
use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// Wall charts are four cells tall on either storey.
const H: u8 = 4;

/// Clear air over the deck and the walkways: the aisles' deckheads and
/// the balcony stand a storey up.
const REACH: u8 = 4;

/// Saturn's net.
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
    // The back hall, round the pit's starboard side to the back wall.
    let back = staging(&mut b, Chart::floor([0, 0, c(-32)], 12, 20, REACH));
    // Under the mezzanine, beside the pit.
    staging(&mut b, Chart::floor([c(-12), 0, c(-32)], 4, 20, REACH));
    // The mezzanine over it, a storey up.
    staging(&mut b, Chart::floor([c(-12), up, c(-32)], 4, 20, REACH));
    // The gallery deckhead over the starboard aisle: the lamps' shelf.
    let gallery = staging(&mut b, Chart::ceiling([c(8), up, c(-28)], 4, 28, REACH));
    // The front hall, mouth to pit.
    let front = staging(&mut b, Chart::floor([c(-8), 0, c(-12)], 20, 12, REACH));
    // The hull, port and starboard.
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-32)], 32, H, REACH),
    );
    // The starboard hull is the jewellery wall, with the yard's doorway
    // cut through it near the back (z −28..−24).
    let starboard = b.wall(
        Dir::NegX,
        [c(12), 0, c(-32)],
        32,
        H,
        REACH,
        &[Gap {
            along: 4,
            w: 4,
            h: H,
        }],
    );
    for &id in &starboard {
        b.base(id, Tile::Staging);
    }
    let jewels = starboard[1];
    // The back wall, under the balcony.
    let counter = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), 0, c(-32)], 24, H, REACH),
    );
    // The mouth wall, the airlock's doorway in its middle.
    let mouth = b.wall(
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
    );
    for &id in &mouth {
        b.base(id, Tile::Staging);
    }
    // The stair's foot, by the mouth.
    staging(&mut b, Chart::floor([c(-12), 0, c(-6)], 4, 6, REACH));
    // The baron's balcony across the back, a storey up.
    staging(&mut b, Chart::floor([c(-8), up, c(-32)], 20, 4, REACH));
    // The back wall over the balcony, round the great window.
    let throne = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), up, c(-32)], 24, H, REACH),
    );
    // The port hull over the mezzanine: the crane's controls.
    let crane = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), up, c(-32)], 20, H, REACH),
    );

    // ---- The furniture yard ----
    // A bay off the starboard side, through the doorway: x 12..32, z
    // −32..−16, a storey high under its own deckhead. Its floor's first
    // cell is at its port, mouthward corner, by the hall.
    let yard = staging(&mut b, Chart::floor([c(12), 0, c(-32)], 20, 16, REACH));
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(32), 0, c(-32)], 16, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(12), 0, c(-32)], 20, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegZ, [c(12), 0, c(-16)], 20, H, REACH),
    );
    // The hall's hull, seen from the yard, round the doorway.
    let inner = b.wall(
        Dir::PosX,
        [c(12), 0, c(-32)],
        16,
        H,
        REACH,
        &[Gap {
            along: 4,
            w: 4,
            h: H,
        }],
    );
    for &id in &inner {
        b.base(id, Tile::Staging);
    }

    // ---- The market ----
    // The jewellery wall: hung goods along the starboard hull (its first
    // cell is at the mouth), the deck along its foot, and the gallery's
    // deckhead over both (its first row is at the back).
    b.paint(jewels, Rect::new(3, 0, 21, 2), Tile::Stock);
    b.paint(front, Rect::new(17, 3, 3, 9), Tile::Stock);
    b.paint(back, Rect::new(9, 0, 3, 12), Tile::Stock);
    b.paint(gallery, Rect::new(1, 3, 3, 22), Tile::Stock);
    // The yard's two lots, either side of a cross aisle that runs in
    // from the doorway; an aisle along the hall's hull links them, and a
    // strip along the yard's front and back walls is the yard's own junk.
    // The bulky goods come here first (`barter::stock_tiles`).
    b.paint(yard, Rect::new(3, 2, 15, 5), Tile::Stock);
    b.paint(yard, Rect::new(3, 9, 15, 5), Tile::Stock);
    // The weighbridge, in the back hall beside the pit.
    b.paint(back, Rect::new(1, 8, 6, 6), Tile::Offer);
    // The tally hopper, on the back wall facing the weighbridge (the
    // wall's first cell is at its starboard end).
    b.fixture(counter, Rect::new(7, 2, 1, 1), Verb::Handshake);

    // ---- The toys ----
    // The crusher's red button, on the back wall beside its maw.
    b.fixture(counter, Rect::new(12, 2, 1, 1), Verb::Press(1));
    // The crane's cab on the mezzanine: drop the magnet's load, and the
    // claw that hauls a hulk's nose over the pit.
    b.fixture(crane, Rect::new(8, 2, 1, 1), Verb::Press(0));
    b.fixture(crane, Rect::new(10, 2, 1, 1), Verb::Toggle(3));
    // The jewellery wall's display lights, by the mouth.
    b.fixture(jewels, Rect::new(1, 2, 1, 1), Verb::Toggle(0));
    // The repo siren, beside the doorway (the wall's first cell is at
    // port).
    b.fixture(mouth[0], Rect::new(8, 2, 1, 1), Verb::Toggle(1));
    // On the balcony: the storm shutters over the great window, and the
    // baron's gong.
    // (the wall's first cell is at starboard; the window is its middle).
    b.fixture(throne, Rect::new(1, 2, 1, 1), Verb::Toggle(2));
    b.fixture(throne, Rect::new(21, 2, 1, 1), Verb::Press(2));

    // ---- Walks ----
    // The stair up the port aisle, rising away from the mouth to the
    // mezzanine at z −12.
    b.walk([c(-12), 0, c(-12)], [c(-8), up, c(-6)], Some(Dir::NegZ));
    b.footing(super::footing::SATURN);
    b.finish()
}
