//! **The parlor** — the House, a casino that drifts across your path
//! (docs/HOSTS.md). Its net, and the plan of it, is
//! `space_trucking::sim::hosts::parlor`.
//!
//! The one place in this game allowed to be gaudy, and it spends it on
//! **two hues and one joke**:
//!
//! - **Gold is what the house promises**: the wheel, the chandelier over
//!   the felt, the winners' circle, the crown over it. It is
//!   [`Kind::GildedIdol`]'s colour, because a gilded idol is literally
//!   what the house pays a winner with (`Sim::spin_wager`).
//! - **Rose is what the house delivers**: the plush, the neon, the pit's
//!   carpet, the trophy cabinet of commemorative chips by the door — every
//!   one of them somebody's stake, kept. Look at what is gold and what is
//!   rose and you are looking at the odds.
//!
//! And it has **no visible doors**. The airlock comes in through a pair
//! of stage curtains; nothing else in the hall admits to being a way out,
//! and there is no clock anywhere. The one window, on the high rollers'
//! balcony, has its drapes drawn until somebody pulls the cord.
//!
//! The hall: a foyer inside the curtains with the cashier's cage behind
//! bars to port and the trophy cabinet to starboard; the pit, sunk 1.25 m,
//! with the felt (the offer) in its middle among the roulette, blackjack,
//! craps and poker tables; slot banks down both rims, the starboard one
//! under the balcony; and across the back, the stage, where the wheel
//! stands over the croupier's rail (the handshake) and the winners'
//! circle waits for prizes that mostly never come.
//!
//! Its switches: the house lights (the work lamps come up and the
//! glamour dies), the jackpot beacon (it howls, it pays nobody), and the
//! balcony drapes (the stars, and the shock of the time). Its presses:
//! the big lever on the port slot bank, the craps table's dice, and the
//! cashier's bell.
//!
//! Everything is in the parlor's frame, in metres: the mouth at the
//! origin, the depth to −Z, port at −X.

// A floor plan reads as `start + i × module`; `mul_add` would hide it.
#![allow(clippy::suboptimal_flops)]

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

use bevy::prelude::{Color, Vec3};
use space_trucking::sim::hosts::parlor::verbs;

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

// ---- The plan, in metres (the net's cells × 0.625) ----

/// The hall's half-width, its depth, its roof.
const HX: f32 = 10.0;
const D: f32 = 22.5;
const ROOF: f32 = 6.25;
/// The balcony's deck.
const LOFT: f32 = 3.0;
/// The pit's floor, and its extent.
const PIT: f32 = -1.25;
const PIT_X0: f32 = -7.5;
const PIT_X1: f32 = 5.0;
const PIT_Z0: f32 = -7.5;
const PIT_Z1: f32 = -17.5;
/// The cashier's counter line, and the foyer's depth.
const CAGE_X: f32 = -5.0;
const FOYER_Z: f32 = -5.0;
/// The balcony's inner edge and where it begins.
const BALC_X: f32 = 5.0;
const BALC_Z: f32 = -10.0;
/// The structural kit's module, and half a wall's thickness.
const M: f32 = 2.5;
/// A wall panel's height (`parlor_wall`, `parlor_plush`).
const PANEL_H: f32 = 3.006;
const WALL_HALF: f32 = 0.11;

/// The parlor's look, built once.
pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| Look {
        hides_shell: true,
        hides_fixtures: false,
        lamps: leak(lamps()),
        props: leak(props()),
        switches: leak(switches()),
        flashes: leak(flashes()),
        windows: leak(windows()),
    })
}

fn leak<T>(v: Vec<T>) -> &'static [T] {
    Box::leak(v.into_boxed_slice())
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, Vec3::new(x, y, z))
}

fn props() -> Vec<Prop> {
    let mut out = Vec::new();
    floors(&mut out);
    walls(&mut out);
    foyer(&mut out);
    cage(&mut out);
    pit(&mut out);
    rims(&mut out);
    stage(&mut out);
    balcony(&mut out);
    neon(&mut out);
    out
}

// ---- The fabric ----

/// One 2.5 m floor tile with its −X, −Z corner... at `(x0, y, z0)`: it
/// covers x0..x0 + 2.5, z0..z0 + 2.5.
/// A hair under the chart, so the game's own paint on it shows.
fn tile(out: &mut Vec<Prop>, asset: &'static str, x0: f32, y: f32, z0: f32) {
    out.push(p(asset, x0, y - 0.012, z0));
}

