//! Versioned, line-oriented text saves.
//!
//! The format stores only what cannot be recomputed: seed, clock, RNG state,
//! delivery tally, visit counts, ship, leg counter, the omen, the room graph as its **edge list in attach order**,
//! the interest marks, and the pieces. Carries are
//! transient — a held piece serialises at its origin, so a save mid-carry
//! drops every player's carry on load. Everything a visit derives (stock
//! rolls, wants) is rebuilt from the seed on load, and every room's pose is
//! re-derived from its mate, which keeps the format small and the
//! determinism honest: **a save cannot disagree with the lattice, because
//! it does not store the lattice.** Floats that must survive exactly (the
//! eased light and omen) travel as hex bit patterns rather than decimal.
//!
//! Parsing never panics: every malformed line maps to
//! [`SaveError::Parse`] with its 1-based line number (line 0 means the text
//! ended too early).

use std::fmt;
use std::fmt::Write as _;
use std::str::FromStr;

use super::cargo::{self, Kind, KindSet, Loc, Piece};
use super::encounter::{Encounter, EncounterKind, Encounters};
use super::event::{Omen, Phase};
use super::map::{POI_COUNT, PoiId, Ship, ShipState};
use super::room::{Host, MAX_ROOMS, PORT, RoomId, Rooms, SHIP, STARBOARD, Tile};
use super::{KIND_COUNT, MAX_CREW, Sim, barter};

/// Magic-plus-version header of every save this build writes, and the
/// only header it reads.
///
/// A save from any other version is refused as
/// [`SaveError::UnsupportedVersion`], which the frontend treats like any
/// unreadable save: the game starts a new run. Nothing here migrates,
/// because this is a prototype and a format still finding its shape is
/// cheaper to bump than to carry (`docs/DESIGN_REVIEW.md`, "An old save
/// or tape starts a new run"). Bump it whenever what a line MEANS
/// changes, not only its grammar: a save read under the wrong rules
/// loads a board the player never built.
const MAGIC: &str = "STV28";

/// Why a save string was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// Not a Space Trucking save at all.
    BadMagic,
    /// A Space Trucking save from a version this build does not read.
    UnsupportedVersion,
    /// Recognised header, malformed body; `line` is 1-based (0 = truncated).
    Parse { line: usize },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "not a Space Trucking save"),
            Self::UnsupportedVersion => write!(f, "save is from an unsupported version"),
            Self::Parse { line: 0 } => write!(f, "save ends too early"),
            Self::Parse { line } => write!(f, "malformed save at line {line}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Serialise a sim. The inverse of [`parse`].
// One line per field is the format's clarity; splitting the writer into
// halves would only scatter it.
#[allow(clippy::too_many_lines)]
pub(crate) fn serialize(sim: &Sim) -> String {
    let mut out = String::new();
    // Writing into a String cannot fail, so the fmt plumbing is dropped.
    let _ = writeln!(out, "{MAGIC}");
    let _ = writeln!(out, "seed {}", sim.seed);
    let _ = writeln!(out, "tick {}", sim.tick);
    let _ = writeln!(out, "rng {:016x}", sim.rng.get_seed());
    let _ = writeln!(out, "warp {}", u8::from(sim.warp));
    let _ = writeln!(out, "paused {}", u8::from(sim.paused));
    let _ = writeln!(out, "deliveries {}", sim.deliveries);
    let _ = writeln!(out, "karma {}", sim.karma);
    let _ = write!(out, "familiar");
    for known in sim.familiar {
        let _ = write!(out, " {}", known.to_hex());
    }
    let _ = writeln!(out);
    let _ = write!(out, "visits");
    for visit in sim.visits {
        let _ = write!(out, " {visit}");
    }
    let _ = writeln!(out);
    match sim.ship.state {
        ShipState::Docked(at) => {
            let _ = write!(out, "ship docked {at}");
        }
        ShipState::Traveling {
            from,
            to,
            progress,
            leg_ticks,
        } => {
            let _ = write!(out, "ship travel {from} {to} {progress} {leg_ticks}");
        }
    }
    let _ = writeln!(out, " {} {}", opt_token(sim.ship.selected), sim.stoke);
    let _ = writeln!(out, "legs {}", sim.legs);
    let omen = &sim.omen;
    let _ = write!(out, "omen {}", opt_token(omen.jump_at));
    match omen.phase {
        Phase::Idle => {
            let _ = write!(out, " idle 0");
        }
        Phase::Omen { elapsed } => {
            let _ = write!(out, " omen {elapsed}");
        }
        Phase::Wake { elapsed } => {
            let _ = write!(out, " wake {elapsed}");
        }
    }
    let _ = writeln!(
        out,
        " {:08x} {:08x}",
        omen.light.to_bits(),
        omen.swell.to_bits()
    );
    match &sim.encounters.current {
        None => {
            let _ = writeln!(out, "enc -");
        }
        Some(enc) => {
            let _ = writeln!(
                out,
                "enc {} {} {} {} {} {}",
                enc.kind.token(),
                enc.start,
                enc.end,
                u8::from(enc.opened),
                u8::from(enc.closed),
                u8::from(enc.used)
            );
        }
    }
    let _ = writeln!(
        out,
        "parade {} {}",
        opt_token(sim.parade_at),
        opt_token(sim.comet_visit)
    );
    // What is docked where, and each space's switch word.
    let docked = |id| {
        sim.rooms
            .host(id)
            .map_or_else(|| "-".to_string(), |h: Host| h.token().to_string())
    };
    let _ = writeln!(out, "docked {} {}", docked(PORT), docked(STARBOARD));
    let _ = writeln!(
        out,
        "switches {} {} {}",
        sim.switches[0], sim.switches[1], sim.switches[2]
    );
    let _ = write!(out, "marks {}", sim.marks.len());
    for id in &sim.marks {
        let _ = write!(out, " {id}");
    }
    let _ = writeln!(out);
    for piece in &sim.pieces {
        let _ = write!(
            out,
            "piece {} {} {} {} {} {}",
            piece.id,
            piece.kind.index(),
            piece.look.origin.token(),
            piece.look.roll,
            opt_token(piece.addressee),
            piece.rot
        );
        match piece.loc {
            Loc::Hold {
                room,
                x,
                y,
                turn,
                lift,
            } => {
                let _ = writeln!(out, " hold {room} {x} {y} {} {lift}", turn.0);
            }
            Loc::Laid { room, x, y, turn } => {
                let _ = writeln!(out, " laid {room} {x} {y} {}", turn.0);
            }
        }
    }
    let _ = writeln!(out, "next_piece {}", sim.next_piece);
    out
}

/// Rebuild a sim from [`serialize`] output.
pub(crate) fn parse(s: &str) -> Result<Sim, SaveError> {
    let mut reader = Reader::new(s);
    match reader.next_line() {
        Ok(MAGIC) => {}
        Ok(other) if other.starts_with("STV") => return Err(SaveError::UnsupportedVersion),
        _ => return Err(SaveError::BadMagic),
    }

    let seed = reader.kv("seed")?;
    let tick = reader.kv("tick")?;
    let rng_state = reader.kv_hex64("rng")?;
    let warp = reader.kv::<u8>("warp")? != 0;
    let paused = reader.kv::<u8>("paused")? != 0;
    let deliveries = reader.kv("deliveries")?;
    let karma = reader.kv("karma")?;
    let familiar = parse_familiar(&mut reader)?;
    let visits = parse_visits(&mut reader)?;
    let (ship, stoke) = parse_ship(&mut reader, tick)?;
    let legs = reader.kv("legs")?;
    let omen = parse_omen(&mut reader)?;
    let encounters = parse_encounter(&mut reader)?;
    let (parade_at, comet_visit) = parse_parade(&mut reader)?;
    let rooms = parse_rooms(&mut reader)?;
    let switches = parse_switches(&mut reader)?;
    let marks = parse_marks(&mut reader)?;
    let (pieces, next_piece) = parse_pieces(&mut reader, &rooms)?;
    let marks = marks
        .into_iter()
        .filter(|id| {
            pieces.iter().any(|piece| {
                piece.id == *id
                    && matches!(piece.loc, Loc::Hold { .. })
                    && cargo::berth_tile(&rooms, piece.kind, piece.loc) == Some(Tile::Stock)
            })
        })
        .collect();

    // A counterparty is alongside exactly when its room is: the trade is
    // derived from the graph, never stored beside it.
    let barter = match ship.state {
        ShipState::Docked(at)
            if at != super::map::COMET
                && at != super::map::WANDERER
                && rooms.host(PORT).is_some() =>
        {
            Some(barter::open(seed, at, visits[usize::from(at)]))
        }
        _ => None,
    };
    let values = barter.as_ref().map_or([0; KIND_COUNT], |b| {
        barter::visit_values(seed, b.station, b.visit)
    });

    Ok(Sim {
        seed,
        rng: fastrand::Rng::with_seed(rng_state),
        accumulator: 0.0,
        tick,
        paused,
        warp,
        cues: Vec::new(),
        ship,
        rooms,
        pieces,
        next_piece,
        held: [None; MAX_CREW],
        marks,
        deliveries,
        barter,
        values,
        visits,
        legs,
        omen,
        encounters,
        parade_at,
        comet_visit,
        stoke,
        karma,
        familiar,
        occupied: [SHIP; MAX_CREW],
        switches,
        last_violation: None,
    })
}

/// The `docked` line: the port airlock's host token and the starboard's,
/// `-` for nothing. A host docked at the wrong airlock is a lie.
fn parse_rooms(reader: &mut Reader<'_>) -> Result<Rooms, SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("docked") {
        return Err(reader.err());
    }
    let mut rooms = Rooms::new();
    for slot in [PORT, STARBOARD] {
        if let Some(token) = reader.opt_token::<u8>(tokens.next())? {
            let host = Host::from_token(token).ok_or_else(|| reader.err())?;
            if rooms.dock(host) != Some(slot) {
                return Err(reader.err());
            }
        }
    }
    Ok(rooms)
}

