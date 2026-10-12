//! The economy that survived its interface.
//!
//! The pads, the eagerness dial, patience, the fog, the accept lever and
//! the whole desk-scale counter are gone (docs/ROOMS.md, "The decision").
//! What is here is *economy*, not interface, and it keeps working
//! unchanged behind the new flow: [`VALUE`], the per-visit ±1 jitter, the
//! wants row, the
//! well-lit-art bonus, and the arithmetic a room does when it answers a
//! proposal with goods.
//!
//! Each dock generates a fresh visit — stock leaning toward what the
//! station produces, a jittered copy of its value table, and a top-three
//! wants list — all derived from `splitmix(seed, station, visit)`, so a
//! save can rebuild the whole thing without storing it. The persistent
//! run RNG is spent only on cosmetic variant rolls.

use super::cargo::{Category, KIND_COUNT, Kind, Loc, MAIL_AT_ADDRESS, Piece, Tag};
use super::map::{GUILD, HERMITAGE, NEPTUNE, POI_COUNT, PoiId, SATURN};
use super::room::{ChartId, RoomId, Rooms, Tile};
use super::splitmix;

/// One station visit's trading state.
///
/// Regenerated per dock, rebuilt on load — and now nothing but the
/// derived facts, because the offer is goods on tiles rather than a
/// needle with a state machine behind it.
///
/// Deliberately currency-free: nothing here (or anywhere in the public
/// API) is a player-visible balance. Values stay internal and trades
/// settle piece-for-piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Barter {
    pub station: PoiId,
    /// How many times this station has been visited, 1-based.
    pub visit: u32,
    /// Top-three kinds the station values this visit, with 1–3 want pips.
    pub wants: [(Kind, u8); 3],
}