fn floors(out: &mut Vec<Prop>) {
    // The deck: the foyer and the cage, the pit's lips, the rims, the
    // stage, under the balcony. Gold on green: the house's own carpet.
    for i in 0..8 {
        let x0 = -HX + i as f32 * M;
        for z0 in [-2.5, -5.0] {
            tile(out, "parlor_carpet_green", x0, 0.0, z0);
        }
    }
    for x0 in [-10.0, -7.5, -5.0, 2.5, 5.0] {
        tile(out, "parlor_carpet_green", x0, 0.0, -7.5);
    }
    for z0 in [-10.0, -12.5, -15.0, -17.5] {
        tile(out, "parlor_carpet_green", -HX, 0.0, z0);
    }
    tile(out, "parlor_carpet_green", BALC_X, 0.0, BALC_Z);
    // Under the balcony stair, whose treads are a folded plate the eye
    // sees under from the rim: no chart runs there (a body over it
    // stands on the stair), but bare, it was a hole the stair stood in.
    for z0 in [-10.0, -7.5] {
        tile(out, "parlor_carpet_green", BALC_X + M, 0.0, z0);
    }
    for x0 in [5.0, 7.5] {
        for z0 in [-12.5, -15.0, -17.5, -20.0, -22.5] {
            tile(out, "parlor_carpet_green", x0, 0.0, z0);
        }
    }
    for i in 0..5 {
        for z0 in [-20.0, -22.5] {
            tile(out, "parlor_carpet_green", -7.5 + i as f32 * M, 0.0, z0);
        }
    }
    // The winners' circle: the rose, because what lands there is mostly
    // a chip.
    for z0 in [-20.0, -22.5] {
        tile(out, "parlor_carpet", -HX, 0.0, z0);
    }
    // The pit, and under its steps.
    // The felt (the offer), green, in the middle of it.
    for i in 0..5 {
        for j in 0..4 {
            let (x0, z0) = (PIT_X0 + i as f32 * M, -10.0 - j as f32 * M);
            let felt = (2..4).contains(&i) && (1..3).contains(&j);
            let asset = if felt { "parlor_felt" } else { "parlor_carpet" };
            tile(out, asset, x0, PIT, z0);
        }
    }
    for x0 in [-2.5, 0.0] {
        tile(out, "parlor_carpet", x0, PIT, -7.5);
    }
    // The balcony.
    for x0 in [5.0, 7.5] {
        for z0 in [-12.5, -15.0, -17.5, -20.0, -22.5] {
            tile(out, "parlor_carpet", x0, LOFT, z0);
        }
    }
    // Under the walls' feet all round, so the seam where plush meets
    // carpet shows carpet and not the void: a ring of tiles outside the
    // flanks and the back, and across the mouth wall's own thickness a
    // strip either side of the doorway, which is the ship's sill.
    for z0 in [
        -25.0, -22.5, -20.0, -17.5, -15.0, -12.5, -10.0, -7.5, -5.0, -2.5,
    ] {
        tile(out, "parlor_carpet_green", -HX - M, 0.0, z0);
        tile(out, "parlor_carpet_green", HX, 0.0, z0);
    }
    for i in 0..8 {
        tile(out, "parlor_carpet_green", -HX + i as f32 * M, 0.0, -D - M);
    }
    for (x0, w) in [
        (-12.5, 1.0),
        (-10.0, 1.0),
        (-7.5, 1.0),
        (-5.0, 1.0),
        (-2.5, 0.5),
        (1.25, 0.5),
        (2.5, 1.0),
        (5.0, 1.0),
        (7.5, 1.0),
        (10.0, 1.0),
    ] {
        out.push(p("parlor_carpet_green", x0, -0.012, 0.0).stretch(Vec3::new(
            w,
            1.0,
            2.0 * WALL_HALF / M,
        )));
    }
    // The roof, the balcony's underside: dark, so the lamps are the
    // ceiling.
    for i in 0..8 {
        for j in 0..9 {
            out.push(p(
                "parlor_ceiling",
                -HX + i as f32 * M,
                ROOF + 0.16,
                -D + j as f32 * M,
            ));
        }
    }
    for x0 in [5.0, 7.5] {
        for z0 in [-12.5, -15.0, -17.5, -20.0, -22.5] {
            out.push(p("parlor_ceiling", x0, LOFT - 0.04, z0));
        }
    }
}

/// One wall panel at `at` (its bottom corner), running along `along`.
fn panel(out: &mut Vec<Prop>, asset: &'static str, at: Vec3, along: Vec3) {
    let yaw = (-along.z).atan2(along.x);
    out.push(Prop::new(asset, at).yaw(yaw));
}

/// One module of the mouth wall from `x0` (its port end), trimmed to the
/// hall's outer width: an end module keeps only the stretch from the
/// flank wall's outer face to the next joint.
fn mouth_panel(out: &mut Vec<Prop>, asset: &'static str, x0: f32, y: f32) {
    let edge = HX + 2.0 * WALL_HALF;
    let (lo, hi) = (x0.max(-edge), (x0 + M).min(edge));
    out.push(
        Prop::new(asset, Vec3::new(lo, y, WALL_HALF)).stretch(Vec3::new((hi - lo) / M, 1.0, 1.0)),
    );
}

