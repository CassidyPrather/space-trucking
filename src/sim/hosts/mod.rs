//! Hosts: the places a space can be (docs/SHIP.md, "The host contract").
//!
//! The ship's own net lives in [`ship`]. Every other host — the eleven
//! points of interest and the three event places — owns one file here
//! with its [`Net`], and one file in the cabin with its look. A host's
//! *behaviour* is its [`Role`]; its *shape* is its net, and the shape is
//! the host's to decide within the laws `tests` keeps.

use std::sync::OnceLock;

use super::cargo::FINE;
use super::map::{POI_COUNT, PoiId};
use super::room::{Chart, ChartId, Dir, Fixture, Net, Paint, Rect, Tile, Verb, Walk};

// Public so the cabin's looks can name a host's own switch and press
// numbers rather than copy them; `net()` stays reached through `Host::net`.
#[allow(clippy::must_use_candidate)]
pub mod earth;
pub mod footing;
#[allow(clippy::must_use_candidate)]
pub mod guild;
#[allow(clippy::must_use_candidate)]
pub mod hermitage;
#[allow(clippy::must_use_candidate)]
pub mod jupiter;
#[allow(clippy::must_use_candidate)]
pub mod mars;
#[allow(clippy::must_use_candidate)]
pub mod neptune;
#[allow(clippy::must_use_candidate)]
pub mod parlor;
#[allow(clippy::must_use_candidate)]
pub mod pump;
#[allow(clippy::must_use_candidate)]
pub mod saturn;
pub mod ship;
#[allow(clippy::must_use_candidate)]
pub mod uranus;
#[allow(clippy::must_use_candidate)]
pub mod venus;
#[allow(clippy::must_use_candidate)]
pub mod wanderer;
#[allow(clippy::must_use_candidate)]
pub mod wreck;

/// **Which place a space is.** The registry's key: the eleven places on
/// the chart, and the three event places that are one of a kind by
/// nature. An appended table — its order is the save token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Host {
    Venus,
    Earth,
    Mars,
    Jupiter,
    Uranus,
    Neptune,
    /// The Guild Station, where every run begins.
    Guild,
    Saturn,
    /// The Hermitage: a hollowed rock, and a gift economy.
    Hermitage,
    /// The unnamed comet. It brings no space: you chip ice off it.
    Comet,
    /// `???`. It brings a trade room and stocks nothing.
    Wanderer,
    /// A derelict's hold.
    Wreck,
    /// The casino's parlor.
    Parlor,
    /// The gas station's pump bay.
    Pump,
}

/// Every host, in token order.
pub const HOSTS: [Host; 14] = [
    Host::Venus,
    Host::Earth,
    Host::Mars,
    Host::Jupiter,
    Host::Uranus,
    Host::Neptune,
    Host::Guild,
    Host::Saturn,
    Host::Hermitage,
    Host::Comet,
    Host::Wanderer,
    Host::Wreck,
    Host::Parlor,
    Host::Pump,
];

/// **What a docked space does** — the behaviour every rule dispatches on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// A point of interest's market: stock, an offer area, a handshake.
    Trade,
    /// A derelict's hold: salvage on its stock tiles, a handshake to
    /// claim the marked.
    Wreck,
    /// The casino: stake on the offer area, work the handshake.
    Parlor,
    /// The gas station: the handshake tops the tanks up.
    Pump,
}

impl Host {
    /// The host of the POI at map index `poi`.
    #[must_use]
    pub const fn at(poi: PoiId) -> Option<Self> {
        if (poi as usize) < POI_COUNT {
            Some(HOSTS[poi as usize])
        } else {
            None
        }
    }

    /// The map index of a POI host; `None` for an event place.
    #[must_use]
    pub const fn poi(self) -> Option<PoiId> {
        let t = self as u8;
        if (t as usize) < POI_COUNT {
            Some(t)
        } else {
            None
        }
    }

    /// Stable save token.
    #[must_use]
    pub const fn token(self) -> u8 {
        self as u8
    }

    /// Inverse of [`Host::token`].
    #[must_use]
    pub const fn from_token(token: u8) -> Option<Self> {
        if (token as usize) < HOSTS.len() {
            Some(HOSTS[token as usize])
        } else {
            None
        }
    }

    /// What this host does when docked.
    #[must_use]
    pub const fn role(self) -> Role {
        match self {
            Self::Wreck => Role::Wreck,
            Self::Parlor => Role::Parlor,
            Self::Pump => Role::Pump,
            _ => Role::Trade,
        }
    }

