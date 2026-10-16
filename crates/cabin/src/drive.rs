//! **Hands and a notebook for a judged run.**
//!
//! A screenshot is one instant, and a whole class of defect is not in any
//! one instant: a glide that overshoots, an eye that lags a stair at a
//! run and bobs at the landing, a door that pops, a fade that snaps. Those
//! are only seen as a sequence, and a sequence wants two things a single
//! `--shot` does not have — something to press the keys, and somewhere
//! to write down what the camera did while they were pressed.
//!
//! - `--drive "<event> <event> …"` presses keys and the mouse on the
//!   pinned clock, in world seconds counted from the moment the shot's
//!   settle ends. An event is `name@from-to` (held over that span) or
//!   `name@at` (one frame's press), where `name` is a key (`w`, `a`, `s`,
//!   `d`, `e`, `q`, `x`, `z`, `f`, `m`, `space`, `esc`, `shift`, `ctrl`),
//!   a button (`lmb`, `rmb`), or `look=dx,dy`, a mouse motion of that
//!   many counts a frame for the span. `--drive "shift@0-2 w@0-2 e@2.5"`
//!   runs forward for two seconds and then presses `E`.
//! - `at=x,y` puts the freed cursor at that point of the window, in
//!   fractions of its width and height from the top left (`at=0.5,0.5`
//!   is the middle, whatever `--size` made the window), and
//!   `at=x,y:u,v@from-to` slides it from the one point to the other over
//!   the span. A focused station is worked with the cursor rather than
//!   the crosshair — the chart is clicked, the launch handle is dragged
//!   down its track, the `Esc` menu's faces are pressed — and without a
//!   hand on the cursor a driven run could look at the helm and never
//!   work it. `--drive "e@0 at=0.5,0.4@1 lmb@1.1"` focuses what the
//!   crosshair rests on and clicks a little above the middle of it.
//! - `--seq 0,0.25,0.5` fires the shutter at each of those seconds
//!   instead of once, writing `out-00250.png` beside `--shot out.png`
//!   (the number is milliseconds), so a glide or a doorway can be read
//!   frame by frame.
//! - `--trace` prints one line a frame from the same moment on: the
//!   camera, the body, the floor under the body and the space it is in —
//!   the numbers a lag or a bob is measured in, without having to find
//!   it in a picture.
//!
//! All of it rides the pinned clock (`crate::pin_clock`), so a driven run
//! reproduces like any other shot, and `--hz` changes that clock's step
//! so the same script can be run at thirty frames a second and at a
//! hundred and forty-four and the two compared: anything that differs is
//! frame-rate dependence.
//!
//! Dev tooling, and only ever switched on by those flags: a played
//! session never builds any of it.

use bevy::input::InputSystems;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorMoved, PrimaryWindow};

use crate::rig::{CabinCamera, CameraRig, EYE_HEIGHT};

/// The world second the shot's settle ended at, once it has: the zero
/// every `--drive`, `--seq` and `--trace` time is counted from. Set by
/// the shutter (`crate::shoot`), which is the one system that knows when
/// the scene is ready to be looked at.
#[derive(Resource, Default)]
pub struct Since(pub Option<f32>);

impl Since {
    /// Seconds since the settle, if it has ended.
    #[must_use]
    pub fn of(&self, time: &Time) -> Option<f32> {
        self.0.map(|t0| time.elapsed_secs() - t0)
    }
}

/// What one event presses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hand {
    Key(KeyCode),
    Button(MouseButton),
    Look(Vec2),
    /// The cursor, from the first point to the second over the span (the
    /// two are the same for a cursor that is simply put somewhere), in
    /// fractions of the window.
    Cursor(Vec2, Vec2),
}

/// One event of the script: what, from when, and until when (`None` for
/// a single frame's press).
#[derive(Clone, Copy, Debug)]
struct Event {
    hand: Hand,
    from: f32,
    to: Option<f32>,
    /// A one-frame press has been pressed (and released the frame after).
    spent: bool,
    /// This event is the one holding its key down right now.
    down: bool,
}

/// The parsed `--drive` script.
#[derive(Resource, Default, Debug)]
pub struct Script(Vec<Event>);

