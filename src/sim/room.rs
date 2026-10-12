//! Spaces: the ship, and whatever is docked to it (docs/SHIP.md).
//!
//! There are three slots and the slot is the [`RoomId`]: the ship, the
//! place docked at the port airlock, and the event alongside to
//! starboard. Each is described by a [`Net`] — static, authored data:
//! the **charts** cargo stands on, hangs from or is laid into, the
//! **paint** that says what each of their cells is, the **fixtures** set
//! into them, and the **walks** a body may stand on that no cargo does.
//!
//! A chart is one axis-aligned rectangle of whole cells with a plane
//! (floor, wall, ceiling) and a 3D frame in the space's own coordinates.
//! Cargo positions are fine units on the space's **sheet**: its charts
//! packed side by side, each in its own rectangle with a gutter round it,
//! so no footprint can ever straddle two. Packing is a pure function of
//! the net, done once ([`Net::sheet`]), so a saved position names the
//! same ground on every machine that runs the same code.
//!
//! Nothing in the sim reads a float here. A chart's frame is integer fine
//! units, and its axes are signed unit axes.

use std::sync::OnceLock;

use super::Vec2;
use super::cargo::{Category, FINE, Turn};

pub use super::hosts::{HOSTS, Host, Role};

/// Index of one space slot: [`SHIP`], [`PORT`] or [`STARBOARD`].
pub type RoomId = u8;

/// The ship. Always there, and the only space that rides.
pub const SHIP: RoomId = 0;

/// The port airlock's slot: the point of interest you are docked at.
pub const PORT: RoomId = 1;

/// The starboard airlock's slot: the event alongside.
pub const STARBOARD: RoomId = 2;

/// How many slots there are.
pub const MAX_ROOMS: usize = 3;

/// Index of one chart of a net.
pub type ChartId = u8;

/// **Which plane class a chart is**: what a kind's mount is asked of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Plane {
    Floor,
    Wall,
    Ceiling,
}

/// A signed unit axis of a space's frame. A space is Y-up; its bow (for
/// the ship) or its depth (for a host, away from the airlock) is −Z.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    PosX,
    NegX,
    PosY,
    NegY,
    PosZ,
    NegZ,
}

impl Dir {
    /// The axis as a vector of ±1.
    #[must_use]
    pub const fn vec(self) -> [i32; 3] {
        match self {
            Self::PosX => [1, 0, 0],
            Self::NegX => [-1, 0, 0],
            Self::PosY => [0, 1, 0],
            Self::NegY => [0, -1, 0],
            Self::PosZ => [0, 0, 1],
            Self::NegZ => [0, 0, -1],
        }
    }

    /// The opposite axis.
    #[must_use]
    pub const fn flip(self) -> Self {
        match self {
            Self::PosX => Self::NegX,
            Self::NegX => Self::PosX,
            Self::PosY => Self::NegY,
            Self::NegY => Self::PosY,
            Self::PosZ => Self::NegZ,
            Self::NegZ => Self::PosZ,
        }
    }
}

/// `a × b` of two unit axes.
const fn cross(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

const fn same(a: [i32; 3], b: [i32; 3]) -> bool {
    a[0] == b[0] && a[1] == b[1] && a[2] == b[2]
}

const fn neg(a: [i32; 3]) -> [i32; 3] {
    [-a[0], -a[1], -a[2]]
}

/// What a cell's colour reads as, and therefore how it behaves.
///
/// The class is declared once by the net; the rules and the paint read
/// the same declaration, so a tile that *looks* like an offer area and
/// does not behave like one cannot exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    /// Ordinary deck, wall, or ceiling aboard: an ordinary berth.
    Plain,
    /// A docked space's own ordinary fabric. It berths exactly as
    /// [`Tile::Plain`] does, and it is the one class **nothing stays
    /// on**: a place you visit stays behind, and what you left standing
    /// in it does not ride out with you (docs/ROOMS.md, "The staging
    /// law").
    Staging,
    /// A chalked square in the place's own enamel. Cargo berthed here is
    /// *proposed*, not surrendered.
    Offer,
    /// The place's enamel, filled: its own goods. Not the player's.
    Stock,
    /// Hazard chevrons: the burner's hopper. Anything berthed here is fed
    /// to the fire on the stoker's beat.
    Consume,
    /// Bare fabric a fixture already fills. Never a berth
    /// (`Violation::Fixture`).
    Fixture,
}

