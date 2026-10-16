//! Space Trucking's 3D cabin: the Bevy first-person frontend.
//!
//! Everything that decides what happens lives in `space_trucking::sim` —
//! the deterministic library the retired 2D console ran, saves and all.
//! This binary is a window onto it: a cramped freighter cabin where the
//! console's regions are physical stations and the hold is a walkable
//! bay. `surface` maps cursor and crosshair rays onto sim coordinates,
//! `bridge` owns the sim/save/tape, and the view modules read sim state
//! back onto cabin geometry. The sim never learns it grew a third
//! dimension.

// Bevy systems take `Res`/`Query` by value; fighting pedantic over it
// per-function is noise.
#![allow(clippy::needless_pass_by_value)]

mod air;
mod airlock;
mod art;
mod audio;
mod bridge;
mod canvas;
mod coat;
mod console;
mod crt;
mod drive;
#[cfg(test)]
mod fittings;
mod fixture;
#[cfg(test)]
mod footing;
mod fx;
mod gesture;
mod glow;
mod guise;
mod helm;
#[cfg(test)]
mod holes;
mod keys;
mod look;
mod menu;
#[cfg(test)]
mod mirror;
mod outline;
mod palette;
mod pieces;
mod placed;
#[cfg(test)]
mod plates;
mod poi;
mod prop;
#[cfg(test)]
mod reach;
#[cfg(test)]
mod rest;
mod rig;
mod room;
mod ship;
#[cfg(test)]
mod solid;
#[cfg(test)]
mod spill;
#[cfg(test)]
mod stairs;
mod stamps;
mod surface;
mod viewport;
#[cfg(test)]
mod void;
#[cfg(test)]
mod walls;
mod wares;
mod wear;
#[cfg(test)]
mod zfight;

use std::time::Duration;

use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::time::{TimeSystems, Virtual};
use bevy::window::PresentMode;
use space_trucking::sim::room::{Host, PORT, RoomId, STARBOARD};

use bridge::{Bridge, FrameInput, FrameOutcome};
use surface::VirtualPointer;

/// The shell's one resource: the bridge (sim, save, tape) plus the two
/// bits of frontend-only state the sim refuses to own.
#[derive(Resource)]
pub struct Shell {
    pub bridge: Bridge,
    /// What this frame's advance concluded, for systems downstream.
    pub outcome: FrameOutcome,
    /// Mute is presentation; the audio systems consume it.
    pub muted: bool,
}

/// Frame phases: gather the pointer, advance the sim once, then let every
/// view read the fresh state (cues included) in peace.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Input,
    Advance,
    View,
}

/// **A judged run counts its clock instead of measuring it.**
///
/// Everything that moves in the cabin reads `Time::elapsed_secs` — the
/// breathing emissives, the CRT sweep, the console sway, the refusal
/// strobe, the drifting motes, the stars — and the dev modes that judge a
/// picture shoot at a frame NUMBER. Those two facts disagree: on a
/// machine whose startup, shader build and pipeline warm-up vary by
/// seconds (this one rasterises in software), frame 46 lands at a
/// different instant every run, every effect is sampled at a different
/// phase, and one view shot twice is two different pictures.
///
/// So a judged run takes the wall clock away from the game. The game
/// clock is paused and advanced by exactly one [`FRAME_STEP`] per frame,
/// which puts frame N at N × step whatever the machine did to get there.
/// No animation has to change: they all read the clock they always read,
/// and it now says the same thing at the same frame on every run.
///
/// `Time<Real>` is left alone, because the gauge measures with it — see
/// [`Gauge`], which is the one dev mode this is deliberately not applied
/// to.
///
/// The step is the sim's own tick, `TICK_DT`, to the last bit an `f32`
/// has (`tests::a_pinned_frame_is_one_tick_of_the_sim`). One rendered
/// frame is then exactly one simulated tick — the sim's accumulator
/// never drops a tick nor doubles one — and the settle counts below read
/// in world seconds as well as in frames.
const FRAME_STEP: Duration = Duration::from_nanos(16_666_667);

/// Pin the clock for a run that has to reproduce. Called by `--shot`, and
/// by nothing else.
fn pin_clock(app: &mut App) {
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    app.init_resource::<Step>()
        .add_systems(First, step_clock.after(TimeSystems));
}

/// The pinned clock's step: [`FRAME_STEP`], unless `--hz` asked for
/// another frame rate. One frame is then no longer one tick of the sim —
/// which is the point of asking: a driven run (`crate::drive`) shot at
/// thirty frames a second and again at a hundred and forty-four must
/// tell the same story, and wherever the two disagree something counts
/// frames where it should count seconds.
#[derive(Resource)]
struct Step(Duration);

impl Default for Step {
    fn default() -> Self {
        Self(FRAME_STEP)
    }
}

/// One frame of the pinned clock. The generic `Time` every view reads is
/// a copy of the game clock, so it is stepped in the same breath — Bevy
/// took its copy while the clock was still paused.
fn step_clock(step: Res<Step>, mut game: ResMut<Time<Virtual>>, mut time: ResMut<Time>) {
    game.advance_by(step.0);
    *time = game.as_generic();
}

/// Dev tooling: `--shot <path>` renders a settling period, saves one
/// screenshot of the window, and exits — the visual-verification loop.
///
/// It runs on the pinned clock ([`FRAME_STEP`]), so the same view shot
/// twice is the same picture.
#[derive(Resource)]
struct ShotMode {
    path: String,
    frames: u32,
    fired: bool,
    /// `--seq`: the seconds after the settle to fire at, each to its own
    /// file (`crate::drive`). Empty is the one shot, at the settle.
    seq: Vec<f32>,
    /// How many of `seq` have fired.
    taken: usize,
}

impl ShotMode {
    const fn new(path: String, seq: Vec<f32>) -> Self {
        Self {
            path,
            frames: 0,
            fired: false,
            seq,
            taken: 0,
        }
    }

    /// Where the shot fired at `at` seconds lands: the path itself for a
    /// single shot, and the path with the milliseconds before its
    /// extension for one of a sequence.
    fn path_at(&self, at: f32) -> String {
        if self.seq.is_empty() {
            return self.path.clone();
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ms = (at * 1000.0).round() as u32;
        let path = std::path::Path::new(&self.path);
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("shot");
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("png");
        path.with_file_name(format!("{stem}-{ms:05}.{ext}"))
            .display()
            .to_string()
    }
}

/// Frames burned before the shutter: long enough for a glide to finish
/// and the room to be lit, and on the pinned clock exactly three quarters
/// of a world second, every run.
const SHOT_SETTLE: u32 = 45;

/// Dev tooling: `--gauge <frames>` lets the scene settle, times that many
/// frames, prints one line, and exits.
///
/// It measures the thing the exterior pass actually claims — that the
/// cost of a wall of windows does not track the number of windows — and
/// it measures it the only way a claim like that can be honest, which is
/// with a control arm on the same code path (`--grouping pane`). The
/// numbers are meaningless in absolute terms wherever this runs (the
/// container's GPU is llvmpipe, in software); the CURVE across
/// `--panes 1 2 4 8` is the whole reading.
///
/// It reads `Time<Real>` and not the game clock, deliberately: the
/// virtual clock CLAMPS a long frame (Bevy's `max_delta`, a quarter of
/// a second) so that a stalled frame cannot throw the sim's catch-up.
/// That is exactly right for the game and exactly wrong for a gauge —
/// it silently floors every measurement worse than the clamp, which is
/// to say every measurement the gauge exists to take.
///
/// The counted clock the judged modes run on ([`FRAME_STEP`]) is the
/// same argument a second time, and louder: it would hand the gauge
/// back the step it was given. So the gauge is not on it — and because
/// the pin stops at the game clock, it could not reach this measurement
/// even if some future flag put the two modes in one process.
#[derive(Resource)]
struct Gauge {
    want: u32,
    frames: u32,
    /// Seconds accumulated over the measured window.
    took: f32,
    panes: usize,
    grouping: viewport::Grouping,
}

/// Frames burned before the gauge starts counting: the same settle the
/// screenshot path takes, for the same reason — a cold pipeline is not
/// what anybody is asking about.
const GAUGE_SETTLE: u32 = 60;

/// The cabin's own `--view` roam poses. Rooms derive theirs from the
/// graph (`room::preset`); these three are the starter cabin's, and they
/// stand back one cell further than they once did — the 8×7 floor put a
/// cell of room between every hull plane and where it was, and a
/// viewpoint that did not follow ends up nose-first on the wall it is
/// meant to frame.
fn cabin_preset(name: &str, rig: &mut rig::CameraRig) {
    match name {
        // Outside, off whatever is docked: the camera sees the void layer.
        "berth" => rig.drydock = true,
        // Outside, in dry dock: the one view that is not from aboard. It
        // stands off the bow and well above it, high enough to read the
        // whole ship. Not off either beam: a host berths at the port mouth
        // and an event at the starboard one, and each runs tens of metres
        // out from it, so an eye off the port bow stood on the roof of
        // whatever was docked (every run starts at the Guild) and saw no
        // ship at all. Over the bow, the ship is in the middle and what is
        // berthed stands off to either side.
        "drydock" => {
            let eye = Vec3::new(5.0, 14.0, -24.0);
            let at = Vec3::new(0.0, 2.0, -1.0);
            let d = at - eye;
            rig.pos = eye;
            rig.yaw = (-d.x).atan2(-d.z);
            rig.pitch = d.y.atan2(d.xz().length());
            rig.drydock = true;
        }
        _ => {}
    }
}

/// A fresh world, already `along` of the way through its first leg, as a
/// save string (`--underway`).
///
/// Dev tooling, and it cheats at nothing: it charts a POI and pulls the
/// launch handle through the sim's own `InputFrame` interface, exactly as
/// a player would, then runs the leg on. Whatever the gates say, they say
/// — a world that refuses to launch simply boots docked.
#[allow(clippy::cast_sign_loss)] // the fraction is clamped non-negative below
fn cast_off(seed: u64, along: f32) -> String {
    use space_trucking::sim::{InputFrame, ShipState, Sim, TICK_DT, layout};
    let mut sim = Sim::new(seed);
    let press = |at| InputFrame {
        pointer: at,
        press: true,
        held: true,
        ..InputFrame::default()
    };
    if let ShipState::Docked(here) = sim.ship().state
        && let Some(there) = (0..12_u8).find(|&id| id != here && sim.poi_chartable(id))
    {
        sim.advance(0.0, &press(sim.poi_pos(there)));
        sim.advance(0.0, &press(canvas::rect_center(layout::LAUNCH_LEVER)));
        sim.advance(TICK_DT, &InputFrame::default());
    }
    if let ShipState::Traveling { leg_ticks, .. } = sim.ship().state {
        sim.fast_forward((leg_ticks as f32 * along.clamp(0.0, 1.0)) as u64);
    }
    sim.save_string()
}

// One paragraph per dev flag, each argued where it stands; splitting the
// boot in half would only put half the arguments somewhere else.
#[allow(clippy::too_many_lines)]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dev = args.iter().any(|arg| arg == "--dev");
    // `--fixture`: boot the developer showcase save (one of everything,
    // actuated off defaults; see `fixture`) in a sandbox that never
    // writes over the real save. For sweeping the attachment surface.
    let fixture = args.iter().any(|arg| arg == "--fixture");
    let flag_value = |flag: &str| {
        args.iter()
            .position(|arg| arg == flag)
            .and_then(|at| args.get(at + 1).cloned())
    };
    // `--assets`: print every asset id and colourway the game can place
    // (`placed::every`) and exit — what a shipped build has to carry.
    if args.iter().any(|arg| arg == "--assets") {
        print!("{}", placed::render());
        return;
    }
    let shot = flag_value("--shot");
    // `--props <name>`: a bare stage with one named prop set on it
    // (`prop::demo`) and nothing of the game — no save read, no sim — so
    // a prop's box and its mesh can be shot standing in the same place,
    // once per build.
    if let Some(name) = flag_value("--props") {
        show_props(&name, shot);
        return;
    }
    // `--menu`: boot with the `Esc` menu standing open. Dev tooling for
    // screenshot runs (the menu is a click away otherwise), kept because
    // a shot of the meta-controls is exactly the kind of thing that
    // wants capturing without a hand on the keyboard. `--menu keys` opens
    // it on the carry's keys page, whose layout is a thing a screenshot is
    // for (`menu::Page::Keys`).
    let open_menu = args.iter().any(|arg| arg == "--menu");
    let menu_page = if flag_value("--menu").as_deref() == Some("keys") {
        menu::Page::Keys
    } else {
        menu::Page::Reading
    };
    // `--view tank|lever|bay` boots parked at that viewpoint — mostly
    // for screenshot runs, harmless interactively. The bay has no focus
    // pose; its view is a roam pose facing aft. Both instrument
    // viewpoints find their pieces on the first frame, wherever the
    // board hangs them: there is no fixed station left to name.
    let view_name = flag_value("--view");
    let view = view_name.as_deref().and_then(|name| match name {
        "tank" => Some(rig::Focus::Tank),
        "lever" => Some(rig::Focus::Lever),
        _ => None,
    });
    let mut boot_rig = rig::CameraRig::boot(view);
    if let Some(name) = view_name.as_deref() {
        cabin_preset(name, &mut boot_rig);
    }

    // `--panes n`: the stress board — the starter ship with every window
    // stripped and `n` hung on one wall (`fixture::panes_board`). The
    // scaling measurement's own fixture, and at `n = 0` the sold-window
    // case: no pane, no aperture, no view, solid hull.
    let panes = flag_value("--panes").and_then(|n| n.parse::<usize>().ok());
    // `--grouping wall|pane`: which law the exterior gathers panes by.
    // `wall` is what ships; `pane` is the control arm the curve is read
    // against (see `viewport::Grouping`).
    let grouping = match flag_value("--grouping").as_deref() {
        Some("pane") => viewport::Grouping::Pane,
        _ => viewport::Grouping::Wall,
    };