/// The walls: plush to the balcony's height, the house's paper over it,
/// and a gold trim under the roof.
fn walls(out: &mut Vec<Prop>) {
    let low = "parlor_plush";
    let high = "parlor_wall";
    // The mouth, laid from outside the port wall so the doorway is
    // centred: whole panels in the middle, and at either end only the
    // part of one that reaches the flank walls' outer faces — a whole
    // one stood a metre past them, out through the hull.
    for i in 0..9 {
        let x0 = -11.25 + i as f32 * M;
        if i != 4 {
            mouth_panel(out, low, x0, 0.0);
        }
        mouth_panel(out, high, x0, 3.0);
    }
    // Over the door, between it and the upper storey.
    panel(out, "parlor_trim", Vec3::new(-1.25, 2.5, 0.0), Vec3::X);
    panel(out, "parlor_trim", Vec3::new(-1.25, 2.75, 0.0), Vec3::X);
    // Starboard, the whole depth (along −Z); the window over the balcony
    // at z −12.5..−17.5.
    for j in 0..9 {
        let z0 = -(j as f32) * M;
        panel(out, low, Vec3::new(HX + WALL_HALF, 0.0, z0), -Vec3::Z);
        if j != 5 && j != 6 {
            panel(out, high, Vec3::new(HX + WALL_HALF, 3.0, z0), -Vec3::Z);
        }
    }
    // Port, the whole depth (along +Z).
    for j in 0..9 {
        let z0 = -D + j as f32 * M;
        panel(out, low, Vec3::new(-HX - WALL_HALF, 0.0, z0), Vec3::Z);
        panel(out, high, Vec3::new(-HX - WALL_HALF, 3.0, z0), Vec3::Z);
    }
    // The back (along −X).
    for i in 0..8 {
        let x0 = HX - i as f32 * M;
        panel(out, low, Vec3::new(x0, 0.0, -D - WALL_HALF), -Vec3::X);
        panel(out, high, Vec3::new(x0, 3.0, -D - WALL_HALF), -Vec3::X);
    }
    // The paper runs up to the roof. A panel is 3 m tall, so the upper
    // course stopped at 6 m and the roof's tiles hang from 6.26: a slot
    // of the void a hand deep ran round the whole hall under the roof,
    // and the sky showed through it over the door. Each upper panel is
    // drawn tall enough to meet the roof.
    let to_roof = (ROOF + 0.02 - 3.0) / PANEL_H;
    for prop in out.iter_mut().filter(|prop| prop.asset == high) {
        prop.stretch.y *= to_roof;
    }
    // The pit's walls, rose plush, sunk so their tops are the deck.
    let sunk = -3.0;
    for i in 0..5 {
        let x0 = PIT_X0 + i as f32 * M;
        if i != 2 && i != 3 {
            panel(
                out,
                "parlor_plush_rose",
                Vec3::new(x0, sunk, PIT_Z0 + WALL_HALF),
                Vec3::X,
            );
        }
        panel(
            out,
            "parlor_plush_rose",
            Vec3::new(x0 + M, sunk, PIT_Z1 - WALL_HALF),
            -Vec3::X,
        );
    }
    // The steps' cheeks.
    panel(
        out,
        "parlor_plush_rose",
        Vec3::new(-2.5 - WALL_HALF, sunk, PIT_Z0),
        Vec3::Z,
    );
    panel(
        out,
        "parlor_plush_rose",
        Vec3::new(2.5 + WALL_HALF, sunk, FOYER_Z),
        -Vec3::Z,
    );
    for j in 0..4 {
        let z0 = PIT_Z1 + j as f32 * M;
        panel(
            out,
            "parlor_plush_rose",
            Vec3::new(PIT_X0 - WALL_HALF, sunk, z0),
            Vec3::Z,
        );
        panel(
            out,
            "parlor_plush_rose",
            Vec3::new(PIT_X1 + WALL_HALF, sunk, z0 + M),
            -Vec3::Z,
        );
    }
}

// ---- The foyer ----

fn foyer(out: &mut Vec<Prop>) {
    // The stage curtains the airlock comes in through, tied back: one
    // either side of the door, each from the jamb to ±2.5, where the
    // net leaves the mouth wall out so nothing is stocked behind them.
    // The drape runs from its origin to +X, 1.28 m at half size; 0.96
    // of that fits the 1.25 m between the jamb and the wall.
    let drape = |x| {
        p("parlor_curtain", x, 0.0, -0.25)
            .scale(0.5)
            .stretch(Vec3::new(0.96, 1.0, 1.0))
    };
    out.push(drape(-2.465));
    out.push(drape(1.282));
    // The velvet rope, from the door to the pit's steps.
    for (x, z) in [(-1.6, -1.2), (-1.6, -3.4), (1.6, -1.2), (1.6, -3.4)] {
        out.push(p("rope_post_port", x, 0.0, z));
    }
    // The trophy cabinet: the house's commemorative chips, on shelves,
    // lit like medals, against the mouth wall to starboard of the door.
    out.push(p("parlor_vault_shelf", 6.0, 0.0, -0.5).yaw(PI));
    for row in 0..3 {
        for k in 0..9 {
            let asset = if (row + k) % 2 == 0 {
                "chip_stack"
            } else {
                "parlor_chips_tall"
            };
            out.push(
                p(
                    asset,
                    4.95 + k as f32 * 0.26,
                    0.05 + row as f32 * 0.62,
                    -0.55,
                )
                .scale(1.7),
            );
        }
    }
    // The cash machine by the door, and a potted palm either side.
    out.push(p("parlor_atm", 8.9, 0.0, -0.6).yaw(PI));
    out.push(p("sm_prop_pot_plants_01", -4.2, 0.0, -1.0));
    out.push(p("sm_prop_pot_plants_01", 3.4, 0.0, -1.0));
    // The chip dispenser at the foot of the balcony stair.
    out.push(p("parlor_chip_dispenser", 6.3, 0.0, -4.0).yaw(-FRAC_PI_2));
}

