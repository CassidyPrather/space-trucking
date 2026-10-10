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

/// **The economy's tells, set out side by side** (`--showcase`): `save`
/// with the ship's rubbish swept out (its lamps stay lit) and, wherever the
/// game's own fitting scan (`cargo::first_fit`) puts them, the things
/// docs/ECONOMY.md section 5 made visible — fresh and spoiled food, post
/// stamped for six different places, a couch, a bed and a slot machine at
/// their own size, and a keycard, a pill bottle and a casino chip at
/// theirs. A screenshot board, sandboxed like every other.
#[must_use]
pub fn showcase(save: &str) -> String {
    use space_trucking::sim::cargo::{self, Look, Origin};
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
    let mars = Origin::Station(2);
    let set: [(Kind, Origin, Option<u8>, u8); 21] = [
        (Kind::ProduceCrate, mars, None, 0),
        (Kind::ProduceCrate, mars, None, 16),
        (Kind::CheeseWheel, mars, None, 0),
        (Kind::CheeseWheel, mars, None, 24),
        (Kind::GrainSack, mars, None, 40),
        (Kind::ReactorCell, Origin::Station(4), None, 0),
        (Kind::Letters, Origin::Station(6), Some(0), 0),
        (Kind::Letters, Origin::Station(6), Some(1), 0),
        (Kind::Parcel, Origin::Station(6), Some(2), 0),
        (Kind::Letters, Origin::Wreck, Some(4), 0),
        (Kind::Parcel, Origin::Station(6), Some(5), 0),
        (Kind::Letters, Origin::Station(6), Some(7), 0),
        (Kind::Couch, Origin::Station(7), None, 0),
        (Kind::Bed, Origin::Station(7), None, 0),
        (Kind::SlotMachine, Origin::Casino, None, 0),
        (Kind::AuthChip, Origin::Station(6), None, 0),
        (Kind::Medicine, Origin::Station(0), None, 0),
        (Kind::CasinoChip, Origin::Casino, None, 0),
        (Kind::FineWine, Origin::Station(0), None, 0),
        (Kind::Couch, Origin::Casino, None, 0),
        (Kind::Chandelier, Origin::Station(0), None, 0),
    ];
    let mut out = swept;
    for (i, (kind, origin, addressee, rot)) in set.into_iter().enumerate() {
        let Some(spot) = cargo::first_fit(sim.rooms(), &pieces, next, kind) else {
            continue;
        };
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