    // `--underway`: a world that has already cast off, so the transit sky
    // — star streaks, the destination growing off the bow — can be looked
    // at without waiting out a leg. Sandboxed exactly like `--fixture`.
    // `--underway 0.995` sets out that far through the leg instead of
    // three quarters, for watching an arrival land.
    let underway = args.iter().any(|arg| arg == "--underway");
    let along = flag_value("--underway")
        .and_then(|f| f.parse::<f32>().ok())
        .unwrap_or(0.75);
    // `--docked n`: the fixture board, moored at POI `n` instead of the
    // Guild. Every run starts at the Guild, so this is the only way to
    // *look* at the other eleven stations' rooms — which is exactly what
    // a per-station design agent has to do before it can judge anything
    // it wrote (`crate::poi`).
    let docked = flag_value("--docked").and_then(|n| n.parse::<u8>().ok());
    // `--alongside wreck|parlor|pump`: a leg with that event room already
    // attached. `--docked n` berths any of the twelve stations, but the
    // three rooms nobody keeps are met in transit and gone by the next
    // dock, so this is the only way to stand in one — or to photograph
    // its shell with `--view berth` (`fixture::alongside`).
    let met = flag_value("--alongside")
        .and_then(|name| match name.as_str() {
            "wreck" => Some(Host::Wreck),
            "parlor" => Some(Host::Parlor),
            "pump" => Some(Host::Pump),
            _ => None,
        })
        .and_then(fixture::alongside);
    let _ = panes;
    // `--throw 0,2` (or `--throw all`): those toggle bits already thrown
    // in the visited space — the starboard one with `--alongside`, the
    // port one otherwise — so a host's on states can be photographed.
    let throw = flag_value("--throw").map(|bits| {
        if bits == "all" {
            u16::MAX
        } else {
            bits.split(',')
                .filter_map(|bit| bit.trim().parse::<u8>().ok())
                .fold(0_u16, |word, bit| word | 1 << (bit % 16))
        }
    });
    let throw_into = |save: &str, slot: RoomId| {
        throw.map_or_else(
            || save.to_owned(),
            |bits| fixture::thrown(save, usize::from(slot), bits),
        )
    };
    // `--showcase`: whichever board was asked for, with the ship's
    // rubbish swept out and the economy's tells set out instead — fresh
    // and spoiled food, stamped post, big and small things at their own
    // size (`fixture::showcase`).
    // `--showcase post` lays out every stamp instead, a letter bundle and
    // a parcel for each place on the chart (`fixture::post`).
    let showcase = args.iter().any(|arg| arg == "--showcase");
    let post = flag_value("--showcase").as_deref() == Some("post");
    // `--hum`: the same, but with a ruin fragment's hum set out instead —
    // a lamp and a screen in its reach gone dark beside a pair out of it,
    // specimens kept cold and left warm, and the Guild's contraband
    // (`fixture::humming`).
    let hum = args.iter().any(|arg| arg == "--hum");
    let dress = |save: String| {
        if hum {
            fixture::humming(&save)
        } else if post {
            fixture::post(&save)
        } else if showcase {
            fixture::showcase(&save)
        } else {
            save
        }
    };
    // `--blackout`: the hum board cast off and held, paused, in the middle
    // of the blackout omen, every electric light aboard out
    // (`fixture::blackout`).
    let blackout = args
        .iter()
        .any(|arg| arg == "--blackout")
        .then(fixture::blackout)
        .flatten();
    // `--stock all` (or `--stock FineWine,PaintTin`): the visited host's
    // shelf cleared and set with one piece of every look its maker draws
    // for those kinds — `all` is its exports (`fixture::exports`) — so
    // the colourways and sizes are judged under the place's own light.
    // `--stock-skip n` pages past the first `n` looks when the shelf is
    // too short for them all (`fixture::stocked`).
    let stock = flag_value("--stock");
    let stock_skip = flag_value("--stock-skip")
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(0);
    let shelve = |save: String, slot: RoomId, origin: space_trucking::sim::cargo::Origin| {
        let Some(names) = stock.as_deref() else {
            return save;
        };
        let kinds = if names == "all" {
            fixture::exports(origin)
        } else {
            names
                .split(',')
                .filter_map(|name| {
                    space_trucking::sim::Kind::ALL
                        .iter()
                        .copied()
                        .find(|kind| format!("{kind:?}").eq_ignore_ascii_case(name.trim()))
                })
                .collect()
        };
        fixture::stocked(&save, slot, origin, &kinds, stock_skip)
    };
    // `--deliveries n`: the Guild's delivery tally set to `n`, so the
    // hangar shutter's progress lamps can be shot lit by a real count
    // (`fixture::delivered`).
    let deliveries = flag_value("--deliveries").and_then(|n| n.parse::<u32>().ok());
    let tally =
        |save: String| deliveries.map_or_else(|| save.clone(), |n| fixture::delivered(&save, n));
    let met_origin = match flag_value("--alongside").as_deref() {
        Some("wreck") => space_trucking::sim::cargo::Origin::Wreck,
        Some("parlor") => space_trucking::sim::cargo::Origin::Casino,
        _ => space_trucking::sim::cargo::Origin::Pump,
    };
    let met = met
        .map(|save| {
            tally(shelve(
                dress(throw_into(&save, STARBOARD)),
                STARBOARD,
                met_origin,
            ))
        })
        .or(blackout);
    // `--load <file>`: boot that save, sandboxed like every other board —
    // a `cabin.data` (its timestamp line is skipped) or a `--dump`. With
    // `--dump <file>`, which writes the world as the run leaves it, a
    // played session can be cut into driven runs that each pick up where
    // the last one stopped: the leg flown in one, the dock walked in the
    // next, the station in a third (`crate::drive`). An unreadable file is
    // said once and a fresh board stands in.
    let loaded = flag_value("--load").and_then(|path| {
        let text = std::fs::read_to_string(&path)
            .map_err(|why| eprintln!("--load: {path}: {why}"))
            .ok()?;
        let save = text
            .split_once('\n')
            .filter(|(stamp, _)| stamp.trim().parse::<f64>().is_ok())
            .map_or(text.as_str(), |(_, save)| save);
        space_trucking::sim::Sim::from_save(save)
            .map_err(|why| eprintln!("--load: {path}: {why:?}"))
            .ok()
            .map(|_| save.to_owned())
    });
    let met = loaded.or(met);
    let mut bridge = {
        met.as_deref().map_or_else(
            || {
                if underway {
                    Bridge::boot_fixture(&cast_off(7, along))
                } else if let Some(poi) = docked {
                    Bridge::boot_fixture(&tally(shelve(
                        dress(throw_into(&fixture::docked_at(poi), PORT)),
                        PORT,
                        space_trucking::sim::cargo::Origin::Station(poi),
                    )))
                } else if fixture || showcase || hum {
                    Bridge::boot_fixture(&dress(fixture::SAVE.clone()))
                } else {
                    Bridge::boot(dev)
                }
            },
            Bridge::boot_fixture,
        )
    };
    // A run that judges a picture — the screenshot — must give
    // the same answer twice, so it counts its clock instead of measuring
    // it: the frames come off a fixed step ([`FRAME_STEP`]) and the world
    // stops reading the wall (`Bridge::steady`).
    let judged = shot.is_some();
    if judged {
        bridge.steady();
    }
    // The room presets are DERIVED, like everything else about a room:
    // they ask the graph where the room is and stand in the middle of it
    // facing the wall the view is named for. Attach the trade room
    // somewhere else and `--view trade` follows it.
    // The window's own presets are derived the same way, off the board
    // rather than off the graph: `--view pane|pane-port|pane-stbd` stands
    // at whatever wall the glass is actually hung on (`viewport::preset`).
    if let Some(name) = view_name.as_deref()
        && let Some(pose) =
            room::preset(bridge.sim.rooms(), name).or_else(|| viewport::preset(&bridge.sim, name))
    {
        boot_rig.pos = pose.0;
        boot_rig.yaw = pose.1;
        boot_rig.pitch = pose.2;
    }

    // `--eye x,y,z --at x,y,z [--in ship|port|starboard]`: a free camera
    // for screenshot runs, in metres of that space's own frame (a docked
    // host's mouth is its origin and its depth runs to −Z). The tool a
    // design agent frames its own place with, without a preset in common
    // code. The eye stands outside the walk envelope's say-so on purpose;
    // `--outside` adds the void layer, for photographing a shell.
    let triple = |flag: &str| {
        flag_value(flag).and_then(|text| {
            let v: Vec<f32> = text
                .split(',')
                .filter_map(|t| t.trim().parse().ok())
                .collect();
            (v.len() == 3).then(|| Vec3::new(v[0], v[1], v[2]))
        })
    };
    if let (Some(eye), Some(at)) = (triple("--eye"), triple("--at")) {
        let space = match flag_value("--in").as_deref() {
            Some("port") => space_trucking::sim::PORT,
            Some("starboard") => space_trucking::sim::STARBOARD,
            _ => space_trucking::sim::SHIP,
        };
        let frame = room::frame(space);
        let (eye, at) = (frame.transform_point(eye), frame.transform_point(at));
        let d = at - eye;
        boot_rig.pos = eye;
        boot_rig.yaw = (-d.x).atan2(-d.z);
        boot_rig.pitch = d.y.atan2(d.xz().length());
        // `--outside`: also see the void layer, for a look at a shell.
        boot_rig.drydock = args.iter().any(|arg| arg == "--outside");
    }

    let mut app = App::new();
    app.add_plugins(engine(judged))
        .insert_resource(Shell {
            bridge,
            outcome: FrameOutcome::default(),
            muted: false,
        })
        .insert_resource(boot_rig)
        .init_resource::<VirtualPointer>()
        .configure_sets(Update, (Phase::Input, Phase::Advance, Phase::View).chain())
        .insert_resource(menu::Menu::boot(open_menu).on(menu_page))
        // The carry's keys, as the player last left them: read from the file
        // beside the save, defaults where there is none (`crate::keys`).
        .insert_resource(keys::Bindings::boot())
        .insert_resource(grouping)
        .add_plugins((
            air::AirPlugin,
            airlock::AirlockPlugin,
            audio::AudioPlugin,
            crt::CrtPlugin,
            helm::HelmPlugin,
            look::LookPlugin,
            fx::FxPlugin,
            gesture::GesturePlugin,
            menu::MenuPlugin,
            outline::OutlinePlugin,
            pieces::PiecesPlugin,
            prop::PropPlugin,
            room::RoomsPlugin,
            viewport::ViewportPlugin,
        ))
        .add_systems(Startup, rig::spawn)
        .add_systems(
            Update,
            (
                // After the survey, so the body is put back aboard against
                // the envelope this frame's graph actually has, and before
                // anything walks, aims or glides from where it stands.
                keep_aboard.after(room::survey),
                // The menu takes the keyboard first: an `Esc` it answers is
                // an `Esc` the camera must never also act on.
                menu::keys,
                rig::steer,
                rig::pose,
                rig::present_mode,
                surface::track_pointer,
            )
                .chain()
                .in_set(Phase::Input),
        )
        .add_systems(Update, advance.in_set(Phase::Advance))
        // The Guild's hangar tally reads the sim's count (poi/guild.rs).
        .add_systems(Update, poi::guild_tally.in_set(Phase::View));
    // **The seam.** Off in the default build and not merely inert there:
    // the half of `art` that reads a cache does not exist without the
    // feature, so a whitebox build has no line of code that could open a
    // file the licence keeps out of this repository.
    #[cfg(not(feature = "whitebox"))]
    art::plugin(&mut app);
    if judged {
        pin_clock(&mut app);
        // `--hz n`: the pinned clock steps at `n` frames a second instead
        // of the sim's own sixty (`Step`).
        if let Some(hz) = flag_value("--hz").and_then(|n| n.parse::<f64>().ok())
            && hz > 0.0
        {
            app.insert_resource(Step(Duration::from_secs_f64(1.0 / hz)));
        }
    }
    if let Some(path) = shot {
        // `--seq`, `--drive` and `--trace`: a sequence of shots, keys
        // pressed on the pinned clock, and the camera written down frame
        // by frame — the tools for what a still frame hides
        // (`crate::drive`).
        let seq = flag_value("--seq")
            .map(|times| {
                times
                    .split(',')
                    .filter_map(|t| t.trim().parse::<f32>().ok())
                    .collect()
            })
            .unwrap_or_default();
        let script = flag_value("--drive").map(|spec| {
            drive::Script::parse(&spec).unwrap_or_else(|why| {
                eprintln!("--drive: {why}");
                std::process::exit(2);
            })
        });
        drive::plugin(&mut app, script, args.iter().any(|arg| arg == "--trace"));
        app.insert_resource(ShotMode::new(path, seq))
            .add_systems(Update, shoot.in_set(Phase::View));
    }
    if let Some(path) = flag_value("--dump") {
        app.insert_resource(Dump(path)).add_systems(Last, dump);
    }
    if let Some(want) = flag_value("--gauge").and_then(|n| n.parse::<u32>().ok()) {
        app.insert_resource(Gauge {
            want,
            frames: 0,
            took: 0.0,
            panes: panes.unwrap_or(0),
            grouping,
        })
        .add_systems(Update, gauge.in_set(Phase::View));
    }
    if let AppExit::Error(code) = app.run() {
        std::process::exit(i32::from(code.get()));
    }
}

/// The `--props` stage: the engine, the prop plugin, the named set, and
/// the shutter when one was asked for.
fn show_props(name: &str, shot: Option<String>) {
    let Some(props) = prop::demo(name) else {
        eprintln!(
            "--props: no prop set called `{name}`; the sets are `demo`, `walls`, `guises` and `wares` (`wares2` …)"
        );
        std::process::exit(2);
    };
    let mut app = App::new();
    app.add_plugins(engine(shot.is_some()))
        .add_plugins(prop::PropPlugin);
    prop::stage(&mut app, props);
    if let Some(path) = shot {
        pin_clock(&mut app);
        app.init_resource::<drive::Since>()
            .insert_resource(ShotMode::new(path, Vec::new()))
            .add_systems(Update, shoot);
    }
    if let AppExit::Error(code) = app.run() {
        std::process::exit(i32::from(code.get()));
    }
}

