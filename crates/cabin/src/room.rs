//! The spaces, drawn (docs/SHIP.md).
//!
//! The sim hands over three slots — the ship, and whatever is docked at
//! either airlock — each described by a [`Net`]: charts with 3D frames,
//! paint, fixtures, walks. This module turns that data into a place you
//! can look at and walk around in, and it is the ONLY module that knows
//! where a space stands:
//!
//! - **The ship's frame is the world's.** One fine unit is a 256th of
//!   [`BAY_CELL`]; the ship's origin is the world's.
//! - **A docked space stands at its airlock.** It was authored with its
//!   mouth at its own origin and its depth running to −Z; the port
//!   airlock turns that depth to −X and the starboard to +X
//!   ([`frame`]).
//! - **A chart is its own surface.** Each chart binds its own lane rect
//!   onto its own quad, so `SimSurface` keeps making every ruling and the
//!   sim never learns it grew a third dimension.
//! - **Where a body may walk is derived too**: the floor charts and the
//!   walks are the ground, the wall charts are what it bumps into, and a
//!   step up or down further than a stair's is not a step ([`Envelope`]).
//!
//! The whitebox shell is derived from the charts as well — a slab behind
//! every one of them — so the shape the sim rules on and the shape you
//! see cannot drift. The look of each space (bought meshes, lights,
//! fixture hardware) lays over it from its own module.

use bevy::prelude::*;

use space_trucking::sim::layout;
use space_trucking::sim::room::{
    Chart, Dir, Host, Net, PORT, Plane, RoomId, Rooms, SHIP, STARBOARD, Tile, Verb,
};
use space_trucking::sim::{Cue, FINE, ShipState, Sim};

use crate::rig::{BAY_CELL, EYE_HEIGHT, Skin};
use crate::surface::{SimSurface, Station};
use crate::{Phase, Shell, glow, palette};

/// A body's half-width: how near a wall the eye may come.
pub const BODY: f32 = 0.24;

/// How far a step may rise or fall and still be a step, in metres.
pub const STEP: f32 = 0.45;

/// How thick the whitebox's plates are.
pub const WALL_T: f32 = 0.08;

/// How far a body reaches up, from its feet: what a wall must clear for
/// the body to pass under it.
pub const HEAD: f32 = 1.72;

/// How high a sill a body steps over without noticing.
const SHIN: f32 = 0.25;

/// A fixture's hardware stands this far proud of its chart.
const FIXTURE_PROUD: f32 = 0.06;

/// The seam cues' pulse length, seconds.
const SEAM_LEN: f32 = 0.6;

/// Metres per fine unit.
#[must_use]
pub fn metres(fine: i64) -> f32 {
    fine as f32 * BAY_CELL / f32::from(FINE)
}

/// Which slot a spawned entity belongs to. Everything this module builds
/// carries one, so a space that casts off takes its whole presentation
/// with it, and a chart hit can ask its own net whether the cell it
/// landed on is a cell.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InRoom {
    pub room: RoomId,
    pub net: &'static Net,
}

impl InRoom {
    /// Whether this space's net would let a piece berth on sheet cell
    /// `(x, y)` — the question the pointer asks before it believes a chart
    /// hit. Gutters are misses, and the ray carries on past them.
    #[must_use]
    pub fn berthable(self, x: u8, y: u8) -> bool {
        self.net.tile_of(x, y).is_some()
    }
}

/// A fixture's lamp, driven from the sim each frame.
#[derive(Component, Clone, Debug)]
pub struct FixtureLamp {
    pub room: RoomId,
    pub verb: Verb,
    pub mat: Handle<StandardMaterial>,
}

/// A fixture's moving part: it throws when worked, and a toggle stays
/// thrown while its bit is set.
#[derive(Component, Clone, Copy, Debug)]
pub struct FixtureThrow {
    pub room: RoomId,
    pub verb: Verb,
    pub rest: Vec3,
    pub travel: Vec3,
}

/// **Where slot `id`'s space stands in the world**: identity for the
/// ship; for a docked space, its mouth at the airlock and its depth
/// turned outboard.
#[must_use]
pub fn frame(id: RoomId) -> Transform {
    use space_trucking::sim::hosts::ship::{PORT_MOUTH, STARBOARD_MOUTH};
    let at = |p: [i32; 3]| {
        Vec3::new(
            metres(i64::from(p[0])),
            metres(i64::from(p[1])),
            metres(i64::from(p[2])),
        )
    };
    match id {
        // Depth (−Z) to −X: a quarter turn anticlockwise seen from above.
        PORT => Transform::from_translation(at(PORT_MOUTH))
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
        STARBOARD => Transform::from_translation(at(STARBOARD_MOUTH))
            .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
        _ => Transform::IDENTITY,
    }
}

/// A space-frame fine point, in the world.
#[must_use]
pub fn world(frame: &Transform, p: [i64; 3]) -> Vec3 {
    frame.transform_point(Vec3::new(metres(p[0]), metres(p[1]), metres(p[2])))
}

