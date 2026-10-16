//! **A space's look**: what the presentation lays over the derived
//! whitebox (docs/SHIP.md, "The host contract"; docs/HOSTS.md).
//!
//! The net says where the charts, the paint and the fixtures are; a look
//! says what the place looks like — the meshes it stands in, the light it
//! burns, what its switches do when they are thrown. Each host owns its
//! look in its own module under `crate::poi`, and the ship's is
//! `crate::ship`. Everything here is in the space's OWN frame, in metres:
//! for a host, its mouth is the origin and its depth runs to −Z.

use bevy::prelude::*;

use space_trucking::sim::Cue;
use space_trucking::sim::room::{Host, PORT, RoomId, STARBOARD};

use crate::prop::Prop;
use crate::rig::{Dimmable, Skin};
use crate::room::{InRoom, Placed, Plan};
use crate::{Phase, Shell};

/// One light a space burns, in its own frame.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: Vec3,
    pub color: Color,
    pub lumens: f32,
    pub range: f32,
}

impl Lamp {
    #[must_use]
    pub const fn new(at: Vec3, color: Color, lumens: f32, range: f32) -> Self {
        Self {
            at,
            color,
            lumens,
            range,
        }
    }
}

/// **What one toggle does to the look**: bit `bit` of the space's switch
/// word (`Verb::Toggle(bit)`). While it is thrown the `on` props stand and
/// the `lamps` burn; while it is not, the `off` props stand.
#[derive(Clone, Copy, Debug)]
pub struct Switch {
    pub bit: u8,
    pub on: &'static [Prop],
    pub off: &'static [Prop],
    pub lamps: &'static [Lamp],
}

/// **What one press does to the look** (`Verb::Press(n)`): the lamp
/// flares and dies away over `secs`, and the `kick` props jolt by
/// `travel` and settle back.
#[derive(Clone, Copy, Debug)]
pub struct Flash {
    pub n: u8,
    pub lamp: Option<Lamp>,
    pub kick: &'static [Prop],
    pub travel: Vec3,
    pub secs: f32,
}

/// **A window**: a hole in the space with the sky behind it (the
/// exterior, rendered through the glass by `crate::viewport`). `at` is
/// the middle of the glass, `w × h` its size in metres, and `facing` the
/// way it looks — into the space, where the crew stands.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub at: Vec3,
    pub w: f32,
    pub h: f32,
    pub facing: Vec3,
}

/// **The holes in the kit's window walls**: per asset, the middle of its
/// opening in the mesh's own frame (metres along the wall from its left
/// foot, and up off the deck) and the size of the pane that fills it.
///
/// Read off the converted files' glass nodes, then grown a few
/// centimetres all round: the pane hangs on the wall's centre plane,
/// inside the plating's own thickness, so whatever overhangs the hole is
/// hidden by the wall itself and the opening's chamfers and reveals are
/// filled to the edge. The pack's own glass is not drawn
/// ([`crate::prop`] hides it) — a flat opaque slab of tint in front of the
/// sky would be a picture of glass. The pane is the glass.
const OPENINGS: [(&str, Vec2, Vec2); 4] = [
    // The horror pack's octagon: the bridge's.
    (
        "sm_bld_wall_window_02",
        Vec2::new(1.25, 1.326),
        Vec2::new(2.32, 1.36),
    ),
    // The horror pack's wide rectangle.
    (
        "sm_bld_wall_window_01",
        Vec2::new(1.25, 1.326),
        Vec2::new(2.26, 1.34),
    ),
    // The Generic kit's narrow rectangle: a porthole, near enough.
    (
        "sm_bld_base_wall_window_01",
        Vec2::new(1.25, 1.326),
        Vec2::new(1.22, 1.34),
    ),
    // The Generic kit's half-height strip.
    (
        "sm_bld_base_wall_window_half_01",
        Vec2::new(1.25, 0.793),
        Vec2::new(2.32, 1.36),
    ),
];

/// The opening of a kit window wall, `(middle, size)` in its own frame;
/// `None` for anything that is not one.
#[must_use]
pub fn opening(asset: &str) -> Option<(Vec2, Vec2)> {
    OPENINGS
        .iter()
        .find(|(id, ..)| *id == asset)
        .map(|&(_, mid, size)| (mid, size))
}

impl Window {
    /// **The pane that fills a placed window wall's opening**, looking
    /// out of the wall's inner face (the kit's −Z, which is the side
    /// [`crate::ship`]'s fabric turns toward the crew). `None` for a prop
    /// that is not a window wall.
    #[must_use]
    pub fn in_wall(prop: &Prop) -> Option<Self> {
        let (mid, size) = opening(prop.asset)?;
        let pose = prop.transform();
        Some(Self {
            at: pose.transform_point(mid.extend(0.0)),
            w: size.x * prop.scale,
            h: size.y * prop.scale,
            facing: pose.rotation * Vec3::NEG_Z,
        })
    }