/// How much each station values each kind, `0..=6` (docs/ECONOMY.md,
/// 4.1, transposed).
///
/// Rows follow map order (Venus, Earth, Mars, Jupiter, Uranus, Neptune,
/// Guild, Saturn, Hermitage, comet, `???`), columns follow [`Kind::index`]
/// order. **A zero is produce**: a station stocks the kinds it values at
/// nothing, so a zero is where a kind enters the world. Junk has no zero
/// anywhere — no station makes rubbish — and comes aboard only with the
/// yard, the derelicts and the events. Every trading row keeps at least
/// three kinds at 2 or above, so the wants list survives the ±1 jitter;
/// both suspicious columns are 4 everywhere but Venus, which exports the
/// crates, and the Guild, which seizes rather than pays (pinned to zero in
/// [`visit_values`]). The comet and `???` never open a trade room, so
/// their rows are placeholders kept valid for the invariants above.
///
/// Mail (`Letters`, `Parcel`) is priced here everywhere but its own
/// address, where it is worth [`MAIL_AT_ADDRESS`] — twice that for a dead
/// letter ([`piece_value`]).
// Kept tabular by hand: one block per station, one line per stretch of
// kinds (in `Kind` order), is how this table is read and tuned.
#[rustfmt::skip]
pub const VALUE: [[u8; KIND_COUNT]; POI_COUNT] = [
    // Venus
    [
        4, 1, 1, 5, 0, 4, 3, 1, 1, 1, 6, 2, 2, 1, 2, 1, 3, 5, // food, water, metal, gems, chemicals, fuel, paint
        1, 2, 2, 1, 5, 4, 1, 1, 1, // electronics, ship parts, science, tools
        3, 2, 2, 2, 2, 2, 4, 4, 4, 0, 0, 2, 0, 0, 5, 0, 2, 1, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 3, 0, 1, 4, 6, 4, 1, 5, // mail, chips, mysteries, fluff, casino
        1, 1, 1, 1, 1, 1, 1, 1, // junk
        3, // contraband
    ],
    // Earth
    [
        1, 1, 1, 1, 3, 6, 5, 5, 5, 3, 3, 3, 3, 4, 3, 6, 0, 3, // food, water, metal, gems, chemicals, fuel, paint
        5, 5, 4, 3, 2, 2, 0, 0, 0, // electronics, ship parts, science, tools
        0, 0, 0, 0, 0, 3, 0, 0, 0, 4, 4, 0, 3, 3, 4, 5, 5, 4, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 3, 4, 1, 4, 3, 2, 1, 3, // mail, chips, mysteries, fluff, casino
        1, 1, 1, 2, 2, 2, 2, 1, // junk
        4, // contraband
    ],
    // Mars
    [
        0, 0, 0, 0, 1, 5, 4, 5, 3, 3, 1, 4, 5, 3, 3, 3, 4, 2, // food, water, metal, gems, chemicals, fuel, paint
        3, 3, 3, 4, 2, 1, 3, 3, 3, // electronics, ship parts, science, tools
        2, 3, 3, 3, 3, 3, 3, 3, 3, 1, 2, 4, 2, 1, 0, 4, 6, 5, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 3, 4, 1, 4, 2, 1, 1, 1, // mail, chips, mysteries, fluff, casino
        2, 2, 1, 2, 2, 2, 1, 3, // junk
        5, // contraband
    ],
    // Jupiter
    [
        4, 3, 3, 4, 3, 4, 3, 5, 2, 2, 2, 3, 3, 0, 0, 3, 2, 2, // food, water, metal, gems, chemicals, fuel, paint
        0, 0, 1, 2, 3, 2, 3, 3, 2, // electronics, ship parts, science, tools
        3, 3, 3, 3, 2, 3, 3, 3, 3, 4, 4, 2, 3, 3, 3, 3, 2, 2, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 1, 4, 1, 4, 4, 1, 1, 3, // mail, chips, mysteries, fluff, casino
        1, 1, 1, 1, 2, 1, 3, 1, // junk
        3, // contraband
    ],
    // Uranus
    [
        3, 4, 4, 2, 2, 0, 1, 2, 1, 1, 0, 0, 0, 2, 2, 0, 2, 0, // food, water, metal, gems, chemicals, fuel, paint
        2, 3, 3, 3, 3, 3, 5, 5, 4, // electronics, ship parts, science, tools
        3, 3, 3, 3, 3, 4, 3, 3, 3, 3, 3, 2, 3, 2, 2, 3, 2, 2, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 1, 4, 1, 4, 4, 1, 1, 2, // mail, chips, mysteries, fluff, casino
        1, 1, 1, 1, 1, 1, 1, 1, // junk
        3, // contraband
    ],
    // Neptune
    [
        3, 4, 5, 2, 2, 3, 2, 0, 0, 1, 2, 0, 2, 3, 4, 3, 2, 4, // food, water, metal, gems, chemicals, fuel, paint
        2, 3, 3, 4, 1, 1, 5, 5, 4, // electronics, ship parts, science, tools
        3, 3, 3, 3, 3, 4, 4, 4, 4, 3, 3, 2, 4, 2, 3, 3, 2, 2, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 1, 4, 1, 4, 3, 2, 1, 2, // mail, chips, mysteries, fluff, casino
        1, 1, 2, 1, 2, 2, 1, 1, // junk
        5, // contraband
    ],
    // Guild
    [
        3, 2, 3, 3, 4, 3, 4, 4, 1, 2, 3, 2, 4, 3, 2, 3, 1, 1, // food, water, metal, gems, chemicals, fuel, paint
        5, 4, 4, 3, 2, 1, 2, 2, 1, // electronics, ship parts, science, tools
        2, 2, 2, 2, 1, 2, 1, 1, 1, 2, 2, 1, 1, 3, 1, 3, 0, 0, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 0, 0, 1, 0, 5, 1, 1, 2, // mail, chips, mysteries, fluff, casino
        1, 1, 1, 1, 2, 1, 2, 1, // junk
        0, // contraband
    ],
    // Saturn
    [
        3, 4, 5, 2, 3, 0, 1, 2, 1, 6, 3, 2, 2, 3, 3, 4, 3, 3, // food, water, metal, gems, chemicals, fuel, paint
        3, 3, 0, 0, 0, 0, 3, 3, 4, // electronics, ship parts, science, tools
        0, 2, 0, 3, 3, 0, 0, 0, 3, 3, 3, 0, 3, 4, 3, 4, 2, 2, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 1, 4, 1, 4, 3, 1, 1, 3, // mail, chips, mysteries, fluff, casino
        2, 3, 2, 2, 3, 4, 4, 1, // junk
        6, // contraband
    ],
    // Hermitage
    [
        3, 2, 1, 4, 2, 3, 4, 1, 2, 1, 2, 3, 1, 1, 2, 1, 2, 4, // food, water, metal, gems, chemicals, fuel, paint
        1, 1, 1, 2, 1, 2, 3, 2, 3, // electronics, ship parts, science, tools
        6, 4, 4, 4, 4, 5, 3, 3, 3, 3, 5, 2, 5, 2, 0, 2, 1, 1, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 1, 4, 2, 4, 2, 3, 1, 1, // mail, chips, mysteries, fluff, casino
        1, 2, 2, 1, 1, 1, 1, 2, // junk
        1, // contraband
    ],
    // comet (no trade)
    [
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // food, water, metal, gems, chemicals, fuel, paint
        2, 2, 2, 2, 2, 2, 2, 2, 2, // electronics, ship parts, science, tools
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 2, 4, 2, 4, 2, 2, 1, 2, // mail, chips, mysteries, fluff, casino
        1, 1, 1, 1, 1, 1, 1, 1, // junk
        2, // contraband
    ],
    // ??? (no trade)
    [
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // food, water, metal, gems, chemicals, fuel, paint
        2, 2, 2, 2, 2, 2, 2, 2, 2, // electronics, ship parts, science, tools
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // furniture, lights, decor, plants, medicine, weapons
        1, 2, 2, 4, 2, 4, 2, 2, 1, 2, // mail, chips, mysteries, fluff, casino
        1, 1, 1, 1, 1, 1, 1, 1, // junk
        2, // contraband
    ],
];

/// **What the gas station's vending shelf pays** (docs/ECONOMY.md, 4.3).
///
/// A bag of rubbish or a stack of boxes into its bins, one each, against
/// a shelf of snacks (its produce, at nothing) and a drum of oil.
/// Everything else is worth nothing to it.
pub const PUMP_VALUE: [u8; KIND_COUNT] = {
    let mut row = [0_u8; KIND_COUNT];
    row[Kind::TrashBag.index()] = 1;
    row[Kind::EmptyBoxes.index()] = 1;
    row[Kind::OilDrum.index()] = 1;
    row
};

/// Ceiling for jittered per-visit values.
const VALUE_MAX: u8 = 6;

/// Fewest goods a station puts out.
const STOCK_MIN: usize = 2;

/// Most goods a station puts out in one visit.
const STOCK_MAX: usize = 4;

/// Chance a stock roll picks from the station's produce, in tenths.
const PRODUCE_CHANCE: u64 = 7;

/// Chance denominator for the crate offer where the crates are produce
/// (Venus, docs/ECONOMY.md 4.4): one visit in two. Still one crate at a
/// time and never while one rides aboard, because the singleton is the
/// crate's own rule.
const EXPORT_CRATE_CHANCE: u64 = 2;

/// **The outer ring's shady places** and how often each has a ruin
/// fragment under the counter, as a chance denominator (docs/ECONOMY.md,
/// 4.3): Saturn's ring-barons, who harvest the derelicts and sell whatever
/// the rings give up, one visit in three; and Neptune, whose broken moons
/// nobody watches, one in five. The derelicts themselves are richer still
/// (`encounter::FRAGMENT_CHANCE`). Nowhere else but Venus deals in
/// fragments over a counter.
pub(crate) const SHADY: [(PoiId, u64); 2] = [(SATURN, 3), (NEPTUNE, 5)];