impl Tile {
    /// **Whether the player may set their own cargo on a cell of this
    /// class.** The place's own goods are the place's, and a fixture's
    /// cell is already full of hardware; everything else accepts.
    #[must_use]
    pub const fn takes_your_cargo(self) -> bool {
        match self {
            Self::Plain | Self::Staging | Self::Offer | Self::Consume => true,
            Self::Stock | Self::Fixture => false,
        }
    }
}

/// A rect of one chart's cells, in that chart's own cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
}

impl Rect {
    #[must_use]
    pub const fn new(x: u8, y: u8, w: u8, h: u8) -> Self {
        Self { x, y, w, h }
    }

    #[must_use]
    pub const fn contains(self, x: u8, y: u8) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// One rect of a chart painted a tile class over the chart's base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub at: Rect,
    pub tile: Tile,
}

/// **One surface cargo can be on**: a rectangle of whole cells.
///
/// `origin` is where the chart's own cell `(0, 0)` corner stands in the
/// space, in fine units; `u` and `v` are the space's axes its own `+x`
/// and `+y` run along, one cell per cell. The handedness is fixed:
/// **`u × v` points into the space** — out of the floor, down off the
/// ceiling, away from a wall — which is the net's old law (the sheet is
/// the surface seen from behind) said once for every chart. The
/// constructors ([`Chart::floor`], [`Chart::wall`], [`Chart::ceiling`])
/// keep it; nobody needs to think about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chart {
    pub plane: Plane,
    pub w: u8,
    pub h: u8,
    pub origin: [i32; 3],
    pub u: Dir,
    pub v: Dir,
    /// Clear air in front of the chart, in whole cells: how far a body
    /// may be lifted off it (`cargo::lift_cap`).
    pub reach: u8,
    /// The class every cell has that no paint claims.
    pub base: Tile,
    pub paint: &'static [Paint],
    /// The goods this chart's stock is for, where a host keeps more than
    /// one shelf and they are not interchangeable: a kind of this
    /// category is shelved here before anywhere else, and anything else
    /// here last (`barter::stock_tiles`). `None` takes whatever fits.
    pub lean: Option<Category>,
}

impl Chart {
    /// A floor `w` cells along +X and `d` cells along −Z, its +X/+Z
    /// corner... its **low corner** (least X, least Z) at fine `lo`.
    #[must_use]
    pub const fn floor(lo: [i32; 3], w: u8, d: u8, reach: u8) -> Self {
        Self {
            plane: Plane::Floor,
            w,
            h: d,
            origin: [lo[0], lo[1], lo[2] + d as i32 * FINE as i32],
            u: Dir::PosX,
            v: Dir::NegZ,
            reach,
            base: Tile::Plain,
            paint: &[],
            lean: None,
        }
    }

    /// A ceiling over the same ground a [`Chart::floor`] with the same
    /// `lo` and size covers, at `lo`'s height.
    #[must_use]
    pub const fn ceiling(lo: [i32; 3], w: u8, d: u8, reach: u8) -> Self {
        Self {
            plane: Plane::Ceiling,
            w,
            h: d,
            origin: lo,
            u: Dir::PosX,
            v: Dir::PosZ,
            reach,
            base: Tile::Plain,
            paint: &[],
            lean: None,
        }
    }

    /// A wall facing `facing` (its inward normal, horizontal), `w` cells
    /// along it and `h` cells tall, its **low corner** (least X, least Y,
    /// least Z) at fine `lo`.
    ///
    /// # Panics
    ///
    /// At compile time, when `facing` is vertical.
    #[must_use]
    pub const fn wall(facing: Dir, lo: [i32; 3], w: u8, h: u8, reach: u8) -> Self {
        let (wf, hf) = (w as i32 * FINE as i32, h as i32 * FINE as i32);
        let top = lo[1] + hf;
        let (origin, u) = match facing {
            Dir::PosZ => ([lo[0] + wf, top, lo[2]], Dir::NegX),
            Dir::NegZ => ([lo[0], top, lo[2]], Dir::PosX),
            Dir::PosX => ([lo[0], top, lo[2]], Dir::PosZ),
            Dir::NegX => ([lo[0], top, lo[2] + wf], Dir::NegZ),
            Dir::PosY | Dir::NegY => panic!("a wall faces sideways"),
        };
        Self {
            plane: Plane::Wall,
            w,
            h,
            origin,
            u,
            v: Dir::NegY,
            reach,
            base: Tile::Plain,
            paint: &[],
            lean: None,
        }
    }

