//! **The helm**: the ship's navigation hardware, bolted to the bridge
//! (docs/SHIP.md, "No portable windows and no portable instruments").
//!
//! The chart and the launch lever stopped being cargo. The sim never
//! noticed: they were always two logical rects (`layout::MAP_PANEL`,
//! `layout::LAUNCH_LEVER`), and all that changed is what the cabin binds
//! them to — a CRT on the flight desk's lip and a lever on its starboard
//! wing, here, rather than whichever piece of cargo carried them. The
//! CRT's paint is `crate::crt`'s, as it always was; the destination
//! preview stands on the desk to port of the chart, passive glass that
//! reads without being worked, and the ETA gauge stands to starboard,
//! reading the leg.
//!
//! **It is a seat, not a table.** The helm used to be a chart table in
//! the middle of the bridge with its glass leaning aft, the lever and
//! the readings floating round it, and the pilot's chair behind it
//! facing a flight desk that did nothing. The table stood with its aft
//! edge two hand-spans off the rail over the well, so the only place to
//! stand and read the chart was against that rail with your back to a
//! storey of air — and the focus pose, fitted along the glass's normal,
//! parked the eye two and a half metres up, floating over the table
//! where no body could be. Now the instruments are on the desk the chair
//! was already facing, and every focus pose is fitted to land where a
//! pilot sitting in it would have their eyes ([`seated_eye`]), or where
//! they would lean to for the lever: the windows ahead, the deck behind,
//! and the whole bridge between the chair and the rail free to walk.
//!
//! All of it runs on the ship's power: in the blackout the tubes go to
//! dead glass, and the gauge's face, marks, needle and lamps and the
//! lever's knob go dark with them, stuttering back as the jump lands
//! (`crate::fx::Mains`). The brass and the plate stay; they never glowed.

use bevy::prelude::*;

use space_trucking::sim::ShipState;
use space_trucking::sim::layout::{self, Rect};

use crate::fx::{Mains, Powered};
use crate::surface::{SimSurface, Station};
use crate::{Phase, glow, palette};

/// A point on the bridge, in metres of the ship's frame with `y` off the
/// bridge deck: the helm is measured against the flight desk standing in
/// the nose (`crate::ship`'s `helm`), whose sloped front lip runs from
/// z −7.3 (0.83 m up) to z −7.6 (1.0 m), with its flat top behind.
fn bridge(x: f32, y: f32, z: f32) -> Vec3 {
    let up = crate::room::metres(i64::from(space_trucking::sim::hosts::ship::STOREY));
    Vec3::new(x, up + y, z)
}

/// **The pilot's chair**, on the bridge deck square to the flight desk:
/// its front a knee's length off the desk's lip, its back two metres of
/// open deck short of the rail. `crate::ship` stands the chair here.
#[must_use]
pub fn seat() -> Vec3 {
    bridge(0.0, 0.0, -6.6)
}

/// Where a pilot sitting in [`seat`] has their eyes: the height a body
/// on that chair's cushion looks from, a hand forward of its middle.
/// The chart's focus pose is fitted to land here.
#[must_use]
pub fn seated_eye() -> Vec3 {
    seat() + Vec3::new(0.0, crate::rig::SEATED_EYE, -0.04)
}

/// How far the chart glass leans back from upright: a monitor tipped
/// to meet an eye a little above it.
const LEAN: f32 = 0.35;

/// The chart glass's width in metres; its height follows the map's own
/// aspect, so a POI is round on the glass. The focus fit frames the
/// glass whatever its size, so this decides only how far off the eye
/// sits — and at this size, that is the distance from the lip of the
/// desk back to the chair.
const CHART_W: f32 = 0.7;

/// The chart glass's middle: standing off the desk's front lip, its
/// foot just under the lip's edge the way a monitor on a desk-edge arm
/// hangs, so nothing of the desk pokes through the glass.
const CHART_AT: (f32, f32, f32) = (0.0, 1.05, -7.36);

/// The launch lever's track, in metres across.
const LEVER_W: f32 = 0.5;

/// The lever's middle: on the desk's starboard wing, by the pilot's
/// right hand.
const LEVER_AT: (f32, f32, f32) = (0.95, 1.08, -7.2);

