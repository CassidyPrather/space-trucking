//! The whole game: pure, deterministic, and macroquad-free.
//!
//! Space Trucking is an ambient hauling loop — pick a destination while
//! docked, pull the launch lever, cruise in real time, auto-dock, and carry
//! cargo into the station's own room to trade it for other cargo, with no
//! currency in sight. All of it lives here as a plain library: the
//! frontend's only channel in is an [`InputFrame`], and its only channels
//! out are the state getters plus [`Sim::cues`]. A given seed plus a given
//! input sequence produces a bit-identical run, which is what makes the
//! save format, the tests, and the benches possible.
//!
//! The ship is a **graph of rooms** (`room`, docs/ROOMS.md). The cabin is
//! room 0; the burner rides bolted to its starboard door; a point of
//! interest attaches its own trade room at the dock and takes it away
//! again at cast-off. Attach and detach ride the input schedule as four
//! small integers, so the graph is a pure function of (seed, inputs)
//! exactly as the cargo board is.
//!
//! Time is fixed-step with an accumulator (the classic "Fix Your Timestep"
//! shape): [`Sim::advance`] runs whole [`TICK_DT`] steps and leaves the
//! leftover fraction in [`Sim::alpha`] for the renderer to interpolate with.
//! Warp stretches the wall-clock side of that equation by [`WARP_FACTOR`],
//! and [`Sim::fast_forward`] replays offline time through the same tick
//! function with cues suppressed.
//!
//! The sim is crewed: up to [`MAX_CREW`] players share one ship, each with
//! their own pointer and drag. [`Sim::crew_tick`] is the lockstep entry
//! point — one sealed [`CrewFrame`] in, exactly one fixed step out — and
//! [`Sim::advance`] is the solo frontend's wrapper around the same
//! machinery with player 0's input and the accumulator on top.
//!
//! Sound follows the same rule as pixels: the sim reports that something
//! happened and how hard, as a [`Cue`], and the frontend decides what that
//! sounds like. No audio types cross into this module.

pub mod barter;
pub mod cargo;
mod encounter;
mod event;
pub mod hosts;
pub mod layout;
pub mod map;
pub mod room;
pub mod save;

use std::ops::{Add, AddAssign, Mul, MulAssign, Sub};

pub use barter::{Barter, VALUE};
pub use cargo::{
    FINE, Foot, KIND_COUNT, Kind, Loc, Look, Mount, Origin, Piece, Spot, Tag, Turn, Violation,
    first_fit, lamp, lamp_lit, lit_adjacent, mount_accepts, placement_check, placement_legal,
    player_owned,
};
use encounter::Encounters;
pub use encounter::{Encounter, EncounterKind};
use event::Omen;
pub use map::{
    COMET, GUILD, HERMITAGE, INNER_RING, POI_COUNT, POIS, Poi, PoiId, SATURN, SHIP_SPEED, SUN,
    Ship, ShipState, Track, WANDERER, comet_visible, leg_endpoints, poi_pos,
};
pub use room::{
    Host, MAX_ROOMS, Net, PORT, Plane, Refusal, Role, RoomId, Rooms, SHIP, STARBOARD, Surf, Tile,
    Verb,
};
pub use save::SaveError;

/// Length of one simulation step. Ticks are always exactly this long.
pub const TICK_DT: f32 = 1.0 / 60.0;

/// Logical world width. The renderer scales this onto the window, so the sim
/// never learns what a pixel is.
///
/// Grown from the console-era 800 when the room net moved in east of the
/// classic rects — growing the world keeps the star map's distance space,
/// and therefore every journey length, exactly as it was. It grew again
/// when the cabin widened, and again when every room got a **net lane** of
/// its own: [`MAX_ROOMS`] lanes side by side, each big enough for the
/// widest room net, so a room's logical rects are a pure function of its id.
/// It is where the last lane ends now ([`room::LANES_EAST`]) rather than a
/// number of its own, so a net that grows grows the world with it.
pub const WORLD_W: f32 = room::LANES_EAST;

/// Logical world height: where the lanes end, which is well south of the
/// console-era 600 now that a lane holds a whole ship's sheet.
pub const WORLD_H: f32 = room::LANES_SOUTH;

/// How much faster sim time runs while warp is engaged.
pub const WARP_FACTOR: f32 = 16.0;

/// Longest frame the accumulator will bank, in unwarped seconds. A
/// backgrounded tab or a debugger pause hands us an enormous `frame_dt`;
/// without this cap the sim would try to catch up all at once and spiral.
const MAX_FRAME_DT: f32 = 0.25;

/// Mysterious crates ??? asks for, and consumes, in one exchange.
pub const WANDERER_TOLL: u32 = 3;

/// Chance denominator for a ruin fragment in the comet's ice: one
/// harvest in four (docs/ECONOMY.md, 4.3).
const COMET_FRAGMENT_CHANCE: u64 = 4;

/// Salt for the comet harvest rolls, distinct from every other stream.
const SALT_HARVEST: u64 = 0xC0_3E71;

/// Salt for the fluff breeding windows.
const SALT_FLUFF: u64 = 0xF1_0FF5;

/// Salt for the casino's choice of prize, where the stake has no casino
/// look of its own.
const SALT_PRIZE: u64 = 0xCA_5170;

/// Salt for mail addresses: the shelves' mail channel and the derelicts'
/// dead letters (docs/ECONOMY.md, 4.3).
const SALT_POST: u64 = 0x90_57A1;

/// Deliveries that fill the hangar counter (the last lamp on the plate)
/// and set the Grand Parade loose.
pub const PARADE_AT: u32 = 32;

/// How long the Grand Parade takes to cross the sky, in ticks.
pub const PARADE_TICKS: u64 = 7200;

/// Ticks between fluff breeding windows: about three minutes, each fluff
/// lineage deciding independently whether this window is the one.
const FLUFF_WINDOW: u64 = 10_800;

/// Most fluffs the hold will breed to. Mercy, not realism.
const FLUFF_CAP: usize = 8;

/// The stoker's beat, ticks: underway with the alongside quiet, one
/// hopper piece goes into the fire this often. Twelve seconds — slow
/// enough to snatch a mistake back off a tile.
const STOKE_PERIOD: u64 = 720;

/// Boost ticks per point of flammability: a couch (3) pushes the ship
/// at double speed for forty-five seconds. Public so views can scale
/// "how much fire is banked" against the same number the fire uses.
pub const STOKE_PER_FLAM: u64 = 900;

/// Every kind's bit set in a discovery-ledger mask (see `Sim::familiar`).
///
/// Written as a shift down rather than a shift up so the day the table
/// reaches the mask's width it still reads (see `cargo::KIND_COUNT`).
pub(crate) const KNOWN_ALL: u64 = u64::MAX >> (u64::BITS as usize - KIND_COUNT);

/// The discovery ledger a fresh contractor starts with: the Guild is home
/// turf — every kind reads true there — and everywhere else is fog.
fn home_familiar() -> [u64; POI_COUNT] {
    let mut familiar = [0_u64; POI_COUNT];
    familiar[usize::from(GUILD)] = KNOWN_ALL;
    familiar
}

/// **What a hull of this class comes out of the yard holding**
/// (docs/SHIP.md, docs/ECONOMY.md section 3): the rubbish the last owner
/// left in every corner of it, rolled from the seed. Weighted by
/// repetition, in the proportions of the starting hold.
const JUNK: [Kind; 13] = [
    Kind::TrashBag,
    Kind::TrashBag,
    Kind::TrashBag,
    Kind::EmptyBoxes,
    Kind::EmptyBoxes,
    Kind::RuinedArmchair,
    Kind::OldMattress,
    Kind::ScrapWood,
    Kind::BrokenPanel,
    Kind::BrokenPanel,
    Kind::CablePile,
    Kind::EWaste,
    Kind::ScrapAlloy,
];

/// Floor cells per piece of junk the yard leaves, past the starting hold.
const JUNK_SPREAD: usize = 12;

/// Ceiling cells per lamp the yard hangs.
const LAMP_SPREAD: usize = 24;

/// Wall cells per sconce the yard leaves burning.
const SCONCE_SPREAD: usize = 60;

/// **The starting hold** (docs/ECONOMY.md, section 3), set down wherever
/// each first fits: rubbish that burns well and sells badly, and slag
/// that pushes nothing and Saturn pays for. Fifteen pieces with the
/// lamps the yard hangs.
const STARTER_GOODS: [Kind; 13] = [
    Kind::TrashBag,
    Kind::TrashBag,
    Kind::TrashBag,
    Kind::EmptyBoxes,
    Kind::EmptyBoxes,
    Kind::RuinedArmchair,
    Kind::OldMattress,
    Kind::ScrapWood,
    Kind::BrokenPanel,
    Kind::BrokenPanel,
    Kind::CablePile,
    Kind::EWaste,
    Kind::ScrapAlloy,
];

/// A 2D vector, kept deliberately tiny: the sim needs four operations and a
/// length, and pulling in a math crate for that would be silly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    /// Construct a vector.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Euclidean length.
    #[must_use]
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    /// Linear interpolation toward `other`, `t` clamped to `0..=1`.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self::new(
            (other.x - self.x).mul_add(t, self.x),
            (other.y - self.y).mul_add(t, self.y),
        )
    }
}

impl Add for Vec2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

impl MulAssign<f32> for Vec2 {
    fn mul_assign(&mut self, rhs: f32) {
        *self = *self * rhs;
    }
}

/// Move `value` toward `target` by at most `step`. The shared easing
/// primitive: it lands exactly on the target, so eased values settle to
/// bit-stable numbers instead of chasing an asymptote.
pub(crate) const fn step_toward(value: f32, target: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step, step)
}

/// Splitmix64's finalizer as a combiner: fold `salt` into `state` and
/// return an independent, well-mixed value.
///
/// Every derived randomness in the sim — visit stock, jump schedules,
/// creaks — chains through this, so the one persistent RNG stays reserved
/// for cosmetic variant rolls.
#[must_use]
pub const fn splitmix(state: u64, salt: u64) -> u64 {
    let mut z = state
        .wrapping_add(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(salt.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Index of one crew member, `0..MAX_CREW`. Player 0 is the solo player.
pub type PlayerId = u8;

/// Most players that can crew one ship.
pub const MAX_CREW: usize = 6;

/// One sealed tick's input for the whole crew; absent players are default.
pub type CrewFrame = [InputFrame; MAX_CREW];

/// Everything the sim is allowed to know about the outside world for one
/// frame. The sim never reads global input state, which is what makes replay
/// and testing possible.
// Five bools, but they are a fixed input record, not a state machine in
// disguise; a struct-per-button would be ceremony.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default)]
pub struct InputFrame {
    /// Pointer position in world coordinates.
    pub pointer: Vec2,
    /// Primary button went down this frame.
    pub press: bool,
    /// Primary button is down.
    pub held: bool,
    /// Primary button went up this frame.
    pub release: bool,
    /// Edge, precomputed by the frontend (Space or the pause icon).
    pub toggle_pause: bool,
    /// Edge, precomputed by the frontend (F or the warp icon).
    pub toggle_warp: bool,
    /// Quick-move modifier held (Shift): a press moves the piece under the
    /// pointer straight to its obvious destination instead of lifting it.
    pub shift: bool,
    /// **The room this player's body occupies.**
    ///
    /// The sim learns rooms, not positions (docs/ROOMS.md): a room id is a
    /// discrete berth-shaped datum, not a coordinate, and it gives the
    /// launch and detach gates a law instead of six frontends' private
    /// opinions. It is consulted only inside press handlers,
    /// so sparse recordings stay exact. Default is the cabin.
    pub occupied: RoomId,
    /// **The carry's facing**: the absolute [`Turn`] the held piece is
    /// carried at, on whatever chart the drop lands it on.
    ///
    /// Measured by the frontend — initialised from the held piece's own
    /// turn when it is lifted (`Held::origin`), then wherever the player
    /// turns it — and consulted only where a carry resolves: the release
    /// and the preview ([`Sim::drop_preview`]). Like `occupied`,
    /// no tick ever reads it, so sparse recordings stay
    /// exact. Absolute rather than a delta, because a VR hand reports a
    /// pose, not a key press.
    pub facing: Turn,
    /// **The carry's lift**: how far off its chart the held piece is
    /// carried, in [`cargo::FINE`] units along the chart's normal and
    /// into the room (docs/BAY.md, "Lift").
    ///
    /// The frontend's, as the facing is — initialised from the held
    /// piece's own lift when it is lifted, raised and lowered by the
    /// player, and started again from the surface when the carry crosses
    /// to a chart of another class — and consulted exactly where the
    /// facing is: the release and the preview, which hold it to the cap
    /// ([`cargo::lift_cap`]). Like the facing, no tick reads it, so
    /// sparse recordings stay exact, and it is absolute for the same
    /// reason.
    pub lift: u16,
    /// **The piece the player is aiming at**, by id, where the frontend
    /// knows.
    ///
    /// Bodies share ground (docs/BAY.md, "Cargo stops colliding"), so one
    /// point of a chart can be on several pieces and the pointer alone no
    /// longer says which one a press means. The cabin does know: it casts
    /// one ray and resolves the nearest body along it ("The nearest
    /// rule"). It is consulted only in the press handler, and only to
    /// choose among the pieces the pointer is on ([`layout::pick`]), so a
    /// press with none — a test, a monkey, a tape — takes the documented
    /// point-pick order ([`layout::piece_at`]). Like `occupied` and
    /// `facing`, no tick ever reads it, so sparse recordings stay
    /// exact.
    pub aim: Option<u32>,
    /// Cast off a docked space this frame. Shutting the airlock on an
    /// event is this, and it is always available: disengagement is
    /// participation.
    pub detach: Option<RoomId>,
    /// Restart with a new seed.
    pub reseed: Option<u64>,
}

/// Something that happened and is worth hearing. The sim says what and how
/// hard; choosing a waveform is the frontend's job. Intensities are `0..=1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// Destination chosen on the map.
    Select,
    Depart,
    Arrive,
    /// The Guild seized a suspicious crate at its dock and shuttled it to
    /// the hangar. Fires alongside `Arrive`, before that visit's room.
    Delivered,
    /// A piece was lifted.
    Pickup,
    /// A piece landed somewhere legal.
    Place,
    /// `hard` = a placement rule refused an in-room drop; soft = an ignored
    /// click or drop.
    Reject {
        hard: bool,
    },
    /// A deal was struck at a room's handshake; `value` is the generosity
    /// overshoot, `0..=1`.
    Accept {
        value: f32,
    },
    /// A handshake worked with nothing to commit.
    Refuse,
    /// A room came alongside and mated.
    Attached,
    /// A room parted.
    Parted,
    /// A cast-off was refused, and the law that refused it.
    Refit {
        refusal: Refusal,
    },
    /// A toggle was thrown: bit `bit` of `room`'s switch word is now `on`.
    Switch {
        room: RoomId,
        bit: u8,
        on: bool,
    },
    /// A momentary fixture was pressed.
    Press {
        room: RoomId,
        n: u8,
    },
    /// A press marked (or unmarked) a piece of a room's stock: *I want
    /// that one*. A hint to the offer, never a demand.
    Mark {
        on: bool,
    },
    OmenStart,
    Jump,
    OmenEnd,
    /// Free cargo came aboard at a roomless dock: comet ice chipped at
    /// perihelion, `intensity` scaling with the haul.
    Harvest {
        intensity: f32,
    },
    /// ??? took three mysterious crates and left one very mysterious one.
    Exchange,
    /// Something pulled alongside for a stretch of the leg.
    EncounterStart,
    /// It fell astern.
    EncounterEnd,
    /// The gas station topped the tanks up: a sliver of leg skipped.
    GasBoost,
    /// The casino paid out: the stake stands and a prize is on the floor.
    CasinoWin,
    /// The house won. Enjoy the commemorative chip.
    CasinoLoss,
    /// The whale sang; `intensity` is how near the verse felt.
    WhaleSong {
        intensity: f32,
    },
    /// A fluff became two fluffs. Nobody saw it happen.
    FluffBirth,
    /// The burner took a piece from the hopper: it is gone, and the
    /// fire pushes. `intensity` is the kind's flammability over the
    /// scale's top — slag burns at zero and merely disposes.
    Burn {
        intensity: f32,
    },
    /// The hangar counter filled: the Grand Parade is leaving the dock.
    ParadeStart,
    /// Ambient hull creak while traveling.
    Creak {
        intensity: f32,
    },
    /// Pause was toggled. `paused` is the state just entered.
    Pause {
        paused: bool,
    },
    /// Warp was toggled. `engaged` is the state just entered.
    Warp {
        engaged: bool,
    },
    /// The world was replaced.
    Reseed,
}

/// A piece mid-carry. Each crew member can hold at most one, and a piece
/// held by anyone is unGrabbable by everyone else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    /// Id of the piece being carried.
    pub piece: u32,
    /// Where it was lifted from, and where it snaps back to.
    pub origin: Loc,
    /// Whether dropping at the current pointer would succeed.
    pub legal: bool,
}

/// Which classes of berth could accept the held piece.
///
/// Derived from the same ownership rule [`Sim::resolve_drop`] applies —
/// the berth's room and tile class, and nothing else. The renderer glows
/// exactly these, so what a room invites is always what a release does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropTargets {
    /// Ordinary cells of any attached room.
    pub berth: bool,
    /// A calling room's offer area (the player's own cargo, proposed).
    pub offer: bool,
    /// The incinerator's hazard tiles.
    pub consume: bool,
}

/// What [`Sim::fast_forward`] lived through, so the frontend can summarise
/// an absence instead of replaying its cues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatchUp {
    /// Ticks actually run.
    pub ticks: u64,
    /// The ship docked somewhere along the way.
    pub arrived: bool,
    /// A suspicious-cargo jump fired along the way.
    pub jumped: bool,
}

/// The simulation. Same seed plus same [`InputFrame`] sequence gives
/// bit-identical states on every run.
#[derive(Clone, Debug)]
pub struct Sim {
    seed: u64,
    /// Persistent run RNG, spent only on cosmetic variant rolls.
    rng: fastrand::Rng,
    accumulator: f32,
    tick: u64,
    paused: bool,
    warp: bool,
    cues: Vec<Cue>,
    ship: Ship,
    /// The room graph: what the ship is, and what is currently alongside.
    rooms: Rooms,
    pieces: Vec<Piece>,
    /// Next piece id; never reused within a run.
    next_piece: u32,
    /// Each crew member's carry in progress, indexed by [`PlayerId`].
    held: [Option<Held>; MAX_CREW],
    /// Pieces of a room's stock the player has marked: *I want that one*.
    /// A hint to the composed offer; cleared on resolution.
    marks: Vec<u32>,
    /// Crates the Guild has seized at its dock, monotonic within a run.
    /// This is the counter cluster helms report to the guild server.
    deliveries: u32,
    /// The current visit's trade, `Some` iff a trading POI's room is
    /// alongside.
    barter: Option<Barter>,
    /// The current visit's jittered value table; meaningful iff trading.
    values: [u8; KIND_COUNT],
    /// Times each POI has been docked at.
    visits: [u32; POI_COUNT],
    /// Departures so far, salting each leg's event schedules. Shared by the
    /// event siblings, so it lives here rather than in either of them.
    legs: u64,
    omen: Omen,
    encounters: Encounters,
    /// The tick the hangar counter filled and the Grand Parade cast off,
    /// if it ever has. Set once per run; the sky is different after.
    parade_at: Option<u64>,
    /// The comet apparition (perihelion pass) already harvested, if any.
    /// One haul of ice per pass: after that the comet is picked clean
    /// until it swings out and back again.
    comet_visit: Option<u64>,
    /// Boost ticks left in the burner: while positive, each travel tick
    /// spends one and gains one — double speed until the fire dies down.
    /// Banked across docks; the stoker wastes nothing.
    stoke: u64,
    /// Pieces ever gifted to the Hermitage; its stock grows from this.
    karma: u32,
    /// Per-station bitmask of kinds the player has traded there — the
    /// discovery ledger. Bit k set means kind k's value has been seen
    /// demonstrated in public at that station.
    familiar: [u64; POI_COUNT],
    /// Which room each crew member's body is in, refreshed from the frame
    /// every application round. Transient: the gates consult it inside
    /// press handlers only, never the tick, and it is never serialized.
    occupied: [RoomId; MAX_CREW],
    /// Each space's switch word: bit `n` is `Verb::Toggle(n)`'s state.
    /// Reset when a space docks or casts off; the ship's keeps.
    switches: [u16; MAX_ROOMS],
    /// The rule behind the most recent hard reject, for the renderer's
    /// icon flash. Transient UI feedback: never serialized.
    last_violation: Option<Violation>,
}

/// **The ship as the yard hands it over** (docs/SHIP.md): the starting
/// hold wherever it first fits, then every chart littered from the seed —
/// more rubbish on the decks, a lamp or two under the deckheads, the odd
/// sconce still burning. Every piece is set down legally and clear of
/// the ones before it; a chart too crowded to take another simply
/// takes fewer.
fn yard(rng: &mut fastrand::Rng, rooms: &Rooms) -> Vec<Piece> {
    let net = rooms.net(SHIP).expect("the ship is always there");
    let mut pieces: Vec<Piece> = Vec::new();
    let set = |pieces: &mut Vec<Piece>, rng: &mut fastrand::Rng, kind: Kind, loc: Loc| {
        let id = u32::try_from(pieces.len()).expect("a yard of pieces");
        pieces.push(Piece::new(
            id,
            kind,
            Look::new(Origin::Yard, rng.u16(..)),
            loc,
        ));
    };
    for kind in STARTER_GOODS {
        let id = u32::try_from(pieces.len()).expect("a yard of pieces");
        if let Some(spot) = first_fit(rooms, &pieces, id, kind) {
            set(&mut pieces, rng, kind, spot.hold());
        }
    }
    for surf in net.surfs() {
        let (cx, cy, w, h) = net.chart_rect(surf);
        let cells = usize::from(w) * usize::from(h);
        let (want, pool): (usize, &[Kind]) = match surf.plane {
            Plane::Floor => (cells / JUNK_SPREAD, &JUNK),
            Plane::Ceiling => ((cells / LAMP_SPREAD).max(1), &[Kind::CeilingLamp]),
            Plane::Wall => (cells / SCONCE_SPREAD, &[Kind::WallLamp]),
        };
        for _ in 0..want {
            for _ in 0..12 {
                let kind = pool[rng.usize(..pool.len())];
                let spot = Spot {
                    room: SHIP,
                    x: cargo::fine(cx) + rng.u16(..cargo::fine(w)),
                    y: cargo::fine(cy) + rng.u16(..cargo::fine(h)),
                    turn: if surf.flat() {
                        Turn(rng.u16(..))
                    } else {
                        Turn::ZERO
                    },
                };
                let loc = spot.berth(kind);
                let id = u32::try_from(pieces.len()).expect("a yard of pieces");
                if cargo::berth_check(rooms, &pieces, id, kind, loc).is_ok()
                    && cargo::clear(rooms, &pieces, id, kind, loc)
                    && cargo::berth_tile(rooms, kind, loc) == Some(Tile::Plain)
                {
                    set(&mut pieces, rng, kind, loc);
                    break;
                }
            }
        }
    }
    pieces
}

impl Sim {
    /// Build a sim from a seed: docked at the Guild Station with the starter
    /// cargo stowed, the burner bolted on, and the Guild's trade room
    /// alongside with its first visit's goods out.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut rng = fastrand::Rng::with_seed(seed);
        let rooms = Rooms::new();
        let pieces = yard(&mut rng, &rooms);
        let next_piece = u32::try_from(pieces.len()).expect("a yard of pieces");

        let mut visits = [0_u32; POI_COUNT];
        visits[usize::from(GUILD)] = 1;
        let pos = map::poi_pos(GUILD, 0);

