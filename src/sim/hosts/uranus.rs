//! **Uranus's space** (docs/HOSTS.md): the Tipped Works, the cold works
//! where the system's cold is made and canned — and, like its planet,
//! lying on its side. Its look is `crates/cabin/src/poi/uranus.rs`.
//!
//! Uranus makes water, salt, the complex chemicals, reactor fuel, gems
//! off its broken moons and the paint that glows (docs/ECONOMY.md 4.2);
//! it buys tools and cheap food. The works was built as a tower and fell
//! over with everything bolted in it; the crew laid a new deck across
//! what used to be a wall and went on working. So the hall has two ups:
//! the one you stand in, and the one its old fittings still keep.
//!
//! Laid out on the structural kit's 2.5 m module (four cells). The mouth
//! is the origin; the depth runs to −Z; x is −12..12 cells across.
//!
//! ```text
//!   z −40 ┌───────────────────────────┐   the gallery across the back,
//!         │ counter · canning · lamps │   3 m up, over the counter and the
//!   z −32 ├────┬─────────────┬────────┤   canning line; the great window
//!         │the │             │ tank   │   onto the planet above it
//!   z −28 │cold│  weigh      │ farm   │
//!         │well│  plate      │ under  │   the side gallery, 3 m up, over
//!         │    │  (offer)    │gallery │   the tank farm
//!   z −15 │    │             ├────────┤
//!   z −12 │ ▼▼ │             │stair ▲ │   ▼: the well's steps, down 1.25 m
//!   z  −8 ├────┘             │      ▲ │   ▲: the gallery stair, rising −Z
//!         │  the frost porch          │
//!   z   0 └─────────┤mouth├───────────┘
//!       x −12      x −4      x 8    x 12
//! ```
//!
//! The cold well is the shelf: its floor, its long frosted wall (the cold
//! bank), and the lamp rail under the back gallery. The weigh plate in
//! the middle of the hall is the offer; the cold spindle on the
//! foreman's counter, under the back gallery, is the handshake.

use std::sync::OnceLock;

use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The galleries' deck, fine units: one storey, 3 m.
pub const LOFT: i32 = 1229;

/// The hall's roof, fine units: 7.5 m.
pub const ROOF: i32 = c(12);

/// The cold well's floor, fine units: 1.25 m below the deck.
pub const PIT: i32 = -c(2);

/// A ground wall chart's height, cells: 2.5 m.
const H: u8 = 4;

/// Toggle bits and press numbers, shared with the look.
pub mod verbs {
    /// The defroster: the rime melts off every low edge and the hall
    /// goes warm.
    pub const DEFROST: u8 = 0;
    /// The gyro: the old station's lamps swing round to hang the way the
    /// crew stands.
    pub const UPRIGHT: u8 = 1;
    /// The storm shutter, rolled down over the great window.
    pub const SHUTTER: u8 = 2;
    /// The cold well's chillers run hard: the cold bank glows.
    pub const CHILL: u8 = 3;
    /// Press: the doorbell. The snowman by the door hops.
    pub const BELL: u8 = 0;
    /// Press: the canning press stamps a tin of cold.
    pub const CAN: u8 = 1;
    /// Press: the frost horn on the gallery blows a cloud of white.
    pub const HORN: u8 = 2;
}

/// Uranus's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

fn staging(b: &mut Build, chart: Chart) -> u8 {
    b.chart(chart.based(Tile::Staging))
}