    /// **Where this pane's glass hangs in the world**, for a space whose
    /// frame is `frame`: a unit cube (the skin's) scaled to the pane and
    /// a centimetre thick, its local +Z turned to `facing` and its +Y as
    /// near upright as that allows, so the cube's front face is the glass
    /// the crew looks at.
    ///
    /// One function because two readers depend on it agreeing to the
    /// last bit: [`spawn`] hangs the glass with it, and the exterior's
    /// own check (`crate::viewport`'s tests) stands every pane of every
    /// space exactly here and asks whether the stars behind it hold
    /// still. The frame is built orthonormal from `facing` rather than
    /// assuming it is level. A pane looking straight up (Jupiter's well
    /// floor) has no "across" from `Y × facing` at all, and the frame
    /// that used to be built from that zero column was not a rotation:
    /// it hung the glass tilted forty degrees and shrunk. Such a pane
    /// runs across along +X instead and its +Y toward −Z.
    #[must_use]
    pub fn pose(&self, frame: &Transform) -> Transform {
        let facing = (frame.rotation * self.facing).normalize();
        let across = Vec3::Y.cross(facing).normalize_or(Vec3::X);
        let up = facing.cross(across);
        Transform::from_translation(frame.transform_point(self.at))
            .with_rotation(Quat::from_mat3(&Mat3::from_cols(across, up, facing)))
            .with_scale(Vec3::new(self.w, self.h, 0.01))
    }
}

/// A space's whole look.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Whether the look's own meshes are the space's fabric, so the
    /// derived whitebox shell is not drawn. The charts, tiles and
    /// fixtures are drawn either way.
    pub hides_shell: bool,
    /// Whether the look draws its own fixture hardware over the
    /// fixtures' rects. Their pick faces are spawned either way.
    pub hides_fixtures: bool,
    pub lamps: &'static [Lamp],
    /// Meshes placed by asset id (`crate::prop`), in the space's frame.
    pub props: &'static [Prop],
    pub switches: &'static [Switch],
    pub flashes: &'static [Flash],
    pub windows: &'static [Window],
}

impl Look {
    /// **Every pane this look stands**: one in the opening of each kit
    /// window wall among its props ([`Window::in_wall`]), and each of its
    /// declared [`Look::windows`] that is not already one of those.
    ///
    /// A window wall glazes itself, so a look that hangs one need not
    /// measure the hole. A declared pane bolted into the same opening is
    /// taken as saying which way the crew stands (its `facing`), and the
    /// opening's own measure wins for where the glass is and how big.
    #[must_use]
    pub fn panes(&self) -> Vec<Window> {
        let mut out: Vec<Window> = Vec::new();
        let mut claimed = vec![false; self.windows.len()];
        for prop in self.props {
            let Some(mut pane) = Window::in_wall(prop) else {
                continue;
            };
            let near = self.windows.iter().position(|declared| {
                (declared.at - pane.at).length() < 0.6
                    && declared.facing.normalize().dot(pane.facing).abs() > 0.99
            });
            if let Some(i) = near {
                claimed[i] = true;
                pane.facing *= self.windows[i].facing.dot(pane.facing).signum();
            }
            out.push(pane);
        }
        out.extend(
            self.windows
                .iter()
                .zip(claimed)
                .filter(|(_, claimed)| !claimed)
                .map(|(pane, _)| *pane),
        );
        out
    }
}

/// **The look of a space**: the ship's for `None`, the host's own
/// otherwise.
#[must_use]
pub fn of(host: Option<Host>) -> &'static Look {
    host.map_or_else(crate::ship::look, crate::poi::look)
}

/// A part that stands only while a toggle is (or is not) thrown.
#[derive(Component, Clone, Copy, Debug)]
struct Switched {
    room: RoomId,
    bit: u8,
    on: bool,
}

/// A lamp that burns only while a toggle is thrown.
#[derive(Component, Clone, Copy, Debug)]
struct SwitchedLamp {
    room: RoomId,
    bit: u8,
    lumens: f32,
}

/// A part or lamp a press jolts.
#[derive(Component, Clone, Copy, Debug)]
struct Flashed {
    room: RoomId,
    n: u8,
    lumens: f32,
    rest: Vec3,
    travel: Vec3,
    secs: f32,
}

/// How long ago each space's presses last fired: `(room, n) → seconds`.
#[derive(Resource, Default)]
struct Presses(Vec<((RoomId, u8), f32)>);

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Presses>()
            .add_systems(Update, (react, open_airlocks).in_set(Phase::View));
    }
}