        let mut sim = Self {
            seed,
            rng,
            accumulator: 0.0,
            tick: 0,
            paused: false,
            warp: false,
            cues: Vec::new(),
            ship: Ship {
                pos,
                prev_pos: pos,
                state: ShipState::Docked(GUILD),
                selected: None,
            },
            rooms,
            pieces,
            next_piece,
            held: [None; MAX_CREW],
            marks: Vec::new(),
            deliveries: 0,
            barter: None,
            values: [0; KIND_COUNT],
            visits,
            legs: 0,
            omen: Omen::new(),
            encounters: Encounters::new(),
            parade_at: None,
            comet_visit: None,
            stoke: 0,
            karma: 0,
            familiar: home_familiar(),
            occupied: [SHIP; MAX_CREW],
            switches: [0; MAX_ROOMS],
            last_violation: None,
        };
        sim.open_trade(GUILD, 1);
        // Construction is not a frame: the dock's own attach happened
        // before anybody was listening.
        sim.cues.clear();
        sim
    }

    /// **Dev tooling: arrive at `poi` as though a leg had just ended
    /// there** — the dock's whole ceremony, run by the sim's own code, so
    /// a board moored anywhere is a board the game could have reached.
    /// `--docked n` is the one caller; nothing in play may call it.
    pub fn moor(&mut self, poi: PoiId) {
        if usize::from(poi) < POI_COUNT {
            self.dock(poi);
            self.cues.clear();
        }
    }

    /// Consume one frame's worth of real time as player 0, returning how
    /// many fixed ticks ran. `frame_dt` is clamped to [`MAX_FRAME_DT`]; warp
    /// multiplies both the frame and the clamp by [`WARP_FACTOR`]. The solo
    /// frontend's entry point; lockstep replicas call [`Sim::crew_tick`].
    pub fn advance(&mut self, frame_dt: f32, input: &InputFrame) -> u32 {
        // Cues describe this frame only; last frame's have been consumed.
        self.cues.clear();
        self.occupied = [SHIP; MAX_CREW];
        self.occupied[0] = input.occupied;
        self.apply_input(0, input);
        if self.paused {
            return 0;
        }

        let scale = if self.warp { WARP_FACTOR } else { 1.0 };
        self.accumulator += (frame_dt * scale).clamp(0.0, MAX_FRAME_DT * scale);
        let mut ticks = 0;
        // The float condition is the fixed-timestep idiom; the clamp above
        // bounds the loop.
        #[allow(clippy::while_float)]
        while self.accumulator >= TICK_DT {
            self.accumulator -= TICK_DT;
            self.step();
            ticks += 1;
        }
        ticks
    }

    /// Apply one sealed tick's crew inputs and run exactly one fixed step.
    /// No accumulator is involved; [`Sim::alpha`] is untouched.
    ///
    /// This is the lockstep entry point: every replica calls it once per
    /// sealed tick, and inputs are applied **in player order
    /// `0..MAX_CREW`** — that ordering is the determinism. The rules that
    /// order implies:
    ///
    /// - Grabs: the lowest-index player pressing on a free piece wins it;
    ///   a press on a piece someone already holds (this tick or earlier)
    ///   does nothing, silently.
    /// - Drops: releases resolve in order against the world as earlier
    ///   players left it. No drop takes a spot from the next one — bodies
    ///   share ground — so there is no race to lose; a special item's own
    ///   condition (two canisters too near) refuses the later drop by
    ///   name, exactly as it would a tick apart.
    /// - Toggles: each player's pause/warp edge flips the flag in order and
    ///   announces its cue, so two pause toggles in one tick net to no
    ///   change and read `Pause { true }` then `Pause { false }`.
    /// - Attach and detach: applied in player order too, against the graph
    ///   as earlier players left it, and refused by name when the laws say
    ///   so.
    /// - Pause: a player whose input lands while the sim is paused still
    ///   toggles, but their pointer events are ignored, exactly as
    ///   [`Sim::advance`] ignores them.
    /// - Reseed: rebuilds the world where it lands (discarding earlier
    ///   players' cues with the rest of the old state), so the last reseed
    ///   in order wins.
    ///
    /// Warp does not multiply this function: one call is one tick, and a
    /// warped lockstep session realises the speed-up by sealing ticks
    /// faster. [`Sim::is_warp`] still reports the flag for that purpose.
    pub fn crew_tick(&mut self, inputs: &CrewFrame) {
        self.cues.clear();
        for (player, input) in inputs.iter().enumerate() {
            self.occupied[player] = input.occupied;
        }
        for (player, input) in inputs.iter().enumerate() {
            self.apply_input(player as PlayerId, input);
        }
        if !self.paused {
            self.step();
        }
    }

    /// One player's input events: reseed, toggles, the graph, then — unless
    /// the sim is paused by the time their turn comes — pointer edges.
    fn apply_input(&mut self, player: PlayerId, input: &InputFrame) {
        if let Some(seed) = input.reseed {
            // Note the ordering: reseeding rebuilds `self`, cue list
            // included, so the cue has to be pushed after it.
            self.reseed(seed);
            self.cues.push(Cue::Reseed);
        }
        if input.toggle_pause {
            self.paused = !self.paused;
            self.cues.push(Cue::Pause {
                paused: self.paused,
            });
        }
        if input.toggle_warp {
            self.warp = !self.warp;
            self.cues.push(Cue::Warp { engaged: self.warp });
        }
        if self.paused {
            return;
        }
        if let Some(room) = input.detach {
            self.request_detach(room);
        }

        // Pointer edges are per-frame events, exactly like the template's
        // burst was: handling them inside the tick loop would fire them once
        // per tick.
        self.handle_pointer(player, input);
    }

    /// Run `ticks` default-input ticks for offline catch-up, suppressing cue
    /// accumulation, and report what happened. A paused sim stays exactly
    /// where it was left. Equivalent to `ticks` calls of [`Sim::advance`]
    /// with [`TICK_DT`] and a default input, minus the cues.
    pub fn fast_forward(&mut self, ticks: u64) -> CatchUp {
        self.cues.clear();
        let ran = if self.paused {
            0
        } else {
            // A default frame carries no pointer, so every carry in progress
            // snaps back exactly as N real advances would snap it.
            self.held = [None; MAX_CREW];
            for _ in 0..ticks {
                self.step();
            }
            ticks
        };
        let arrived = self.cues.iter().any(|cue| matches!(cue, Cue::Arrive));
        let jumped = self.cues.iter().any(|cue| matches!(cue, Cue::Jump));
        self.cues.clear();
        CatchUp {
            ticks: ran,
            arrived,
            jumped,
        }
    }

    /// How far the leftover accumulator has carried us into the next tick,
    /// in `0..1`. Feed this to the render interpolation.
    #[must_use]
    pub const fn alpha(&self) -> f32 {
        self.accumulator / TICK_DT
    }

    /// What the most recent [`Sim::advance`] produced worth hearing. Valid
    /// until the next call, which clears it.
    #[must_use]
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// Seed this sim was built from.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Total elapsed ticks.
    #[must_use]
    pub const fn tick(&self) -> u64 {
        self.tick
    }

    /// Whether ticking is currently suspended.
    #[must_use]
    pub const fn is_paused(&self) -> bool {
        self.paused
    }

    /// Whether warp is engaged.
    #[must_use]
    pub const fn is_warp(&self) -> bool {
        self.warp
    }

    /// The star map's points of interest (tracks and radii; positions are
    /// a function of the tick — see [`Sim::poi_pos`]).
    #[must_use]
    pub const fn pois(&self) -> &[Poi; POI_COUNT] {
        &POIS
    }

    /// Where POI `id` is right now.
    #[must_use]
    pub fn poi_pos(&self, id: PoiId) -> Vec2 {
        map::poi_pos(id, self.tick)
    }

    /// The freighter.
    #[must_use]
    pub const fn ship(&self) -> &Ship {
        &self.ship
    }

    /// What is docked where: the ship, and the hosts at its airlocks.
    #[must_use]
    pub const fn rooms(&self) -> &Rooms {
        &self.rooms
    }

    /// Every live piece, wherever it sits.
    #[must_use]
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// The piece `player` is mid-carry with, if any. Out-of-range players
    /// hold nothing.
    #[must_use]
    pub fn held(&self, player: PlayerId) -> Option<&Held> {
        self.held.get(usize::from(player))?.as_ref()
    }

    /// Boost ticks left in the burner. Frontends scale roar, glow, and
    /// streak-stretch from this; the push itself is in the travel tick.
    #[must_use]
    pub const fn stoke(&self) -> u64 {
        self.stoke
    }

    /// Whether the fire is pushing right now.
    #[must_use]
    pub const fn stoked(&self) -> bool {
        self.stoke > 0
    }

    /// Every carry in progress, in player order.
    pub fn all_held(&self) -> impl Iterator<Item = (PlayerId, &Held)> {
        self.held
            .iter()
            .enumerate()
            .filter_map(|(player, held)| held.as_ref().map(|held| (player as PlayerId, held)))
    }

    /// Crates the Guild has seized at its dock, monotonic within a run.
    /// The frontend's lamp plate reads this, and helms report it upstream.
    #[must_use]
    pub const fn deliveries(&self) -> u32 {
        self.deliveries
    }

    /// The current visit's trade. `Some` iff a trading POI's room is
    /// alongside.
    #[must_use]
    pub const fn barter(&self) -> Option<&Barter> {
        self.barter.as_ref()
    }

    /// Pieces of a room's stock the player has marked as interesting.
    #[must_use]
    pub fn marks(&self) -> &[u32] {
        &self.marks
    }

    /// The pile the trading room would hand over if the handshake were
    /// worked right now — piece ids, ascending. **The offer is not a
    /// number and not a needle**: it is goods, on tiles, that you can see.
    /// Derived, never stored, so it can never disagree with the board.
    #[must_use]
    pub fn composed(&self) -> Vec<u32> {
        self.trade_room()
            .map(|room| self.compose_for(room))
            .unwrap_or_default()
    }

    /// **What the launch is waiting on** — piece ids, ascending: every
    /// piece of the player's standing in a room that will not ride out
    /// (docs/ROOMS.md, "The staging law"). Empty means the gangway law
    /// has nothing left to say about cargo.
    ///
    /// The refusal is a thing you can see rather than a thing you are
    /// told: the frontend frames exactly these pieces where they stand,
    /// with no string anywhere. Derived, never stored, and read from the
    /// very predicate [`Sim::launch_gate`] refuses on.
    #[must_use]
    pub fn detained_cargo(&self) -> Vec<u32> {
        self.pieces
            .iter()
            .filter(|piece| self.detained(piece))
            .map(|piece| piece.id)
            .collect()
    }

    /// The stowage rule behind the most recent hard `Cue::Reject`, for the
    /// renderer's icon flash. Set when that cue fires and cleared by the
    /// next successful placement, so read it in the cue's frame.
    #[must_use]
    pub const fn last_violation(&self) -> Option<Violation> {
        self.last_violation
    }

    /// **Electric light aboard**, `0..=1`: 1 normally, eased to nothing in
    /// the blackout omen and back as the jump lands. Every electric light
    /// a frontend draws follows it; fire, candles and luminous paint do
    /// not (`cargo::electric`). Rules that read light do not: the dark
    /// lasts seconds, and nothing is priced or bloomed in transit.
    #[must_use]
    pub const fn light(&self) -> f32 {
        self.omen.light
    }

    /// The progress tick this leg's blackout omen starts at, if the leg
    /// rolled one. Dev tooling reads it to stand in the dark on purpose.
    #[must_use]
    pub const fn omen_at(&self) -> Option<u64> {
        self.omen.jump_at
    }

    /// Departures so far this run: how many legs the ship has ever flown.
    /// Zero means a rig that has never left its first dock — which is what
    /// keeps the onboarding ghost's first lesson eligible.
    #[must_use]
    pub const fn legs(&self) -> u64 {
        self.legs
    }

    /// Pieces ever gifted to the Hermitage this run.
    #[must_use]
    pub const fn karma(&self) -> u32 {
        self.karma
    }

    /// Whether the player has ever traded `kind` at the current dock, so
    /// its value has been seen demonstrated. Meaningless while traveling.
    #[must_use]
    pub fn kind_familiar(&self, kind: Kind) -> bool {
        let Some(barter) = &self.barter else {
            return true;
        };
        self.familiar[usize::from(barter.station)] & (1_u64 << kind.index()) != 0
    }

    /// Whether POI `id` is currently on the map at all. The comet exists
    /// only near perihelion, and ??? only while three mysterious crates
    /// hum in the hold. Everything else is always there.
    #[must_use]
    pub fn poi_visible(&self, id: PoiId) -> bool {
        match id {
            COMET => map::comet_visible(self.tick),
            WANDERER => self.mysterious_aboard() >= WANDERER_TOLL,
            HERMITAGE => {
                // Known givers are always answered; strangers only catch
                // the window lit.
                self.karma > 0
                    || map::hermitage_lit(self.tick)
                    || self.ship.state == ShipState::Docked(HERMITAGE)
            }
            _ => true,
        }
    }

    /// Whether the comet is around but already picked clean this
    /// apparition: physically there, nothing left to chip off.
    #[must_use]
    pub fn comet_spent(&self) -> bool {
        map::comet_visible(self.tick) && self.comet_visit == Some(map::comet_apparition(self.tick))
    }

    /// Whether a course can be charted to `id` right now: it is there,
    /// its papers (if any) are satisfied, and it has something left to
    /// visit. The renderer's hover invite reads this too, so the console
    /// never invites a click the sim would refuse.
    #[must_use]
    pub fn poi_chartable(&self, id: PoiId) -> bool {
        self.poi_visible(id) && !self.inner_ring_locked(id) && !(id == COMET && self.comet_spent())
    }

    /// Mysterious crates aboard: berthed in a room that rides, wherever in
    /// it they stand — nothing stores anything, so ??? counts every crate
    /// (docs/BAY.md, "Cargo stops colliding"). Deliberately NOT counted:
    /// crates lying in a room that is only alongside.
    #[must_use]
    pub fn mysterious_aboard(&self) -> u32 {
        self.pieces
            .iter()
            .filter(|piece| {
                piece.kind == Kind::MysteriousCrate
                    && matches!(piece.loc, Loc::Hold { room, .. } if self.rooms.riding(room))
            })
            .count() as u32
    }

    /// Whether a transit chit rides aboard — the inner ring's toll.
    #[must_use]
    pub fn transit_chit_aboard(&self) -> bool {
        self.pieces.iter().any(|piece| {
            piece.kind == Kind::AuthChip
                && matches!(piece.loc, Loc::Hold { room, .. } if self.rooms.riding(room))
        })
    }

    /// Whether charting to `id` is currently refused for want of papers.
    ///
    /// The three inner-ring factions barely tolerate each other: a direct
    /// course from one inner world to another needs a transit chit aboard.
    /// Arriving from the outer ring (or the Guild) is nobody's business
    /// but yours.
    #[must_use]
    pub fn inner_ring_locked(&self, id: PoiId) -> bool {
        let ShipState::Docked(at) = self.ship.state else {
            return false;
        };
        INNER_RING.contains(&at)
            && INNER_RING.contains(&id)
            && at != id
            && !self.transit_chit_aboard()
    }

    /// This leg's encounter, if one is scheduled or alongside.
    #[must_use]
    pub const fn encounter(&self) -> Option<&Encounter> {
        self.encounters.current.as_ref()
    }

    /// The Grand Parade's crossing, `0..=1`, while it is in the sky.
    #[must_use]
    pub fn parade(&self) -> Option<f32> {
        let at = self.parade_at?;
        let elapsed = self.tick.saturating_sub(at);
        (elapsed < PARADE_TICKS).then(|| elapsed as f32 / PARADE_TICKS as f32)
    }

    /// Whether the hangar counter has ever filled. The sky is different
    /// after: mysterious crates surface on ordinary stock.
    #[must_use]
    pub const fn paraded(&self) -> bool {
        self.parade_at.is_some()
    }

    /// Whether a suspicious piece rides aboard.
    #[must_use]
    pub fn suspicious_aboard(&self) -> bool {
        self.pieces.iter().any(|piece| {
            matches!(piece.kind.tag(), Some(Tag::Suspicious))
                && matches!(piece.loc, Loc::Hold { room, .. } if self.rooms.riding(room))
        })
    }

    /// Omen intensity for the hum swell, `0..=1`; zero when idle.
    #[must_use]
    pub const fn omen(&self) -> f32 {
        self.omen.swell
    }

    /// Serialise the whole run as versioned line-oriented text.
    #[must_use]
    pub fn save_string(&self) -> String {
        save::serialize(self)
    }

    /// Rebuild a sim from [`Sim::save_string`] output.
    pub fn from_save(s: &str) -> Result<Self, SaveError> {
        save::parse(s)
    }

    /// Throw away all state and start over from `seed`. The pause flag
    /// survives (a paused player stays paused); warp does not — a fresh run
    /// starts at cruising speed.
    fn reseed(&mut self, seed: u64) {
        let paused = self.paused;
        *self = Self::new(seed);
        self.paused = paused;
    }

    // ---- The room graph ----

    /// Which room and cell `p` names, if it names one. The arbiter: the
    /// lane says which room, the room's own net says whether that cell
    /// exists.
    #[must_use]
    pub fn cell_at(&self, p: Vec2) -> Option<(RoomId, u8, u8)> {
        let (room, x, y) = layout::cell_at(p)?;
        self.rooms.tile(room, x, y).map(|_| (room, x, y))
    }

    /// The tile class of a piece's berth — the cell under its
    /// footprint's centre (`cargo::berth_tile`).
    #[must_use]
    fn tile_of(&self, piece: &Piece) -> Option<Tile> {
        cargo::berth_tile(&self.rooms, piece.kind, piece.loc)
    }

    /// The docked trade space, if a counterparty is alongside.
    #[must_use]
    fn trade_room(&self) -> Option<RoomId> {
        (self.rooms.role(PORT) == Some(Role::Trade)).then_some(PORT)
    }

    /// A detach asked for over the input schedule — shutting the airlock.
    fn request_detach(&mut self, room: RoomId) {
        match self.part_check(room) {
            Ok(()) => self.part(room),
            Err(refusal) => self.cues.push(Cue::Refit { refusal }),
        }
    }

    /// The gangway law's gates: **an airlock that could strand anything
    /// refuses to shut.** Nothing casts off while it holds something of
    /// yours, or you; and the ship is not a place you leave.
    fn part_check(&self, room: RoomId) -> Result<(), Refusal> {
        if room == SHIP {
            return Err(Refusal::Riding);
        }
        if self.rooms.host(room).is_none() {
            return Err(Refusal::Absent);
        }
        if self.occupied.contains(&room) {
            return Err(Refusal::Aboard);
        }
        for piece in &self.pieces {
            if piece.loc.room() == room && player_owned(&self.rooms, piece.kind, piece.loc) {
                return Err(Refusal::Cargo);
            }
        }
        if self.offer_pending(room) {
            return Err(Refusal::Pending);
        }
        Ok(())
    }

    /// Whether a proposal still lies on `room`'s offer area.
    fn offer_pending(&self, room: RoomId) -> bool {
        self.pieces.iter().any(|piece| {
            matches!(piece.loc, Loc::Hold { room: at, .. }
                if at == room && self.tile_of(piece) == Some(Tile::Offer))
        })
    }

    /// Cast a docked space off and let whatever is still its own go with
    /// it. Only ever called through [`Sim::part_check`] or after a walk
    /// aboard, so nothing of the player's is ever in there.
    fn part(&mut self, room: RoomId) {
        let doomed: Vec<u32> = self
            .pieces
            .iter()
            .filter(|piece| piece.loc.room() == room)
            .map(|piece| piece.id)
            .collect();
        self.pieces.retain(|piece| !doomed.contains(&piece.id));
        self.marks.retain(|id| !doomed.contains(id));
        for held in &mut self.held {
            if matches!(held, Some(h) if doomed.contains(&h.piece)) {
                *held = None;
            }
        }
        let _ = self.rooms.undock(room);
        self.switches[usize::from(room)] = 0;
        if self.trade_room().is_none() {
            self.barter = None;
        }
        self.cues.push(Cue::Parted);
    }

    /// Dock a host the game itself asked for — a dock, an event — at its
    /// airlock, casting off whatever was there first.
    fn call_room(&mut self, host: Host) -> Option<RoomId> {
        let slot = Rooms::slot_for(host.role());
        if self.rooms.host(slot).is_some() {
            self.walk_aboard(slot);
            self.part(slot);
        }
        let slot = self.rooms.dock(host)?;
        self.switches[usize::from(slot)] = 0;
        self.cues.push(Cue::Attached);
        Some(slot)
    }

    /// Cast off everything docked, walking anything of the player's back
    /// aboard first. Departure and arrival both do this; the launch gate
    /// has already run by the time cast-off calls it, so the walk-back is
    /// belt and braces at a dock and a no-op at a launch.
    fn dismiss_callers(&mut self) {
        for room in [PORT, STARBOARD] {
            if self.rooms.host(room).is_some() {
                self.walk_aboard(room);
                self.part(room);
            }
        }
        self.marks.clear();
    }

    /// Move every player-owned piece out of `room` to the berth aboard the
    /// game would choose for it ([`Sim::fit`]). Conservation before
    /// convenience.
    fn walk_aboard(&mut self, room: RoomId) {
        let strays: Vec<u32> = self
            .pieces
            .iter()
            .filter(|piece| {
                piece.loc.room() == room && player_owned(&self.rooms, piece.kind, piece.loc)
            })
            .map(|piece| piece.id)
            .collect();
        for id in strays {
            let Some(index) = self.pieces.iter().position(|piece| piece.id == id) else {
                continue;
            };
            let piece = self.pieces[index];
            if let Some(spot) = self.fit(&piece) {
                self.pieces[index].loc = spot.berth(piece.kind);
            }
        }
    }

    /// One frame of one player's pointer handling: presses lift or actuate,
    /// releases drop, and the held piece's legality tracks the pointer.
    fn handle_pointer(&mut self, player: PlayerId, input: &InputFrame) {
        if input.press {
            self.on_press(player, input.pointer, input.aim, input.shift);
        }
        if input.release {
            self.on_release(player, input.pointer, input.facing, input.lift);
        }
        let slot = usize::from(player);
        if self.held[slot].is_some() && !input.held && !input.press && !input.release {
            // The release never arrived (window blur, touch cancel, a crew
            // member vanished mid-carry): snap back silently rather than
            // glue a piece to a phantom pointer.
            self.held[slot] = None;
        }
        if let Some(held) = self.held[slot] {
            let legal = self
                .pieces
                .iter()
                .find(|piece| piece.id == held.piece)
                .is_some_and(|piece| {
                    self.resolve_drop(piece, input.pointer, input.facing, input.lift)
                        .is_ok()
                });
            if let Some(held) = &mut self.held[slot] {
                held.legal = legal;
            }
        }
    }

    /// Whether any crew member currently holds `piece`.
    fn held_by_crew(&self, piece: u32) -> bool {
        self.held.iter().flatten().any(|held| held.piece == piece)
    }

    /// A press works a room's handshake, lifts a piece, marks a room's
    /// stock, or actuates whatever it landed on.
    ///
    /// **Which piece is the one `aim` names, when the pointer is on it**
    /// ([`layout::pick`]): the frontend's nearest body along its ray.
    /// Without an aim, or with one the pointer is not on, the point-pick
    /// order decides ([`layout::piece_at`]). Every piece is grabbable:
    /// nothing stands on anything in a way that pins it, and nothing
    /// stores anything, so there is no furniture to empty first and no
    /// rug to free.
    fn on_press(&mut self, player: PlayerId, p: Vec2, aim: Option<u32>, shift: bool) {
        if self.held(player).is_some() {
            return;
        }
        if let Some((room, verb)) = self.fixture_at(p) {
            self.work_fixture(room, verb);
            return;
        }
        if shift && self.quick_move(p, aim) {
            return;
        }
        let grabbed = layout::pick(&self.rooms, &self.pieces, p, aim)
            .map(|piece| (piece.id, piece.loc, self.tile_of(piece)));
        if let Some((id, origin, tile)) = grabbed {
            if tile == Some(Tile::Stock) {
                // The handle rule already reserved the body-click for
                // function; on a piece of a room's stock, that function is
                // *I want that one*.
                self.toggle_mark(id);
                return;
            }
            if self.held_by_crew(id) {
                // Someone else got there first — this tick (first in
                // player order wins) or an earlier one. Losing a grab race
                // is not an error, so it makes no noise at all.
                return;
            }
            self.held[usize::from(player)] = Some(Held {
                piece: id,
                origin,
                legal: true,
            });
            self.cues.push(Cue::Pickup);
        } else if matches!(self.ship.state, ShipState::Docked(_)) {
            self.on_press_docked(p);
        } else if !icon_press(p) {
            self.cues.push(Cue::Reject { hard: false });
        }
    }

    /// Mark or unmark a piece of a room's stock. Marks are a hint to the
    /// offer, never a demand, and they clear on resolution.
    fn toggle_mark(&mut self, id: u32) {
        if let Some(at) = self.marks.iter().position(|&other| other == id) {
            self.marks.remove(at);
            self.cues.push(Cue::Mark { on: false });
        } else {
            self.marks.push(id);
            self.marks.sort_unstable();
            self.cues.push(Cue::Mark { on: true });
        }
    }

    /// Which space's fixture `p` landed on, if any, and its verb. A
    /// fixture is set into its space's own fabric, so its cells are not
    /// berths and no cargo can ever cover them.
    fn fixture_at(&self, p: Vec2) -> Option<(RoomId, Verb)> {
        let (room, x, y) = layout::cell_at(p)?;
        let (_, fixture) = self.rooms.net(room)?.fixture_at(x, y)?;
        Some((room, fixture.verb))
    }

    /// Work one fixture.
    fn work_fixture(&mut self, room: RoomId, verb: Verb) {
        match verb {
            Verb::Handshake => self.work_handshake(room),
            Verb::Toggle(bit) => {
                let word = &mut self.switches[usize::from(room)];
                *word ^= 1 << (bit % 16);
                let on = *word & (1 << (bit % 16)) != 0;
                self.cues.push(Cue::Switch { room, bit, on });
            }
            Verb::Press(n) => self.cues.push(Cue::Press { room, n }),
            Verb::Latch => {
                // The latch is the ship's, and it shuts the starboard
                // airlock on whatever is alongside.
                if self.rooms.host(STARBOARD).is_some() {
                    self.request_detach(STARBOARD);
                } else {
                    self.cues.push(Cue::Reject { hard: false });
                }
            }
        }
    }

    /// **Bit `bit` of `room`'s switch word**: whether that toggle is
    /// thrown. The presentation animates every toggle from this.
    #[must_use]
    pub fn switch(&self, room: RoomId, bit: u8) -> bool {
        self.switches
            .get(usize::from(room))
            .is_some_and(|word| word & (1 << (bit % 16)) != 0)
    }

    /// **Whether working `room`'s handshake right now would commit
    /// anything** — the reading its one lamp is lit by.
    ///
    /// The lamp used to be the frontend's guess ("something of the
    /// player's on an offer tile, or anything marked"), which is the
    /// right answer for a market and the wrong answer for everywhere
    /// else. The pump bay has no offer area and nothing to mark, so its
    /// coupling read *dead* every second it was live: the one room whose
    /// whole business is one press had a fixture that never lit and never
    /// moved, and the playtest read the bay as scenery. So the sim
    /// answers it, per kind, in exactly the shape [`Sim::work_handshake`]
    /// commits — the two cannot disagree, because they are one question.
    #[must_use]
    pub fn handshake_ready(&self, room: RoomId) -> bool {
        match self.rooms.role(room) {
            Some(Role::Trade | Role::Parlor) => !self.proposal(room).is_empty(),
            Some(Role::Wreck) => self
                .stock_of(room)
                .into_iter()
                .any(|id| self.marks.contains(&id)),
            // Fuel, once, while the forecourt is still alongside.
            Some(Role::Pump) => {
                !self.proposal(room).is_empty()
                    || self.encounters.current.is_some_and(|enc| {
                        enc.kind == EncounterKind::GasStation && enc.open() && !enc.used
                    })
            }
            _ => false,
        }
    }

    /// Work a room's handshake: the one physical act that commits.
    fn work_handshake(&mut self, room: RoomId) {
        match self.rooms.role(room) {
            // ??? has no barter: three crates on its offer are taken as
            // they land, and the handshake asks again for the ones that
            // were not (`wanderer_retry`), refusing softly when there is
            // nothing to take.
            Some(Role::Trade) if self.ship.state == ShipState::Docked(WANDERER) => {
                let before = self.next_piece;
                self.wanderer_retry();
                if self.next_piece == before && !self.cues.contains(&Cue::Reject { hard: false }) {
                    self.cues.push(Cue::Reject { hard: false });
                }
            }
            Some(Role::Trade) => self.strike_deal(room),
            Some(Role::Wreck) => self.claim_salvage(room),
            Some(Role::Parlor) => self.spin_wager(room),
            Some(Role::Pump) => self.pump_handshake(room),
            None => self.cues.push(Cue::Reject { hard: false }),
        }
    }

    /// Pieces of the player's lying on `room`'s offer area, ascending.
    fn proposal(&self, room: RoomId) -> Vec<u32> {
        let mut ids: Vec<u32> = self
            .pieces
            .iter()
            .filter(|piece| {
                matches!(piece.loc, Loc::Hold { room: at, .. }
                    if at == room && self.tile_of(piece) == Some(Tile::Offer))
            })
            .map(|piece| piece.id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// The room's own goods, in tile order.
    fn stock_of(&self, room: RoomId) -> Vec<u32> {
        let mut ids: Vec<((i32, i32), u32)> = self
            .pieces
            .iter()
            .filter(|piece| {
                matches!(piece.loc, Loc::Hold { room: at, .. } if at == room)
                    && self.tile_of(piece) == Some(Tile::Stock)
            })
            .filter_map(|piece| Some((self.top_left(piece)?, piece.id)))
            .collect();
        ids.sort_unstable();
        ids.into_iter().map(|(_, id)| id).collect()
    }

    /// Where a berthed piece's ground begins in row-major order: the top
    /// edge, then the left edge, of the box round its footprint. The
    /// order a room reads its own goods in.
    fn top_left(&self, piece: &Piece) -> Option<(i32, i32)> {
        let (_, foot) = Foot::at(&self.rooms, piece)?;
        let span = foot.aabb();
        Some((span.y0, span.x0))
    }

    /// What the trading room would compose against the standing proposal:
    /// the best pile of its own stock the proposal's value covers, marked
    /// kinds preferred, ties broken deterministically.
    fn compose_for(&self, room: RoomId) -> Vec<u32> {
        let Some(values) = self.values_for(room) else {
            return Vec::new();
        };
        let station = self.pricing_station(room);
        let value = |id: u32| {
            self.pieces
                .iter()
                .find(|piece| piece.id == id)
                .map_or(0, |piece| {
                    barter::piece_value(&self.rooms, piece, &self.pieces, &values, station)
                })
        };
        let budget: u32 = self.proposal(room).into_iter().map(value).sum();
        let candidates: Vec<(u32, u32, bool)> = self
            .stock_of(room)
            .into_iter()
            .map(|id| {
                (
                    id,
                    value(id) + barter::STOCK_MARKUP,
                    self.marks.contains(&id),
                )
            })
            .collect();
        barter::compose(budget, &candidates)
    }

    /// **What `room` prices goods at**, if it prices anything: a calling
    /// station's market prices at this visit's table, and the gas
    /// station's vending shelf at its own short list
    /// ([`barter::PUMP_VALUE`]). Every other room trades nothing.
    fn values_for(&self, room: RoomId) -> Option<[u8; KIND_COUNT]> {
        match self.rooms.role(room) {
            Some(Role::Trade) => self.barter.is_some().then_some(self.values),
            Some(Role::Pump) => Some(barter::PUMP_VALUE),
            _ => None,
        }
    }

    /// **Which station `room` prices for**, where it is one: the calling
    /// market's, whose address a letter may bear. The pump's counter is no
    /// station, so mail there is priced by its row.
    fn pricing_station(&self, room: RoomId) -> Option<PoiId> {
        match self.rooms.role(room) {
            Some(Role::Trade) => self.barter.as_ref().map(|barter| barter.station),
            _ => None,
        }
    }

    /// The handshake at a trading room: the standing offer commits and
    /// ownership crosses. What you proposed becomes the room's stock (it
    /// resells what you sold it, and the overflow goes into the back
    /// room); what the room composed lands on its own deck, yours to carry
    /// aboard. The pump bay's vending shelf deals the same way, at its own
    /// prices, and learns nothing: it is not a station.
    #[allow(clippy::too_many_lines)] // one ceremony, read top to bottom
    fn strike_deal(&mut self, room: RoomId) {
        let Some(values) = self.values_for(room) else {
            self.cues.push(Cue::Reject { hard: false });
            return;
        };
        let station = self.pricing_station(room);
        let given = self.proposal(room);
        if given.is_empty() {
            // Nothing proposed: there is no deal to strike.
            self.cues.push(Cue::Refuse);
            return;
        }
        let taken = self.compose_for(room);
        let worth = |sim: &Self, id: u32| {
            sim.pieces
                .iter()
                .find(|piece| piece.id == id)
                .map_or(0, |piece| {
                    barter::piece_value(&sim.rooms, piece, &sim.pieces, &values, station)
                })
        };
        let given_value: u32 = given.iter().map(|&id| worth(self, id)).sum();

        // The room's answer lands on its own deck first, so the goods it
        // gave up leave room for the goods it took. Anything the deck
        // cannot hold is not granted at all — a room never hands over
        // what it has nowhere to set down, and the arithmetic prices
        // exactly what crossed.
        let stock_tiles = barter::tiles_of(&self.rooms, room, Tile::Stock);
        let mut taken_value = 0_u32;
        let mut granted = Vec::new();
        for id in &taken {
            let Some(index) = self.pieces.iter().position(|piece| piece.id == *id) else {
                continue;
            };
            let kind = self.pieces[index].kind;
            let asking = worth(self, *id) + barter::STOCK_MARKUP;
            if let Some(loc) = self.deck_berth(room, *id, kind) {
                self.pieces[index].loc = loc;
                taken_value += asking;
                granted.push(*id);
            }
        }
        let taken = granted;
        let value = barter::deal_value(given_value, taken_value);

        if station == Some(HERMITAGE) && taken.is_empty() {
            // The hermits remember every piece given, forever.
            self.karma += given.len() as u32;
        }
        // Every kind that crossed is learned here for good: the deal's
        // arithmetic was just demonstrated in public.
        let learned: Vec<Kind> = given
            .iter()
            .chain(taken.iter())
            .filter_map(|&id| self.pieces.iter().find(|piece| piece.id == id))
            .map(|piece| piece.kind)
            .collect();
        if let Some(station) = station {
            let mask = &mut self.familiar[usize::from(station)];
            for kind in learned {
                *mask |= 1_u64 << kind.index();
            }
        }

        // What was proposed becomes the room's, restocked in tile order —
        // tidily, the shelf's free tiles first (`cargo::tidy`), one piece
        // to a tile; whatever has no tile left goes into the back room.
        let mut doomed = Vec::new();
        let mut used: Vec<(u8, u8)> = Vec::new();
        for id in given {
            let Some(index) = self.pieces.iter().position(|piece| piece.id == id) else {
                continue;
            };
            let kind = self.pieces[index].kind;
            // Mail at its own address is delivered: the addressee keeps
            // it, in the back room, and it is never on the shelf again.
            if station.is_some() && self.pieces[index].addressee == station {
                doomed.push(id);
                continue;
            }
            let tiles: Vec<((u8, u8), Loc)> = stock_tiles
                .iter()
                .copied()
                .filter(|cell| !used.contains(cell))
                .flat_map(|(x, y)| {
                    [
                        self.cell_spot(room, kind, x, y),
                        self.cell_spot_across(room, kind, x, y),
                    ]
                    .into_iter()
                    .flatten()
                    .map(move |spot| ((x, y), spot.hold()))
                })
                .filter(|&(_, berth)| {
                    cargo::berth_tile(&self.rooms, kind, berth) == Some(Tile::Stock)
                })
                .collect();
            let shelved = cargo::tidy(
                &self.rooms,
                &self.pieces,
                id,
                kind,
                tiles.iter().map(|&(_, berth)| berth),
            );
            let tile = shelved.and_then(|berth| tiles.iter().find(|&&(_, at)| at == berth));
            match tile {
                Some(&(cell, berth)) => {
                    used.push(cell);
                    self.pieces[index].loc = berth;
                }
                None => doomed.push(id),
            }
        }
        self.pieces.retain(|piece| !doomed.contains(&piece.id));
        for held in &mut self.held {
            let orphaned = matches!(held, Some(h) if !self.pieces.iter().any(|p| p.id == h.piece));
            if orphaned {
                *held = None;
            }
        }
        self.marks.clear();
        self.cues.push(Cue::Accept { value });
    }

    /// The handshake in a wreck: nobody is watching, and what you marked
    /// is what you carry. The derelict asks nothing and answers nothing.
    fn claim_salvage(&mut self, room: RoomId) {
        let claimed: Vec<u32> = self
            .stock_of(room)
            .into_iter()
            .filter(|id| self.marks.contains(id))
            .collect();
        if claimed.is_empty() {
            self.cues.push(Cue::Refuse);
            return;
        }
        let mut lifted = Vec::new();
        for id in &claimed {
            let Some(index) = self.pieces.iter().position(|piece| piece.id == *id) else {
                continue;
            };
            let kind = self.pieces[index].kind;
            if let Some(loc) = self.deck_berth(room, *id, kind) {
                self.pieces[index].loc = loc;
                lifted.push(*id);
            }
        }
        if lifted.is_empty() {
            self.cues.push(Cue::Refuse);
            return;
        }
        self.marks.retain(|id| !lifted.contains(id));
        self.cues.push(Cue::Accept { value: 0.0 });
    }

    /// The handshake in the parlor: the coin comes down once for whatever
    /// is staked on the offer area. Win and, for every piece staked, a
    /// prize lands on the house's floor beside your stake: the same kind
    /// in its casino look where it has one (a casino sofa for a couch),
    /// and a slot machine or a casino idol where it has not
    /// (docs/ECONOMY.md, 4.3). Lose and the stake IS still there
    /// — transmuted into one commemorative casino chip, which the house
    /// insists is priceless. Conservation holds either way: no piece is
    /// ever destroyed, merely disrespected.
    fn spin_wager(&mut self, room: RoomId) {
        let staked = self.proposal(room);
        if staked.is_empty() {
            self.cues.push(Cue::Refuse);
            return;
        }
        if Encounters::casino_coin(self.seed, self.tick) {
            for id in &staked {
                let Some(kind) = self.pieces.iter().find(|p| p.id == *id).map(|p| p.kind) else {
                    continue;
                };
                let prize = if cargo::casino_look(kind) {
                    kind
                } else if splitmix(self.seed ^ SALT_PRIZE, self.tick ^ u64::from(*id)) % 2 == 0 {
                    Kind::SlotMachine
                } else {
                    Kind::GildedIdol
                };
                self.spawn_in_as(room, prize, Origin::Casino);
            }
            self.cues.push(Cue::CasinoWin);
        } else {
            for id in staked {
                let Some(index) = self.pieces.iter().position(|piece| piece.id == id) else {
                    continue;
                };
                let look = self.roll(Origin::Casino);
                let chip = &mut self.pieces[index];
                *chip = Piece::new(chip.id, Kind::CasinoChip, look, chip.loc);
            }
            self.cues.push(Cue::CasinoLoss);
        }
    }

    /// The handshake in the pump bay: whatever stands on its counter is
    /// sold to the vending shelf ([`Sim::strike_deal`]), and the tanks are
    /// topped up, once.
    fn pump_handshake(&mut self, room: RoomId) {
        if self.proposal(room).is_empty() {
            self.gas_top_up();
            return;
        }
        self.strike_deal(room);
        let fuel = self
            .encounters
            .current
            .is_some_and(|enc| enc.kind == EncounterKind::GasStation && !enc.used);
        if fuel {
            self.gas_top_up();
        }
    }

    /// Top up, once, and skip a sliver of the remaining leg.
    fn gas_top_up(&mut self) {
        let Some(enc) = &mut self.encounters.current else {
            self.cues.push(Cue::Reject { hard: false });
            return;
        };
        if enc.kind != EncounterKind::GasStation || enc.used {
            self.cues.push(Cue::Reject { hard: false });
            return;
        }
        enc.used = true;
        if let ShipState::Traveling {
            from,
            to,
            progress,
            leg_ticks,
        } = self.ship.state
        {
            // Inexplicable fuel: five percent of what remains, skipped.
            let boosted = progress + (leg_ticks - progress) / 20;
            self.ship.state = ShipState::Traveling {
                from,
                to,
                progress: boosted,
                leg_ticks,
            };
        }
        self.cues.push(Cue::GasBoost);
    }

    /// Where a room sets down goods that have just become the player's:
    /// its own ordinary deck first, then its offer area, so a cramped
    /// room still hands over what it agreed to.
    fn deck_berth(&self, room: RoomId, id: u32, kind: Kind) -> Option<Loc> {
        let ordinary = self.rooms.ordinary(room);
        self.free_berth_in(room, Some(id), kind, ordinary)
            .or_else(|| self.free_berth_in(room, Some(id), kind, Tile::Offer))
    }

    /// The berth of class `class` in `room` the game would set `kind` out
    /// on, at a whole-cell anchor and the turn the game gives a body there
    /// (`cargo::anchored`): a room sets its goods out on its own tiles, a
    /// tile at a time, and a whole-cell berth reads the tile its
    /// footprint's top-left is on (`cargo::Foot::centre_cell`). Of those
    /// tiles, in their own order, the first standing clear of what is
    /// already there, and the first legal one when none is
    /// ([`cargo::tidy`]): a shelf lays its goods out side by side, and a
    /// shelf with no gap left still takes the last one.
    ///
    /// **A room never berths anything on its own doorstep.** Every berth
    /// the game picks for you comes through here — a shelf putting its
    /// goods out, a derelict's salvage, the parlor's winnings, a
    /// quick-move's landing — and the deck a door stands on is the one
    /// place none of them may go. The shelf order is row-major from the
    /// aft wall, and the first two floor cells of a calling room's stock
    /// band are *exactly* the two its own doorway lands in: every
    /// derelict stocked its own door shut, and from the cabin the room
    /// beyond was an open seam with a gilded idol wedged in it. The
    /// studded tread stays what it says it is — traffic, not danger, and
    /// the PLAYER may still stand a crate on it (`cabin::room::treads`).
    /// The room may not, because the room is putting things where the
    /// player has to walk.
    fn free_berth_in(
        &self,
        room: RoomId,
        ignore: Option<u32>,
        kind: Kind,
        class: Tile,
    ) -> Option<Loc> {
        let id = ignore.unwrap_or(u32::MAX);
        // A body bigger than a cell is set down by its top-left corner,
        // and ruled by the tile under its middle (`cargo::berth_tile`):
        // a shelf's goods must END UP on the shelf, or a couch set out on
        // a stock tile's corner would be the player's to walk off with.
        // Every tile the way the game stands a body there, and only then
        // every tile a quarter turn on, so a couch lies along a narrow
        // shelf only when it will not stand across one.
        let tiles = barter::tiles_of(&self.rooms, room, class);
        let upright = tiles
            .iter()
            .filter_map(|&(x, y)| self.cell_spot(room, kind, x, y));
        let across = tiles
            .iter()
            .filter_map(|&(x, y)| self.cell_spot_across(room, kind, x, y));
        let berths = upright
            .chain(across)
            .map(Spot::hold)
            .filter(|&berth| cargo::berth_tile(&self.rooms, kind, berth) == Some(class));
        cargo::tidy(&self.rooms, &self.pieces, id, kind, berths)
    }

    /// The spot `kind` takes in `room` with its footprint's top-left on
    /// whole cell `(x, y)`, at the turn the game gives a body there.
    fn cell_spot(&self, room: RoomId, kind: Kind, x: u8, y: u8) -> Option<Spot> {
        let host = self.rooms.net(room)?;
        let (x, y, turn) = cargo::anchored(host, kind, cargo::fine(x), cargo::fine(y))?;
        Some(Spot { room, x, y, turn })
    }

    /// [`Sim::cell_spot`], a quarter turn on: a long body laid along the
    /// chart's other axis (`cargo::turned_across`).
    fn cell_spot_across(&self, room: RoomId, kind: Kind, x: u8, y: u8) -> Option<Spot> {
        let host = self.rooms.net(room)?;
        let corner = (cargo::fine(x), cargo::fine(y));
        let (_, _, turn) = cargo::anchored(host, kind, corner.0, corner.1)?;
        let (x, y, turn) = cargo::turned_across(host, kind, corner, turn)?;
        Some(Spot { room, x, y, turn })
    }

    /// The berth aboard the game would choose for `piece`:
    /// [`cargo::dress_fit`] for a covering, [`first_fit`] for everything
    /// else — free space first, the first legal spot failing that.
    fn fit(&self, piece: &Piece) -> Option<Spot> {
        if piece.kind.covering() {
            cargo::dress_fit(&self.rooms, &self.pieces, piece.id, piece.kind)
        } else {
            first_fit(&self.rooms, &self.pieces, piece.id, piece.kind)
        }
    }

    /// A shift-press: move the piece the press lands on ([`layout::pick`])
    /// straight to its one obvious destination — cargo aboard onto the
    /// calling room's offer area, anything of the player's lying in a
    /// calling room back aboard, where the game would put it ([`Sim::fit`]:
    /// free space first, and the first legal spot when there is none).
    /// Returns whether the press was consumed.
    fn quick_move(&mut self, p: Vec2, aim: Option<u32>) -> bool {
        let Some(piece) = layout::pick(&self.rooms, &self.pieces, p, aim).copied() else {
            return false;
        };
        if self.tile_of(&piece) == Some(Tile::Stock) {
            // A room's own goods do not quick-move; the body-click marks.
            return false;
        }
        if self.held_by_crew(piece.id) {
            // Someone is carrying it; a modifier press cannot yank it away.
            return true;
        }
        let target = if self.rooms.riding(piece.loc.room()) {
            self.trade_room()
                .and_then(|room| self.free_berth_in(room, Some(piece.id), piece.kind, Tile::Offer))
        } else {
            self.fit(&piece).map(|spot| spot.berth(piece.kind))
        };
        match target {
            Some(loc) => {
                if let Some(stored) = self.pieces.iter_mut().find(|other| other.id == piece.id) {
                    stored.loc = loc;
                }
                self.last_violation = None;
                self.cues.push(Cue::Place);
                self.wanderer_retry();
            }
            None => self.cues.push(Cue::Reject { hard: false }),
        }
        true
    }

    /// Docked-only press targets: POIs and the launch lever.
    fn on_press_docked(&mut self, p: Vec2) {
        let ShipState::Docked(at) = self.ship.state else {
            return;
        };
        for (i, poi) in POIS.iter().enumerate() {
            let id = i as PoiId;
            if id != at && (p - map::poi_pos(id, self.tick)).length() <= poi.radius {
                if !self.poi_visible(id) {
                    // Nothing there right now: the press falls on empty
                    // glass, exactly as if the POI did not exist.
                    continue;
                }
                if self.inner_ring_locked(id) || (id == COMET && self.comet_spent()) {
                    // Refused with feedback: papers missing for an
                    // inner-to-inner hop, or a comet already picked clean
                    // this pass — visibly there, not chartable.
                    self.cues.push(Cue::Reject { hard: false });
                    return;
                }
                self.ship.selected = Some(id);
                self.cues.push(Cue::Select);
                return;
            }
        }
        if layout::LAUNCH_LEVER.contains(p) {
            let armed_valid = self.ship.selected.is_some_and(|to| {
                // Conditions can lapse between selection and the lever: the
                // comet sets, dawn closes the Umbra Market, the chit gets
                // gifted away. Re-check, and disarm a stale selection.
                self.poi_chartable(to)
            });
            if self.ship.selected.is_some() && !armed_valid {
                self.ship.selected = None;
            }
            if !armed_valid {
                // Nothing chosen, or the choice lapsed: there is no law
                // to name, so the lever simply does not take.
                self.cues.push(Cue::Reject { hard: false });
            } else if let Err(refusal) = self.launch_gate() {
                // **The gangway law refuses by name at the lever, the way
                // it already does at a latch.** Somebody or something
                // would be left behind, and the frontend says which:
                // `Cue::Refit` strobes the jambs, and the pieces
                // [`Sim::detained_cargo`] names wear the frame that says
                // they are not coming. Nothing is ever lost to the lever.
                self.cues.push(Cue::Refit { refusal });
            } else {
                self.depart();
            }
        } else if !icon_press(p) {
            self.cues.push(Cue::Reject { hard: false });
        }
    }

    /// A release drops the held piece, carried at `turn` and `lift`: place
    /// it if the target is legal, snap it back otherwise. A drop never
    /// destroys or surrenders a piece — ownership crosses only at a room's
    /// handshake.
    fn on_release(&mut self, player: PlayerId, p: Vec2, turn: Turn, lift: u16) {
        let Some(held) = self.held[usize::from(player)].take() else {
            return;
        };
        let Some(index) = self.pieces.iter().position(|piece| piece.id == held.piece) else {
            return;
        };
        let piece = self.pieces[index];
        match self.resolve_drop(&piece, p, turn, lift) {
            Ok(loc) => {
                self.pieces[index].loc = loc;
                self.last_violation = None;
                self.cues.push(Cue::Place);
                self.wanderer_retry();
            }
            Err(violation) => {
                if violation.is_some() {
                    self.last_violation = violation;
                }
                self.cues.push(Cue::Reject {
                    hard: violation.is_some(),
                });
            }
        }
    }

    /// Where dropping `piece` at `p`, carried at `turn` and `lift`, would
    /// settle it, or which flavour of rejection it earns. `Err(Some(_))`
    /// is the hard reject — a stowage rule refused an in-room drop — and
    /// names the rule; `Err(None)` is a soft, ignorable miss that snaps
    /// the piece home. The answer is [`Sim::settle`]'s, which is also
    /// [`Sim::drop_preview`]'s.
    fn resolve_drop(
        &self,
        piece: &Piece,
        p: Vec2,
        turn: Turn,
        lift: u16,
    ) -> Result<Loc, Option<Violation>> {
        match self.settle(piece, p, turn, lift) {
            Some((loc, Ok(()))) => Ok(loc),
            Some((_, Err(violation))) => Err(violation),
            None => Err(None),
        }
    }

    /// **What `player`'s carry would do if it were released at `p`,
    /// carried at `turn` and `lift`**: the berth the piece would take, and the
    /// verdict on it — `Ok(())` for a drop that lands, `Err(Some(_))` for
    /// a hard reject naming the rule, `Err(None)` for a soft miss that
    /// snaps the piece home. `None` while the player holds nothing, or
    /// where `p` is on no room's net at all.
    ///
    /// This is the drop, asked early. A release runs the same function
    /// (`Sim::settle`) on the same board, so the berth a carry preview
    /// draws from this is the berth the release takes, to the unit and
    /// to the turn and to the lift, and the verdict it colours the ghost
    /// with is the verdict the release gets. The turn and the lift are the
    /// caller's because they are the carry's, not the board's: a frontend
    /// asks with the facing and the lift it will send on the release
    /// (`InputFrame::facing`, `InputFrame::lift`). A refused verdict still
    /// names a berth — where the piece WOULD have stood — so a refusal can
    /// be drawn where it happens.
    #[must_use]
    pub fn drop_preview(
        &self,
        player: PlayerId,
        p: Vec2,
        turn: Turn,
        lift: u16,
    ) -> Option<(Loc, Result<(), Option<Violation>>)> {
        let held = self.held(player)?;
        let piece = self.pieces.iter().find(|piece| piece.id == held.piece)?;
        self.settle(piece, p, turn, lift)
    }

    /// **The chart under `p`**: the room it is in and which of that room's
    /// planes, or `None` off every net. The chart a drop at `p` is planned
    /// on ([`Sim::settle`]), and the one a frontend asks about when it
    /// keeps a carry's lift (docs/BAY.md, "Lift"): a carry that crosses to
    /// a chart of another class starts again from the surface.
    #[must_use]
    pub fn chart_at(&self, p: Vec2) -> Option<(RoomId, Surf)> {
        let (room, cx, cy) = self.cell_at(p)?;
        Some((room, self.rooms.net(room)?.surface_of(cx, cy)?))
    }

    /// **The drop, whole**: where `piece` released at `p` and carried at
    /// `turn` and `lift` stands, and whether it may.
    ///
    /// The pointer is continuous and the berth is free, so the release
    /// resolves a position before it asks any rule about it, in this
    /// order and deterministically:
    ///
    /// 1. The cell under the pointer names the room and the chart. Off
    ///    the net is a soft miss, as it always was.
    /// 2. The held kind is planned on that chart at the carry's turn and
    ///    **centred** on the pointer ([`layout::fine_at`] states the one
    ///    rounding). The turn is taken as it comes: nothing here snaps an
    ///    angle.
    /// 3. The box round it ([`cargo::Foot::aabb`]) is **clamped** into the
    ///    chart's bounding rect (`RoomKind::chart_rect`), so aiming at
    ///    the edge of a wall slides the piece flush instead of refusing it
    ///    for bounds.
    /// 4. The **wall snap**, each axis on its own ([`snap`]): a box within
    ///    an eighth of a cell of a chart edge slides flush onto it. It is
    ///    the only position snap there is. There used to be a second, onto
    ///    a neighbour's edges, and it is gone: a hand that set a crate a
    ///    hair off its neighbour meant the hair (docs/BAY.md, "Cargo
    ///    turns").
    /// 5. The **lift** is held to the cap ([`cargo::lift_cap`]) for this
    ///    kind on this chart, so the body stays inside the room's box,
    ///    and taken as it comes below it. A covering lies flush whatever
    ///    it was carried at (docs/BAY.md, "Lift").
    /// 6. Then the tile-class gates and the arbiter of the layer the piece
    ///    lies in, of the resolved footprint. Nothing about the drop asks
    ///    what is already standing there — a piece set down in a wardrobe
    ///    stands in the wardrobe (docs/BAY.md, "Cargo stops colliding") —
    ///    and nothing asks the lift: the arbiter rules on the plane.
    fn settle(
        &self,
        piece: &Piece,
        p: Vec2,
        turn: Turn,
        lift: u16,
    ) -> Option<(Loc, Result<(), Option<Violation>>)> {
        let (room, surf) = self.chart_at(p)?;
        let host = self.rooms.net(room)?;
        let lift = lift.min(cargo::lift_cap(host, piece.kind, surf));
        let berth = self
            .aim(piece.kind, room, surf, layout::fine_at(room, p), turn)?
            .berth_at(piece.kind, lift);
        Some(match self.judge(piece, berth) {
            Ok(loc) => (loc, Ok(())),
            Err(violation) => (berth, Err(violation)),
        })
    }

    /// Steps 2–4 of [`Sim::settle`]: where on chart `surf` of `room` a
    /// carry of `kind` at `turn` aimed at fine `(px, py)` stands —
    /// centred, clamped into the chart, snapped flush to its walls.
    /// Integer arithmetic throughout.
    fn aim(
        &self,
        kind: Kind,
        room: RoomId,
        surf: Surf,
        (px, py): (i32, i32),
        turn: Turn,
    ) -> Option<Spot> {
        let host = self.rooms.net(room)?;
        // The box round the footprint, centred on the chart's own origin:
        // its reach on each of the sheet's axes at this turn.
        let reach = Foot::planned(kind, surf, (0, 0), turn).aabb();
        let (ex, ey) = (reach.x1, reach.y1);
        let (cx, cy, cw, ch) = host.chart_rect(surf);
        let left = i32::from(cargo::fine(cx));
        let top = i32::from(cargo::fine(cy));
        let right = left + i32::from(cargo::fine(cw));
        let bottom = top + i32::from(cargo::fine(ch));
        // Centred, then clamped: the far edge first, so a footprint the
        // chart cannot hold at all sits at the near edge and the arbiter
        // names the bounds it breaks.
        let x = px.min(right - ex).max(left + ex);
        let y = py.min(bottom - ey).max(top + ey);
        let x = snap(x, ex, left, right);
        let y = snap(y, ey, top, bottom);
        Some(Spot {
            room,
            x: u16::try_from(x).ok()?,
            y: u16::try_from(y).ok()?,
            turn,
        })
    }

    /// Step 6 of [`Sim::settle`]: the gates and the arbiter, asked of the
    /// resolved `berth`. Every arm gates on the tile class, the same
    /// reading [`Sim::drop_targets`] advertises from, so the glowing
    /// regions and the legal ones cannot drift apart.
    fn judge(&self, piece: &Piece, berth: Loc) -> Result<Loc, Option<Violation>> {
        let spot = berth.spot();
        if !player_owned(&self.rooms, piece.kind, piece.loc) {
            // A room's own goods do not move: they cross at the handshake.
            return Err(None);
        }
        let host = self.rooms.net(spot.room).ok_or(None)?;
        let foot = cargo::Foot::of(host, piece.kind, spot.x, spot.y, spot.turn);
        // **Which classes refuse a drop outright is
        // [`Tile::takes_your_cargo`]'s answer**, and it is asked here
        // rather than restated here, because a second law about where a
        // body may WALK to set a crate down reads the same predicate
        // (`RoomKind::marooned`). A refusing class refuses a footprint
        // that covers any part of one of its cells: a crate half on the
        // shelf is on the shelf. What is left below is only WHY each
        // refusal is refused, which is a message and not a rule.
        let refused: Vec<Tile> = foot
            .into_iter()
            .flat_map(cargo::Foot::cells)
            .filter_map(|(cx, cy)| host.tile_of(cx, cy))
            .filter(|tile| !tile.takes_your_cargo())
            .collect();
        if !refused.is_empty() {
            return Err(if refused.contains(&Tile::Fixture) {
                // The counter's deck and the pendant's ceiling: the
                // room's own hardware is already standing there.
                Some(Violation::Fixture)
            } else {
                // Nothing of the player's is ever laid on a room's own
                // shelf; ownership crosses at the handshake, never
                // through a drop.
                None
            });
        }
        // Everything else reads the tile under the footprint's centre.
        let tile = foot.and_then(|foot| {
            let (cx, cy) = foot.centre_cell();
            host.tile_of(cx, cy)
        });
        if tile == Some(Tile::Consume) && piece.kind == Kind::SuspiciousCrate {
            // One thing will not go into the fire. It prefers to stay.
            return Err(Some(Violation::Suspicious));
        }
        // **Staging berths exactly as ordinary deck does**, and that
        // uniformity is the whole point of the class: one arbiter, one
        // carry everywhere in the room. The launch gate refuses while
        // anything of yours stands on one, so nothing left on a
        // station's deck is lost; it is simply not going anywhere yet.
        //
        // Coverings lay into the room instead of occupying it: the
        // dressing layer's own check, same violation ladder.
        cargo::berth_check(&self.rooms, &self.pieces, piece.id, piece.kind, berth)
            .map(|()| berth)
            .map_err(Some)
    }

    /// Which classes of berth would accept `player`'s held piece, for the
    /// renderer to glow. `None` while that player holds nothing. Derived
    /// from the tile classes exactly as [`Sim::resolve_drop`] is; what a
    /// particular footprint meets stays with the drop itself (a glowing
    /// area with a canister in it is still an honest invitation to
    /// anything but a second canister).
    #[must_use]
    pub fn drop_targets(&self, player: PlayerId) -> Option<DropTargets> {
        let held = self.held(player)?;
        let piece = self.pieces.iter().find(|piece| piece.id == held.piece)?;
        let ours = player_owned(&self.rooms, piece.kind, piece.loc);
        // The exits that would certainly hard-refuse this piece do not
        // glow — the invitation and the arbiter must agree.
        Some(DropTargets {
            berth: ours,
            offer: ours && self.rooms.host(PORT).is_some(),
            consume: ours && piece.kind != Kind::SuspiciousCrate,
        })
    }

    /// **What the launch would leave behind**: a piece of the player's
    /// resting in a room that does not ride.
    ///
    /// A staging cell is the ordinary case and the reason the predicate
    /// is worth a name — a station's deck takes cargo through the same
    /// arbiter its own goods do, and the station leaves. The offer area
    /// and a shelf's spare deck are the same fact from other angles, so
    /// this asks the question once: *is it yours, and is it standing in
    /// a room the ship is about to cast off?*
    ///
    /// [`Sim::launch_gate`] refuses on it and [`Sim::detained`] lights
    /// it, so the law and its reading cannot come apart.
    fn detained(&self, piece: &Piece) -> bool {
        !self.rooms.riding(piece.loc.room()) && player_owned(&self.rooms, piece.kind, piece.loc)
    }

    /// The gangway law's launch gate. The lever refuses unless every crew
    /// body is in a riding room, nothing of the player's rests in a
    /// calling room, every attached trade room's offer is resolved, and no
    /// unresolved event room is attached. Departure detaches every calling
    /// room as a consequence of casting off, which is safe precisely
    /// because this ran first.
    fn launch_gate(&self) -> Result<(), Refusal> {
        if self.occupied.iter().any(|&at| !self.rooms.riding(at)) {
            return Err(Refusal::Aboard);
        }
        if self.pieces.iter().any(|piece| self.detained(piece)) {
            return Err(Refusal::Cargo);
        }
        for (id, _) in self.rooms.iter() {
            match self.rooms.role(id) {
                None => {}
                Some(Role::Trade) => {
                    if self.offer_pending(id) {
                        return Err(Refusal::Pending);
                    }
                }
                // An unresolved event blocks the next takeoff — and the
                // free way out is always there: shut the airlock.
                Some(Role::Wreck | Role::Parlor | Role::Pump) => {
                    return Err(Refusal::Pending);
                }
            }
        }
        Ok(())
    }

    /// Cast off toward the selected destination. The launch gate has
    /// already run, so detaching every calling room strands nothing.
    fn depart(&mut self) {
        let ShipState::Docked(from) = self.ship.state else {
            return;
        };
        let Some(to) = self.ship.selected else {
            return;
        };
        debug_assert!(self.launch_gate().is_ok(), "launch gate must have passed");
        let leg_ticks = map::leg_ticks(from, to, self.tick);
        // Casting off ignites the burner: hopper cargo RIDES — it is this
        // leg's fuel, fed to the fire on the stoker's beat. Only what is
        // alongside stays behind, and it leaves with its own room.
        self.dismiss_callers();
        self.barter = None;
        self.legs += 1;
        let suspicious = self.suspicious_aboard();
        self.omen
            .on_depart(self.seed, self.legs, leg_ticks, suspicious);
        self.encounters.on_depart(self.seed, self.legs, leg_ticks);
        self.ship.state = ShipState::Traveling {
            from,
            to,
            progress: 0,
            leg_ticks,
        };
        self.cues.push(Cue::Depart);
    }

    /// One fixed step.
    fn step(&mut self) {
        self.tick += 1;
        self.ship.prev_pos = self.ship.pos;

        if let ShipState::Traveling {
            from,
            to,
            mut progress,
            leg_ticks,
        } = self.ship.state
        {
            progress += 1;
            // The stoked fire pushes: one boost tick spent, one extra
            // tick of way made good — double speed until it dies down.
            if self.stoke > 0 {
                self.stoke -= 1;
                progress += 1;
            }
            self.feed_burner();
            self.omen
                .travel_tick(&mut progress, leg_ticks, &mut self.cues);
            if let Some(cue) = event::creak(self.seed, self.tick) {
                self.cues.push(cue);
            }
            let seedlings = self.pieces.iter().any(|piece| {
                piece.kind == Kind::PottedPlant
                    && matches!(piece.loc, Loc::Hold { room, .. } if self.rooms.riding(room))
            });
            let watched = self.encounters.current.map(|enc| enc.opened);
            let spawn = self.encounters.travel_tick(
                self.seed,
                self.legs,
                progress,
                self.tick,
                seedlings,
                &mut self.cues,
            );
            let opened =
                watched == Some(false) && self.encounters.current.is_some_and(|enc| enc.opened);
            self.open_encounter_room(opened, &spawn);
            if self
                .cues
                .iter()
                .any(|cue| matches!(cue, Cue::EncounterStart | Cue::OmenStart))
            {
                // Whatever just started, a fast-forwarding developer
                // should be looking at it.
                self.disengage_warp();
            }
            self.breed_fluffs();
            if progress >= leg_ticks {
                self.dock(to);
            } else {
                self.ship.pos = map::travel_pos(from, to, progress, leg_ticks, self.tick);
                self.ship.state = ShipState::Traveling {
                    from,
                    to,
                    progress,
                    leg_ticks,
                };
            }
        } else if let ShipState::Docked(at) = self.ship.state {
            // Docked means moored: the ship rides its planet's orbit.
            self.ship.pos = map::poi_pos(at, self.tick);
        }

        self.omen.on_tick();
    }

    /// An encounter with a counterparty or a place brings its own room
    /// alongside; weather stays a schedule. `salvage` is whatever the
    /// encounter machine wants materialised this tick.
    fn open_encounter_room(&mut self, opened: bool, salvage: &[Kind]) {
        if opened {
            match self.encounters.current.as_ref().map(|enc| enc.kind) {
                Some(EncounterKind::Derelict) => {
                    if let Some(room) = self.call_room(Host::Wreck) {
                        let post = splitmix(self.seed ^ SALT_POST, self.legs);
                        for (i, &kind) in salvage.iter().enumerate() {
                            // Dead letters: addressed to somebody who
                            // never got them, and still waiting.
                            let addressee =
                                kind.mail().then(|| barter::address(post, None, i as u64));
                            self.stock_in(room, kind, Origin::Wreck, addressee);
                        }
                        return;
                    }
                }
                Some(EncounterKind::Casino) => {
                    self.call_room(Host::Parlor);
                }
                Some(EncounterKind::GasStation) => {
                    if let Some(room) = self.call_room(Host::Pump) {
                        // The vending shelf (docs/ECONOMY.md, 4.3): snacks
                        // and a drum of fuel.
                        let h = splitmix(self.seed ^ SALT_PRIZE, self.legs);
                        for i in 0..2 + h % 2 {
                            let kind = if splitmix(h, i) % 3 == 0 {
                                Kind::OilDrum
                            } else {
                                Kind::RationBricks
                            };
                            self.stock_in(room, kind, Origin::Pump, None);
                        }
                    }
                }
                // The meteor shower and the whale are weather: schedules
                // hashed off the seed, with cues, and nothing to attach.
                _ => {}
            }
        }
        for &kind in salvage {
            // Whatever a closing window leaves behind — the meteor's
            // souvenir, embedded in the hull — is simply aboard.
            self.spawn_in_hold(kind, Origin::Yard);
        }
    }

    /// Arrive: snap to the pad, count the visit, and bring the station's
    /// own room alongside. At the Guild the hangar steal runs first, so
    /// the visit's room never sees the crate.
    fn dock(&mut self, poi: PoiId) {
        self.ship.pos = map::poi_pos(poi, self.tick);
        self.ship.state = ShipState::Docked(poi);
        self.ship.selected = None;
        // Arriving anywhere drops out of warp: a developer fast-forwarding
        // should be looking when something happens.
        self.disengage_warp();
        self.omen.on_dock(&mut self.cues);
        self.encounters.on_dock(&mut self.cues);
        // Whatever was alongside falls astern with its room, and anything
        // of the player's inside walks aboard first.
        self.dismiss_callers();
        self.barter = None;
        self.go_off();
        if poi == GUILD {
            self.steal_crate();
        }
        self.visits[usize::from(poi)] += 1;
        let visit = self.visits[usize::from(poi)];
        match poi {
            COMET => self.harvest_comet(visit),
            // ??? brings its room but stocks nothing and asks in crates.
            WANDERER => {
                self.call_room(Host::Wanderer);
            }
            _ => self.open_trade(poi, visit),
        }
        self.cues.push(Cue::Arrive);
    }

    /// **A leg's worth of going off** (docs/ECONOMY.md, 5, question 5):
    /// at each arrival every piece of food standing aboard gathers the rot
    /// its berth allows ([`cargo::chill`]) — none beside something cold,
    /// a little against the hull, more in the open hold — up to what its
    /// kind keeps, past which it is spoiled ([`Piece::spoiled`]). Pure
    /// arithmetic on where things stand, so a crew in lockstep agrees.
    fn go_off(&mut self) {
        let rates: Vec<(usize, u8)> = self
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| {
                piece.kind.keeps().is_some()
                    && matches!(piece.loc, Loc::Hold { room, .. } if self.rooms.riding(room))
            })
            .filter_map(|(index, piece)| {
                let (room, foot) = Foot::at(&self.rooms, piece)?;
                let host = self.rooms.net(room)?;
                Some((index, cargo::chill(host, &self.pieces, room, foot)))
            })
            .collect();
        for (index, rate) in rates {
            let piece = &mut self.pieces[index];
            let keeps = piece.kind.keeps().unwrap_or(0);
            piece.rot = piece.rot.saturating_add(rate).min(keeps);
        }
    }

    /// Bring a trading POI's own room alongside and put its goods out.
    fn open_trade(&mut self, poi: PoiId, visit: u32) {
        let Some(room) = Host::at(poi).and_then(|host| self.call_room(host)) else {
            return;
        };
        self.values = barter::visit_values(self.seed, poi, visit);
        self.barter = Some(barter::open(self.seed, poi, visit));
        let cap = barter::tiles_of(&self.rooms, room, Tile::Stock).len();
        let kinds = barter::stock_kinds(
            self.seed,
            poi,
            visit,
            &self.pieces,
            self.karma,
            self.parade_at.is_some(),
            cap,
        );
        let post = splitmix(
            self.seed ^ SALT_POST,
            splitmix(u64::from(poi), u64::from(visit)),
        );
        for (i, kind) in kinds.into_iter().enumerate() {
            // The mail channel: a letter or a parcel for somewhere else.
            let addressee = kind
                .mail()
                .then(|| barter::address(post, Some(poi), i as u64));
            self.stock_in(room, kind, Origin::Station(poi), addressee);
        }
    }

    /// **A fresh look from `origin`'s pool**: the one place the persistent
    /// run RNG is spent.
    fn roll(&mut self, origin: Origin) -> Look {
        Look::new(origin, self.rng.u16(..))
    }

    /// Put one piece of a room's own goods, made at `origin` (and, for
    /// mail, addressed), on its first free stock tile.
    fn stock_in(&mut self, room: RoomId, kind: Kind, origin: Origin, addressee: Option<PoiId>) {
        let Some(loc) = self.free_berth_in(room, None, kind, Tile::Stock) else {
            return;
        };
        let look = self.roll(origin);
        self.pieces.push(Piece {
            addressee,
            ..Piece::new(self.next_piece, kind, look, loc)
        });
        self.next_piece += 1;
    }

    /// Drop a fresh piece of `kind`, made at `origin`, onto a room's
    /// ordinary deck, if there is room.
    fn spawn_in_as(&mut self, room: RoomId, kind: Kind, origin: Origin) {
        if self.rooms.net(room).is_none() {
            return;
        }
        let ordinary = self.rooms.ordinary(room);
        let Some(loc) = self.free_berth_in(room, None, kind, ordinary) else {
            return;
        };
        let look = self.roll(origin);
        self.pieces
            .push(Piece::new(self.next_piece, kind, look, loc));
        self.next_piece += 1;
    }

    /// Turn warp off if it is on, with its cue. Arrivals and event
    /// openings call this: fast-forward is a dev tool, and it must not
    /// carry anyone obliviously past the interesting parts.
    fn disengage_warp(&mut self) {
        if self.warp {
            self.warp = false;
            self.cues.push(Cue::Warp { engaged: false });
        }
    }

    /// Docked at the comet: chip off some ice, free. One to three shards
    /// (as the room's edges allow — ice hugs the hull like any cryo cargo)
    /// plus something odd frozen inside: a mysterious crate one visit in
    /// three, a specimen one in eight, a ruin fragment one in four. Once
    /// per apparition: a comet is not a vending machine, and a second dock in
    /// the same perihelion pass finds only chisel marks.
    fn harvest_comet(&mut self, visit: u32) {
        /// What the comet gives up is the comet's own.
        const ICE: Origin = Origin::Station(COMET);
        let apparition = map::comet_apparition(self.tick);
        if self.comet_visit == Some(apparition) {
            self.cues.push(Cue::Reject { hard: false });
            return;
        }
        self.comet_visit = Some(apparition);
        let h = splitmix(self.seed ^ SALT_HARVEST, u64::from(visit));
        let shards = 1 + h % 3;
        let mut placed = 0_u32;
        for _ in 0..shards {
            if !self.spawn_in_hold(Kind::CometIce, ICE) {
                break;
            }
            placed += 1;
        }
        if (h >> 32) % 3 == 0 && self.spawn_in_hold(Kind::MysteriousCrate, ICE) {
            placed += 1;
        }
        // Sometimes there is something else in the ice.
        if (h >> 40) % 8 == 0 && self.spawn_in_hold(Kind::Specimen, ICE) {
            placed += 1;
        }
        // And sometimes the something is a fragment of a ruin, frozen in
        // since before anyone was counting — one apparition in four, and
        // only into a hold that has no other (the singleton is its rule).
        if (h >> 48) % COMET_FRAGMENT_CHANCE == 0 && self.spawn_in_hold(Kind::SuspiciousCrate, ICE)
        {
            placed += 1;
        }
        if placed > 0 {
            self.cues.push(Cue::Harvest {
                intensity: placed as f32 / 4.0,
            });
        }
    }

    /// The offering at ???: nothing is automatic. The player carries
    /// mysterious crates into the room ??? brings alongside and lays them
    /// on its offer area, and the moment three sit there with a legal 2×2
    /// berth waiting aboard, ??? takes them and leaves one very mysterious
    /// crate. Three offered crates with no berth buzz softly and wait:
    /// nothing is ever half-taken. Checked after every placement while
    /// docked here.
    fn wanderer_retry(&mut self) {
        if self.ship.state != ShipState::Docked(WANDERER) {
            return;
        }
        let Some(room) = self.trade_room() else {
            return;
        };
        let mut offered: Vec<u32> = self
            .proposal(room)
            .into_iter()
            .filter(|id| {
                self.pieces
                    .iter()
                    .any(|piece| piece.id == *id && piece.kind == Kind::MysteriousCrate)
            })
            .collect();
        if (offered.len() as u32) < WANDERER_TOLL {
            return;
        }
        offered.truncate(WANDERER_TOLL as usize);
        let Some(spot) = first_fit(
            &self.rooms,
            &self.pieces,
            self.next_piece,
            Kind::VeryMysteriousCrate,
        ) else {
            self.cues.push(Cue::Reject { hard: false });
            return;
        };
        for held in &mut self.held {
            if matches!(held, Some(h) if offered.contains(&h.piece)) {
                *held = None;
            }
        }
        self.pieces.retain(|piece| !offered.contains(&piece.id));
        let look = self.roll(Origin::Station(WANDERER));
        self.pieces.push(Piece::new(
            self.next_piece,
            Kind::VeryMysteriousCrate,
            look,
            spot.hold(),
        ));
        self.next_piece += 1;
        self.cues.push(Cue::Exchange);
    }

    /// The stoker's beat: underway, on the metronome, with nothing
    /// alongside to watch (an open encounter pauses the shovel — which
    /// is also what keeps fresh salvage grabbable), the piece standing on
    /// `Consume` ground (the tile under its centre) that comes first in
    /// the burner room's own row-major order goes into the fire — top
    /// edge, then left edge, then id, so two pieces never tie. Its flammability becomes boost; slag pushes nothing and
    /// merely stops existing. This is a conservation ceremony
    /// (`Cue::Burn`), one of the named doors.
    fn feed_burner(&mut self) {
        if self.tick % STOKE_PERIOD != 0 {
            return;
        }
        let watching = self
            .encounters
            .current
            .as_ref()
            .is_some_and(encounter::Encounter::open);
        if watching {
            return;
        }
        let burner = SHIP;
        let fed = self
            .pieces
            .iter()
            .filter(|piece| {
                matches!(piece.loc, Loc::Hold { room, .. } if room == burner)
                    && self.tile_of(piece) == Some(Tile::Consume)
            })
            .filter_map(|piece| Some((self.top_left(piece)?, piece.id, piece.kind)))
            .min_by_key(|&(corner, id, _)| (corner, id));
        let Some((_, id, kind)) = fed else { return };
        self.pieces.retain(|piece| piece.id != id);
        self.marks.retain(|other| *other != id);
        for held in &mut self.held {
            if matches!(held, Some(h) if h.piece == id) {
                *held = None;
            }
        }
        self.stoke += u64::from(kind.flammable()) * STOKE_PER_FLAM;
        self.cues.push(Cue::Burn {
            intensity: f32::from(kind.flammable()) / 3.0,
        });
    }

    /// The fluff arithmetic: while traveling, each breeding window one
    /// berthed fluff (lowest id — the eldest) buds a copy one whole cell
    /// over in the same room — left, right, up, down on its sheet, at the
    /// turn the game gives a body there, the first of those that stands
    /// clear and the first the arbiter accepts when none does
    /// ([`cargo::tidy`]) — up to the mercy cap. Deterministic from the
    /// window number, stateless, and honestly a little unnerving.
    fn breed_fluffs(&mut self) {
        if self.tick % FLUFF_WINDOW
            != splitmix(self.seed ^ SALT_FLUFF, self.tick / FLUFF_WINDOW) % FLUFF_WINDOW
        {
            return;
        }
        let fluffs: Vec<(u32, RoomId, u16, u16)> = self
            .pieces
            .iter()
            .filter_map(|piece| match piece.loc {
                Loc::Hold { room, x, y, .. } if piece.kind == Kind::Fluff => {
                    Some((piece.id, room, x, y))
                }
                _ => None,
            })
            .collect();
        if fluffs.is_empty() || fluffs.len() >= FLUFF_CAP {
            return;
        }
        let &(eldest, room, x, y) = fluffs.iter().min_by_key(|&&(id, _, _, _)| id).unwrap();
        let neighbours = [
            (x.wrapping_sub(cargo::FINE), y),
            (x + cargo::FINE, y),
            (x, y.wrapping_sub(cargo::FINE)),
            (x, y + cargo::FINE),
        ];
        let Some(host) = self.rooms.net(room) else {
            return;
        };
        let buds = neighbours.into_iter().filter_map(|(nx, ny)| {
            let surf = Foot::of(host, Kind::Fluff, nx, ny, Turn::ZERO)?.chart(host)?;
            Some(
                Spot {
                    room,
                    x: nx,
                    y: ny,
                    turn: cargo::default_turn(host, Kind::Fluff, surf, (nx, ny)),
                }
                .hold(),
            )
        });
        let Some(loc) = cargo::tidy(
            &self.rooms,
            &self.pieces,
            self.next_piece,
            Kind::Fluff,
            buds,
        ) else {
            return;
        };
        // A bud takes after its parent: a casino fluff buds casino fluff.
        let origin = self
            .pieces
            .iter()
            .find(|piece| piece.id == eldest)
            .map_or(Origin::Yard, |piece| piece.look.origin);
        let look = self.roll(origin);
        self.pieces
            .push(Piece::new(self.next_piece, Kind::Fluff, look, loc));
        self.next_piece += 1;
        self.cues.push(Cue::FluffBirth);
    }

    /// Set a fresh `kind` down aboard where the game would choose
    /// ([`first_fit`]), if anywhere. Free cargo only: a room's own goods
    /// arrive through [`Sim::stock_in`].
    fn spawn_in_hold(&mut self, kind: Kind, origin: Origin) -> bool {
        let Some(spot) = first_fit(&self.rooms, &self.pieces, self.next_piece, kind) else {
            return false;
        };
        let look = self.roll(origin);
        self.pieces
            .push(Piece::new(self.next_piece, kind, look, spot.hold()));
        self.next_piece += 1;
        true
    }

    /// The hangar steal: any suspicious crate aboard is seized the moment
    /// the ship docks at the Guild — in front of the usual trading — and
    /// counted on the delivery tally with a [`Cue::Delivered`]. The
    /// singleton rule caps this at one crate per docking, and a crate held
    /// mid-carry drops first: it is dock time.
    fn steal_crate(&mut self) {
        let Some(index) = self.pieces.iter().position(|piece| {
            matches!(piece.kind.tag(), Some(Tag::Suspicious))
                && matches!(piece.loc, Loc::Hold { room, .. } if self.rooms.riding(room))
        }) else {
            return;
        };
        let id = self.pieces[index].id;
        let worth = if self.pieces[index].kind == Kind::VeryMysteriousCrate {
            // Whatever it is, the hangar counts it four times. Nobody
            // explains the arithmetic.
            4
        } else {
            1
        };
        for held in &mut self.held {
            if matches!(held, Some(held) if held.piece == id) {
                *held = None;
            }
        }
        self.pieces.remove(index);
        self.deliveries += worth;
        self.cues.push(Cue::Delivered);
        if self.deliveries >= PARADE_AT && self.parade_at.is_none() {
            // The counter fills; whatever was being counted, it is enough.
            // The hangar opens and the Grand Parade crosses the sky.
            self.parade_at = Some(self.tick);
            self.cues.push(Cue::ParadeStart);
        }
    }
}

