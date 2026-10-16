//! **The parlor's space** (docs/HOSTS.md): the House, a casino that drifts
//! across your path and docks itself at your starboard airlock. Its look
//! is `crates/cabin/src/poi/parlor.rs`.
//!
//! Its conceit is that it has no visible doors. Stake cargo on the felt
//! in the pit and work the croupier's rail under the wheel
//! (`Sim::spin_wager`): win, and a prize in the house's own look lands on
//! the winners' circle by the wheel; lose, and the stake is still there,
//! a commemorative chip the house insists is priceless.
//!
//! Laid out on the structural kit's 2.5 m module (four cells). The mouth
//! is the origin; the depth runs to −Z; x is −16..16 cells across.
//!
//! ```text
//!   z −36 ┌────┬─────────────────────────┬───────┐
//!         │the │ the stage: the wheel    │ under │   the high rollers'
//!         │cir-│ over the rail ═════════ │  the  │   balcony, 3 m up,
//!   z −28 │cle ├─────────────────────────┤balcony│   over x 8..16,
//!         ├────┤                         │ slots │   z −16..−36
//!         │port│   the pit, 1.25 m down  │       │
//!         │rim │   ┌─────────┐           ├───┬───┤
//!   z −16 │slot│   │the felt │           │rim│ ▲ │   ▲: the balcony
//!         │bank│   └─────────┘           │   │ ▲ │   stair, rising −Z
//!   z −12 ├────┴───────┐ ▼▼▼▼ ┌──────────┤   │ ▲ │   ▼: the steps down
//!   z  −8 ├─────┬──────┴steps┴──────────┴───┴───┤      into the pit
//!         │cage ║         the foyer             │
//!   z   0 └─────╨────────────┤mouth├────────────┘
//!       x −16  x −8   x −4   x 0   x 4  x 8 x 12 x 16
//! ```
//!
//! The cashier's cage (x −16..−8, z 0..−8) is behind bars: no floor a
//! body can reach, only the counter's front. The winners' circle is the
//! net's first chart, so it is the first ordinary floor the house finds
//! when it pays a winner (`Sim::spawn_in_as` takes the first free berth
//! in sheet order).

use std::sync::OnceLock;

use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The pit's floor, fine units: 1.25 m below the deck.
pub const PIT: i32 = -c(2);

/// The balcony's deck, fine units: one storey, 3 m.
pub const LOFT: i32 = 1229;

/// The roof, fine units: 6.25 m over the deck.
pub const ROOF: i32 = c(10);

/// A ground wall chart's height, cells: 2.5 m.
const H: u8 = 4;

/// Toggle bits and press numbers, shared with the look.
pub mod verbs {
    /// The house lights: the work lamps come up and the glamour goes.
    pub const HOUSE_LIGHTS: u8 = 0;
    /// The jackpot beacon over the wheel: it turns, it howls, it pays
    /// nobody.
    pub const JACKPOT: u8 = 1;
    /// The balcony's drapes, drawn back off the one window in the place.
    pub const DRAPES: u8 = 2;
    /// Press: the big lever on the port slot bank. Every machine in the
    /// bank jumps.
    pub const LEVER: u8 = 0;
    /// Press: the craps table's dice, thrown.
    pub const DICE: u8 = 1;
    /// Press: the bell on the cashier's counter.
    pub const BELL: u8 = 2;
}

/// The parlor's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

fn staging(b: &mut Build, chart: Chart) -> u8 {
    b.chart(chart.based(Tile::Staging))
}

fn staged(b: &mut Build, ids: &[u8]) {
    for &id in ids {
        b.base(id, Tile::Staging);
    }
}

