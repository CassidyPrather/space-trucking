//! **The helm**: the ship's navigation hardware, bolted to the bridge
//! (docs/SHIP.md, "No portable windows and no portable instruments").
//!
//! The chart and the launch lever stopped being cargo. The sim never
//! noticed: they were always two logical rects (`layout::MAP_PANEL`,
//! `layout::LAUNCH_LEVER`), and all that changed is what the cabin binds
//! them to — a CRT laid in the chart table and a lever on its pedestal,
//! here, rather than whichever piece of cargo carried them. The CRT's
//! paint is `crate::crt`'s, as it always was; the destination preview
//! hangs beside the chart, passive glass that reads without being
//! worked.

use bevy::prelude::*;

use space_trucking::sim::layout::{self, Rect};

use crate::rig::BAY_CELL;
use crate::surface::{SimSurface, Station};
use crate::{Phase, glow, palette};

/// The chart table's middle on the bridge deck, in the ship's frame.
fn table() -> Vec3 {
    let up = crate::room::metres(i64::from(space_trucking::sim::hosts::ship::STOREY));
    Vec3::new(0.0, up, -8.0 * BAY_CELL)
}

/// How far the chart glass leans back toward whoever stands aft of it.
const LEAN: f32 = 0.42;

/// The chart glass's width in metres; its height follows the map's own
/// aspect, so a POI is round on the glass.
const CHART_W: f32 = 1.5;

/// The launch lever's track, in metres across.
const LEVER_W: f32 = 0.5;

/// The lever's panel: a margin round `layout::LAUNCH_LEVER`, the same
/// region the gesture layer reads a pull in.
const LEVER_PANEL: Rect = Rect::new(
    layout::LAUNCH_LEVER.x - 20.0,
    layout::LAUNCH_LEVER.y - 20.0,
    layout::LAUNCH_LEVER.w + 40.0,
    layout::LAUNCH_LEVER.h + 40.0,
);

/// Marks the helm's own entities.
#[derive(Component)]
pub struct Helm;

pub struct HelmPlugin;

impl Plugin for HelmPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, spawn.in_set(Phase::View));
    }
}

/// A quad's two half-axes for a panel `w × h` leaning back by `lean`
/// radians from upright, facing +Z (aft).
fn panel(w: f32, h: f32, lean: f32) -> (Vec3, Vec3) {
    let down = Vec3::new(0.0, -lean.cos(), lean.sin());
    (Vec3::X * (w * 0.5), down * (h * 0.5))
}

/// Stand the helm up once the CRT's textures exist.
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
    let at = table();
    // The chart: CRT glass laid in the table, leaning toward the stern so
    // a body standing aft of the table reads it.
    let aspect = layout::MAP_PANEL.h / layout::MAP_PANEL.w;
    let (half_u, half_v) = panel(
        CHART_W,
        CHART_W * aspect,
        std::f32::consts::FRAC_PI_2 - LEAN,
    );
    let centre = at + Vec3::Y * 1.0;
    let chart = SimSurface {
        center: centre,
        half_u,
        half_v,
        rect: layout::MAP_PANEL,
        axes: None,
        deep: 0.0,
    };
    let rot = Quat::from_mat3(&Mat3::from_cols(
        half_u.normalize(),
        -half_v.normalize(),
        chart.normal(),
    ));
    let glass = crate::crt::tube_glass(&mut materials, &screens.map);
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(glass),
        Transform::from_translation(centre - chart.normal() * 0.01)
            .with_rotation(rot)
            .with_scale(Vec3::new(CHART_W, CHART_W * aspect, 0.02)),
        Helm,
    ));
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(skin.plate_shade.clone()),
        Transform::from_translation(centre - chart.normal() * 0.05)
            .with_rotation(rot)
            .with_scale(Vec3::new(
                CHART_W + 0.12,
                CHART_W.mul_add(aspect, 0.12),
                0.06,
            )),
        Helm,
    ));
    commands.spawn((Station::Map, chart, Helm));
    // The destination preview: passive glass over the chart's port end.
    let preview_at = centre + Vec3::new((-CHART_W).mul_add(0.5, -0.35), 0.35, -0.15);
    let preview = crate::crt::tube_glass(&mut materials, &screens.preview);
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(preview),
        Transform::from_translation(preview_at).with_scale(Vec3::new(0.5, 0.5, 0.02)),
        Helm,
    ));
    // The launch lever, on the chart's starboard hand.
    let lever_at = at + Vec3::new(CHART_W.mul_add(0.5, 0.5), 1.05, 0.1);
    let aspect = LEVER_PANEL.h / LEVER_PANEL.w;
    let (half_u, half_v) = panel(LEVER_W, LEVER_W * aspect, std::f32::consts::FRAC_PI_4);
    commands.spawn((
        Station::Lever,
        SimSurface {
            center: lever_at,
            half_u,
            half_v,
            rect: LEVER_PANEL,
            axes: None,
            deep: 0.0,
        },
        Helm,
    ));
    let rot = Quat::from_mat3(&Mat3::from_cols(
        half_u.normalize(),
        -half_v.normalize(),
        half_v.cross(half_u).normalize(),
    ));
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(skin.hazard.clone()),
        Transform::from_translation(lever_at - half_v.cross(half_u).normalize() * 0.02)
            .with_rotation(rot)
            .with_scale(Vec3::new(LEVER_W, LEVER_W * aspect, 0.03)),
        Helm,
    ));
    let knob = glow::phosphor(&mut materials, palette::AMBER, 1.5);
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(knob),
        Transform::from_translation(lever_at + half_v.cross(half_u).normalize() * 0.04)
            .with_rotation(rot)
            .with_scale(Vec3::new(0.08, 0.08, 0.08)),
        Helm,
    ));
}