/// **The drop's wall snap, one axis**: a box of half-width `half` centred
/// on `mid`, slid flush onto the chart edge `near` or `far` when it lies
/// within an eighth of a cell of it (`cargo::FINE / 8`, inclusive), or
/// left where it is. The nearer edge wins, and a tie goes to the lower
/// coordinate, so the answer never depends on anything but the numbers.
///
/// It is the only snap a drop makes. The edge it reads is the box round
/// the footprint, because that is the box the clamp already holds inside
/// the chart: a footprint turned off square slides until its outermost
/// corner meets the wall, which is what flush means for a turned body.
const fn snap(mid: i32, half: i32, near: i32, far: i32) -> i32 {
    let reach = cargo::FINE as i32 / 8;
    let to_near = (mid - half - near).abs();
    let to_far = (far - mid - half).abs();
    if to_near <= reach && to_near <= to_far {
        near + half
    } else if to_far <= reach {
        far - half
    } else {
        mid
    }
}

/// Whether a press landed on one of the console icons the frontend already
/// translates into toggles; the sim stays quiet about those.
const fn icon_press(p: Vec2) -> bool {
    layout::PAUSE_BTN.contains(p) || layout::WARP_BTN.contains(p) || layout::SPEAKER.contains(p)
}

/// Shared test helpers: places aboard and alongside, named by what they
/// are rather than by sheet coordinates, so a ship that is re-laid moves
/// none of the tests that stand in it.
#[cfg(test)]
pub(crate) mod testkit {
    use super::{Net, Plane, RoomId, Sim, Surf, Tile, Vec2, Verb, layout};