/// A unit axis of a space, in the world.
#[must_use]
pub fn axis(frame: &Transform, dir: Dir) -> Vec3 {
    let v = dir.vec();
    frame.rotation * Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

/// A chart's corners in the world: `(corner, u span, v span)` — the
/// sheet's `(0, 0)` corner, and the chart's whole width and height as
/// vectors.
#[must_use]
pub fn chart_frame(frame: &Transform, chart: &Chart) -> (Vec3, Vec3, Vec3) {
    let corner = world(
        frame,
        [
            i64::from(chart.origin[0]),
            i64::from(chart.origin[1]),
            i64::from(chart.origin[2]),
        ],
    );
    (
        corner,
        axis(frame, chart.u) * (f32::from(chart.w) * BAY_CELL),
        axis(frame, chart.v) * (f32::from(chart.h) * BAY_CELL),
    )
}

/// **Every chart of slot `id`'s net, as a surface** bound to its own lane
/// rect. The quad's normal points out of the space, which is the net's
/// handedness (`Station::chart_flipped`).
#[must_use]
pub fn charts(id: RoomId, net: &'static Net) -> Vec<(Station, SimSurface)> {
    let frame = frame(id);
    net.surfs()
        .map(|surf| {
            let chart = net.chart(surf.chart);
            let (x0, y0, w, h) = net.chart_rect(surf);
            let cell = layout::cell_rect(id, x0, y0);
            let rect = layout::Rect::new(
                cell.x,
                cell.y,
                f32::from(w) * layout::CELL,
                f32::from(h) * layout::CELL,
            );
            let (corner, u, v) = chart_frame(&frame, chart);
            (
                Station::Chart(surf),
                SimSurface {
                    center: corner + (u + v) * 0.5,
                    half_u: u * 0.5,
                    half_v: v * 0.5,
                    rect,
                    axes: None,
                    deep: 0.0,
                },
            )
        })
        .collect()
}

/// One placed space, as the presentation needs it.
#[derive(Clone, Debug)]
pub struct Placed {
    pub id: RoomId,
    /// Whose space this is — `None` for the ship.
    pub host: Option<Host>,
    pub net: &'static Net,
    pub frame: Transform,
    pub charts: Vec<(Station, SimSurface)>,
}

impl Placed {
    /// Place slot `id` of `rooms`, if anything is there.
    #[must_use]
    pub fn of(rooms: &Rooms, id: RoomId) -> Option<Self> {
        let net = rooms.net(id)?;
        Some(Self {
            id,
            host: rooms.host(id),
            net,
            frame: frame(id),
            charts: charts(id, net),
        })
    }

    /// **A host's scenery at slot `id`** ([`scenery`]): its frame and its
    /// look, with no charts, so nothing in it is ground, wall or tile.
    #[must_use]
    pub fn scenery(id: RoomId, host: Host) -> Self {
        Self {
            id,
            host: Some(host),
            net: &NO_SPACE,
            frame: frame(id),
            charts: Vec::new(),
        }
    }

    /// Whether this is scenery rather than a space: no charts at all.
    #[must_use]
    pub const fn is_scenery(&self) -> bool {
        self.net.charts.is_empty()
    }

    /// The box round every chart, in the world.
    #[must_use]
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for chart in self.net.charts {
            let (corner, u, v) = chart_frame(&self.frame, chart);
            for p in [corner, corner + u, corner + v, corner + u + v] {
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        (lo, hi)
    }
}

/// The whole ship and whatever is docked, as the presentation sees it,
/// rebuilt whenever what is docked changes.
#[derive(Resource, Default)]
pub struct Plan {
    pub rooms: Vec<Placed>,
    signature: Option<[Option<Host>; 2]>,
}

impl Plan {
    /// The placed space in slot `id`.
    #[must_use]
    pub fn get(&self, id: RoomId) -> Option<&Placed> {
        self.rooms.iter().find(|room| room.id == id)
    }
}

/// One patch of ground: a floor chart or a walk, in plan, with its height.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub room: RoomId,
    pub lo: Vec2,
    pub hi: Vec2,
    pub y0: f32,
    /// Where it is a ramp: the plan direction it rises along, and how
    /// high its far end is.
    pub ramp: Option<(Vec2, f32)>,
}

impl Ground {
    fn holds(&self, p: Vec2) -> bool {
        p.x >= self.lo.x && p.x <= self.hi.x && p.y >= self.lo.y && p.y <= self.hi.y
    }

    /// The floor height at `p`.
    #[must_use]
    pub fn height(&self, p: Vec2) -> f32 {
        let Some((dir, y1)) = self.ramp else {
            return self.y0;
        };
        // Along the rise, 0 at the low edge and 1 at the high one.
        let (start, run) = if dir.x.abs() > 0.5 {
            let start = if dir.x > 0.0 { self.lo.x } else { self.hi.x };
            (start, self.hi.x - self.lo.x)
        } else {
            let start = if dir.y > 0.0 { self.lo.y } else { self.hi.y };
            (start, self.hi.y - self.lo.y)
        };
        let along = if dir.x.abs() > 0.5 {
            (p.x - start) * dir.x.signum()
        } else {
            (p.y - start) * dir.y.signum()
        };
        let t = (along / run.max(1e-3)).clamp(0.0, 1.0);
        (y1 - self.y0).mul_add(t, self.y0)
    }
}

/// A wall, in plan: a segment the body may not come within [`BODY`] of,
/// between two heights.
#[derive(Clone, Copy, Debug)]
pub struct Blocker {
    pub a: Vec2,
    pub b: Vec2,
    pub y0: f32,
    pub y1: f32,
}

impl Blocker {
    fn distance(&self, p: Vec2) -> f32 {
        let ab = self.b - self.a;
        let t = ((p - self.a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        (self.a + ab * t).distance(p)
    }
}

/// **Where the body may stand**: ground to stand on, walls to bump into.
/// The hull, and the ship's own bolted-down furniture — cargo has no
/// body to bump.
#[derive(Resource, Default)]
pub struct Envelope {
    pub ground: Vec<Ground>,
    pub walls: Vec<Blocker>,
}

impl Envelope {
    /// Derive it from every placed space.
    #[must_use]
    pub fn of(rooms: &[Placed]) -> Self {
        let mut envelope = Self::default();
        for placed in rooms {
            for chart in placed.net.charts {
                let (corner, u, v) = chart_frame(&placed.frame, chart);
                match chart.plane {
                    Plane::Floor => {
                        let (a, b) = (corner, corner + u + v);
                        envelope.ground.push(Ground {
                            room: placed.id,
                            lo: a.xz().min(b.xz()),
                            hi: a.xz().max(b.xz()),
                            y0: corner.y,
                            ramp: None,
                        });
                    }
                    Plane::Wall => {
                        // The sheet's top edge is the wall's top; the
                        // bottom edge is a v away.
                        let bottom = corner + v;
                        envelope.walls.push(Blocker {
                            a: bottom.xz(),
                            b: (bottom + u).xz(),
                            y0: bottom.y,
                            y1: corner.y,
                        });
                    }
                    Plane::Ceiling => {}
                }
            }
            for walk in placed.net.walks {
                let lo = world(&placed.frame, walk.lo.map(i64::from));
                let hi = world(&placed.frame, walk.hi.map(i64::from));
                let ramp = walk.rise.map(|dir| {
                    let d = axis(&placed.frame, dir);
                    (d.xz().normalize_or_zero(), lo.y.max(hi.y))
                });
                envelope.ground.push(Ground {
                    room: placed.id,
                    lo: lo.xz().min(hi.xz()),
                    hi: lo.xz().max(hi.xz()),
                    y0: if ramp.is_some() { lo.y.min(hi.y) } else { lo.y },
                    ramp,
                });
            }
            // The ship's own furniture stands in the way too: the boiler,
            // the flight desk and its chair, the bunks and the lockers
            // (`crate::ship::solids`). Each is four walls round its plan,
            // as tall as it is, so the deck a body stands on decides
            // whether it is in the way, exactly as for the hull.
            if std::ptr::eq(placed.net, space_trucking::sim::hosts::ship()) {
                for &(lo, hi) in crate::ship::solids() {
                    let (lo, hi) = (
                        placed.frame.transform_point(lo),
                        placed.frame.transform_point(hi),
                    );
                    let (lo, hi) = (lo.min(hi), lo.max(hi));
                    let corners = [
                        Vec2::new(lo.x, lo.z),
                        Vec2::new(hi.x, lo.z),
                        Vec2::new(hi.x, hi.z),
                        Vec2::new(lo.x, hi.z),
                    ];
                    for (i, &a) in corners.iter().enumerate() {
                        envelope.walls.push(Blocker {
                            a,
                            b: corners[(i + 1) % 4],
                            y0: lo.y,
                            y1: hi.y,
                        });
                    }
                }
            }
        }
        envelope
    }

    /// **The ground under eye position `p`** nearest the height `feet`,
    /// within a step of it: the floor a body standing there would be on.
    #[must_use]
    pub fn ground_at(&self, p: Vec3, feet: f32) -> Option<(f32, Ground)> {
        self.ground
            .iter()
            .filter(|ground| ground.holds(p.xz()))
            .map(|ground| (ground.height(p.xz()), *ground))
            .filter(|(h, _)| (h - feet).abs() <= STEP)
            .min_by(|a, b| (a.0 - feet).abs().total_cmp(&(b.0 - feet).abs()))
    }

    /// Whether a body with its feet at `feet` may move from `from` to `to`
    /// without walking into a wall: no wall whose height it shares may be
    /// nearer than [`BODY`], unless the step takes it further from it.
    #[must_use]
    pub fn clear(&self, from: Vec3, to: Vec3, feet: f32) -> bool {
        self.walls.iter().all(|wall| {
            if wall.y1 <= feet + SHIN || wall.y0 >= feet + HEAD {
                return true;
            }
            let near = wall.distance(to.xz());
            near >= BODY || near >= wall.distance(from.xz())
        })
    }

    /// **One step of walking**: where the eye goes when the body at `from`
    /// tries for `want` (in plan), at standing height `stance` over its
    /// floor. Slides along a wall it would walk into.
    #[must_use]
    pub fn step(&self, from: Vec3, want: Vec3, stance: f32) -> Vec3 {
        let feet = from.y - stance;
        let try_to = |p: Vec3| {
            let (floor, _) = self.ground_at(p, feet)?;
            self.clear(from, p, floor)
                .then(|| Vec3::new(p.x, floor + stance, p.z))
        };
        try_to(want)
            .or_else(|| try_to(Vec3::new(want.x, from.y, from.z)))
            .or_else(|| try_to(Vec3::new(from.x, from.y, want.z)))
            .unwrap_or(from)
    }

    /// The nearest place to stand to `p`, at standing height `stance` —
    /// for the frame a space casts off from under the body.
    #[must_use]
    pub fn nearest(&self, p: Vec3, stance: f32) -> Vec3 {
        self.ground
            .iter()
            .map(|g| {
                let at = Vec2::new(p.x.clamp(g.lo.x, g.hi.x), p.z.clamp(g.lo.y, g.hi.y));
                Vec3::new(at.x, g.height(at) + stance, at.y)
            })
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
            .unwrap_or(p)
    }

    /// Which space the body standing with its eye at `p` is in: the slot
    /// of the ground under it.
    #[must_use]
    pub fn room_at(&self, p: Vec3) -> Option<RoomId> {
        self.ground_at(p, p.y - EYE_HEIGHT)
            .map(|(_, ground)| ground.room)
    }

    /// Whether an eye at `p` stands over some ground at a height in
    /// `heights` above it — the camera's law for a focus pose, which may
    /// sit or lean where a stance would stand (`rig::pose_is_aboard`).
    #[must_use]
    pub fn bears(&self, p: Vec3, heights: std::ops::RangeInclusive<f32>) -> bool {
        self.ground
            .iter()
            .filter(|ground| ground.holds(p.xz()))
            .any(|ground| heights.contains(&(p.y - ground.height(p.xz()))))
    }

    /// Whether the eye at `p` stands somewhere a body could.
    #[must_use]
    pub fn holds(&self, p: Vec3) -> bool {
        self.ground_at(p, p.y - EYE_HEIGHT).is_some()
    }
}

/// Which space the crew body occupies, derived from the camera each frame
/// and handed to the sim.
#[derive(Resource)]
pub struct Occupancy(pub RoomId);

impl Default for Occupancy {
    fn default() -> Self {
        Self(SHIP)
    }
}

/// The seam cues' latched clocks.
#[derive(Resource, Default)]
pub struct SeamFx {
    seam: f32,
    throw: f32,
}

/// **The named viewpoints** `--view` boots at: `(eye, yaw, pitch)`.
///
/// Every one is a place in some space, so it follows that space wherever
/// it stands. `hold` looks forward down the well; `bridge` aft over it;
/// `mezz` down from the port mezzanine; `furnace` at the hopper; `port`
/// and `starboard` at the airlocks; `stair` up the stair; `trade`,
/// `wreck`, `parlor`, `pump` stand in the mouth of whatever is docked
/// and look into it; `deep` stands at the back of it looking out.
#[must_use]
pub fn preset(rooms: &Rooms, name: &str) -> Option<(Vec3, f32, f32)> {
    let look = |from: Vec3, at: Vec3| {
        let d = at - from;
        (from, (-d.x).atan2(-d.z), d.y.atan2(d.xz().length()))
    };
    // A ship point in cells.
    let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * BAY_CELL;
    let up = metres(i64::from(space_trucking::sim::hosts::ship::STOREY));
    let eye = Vec3::Y * EYE_HEIGHT;
    let docked = |id: RoomId, depth: f32, back: bool| {
        rooms.host(id)?;
        let frame = frame(id);
        let mouth = frame.transform_point(eye + Vec3::Z * 0.3);
        let deep = frame.transform_point(eye + Vec3::NEG_Z * depth);
        Some(if back {
            look(deep, mouth)
        } else {
            look(mouth, deep - Vec3::Y * 0.6)
        })
    };
    match name {
        "hold" | "bay" => Some(look(c(0.0, 0.0, 5.0) + eye, c(0.0, 1.5, -10.0))),
        "bridge" => Some(look(
            c(-3.5, 0.0, -7.0) + eye + Vec3::Y * up,
            c(1.5, -0.5, -14.0) + Vec3::Y * up,
        )),
        // Walking up to the helm from the stair head: on the bridge deck
        // aft and to starboard of the pilot's chair, the chart, the lever
        // and the ETA gauge on the desk ahead in one frame.
        "helm" => Some(look(
            c(2.4, 0.0, -7.6) + eye + Vec3::Y * up,
            c(0.0, 1.6, -11.8) + Vec3::Y * up,
        )),
        "overlook" => Some(look(
            c(2.0, 0.0, -7.0) + eye + Vec3::Y * up,
            c(0.0, -4.0, 6.0),
        )),
        "mezz" => Some(look(
            c(-6.0, 0.0, 4.0) + eye + Vec3::Y * up,
            c(2.0, 0.0, -4.0),
        )),
        "furnace" => Some(look(c(0.0, 0.0, 7.0) + eye, c(0.0, 0.5, 12.0))),
        "port" => Some(look(c(-2.0, 0.0, 0.0) + eye, c(-10.0, 1.2, 0.0))),
        "starboard" => Some(look(c(2.0, 0.0, -4.0) + eye, c(10.0, 1.2, -4.0))),
        "stair" => Some(look(c(6.0, 0.0, 5.6) + eye, c(6.0, 6.0, -2.0))),
        "trade" => docked(PORT, 3.5, false),
        "deep" => docked(PORT, 3.5, true),
        "wreck" | "parlor" | "pump" => docked(STARBOARD, 2.5, false),
        _ => None,
    }
}

// ---- The plan, rebuilt from what is docked ----

/// Read what is docked and, when it changed, re-derive the plan and the
/// walk envelope. Runs before anything that reads either.
pub fn survey(shell: Res<Shell>, mut plan: ResMut<Plan>, mut envelope: ResMut<Envelope>) {
    let rooms = shell.bridge.sim.rooms();
    let view = scenery(&shell.bridge.sim);
    let at = |slot: RoomId| {
        rooms
            .host(slot)
            .or_else(|| view.filter(|&(id, _)| id == slot).map(|(_, host)| host))
    };
    let signature = Some([at(PORT), at(STARBOARD)]);
    if signature == plan.signature {
        return;
    }
    plan.signature = signature;
    plan.rooms = (0..space_trucking::sim::MAX_ROOMS as RoomId)
        .filter_map(|id| Placed::of(rooms, id))
        .chain(view.map(|(id, host)| Placed::scenery(id, host)))
        .collect();
    *envelope = Envelope::of(&plan.rooms);
}

/// **A place that brings no space, seen from the airlock.** Docked where
/// the host has no net (the comet: `Host::net` is `None`, so the sim
/// docks nothing and the airlock stands open), the host's look still
/// stands outside the slot its role docks at, so the open door looks
/// out on the place and not on nothing. Nothing in it is a chart: it is
/// scenery, seen and never walked into.
#[must_use]
pub fn scenery(sim: &Sim) -> Option<(RoomId, Host)> {
    let ShipState::Docked(poi) = sim.ship().state else {
        return None;
    };
    let host = Host::at(poi)?;
    if host.net().is_some() {
        return None;
    }
    let slot = Rooms::slot_for(host.role());
    sim.rooms().host(slot).is_none().then_some((slot, host))
}

/// The net of a place with no space: nothing to stand on, mark or touch.
static NO_SPACE: Net = Net::new(&[], &[], &[]);

/// What has been built, so a change rebuilds exactly once.
#[derive(Resource, Default)]
pub struct Built(Option<[Option<Host>; 2]>);

pub struct RoomsPlugin;

impl Plugin for RoomsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Plan>()
            .init_resource::<Envelope>()
            .init_resource::<Occupancy>()
            .init_resource::<SeamFx>()
            .init_resource::<Built>()
            .add_systems(
                Update,
                (survey, rebuild, occupy)
                    .chain()
                    .in_set(Phase::Input)
                    .before(crate::rig::steer),
            )
            .add_systems(Update, fixture_fx.in_set(Phase::View));
    }
}

/// Spawn what the plan says and despawn what it no longer says.
///
/// **Only the slots whose occupant changed are built again.** This used
/// to throw the whole world away whenever anything docked or cast off —
/// the ship's own walls, furniture, lamps, tiles and fittings with the
/// station's — and stand it all up again from nothing. Nothing about the
/// ship depends on what is alongside ([`Placed::of`] reads its own slot
/// and no other), so every arrival, every departure and every event that
/// came alongside or was shut off mid-leg rebuilt a ship that had not
/// changed, in front of the crew standing in it: a bought scene lands a
/// frame after its root (`crate::prop`'s `dress` runs in `PostUpdate`,
/// past the frame's scene spawn), so for that frame every bought wall and
/// prop aboard was simply missing, and for the next every window's kit
/// glass and every hidden door leaf stood drawn until the systems that
/// hide them had looked again. The ship is built once, at boot; an
/// airlock's space is built when what is at it changes, and only it.
#[allow(clippy::too_many_arguments)]
pub fn rebuild(
    mut commands: Commands,
    plan: Res<Plan>,
    skin: Option<Res<Skin>>,
    mut built: ResMut<Built>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    standing: Query<(Entity, &InRoom)>,
) {
    let Some(skin) = skin else {
        return;
    };
    if built.0 == plan.signature {
        return;
    }
    let stale = stale_slots(built.0, plan.signature);
    built.0 = plan.signature;
    for (entity, tag) in &standing {
        if stale(tag.room) {
            commands.entity(entity).despawn();
        }
    }
    for placed in plan.rooms.iter().filter(|placed| stale(placed.id)) {
        let tag = InRoom {
            room: placed.id,
            net: placed.net,
        };
        for (station, surface) in &placed.charts {
            commands.spawn((*station, *surface, tag));
        }
        let look = crate::look::of(placed.host);
        if !look.hides_shell {
            shell(&mut commands, &skin, placed, tag);
        }
        tiles(&mut commands, &skin, &mut materials, placed, tag);
        fixtures(&mut commands, &skin, &mut materials, placed, tag);
        // The furnace's firebox and beacon, on the ship's hopper.
        crate::airlock::fittings(
            &mut commands,
            &skin.cube,
            &mut meshes,
            &mut materials,
            &skin,
            placed,
            tag,
        );
        crate::look::spawn(&mut commands, &mut materials, &skin, look, placed, tag);
    }
}

/// **Which slots a change of plan builds again**, from what was built
/// (`was`) and what the plan now says (`now`), each the occupants of the
/// port and starboard airlocks: every slot on the first build, and after
/// it only an airlock whose occupant is not the one it had. The ship's
/// own slot is built once.
fn stale_slots(
    was: Option<[Option<Host>; 2]>,
    now: Option<[Option<Host>; 2]>,
) -> impl Fn(RoomId) -> bool {
    move |id| match (was, now) {
        (Some(was), Some(now)) => match id {
            PORT => was[0] != now[0],
            STARBOARD => was[1] != now[1],
            _ => false,
        },
        _ => true,
    }
}

/// **The whitebox shell**: a plate behind every chart, standing proud of
/// its back face, so the space is exactly as big as its charts say.
fn shell(commands: &mut Commands, skin: &Skin, placed: &Placed, tag: InRoom) {
    for chart in placed.net.charts {
        let (corner, u, v) = chart_frame(&placed.frame, chart);
        let inward = u.cross(v).normalize();
        let centre = corner + (u + v) * 0.5 - inward * (WALL_T * 0.5);
        let rot = Quat::from_mat3(&Mat3::from_cols(u.normalize(), v.normalize(), inward));
        let coat = match chart.plane {
            Plane::Floor => skin.desk.clone(),
            Plane::Wall => skin.hull.clone(),
            Plane::Ceiling => skin.plate_shade.clone(),
        };
        commands.spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(coat),
            Transform::from_translation(centre)
                .with_rotation(rot)
                .with_scale(Vec3::new(u.length(), v.length(), WALL_T)),
            tag,
        ));
    }
}