#[allow(clippy::too_many_lines)] // a floor plan, read top to bottom
fn build() -> Net {
    let mut b = Build::new();
    let tall = 12; // the hall's reach, cells: up to the roof
    let low = 4; // under a gallery

    // ---- The deck ----
    // The frost porch, wall to wall: cell (x, y) is X = −12 + x, Z = −y.
    staging(&mut b, Chart::floor([c(-12), 0, c(-8)], 24, 8, tall));
    // The hall's middle, beside the well: X = −4 + x, Z = −8 − y.
    let hall = staging(&mut b, Chart::floor([c(-4), 0, c(-32)], 12, 24, tall));
    // The tank farm under the side gallery, past the stair's foot.
    staging(&mut b, Chart::floor([c(8), 0, c(-32)], 4, 17, low));
    // The strip behind the well.
    staging(&mut b, Chart::floor([c(-12), 0, c(-32)], 8, 4, tall));
    // Under the back gallery: the counter, the canning line.
    staging(&mut b, Chart::floor([c(-12), 0, c(-40)], 24, 8, low));
    // The roof, and the back gallery's own.
    staging(&mut b, Chart::ceiling([c(-12), ROOF, c(-32)], 24, 32, tall));
    staging(&mut b, Chart::ceiling([c(-12), ROOF, c(-40)], 24, 8, 7));

    // ---- The cold well ----
    // Its floor, 1.25 m down: cell (x, y) is X = −12 + x, Z = −12 − y.
    let well = staging(&mut b, Chart::floor([c(-12), PIT, c(-28)], 8, 16, 14));
    // Its steps, down from the porch toward −Z, the well's full width.
    b.walk([c(-12), PIT, c(-12)], [c(-4), 0, c(-8)], Some(Dir::PosZ));
    // The cold bank: the port wall from the well's floor, over the
    // steps too. Cell x is Z = −28 + x; row 0 is the top, 2.5 m above
    // the deck.
    let cold_bank = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), PIT, c(-28)], 20, H + 2, tall),
    );
    // The retaining wall on its starboard side (cell x is Z = −12 − x)
    // and its back (cell x is X = −4 − x).
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(-4), PIT, c(-28)], 16, 2, 8),
    );
    let well_back = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), PIT, c(-28)], 8, 2, 14),
    );

    // ---- The walls ----
    // The mouth wall, the airlock's doorway in its middle: cell x is
    // X = −12 + x.
    let mouth = b.wall(
        Dir::NegZ,
        [c(-12), 0, 0],
        24,
        H,
        tall,
        &[Gap {
            along: 10,
            w: 4,
            h: H,
        }],
    );
    for &id in &mouth {
        b.base(id, Tile::Staging);
    }
    // Port, either side of the well.
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-8)], 8, H, tall),
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-40)], 12, H, low),
    );
    // Starboard, the whole length: cell x is Z = −x.
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), 0, c(-40)], 40, H, tall),
    );
    // The back wall, under the gallery: cell x is X = 12 − x.
    let back = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), 0, c(-40)], 24, H, low),
    );

    // ---- The foreman's counter ----
    // Its front faces the mouth, 1.25 m tall: cell x is X = 3 − x.
    let counter = staging(&mut b, Chart::wall(Dir::PosZ, [c(-3), 0, c(-31)], 6, 2, 9));
    b.fixture(counter, Rect::new(2, 0, 1, 1), Verb::Handshake);

    // ---- The galleries ----
    // The side gallery over the tank farm, and the back one across the
    // hall's whole width.
    staging(&mut b, Chart::floor([c(8), LOFT, c(-32)], 4, 17, 7));
    staging(&mut b, Chart::floor([c(-12), LOFT, c(-40)], 24, 8, 7));
    // Their undersides: the side's, over the tanks; the back one's, over
    // the counter, where the lamps the works sells are hung.
    staging(&mut b, Chart::ceiling([c(8), LOFT, c(-32)], 4, 17, low));
    let rail = staging(&mut b, Chart::ceiling([c(-12), LOFT, c(-40)], 24, 8, low));
    // The stair up the starboard wall, from the porch toward −Z.
    b.walk([c(8), 0, c(-15)], [c(12), LOFT, c(-8)], Some(Dir::NegZ));
    // The galleries' walls: starboard (cell x is Z = −15 − x), port
    // (cell x is Z = −40 + x), and the back, either side of the great
    // window (cell x is X = −6 − x on its port run).
    let gallery_stbd = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), LOFT, c(-40)], 25, H, 7),
    );
    let gallery_port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), LOFT, c(-40)], 8, H, 7),
    );
    let gallery_back = b.wall(
        Dir::PosZ,
        [c(-12), LOFT, c(-40)],
        24,
        H,
        7,
        &[Gap {
            along: 6,
            w: 12,
            h: H,
        }],
    );
    for &id in &gallery_back {
        b.base(id, Tile::Staging);
    }

    // ---- Trade ----
    // The weigh plate, in the middle of the hall: X −1.25..2.5,
    // Z −11.25..−15.
    b.paint(hall, Rect::new(2, 9, 6, 6), Tile::Offer);
    // The cold well's floor, along its port side and across its back.
    b.paint(well, Rect::new(0, 2, 2, 14), Tile::Stock);
    b.paint(well, Rect::new(2, 14, 6, 2), Tile::Stock);
    // The cold bank: two rows at hand height off the well's floor (0.6
    // to 1.9 m up it), down the well's length.
    b.paint(cold_bank, Rect::new(1, 3, 14, 2), Tile::Stock);
    // The lamp rail under the back gallery, port of the counter. A
    // ceiling's rows run from −Z.
    b.paint(rail, Rect::new(2, 4, 6, 2), Tile::Stock);

    // ---- Hardware ----
    // The defroster's dial, on the mouth wall to port of the door; the
    // doorbell to starboard of it.
    b.fixture(
        mouth[0],
        Rect::new(7, 2, 1, 1),
        Verb::Toggle(verbs::DEFROST),
    );
    b.fixture(mouth[1], Rect::new(1, 2, 1, 1), Verb::Press(verbs::BELL));
    // The chillers' lever, on the well's back wall.
    b.fixture(well_back, Rect::new(4, 0, 1, 1), Verb::Toggle(verbs::CHILL));
    // The canning press, on the back wall under the gallery, to port.
    b.fixture(back, Rect::new(18, 2, 1, 1), Verb::Press(verbs::CAN));
    // The gyro, on the side gallery's wall at the stair head.
    b.fixture(
        gallery_stbd,
        Rect::new(2, 2, 1, 1),
        Verb::Toggle(verbs::UPRIGHT),
    );
    // The shutter's chain, beside the great window; the frost horn's
    // pull in the gallery's port corner.
    b.fixture(
        gallery_back[0],
        Rect::new(4, 2, 1, 1),
        Verb::Toggle(verbs::SHUTTER),
    );
    b.fixture(
        gallery_port,
        Rect::new(4, 2, 1, 1),
        Verb::Press(verbs::HORN),
    );

    b.footing(super::footing::URANUS);
    b.finish()
}