    /// The ship's well deck: its floor chart eight across and twelve deep.
    pub fn well() -> Surf {
        let net = super::hosts::ship();
        net.surfs()
            .find(|surf| {
                let (_, _, w, h) = net.chart_rect(*surf);
                surf.plane == Plane::Floor && (w, h) == (8, 12)
            })
            .expect("the ship has a well")
    }

    /// Well deck cell `(i, j)`, as a sheet cell of the ship.
    pub fn deck(i: u8, j: u8) -> (u8, u8) {
        let (x, y, _, _) = super::hosts::ship().chart_rect(well());
        (x + i, y + j)
    }

    /// The middle of sheet cell `(x, y)` of slot `room`, in the world.
    pub fn cell_point(room: RoomId, (x, y): (u8, u8)) -> Vec2 {
        centre(layout::cell_rect(room, x, y))
    }

    /// The middle of a logical rect.
    pub fn centre(rect: layout::Rect) -> Vec2 {
        Vec2::new(rect.w.mul_add(0.5, rect.x), rect.h.mul_add(0.5, rect.y))
    }

    /// Every DECK cell of `net` painted `class`, in the sheet's row-major
    /// order — where standing cargo goes.
    pub fn floor_tiles(net: &Net, class: Tile) -> Vec<(u8, u8)> {
        net.cells()
            .filter(|&(x, y, tile)| {
                tile == class
                    && net
                        .surface_of(x, y)
                        .is_some_and(|surf| surf.plane == Plane::Floor)
            })
            .map(|(x, y, _)| (x, y))
            .collect()
    }

    /// The middle of the `n`th deck cell of `room` painted `class`.
    pub fn tile_point(sim: &Sim, room: RoomId, class: Tile, n: usize) -> Vec2 {
        let net = sim.rooms().net(room).expect("something is docked there");
        cell_point(room, floor_tiles(net, class)[n])
    }

