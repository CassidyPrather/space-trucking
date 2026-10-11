//! The developer boards: worlds `--fixture`, `--docked n` and
//! `--alongside` boot instead of `cabin.data`, sandboxed so they NEVER
//! write over the real save.
//!
//! Every one is built by the sim's own code — a fresh yard, a dock run
//! through `Sim::moor`, an encounter met by sailing into it — so a board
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
/// docs/ECONOMY.md section 5 made visible — fresh and spoiled food, post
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
/// parcel for each of the eleven places on the chart, by POI index —
/// letters in two rows, parcels in the two after, a lamp among them —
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
/// crate with a floor lamp and a screen within its reach — dark, dead —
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
/// cast off on a leg that goes dark, run to the middle of the dark —
/// every electric light out, the hum at full swell — and paused there,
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