// ---- The cashier's cage ----

fn cage(out: &mut Vec<Prop>) {
    // The counter, facing the foyer, and the bars over it.
    for z0 in [-2.5, 0.0] {
        out.push(p("guild_counter", CAGE_X - 0.64, 0.0, z0).yaw(FRAC_PI_2));
        panel(
            out,
            "parlor_bars",
            Vec3::new(CAGE_X - 1.2, 0.0, z0),
            -Vec3::Z,
        );
    }
    // On the counter: the bell, the lucky cat beckoning, the counting
    // machine.
    out.push(p("parlor_bell", CAGE_X - 0.3, 1.28, -2.2));
    out.push(p("parlor_cat", CAGE_X - 0.5, 1.28, -3.7).yaw(FRAC_PI_2));
    out.push(p("parlor_counter", CAGE_X - 0.5, 1.28, -0.9).yaw(FRAC_PI_2));
    // Inside: the vault, and the house's float on its shelves.
    out.push(p("parlor_vault", -HX + 0.05, 0.0, -3.4).yaw(FRAC_PI_2));
    out.push(p("parlor_vault_shelf", -8.1, 0.0, -0.55).yaw(PI));
    for k in 0..6 {
        out.push(p("parlor_goldbar", -9.0 + k as f32 * 0.3, 1.87, -0.55));
        out.push(p("parlor_money", -9.0 + k as f32 * 0.3, 1.23, -0.55));
    }
    out.push(p("parlor_coins", -7.8, 0.0, -4.4));
    // The float on the counter, stacked to be counted out.
    for (k, z) in [-0.4, -1.4, -3.0].iter().enumerate() {
        out.push(p("chip_stack", CAGE_X - 0.35, 1.28, *z).scale(1.6));
        out.push(p("parlor_money", CAGE_X - 0.7, 1.28, *z - 0.2).yaw(k as f32));
    }
}

// ---- The pit ----

fn pit(out: &mut Vec<Prop>) {
    // Its steps, down from the foyer. The casino's flight is cut for a
    // 1.5 m drop and the pit is 1.25 m, so it is drawn down to fit: stood
    // whole on a floor a quarter metre under the pit's, its first tread
    // was sunk in the felt and its second a stub riser off it.
    for x0 in [0.0, 2.5] {
        out.push(
            p("parlor_steps", x0, PIT, PIT_Z0)
                .yaw(PI)
                .stretch(Vec3::new(1.0, -PIT / 1.5, 1.0)),
        );
    }
    // The tables round the felt.
    out.push(p("parlor_roulette", -5.3, PIT, -9.4).yaw(FRAC_PI_2));
    out.push(p("parlor_blackjack", 3.3, PIT, -8.6).yaw(PI));
    out.push(p("parlor_craps", -5.6, PIT, -14.4).yaw(FRAC_PI_2));
    out.push(p("parlor_poker", 3.6, PIT, -14.8).yaw(FRAC_PI_2));
    // Stools.
    for (x, z) in [
        (-3.8, -8.6),
        (-3.8, -10.2),
        (3.6, -10.4),
        (2.75, -13.6),
        (2.75, -16.0),
    ] {
        out.push(p("parlor_stool", x, PIT, z).yaw(x));
    }
    // Chips on the tables, and the dice on the craps rail.
    for (x, y, z) in [
        (-5.0, 0.95, -9.0),
        (3.3, 0.85, -9.2),
        (3.0, 0.85, -9.4),
        (3.6, 0.82, -15.2),
        (3.4, 0.82, -14.4),
    ] {
        out.push(p("cargo_casino_chip_2", x, PIT + y, z));
    }
    // Lamps low over the card tables.
    for (x, z) in [(3.3, -9.3), (3.6, -14.8), (-5.3, -9.4)] {
        out.push(p("pendant_shade", x, ROOF, z).scale(1.2));
    }
    // The chandelier over the felt.
    out.push(p("parlor_orbs", 0.0, ROOF, -12.5).scale(0.85));
    // The rail round the pit's edge, gold-capped at its corners.
    for (x, z) in [(-7.5, -10.0), (-7.5, -12.5), (-7.5, -15.0), (-7.5, -17.5)] {
        out.push(p("parlor_rail", x, 0.0, z));
    }
    for (x, z) in [(5.0, -10.0), (5.0, -12.5), (5.0, -15.0), (5.0, -17.5)] {
        out.push(p("parlor_rail", x, 0.0, z));
    }
    for x0 in [-7.5, -5.0, 2.5] {
        out.push(p("parlor_rail", x0, 0.0, PIT_Z0).yaw(FRAC_PI_2));
    }
    for x0 in [-7.5, -5.0, -2.5, 0.0, 2.5] {
        out.push(p("parlor_rail", x0, 0.0, PIT_Z1).yaw(FRAC_PI_2));
    }
    for (x, z) in [
        (PIT_X0, PIT_Z0),
        (PIT_X1, PIT_Z0),
        (PIT_X0, PIT_Z1),
        (PIT_X1, PIT_Z1),
        (-2.5, PIT_Z0),
        (2.5, PIT_Z0),
    ] {
        out.push(p("parlor_newel", x, 0.0, z));
    }
}