    /// This chart with base class `tile`.
    #[must_use]
    pub const fn based(mut self, tile: Tile) -> Self {
        self.base = tile;
        self
    }

    /// This chart's stock kept for goods of `category` first.
    #[must_use]
    pub const fn leaning(mut self, category: Category) -> Self {
        self.lean = Some(category);
        self
    }

    /// This chart with `paint` over its base.
    #[must_use]
    pub const fn painted(mut self, paint: &'static [Paint]) -> Self {
        self.paint = paint;
        self
    }

    /// The inward normal.
    #[must_use]
    pub const fn normal(self) -> [i32; 3] {
        cross(self.u.vec(), self.v.vec())
    }

    /// Whether the frame is one the net's law allows: the two axes
    /// perpendicular, and the inward normal the plane's.
    #[must_use]
    pub const fn honest(self) -> bool {
        let n = self.normal();
        let len = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
        len == 1
            && match self.plane {
                Plane::Floor => same(n, [0, 1, 0]),
                Plane::Ceiling => same(n, [0, -1, 0]),
                Plane::Wall => n[1] == 0,
            }
    }

    /// **Where an upright body's across axis lies on this chart**, in
    /// quarter turns from the chart's `+x` toward its `+y`.
    ///
    /// The across axis is a body's right as a person facing it sees it.
    /// On a wall that is the viewer's right as they face the wall. On the
    /// deck and the deckhead an upright body at `Turn(0)` faces the
    /// sheet's +y — away from the chart's top edge, which is what lets
    /// `cargo::default_turn` back a body onto whichever edge it stands
    /// by — so a person facing it sees its right at up × v.
    #[must_use]
    pub const fn base_quarters(self) -> u8 {
        let across = match self.plane {
            // Facing the wall is looking along −normal; right is that
            // crossed with up.
            Plane::Wall => cross(neg(self.normal()), [0, 1, 0]),
            Plane::Floor | Plane::Ceiling => cross([0, 1, 0], self.v.vec()),
        };
        let (u, v) = (self.u.vec(), self.v.vec());
        if same(across, u) {
            0
        } else if same(across, v) {
            1
        } else if same(across, neg(u)) {
            2
        } else {
            3
        }
    }

    /// The point fine `(x, y)` of this chart's own cells names, in the
    /// space's fine units.
    #[must_use]
    pub const fn point(self, x: i32, y: i32) -> [i64; 3] {
        let (u, v) = (self.u.vec(), self.v.vec());
        [
            self.origin[0] as i64 + (u[0] * x + v[0] * y) as i64,
            self.origin[1] as i64 + (u[1] * x + v[1] * y) as i64,
            self.origin[2] as i64 + (u[2] * x + v[2] * y) as i64,
        ]
    }

    /// The class of this chart's own cell `(x, y)`: the last paint that
    /// covers it, or the base.
    #[must_use]
    pub const fn tile(self, x: u8, y: u8) -> Tile {
        let mut tile = self.base;
        let mut i = 0;
        while i < self.paint.len() {
            if self.paint[i].at.contains(x, y) {
                tile = self.paint[i].tile;
            }
            i += 1;
        }
        tile
    }
}

/// What a press on a fixture does (docs/SHIP.md, "Interactive hardware").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verb {
    /// Strike the deal, claim the salvage, spin the wager, top up.
    Handshake,
    /// Flip bit `n` of the space's switch word.
    Toggle(u8),
    /// Momentary: a cue and nothing else.
    Press(u8),
    /// Shut the airlock on a docked space — the free way out.
    Latch,
}

/// **Click-functional hardware set into a chart.** Its cells paint
/// [`Tile::Fixture`] and refuse cargo; a press on any of them runs the
/// verb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fixture {
    pub chart: ChartId,
    pub at: Rect,
    pub verb: Verb,
}

/// **Somewhere a body may stand that is not a chart** — a stair's
/// treads, a doorway's sill, the deck under the helm.
///
/// Fine units of the space; the floor is `lo[1]`, rising to `hi[1]` along
/// `rise` when the walk is a ramp. The sim never reads one; the
/// presentation unions them with the floor charts to get where the camera
/// may walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walk {
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub rise: Option<Dir>,
}