fn hand(name: &str) -> Option<Hand> {
    if let Some(points) = name.strip_prefix("at=") {
        let point = |text: &str| -> Option<Vec2> {
            let (x, y) = text.split_once(',')?;
            Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
        };
        return Some(match points.split_once(':') {
            Some((from, to)) => Hand::Cursor(point(from)?, point(to)?),
            None => {
                let at = point(points)?;
                Hand::Cursor(at, at)
            }
        });
    }
    if let Some(motion) = name.strip_prefix("look=") {
        let (dx, dy) = motion.split_once(',')?;
        return Some(Hand::Look(Vec2::new(
            dx.trim().parse().ok()?,
            dy.trim().parse().ok()?,
        )));
    }
    let key = match name {
        "w" => KeyCode::KeyW,
        "a" => KeyCode::KeyA,
        "s" => KeyCode::KeyS,
        "d" => KeyCode::KeyD,
        "e" => KeyCode::KeyE,
        "q" => KeyCode::KeyQ,
        "x" => KeyCode::KeyX,
        "z" => KeyCode::KeyZ,
        "f" => KeyCode::KeyF,
        "m" => KeyCode::KeyM,
        "space" => KeyCode::Space,
        "esc" => KeyCode::Escape,
        "shift" => KeyCode::ShiftLeft,
        "ctrl" => KeyCode::ControlLeft,
        "lmb" => return Some(Hand::Button(MouseButton::Left)),
        "rmb" => return Some(Hand::Button(MouseButton::Right)),
        _ => return None,
    };
    Some(Hand::Key(key))
}