// ---- The slot banks ----

/// The port bank's machines, `(z, asset, scale)`; the lever's plate is
/// on the wall at z −16.25..−15.6, between them.
const PORT_BANK: [(f32, &str, f32); 7] = [
    (-10.3, "parlor_video_poker", 0.8),
    (-11.2, "parlor_slot_box", 0.86),
    (-12.1, "parlor_video_poker", 0.8),
    (-13.0, "cargo_slot_machine_2", 0.85),
    (-13.9, "parlor_slot_box", 0.86),
    (-14.8, "parlor_video_poker", 0.8),
    (-17.0, "parlor_slot_box", 0.86),
];

fn port_bank() -> Vec<Prop> {
    PORT_BANK
        .iter()
        .map(|&(z, asset, s)| p(asset, -HX + 0.55, 0.0, z).yaw(FRAC_PI_2).scale(s))
        .collect()
}

fn rims(out: &mut Vec<Prop>) {
    // The port bank itself is the lever's kick, and stands with it (it
    // stood here as well: every machine twice, one of each pair jolting).
    for &(z, _, _) in &PORT_BANK {
        out.push(p("parlor_stool", -8.3, 0.0, z).yaw(-FRAC_PI_2));
    }
    // Under the balcony: a bank along the starboard wall, and an island
    // facing it.
    for k in 0..8 {
        let z = -11.0 - k as f32 * 0.95;
        let (asset, s) = match k % 3 {
            0 => ("parlor_slot_box", 0.86),
            1 => ("cargo_slot_machine_2", 0.85),
            _ => ("parlor_video_poker", 0.8),
        };
        out.push(p(asset, HX - 0.55, 0.0, z).yaw(-FRAC_PI_2).scale(s));
        out.push(p(asset, 6.1, 0.0, z).yaw(FRAC_PI_2).scale(s));
    }
    // The one-armed bandits, the old kind, on the starboard rim's lip.
    for z in [-6.0, -6.8] {
        out.push(p("parlor_bandit", 5.4, 0.0, z).yaw(FRAC_PI_2));
    }
    // The balcony stair.
    out.push(p("parlor_stair", 7.5, 0.0, FOYER_Z));
}

// ---- The stage: the wheel, the circle ----

fn stage(out: &mut Vec<Prop>) {
    // The wheel, over the croupier's rail.
    out.push(p("parlor_wheel", 0.0, 0.0, -20.6).scale(1.3));
    // Its crest: a pair of dice in rose neon over the top of it.
    out.push(
        // (Fixed to the wheel's face, 0.06 m further back than it stood.)
        p("parlor_dice_sign", 0.0, 2.0, -19.81)
            .yaw(FRAC_PI_2)
            .scale(0.6),
    );
    // Gold idols either side of it: what the house promises.
    out.push(p("cargo_gilded_idol_4", -2.9, 0.0, -21.4).scale(0.9));
    out.push(p("cargo_gilded_idol_4", 2.9, 0.0, -21.4).scale(0.9));
    // The lotto drum and the bingo cage, the house's other ways of
    // saying no.
    out.push(p("parlor_bingo", 3.8, 0.0, -19.0).yaw(-0.6));
    // The prize nobody wins, in a cage on the stage by the circle.
    out.push(p("parlor_cage", -6.3, 0.0, -21.2));
    out.push(p("cargo_gilded_idol_4", -6.3, 0.25, -21.2).scale(0.7));
    // The spot rig over the stage, trained on the wheel.
    out.push(p("parlor_spot_bar", 0.0, ROOF, -18.6));
    // The winners' circle's rope, along its open side.
    for z in [-18.0, -22.0] {
        out.push(p("rope_post_port", -7.3, 0.0, z));
    }
}

