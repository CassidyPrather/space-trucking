//! **The Hermitage's space** (docs/HOSTS.md): the gift room of a hollowed
//! rock.
//!
//! The hermits do not trade with strangers; they remember gifts, forever,
//! and their shelves slowly grow things for people who gave first
//! (DESIGN.md). So the room you dock into is not a shop. It is the one
//! chamber of the rock a stranger is let into: a cave with a rug on its
//! floor where you leave something, a bell you ring when you have, and a
//! wall of shelves where what they grow for you comes up in pots. Its
//! look is `crates/cabin/src/poi/hermitage.rs`.
//!
//! In cells (a cell is 0.625 m), the mouth at the origin, the depth to −Z:
//!
//! ```text
//!   z   0        ┌─┤mouth├─┐
//!                │ tunnel  │       the tunnel bored in from the airlock
//!   z  −8 ┌──────┴──┐   ┌──┴──────────┐
//!         │stair ▲  │   front floor │ │
//!         │(rock) │            shelves│  the growing shelves (Stock):
//!   z −16 ├───────┬─┘                 │  the starboard wall, the floor
//!         │ ledge │   ┌gift rug┐      │  at its foot, and the trellis
//!         │ (up)  │   │ (Offer)│      │  hung over it
//!         │       │   └──bell──┘ ┌grotto (glimpsed, out of reach)
//!   z −28 └───────┴──────────────┴─────┘
//!        −12     −6              2  8  12
//! ```
//!
//! - **The gift rug** (offer) is the floor in front of the far wall,
//!   where a gift is set down; **the bell** (handshake) hangs on that wall
//!   over it.
//! - **The growing shelves** (stock) run down the starboard side: the
//!   rock wall, the floor at its foot, and the trellis over both.
//! - **The ledge** is a terrace of rock along the port side of the back,
//!   a storey up, reached by a stair cut in the rock from the front floor.
//! - **The grotto** is through a gap in the back wall, a drop below the
//!   floor: you can see into it and cannot go.

use std::sync::OnceLock;

use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The lit window: which of the rock's windows is the lit one.
pub const WINDOW: u8 = 0;
/// The stove in the front corner: banked, or roaring.
pub const HEARTH: u8 = 1;
/// The votive niches up the stair: every remembered gift's candle.
pub const VIGIL: u8 = 2;
/// The knocker on the door in the rock that nobody opens.
pub const KNOCK: u8 = 0;
/// The watering can at the shelves: the sprouts jump.
pub const WATER: u8 = 1;
/// The chimes hung in the tunnel.
pub const CHIMES: u8 = 2;

/// The ledge's height: a storey of rock, 2.5 m.
const UP: i32 = c(4);

/// The tunnel's wall charts, cells tall (2.5 m).
const TUNNEL_H: u8 = 4;

/// The chamber's wall charts, cells tall (3.75 m: what a body can reach).
const H: u8 = 6;

/// Clear air over the floors.
const REACH: u8 = 6;

/// The Hermitage's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

