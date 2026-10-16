//! **The Spacing Guild Station** (docs/HOSTS.md): the customs hall, and
//! the first place outside the ship a player ever stands — every run
//! begins docked here.
//!
//! A queue, a hall, a balcony of clerks, and an edge. The mouth opens on
//! a low **vestibule** where you take a ticket; it opens on the
//! double-height **hall**: the bonded armoury caged along the port wall
//! (the stock), the long customs counter down the starboard side under
//! the dispatch **gallery** (the offer floor in front of it, the chit
//! press on its face), a stair up to the gallery, and at the far end no
//! wall at all — a railing, an **overlook** jutting out over a drop, and
//! across the drop the Guild's hangar: a wall of shutters taller than
//! the station, shut, with the hum leaking violet round its seams.
//!
//! On the structural kit's grid: a module is four cells (2.5 m), a storey
//! 3 m. Cells, with the mouth at the origin and the depth to −Z:
//!
//! ```text
//!   z   0 ┌──┬door┬──┐            the mouth; the ship lies beyond
//!         │ vestibule │ x −6..6
//!   z  −8 ┌────┘       └──────┬──┐
//!         │ cage         gallery │ (up, x 4..12, over the counter)
//!         │ (stock)          │ c │ counter face at x 9
//!   z −22 │            ┌─┐   │ o │
//!         │      stair │▲│offer u│ stair x 0..4, rising to −Z
//!   z −28 │            │ │   │ n │ landing (up) x 0..4, z −32..−28
//!   z −32 └────┐overlook┌──────┴──┘ railing; the hangar beyond
//!         z −36└──console┘
//!            x −12        0    4   9 12
//! ```

use std::sync::OnceLock;

use super::ship::STOREY;
use super::{Build, Gap, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// Wall charts are four cells tall (the reach of a hung piece).
const H: u8 = 4;

/// The Guild's switch bits and press numbers. The look
/// (`crates/cabin/src/poi/guild.rs`) keeps the same numbers.
mod verbs {
    /// The shutter's warning beacons, at the overlook console.
    pub const BEACONS: u8 = 0;
    /// The armoury's lockdown: the barred gate swings shut.
    pub const LOCKDOWN: u8 = 1;
    /// The gallery's blinds over the windows to space.
    pub const BLINDS: u8 = 2;
    /// The ticket dispenser in the vestibule.
    pub const TICKET: u8 = 0;
    /// The desk bell on the counter.
    pub const BELL: u8 = 1;
    /// The shutter's klaxon, at the overlook console.
    pub const KLAXON: u8 = 2;
    /// The pneumatic tube on the gallery's near wall.
    pub const TUBE: u8 = 3;
}

/// The Guild's net.
pub fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(build)
}