/// The window's size: 1280 by 720, or `--size WxH` for a dev run that
/// has to see how the picture, the menu and the crosshair stand up at
/// another shape of screen.
fn window_size() -> (u32, u32) {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|arg| arg == "--size")
        .and_then(|at| args.get(at + 1))
        .and_then(|size| {
            let (w, h) = size.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .filter(|&(w, h): &(u32, u32)| w > 0 && h > 0)
        .unwrap_or((1280, 720))
}

/// **The engine, as every window of this game is configured**: the
/// game's own boot and the `--props` stage alike.
fn engine(judged: bool) -> impl PluginGroup {
    DefaultPlugins
        .set(WindowPlugin {
            primary_window: Some(Window {
                // The one place the game says its own name.
                title: "space trucking".into(),
                resolution: window_size().into(),
                present_mode: PresentMode::AutoVsync,
                ..default()
            }),
            ..default()
        })
        // Nearest sampling everywhere: small textures, hard edges.
        .set(ImagePlugin::default_nearest())
        // **A judged run waits for its shaders.** Bevy builds
        // pipelines off the frame loop and DRAWS WITHOUT THE MESHES
        // whose pipelines are not built yet, which is the right
        // trade for a game — a stutter beats a freeze — and the
        // wrong one for a shutter: on a busy machine the settle runs
        // out first and the picture is the clear colour with the
        // scene missing. Compiling in the frame that needs it costs
        // a judged run a slower start and nothing else.
        .set(RenderPlugin {
            synchronous_pipeline_compilation: judged,
            ..default()
        })
        // **The art cache is the asset root**, and only under the
        // feature that has an asset to load. Nothing else in this
        // game reads a file through the asset server — every mesh and
        // texture is cut in code — so there is no `assets/` directory
        // to share, and pointing the server straight at
        // `cargo xtask art resolve`'s output means a path out of the
        // index is a path the server takes verbatim.
        .set({
            #[cfg(not(feature = "whitebox"))]
            {
                AssetPlugin {
                    file_path: art::cache_root().display().to_string(),
                    ..default()
                }
            }
            #[cfg(feature = "whitebox")]
            {
                AssetPlugin::default()
            }
        })
}

/// Time the settled frame loop and report once. One line, parseable,
/// carrying the two facts that make the number mean anything: how many
/// panes were hanging and how many skies the exterior actually drew for
/// them. See [`Gauge`].
fn gauge(
    time: Res<Time<bevy::time::Real>>,
    skies: Option<Res<viewport::Skies>>,
    mut mode: ResMut<Gauge>,
    mut exit: MessageWriter<AppExit>,
) {
    mode.frames += 1;
    if mode.frames <= GAUGE_SETTLE {
        return;
    }
    mode.took += time.delta_secs();
    if mode.frames < GAUGE_SETTLE + mode.want {
        return;
    }
    let lit = skies.map_or(0, |skies| skies.lit());
    let mean = mode.took * 1000.0 / mode.want as f32;
    println!(
        "gauge panes={} grouping={:?} skies={lit} frames={} mean_ms={mean:.2}",
        mode.panes, mode.grouping, mode.want
    );
    exit.write(AppExit::Success);
}

/// `--dump <file>`: where the world is written as the run leaves it.
#[derive(Resource)]
struct Dump(String);

/// Write the world to the `--dump` file on the frame the app is told to
/// exit, and say where the body stood as the `--eye`/`--at` pair that
/// puts the next run's camera back there — the save keeps the world, not
/// the camera, which is the frontend's.
fn dump(
    mut exits: MessageReader<AppExit>,
    target: Res<Dump>,
    shell: Res<Shell>,
    rig: Res<rig::CameraRig>,
) {
    if exits.read().next().is_none() {
        return;
    }
    let save = shell.bridge.sim.save_string();
    if let Err(why) = std::fs::write(&target.0, save) {
        eprintln!("--dump: {}: {why}", target.0);
    }
    let eye = rig.pos;
    let at = eye + Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0) * Vec3::NEG_Z;
    eprintln!(
        "dump: {} --eye {:.3},{:.3},{:.3} --at {:.3},{:.3},{:.3}",
        target.0, eye.x, eye.y, eye.z, at.x, at.y, at.z
    );
}

/// Let the scene settle, capture the window once, exit when the write
/// lands. Drives the in-container visual verification loop.
#[allow(clippy::too_many_arguments)] // a system: its arguments are its queries
fn shoot(
    mut commands: Commands,
    mut mode: ResMut<ShotMode>,
    time: Res<Time>,
    mut since: ResMut<drive::Since>,
    capturing: Query<(), With<bevy::render::view::screenshot::Capturing>>,
    mut exit: MessageWriter<AppExit>,
    images: Res<Assets<Image>>,
    #[cfg(not(feature = "whitebox"))] dressed: Option<Res<art::Dressed>>,
    #[cfg(not(feature = "whitebox"))] shelf: Option<Res<art::Shelf>>,
    #[cfg(not(feature = "whitebox"))] assets: Res<AssetServer>,
) {
    mode.frames += 1;
    // **A dressed build waits for its art.** The settle is forty-five
    // pinned frames, and a purchased scene lands whenever the loader has
    // read its file, which on a slow disk or a small machine is later
    // than that — and a shot of a room whose walls are still on their
    // way in is a picture of the void. The whitebox build has nothing to
    // wait for, and a scene that failed stops nobody: it is already a
    // sentence on stderr and a whitebox in its place.
    // Placed props (`prop`) are waited on the same way, off the shelf
    // they were loaded through.
    #[cfg(not(feature = "whitebox"))]
    let settled = {
        let landed = |scene: &Handle<bevy::world_serialization::WorldAsset>| {
            !matches!(
                assets.recursive_dependency_load_state(scene),
                bevy::asset::RecursiveDependencyLoadState::NotLoaded
                    | bevy::asset::RecursiveDependencyLoadState::Loading
            )
        };
        dressed
            .as_deref()
            .is_none_or(|dressed| dressed.scenes().all(landed))
            && shelf.as_deref().is_none_or(|shelf| {
                shelf.scenes().all(landed)
                    && shelf.images().all(|image| {
                        !matches!(
                            assets.load_state(image),
                            bevy::asset::LoadState::NotLoaded | bevy::asset::LoadState::Loading
                        )
                    })
            })
    };
    #[cfg(feature = "whitebox")]
    let settled = true;
    // The settle ends once, and everything a driven run does is counted
    // from that moment (`crate::drive`).
    if since.0.is_none() && mode.frames > SHOT_SETTLE && settled {
        since.0 = Some(time.elapsed_secs());
    }
    let Some(now) = since.of(&time) else {
        return;
    };
    // The shutter's next instant: the settle for a single shot, the next
    // of `--seq` for a sequence.
    let due = if mode.seq.is_empty() {
        (!mode.fired).then_some(0.0)
    } else {
        mode.seq.get(mode.taken).copied().filter(|&at| now >= at)
    };
    if let Some(at) = due {
        mode.taken += 1;
        let last = mode.seq.is_empty() || mode.taken >= mode.seq.len();
        let path = mode.path_at(at);
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(path));
        if !last {
            return;
        }
        // From here on the last shot is in flight: count the frames it
        // takes to land from here.
        mode.frames = SHOT_SETTLE + 1;
        mode.fired = true;
        // What the frame holds in textures, said once: the number a
        // change to the art's VRAM is judged by (docs/ART_PIPELINE.md,
        // "Colourways and sizes"). Counted as RGBA8 texels.
        let (count, texels, large) =
            images
                .iter()
                .fold((0, 0u64, 0), |(count, texels, large), (_, image)| {
                    let size = image.texture_descriptor.size;
                    (
                        count + 1,
                        texels
                            + u64::from(size.width)
                                * u64::from(size.height)
                                * u64::from(size.depth_or_array_layers),
                        large + usize::from(size.width.max(size.height) >= 2048),
                    )
                });
        eprintln!(
            "shot: {count} images, {large} of them 2048 or larger, {} MiB as RGBA8",
            texels * 4 / (1024 * 1024)
        );
    } else if mode.fired && mode.frames > SHOT_SETTLE + 5 && capturing.is_empty() {
        exit.write(AppExit::Success);
    }
}

/// Gather this frame's input in sim terms and advance the world exactly
/// once — the sim drains pointer edges per call, so once is the law.
/// Focused stations get the freed cursor; roaming gets the crosshair
/// carry over the bay (and clicks on stations glide the camera instead,
/// empty-handed). Keys stay live in every mode.
///
/// **The world keeps turning while the menu stands.** The menu parks the
/// pointer (nothing of it reaches the sim as a click) but never freezes
/// the frame: the only honest pause is the sim's own, folded below like
/// any other toggle, so a paused game is paused because the sim says so
/// and a menu left open overnight still arrives somewhere.
#[allow(clippy::too_many_arguments)]
fn advance(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    pointer: Res<VirtualPointer>,
    camera: Res<rig::CameraRig>,
    grips: Res<gesture::Grips>,
    occupancy: Res<room::Occupancy>,
    bindings: Res<keys::Bindings>,
    mut menu: ResMut<menu::Menu>,
    mut shell: ResMut<Shell>,
) {
    let live = camera.interactive();
    let holding = shell.bridge.sim.held(0).is_some();
    let parting: Option<space_trucking::sim::RoomId> = None;
    let (at, press, held, release) = if parting.is_some() {
        (bridge::POINTER_PARKED, false, false, false)
    } else if camera.roaming() {
        // The carry: a roam click grabs what the crosshair rests on; the
        // drag then persists hands-free (`held` synthesized every frame,
        // the pointer tracking the aim, parked off the bay); the next
        // click places — or, aimed at nothing, snaps the piece home.
        // Right-click is the explicit cancel. The sim sees ordinary drag
        // frames; every rule, cue, and conservation test applies as-is.
        let clicked = buttons.just_pressed(MouseButton::Left);
        let cancel = holding && buttons.just_pressed(MouseButton::Right);
        let place = holding && clicked;
        let grab = !holding && clicked && pointer.station.is_some();
        (
            if cancel {
                bridge::POINTER_PARKED
            } else {
                pointer.sim
            },
            grab,
            grab || (holding && !place && !cancel),
            place || cancel,
        )
    } else if !live && holding {
        // Cargo in hand and no crosshair to carry it by: the menu or the
        // desktop has the cursor, or the camera is walking back out of a
        // focus a press there lifted something in (`rig::steer`). A
        // frame without a held signal would snap the piece home (the
        // sim's phantom-pointer guard), so the grip keeps synthesizing
        // until the body roams again and the carry goes on.
        (bridge::POINTER_PARKED, false, true, false)
    } else {
        // The gesture layer merges with raw input in one place
        // (`synthesize`, property-tested by the gesture monkey): lever
        // rects are withheld while hands are empty, and a completed pull
        // arrives as one plain press at the lever's center — what the 2D
        // console would have sent.
        gesture::synthesize(
            &grips,
            pointer.sim,
            holding,
            live,
            buttons.just_pressed(MouseButton::Left),
            buttons.pressed(MouseButton::Left),
            buttons.just_released(MouseButton::Left),
        )
    };
    // The menu's controls are worked with the mouse, but they arrive
    // here as plain edges — exactly where the console face's icon rects
    // used to fold in. One toggle path, whatever threw it: the sim is
    // still the only thing that decides what pausing means. The new run
    // arrives the same way and has no key beside it: the labelled bar on
    // the menu is the only thing that starts one (`crate::menu`).
    let worked = menu.take();
    // The carry turns and lifts while the body roams with it, and at no
    // other time: an open menu parks the roam and a focus leaves it, and
    // there the wheel and the carry's keys do what they always did, which
    // is nothing.
    let hands = if holding && camera.roaming() {
        hands(&keys, &scroll, &bindings)
    } else {
        bridge::Hands::default()
    };
    // **The piece the press means**, resolved where the hover and the
    // outline resolve it (`VirtualPointer::aimed`): with pieces sharing
    // ground the point alone cannot say, and the sim takes this aim only
    // among what the pointer is on. Off the roam there is no body to have
    // met — a focus works panels, a glide and a latch press nothing.
    let aim = (press && camera.roaming())
        .then(|| pointer.aimed(&shell.bridge.sim).map(|piece| piece.id))
        .flatten();
    let input = FrameInput {
        pointer: at,
        press,
        aim,
        held,
        release,
        shift: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
        key_pause: keys.just_pressed(KeyCode::Space),
        key_warp: keys.just_pressed(KeyCode::KeyF),
        key_mute: keys.just_pressed(KeyCode::KeyM),
        menu_pause: worked.pause,
        menu_warp: worked.warp,
        menu_mute: worked.mute,
        menu_reseed: worked.reseed,
        occupied: occupancy.0,
        detach: parting,
        hands,
    };
    let outcome = shell.bridge.frame(time.delta_secs(), &input);
    if outcome.toggle_mute {
        shell.muted = !shell.muted;
    }
    shell.outcome = outcome;
}

/// **The hands on the carry**, as the bridge takes them (`bridge::Hands`;
/// docs/BAY.md, "Cargo turns" and "Lift, and the keys").
///
/// - **The wheel**, rolled up and away from you, turns the carry
///   counter-clockwise as seen from the room — as you face a wall, for a
///   piece bound for one — and down turns it back. Each notch turns to
///   the next multiple of fifteen degrees that way: the convenient
///   angles, offered by the tool and never by the sim. A wheel that
///   reports pixels (a touchpad, a smooth wheel) is read at
///   `MouseScrollUnit::SCROLL_UNIT_CONVERSION_FACTOR` to the notch.
/// - **`Ctrl` + wheel** turns one degree a notch from wherever the carry
///   is, with nothing to snap to, so every angle is a few notches away.
/// - **`Shift` + wheel** lifts instead: up away from the surface for a
///   notch rolled up, back toward it rolled down, a sixteenth of a cell
///   a notch, and a single fine unit with `Ctrl` too. `Shift` is
///   quick-move, and quick-move is read on a press — a press that lifts —
///   so a hand already carrying has no other use for it until the drop.
/// - **The carry's keys** are read off the binding table
///   (`crate::keys`), never by name: by default `Q` turns as the wheel
///   rolled up does and `E` the other way, and `X` raises and `Z` lowers
///   a sixteenth of a cell a press. Two keys of one pair pressed together
///   cancel.
fn hands(
    keys: &ButtonInput<KeyCode>,
    scroll: &AccumulatedMouseScroll,
    bindings: &keys::Bindings,
) -> bridge::Hands {
    use keys::Action;

    let held = |pair: [KeyCode; 2]| pair.into_iter().any(|key| keys.pressed(key));
    let step = |up: Action, down: Action| {
        i8::from(bindings.pressed(keys, up)) - i8::from(bindings.pressed(keys, down))
    };
    bridge::Hands {
        wheel: match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => {
                scroll.delta.y / MouseScrollUnit::SCROLL_UNIT_CONVERSION_FACTOR
            }
        },
        fine: held([KeyCode::ControlLeft, KeyCode::ControlRight]),
        lifting: held([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
        turn: step(Action::TurnCcw, Action::TurnCw),
        lift: step(Action::Raise, Action::Lower),
    }
}

/// **The body stands where a body can stand.**
///
/// `rig::pose_is_aboard` already says this about the camera, and it says
/// it because a camera in the hull is a view the player cannot read
/// their way out of. The body needs the same sentence, and for a
/// stronger reason: the crosshair reaches [`rig::REACH`] and no further,
/// so a body standing where the ship is not can work nothing at all —
/// every left click in the cabin falls on empty space, which is what a
/// lockup looks like from the seat.
///
/// A doorway is where it happens. The walk envelope joins two rooms with
/// a connector across their shared seam, and that connector belongs to
/// neither room's own box: a body in it is, to `room::occupy`, still in
/// the room it came from (docs/ROOMS.md, "The one new input field"). So
/// the gangway law's "nothing detaches while it holds you" gate passes
/// for a body standing in the very gangway, the seam shuts, and the
/// connector the body was standing in stops existing.
///
/// Nothing here refuses that detach — shutting the door behind you is
/// the whole gesture. The body simply comes back inside with it, to the
/// nearest place the ship still offers, which is the same answer
/// `rig::steer` gives a walk that runs out of floor.
///
/// It is stated as a standing property rather than as a detach handler
/// because the graph can change for reasons the cabin never asked for —
/// a departure dismisses every calling room, an arrival brings one — and
/// a law that only guarded the press would be a law with a back door.
///
/// **It is a transition, not a fence.** What is wrong is the ship moving
/// out from under a body that was aboard; a camera that was never aboard
/// in the first place is not a body at all. That is the two dev views
/// that stand outside the hull on purpose (`--view drydock|berth`) —
/// neither is somebody who has to be able to click something, and a
/// fence would drag both back inside.
fn keep_aboard(
    envelope: Res<room::Envelope>,
    mut rig: ResMut<rig::CameraRig>,
    mut was_aboard: Local<bool>,
) {
    if rig.drydock || envelope.ground.is_empty() {
        return;
    }
    if !envelope.holds(rig.pos) && *was_aboard {
        rig.pos = envelope.nearest(rig.pos, rig::EYE_HEIGHT);
    }
    *was_aboard = envelope.holds(rig.pos);
}

#[cfg(test)]
mod tests {
    use space_trucking::sim::TICK_DT;

    use super::*;

    /// An app with nothing in it but a clock, pinned. Enough to state
    /// what the pin promises without a window anywhere near it.
    fn pinned() -> App {
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin);
        pin_clock(&mut app);
        app
    }

    /// **Frame N of a pinned run is N steps old, and one step is one
    /// tick.** The first half is why a screenshot reproduces: every
    /// animation in the cabin reads this clock, so a shot fired at a
    /// frame number is a shot fired at an instant. The second half is
    /// why nothing downstream stutters: the sim accumulates the same
    /// `f32` it spends, so one frame buys exactly one tick.
    #[test]
    fn a_pinned_frame_is_one_tick_of_the_sim() {
        let mut app = pinned();
        for frame in 1..=10u32 {
            app.update();
            let time = app.world().resource::<Time>();
            assert_eq!(time.delta(), FRAME_STEP);
            assert_eq!(time.elapsed(), FRAME_STEP * frame);
            // To the last bit: the sim spends an `f32`, and the step
            // and the tick are the same `f32`, so the accumulator that
            // buys ticks with frames comes out even.
            assert_eq!(time.delta_secs().to_bits(), TICK_DT.to_bits());
        }
    }

    /// **The pin never reaches the clock the gauge reads.** `--gauge`
    /// measures with `Time<Real>` on purpose ([`Gauge`]), and a
    /// measurement taken off a counted clock would only ever return the
    /// number it was told to. Bevy's own manual real-time strategy
    /// stands in for a machine here, so the two clocks can be watched
    /// disagreeing on purpose.
    #[test]
    fn a_pinned_run_leaves_the_measured_clock_alone() {
        use bevy::time::{Real, TimeUpdateStrategy};

        const MACHINE: Duration = Duration::from_millis(100);
        let mut app = pinned();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(MACHINE));
        for frame in 1..=4u32 {
            app.update();
            // The real clock spends its first update learning where it
            // is, so it is one frame behind the count — which is the
            // point: it is measured, not counted.
            assert_eq!(
                app.world().resource::<Time<Real>>().elapsed(),
                MACHINE * (frame - 1)
            );
            assert_eq!(
                app.world().resource::<Time<Virtual>>().elapsed(),
                FRAME_STEP * frame
            );
        }
    }
}