    /// **This host's space**, or `None` for a host that brings none
    /// (the comet).
    #[must_use]
    pub fn net(self) -> Option<&'static Net> {
        Some(match self {
            Self::Comet => return None,
            Self::Venus => venus::net(),
            Self::Earth => earth::net(),
            Self::Mars => mars::net(),
            Self::Jupiter => jupiter::net(),
            Self::Uranus => uranus::net(),
            Self::Neptune => neptune::net(),
            Self::Guild => guild::net(),
            Self::Saturn => saturn::net(),
            Self::Hermitage => hermitage::net(),
            Self::Wanderer => wanderer::net(),
            Self::Wreck => wreck::net(),
            Self::Parlor => parlor::net(),
            Self::Pump => pump::net(),
        })
    }
}

/// The ship's net.
#[must_use]
pub fn ship() -> &'static Net {
    ship::net()
}

/// One cell, in fine units.
pub const CELL: i32 = FINE as i32;

/// **A runtime author for a net**, for the nets that are easier to say
/// with a loop than a literal.
///
/// Everything it makes is leaked into `'static` once ([`Build::finish`] is
/// only ever called inside a `OnceLock`), so a built net is exactly as
/// static as a written one.
#[derive(Default)]
pub struct Build {
    charts: Vec<Chart>,
    fixtures: Vec<Fixture>,
    walks: Vec<Walk>,
}

/// One gap in a wall: `along` cells from the wall's low end, `w` cells
/// wide, from the deck up `h` cells.
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    pub along: u8,
    pub w: u8,
    pub h: u8,
}

impl Build {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a chart; answers its id.
    ///
    /// # Panics
    ///
    /// Past 255 charts.
    pub fn chart(&mut self, chart: Chart) -> ChartId {
        self.charts.push(chart);
        u8::try_from(self.charts.len() - 1).expect("too many charts")
    }

    /// Paint `rect` of chart `id` as `tile`, over whatever it had.
    pub fn paint(&mut self, id: ChartId, at: Rect, tile: Tile) {
        let chart = &mut self.charts[usize::from(id)];
        let mut paint = chart.paint.to_vec();
        paint.push(Paint { at, tile });
        chart.paint = Box::leak(paint.into_boxed_slice());
    }

    /// **Refuse the deck under the furniture**: paint every `(chart,
    /// rect)` of `footing` [`Tile::Fixture`], over whatever it had.
    ///
    /// A space's furniture is its look's, not its net's — a counter, a
    /// bench, a bunk is a prop the cabin places — and the deck under it
    /// is still deck, so until a net said otherwise the yard stood its
    /// rubbish in the flight desk and the lockers, and a trade's answer
    /// at Venus or Jupiter was set down on a first deck cell some
    /// furniture already filled. Every space's footing is derived from its look's props
    /// and their measured boxes and written down in [`footing`] by the
    /// cabin (`crates/cabin/src/footing.rs`), whose law fails the
    /// moment a prop moves and the table does not. Each net lays its own
    /// table last, so nothing painted after it can put a berth back
    /// under a prop.
    pub fn footing(&mut self, footing: footing::Footing) {
        for (id, chart) in self.charts.iter_mut().enumerate() {
            let mut paint = chart.paint.to_vec();
            let before = paint.len();
            paint.extend(
                footing
                    .iter()
                    .filter(|&&(on, _)| usize::from(on) == id)
                    .map(|&(_, at)| Paint {
                        at,
                        tile: Tile::Fixture,
                    }),
            );
            if paint.len() > before {
                chart.paint = Box::leak(paint.into_boxed_slice());
            }
        }
    }

    /// Set chart `id`'s base class.
    pub fn base(&mut self, id: ChartId, tile: Tile) {
        self.charts[usize::from(id)].base = tile;
    }

    /// Add a fixture.
    pub fn fixture(&mut self, chart: ChartId, at: Rect, verb: Verb) {
        self.fixtures.push(Fixture { chart, at, verb });
    }

    /// Add a walk.
    pub fn walk(&mut self, lo: [i32; 3], hi: [i32; 3], rise: Option<Dir>) {
        self.walks.push(Walk { lo, hi, rise });
    }

    /// The chart `id` as built so far.
    #[must_use]
    pub fn get(&self, id: ChartId) -> Chart {
        self.charts[usize::from(id)]
    }