/// How far the lever's panel leans back from upright.
const LEVER_LEAN: f32 = 0.52;

/// The height off the deck the lever's plinth stands on: just under the
/// top of the desk's starboard wing, so its foot is buried in the desk.
const LEVER_FOOT: f32 = 0.88;

/// The lever's panel: a margin round `layout::LAUNCH_LEVER`, the same
/// region the gesture layer reads a pull in.
const LEVER_PANEL: Rect = Rect::new(
    layout::LAUNCH_LEVER.x - 20.0,
    layout::LAUNCH_LEVER.y - 20.0,
    layout::LAUNCH_LEVER.w + 40.0,
    layout::LAUNCH_LEVER.h + 40.0,
);

/// How much of the lever rect's height a full pull drags through: the
/// gesture layer's own `TRACK_FRACTION` (`crate::gesture`), restated
/// here because the knob has to fall exactly as far as the hand that
/// drags it, and that module's arithmetic is not this one's to open.
const TRACK: f32 = 0.55;

/// The knob's size, metres.
const KNOB: f32 = 0.08;

/// **Where the knob stands `travel` of the way down its pull**, `0..=1`,
/// in the world: on the lever's face, at its rect's middle across, from
/// the top of a track as long as a whole pull is.
///
/// The handle used to stand still. It rode a cargo rig once, whose
/// pivot the gesture layer's `travel` swung; when the rig went, the
/// plate was rebuilt as a bare block with the knob glued to its middle,
/// and a pull dragged nothing: the hand went down, the knob stayed put,
/// and the ship cast off out of nowhere at the detent.
fn on_lever(travel: f32) -> Vec3 {
    let face = lever_face();
    let lever = layout::LAUNCH_LEVER;
    let down = travel
        .mul_add(TRACK, (1.0 - TRACK) * 0.5)
        .mul_add(lever.h, lever.y);
    let across = lever.w.mul_add(0.5, lever.x);
    let on_u = ((across - face.rect.x) / face.rect.w).mul_add(2.0, -1.0);
    let on_v = ((down - face.rect.y) / face.rect.h).mul_add(2.0, -1.0);
    face.center + face.half_u * on_u + face.half_v * on_v
}

/// The launch handle's knob: it slides down its slot with the pull.
#[derive(Component)]
struct LeverKnob {
    normal: Vec3,
}

/// Bolt the launch handle to the lever's plate (turned `rot`, facing
/// `normal`): the slot it runs down, a dark groove cut along the track so
/// the plate says which way it is pulled before anyone pulls it, and the
/// knob at the slot's top.
fn handle(
    commands: &mut Commands,
    skin: &crate::rig::Skin,
    materials: &mut Assets<StandardMaterial>,
    rot: Quat,
    normal: Vec3,
) {
    let (top, bottom) = (on_lever(0.0), on_lever(1.0));
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(skin.socket.clone()),
        Transform::from_translation(top.midpoint(bottom) - normal * 0.003)
            .with_rotation(rot)
            .with_scale(Vec3::new(0.035, top.distance(bottom) + 0.09, 0.03)),
        Helm,
    ));
    let knob = glow::phosphor(materials, palette::AMBER, 1.5);
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(knob),
        Powered(palette::AMBER.to_linear() * 1.5),
        Transform::from_translation(top + normal * 0.04)
            .with_rotation(rot)
            .with_scale(Vec3::splat(KNOB)),
        LeverKnob { normal },
        Helm,
    ));
}

/// Bring the lever's knob down its slot with the hand pulling it.
fn pull(grips: Res<crate::gesture::Grips>, mut knobs: Query<(&LeverKnob, &mut Transform)>) {
    for (knob, mut at) in &mut knobs {
        at.translation = on_lever(grips.launch.travel) + knob.normal * 0.04;
    }
}

/// Marks the helm's own entities.
#[derive(Component)]
pub struct Helm;

pub struct HelmPlugin;

impl Plugin for HelmPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, stations)
            .add_systems(Update, (spawn, read, pull).chain().in_set(Phase::View));
    }
}