/// The `switches` line: one word per slot.
fn parse_switches(reader: &mut Reader<'_>) -> Result<[u16; MAX_ROOMS], SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("switches") {
        return Err(reader.err());
    }
    let mut words = [0; MAX_ROOMS];
    for word in &mut words {
        *word = reader.token(tokens.next())?;
    }
    Ok(words)
}

/// The `marks` line: a count, then that many piece ids.
fn parse_marks(reader: &mut Reader<'_>) -> Result<Vec<u32>, SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("marks") {
        return Err(reader.err());
    }
    let count: usize = reader.token(tokens.next())?;
    if count > 4096 {
        return Err(reader.err());
    }
    let mut marks = Vec::with_capacity(count);
    for _ in 0..count {
        marks.push(reader.token(tokens.next())?);
    }
    marks.sort_unstable();
    marks.dedup();
    Ok(marks)
}

/// The `enc` line: this leg's encounter, if any.
fn parse_encounter(reader: &mut Reader<'_>) -> Result<Encounters, SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("enc") {
        return Err(reader.err());
    }
    match tokens.next() {
        Some("-") => Ok(Encounters { current: None }),
        Some(token) => {
            let kind = token
                .parse::<u8>()
                .ok()
                .and_then(EncounterKind::from_token)
                .ok_or_else(|| reader.err())?;
            let start: u64 = reader.token(tokens.next())?;
            let end: u64 = reader.token(tokens.next())?;
            if end <= start {
                return Err(reader.err());
            }
            let flag = |reader: &Reader<'_>, t: Option<&str>| match t {
                Some("0") => Ok(false),
                Some("1") => Ok(true),
                _ => Err(reader.err()),
            };
            let opened = flag(reader, tokens.next())?;
            let closed = flag(reader, tokens.next())?;
            let used = flag(reader, tokens.next())?;
            Ok(Encounters {
                current: Some(Encounter {
                    kind,
                    start,
                    end,
                    opened,
                    closed,
                    used,
                }),
            })
        }
        None => Err(reader.err()),
    }
}