    /// The middle of `room`'s first fixture with `verb`.
    pub fn fixture_point(sim: &Sim, room: RoomId, verb: Verb) -> Vec2 {
        let net = sim.rooms().net(room).expect("something is docked there");
        let fixture = net.fixture(verb).expect("that space has one");
        cell_point(room, net.fixture_cell(fixture))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cargo::fine;
    use testkit::{deck, well};

    /// Uranus, an outer-ring test destination (the inner ring needs a
    /// transit chit, so generic travel tests chart outward).
    const URANUS: PoiId = 4;

    /// The airlock a market docks at.
    const TRADE: RoomId = PORT;

    /// The ship: what the old tests called the cabin.
    const CABIN: RoomId = SHIP;

    /// Seed for the scripted odyssey: the Guild's first visit stocks
    /// something, and the first leg meets no encounter (which would
    /// auto-disengage the scripted warp).
    const ODYSSEY_SEED: u64 = 1;

    fn press_at(x: f32, y: f32) -> InputFrame {
        InputFrame {
            pointer: Vec2::new(x, y),
            press: true,
            held: true,
            ..InputFrame::default()
        }
    }

    fn held_at(x: f32, y: f32) -> InputFrame {
        InputFrame {
            pointer: Vec2::new(x, y),
            held: true,
            ..InputFrame::default()
        }
    }

    fn release_at(x: f32, y: f32) -> InputFrame {
        InputFrame {
            pointer: Vec2::new(x, y),
            release: true,
            ..InputFrame::default()
        }
    }

    fn rect_center(rect: layout::Rect) -> Vec2 {
        Vec2::new(rect.w.mul_add(0.5, rect.x), rect.h.mul_add(0.5, rect.y))
    }

    /// The world point at the middle of one space's sheet cell.
    fn cell_center(room: RoomId, (x, y): (u8, u8)) -> Vec2 {
        rect_center(layout::cell_rect(room, x, y))
    }

    /// The ship's own cells, which most tests mean when they say a cell.
    fn cabin(at: (u8, u8)) -> Vec2 {
        cell_center(SHIP, at)
    }

    /// The middle of a cell drawn from anywhere on `room`'s sheet: where
    /// a monkey aims when it aims at a space. Empty slots aim at the ship.
    fn anywhere(rng: &mut fastrand::Rng, room: RoomId) -> Vec2 {
        let net = room::Rooms::new()
            .net(room)
            .unwrap_or_else(|| room::Host::Guild.net().expect("a market"));
        let (cols, rows) = net.grid();
        cell_center(room, (rng.u8(0..cols), rng.u8(0..rows)))
    }

    /// The ship's net.
    fn ship_net() -> &'static Net {
        hosts::ship()
    }

    /// The first chart of `plane` aboard exactly `w` by `h` cells, and its
    /// sheet rect.
    fn chart_of(plane: Plane, w: u8, h: u8) -> (u8, u8, u8, u8) {
        let net = ship_net();
        net.surfs()
            .map(|surf| (surf, net.chart_rect(surf)))
            .find(|(surf, (_, _, cw, ch))| surf.plane == plane && (*cw, *ch) == (w, h))
            .map(|(_, rect)| rect)
            .expect("the ship has such a chart")
    }

    /// The well deck's sheet rect.
    fn well_rect() -> (u8, u8, u8, u8) {
        ship_net().chart_rect(well())
    }

    /// Course `course` of a wall eight long, `along` cells from its
    /// sheet-left end.
    fn aft(along: u8, course: u8) -> (u8, u8) {
        let (x, y, _, h) = chart_of(Plane::Wall, 8, 4);
        (x + along, y + h - 1 - course)
    }

    /// The `n`th cell of the furnace's hopper.
    fn hopper(n: usize) -> (u8, u8) {
        testkit::floor_tiles(ship_net(), Tile::Consume)[n]
    }

    /// Whether `piece` stands on the hopper.
    fn on_fire(sim: &Sim, piece: &Piece) -> bool {
        cargo::berth_tile(&sim.rooms, piece.kind, piece.loc) == Some(Tile::Consume)
    }

    /// The middle of the first piece of `kind` aboard: the yard's starter
    /// goods, set down by the sim's own first fit.
    fn starter(sim: &Sim, kind: Kind) -> Vec2 {
        let piece = sim
            .pieces()
            .iter()
            .find(|piece| piece.kind == kind)
            .expect("a starter good");
        rect_center(layout::piece_rect(sim.rooms(), piece))
    }

    /// **Where to aim to set a piece down at `spot`**: its centre, because
    /// a drop centres the footprint on the pointer.
    fn berth_point(spot: Spot) -> Vec2 {
        fine_point(spot.room, spot.x, spot.y)
    }

    /// **The spot `kind` takes in `room` with its footprint's top-left on
    /// whole cell `(x, y)`**, at the turn the game gives a body there: the
    /// berth the grid would have called "cell `(x, y)`".
    fn cell_spot(sim: &Sim, room: RoomId, kind: Kind, (x, y): (u8, u8)) -> Spot {
        sim.cell_spot(room, kind, x, y)
            .expect("a cell of that room's net")
    }

    /// **Every berth of class `class` in `room` that `kind` may take**, as
    /// a sweep means "every": each whole-cell anchor, and each of the
    /// fixed [`cargo::FRACTIONS`] off it on each axis, at the turn the
    /// game gives a body there, wherever the footprint's centre reads
    /// `class` and the arbiter accepts it on an empty deck. `(y, x)`
    /// order.
    fn berths(sim: &Sim, room: RoomId, kind: Kind, class: Tile) -> Vec<Spot> {
        let host = sim.rooms.net(room).expect("attached");
        let (cols, rows) = host.grid();
        let mut found = Vec::new();
        for y in 0..rows {
            for dy in cargo::FRACTIONS {
                for x in 0..cols {
                    for dx in cargo::FRACTIONS {
                        let Some((x, y, turn)) =
                            cargo::anchored(host, kind, fine(x) + dx, fine(y) + dy)
                        else {
                            continue;
                        };
                        let spot = Spot { room, x, y, turn };
                        if cargo::berth_tile(&sim.rooms, kind, spot.hold()) == Some(class)
                            && placement_legal(&sim.rooms, &sim.pieces, u32::MAX, kind, spot)
                        {
                            found.push(spot);
                        }
                    }
                }
            }
        }
        found
    }

    /// Conjure a piece at `loc` for a test board, id from the sim's own
    /// counter so nothing collides.
    fn inject_at(sim: &mut Sim, kind: Kind, loc: Loc) -> u32 {
        let id = sim.next_piece;
        sim.next_piece += 1;
        sim.pieces.push(Piece {
            id,
            kind,
            look: Look::PLAIN,
            addressee: None,
            rot: 0,
            loc,
        });
        id
    }

    /// Test scaffolding: berth an extra piece in the cabin, its
    /// footprint's top-left on whole cell `(x, y)`.
    fn inject_hold(sim: &mut Sim, kind: Kind, (x, y): (u8, u8)) -> u32 {
        let spot = cell_spot(sim, CABIN, kind, (x, y));
        let id = inject_at(sim, kind, spot.hold());
        assert!(
            placement_legal(&sim.rooms, &sim.pieces, id, kind, spot),
            "test piece berthed illegally at ({x}, {y})"
        );
        id
    }

    /// The facing a frontend sends while `player` carries: the held
    /// piece's own turn, the way the cabin sends it until the player
    /// turns it (`InputFrame::facing`). `Turn(0)` while nothing is held.
    fn facing(sim: &Sim, player: PlayerId) -> Turn {
        sim.held(player)
            .map_or(Turn::ZERO, |held| held.origin.spot().turn)
    }

    /// The lift a frontend sends while `player` carries: the held piece's
    /// own, the way the cabin sends it until the player raises or lowers
    /// it (`InputFrame::lift`). Nought while nothing is held.
    fn lift(sim: &Sim, player: PlayerId) -> u16 {
        sim.held(player).map_or(0, |held| held.origin.lift())
    }

    /// The first seed from `from` up whose first leg goes dark with a
    /// fragment aboard ([`Omen::due`]): the omen is rare by design, so a
    /// test that wants one asks for a leg that has one.
    fn dark_seed(from: u64) -> u64 {
        (from..from + 1000)
            .find(|&seed| Omen::due(seed, 1))
            .expect("some leg goes dark")
    }

    /// A docked sim with the ship emptied — yard junk and starter goods,
    /// standing and laid — so tests can lay exact boards.
    fn cleared(seed: u64) -> Sim {
        let mut sim = Sim::new(seed);
        sim.pieces.retain(|p| p.loc.room() != CABIN);
        sim
    }

    /// Carry as three zero-dt frames: press, mid-carry hold, release,
    /// carried at the piece's own turn and lift.
    fn drag(sim: &mut Sim, from: Vec2, to: Vec2) {
        sim.advance(0.0, &press_at(from.x, from.y));
        assert!(sim.held(0).is_some(), "nothing to lift at {from:?}");
        let (facing, lift) = (facing(sim, 0), lift(sim, 0));
        sim.advance(
            0.0,
            &InputFrame {
                facing,
                lift,
                ..held_at(to.x, to.y)
            },
        );
        sim.advance(
            0.0,
            &InputFrame {
                facing,
                lift,
                ..release_at(to.x, to.y)
            },
        );
    }

    /// The same carry appended to a script instead of played live.
    fn drag_frames(script: &mut Vec<(f32, InputFrame)>, from: Vec2, to: Vec2) {
        script.push((0.0, press_at(from.x, from.y)));
        script.push((0.0, held_at(to.x, to.y)));
        script.push((0.0, release_at(to.x, to.y)));
    }

    /// Play a script, logging every cue in order.
    fn play(sim: &mut Sim, script: &[(f32, InputFrame)]) -> Vec<Cue> {
        let mut log = Vec::new();
        for (dt, input) in script {
            sim.advance(*dt, input);
            log.extend_from_slice(sim.cues());
        }
        log
    }

    /// Advance `n` frames of exactly one tick each with default input.
    fn coast(sim: &mut Sim, n: u64) {
        for _ in 0..n {
            sim.advance(TICK_DT, &InputFrame::default());
        }
    }

    /// The deck cells of a class in the space alongside, in tile order.
    fn tiles(sim: &Sim, room: RoomId, class: Tile) -> Vec<(u8, u8)> {
        testkit::floor_tiles(sim.rooms.net(room).expect("docked"), class)
    }

    /// The world point of the `n`th offer tile of the room alongside.
    fn offer(sim: &Sim, room: RoomId, n: usize) -> Vec2 {
        cell_center(room, tiles(sim, room, Tile::Offer)[n])
    }

    /// The world point of the room's handshake fixture.
    fn handshake(sim: &Sim, room: RoomId) -> Vec2 {
        testkit::fixture_point(sim, room, Verb::Handshake)
    }

    /// Ids of the room's own goods, in tile order.
    fn stock_ids(sim: &Sim, room: RoomId) -> Vec<u32> {
        sim.stock_of(room)
    }

    /// Select `poi` and pull the launch lever; zero-dt frames run no ticks,
    /// so the sim is exactly at departure.
    fn launched_toward(seed: u64, poi: PoiId) -> Sim {
        let mut sim = Sim::new(seed);
        launch(&mut sim, poi);
        sim
    }

    /// Select `poi` on an already-docked sim and pull the lever.
    fn launch(sim: &mut Sim, poi: PoiId) {
        let target = sim.poi_pos(poi);
        sim.advance(0.0, &press_at(target.x, target.y));
        assert_eq!(sim.cues(), [Cue::Select]);
        assert_eq!(sim.ship().selected, Some(poi));
        let lever = rect_center(layout::LAUNCH_LEVER);
        sim.advance(0.0, &press_at(lever.x, lever.y));
        assert!(
            sim.cues().contains(&Cue::Depart),
            "the lever refused: {:?}",
            sim.cues()
        );
        assert!(matches!(sim.ship().state, ShipState::Traveling { .. }));
    }

    fn launched(seed: u64) -> Sim {
        launched_toward(seed, SATURN)
    }

    /// Launch toward `poi` and fast-forward past the arrival.
    fn travel_to(sim: &mut Sim, poi: PoiId) {
        launch(sim, poi);
        let ShipState::Traveling { leg_ticks, .. } = sim.ship().state else {
            unreachable!()
        };
        sim.fast_forward(leg_ticks + 10);
        assert_eq!(sim.ship().state, ShipState::Docked(poi));
    }

    /// The current leg's length in ticks.
    fn leg_of(sim: &Sim) -> u64 {
        let ShipState::Traveling { leg_ticks, .. } = sim.ship().state else {
            panic!("not traveling")
        };
        leg_ticks
    }

    /// How many cues in `log` match `pred`.
    fn count_cues(log: &[Cue], pred: impl Fn(&Cue) -> bool) -> usize {
        log.iter().filter(|cue| pred(cue)).count()
    }

    /// Save `original`, load it, then drive both through the same frames
    /// (with a warp toggle sprinkled in) and demand identical states and
    /// identical re-saves.
    fn assert_save_continues(mut original: Sim, frames: usize) {
        let saved = original.save_string();
        let mut restored = Sim::from_save(&saved).expect("own save must parse");
        for i in 0..frames {
            let input = if i % 977 == 0 {
                InputFrame {
                    toggle_warp: true,
                    ..InputFrame::default()
                }
            } else {
                InputFrame::default()
            };
            original.advance(TICK_DT, &input);
            restored.advance(TICK_DT, &input);
        }
        assert_eq!(original.save_string(), restored.save_string());
        assert_eq!(original.pieces(), restored.pieces());
        assert_eq!(original.barter(), restored.barter());
        assert_eq!(original.ship(), restored.ship());
        assert_eq!(original.tick(), restored.tick());
        assert_eq!(original.light().to_bits(), restored.light().to_bits());
        assert_eq!(original.omen().to_bits(), restored.omen().to_bits());
    }

    #[test]
    fn same_seed_and_inputs_are_bit_identical() {
        let mut a = launched(0xDEAD_BEEF);
        let mut b = launched(0xDEAD_BEEF);
        for _ in 0..120 {
            a.advance(TICK_DT, &InputFrame::default());
            b.advance(TICK_DT, &InputFrame::default());
        }
        assert_eq!(a.save_string(), b.save_string());
    }

    #[test]
    fn different_seeds_diverge() {
        assert_ne!(Sim::new(1).save_string(), Sim::new(2).save_string());
    }

    /// The ship as it leaves the yard: littered from the seed, every
    /// piece legal, and the Guild's market alongside with goods out.
    #[test]
    fn a_new_ship_is_littered_and_the_dock_alongside() {
        let sim = Sim::new(7);
        assert_eq!(sim.ship().state, ShipState::Docked(GUILD));
        assert_eq!(sim.rooms().host(TRADE), Some(Host::Guild));
        assert!(sim.barter().is_some(), "a counterparty means a trade");
        let aboard: Vec<&Piece> = sim
            .pieces()
            .iter()
            .filter(|piece| piece.loc.room() == SHIP)
            .collect();
        assert!(aboard.len() > 30, "only {} pieces of junk", aboard.len());
        for kind in STARTER_GOODS {
            assert!(aboard.iter().any(|piece| piece.kind == kind), "{kind:?}");
        }
        for piece in aboard {
            assert_eq!(
                cargo::berth_check(sim.rooms(), sim.pieces(), piece.id, piece.kind, piece.loc),
                Ok(()),
                "{:?} berthed illegally at {:?}",
                piece.kind,
                piece.loc
            );
        }
        let stock = stock_ids(&sim, TRADE);
        assert!(!stock.is_empty(), "the Guild put nothing out");
        for id in stock {
            let piece = sim.pieces().iter().find(|p| p.id == id).unwrap();
            assert!(!player_owned(sim.rooms(), piece.kind, piece.loc));
        }
        // And the yard is the seed's: another seed, another mess.
        assert_ne!(Sim::new(8).pieces(), sim.pieces());
    }

    /// **A new ship burns lamps under its deckheads**, at every seed.
    #[test]
    fn a_new_ship_burns_a_lamp_overhead() {
        for seed in 0..32 {
            let sim = Sim::new(seed);
            let overhead = sim
                .pieces()
                .iter()
                .filter(|piece| lamp_lit(piece))
                .any(|piece| {
                    cargo::Foot::at(sim.rooms(), piece)
                        .and_then(|(_, foot)| foot.chart(ship_net()))
                        .is_some_and(|surf| surf.plane == Plane::Ceiling)
                });
            assert!(overhead, "seed {seed}: nothing burning overhead");
        }
    }

    #[test]
    fn accumulator_runs_whole_ticks_and_carries_the_remainder() {
        let mut sim = Sim::new(1);
        assert_eq!(sim.advance(TICK_DT / 2.0, &InputFrame::default()), 0);
        assert_eq!(sim.tick(), 0);
        assert_eq!(sim.advance(TICK_DT / 2.0, &InputFrame::default()), 1);
        assert_eq!(sim.tick(), 1);
        assert_eq!(sim.advance(TICK_DT * 3.0, &InputFrame::default()), 3);
        assert_eq!(sim.tick(), 4);
    }

    #[test]
    fn alpha_stays_in_unit_range() {
        let mut sim = Sim::new(2);
        for i in 0..200 {
            sim.advance(
                ((i % 5) as f32).mul_add(0.003, 0.007),
                &InputFrame::default(),
            );
            let alpha = sim.alpha();
            assert!((0.0..1.0).contains(&alpha), "alpha out of range: {alpha}");
        }
    }

    /// How many whole ticks an accumulator of `banked` seconds runs — the
    /// same float arithmetic the sim does, so the expectation cannot drift
    /// from the implementation by one ULP.
    fn whole_ticks(banked: f32) -> u32 {
        let mut acc = banked;
        let mut ticks = 0;
        #[allow(clippy::while_float)]
        while acc >= TICK_DT {
            acc -= TICK_DT;
            ticks += 1;
        }
        ticks
    }

    #[test]
    fn long_frame_dt_is_clamped() {
        let mut sim = Sim::new(3);
        let ticks = sim.advance(10.0, &InputFrame::default());
        assert_eq!(ticks, whole_ticks(MAX_FRAME_DT));
    }

    #[test]
    fn warp_multiplies_time_and_its_clamp() {
        let mut sim = Sim::new(4);
        let warp = InputFrame {
            toggle_warp: true,
            ..InputFrame::default()
        };
        sim.advance(0.0, &warp);
        assert!(sim.is_warp());
        assert_eq!(sim.advance(TICK_DT, &InputFrame::default()), 16);
        let mut sim = Sim::new(4);
        sim.advance(0.0, &warp);
        assert_eq!(
            sim.advance(10.0, &InputFrame::default()),
            whole_ticks(MAX_FRAME_DT * WARP_FACTOR)
        );
    }

    #[test]
    fn pause_freezes_state() {
        let mut sim = launched(5);
        coast(&mut sim, 10);
        let before = sim.save_string();
        let pause = InputFrame {
            toggle_pause: true,
            ..InputFrame::default()
        };
        sim.advance(0.0, &pause);
        for _ in 0..50 {
            sim.advance(TICK_DT, &InputFrame::default());
        }
        assert!(sim.is_paused());
        assert_eq!(
            sim.save_string().replace("paused 1", "paused 0"),
            before.replace("paused 1", "paused 0")
        );
    }

    #[test]
    fn pause_warp_and_reseed_announce_themselves() {
        let mut sim = Sim::new(6);
        let pause = InputFrame {
            toggle_pause: true,
            ..InputFrame::default()
        };
        sim.advance(0.0, &pause);
        assert_eq!(sim.cues(), [Cue::Pause { paused: true }]);
        sim.advance(0.0, &pause);
        assert_eq!(sim.cues(), [Cue::Pause { paused: false }]);
        let warp = InputFrame {
            toggle_warp: true,
            ..InputFrame::default()
        };
        sim.advance(0.0, &warp);
        assert_eq!(sim.cues(), [Cue::Warp { engaged: true }]);
        let reseed = InputFrame {
            reseed: Some(99),
            ..InputFrame::default()
        };
        sim.advance(0.0, &reseed);
        assert_eq!(sim.cues(), [Cue::Reseed]);
        assert_eq!(sim.seed(), 99);
    }

    #[test]
    fn cues_do_not_outlive_the_frame_that_made_them() {
        let mut sim = Sim::new(8);
        let pause = InputFrame {
            toggle_pause: true,
            ..InputFrame::default()
        };
        sim.advance(0.0, &pause);
        assert!(!sim.cues().is_empty(), "the pause press cues nothing");
        sim.advance(0.0, &InputFrame::default());
        assert!(sim.cues().is_empty(), "{:?}", sim.cues());
    }

    #[test]
    fn launch_without_a_destination_soft_rejects() {
        let mut sim = Sim::new(9);
        let lever = rect_center(layout::LAUNCH_LEVER);
        sim.advance(0.0, &press_at(lever.x, lever.y));
        assert_eq!(sim.cues(), [Cue::Reject { hard: false }]);
        assert!(matches!(sim.ship().state, ShipState::Docked(_)));
    }

    #[test]
    fn travel_arrives_and_docks() {
        let mut sim = launched_toward(10, URANUS);
        let leg = leg_of(&sim);
        for _ in 0..leg {
            sim.advance(TICK_DT, &InputFrame::default());
        }
        assert_eq!(sim.ship().state, ShipState::Docked(URANUS));
        assert!(sim.barter().is_some());
        assert_eq!(sim.rooms().role(TRADE), Some(Role::Trade));
    }

    #[test]
    fn drag_places_and_rejects() {
        let mut sim = cleared(11);
        let id = inject_hold(&mut sim, Kind::FineWine, deck(2, 2));
        drag(&mut sim, cabin(deck(2, 2)), cabin(deck(3, 3)));
        let moved = sim.pieces().iter().find(|p| p.id == id).unwrap();
        assert_eq!(
            moved.loc,
            cell_spot(&sim, CABIN, Kind::FineWine, deck(3, 3)).hold()
        );
        // A wall cell refuses floor cargo, and names the mount.
        drag(&mut sim, cabin(deck(3, 3)), cabin(aft(2, 1)));
        assert_eq!(sim.cues(), [Cue::Reject { hard: true }]);
        assert_eq!(sim.last_violation(), Some(Violation::Affix(Mount::Floor)));
    }

    #[test]
    fn save_round_trips() {
        let mut sim = launched(12);
        coast(&mut sim, 90);
        let text = sim.save_string();
        let restored = Sim::from_save(&text).expect("round trip");
        assert_eq!(restored.save_string(), text);
        assert_eq!(restored.pieces(), sim.pieces());
        assert_eq!(restored.rooms(), sim.rooms());
    }

    #[test]
    fn from_save_rejects_garbage() {
        assert_eq!(Sim::from_save("").err(), Some(SaveError::BadMagic));
        assert_eq!(Sim::from_save("nonsense").err(), Some(SaveError::BadMagic));
        assert_eq!(
            Sim::from_save("STV1\nseed 1\n").err(),
            Some(SaveError::UnsupportedVersion)
        );
        let save = Sim::new(13).save_string();
        let broken = save.replacen("seed", "sxxd", 1);
        assert!(matches!(
            Sim::from_save(&broken),
            Err(SaveError::Parse { .. })
        ));
    }

    /// The full scripted voyage: carry two starter pieces into the
    /// Guild's room, mark a good, shake hands, bump into the launch gate
    /// with the answer still on the station's deck, carry it aboard, and
    /// depart for the outer ring under warp.
    fn odyssey_script(sim: &Sim) -> Vec<(f32, InputFrame)> {
        let mut s = Vec::new();
        drag_frames(&mut s, starter(sim, Kind::EWaste), offer(sim, TRADE, 0));
        drag_frames(&mut s, starter(sim, Kind::CablePile), offer(sim, TRADE, 1));
        // Mark the first good on the station's shelf: I want that one.
        let stock = stock_ids(sim, TRADE);
        let marked = sim
            .pieces()
            .iter()
            .find(|p| p.id == stock[0])
            .expect("a stocked good");
        let at = rect_center(layout::piece_rect(sim.rooms(), marked));
        s.push((0.0, press_at(at.x, at.y)));
        for _ in 0..30 {
            s.push((TICK_DT, InputFrame::default()));
        }
        let shake = handshake(sim, TRADE);
        s.push((0.0, press_at(shake.x, shake.y)));
        // Select the destination and pull too early: the answer is still
        // in the station's room, and the gangway law says no.
        let dest = map::poi_pos(URANUS, 30);
        s.push((0.0, press_at(dest.x, dest.y)));
        let lever = rect_center(layout::LAUNCH_LEVER);
        s.push((0.0, press_at(lever.x, lever.y)));
        s
    }

    #[test]
    fn a_scripted_voyage_trades_through_the_room_and_gates_the_launch() {
        let mut sim = Sim::new(ODYSSEY_SEED);
        let script = odyssey_script(&sim);
        let log = play(&mut sim, &script);
        assert_eq!(count_cues(&log, |c| matches!(c, Cue::Mark { on: true })), 1);
        assert_eq!(count_cues(&log, |c| matches!(c, Cue::Accept { .. })), 1);
        // The lever refused: goods of ours still lie in the calling room.
        assert!(matches!(sim.ship().state, ShipState::Docked(GUILD)));
        assert_eq!(sim.launch_gate(), Err(Refusal::Cargo));
        // Carry the answer aboard and the gate opens.
        let ours: Vec<u32> = sim
            .pieces()
            .iter()
            .filter(|p| {
                matches!(p.loc, Loc::Hold { room: TRADE, .. })
                    && player_owned(sim.rooms(), p.kind, p.loc)
            })
            .map(|p| p.id)
            .collect();
        assert!(!ours.is_empty(), "the station answered with nothing");
        for id in ours {
            let piece = *sim.pieces().iter().find(|p| p.id == id).unwrap();
            let from = rect_center(layout::piece_rect(sim.rooms(), &piece));
            let spot = first_fit(sim.rooms(), sim.pieces(), id, piece.kind).expect("room aboard");
            drag(&mut sim, from, berth_point(spot));
        }
        assert_eq!(sim.launch_gate(), Ok(()));
        let lever = rect_center(layout::LAUNCH_LEVER);
        sim.advance(0.0, &press_at(lever.x, lever.y));
        assert!(sim.cues().contains(&Cue::Depart));
        // Cast-off took the station's room with it.
        assert_eq!(sim.rooms().host(TRADE), None);
        assert!(sim.barter().is_none());
    }

    #[test]
    fn save_load_continues_mid_travel() {
        let mut sim = launched(21);
        coast(&mut sim, 300);
        assert_save_continues(sim, 600);
    }

    #[test]
    fn save_load_continues_docked_with_a_proposal_standing() {
        let mut sim = Sim::new(22);
        let to = offer(&sim, TRADE, 0);
        let from = starter(&sim, Kind::EWaste);
        drag(&mut sim, from, to);
        assert_save_continues(sim, 120);
    }

    #[test]
    fn save_load_continues_mid_omen() {
        let mut sim = cleared(dark_seed(0x00C0_FFEE));
        inject_hold(&mut sim, Kind::SuspiciousCrate, deck(1, 1));
        launch(&mut sim, SATURN);
        let mut fired = false;
        for _ in 0..leg_of(&sim) + 10 {
            sim.advance(TICK_DT, &InputFrame::default());
            if sim.cues().iter().any(|cue| matches!(cue, Cue::OmenStart)) {
                fired = true;
                break;
            }
            if matches!(sim.ship().state, ShipState::Docked(_)) {
                break;
            }
        }
        assert!(fired, "no omen in a whole leg");
        assert_save_continues(sim, 400);
    }