/// A quad's two half-axes for a panel `w × h` leaning back by `lean`
/// radians from upright, facing +Z (aft) turned `yaw` radians about the
/// vertical.
fn panel(w: f32, h: f32, lean: f32, yaw: f32) -> (Vec3, Vec3) {
    let turn = Quat::from_rotation_y(yaw);
    let down = Vec3::new(0.0, -lean.cos(), lean.sin());
    (turn * Vec3::X * (w * 0.5), turn * down * (h * 0.5))
}

/// **The chart's glass**: a CRT on the flight desk's lip, square to the
/// chair and tipped back to the seated eye — the surface the sim's
/// `MAP_PANEL` is worked through.
#[must_use]
pub fn chart_face() -> SimSurface {
    let aspect = layout::MAP_PANEL.h / layout::MAP_PANEL.w;
    let (half_u, half_v) = panel(CHART_W, CHART_W * aspect, LEAN, 0.0);
    let (x, y, z) = CHART_AT;
    SimSurface {
        center: bridge(x, y, z),
        half_u,
        half_v,
        rect: layout::MAP_PANEL,
        axes: None,
        deep: 0.0,
    }
}

/// **The launch lever's panel**, on the desk's starboard wing, turned in
/// to face the chair: the pull runs along the wing, toward the pilot.
#[must_use]
pub fn lever_face() -> SimSurface {
    let aspect = LEVER_PANEL.h / LEVER_PANEL.w;
    let (x, y, z) = LEVER_AT;
    let center = bridge(x, y, z);
    let to = seated_eye() - center;
    let (half_u, half_v) = panel(LEVER_W, LEVER_W * aspect, LEVER_LEAN, to.x.atan2(to.z));
    SimSurface {
        center,
        half_u,
        half_v,
        rect: LEVER_PANEL,
        axes: None,
        deep: 0.0,
    }
}

/// The helm's worked surfaces, as the input path sees them — what the
/// screenless cabin in `main`'s session tests bolts to its bridge, and
/// what the focus poses are checked against.
#[cfg(test)]
#[must_use]
pub fn faces() -> [(Station, SimSurface); 2] {
    [(Station::Map, chart_face()), (Station::Lever, lever_face())]
}

/// **The worked faces stand from the first frame.** They are geometry,
/// not glass: the input path and the focus poses read them, and neither
/// waits on a texture. A `--view tank` boot parks on the chart before
/// the CRT's screens exist, and a chart whose face only arrived with its
/// glass was, for that first frame, an instrument carried off — the
/// camera let go of the focus and walked back to the hold.
fn stations(mut commands: Commands) {
    commands.spawn((Station::Map, chart_face(), Helm));
    commands.spawn((Station::Lever, lever_face(), Helm));
}