/// **A chart as the sheet knows it**: its id, its plane, and the base
/// angle an upright body lies at on it ([`Chart::base_quarters`]).
///
/// What every rule that used to ask "which of the six planes" asks now.
/// Two surfs are equal exactly when they are the same chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Surf {
    pub chart: ChartId,
    pub plane: Plane,
    pub base: u8,
}

impl Surf {
    /// Whether a body lies ON this chart (the deck, the deckhead) rather
    /// than hanging against it.
    #[must_use]
    pub const fn flat(self) -> bool {
        !matches!(self.plane, Plane::Wall)
    }

    /// The base angle as a [`Turn`].
    #[must_use]
    pub const fn base_turn(self) -> Turn {
        Turn::quarters(self.base)
    }
}

/// Cells of gutter round every chart on the sheet.
const GUTTER: u8 = 1;

/// How wide the packer lets a row of the sheet run, in cells.
const SHEET_ROW: u16 = 120;

/// The packed sheet: where each chart's cell `(0, 0)` lies, and a
/// lookup from sheet cell to chart.
#[derive(Debug)]
pub struct Sheet {
    pub at: Vec<(u8, u8)>,
    pub cols: u8,
    pub rows: u8,
    cells: Vec<u8>,
}

/// The cell lookup's "no chart".
const NONE: u8 = u8::MAX;

/// **One space's description**: static, authored, the same shape for the
/// ship and every host (docs/SHIP.md, "What a space is").
pub struct Net {
    pub charts: &'static [Chart],
    pub fixtures: &'static [Fixture],
    pub walks: &'static [Walk],
    sheet: OnceLock<Sheet>,
}

impl std::fmt::Debug for Net {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Net")
            .field("charts", &self.charts.len())
            .field("fixtures", &self.fixtures.len())
            .finish_non_exhaustive()
    }
}

impl PartialEq for Net {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Net {}

impl Net {
    #[must_use]
    pub const fn new(
        charts: &'static [Chart],
        fixtures: &'static [Fixture],
        walks: &'static [Walk],
    ) -> Self {
        Self {
            charts,
            fixtures,
            walks,
            sheet: OnceLock::new(),
        }
    }

    /// **The packed sheet.** Charts in declaration order, left to right
    /// in rows [`SHEET_ROW`] wide, each with a [`GUTTER`] round it.
    /// Deterministic and computed once.
    ///
    /// # Panics
    ///
    /// When the charts do not fit a sheet a `u8` can index — a net that
    /// big is a net nobody should have authored, and the hosts' own test
    /// sweep catches it first.
    pub fn sheet(&self) -> &Sheet {
        self.sheet.get_or_init(|| {
            let mut at = Vec::with_capacity(self.charts.len());
            let (mut x, mut y, mut row) = (u16::from(GUTTER), u16::from(GUTTER), 0_u16);
            let mut cols = 0_u16;
            for chart in self.charts {
                let (w, h) = (u16::from(chart.w), u16::from(chart.h));
                if x + w + u16::from(GUTTER) > SHEET_ROW && x > u16::from(GUTTER) {
                    x = u16::from(GUTTER);
                    y += row + u16::from(GUTTER);
                    row = 0;
                }
                at.push((
                    u8::try_from(x).expect("sheet too wide"),
                    u8::try_from(y).expect("sheet too tall"),
                ));
                x += w + u16::from(GUTTER);
                cols = cols.max(x);
                row = row.max(h);
            }
            let rows = y + row + u16::from(GUTTER);
            let (cols, rows) = (
                u8::try_from(cols).expect("sheet too wide"),
                u8::try_from(rows).expect("sheet too tall"),
            );
            let mut cells = vec![NONE; usize::from(cols) * usize::from(rows)];
            for (id, (chart, &(cx, cy))) in self.charts.iter().zip(&at).enumerate() {
                for j in 0..chart.h {
                    for i in 0..chart.w {
                        let at = usize::from(cy + j) * usize::from(cols) + usize::from(cx + i);
                        cells[at] = u8::try_from(id).expect("too many charts");
                    }
                }
            }
            Sheet {
                at,
                cols,
                rows,
                cells,
            }
        })
    }