/// The crate offer's chance denominator at `station`, if it makes one at
/// all; with `fenced` (contraband aboard) a shady place always does —
/// bring the black market what it wants and it shows you what it keeps
/// out of sight.
fn crate_chance(station: PoiId, fenced: bool) -> Option<u64> {
    if station != GUILD && VALUE[usize::from(station)][Kind::SuspiciousCrate.index()] == 0 {
        return Some(EXPORT_CRATE_CHANCE);
    }
    SHADY
        .iter()
        .find(|&&(shady, _)| shady == station)
        .map(|&(_, chance)| if fenced { 1 } else { chance })
}

/// Stream salts under the visit hash, so the crate roll, the stock count,
/// and each stocked kind draw independent values.
const SALT_CRATE: u64 = 1;
const SALT_COUNT: u64 = 2;
const SALT_KIND: u64 = 0x100;
const SALT_MYSTERY: u64 = 0x200;
const SALT_MAIL: u64 = 0x300;

/// Chance denominator for the shelf's mail channel (docs/ECONOMY.md, 4.3):
/// one visit in four, a letter or a parcel for somewhere else.
const MAIL_CHANCE: u64 = 4;

/// **Where a piece of mail is going**: one of the trading points of interest
/// (the planets, the Guild, Saturn and the Hermitage), never `from`, drawn
/// from `hash` salted with `i`. The comet and ??? get no post.
#[must_use]
pub(crate) fn address(hash: u64, from: Option<PoiId>, i: u64) -> PoiId {
    let post: Vec<PoiId> = (0..=HERMITAGE).filter(|&poi| Some(poi) != from).collect();
    post[(splitmix(hash, i) % post.len() as u64) as usize]
}

/// This visit's value table: the station row jittered by ±1 per kind,
/// clamped to `0..=6`. Pure, so saves rebuild it instead of storing it.
/// One pin: the Guild's crate valuation stays zero — it seizes crates at
/// the dock, it never pays for them.
#[must_use]
pub(crate) fn visit_values(seed: u64, station: PoiId, visit: u32) -> [u8; KIND_COUNT] {
    let h = visit_hash(seed, station, visit);
    let mut values = [0_u8; KIND_COUNT];
    for (k, value) in values.iter_mut().enumerate() {
        let base = VALUE[usize::from(station)][k];
        *value = if station == GUILD
            && (k == Kind::SuspiciousCrate.index() || k == Kind::VeryMysteriousCrate.index())
        {
            0
        } else {
            match splitmix(h, k as u64) % 3 {
                0 => base.saturating_sub(1),
                1 => base,
                _ => (base + 1).min(VALUE_MAX),
            }
        };
    }
    values
}

/// This visit's derived state: the wants row, and nothing else.
#[must_use]
pub(crate) fn open(seed: u64, station: PoiId, visit: u32) -> Barter {
    Barter {
        station,
        visit,
        wants: wants(&visit_values(seed, station, visit)),
    }
}

/// What a station puts on its `Stock` tiles this visit, in tile order.
///
/// Two to four goods, each 70% from the station's produce and 30%
/// uniform over the rest of the shelf goods ([`shelf_good`]); crates
/// never come from those rolls, and contraband only from the Guild's own.
/// A ruin fragment (the suspicious crate) is offered only where they are
/// sold at all (docs/ECONOMY.md, 4.3): at Venus, which exports them, one
/// visit in two, and at the outer ring's shady places ([`SHADY`]) one in
/// three or five — every visit, with contraband aboard to trade for it.
/// Never while `aboard` already carries one anywhere, and never at the
/// Guild: fragments flow in from the edges and home to the hangar.
/// `cap` is the room's own tile count, so the slot count is the room's,
/// not a fixed four.
#[must_use]
pub(crate) fn stock_kinds(
    seed: u64,
    station: PoiId,
    visit: u32,
    aboard: &[Piece],
    karma: u32,
    paraded: bool,
    cap: usize,
) -> Vec<Kind> {
    let h = visit_hash(seed, station, visit);
    let room = cap.min(STOCK_MAX);

    let crate_aboard = aboard
        .iter()
        .any(|piece| matches!(piece.kind.tag(), Some(Tag::Suspicious)));
    let fenced = aboard.iter().any(|piece| piece.kind == Kind::Contraband);
    let offer_crate = !crate_aboard
        && crate_chance(station, fenced)
            .is_some_and(|chance| splitmix(h, SALT_CRATE) % chance == 0);

    let mut goods = Vec::new();
    if offer_crate && goods.len() < room {
        goods.push(Kind::SuspiciousCrate);
    }
    // After the Grand Parade, mysterious crates trickle onto ordinary
    // shelves: whatever the hangar was counting, the counting continues.
    if paraded && station != GUILD && splitmix(h, SALT_MYSTERY) % 4 == 0 && goods.len() < room {
        goods.push(Kind::MysteriousCrate);
    }
    // The mail channel: one visit in four, a letter or a parcel addressed
    // to somewhere else (the caller addresses it, [`address`]). Not at the
    // Hermitage, which puts nothing out for strangers.
    if station != HERMITAGE && splitmix(h, SALT_MAIL) % MAIL_CHANCE == 0 && goods.len() < room {
        goods.push(if splitmix(h, SALT_MAIL + 1) % 2 == 0 {
            Kind::Letters
        } else {
            Kind::Parcel
        });
    }
    let span = (STOCK_MAX - STOCK_MIN) as u64 + 1;
    let count = if station == HERMITAGE {
        // The gift economy: the hermits put nothing out for strangers,
        // and one good per two pieces ever gifted to them — generosity
        // comes back, slowly, and never as a transaction.
        (karma as usize / 2).min(STOCK_MAX)
    } else {
        STOCK_MIN + (splitmix(h, SALT_COUNT) % span) as usize
    };
    // The crate takes a tile, so ordinary goods yield rather than overflow.
    let count = count.min(room.saturating_sub(goods.len()));
    for i in 0..count {
        goods.push(stock_kind(station, splitmix(h, SALT_KIND + i as u64)));
    }
    goods
}