/// The colour a tile class is painted, if it is painted at all.
///
/// **A fixture's footing is not painted.** `Fixture` paint is the floor
/// a host keeps for its own furniture (a desk, a chair, a counter), so
/// that no cargo berths inside it; the furniture standing there is what
/// the eye sees, and nothing else should be. It was painted once, a
/// socket-black slab a hair proud of the deck, and the helm's footing
/// put a black mat round the pilot's chair and under the flight desk,
/// hard-edged a hand's width past both, the darkest thing on the bridge.
/// Every host reserves floor under its furniture now (its footing,
/// derived from its props by `crate::footing`), and each would have
/// laid one more. A fixture's own hardware (`fixtures`) draws itself.
const fn tile_coat(tile: Tile) -> Option<Color> {
    match tile {
        Tile::Plain | Tile::Staging | Tile::Fixture => None,
        Tile::Offer => Some(palette::TRIM_GIVE),
        Tile::Stock => Some(palette::TRIM_SHELF),
        Tile::Consume => Some(palette::EMBER),
    }
}

/// A decal's strokes, each an offset from the rect's middle and an
/// extent, in metres along the chart's two axes.
type Strokes = Vec<(Vec2, Vec2)>;

/// **Chalk**: four strokes round a rect of `size`.
fn chalk(size: Vec2) -> Strokes {
    let t = 0.05;
    vec![
        (Vec2::new(0.0, (size.y - t) * 0.5), Vec2::new(size.x, t)),
        (Vec2::new(0.0, -(size.y - t) * 0.5), Vec2::new(size.x, t)),
        (Vec2::new((size.x - t) * 0.5, 0.0), Vec2::new(t, size.y)),
        (Vec2::new(-(size.x - t) * 0.5, 0.0), Vec2::new(t, size.y)),
    ]
}

