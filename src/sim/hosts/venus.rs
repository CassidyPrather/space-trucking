//! **Venus's space** (docs/HOSTS.md): the Salon, a gilt hall hung in the
//! clouds where the rich went to live (DESIGN.md, "Tidbits").
//!
//! One double-height hall, two storeys of it, entered at its mouth on the
//! ground floor. The red carpet runs from the door to the offer floor in
//! the middle of the hall; twin carpeted stairs climb the side walls to a
//! mezzanine across the back — the VIP lounge — and under the mezzanine is
//! the grotto: the fountain, and the boutique behind the velvet rope where
//! the house keeps what it sells.
//!
//! ```text
//!   z  0 ─────────┤mouth├─────────     the ship lies beyond, at +Z
//!        │                       │
//!        │    hall: the offer    │     bell pull on the port wall,
//!        │    floor in the middle│     the disco switch to starboard
//!   z −10│▲                     ▲│
//!        │stair             stair│     both rise toward −Z, 3 m in 5 m
//!   z −15│═════ mezzanine edge ══│     the lounge above, at 3 m
//!        │ boutique │fountain│ … │     the grotto below it
//!   z −20└───────────────────────┘
//!        x −7.5                  x 7.5
//! ```
//!
//! Every chart is staging. Fixtures sit on the walls, never on the deck
//! the crew needs.

use std::sync::OnceLock;

use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The mezzanine's deck, fine units: one storey, 3 m.
pub const MEZZ: i32 = 1229;

/// The hall's ceiling, fine units: two storeys, 6 m.
pub const ROOF: i32 = 2 * MEZZ;

/// A wall chart's height, cells: 2.5 m of plaster below the gilt.
const H: u8 = 4;

/// Toggle bits and press numbers, shared with the look.
pub mod verbs {
    /// The proprietor's self-portrait: its curtain drawn back.
    pub const UNVEIL: u8 = 0;
    /// The disco ball lowered and the hall gone pink.
    pub const DISCO: u8 = 1;
    /// The fountain's gilt jets.
    pub const JETS: u8 = 2;
    /// The lounge's drapes drawn across the view.
    pub const DRAPES: u8 = 3;
    /// Press: the champagne tower pops.
    pub const POP: u8 = 0;
    /// Press: the concierge's bell.
    pub const DING: u8 = 1;
}