/// Stand the helm's furniture up once the CRT's textures exist.
fn spawn(
    mut commands: Commands,
    screens: Option<Res<crate::crt::Screens>>,
    skin: Option<Res<crate::rig::Skin>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut done: Local<bool>,
) {
    let (Some(screens), Some(skin)) = (screens, skin) else {
        return;
    };
    if *done {
        return;
    }
    *done = true;
    let chart = chart_face();
    let centre = chart.center;
    let (w, h) = (chart.half_u.length() * 2.0, chart.half_v.length() * 2.0);
    let rot = Quat::from_mat3(&Mat3::from_cols(
        chart.half_u.normalize(),
        -chart.half_v.normalize(),
        chart.normal(),
    ));
    let glass = crate::crt::tube_glass(&mut materials, &screens.map);
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(glass),
        Transform::from_translation(centre - chart.normal() * 0.01)
            .with_rotation(rot)
            .with_scale(Vec3::new(w, h, 0.02)),
        Helm,
    ));
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(skin.plate_shade.clone()),
        Transform::from_translation(centre - chart.normal() * 0.05)
            .with_rotation(rot)
            .with_scale(Vec3::new(w + 0.12, h + 0.12, 0.06)),
        Helm,
    ));
    // The destination preview: passive glass in a housing standing on the
    // desk top to port of the chart, clear of the lip the chart hangs from.
    let preview_at = bridge(-0.75, 1.31, -7.6);
    let preview = crate::crt::tube_glass(&mut materials, &screens.preview);
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(preview),
        Transform::from_translation(preview_at).with_scale(Vec3::new(0.5, 0.5, 0.02)),
        Helm,
    ));
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(skin.plate_shade.clone()),
        Transform::from_translation(preview_at - Vec3::Z * 0.04)
            .with_scale(Vec3::new(0.58, 0.56, 0.06)),
        Helm,
    ));
    // The launch lever, on the desk's starboard wing.
    let lever = lever_face();
    let (half_u, half_v) = (lever.half_u, lever.half_v);
    let normal = half_v.cross(half_u).normalize();
    let rot = Quat::from_mat3(&Mat3::from_cols(
        half_u.normalize(),
        -half_v.normalize(),
        normal,
    ));
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(skin.hazard.clone()),
        Transform::from_translation(lever.center - normal * 0.02)
            .with_rotation(rot)
            .with_scale(Vec3::new(
                half_u.length() * 2.0,
                half_v.length() * 2.0,
                0.03,
            )),
        Helm,
    ));
    // Its plinth: a block from the wing's top up to the plate's low edge,
    // so the plate is bolted to the desk rather than hung over it, and
    // nothing of the block stands between the plate and the chair.
    let foot = bridge(0.0, LEVER_FOOT, 0.0).y;
    let sill = lever.center.y - half_v.y.abs() - 0.03;
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(skin.plate_shade.clone()),
        Transform::from_translation(Vec3::new(
            lever.center.x,
            foot.midpoint(sill),
            lever.center.z,
        ))
        .with_rotation(Quat::from_rotation_y((-half_u.z).atan2(half_u.x)))
        .with_scale(Vec3::new(half_u.length() * 1.7, sill - foot, 0.16)),
        Helm,
    ));
    handle(&mut commands, &skin, &mut materials, rot, normal);
    let hub = bridge(GAUGE_AT.0, GAUGE_AT.1, GAUGE_AT.2);
    gauge(&mut commands, &skin, &mut materials, hub);
}

// ---- The ETA gauge ----
//
// The instrument that used to ride a brass drum of cargo (the retired
// `EtaGauge` kind), bolted to the flight desk now, to starboard of the
// chart where the preview stands to port of it. Not a word and not a
// number: a needle draining across a graduated dial toward an arrival
// mark that wakes as the leg closes, and under the dial a bar of lamps
// filling with the leg sailed. Each of the three answers "how long", and
// all three read [`remaining`].

/// Where the gauge's hub stands on the bridge ([`bridge`]): on the desk
/// top to starboard of the chart, its sill clear of the desk.
const GAUGE_AT: (f32, f32, f32) = (0.8, 1.5, -7.6);

/// The dial's face, metres square.
const DIAL: f32 = 0.46;

/// ±this much rotation round twelve o'clock is the needle's whole sweep:
/// a full leg to go at its port end, arrival at its starboard one.
const NEEDLE_SWEEP: f32 = 2.4;

/// The needle's length from the hub, metres.
const NEEDLE: f32 = 0.16;

/// The chapter ring the marks stand on, outboard of the needle's tip so
/// the hand never hides the scale it is read against.
const RING: f32 = 0.19;

/// The graduated fractions of the leg still to run. Arrival is not among
/// them: it carries a mark of its own.
const PIPS: [f32; 4] = [0.25, 0.5, 0.75, 1.0];

/// The arrival mark's emissive with a whole leg to run, and with none of
/// it left: it rests under the needle and wakes over it, cubed, so
/// nearly all of the waking is in the last quarter.
const ARRIVAL_REST: f32 = 0.9;
const ARRIVAL_WAKE: f32 = 3.4;

/// How many lamps the bar under the dial is cut into.
const LAMPS: usize = 8;

/// The needle: it turns about the dial's hub.
#[derive(Component)]
struct EtaNeedle {
    hub: Vec3,
}

/// The mark at the needle's arrival end.
#[derive(Component)]
struct EtaArrival;