/// The `parade` line: the tick the counter filled (or `-`), then the
/// harvested comet apparition (or `-`).
fn parse_parade(reader: &mut Reader<'_>) -> Result<(Option<u64>, Option<u64>), SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("parade") {
        return Err(reader.err());
    }
    let parade_at = reader.opt_token(tokens.next())?;
    let comet_visit = reader.opt_token(tokens.next())?;
    Ok((parade_at, comet_visit))
}

/// The `familiar` line: one hex kind bitmask per POI, in map order,
/// written at least four digits wide ([`KindSet::to_hex`]) — a mask past
/// bit 15 simply runs longer, past bit 63 longer still, so the reader
/// takes any width. A bit past the last kind is malformed.
fn parse_familiar(reader: &mut Reader<'_>) -> Result<[KindSet; POI_COUNT], SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("familiar") {
        return Err(reader.err());
    }
    let mut familiar = [KindSet::EMPTY; POI_COUNT];
    for known in &mut familiar {
        let token = tokens.next().ok_or_else(|| reader.err())?;
        *known = KindSet::from_hex(token).ok_or_else(|| reader.err())?;
    }
    Ok(familiar)
}

/// The `visits` line: one count per POI, in map order.
fn parse_visits(reader: &mut Reader<'_>) -> Result<[u32; POI_COUNT], SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("visits") {
        return Err(reader.err());
    }
    let mut visits = [0_u32; POI_COUNT];
    for visit in &mut visits {
        *visit = reader.token(tokens.next())?;
    }
    Ok(visits)
}

/// The `ship` line, with the selected destination and the burner's stoke
/// as its last two tokens. The sim's tick is needed to rebuild positions:
/// the sky is a function of time.
fn parse_ship(reader: &mut Reader<'_>, tick: u64) -> Result<(Ship, u64), SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("ship") {
        return Err(reader.err());
    }
    let (pos, state) = match tokens.next() {
        Some("docked") => {
            let at = reader.poi(tokens.next())?;
            (super::map::poi_pos(at, tick), ShipState::Docked(at))
        }
        Some("travel") => {
            let from = reader.poi(tokens.next())?;
            let to = reader.poi(tokens.next())?;
            let progress: u64 = reader.token(tokens.next())?;
            let leg_ticks: u64 = reader.token(tokens.next())?;
            if leg_ticks == 0 || progress > leg_ticks {
                return Err(reader.err());
            }
            (
                super::map::travel_pos(from, to, progress, leg_ticks, tick),
                ShipState::Traveling {
                    from,
                    to,
                    progress,
                    leg_ticks,
                },
            )
        }
        _ => return Err(reader.err()),
    };
    let selected = reader.opt_poi(tokens.next())?;
    // The banked burner rides at the line's tail.
    let stoke = reader.token(tokens.next())?;
    Ok((
        Ship {
            pos,
            prev_pos: pos,
            state,
            selected,
        },
        stoke,
    ))
}

/// The `omen` line: jump schedule, phase, eased floats.
fn parse_omen(reader: &mut Reader<'_>) -> Result<Omen, SaveError> {
    let line = reader.next_line()?;
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("omen") {
        return Err(reader.err());
    }
    let jump_at = reader.opt_token(tokens.next())?;
    let phase_name = tokens.next();
    let elapsed: u32 = reader.token(tokens.next())?;
    let phase = match phase_name {
        Some("idle") => Phase::Idle,
        Some("omen") => Phase::Omen { elapsed },
        Some("wake") => Phase::Wake { elapsed },
        _ => return Err(reader.err()),
    };
    let light = f32::from_bits(reader.hex32(tokens.next())?);
    let swell = f32::from_bits(reader.hex32(tokens.next())?);
    Ok(Omen {
        jump_at,
        phase,
        light,
        swell,
    })
}

/// The `piece` lines, terminated by the `next_piece` line.
fn parse_pieces(reader: &mut Reader<'_>, rooms: &Rooms) -> Result<(Vec<Piece>, u32), SaveError> {
    let mut pieces = Vec::new();
    loop {
        let line = reader.next_line()?;
        let mut tokens = line.split_whitespace();
        match tokens.next() {
            Some("piece") => {
                let id = reader.token(tokens.next())?;
                let kind_index: usize = reader.token(tokens.next())?;
                let kind = *Kind::ALL.get(kind_index).ok_or_else(|| reader.err())?;
                let origin: u8 = reader.token(tokens.next())?;
                let origin = cargo::Origin::from_token(origin).ok_or_else(|| reader.err())?;
                let roll = reader.token(tokens.next())?;
                let addressee = parse_addressee(reader, tokens.next())?;
                let rot: u8 = reader.token(tokens.next())?;
                // Only mail has an address and only food goes off: a
                // line that says otherwise is a save that lies.
                if (addressee.is_some() && !kind.mail())
                    || kind.keeps().map_or(rot != 0, |keeps| rot > keeps)
                {
                    return Err(reader.err());
                }
                let loc = parse_loc(reader, &mut tokens, rooms, kind)?;
                pieces.push(Piece {
                    id,
                    kind,
                    look: cargo::Look::new(origin, roll),
                    addressee,
                    rot,
                    loc,
                });
            }
            Some("next_piece") => {
                let next_piece = reader.token(tokens.next())?;
                return Ok((pieces, next_piece));
            }
            _ => return Err(reader.err()),
        }
    }
}

/// A piece's address: `-` for none, or a point of interest that takes post.
fn parse_addressee(reader: &Reader<'_>, token: Option<&str>) -> Result<Option<PoiId>, SaveError> {
    match token {
        Some("-") => Ok(None),
        other => reader.poi(other).map(Some),
    }
}