/// **A look's lamp as Bevy draws it**, at `intensity`, into `placed`'s
/// frame. The ship's lamps are cargo, and sized there; a host's is held
/// to its own side of the mouth, cut or aimed, whichever keeps more of
/// its light at `work` (`crate::doorlight`).
fn light(
    commands: &mut Commands,
    lamp: &Lamp,
    intensity: f32,
    placed: &Placed,
    work: &[Vec3],
    with: impl Bundle + Clone,
) {
    let at = Transform::from_translation(placed.frame.transform_point(lamp.at));
    let fit = if placed.host.is_some() {
        crate::doorlight::fit(lamp, work)
    } else {
        crate::doorlight::all_round(lamp)
    };
    match fit.aim {
        None => {
            commands.spawn((
                PointLight {
                    color: lamp.color,
                    intensity,
                    range: fit.range,
                    shadow_maps_enabled: false,
                    ..default()
                },
                at,
                with,
            ));
        }
        Some(aim) => {
            // Its two halves: the lamp's own light into the host, and
            // behind the rim the same light cut at the sill.
            for (aim, range) in [(aim, fit.range), (-aim, fit.back)] {
                commands.spawn((
                    SpotLight {
                        color: lamp.color,
                        intensity,
                        range,
                        outer_angle: crate::doorlight::SPOT_OUTER,
                        inner_angle: crate::doorlight::SPOT_INNER,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    at.looking_to(placed.frame.rotation * aim, Vec3::Y),
                    with.clone(),
                ));
            }
        }
    }
}

/// Where the crew works in `placed`, if it is a host
/// (`doorlight::places`): what its lamps are fitted to keep lit.
fn at_work(placed: &Placed) -> Vec<Vec3> {
    if placed.host.is_none() {
        return Vec::new();
    }
    crate::doorlight::places(placed.net)
        .into_iter()
        .map(|(_, p)| p)
        .collect()
}

/// Spawn a look's lamps, props, switches and flashes into `placed`'s
/// frame.
#[allow(clippy::too_many_lines)] // one look, laid out in the order it stands
pub fn spawn(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    skin: &Skin,
    look: &Look,
    placed: &Placed,
    tag: InRoom,
) {
    let room = placed.id;
    let work = at_work(placed);
    for window in &look.panes() {
        commands.spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(crate::viewport::pane_glass(materials)),
            window.pose(&placed.frame),
            crate::viewport::SkyPane,
            tag,
        ));
    }
    for lamp in look.lamps {
        light(
            commands,
            lamp,
            lamp.lumens,
            placed,
            &work,
            (
                Dimmable {
                    intensity: lamp.lumens,
                },
                tag,
            ),
        );
    }
    let anchor = commands
        .spawn((placed.frame, Visibility::default(), tag))
        .id();
    if placed.host.is_none() {
        // The ship's own dressing — the flight desk's buttons, the
        // reactor bank's lamps, the radio's dial — runs on its power and
        // dies in the blackout (`fx::wire`).
        commands.entity(anchor).insert(crate::fx::Wired);
    }
    crate::prop::spawn_props(commands, anchor, look.props);
    for switch in look.switches {
        for (props, on) in [(switch.on, true), (switch.off, false)] {
            let group = commands
                .spawn((
                    Transform::IDENTITY,
                    if on {
                        Visibility::Hidden
                    } else {
                        Visibility::Inherited
                    },
                    Switched {
                        room,
                        bit: switch.bit,
                        on,
                    },
                    ChildOf(anchor),
                ))
                .id();
            crate::prop::spawn_props(commands, group, props);
        }
        for lamp in switch.lamps {
            light(
                commands,
                lamp,
                0.0,
                placed,
                &work,
                (
                    Dimmable { intensity: 0.0 },
                    SwitchedLamp {
                        room,
                        bit: switch.bit,
                        lumens: lamp.lumens,
                    },
                    tag,
                ),
            );
        }
    }
    for flash in look.flashes {
        let marker = Flashed {
            room,
            n: flash.n,
            lumens: flash.lamp.map_or(0.0, |lamp| lamp.lumens),
            rest: Vec3::ZERO,
            travel: flash.travel,
            secs: flash.secs.max(0.05),
        };
        if let Some(lamp) = flash.lamp {
            light(
                commands,
                &lamp,
                0.0,
                placed,
                &work,
                (Dimmable { intensity: 0.0 }, marker, tag),
            );
        }
        let group = commands
            .spawn((
                Transform::IDENTITY,
                Visibility::Inherited,
                marker,
                ChildOf(anchor),
            ))
            .id();
        crate::prop::spawn_props(commands, group, flash.kick);
    }
}

/// **The ship's airlock leaf**, by its node name in the kit's scene
/// (`sm_bld_airlock_01`): the door is a child object shut over a real
/// opening in the frame.
const AIRLOCK_LEAF: &str = "SM_Bld_Airlock_01_Door_01";

