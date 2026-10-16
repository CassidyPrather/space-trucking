//! **The derelict's space** (docs/HOSTS.md): somebody's grave that
//! drifted into your path.
//!
//! A crew tender, dead in the middle of supper. Its interior is intact
//! and wrong: the lights are out, the air froze on its way out, the deck
//! over the hold gave way and a plate of it hangs down into the dark like
//! a ramp. Everything the crew owned is where they left it, which is the
//! whole of the derelict's economy (docs/ECONOMY.md, the Derelict row):
//! the salvage stands in its original place — the lamps on the mess's
//! deckhead and walls, the rest on the hold's deck and in the one cabin
//! anybody slept in.
//!
//! On the structural kit's grid (a 2.5 m module is four cells, a storey
//! 3 m), with the mouth at the origin and the depth to −Z, in cells:
//!
//! ```text
//!   z   0          ┌door┐                 the mouth; your ship beyond
//!                  │lock│ x −4..4          cargo ring (handshake), stbd
//!   z  −4 ┌────────┘door└──────────┐
//!         │ galley     mess table  │ viewport + shutter lever, stbd
//!         │                 lounge │
//!   z −12 ├─────────┐              │
//!         │ the     │  ┌──┐ hatch  │ x 4..6, z −18..−16: a ladder down
//!         │ collapse│  └──┘        │
//!   z −20 └─────────┴breaker─┬─────┤
//!                            │corr-│┌cabin┐ x 8..12, z −32..−24
//!                            │idor ││     │
//!   z −36                    └black box (and on, past your light)
//!        −12       −4       4    8  12
//! ```
//!
//! **The hold** is a storey down, under the whole mess (x −12..8, z
//! −20..−4). Two ways into it: the collapse, where a deck plate fell in
//! and lies sloped from the mess floor's edge to the hold's deck, and the
//! hatch, with its ladder. The cryo pods stand along the hold's port
//! hull under the collapse; the cargo it was carrying is the salvage.

use std::sync::OnceLock;

use super::ship::STOREY;
use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// Wall charts are four cells tall on either deck.
const H: u8 = 4;
/// Clear air over every deck.
const REACH: u8 = 4;

// ---- The derelict's switch bits and press numbers (the look reads these) ----

/// The emergency breaker on the mess's back wall: the power comes back,
/// cold and thin, in the mess, the hold and the corridor.
pub const POWER: u8 = 0;
/// The viewport's shutter lever: the blast shutter over the mess window
/// grinds up, and there are the stars, and your own ship's hull.
pub const SHUTTER: u8 = 1;
/// The flight recorder at the corridor's end: it plays.
pub const BLACKBOX: u8 = 2;
/// The cryo pods' purge valve, in the hold: the one sealed pod hisses.
pub const CRYO: u8 = 0;
/// The junction box under the failing light: thump it, and it flickers.
pub const THUMP: u8 = 1;
/// The galley's microwave: supper is still in it, and it dings.
pub const DING: u8 = 2;

/// The derelict's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