/// A piece's location tokens, bounds-checked so later indexing never
/// panics: a room, the footprint's centre in fine units, and its turn —
/// and, for a standing berth, its lift off its chart, which may not
/// exceed the cap for its kind on that chart (`cargo::lift_cap`): a body
/// through the deckhead is a save that lies.
///
/// Each line is checked on its own, because nothing a line says is about
/// another line any more: there are no cubbies to point at a cabinet
/// further down, and no layer refuses a piece for what else is there
/// (docs/BAY.md, "Cargo stops colliding"). A laid line must pass the
/// dressing rules, which are the room's, and no standing berth may sit on
/// a threshold — a save that lies about either is refused whole. The one
/// rule neither layer is held to here is the fixture rule: a host's
/// furniture refuses the deck under it, and a net is code, so a footing
/// painted after the save was written is ground that moved, not a lie
/// (`cargo::dressing_ground`). The piece loads where it stood.
fn parse_loc<'a>(
    reader: &Reader<'_>,
    tokens: &mut impl Iterator<Item = &'a str>,
    rooms: &Rooms,
    kind: Kind,
) -> Result<Loc, SaveError> {
    let spot = |reader: &Reader<'_>,
                tokens: &mut dyn Iterator<Item = &'a str>|
     -> Result<cargo::Spot, SaveError> {
        let room: RoomId = reader.token(tokens.next())?;
        let x: u16 = reader.token(tokens.next())?;
        let y: u16 = reader.token(tokens.next())?;
        let turn = cargo::Turn(reader.token(tokens.next())?);
        let host = rooms.net(room).ok_or_else(|| reader.err())?;
        let (cols, rows) = host.grid();
        // Bounded before any arithmetic, so a lying document cannot
        // overflow the footprint's far edge.
        if x >= cargo::fine(cols) || y >= cargo::fine(rows) {
            return Err(reader.err());
        }
        let span = cargo::Foot::of(host, kind, x, y, turn)
            .ok_or_else(|| reader.err())?
            .aabb();
        if span.x0 < 0
            || span.y0 < 0
            || span.x1 > i32::from(cargo::fine(cols))
            || span.y1 > i32::from(cargo::fine(rows))
        {
            return Err(reader.err());
        }
        Ok(cargo::Spot { room, x, y, turn })
    };
    match tokens.next() {
        Some("hold") => {
            let spot = spot(reader, tokens)?;
            let lift: u16 = reader.token(tokens.next())?;
            let host = rooms.net(spot.room).ok_or_else(|| reader.err())?;
            let cap = cargo::Foot::of(host, kind, spot.x, spot.y, spot.turn)
                .and_then(|foot| foot.chart(host))
                .map_or(0, |surf| cargo::lift_cap(host, kind, surf));
            let berth = spot.lifted(lift);
            if lift > cap || cargo::berth_tile(rooms, kind, berth).is_none() {
                return Err(reader.err());
            }
            Ok(berth)
        }
        Some("laid") => {
            let spot = spot(reader, tokens)?;
            if !kind.covering() || cargo::dressing_ground(rooms, kind, spot).is_err() {
                return Err(reader.err());
            }
            Ok(spot.laid())
        }
        _ => Err(reader.err()),
    }
}

/// An optional value as a token: `-` for absent.
fn opt_token<T: fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

/// Line-by-line reader that remembers where it is, so every failure can name
/// its line.
struct Reader<'a> {
    lines: std::str::Lines<'a>,
    /// 1-based number of the line most recently read; 0 before the first.
    line: usize,
}