    #[test]
    fn save_load_continues_mid_carry_with_piece_at_origin() {
        let mut sim = cleared(23);
        let id = inject_hold(&mut sim, Kind::FineWine, deck(2, 2));
        let from = cabin(deck(2, 2));
        sim.advance(0.0, &press_at(from.x, from.y));
        assert!(sim.held(0).is_some());
        let restored = Sim::from_save(&sim.save_string()).expect("mid-carry save parses");
        assert!(restored.held(0).is_none(), "a save drops every carry");
        let piece = restored.pieces().iter().find(|p| p.id == id).unwrap();
        assert_eq!(
            piece.loc,
            cell_spot(&sim, CABIN, Kind::FineWine, deck(2, 2)).hold()
        );
    }

    #[test]
    fn fast_forward_matches_stepwise_across_a_dock() {
        let mut stepwise = launched_toward(24, URANUS);
        let mut jumped = stepwise.clone();
        let leg = leg_of(&stepwise);
        for _ in 0..leg + 60 {
            stepwise.advance(TICK_DT, &InputFrame::default());
        }
        let catch = jumped.fast_forward(leg + 60);
        assert!(catch.arrived);
        assert_eq!(stepwise.save_string(), jumped.save_string());
    }

    #[test]
    fn fast_forward_matches_stepwise_across_an_omen_jump() {
        let mut stepwise = cleared(dark_seed(0x0BAD_F00D));
        inject_hold(&mut stepwise, Kind::SuspiciousCrate, deck(1, 1));
        launch(&mut stepwise, SATURN);
        let mut jumped = stepwise.clone();
        let leg = leg_of(&stepwise);
        for _ in 0..leg / 2 {
            stepwise.advance(TICK_DT, &InputFrame::default());
        }
        jumped.fast_forward(leg / 2);
        assert_eq!(stepwise.save_string(), jumped.save_string());
    }

    #[test]
    fn fast_forward_while_paused_stays_put() {
        let mut sim = launched(25);
        let pause = InputFrame {
            toggle_pause: true,
            ..InputFrame::default()
        };
        sim.advance(0.0, &pause);
        let before = sim.save_string();
        let catch = sim.fast_forward(600);
        assert_eq!(catch.ticks, 0);
        assert_eq!(sim.save_string(), before);
    }

    /// **You cannot walk off with a station's windows.** The half-joke,
    /// answered: ownership is a function of tile class (`player_owned`
    /// is "the berth's tile is not `Stock`"), so the question is whether
    /// anything a station keeps ever stands on a tile that is not
    /// `Stock`. Three clauses close it, and this pins all three:
    ///
    /// 1. **A station's fittings are not cargo.** Its windows, brass,
    ///    counters and shelves are `cabin::poi::Fitting` decor — meshes
    ///    measured in fractions of the room's own box, with no `Piece`
    ///    anywhere in them and no `Loc` to be berthed at. There is
    ///    nothing to pick up, which is why this test can only speak
    ///    about goods.
    /// 2. **A room's own goods only ever land on `Stock`.** The one
    ///    function that berths them is `stock_in`, and it asks for that
    ///    class by name. Everything else the sim ever puts down in a
    ///    calling room has already crossed to the player by a
    ///    resolution — a handshake's pile, the parlor's winnings — and
    ///    is meant to be carried home.
    /// 3. **A press on stock marks; it never lifts.** The handle rule
    ///    reserves the body-click for function, and on a room's own
    ///    goods that function is *I want that one*.
    ///
    /// So the joke is safe, and the mechanism that keeps it safe is one
    /// predicate rather than a list of exceptions. Nothing here invents
    /// a guard; it only refuses to let the three clauses drift apart.
    #[test]
    fn a_stations_goods_are_never_the_players_to_carry() {
        let mut swept = 0;
        for seed in 0..40_u64 {
            let mut sim = Sim::new(seed);
            let callers: Vec<(RoomId, Host)> = [PORT, STARBOARD]
                .into_iter()
                .filter_map(|id| sim.rooms().host(id).map(|host| (id, host)))
                .collect();
            for (id, room) in callers {
                let goods: Vec<(u32, Kind, Loc)> = sim
                    .pieces
                    .iter()
                    .filter(|piece| matches!(piece.loc, Loc::Hold { room: at, .. } if at == id))
                    .map(|piece| (piece.id, piece.kind, piece.loc))
                    .collect();
                for (piece, kind, loc) in goods {
                    // Clause two: a freshly opened room holds only its
                    // own goods, and they are all on `Stock`.
                    assert_eq!(
                        cargo::berth_tile(&sim.rooms, kind, loc),
                        Some(Tile::Stock),
                        "{room:?} put a good of its own on a tile the player owns"
                    );
                    assert!(
                        !player_owned(&sim.rooms, kind, loc),
                        "{room:?}'s goods at {loc:?} read as the player's"
                    );
                    // The cell under its centre, which its footprint
                    // covers.
                    let (x, y) = sim
                        .pieces
                        .iter()
                        .find(|p| p.id == piece)
                        .and_then(|p| Foot::at(&sim.rooms, p))
                        .expect("on the net")
                        .1
                        .centre_cell();
                    // Clause three: pressing it marks, and marking is
                    // not carrying.
                    sim.advance(
                        0.0,
                        &press_at(cell_center(id, (x, y)).x, cell_center(id, (x, y)).y),
                    );
                    assert!(
                        sim.held(0).is_none(),
                        "{room:?}'s goods at ({x}, {y}) came away in the hand"
                    );
                    assert!(sim.marks().contains(&piece), "the press did not even mark");
                    // And a shift-press does not smuggle it out either.
                    let at = cell_center(id, (x, y));
                    sim.advance(
                        0.0,
                        &InputFrame {
                            pointer: at,
                            press: true,
                            held: true,
                            shift: true,
                            ..InputFrame::default()
                        },
                    );
                    assert!(
                        matches!(
                            sim.pieces.iter().find(|p| p.id == piece).map(|p| p.loc),
                            Some(Loc::Hold { room: at, .. }) if at == id
                        ),
                        "{room:?}'s goods quick-moved out of the room"
                    );
                    swept += 1;
                }
            }
        }
        assert!(swept > 60, "only {swept} of a room's own goods were seen");
        // The converse, so the predicate cannot be quietly widened: a
        // `Stock` tile is the ONLY thing that makes a berth not yours.
        let sim = Sim::new(7);
        for (id, _) in sim.rooms().iter() {
            let (cols, rows) = sim.rooms.net(id).expect("attached").grid();
            for y in 0..rows {
                for x in 0..cols {
                    let loc = Loc::Hold {
                        room: id,
                        x: fine(x) + FINE / 2,
                        y: fine(y) + FINE / 2,
                        turn: Turn::ZERO,
                        lift: 0,
                    };
                    assert_eq!(
                        player_owned(&sim.rooms, Kind::FineWine, loc),
                        sim.rooms.tile(id, x, y) != Some(Tile::Stock),
                        "ownership at room {id} ({x}, {y}) stopped being tile class"
                    );
                }
            }
        }
    }

    // ---- The new barter: six beats ----

    #[test]
    fn the_room_answers_a_proposal_with_goods_and_the_handshake_commits() {
        let mut sim = Sim::new(31);
        let before: Vec<u32> = stock_ids(&sim, TRADE);
        assert!(!before.is_empty(), "the trade room stocks nothing");
        // Nothing proposed: the handshake has nothing to commit.
        let shake = handshake(&sim, TRADE);
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert_eq!(sim.cues(), [Cue::Refuse]);
        assert!(sim.composed().is_empty(), "an empty proposal buys nothing");

        // Propose the pearls: the room composes an answer out of stock.
        let to = offer(&sim, TRADE, 0);
        let from = starter(&sim, Kind::CablePile);
        drag(&mut sim, from, to);
        let composed = sim.composed();
        assert!(!composed.is_empty(), "a rich proposal must buy something");
        for id in &composed {
            assert!(before.contains(id), "the room offered someone else's goods");
        }
        // Strike the deal: what we proposed is the room's now, what it
        // composed is on its deck and ours to carry.
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert!(matches!(sim.cues().first(), Some(Cue::Accept { .. })));
        assert!(sim.marks().is_empty(), "marks clear on resolution");
        for id in composed {
            let piece = sim.pieces().iter().find(|p| p.id == id).unwrap();
            assert!(
                player_owned(sim.rooms(), piece.kind, piece.loc),
                "the answer must cross to the player"
            );
        }
        assert!(sim.proposal(TRADE).is_empty(), "the offer area is clear");
    }

    #[test]
    fn a_mark_steers_the_offer_and_toggles_off_again() {
        // A shelf without post on it: a parcel asks more than a cable pile
        // pays, and this test is about the mark, not the price.
        let mut sim = (32..96)
            .map(Sim::new)
            .find(|sim| {
                stock_ids(sim, TRADE)
                    .iter()
                    .all(|id| sim.pieces().iter().all(|p| p.id != *id || !p.kind.mail()))
            })
            .expect("some shelf has no mail");
        let to = offer(&sim, TRADE, 0);
        let from = starter(&sim, Kind::CablePile);
        drag(&mut sim, from, to);
        let stock = stock_ids(&sim, TRADE);
        assert!(stock.len() >= 2, "this test wants a choice");
        let last = *stock.last().unwrap();
        let piece = *sim.pieces().iter().find(|p| p.id == last).unwrap();
        let at = rect_center(layout::piece_rect(sim.rooms(), &piece));
        sim.advance(0.0, &press_at(at.x, at.y));
        assert_eq!(sim.cues(), [Cue::Mark { on: true }]);
        assert_eq!(sim.marks(), [last]);
        assert!(
            sim.composed().contains(&last),
            "a marked kind comes first in the composed pile"
        );
        sim.advance(0.0, &press_at(at.x, at.y));
        assert_eq!(sim.cues(), [Cue::Mark { on: false }]);
        assert!(sim.marks().is_empty(), "{:?}", sim.marks());
        // Marking never lifts: the room's goods stay on their tiles.
        assert!(sim.held(0).is_none());
        assert_eq!(stock_ids(&sim, TRADE), stock);
    }

    #[test]
    fn a_rooms_own_goods_never_leave_through_a_drop() {
        let mut sim = Sim::new(33);
        let stock = stock_ids(&sim, TRADE);
        let piece = *sim.pieces().iter().find(|p| p.id == stock[0]).unwrap();
        let at = rect_center(layout::piece_rect(sim.rooms(), &piece));
        sim.advance(0.0, &press_at(at.x, at.y));
        assert!(sim.held(0).is_none(), "stock marks, it does not lift");
        assert_eq!(
            sim.pieces().iter().find(|p| p.id == stock[0]).unwrap().loc,
            piece.loc
        );
    }

    #[test]
    fn the_hermitage_remembers_a_gift_forever() {
        let mut sim = cleared(41);
        inject_hold(&mut sim, Kind::Gemstones, deck(1, 1));
        wait_for(&mut sim, HERMITAGE);
        travel_to(&mut sim, HERMITAGE);
        assert_eq!(sim.karma(), 0);
        // The hermits stock nothing for strangers, so a proposal buys
        // nothing back and the handshake reads as the gift it is.
        let stock = stock_ids(&sim, TRADE);
        assert!(stock.is_empty(), "{stock:?}");
        let piece = *sim
            .pieces()
            .iter()
            .find(|p| p.kind == Kind::Gemstones)
            .unwrap();
        let from = rect_center(layout::piece_rect(sim.rooms(), &piece));
        let to = offer(&sim, TRADE, 0);
        drag(&mut sim, from, to);
        let shake = handshake(&sim, TRADE);
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert!(matches!(sim.cues().first(), Some(Cue::Accept { .. })));
        assert_eq!(sim.karma(), 1, "generosity is remembered");
    }

    #[test]
    fn trading_a_kind_teaches_its_value() {
        let mut sim = cleared(42);
        inject_hold(&mut sim, Kind::Gemstones, deck(1, 1));
        travel_to(&mut sim, SATURN);
        assert!(!sim.kind_familiar(Kind::Gemstones), "Saturn is new turf");
        let piece = *sim
            .pieces()
            .iter()
            .find(|p| p.kind == Kind::Gemstones)
            .unwrap();
        let from = rect_center(layout::piece_rect(sim.rooms(), &piece));
        let to = offer(&sim, TRADE, 0);
        drag(&mut sim, from, to);
        let shake = handshake(&sim, TRADE);
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert!(sim.kind_familiar(Kind::Gemstones));
    }

    // ---- The staging law ----

    /// **Nothing stays on a staging cell.**
    ///
    /// `cargo::staying` asks whether a berth is one the piece would still
    /// hold after a launch, and a staging cell never is — the room it is
    /// in leaves. Stated over every calling kind and every one of its
    /// staging cells, with a real board and the real predicate, so a
    /// kind that grows a class or a class that grows a kind cannot
    /// quietly turn a station's deck into a hold.
    #[test]
    fn nothing_stays_on_a_staging_cell() {
        let mut swept = 0;
        for poi in [SATURN, URANUS] {
            let mut sim = cleared(7);
            travel_to(&mut sim, poi);
            let room = TRADE;
            let kind = sim.rooms().host(room).expect("alongside");
            for spot in berths(&sim, room, Kind::RationBricks, Tile::Staging) {
                let (x, y) = (spot.x, spot.y);
                let id = inject_at(&mut sim, Kind::RationBricks, spot.hold());
                let piece = *sim.pieces().iter().find(|p| p.id == id).unwrap();
                assert!(
                    player_owned(&sim.rooms, piece.kind, piece.loc),
                    "{kind:?} claimed the crate on its staging cell ({x}, {y})"
                );
                assert!(
                    !cargo::staying(&sim.rooms, &piece),
                    "{kind:?} keeps a staying berth at ({x}, {y}), which it leaves with"
                );
                sim.pieces.retain(|p| p.id != id);
                swept += 1;
            }
        }
        assert!(swept > 0, "no staging cell was swept at all");
    }

    /// **Nothing launches while a staging cell holds yours.**
    ///
    /// The gangway law, said at the lever about a station's own deck:
    /// set a crate down anywhere in a room that came alongside and the
    /// ship will not leave without it. Swept over every staging cell a
    /// crate fits, in a real market, because the refusal has to be the
    /// whole class and not the offer area it started as.
    ///
    /// Both halves are asserted: the gate refuses by name, and
    /// [`Sim::detained_cargo`] — the frontend's whole reading of that
    /// refusal — names exactly the piece holding it. A law whose reading
    /// can disagree with it is a law nobody can obey.
    #[test]
    fn nothing_launches_while_a_staging_cell_holds_yours() {
        let mut sim = cleared(19);
        travel_to(&mut sim, SATURN);
        let room = TRADE;
        assert_eq!(sim.launch_gate(), Ok(()), "an empty caller holds nothing");
        assert!(
            sim.detained_cargo().is_empty(),
            "{:?}",
            sim.detained_cargo()
        );
        let mut swept = 0;
        for spot in berths(&sim, room, Kind::RationBricks, Tile::Staging) {
            let (x, y) = (spot.x, spot.y);
            let id = inject_at(&mut sim, Kind::RationBricks, spot.hold());
            assert_eq!(
                sim.launch_gate(),
                Err(Refusal::Cargo),
                "the lever flew with a crate on staging ({x}, {y})"
            );
            assert_eq!(
                sim.detained_cargo(),
                vec![id],
                "the frame does not point at what holds the launch at ({x}, {y})"
            );
            sim.pieces.retain(|p| p.id != id);
            swept += 1;
        }
        assert!(swept > 0, "a market with no staging cell is not a market");
        assert_eq!(
            sim.launch_gate(),
            Ok(()),
            "the deck cleared and it still refuses"
        );
    }

    /// **The refusal names something the player can pick back up.**
    ///
    /// The soft-lock this class could have reintroduced, refused in
    /// advance: a staging cell that took cargo and would not give it
    /// back is a launch refusal nobody can satisfy. Every staging berth
    /// a piece may take is one the same arbiter will lift it out of, and
    /// there is a berth aboard to carry it to — so the sentence "clear
    /// the deck and go" is always a thing the player can actually do.
    #[test]
    fn every_staging_cell_gives_back_what_it_took() {
        let mut swept = 0;
        // Every calling kind the game has, on the ship's own starting
        // board — the loaded cabin, not an empty one, so "there is a
        // berth aboard" is a claim about a real ship.
        for host in [Host::Saturn, Host::Wreck, Host::Parlor, Host::Pump] {
            for kind in [Kind::RationBricks, Kind::FineWine, Kind::WallLamp] {
                let mut sim = Sim::new(23);
                let room = sim
                    .rooms
                    .dock(host)
                    .unwrap_or_else(|| panic!("a {host:?} comes alongside"));
                // Every third berth: the cells are alike, and the sweep is
                // a claim about each kind of cell, not about each cell.
                for spot in berths(&sim, room, kind, Tile::Staging)
                    .into_iter()
                    .step_by(3)
                {
                    let (x, y) = (spot.x, spot.y);
                    let id = inject_at(&mut sim, kind, spot.hold());
                    // Somewhere aboard to carry it to.
                    assert!(
                        first_fit(&sim.rooms, &sim.pieces, id, kind).is_some(),
                        "{host:?}: staging ({x}, {y}) took a {kind:?} the ship has no berth for"
                    );
                    sim.pieces.retain(|p| p.id != id);
                    swept += 1;
                }
            }
        }
        assert!(swept > 0, "nothing was staged anywhere");
    }

    // ---- The gangway law ----

    #[test]
    fn the_launch_gate_reads_bodies_cargo_offers_and_events() {
        let mut sim = Sim::new(51);
        assert_eq!(sim.launch_gate(), Ok(()));
        // A body in the station's room strands that body.
        sim.occupied[0] = TRADE;
        assert_eq!(sim.launch_gate(), Err(Refusal::Aboard));
        sim.occupied[0] = CABIN;
        // A proposal standing on the offer area strands the proposal.
        let to = offer(&sim, TRADE, 0);
        let from = starter(&sim, Kind::EWaste);
        drag(&mut sim, from, to);
        assert_eq!(sim.launch_gate(), Err(Refusal::Cargo));
        // Carrying it back aboard clears both.
        let piece = *sim
            .pieces()
            .iter()
            .find(|p| p.kind == Kind::EWaste)
            .unwrap();
        let from = rect_center(layout::piece_rect(sim.rooms(), &piece));
        drag(&mut sim, from, cabin(deck(0, 0)));
        assert_eq!(sim.launch_gate(), Ok(()));
    }

    #[test]
    fn a_seam_that_could_strand_anything_refuses_to_part() {
        let mut sim = Sim::new(52);
        // The ship never parts.
        assert_eq!(sim.part_check(CABIN), Err(Refusal::Riding));
        // A body in the room refuses.
        sim.occupied[0] = TRADE;
        assert_eq!(sim.part_check(TRADE), Err(Refusal::Aboard));
        sim.occupied[0] = CABIN;
        // Cargo of ours in the room refuses.
        let to = offer(&sim, TRADE, 0);
        let from = starter(&sim, Kind::EWaste);
        drag(&mut sim, from, to);
        assert_eq!(sim.part_check(TRADE), Err(Refusal::Cargo));
        // Take it back and the seam parts, taking the station's goods.
        let piece = *sim
            .pieces()
            .iter()
            .find(|p| p.kind == Kind::EWaste)
            .unwrap();
        let from = rect_center(layout::piece_rect(sim.rooms(), &piece));
        drag(&mut sim, from, cabin(deck(0, 0)));
        assert_eq!(sim.part_check(TRADE), Ok(()));
        let detach = InputFrame {
            detach: Some(TRADE),
            ..InputFrame::default()
        };
        sim.advance(0.0, &detach);
        assert!(sim.cues().contains(&Cue::Parted));
        assert_eq!(sim.rooms().host(TRADE), None);
        assert!(sim.barter().is_none());
        assert!(
            sim.pieces()
                .iter()
                .all(|p| !matches!(p.loc, Loc::Hold { room: TRADE, .. })),
            "the station's goods left with the station"
        );
    }

    /// **The ship refuses to part**, and a refused cast-off loses nothing.
    #[test]
    fn the_ship_refuses_to_part() {
        let mut sim = Sim::new(53);
        let _ = sim.rooms.dock(Host::Wreck);
        assert_eq!(sim.part_check(SHIP), Err(Refusal::Riding));
        assert_ne!(sim.part_check(STARBOARD), Err(Refusal::Riding));
        let count = sim.pieces().len();
        let detach = InputFrame {
            detach: Some(SHIP),
            ..InputFrame::default()
        };
        sim.advance(0.0, &detach);
        assert_eq!(sim.pieces().len(), count, "a refused detach ate something");
        assert!(sim.cues().contains(&Cue::Refit {
            refusal: Refusal::Riding
        }));
        assert!(!sim.cues().contains(&Cue::Parted));
    }

    /// **The starboard latch casts off whatever is alongside**: an
    /// unresolved event blocks the next takeoff, and the latch — a fixture
    /// of the ship's own — is the free way out.
    #[test]
    fn the_latch_casts_off_an_event() {
        let mut sim = Sim::new(54);
        assert_eq!(sim.rooms.dock(Host::Pump), Some(STARBOARD));
        assert_eq!(sim.launch_gate(), Err(Refusal::Pending));
        let latch = testkit::fixture_point(&sim, SHIP, Verb::Latch);
        sim.advance(0.0, &press_at(latch.x, latch.y));
        assert!(sim.cues().contains(&Cue::Parted), "{:?}", sim.cues());
        assert_eq!(sim.rooms().host(STARBOARD), None);
        assert_eq!(sim.launch_gate(), Ok(()));
        // With nothing alongside, the latch has nothing to shut.
        sim.advance(0.0, &press_at(latch.x, latch.y));
        assert_eq!(sim.cues(), [Cue::Reject { hard: false }]);
    }

    /// **A toggle is state the crew shares; a press is only a sound.**
    #[test]
    fn toggles_hold_and_presses_ring() {
        let mut sim = Sim::new(55);
        assert_eq!(sim.rooms.dock(Host::Pump), Some(STARBOARD));
        let net = sim.rooms().net(STARBOARD).expect("docked");
        let toggle = net
            .fixtures
            .iter()
            .find_map(|f| match f.verb {
                Verb::Toggle(bit) => Some(bit),
                _ => None,
            })
            .expect("the pump has a toggle");
        let at = testkit::fixture_point(&sim, STARBOARD, Verb::Toggle(toggle));
        assert!(!sim.switch(STARBOARD, toggle));
        sim.advance(0.0, &press_at(at.x, at.y));
        assert!(sim.switch(STARBOARD, toggle));
        assert_eq!(
            sim.cues(),
            [Cue::Switch {
                room: STARBOARD,
                bit: toggle,
                on: true
            }]
        );
        let saved = Sim::from_save(&sim.save_string()).expect("parses");
        assert!(saved.switch(STARBOARD, toggle), "the switch rides the save");
        let press = testkit::fixture_point(&sim, STARBOARD, Verb::Press(0));
        sim.advance(0.0, &press_at(press.x, press.y));
        assert_eq!(
            sim.cues(),
            [Cue::Press {
                room: STARBOARD,
                n: 0
            }]
        );
    }

    // ---- Conservation ----

    /// The named doors a piece may leave by. Everything else is theft.
    fn conservation_door(cue: Cue) -> bool {
        matches!(
            cue,
            Cue::Accept { .. }
                | Cue::Burn { .. }
                | Cue::Delivered
                | Cue::Exchange
                | Cue::Parted
                | Cue::Harvest { .. }
                | Cue::FluffBirth
                | Cue::CasinoWin
                | Cue::Arrive
                | Cue::Depart
                | Cue::Reseed
        )
    }

    /// Random input, including carries that cross a doorway, never loses
    /// a piece except through one of the named ceremonies. The interesting
    /// interleaving now is a carry that crosses a seam.
    #[test]
    fn no_input_stream_loses_cargo_without_a_ceremony() {
        let mut rng = fastrand::Rng::with_seed(0x5EA1);
        for run in 0..24 {
            let mut sim = Sim::new(run);
            let mut count = sim.pieces().len();
            for _ in 0..900 {
                // Aim mostly at the rooms' own lanes, so carries really do
                // cross seams instead of flapping at empty world.
                let target = match rng.u8(..6) {
                    0 => rect_center(layout::LAUNCH_LEVER),
                    1 => anywhere(&mut rng, CABIN),
                    2 => cabin(hopper(rng.usize(..8))),
                    3 => anywhere(&mut rng, TRADE),
                    4 => Vec2::new(rng.f32() * 800.0, rng.f32() * 600.0),
                    _ => {
                        let pieces = sim.pieces();
                        if pieces.is_empty() {
                            cabin(deck(2, 2))
                        } else {
                            let piece = pieces[rng.usize(..pieces.len())];
                            rect_center(layout::piece_rect(sim.rooms(), &piece))
                        }
                    }
                };
                // Now and then an aim, at any piece aboard or alongside —
                // under the pointer or not — or at nothing at all.
                let aim = (rng.u8(..3) == 0).then(|| {
                    let pieces = sim.pieces();
                    pieces
                        .get(rng.usize(..=pieces.len()))
                        .map_or(u32::MAX, |p| p.id)
                });
                let input = InputFrame {
                    pointer: target,
                    press: rng.bool(),
                    held: rng.bool(),
                    release: rng.bool(),
                    shift: rng.u8(..8) == 0,
                    aim,
                    // Now and then a carry turned and lifted, to past any
                    // cap: a lift moves nothing out of anybody's hands.
                    facing: Turn(rng.u16(..)),
                    lift: if rng.u8(..4) == 0 { rng.u16(..) } else { 0 },
                    detach: (rng.u8(..64) == 0).then(|| rng.u8(..4)),
                    ..InputFrame::default()
                };
                sim.advance(TICK_DT, &input);
                let door = sim.cues().iter().copied().any(conservation_door);
                let now = sim.pieces().len();
                assert!(
                    now >= count || door,
                    "a piece vanished with no ceremony: {:?}",
                    sim.cues()
                );
                count = now;
            }
        }
    }

    /// The same, in lockstep, with six crew grabbing at once.
    #[test]
    fn no_crew_input_stream_loses_cargo_without_a_ceremony() {
        let mut rng = fastrand::Rng::with_seed(0xC5EA);
        for run in 0..8 {
            let mut sim = Sim::new(run);
            let mut count = sim.pieces().len();
            for _ in 0..500 {
                let mut frames = [InputFrame::default(); MAX_CREW];
                for frame in &mut frames {
                    let target = match rng.u8(..4) {
                        0 => anywhere(&mut rng, CABIN),
                        1 => cabin(hopper(rng.usize(..8))),
                        2 => anywhere(&mut rng, TRADE),
                        _ => {
                            let pieces = sim.pieces();
                            let piece = pieces[rng.usize(..pieces.len())];
                            rect_center(layout::piece_rect(sim.rooms(), &piece))
                        }
                    };
                    let aim = (rng.u8(..3) == 0).then(|| {
                        let pieces = sim.pieces();
                        pieces[rng.usize(..pieces.len())].id
                    });
                    *frame = InputFrame {
                        pointer: target,
                        press: rng.bool(),
                        held: rng.bool(),
                        release: rng.bool(),
                        aim,
                        ..InputFrame::default()
                    };
                }
                sim.crew_tick(&frames);
                let door = sim.cues().iter().copied().any(conservation_door);
                let now = sim.pieces().len();
                assert!(now >= count || door, "a piece vanished in the crowd");
                count = now;
            }
        }
    }

