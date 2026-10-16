//! **Earth's space** (docs/HOSTS.md): the Allocation Floor.
//!
//! Earth is a building now — one office, the size of a planet, that
//! everyone works in and nobody leaves — and the dock is its intake. A
//! queue, a hall, a well, a gallery. The mouth opens on the **intake
//! lane**, where you take a number and file past the caged water cooler;
//! it opens on the double-height **hall**: the allocation racks along the
//! port wall under the overseers' gallery (the stock), the receiving bay
//! and the time clock to starboard (the offer and the handshake), the
//! cubicle farm beyond it, and in the middle, no floor at all — the
//! **well**, a railing round a drop through storey after storey of the
//! same office. The stair at the back corner climbs to the **gallery**
//! and the supervisor's desk, under the great windows and the Face.
//!
//! On the structural kit's grid: a module is four cells (2.5 m), a storey
//! 3 m. Cells, with the mouth at the origin and the depth to −Z:
//!
//! ```text
//!   z   0          ┌──┬door┬──┐            the mouth; the ship beyond
//!                  │ intake   │ x −8..8
//!   z −12 ┌────────┘          └─────────┐
//!         │rack    front band  receiving│ the offer x 28..34 of 40
//!   z −24 │(stock) ┌──────────┐ cubicles│
//!         │ under  │ the well │         │
//!         │gallery │ (no deck)│     ┌─┐ │ stair x 16..20, rising to −Z
//!   z −36 ├────────┴──────────┴─────┴▲┴─┤
//!         │ back band, gallery over it   │ supervisor's desk, up
//!   z −44 └──────────────────────────────┘
//!        −20      −8          8    16  20
//! ```
//!
//! The gallery is an L a storey up: across the back (z −44..−36) and
//! down the port side over the racks (x −20..−12). Its underside over
//! the racks is a ceiling, and the lamps Earth sells hang from it.

use std::sync::OnceLock;

use super::ship::STOREY;
use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// Wall charts are four cells tall on either storey.
const H: u8 = 4;
/// Clear air over every deck: a storey's worth.
const REACH: u8 = 4;

// ---- Earth's switch bits and press numbers (the look reads these) ----

/// The Broadcast: the screens over the well light up with the Face.
pub const BROADCAST: u8 = 0;
/// The Audit: red lamps on every post, and the intake gate drops.
pub const AUDIT: u8 = 1;
/// The blinds over the cubicle farm's windows go up.
pub const BLINDS: u8 = 2;
/// The grow lamp over the last plant on the gallery.
pub const GROW: u8 = 3;
/// Take a number, in the intake lane.
pub const TICKET: u8 = 0;
/// The cooler's tap: one cup, metered.
pub const TAP: u8 = 1;
/// The complaints slot by the mouth, straight into the shredder.
pub const COMPLAINT: u8 = 2;
/// The shift bell on the supervisor's desk: every chair jumps.
pub const BELL: u8 = 3;

/// Earth's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