/// Gifted value that saturates the accept cue's celebration. The deal
/// *sound* scales with what was given.
const GIFT_WARMTH: f32 = 8.0;

/// What lamplight adds to a well-lit painting's price.
pub(crate) const LIT_BONUS: u8 = 1;

/// The markup a room adds to each piece of its own stock, so even
/// worthless goods are never free.
pub(crate) const STOCK_MARKUP: u32 = 1;

/// Whether `piece` is a painting shown in good light. On an ordinary
/// berth that is literal: its footprint reads
/// [`super::cargo::lit_within_reach`]. On a calling room's offer area —
/// the only place valuation actually prices — the piece is appraised
/// under the ship's own lamplight, so any lamp lit aboard counts.
fn well_lit(rooms: &Rooms, piece: &Piece, pieces: &[Piece]) -> bool {
    if piece.kind != Kind::Painting || !matches!(piece.loc, Loc::Hold { .. }) {
        return false;
    }
    if super::cargo::berth_tile(rooms, piece.kind, piece.loc) == Some(Tile::Offer) {
        return pieces.iter().any(|other| {
            matches!(other.loc, Loc::Hold { room, .. } if rooms.riding(room))
                && super::cargo::lamp_burning(rooms, pieces, other)
        });
    }
    let Some((room, foot)) = super::cargo::Foot::at(rooms, piece) else {
        return false;
    };
    rooms
        .net(room)
        .is_some_and(|host| super::cargo::lit_within_reach(host, pieces, room, foot))
}

/// One piece's worth under this visit's table at `station` (`None` for a
/// counter that is no station, the pump's): its kind's jittered value,
/// plus [`LIT_BONUS`] for a painting under lamplight. The single per-piece
/// pricing rule; both sides of a deal read it, so well-lit art is dearer
/// to buy exactly as it is richer to sell.
///
/// Two pieces are priced off their own row (docs/ECONOMY.md, 4.1 and 5):
/// **mail at its own address** is worth [`MAIL_AT_ADDRESS`], and a dead
/// letter counts as two deliveries, as the Guild counts a very mysterious
/// crate four times; and **spoiled food** is rubbish in all but shape,
/// priced as a bag of it is there.
#[must_use]
pub(crate) fn piece_value(
    rooms: &Rooms,
    piece: &Piece,
    pieces: &[Piece],
    values: &[u8; KIND_COUNT],
    station: Option<PoiId>,
) -> u32 {
    if piece.addressee.is_some() && piece.addressee == station {
        let deliveries = if piece.dead_letter() { 2 } else { 1 };
        return u32::from(MAIL_AT_ADDRESS) * deliveries;
    }
    if piece.spoiled() {
        return u32::from(values[Kind::TrashBag.index()]);
    }
    let value = u32::from(values[piece.kind.index()]);
    if well_lit(rooms, piece, pieces) {
        value + u32::from(LIT_BONUS)
    } else {
        value
    }
}

/// The pile a room composes in answer to a proposal.
///
/// Candidates are `(piece id, asking price, marked)`; the room takes the
/// best pile its own stock offers that the proposal's value covers,
/// **preferring marked kinds** and breaking ties deterministically (dearer
/// first, then by piece id). Greedy on a handful of goods is the whole
/// arithmetic; nothing here is a search.
#[must_use]
pub(crate) fn compose(budget: u32, candidates: &[(u32, u32, bool)]) -> Vec<u32> {
    let mut order: Vec<(u32, u32, bool)> = candidates.to_vec();
    order.sort_by_key(|&(id, cost, marked)| (!marked, std::cmp::Reverse(cost), id));
    let mut spent = 0_u32;
    let mut taken = Vec::new();
    for (id, cost, _) in order {
        if spent + cost <= budget {
            spent += cost;
            taken.push(id);
        }
    }
    taken.sort_unstable();
    taken
}

/// Generosity of the concluded deal in `0..=1`, for the accept cue's
/// gain: the overshoot past what was taken, or the gifted value itself
/// for a pure gift. A pegged offer must not make every token gift sound
/// lavish, so the two scales stay separate.
#[must_use]
pub(crate) fn deal_value(given: u32, taken: u32) -> f32 {
    if taken > 0 {
        (given as f32 / taken as f32 - 1.0).clamp(0.0, 1.0)
    } else {
        (given as f32 / GIFT_WARMTH).clamp(0.0, 1.0)
    }
}

/// One hash per (seed, station, visit) triple, the root of everything a
/// visit derives.
const fn visit_hash(seed: u64, station: PoiId, visit: u32) -> u64 {
    splitmix(splitmix(seed, station as u64), visit as u64)
}

/// Top-three valued kinds this visit, zeros excluded, ties broken by kind
/// index; pips `ceil(value / 2)`, so `1..=3`.
fn wants(values: &[u8; KIND_COUNT]) -> [(Kind, u8); 3] {
    let mut order: Vec<usize> = (0..KIND_COUNT).filter(|&k| values[k] > 0).collect();
    order.sort_by_key(|&k| (std::cmp::Reverse(values[k]), k));
    debug_assert!(order.len() >= 3, "VALUE rows must survive jitter, see doc");
    let want = |k: usize| (Kind::ALL[k], values[k].div_ceil(2));
    [want(order[0]), want(order[1]), want(order[2])]
}

