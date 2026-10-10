//! The suspicious-cargo omen: the game's first event, plus ambient creaks.
//!
//! **The blackout** (DESIGN.md, Lore; docs/ECONOMY.md, 4.3). Departing
//! with a ruin fragment aboard, *very* occasionally — one leg in
//! [`OMEN_CHANCE`] — schedules an omen somewhere in the middle half of the
//! leg. The ship's electric light dies to nothing ([`Omen::light`] goes to
//! zero; fire, candles and luminous paint burn on, because they never ran
//! on the ship's power), the fragment's hum swells loud, and then the
//! lights come back as the jump lands and skips most of the remaining
//! distance. Whether a leg rolls one and when it starts both derive from
//! the seed and the leg count, so the whole episode replays and saves
//! exactly.
//!
//! Structurally [`Omen`] is an event sibling (encounters are the other):
//! its own state struct, a deterministic schedule hashed off
//! the seed, `on_depart` / `on_dock` / `on_tick` hooks called from `Sim`,
//! its own save line, its own cues. The one extra hook, [`Omen::travel_tick`],
//! exists because this event steers leg progress; a sibling adds hooks like
//! that when its mechanics genuinely need them, and no framework grows.

use super::{Cue, TICK_DT, splitmix, step_toward};

/// **How rarely a leg with a fragment aboard goes dark**, as a chance
/// denominator: one leg in eight. Owner direction: *very* occasional. A
/// fragment usually rides one or two legs, Venus or the outer ring to
/// the Guild, so a crew sees it once in several hauls.
pub const OMEN_CHANCE: u64 = 8;

/// Salt for the omen's roll, so whether a leg goes dark never correlates
/// with when in it the dark would come.
const OMEN_SALT: u64 = 0x0B1A_C0D7;

/// The dark, before the jump fires: 5 s.
const OMEN_LEAD_TICKS: u32 = 300;

/// Wake duration after the jump before the omen ends: 1.5 s.
const OMEN_TAIL_TICKS: u32 = 90;

/// Electric light while an omen is on: none at all.
const LIGHT_DARK: f32 = 0.0;

/// Light easing rate: full to dark (and back) over 0.6 s. The lights die
/// fast, the way a brownout takes a ship, not a fade.
const LIGHT_RATE: f32 = 1.0 / 0.6;

/// Omen swell rate: silence-to-full over 2 s.
const OMEN_RATE: f32 = 0.5;

/// Fraction of the remaining leg a jump skips, as a ratio.
const JUMP_SKIP_NUM: u64 = 3;
const JUMP_SKIP_DEN: u64 = 4;

/// Ticks per creak window: roughly one creak every 8 s of travel.
const CREAK_WINDOW: u64 = 480;

/// Salt so creak hashes never collide with visit or leg hashes.
const CREAK_SALT: u64 = 0xC4EA_4B00;

/// Where the current leg's event is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    /// Dimming and swelling, counting down to the jump.
    Omen {
        elapsed: u32,
    },
    /// Jump fired; easing back toward normal.
    Wake {
        elapsed: u32,
    },
}

/// Per-leg omen state plus the eased ambience values it drives.
#[derive(Clone, Debug)]
pub struct Omen {
    /// Progress tick the omen starts at, if this leg carries one.
    pub jump_at: Option<u64>,
    pub phase: Phase,
    /// Electric light aboard, `0..=1`, eased every tick: 1 normally, 0 in
    /// the blackout.
    pub light: f32,
    /// Omen intensity for the hum swell, `0..=1`, eased every tick.
    pub swell: f32,
}

impl Omen {
    pub const fn new() -> Self {
        Self {
            jump_at: None,
            phase: Phase::Idle,
            light: 1.0,
            swell: 0.0,
        }
    }

    /// Whether leg `legs` of the run seeded `seed` would go dark, were a
    /// fragment aboard when it departs: one leg in [`OMEN_CHANCE`].
    #[must_use]
    pub const fn due(seed: u64, legs: u64) -> bool {
        splitmix(seed ^ OMEN_SALT, legs) % OMEN_CHANCE == 0
    }

    /// Called once per departure with the run's leg count: if a suspicious
    /// crate is aboard and the leg is [`due`](Self::due) one, schedule an
    /// omen in `[leg_ticks / 2, leg_ticks * 3 / 4)`.
    pub fn on_depart(&mut self, seed: u64, legs: u64, leg_ticks: u64, suspicious: bool) {
        self.jump_at = (suspicious && Self::due(seed, legs)).then(|| {
            let lo = leg_ticks / 2;
            let hi = leg_ticks * 3 / 4;
            lo + splitmix(seed, legs) % (hi - lo).max(1)
        });
    }

    /// One travel tick: walk the omen phases, skipping `progress` ahead when
    /// the jump fires.
    pub fn travel_tick(&mut self, progress: &mut u64, leg_ticks: u64, cues: &mut Vec<Cue>) {
        match self.phase {
            Phase::Idle => {
                if self.jump_at.is_some_and(|at| *progress >= at) {
                    self.phase = Phase::Omen { elapsed: 0 };
                    cues.push(Cue::OmenStart);
                }
            }
            Phase::Omen { elapsed } => {
                if elapsed + 1 >= OMEN_LEAD_TICKS {
                    *progress += (leg_ticks - *progress) * JUMP_SKIP_NUM / JUMP_SKIP_DEN;
                    self.phase = Phase::Wake { elapsed: 0 };
                    cues.push(Cue::Jump);
                } else {
                    self.phase = Phase::Omen {
                        elapsed: elapsed + 1,
                    };
                }
            }
            Phase::Wake { elapsed } => {
                if elapsed + 1 >= OMEN_TAIL_TICKS {
                    self.phase = Phase::Idle;
                    self.jump_at = None;
                    cues.push(Cue::OmenEnd);
                } else {
                    self.phase = Phase::Wake {
                        elapsed: elapsed + 1,
                    };
                }
            }
        }
    }

    /// Docked before the episode finished (a jump can land nearly on the
    /// pad): close it out so the omen cues always pair up.
    pub fn on_dock(&mut self, cues: &mut Vec<Cue>) {
        if self.phase != Phase::Idle {
            self.phase = Phase::Idle;
            cues.push(Cue::OmenEnd);
        }
        self.jump_at = None;
    }

    /// Every tick, traveling or docked: ease light and swell toward what the
    /// current phase asks for. Dark and humming until the jump; the jump
    /// brings the lights back and lets the hum go.
    pub fn on_tick(&mut self) {
        let (light_target, swell_target) = match self.phase {
            Phase::Idle | Phase::Wake { .. } => (1.0, 0.0),
            Phase::Omen { .. } => (LIGHT_DARK, 1.0),
        };
        self.light = step_toward(self.light, light_target, LIGHT_RATE * TICK_DT);
        self.swell = step_toward(self.swell, swell_target, OMEN_RATE * TICK_DT);
    }
}

/// A deterministic hull creak, at one random tick per [`CREAK_WINDOW`] of
/// travel. Derived purely from the window number, so it needs no state.
pub fn creak(seed: u64, tick: u64) -> Option<Cue> {
    let h = splitmix(seed ^ CREAK_SALT, tick / CREAK_WINDOW);
    if tick % CREAK_WINDOW == h % CREAK_WINDOW {
        let intensity = ((h >> 32) % 800) as f32 / 1000.0 + 0.2;
        Some(Cue::Creak { intensity })
    } else {
        None
    }
}
