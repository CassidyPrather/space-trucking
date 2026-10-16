//! **The pump's space** (docs/HOSTS.md): the All-Night, a service stop on
//! a road nobody drew, met in transit. Its look is
//! `crates/cabin/src/poi/pump.rs`.
//!
//! *Fuel, snacks, flickering sign. Nobody knows who runs it*
//! (`sim::encounter`). A roadside gas station somebody built inside a
//! pressurised hangar and walked away from with the lights on: a
//! forecourt under a canopy, one pump island, a little shop behind glass
//! with its fridges humming, a restroom, and up the outside stair an
//! office whose lamp has never once been switched off. Every machine in
//! it still works. Nobody is here.
//!
//! The sim's business with it is small (`Sim::pump_handshake`): the
//! handshake tops the tanks up once per encounter, and sells whatever
//! stands on the bin bay to the vending shelf at
//! [`barter::PUMP_VALUE`](crate::sim::barter::PUMP_VALUE) — a bag of
//! rubbish or a stack of boxes for a snack, no questions asked. The shelf
//! stocks snacks and drums of oil (`Sim::call_room`'s gas-station arm):
//! on top of the shop's gondola, at hand height, and on the oil bench
//! outside its glass, both raised decks a body walks round, not over.
//!
//! On the 2.5 m module (four cells); the mouth is the origin, the depth
//! runs to −Z, x is −12..12 cells across.
//!
//! ```text
//!   z −36 ┌──────────────────┬──────┬──────┐  the office is a storey up,
//!         │  fridges         │ stair│ rest │  over the shop, the stair
//!         │ ┌▒▒▒▒┬┐ gondola  │  ▲   │ room │  head and the restroom
//!         │ └▒▒▒▒┴┘ (stock)  │  ▲   │      │  (▒ its top, ┬┴ the endcap)
//!   z −24 ├──booth──door─────┤  ▲   ├─door─┤
//!         │▒▒▒▒ oil bench (stock)        │
//!   z −18 │    ┌─┐                       │
//!         │    │▓│ the pump island       │  the canopy over it, 5 m up
//!         │    │▓│                       │
//!   z  −8 │    └─┘              bin bay  │  (offer)
//!         │                     (offer)  │
//!   z   0 └────────────┤mouth├───────────┘
//!       x −12  x −6 −2 x −2  x 2       x 12
//! ```

use std::sync::OnceLock;

use super::{Build, Gap, c};
use crate::sim::cargo::Category;
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The office's deck, and the shop's ceiling, fine units: one storey,
/// 3 m.
pub const LOFT: i32 = 1229;

/// The office's ceiling, fine units: 6 m.
pub const OFFICE_ROOF: i32 = 2 * LOFT;

/// The hangar's roof over the forecourt, fine units: 7.5 m.
pub const ROOF: i32 = c(12);

/// A storey's wall chart, cells.
const H: u8 = 4;

/// The top of the shop's gondola, fine units: 1.084 m, a hair over the
/// display counters' lids (1.083 m) it is drawn as.
pub const GONDOLA: i32 = 444;

/// The top of the oil bench outside the shop, fine units: 0.52 m, a hair
/// over its rack's lid (0.518 m).
pub const BENCH: i32 = 213;

/// Toggle bits and press numbers, shared with the look.
pub mod verbs {
    /// The sign: the big wordless fuel drop over the canopy buzzes on.
    pub const SIGN: u8 = 0;
    /// The restroom's light.
    pub const RESTROOM: u8 = 1;
    /// The night shutter over the booth window rolls down.
    pub const SHUTTER: u8 = 2;
    /// The office's monitors: the cameras that watch the forecourt for
    /// nobody come on.
    pub const MONITORS: u8 = 3;
    /// Press: the vending machine by the shop door drops a can.
    pub const VEND: u8 = 0;
    /// Press: thump the canopy's leg and the dead tube flares, once.
    pub const TUBE: u8 = 1;
    /// Press: the pump's counter spins.
    pub const COUNTER: u8 = 2;
    /// Press: the bell on the booth window's tray. Nobody comes; a light
    /// goes on in the back, and off again.
    pub const BELL: u8 = 3;
}