#[allow(clippy::too_many_lines)] // a floor plan, read top to bottom
fn build() -> Net {
    let mut b = Build::new();
    let up = STOREY;
    let staging = |b: &mut Build, chart: Chart| b.chart(chart.based(Tile::Staging));

    // ---- The lock: the seam you came in by ----
    staging(&mut b, Chart::floor([c(-4), 0, c(-4)], 8, 4, REACH));
    for id in b.wall(
        Dir::NegZ,
        [c(-4), 0, 0],
        8,
        H,
        4,
        &[Gap {
            along: 2,
            w: 4,
            h: H,
        }],
    ) {
        b.base(id, Tile::Staging);
    }
    staging(&mut b, Chart::wall(Dir::PosX, [c(-4), 0, c(-4)], 4, H, 8));
    // Its first cell is at the mouth.
    let lock_stbd = staging(&mut b, Chart::wall(Dir::NegX, [c(4), 0, c(-4)], 4, H, 8));

    // ---- The mess: x −12..8, z −20..−4, with the collapse in its port
    // aft quarter (x −12..−4, z −20..−12) and the hatch at x 4..6,
    // z −18..−16 ----
    staging(&mut b, Chart::floor([c(-12), 0, c(-12)], 20, 8, REACH));
    staging(&mut b, Chart::floor([c(-4), 0, c(-20)], 8, 8, REACH));
    staging(&mut b, Chart::floor([c(4), 0, c(-16)], 4, 4, REACH));
    staging(&mut b, Chart::floor([c(6), 0, c(-18)], 2, 2, REACH));
    staging(&mut b, Chart::floor([c(4), 0, c(-20)], 4, 2, REACH));
    // Its deckhead: the lamps are still on it. The first row is aft.
    let deckhead = staging(&mut b, Chart::ceiling([c(-12), up, c(-20)], 20, 16, REACH));
    // The near bulkhead, either side of the lock's inner door.
    for id in b.wall(
        Dir::NegZ,
        [c(-12), 0, c(-4)],
        20,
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
    // The port hull: the galley (its first cell is aft).
    let galley = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-20)], 16, H, REACH),
    );
    // The starboard hull: the viewport (its first cell is forward).
    let viewport = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(8), 0, c(-20)], 16, H, REACH),
    );
    // The back bulkhead, port of the corridor (its first cell is at
    // starboard).
    let bulkhead = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), 0, c(-20)], 16, H, REACH),
    );

    // ---- The hold, a storey down ----
    // Its deck, in pieces round the feet of the fallen plate (x −10..−6,
    // z −18..−12) and the ladder (x 4..6, z −18..−16): a slope is not a
    // slope over a floor, because a body stands on whichever is nearer
    // its feet.
    let hold = staging(&mut b, Chart::floor([c(-12), -up, c(-12)], 20, 8, REACH));
    staging(&mut b, Chart::floor([c(-12), -up, c(-20)], 2, 8, REACH));
    staging(&mut b, Chart::floor([c(-10), -up, c(-20)], 4, 2, REACH));
    staging(&mut b, Chart::floor([c(-6), -up, c(-20)], 10, 8, REACH));
    staging(&mut b, Chart::floor([c(4), -up, c(-20)], 2, 2, REACH));
    staging(&mut b, Chart::floor([c(4), -up, c(-16)], 2, 4, REACH));
    staging(&mut b, Chart::floor([c(6), -up, c(-20)], 2, 8, REACH));
    // The port hull, where the cryo pods stand (its first cell is aft).
    let pods = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), -up, c(-20)], 16, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(8), -up, c(-20)], 16, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), -up, c(-20)], 20, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegZ, [c(-12), -up, c(-4)], 20, H, REACH),
    );

    // ---- The corridor aft, and the one cabin off it ----
    staging(&mut b, Chart::floor([c(4), 0, c(-36)], 4, 16, REACH));
    staging(&mut b, Chart::ceiling([c(4), up, c(-36)], 4, 16, REACH));
    staging(&mut b, Chart::wall(Dir::PosX, [c(4), 0, c(-36)], 16, H, 4));
    // The starboard side, the cabin door in it at z −28..−26 (a gap is
    // counted from the wall's low corner).
    for id in b.wall(
        Dir::NegX,
        [c(8), 0, c(-36)],
        16,
        H,
        4,
        &[Gap {
            along: 8,
            w: 2,
            h: H,
        }],
    ) {
        b.base(id, Tile::Staging);
    }
    // The far end: a pressure door jammed a hand's width open (its first
    // cell is at starboard).
    let far_end = staging(&mut b, Chart::wall(Dir::PosZ, [c(4), 0, c(-36)], 4, H, 16));
    // The cabin.
    let cabin = staging(&mut b, Chart::floor([c(8), 0, c(-32)], 4, 8, REACH));
    staging(&mut b, Chart::wall(Dir::PosZ, [c(8), 0, c(-32)], 4, H, 8));
    staging(&mut b, Chart::wall(Dir::NegZ, [c(8), 0, c(-24)], 4, H, 8));
    staging(&mut b, Chart::wall(Dir::NegX, [c(12), 0, c(-32)], 8, H, 4));

    // ---- Walks ----
    // The collapse: a deck plate fallen from the mess floor's aft edge to
    // the hold's deck, rising to the mouth.
    b.walk([c(-10), -up, c(-18)], [c(-6), 0, c(-12)], Some(Dir::PosZ));
    // The hatch's ladder, leant against its aft lip and rising aft.
    b.walk([c(4), -up, c(-18)], [c(6), 0, c(-16)], Some(Dir::NegZ));

    // ---- The salvage, in its original place ----
    // Over the mess table, the lamps on the deckhead (first row aft,
    // first cell at port).
    b.paint(deckhead, Rect::new(10, 11, 4, 1), Tile::Stock);
    // Wall lamps on the starboard hull, aft of the viewport.
    b.paint(viewport, Rect::new(9, 0, 3, 1), Tile::Stock);
    // The hold's cargo bay, forward: two strapped-down bays (the chart's
    // first row is at the near bulkhead, its first cell at port).
    b.paint(hold, Rect::new(4, 2, 4, 2), Tile::Stock);
    b.paint(hold, Rect::new(12, 2, 4, 2), Tile::Stock);
    // The cabin's deck, by the bunk (first row at the corridor's fore end).
    b.paint(cabin, Rect::new(2, 0, 2, 2), Tile::Stock);

    // ---- The hardware ----
    // The cargo ring by the seam: hook a load to it and it is yours.
    b.fixture(lock_stbd, Rect::new(1, 1, 1, 1), Verb::Handshake);
    // The breaker and the junction box, on the back bulkhead behind the
    // table.
    b.fixture(bulkhead, Rect::new(6, 1, 1, 1), Verb::Toggle(POWER));
    b.fixture(bulkhead, Rect::new(3, 1, 1, 1), Verb::Press(THUMP));
    // The shutter's lever, forward of the viewport.
    b.fixture(viewport, Rect::new(2, 1, 1, 1), Verb::Toggle(SHUTTER));
    // The microwave, in the galley.
    b.fixture(galley, Rect::new(13, 1, 1, 1), Verb::Press(DING));
    // The pods' purge valve, in the hold.
    b.fixture(pods, Rect::new(5, 1, 1, 1), Verb::Press(CRYO));
    // The flight recorder, at the corridor's end.
    b.fixture(far_end, Rect::new(1, 1, 1, 1), Verb::Toggle(BLACKBOX));
    b.footing(super::footing::WRECK);
    b.finish()
}