/// Venus's net.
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

    // ---- The ground floor ----
    // The hall, mouth to the stair feet: 15 m across, 10 m deep.
    let hall = staging(&mut b, Chart::floor([c(-12), 0, c(-16)], 24, 16, 9));
    // The aisle between the stairs, open to the roof.
    staging(&mut b, Chart::floor([c(-6), 0, c(-24)], 12, 8, 9));
    // The grotto, under the mezzanine: wall to wall, 3 m of headroom.
    let grotto = staging(&mut b, Chart::floor([c(-12), 0, c(-32)], 24, 8, 4));
    // The grotto's own ceiling: the mezzanine's underside, where the
    // house hangs the chandeliers it sells.
    let gallery = staging(&mut b, Chart::ceiling([c(-12), MEZZ, c(-32)], 24, 8, 4));
    // The hall's ceiling, two storeys up, and the lounge's.
    staging(&mut b, Chart::ceiling([c(-12), ROOF, c(-24)], 24, 24, 9));
    staging(&mut b, Chart::ceiling([c(-12), ROOF, c(-32)], 24, 8, 4));

    // The front wall, the mouth in the middle of it.
    for id in b.wall(
        Dir::NegZ,
        [c(-12), 0, 0],
        24,
        H,
        16,
        &[Gap {
            along: 10,
            w: 4,
            h: H,
        }],
    ) {
        b.base(id, Tile::Staging);
    }
    // The hall's flanks, below the clerestory: port, then starboard.
    let port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-24)], 24, H, 12),
    );
    let starboard = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), 0, c(-24)], 24, H, 12),
    );
    // The grotto's walls.
    staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), 0, c(-32)], 8, H, 12),
    );
    staging(&mut b, Chart::wall(Dir::NegX, [c(12), 0, c(-32)], 8, H, 12));
    let boutique = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-12), 0, c(-32)], 24, H, 8),
    );

    // ---- The mezzanine: the lounge ----
    staging(&mut b, Chart::floor([c(-12), MEZZ, c(-32)], 24, 8, 4));
    let lounge_port = staging(
        &mut b,
        Chart::wall(Dir::PosX, [c(-12), MEZZ, c(-32)], 8, H, 24),
    );
    let lounge_stbd = staging(
        &mut b,
        Chart::wall(Dir::NegX, [c(12), MEZZ, c(-32)], 8, H, 24),
    );
    // The back wall's middle, where the portrait hangs; either side of it
    // is glass.
    let portrait = staging(
        &mut b,
        Chart::wall(Dir::PosZ, [c(-4), MEZZ, c(-32)], 8, H, 8),
    );

    // ---- The stairs ----
    // Up each flank from the hall to the mezzanine's edge, rising toward −Z.
    b.walk([c(-12), 0, c(-24)], [c(-6), MEZZ, c(-16)], Some(Dir::NegZ));
    b.walk([c(6), 0, c(-24)], [c(12), MEZZ, c(-16)], Some(Dir::NegZ));

    // ---- Trade ----
    // The offer floor: the middle of the hall, inside the velvet rope.
    // Floor rows run from the mouth (row 0) toward −Z.
    b.paint(hall, Rect::new(8, 5, 8, 6), Tile::Offer);
    // The boutique: the grotto's back wall either side of the fountain
    // (a back wall's cells run from starboard to port), the deck in front
    // of it, and the chandelier gallery overhead (a ceiling's rows run
    // from −Z).
    b.paint(boutique, Rect::new(0, 0, 8, 3), Tile::Stock);
    b.paint(boutique, Rect::new(16, 0, 8, 3), Tile::Stock);
    b.paint(grotto, Rect::new(0, 5, 7, 3), Tile::Stock);
    b.paint(grotto, Rect::new(17, 5, 7, 3), Tile::Stock);
    b.paint(gallery, Rect::new(1, 1, 6, 2), Tile::Stock);
    b.paint(gallery, Rect::new(17, 1, 6, 2), Tile::Stock);

    // ---- Hardware ----
    // A flank's cells run from −Z (port wall) or from +Z (starboard wall).
    // The bell pull, by the concierge's desk on the port wall, 3 m in.
    b.fixture(port, Rect::new(19, 1, 1, 1), Verb::Handshake);
    // The concierge's own bell, at the desk's far end.
    b.fixture(port, Rect::new(14, 1, 1, 1), Verb::Press(verbs::DING));
    // The disco switch, opposite.
    b.fixture(starboard, Rect::new(6, 1, 1, 1), Verb::Toggle(verbs::DISCO));
    // The fountain's tap, beside it on the boutique wall.
    b.fixture(boutique, Rect::new(8, 1, 1, 1), Verb::Toggle(verbs::JETS));
    // The portrait's tassel, beside the portrait: between its frame and
    // the column at the bay's port edge (a cell further out, the plate
    // stood half sunk in that column's shaft).
    b.fixture(portrait, Rect::new(6, 1, 1, 1), Verb::Toggle(verbs::UNVEIL));
    // The champagne tower's cord, in the lounge's port corner.
    b.fixture(lounge_port, Rect::new(3, 1, 1, 1), Verb::Press(verbs::POP));
    // The drapes' cord, in the lounge's starboard corner.
    b.fixture(
        lounge_stbd,
        Rect::new(2, 1, 1, 1),
        Verb::Toggle(verbs::DRAPES),
    );
    b.footing(super::footing::VENUS);
    b.finish()
}