/// **A cabin with no screen**, and the laws it exists to state.
///
/// Every lockup this module guards against is one shape — a left click
/// that reaches nothing — and a click reaches nothing through the whole
/// input schedule, never through one system in it. So the schedule runs
/// here for real, in its real order, over a real [`Sim`]: `room::survey`
/// reads the graph, the charts and the fixtures stand where the plan
/// says, the helm stands on the bridge, `rig::steer` and
/// `rig::pose` fly the camera, the pointer is `surface::pick`'s own
/// answer, and [`advance`] routes the frame exactly as it does in the
/// window. A whole scripted session runs in well under a second, which
/// is why the monkey below can afford dozens of them.
///
/// Three things stand in, and each is a window rather than a rule:
///
/// - **The meshes.** Nothing in the input path casts a ray at a mesh;
///   the charts and the fixtures carry their own quads.
/// - **The cursor pixel.** A focused cursor rests on a sim point, and
///   working out which one is the whole of what the window's viewport
///   arithmetic does. The script names the sim point instead.
/// - **`pieces::ride_pieces` and `menu::click`**, both private, both
///   re-said here through the public halves they are built from.
#[cfg(test)]
mod session {
    use bevy::input::InputPlugin;
    use bevy::input::mouse::MouseWheel;
    use bevy::input::touch::TouchPhase;
    use bevy::time::TimeUpdateStrategy;
    use space_trucking::sim::Turn;
    use space_trucking::sim::cargo::Loc;
    use space_trucking::sim::room::{Host, Plane, SHIP as CABIN, Verb};
    use space_trucking::sim::{
        Cue, Kind, ShipState, Surf, Vec2 as SimVec2, cargo, layout, splitmix,
    };

    use super::*;
    use crate::bridge::LIFT_STEP;
    use crate::pieces::Riding;
    use crate::rig::{CabinCamera, CameraRig, EYE_HEIGHT, Focus, Mode, REACH};
    use crate::room::{Envelope, InRoom, Occupancy, Plan};
    use crate::surface::{Aimable, SimSurface, Station};

    /// Where the freed cursor rests while a station is focused, in sim
    /// coordinates. Roaming ignores it: there the crosshair is the
    /// camera, and the camera is the body.
    #[derive(Resource, Default)]
    struct Cursor(Option<SimVec2>);

    /// The fine centre of the cabin deck's middle cell, `across` cells to
    /// its right on the net.
    fn deck_middle(across: u8) -> (u16, u16) {
        let (fx, fy, fw, fh) = space_trucking::sim::hosts::ship().chart_rect(well());
        let fine = |cell: u8| cargo::fine(cell) + cargo::FINE / 2;
        (fine(fx + fw / 2 + across), fine(fy + fh / 2))
    }

    /// The ship's well deck: its floor chart eight across and twelve deep.
    fn well() -> Surf {
        let net = space_trucking::sim::hosts::ship();
        net.surfs()
            .find(|surf| {
                let (_, _, w, h) = net.chart_rect(*surf);
                surf.plane == Plane::Floor && (w, h) == (8, 12)
            })
            .expect("the ship has a well")
    }

    /// The well deck's station.
    fn floor_station() -> Station {
        Station::Chart(well())
    }

    /// The buttons and keys the script is holding down. Edges are
    /// derived from it rather than injected, so a press that is never
    /// let go stays down exactly as a real one does.
    #[derive(Resource, Default)]
    struct Hands {
        left: bool,
        right: bool,
        keys: Vec<KeyCode>,
    }

    /// Turn the script's hands into this frame's edges. Runs first, after
    /// Bevy's own input pass has already cleared last frame's.
    fn hands(
        hands: Res<Hands>,
        mut mouse: ResMut<ButtonInput<MouseButton>>,
        mut keys: ResMut<ButtonInput<KeyCode>>,
    ) {
        for (want, button) in [
            (hands.left, MouseButton::Left),
            (hands.right, MouseButton::Right),
        ] {
            match (want, mouse.pressed(button)) {
                (true, false) => mouse.press(button),
                (false, true) => mouse.release(button),
                _ => {}
            }
        }
        let down: Vec<KeyCode> = keys.get_pressed().copied().collect();
        for key in down {
            if !hands.keys.contains(&key) {
                keys.release(key);
            }
        }
        for key in &hands.keys {
            if !keys.pressed(*key) {
                keys.press(*key);
            }
        }
    }

    /// What `room::rebuild` puts in the world that the input path reads:
    /// every space's charts, and every fixture's pick face standing proud
    /// of its chart.
    fn stage(mut commands: Commands, plan: Res<Plan>, standing: Query<Entity, With<InRoom>>) {
        if !plan.is_changed() {
            return;
        }
        for entity in &standing {
            commands.entity(entity).despawn();
        }
        for placed in &plan.rooms {
            let tag = InRoom {
                room: placed.id,
                net: placed.net,
            };
            for (station, surface) in &placed.charts {
                commands.spawn((*station, *surface, tag));
            }
            for fixture in placed.net.fixtures {
                commands.spawn((
                    Station::Fixture,
                    crate::room::fixture_face(placed, *fixture),
                    tag,
                ));
            }
        }
    }

    /// The menu's scrim, which a screenless cabin grows no UI for: while
    /// the menu stands it covers the window, so a click on it puts the
    /// menu away and hands the cursor back (`menu::click`), spending the
    /// click on that and nothing else (`menu::Menu::dismiss`).
    fn scrim(
        mut mouse: ResMut<ButtonInput<MouseButton>>,
        mut menu: ResMut<menu::Menu>,
        mut rig: ResMut<CameraRig>,
    ) {
        if menu.open && mouse.just_pressed(MouseButton::Left) {
            menu.dismiss(&mut rig, &mut mouse);
        }
    }

    /// `pieces::ride_pieces`, through its two public halves: hang, move
    /// and retire the surfaces that ride the cargo.
    fn ride(
        mut commands: Commands,
        shell: Res<Shell>,
        charts: Query<(&Station, &SimSurface), Without<Riding>>,
        mut riders: Query<(Entity, &Riding, &Station, &mut SimSurface)>,
    ) {
        let charts: Vec<(Station, SimSurface)> = charts.iter().map(|(s, q)| (*s, *q)).collect();
        let sim = &shell.bridge.sim;
        let in_hand = sim.held(0).map(|held| held.piece);
        let mut live: Vec<(u32, Station, SimSurface)> = Vec::new();
        for piece in sim.pieces() {
            if in_hand == Some(piece.id) || !matches!(piece.loc, Loc::Hold { .. }) {
                continue;
            }
            let rect = layout::piece_rect(sim.rooms(), piece);
            if let Some(face) = crate::pieces::standing_surface(
                &charts,
                (piece.kind, piece.look),
                rect,
                crate::pieces::berth_at(piece),
            ) {
                live.push((piece.id, Station::Standing, face));
            }
        }
        for (entity, riding, station, mut surface) in &mut riders {
            if let Some(at) = live
                .iter()
                .position(|(id, tag, _)| *id == riding.0 && tag == station)
            {
                *surface = live.swap_remove(at).2;
            } else {
                commands.entity(entity).despawn();
            }
        }
        for (id, station, surface) in live {
            commands.spawn((station, surface, Riding(id)));
        }
    }

    /// `surface::track_pointer` without a window: the same two regimes,
    /// the same `pick` told the same about the hand, aimed at a sim point
    /// instead of at a screen pixel.
    fn aim(
        rig: Res<CameraRig>,
        cursor: Res<Cursor>,
        shell: Res<Shell>,
        camera: Single<&Transform, With<CabinCamera>>,
        surfaces: Query<(&Station, &SimSurface, Option<&Riding>, Option<&InRoom>)>,
        mut pointer: ResMut<VirtualPointer>,
    ) {
        *pointer = VirtualPointer::default();
        let aimables = || {
            surfaces
                .iter()
                .map(|(station, surface, riding, in_room)| Aimable {
                    station: *station,
                    surface: *surface,
                    riding: riding.map(|riding| riding.0),
                    in_room: in_room.copied(),
                })
        };
        let (ray, roam_only, reach) = if rig.interactive() {
            let Some(at) = cursor.0 else { return };
            let Some(world) = aimables()
                .filter(|aim| aim.riding.is_none() || !aim.station.roamable())
                .find(|aim| aim.surface.rect.contains(at))
                .map(|aim| aim.surface.to_world(at))
            else {
                return;
            };
            let Ok(dir) = Dir3::new(world - camera.translation) else {
                return;
            };
            (Ray3d::new(camera.translation, dir), false, f32::INFINITY)
        } else if rig.roaming() {
            let Ok(dir) = Dir3::new(camera.forward().into()) else {
                return;
            };
            (Ray3d::new(camera.translation, dir), true, REACH)
        } else {
            return;
        };
        let holding = shell.bridge.sim.held(0).is_some();
        *pointer = crate::surface::pick(ray, roam_only, reach, holding, aimables());
    }

    /// A cabin a test can play.
    struct Cabin {
        app: App,
    }