    /// The sheet's bounding grid, `(cols, rows)`.
    #[must_use]
    pub fn grid(&self) -> (u8, u8) {
        let sheet = self.sheet();
        (sheet.cols, sheet.rows)
    }

    /// The chart under sheet cell `(x, y)` and that cell in the chart's
    /// own cells, or `None` for a gutter.
    #[must_use]
    pub fn locate(&self, x: u8, y: u8) -> Option<(ChartId, u8, u8)> {
        let sheet = self.sheet();
        if x >= sheet.cols || y >= sheet.rows {
            return None;
        }
        let id = sheet.cells[usize::from(y) * usize::from(sheet.cols) + usize::from(x)];
        if id == NONE {
            return None;
        }
        let (cx, cy) = sheet.at[usize::from(id)];
        Some((id, x - cx, y - cy))
    }

    /// The chart `surf` names.
    #[must_use]
    pub fn chart(&self, id: ChartId) -> &'static Chart {
        &self.charts[usize::from(id)]
    }

    /// The [`Surf`] of chart `id`.
    #[must_use]
    pub fn surf(&self, id: ChartId) -> Surf {
        let chart = self.chart(id);
        Surf {
            chart: id,
            plane: chart.plane,
            base: chart.base_quarters(),
        }
    }

    /// Every chart's surf, in id order.
    pub fn surfs(&self) -> impl Iterator<Item = Surf> + '_ {
        (0..self.charts.len()).map(|id| self.surf(u8::try_from(id).expect("too many charts")))
    }

    /// Which chart sheet cell `(x, y)` lies in, or `None` for a gutter.
    #[must_use]
    pub fn surface_of(&self, x: u8, y: u8) -> Option<Surf> {
        self.locate(x, y).map(|(id, _, _)| self.surf(id))
    }

    /// **A chart's rect on the sheet**, `(x0, y0, w, h)` in cells.
    #[must_use]
    pub fn chart_rect(&self, surf: Surf) -> (u8, u8, u8, u8) {
        let chart = self.chart(surf.chart);
        let (x, y) = self.sheet().at[usize::from(surf.chart)];
        (x, y, chart.w, chart.h)
    }

    /// How deep the space stands off chart `surf`, in cells.
    #[must_use]
    pub fn section(&self, surf: Surf) -> u8 {
        self.chart(surf.chart).reach
    }

    /// The fixture whose rect covers sheet cell `(x, y)`, if any.
    #[must_use]
    pub fn fixture_at(&self, x: u8, y: u8) -> Option<(usize, Fixture)> {
        let (chart, cx, cy) = self.locate(x, y)?;
        self.fixtures
            .iter()
            .enumerate()
            .find(|(_, f)| f.chart == chart && f.at.contains(cx, cy))
            .map(|(i, f)| (i, *f))
    }

    /// The first fixture with `verb`, if the net declares one.
    #[must_use]
    pub fn fixture(&self, verb: Verb) -> Option<Fixture> {
        self.fixtures.iter().copied().find(|f| f.verb == verb)
    }

    /// Sheet cell `(x, y)` of one fixture's rect: its top-left.
    #[must_use]
    pub fn fixture_cell(&self, fixture: Fixture) -> (u8, u8) {
        let (cx, cy) = self.sheet().at[usize::from(fixture.chart)];
        (cx + fixture.at.x, cy + fixture.at.y)
    }

    /// **What sheet cell `(x, y)` is**, or `None` where there is no cell.
    /// The single declaration the rules and the paint both read.
    #[must_use]
    pub fn tile_of(&self, x: u8, y: u8) -> Option<Tile> {
        let (id, cx, cy) = self.locate(x, y)?;
        if self.fixture_at(x, y).is_some() {
            return Some(Tile::Fixture);
        }
        Some(self.chart(id).tile(cx, cy))
    }

    /// The space point fine sheet position `(x, y)` names: on the chart
    /// whose cell holds it, in the space's fine units.
    #[must_use]
    pub fn point(&self, surf: Surf, x: i32, y: i32) -> [i64; 3] {
        let (cx, cy, _, _) = self.chart_rect(surf);
        let (fx, fy) = (
            i32::from(cx) * i32::from(FINE),
            i32::from(cy) * i32::from(FINE),
        );
        self.chart(surf.chart).point(x - fx, y - fy)
    }

    /// Every sheet cell, row-major, with its tile.
    pub fn cells(&self) -> impl Iterator<Item = (u8, u8, Tile)> + '_ {
        let (cols, rows) = self.grid();
        (0..rows).flat_map(move |y| {
            (0..cols).filter_map(move |x| self.tile_of(x, y).map(|tile| (x, y, tile)))
        })
    }
}