/// **Whether `kind` may stand on an ordinary shelf** (docs/ECONOMY.md, 4):
/// everything but what enters the world through a door of its own.
/// Rubbish comes with the yard and the derelicts, mail with the
/// derelicts, the mysteries with the comet, the derelicts, ??? and the
/// crate offer, the casino's goods with the casino, comet ice with the
/// comet, and scrap with the meteors — no station makes any of them.
const fn shelf_good(kind: Kind) -> bool {
    !matches!(
        kind.category(),
        Category::Junk | Category::Mail | Category::Mystery | Category::Casino
    ) && !matches!(kind, Kind::CometIce | Kind::ScrapAlloy)
}

/// One stocked kind from one roll: 70% the station's produce (base value
/// zero), 30% uniform over the other shelf goods. Only [`shelf_good`]s
/// are on either branch, which keeps the crates on their own offer and
/// the rubbish off every shelf.
fn stock_kind(station: PoiId, roll: u64) -> Kind {
    let produce = |kind: Kind| shelf_good(kind) && VALUE[usize::from(station)][kind.index()] == 0;
    let has_produce = Kind::ALL.iter().any(|&kind| produce(kind));
    let from_produce = has_produce && roll % 10 < PRODUCE_CHANCE;
    // Contraband is the Guild's to fence: it never turns up on another
    // shelf by chance.
    let pool: Vec<Kind> = Kind::ALL
        .iter()
        .copied()
        .filter(|&kind| shelf_good(kind) && produce(kind) == from_produce)
        .filter(|&kind| kind != Kind::Contraband || from_produce)
        .collect();
    pool[((roll / 10) % pool.len() as u64) as usize]
}

/// Every cell of `room` whose tile reads `class`, in row-major order —
/// the order a room fills its own tiles, and the order the stoker reads
/// the hopper in.
#[must_use]
pub fn tiles_of(rooms: &Rooms, room: RoomId, class: Tile) -> Vec<(u8, u8)> {
    let Some(net) = rooms.net(room) else {
        return Vec::new();
    };
    net.cells()
        .filter(|&(_, _, tile)| tile == class)
        .map(|(x, y, _)| (x, y))
        .collect()
}