// ---- The high rollers' balcony ----

fn balcony(out: &mut Vec<Prop>) {
    // Its rail, over the pit.
    for z0 in [-12.5, -15.0, -17.5, -20.0, -22.5] {
        out.push(p("parlor_rail", BALC_X + 0.1, LOFT, z0));
    }
    // Pink sofas round a table, the bucket on ice.
    out.push(p("parlor_sofa", 7.0, LOFT, -20.0).yaw(-FRAC_PI_2));
    out.push(p("parlor_sofa", 6.0, LOFT, -22.4));
    out.push(p("cargo_table_4", 6.3, LOFT, -20.5));
    // An ice bucket on the low table: as bought it is 0.57 m high and
    // 0.66 across, a barrel on a coffee table.
    out.push(p("parlor_bucket", 6.3, LOFT + 0.44, -20.5).scale(0.5));
    // The high rollers' own table, and the manager's chair at the rail,
    // looking down on the felt.
    out.push(p("parlor_poker", 7.5, LOFT, -11.8).scale(0.8));
    out.push(p("parlor_throne", 5.6, LOFT, -16.0).yaw(FRAC_PI_2));
    out.push(p("cargo_potted_plant_4", 9.3, LOFT, -21.8));
    out.push(p("cargo_potted_plant_4", 9.3, LOFT, -10.6));
}

// ---- Neon ----

fn neon(out: &mut Vec<Prop>) {
    // The house's own sign, over the door inside: a four-leafed clover
    // in a hoop, luck in a ring, facing the way out.
    out.push(p("parlor_neon_ring", 0.0, 4.5, -0.1).yaw(PI).scale(2.6));
    out.push(p("parlor_neon_clover", 0.0, 4.5, -0.14).yaw(PI).scale(1.3));
    for x in [-2.6, 2.6] {
        out.push(p("parlor_neon_zap", x, 4.5, -0.1).yaw(PI).scale(1.6));
    }
    // The marquee over the door.
    // On the mouth's plate (its back is 0.11 m behind its origin), and
    // drawn out a little to span the doorway jamb to jamb: at its own
    // length it stopped seven centimetres short of either side, on
    // nothing.
    out.push(
        p("parlor_marquee", 0.0, 2.55, -0.11)
            .scale(0.5)
            .stretch(Vec3::new(1.07, 1.0, 1.0)),
    );
    // The port wall, over the slots: a flamingo, a palm, the dice.
    out.push(
        p("parlor_neon_heart", -HX + 0.06, 4.6, -8.6)
            .yaw(FRAC_PI_2)
            .scale(1.3),
    );
    out.push(
        p("parlor_neon_star_gold", -HX + 0.06, 4.6, -16.4)
            .yaw(FRAC_PI_2)
            .scale(1.4),
    );
    out.push(p("parlor_dice_sign", -HX + 0.1, 1.5, -12.5).scale(0.9));
    // Over the winners' circle, the crown.
    out.push(p("parlor_crown", -HX + 0.06, 4.4, -20.0).yaw(FRAC_PI_2));
    // The seven, round a hoop on the back wall over the wheel: the
    // heptagram drawn the only way axis-aligned bodies can draw one.
    for k in 0..7 {
        let a = k as f32 * TAU / 7.0;
        out.push(
            p(
                "parlor_neon_star_gold",
                0.75 * a.sin(),
                5.2 + 0.75 * a.cos(),
                -D + 0.06,
            )
            .scale(0.5),
        );
    }
    // A clover and a heart either side of the wheel.
    out.push(p("parlor_neon_clover", -4.4, 4.0, -D + 0.05).scale(1.2));
    out.push(p("parlor_neon_heart", 4.0, 4.0, -D + 0.05).scale(1.2));
    // A bolt down the stair wall, and bulbs along the balcony's edge.
    out.push(
        p("parlor_neon_zap", HX - 0.06, 4.2, -3.0)
            .yaw(-FRAC_PI_2)
            .scale(2.4),
    );
    for z in [-11.25, -16.0, -20.75] {
        out.push(
            p("parlor_marquee", BALC_X - 0.05, LOFT - 0.15, z)
                .yaw(FRAC_PI_2)
                .scale(0.5),
        );
    }
}

// ---- Light ----

/// What the house promises.
const GOLD: Color = Color::srgb(1.0, 0.78, 0.36);
/// What the house delivers.
const ROSE: Color = Color::srgb(1.0, 0.36, 0.62);
const VIOLET: Color = Color::srgb(0.62, 0.42, 1.0);
const WARM: Color = Color::srgb(1.0, 0.86, 0.68);
const MONEY: Color = Color::srgb(0.6, 1.0, 0.7);
const WORK: Color = Color::srgb(0.92, 0.97, 1.0);