/// **Stencil**: a bold bracket at each corner of a rect of `size`, and
/// a thin dash along each edge in every cell between them — a loading
/// mark, not a slab.
fn stencil(size: Vec2) -> Strokes {
    const BOLD: f32 = 0.09;
    const THIN: f32 = 0.05;
    const DASH: f32 = 0.3;
    let arm = (size.min_element() * 0.4).min(BAY_CELL * 0.6);
    let half = size * 0.5;
    // How far in from the middle a stroke `w` wide lies flush with an
    // edge `h` out.
    let flush = |h: f32, w: f32| (-0.5f32).mul_add(w, h);
    let mut out = Strokes::new();
    for sx in [-1.0_f32, 1.0] {
        for sy in [-1.0_f32, 1.0] {
            // The bracket's two arms, meeting in the corner.
            out.push((
                Vec2::new(sx * flush(half.x, arm), sy * flush(half.y, BOLD)),
                Vec2::new(arm, BOLD),
            ));
            out.push((
                Vec2::new(sx * flush(half.x, BOLD), sy * flush(half.y, arm)),
                Vec2::new(BOLD, arm),
            ));
        }
    }
    // The dashes: one per cell along each edge, clear of the brackets.
    let dashes = |length: f32| -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cells = (length / BAY_CELL).round() as u32;
        let clear = flush(length * 0.5, 2.0f32.mul_add(arm, DASH));
        (0..cells)
            .map(|i| (i as f32 + 0.5).mul_add(BAY_CELL, -length * 0.5))
            .filter(|at| at.abs() < clear)
            .collect()
    };
    for at in dashes(size.x) {
        for sy in [-1.0_f32, 1.0] {
            out.push((
                Vec2::new(at, sy * flush(half.y, THIN)),
                Vec2::new(DASH, THIN),
            ));
        }
    }
    for at in dashes(size.y) {
        for sx in [-1.0_f32, 1.0] {
            out.push((
                Vec2::new(sx * flush(half.x, THIN), at),
                Vec2::new(THIN, DASH),
            ));
        }
    }
    out
}