    // ---- Cabinets and dressings ----

    /// **A crate set down in a couch stands in it**, and either one comes
    /// back out from the very same point (docs/BAY.md, "Cargo stops
    /// colliding"): the drop lands the vial on the couch's own ground with
    /// no complaint, the point-pick hands back the smaller piece, an aim
    /// at the couch lifts the couch instead, and an aim at a piece the
    /// pointer is not on changes nothing.
    #[test]
    fn a_crate_set_in_furniture_stands_there_and_either_lifts() {
        let mut sim = cleared(61);
        let couch = inject_hold(&mut sim, Kind::Couch, deck(2, 2));
        let vial = inject_hold(&mut sim, Kind::FineWine, deck(0, 0));
        let inside = cabin(deck(2, 2));
        drag(&mut sim, cabin(deck(0, 0)), inside);
        assert_eq!(sim.cues(), [Cue::Place], "a crate in a couch is a berth");
        let ground = |id: u32| {
            let piece = sim.pieces().iter().find(|p| p.id == id).copied().unwrap();
            Foot::at(sim.rooms(), &piece)
                .expect("standing in the cabin")
                .1
        };
        assert!(ground(vial).overlaps(ground(couch)));
        let homeward = || release_at(-1000.0, -1000.0);
        let lifted = |sim: &Sim| sim.held(0).map(|held| held.piece);
        // Unaimed, the smaller piece answers.
        sim.advance(0.0, &press_at(inside.x, inside.y));
        assert_eq!(lifted(&sim), Some(vial));
        sim.advance(0.0, &homeward());
        // Aimed at the couch, the same point lifts the couch.
        let aimed = |at: Vec2, id: u32| InputFrame {
            aim: Some(id),
            ..press_at(at.x, at.y)
        };
        sim.advance(0.0, &aimed(inside, couch));
        assert_eq!(lifted(&sim), Some(couch));
        sim.advance(0.0, &homeward());
        // The couch's other cell has no vial on it, so an aim at the vial
        // there is an aim at nothing, and the couch answers.
        let beside = cabin(deck(3, 2));
        sim.advance(0.0, &aimed(beside, vial));
        assert_eq!(lifted(&sim), Some(couch));
        sim.advance(0.0, &homeward());
        // A shift-press takes its aim the same way: the couch goes out to
        // the dock's offer area, and the vial stays where it was set.
        let vial_at = sim.pieces().iter().find(|p| p.id == vial).unwrap().loc;
        sim.advance(
            0.0,
            &InputFrame {
                shift: true,
                ..aimed(inside, couch)
            },
        );
        assert_eq!(lifted(&sim), None, "a quick-move lifts nothing");
        let moved = sim.pieces().iter().find(|p| p.id == couch).unwrap().loc;
        assert!(!sim.rooms().riding(moved.room()), "the couch is on offer");
        assert_eq!(
            sim.pieces().iter().find(|p| p.id == vial).unwrap().loc,
            vial_at
        );
    }

    #[test]
    fn dressings_lie_under_cargo_and_lift_out_from_under_it() {
        let mut sim = cleared(62);
        let laid = cell_spot(&sim, CABIN, Kind::Rug, deck(1, 4)).laid();
        let rug = inject_at(&mut sim, Kind::Rug, laid);
        let couch = inject_hold(&mut sim, Kind::Couch, deck(1, 4));
        let standing = sim.pieces().iter().find(|p| p.id == couch).unwrap().loc;
        // Unaimed, the couch standing on the rug takes the press.
        let at = cabin(deck(1, 4));
        sim.advance(0.0, &press_at(at.x, at.y));
        assert_eq!(
            sim.held(0).map(|held| held.piece),
            Some(couch),
            "the couch lifts, not the rug"
        );
        sim.advance(0.0, &release_at(-1000.0, -1000.0));
        // Aimed at the rug, the rug comes out from under the couch:
        // nothing pins it.
        sim.advance(
            0.0,
            &InputFrame {
                aim: Some(rug),
                ..press_at(at.x, at.y)
            },
        );
        assert_eq!(sim.held(0).map(|held| held.piece), Some(rug));
        // Carried at its own turn, the rug lies down at it: the game would
        // turn a body by the front seam half round, and a drop never does.
        let to = Spot {
            turn: Turn::ZERO,
            ..cell_spot(&sim, CABIN, Kind::Rug, deck(1, 6))
        };
        let point = berth_point(to);
        sim.advance(0.0, &release_at(point.x, point.y));
        assert_eq!(
            sim.pieces().iter().find(|p| p.id == rug).unwrap().loc,
            to.laid()
        );
        assert_eq!(
            sim.pieces().iter().find(|p| p.id == couch).unwrap().loc,
            standing,
            "the couch stood where it was"
        );
    }

    // ---- The burner room ----

    #[test]
    fn the_hopper_is_reversible_and_rides_into_the_fire() {
        let mut sim = cleared(71);
        let fuel = inject_hold(&mut sim, Kind::FineWine, deck(2, 2));
        // Staging is an ordinary carry into an ordinary room.
        drag(&mut sim, cabin(deck(2, 2)), cabin(hopper(0)));
        assert_eq!(
            sim.pieces().iter().find(|p| p.id == fuel).unwrap().loc,
            cell_spot(&sim, CABIN, Kind::FineWine, hopper(0)).hold()
        );
        // Snatching it back out is an ordinary carry too.
        drag(&mut sim, cabin(hopper(0)), cabin(deck(2, 2)));
        let piece = *sim.pieces().iter().find(|p| p.id == fuel).unwrap();
        assert!(!on_fire(&sim, &piece));
        // Cast off with it staged and the stoker takes it on the beat.
        drag(&mut sim, cabin(deck(2, 2)), cabin(hopper(0)));
        launch(&mut sim, SATURN);
        let mut burned = false;
        for _ in 0..STOKE_PERIOD * 2 {
            sim.advance(TICK_DT, &InputFrame::default());
            if sim.cues().iter().any(|c| matches!(c, Cue::Burn { .. })) {
                burned = true;
                break;
            }
        }
        assert!(burned, "the stoker never shovelled");
        assert!(sim.pieces().iter().all(|p| p.id != fuel));
        assert!(sim.stoked(), "a burn banks way");
    }

    /// Fuel simply stays staged, and the fire is the only thing that ever
    /// takes it: conservation becomes total, and `Cue::Jettison` — the one
    /// ceremony that still discarded — is gone from the vocabulary.
    #[test]
    fn fuel_waits_in_the_furnace_room_and_only_the_fire_takes_it() {
        let mut sim = cleared(72);
        for (i, cell) in [hopper(0), hopper(2), hopper(4)].into_iter().enumerate() {
            inject_hold(&mut sim, Kind::FineWine, deck(i as u8, 2));
            drag(&mut sim, cabin(deck(i as u8, 2)), cabin(cell));
        }
        launch(&mut sim, SATURN);
        let staged = sim.pieces().len();
        let mut burns = 0;
        for _ in 0..STOKE_PERIOD + 60 {
            sim.advance(TICK_DT, &InputFrame::default());
            burns += count_cues(sim.cues(), |c| matches!(c, Cue::Burn { .. }));
        }
        assert!(burns > 0, "the stoker never shovelled");
        assert_eq!(
            sim.pieces().len(),
            staged - burns,
            "nothing left the ship but through the fire"
        );
        let waiting = sim.pieces().iter().filter(|p| on_fire(&sim, p)).count();
        assert_eq!(waiting, 3 - burns, "unburned fuel waits where it was set");
    }

    #[test]
    fn the_fire_pushes_double_time() {
        let mut sim = cleared(73);
        inject_hold(&mut sim, Kind::Fluff, deck(2, 2));
        drag(&mut sim, cabin(deck(2, 2)), cabin(hopper(0)));
        launch(&mut sim, SATURN);
        for _ in 0..STOKE_PERIOD + 5 {
            sim.advance(TICK_DT, &InputFrame::default());
        }
        assert!(sim.stoke() > 0);
        let ShipState::Traveling { progress, .. } = sim.ship().state else {
            panic!("still traveling")
        };
        assert!(
            progress > STOKE_PERIOD,
            "the fire should have made extra way"
        );
    }

    #[test]
    fn the_humming_crate_refuses_the_fire() {
        let mut sim = cleared(82);
        inject_hold(&mut sim, Kind::SuspiciousCrate, deck(1, 1));
        let from = cabin(deck(1, 1));
        drag(&mut sim, from, cabin(hopper(0)));
        assert_eq!(sim.last_violation(), Some(Violation::Suspicious));
    }

    // ---- Rooms and the encounters that bring them ----

    /// Launch on a leg whose encounter is `kind`, searching seeds.
    fn launched_with_encounter(kind: EncounterKind) -> Sim {
        for seed in 0..4000_u64 {
            let mut sim = cleared(seed);
            launch(&mut sim, SATURN);
            if sim
                .encounter()
                .is_some_and(|enc| enc.kind == kind && enc.end > enc.start + 60)
            {
                return sim;
            }
        }
        panic!("no seed produced a {kind:?}");
    }

    /// Run to the encounter's window and stop just inside it.
    fn into_the_window(sim: &mut Sim) {
        let start = sim.encounter().expect("an encounter").start;
        while !sim.encounter().is_some_and(Encounter::open) {
            sim.advance(TICK_DT, &InputFrame::default());
            assert!(
                matches!(sim.ship().state, ShipState::Traveling { .. }),
                "the leg ended before the window at {start}"
            );
        }
    }

    #[test]
    fn a_derelict_brings_its_hold_alongside_and_salvage_is_a_carry() {
        let mut sim = launched_with_encounter(EncounterKind::Derelict);
        into_the_window(&mut sim);
        let wreck = STARBOARD;
        assert_eq!(
            sim.rooms().host(wreck),
            Some(Host::Wreck),
            "a hold alongside"
        );
        let salvage = stock_ids(&sim, wreck);
        assert!(!salvage.is_empty(), "a derelict with nothing in it");
        // Its post is dead letters: addressed, and found in a wreck.
        let post: Vec<&Piece> = sim
            .pieces()
            .iter()
            .filter(|p| salvage.contains(&p.id) && p.kind.mail())
            .collect();
        assert!(
            !post.is_empty(),
            "a derelict carries one or two dead letters"
        );
        for letter in post {
            assert!(letter.dead_letter(), "{letter:?}");
            assert!(letter.addressee.is_some_and(|to| to <= HERMITAGE));
        }
        // The salvage is the wreck's until claimed.
        for id in &salvage {
            let piece = sim.pieces().iter().find(|p| p.id == *id).unwrap();
            assert!(!player_owned(sim.rooms(), piece.kind, piece.loc));
        }
        // Mark one and work the handshake: it is yours, on the floor.
        let piece = *sim.pieces().iter().find(|p| p.id == salvage[0]).unwrap();
        let at = rect_center(layout::piece_rect(sim.rooms(), &piece));
        sim.advance(0.0, &press_at(at.x, at.y));
        assert_eq!(sim.cues(), [Cue::Mark { on: true }]);
        let shake = handshake(&sim, wreck);
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert!(matches!(sim.cues().first(), Some(Cue::Accept { .. })));
        let claimed = sim.pieces().iter().find(|p| p.id == salvage[0]).unwrap();
        assert!(player_owned(sim.rooms(), claimed.kind, claimed.loc));
        // An unresolved event blocks the next takeoff; shutting the door
        // is free and always available — after the claim comes aboard.
        let spot = first_fit(sim.rooms(), sim.pieces(), salvage[0], claimed.kind).expect("a berth");
        let from = rect_center(layout::piece_rect(sim.rooms(), claimed));
        drag(&mut sim, from, berth_point(spot));
        assert_eq!(sim.part_check(wreck), Ok(()));
    }

    #[test]
    fn the_gas_station_tops_up_exactly_once() {
        let mut sim = launched_with_encounter(EncounterKind::GasStation);
        into_the_window(&mut sim);
        let pump = STARBOARD;
        assert_eq!(sim.rooms().host(pump), Some(Host::Pump), "a pump bay");
        let shake = handshake(&sim, pump);
        let ShipState::Traveling { progress, .. } = sim.ship().state else {
            panic!("traveling")
        };
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert_eq!(sim.cues(), [Cue::GasBoost]);
        let ShipState::Traveling {
            progress: after, ..
        } = sim.ship().state
        else {
            panic!("traveling")
        };
        assert!(after > progress, "the top-up skipped nothing");
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert_eq!(sim.cues(), [Cue::Reject { hard: false }]);
    }

    /// **The pump's vending shelf** (docs/ECONOMY.md, 4.3): snacks and a
    /// drum of oil out, a bag of rubbish into its bins as a trade.
    #[test]
    fn the_pump_shelf_takes_rubbish_for_snacks() {
        let mut sim = launched_with_encounter(EncounterKind::GasStation);
        inject_hold(&mut sim, Kind::TrashBag, deck(1, 1));
        into_the_window(&mut sim);
        let pump = STARBOARD;
        let shelf: Vec<Kind> = stock_ids(&sim, pump)
            .iter()
            .map(|id| sim.pieces().iter().find(|p| p.id == *id).unwrap().kind)
            .collect();
        assert!(!shelf.is_empty(), "an empty vending shelf");
        assert!(
            shelf
                .iter()
                .all(|kind| matches!(kind, Kind::RationBricks | Kind::OilDrum)),
            "{shelf:?}"
        );
        let bag = *sim
            .pieces()
            .iter()
            .find(|p| p.kind == Kind::TrashBag)
            .unwrap();
        let from = rect_center(layout::piece_rect(sim.rooms(), &bag));
        let to = offer(&sim, pump, 0);
        drag(&mut sim, from, to);
        let before = sim.pieces().len();
        let shake = handshake(&sim, pump);
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert!(
            matches!(sim.cues().first(), Some(Cue::Accept { .. })),
            "{:?}",
            sim.cues()
        );
        assert_eq!(sim.pieces().len(), before, "conservation");
        let sold = sim.pieces().iter().find(|p| p.id == bag.id).unwrap();
        assert!(
            !player_owned(sim.rooms(), sold.kind, sold.loc),
            "the bag went into the bins"
        );
        if shelf.contains(&Kind::RationBricks) {
            assert!(
                sim.pieces().iter().any(|p| p.kind == Kind::RationBricks
                    && p.loc.room() == pump
                    && player_owned(sim.rooms(), p.kind, p.loc)),
                "a bag buys a snack"
            );
        }
    }

    #[test]
    fn the_casino_transmutes_losses_and_pays_winners_on_its_own_floor() {
        let mut sim = launched_with_encounter(EncounterKind::Casino);
        inject_hold(&mut sim, Kind::Gemstones, deck(1, 1));
        into_the_window(&mut sim);
        let parlor = STARBOARD;
        assert_eq!(sim.rooms().host(parlor), Some(Host::Parlor), "a parlor");
        let wager = *sim
            .pieces()
            .iter()
            .find(|p| p.kind == Kind::Gemstones)
            .unwrap();
        let from = rect_center(layout::piece_rect(sim.rooms(), &wager));
        let to = offer(&sim, parlor, 0);
        drag(&mut sim, from, to);
        let before = sim.pieces().len();
        let shake = handshake(&sim, parlor);
        sim.advance(0.0, &press_at(shake.x, shake.y));
        let won = sim.cues().contains(&Cue::CasinoWin);
        let lost = sim.cues().contains(&Cue::CasinoLoss);
        assert!(won || lost, "the coin never came down: {:?}", sim.cues());
        if won {
            assert_eq!(sim.pieces().len(), before + 1, "a prize on the house floor");
            assert_eq!(
                sim.pieces().iter().find(|p| p.id == wager.id).unwrap().kind,
                Kind::Gemstones
            );
            // Gems have no casino look, so the prize is the house's own.
            let prize = sim.pieces().last().unwrap();
            assert!(
                matches!(prize.kind, Kind::SlotMachine | Kind::GildedIdol),
                "{prize:?}"
            );
            assert_eq!(prize.look.origin, Origin::Casino);
        } else {
            assert_eq!(sim.pieces().len(), before, "conservation, not destruction");
            assert_eq!(
                sim.pieces().iter().find(|p| p.id == wager.id).unwrap().kind,
                Kind::CasinoChip
            );
        }
    }

    // ---- The rest of the world, unchanged by the rooms ----

    #[test]
    fn each_guild_docking_steals_the_crate_and_counts_it() {
        let mut sim = cleared(91);
        inject_hold(&mut sim, Kind::SuspiciousCrate, deck(1, 1));
        travel_to(&mut sim, SATURN);
        travel_to(&mut sim, GUILD);
        assert_eq!(sim.deliveries(), 1);
        assert!(
            sim.pieces().iter().all(|p| p.kind != Kind::SuspiciousCrate),
            "the hangar took it"
        );
    }

    /// Sit at the dock until `poi` can be charted — the comet has to come
    /// round, and the Hermitage has to light its window.
    fn wait_for(sim: &mut Sim, poi: PoiId) {
        for _ in 0..20_000 {
            if sim.poi_chartable(poi) {
                return;
            }
            sim.fast_forward(30);
        }
        panic!("{poi} never became chartable");
    }

    #[test]
    fn the_comet_hands_over_free_ice_and_no_counterparty() {
        let mut sim = cleared(92);
        wait_for(&mut sim, COMET);
        travel_to(&mut sim, COMET);
        assert!(sim.barter().is_none(), "a comet has no counterparty");
        assert_eq!(sim.rooms().host(TRADE), None);
        assert!(
            sim.pieces().iter().any(|p| p.kind == Kind::CometIce),
            "no ice was chipped"
        );
    }

    #[test]
    fn three_mysterious_crates_summon_and_feed_the_wanderer() {
        let mut sim = cleared(93);
        for (i, cell) in [deck(0, 0), deck(2, 0), deck(4, 0)].into_iter().enumerate() {
            let id = inject_hold(&mut sim, Kind::MysteriousCrate, cell);
            assert_eq!(id as usize, sim.next_piece as usize - 1);
            let _ = i;
        }
        assert_eq!(sim.mysterious_aboard(), WANDERER_TOLL);
        assert!(sim.poi_visible(WANDERER));
        travel_to(&mut sim, WANDERER);
        let room = sim.trade_room().expect("??? brings a room");
        for (i, cell) in [deck(0, 0), deck(2, 0), deck(4, 0)].into_iter().enumerate() {
            let to = offer(&sim, room, i);
            drag(&mut sim, cabin(cell), to);
        }
        assert!(
            sim.pieces()
                .iter()
                .any(|p| p.kind == Kind::VeryMysteriousCrate),
            "??? never took the offering"
        );
        assert_eq!(sim.mysterious_aboard(), 0);
    }

    #[test]
    fn inner_to_inner_courses_need_a_transit_chit() {
        let mut sim = cleared(94);
        travel_to(&mut sim, INNER_RING[0]);
        assert!(sim.inner_ring_locked(INNER_RING[1]));
        inject_hold(&mut sim, Kind::AuthChip, deck(2, 2));
        assert!(!sim.inner_ring_locked(INNER_RING[1]));
    }

    #[test]
    fn fluffs_multiply_in_transit_up_to_the_mercy_cap() {
        let mut sim = cleared(96);
        inject_hold(&mut sim, Kind::Fluff, deck(2, 2));
        launch(&mut sim, SATURN);
        let mut births = 0;
        for _ in 0..FLUFF_WINDOW * 3 {
            sim.advance(TICK_DT, &InputFrame::default());
            births += count_cues(sim.cues(), |c| matches!(c, Cue::FluffBirth));
            if matches!(sim.ship().state, ShipState::Docked(_)) {
                break;
            }
        }
        assert!(births > 0, "nothing bred in three windows");
    }

    #[test]
    fn omen_fires_exactly_once_at_the_derived_tick() {
        let mut sim = cleared(dark_seed(0x00C0_FFEE));
        inject_hold(&mut sim, Kind::SuspiciousCrate, deck(1, 1));
        launch(&mut sim, SATURN);
        let leg = leg_of(&sim);
        let mut starts = 0;
        let mut jumps = 0;
        for _ in 0..leg + 10 {
            sim.advance(TICK_DT, &InputFrame::default());
            starts += count_cues(sim.cues(), |c| matches!(c, Cue::OmenStart));
            jumps += count_cues(sim.cues(), |c| matches!(c, Cue::Jump));
        }
        assert_eq!(starts, 1);
        assert_eq!(jumps, 1);
    }

    /// **The blackout is very occasional** (DESIGN.md, Lore): about one
    /// leg in [`event::OMEN_CHANCE`] with a fragment aboard goes dark, and
    /// a leg that is not due never does, fragment or no.
    #[test]
    fn the_blackout_is_very_occasional() {
        let dark = (0..4000_u64).filter(|&seed| Omen::due(seed, 1)).count();
        let expected = 4000 / event::OMEN_CHANCE as usize;
        assert!(
            dark * 4 > expected * 3 && dark * 4 < expected * 5,
            "{dark}/4000 legs went dark, expected about {expected}"
        );
        let seed = (0x00C0_FFEE..0x00C0_FFEE + 1000)
            .find(|&seed| !Omen::due(seed, 1))
            .expect("some leg stays lit");
        let mut sim = cleared(seed);
        inject_hold(&mut sim, Kind::SuspiciousCrate, deck(1, 1));
        launch(&mut sim, SATURN);
        assert_eq!(sim.omen_at(), None);
        for _ in 0..leg_of(&sim) {
            sim.advance(TICK_DT, &InputFrame::default());
            assert!(
                !sim.cues()
                    .iter()
                    .any(|c| matches!(c, Cue::OmenStart | Cue::Jump))
            );
            assert!(sim.light() >= 1.0, "a lit leg dimmed");
        }
    }

    /// **The blackout goes all the way dark**, swells the hum to full, and
    /// gives the light back as the jump lands.
    #[test]
    fn the_blackout_is_dark_and_the_jump_brings_the_lights_back() {
        let mut sim = cleared(dark_seed(0x00C0_FFEE));
        inject_hold(&mut sim, Kind::SuspiciousCrate, deck(1, 1));
        launch(&mut sim, SATURN);
        let mut darkest = 1.0_f32;
        let mut loudest = 0.0_f32;
        let mut after_jump = None;
        for _ in 0..leg_of(&sim) + 10 {
            sim.advance(TICK_DT, &InputFrame::default());
            if after_jump.is_none() {
                darkest = darkest.min(sim.light());
                loudest = loudest.max(sim.omen());
            }
            if sim.cues().iter().any(|c| matches!(c, Cue::Jump)) {
                after_jump = Some(0_u32);
            } else if let Some(t) = &mut after_jump {
                *t += 1;
                if *t == 60 {
                    break;
                }
            }
        }
        assert!(after_jump.is_some(), "no jump");
        assert!(darkest <= 0.0, "the blackout only dimmed to {darkest}");
        assert!(loudest >= 1.0, "the hum only swelled to {loudest}");
        assert!(sim.light() >= 1.0, "the lights stayed down after the jump");
    }

    #[test]
    fn without_a_crate_the_leg_never_jumps() {
        let mut sim = cleared(0x00C0_FFEE);
        launch(&mut sim, SATURN);
        let leg = leg_of(&sim);
        for _ in 0..leg {
            sim.advance(TICK_DT, &InputFrame::default());
            assert!(!sim.cues().iter().any(|c| matches!(c, Cue::Jump)));
        }
    }

    #[test]
    fn creaks_pepper_travel_and_never_the_dock() {
        let mut sim = Sim::new(97);
        for _ in 0..600 {
            sim.advance(TICK_DT, &InputFrame::default());
            assert!(
                !sim.cues().iter().any(|c| matches!(c, Cue::Creak { .. })),
                "a docked ship creaked"
            );
        }
        let mut sim = launched(97);
        let mut creaks = 0;
        for _ in 0..20_000 {
            sim.advance(TICK_DT, &InputFrame::default());
            creaks += count_cues(sim.cues(), |c| matches!(c, Cue::Creak { .. }));
            if matches!(sim.ship().state, ShipState::Docked(_)) {
                break;
            }
        }
        assert!(creaks > 0, "a whole leg without a creak");
    }

    #[test]
    fn reseed_preserves_pause_and_resets_warp() {
        let mut sim = Sim::new(98);
        let toggles = InputFrame {
            toggle_pause: true,
            toggle_warp: true,
            ..InputFrame::default()
        };
        sim.advance(0.0, &toggles);
        assert!(sim.is_paused() && sim.is_warp());
        sim.advance(
            0.0,
            &InputFrame {
                reseed: Some(1234),
                ..InputFrame::default()
            },
        );
        assert!(sim.is_paused());
        assert!(!sim.is_warp());
        assert_eq!(sim.seed(), 1234);
    }

    #[test]
    fn arrival_disengages_warp() {
        let mut sim = launched(99);
        sim.advance(
            0.0,
            &InputFrame {
                toggle_warp: true,
                ..InputFrame::default()
            },
        );
        let leg = leg_of(&sim);
        sim.fast_forward(leg + 10);
        assert!(!sim.is_warp());
    }

    // ---- Lockstep ----

    fn crew(entries: &[(PlayerId, InputFrame)]) -> CrewFrame {
        let mut frames = [InputFrame::default(); MAX_CREW];
        for &(player, frame) in entries {
            frames[usize::from(player)] = frame;
        }
        frames
    }

    #[test]
    fn crew_tick_equals_advance_for_a_solo_crew() {
        let mut solo = Sim::new(111);
        let mut lockstep = Sim::new(111);
        let script = [
            press_at(cabin(deck(0, 0)).x, cabin(deck(0, 0)).y),
            held_at(cabin(deck(2, 2)).x, cabin(deck(2, 2)).y),
            release_at(cabin(deck(2, 2)).x, cabin(deck(2, 2)).y),
            InputFrame::default(),
        ];
        for input in script {
            solo.advance(TICK_DT, &input);
            lockstep.crew_tick(&crew(&[(0, input)]));
        }
        assert_eq!(solo.save_string(), lockstep.save_string());
    }

    #[test]
    fn same_tick_grab_goes_to_the_lowest_player_in_silence() {
        let mut sim = cleared(112);
        inject_hold(&mut sim, Kind::FineWine, deck(2, 2));
        let at = cabin(deck(2, 2));
        let press = press_at(at.x, at.y);
        sim.crew_tick(&crew(&[(0, press), (3, press)]));
        assert!(sim.held(0).is_some());
        assert!(sim.held(3).is_none());
        assert_eq!(count_cues(sim.cues(), |c| matches!(c, Cue::Pickup)), 1);
    }

    #[test]
    fn crew_schedules_replay_bit_identically() {
        let mut a = Sim::new(113);
        let mut b = Sim::new(113);
        let mut rng = fastrand::Rng::with_seed(0x5CED);
        let mut schedule = Vec::new();
        for _ in 0..300 {
            let mut frames = [InputFrame::default(); MAX_CREW];
            for frame in &mut frames {
                let at = anywhere(&mut rng, CABIN);
                *frame = InputFrame {
                    pointer: at,
                    press: rng.bool(),
                    held: rng.bool(),
                    release: rng.bool(),
                    occupied: rng.u8(..3),
                    aim: (rng.u8(..2) == 0).then(|| rng.u32(..16)),
                    facing: Turn(rng.u16(..)),
                    lift: rng.u16(..1024),
                    ..InputFrame::default()
                };
            }
            schedule.push(frames);
        }
        for frames in &schedule {
            a.crew_tick(frames);
        }
        for frames in &schedule {
            b.crew_tick(frames);
        }
        assert_eq!(a.save_string(), b.save_string());
    }