#[allow(clippy::too_many_lines)] // a floor plan, read top to bottom
fn build() -> Net {
    let mut b = Build::new();
    let up = STOREY;

    // ---- The vestibule: the queue, under a 3 m ceiling ----
    b.chart(Chart::floor([c(-6), 0, c(-8)], 12, 8, H).based(Tile::Staging));
    b.chart(Chart::wall(Dir::PosX, [c(-6), 0, c(-8)], 8, H, 12).based(Tile::Staging));
    let vest_stbd =
        b.chart(Chart::wall(Dir::NegX, [c(6), 0, c(-8)], 8, H, 12).based(Tile::Staging));
    // The mouth: a doorway as wide as the airlock.
    for id in b.wall(
        Dir::NegZ,
        [c(-6), 0, 0],
        12,
        H,
        8,
        &[Gap {
            along: 4,
            w: 4,
            h: H,
        }],
    ) {
        b.base(id, Tile::Staging);
    }

    // ---- The hall: two storeys tall, open at its far end ----
    // The floor, round the stair's footprint (x 0..4, z −28..−22).
    let armoury_floor = b.chart(Chart::floor([c(-12), 0, c(-32)], 12, 24, H).based(Tile::Staging));
    b.chart(Chart::floor([0, 0, c(-32)], 4, 4, H).based(Tile::Staging));
    b.chart(Chart::floor([0, 0, c(-22)], 4, 14, H).based(Tile::Staging));
    let counter_floor = b.chart(Chart::floor([c(4), 0, c(-32)], 5, 24, H).based(Tile::Staging));
    // The port wall: the armoury's back.
    let port = b.chart(Chart::wall(Dir::PosX, [c(-12), 0, c(-32)], 24, H, 22).based(Tile::Staging));
    // The near wall, either side of the vestibule's opening.
    b.chart(Chart::wall(Dir::NegZ, [c(-12), 0, c(-8)], 6, H, 24).based(Tile::Staging));
    b.chart(Chart::wall(Dir::NegZ, [c(6), 0, c(-8)], 3, H, 24).based(Tile::Staging));
    // The customs counter: a waist-high wall the length of the hall, the
    // clerks behind it.
    let counter =
        b.chart(Chart::wall(Dir::NegX, [c(9), 0, c(-32)], 24, 2, 21).based(Tile::Staging));
    // The overlook, jutting out over the hangar, and its console.
    b.chart(Chart::floor([c(-4), 0, c(-36)], 8, 4, H).based(Tile::Staging));
    let console = b.chart(Chart::wall(Dir::PosZ, [c(-2), 0, c(-36)], 4, 2, 4).based(Tile::Staging));

    // ---- The gallery: the dispatch floor, one storey up ----
    b.chart(Chart::floor([c(4), up, c(-32)], 8, 24, H).based(Tile::Staging));
    // The landing the stair arrives on, at the hangar's edge.
    b.chart(Chart::floor([0, up, c(-32)], 4, 4, H).based(Tile::Staging));
    let gallery_stbd =
        b.chart(Chart::wall(Dir::NegX, [c(12), up, c(-32)], 24, H, 8).based(Tile::Staging));
    let gallery_near =
        b.chart(Chart::wall(Dir::NegZ, [c(4), up, c(-8)], 8, H, 24).based(Tile::Staging));

    // ---- The stair: up beside the gallery, rising toward the hangar ----
    b.walk([0, 0, c(-28)], [c(4), up, c(-22)], Some(Dir::NegZ));

    // ---- The trade ----
    // The armoury: guns hung on the port wall behind the cage, and the
    // bonded floor in front of them. The wall's first cell is its far end.
    b.paint(port, Rect::new(8, 1, 8, 2), Tile::Stock);
    b.paint(armoury_floor, Rect::new(0, 8, 2, 8), Tile::Stock);
    // The cage's roof, a storey up over that bonded floor: what hangs is
    // hung from its bars.
    let cage_roof = b.chart(Chart::ceiling([c(-12), up, c(-24)], 2, 8, 4).based(Tile::Staging));
    b.paint(cage_roof, Rect::new(0, 0, 2, 8), Tile::Stock);
    // The inspection floor in front of the counter: what you are
    // declaring goes here. The chart's first row is its near end.
    b.paint(counter_floor, Rect::new(0, 15, 4, 8), Tile::Offer);

    // ---- The hardware ----
    // The chit press, on the counter's face: you do not shake hands with
    // the Guild, you get stamped. The counter's first cell is its near end.
    b.fixture(counter, Rect::new(19, 0, 1, 1), Verb::Handshake);
    b.fixture(counter, Rect::new(16, 0, 1, 1), Verb::Press(verbs::BELL));
    // Take a number. The vestibule wall's first cell is at the mouth.
    b.fixture(vest_stbd, Rect::new(2, 1, 1, 1), Verb::Press(verbs::TICKET));
    // The armoury's lockdown lever, just past the cage.
    b.fixture(port, Rect::new(18, 1, 1, 1), Verb::Toggle(verbs::LOCKDOWN));
    // The overlook console: the shutter's beacons, and its klaxon. Its
    // first cell is its starboard end.
    b.fixture(console, Rect::new(2, 0, 1, 1), Verb::Toggle(verbs::BEACONS));
    b.fixture(console, Rect::new(1, 0, 1, 1), Verb::Press(verbs::KLAXON));
    // The gallery: the blinds' pull, and the pneumatic tube.
    b.fixture(
        gallery_stbd,
        Rect::new(5, 1, 1, 1),
        Verb::Toggle(verbs::BLINDS),
    );
    b.fixture(
        gallery_near,
        Rect::new(6, 1, 1, 1),
        Verb::Press(verbs::TUBE),
    );
    b.footing(super::footing::GUILD);
    b.finish()
}