/// **An airlock with something at it stands open.** While a slot holds a
/// space or a place's scenery (`room::Plan`), the leaf of the airlock on
/// that flank is hidden, so the door you walk through is a door you can
/// see through — onto the room alongside, or the comet's cut face. With
/// nothing there it is drawn shut over the void. Port is the hull's −x
/// flank, starboard its +x.
#[allow(clippy::needless_pass_by_value)] // a system: its arguments are its queries
fn open_airlocks(plan: Res<Plan>, mut leaves: Query<(&Name, &GlobalTransform, &mut Visibility)>) {
    for (name, at, mut visibility) in &mut leaves {
        if name.as_str() != AIRLOCK_LEAF {
            continue;
        }
        let slot = if at.translation().x < 0.0 {
            PORT
        } else {
            STARBOARD
        };
        let want = if plan.get(slot).is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *visibility != want {
            *visibility = want;
        }
    }
}

/// Drive every look's switches and flashes from the sim.
#[allow(clippy::needless_pass_by_value)] // a system: its arguments are its queries
fn react(
    time: Res<Time>,
    shell: Res<Shell>,
    mut presses: ResMut<Presses>,
    mut parts: Query<(&Switched, &mut Visibility)>,
    mut lamps: Query<(&SwitchedLamp, &mut Dimmable), Without<Flashed>>,
    mut flashes: Query<(&Flashed, Option<&mut Dimmable>, &mut Transform), Without<SwitchedLamp>>,
) {
    let sim = &shell.bridge.sim;
    let dt = time.delta_secs();
    for age in &mut presses.0 {
        age.1 += dt;
    }
    for cue in sim.cues() {
        if let Cue::Press { room, n } = *cue {
            presses.0.retain(|(key, _)| *key != (room, n));
            presses.0.push(((room, n), 0.0));
        }
    }
    for (part, mut visibility) in &mut parts {
        let thrown = sim.switch(part.room, part.bit);
        *visibility = if thrown == part.on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (lamp, mut dim) in &mut lamps {
        dim.intensity = if sim.switch(lamp.room, lamp.bit) {
            lamp.lumens
        } else {
            0.0
        };
    }
    for (flash, dim, mut transform) in &mut flashes {
        let level = presses
            .0
            .iter()
            .find(|(key, _)| *key == (flash.room, flash.n))
            .map_or(0.0, |(_, age)| (1.0 - age / flash.secs).max(0.0));
        if let Some(mut dim) = dim {
            dim.intensity = flash.lumens * level;
        } else {
            transform.translation = flash.rest + flash.travel * level;
        }
    }
}

#[cfg(test)]
mod tests {
    use space_trucking::sim::hosts::HOSTS;

    use super::*;

    /// Every look aboard and docked, by name.
    fn looks() -> Vec<(String, &'static Look)> {
        std::iter::once(("ship".to_owned(), of(None)))
            .chain(
                HOSTS
                    .iter()
                    .map(|&host| (format!("{host:?}"), of(Some(host)))),
            )
            .collect()
    }

    /// **Every window wall has exactly one pane, filling its hole.** The
    /// kit's own glass is hidden (`crate::prop`), so a window wall with no
    /// pane in it would be a hole onto nothing, and two panes in one hole
    /// would fight for the same depth.
    #[test]
    fn every_window_wall_is_glazed_once() {
        let mut wrong = Vec::new();
        for (name, look) in looks() {
            let panes = look.panes();
            for (i, a) in panes.iter().enumerate() {
                for b in &panes[i + 1..] {
                    if (a.at - b.at).length() < 0.3 {
                        wrong.push(format!("{name}: two panes at {:?}", a.at));
                    }
                }
            }
            for prop in look.props {
                let Some(want) = Window::in_wall(prop) else {
                    continue;
                };
                let filled = panes.iter().any(|pane| {
                    pane.at.distance(want.at) < 1e-3 && pane.w >= want.w && pane.h >= want.h
                });
                if !filled {
                    wrong.push(format!("{name}: {} at {:?}", prop.asset, prop.at));
                }
            }
        }
        assert!(wrong.is_empty(), "glazing:\n{}", wrong.join("\n"));
    }

    /// **The ship has a view from every part of it**: glass on both decks,
    /// looking out of all four sides of the hull.
    #[test]
    fn the_ship_looks_out_every_way() {
        let panes = of(None).panes();
        for deck in [false, true] {
            for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                assert!(
                    panes
                        .iter()
                        .any(|pane| (pane.at.y > 3.0) == deck && pane.facing.dot(way) > 0.99),
                    "no pane on the {} deck looking {way:?}",
                    if deck { "upper" } else { "lower" }
                );
            }
        }
    }
}