impl Script {
    /// Read a `--drive` script, or say which event could not be read.
    pub fn parse(spec: &str) -> Result<Self, String> {
        spec.split_whitespace()
            .map(|event| {
                let (name, when) = event
                    .rsplit_once('@')
                    .ok_or_else(|| format!("`{event}` has no `@time`"))?;
                let hand = hand(name).ok_or_else(|| format!("no key called `{name}`"))?;
                let number = |text: &str| {
                    text.parse::<f32>()
                        .map_err(|_| format!("`{text}` in `{event}` is not a time"))
                };
                let (from, to) = match when.split_once('-') {
                    Some((from, to)) => (number(from)?, Some(number(to)?)),
                    None => (number(when)?, None),
                };
                Ok(Event {
                    hand,
                    from,
                    to,
                    spent: false,
                    down: false,
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Self)
    }
}

/// Press and release this frame's keys, after the real input has been
/// read and before anything in the frame looks at it.
///
/// The cursor is put in two places at once, because two readers want it
/// from two places: the window's own cursor position, which the focused
/// stations aim by (`crate::surface::track_pointer`), and a
/// [`CursorMoved`] message, which is what UI picking (the `Esc` menu's
/// faces) follows.
#[allow(clippy::too_many_arguments)] // a system: its arguments are its queries
fn press(
    time: Res<Time>,
    since: Res<Since>,
    mut script: ResMut<Script>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut motion: ResMut<AccumulatedMouseMotion>,
    mut window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    mut moved: MessageWriter<CursorMoved>,
) {
    let Some(now) = since.of(&time) else {
        return;
    };
    for event in &mut script.0 {
        let live = now >= event.from
            && match event.to {
                Some(to) => now <= to,
                None => !event.spent,
            };
        if event.to.is_none() && live {
            event.spent = true;
        }
        match event.hand {
            Hand::Look(delta) => {
                if live {
                    motion.delta += delta;
                }
            }
            Hand::Cursor(from, to) => {
                if live {
                    let along = event.to.map_or(1.0, |end| {
                        ((now - event.from) / (end - event.from).max(f32::EPSILON)).clamp(0.0, 1.0)
                    });
                    let (entity, window) = &mut *window;
                    let at = from.lerp(to, along) * window.size();
                    let delta = window.cursor_position().map(|was| at - was);
                    window.set_cursor_position(Some(at));
                    moved.write(CursorMoved {
                        window: *entity,
                        position: at,
                        delta,
                    });
                }
            }
            // A held key is pressed again whenever it is found up: the
            // window losing focus releases every key (Bevy's answer to an
            // alt-tab), and a dev run's window shares a desktop with
            // whatever else is running.
            Hand::Key(key) => {
                if live && !keys.pressed(key) {
                    keys.press(key);
                } else if !live && event.down {
                    keys.release(key);
                }
            }
            Hand::Button(button) => {
                if live && !buttons.pressed(button) {
                    buttons.press(button);
                } else if !live && event.down {
                    buttons.release(button);
                }
            }
        }
        event.down = live;
    }
}

/// One line a frame: when, which mode, the camera, the body, how far the
/// eye stands off its standing height over the floor the body is on, and
/// which space that floor belongs to — and where the cursor is, in
/// fractions of the window as `at=` takes them, and what the pointer
/// rests on there, as the sim and the station it answers as: what a
/// driven click will land on.
#[allow(clippy::too_many_arguments)] // a system: its arguments are its queries
fn trace(
    time: Res<Time>,
    since: Res<Since>,
    rig: Res<CameraRig>,
    envelope: Res<crate::room::Envelope>,
    occupancy: Res<crate::room::Occupancy>,
    pointer: Res<crate::surface::VirtualPointer>,
    camera: Single<&Transform, With<CabinCamera>>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let Some(now) = since.of(&time) else {
        return;
    };
    let mode = match rig.mode {
        crate::rig::Mode::Roam => "roam",
        crate::rig::Mode::ToFocus { .. } => "to-focus",
        crate::rig::Mode::Focused { .. } => "focused",
        crate::rig::Mode::ToRoam { .. } => "to-roam",
    };
    let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
    let floor = envelope
        .ground_at(rig.pos, rig.pos.y - EYE_HEIGHT)
        .map_or(f32::NAN, |(h, _)| h);
    let c = camera.translation;
    let p = rig.pos;
    let cursor = window.cursor_position().map_or_else(
        || "-".to_owned(),
        |at| {
            let at = at / window.size();
            format!("{:.4},{:.4}", at.x, at.y)
        },
    );
    let aim = pointer.station.map_or_else(
        || "-".to_owned(),
        |station| format!("{station:?}@{:.1},{:.1}", pointer.sim.x, pointer.sim.y),
    );
    println!(
        "trace t={now:.4} mode={mode} cam={:.4},{:.4},{:.4} yaw={yaw:.4} pitch={pitch:.4} body={:.4},{:.4},{:.4} floor={floor:.4} off={:.4} room={} cursor={cursor} aim={aim}",
        c.x,
        c.y,
        c.z,
        p.x,
        p.y,
        p.z,
        p.y - EYE_HEIGHT - floor,
        occupancy.0,
    );
}

/// Switch on whichever of the hands and the notebook were asked for.
pub fn plugin(app: &mut App, script: Option<Script>, traced: bool) {
    app.init_resource::<Since>();
    if let Some(script) = script {
        app.insert_resource(script)
            .add_systems(PreUpdate, press.after(InputSystems));
    }
    if traced {
        app.add_systems(PostUpdate, trace);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_reads_holds_presses_and_looks() {
        let script =
            Script::parse("shift@0-2 w@0-2.5 e@3 look=12,-4@0-0.5 lmb@4 at=0.5,0.4@5 at=0.1,0.2:0.3,0.4@6-7")
                .unwrap();
        let hands: Vec<_> = script.0.iter().map(|e| (e.hand, e.from, e.to)).collect();
        assert_eq!(
            hands,
            vec![
                (Hand::Key(KeyCode::ShiftLeft), 0.0, Some(2.0)),
                (Hand::Key(KeyCode::KeyW), 0.0, Some(2.5)),
                (Hand::Key(KeyCode::KeyE), 3.0, None),
                (Hand::Look(Vec2::new(12.0, -4.0)), 0.0, Some(0.5)),
                (Hand::Button(MouseButton::Left), 4.0, None),
                (
                    Hand::Cursor(Vec2::new(0.5, 0.4), Vec2::new(0.5, 0.4)),
                    5.0,
                    None
                ),
                (
                    Hand::Cursor(Vec2::new(0.1, 0.2), Vec2::new(0.3, 0.4)),
                    6.0,
                    Some(7.0)
                ),
            ]
        );
        assert!(Script::parse("w").is_err());
        assert!(Script::parse("jump@1").is_err());
        assert!(Script::parse("at=0.5@1").is_err());
    }
}
