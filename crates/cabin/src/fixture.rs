//! The developer boards: worlds `--fixture`, `--docked n` and
//! `--alongside` boot instead of `cabin.data`, sandboxed so they NEVER
//! write over the real save.
//!
//! Every one is built by the sim's own code â€” a fresh yard, a dock run
//! through `Sim::moor`, an encounter met by sailing into it â€” so a board
//! here is a board the game could have reached, and nothing about one
//! can rot when the save format moves.

use std::sync::LazyLock;

use space_trucking::sim::room::Host;
use space_trucking::sim::{EncounterKind, InputFrame, ShipState, Sim, TICK_DT, layout};

/// The seed every dev board is rolled from.
const SEED: u64 = 7;

/// **The showcase** (`--fixture`): a fresh run's yard, docked at the
/// Guild with its market alongside.
pub static SAVE: LazyLock<String> = LazyLock::new(|| Sim::new(SEED).save_string());

/// The same yard, moored at POI `poi` instead (`--docked n`): the tool a
/// host's design agent looks at its own place with.
#[must_use]
pub fn docked_at(poi: space_trucking::sim::map::PoiId) -> String {
    let mut sim = Sim::new(SEED);
    sim.moor(poi);
    sim.save_string()
}

/// `save` with `bits` thrown in slot `slot`'s switch word (`--throw`):
/// how a host's design agent photographs its toggles' on states without
/// walking up to each one. A save with no `switches` line is returned
/// untouched.
#[must_use]
pub fn thrown(save: &str, slot: usize, bits: u16) -> String {
    save.lines()
        .map(|line| {
            let Some(words) = line.strip_prefix("switches ") else {
                return line.to_owned();
            };
            let mut words: Vec<u16> = words
                .split_whitespace()
                .map(|word| word.parse().unwrap_or(0))
                .collect();
            if let Some(word) = words.get_mut(slot) {
                *word |= bits;
            }
            let words: Vec<String> = words.iter().map(u16::to_string).collect();
            format!("switches {}", words.join(" "))
        })
        .collect::<Vec<_>>()
        .join(
            "
",
        )
        + "
"
}