/// **The tile paint**: every painted rect of every chart, a decal a hair
/// proud of it. Offer is a chalk outline, Stock a stencilled loading
/// mark, Consume the furnace's hazard.
fn tiles(
    commands: &mut Commands,
    skin: &Skin,
    materials: &mut Assets<StandardMaterial>,
    placed: &Placed,
    tag: InRoom,
) {
    for chart in placed.net.charts {
        let (corner, u, v) = chart_frame(&placed.frame, chart);
        let (uh, vh) = (u.normalize(), v.normalize());
        let inward = u.cross(v).normalize();
        let rot = Quat::from_mat3(&Mat3::from_cols(uh, vh, inward));
        let mut rects: Vec<(space_trucking::sim::room::Rect, Tile)> = Vec::new();
        if tile_coat(chart.base).is_some() {
            rects.push((
                space_trucking::sim::room::Rect::new(0, 0, chart.w, chart.h),
                chart.base,
            ));
        }
        rects.extend(chart.paint.iter().map(|p| (p.at, p.tile)));
        for (at, tile) in rects {
            let Some(color) = tile_coat(tile) else {
                continue;
            };
            let mid = corner
                + uh * (f32::from(at.w).mul_add(0.5, f32::from(at.x)) * BAY_CELL)
                + vh * (f32::from(at.h).mul_add(0.5, f32::from(at.y)) * BAY_CELL)
                + inward * 0.025;
            let size = Vec2::new(f32::from(at.w), f32::from(at.h)) * BAY_CELL;
            let material = match tile {
                Tile::Consume => skin.hazard.clone(),
                // Thin strokes keep a faint glow, so the shelf's mark
                // survives a dim corner of rock or stall.
                Tile::Stock => glow::etched(materials, color),
                _ => glow::enamel(materials, color),
            };
            let strokes = match tile {
                // Chalk: four strokes round the rect.
                Tile::Offer => chalk(size),
                // Stencil: corner brackets and a dashed edge, so the
                // shelf reads as "goods go here" over rock or stall
                // without a slab of paint over it.
                Tile::Stock => stencil(size),
                // A filled panel: the hopper's hazard, a fixture's socket.
                _ => vec![(Vec2::ZERO, size * 0.96)],
            };
            for (off, extent) in strokes {
                commands.spawn((
                    Mesh3d(skin.cube.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(mid + uh * off.x + vh * off.y)
                        .with_rotation(rot)
                        .with_scale(extent.extend(0.006)),
                    tag,
                ));
            }
        }
    }
}

/// **Where fixture `fixture` of `placed` stands**: the middle of its rect
/// on its chart, the chart's inward normal, and its rect's two half
/// extents in the world.
#[must_use]
pub fn fixture_site(
    placed: &Placed,
    fixture: space_trucking::sim::room::Fixture,
) -> (Vec3, Vec3, Vec3, Vec3) {
    let chart = placed.net.chart(fixture.chart);
    let (corner, u, v) = chart_frame(&placed.frame, chart);
    let (uh, vh) = (u.normalize(), v.normalize());
    let at = fixture.at;
    let mid = corner
        + uh * (f32::from(at.w).mul_add(0.5, f32::from(at.x)) * BAY_CELL)
        + vh * (f32::from(at.h).mul_add(0.5, f32::from(at.y)) * BAY_CELL);
    (
        mid,
        u.cross(v).normalize(),
        uh * (f32::from(at.w) * BAY_CELL * 0.5),
        vh * (f32::from(at.h) * BAY_CELL * 0.5),
    )
}

/// **Fixture `fixture`'s pick face**: its rect on its chart, standing
/// proud of the chart, bound to the fixture's own cells.
#[must_use]
pub fn fixture_face(placed: &Placed, fixture: space_trucking::sim::room::Fixture) -> SimSurface {
    let (mid, inward, hu, hv) = fixture_site(placed, fixture);
    let (x0, y0) = placed.net.fixture_cell(fixture);
    let cell = layout::cell_rect(placed.id, x0, y0);
    SimSurface {
        center: mid + inward * FIXTURE_PROUD,
        half_u: hu,
        half_v: hv,
        rect: layout::Rect::new(
            cell.x,
            cell.y,
            f32::from(fixture.at.w) * layout::CELL,
            f32::from(fixture.at.h) * layout::CELL,
        ),
        axes: None,
        deep: 0.0,
    }
}

/// **The default fixture hardware**: a plate set into the chart, a knob
/// that throws, and a lamp that reads the sim. A host's look may hide it
/// (`look::Look::hides_fixtures`) and draw its own over the same rect;
/// either way the pick face is the fixture's own body, standing proud of
/// the chart, so the aim meets the hardware the player is looking at.
fn fixtures(
    commands: &mut Commands,
    skin: &Skin,
    materials: &mut Assets<StandardMaterial>,
    placed: &Placed,
    tag: InRoom,
) {
    let look = crate::look::of(placed.host);
    for fixture in placed.net.fixtures {
        let (mid, inward, hu, hv) = fixture_site(placed, *fixture);
        let rot = Quat::from_mat3(&Mat3::from_cols(hu.normalize(), hv.normalize(), inward));
        let size = Vec2::new(hu.length(), hv.length()) * 2.0;
        // The pick face, always: bound to the fixture's own cells.
        commands.spawn((Station::Fixture, fixture_face(placed, *fixture), tag));
        if look.hides_fixtures {
            continue;
        }
        let hue = match fixture.verb {
            Verb::Handshake => palette::LAMP_OK,
            Verb::Latch => palette::AMBER,
            Verb::Toggle(_) => palette::PHOSPHOR,
            Verb::Press(_) => palette::EERIE,
        };
        commands.spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(skin.brass.clone()),
            Transform::from_translation(mid + inward * 0.015)
                .with_rotation(rot)
                .with_scale((size * 0.8).extend(0.03)),
            tag,
        ));
        let rest = mid + inward * 0.05;
        commands.spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(skin.socket.clone()),
            Transform::from_translation(rest)
                .with_rotation(rot)
                .with_scale((size * 0.35).extend(0.06)),
            FixtureThrow {
                room: placed.id,
                verb: fixture.verb,
                rest,
                travel: -inward * 0.04,
            },
            tag,
        ));
        let lamp = glow::phosphor(materials, hue, 0.0);
        commands.spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(lamp.clone()),
            Transform::from_translation(mid + inward * 0.04 - hv * 0.7)
                .with_rotation(rot)
                .with_scale(Vec3::new(size.x * 0.5, size.y * 0.1, 0.02)),
            FixtureLamp {
                room: placed.id,
                verb: fixture.verb,
                mat: lamp,
            },
            tag,
        ));
    }
}

