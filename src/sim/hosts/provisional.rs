//! The provisional host spaces: one plain box per role, standing in until
//! each host's own file replaces it (docs/SHIP.md, "The host contract").
//!
//! A box `w` cells across and `d` deep, its mouth wall at z = 0 with a
//! doorway in the middle, the ship lying beyond it at +Z.

use std::sync::OnceLock;

use super::{Build, Gap, Role, c};
use crate::sim::room::{Chart, Dir, Net, Rect, Tile, Verb};

/// The role's provisional net.
pub fn net(role: Role) -> &'static Net {
    static TRADE: OnceLock<Net> = OnceLock::new();
    static WRECK: OnceLock<Net> = OnceLock::new();
    static PARLOR: OnceLock<Net> = OnceLock::new();
    static PUMP: OnceLock<Net> = OnceLock::new();
    match role {
        Role::Trade => TRADE.get_or_init(|| plain(role, 8, 7)),
        Role::Wreck => WRECK.get_or_init(|| plain(role, 6, 4)),
        Role::Parlor => PARLOR.get_or_init(|| plain(role, 6, 5)),
        Role::Pump => PUMP.get_or_init(|| plain(role, 4, 4)),
    }
}

/// Wall height, cells.
const H: u8 = 4;

fn plain(role: Role, w: u8, d: u8) -> Net {
    let mut b = Build::new();
    let (x0, x1) = (-c(i32::from(w) / 2), -c(i32::from(w) / 2) + c(i32::from(w)));
    let z0 = -c(i32::from(d));
    let floor = b.chart(Chart::floor([x0, 0, z0], w, d, H).based(Tile::Staging));
    let ceiling = b.chart(Chart::ceiling([x0, c(i32::from(H)), z0], w, d, H).based(Tile::Staging));
    let far = b.chart(Chart::wall(Dir::PosZ, [x0, 0, z0], w, H, d).based(Tile::Staging));
    let left = b.chart(Chart::wall(Dir::PosX, [x0, 0, z0], d, H, w).based(Tile::Staging));
    b.chart(Chart::wall(Dir::NegX, [x1, 0, z0], d, H, w).based(Tile::Staging));
    for id in b.wall(
        Dir::NegZ,
        [x0, 0, 0],
        w,
        H,
        d,
        &[Gap {
            along: w / 2 - 1,
            w: 2,
            h: 3,
        }],
    ) {
        b.base(id, Tile::Staging);
    }
    // The floor's far row is the chart's last; its first is at the mouth.
    let handshake = Rect::new(d / 2, H - 2, 1, 1);
    match role {
        Role::Trade => {
            b.paint(far, Rect::new(0, H - 2, w, 2), Tile::Stock);
            b.paint(floor, Rect::new(0, d - 1, w, 1), Tile::Stock);
            // A shelf for what hangs, too: a pendant on offer is a pendant
            // the market can put out.
            b.paint(ceiling, Rect::new(0, 0, w, 1), Tile::Stock);
            b.paint(
                floor,
                Rect::new(w / 2 + 1, 1, w / 2 - 1, d - 3),
                Tile::Offer,
            );
            b.fixture(left, handshake, Verb::Handshake);
        }
        Role::Wreck => {
            b.paint(far, Rect::new(0, H - 2, w, 2), Tile::Stock);
            b.paint(floor, Rect::new(0, d - 1, w, 1), Tile::Stock);
            // The derelict's lamps are still on its deckhead.
            b.paint(ceiling, Rect::new(0, 0, w, 1), Tile::Stock);
            b.fixture(left, handshake, Verb::Handshake);
            b.fixture(left, Rect::new(1, H - 3, 1, 1), Verb::Toggle(0));
        }
        Role::Parlor => {
            b.paint(floor, Rect::new(1, 1, w - 2, 2), Tile::Offer);
            b.fixture(far, Rect::new(w / 2, H - 2, 1, 1), Verb::Handshake);
            b.fixture(left, Rect::new(1, H - 2, 1, 1), Verb::Press(0));
        }
        Role::Pump => {
            // The vending shelf along the far wall's foot, and a counter
            // for what is sold to its bins (docs/ECONOMY.md, 4.3).
            b.paint(floor, Rect::new(0, d - 1, w, 1), Tile::Stock);
            b.paint(floor, Rect::new(w / 2, 1, w / 2, 1), Tile::Offer);
            b.fixture(far, Rect::new(1, H - 2, 1, 1), Verb::Handshake);
            b.fixture(far, Rect::new(2, H - 2, 1, 1), Verb::Press(0));
            b.fixture(left, Rect::new(1, H - 2, 1, 1), Verb::Toggle(0));
        }
    }
    b.finish()
}