fn lamps() -> Vec<Lamp> {
    let l =
        |x: f32, y: f32, z: f32, c: Color, lm: f32, r: f32| Lamp::new(Vec3::new(x, y, z), c, lm, r);
    vec![
        // The felt, under the chandelier.
        l(-0.6, 3.2, -12.5, GOLD, 1_600_000.0, 13.0),
        // The wheel.
        l(0.0, 4.6, -18.8, GOLD, 1_300_000.0, 11.0),
        // The winners' circle.
        l(-8.6, 4.2, -20.0, GOLD, 500_000.0, 7.0),
        // The foyer.
        l(0.5, 2.8, -2.4, WARM, 800_000.0, 10.0),
        // The trophy cabinet, lit like a case of medals.
        l(6.0, 2.2, -1.6, ROSE, 250_000.0, 4.0),
        // The cage's money light.
        l(-7.5, 2.3, -2.5, MONEY, 300_000.0, 6.0),
        // The port slots in rose; the starboard ones in violet.
        l(-8.6, 2.2, -13.5, ROSE, 600_000.0, 9.0),
        l(7.5, 2.4, -16.0, VIOLET, 600_000.0, 9.0),
        // The balcony.
        l(7.6, 5.4, -17.0, WARM, 500_000.0, 9.0),
        // The hall's high fill, rose.
        l(-1.0, 5.6, -9.0, ROSE, 900_000.0, 18.0),
    ]
}

fn switches() -> Vec<Switch> {
    vec![
        // The house lights: the work lamps, hung over the felt.
        Switch {
            bit: verbs::HOUSE_LIGHTS,
            on: leak(
                [(-4.0, -10.0), (2.0, -10.0), (-4.0, -15.0), (2.0, -15.0)]
                    .iter()
                    .map(|&(x, z)| p("pendant_shade", x, ROOF, z).scale(1.4))
                    .collect(),
            ),
            off: &[],
            lamps: leak(vec![
                Lamp::new(Vec3::new(-1.0, 5.4, -12.5), WORK, 5_000_000.0, 26.0),
                Lamp::new(Vec3::new(0.0, 5.4, -3.0), WORK, 2_000_000.0, 16.0),
                Lamp::new(Vec3::new(0.0, 5.0, -20.0), WORK, 2_000_000.0, 16.0),
            ]),
        },
        // The jackpot: gold spilled on the stage, and the beacon.
        Switch {
            bit: verbs::JACKPOT,
            on: leak(jackpot()),
            off: &[],
            lamps: leak(vec![
                Lamp::new(
                    Vec3::new(0.0, 5.6, -20.0),
                    Color::srgb(1.0, 0.15, 0.1),
                    3_000_000.0,
                    18.0,
                ),
                Lamp::new(Vec3::new(0.0, 1.2, -18.0), GOLD, 1_200_000.0, 8.0),
            ]),
        },
        // The drapes: shut over the window, or tied back off it.
        Switch {
            bit: verbs::DRAPES,
            on: leak(vec![
                p("parlor_curtain", HX - 0.25, LOFT, -13.8)
                    .yaw(-FRAC_PI_2)
                    .scale(0.5),
                p("parlor_curtain", HX - 0.25, LOFT, -17.6)
                    .yaw(-FRAC_PI_2)
                    .scale(0.5),
            ]),
            off: leak(vec![
                p("parlor_curtain_shut", HX - 0.2, LOFT, -17.5)
                    .yaw(-FRAC_PI_2)
                    .scale(0.5),
                p("parlor_curtain_shut", HX - 0.2, LOFT, -15.0)
                    .yaw(-FRAC_PI_2)
                    .scale(0.5),
            ]),
            lamps: leak(vec![Lamp::new(
                Vec3::new(8.5, 4.6, -15.0),
                Color::srgb(0.7, 0.8, 1.0),
                400_000.0,
                8.0,
            )]),
        },
    ]
}

/// The jackpot's spill: coins and bars out across the stage in front of
/// the wheel.
fn jackpot() -> Vec<Prop> {
    let mut out = Vec::new();
    for (k, (x, z)) in [
        (-1.6, -18.5),
        (-0.6, -18.1),
        (0.6, -18.3),
        (1.7, -18.8),
        (0.0, -19.2),
        (-1.0, -19.3),
    ]
    .iter()
    .enumerate()
    {
        out.push(
            p("parlor_coins", *x, 0.0, *z)
                .yaw(k as f32 * 1.3)
                .scale(2.6),
        );
    }
    for (k, x) in [-1.2, -0.5, 0.4, 1.1].iter().enumerate() {
        out.push(
            p("parlor_goldbar", *x, 0.0, -17.85 - (k % 2) as f32 * 0.3)
                .yaw(k as f32)
                .scale(1.8),
        );
    }
    for (k, x) in [-2.2, 2.2].iter().enumerate() {
        out.push(
            p("parlor_money", *x, 0.0, -18.4)
                .yaw(k as f32 + 0.4)
                .scale(2.5),
        );
    }
    out
}