/// **A room's stock tiles in the order `kind` is shelved on them.**
///
/// A host may keep several shelves (Saturn's jewellery wall and its
/// furniture yard, the pump's gondola and oil bench), one to a chart.
/// A shelf that leans to `kind`'s category (`Chart::lean`) comes first
/// and one leaning to another category last. Between those, each piece
/// looks at them by size: a bulky piece — two cells or more on both
/// sides of its plan, a couch, a bed, a table — tries the roomiest shelf
/// first; anything smaller the snuggest, so the small goods keep off the
/// yard a couch needs. Within a shelf the order is [`tiles_of`]'s, and
/// with one shelf it is exactly that.
#[must_use]
pub fn stock_tiles(rooms: &Rooms, room: RoomId, kind: Kind) -> Vec<(u8, u8)> {
    let mut tiles = tiles_of(rooms, room, Tile::Stock);
    let Some(net) = rooms.net(room) else {
        return tiles;
    };
    let chart = |&(x, y): &(u8, u8)| net.locate(x, y).map(|(id, _, _)| id);
    let shelves: Vec<_> = tiles.iter().map(chart).collect();
    let size = |id| shelves.iter().filter(|&&other| other == id).count();
    let lean = |id: Option<ChartId>| match id.and_then(|id| net.charts[usize::from(id)].lean) {
        Some(category) if category == kind.category() => 0u8,
        Some(_) => 2,
        None => 1,
    };
    let (across, deep, _) = kind.extent();
    let bulky = across.min(deep) >= 2;
    // A stable sort: the shelf decides, the row-major order breaks ties.
    tiles.sort_by_cached_key(|tile| {
        let id = chart(tile);
        let n = size(id);
        (lean(id), if bulky { usize::MAX - n } else { n })
    });
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::cargo::{anchored, fine, placement_check};
    use crate::sim::hosts::Role;
    use crate::sim::room::{Host, PORT, Plane, SHIP};
    use crate::sim::testkit;

    /// Venus, the first row: wine, gilt, rugs and the crates.
    const VENUS: PoiId = 0;

    /// Saturn keeps two kinds of shelf: its furniture yard takes the
    /// bulky goods first, and the snuggest shelf the small ones.
    #[test]
    fn bulky_goods_go_to_the_roomiest_shelf() {
        let mut rooms = Rooms::new();
        let room = rooms.dock(Host::Saturn).expect("Saturn trades");
        let net = rooms.net(room).expect("Saturn has a space");
        let chart = |(x, y): (u8, u8)| net.locate(x, y).map(|(id, _, _)| id);
        let all = tiles_of(&rooms, room, Tile::Stock);
        let size = |id| all.iter().filter(|&&tile| chart(tile) == id).count();
        let first = |kind| chart(stock_tiles(&rooms, room, kind)[0]);
        let (couch, drum) = (first(Kind::Couch), first(Kind::WaterDrum));
        assert!(all.iter().all(|&tile| size(chart(tile)) <= size(couch)));
        assert!(all.iter().all(|&tile| size(chart(tile)) >= size(drum)));
        assert_ne!(couch, drum);
        assert_eq!(stock_tiles(&rooms, room, Kind::Bed).len(), all.len());
    }

    /// The pump's two shelves lean to their own goods: the cans to the
    /// oil bench though the gondola is roomier, the snacks to the
    /// gondola though the bench is snugger, and each overflows to the
    /// other.
    #[test]
    fn a_leaning_shelf_takes_its_own_goods_first() {
        let mut rooms = Rooms::new();
        let room = rooms.dock(Host::Pump).expect("the pump docks");
        let net = rooms.net(room).expect("the pump has a space");
        let lean = |tile: (u8, u8)| {
            net.locate(tile.0, tile.1)
                .and_then(|(id, _, _)| net.charts[usize::from(id)].lean)
        };
        let all = tiles_of(&rooms, room, Tile::Stock);
        for (kind, category) in [
            (Kind::OilDrum, Category::Fuel),
            (Kind::RationBricks, Category::Food),
        ] {
            let order = stock_tiles(&rooms, room, kind);
            assert_eq!(lean(order[0]), Some(category), "{kind:?}");
            assert_eq!(order.len(), all.len());
            assert_ne!(lean(order[order.len() - 1]), Some(category), "{kind:?}");
        }
    }

    /// A ship with the Guild's market docked, and that slot.
    fn stall() -> (Rooms, RoomId) {
        let mut rooms = Rooms::new();
        let trade = rooms.dock(Host::Guild).expect("the Guild trades");
        assert_eq!(trade, PORT);
        (rooms, trade)
    }

    /// The berth `kind` takes in `room` with its footprint's top-left on
    /// whole cell `(x, y)`, at the turn the game gives a body there.
    fn whole(rooms: &Rooms, room: RoomId, kind: Kind, x: u8, y: u8) -> Loc {
        let host = rooms.net(room).expect("attached");
        let (x, y, turn) = anchored(host, kind, fine(x), fine(y)).expect("on the net");
        Loc::Hold {
            room,
            x,
            y,
            turn,
            lift: 0,
        }
    }

    /// A piece at `loc`, id and variant immaterial to valuation.
    const fn piece(kind: Kind, loc: Loc) -> Piece {
        Piece {
            id: 0,
            kind,
            look: crate::sim::cargo::Look::PLAIN,
            addressee: None,
            rot: 0,
            loc,
        }
    }

    #[test]
    fn same_visit_regenerates_identically_and_the_next_differs() {
        let stock = |n| stock_kinds(42, VENUS, n, &[], 0, false, 5);
        assert_eq!(stock(3), stock(3));
        assert_eq!(visit_values(42, VENUS, 3), visit_values(42, VENUS, 3));
        assert_eq!(open(42, VENUS, 3), open(42, VENUS, 3));
        let differs = (4..10).any(|n| {
            stock(n) != stock(3) || visit_values(42, VENUS, n) != visit_values(42, VENUS, 3)
        });
        assert!(differs, "six later visits identical to visit 3");
    }

    #[test]
    fn values_jitter_within_one_of_base_and_guild_crate_stays_zero() {
        for station in 0..POI_COUNT as PoiId {
            for n in 1..40 {
                let values = visit_values(99, station, n);
                for (k, &value) in values.iter().enumerate() {
                    let base = VALUE[usize::from(station)][k];
                    assert!(value <= VALUE_MAX);
                    assert!(
                        i16::from(value).abs_diff(i16::from(base)) <= 1,
                        "kind {k} at station {station} jittered {base} -> {value}"
                    );
                }
                assert_eq!(
                    visit_values(99, GUILD, n)[Kind::SuspiciousCrate.index()],
                    0,
                    "the Guild never wants its crates back"
                );
            }
        }
    }

    /// **Every kind a station can roll onto its shelf must fit on one of
    /// its own.** `Sim::stock_in` drops a good it cannot berth, so a kind
    /// whose lore says a station sells it and whose footprint that
    /// station's shelves can never hold is a kind that is quietly never
    /// sold — the worst shape of bug, because the table reads fine.
    #[test]
    fn everything_a_station_can_stock_fits_a_shelf() {
        let mut misses = Vec::new();
        for station in 0..POI_COUNT as PoiId {
            let Some(host) = Host::at(station).filter(|host| host.role() == Role::Trade) else {
                continue;
            };
            let mut rollable: Vec<Kind> = vec![Kind::Letters, Kind::Parcel];
            for roll in 0..4096_u64 {
                let kind = stock_kind(station, roll);
                if !rollable.contains(&kind) {
                    rollable.push(kind);
                }
            }
            misses.extend(unshelvable(host, &rollable));
        }
        // The event places stock their own shelves too: a derelict's
        // salvage, and the pump's snacks and oil.
        let salvage: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|&kind| super::super::encounter::salvage_can_hold(kind))
            .collect();
        misses.extend(unshelvable(Host::Wreck, &salvage));
        misses.extend(unshelvable(
            Host::Pump,
            &[Kind::RationBricks, Kind::OilDrum],
        ));
        assert!(
            misses.is_empty(),
            "kinds rolled onto a shelf they can never stand on: {misses:?}"
        );
    }

    /// The kinds of `kinds` that `host`'s shelf can never hold: no stock
    /// tile on which the body is both legal and ruled the room's, by the
    /// tile under its middle — a couch set out by its corner has to land
    /// its middle on the stock too.
    fn unshelvable(host: Host, kinds: &[Kind]) -> Vec<(Host, Kind)> {
        let mut rooms = Rooms::new();
        let Some(room) = rooms.dock(host) else {
            return Vec::new();
        };
        let net = rooms.net(room).expect("attached");
        let shelf = tiles_of(&rooms, room, Tile::Stock);
        kinds
            .iter()
            .filter(|&&kind| {
                !shelf.iter().any(|&(x, y)| {
                    let corner = (fine(x), fine(y));
                    let Some(upright) = anchored(net, kind, corner.0, corner.1) else {
                        return false;
                    };
                    let across = crate::sim::cargo::turned_across(net, kind, corner, upright.2);
                    [Some(upright), across]
                        .into_iter()
                        .flatten()
                        .any(|(x, y, turn)| {
                            let loc = Loc::Hold {
                                room,
                                x,
                                y,
                                turn,
                                lift: 0,
                            };
                            placement_check(&rooms, &[], 0, kind, loc.spot()).is_ok()
                                && crate::sim::cargo::berth_tile(&rooms, kind, loc)
                                    == Some(Tile::Stock)
                        })
                })
            })
            .map(|&kind| (host, kind))
            .collect()
    }

    #[test]
    fn wants_skip_zero_valued_kinds_and_break_ties_by_index() {
        // Hand-authored head, zeros for the tail: the table appends, so
        // this stays honest as kinds are added.
        let mut values = [0_u8; KIND_COUNT];
        values[..9].copy_from_slice(&[2, 4, 4, 0, 1, 0, 0, 0, 6]);
        assert_eq!(
            wants(&values),
            [
                (Kind::StoneSlabs, 3),   // value 6
                (Kind::GrainSack, 2),    // value 4, lower index wins the tie
                (Kind::RationBricks, 2), // value 4
            ]
        );
        for station in 0..POI_COUNT as PoiId {
            for n in 1..30 {
                for (_, pips) in wants(&visit_values(7, station, n)) {
                    assert!((1..=3).contains(&pips), "pips {pips} out of range");
                }
            }
        }
    }

    /// The composition law: the room takes the best pile the proposal
    /// covers, marked kinds first, ties broken deterministically.
    #[test]
    fn a_room_composes_the_best_pile_the_proposal_covers() {
        // Budget 5 against three goods costing 4, 3, and 2.
        let candidates = [(10, 4, false), (11, 3, false), (12, 2, false)];
        assert_eq!(compose(5, &candidates), vec![10]);
        assert_eq!(compose(9, &candidates), vec![10, 11, 12]);
        assert_eq!(compose(0, &candidates), Vec::<u32>::new());
        // A mark jumps the queue: with the cheap one marked, the budget
        // buys it first and the dear one no longer fits.
        let marked = [(10, 4, false), (11, 3, false), (12, 2, true)];
        assert_eq!(compose(5, &marked), vec![11, 12]);
        // Ties break by id, always the same way.
        let tied = [(20, 3, false), (5, 3, false)];
        assert_eq!(compose(3, &tied), vec![5]);
    }

    #[test]
    fn a_well_lit_painting_prices_one_higher_on_the_offer_area() {
        let (rooms, trade) = stall();
        let mut values = [0_u8; KIND_COUNT];
        values[Kind::Painting.index()] = 3;
        let offer = tiles_of(&rooms, trade, Tile::Offer)[0];
        let art = piece(
            Kind::Painting,
            whole(&rooms, trade, Kind::Painting, offer.0, offer.1),
        );
        assert_eq!(piece_value(&rooms, &art, &[art], &values, None), 3);
        // A lamp lit aboard appraises the proposal one dearer.
        let net = rooms.net(SHIP).expect("the ship");
        let first = |plane: Plane| {
            net.cells()
                .find(|&(x, y, _)| net.surface_of(x, y).is_some_and(|s| s.plane == plane))
                .map(|(x, y, _)| (x, y))
                .expect("the ship has one")
        };
        let (lx, ly) = first(Plane::Ceiling);
        let lamp = piece(
            Kind::CeilingLamp,
            whole(&rooms, SHIP, Kind::CeilingLamp, lx, ly),
        );
        assert_eq!(piece_value(&rooms, &art, &[art, lamp], &values, None), 4);
        // Berthed aboard, the rule is literal adjacency instead: hung on
        // a wall, a lamp on a deckhead lights nothing.
        let (wx, wy) = first(Plane::Wall);
        let hung = piece(Kind::Painting, whole(&rooms, SHIP, Kind::Painting, wx, wy));
        assert_eq!(piece_value(&rooms, &hung, &[hung, lamp], &values, None), 3);
    }

    #[test]
    fn generosity_scales_the_celebration_but_never_past_one() {
        assert!((deal_value(4, 2) - 1.0).abs() < 1e-6);
        assert!((deal_value(3, 2) - 0.5).abs() < 1e-6);
        assert!(deal_value(2, 4) < 1e-6);
        // A pure gift reads by what was given, not by a ratio.
        assert!(deal_value(2, 0) < deal_value(6, 0));
    }

    #[test]
    fn stock_leans_toward_produce_and_ordinary_rolls_never_yield_crates() {
        let mut produce = 0_usize;
        let mut total = 0_usize;
        let mut kinds_seen = std::collections::BTreeSet::new();
        // A crate aboard suppresses the special offer, so every good
        // here comes from the ordinary rolls under test.
        let aboard = [piece(Kind::SuspiciousCrate, {
            let (x, y) = testkit::deck(0, 0);
            whole(&Rooms::new(), SHIP, Kind::SuspiciousCrate, x, y)
        })];
        for n in 1..200 {
            let stock = stock_kinds(0xFEED, VENUS, n, &aboard, 0, false, 5);
            assert!((STOCK_MIN..=STOCK_MAX).contains(&stock.len()));
            for kind in stock {
                assert_ne!(kind, Kind::SuspiciousCrate);
                assert!(!kind.junk(), "Venus stocked rubbish: {kind:?}");
                kinds_seen.insert(kind.index());
                produce += usize::from(VALUE[usize::from(VENUS)][kind.index()] == 0);
                total += 1;
            }
        }
        assert!(
            produce * 10 > total * 5,
            "only {produce}/{total} goods were Venus produce"
        );
        assert!(produce < total, "the 30% branch never fired");
        assert!(kinds_seen.len() >= 3, "stock lacks variety: {kinds_seen:?}");
    }

    #[test]
    fn fragments_are_sold_only_at_venus_and_the_shady_places() {
        let aboard_one = |kind: Kind| {
            [piece(kind, {
                let (x, y) = testkit::deck(0, 0);
                whole(&Rooms::new(), SHIP, kind, x, y)
            })]
        };
        let offers = |station: PoiId, aboard: &[Piece]| {
            (1..=600)
                .filter(|&n| {
                    let stock = stock_kinds(0xFEED, station, n, aboard, 0, false, 5);
                    let crates = stock
                        .iter()
                        .filter(|&&kind| kind == Kind::SuspiciousCrate)
                        .count();
                    assert!(
                        crates <= 1,
                        "visit {n} at {station} stocked {crates} crates"
                    );
                    crates == 1
                })
                .count()
        };
        // Venus makes them, and offers one every other visit.
        let at_venus = offers(VENUS, &[]);
        assert!(
            (240..=360).contains(&at_venus),
            "{at_venus}/600 crate offers at Venus is far from one in two"
        );
        // The shady places keep one under the counter, now and then.
        for (station, chance) in SHADY {
            let offered = offers(station, &[]);
            let expected = 600 / chance as usize;
            assert!(
                offered * 2 > expected && offered < expected * 2,
                "{offered}/600 crate offers at {station} is far from one in {chance}"
            );
            // Bring them contraband and they always bring one out.
            assert_eq!(offers(station, &aboard_one(Kind::Contraband)), 600);
        }
        // Nobody else deals in them over a counter, contraband or not.
        for station in 0..POI_COUNT as PoiId {
            if station == VENUS || SHADY.iter().any(|&(shady, _)| shady == station) {
                continue;
            }
            assert_eq!(offers(station, &[]), 0, "station {station} sold a fragment");
            assert_eq!(
                offers(station, &aboard_one(Kind::Contraband)),
                0,
                "station {station} sold a fragment for contraband"
            );
        }
        // One aboard anywhere suppresses the offer, even for contraband.
        let mut both = aboard_one(Kind::SuspiciousCrate).to_vec();
        both.extend(aboard_one(Kind::Contraband));
        assert_eq!(offers(VENUS, &both), 0, "Venus offered a second crate");
        for (station, _) in SHADY {
            assert_eq!(
                offers(station, &both),
                0,
                "{station} offered a second crate"
            );
        }
    }

    /// **Contraband is the Guild's to fence**: it is Guild produce, the
    /// Guild's shelf puts it out, and no other shelf ever rolls it.
    #[test]
    fn only_the_guild_fences_contraband() {
        assert_eq!(VALUE[usize::from(GUILD)][Kind::Contraband.index()], 0);
        let fenced = (1..=200)
            .filter(|&n| {
                stock_kinds(0xFEED, GUILD, n, &[], 0, false, 5).contains(&Kind::Contraband)
            })
            .count();
        assert!(
            fenced > 40,
            "the Guild fenced contraband on {fenced}/200 visits"
        );
        for station in 0..POI_COUNT as PoiId {
            if station == GUILD {
                continue;
            }
            for n in 1..=300 {
                assert!(
                    !stock_kinds(0xFEED, station, n, &[], 6, false, 5).contains(&Kind::Contraband),
                    "station {station} put contraband out on visit {n}"
                );
            }
        }
    }

    /// **The shelf's mail channel** (docs/ECONOMY.md, 4.3): one visit in
    /// four a market puts out a letter or a parcel, never two, and never at
    /// the Hermitage; and every address is somewhere that takes post and
    /// is not the sender.
    #[test]
    fn a_shelf_puts_out_post_one_visit_in_four() {
        for station in 0..=HERMITAGE {
            let mut posted = 0_usize;
            for n in 1..=800 {
                let stock = stock_kinds(0xFEED, station, n, &[], 0, false, 5);
                let mail = stock.iter().filter(|kind| kind.mail()).count();
                assert!(mail <= 1, "visit {n} at {station} stocked {mail} post");
                posted += mail;
            }
            if station == HERMITAGE {
                assert_eq!(posted, 0, "the hermits post nothing to strangers");
            } else {
                assert!(
                    (140..=260).contains(&posted),
                    "{posted}/800 at {station} is far from one in four"
                );
            }
            for i in 0..64 {
                let to = address(0xFEED ^ u64::from(station), Some(station), i);
                assert_ne!(to, station, "{station} addressed post to itself");
                assert!(to <= HERMITAGE, "post for {to}, which takes none");
            }
        }
        let dead: std::collections::BTreeSet<PoiId> =
            (0..256).map(|i| address(7, None, i)).collect();
        assert_eq!(dead.len(), usize::from(HERMITAGE) + 1, "{dead:?}");
    }

    #[test]
    fn the_guild_never_offers_crates() {
        for n in 1..=200 {
            assert!(
                !stock_kinds(0xFEED, GUILD, n, &[], 0, false, 5).contains(&Kind::SuspiciousCrate),
                "the Guild stocked a crate on visit {n}"
            );
        }
    }

    /// **The table keeps the economy's own promises** (docs/ECONOMY.md,
    /// 4.1): no station makes rubbish, every good somebody makes or finds
    /// has somebody who pays well for it, and no shelf ever rolls a piece
    /// of rubbish.
    #[test]
    fn the_table_keeps_the_economys_promises() {
        for kind in Kind::ALL {
            let column = || (0..POI_COUNT).map(|station| VALUE[station][kind.index()]);
            if kind.junk() {
                assert!(column().all(|value| value > 0), "somebody makes {kind:?}");
                continue;
            }
            let behaviour = matches!(
                kind,
                Kind::AuthChip | Kind::MysteriousCrate | Kind::CasinoChip
            ) || kind.category() == Category::Mail;
            assert!(
                behaviour || column().any(|value| value >= 4),
                "nobody pays well for {kind:?}"
            );
        }
        for station in 0..POI_COUNT as PoiId {
            for roll in 0..4096_u64 {
                let kind = stock_kind(station, roll);
                assert!(!kind.junk(), "station {station} rolled {kind:?}");
            }
        }
    }
}