// ---- The body, and the cues ----

/// Which space the eye stands in, fed to the sim. A body whose space cast
/// off falls back to the ship, which is the only space that cannot leave.
pub fn occupy(
    plan: Res<Plan>,
    envelope: Res<Envelope>,
    camera: Single<&Transform, With<crate::rig::CabinCamera>>,
    mut occupancy: ResMut<Occupancy>,
) {
    if let Some(room) = envelope.room_at(camera.translation) {
        occupancy.0 = room;
    } else if plan.get(occupancy.0).is_none() {
        occupancy.0 = SHIP;
    }
}

/// The fixtures' feedback: each lamp reads the sim (a handshake lit while
/// there is something to commit, a toggle lit while thrown, a latch
/// breathing while there is anything to cast off), and a worked fixture's
/// knob throws.
fn fixture_fx(
    time: Res<Time>,
    shell: Res<Shell>,
    mains: Res<crate::fx::Mains>,
    mut fx: ResMut<SeamFx>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    lamps: Query<&FixtureLamp>,
    mut throws: Query<(&FixtureThrow, &mut Transform)>,
) {
    let dt = time.delta_secs();
    fx.seam = (fx.seam - dt).max(0.0);
    fx.throw = (fx.throw - dt).max(0.0);
    let sim = &shell.bridge.sim;
    for cue in sim.cues() {
        match cue {
            Cue::Attached | Cue::Parted => fx.seam = SEAM_LEN,
            Cue::Accept { .. }
            | Cue::Refuse
            | Cue::GasBoost
            | Cue::CasinoWin
            | Cue::CasinoLoss
            | Cue::Press { .. }
            | Cue::Switch { .. } => fx.throw = SEAM_LEN * 0.5,
            _ => {}
        }
    }
    let t = crate::glow::seconds(&time);
    for lamp in &lamps {
        let Some(mut mat) = materials.get_mut(&lamp.mat) else {
            continue;
        };
        let (hue, level) = match lamp.verb {
            Verb::Handshake => (
                palette::LAMP_OK,
                if sim.handshake_ready(lamp.room) {
                    glow::breathe(t, 1.8, 0.0).mul_add(0.25, 0.6)
                } else {
                    0.08
                },
            ),
            Verb::Toggle(bit) => (
                palette::PHOSPHOR,
                if sim.switch(lamp.room, bit) { 0.9 } else { 0.1 },
            ),
            Verb::Press(_) => (palette::EERIE, fx.throw.mul_add(2.0, 0.2)),
            Verb::Latch => (
                palette::AMBER,
                if sim.rooms().host(STARBOARD).is_some() {
                    glow::breathe(t, 2.0, 0.0).mul_add(0.2, 0.5)
                } else {
                    0.05
                },
            ),
        };
        // The ship's own fixtures run on its power and die in the
        // blackout (`fx::Mains`); a room alongside keeps its own.
        let power = if sim.rooms().riding(lamp.room) {
            mains.level
        } else {
            1.0
        };
        glow::set_lamp(&mut mat, hue, level * power);
    }
    for (throw, mut transform) in &mut throws {
        let held = matches!(throw.verb, Verb::Toggle(bit) if sim.switch(throw.room, bit));
        let press = if held {
            1.0
        } else {
            (fx.throw / (SEAM_LEN * 0.5)).clamp(0.0, 1.0)
        };
        transform.translation = throw.rest + throw.travel * press;
    }
}