fn flashes() -> Vec<Flash> {
    vec![
        // The big lever: the whole port bank jumps.
        Flash {
            n: verbs::LEVER,
            lamp: Some(Lamp::new(Vec3::new(-8.5, 2.0, -15.9), GOLD, 900_000.0, 9.0)),
            kick: leak(port_bank()),
            travel: Vec3::new(0.0, 0.12, 0.0),
            secs: 0.5,
        },
        // The dice, thrown down the craps table.
        Flash {
            n: verbs::DICE,
            lamp: Some(Lamp::new(
                Vec3::new(-5.6, 0.8, -14.4),
                Color::WHITE,
                400_000.0,
                6.0,
            )),
            kick: leak(vec![
                p("parlor_die", -5.4, PIT + 0.9, -13.6).scale(3.0),
                p("parlor_die", -5.7, PIT + 0.9, -13.9).yaw(0.7).scale(3.0),
            ]),
            travel: Vec3::new(0.0, 0.7, -1.2),
            secs: 0.7,
        },
        // The cashier's bell.
        Flash {
            n: verbs::BELL,
            lamp: Some(Lamp::new(Vec3::new(-4.6, 1.8, -2.2), WARM, 300_000.0, 5.0)),
            kick: &[],
            travel: Vec3::ZERO,
            secs: 0.4,
        },
    ]
}

fn windows() -> Vec<Window> {
    vec![
        // The balcony's window, behind its drapes: the whole of the two
        // modules the paper leaves out, balcony to roof. At 2.8 m it
        // stopped a hand under the roof and a hand over the balcony's
        // deck, and the void showed over and under it.
        Window {
            at: Vec3::new(HX + 0.02, (LOFT + ROOF + 0.05) * 0.5, -15.0),
            w: 5.0,
            h: ROOF + 0.05 - LOFT,
            facing: -Vec3::X,
        },
    ]
}

#[cfg(test)]
mod tests {
    use bevy::prelude::Vec3;
    use space_trucking::sim::room::{Host, Rooms, SHIP, STARBOARD};

    use crate::rig::EYE_HEIGHT;
    use crate::room::{Envelope, Placed, charts, frame};

    /// The ship, and the parlor at its starboard airlock, as the body
    /// walks them.
    fn envelope() -> Envelope {
        let net = Host::Parlor.net().expect("the parlor brings a space");
        let parlor = Placed {
            id: STARBOARD,
            host: Some(Host::Parlor),
            net,
            frame: frame(STARBOARD),
            charts: charts(STARBOARD, net),
        };
        let ship = Placed::of(&Rooms::new(), SHIP).expect("the ship");
        Envelope::of(&[ship, parlor])
    }

    /// Walk the body through `legs` (plan points in the parlor's frame),
    /// a small step at a time; answers where it got to, in that frame.
    fn walk(env: &Envelope, from: (f32, f32), legs: &[(f32, f32)]) -> Vec3 {
        let f = frame(STARBOARD);
        let mut eye = f.transform_point(Vec3::new(from.0, EYE_HEIGHT, from.1));
        for &(x, z) in legs {
            for _ in 0..4000 {
                let mut d = f.transform_point(Vec3::new(x, 0.0, z)) - eye;
                d.y = 0.0;
                if d.length() < 0.05 {
                    break;
                }
                eye = env.step(eye, eye + d.normalize() * 0.02, EYE_HEIGHT);
            }
        }
        f.to_matrix().inverse().transform_point3(eye)
    }

    fn near(at: Vec3, x: f32, z: f32) -> bool {
        (at.x - x).abs() < 0.2 && (at.z - z).abs() < 0.2
    }

    /// From the airlock down the steps to the felt and the croupier's
    /// rail; round the port rim to the winners' circle; up the stair onto
    /// the balcony.
    #[test]
    fn the_parlor_is_walkable_from_the_mouth() {
        let env = envelope();
        let at = walk(&env, (0.0, 0.6), &[(0.0, -1.0), (0.0, -12.0), (0.3, -16.8)]);
        assert!(near(at, 0.3, -16.8), "stopped short of the rail at {at}");
        assert!(
            (at.y - (-1.25 + EYE_HEIGHT)).abs() < 0.1,
            "not down in the pit: {at}"
        );
        let at = walk(
            &env,
            (0.0, 0.6),
            &[
                (0.0, -2.0),
                (-4.0, -4.0),
                (-8.6, -6.5),
                (-8.6, -19.0),
                (-8.6, -21.5),
            ],
        );
        assert!(near(at, -8.6, -21.5), "stopped short of the circle at {at}");
        let at = walk(
            &env,
            (0.0, 0.6),
            &[(0.0, -2.0), (8.7, -3.5), (8.7, -11.0), (7.5, -18.0)],
        );
        assert!(near(at, 7.5, -18.0), "stopped short on the balcony at {at}");
        assert!(
            (at.y - (3.0 + EYE_HEIGHT)).abs() < 0.1,
            "not up on the balcony: {at}"
        );
    }
}