    #[test]
    fn crew_reseed_last_in_order_wins() {
        let mut sim = Sim::new(114);
        let seeded = |seed| InputFrame {
            reseed: Some(seed),
            ..InputFrame::default()
        };
        sim.crew_tick(&crew(&[(1, seeded(7)), (4, seeded(9))]));
        assert_eq!(sim.seed(), 9);
    }

    // ---- The free drop, and cargo that turns ----

    /// The world point at fine `(x, y)` of `room`'s net.
    fn fine_point(room: RoomId, x: u16, y: u16) -> Vec2 {
        let origin = layout::lane_origin(room);
        let unit = layout::CELL / f32::from(FINE);
        Vec2::new(
            f32::from(x).mul_add(unit, origin.x),
            f32::from(y).mul_add(unit, origin.y),
        )
    }

    /// The verdict a drop preview carries.
    type Verdict = Result<(), Option<Violation>>;

    /// Lift piece `id` by its middle, aim at `to` carrying it at `turn`,
    /// and release there: what the preview said while aiming, and where
    /// the piece stands after.
    fn carry(sim: &mut Sim, id: u32, to: Vec2, turn: Turn) -> (Option<(Loc, Verdict)>, Loc) {
        carry_at(sim, id, to, (turn, 0))
    }

    /// [`carry`], carried at a lift as well as a turn.
    fn carry_at(
        sim: &mut Sim,
        id: u32,
        to: Vec2,
        (turn, lift): (Turn, u16),
    ) -> (Option<(Loc, Verdict)>, Loc) {
        let piece = *sim
            .pieces()
            .iter()
            .find(|p| p.id == id)
            .expect("on the board");
        let from = rect_center(layout::piece_rect(sim.rooms(), &piece));
        sim.advance(0.0, &press_at(from.x, from.y));
        assert_eq!(
            sim.held(0).map(|h| h.piece),
            Some(id),
            "lifted something else"
        );
        let carried = |frame: InputFrame| InputFrame {
            facing: turn,
            lift,
            ..frame
        };
        sim.advance(0.0, &carried(held_at(to.x, to.y)));
        let preview = sim.drop_preview(0, to, turn, lift);
        sim.advance(0.0, &carried(release_at(to.x, to.y)));
        let landed = sim.pieces().iter().find(|p| p.id == id).expect("conserved");
        (preview, landed.loc)
    }

    /// A berth in the cabin centred on fine `(x, y)` at `turn`.
    const fn hold(x: u16, y: u16, turn: Turn) -> Loc {
        Loc::Hold {
            room: CABIN,
            x,
            y,
            turn,
            lift: 0,
        }
    }

    /// One seventh of a turn: nothing about it is square.
    const SEVENTH: Turn = Turn(9362);

    #[test]
    fn a_drop_centres_the_footprint_on_the_pointer() {
        let mut sim = cleared(120);
        let couch = inject_hold(&mut sim, Kind::Couch, deck(1, 2));
        let (fx, fy, _, _) = well_rect();
        // Centred on the pointer, to the unit, three units off the grid
        // and two off the half because the pointer was.
        let to = fine_point(CABIN, fine(fx + 4) + 3, fine(fy + 3) + 130);
        let (preview, landed) = carry(&mut sim, couch, to, Turn::ZERO);
        let want = hold(fine(fx + 4) + 3, fine(fy + 3) + 130, Turn::ZERO);
        assert_eq!(landed, want);
        assert_eq!(preview, Some((want, Ok(()))), "the preview said so first");
    }

    /// **A carried piece lands at the turn it was carried at**, any
    /// turn, and the game's own facing never touches it: a couch set
    /// down a seventh of a turn round stays a seventh round, and one set
    /// down facing a wall it stands against stays facing it.
    #[test]
    fn a_drop_keeps_the_turn_it_was_carried_at() {
        let mut sim = cleared(124);
        let couch = inject_hold(&mut sim, Kind::ProduceCrate, deck(1, 2));
        let (fx, fy, _, fh) = well_rect();
        let to = fine_point(CABIN, fine(fx + 4), fine(fy + 3) + 128);
        let (preview, landed) = carry(&mut sim, couch, to, SEVENTH);
        let want = hold(fine(fx + 4), fine(fy + 3) + 128, SEVENTH);
        assert_eq!(landed, want);
        assert_eq!(preview, Some((want, Ok(()))));
        // Against the front wall the game would turn its back to the
        // wall; the hand that carried it facing the front wins.
        let front = fine(fy + fh) - FINE / 2;
        let (_, landed) = carry(
            &mut sim,
            couch,
            fine_point(CABIN, fine(fx + 4), front),
            Turn::ZERO,
        );
        assert_eq!(landed, hold(fine(fx + 4), front, Turn::ZERO));
        // And carried round a quarter, it stands across the deck: two
        // cells deep and one across, which the preview names the same.
        let to = fine_point(CABIN, fine(fx + 2) + 128, fine(fy + 3));
        let (preview, landed) = carry(&mut sim, couch, to, Turn::QUARTER);
        assert_eq!(
            landed,
            hold(fine(fx + 2) + 128, fine(fy + 3), Turn::QUARTER)
        );
        assert_eq!(preview.map(|(loc, _)| loc), Some(landed));
        let span = Foot::at(
            sim.rooms(),
            sim.pieces().iter().find(|p| p.id == couch).unwrap(),
        )
        .expect("on the deck")
        .1
        .aabb();
        assert_eq!((span.w(), span.h()), (i32::from(FINE), 2 * i32::from(FINE)));
    }

    /// **A carried piece lands at the lift it was carried at, held to the
    /// cap** (docs/BAY.md, "Lift"). A vial raised half a course off the
    /// deck stands there, and the preview said so first. Carried at more
    /// than the room has room for, it stands with its top against the
    /// deckhead, which is the cap and not a unit past it. Lifted again it
    /// carries on from where it stands, and a carry let go of over
    /// nothing goes home at the lift it left.
    #[test]
    fn a_drop_keeps_the_lift_it_was_carried_at_held_to_the_cap() {
        let mut sim = cleared(126);
        let vial = inject_hold(&mut sim, Kind::FineWine, deck(1, 2));
        let (fx, fy, _, _) = well_rect();
        let (x, y) = (fine(fx + 4) + FINE / 2, fine(fy + 3) + FINE / 2);
        let to = fine_point(CABIN, x, y);
        let (preview, landed) = carry_at(&mut sim, vial, to, (Turn::ZERO, FINE / 2));
        let raised = Spot {
            room: CABIN,
            x,
            y,
            turn: Turn::ZERO,
        };
        assert_eq!(landed, raised.lifted(FINE / 2));
        assert_eq!(preview, Some((landed, Ok(()))), "the preview said so first");

        let cap = cargo::lift_cap(ship_net(), Kind::FineWine, well());
        assert_eq!(
            cap,
            u16::from(ship_net().section(well()) - 1) * FINE,
            "a vial a cell tall stands its reach less one up at most"
        );
        let (preview, landed) = carry_at(&mut sim, vial, to, (Turn::ZERO, u16::MAX));
        assert_eq!(
            landed,
            raised.lifted(cap),
            "the drop let a vial through the deckhead"
        );
        assert_eq!(preview.map(|(loc, _)| loc), Some(landed));

        let from = rect_center(layout::piece_rect(
            sim.rooms(),
            sim.pieces().iter().find(|p| p.id == vial).expect("aboard"),
        ));
        sim.advance(0.0, &press_at(from.x, from.y));
        assert_eq!(
            sim.held(0).map(|held| held.origin),
            Some(landed),
            "lifted again, the carry forgot where it stood"
        );
        sim.advance(0.0, &release_at(-1000.0, -1000.0));
        assert!(sim.held(0).is_none());
        assert_eq!(
            sim.pieces().iter().find(|p| p.id == vial).map(|p| p.loc),
            Some(landed),
            "a carry sent home came back at another lift"
        );
    }

    /// **A covering lies flush whatever it is carried at.** A coat has no
    /// height, so a rug carried a course up is laid on the deck, and the
    /// preview names the berth it lands on rather than the one it was
    /// carried at.
    #[test]
    fn a_covering_lies_flush_whatever_it_is_carried_at() {
        let mut sim = cleared(127);
        let laid = cell_spot(&sim, CABIN, Kind::Rug, deck(1, 4)).laid();
        let rug = inject_at(&mut sim, Kind::Rug, laid);
        let spot = cell_spot(&sim, CABIN, Kind::Rug, deck(4, 1));
        let to = fine_point(CABIN, spot.x, spot.y);
        let (preview, landed) = carry_at(&mut sim, rug, to, (spot.turn, FINE));
        assert_eq!(landed, spot.laid());
        assert_eq!(landed.lift(), 0);
        assert_eq!(preview, Some((landed, Ok(()))));
    }

    /// **No rule reads a lift** (docs/BAY.md, "Lift"). Two canisters keep
    /// half a cell of air in plan at whatever height either stands, so a
    /// canister raised to the deckhead over its neighbour's elbow is
    /// refused as it is on the deck; and a lamp raised to the deckhead
    /// lights the ground round it exactly as it did standing on it.
    #[test]
    fn no_rule_reads_a_lift() {
        let mut sim = cleared(128);
        inject_hold(&mut sim, Kind::OxygenTank, deck(1, 1));
        let high = inject_hold(&mut sim, Kind::OxygenTank, deck(4, 4));
        let beside = cell_spot(&sim, CABIN, Kind::OxygenTank, deck(1, 2));
        let to = fine_point(CABIN, beside.x, beside.y);
        let cap = cargo::lift_cap(ship_net(), Kind::OxygenTank, well());
        for lift in [0, cap / 2, cap] {
            let (preview, landed) = carry_at(&mut sim, high, to, (beside.turn, lift));
            assert_eq!(
                preview.map(|(_, verdict)| verdict),
                Some(Err(Some(Violation::Volatile))),
                "a canister {lift} units up shared air with its neighbour"
            );
            assert_ne!(landed.spot(), beside, "the refused drop landed anyway");
        }

        let mut sim = cleared(129);
        let lamp = cell_spot(&sim, CABIN, Kind::FloorLamp, deck(3, 3));
        let id = inject_at(&mut sim, Kind::FloorLamp, lamp.hold());
        let (nx, ny) = deck(4, 3);
        let lit = |sim: &Sim| cargo::lit_adjacent(ship_net(), sim.pieces(), CABIN, nx, ny);
        assert!(lit(&sim), "a lamp on the deck lights the cell beside it");
        let cap = cargo::lift_cap(ship_net(), Kind::FloorLamp, well());
        let index = sim.pieces.iter().position(|p| p.id == id).expect("aboard");
        sim.pieces[index].loc = lamp.lifted(cap);
        assert!(
            lit(&sim),
            "a lamp raised to the deckhead stopped lighting in plan"
        );
    }

    /// **A turned couch answers for its own ground and nothing beside
    /// it.** The box round a couch turned an eighth is mostly air, and a
    /// press in that air grabs nothing; a press on the body grabs the
    /// body. The test is made in the couch's own frame (`layout::
    /// piece_contains`), never by turning its rect into a box.
    #[test]
    fn a_turned_couch_is_grabbed_by_its_body_and_not_its_box() {
        let mut sim = cleared(125);
        let eighth = Turn(1 << 13);
        let (fx, fy, _, _) = well_rect();
        let id = inject_at(
            &mut sim,
            Kind::ProduceCrate,
            hold(fine(fx + 4), fine(fy + 3), eighth),
        );
        let couch = *sim.pieces().iter().find(|p| p.id == id).unwrap();
        let rect = layout::piece_rect(sim.rooms(), &couch);
        // The box's corners are air: inside the box, nowhere near the body.
        let inset = layout::CELL * 0.2;
        for air in [
            Vec2::new(rect.x + inset, rect.y + inset),
            Vec2::new(rect.x + rect.w - inset, rect.y + rect.h - inset),
        ] {
            assert!(rect.contains(air), "the box holds {air:?}");
            assert_eq!(
                layout::piece_at(sim.rooms(), sim.pieces(), air).map(|p| p.id),
                None,
                "the air at {air:?} beside a turned couch answered for it"
            );
            sim.advance(0.0, &press_at(air.x, air.y));
            assert!(sim.held(0).is_none(), "the air at {air:?} lifted the couch");
            sim.advance(0.0, &release_at(air.x, air.y));
        }
        // Along the body, end to end, the couch answers — and reads each
        // point in its own frame: from one end of its face to the other,
        // square across the middle of it.
        for along in [-0.9_f32, -0.5, 0.0, 0.5, 0.9] {
            let reach = along * layout::CELL * std::f32::consts::FRAC_1_SQRT_2;
            let on = Vec2::new(rect_center(rect).x + reach, rect_center(rect).y + reach);
            assert_eq!(
                layout::piece_at(sim.rooms(), sim.pieces(), on).map(|p| p.id),
                Some(id),
                "the body at {on:?} did not answer"
            );
            let own = layout::piece_frame(sim.rooms(), &couch, on).expect("standing");
            assert!(
                (own.x - 0.5).abs().mul_add(2.0, -along.abs()).abs() < 0.01
                    && (own.y - 0.5).abs() < 0.01,
                "{along} along the couch reads {own:?} of its own face"
            );
        }
        let middle = rect_center(rect);
        sim.advance(0.0, &press_at(middle.x, middle.y));
        assert_eq!(sim.held(0).map(|held| held.piece), Some(id));
    }

    #[test]
    fn a_drop_aimed_past_the_edge_slides_flush_into_its_chart() {
        let mut sim = cleared(121);
        let couch = inject_hold(&mut sim, Kind::ProduceCrate, deck(1, 2));
        // Aimed at the middle of the deck's last column, the couch would
        // hang half a cell over the fold. It is clamped back instead of
        // refused for bounds, and stands flush with the wall.
        let (fx, fy, fw, _) = well_rect();
        let to = fine_point(CABIN, fine(fx + fw) - FINE / 2, fine(fy + 3) + 128);
        let (preview, landed) = carry(&mut sim, couch, to, Turn::ZERO);
        let want = hold(fine(fx + fw) - FINE, fine(fy + 3) + 128, Turn::ZERO);
        assert_eq!(landed, want);
        assert_eq!(preview, Some((want, Ok(()))));
        // Turned an eighth, it is the box round it that is clamped: its
        // corner comes to rest against the wall, not its middle (clear of
        // the hatch, which the turned couch's far end would reach a cell
        // further forward).
        let to = fine_point(CABIN, fine(fx + fw) - FINE / 2, fine(fy + 2));
        let (preview, landed) = carry(&mut sim, couch, to, Turn(1 << 13));
        let reach = Foot::planned(Kind::ProduceCrate, well(), (0, 0), Turn(1 << 13))
            .aabb()
            .x1;
        let x = u16::try_from(i32::from(fine(fx + fw)) - reach).expect("on the deck");
        let want = hold(x, fine(fy + 2), Turn(1 << 13));
        assert_eq!(landed, want);
        assert_eq!(preview, Some((want, Ok(()))));
    }

    /// **The wall snap is the only snap**: an edge within an eighth of a
    /// cell of its chart's edge slides flush, and a unit further stays
    /// where it was put. A neighbour's edge is not a wall: a couch set
    /// three units shy of a crate stays three units shy of it.
    #[test]
    fn a_drop_snaps_flush_to_a_wall_and_never_to_a_neighbour() {
        let mut sim = cleared(122);
        let couch = inject_hold(&mut sim, Kind::ProduceCrate, deck(3, 5));
        let (fx, fy, _, _) = well_rect();
        let wall = fine(fx);
        let reach = FINE / 8;
        // An eighth of a cell off the port wall snaps flush onto it...
        let (_, landed) = carry(
            &mut sim,
            couch,
            fine_point(CABIN, wall + reach + FINE, fine(fy + 2) + 128),
            Turn::ZERO,
        );
        assert_eq!(landed, hold(wall + FINE, fine(fy + 2) + 128, Turn::ZERO));
        // ...and a unit further stays where it was put.
        let (_, landed) = carry(
            &mut sim,
            couch,
            fine_point(CABIN, wall + reach + 1 + FINE, fine(fy + 2) + 128),
            Turn::ZERO,
        );
        assert_eq!(
            landed,
            hold(wall + reach + 1 + FINE, fine(fy + 2) + 128, Turn::ZERO)
        );
        // Three units shy of a neighbour's side stays three units shy.
        inject_hold(&mut sim, Kind::FineWine, deck(2, 4));
        let (_, landed) = carry(
            &mut sim,
            couch,
            fine_point(CABIN, fine(fx + 3) + 3 + FINE, fine(fy + 4) + 128),
            Turn::ZERO,
        );
        assert_eq!(
            landed,
            hold(fine(fx + 3) + 3 + FINE, fine(fy + 4) + 128, Turn::ZERO)
        );
    }

    /// **The ghost and the drop cannot disagree.** For a spread of kinds
    /// — one cell, two across the deck, a wall hanging, a dressing, a
    /// cabinet — aimed at every cell of the cabin's net and at units off
    /// each, carried at their own turn and at a seventh of one, what
    /// [`Sim::drop_preview`] says while aiming is what the release does:
    /// the same berth on a landing, the same rule named on a hard
    /// refusal, and nothing moved on any refusal at all.
    #[test]
    fn the_preview_is_the_drop() {
        let regions = [well_rect(), chart_of(Plane::Wall, 8, 4)];
        for kind in [
            Kind::FineWine,
            Kind::Couch,
            Kind::Painting,
            Kind::Rug,
            Kind::Cabinet,
        ] {
            let mut sim = Sim::new(130);
            let id = sim.next_piece;
            let spot = if kind.covering() {
                cargo::dress_fit(&sim.rooms, &sim.pieces, id, kind)
            } else {
                first_fit(&sim.rooms, &sim.pieces, id, kind)
            }
            .expect("room aboard for one more");
            let loc = spot.berth(kind);
            inject_at(&mut sim, kind, loc);
            for turn in [spot.turn, SEVENTH] {
                for (cy, cx) in regions.iter().flat_map(|&(rx, ry, rw, rh)| {
                    (ry - 1..=ry + rh)
                        .flat_map(move |cy| (rx - 1..=rx + rw).map(move |cx| (cy, cx)))
                }) {
                    {
                        for d in [0, FINE / 2 - 1, FINE - 1] {
                            let to = fine_point(CABIN, fine(cx) + d, fine(cy) + d);
                            let mut trial = sim.clone();
                            let (preview, landed) = carry(&mut trial, id, to, turn);
                            match preview {
                                Some((berth, Ok(()))) => {
                                    assert_eq!(landed, berth, "{kind:?} aimed at {to:?}");
                                    assert_eq!(berth.spot().turn, turn);
                                }
                                Some((_, Err(violation))) => {
                                    assert_eq!(landed, loc, "{kind:?} refused at {to:?} yet moved");
                                    if violation.is_some() {
                                        assert_eq!(trial.last_violation(), violation);
                                    }
                                }
                                None => {
                                    assert_eq!(landed, loc, "{kind:?} missed at {to:?} yet moved");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// **Two crew dropping on one spot in one tick both land**: bodies
    /// share ground, so there is no race to lose (docs/BAY.md, "Cargo
    /// stops colliding"). What a special item keeps, it keeps the same way
    /// in one tick as in two: of two canisters set down side by side, the
    /// later player's is refused by name.
    #[test]
    fn a_same_tick_drop_lands_both_and_volatile_keeps_its_air() {
        let mut sim = cleared(123);
        let first = inject_hold(&mut sim, Kind::FineWine, deck(1, 2));
        let second = inject_hold(&mut sim, Kind::FineWine, deck(5, 2));
        let (a, b) = (cabin(deck(1, 2)), cabin(deck(5, 2)));
        sim.crew_tick(&crew(&[(0, press_at(a.x, a.y)), (1, press_at(b.x, b.y))]));
        let to = cabin(deck(3, 4));
        sim.crew_tick(&crew(&[
            (0, release_at(to.x, to.y)),
            (1, release_at(to.x, to.y)),
        ]));
        let there = Some(cell_spot(&sim, CABIN, Kind::FineWine, deck(3, 4)).hold());
        let loc = |sim: &Sim, id| sim.pieces().iter().find(|p| p.id == id).map(|p| p.loc);
        assert_eq!(loc(&sim, first), there);
        assert_eq!(loc(&sim, second), there);
        assert_eq!(count_cues(sim.cues(), |cue| *cue == Cue::Place), 2);
        assert!(
            !sim.cues()
                .iter()
                .any(|cue| matches!(cue, Cue::Reject { .. }))
        );

        let mut sim = cleared(124);
        let first = inject_hold(&mut sim, Kind::OxygenTank, deck(1, 1));
        let second = inject_hold(&mut sim, Kind::OxygenTank, deck(1, 4));
        let home = loc(&sim, second);
        let (a, b) = (cabin(deck(1, 1)), cabin(deck(1, 4)));
        sim.crew_tick(&crew(&[(0, press_at(a.x, a.y)), (1, press_at(b.x, b.y))]));
        let (to, beside) = (cabin(deck(4, 2)), cabin(deck(4, 3)));
        sim.crew_tick(&crew(&[
            (0, release_at(to.x, to.y)),
            (1, release_at(beside.x, beside.y)),
        ]));
        assert_ne!(
            loc(&sim, first),
            Some(cell_spot(&sim, CABIN, Kind::OxygenTank, deck(1, 1)).hold())
        );
        assert_eq!(loc(&sim, second), home, "the later canister went home");
        assert_eq!(sim.last_violation(), Some(Violation::Volatile));
        assert!(sim.cues().contains(&Cue::Reject { hard: true }));
    }

    /// **Food goes off, slowly, and not at all beside the cold**
    /// (docs/ECONOMY.md, 5, question 5): [`cargo::ROT_WARM`] a leg in the
    /// open hold, [`cargo::ROT_HULL`] against the hull, nothing within a
    /// cell of a reactor cell, never for wine; and a crate gone off trades
    /// as a bag of rubbish does.
    #[test]
    fn food_goes_off_slowly_and_keeps_beside_the_cold() {
        let mut sim = cleared(5);
        let open = inject_hold(&mut sim, Kind::ProduceCrate, deck(3, 5));
        let hull = inject_hold(&mut sim, Kind::ProduceCrate, deck(0, 9));
        let cell = inject_hold(&mut sim, Kind::ReactorCell, deck(6, 0));
        let iced = inject_hold(&mut sim, Kind::CheeseWheel, deck(5, 1));
        let wine = inject_hold(&mut sim, Kind::FineWine, deck(3, 9));
        let rot = |sim: &Sim, id: u32| sim.pieces().iter().find(|p| p.id == id).unwrap().rot;
        sim.go_off();
        assert_eq!(rot(&sim, open), cargo::ROT_WARM);
        assert_eq!(rot(&sim, hull), cargo::ROT_HULL);
        assert_eq!(rot(&sim, iced), 0, "a reactor cell keeps cheese");
        assert_eq!(rot(&sim, wine), 0, "wine keeps forever");
        let keeps = Kind::ProduceCrate.keeps().expect("produce goes off");
        let legs = keeps / cargo::ROT_WARM;
        assert!(legs >= 8, "food lasts many legs, not {legs}");
        for _ in 1..legs {
            sim.go_off();
        }
        let piece = |sim: &Sim, id: u32| *sim.pieces().iter().find(|p| p.id == id).unwrap();
        assert!(piece(&sim, open).spoiled(), "{:?}", piece(&sim, open));
        assert!(
            !piece(&sim, hull).spoiled(),
            "half the rate against the hull"
        );
        assert!(!piece(&sim, iced).spoiled());
        sim.go_off();
        assert_eq!(rot(&sim, open), keeps, "rot stops at what the kind keeps");
        // Gone off, it is rubbish in all but shape; moved off the cold,
        // the cheese starts to turn.
        let values = barter::visit_values(sim.seed, GUILD, 1);
        let at = |id| barter::piece_value(&sim.rooms, &piece(&sim, id), &sim.pieces, &values, None);
        assert_eq!(at(open), u32::from(values[Kind::TrashBag.index()]));
        assert_eq!(at(hull), u32::from(values[Kind::ProduceCrate.index()]));
        sim.pieces.retain(|p| p.id != cell);
        sim.go_off();
        assert_eq!(rot(&sim, iced), cargo::ROT_WARM);
    }

    /// **Arriving is what turns food**: a leg flown with a crate in the
    /// open hold lands it a leg older, and the save carries it.
    #[test]
    fn a_leg_flown_ages_the_food_aboard() {
        let mut sim = cleared(5);
        let open = inject_hold(&mut sim, Kind::ProduceCrate, deck(3, 5));
        travel_to(&mut sim, URANUS);
        let crate_ = *sim.pieces().iter().find(|p| p.id == open).unwrap();
        assert_eq!(crate_.rot, cargo::ROT_WARM);
        let again = Sim::from_save(&sim.save_string()).expect("it loads");
        assert_eq!(again.pieces, sim.pieces);
    }

    /// **Mail is worth most at its own address** (docs/ECONOMY.md, 4.1):
    /// [`cargo::MAIL_AT_ADDRESS`] there, twice that for a dead letter, its
    /// row anywhere else; and handed over at its address it is delivered —
    /// the addressee keeps it, and it never comes back on the shelf.
    #[test]
    fn mail_pays_at_its_address_and_is_delivered_there() {
        let mut sim = Sim::new(32);
        let values = sim.values;
        let to = tiles(&sim, TRADE, Tile::Offer)[0];
        let spot = cell_spot(&sim, TRADE, Kind::Letters, to);
        let letter = inject_at(&mut sim, Kind::Letters, spot.hold());
        let at = |sim: &Sim, station| {
            let piece = sim.pieces().iter().find(|p| p.id == letter).unwrap();
            barter::piece_value(&sim.rooms, piece, &sim.pieces, &values, station)
        };
        let row = u32::from(values[Kind::Letters.index()]);
        assert_eq!(at(&sim, Some(GUILD)), row, "no address, no premium");
        let index = sim.pieces.iter().position(|p| p.id == letter).unwrap();
        sim.pieces[index].addressee = Some(SATURN);
        assert_eq!(at(&sim, Some(GUILD)), row, "addressed elsewhere");
        sim.pieces[index].addressee = Some(GUILD);
        let premium = u32::from(cargo::MAIL_AT_ADDRESS);
        assert_eq!(at(&sim, Some(GUILD)), premium);
        sim.pieces[index].look.origin = Origin::Wreck;
        assert_eq!(
            at(&sim, Some(GUILD)),
            premium * 2,
            "a dead letter counts twice"
        );
        // Delivered: the deal strikes and the letter is gone into the back
        // room, while the room's answer stands on its deck.
        let shake = handshake(&sim, TRADE);
        sim.advance(0.0, &press_at(shake.x, shake.y));
        assert!(
            matches!(sim.cues().first(), Some(Cue::Accept { .. })),
            "{:?}",
            sim.cues()
        );
        assert!(
            sim.pieces().iter().all(|p| p.id != letter),
            "the addressee keeps its post"
        );
    }
}