/// Lamp `n` of the bar under the dial, port to starboard.
#[derive(Component)]
struct EtaLamp(usize);

/// **How much of the leg is still to run**, `0..=1`: the whole of it
/// with a course armed at the dock, draining as the ship sails it, and
/// none at all moored with nothing charted — the ship is where it was
/// going. The one reading the whole gauge is drawn from.
#[must_use]
pub fn remaining(ship: &space_trucking::sim::Ship) -> f32 {
    match ship.state {
        ShipState::Traveling {
            progress,
            leg_ticks,
            ..
        } => {
            #[allow(clippy::cast_precision_loss)] // a fraction of a leg
            let done = progress as f32 / leg_ticks.max(1) as f32;
            (1.0 - done).clamp(0.0, 1.0)
        }
        ShipState::Docked(_) if ship.selected.is_some() => 1.0,
        ShipState::Docked(_) => 0.0,
    }
}

/// Where the needle stands with `remaining` of the leg left. Every mark
/// is turned by it too, so the scale and the hand cannot disagree.
fn bearing(remaining: f32) -> Quat {
    Quat::from_rotation_z(remaining.mul_add(NEEDLE_SWEEP, -NEEDLE_SWEEP * 0.5))
}

/// How many of the bar's lamps are lit with `remaining` of the leg left:
/// one for each whole eighth already sailed.
fn lit(remaining: f32) -> usize {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )] // 0..=LAMPS
    let n = (1.0 - remaining)
        .mul_add(LAMPS as f32, 1e-4)
        .floor()
        .max(0.0) as usize;
    n.min(LAMPS)
}

/// Bolt the gauge up with its hub at `hub`, its face aft.
fn gauge(
    commands: &mut Commands,
    skin: &crate::rig::Skin,
    materials: &mut Assets<StandardMaterial>,
    hub: Vec3,
) {
    let cube = |commands: &mut Commands, mat: Handle<StandardMaterial>, at: Transform| {
        commands
            .spawn((Mesh3d(skin.cube.clone()), MeshMaterial3d(mat), at, Helm))
            .id()
    };
    // The housing: the dial's bezel with the bar's sill hung below it.
    cube(
        commands,
        skin.plate_shade.clone(),
        Transform::from_translation(hub + Vec3::new(0.0, -0.07, -0.035)).with_scale(Vec3::new(
            DIAL + 0.08,
            DIAL + 0.22,
            0.05,
        )),
    );
    let backlight = palette::PHOSPHOR_DIM.to_linear() * 0.12;
    let face = materials.add(StandardMaterial {
        base_color: palette::SCREEN,
        emissive: backlight,
        perceptual_roughness: 0.6,
        ..default()
    });
    let dial = cube(
        commands,
        face,
        Transform::from_translation(hub - Vec3::Z * 0.008).with_scale(Vec3::new(DIAL, DIAL, 0.01)),
    );
    commands.entity(dial).insert(Powered(backlight));
    // The graduations, etched on the chapter ring and lit from behind it
    // like the face.
    let etched = glow::etched(materials, palette::ICON_LIT);
    for left in PIPS {
        let pip = cube(
            commands,
            etched.clone(),
            Transform::from_translation(hub + bearing(left) * Vec3::Y * RING + Vec3::Z * 0.002)
                .with_rotation(bearing(left))
                .with_scale(Vec3::new(0.014, 0.03, 0.006)),
        );
        commands
            .entity(pip)
            .insert(Powered(palette::ICON_LIT.to_linear() * 0.35));
    }
    // The arrival mark: bigger than a pip, on an amber of its own.
    let arrival = glow::phosphor(materials, palette::AMBER, ARRIVAL_REST);
    let mark = cube(
        commands,
        arrival,
        Transform::from_translation(hub + bearing(0.0) * Vec3::Y * RING + Vec3::Z * 0.003)
            .with_rotation(bearing(0.0))
            .with_scale(Vec3::new(0.032, 0.045, 0.008)),
    );
    commands.entity(mark).insert(EtaArrival);
    // The needle, and the brass hub it turns on.
    let needle = glow::phosphor(materials, palette::PHOSPHOR_HOT, 1.6);
    let hand = cube(commands, needle, Transform::from_translation(hub));
    commands.entity(hand).insert((
        EtaNeedle { hub },
        Powered(palette::PHOSPHOR_HOT.to_linear() * 1.6),
    ));
    cube(
        commands,
        skin.brass.clone(),
        Transform::from_translation(hub + Vec3::Z * 0.01).with_scale(Vec3::splat(0.035)),
    );
    // The bar: a row of lamps under the dial, filling port to starboard
    // with the leg sailed.
    #[allow(clippy::cast_precision_loss)] // a handful of lamps
    let pitch = DIAL / LAMPS as f32;
    for n in 0..LAMPS {
        #[allow(clippy::cast_precision_loss)] // a handful of lamps
        let x = (n as f32 + 0.5).mul_add(pitch, -DIAL * 0.5);
        let glass = materials.add(StandardMaterial {
            base_color: palette::GLASS,
            ..default()
        });
        let lamp = cube(
            commands,
            glass,
            Transform::from_translation(hub + Vec3::new(x, (-DIAL).mul_add(0.5, -0.09), 0.0))
                .with_scale(Vec3::new(pitch * 0.7, 0.05, 0.02)),
        );
        commands.entity(lamp).insert(EtaLamp(n));
    }
}