/// Why a detach was refused. One variant per rule, so the presentation
/// can flash the matching tell. A refusal is a cue, not an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing is docked there.
    Absent,
    /// The ship is not a place you leave.
    Riding,
    /// A crew body is in the space.
    Aboard,
    /// Cargo of the player's rests in the space.
    Cargo,
    /// A proposal still lies on the space's offer area.
    Pending,
}

/// **What is docked where.** The ship is always slot [`SHIP`]; the two
/// airlocks each hold a host or nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rooms {
    docked: [Option<Host>; 2],
}

impl Rooms {
    /// The ship as it leaves the yard: nothing alongside.
    #[must_use]
    pub const fn new() -> Self {
        Self { docked: [None; 2] }
    }

    /// The host docked in slot `id`, if any. The ship is nobody's host.
    #[must_use]
    pub const fn host(&self, id: RoomId) -> Option<Host> {
        match id {
            PORT => self.docked[0],
            STARBOARD => self.docked[1],
            _ => None,
        }
    }

    /// The net of slot `id`, if anything is there.
    #[must_use]
    pub fn net(&self, id: RoomId) -> Option<&'static Net> {
        if id == SHIP {
            return Some(super::hosts::ship());
        }
        self.host(id).and_then(Host::net)
    }

    /// What a docked space does, if one is there.
    #[must_use]
    pub fn role(&self, id: RoomId) -> Option<Role> {
        self.host(id).map(Host::role)
    }

    /// Every occupied slot and its net, in id order.
    pub fn iter(&self) -> impl Iterator<Item = (RoomId, &'static Net)> + '_ {
        (0..MAX_ROOMS as RoomId).filter_map(|id| self.net(id).map(|net| (id, net)))
    }

    /// What sheet cell `(x, y)` of slot `id` is, or `None` for no cell.
    #[must_use]
    pub fn tile(&self, id: RoomId, x: u8, y: u8) -> Option<Tile> {
        self.net(id)?.tile_of(x, y)
    }

    /// **A space's ordinary class**: plain aboard, staging anywhere you
    /// only visit.
    #[must_use]
    pub const fn ordinary(&self, id: RoomId) -> Tile {
        if id == SHIP {
            Tile::Plain
        } else {
            Tile::Staging
        }
    }

    /// Whether `id` is the ship.
    #[must_use]
    pub const fn riding(&self, id: RoomId) -> bool {
        id == SHIP
    }

    /// The slot a host of `role` docks in.
    #[must_use]
    pub const fn slot_for(role: Role) -> RoomId {
        match role {
            Role::Trade => PORT,
            Role::Wreck | Role::Parlor | Role::Pump => STARBOARD,
        }
    }

    /// Dock `host` at its airlock, replacing nothing (the caller has
    /// already cleared the slot). Answers the slot, or `None` for a host
    /// that brings no space.
    pub fn dock(&mut self, host: Host) -> Option<RoomId> {
        host.net()?;
        let slot = Self::slot_for(host.role());
        self.docked[usize::from(slot - 1)] = Some(host);
        Some(slot)
    }

    /// Cast off slot `id`. The gates are the caller's.
    pub fn undock(&mut self, id: RoomId) -> Result<Host, Refusal> {
        match id {
            SHIP => Err(Refusal::Riding),
            PORT | STARBOARD => self.docked[usize::from(id - 1)]
                .take()
                .ok_or(Refusal::Absent),
            _ => Err(Refusal::Absent),
        }
    }
}

// ---- Net lanes: the logical space each slot's sheet is laid into ----

/// A lane's size in cells. Every lane is this size, so a slot's rects are
/// a pure function of its id; every net's sheet must fit (the hosts'
/// sweep checks).
pub const LANE_COLS: u8 = 128;

/// A lane's height in cells.
pub const LANE_ROWS: u8 = 128;

/// Sheet cell size, in world units.
pub const CELL: f32 = 34.0;

/// Cells of gutter between lanes.
const LANE_GUTTER: f32 = 1.0;