#[allow(clippy::too_many_lines)] // a floor plan, read top to bottom
fn build() -> Net {
    let mut b = Build::new();
    let tall = 10; // the hall's reach over the deck, cells
    let low = 4; // under the balcony

    // ---- The winners' circle ----
    // FIRST, so that it is the first ordinary floor in sheet order and
    // the house's prizes land on it. Cell (x, y) is X = −16 + x,
    // Z = −28 − y.
    staging(&mut b, Chart::floor([c(-16), 0, c(-36)], 4, 8, tall));

    // ---- The walls ----
    // The mouth wall, from the cage's bars to starboard, the airlock's
    // doorway in it (X −1.25..1.25) and the stage curtains tied back
    // either side of it (to ±2.5): no wall there to hang a thing on, or
    // a painting stocked beside the door hung behind the drapes. Cell x
    // is X = −8 + x.
    let mouth = b.wall(
        Dir::NegZ,
        [c(-8), 0, 0],
        24,
        H,
        8,
        &[Gap {
            along: 4,
            w: 8,
            h: H,
        }],
    );
    staged(&mut b, &mouth);
    // Port, behind the slot bank: cell x is Z = −36 + x.
    let port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-16), 0, c(-36)], 28, H, 6),
    );
    // Starboard, the whole depth: cell x is Z = −x.
    staging(&mut b, Chart::wall(Dir::NegX, [c(16), 0, c(-36)], 36, H, 8));
    // The back, behind the stage: cell x is X = 16 − x.
    let back = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-16), 0, c(-36)], 32, H, 8),
    );

    // ---- The deck ----
    // The foyer, from the cage's counter to starboard: cell (x, y) is
    // X = −8 + x, Z = −y.
    staging(&mut b, Chart::floor([c(-8), 0, c(-8)], 24, 8, tall));
    // The port rim, along the slot bank: X = −16 + x, Z = −12 − y.
    staging(&mut b, Chart::floor([c(-16), 0, c(-28)], 4, 16, tall));
    // The pit's lip either side of its steps.
    staging(&mut b, Chart::floor([c(-16), 0, c(-12)], 12, 4, tall));
    staging(&mut b, Chart::floor([c(4), 0, c(-12)], 4, 4, tall));
    // The starboard rim beside the balcony stair.
    staging(&mut b, Chart::floor([c(8), 0, c(-16)], 4, 8, tall));
    // Under the balcony, to the back wall: X = 8 + x, Z = −16 − y.
    staging(&mut b, Chart::floor([c(8), 0, c(-36)], 8, 20, low));
    // The stage, behind the rail: X = −12 + x, Z = −28 − y.
    staging(&mut b, Chart::floor([c(-12), 0, c(-36)], 20, 8, tall));

    // ---- The pit ----
    // Its felt: cell (x, y) is X = −12 + x, Z = −12 − y.
    let pit = staging(&mut b, Chart::floor([c(-12), PIT, c(-28)], 20, 16, 12));
    // Its steps, down from the foyer toward −Z.
    b.walk([c(-4), PIT, c(-12)], [c(4), 0, c(-8)], Some(Dir::PosZ));
    // Its walls, deck high: the front either side of the steps (cell x is
    // X = −12 + x), port (cell x is Z = −28 + x), starboard (cell x is
    // Z = −12 − x), and the croupier's rail at the back (cell x is
    // X = 8 − x).
    let pit_front = b.wall(
        Dir::NegZ,
        [c(-12), PIT, c(-12)],
        20,
        2,
        16,
        &[Gap {
            along: 8,
            w: 8,
            h: 2,
        }],
    );
    staged(&mut b, &pit_front);
    let pit_port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), PIT, c(-28)], 16, 2, 20),
    );
    staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(8), PIT, c(-28)], 16, 2, 20),
    );
    let rail = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), PIT, c(-28)], 20, 2, 16),
    );

    // ---- The cashier's cage ----
    // Its counter's front, facing the foyer: cell x is Z = −8 + x.
    let counter = staging(&mut b, Chart::wall(Dir::PosX, [c(-8), 0, c(-8)], 8, 2, 6));

    // ---- The balcony ----
    // Its deck, 3 m up: X = 8 + x, Z = −16 − y.
    staging(&mut b, Chart::floor([c(8), LOFT, c(-36)], 8, 20, 5));
    // Its stair up the starboard wall, from the foyer toward −Z.
    b.walk([c(12), 0, c(-16)], [c(16), LOFT, c(-8)], Some(Dir::NegZ));
    // Its walls: starboard, round the window (cell x is Z = −16 − x),
    // and the back (cell x is X = 16 − x).
    let gallery = b.wall(
        Dir::NegX,
        [c(16), LOFT, c(-36)],
        20,
        H,
        5,
        &[Gap {
            along: 8,
            w: 8,
            h: H,
        }],
    );
    staged(&mut b, &gallery);
    staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(8), LOFT, c(-36)], 8, H, 8),
    );

    // ---- Overhead ----
    // The roof over the hall, and over the stair; the balcony's own roof
    // and its underside. A ceiling's rows run from −Z.
    staging(&mut b, Chart::ceiling([c(-16), ROOF, c(-36)], 24, 36, tall));
    staging(&mut b, Chart::ceiling([c(8), ROOF, c(-16)], 8, 16, tall));
    staging(&mut b, Chart::ceiling([c(8), ROOF, c(-36)], 8, 20, 5));
    staging(&mut b, Chart::ceiling([c(8), LOFT, c(-36)], 8, 20, low));

    // ---- The wager ----
    // The felt in the middle of the pit: X −2.5..2.5, Z −10..−15.
    b.paint(pit, Rect::new(8, 4, 8, 8), Tile::Offer);
    // The wheel's handshake, on the croupier's rail under it: X 0..−0.6.
    b.fixture(rail, Rect::new(8, 0, 1, 1), Verb::Handshake);

    // ---- Hardware ----
    // The house lights' breaker, on the mouth wall to starboard of the
    // door, just past the curtain (X 2.5..3.125).
    b.fixture(
        mouth[1],
        Rect::new(0, 2, 1, 1),
        Verb::Toggle(verbs::HOUSE_LIGHTS),
    );
    // The cashier's bell, on the counter.
    b.fixture(counter, Rect::new(4, 0, 1, 1), Verb::Press(verbs::BELL));
    // The big lever, on the port wall between the slot banks.
    b.fixture(port, Rect::new(10, 2, 1, 1), Verb::Press(verbs::LEVER));
    // The dice, on the pit's port wall by the craps table.
    b.fixture(pit_port, Rect::new(4, 0, 1, 1), Verb::Press(verbs::DICE));
    // The jackpot beacon's key, on the back wall to port of the wheel.
    b.fixture(back, Rect::new(22, 2, 1, 1), Verb::Toggle(verbs::JACKPOT));
    // The drapes' cord, on the balcony wall beside the window.
    b.fixture(
        gallery[0],
        Rect::new(1, 2, 1, 1),
        Verb::Toggle(verbs::DRAPES),
    );

    b.footing(super::footing::PARLOR);
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::room::Plane;

    /// The house pays out onto the winners' circle: the first floor cells
    /// in sheet order (the order `Sim::spawn_in_as` searches) are all the
    /// circle's, so a prize finds it before any other floor.
    #[test]
    fn the_winners_circle_is_the_first_floor_the_house_finds() {
        let net = net();
        let circle = net.chart(0);
        assert_eq!(circle.plane, Plane::Floor);
        let first: Vec<u8> = net
            .cells()
            .filter(|&(_, _, tile)| tile == Tile::Staging)
            .filter_map(|(x, y, _)| net.surface_of(x, y))
            .filter(|surf| surf.plane == Plane::Floor)
            .take(usize::from(circle.w) * usize::from(circle.h))
            .map(|surf| surf.chart)
            .collect();
        assert!(first.iter().all(|&id| id == 0), "{first:?}");
    }
}