#[allow(clippy::too_many_lines)] // a floor plan, read top to bottom
fn build() -> Net {
    let mut b = Build::new();
    let up = STOREY;
    let staging = |b: &mut Build, chart: Chart| b.chart(chart.based(Tile::Staging));

    // ---- The intake lane: the queue, under a 3 m ceiling ----
    staging(&mut b, Chart::floor([c(-8), 0, c(-12)], 16, 12, REACH));
    let intake_port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-8), 0, c(-12)], 12, H, 16),
    );
    let intake_stbd = staging(&mut b, Chart::wall(Dir::NegX, [c(8), 0, c(-12)], 12, H, 16));
    // The mouth: a doorway as wide as the airlock.
    let mouth = b.wall(
        Dir::NegZ,
        [c(-8), 0, 0],
        16,
        H,
        12,
        &[Gap {
            along: 6,
            w: 4,
            h: H,
        }],
    );
    for &id in &mouth {
        b.base(id, Tile::Staging);
    }

    // ---- The hall's deck, round the well (x −8..8, z −36..−24) ----
    let front = staging(&mut b, Chart::floor([c(-20), 0, c(-24)], 40, 12, REACH));
    let racks = staging(&mut b, Chart::floor([c(-20), 0, c(-36)], 12, 12, REACH));
    staging(&mut b, Chart::floor([c(8), 0, c(-36)], 8, 12, REACH));
    // Beside the stair's foot.
    staging(&mut b, Chart::floor([c(16), 0, c(-30)], 4, 6, REACH));
    staging(&mut b, Chart::floor([c(-20), 0, c(-44)], 40, 8, REACH));

    // ---- The hall's walls, two storeys of them ----
    let port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-20), 0, c(-44)], 32, H, REACH),
    );
    let stbd = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(20), 0, c(-44)], 32, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-20), 0, c(-44)], 40, H, REACH),
    );
    // The near wall, either side of the intake's opening.
    staging(
        &mut b,
        Chart::wall(Dir::NegZ, [c(-20), 0, c(-12)], 12, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegZ, [c(8), 0, c(-12)], 12, H, REACH),
    );
    // A storey up: the gallery's walls, and the clerestory either side.
    let port_up = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-20), up, c(-44)], 32, H, REACH),
    );
    let stbd_up = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(20), up, c(-44)], 32, H, REACH),
    );
    let desk = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-20), up, c(-44)], 40, H, REACH),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegZ, [c(-20), up, c(-12)], 40, H, REACH),
    );

    // ---- The gallery: an L a storey up ----
    staging(&mut b, Chart::floor([c(-20), up, c(-44)], 40, 8, REACH));
    staging(&mut b, Chart::floor([c(-20), up, c(-36)], 8, 24, REACH));
    // Its underside over the racks: what hangs, hangs from here.
    let rack_roof = staging(&mut b, Chart::ceiling([c(-20), up, c(-36)], 8, 24, REACH));

    // ---- The stair: up the starboard back corner, rising to −Z ----
    b.walk([c(16), 0, c(-36)], [c(20), up, c(-30)], Some(Dir::NegZ));

    // ---- The trade ----
    // The allocation racks: hung goods along the port wall (its first
    // cell is its far end), the deck along its foot, and the gallery's
    // underside over that deck (its first row is at the back).
    b.paint(port, Rect::new(8, 1, 22, 2), Tile::Stock);
    b.paint(racks, Rect::new(0, 0, 2, 12), Tile::Stock);
    b.paint(front, Rect::new(0, 2, 2, 10), Tile::Stock);
    b.paint(rack_roof, Rect::new(0, 2, 2, 20), Tile::Stock);
    // The receiving bay, starboard of the intake: what Earth drinks is
    // set down here. The chart's first row is at the intake wall.
    b.paint(front, Rect::new(28, 2, 7, 8), Tile::Offer);

    // ---- The hardware ----
    // The time clock, on the starboard wall beside the bay (its first
    // cell is at the near wall). You do not shake hands with Earth; you
    // clock in.
    b.fixture(stbd, Rect::new(5, 1, 1, 1), Verb::Handshake);
    // Take a number, at the lane's starboard flank (first cell at the
    // mouth).
    b.fixture(intake_stbd, Rect::new(9, 1, 1, 1), Verb::Press(TICKET));
    // The cooler's tap, in its cage on the lane's port flank (first cell
    // at the hall end).
    b.fixture(intake_port, Rect::new(2, 2, 1, 1), Verb::Press(TAP));
    // The complaints slot, on the mouth wall's port side (first cell at
    // port).
    b.fixture(mouth[0], Rect::new(2, 1, 1, 1), Verb::Press(COMPLAINT));
    // The supervisor's desk, against the back wall a storey up (first
    // cell at starboard): the shift bell, the Broadcast, the Audit.
    b.fixture(desk, Rect::new(18, 2, 1, 1), Verb::Press(BELL));
    b.fixture(desk, Rect::new(20, 2, 1, 1), Verb::Toggle(BROADCAST));
    b.fixture(desk, Rect::new(22, 2, 1, 1), Verb::Toggle(AUDIT));
    // The blinds' pull, by the stair's head (first cell at the near end).
    b.fixture(stbd_up, Rect::new(28, 2, 1, 1), Verb::Toggle(BLINDS));
    // The grow lamp's switch, on the port gallery (first cell at the
    // back).
    b.fixture(port_up, Rect::new(14, 2, 1, 1), Verb::Toggle(GROW));
    b.footing(super::footing::EARTH);
    b.finish()
}