impl<'a> Reader<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            lines: s.lines(),
            line: 0,
        }
    }

    /// A parse error naming the current line.
    const fn err(&self) -> SaveError {
        SaveError::Parse { line: self.line }
    }

    fn next_line(&mut self) -> Result<&'a str, SaveError> {
        match self.lines.next() {
            Some(line) => {
                self.line += 1;
                Ok(line)
            }
            None => Err(SaveError::Parse { line: 0 }),
        }
    }

    /// One token parsed to any [`FromStr`] type.
    fn token<T: FromStr>(&self, token: Option<&str>) -> Result<T, SaveError> {
        token
            .and_then(|t| t.parse().ok())
            .ok_or(SaveError::Parse { line: self.line })
    }

    /// One token that is either `-` or a value.
    fn opt_token<T: FromStr>(&self, token: Option<&str>) -> Result<Option<T>, SaveError> {
        match token {
            Some("-") => Ok(None),
            other => self.token(other).map(Some),
        }
    }

    /// A bounds-checked POI id.
    fn poi(&self, token: Option<&str>) -> Result<PoiId, SaveError> {
        let id: PoiId = self.token(token)?;
        if usize::from(id) < POI_COUNT {
            Ok(id)
        } else {
            Err(self.err())
        }
    }

    /// A bounds-checked optional POI id (`-` for none).
    fn opt_poi(&self, token: Option<&str>) -> Result<Option<PoiId>, SaveError> {
        match token {
            Some("-") => Ok(None),
            other => self.poi(other).map(Some),
        }
    }

    /// A whole line of the form `key <value>`.
    fn kv<T: FromStr>(&mut self, key: &str) -> Result<T, SaveError> {
        let line = self.next_line()?;
        let mut tokens = line.split_whitespace();
        if tokens.next() != Some(key) {
            return Err(self.err());
        }
        self.token(tokens.next())
    }

    /// A `key <16-hex-digits>` line.
    fn kv_hex64(&mut self, key: &str) -> Result<u64, SaveError> {
        let line = self.next_line()?;
        let mut tokens = line.split_whitespace();
        if tokens.next() != Some(key) {
            return Err(self.err());
        }
        tokens
            .next()
            .and_then(|t| u64::from_str_radix(t, 16).ok())
            .ok_or_else(|| self.err())
    }

    /// One token of 8 hex digits, as raw bits.
    fn hex32(&self, token: Option<&str>) -> Result<u32, SaveError> {
        token
            .and_then(|t| u32::from_str_radix(t, 16).ok())
            .ok_or_else(|| self.err())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{InputFrame, TICK_DT, Vec2, layout};
    use super::*;
    use crate::sim::cargo::{FINE, fine};
    use crate::sim::room::{Net, Plane};
    use crate::sim::testkit::deck;

    /// The ship's net.
    fn net() -> &'static Net {
        crate::sim::hosts::ship()
    }

    /// The first chart of `plane` eight cells across and four tall or
    /// deep, cell `(along, row)` of it counted from its sheet corner.
    fn on(plane: Plane, along: u8, row: u8) -> (u8, u8) {
        let surf = net()
            .surfs()
            .find(|surf| {
                let (_, _, w, h) = net().chart_rect(*surf);
                surf.plane == plane && (w, h) == (8, 4)
            })
            .expect("the ship has one");
        let (x, y, _, _) = net().chart_rect(surf);
        (x + along, y + row)
    }

    /// Course `course` of a wall eight long, `along` cells from its
    /// sheet-left end.
    fn wall(along: u8, course: u8) -> (u8, u8) {
        on(Plane::Wall, along, 3 - course)
    }

    /// A sheet cell no chart covers: the gutter beside the well deck.
    fn gutter() -> (u8, u8) {
        let (x, y) = deck(0, 0);
        (x - 1, y)
    }

    #[test]
    fn errors_display_without_panicking() {
        assert_eq!(SaveError::BadMagic.to_string(), "not a Space Trucking save");
        assert_eq!(
            SaveError::Parse { line: 3 }.to_string(),
            "malformed save at line 3"
        );
        assert_eq!(
            SaveError::Parse { line: 0 }.to_string(),
            "save ends too early"
        );
    }

    /// A worked save with every section populated: launched mid-leg so
    /// ship/event lines are rich, so the whole grammar is exercised.
    fn worked_save() -> String {
        let mut sim = Sim::new(0xFADE);
        let press = |p: Vec2| InputFrame {
            pointer: p,
            press: true,
            held: true,
            ..InputFrame::default()
        };
        sim.advance(0.0, &press(super::super::poi_pos(7, sim.tick())));
        let lever = layout::LAUNCH_LEVER;
        sim.advance(
            0.0,
            &press(Vec2::new(lever.x + lever.w / 2.0, lever.y + lever.h / 2.0)),
        );
        for _ in 0..90 {
            sim.advance(TICK_DT, &InputFrame::default());
        }
        sim.save_string()
    }

    /// What is docked rides the save by host token, and comes back
    /// docked at the same airlocks with the same switch words.
    #[test]
    fn what_is_docked_round_trips() {
        let mut sim = Sim::new(0x120E);
        sim.switches[PORT as usize] = 0b101;
        let save = sim.save_string();
        assert!(
            save.contains("\ndocked 6 -\n"),
            "the Guild at the port airlock"
        );
        assert!(save.contains("\nswitches 0 5 0\n"));
        let restored = Sim::from_save(&save).expect("the dock parses");
        assert_eq!(restored.rooms(), sim.rooms());
        assert_eq!(restored.switches, sim.switches);
        assert_eq!(restored.save_string(), save);
    }

    /// A document that lies about what is docked fails safe into a fresh
    /// run rather than constructing a ship that cannot exist.
    #[test]
    fn lying_dock_lines_fail_safe() {
        let save = Sim::new(5).save_string();
        for (needle, bad) in [
            // An event docked at the port airlock.
            ("\ndocked 6 -\n", "\ndocked 12 -\n"),
            // A market at the starboard one.
            ("\ndocked 6 -\n", "\ndocked - 6\n"),
            // A host off the end of the table.
            ("\ndocked 6 -\n", "\ndocked 99 -\n"),
            // A host that brings no space.
            ("\ndocked 6 -\n", "\ndocked 9 -\n"),
            // A line short of its airlocks, or of its switch words.
            ("\ndocked 6 -\n", "\ndocked 6\n"),
            ("\nswitches 0 0 0\n", "\nswitches 0 0\n"),
        ] {
            let mangled = save.replacen(needle, bad, 1);
            assert_ne!(mangled, save, "needle {needle:?} not found in save");
            assert!(Sim::from_save(&mangled).is_err(), "{bad:?} parsed anyway");
        }
    }

    #[test]
    fn truncation_at_every_line_boundary_fails_safe() {
        let save = worked_save();
        assert!(Sim::from_save(&save).is_ok(), "the untruncated save parses");
        let lines: Vec<&str> = save.lines().collect();
        for keep in 0..lines.len() {
            let truncated = lines[..keep].join("\n");
            assert!(
                Sim::from_save(&truncated).is_err(),
                "save truncated to {keep}/{} lines parsed anyway",
                lines.len()
            );
        }
    }

    #[test]
    fn mangling_any_line_fails_safe() {
        let save = worked_save();
        let lines: Vec<&str> = save.lines().collect();
        for target in 0..lines.len() {
            for garbage in ["", "!!! ???", "piece x y z", "seed NaN", "\u{1F680}"] {
                let mangled: String = lines
                    .iter()
                    .enumerate()
                    .map(|(i, line)| if i == target { garbage } else { line })
                    .collect::<Vec<_>>()
                    .join("\n");
                assert!(
                    Sim::from_save(&mangled).is_err(),
                    "line {target} replaced by {garbage:?} parsed anyway"
                );
            }
        }
    }

    #[test]
    fn out_of_range_fields_fail_safe() {
        let save = worked_save();
        for (needle, bad) in [
            ("ship travel 6 7".to_owned(), "ship travel 6 12".to_owned()), // POI out of range
            ("tick 90".to_owned(), "tick -90".to_owned()),
            (
                "tick 90".to_owned(),
                "tick 99999999999999999999999".to_owned(),
            ),
        ] {
            let mangled = save.replacen(&needle, &bad, 1);
            assert_ne!(mangled, save, "needle {needle:?} not found in save");
            assert!(Sim::from_save(&mangled).is_err(), "{bad:?} parsed anyway");
        }
        // Piece fields: an unknown kind, an off-net cell, a room that is
        // not attached, a doorway berth, an unknown surface.
        let docked = Sim::new(3).save_string();
        let piece_line = docked
            .lines()
            .find(|line| line.starts_with("piece"))
            .expect("a fresh save has pieces")
            .to_owned();
        // Piece fields, too: a berth that runs off the net, a turn past a
        // whole one or below none, a berth with no turn at all, and a
        // lift with no sign, no fraction, nothing past a `u16` and
        // nothing past the cap for its kind on its chart: a vial a course
        // tall stands three courses off the deck at most, and the
        // previous version's line, which carried no lift, is not this
        // version's line.
        let middle = |(x, y): (u8, u8)| format!("{} {}", fine(x) + FINE / 2, fine(y) + FINE / 2);
        let on_deck = middle(deck(1, 1));
        let (cols, rows) = net().grid();
        let off_net = format!("{} {}", fine(cols), fine(rows));
        let doorway = middle(gutter());
        let overhang = format!(
            "{} {}",
            fine(cols) - FINE / 8,
            fine(deck(1, 1).1) + FINE / 2
        );
        let past = cargo::lift_cap(net(), Kind::FineWine, crate::sim::testkit::well()) + 1;
        for bad in [
            format!("piece 0 99 100 0 - 0 hold 0 {on_deck} 0 0"),
            format!("piece 0 0 100 0 - 0 hold 0 {off_net} 0 0"),
            format!("piece 0 0 100 0 - 0 hold 9 {on_deck} 0 0"),
            format!("piece 0 0 100 0 - 0 hold 0 {doorway} 0 0"),
            "piece 0 0 100 0 - 0 nowhere 0".to_owned(),
            format!("piece 0 0 100 0 - 0 hold 0 {on_deck} 65536 0"),
            format!("piece 0 0 100 0 - 0 hold 0 {on_deck} -1 0"),
            format!("piece 0 0 100 0 - 0 hold 0 {on_deck}"),
            format!("piece 0 0 100 0 - 0 hold 0 {overhang} 0 0"),
            format!("piece 0 0 100 0 - 0 hold 0 {on_deck} 0"),
            format!("piece 0 0 100 0 - 0 hold 0 {on_deck} 0 -1"),
            format!("piece 0 0 100 0 - 0 hold 0 {on_deck} 0 1.5"),
            format!("piece 0 0 100 0 - 0 hold 0 {on_deck} 0 65536"),
            format!("piece 0 0 100 0 - 0 hold 0 {on_deck} 0 {past}"),
            // A look from nowhere, a crate of carrots with an address,
            // a letter for a place that is not on the chart, and carrots
            // rottener than carrots get.
            format!("piece 0 0 99 0 - 0 hold 0 {on_deck} 0 0"),
            format!("piece 0 0 100 0 3 0 hold 0 {on_deck} 0 0"),
            format!(
                "piece 0 {} 100 0 11 0 hold 0 {on_deck} 0 0",
                Kind::Letters.index()
            ),
            format!("piece 0 0 100 0 - 17 hold 0 {on_deck} 0 0"),
            format!(
                "piece 0 {} 100 0 - 1 hold 0 {on_deck} 0 0",
                Kind::Letters.index()
            ),
        ] {
            let mangled = docked.replacen(&piece_line, &bad, 1);
            assert!(Sim::from_save(&mangled).is_err(), "{bad:?} parsed anyway");
        }
    }

    /// The berth `kind` takes in the cabin with its footprint's top-left
    /// on whole cell `(x, y)`, at the turn the game gives a body there,
    /// and that berth's tokens on a save line: room, centre, turn.
    fn tokens(kind: Kind, (x, y): (u8, u8)) -> (cargo::Spot, String) {
        let (x, y, turn) = cargo::anchored(net(), kind, fine(x), fine(y)).expect("on the net");
        (
            cargo::Spot {
                room: SHIP,
                x,
                y,
                turn,
            },
            format!("{SHIP} {x} {y} {}", turn.0),
        )
    }

    /// A sim with a furnished corner — a cabinet with a vial and a fluff
    /// standing in it, a rug, and two coats on one patch of wall — and the
    /// save tokens of the cabinet's berth.
    fn furnished() -> (Sim, String, u32, String) {
        let mut sim = Sim::new(3);
        let spot = cargo::first_fit(sim.rooms(), sim.pieces(), u32::MAX, Kind::Cabinet)
            .expect("room for a cabinet");
        let cabinet = sim.next_piece;
        let coat = tokens(Kind::LuminousPaint, wall(2, 2)).0.laid();
        for (offset, kind, loc) in [
            (0, Kind::Cabinet, spot.hold()),
            (1, Kind::FineWine, spot.hold()),
            (2, Kind::Fluff, spot.hold()),
            (3, Kind::Rug, tokens(Kind::Rug, deck(0, 3)).0.laid()),
            (4, Kind::LuminousPaint, coat),
            (5, Kind::PaintTin, coat),
        ] {
            sim.pieces.push(Piece {
                id: cabinet + offset,
                kind,
                look: crate::sim::cargo::Look::PLAIN,
                addressee: None,
                rot: 0,
                loc,
            });
        }
        sim.next_piece += 6;
        let save = sim.save_string();
        let at = format!("{} {} {} {} 0", spot.room, spot.x, spot.y, spot.turn.0);
        (sim, save, cabinet, at)
    }

    /// **Pieces sharing ground survive the trip**: three in one wardrobe's
    /// cell and two coats on one patch of wall are a board somebody built,
    /// and it comes back as they built it.
    #[test]
    fn a_board_sharing_ground_round_trips() {
        let (sim, save, cabinet, at) = furnished();
        assert!(
            save.starts_with(&format!("{MAGIC}\n")),
            "the writer stamps the current version"
        );
        assert!(save.contains(&format!("piece {} 4 100 0 - 0 hold {at}\n", cabinet + 1)));
        let restored = Sim::from_save(&save).expect("furnished save parses");
        assert_eq!(restored.pieces, sim.pieces);
    }

    /// **Provenance, post and rot survive the trip**: a piece's origin and
    /// roll, a dead letter's address and a crate's rot are the board's, so
    /// the save carries them exactly.
    #[test]
    fn looks_addresses_and_rot_round_trip() {
        let (mut sim, ..) = furnished();
        let n = sim.pieces.len();
        sim.pieces[n - 1].look = cargo::Look::new(cargo::Origin::Station(7), 54_321);
        let spot = cargo::first_fit(sim.rooms(), sim.pieces(), u32::MAX, Kind::Letters)
            .expect("room for a letter");
        let id = sim.next_piece;
        sim.pieces.push(Piece {
            addressee: Some(2),
            ..Piece::new(
                id,
                Kind::Letters,
                cargo::Look::new(cargo::Origin::Wreck, 9),
                spot.hold(),
            )
        });
        let spot = cargo::first_fit(sim.rooms(), sim.pieces(), u32::MAX, Kind::CheeseWheel)
            .expect("room for cheese");
        sim.pieces.push(Piece {
            rot: 7,
            ..Piece::new(id + 1, Kind::CheeseWheel, cargo::Look::PLAIN, spot.hold())
        });
        sim.next_piece += 2;
        let save = sim.save_string();
        assert!(save.contains(&format!("piece {id} {} 101 9 2 0 ", Kind::Letters.index())));
        let restored = Sim::from_save(&save).expect("it parses");
        assert_eq!(restored.pieces, sim.pieces);
        assert!(restored.pieces.iter().any(Piece::dead_letter));
    }

    /// **The discovery ledger keeps its highest kind**: the last kind
    /// learned at a station comes back from the save, and a ledger with a
    /// bit past the last kind is malformed rather than quietly dropped.
    #[test]
    fn the_familiar_line_keeps_the_highest_kind() {
        let mut sim = Sim::new(9);
        let last = Kind::ALL[KIND_COUNT - 1];
        sim.familiar[0].insert(last);
        let save = sim.save_string();
        let restored = Sim::from_save(&save).expect("own save parses");
        assert!(restored.familiar[0].contains(last));
        assert_eq!(restored.familiar, sim.familiar);

        let line = save
            .lines()
            .find(|l| l.starts_with("familiar "))
            .expect("familiar line");
        let past = format!("{:x}{}", 1 << (KIND_COUNT % 4), "0".repeat(KIND_COUNT / 4));
        let mut tokens: Vec<&str> = line.split(' ').collect();
        tokens[1] = &past;
        let mangled = save.replacen(line, &tokens.join(" "), 1);
        assert!(
            matches!(Sim::from_save(&mangled), Err(SaveError::Parse { .. })),
            "a kind past the last parsed"
        );
    }

    /// **A save from any other version is refused, whole.** Nothing here
    /// reads an older document; the frontend starts a new run instead
    /// (`docs/DESIGN_REVIEW.md`). So this build's own save, re-dated, is
    /// refused as a version even though every line in it would parse.
    /// The defaults that let an older line run short went with the
    /// versions that wrote them: a ship line without its stoke and a
    /// parade line without its comet are malformed, not old.
    #[test]
    fn a_save_from_any_other_version_is_refused() {
        let save = Sim::new(9).save_string();
        for header in ["STV4", "STV25", "STV26", "STV27", "STV29"] {
            assert_eq!(
                Sim::from_save(&save.replacen(MAGIC, header, 1)).err(),
                Some(SaveError::UnsupportedVersion),
                "{header} was read"
            );
        }
        for (needle, short) in [
            ("\nship docked 6 - 0\n", "\nship docked 6 -\n"),
            ("\nparade - -\n", "\nparade -\n"),
        ] {
            let mangled = save.replacen(needle, short, 1);
            assert_ne!(mangled, save, "needle {needle:?} not found in save");
            assert!(
                matches!(Sim::from_save(&mangled), Err(SaveError::Parse { .. })),
                "{short:?} parsed anyway"
            );
        }
    }

    /// **A save keeps a piece where furniture now stands.** A net is
    /// code, and a footing painted under a counter after a save was
    /// written (`hosts::Build::footing`) turns ground a rug was laid on
    /// and a crate stood on into ground that refuses both. Neither line
    /// lies: the ground moved under them. The save loads with both where
    /// they were, and the rules refuse only the next berth.
    #[test]
    fn a_piece_on_ground_a_footing_now_refuses_still_loads() {
        let mut sim = Sim::new(3);
        let refused = net()
            .cells()
            .filter(|&(x, y, tile)| {
                tile == Tile::Fixture
                    && net().fixture_at(x, y).is_none()
                    && net()
                        .surface_of(x, y)
                        .is_some_and(|surf| surf.plane == Plane::Floor)
            })
            .map(|(x, y, _)| (x, y))
            .collect::<Vec<_>>();
        let spot = |kind: Kind, (x, y): (u8, u8)| {
            cargo::anchored(net(), kind, fine(x), fine(y)).map(|(x, y, turn)| cargo::Spot {
                room: SHIP,
                x,
                y,
                turn,
            })
        };
        let rug = refused
            .iter()
            .filter_map(|&cell| spot(Kind::Rug, cell))
            .find(|&rug| {
                cargo::dressing_check(sim.rooms(), Kind::Rug, rug) == Err(cargo::Violation::Fixture)
                    && cargo::dressing_ground(sim.rooms(), Kind::Rug, rug).is_ok()
            });
        let crate_ = refused
            .iter()
            .filter_map(|&cell| spot(Kind::EWaste, cell))
            .find(|&spot| {
                cargo::placement_check(sim.rooms(), sim.pieces(), u32::MAX, Kind::EWaste, spot)
                    == Err(cargo::Violation::Fixture)
            });
        let (rug, crate_) = rug
            .zip(crate_)
            .expect("the helm's footing refuses a rug and a crate");
        let id = sim.next_piece;
        for (offset, kind, loc) in [(0, Kind::Rug, rug.laid()), (1, Kind::EWaste, crate_.hold())] {
            sim.pieces.push(Piece {
                id: id + offset,
                kind,
                look: crate::sim::cargo::Look::PLAIN,
                addressee: None,
                rot: 0,
                loc,
            });
        }
        sim.next_piece += 2;
        let save = sim.save_string();
        let restored = Sim::from_save(&save).expect("a footing moved under the board");
        assert_eq!(restored.pieces, sim.pieces);
    }

    /// **A berth off the grid and off square survives the trip to the
    /// unit**: the document carries the fine centre and the turn, and the
    /// reader takes them as written — a seventh of a turn comes back a
    /// seventh of a turn, not the nearest anything.
    #[test]
    fn an_odd_berth_round_trips() {
        let mut sim = Sim::new(3);
        let vial = sim
            .pieces
            .iter()
            .position(|piece| piece.kind == Kind::EWaste)
            .expect("the starter e-waste");
        let id = sim.pieces[vial].id;
        let (dx, dy) = deck(2, 3);
        let spot = cargo::Spot {
            room: SHIP,
            x: fine(dx) + 5,
            y: fine(dy) + 11,
            turn: cargo::Turn(9362),
        };
        assert!(
            super::super::placement_legal(sim.rooms(), sim.pieces(), id, Kind::EWaste, spot),
            "the fixture's berth is a legal one"
        );
        sim.pieces[vial].loc = spot.lifted(37);
        let save = sim.save_string();
        assert!(
            save.contains(&format!("piece {id} {} ", Kind::EWaste.index()))
                && save.contains(&format!(" hold 0 {} {} 9362 37\n", spot.x, spot.y)),
            "the line carries the fine berth, its turn and its lift"
        );
        let restored = Sim::from_save(&save).expect("an odd board loads");
        assert_eq!(restored.pieces, sim.pieces);
        assert_eq!(restored.save_string(), save);
    }

    /// **A lift survives the trip on every class of chart, up to the cap
    /// and not a unit past it** (docs/BAY.md, "Lift"): a vial on top of
    /// the room, a painting carried out from its wall to the far side of
    /// the room, and a pendant lowered to the deck all come back where
    /// they stood, and the same lines a unit higher are a body through
    /// the room's own fabric, which no board the game builds can hold.
    #[test]
    fn a_lift_round_trips_to_the_cap_and_no_further() {
        for (kind, at) in [
            (Kind::FineWine, deck(2, 2)),
            (Kind::Painting, wall(2, 1)),
            (Kind::CeilingLamp, on(Plane::Ceiling, 2, 2)),
        ] {
            let mut sim = Sim::new(3);
            let (spot, _) = tokens(kind, at);
            let surf = cargo::Foot::of(net(), kind, spot.x, spot.y, spot.turn)
                .and_then(|foot| foot.chart(net()))
                .expect("on a chart");
            let cap = cargo::lift_cap(net(), kind, surf);
            assert!(cap > 0, "{kind:?} has nowhere to be lifted to");
            let id = sim.next_piece;
            sim.pieces.push(Piece {
                id,
                kind,
                look: crate::sim::cargo::Look::PLAIN,
                addressee: None,
                rot: 0,
                loc: spot.lifted(cap),
            });
            sim.next_piece += 1;
            let save = sim.save_string();
            let restored = Sim::from_save(&save).expect("a lifted board loads");
            assert_eq!(restored.pieces, sim.pieces, "{kind:?} came back elsewhere");
            let line = format!(" {} {cap}\n", spot.turn.0);
            let past = format!(" {} {}\n", spot.turn.0, cap + 1);
            let at_cap = save
                .lines()
                .find(|line| line.starts_with(&format!("piece {id} ")))
                .expect("the lifted line")
                .to_owned();
            assert!(
                save.contains(&line),
                "{kind:?}'s line carries no cap: {at_cap}"
            );
            let mangled = save.replacen(
                &format!("{at_cap}\n"),
                &format!("{at_cap}\n").replace(&line, &past),
                1,
            );
            assert_ne!(mangled, save, "the lift was not where the line said");
            assert!(
                Sim::from_save(&mangled).is_err(),
                "{kind:?} a unit past its cap loaded"
            );
        }
    }

    #[test]
    fn lying_berth_lines_fail_safe() {
        let (_, save, cabinet, at) = furnished();
        let rug = tokens(Kind::Rug, deck(0, 3)).1;
        let coat = tokens(Kind::LuminousPaint, wall(2, 2)).1;
        let doorway = gutter();
        let (cols, rows) = net().grid();
        // The wine is kind 4.
        let vial_line = format!("piece {} 4 100 0 - 0 hold {at}", cabinet + 1);
        assert!(save.contains(&vial_line), "vial line changed shape");
        for (needle, bad) in [
            // A cubby, which no cabinet has any more: the line is not a
            // berth at all.
            (
                vial_line.clone(),
                format!("piece {} 4 100 0 - 0 stow {cabinet} 0", cabinet + 1),
            ),
            // A standing berth on a doorway.
            (
                vial_line,
                format!(
                    "piece {} 4 100 0 - 0 hold {SHIP} {} {} 0 0",
                    cabinet + 1,
                    fine(doorway.0) + FINE / 2,
                    fine(doorway.1) + FINE / 2
                ),
            ),
            // A laid non-covering (the couch, index 27, for the rug, 39).
            (
                format!("piece {} 39 100 0 - 0 laid {rug}", cabinet + 3),
                format!("piece {} 27 100 0 - 0 laid {rug}", cabinet + 3),
            ),
            // A rug up the wall.
            (
                format!("piece {} 39 100 0 - 0 laid {rug}", cabinet + 3),
                format!(
                    "piece {} 39 100 0 - 0 laid {}",
                    cabinet + 3,
                    tokens(Kind::Rug, wall(2, 1)).1
                ),
            ),
            // A coat off the grid entirely: no chart under its centre,
            // in the net's far corner, which the cross never reaches.
            (
                format!("piece {} 17 100 0 - 0 laid {coat}", cabinet + 4),
                format!(
                    "piece {} 17 100 0 - 0 laid 0 {} {} 0",
                    cabinet + 4,
                    fine(cols - 1) + FINE / 2,
                    fine(rows - 1) + FINE / 2
                ),
            ),
        ] {
            let mangled = save.replacen(&needle, &bad, 1);
            assert_ne!(mangled, save, "needle {needle:?} not found in save");
            assert!(Sim::from_save(&mangled).is_err(), "{bad:?} parsed anyway");
        }
    }
}
