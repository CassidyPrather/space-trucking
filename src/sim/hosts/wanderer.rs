//! **???'s space** (docs/HOSTS.md): a sitting room.
//!
//! On the structural grid (a 2.5 m module is four cells), with the mouth
//! at the origin and the depth to −Z, in cells:
//!
//! ```text
//!   z   0 ┌──────┬──┤door├──┬──────┐
//!         │      │          │ table│
//!   z  −6 │stair │  (couch) │      │
//!         │  ▲   │          │window│
//!   z −12 ├──────┤ ┌──rug──┐│      │
//!         │landing │       ││ tv   │
//!         │(piano  │       ││      │
//!   z −20 └──under)┴─hearth┴┴─lamp─┘
//!        −10    −6    0          10
//! ```
//!
//! - **The rug** in front of the hearth is the offer.
//! - **The bare hooks** either side of the mantel, **the landing's bare
//!   boards**, and **the nook's ceiling** under the landing are the
//!   stock. Nothing is ever put out on them.
//! - **The bell push** beside the mantel is the handshake.
//!
//! The rest is the cabin's (`crates/cabin/src/poi/wanderer.rs`).

use std::sync::OnceLock;

use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The standing lamp's pull cord, by the hearth.
pub const LAMP: u8 = 0;
/// The curtains' cord, by the window.
pub const CURTAINS: u8 = 1;
/// The television's knob, starboard.
pub const TELEVISION: u8 = 2;
/// The fourth chair at the table, by the door.
pub const CHAIR: u8 = 3;
/// The clock's winding key, on the back wall.
pub const CLOCK: u8 = 0;
/// The bellows, by the hearth.
pub const BELLOWS: u8 = 1;
/// A key of the piano under the landing.
pub const PIANO: u8 = 2;

/// The landing's height, fine units: one kit storey of the house, 2.9 m.
pub const LANDING: i32 = 1188;

/// Wall charts are four cells tall.
const H: u8 = 4;

/// Clear air over the floors.
const REACH: u8 = 4;

/// ???'s net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

fn build() -> Net {
    let mut b = Build::new();
    let staging = |b: &mut Build, chart: Chart| b.chart(chart.based(Tile::Staging));

    // ---- The room ----
    // The floor, in three: the stair's foot stands where the middle third
    // leaves a gap along the port wall, so a body on the stair is on the
    // stair and not on the floor under it.
    staging(&mut b, Chart::floor([c(-10), 0, c(-6)], 20, 6, REACH));
    staging(&mut b, Chart::floor([c(-7), 0, c(-12)], 17, 6, REACH));
    let floor = staging(&mut b, Chart::floor([c(-10), 0, c(-20)], 20, 8, REACH));
    // The landing, up the port wall, and the nook's ceiling under it.
    let landing = staging(&mut b, Chart::floor([c(-10), LANDING, c(-20)], 4, 8, REACH));
    let nook = staging(
        &mut b,
        Chart::ceiling([c(-10), LANDING, c(-20)], 4, 8, REACH),
    );

    // ---- The walls ----
    // The hearth wall: its first cell is at starboard.
    let hearth = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-10), 0, c(-20)], 20, H, REACH),
    );
    // Port, its first cell at the back; starboard, its first at the mouth.
    let port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-10), 0, c(-20)], 20, H, REACH),
    );
    let starboard = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(10), 0, c(-20)], 20, H, REACH),
    );
    // The mouth wall, the airlock's doorway in its middle module.
    for id in b.wall(
        Dir::NegZ,
        [c(-10), 0, 0],
        20,
        H,
        REACH,
        &[Gap {
            along: 8,
            w: 4,
            h: H,
        }],
    ) {
        b.base(id, Tile::Staging);
    }

    // ---- The trade ----
    // The rug before the hearth: where the crates are set down.
    b.paint(floor, Rect::new(7, 1, 6, 5), Tile::Offer);
    // The bare hooks either side of the mantel, the landing's boards, and
    // the nook's ceiling.
    b.paint(hearth, Rect::new(5, 0, 2, 2), Tile::Stock);
    b.paint(hearth, Rect::new(13, 0, 2, 2), Tile::Stock);
    b.paint(landing, Rect::new(0, 4, 4, 4), Tile::Stock);
    b.paint(nook, Rect::new(0, 0, 4, 4), Tile::Stock);

    // ---- The hardware ----
    // The bell push, right of the mantel; the bellows, left of it.
    b.fixture(hearth, Rect::new(8, 1, 1, 1), Verb::Handshake);
    b.fixture(hearth, Rect::new(11, 1, 1, 1), Verb::Press(BELLOWS));
    // The clock's key, under the clock in the starboard corner.
    b.fixture(hearth, Rect::new(2, 2, 1, 1), Verb::Press(CLOCK));
    // The lamp's cord and the curtains' cord, on the starboard wall.
    b.fixture(starboard, Rect::new(17, 1, 1, 1), Verb::Toggle(LAMP));
    b.fixture(starboard, Rect::new(12, 1, 1, 1), Verb::Toggle(CURTAINS));
    // The television's knob, above its cabinet.
    b.fixture(starboard, Rect::new(14, 1, 1, 1), Verb::Toggle(TELEVISION));
    // The table's fourth chair, by the door.
    b.fixture(starboard, Rect::new(3, 2, 1, 1), Verb::Toggle(CHAIR));
    // A key of the piano, over it in the nook.
    b.fixture(port, Rect::new(5, 0, 1, 1), Verb::Press(PIANO));

    // ---- Walks ----
    // The stair up the port wall, rising away from the mouth to the
    // landing's near edge.
    b.walk(
        [c(-10), 0, c(-12)],
        [c(-10) + 594, LANDING, -1487],
        Some(Dir::NegZ),
    );
    b.footing(super::footing::WANDERER);
    b.finish()
}