    /// **A wall with doorways in it**: the wall facing `facing`, its low
    /// corner at `lo`, `w` cells along and `h` tall, split round every
    /// gap into the charts that are left — a run either side, and a
    /// lintel over each gap that has wall above it. Answers the charts,
    /// low end first.
    ///
    /// # Panics
    ///
    /// When a gap runs past the wall.
    pub fn wall(
        &mut self,
        facing: Dir,
        lo: [i32; 3],
        w: u8,
        h: u8,
        reach: u8,
        gaps: &[Gap],
    ) -> Vec<ChartId> {
        let along = match facing {
            Dir::PosZ | Dir::NegZ => 0,
            _ => 2,
        };
        let at = |cells: u8, up: u8| {
            let mut p = lo;
            p[along] += i32::from(cells) * CELL;
            p[1] += i32::from(up) * CELL;
            p
        };
        let mut out = Vec::new();
        let mut from = 0_u8;
        let mut gaps = gaps.to_vec();
        gaps.sort_by_key(|gap| gap.along);
        for gap in gaps {
            assert!(gap.along + gap.w <= w, "a gap past the wall's end");
            if gap.along > from {
                out.push(self.chart(Chart::wall(facing, at(from, 0), gap.along - from, h, reach)));
            }
            if gap.h < h {
                out.push(self.chart(Chart::wall(
                    facing,
                    at(gap.along, gap.h),
                    gap.w,
                    h - gap.h,
                    reach,
                )));
            }
            from = gap.along + gap.w;
        }
        if from < w {
            out.push(self.chart(Chart::wall(facing, at(from, 0), w - from, h, reach)));
        }
        out
    }

    /// Seal the build into a net.
    #[must_use]
    pub fn finish(self) -> Net {
        Net::new(
            Box::leak(self.charts.into_boxed_slice()),
            Box::leak(self.fixtures.into_boxed_slice()),
            Box::leak(self.walks.into_boxed_slice()),
        )
    }
}

/// Build a net once and keep it.
pub fn once(cell: &'static OnceLock<Net>, build: impl FnOnce() -> Net) -> &'static Net {
    cell.get_or_init(build)
}

/// The fine coordinate of `cells` cells.
#[must_use]
pub const fn c(cells: i32) -> i32 {
    cells * CELL
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::room::{LANE_COLS, LANE_ROWS, Plane};

    /// Every net the game has, the ship's included.
    fn every_net() -> Vec<(&'static str, &'static Net)> {
        let mut nets = vec![("ship", ship())];
        for host in HOSTS {
            if let Some(net) = host.net() {
                nets.push((Box::leak(format!("{host:?}").into_boxed_str()) as &str, net));
            }
        }
        nets
    }

    /// **Charts are honest** (docs/SHIP.md, law 4): every frame keeps the
    /// handedness law, every fixture lies in its chart, and every sheet
    /// fits its lane.
    #[test]
    fn every_net_is_honest() {
        for (name, net) in every_net() {
            for (id, chart) in net.charts.iter().enumerate() {
                assert!(chart.honest(), "{name} chart {id} breaks the frame law");
                assert!(chart.w > 0 && chart.h > 0, "{name} chart {id} is empty");
            }
            for fixture in net.fixtures {
                let chart = net.chart(fixture.chart);
                assert!(
                    fixture.at.x + fixture.at.w <= chart.w
                        && fixture.at.y + fixture.at.h <= chart.h,
                    "{name}: a fixture past its chart"
                );
            }
            let (cols, rows) = net.grid();
            assert!(
                cols <= LANE_COLS && rows <= LANE_ROWS,
                "{name}'s sheet is past its lane"
            );
        }
    }

    /// **The host contract** (docs/SHIP.md, laws 2 and 3): every role
    /// declares what its beats need, and three things to do.
    #[test]
    fn every_host_keeps_its_contract() {
        for host in HOSTS {
            let Some(net) = host.net() else { continue };
            let count = |tile: Tile| net.cells().filter(|&(_, _, t)| t == tile).count();
            let handshakes = net
                .fixtures
                .iter()
                .filter(|f| f.verb == Verb::Handshake)
                .count();
            assert_eq!(handshakes, 1, "{host:?} wants exactly one handshake");
            let (stock, offer) = (count(Tile::Stock), count(Tile::Offer));
            match host.role() {
                Role::Trade => assert!(
                    stock >= 2 && offer >= 2,
                    "{host:?}: stock {stock}, offer {offer}"
                ),
                Role::Wreck => assert!(stock >= 2, "{host:?}"),
                Role::Parlor => assert!(offer >= 2, "{host:?}"),
                Role::Pump => {}
            }
            let things = handshakes
                + usize::from(stock > 0)
                + usize::from(offer > 0)
                + net
                    .fixtures
                    .iter()
                    .filter(|f| matches!(f.verb, Verb::Toggle(_) | Verb::Press(_)))
                    .count();
            assert!(things >= 3, "{host:?} has {things} interactive things");
            assert!(
                net.charts.iter().any(|chart| chart.plane == Plane::Floor
                    && chart.origin[1] == 0
                    && touches_mouth(chart)),
                "{host:?} has no floor at its mouth"
            );
        }
    }

    /// Whether a floor chart reaches the mouth: its +Z edge within a cell
    /// of the origin's plane, spanning x = 0.
    fn touches_mouth(chart: &Chart) -> bool {
        let (x0, z1) = (chart.origin[0], chart.origin[2]);
        let x1 = x0 + i32::from(chart.w) * CELL;
        z1.abs() <= CELL && x0 <= 0 && x1 >= 0
    }
}