/// Top-left corner of lane zero — the ship's, east of the retired
/// console space.
pub const LANE_ORIGIN: Vec2 = Vec2::new(810.0, 16.0);

/// One lane's pitch in world units.
#[must_use]
pub fn lane_pitch() -> f32 {
    (f32::from(LANE_COLS) + LANE_GUTTER) * CELL
}

/// Top-left corner of slot `id`'s lane.
#[must_use]
pub fn lane_origin(id: RoomId) -> Vec2 {
    Vec2::new(
        f32::from(id).mul_add(lane_pitch(), LANE_ORIGIN.x),
        LANE_ORIGIN.y,
    )
}

/// **How far east the lanes reach** — the world must hold it.
pub const LANES_EAST: f32 =
    LANE_ORIGIN.x + (MAX_ROOMS as f32 * (LANE_COLS as f32 + LANE_GUTTER) - LANE_GUTTER) * CELL;

/// **How far south the lanes reach.**
pub const LANES_SOUTH: f32 = LANE_ORIGIN.y + LANE_ROWS as f32 * CELL;

/// Which lane and raw cell `p` falls in, if any. The caller decides
/// whether that slot is occupied and whether the cell is a cell.
#[must_use]
pub fn lane_cell_at(p: Vec2) -> Option<(RoomId, u8, u8)> {
    let dx = p.x - LANE_ORIGIN.x;
    let dy = p.y - LANE_ORIGIN.y;
    if dx < 0.0 || dy < 0.0 {
        return None;
    }
    let pitch = lane_pitch();
    let lane = (dx / pitch) as i32;
    let id = u8::try_from(lane).ok()?;
    if usize::from(id) >= MAX_ROOMS {
        return None;
    }
    let local = f32::from(id).mul_add(-pitch, dx);
    let x = u8::try_from((local / CELL) as i32).ok()?;
    let y = u8::try_from((dy / CELL) as i32).ok()?;
    (x < LANE_COLS && y < LANE_ROWS).then_some((id, x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: i32 = FINE as i32;

    /// Every constructor keeps the handedness law, and the base angle of
    /// every wall puts an upright body's right where a viewer's is.
    #[test]
    fn the_constructors_keep_the_law() {
        let floor = Chart::floor([0, 0, 0], 4, 3, 4);
        let ceiling = Chart::ceiling([0, 4 * C, 0], 4, 3, 4);
        assert!(floor.honest() && ceiling.honest());
        for facing in [Dir::PosX, Dir::NegX, Dir::PosZ, Dir::NegZ] {
            let wall = Chart::wall(facing, [0, 0, 0], 3, 4, 4);
            assert!(wall.honest(), "{facing:?}");
            assert_eq!(wall.normal(), facing.vec(), "{facing:?}");
            // The top-left of the sheet is the top of the wall.
            assert_eq!(wall.point(0, 0)[1], i64::from(4 * C));
        }
        // A floor's corner cells land where its low corner says.
        let p = floor.point(0, 3 * C);
        assert_eq!(p, [0, 0, 0]);
    }

    /// A packed sheet never puts two charts in one cell, and every cell
    /// of every chart reads back as that chart.
    #[test]
    fn the_sheet_packs_every_chart_whole() {
        static CHARTS: [Chart; 3] = [
            Chart::floor([0, 0, 0], 8, 7, 4),
            Chart::wall(Dir::PosZ, [0, 0, 0], 8, 4, 7),
            Chart::ceiling([0, 4 * C, 0], 8, 7, 4),
        ];
        static NET: Net = Net::new(&CHARTS, &[], &[]);
        let mut seen = [0; 3];
        let (cols, rows) = NET.grid();
        for y in 0..rows {
            for x in 0..cols {
                if let Some((id, _, _)) = NET.locate(x, y) {
                    seen[usize::from(id)] += 1;
                }
            }
        }
        assert_eq!(seen, [56, 32, 56]);
    }

    #[test]
    fn lanes_are_a_pure_function_of_the_id() {
        for id in 0..MAX_ROOMS as RoomId {
            let o = lane_origin(id);
            let p = Vec2::new(CELL.mul_add(2.5, o.x), CELL.mul_add(3.5, o.y));
            assert_eq!(lane_cell_at(p), Some((id, 2, 3)));
        }
    }
}