    impl Cabin {
        fn new(save: &str) -> Self {
            let mut bridge = Bridge::boot_fixture(save);
            bridge.steady();
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, InputPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME_STEP))
                .insert_resource(Shell {
                    bridge,
                    outcome: FrameOutcome::default(),
                    muted: false,
                })
                .insert_resource(CameraRig::boot(None))
                .insert_resource(menu::Menu::boot(false))
                .insert_resource(crate::keys::Bindings::default())
                .init_resource::<VirtualPointer>()
                .init_resource::<Cursor>()
                .init_resource::<Hands>()
                .init_resource::<gesture::Grips>()
                .init_resource::<Plan>()
                .init_resource::<Envelope>()
                .init_resource::<Occupancy>()
                .configure_sets(Update, (Phase::Input, Phase::Advance).chain())
                .add_systems(
                    Update,
                    (
                        hands,
                        crate::room::survey,
                        stage,
                        keep_aboard,
                        crate::room::occupy,
                        ride,
                        menu::keys,
                        scrim,
                        crate::rig::steer,
                        crate::rig::pose,
                        aim,
                        gesture::grip,
                    )
                        .chain()
                        .in_set(Phase::Input),
                )
                .add_systems(Update, advance.in_set(Phase::Advance));
            app.world_mut().spawn((CabinCamera, Transform::default()));
            // The helm is bolted to the bridge, not laid by the plan:
            // its surfaces stand from boot, as `helm::spawn` stands them.
            for (station, surface) in crate::helm::faces() {
                app.world_mut().spawn((station, surface));
            }
            let mut cabin = Self { app };
            cabin.steps(3);
            cabin
        }

        fn step(&mut self) {
            self.app.update();
        }

        fn steps(&mut self, n: u32) {
            for _ in 0..n {
                self.step();
            }
        }

        fn sim(&self) -> &space_trucking::sim::Sim {
            &self.app.world().resource::<Shell>().bridge.sim
        }

        fn rig(&mut self) -> Mut<'_, CameraRig> {
            self.app.world_mut().resource_mut::<CameraRig>()
        }

        fn pos(&self) -> Vec3 {
            self.app.world().resource::<CameraRig>().pos
        }

        fn hold_left(&mut self, down: bool) {
            self.app.world_mut().resource_mut::<Hands>().left = down;
        }

        fn hold_keys(&mut self, keys: &[KeyCode]) {
            self.app.world_mut().resource_mut::<Hands>().keys = keys.to_vec();
        }

        fn hold_right(&mut self, down: bool) {
            self.app.world_mut().resource_mut::<Hands>().right = down;
        }

        fn rest_cursor(&mut self, at: Option<SimVec2>) {
            self.app.world_mut().resource_mut::<Cursor>().0 = at;
        }

        fn roaming(&self) -> bool {
            self.app.world().resource::<CameraRig>().roaming()
        }

        /// Stand the body somewhere, looking at a point.
        fn stand(&mut self, at: Vec3, toward: Vec3) {
            self.rig().pos = at;
            self.look(toward);
        }

        /// Look toward a world point without moving. The mouse aims
        /// anywhere; this is the only thing it does.
        fn look(&mut self, toward: Vec3) {
            let from = self.pos();
            let d = toward - from;
            let mut rig = self.rig();
            rig.yaw = (-d.x).atan2(-d.z);
            rig.pitch = d.y.atan2(d.xz().length()).clamp(-1.2, 1.2);
        }

        /// One click: down for a frame, up the next, with everything the
        /// sim said across the two.
        fn click(&mut self) -> Vec<Cue> {
            let mut said = Vec::new();
            self.hold_left(true);
            self.step();
            said.extend_from_slice(self.sim().cues());
            self.hold_left(false);
            self.step();
            said.extend_from_slice(self.sim().cues());
            said
        }

        /// Every mapped quad standing this frame, as the pick sees them
        /// — the same list `aim` hands [`crate::surface::pick`].
        fn aimables(&mut self) -> Vec<Aimable> {
            self.app
                .world_mut()
                .query::<(&Station, &SimSurface, Option<&Riding>, Option<&InRoom>)>()
                .iter(self.app.world())
                .map(|(station, surface, riding, in_room)| Aimable {
                    station: *station,
                    surface: *surface,
                    riding: riding.map(|riding| riding.0),
                    in_room: in_room.copied(),
                })
                .collect()
        }

        /// Whichever surface answers as `want` this frame.
        fn face(&mut self, want: Station) -> Option<SimSurface> {
            self.app
                .world_mut()
                .query::<(&Station, &SimSurface)>()
                .iter(self.app.world())
                .find(|(station, _)| **station == want)
                .map(|(_, surface)| *surface)
        }

        /// Roll the wheel `notches` this frame, the way a mouse reports
        /// it: in lines, positive up and away.
        fn wheel(&mut self, notches: f32) {
            self.app.world_mut().write_message(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: notches,
                window: Entity::PLACEHOLDER,
                phase: TouchPhase::Moved,
            });
        }

        /// The facing the carry is sent at.
        fn facing(&self) -> Turn {
            self.app.world().resource::<Shell>().bridge.facing()
        }

        /// **A cabin with one crate aboard**, standing in the middle of the
        /// deck facing the front, and a body standing over it close enough
        /// to reach it, looking at it: the crate's id, and the deck point it
        /// stands on.
        fn over_a_crate() -> (Self, u32, SimVec2) {
            let (x, y) = deck_middle(0);
            let mut cabin = Self::furnished(&[(Kind::ScrapAlloy, x, y)], &[]);
            let at = cabin.stand_over(0);
            (cabin, 0, at)
        }

        /// **A cabin furnished with exactly `pieces`**, each `(kind, x, y)`
        /// standing on the deck centred on fine `(x, y)` at no turn and no
        /// lift, ids in order from nought — and after them whatever of the
        /// starting board's own `kept` kinds it stands, where it stands
        /// them.
        fn furnished(pieces: &[(Kind, u16, u16)], kept: &[Kind]) -> Self {
            use std::fmt::Write as _;

            let starter = space_trucking::sim::Sim::new(1).save_string();
            let mut save = String::new();
            let mut next = 0;
            for line in starter.lines() {
                if line.starts_with("piece ") {
                    continue;
                }
                if line.starts_with("next_piece") {
                    // Writing into a String cannot fail.
                    for (kind, x, y) in pieces {
                        let _ = writeln!(
                            save,
                            "piece {next} {} 100 0 - 0 hold {CABIN} {x} {y} 0 0",
                            kind.index()
                        );
                        next += 1;
                    }
                    for line in starter.lines().filter(|line| line.starts_with("piece ")) {
                        let mut words = line.split_whitespace().skip(2);
                        let kind = words.next().and_then(|word| word.parse::<usize>().ok());
                        if kept.iter().any(|keep| Some(keep.index()) == kind) {
                            let rest = line.split_whitespace().skip(2).collect::<Vec<_>>();
                            let _ = writeln!(save, "piece {next} {}", rest.join(" "));
                            next += 1;
                        }
                    }
                    let _ = writeln!(save, "next_piece {next}");
                    continue;
                }
                save.push_str(line);
                save.push('\n');
            }
            Self::new(&save)
        }

        /// Stand beside piece `id`, close enough to reach it, looking at
        /// the middle of its ground: that point, on the deck.
        fn stand_over(&mut self, id: u32) -> SimVec2 {
            let piece = *self
                .sim()
                .pieces()
                .iter()
                .find(|piece| piece.id == id)
                .expect("aboard");
            let at = layout::piece_rect(self.sim().rooms(), &piece);
            let at = SimVec2::new(at.w.mul_add(0.5, at.x), at.h.mul_add(0.5, at.y));
            let floor = self.face(floor_station()).expect("the cabin's deck");
            let target = floor.to_world(at);
            let eye = [Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_X]
                .into_iter()
                .map(|way| Vec3::new(target.x, EYE_HEIGHT, target.z) + way * 0.9)
                .find(|eye| self.app.world().resource::<Envelope>().holds(*eye))
                .expect("somewhere to stand beside the piece");
            self.stand(eye, target);
            self.steps(3);
            at
        }

        /// **A line through piece `id`'s body that comes down on bare deck
        /// beyond it**: an eye a body can stand at, beside the piece, and
        /// the deck point past the piece's far side the line from it ends
        /// on, inside [`REACH`]. Half way along, the line passes over the
        /// middle of the piece's ground at half the eye's height.
        fn through(&mut self, id: u32) -> (Vec3, Vec3) {
            let piece = *self
                .sim()
                .pieces()
                .iter()
                .find(|piece| piece.id == id)
                .expect("aboard");
            let at = layout::piece_rect(self.sim().rooms(), &piece);
            let at = SimVec2::new(at.w.mul_add(0.5, at.x), at.h.mul_add(0.5, at.y));
            let middle = self
                .face(floor_station())
                .expect("the cabin's deck")
                .to_world(at);
            [Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_X]
                .into_iter()
                .map(|way| {
                    (
                        Vec3::new(middle.x, EYE_HEIGHT, middle.z) + way * 0.6,
                        middle - way * 0.6,
                    )
                })
                .find(|(eye, _)| self.app.world().resource::<Envelope>().holds(*eye))
                .expect("somewhere to stand beside the piece")
        }

        /// This frame's pointer.
        fn pointer(&self) -> VirtualPointer {
            *self.app.world().resource::<VirtualPointer>()
        }

        /// What the room alone reads along `ray`: the pick with every
        /// surface that rides a piece taken away.
        fn room_alone(&mut self, ray: Ray3d) -> VirtualPointer {
            let bare: Vec<Aimable> = self
                .aimables()
                .into_iter()
                .filter(|aim| aim.riding.is_none())
                .collect();
            crate::surface::pick(ray, true, REACH, false, bare)
        }

        /// Where the held piece's drop at this frame's pointer would land,
        /// and the sim's ruling on it: the ghost's own question.
        fn preview(&self) -> (Loc, Result<(), Option<space_trucking::sim::Violation>>) {
            let pointer = self.pointer().sim;
            let bridge = &self.app.world().resource::<Shell>().bridge;
            bridge
                .sim
                .drop_preview(0, pointer, bridge.facing(), bridge.lift())
                .expect("the aim is on a net")
        }

        /// The surface piece `id` carries as `station` this frame, if it
        /// carries one: a standing body's pick face rides its own pose.
        fn riding(&mut self, id: u32, want: Station) -> Option<SimSurface> {
            self.app
                .world_mut()
                .query::<(&Station, &SimSurface, &Riding)>()
                .iter(self.app.world())
                .find(|(station, _, riding)| **station == want && riding.0 == id)
                .map(|(_, surface, _)| *surface)
        }

        /// Press `key` for a frame, and let it back up for one.
        fn tap(&mut self, key: KeyCode) {
            self.hold_keys(&[key]);
            self.step();
            self.hold_keys(&[]);
            self.step();
        }

        /// The lift the carry is sent at.
        fn lift(&self) -> u16 {
            self.app.world().resource::<Shell>().bridge.lift()
        }

        /// Every fixture standing this frame — its verb and its pick
        /// face — and the helm's faces, which are worked by focus and
        /// carry no verb.
        fn fixtures(&self) -> Vec<(Option<Verb>, SimSurface)> {
            let plan = self.app.world().resource::<Plan>();
            let mut out: Vec<(Option<Verb>, SimSurface)> = plan
                .rooms
                .iter()
                .flat_map(|placed| {
                    placed.net.fixtures.iter().map(move |fixture| {
                        (
                            Some(fixture.verb),
                            crate::room::fixture_face(placed, *fixture),
                        )
                    })
                })
                .collect();
            out.extend(crate::helm::faces().map(|(_, face)| (None, face)));
            out
        }

        /// Stand arm's length off `face`, on whichever side of it a body
        /// can stand, looking at its middle.
        fn step_up_to(&mut self, face: SimSurface) {
            let envelope = self.app.world().resource::<Envelope>();
            let eye = [face.normal(), -face.normal()]
                .into_iter()
                .map(|n| {
                    let want = face.center + n * 0.6;
                    let got =
                        envelope.nearest(Vec3::new(want.x, face.center.y, want.z), EYE_HEIGHT);
                    (got, got.xz().distance(want.xz()))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(eye, _)| eye)
                .expect("two sides");
            self.stand(eye, face.center);
        }

        /// Stand somewhere the envelope offers, picked by `h`: a patch of
        /// ground — a deck, the stair, a loft, an airlock collar, a
        /// host's floor — and a point on it.
        fn somewhere(&mut self, h: u64) {
            let envelope = self.app.world().resource::<Envelope>();
            let ground = envelope.ground[(h >> 32) as usize % envelope.ground.len()];
            let (s, t) = (
                ((h >> 40) & 0xFF) as f32 / 255.0,
                ((h >> 48) & 0xFF) as f32 / 255.0,
            );
            let at = Vec2::new(
                (ground.hi.x - ground.lo.x).mul_add(s, ground.lo.x),
                (ground.hi.y - ground.lo.y).mul_add(t, ground.lo.y),
            );
            let eye = envelope.nearest(
                Vec3::new(at.x, ground.height(at) + EYE_HEIGHT, at.y),
                EYE_HEIGHT,
            );
            self.stand(eye, eye + Vec3::new(s - 0.5, 0.0, t - 0.5));
        }

        /// **Walk to eye position `goal` on the keyboard**: look along
        /// the [`route`] to the next waypoint, hold `W`, and let
        /// `rig::steer` and the envelope do the rest — a stair is a
        /// climb, a jamb a glance. A leg that stalls is routed again
        /// from wherever the body got to.
        fn walk_to(&mut self, goal: Vec3) -> Result<(), String> {
            let mut path: Vec<Vec3> = Vec::new();
            let (mut plans, mut on_leg) = (0, 0);
            for _ in 0..4000 {
                let here = self.pos();
                if here.xz().distance(goal.xz()) < 0.15 && (here.y - goal.y).abs() < 0.3 {
                    self.hold_keys(&[]);
                    return Ok(());
                }
                while path.last().is_some_and(|next| {
                    // On its own floor: a stair's edge stands over
                    // the deck beside it.
                    next.xz().distance(here.xz()) < 0.03 && (next.y - here.y).abs() < 0.3
                }) {
                    path.pop();
                    on_leg = 0;
                }
                let Some(next) = path.last().copied().filter(|_| on_leg < 60) else {
                    plans += 1;
                    if plans > 12 {
                        break;
                    }
                    path = route(self.app.world().resource::<Envelope>(), here, goal)
                        .ok_or_else(|| format!("no walk from {here:?} to {goal:?}"))?;
                    on_leg = 0;
                    continue;
                };
                self.look(Vec3::new(next.x, here.y, next.z));
                self.hold_keys(&[KeyCode::KeyW]);
                self.step();
                on_leg += 1;
            }
            self.hold_keys(&[]);
            Err(format!(
                "the walk to {goal:?} kept stalling, last at {:?}",
                self.pos()
            ))
        }

        /// **Can the player still act?** Let go of everything, step out
        /// of whatever the camera is in, send home whatever is still in
        /// hand, let any leg underway run out, walk up to the chart —
        /// through the ship, by its stair, to stand aft of the table —
        /// focus it, and chart a course. Every step is something a
        /// player does with the hardware they have; the walk is the one
        /// thing a key does, and the mouse alone does the rest.
        fn can_still_chart(&mut self) -> Result<(), String> {
            self.hold_left(false);
            self.hold_right(false);
            self.hold_keys(&[]);
            self.rest_cursor(None);
            self.steps(4);
            for _ in 0..10 {
                if self.roaming() {
                    break;
                }
                // A left click reclaims a parked cursor and dismisses the
                // menu; a right click steps out of a station.
                self.click();
                self.hold_right(true);
                self.step();
                self.hold_right(false);
                self.steps(30);
            }
            if !self.roaming() {
                return Err(format!(
                    "the camera never came back: {:?}",
                    self.app.world().resource::<CameraRig>().mode
                ));
            }
            // A carry outlives the buttons — it is hands-free — and a
            // click with a piece in hand is the drop, never a focus. A
            // right click sends the piece home.
            if self.sim().held(0).is_some() {
                self.hold_right(true);
                self.step();
                self.hold_right(false);
                self.steps(2);
            }
            if let Some(held) = self.sim().held(0) {
                return Err(format!("a right click left piece {} in hand", held.piece));
            }
            // A course is charted at a dock: whatever leg the session
            // left underway — the event's, or one the monkey launched —
            // runs out first, and whatever it takes away goes.
            if let ShipState::Traveling {
                progress,
                leg_ticks,
                ..
            } = self.sim().ship().state
            {
                self.app
                    .world_mut()
                    .resource_mut::<Shell>()
                    .bridge
                    .sim
                    .fast_forward(leg_ticks.saturating_sub(progress) + 1);
                self.steps(4);
            }
            let ShipState::Docked(here) = self.sim().ship().state else {
                return Err("the leg never ended".into());
            };
            // Up beside the pilot's chair, at its starboard shoulder: the
            // chair is in the way of anything nearer (a body walks round
            // the ship's furniture, `crate::ship::solids`), and from here
            // the chart is in arm's reach over the armrest.
            let map = crate::helm::chart_face();
            let stand = crate::helm::seat() + Vec3::new(0.9, 0.0, 0.6);
            let goal = self
                .app
                .world()
                .resource::<Envelope>()
                .nearest(Vec3::new(stand.x, map.center.y + 0.5, stand.z), EYE_HEIGHT);
            self.walk_to(goal)?;
            self.look(map.center);
            self.steps(3);
            self.click();
            self.steps(60);
            if !matches!(
                self.app.world().resource::<CameraRig>().mode,
                Mode::Focused { focus: Focus::Tank }
            ) {
                return Err(format!(
                    "a click on the chart did not focus it, from {:?}",
                    self.pos()
                ));
            }
            let pois = u8::try_from(space_trucking::sim::POI_COUNT).unwrap_or(u8::MAX);
            let Some(target) = (0..pois).find(|&id| id != here && self.sim().poi_chartable(id))
            else {
                return Err("nothing is chartable".into());
            };
            let at = self.sim().poi_pos(target);
            self.rest_cursor(Some(at));
            self.steps(2);
            self.click();
            if self.sim().ship().selected == Some(target) {
                Ok(())
            } else {
                Err(format!(
                    "a press on the chart's glass selected {:?}, not {target}",
                    self.sim().ship().selected
                ))
            }
        }
    }

    /// The plan grid [`route`] walks, metres: under a body's own
    /// [`crate::room::BODY`], so no step between two neighbours can
    /// straddle a wall.
    const GRID: f32 = 0.25;

    /// How far one frame of walking carries the body: `rig::steer`'s
    /// pace over one pinned frame, rounded up.
    const STRIDE: f32 = 0.025;

    /// **A walking route over the envelope**: the waypoints from eye
    /// `from` to eye `goal`, nearest last, each one a step
    /// [`Envelope::step`] takes whole from the one before — so every leg
    /// is floor a body stands on, clear of every wall it shares a height
    /// with, and a change of deck happens only where some ramp climbs.
    ///
    /// A breadth-first search over a plan grid, one node per grid point
    /// per floor height, worked out from the envelope rather than
    /// written down: the ship is re-laid whenever docs/SHIP.md moves a
    /// wall, and a docked host brings floor of its own.
    fn route(envelope: &Envelope, from: Vec3, goal: Vec3) -> Option<Vec<Vec3>> {
        use std::collections::{HashMap, VecDeque};
        type Key = (i32, i32, i32);
        #[allow(clippy::cast_possible_truncation)] // a ship's worth of grid
        let key = |p: Vec3| -> Key {
            (
                (p.x / GRID).round() as i32,
                (p.z / GRID).round() as i32,
                p.y.round() as i32,
            )
        };
        let snap = |v: f32| (v / GRID).round() * GRID;
        let mut came: HashMap<Key, (Vec3, Option<Key>)> = HashMap::new();
        let mut queue = VecDeque::new();
        came.insert(key(from), (from, None));
        queue.push_back(key(from));
        while let Some(at) = queue.pop_front() {
            let here = came[&at].0;
            if here.xz().distance(goal.xz()) < GRID && (here.y - goal.y).abs() < 0.5 {
                let mut path = vec![goal];
                let mut back = came[&at].1.map(|_| at);
                while let Some(k) = back {
                    let (p, prev) = came[&k];
                    // The start is where the body already is.
                    if prev.is_some() {
                        path.push(p);
                    }
                    back = prev;
                }
                return Some(path);
            }
            for (dx, dz) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))) {
                let want = Vec3::new(
                    (dx as f32).mul_add(GRID, snap(here.x)),
                    here.y,
                    (dz as f32).mul_add(GRID, snap(here.z)),
                );
                if want.xz().distance(here.xz()) < 1e-4 {
                    continue;
                }
                // Walked at the walk's own stride, every stride whole: a
                // leg the envelope would only take in one long jump cuts
                // a corner a body wedges on.
                let mut next = here;
                for _ in 0..32 {
                    if next.xz().distance(want.xz()) <= 1e-4 {
                        break;
                    }
                    let to = next + (want - next).with_y(0.0).clamp_length_max(STRIDE);
                    let got = envelope.step(next, to, EYE_HEIGHT);
                    if got.xz().distance(to.xz()) > 1e-4 {
                        break;
                    }
                    next = got;
                }
                if next.xz().distance(want.xz()) > 1e-4 {
                    continue;
                }
                let k = key(next);
                if let std::collections::hash_map::Entry::Vacant(slot) = came.entry(k) {
                    slot.insert((next, Some(at)));
                    queue.push_back(k);
                }
            }
        }
        None
    }

    /// The boards the monkey plays on, by run: moored at Venus with its
    /// market alongside to port, and underway with each event alongside
    /// to starboard, met the way the game meets one — the boards the
    /// starboard latch has something to shut on.
    fn monkey_board(run: u64) -> String {
        static BOARDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        let boards = BOARDS.get_or_init(|| {
            let mut boards = vec![crate::fixture::docked_at(0)];
            for host in [Host::Wreck, Host::Parlor, Host::Pump] {
                boards.push(crate::fixture::alongside(host).expect("an event to meet"));
            }
            boards
        });
        boards[(run % boards.len() as u64) as usize].clone()
    }

    /// **Nothing a pair of hands can do leaves the player unable to
    /// act.**
    ///
    /// The cabin monkey, per the drag-monkey tradition the 2D prototype
    /// started and `gesture::tests::gesture_monkey_mask_integrity` keeps:
    /// seeded pseudo-random hands on the real hardware — look, walk,
    /// click, right-click, `E`, `Esc` — with a standing bias toward the
    /// fixtures in reach of the plan (the starboard latch above all, so
    /// an event alongside really is shut off under it, and the hosts'
    /// switches and handshakes) and toward the helm. However the session
    /// ends, the player can still walk up to the chart — from the hold,
    /// the furnace room, an airlock, a mezzanine, the loft or a host's
    /// own space, by the stair — and chart a course with the mouse
    /// alone ([`Cabin::can_still_chart`]).
    ///
    /// The claim is deliberately end to end rather than per-system.
    /// Every lockup this file has had was a state no single system was
    /// wrong about: a grip nobody released, an aim that outlived its
    /// room, a pose in a wall. What they share is the sentence below.
    #[test]
    fn no_pair_of_hands_leaves_the_player_unable_to_act() {
        let (mut parted, mut flipped) = (0, 0);
        for run in 0..20u64 {
            let seed = splitmix(0xBADD_C0DE, run);
            let mut cabin = Cabin::new(&monkey_board(run));
            for i in 0..300u64 {
                let h = splitmix(seed, i);
                let bit = |n: u32| (h >> n) & 1 == 1;
                cabin.hold_left(bit(0) || bit(1));
                cabin.hold_right(bit(2) && bit(3) && bit(4));
                let mut keys = Vec::new();
                for (n, key) in [
                    (5, KeyCode::KeyW),
                    (7, KeyCode::KeyA),
                    (9, KeyCode::KeyS),
                    (11, KeyCode::KeyD),
                ] {
                    if bit(n) && bit(n + 1) {
                        keys.push(key);
                    }
                }
                if bit(13) && bit(14) && bit(15) {
                    keys.push(KeyCode::KeyE);
                }
                if bit(16) && bit(17) && bit(18) && bit(19) {
                    keys.push(KeyCode::Escape);
                }
                cabin.hold_keys(&keys);
                // Where the eyes go: mostly a wander, sometimes straight
                // at some fixture from arm's length — the latch half the
                // time — which is the only way a seam ever parts.
                // Or anywhere at all a body stands — the stand-in for a
                // walk across the ship, so a session ends in every corner
                // of it. The last stretch is hands alone.
                let fixtures = cabin.fixtures();
                if i < 240 && bit(20) && bit(21) && bit(23) {
                    cabin.somewhere(h);
                } else if i < 240 && bit(20) && bit(21) {
                    let latch = fixtures
                        .iter()
                        .find(|(verb, _)| *verb == Some(Verb::Latch))
                        .filter(|_| bit(22));
                    let (_, face) = latch.unwrap_or(&fixtures[(h >> 32) as usize % fixtures.len()]);
                    cabin.step_up_to(*face);
                } else {
                    let mut rig = cabin.rig();
                    rig.yaw = ((h >> 40) & 0xFF) as f32 / 255.0 * std::f32::consts::TAU;
                    rig.pitch = (((h >> 48) & 0xFF) as f32 / 255.0 - 0.5) * 2.0;
                }
                cabin.rest_cursor(Some(SimVec2::new(
                    ((h >> 24) & 0x3FF) as f32,
                    ((h >> 34) & 0x1FF) as f32,
                )));
                cabin.step();
                let cues = cabin.sim().cues();
                parted += u32::from(cues.iter().any(|c| matches!(c, Cue::Parted)));
                flipped += u32::from(cues.iter().any(|c| matches!(c, Cue::Switch { .. })));
            }
            if let Err(why) = cabin.can_still_chart() {
                panic!("run {run}: {why}");
            }
        }
        println!("the monkey parted {parted} seams and threw {flipped} switches");
        assert!(
            parted > 0,
            "the monkey never parted a seam, so it never tested one"
        );
    }

    /// **`R` is only a letter now.** It used to start a new run, which
    /// throws the old one away for good, and it sat one key over from
    /// focus and one row up from the walk. A run ends only from the `Esc`
    /// menu now, on a bar that says so in words; that half of the law is
    /// `menu::tests::the_new_run_bar_starts_a_new_run`, on the same road
    /// into the sim. This half hands the old key to the whole input
    /// schedule and asks whether the world it had is the world it kept.
    #[test]
    fn r_is_only_a_letter_now() {
        let mut cabin = Cabin::new(&crate::fixture::SAVE);
        let seed = cabin.sim().seed();
        let tick = cabin.sim().tick();
        cabin.hold_keys(&[KeyCode::KeyR]);
        cabin.step();
        let said = cabin.sim().cues().to_vec();
        cabin.hold_keys(&[]);
        cabin.steps(2);
        assert!(
            !said.contains(&Cue::Reseed),
            "R threw the run away: {said:?}"
        );
        assert_eq!(cabin.sim().seed(), seed, "R replaced the world");
        assert!(
            cabin.sim().tick() > tick,
            "the world stopped instead of going on"
        );
    }

    /// The `Turn` nearest `d` degrees, the way the carry is sent at one.
    fn degrees(d: i32) -> Turn {
        // A degree is 65,536 / 360 of a Turn unit: nearest, halves up.
        let units = (i64::from(d.rem_euclid(360)) * 65_536 * 2 + 360) / 720;
        Turn(u16::try_from(units % 65_536).expect("a turn"))
    }

    /// **The hands turn the carry, through the whole input schedule, and
    /// the drop keeps the turn.**
    ///
    /// A crate lifted off the deck carries at its own turn. `Ctrl` and
    /// the wheel turn it a degree a notch, to seven; a plain notch up
    /// from seven lands on fifteen and not twenty-two, and another on
    /// thirty; a notch down is fifteen again. `Q` and `E` are the plain
    /// notch either way for a hand with no wheel, read off the binding
    /// table (`crate::keys`). Each turn is the turn the sim previews the
    /// drop at, the patch's own question, and the release lands the crate
    /// at it — a twenty-second of a turn off square, nothing snapped.
    /// Lifted again, it carries on from there.
    #[test]
    fn the_wheel_and_the_turn_keys_turn_the_carry_and_the_drop_keeps_the_turn() {
        let (mut cabin, id, at) = Cabin::over_a_crate();
        cabin.click();
        assert_eq!(
            cabin.sim().held(0).map(|held| held.piece),
            Some(id),
            "the crate under the crosshair did not lift"
        );
        assert_eq!(
            cabin.facing(),
            Turn::ZERO,
            "a carry starts at the crate's own turn"
        );
        let turned = |cabin: &mut Cabin, keys: &[KeyCode], notches: f32| {
            cabin.hold_keys(keys);
            cabin.wheel(notches);
            cabin.step();
            cabin.hold_keys(&[]);
            cabin.step();
            cabin.facing()
        };
        let ctrl = [KeyCode::ControlLeft];
        assert_eq!(
            turned(&mut cabin, &ctrl, 7.0),
            degrees(7),
            "Ctrl turns degrees"
        );
        assert_eq!(
            turned(&mut cabin, &[], 1.0),
            degrees(15),
            "up from seven is fifteen"
        );
        assert_eq!(turned(&mut cabin, &[], 1.0), degrees(30));
        assert_eq!(
            turned(&mut cabin, &[], -1.0),
            degrees(15),
            "and down is the way back"
        );
        assert_eq!(turned(&mut cabin, &ctrl, -1.0), degrees(14));
        assert_eq!(
            turned(&mut cabin, &[KeyCode::KeyQ], 0.0),
            degrees(15),
            "Q is a notch"
        );
        assert_eq!(
            turned(&mut cabin, &[KeyCode::KeyE], 0.0),
            degrees(0),
            "E is a notch back"
        );
        assert_eq!(
            turned(&mut cabin, &[KeyCode::ShiftLeft, KeyCode::KeyQ], 0.0),
            degrees(15),
            "Shift reverses nothing any more"
        );
        assert_eq!(
            turned(&mut cabin, &[KeyCode::KeyQ, KeyCode::KeyE], 0.0),
            degrees(15),
            "both turn keys at once cancel"
        );
        let facing = turned(&mut cabin, &ctrl, -31.0);
        assert_eq!(facing, degrees(-16));
        assert!(!facing.square(), "the carry was meant to end up off square");

        // The preview the ghost and the patch are drawn from is asked at
        // that turn, and the release lands exactly where it said.
        let pointer = cabin.app.world().resource::<VirtualPointer>().sim;
        let shell = &cabin.app.world().resource::<Shell>().bridge;
        let (berth, verdict) = shell
            .sim
            .drop_preview(0, pointer, shell.facing(), shell.lift())
            .expect("the aim is on the deck");
        assert_eq!(verdict, Ok(()), "open deck refused the turned crate");
        assert_eq!(berth.spot().turn, facing);
        cabin.click();
        let landed = cabin.sim().pieces()[0].loc;
        assert!(cabin.sim().held(0).is_none(), "the release did not land");
        assert_eq!(
            landed, berth,
            "the crate landed somewhere the preview never said"
        );
        assert_eq!(
            landed.spot().turn,
            facing,
            "the drop forgot the turn it was carried at"
        );

        // Lifted again, the carry starts at the turn the crate stands at.
        let floor = cabin.face(floor_station()).expect("the deck");
        cabin.look(floor.to_world(at));
        cabin.steps(2);
        cabin.click();
        assert_eq!(cabin.sim().held(0).map(|held| held.piece), Some(id));
        assert_eq!(cabin.facing(), facing, "a crate lifted again lost its turn");
    }

    /// **The lift keys and `Shift` with the wheel lift the carry**,
    /// through the whole input schedule (docs/BAY.md, "Lift, and the
    /// keys"). `X` raises a sixteenth of a cell and `Z` lowers one, and
    /// nothing lowers it under the deck; `Shift` with the wheel lifts a
    /// sixteenth a notch and `Ctrl` with them a fine unit, and turns
    /// nothing; the deckhead is the cap, however far past it the hand
    /// goes; and the release lands the crate at the lift it was carried
    /// at.
    #[test]
    fn the_lift_keys_and_shift_with_the_wheel_lift_the_carry() {
        let (mut cabin, id, _) = Cabin::over_a_crate();
        cabin.click();
        assert_eq!(cabin.sim().held(0).map(|held| held.piece), Some(id));
        assert_eq!(cabin.lift(), 0, "a carry starts at the crate's own lift");
        cabin.tap(KeyCode::KeyX);
        assert_eq!(cabin.lift(), LIFT_STEP, "X is a sixteenth up");
        cabin.tap(KeyCode::KeyZ);
        cabin.tap(KeyCode::KeyZ);
        assert_eq!(cabin.lift(), 0, "Z lowered the crate through the deck");
        let lifted = |cabin: &mut Cabin, keys: &[KeyCode], notches: f32| {
            cabin.hold_keys(keys);
            cabin.wheel(notches);
            cabin.step();
            cabin.hold_keys(&[]);
            cabin.step();
            cabin.lift()
        };
        let shift = [KeyCode::ShiftLeft];
        let fine = [KeyCode::ShiftLeft, KeyCode::ControlLeft];
        assert_eq!(lifted(&mut cabin, &shift, 2.0), 2 * LIFT_STEP);
        assert_eq!(
            lifted(&mut cabin, &fine, 1.0),
            2 * LIFT_STEP + 1,
            "Ctrl and Shift lift a fine unit"
        );
        assert_eq!(lifted(&mut cabin, &shift, -1.0), LIFT_STEP + 1);
        assert_eq!(cabin.facing(), Turn::ZERO, "a lift turned the crate");
        let cap = cargo::lift_cap(space_trucking::sim::hosts::ship(), Kind::ScrapAlloy, well());
        assert_eq!(
            lifted(&mut cabin, &shift, 1000.0),
            cap,
            "the deckhead did not stop the crate"
        );
        cabin.tap(KeyCode::KeyZ);
        assert_eq!(cabin.lift(), cap - LIFT_STEP, "the cap saved a lift up");
        cabin.click();
        assert!(cabin.sim().held(0).is_none(), "the release did not land");
        assert_eq!(
            cabin.sim().pieces()[0].loc.lift(),
            cap - LIFT_STEP,
            "the drop forgot its lift"
        );
    }

    /// **A carry aims through cargo, at the room behind it** (docs/BAY.md,
    /// "The carry sees the room"), through the whole input schedule.
    ///
    /// A line from a standing eye down through a cabinet's body to bare
    /// deck beyond it: with an empty hand the cabinet answers, the nearest
    /// body along the ray, and it is the piece a press would lift. With a
    /// vial in hand the same line reads the deck it comes down on, exactly
    /// what the room would read with no cargo in it; the drop is centred
    /// there, out past the cabinet's back and not on its ground; and the
    /// release lands it where the preview said.
    #[test]
    fn a_carry_aims_through_a_cabinet_at_the_deck_beyond_it() {
        let (cx, cy) = deck_middle(0);
        let (vx, vy) = deck_middle(2);
        let mut cabin = Cabin::furnished(&[(Kind::Cabinet, cx, cy), (Kind::FineWine, vx, vy)], &[]);
        let ground = cargo::Foot::at(cabin.sim().rooms(), &cabin.sim().pieces()[0])
            .expect("the cabinet stands on the deck")
            .1;
        let (eye, beyond) = cabin.through(0);
        let look = |cabin: &mut Cabin| {
            cabin.stand(eye, beyond);
            cabin.steps(2);
            cabin.pointer()
        };

        let pointer = look(&mut cabin);
        assert_eq!(
            pointer.piece,
            Some(0),
            "an empty hand aimed through the cabinet met {:?}",
            pointer.station
        );
        assert_eq!(
            pointer.aimed(cabin.sim()).map(|piece| piece.id),
            Some(0),
            "an empty hand aimed at the cabinet would lift something else"
        );

        cabin.stand_over(1);
        cabin.click();
        assert_eq!(cabin.sim().held(0).map(|held| held.piece), Some(1));
        let pointer = look(&mut cabin);
        let ray = pointer.ray.expect("a roaming crosshair casts");
        let room = cabin.room_alone(ray);
        assert_eq!(
            (pointer.piece, pointer.station),
            (None, Some(floor_station())),
            "the carry was answered by a body, not by the deck behind it"
        );
        assert_eq!(
            pointer.sim, room.sim,
            "the carry read a point the room does not"
        );
        let met = ray.get_point(pointer.depth);
        assert!(
            met.distance(beyond) < 1e-3,
            "the carry met the line at {met:?}, not on the deck at {beyond:?}"
        );
        let (berth, verdict) = cabin.preview();
        assert_eq!(verdict, Ok(()), "bare deck refused the vial");
        let spot = berth.spot();
        let centre = (i32::from(spot.x), i32::from(spot.y));
        assert_eq!(
            centre,
            layout::fine_at(CABIN, pointer.sim),
            "the drop is not centred where the line meets the deck"
        );
        assert!(
            !ground.contains(centre),
            "the drop was drawn into the cabinet's footprint, at {centre:?}"
        );
        cabin.click();
        assert!(cabin.sim().held(0).is_none(), "the vial did not land");
        assert_eq!(
            cabin.sim().pieces()[1].loc,
            berth,
            "the vial landed somewhere the preview never said"
        );
    }

    /// **A piece left at a height stays there, and is lifted again at
    /// it** (docs/BAY.md, "Lift"), through the whole input schedule. A
    /// vial raised off the deck with `Shift` and the wheel and set down a
    /// cell over stands at that height, centred where the crosshair met
    /// the deck; its pick face rides it up there by exactly the lift, so
    /// the crosshair finds it by its own raised body; lifted again, the
    /// carry starts at its height; and set down again with no touch of
    /// the lift keys, it keeps it.
    #[test]
    fn a_lifted_piece_keeps_its_lift_through_a_drop_and_a_regrab() {
        let (x, y) = deck_middle(0);
        let mut cabin = Cabin::furnished(&[(Kind::FineWine, x, y)], &[]);
        let low = cabin
            .riding(0, Station::Standing)
            .expect("the vial carries its own pick face")
            .center;
        let home = cabin.stand_over(0);
        cabin.click();
        assert_eq!(cabin.sim().held(0).map(|held| held.piece), Some(0));
        let raised = 20 * LIFT_STEP;
        cabin.hold_keys(&[KeyCode::ShiftLeft]);
        cabin.wheel(20.0);
        cabin.step();
        cabin.hold_keys(&[]);
        cabin.step();
        assert_eq!(cabin.lift(), raised, "the vial was not raised");

        let floor = cabin.face(floor_station()).expect("the cabin's deck");
        let over = SimVec2::new(home.x + layout::CELL, home.y);
        cabin.look(floor.to_world(over));
        cabin.steps(2);
        let (berth, verdict) = cabin.preview();
        assert_eq!(verdict, Ok(()), "open deck refused the raised vial");
        cabin.click();
        let landed = cabin.sim().pieces()[0].loc;
        assert!(cabin.sim().held(0).is_none(), "the vial did not land");
        assert_eq!(
            landed, berth,
            "the vial landed somewhere the preview never said"
        );
        assert_eq!(landed.lift(), raised, "the drop forgot the vial's height");
        let spot = landed.spot();
        assert_eq!(
            (i32::from(spot.x), i32::from(spot.y)),
            layout::fine_at(CABIN, over),
            "the raised vial is not centred where the crosshair met the deck"
        );

        let face = cabin
            .riding(0, Station::Standing)
            .expect("the raised vial carries its own pick face");
        let up = f32::from(raised) / f32::from(cargo::FINE) * crate::rig::BAY_CELL;
        assert!(
            (face.center.y - low.y - up).abs() < 1e-3,
            "the vial's pick face stands {} m up, not the {up} m it was raised",
            face.center.y - low.y
        );
        cabin.look(face.center);
        cabin.steps(2);
        cabin.click();
        assert_eq!(
            cabin.sim().held(0).map(|held| held.piece),
            Some(0),
            "the crosshair on the raised vial lifted something else"
        );
        assert_eq!(
            cabin.lift(),
            raised,
            "lifted again, the vial forgot its height"
        );

        cabin.look(floor.to_world(home));
        cabin.steps(2);
        cabin.click();
        let landed = cabin.sim().pieces()[0].loc;
        assert!(cabin.sim().held(0).is_none(), "the vial did not land again");
        assert_eq!(
            landed.lift(),
            raised,
            "set down again, the vial forgot its height"
        );
    }

    /// **Nothing but a carry turns, and only while the body roams.** The
    /// wheel and `Q` with an empty hand turn nothing — the carry that
    /// follows starts at its crate's own turn, with no stray notch saved
    /// up for it — and with the `Esc` menu standing over a carry they
    /// are the menu's, which reads neither. Close the menu and the same
    /// notch turns the carry.
    #[test]
    fn the_wheel_turns_only_a_carry_and_only_in_the_room() {
        let (mut cabin, id, _) = Cabin::over_a_crate();
        cabin.hold_keys(&[KeyCode::KeyQ]);
        cabin.wheel(3.0);
        cabin.step();
        cabin.hold_keys(&[]);
        cabin.wheel(0.5);
        cabin.step();
        assert_eq!(cabin.facing(), Turn::ZERO);
        cabin.click();
        assert_eq!(cabin.sim().held(0).map(|held| held.piece), Some(id));
        cabin.wheel(0.5);
        cabin.step();
        assert_eq!(
            cabin.facing(),
            Turn::ZERO,
            "a carry began with wheel saved up from an empty hand"
        );

        cabin.hold_keys(&[KeyCode::Escape]);
        cabin.step();
        cabin.hold_keys(&[]);
        cabin.step();
        assert!(
            cabin.app.world().resource::<menu::Menu>().open,
            "Esc opens the menu"
        );
        assert!(cabin.sim().held(0).is_some(), "the menu dropped the carry");
        cabin.wheel(2.0);
        cabin.step();
        cabin.hold_keys(&[KeyCode::KeyQ]);
        cabin.step();
        cabin.hold_keys(&[]);
        cabin.step();
        assert_eq!(
            cabin.facing(),
            Turn::ZERO,
            "the wheel turned a carry under the menu"
        );

        cabin.hold_keys(&[KeyCode::Escape]);
        cabin.step();
        cabin.hold_keys(&[]);
        cabin.step();
        assert!(!cabin.app.world().resource::<menu::Menu>().open);
        cabin.wheel(1.0);
        cabin.step();
        assert_eq!(
            cabin.facing(),
            degrees(15),
            "back in the room, the wheel turns it"
        );
    }

    /// **A click spent on the menu, or on taking the cursor back, is
    /// spent.** Played over a crate, with the crosshair resting on it: the
    /// click on the scrim that puts the `Esc` menu away, and the click that
    /// reclaims a cursor parked to the desktop, each hand the room back
    /// and do nothing else — they lift nothing, and with the crate in hand
    /// they set nothing down. Both used to: the body was roaming again
    /// before `advance` read the same button edge, which took it for the
    /// carry's click. The next click, the player's own, lifts and drops as
    /// it always did.
    #[test]
    fn a_click_that_hands_the_room_back_does_nothing_else() {
        let (mut cabin, id, _) = Cabin::over_a_crate();
        let open = |cabin: &Cabin| cabin.app.world().resource::<menu::Menu>().open;
        let parked = |cabin: &Cabin| cabin.app.world().resource::<CameraRig>().parked;
        let held = |cabin: &Cabin| cabin.sim().held(0).map(|held| held.piece);
        for in_hand in [None, Some(id)] {
            cabin.tap(KeyCode::Escape);
            assert!(open(&cabin), "Esc did not raise the menu");
            cabin.click();
            assert!(
                !open(&cabin) && cabin.roaming(),
                "the scrim kept the menu up"
            );
            assert_eq!(
                held(&cabin),
                in_hand,
                "the click that put the menu away worked the carry"
            );
            cabin.tap(KeyCode::SuperLeft);
            assert!(parked(&cabin), "the Super key did not park the cursor");
            cabin.click();
            assert!(!parked(&cabin), "the click did not take the cursor back");
            assert_eq!(
                held(&cabin),
                in_hand,
                "the click that took the cursor back worked the carry"
            );
            // The player's own click, now the room is theirs again.
            cabin.click();
            assert_eq!(
                held(&cabin),
                if in_hand.is_some() { None } else { Some(id) },
                "the next click did not work the carry"
            );
        }
    }

    /// **`Esc`, `Esc` from a station raises the menu**, however quickly
    /// the second follows the first. The first steps out of the focus;
    /// the second, pressed while the camera is still gliding home, used
    /// to be nobody's — the station was already left, and the menu waited
    /// for a roam the glide had not reached — and was lost.
    #[test]
    fn a_second_esc_on_the_way_out_of_a_station_raises_the_menu() {
        let mut cabin = Cabin::new(&crate::fixture::SAVE);
        cabin.rig().mode = Mode::Focused { focus: Focus::Tank };
        cabin.steps(2);
        cabin.tap(KeyCode::Escape);
        assert!(
            matches!(
                cabin.app.world().resource::<CameraRig>().mode,
                Mode::ToRoam { .. }
            ),
            "Esc did not step out of the station"
        );
        cabin.tap(KeyCode::Escape);
        assert!(
            cabin.app.world().resource::<menu::Menu>().open,
            "the second Esc was lost on the glide home"
        );
        cabin.steps(40);
        assert!(
            matches!(cabin.app.world().resource::<CameraRig>().mode, Mode::Roam),
            "the glide never finished behind the menu"
        );
        cabin.tap(KeyCode::Escape);
        assert!(
            !cabin.app.world().resource::<menu::Menu>().open && cabin.roaming(),
            "the menu did not hand the room back"
        );
    }

    /// The seed the round trip is played on.
    const ROUND_TRIP_SEED: u64 = 0x5EA7_7AC0;

    impl Cabin {
        /// The chart under sim point `at`, in the world: whichever of the
        /// plan's charts it falls on.
        fn ground(&mut self, at: SimVec2) -> Option<Vec3> {
            self.aimables()
                .into_iter()
                .filter(|aim| aim.riding.is_none() && matches!(aim.station, Station::Chart(_)))
                .find(|aim| aim.surface.rect.contains(at))
                .map(|aim| aim.surface.to_world(at))
        }

        /// **Walk up beside the floor point `at`** — on the keyboard,
        /// through whatever doorways and up whatever stair lie between —
        /// and look down at it from a step away, on the side nearest the
        /// body.
        fn walk_beside(&mut self, at: SimVec2) -> Result<(), String> {
            let target = self
                .ground(at)
                .ok_or_else(|| format!("{at:?} is on no chart"))?;
            let envelope = self.app.world().resource::<Envelope>();
            let here = self.pos();
            // Ground a step away on every side — the deck the point is on,
            // or under a shelf or a wall the deck in front of it — in arm's
            // reach of the point and walkable from here; the nearest.
            let mut eyes: Vec<Vec3> = [0.8_f32, 1.0, 0.6]
                .into_iter()
                .flat_map(|d| {
                    (0..8u8).map(move |k| {
                        let a = std::f32::consts::FRAC_PI_4 * f32::from(k);
                        Vec3::new(
                            d.mul_add(a.cos(), target.x),
                            target.y,
                            d.mul_add(a.sin(), target.z),
                        )
                    })
                })
                .map(|want| envelope.nearest(want, EYE_HEIGHT))
                .filter(|eye| eye.distance(target) < REACH * 0.9)
                .collect();
            eyes.sort_by(|a, b| a.distance(here).total_cmp(&b.distance(here)));
            let eye = eyes
                .into_iter()
                .find(|eye| route(envelope, here, *eye).is_some())
                .ok_or_else(|| format!("nowhere to stand beside {target}"))?;
            self.walk_to(eye)?;
            self.look(target);
            self.steps(3);
            Ok(())
        }

        /// Walk up to arm's length off `face`, on whichever side of it a
        /// body can walk to from here, and look at its middle.
        fn walk_up_to(&mut self, face: SimSurface) -> Result<(), String> {
            let envelope = self.app.world().resource::<Envelope>();
            let here = self.pos();
            let eye = [face.normal(), -face.normal()]
                .into_iter()
                .flat_map(|n| [0.5_f32, 0.7, 0.9, 1.2].map(|d| face.center + n * d))
                .map(|want| envelope.nearest(Vec3::new(want.x, face.center.y, want.z), EYE_HEIGHT))
                .filter(|eye| eye.distance(face.center) < REACH * 0.9)
                .find(|eye| route(envelope, here, *eye).is_some())
                .ok_or_else(|| format!("nowhere in reach of {:?} to walk to", face.center))?;
            self.walk_to(eye)?;
            self.look(face.center);
            self.steps(3);
            Ok(())
        }

        /// The mode the camera is in.
        fn mode(&self) -> Mode {
            self.app.world().resource::<CameraRig>().mode
        }

        /// Everything the sim says over `n` frames.
        fn hear(&mut self, n: u32) -> Vec<Cue> {
            let mut said = Vec::new();
            for _ in 0..n {
                self.step();
                said.extend_from_slice(self.sim().cues());
            }
            said
        }

        /// Let go of whatever is in hand: a right click sends it home.
        fn let_go(&mut self) {
            if self.sim().held(0).is_some() {
                self.hold_right(true);
                self.step();
                self.hold_right(false);
                self.steps(2);
            }
        }

        /// The middle of piece `id`'s ground, as a sim point.
        fn middle_of(&self, id: u32) -> SimVec2 {
            let piece = *self
                .sim()
                .pieces()
                .iter()
                .find(|piece| piece.id == id)
                .expect("still there");
            let r = layout::piece_rect(self.sim().rooms(), &piece);
            SimVec2::new(r.w.mul_add(0.5, r.x), r.h.mul_add(0.5, r.y))
        }

        /// **Carry piece `id` to the first of `cells` that takes it**:
        /// walk up to it and click it into hand, then walk up to each
        /// cell in turn and set it down on the first whose preview says
        /// yes. `false`, and nothing in hand, if it never lifted.
        fn carry(&mut self, id: u32, cells: &[SimVec2]) -> bool {
            let from = self.middle_of(id);
            self.walk_beside(from).expect("a walk to the piece");
            self.click();
            if self.sim().held(0).map(|held| held.piece) != Some(id) {
                // Something else stood in the line of sight.
                self.let_go();
                return false;
            }
            for &at in cells {
                self.walk_beside(at).expect("a walk to the drop");
                let lands = {
                    let bridge = &self.app.world().resource::<Shell>().bridge;
                    bridge
                        .sim
                        .drop_preview(0, self.pointer().sim, bridge.facing(), bridge.lift())
                        .is_some_and(|(_, verdict)| verdict.is_ok())
                };
                if lands {
                    let said = self.click();
                    assert!(said.contains(&Cue::Place), "the drop said {said:?}");
                    return true;
                }
            }
            panic!("no cell took piece {id}");
        }

        /// **Up to the helm and a course charted to `target`**, the way
        /// [`Cabin::can_still_chart`] does it: walked to the pilot's
        /// shoulder, the chart clicked into focus, the POI clicked on its
        /// glass.
        fn chart_course(&mut self, target: u8) {
            let map = crate::helm::chart_face();
            let stand = crate::helm::seat() + Vec3::new(0.9, 0.0, 0.6);
            let goal = self
                .app
                .world()
                .resource::<Envelope>()
                .nearest(Vec3::new(stand.x, map.center.y + 0.5, stand.z), EYE_HEIGHT);
            self.walk_to(goal).expect("a walk to the helm");
            self.look(map.center);
            self.steps(3);
            self.click();
            self.steps(40);
            assert!(
                matches!(self.mode(), Mode::Focused { focus: Focus::Tank }),
                "a click on the chart did not focus it: {:?}",
                self.mode()
            );
            let at = self.sim().poi_pos(target);
            self.rest_cursor(Some(at));
            self.steps(2);
            let said = self.click();
            assert!(
                said.contains(&Cue::Select),
                "the chart's glass said {said:?}"
            );
            assert_eq!(self.sim().ship().selected, Some(target));
        }

        /// **Pull the launch handle**: out of the chart by a right click,
        /// the lever clicked into focus from where the body stands, and
        /// the handle dragged down its track with the button held — the
        /// throw fires at the detent, before any release. Everything the
        /// sim said on the way.
        fn pull_the_lever(&mut self) -> Vec<Cue> {
            self.hold_right(true);
            self.step();
            self.hold_right(false);
            self.steps(30);
            assert!(
                self.roaming(),
                "a right click left the camera at {:?}",
                self.mode()
            );
            self.rest_cursor(None);
            self.look(crate::helm::lever_face().center);
            self.steps(2);
            self.click();
            self.steps(40);
            assert!(
                matches!(
                    self.mode(),
                    Mode::Focused {
                        focus: Focus::Lever
                    }
                ),
                "a click on the lever did not focus it: {:?}",
                self.mode()
            );
            let r = layout::LAUNCH_LEVER;
            let x = r.w.mul_add(0.5, r.x);
            let top = r.h.mul_add(0.15, r.y);
            self.rest_cursor(Some(SimVec2::new(x, top)));
            self.steps(2);
            self.hold_left(true);
            let mut said = Vec::new();
            for k in 0..=24u8 {
                let y = (r.h * 0.6).mul_add(f32::from(k) / 24.0, top);
                self.rest_cursor(Some(SimVec2::new(x, y)));
                self.step();
                said.extend_from_slice(self.sim().cues());
            }
            self.hold_left(false);
            said.extend(self.hear(2));
            said
        }

        /// How far the leg underway has run.
        fn progress(&self) -> u64 {
            match self.sim().ship().state {
                ShipState::Traveling { progress, .. } => progress,
                ShipState::Docked(_) => panic!("docked, not underway"),
            }
        }

        /// How many pieces aboard and alongside are the crew's.
        fn ours(&self) -> usize {
            let sim = self.sim();
            sim.pieces()
                .iter()
                .filter(|piece| cargo::player_owned(sim.rooms(), piece.kind, piece.loc))
                .count()
        }
    }

    /// The middles of slot `room`'s deck cells painted `class`.
    fn deck_cells(
        sim: &space_trucking::sim::Sim,
        room: space_trucking::sim::RoomId,
        class: Option<space_trucking::sim::room::Tile>,
    ) -> Vec<SimVec2> {
        let net = sim.rooms().net(room).expect("something is there");
        net.cells()
            .filter(|&(x, y, tile)| {
                class.is_none_or(|class| tile == class)
                    && net
                        .surface_of(x, y)
                        .is_some_and(|surf| surf.plane == Plane::Floor)
            })
            .map(|(x, y, _)| {
                let r = layout::cell_rect(room, x, y);
                SimVec2::new(r.w.mul_add(0.5, r.x), r.h.mul_add(0.5, r.y))
            })
            .collect()
    }

    /// **A whole round trip, played with the hardware.** A fresh run, the
    /// body standing in the hold where the game boots it; every step
    /// after is something a player does with the keyboard and the mouse,
    /// through the whole input schedule:
    ///
    /// 1. walk up the stair to the helm, click the chart into focus and
    ///    click a trading port on its glass;
    /// 2. right-click out, click the lever into focus and drag its handle
    ///    down to the detent — the ship casts off;
    /// 3. `Space` pauses the leg, and it holds through `Esc`, `Esc` and
    ///    the menu standing; `Esc` and `Space` again and it runs;
    /// 4. `F` warps it, and the arrival drops the warp;
    /// 5. walk through the port airlock into the station carrying a
    ///    piece of the hold to its offer area, and press its handshake;
    /// 6. carry the station's answer back aboard, one piece at a time;
    /// 7. back up to the helm, chart onward, pull — and the ship casts
    ///    off again with nothing of the crew's left behind.
    ///
    /// The sim has its own voyages (`a_scripted_voyage_…` in the root
    /// crate); this one is the loop as it is *played*, where a click
    /// spent twice or eaten once, a focus that will not come, or a door
    /// the body cannot walk through would show.
    #[test]
    #[allow(clippy::too_many_lines)] // a voyage, told in the order it is played
    fn a_round_trip_is_played_with_the_hardware() {
        use space_trucking::sim::room::{PORT, Role, Tile};
        let mut cabin = Cabin::new(&space_trucking::sim::Sim::new(ROUND_TRIP_SEED).save_string());
        let ShipState::Docked(home) = cabin.sim().ship().state else {
            panic!("a new run starts docked");
        };
        let pois = u8::try_from(space_trucking::sim::POI_COUNT).unwrap_or(u8::MAX);
        let trades = |id: u8| {
            Host::at(id).is_some_and(|host| host.role() == Role::Trade && host.net().is_some())
        };
        let target = (0..pois)
            .find(|&id| id != home && trades(id) && cabin.sim().poi_chartable(id))
            .expect("a trading port to chart");

        // 1 and 2: the helm, the chart, the lever.
        cabin.chart_course(target);
        let said = cabin.pull_the_lever();
        assert!(said.contains(&Cue::Depart), "the pull said {said:?}");
        assert!(matches!(
            cabin.sim().ship().state,
            ShipState::Traveling { to, .. } if to == target
        ));
        assert_eq!(
            cabin.sim().rooms().host(PORT),
            None,
            "the market stayed alongside"
        );

        // 3: the pause holds through the menu.
        cabin.steps(5);
        cabin.tap(KeyCode::Space);
        assert!(cabin.sim().is_paused(), "Space did not pause the leg");
        let held = cabin.progress();
        cabin.steps(20);
        cabin.tap(KeyCode::Escape);
        cabin.tap(KeyCode::Escape);
        assert!(
            cabin.app.world().resource::<menu::Menu>().open,
            "Esc, Esc from the lever did not raise the menu"
        );
        cabin.steps(40);
        assert_eq!(cabin.progress(), held, "the leg ran on under the pause");
        cabin.tap(KeyCode::Escape);
        assert!(cabin.roaming(), "the menu did not hand the room back");
        cabin.tap(KeyCode::Space);
        assert!(!cabin.sim().is_paused(), "Space did not unpause the leg");
        cabin.steps(10);
        assert!(cabin.progress() > held, "the leg did not run again");

        // 4: warp, and the arrival drops it.
        cabin.tap(KeyCode::KeyF);
        assert!(cabin.sim().is_warp(), "F did not warp a dev world");
        let before = cabin.progress();
        cabin.step();
        assert!(
            cabin.progress() >= before + 15,
            "a warped frame made {} ticks of way",
            cabin.progress() - before
        );
        let ShipState::Traveling { leg_ticks, .. } = cabin.sim().ship().state else {
            unreachable!("underway a moment ago")
        };
        let left = leg_ticks.saturating_sub(cabin.progress());
        cabin
            .app
            .world_mut()
            .resource_mut::<Shell>()
            .bridge
            .sim
            .fast_forward(left.saturating_sub(64));
        // A few warped frames to the dock, or a few seconds of them if
        // something came alongside on the way in and dropped the warp.
        let mut said = Vec::new();
        for _ in 0..300 {
            said.extend(cabin.hear(1));
            if matches!(cabin.sim().ship().state, ShipState::Docked(_)) {
                break;
            }
        }
        assert!(
            said.contains(&Cue::Arrive),
            "the leg ended without an arrival: {said:?}"
        );
        assert_eq!(cabin.sim().ship().state, ShipState::Docked(target));
        assert!(!cabin.sim().is_warp(), "the arrival kept the warp");
        assert!(
            cabin.sim().rooms().host(PORT).is_some(),
            "nothing came alongside"
        );
        cabin.steps(3);

        // 5: a piece of the hold carried through the airlock to the
        // station's offer area, and the handshake.
        let offers = deck_cells(cabin.sim(), PORT, Some(Tile::Offer));
        assert!(
            !offers.is_empty(),
            "the station has no offer area on its deck"
        );
        let cell = layout::cell_rect(CABIN, 0, 0);
        let small: Vec<u32> = {
            let sim = cabin.sim();
            sim.pieces()
                .iter()
                .filter(|piece| {
                    let r = layout::piece_rect(sim.rooms(), piece);
                    let on_the_well = match piece.loc {
                        Loc::Hold {
                            room: CABIN, x, y, ..
                        } => {
                            let cell = |fine: u16| u8::try_from(fine / cargo::FINE).ok();
                            cell(x).zip(cell(y)).is_some_and(|(x, y)| {
                                space_trucking::sim::hosts::ship().surface_of(x, y) == Some(well())
                            })
                        }
                        _ => false,
                    };
                    on_the_well && r.w <= cell.w * 1.01 && r.h <= cell.h * 1.01
                })
                .map(|piece| piece.id)
                .collect()
        };
        let offered = small
            .into_iter()
            .find(|&id| cabin.carry(id, &offers))
            .expect("a piece of the hold to offer");
        assert_eq!(
            cabin
                .sim()
                .pieces()
                .iter()
                .find(|piece| piece.id == offered)
                .map(|piece| piece.loc.room()),
            Some(PORT),
            "the offer never reached the station"
        );
        assert!(
            cabin.sim().handshake_ready(PORT),
            "an offer on the table and no deal to strike"
        );
        let shake = cabin
            .fixtures()
            .into_iter()
            .find(|(verb, _)| *verb == Some(Verb::Handshake))
            .map(|(_, face)| face)
            .expect("the station's handshake");
        cabin.walk_up_to(shake).expect("a walk to the handshake");
        let said = cabin.click();
        assert!(
            said.iter().any(|cue| matches!(cue, Cue::Accept { .. })),
            "the handshake said {said:?}"
        );

        // 6: the answer, carried aboard.
        let answer = |cabin: &Cabin| -> Vec<u32> {
            let sim = cabin.sim();
            sim.pieces()
                .iter()
                .filter(|piece| {
                    piece.loc.room() == PORT
                        && cargo::player_owned(sim.rooms(), piece.kind, piece.loc)
                })
                .map(|piece| piece.id)
                .collect()
        };
        let answered = answer(&cabin);
        assert!(!answered.is_empty(), "the station answered with nothing");
        let mut deck = deck_cells(cabin.sim(), CABIN, Some(Tile::Plain));
        // Nearest the port airlock first: the way a crew stows a haul.
        deck.sort_by(|a, b| a.x.total_cmp(&b.x));
        for id in answered {
            assert!(
                cabin.carry(id, &deck),
                "the station's answer {id} did not lift"
            );
        }
        assert!(
            answer(&cabin).is_empty(),
            "some of the answer is still in the station"
        );

        // 7: onward.
        let aboard = cabin.ours();
        let onward = (0..pois)
            .find(|&id| id != target && cabin.sim().poi_chartable(id))
            .expect("somewhere onward");
        cabin.chart_course(onward);
        let said = cabin.pull_the_lever();
        assert!(said.contains(&Cue::Depart), "the second pull said {said:?}");
        assert_eq!(cabin.sim().rooms().host(PORT), None);
        assert_eq!(
            cabin.ours(),
            aboard,
            "the cast-off left the crew's cargo behind"
        );
    }
}