// ---- The composed offer, lit ----

/// **Which pieces the standing tells light, and in which of their two
/// forms** — `true` for the dashed form a mark wears. The sim's own
/// answers, read: what is detained, what is composed, what is marked.
pub fn lit_footprints(sim: &Sim) -> Vec<(u32, bool)> {
    let mut lit: Vec<(u32, bool)> = sim
        .detained_cargo()
        .into_iter()
        .map(|id| (id, false))
        .collect();
    for id in sim.composed() {
        if !lit.contains(&(id, false)) {
            lit.push((id, false));
        }
    }
    lit.extend(sim.marks().iter().map(|&id| (id, true)));
    lit
}

#[cfg(test)]
mod tests {
    use super::*;
    use space_trucking::sim::hosts;

    /// **A dock builds the airlock it docks at, and nothing else.** The
    /// first plan builds every slot; after it the ship is never built
    /// again, and an airlock only when what stands at it changes — a
    /// market coming alongside, an event shut off, a cast-off.
    #[test]
    fn a_dock_rebuilds_only_the_airlock_it_docks_at() {
        let guild = Some([Some(Host::Guild), None]);
        let first = stale_slots(None, guild);
        assert!([SHIP, PORT, STARBOARD].into_iter().all(first));
        let met = Some([Some(Host::Guild), Some(Host::Wreck)]);
        let came = stale_slots(guild, met);
        assert_eq!(
            [SHIP, PORT, STARBOARD].map(came),
            [false, false, true],
            "an event alongside rebuilt more than its airlock"
        );
        let cast_off = stale_slots(met, Some([None, None]));
        assert_eq!([SHIP, PORT, STARBOARD].map(cast_off), [false, true, true]);
        let swapped = stale_slots(guild, Some([Some(Host::Venus), None]));
        assert_eq!([SHIP, PORT, STARBOARD].map(swapped), [false, true, false]);
    }