/// Read the leg onto the gauge: turn the needle, wake the arrival mark,
/// and light the bar.
fn read(
    shell: Res<crate::Shell>,
    mains: Res<Mains>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut needles: Query<(&EtaNeedle, &mut Transform)>,
    arrivals: Query<&MeshMaterial3d<StandardMaterial>, With<EtaArrival>>,
    lamps: Query<(&EtaLamp, &MeshMaterial3d<StandardMaterial>)>,
) {
    let left = remaining(shell.bridge.sim.ship());
    let spin = bearing(left);
    for (needle, mut at) in &mut needles {
        *at = Transform::from_translation(
            needle.hub + spin * Vec3::Y * (NEEDLE * 0.5) + Vec3::Z * 0.006,
        )
        .with_rotation(spin)
        .with_scale(Vec3::new(0.012, NEEDLE, 0.006));
    }
    let level = (1.0 - left)
        .powi(3)
        .mul_add(ARRIVAL_WAKE - ARRIVAL_REST, ARRIVAL_REST)
        * mains.level;
    for mark in &arrivals {
        if let Some(mut mat) = materials.get_mut(&mark.0) {
            mat.emissive = palette::AMBER.to_linear() * level;
        }
    }
    let on = lit(left);
    for (lamp, mat) in &lamps {
        if let Some(mut mat) = materials.get_mut(&mat.0) {
            glow::set_lamp(
                &mut mat,
                palette::PHOSPHOR,
                if lamp.0 < on { 0.5 * mains.level } else { 0.0 },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use space_trucking::sim::{Ship, ShipState};

    use super::*;

    /// **Every helm focus is taken from the chair.** The pilot sits to
    /// read the chart and leans to the lever; neither pose may stand
    /// anywhere a body could not put its head (`rig::pose_is_aboard`:
    /// over the bridge deck, at seated to standing height), and neither
    /// may ask the pilot to get up — the chart's eye is the seated eye
    /// itself, the lever's a lean from it. Each face looks at the chair,
    /// and the deck aft of the chair is open floor to stand on.
    ///
    /// The old chart table broke three of these at once: its fitted eye
    /// hung 2.4 m over the deck, above the table, and the only floor in
    /// front of its glass was a strip against the rail over the well.
    #[test]
    fn every_focus_is_taken_from_the_chair() {
        use crate::rig::{EYE_HEIGHT, Focus, REACH, focus_pose, pose_is_aboard};
        use space_trucking::sim::room::{Rooms, SHIP};
        let plan: Vec<_> = crate::room::Placed::of(&Rooms::new(), SHIP)
            .into_iter()
            .collect();
        let envelope = crate::room::Envelope::of(&plan);
        let eye = seated_eye();
        assert!(
            pose_is_aboard(&envelope, eye),
            "the seated eye {eye} is not over the bridge deck"
        );
        let faces = faces();
        for (station, face) in faces {
            let focus = Focus::of(station).expect("every helm face is focused");
            let (at, _) = focus_pose(focus, &faces, eye).expect("the helm owns its faces");
            assert!(
                pose_is_aboard(&envelope, at),
                "{focus:?} parks the eye at {at}, where no body could put its head"
            );
            assert!(
                at.distance(eye) < 0.9,
                "{focus:?} parks the eye at {at}: the pilot would have to leave the chair"
            );
            assert!(
                at.distance(face.center) < REACH,
                "{focus:?}'s face is out of arm's reach of its own pose"
            );
            let toward = (eye - face.center).normalize();
            assert!(
                face.normal().dot(toward) > 0.75,
                "{focus:?}'s face does not look at the chair"
            );
        }
        let (chart, _) = focus_pose(Focus::Tank, &faces, eye).expect("the chart");
        assert!(
            chart.distance(eye) < 0.1,
            "the chart is read from {chart}, not from the chair's eye {eye}"
        );
        // Standing room: a body stands behind the chair, a step aft.
        for aft in [0.6, 1.2, 1.8] {
            let stand = seat() + Vec3::new(0.0, EYE_HEIGHT, aft);
            assert!(
                envelope.holds(stand),
                "no deck to stand on {aft} m aft of the chair"
            );
        }
    }

    /// **The knob comes down its slot with the pull**: its track runs
    /// down the lever's face, the whole of it on the plate, and the knob
    /// stands at its top at rest.
    #[test]
    fn the_knob_rides_the_pull() {
        let face = lever_face();
        let (top, bottom) = (on_lever(0.0), on_lever(1.0));
        assert!(top.y > bottom.y + 0.05, "the pull does not run down");
        for at in [top, bottom] {
            let d = at - face.center;
            assert!(
                d.dot(face.normal()).abs() < 1e-4,
                "the track leaves the face"
            );
            for half in [face.half_u, face.half_v] {
                assert!(
                    KNOB.mul_add(0.5, d.dot(half.normalize()).abs()) < half.length(),
                    "the knob runs off the plate"
                );
            }
        }
    }

    fn ship(state: ShipState, selected: Option<u8>) -> Ship {
        let mut ship = *space_trucking::sim::Sim::new(1).ship();
        ship.state = state;
        ship.selected = selected;
        ship
    }

    /// **The gauge reads the leg**: full with a course armed at the
    /// dock, draining as the leg is sailed, empty moored with nothing
    /// charted — and the needle, the arrival mark and the bar agree.
    #[test]
    fn the_gauge_drains_with_the_leg() {
        let leg = |progress| ShipState::Traveling {
            from: 0,
            to: 1,
            progress,
            leg_ticks: 800,
        };
        let left = |state, selected| remaining(&ship(state, selected));
        assert!((left(ShipState::Docked(0), Some(1)) - 1.0).abs() < 1e-6);
        assert!(left(ShipState::Docked(0), None).abs() < 1e-6);
        assert!((left(leg(0), None) - 1.0).abs() < 1e-6);
        assert!((left(leg(200), None) - 0.75).abs() < 1e-6);
        assert!(left(leg(800), None).abs() < 1e-6);
        let mut was = (f32::INFINITY, 0);
        for progress in (0..=800).step_by(50) {
            let now = left(leg(progress), None);
            assert!(now <= was.0, "the leg ran backwards at {progress}");
            assert!(lit(now) >= was.1, "a lamp went out at {progress}");
            was = (now, lit(now));
        }
        assert_eq!((lit(1.0), lit(0.5), lit(0.0)), (0, LAMPS / 2, LAMPS));
        // The arrival mark is where the needle ends, and no pip shares it.
        let end = bearing(0.0) * Vec3::Y;
        for pip in PIPS {
            assert!((bearing(pip) * Vec3::Y).dot(end) < 0.999);
        }
    }

    // The hand never reaches the ring it is read against, and the ring
    // stays on the dial.
    // (The arrival mark is the longest mark, 0.045 along.)
    const _: () = assert!(NEEDLE < RING - 0.0225 && RING + 0.0225 < DIAL * 0.5);
}