/// `save` with the Guild's delivery tally set to `count` (`--deliveries`):
/// how the hangar shutter's six progress lamps are photographed lit by a
/// real count rather than by walking post across the chart.
#[must_use]
pub fn delivered(save: &str, count: u32) -> String {
    save.lines()
        .map(|line| {
            if line.starts_with("deliveries ") {
                format!("deliveries {count}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// **The kinds a shelf is checked with** (`--stock all`): every kind
/// `origin` has looks of its own for, and, for a station, every shelf
/// good it makes (its produce: base value zero there).
#[must_use]
pub fn exports(origin: space_trucking::sim::cargo::Origin) -> Vec<space_trucking::sim::Kind> {
    use space_trucking::sim::cargo::{Category, Origin};
    use space_trucking::sim::{Kind, VALUE};
    Kind::ALL
        .iter()
        .copied()
        .filter(|&kind| {
            let own = crate::wares::ware(kind)
                .from
                .iter()
                .any(|(from, _)| *from == origin);
            let produce = match origin {
                Origin::Station(poi) => {
                    VALUE[usize::from(poi)][kind.index()] == 0
                        && !matches!(
                            kind.category(),
                            Category::Junk | Category::Mail | Category::Mystery | Category::Casino
                        )
                        && !matches!(kind, Kind::CometIce | Kind::ScrapAlloy)
                }
                Origin::Pump => matches!(kind, Kind::OilDrum | Kind::RationBricks),
                _ => false,
            };
            own || produce
        })
        .collect()
}

/// The tiles of `class` in `room` in the order `kind` takes them: a
/// shelf's own order for the kind (`barter::stock_tiles`), the bulky
/// pieces to the roomiest shelf and the small to the snuggest.
fn shelf_order(
    rooms: &space_trucking::sim::room::Rooms,
    room: space_trucking::sim::RoomId,
    class: space_trucking::sim::room::Tile,
    kind: space_trucking::sim::Kind,
) -> Vec<(u8, u8)> {
    use space_trucking::sim::barter;
    if class == space_trucking::sim::room::Tile::Stock {
        barter::stock_tiles(rooms, room, kind)
    } else {
        barter::tiles_of(rooms, room, class)
    }
}

/// **Every look of `kinds` on `room`'s shelf** (`--stock`): `save` with
/// the room's own goods cleared off its `Stock` tiles (its ordinary deck,
/// for a room with no shelf â€” the parlor) and, in their place, one piece
/// of each look `origin`'s pool draws for each kind, in pool order, the
/// first `skip` passed over â€” so a shelf too short for every look is
/// paged through. Each piece takes the first tile the game's own arbiter
/// allows that stands clear of the others ([`cargo::clear`]). A screenshot board, sandboxed like every other; what does not
/// fit is named on stderr.
#[must_use]
pub fn stocked(
    save: &str,
    room: space_trucking::sim::RoomId,
    origin: space_trucking::sim::cargo::Origin,
    kinds: &[space_trucking::sim::Kind],
    skip: usize,
) -> String {
    use space_trucking::sim::cargo::{self, Look, Spot};
    use space_trucking::sim::room::Tile;
    use space_trucking::sim::{Piece, barter};
    use std::fmt::Write as _;

    let Ok(sim) = Sim::from_save(save) else {
        return save.to_owned();
    };
    let rooms = sim.rooms();
    let Some(net) = rooms.net(room) else {
        return save.to_owned();
    };
    let class = if barter::tiles_of(rooms, room, Tile::Stock).is_empty() {
        rooms.ordinary(room)
    } else {
        Tile::Stock
    };
    let in_room = |piece: &Piece| piece.loc.spot().room == room;
    let cleared: Vec<u32> = sim
        .pieces()
        .iter()
        .filter(|&piece| {
            in_room(piece) && cargo::berth_tile(rooms, piece.kind, piece.loc) == Some(class)
        })
        .map(|piece| piece.id)
        .collect();
    let mut pieces: Vec<Piece> = sim
        .pieces()
        .iter()
        .filter(|piece| !cleared.contains(&piece.id))
        .copied()
        .collect();
    let mut out: String = save
        .lines()
        .filter(|line| {
            let mut words = line.split_whitespace();
            let id = (words.next() == Some("piece"))
                .then(|| words.next().and_then(|id| id.parse::<u32>().ok()))
                .flatten();
            !id.is_some_and(|id| cleared.contains(&id)) && !line.starts_with("next_piece")
        })
        .map(|line| line.to_owned() + "\n")
        .collect();
    let mut fresh: u32 = save
        .lines()
        .find_map(|line| line.strip_prefix("next_piece "))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let looks = kinds.iter().flat_map(|&kind| {
        let pool = crate::wares::pool(kind, origin);
        (0..pool.len()).map(move |roll| (kind, roll))
    });
    for (kind, roll) in looks.skip(skip) {
        let tiles = shelf_order(rooms, room, class, kind);
        let berth = tiles.iter().find_map(|&(x, y)| {
            let (fx, fy, turn) = cargo::anchored(net, kind, cargo::fine(x), cargo::fine(y))?;
            let berth = Spot {
                room,
                x: fx,
                y: fy,
                turn,
            }
            .hold();
            (cargo::berth_tile(rooms, kind, berth) == Some(class)
                && cargo::berth_check(rooms, &pieces, fresh, kind, berth).is_ok()
                && cargo::clear(rooms, &pieces, fresh, kind, berth))
            .then_some(berth)
        });
        let look = Look::new(origin, u16::try_from(roll).unwrap_or(0));
        let Some(berth) = berth else {
            eprintln!(
                "--stock: no room for {kind:?} {}",
                crate::wares::look(kind, look)
            );
            continue;
        };
        let spot = berth.spot();
        let at = metres_at(net, spot);
        eprintln!(
            "--stock: {kind:?} {} at {:.1},{:.1},{:.1}",
            crate::wares::look(kind, look),
            at.x,
            at.y,
            at.z
        );
        pieces.push(Piece::new(fresh, kind, look, berth));
        let _ = writeln!(
            out,
            "piece {fresh} {} {} {} - 0 hold {room} {} {} {} 0",
            kind.index(),
            origin.token(),
            look.roll,
            spot.x,
            spot.y,
            spot.turn.0
        );
        fresh += 1;
    }
    out + &format!("next_piece {fresh}\n")
}

/// Where `spot` stands, in metres of its space's own frame (`--eye`'s):
/// how `--stock` says where it put each piece.
fn metres_at(
    net: &space_trucking::sim::room::Net,
    spot: space_trucking::sim::Spot,
) -> bevy::math::Vec3 {
    use space_trucking::sim::cargo;
    net.surface_of(cargo::coarse(spot.x), cargo::coarse(spot.y))
        .map_or(bevy::math::Vec3::ZERO, |surf| {
            let (x0, y0, w, h) = net.chart_rect(surf);
            let (corner, u, v) = crate::room::chart_frame(
                &bevy::transform::components::Transform::IDENTITY,
                net.chart(surf.chart),
            );
            let cells =
                |fine: u16, from: u8| f32::from(fine) / f32::from(cargo::FINE) - f32::from(from);
            corner + u * cells(spot.x, x0) / f32::from(w) + v * cells(spot.y, y0) / f32::from(h)
        })
}

/// One thing the showcase sets out: its top-left cell on the well deck,
/// its kind, its maker, its address and its rot.
type ShowcaseItem = (
    (u8, u8),
    space_trucking::sim::Kind,
    space_trucking::sim::cargo::Origin,
    Option<u8>,
    u8,
);

/// **The economy's tells, set out side by side** (`--showcase`): `save`
/// with the ship's rubbish swept out (its lamps stay lit) and, wherever the
/// game's own fitting scan (`cargo::first_fit`) puts them, the things
/// docs/ECONOMY.md section 5 made visible â€” fresh and spoiled food, post
/// stamped for six different places, a couch, a bed and a slot machine at
/// their own size, and a keycard, a pill bottle and a casino chip at
/// theirs. A screenshot board, sandboxed like every other.
#[must_use]
pub fn showcase(save: &str) -> String {
    use space_trucking::sim::Kind;
    use space_trucking::sim::cargo::Origin;
    let mars = Origin::Station(2);
    let guild = Origin::Station(6);
    // Laid out in rows on the well deck (eight across, twelve deep), by
    // each footprint's top-left cell: food, post, the big furniture, and
    // the small things along the far edge.
    let set: [ShowcaseItem; 23] = [
        ((0, 0), Kind::ProduceCrate, mars, None, 0),
        ((2, 0), Kind::ProduceCrate, mars, None, 16),
        ((4, 0), Kind::CheeseWheel, mars, None, 0),
        ((5, 0), Kind::CheeseWheel, mars, None, 24),
        ((6, 0), Kind::GrainSack, mars, None, 40),
        ((7, 0), Kind::ReactorCell, Origin::Station(4), None, 0),
        ((0, 2), Kind::Letters, guild, Some(0), 0),
        ((1, 2), Kind::Letters, guild, Some(1), 0),
        ((2, 2), Kind::Parcel, guild, Some(2), 0),
        ((3, 2), Kind::Letters, Origin::Wreck, Some(4), 0),
        ((4, 2), Kind::Parcel, guild, Some(5), 0),
        ((5, 2), Kind::Letters, guild, Some(7), 0),
        ((0, 4), Kind::Couch, Origin::Station(7), None, 0),
        ((4, 4), Kind::Couch, Origin::Casino, None, 0),
        ((0, 7), Kind::Bed, Origin::Station(7), None, 0),
        ((5, 7), Kind::SlotMachine, Origin::Casino, None, 0),
        ((0, 11), Kind::AuthChip, guild, None, 0),
        ((1, 11), Kind::Medicine, Origin::Station(0), None, 0),
        ((2, 11), Kind::CasinoChip, Origin::Casino, None, 0),
        ((3, 11), Kind::FineWine, Origin::Station(0), None, 0),
        ((6, 10), Kind::FloorLamp, Origin::Station(1), None, 0),
        ((7, 3), Kind::FloorLamp, Origin::Station(1), None, 0),
        ((3, 6), Kind::FloorLamp, Origin::Station(1), None, 0),
    ];
    lay_out(save, &set)
}

/// **Every stamp, side by side** (`--showcase post`): `save` swept as
/// [`showcase`] sweeps it, and on the well deck a letter bundle and a
/// parcel for each of the eleven places on the chart, by POI index â€”
/// letters in two rows, parcels in the two after, a lamp among them â€”
/// so a screenshot can hold every stamp against every other.
#[must_use]
pub fn post(save: &str) -> String {
    use space_trucking::sim::Kind;
    use space_trucking::sim::cargo::Origin;
    let mut set: Vec<ShowcaseItem> = Vec::new();
    // The letters six to a row, clear of the bed the board keeps in the
    // near corner; the parcels eight to a row, the last three under the
    // row's far end.
    for to in 0..11_u8 {
        let (col, row) = if to < 6 { (to + 2, 0) } else { (to - 4, 1) };
        set.push((
            (col, 3 + row),
            Kind::Letters,
            Origin::Station(6),
            Some(to),
            0,
        ));
        let (col, row) = if to < 8 { (to, 0) } else { (to - 3, 1) };
        set.push((
            (col, 6 + row),
            Kind::Parcel,
            Origin::Station(6),
            Some(to),
            0,
        ));
    }
    set.push(((7, 4), Kind::FloorLamp, Origin::Station(1), None, 0));
    lay_out(save, &set)
}

/// **A ruin fragment's hum, side by side with nothing** (`--hum`): `save`
/// swept as the showcase sweeps it, and on the well deck a suspicious
/// crate with a floor lamp and a screen within its reach â€” dark, dead â€”
/// and the same pair three cells off, lit; a specimen kept on comet ice
/// and one left warm, gone off; and a row of the Guild's contraband. A
/// screenshot board, sandboxed like every other.
#[must_use]
pub fn humming(save: &str) -> String {
    use space_trucking::sim::Kind;
    use space_trucking::sim::cargo::Origin;
    let venus = Origin::Station(0);
    let earth = Origin::Station(1);
    let saturn = Origin::Station(7);
    let guild = Origin::Station(6);
    let comet = Origin::Station(9);
    let set: [ShowcaseItem; 12] = [
        ((2, 4), Kind::SuspiciousCrate, venus, None, 0),
        ((0, 4), Kind::FloorLamp, earth, None, 0),
        ((4, 4), Kind::Monitor, saturn, None, 0),
        ((7, 4), Kind::FloorLamp, earth, None, 0),
        ((7, 6), Kind::Monitor, saturn, None, 0),
        ((0, 8), Kind::CometIce, comet, None, 0),
        ((1, 8), Kind::Specimen, comet, None, 0),
        ((4, 8), Kind::Specimen, Origin::Wreck, None, 12),
        ((0, 11), Kind::Contraband, guild, None, 0),
        ((2, 11), Kind::Contraband, guild, None, 0),
        ((4, 11), Kind::Contraband, guild, None, 0),
        ((6, 11), Kind::Contraband, guild, None, 0),
    ];
    lay_out(save, &set)
}

/// `save` swept of its rubbish (its lamps stay lit), with `set` laid out
/// on the well deck wherever the game's own arbiter allows each piece.
fn lay_out(save: &str, set: &[ShowcaseItem]) -> String {
    use space_trucking::sim::cargo::{self, Look};
    use space_trucking::sim::{Kind, Piece, SHIP};
    use std::fmt::Write as _;

    let swept: Vec<&str> = save
        .lines()
        .filter(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let rubbish = words.first() == Some(&"piece")
                && words.get(8) == Some(&"0")
                && words
                    .get(2)
                    .and_then(|k| k.parse::<usize>().ok())
                    .and_then(|k| Kind::ALL.get(k))
                    .is_some_and(|&kind| !cargo::lamp(kind));
            !rubbish && !line.starts_with("next_piece")
        })
        .collect();
    let swept = swept.join("\n") + "\n";
    let mut next: u32 = save
        .lines()
        .find_map(|line| line.strip_prefix("next_piece "))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let sim = Sim::from_save(&(swept.clone() + &format!("next_piece {next}\n")))
        .expect("a swept board parses");
    let mut pieces: Vec<Piece> = sim.pieces().to_vec();
    let ship = sim.rooms().net(SHIP).expect("the ship");
    let well = ship
        .surfs()
        .map(|surf| ship.chart_rect(surf))
        .find(|&(_, _, w, h)| (w, h) == (8, 12))
        .expect("the ship has a well");
    let mut out = swept;
    for (i, &((dx, dy), kind, origin, addressee, rot)) in set.iter().enumerate() {
        let corner = (cargo::fine(well.0 + dx), cargo::fine(well.1 + dy));
        let Some((x, y, turn)) = cargo::anchored(ship, kind, corner.0, corner.1) else {
            continue;
        };
        let spot = cargo::Spot {
            room: SHIP,
            x,
            y,
            turn,
        };
        if cargo::berth_check(sim.rooms(), &pieces, next, kind, spot.hold()).is_err() {
            continue;
        }
        let look = Look::new(origin, u16::try_from(i).unwrap_or(0));
        pieces.push(Piece {
            addressee,
            rot,
            ..Piece::new(next, kind, look, spot.hold())
        });
        let to = addressee.map_or_else(|| "-".to_owned(), |to| to.to_string());
        let _ = writeln!(
            out,
            "piece {next} {} {} {} {to} {rot} hold {SHIP} {} {} {} 0",
            kind.index(),
            origin.token(),
            look.roll,
            spot.x,
            spot.y,
            spot.turn.0
        );
        next += 1;
    }
    out + &format!("next_piece {next}\n")
}

/// **The blackout, held** (`--blackout`): the hum board ([`humming`])
/// cast off on a leg that goes dark, run to the middle of the dark â€”
/// every electric light out, the hum at full swell â€” and paused there,
/// so a shot that takes its time loading still lands in it. Seeds are
/// searched for a first leg that rolls the omen; the launch is the sim's
/// own input, as [`alongside`]'s is.
#[must_use]
pub fn blackout() -> Option<String> {
    let press = |at| InputFrame {
        pointer: at,
        press: true,
        held: true,
        ..InputFrame::default()
    };
    for seed in 0..SEED_SWEEP {
        let Ok(mut sim) = Sim::from_save(&humming(&Sim::new(seed).save_string())) else {
            continue;
        };
        let ShipState::Docked(from) = sim.ship().state else {
            continue;
        };
        let Some(there) = (0..space_trucking::sim::map::POI_COUNT as u8)
            .find(|&id| id != from && sim.poi_chartable(id))
        else {
            continue;
        };
        sim.advance(0.0, &press(sim.poi_pos(there)));
        sim.advance(
            0.0,
            &press(crate::canvas::rect_center(layout::LAUNCH_LEVER)),
        );
        sim.advance(TICK_DT, &InputFrame::default());
        let (Some(at), ShipState::Traveling { progress, .. }) = (sim.omen_at(), sim.ship().state)
        else {
            continue;
        };
        // Two and a half seconds into the five-second dark.
        sim.fast_forward(at.saturating_sub(progress) + 150);
        if sim.light() > 0.0 {
            continue;
        }
        sim.advance(
            0.0,
            &InputFrame {
                toggle_pause: true,
                ..InputFrame::default()
            },
        );
        return Some(sim.save_string());
    }
    None
}

/// How many seeds [`alongside`] tries before it admits defeat.
const SEED_SWEEP: u64 = 2000;

/// A world with an event alongside (`--alongside wreck|parlor|pump`),
/// met honestly: seeds are searched for a first leg whose encounter is
/// the one asked for, charted and launched through the sim's own input,
/// and run until the window opens and the sim itself docks the place.
#[must_use]
pub fn alongside(host: Host) -> Option<String> {
    let want = match host {
        Host::Wreck => EncounterKind::Derelict,
        Host::Parlor => EncounterKind::Casino,
        Host::Pump => EncounterKind::GasStation,
        _ => return None,
    };
    let press = |at| InputFrame {
        pointer: at,
        press: true,
        held: true,
        ..InputFrame::default()
    };
    let here = |sim: &Sim| sim.rooms().host(space_trucking::sim::STARBOARD) == Some(host);
    for seed in 0..SEED_SWEEP {
        for there in 0..space_trucking::sim::map::POI_COUNT as u8 {
            let mut sim = Sim::new(seed);
            let ShipState::Docked(from) = sim.ship().state else {
                continue;
            };
            if there == from || !sim.poi_chartable(there) {
                continue;
            }
            sim.advance(0.0, &press(sim.poi_pos(there)));
            sim.advance(
                0.0,
                &press(crate::canvas::rect_center(layout::LAUNCH_LEVER)),
            );
            sim.advance(TICK_DT, &InputFrame::default());
            let Some(window) = sim
                .encounter()
                .filter(|enc| enc.kind == want)
                .map(|enc| enc.start)
            else {
                continue;
            };
            let ShipState::Traveling { progress, .. } = sim.ship().state else {
                continue;
            };
            sim.fast_forward(window.saturating_sub(progress));
            while !here(&sim) && matches!(sim.ship().state, ShipState::Traveling { .. }) {
                sim.advance(TICK_DT, &InputFrame::default());
            }
            if here(&sim) {
                return Some(sim.save_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{docked_at, thrown};
    use space_trucking::sim::Sim;
    use space_trucking::sim::cargo::berth_check;

    /// Every board parses, and every berth on it passes the sim's own
    /// arbiter.
    #[test]
    fn every_board_is_legal() {
        for save in [
            super::SAVE.clone(),
            super::docked_at(7),
            super::showcase(&super::docked_at(7)),
            super::humming(&super::SAVE),
            super::stocked(
                &super::docked_at(5),
                space_trucking::sim::PORT,
                space_trucking::sim::cargo::Origin::Station(5),
                &super::exports(space_trucking::sim::cargo::Origin::Station(5)),
                0,
            ),
        ] {
            let sim = Sim::from_save(&save).expect("the board parses");
            let (rooms, pieces) = (sim.rooms(), sim.pieces());
            for piece in pieces {
                assert_eq!(
                    berth_check(rooms, pieces, piece.id, piece.kind, piece.loc),
                    Ok(()),
                    "{:?} berthed illegally at {:?}",
                    piece.kind,
                    piece.loc
                );
            }
        }
    }

    /// A stocked shelf holds only the looks asked for, and a tally board
    /// carries its count.
    #[test]
    fn the_stock_and_tally_boards_hold_what_they_say() {
        use space_trucking::sim::cargo::Origin;
        use space_trucking::sim::{Kind, PORT};
        let neptune = Origin::Station(5);
        let save = super::stocked(&docked_at(5), PORT, neptune, &[Kind::MetalIngots], 0);
        let sim = Sim::from_save(&save).expect("a stocked board parses");
        let shelf: Vec<_> = sim
            .pieces()
            .iter()
            .filter(|p| p.loc.room() == PORT && p.look.origin == neptune)
            .collect();
        assert!(!shelf.is_empty(), "nothing shelved");
        assert!(shelf.iter().all(|p| p.kind == Kind::MetalIngots));
        let sim = Sim::from_save(&super::delivered(&docked_at(6), 4)).expect("parses");
        assert_eq!(sim.deliveries(), 4);
    }

    /// The hum board shows what it says: its fragment stands aboard, one
    /// lamp and one screen beside it are hushed, and the other pair burns.
    #[test]
    fn the_hum_board_hushes_one_pair_and_not_the_other() {
        use space_trucking::sim::Kind;
        use space_trucking::sim::cargo::hushed_in;
        let sim = Sim::from_save(&super::humming(&super::SAVE)).expect("parses");
        let (rooms, pieces) = (sim.rooms(), sim.pieces());
        assert!(pieces.iter().any(|p| p.kind == Kind::SuspiciousCrate));
        for kind in [Kind::FloorLamp, Kind::Monitor] {
            let hushed: Vec<bool> = pieces
                .iter()
                .filter(|p| {
                    p.kind == kind && p.look.origin != space_trucking::sim::cargo::Origin::Yard
                })
                .map(|p| hushed_in(rooms, pieces, p))
                .collect();
            assert!(
                hushed.contains(&true) && hushed.contains(&false),
                "{kind:?}: {hushed:?}"
            );
        }
        // Four set out aboard (the Guild's own shelf alongside may hold more).
        let aboard = pieces
            .iter()
            .filter(|p| p.kind == Kind::Contraband && p.loc.room() == space_trucking::sim::SHIP)
            .count();
        assert_eq!(aboard, 4);
    }

    /// `--throw` ORs its bits into the one slot's word and leaves the
    /// rest of the save as it was, and the save still loads.
    #[test]
    fn a_throw_lands_in_its_own_slot() {
        let save = docked_at(7);
        let thrown = thrown(&save, 1, 0b101);
        assert!(
            thrown.contains(
                "
switches 0 5 0
"
            ),
            "{thrown}"
        );
        assert_eq!(
            save.lines()
                .filter(|line| !line.starts_with("switches"))
                .count(),
            thrown
                .lines()
                .filter(|line| !line.starts_with("switches"))
                .count()
        );
        let sim = Sim::from_save(&thrown).expect("a thrown save loads");
        assert!(sim.switch(1, 0) && !sim.switch(1, 1) && sim.switch(1, 2));
    }
}