    /// Every chart's quad lands where its net says, and its normal points
    /// out of the space (the net's handedness).
    #[test]
    fn a_chart_is_its_own_quad() {
        let net = hosts::ship();
        for (station, surface) in charts(SHIP, net) {
            let Station::Chart(surf) = station else {
                panic!("only charts")
            };
            let chart = net.chart(surf.chart);
            let n = chart.normal();
            let inward = Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32);
            assert!(surface.normal().dot(inward) < -0.99, "{surf:?}");
        }
    }

    /// The body can walk from the hold, up the stair, onto the bridge —
    /// and cannot walk through the furnace bulkhead beside its door.
    #[test]
    fn the_ship_is_walkable_and_walled() {
        let rooms = Rooms::new();
        let plan: Vec<Placed> = (0..3).filter_map(|id| Placed::of(&rooms, id)).collect();
        let envelope = Envelope::of(&plan);
        let c = |x: f32, z: f32| Vec3::new(x * BAY_CELL, EYE_HEIGHT, z * BAY_CELL);
        assert!(envelope.holds(c(0.0, 0.0)));
        // Climb the stair, a small step at a time.
        let mut eye = c(6.0, 5.8);
        for _ in 0..400 {
            eye = envelope.step(eye, eye + Vec3::NEG_Z * 0.02, EYE_HEIGHT);
        }
        let up = metres(i64::from(hosts::ship::STOREY));
        assert!((eye.y - (up + EYE_HEIGHT)).abs() < 0.05, "got to {eye}");
        // The bulkhead beside the furnace door holds.
        let mut eye = c(-3.0, 4.0);
        for _ in 0..400 {
            eye = envelope.step(eye, eye + Vec3::Z * 0.02, EYE_HEIGHT);
        }
        assert!(
            eye.z < 6.0 * BAY_CELL,
            "walked through the bulkhead to {eye}"
        );
        // And the door lets you through.
        let mut eye = c(0.0, 4.0);
        for _ in 0..400 {
            eye = envelope.step(eye, eye + Vec3::Z * 0.02, EYE_HEIGHT);
        }
        assert!(eye.z > 7.0 * BAY_CELL, "stopped at the door at {eye}");
    }
}