/// The pump's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

fn staging(b: &mut Build, chart: Chart) -> u8 {
    b.chart(chart.based(Tile::Staging))
}

fn walls(
    b: &mut Build,
    facing: Dir,
    lo: [i32; 3],
    w: u8,
    h: u8,
    reach: u8,
    gaps: &[Gap],
) -> Vec<u8> {
    let ids = b.wall(facing, lo, w, h, reach, gaps);
    for &id in &ids {
        b.base(id, Tile::Staging);
    }
    ids
}

#[allow(clippy::too_many_lines)] // a floor plan, read top to bottom
fn build() -> Net {
    let mut b = Build::new();
    let canopy = 7; // the forecourt's reach: up to the canopy, 4.4 m
    let storey = 4; // a room's reach: up to its ceiling, 3 m

    // ---- The shop's goods, laid first so the sheet offers them first ----
    // The gondola down the shop's middle, X −10..−6, Z −29..−31: two
    // display counters back to back, their lids the shelf. Cell (x, y)
    // is X = −10 + x, Z = −29 − y. The snack rack for its endcap
    // (X −6..−5) is sloped: no deck there.
    let gondola = staging(
        &mut b,
        Chart::floor([c(-10), GONDOLA, c(-31)], 4, 2, 3).leaning(Category::Food),
    );
    // Each leans to its own goods (`Chart::lean`): the snacks to the
    // gondola, the cans to the bench, whichever is the smaller.
    // The oil bench outside, against the shop's glass from the port wall
    // to the booth window, X −12..−8, Z −23..−24. Cell x is X = −12 + x.
    let bench = staging(
        &mut b,
        Chart::floor([c(-12), BENCH, c(-24)], 4, 1, 6).leaning(Category::Fuel),
    );

    // ---- The forecourt, round the pump island (x −6..−2, z −8..−18) ----
    // By the mouth, wall to wall: cell (x, y) is X = −12 + x, Z = −y.
    let apron = staging(&mut b, Chart::floor([c(-12), 0, c(-8)], 24, 8, canopy));
    // Either side of the island.
    staging(&mut b, Chart::floor([c(-12), 0, c(-18)], 6, 10, canopy));
    staging(&mut b, Chart::floor([c(-2), 0, c(-18)], 14, 10, canopy));
    // Past it, along the shop's front, and the strip under its glass
    // starboard of the oil bench.
    staging(&mut b, Chart::floor([c(-12), 0, c(-23)], 24, 5, canopy));
    staging(&mut b, Chart::floor([c(-8), 0, c(-24)], 20, 1, canopy));
    // The bench's front and its starboard end, knee high: a body walks
    // up to it, not through it.
    staging(&mut b, Chart::wall(Dir::PosZ, [c(-12), 0, c(-23)], 4, 1, 4));
    staging(&mut b, Chart::wall(Dir::PosX, [c(-8), 0, c(-24)], 1, 1, 4));
    // The hangar's roof.
    staging(&mut b, Chart::ceiling([c(-12), ROOF, c(-24)], 24, 24, 12));

    // ---- The pump island: its four faces, 2.5 m tall ----
    // Port face (cell x is Z = −8 − x), starboard face toward the mouth's
    // lane (cell x is Z = −18 + x), and its nose toward the mouth (cell
    // x is X = −2 − x).
    staging(&mut b, Chart::wall(Dir::NegX, [c(-6), 0, c(-18)], 10, H, 6));
    let island_stbd = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-2), 0, c(-18)], 10, H, 14),
    );
    let island_nose = staging(&mut b, Chart::wall(Dir::PosZ, [c(-6), 0, c(-8)], 4, H, 8));
    staging(&mut b, Chart::wall(Dir::NegZ, [c(-6), 0, c(-18)], 4, H, 6));

    // ---- The hangar's walls ----
    // The mouth: the airlock's doorway in its middle. Cell x is
    // X = −12 + x.
    let mouth = walls(
        &mut b,
        Dir::NegZ,
        [c(-12), 0, 0],
        24,
        H,
        24,
        &[Gap {
            along: 10,
            w: 4,
            h: H,
        }],
    );
    // Port and starboard, two storeys and a half of them.
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-24)], 24, 12, 24),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), 0, c(-24)], 24, 12, 24),
    );

    // ---- The building at the back: shop, stair, restroom ----
    // Its face to the forecourt, the ground storey (gaps count from
    // port; on each chart, cell x runs from its starboard end).
    // The shop's door (X −3..−1) and the restroom's (X 8..10); the
    // stair's foot (X 4..8) is open to the roof of its well.
    let face = walls(
        &mut b,
        Dir::PosZ,
        [c(-12), 0, c(-24)],
        24,
        H,
        6,
        &[
            Gap {
                along: 9,
                w: 2,
                h: 3,
            },
            Gap {
                along: 16,
                w: 4,
                h: H,
            },
            Gap {
                along: 20,
                w: 2,
                h: 3,
            },
        ],
    );
    // Its face a storey up, the office's windows over the forecourt.
    staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), LOFT, c(-24)], 24, H, 6),
    );

    // ---- The shop: X −12..4, Z −24..−36, under a 3 m ceiling ----
    // Its floor round the gondola's foot (X −10..−5, Z −29..−31): the
    // front aisle, the back aisle along the fridges, and the two ends.
    staging(&mut b, Chart::floor([c(-12), 0, c(-29)], 16, 5, storey));
    staging(&mut b, Chart::floor([c(-12), 0, c(-36)], 16, 5, storey));
    staging(&mut b, Chart::floor([c(-12), 0, c(-31)], 2, 2, storey));
    staging(&mut b, Chart::floor([c(-5), 0, c(-31)], 9, 2, storey));
    // The gondola's sides and ends, endcap and all, knee high.
    staging(&mut b, Chart::wall(Dir::PosZ, [c(-10), 0, c(-29)], 5, 1, 4));
    staging(&mut b, Chart::wall(Dir::NegZ, [c(-10), 0, c(-31)], 5, 1, 4));
    staging(&mut b, Chart::wall(Dir::NegX, [c(-10), 0, c(-31)], 2, 1, 2));
    staging(&mut b, Chart::wall(Dir::PosX, [c(-5), 0, c(-31)], 2, 1, 4));
    staging(
        &mut b,
        Chart::ceiling([c(-12), LOFT, c(-36)], 16, 12, storey),
    );
    // Its glass front from inside (cell x is X = −12 + x), its back
    // wall where the fridges stand (cell x is X = 4 − x), and its sides.
    walls(
        &mut b,
        Dir::NegZ,
        [c(-12), 0, c(-24)],
        16,
        H,
        12,
        &[Gap {
            along: 9,
            w: 2,
            h: 3,
        }],
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), 0, c(-36)], 16, H, 12),
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-36)], 12, H, 16),
    );
    staging(&mut b, Chart::wall(Dir::NegX, [c(4), 0, c(-36)], 12, H, 16));

    // ---- The stair: X 4..8, rising toward −Z to the office ----
    // Its foot on the forecourt's own ground, then the flight.
    staging(&mut b, Chart::floor([c(4), 0, c(-26)], 4, 2, storey));
    b.walk([c(4), 0, c(-32)], [c(8), LOFT, c(-26)], Some(Dir::NegZ));
    staging(&mut b, Chart::wall(Dir::PosX, [c(4), 0, c(-32)], 8, H, 4));

    // ---- The restroom: X 8..12, Z −24..−32 ----
    // Cell (x, y) is X = 8 + x, Z = −24 − y.
    staging(&mut b, Chart::floor([c(8), 0, c(-32)], 4, 8, storey));
    staging(&mut b, Chart::ceiling([c(8), LOFT, c(-32)], 4, 8, storey));
    // Its walls: port (cell x is Z = −32 + x), the back (cell x is
    // X = 12 − x), and its side of the front (cell x is X = 8 + x).
    let loo = staging(&mut b, Chart::wall(Dir::PosX, [c(8), 0, c(-32)], 8, H, 4));
    staging(&mut b, Chart::wall(Dir::PosZ, [c(8), 0, c(-32)], 4, H, 8));
    walls(
        &mut b,
        Dir::NegZ,
        [c(8), 0, c(-24)],
        4,
        H,
        8,
        &[Gap {
            along: 0,
            w: 2,
            h: 3,
        }],
    );

    // ---- The office, a storey up ----
    // Over the shop (cell (x, y) is X = −12 + x, Z = −24 − y), across
    // the stair's head, and over the restroom.
    staging(&mut b, Chart::floor([c(-12), LOFT, c(-36)], 16, 12, storey));
    staging(&mut b, Chart::floor([c(4), LOFT, c(-36)], 8, 4, storey));
    staging(&mut b, Chart::floor([c(8), LOFT, c(-32)], 4, 8, storey));
    staging(
        &mut b,
        Chart::ceiling([c(-12), OFFICE_ROOF, c(-36)], 24, 12, storey),
    );
    // Its walls: the front from inside (cell x is X = −12 + x), the back
    // with the window in it (cell x is X = 12 − x), port and starboard.
    staging(
        &mut b,
        Chart::wall(Dir::NegZ, [c(-12), LOFT, c(-24)], 24, H, 12),
    );
    let desk = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), LOFT, c(-36)], 24, H, 12),
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), LOFT, c(-36)], 12, H, 24),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), LOFT, c(-36)], 12, H, 24),
    );

    // ---- Trade ----
    // The gondola's whole top, both faces: snacks and cans at hand
    // height under the shop's lights. Then the oil bench outside the
    // glass, one can to a bay.
    b.paint(gondola, Rect::new(0, 0, 4, 2), Tile::Stock);
    b.paint(bench, Rect::new(0, 0, 4, 1), Tile::Stock);
    // The bin bay, to starboard of the mouth: X 6..11, Z −2..−6.
    b.paint(apron, Rect::new(18, 2, 5, 4), Tile::Offer);

    // ---- Hardware ----
    // The island's lane side: the first pump's coupling (the handshake,
    // Z −6.25..−6.875) and the second's counter (Z −9.375..−10). The
    // canopy's leg, on the island's nose.
    b.fixture(island_stbd, Rect::new(7, 2, 1, 1), Verb::Handshake);
    b.fixture(
        island_stbd,
        Rect::new(2, 2, 1, 1),
        Verb::Press(verbs::COUNTER),
    );
    b.fixture(island_nose, Rect::new(1, 1, 1, 1), Verb::Press(verbs::TUBE));
    // The sign's breaker, on the mouth wall to port of the door.
    b.fixture(mouth[0], Rect::new(8, 2, 1, 1), Verb::Toggle(verbs::SIGN));
    // The shop's face. Port of the door (cell x is X = −3 − x): the
    // booth window's bell and its shutter's crank (X −8..−4), the crank
    // at the window's port jamb, clear of the oil bench.
    // Starboard of it (cell x is X = 4 − x): the vending machine's
    // coin plate (X 1..4).
    b.fixture(face[0], Rect::new(1, 2, 1, 1), Verb::Press(verbs::BELL));
    b.fixture(face[0], Rect::new(4, 2, 1, 1), Verb::Toggle(verbs::SHUTTER));
    b.fixture(face[2], Rect::new(3, 2, 1, 1), Verb::Press(verbs::VEND));
    // The restroom's light, inside its door.
    b.fixture(loo, Rect::new(5, 2, 1, 1), Verb::Toggle(verbs::RESTROOM));
    // The office's desk, against its back wall.
    b.fixture(desk, Rect::new(18, 2, 1, 1), Verb::Toggle(verbs::MONITORS));

    b.footing(super::footing::PUMP);
    b.finish()
}