fn build() -> Net {
    let mut b = Build::new();
    let staging = |b: &mut Build, chart: Chart| b.chart(chart.based(Tile::Staging));

    // ---- The tunnel ----
    // Bored in from the airlock: 3.75 m across, 5 m long, 2.5 m high.
    staging(&mut b, Chart::floor([c(-3), 0, c(-8)], 6, 8, TUNNEL_H));
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-3), 0, c(-8)], 8, TUNNEL_H, 6),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(3), 0, c(-8)], 8, TUNNEL_H, 6),
    );
    let mouth = b.wall(
        Dir::NegZ,
        [c(-3), 0, 0],
        6,
        TUNNEL_H,
        8,
        &[Gap {
            along: 1,
            w: 4,
            h: 4,
        }],
    );
    for &id in &mouth {
        b.base(id, Tile::Staging);
    }

    // ---- The chamber ----
    // The front floor, from the tunnel's end to the ledge's foot; the
    // stair takes its port end.
    let front = staging(&mut b, Chart::floor([c(-8), 0, c(-16)], 20, 8, REACH));
    // The back floor, beside the ledge, to the far wall.
    let back = staging(&mut b, Chart::floor([c(-6), 0, c(-28)], 18, 12, REACH));

    // The front wall, round the tunnel's end.
    let front_wall = b.wall(
        Dir::NegZ,
        [c(-12), 0, c(-8)],
        24,
        H,
        REACH,
        &[Gap {
            along: 9,
            w: 6,
            h: TUNNEL_H,
        }],
    );
    for &id in &front_wall {
        b.base(id, Tile::Staging);
    }
    // The port wall beside the stair.
    let stair_wall = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-16)], 8, H, REACH),
    );
    // The starboard wall: the growing shelves. Its first cell is at the
    // mouth end.
    let shelves = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), 0, c(-28)], 20, H, REACH),
    );
    // The far wall, broken by the grotto's mouth (x 2..8). Its pieces
    // run from port; each one's first cell is at its starboard end.
    let far = b.wall(
        Dir::PosZ,
        [c(-6), 0, c(-28)],
        18,
        H,
        REACH,
        &[Gap {
            along: 8,
            w: 6,
            h: H - 1,
        }],
    );
    for &id in &far {
        b.base(id, Tile::Staging);
    }
    let bell_wall = far[0];

    // ---- The ledge ----
    // A terrace of rock along the port side of the back, a storey up.
    staging(&mut b, Chart::floor([c(-12), UP, c(-28)], 6, 12, REACH));
    // Its face, toward the back floor.
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-6), 0, c(-28)], 12, 4, REACH),
    );
    // The rock behind it and at its end.
    let ledge_port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), UP, c(-28)], 12, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), UP, c(-28)], 6, H, REACH),
    );

    // ---- The trellis ----
    // Timber slung over the shelves' floor, 3.1 m up: what hangs is hung
    // from it. Its first row is at the back.
    let trellis = staging(&mut b, Chart::ceiling([c(9), c(5), c(-26)], 3, 16, 5));

    // ---- The trade ----
    // The growing shelves: two rows up the rock (its first cell at the
    // mouth end), the floor along its foot, and the trellis over it.
    b.paint(shelves, Rect::new(2, 2, 16, 2), Tile::Stock);
    b.paint(back, Rect::new(15, 1, 3, 10), Tile::Stock);
    b.paint(front, Rect::new(17, 1, 3, 6), Tile::Stock);
    b.paint(trellis, Rect::new(0, 2, 3, 12), Tile::Stock);
    // The gift rug, in front of the bell.
    b.paint(back, Rect::new(1, 3, 6, 6), Tile::Offer);

    // ---- The hardware ----
    // The bell, on the far wall over the rug's middle (the piece runs
    // x −6..2 cells, its first cell at x 2).
    b.fixture(bell_wall, Rect::new(4, 3, 1, 1), Verb::Handshake);
    // The lit window's shutter-cord, on the far wall beside the bell.
    b.fixture(bell_wall, Rect::new(7, 3, 1, 1), Verb::Toggle(WINDOW));
    // The stove's damper, on the front wall starboard of the tunnel.
    b.fixture(front_wall[2], Rect::new(3, 3, 1, 1), Verb::Toggle(HEARTH));
    // The votive niches' taper, on the rock beside the stair (its first
    // cell is at the stair's top).
    b.fixture(stair_wall, Rect::new(4, 1, 1, 1), Verb::Toggle(VIGIL));
    // The knocker, on the door up on the ledge.
    b.fixture(ledge_port, Rect::new(5, 3, 1, 1), Verb::Press(KNOCK));
    // The watering can, at the shelves' near end.
    b.fixture(shelves, Rect::new(0, 3, 1, 1), Verb::Press(WATER));
    // The chimes, at the tunnel's mouth.
    b.fixture(mouth[0], Rect::new(0, 1, 1, 1), Verb::Press(CHIMES));

    // ---- Walks ----
    // The stair cut in the rock up the port wall, rising away from the
    // mouth to the ledge at z −16.
    b.walk([c(-12), 0, c(-16)], [c(-8), UP, c(-8)], Some(Dir::NegZ));
    b.footing(super::footing::HERMITAGE);
    b.finish()
}
