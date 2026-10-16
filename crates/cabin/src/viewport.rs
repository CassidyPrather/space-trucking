//! The cabin's front window, and what is actually on the other side of it.
//!
//! This module used to *paint* the void: a software canvas of hashed
//! stars, a berth disc, a growing destination, streak dashes. It looked
//! the same from every angle, because it was a picture hung in a frame —
//! and a picture is exactly what a window is not. What lives here now is
//! a **real exterior**, in world space, seen through a **real aperture**.
//!
//! Four ideas carry it:
//!
//! - **The void is a place, not a texture.** Stars, the destination, the
//!   berth alongside, the company that calls, and the ship's own hull all
//!   stand in world coordinates on their own render layer
//!   ([`VOID_LAYER`]). Nothing about them knows a window exists.
//! - **The window is a hole, and a hole has a frustum.** [`aim_skies`]
//!   reads the glass quad's live pose — the piece rig's, wherever the
//!   crew rehung it — and builds the eye's **off-axis** projection
//!   through it ([`Aperture`]): apex at the eye, near plane cut on the
//!   aperture. Move your head and the frustum shears; the same pane
//!   frames different space. Look at it from the side and you see what is
//!   out there in *that* direction. That is not a parallax effect, it is
//!   the projection actually being right.
//! - **A hull has as many windows as its walls have holes, and one wall is
//!   one sky.** Panes on the same plane share ONE
//!   render: the sky is drawn once through the rectangle that bounds
//!   them all, and each pane reads its own rectangle back out of it
//!   ([`Sky`], [`sub_uv`]). That is not an approximation. Two co-planar
//!   apertures from one eye differ only by which sub-rectangle of the
//!   same near plane they cut, so the bigger render CONTAINS the smaller
//!   one exactly, and the remap between them is affine — which is what a
//!   material's `uv_transform` is. Eight windows on a wall cost one pass
//!   over the exterior, not eight ([`MAX_SKIES`] bounds the whole thing).
//! - **The ship's outside is the lattice's outside.** Every attached
//!   room's shell ([`hull_outside`]) is grown from the very `room::Plan`
//!   pose its interior is built from, so the trade room you walked out of
//!   is bolted to your hull exactly where you left it. The treatment is
//!   deliberately plain and the same for every space — a dark plate
//!   wrapped round its charts and the dressing that hugs them, ribs and
//!   storey belts, its real windows lit, running lights at the corners
//!   ([`shell_of`]) — because the per-POI design agents dress it later
//!   ([`outfit`], [`dress`]).
//!
//! The sim stays the authority for all of it: `ShipState` decides which
//! world is ahead and which astern, `is_warp`/`stoked` set the stream,
//! `encounter`/`parade` bring the company, `Cue::Jump`
//! floods the glass, and `light`/`omen` lean on the starlight itself. The
//! only clocks kept here are the ones the sim refuses to own
//! ([`SkyClock`]), and they freeze wholesale while the world is paused.
//!
//! No pane, no aperture, no camera, no view: a hull with no glass is solid.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::camera::primitives::{Frustum, Sphere as Bounds};
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{CameraProjection, Hdr, RenderTarget, SubCameraView};
use bevy::image::ImageSampler;
use bevy::math::{Affine2, Vec3A};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::transform::TransformSystems;

use space_trucking::sim::{
    COMET, Cue, EncounterKind, GUILD, PoiId, SATURN, ShipState, Sim, WANDERER, WARP_FACTOR,
    splitmix,
};

use crate::palette;
use crate::rig::CabinCamera;
use crate::room::Plan;
use crate::{Phase, Shell};

// ------------------------------------------------------------------ layer --

/// The void's own render layer. Space and the ship's outside are drawn
/// only by the porthole camera; the cabin camera never sees them, so the
/// hull stays solid from inside and no exterior lamp can leak through a
/// wall. One number, and it is the whole isolation story.
pub const VOID_LAYER: usize = 1;

/// The layer as a component, spelled once.
const fn outside() -> RenderLayers {
    RenderLayers::layer(VOID_LAYER)
}

// ------------------------------------------------------------------- tune --

/// Render-side seeds; cosmetic only, never the sim's.
const STAR_SEED: u64 = 0x0BE7_57A6;
const STREAM_SEED: u64 = 0xD057_0001;
const METEOR_SEED: u64 = 0x3E7E_0C0C;

/// Where the deep field hangs, metres. Far enough that walking the cabin
/// moves it not at all — stars are meant to sit at infinity — and inside
/// the porthole's far plane with room to spare.
const STAR_SHELL: f32 = 900.0;

/// How many stars each tint bucket carries, and how many buckets there
/// are. The buckets are what let the field stay "glint-white with the odd
/// faraway POI tint" on a handful of draw calls: one mesh apiece.
const STAR_PER_BUCKET: u64 = 1_000;
const STAR_BUCKETS: u64 = 6;

/// A star's half-size on the shell, metres, for the two size classes the
/// hash sorts them into. At [`STAR_SHELL`] these read as one and two
/// texels of the porthole's own crunch.
const STAR_SMALL: f32 = 2.2;
const STAR_BIG: f32 = 4.0;

/// How hard a star burns, and how hard a stream fleck does. Emissive
/// multipliers on near-black bodies, the same family every lamp aboard
/// belongs to — bloom supplies the halo.
const STAR_GLOW: f32 = 3.2;
const FLECK_GLOW: f32 = 1.4;

/// How fast the deep field turns, radians per second: ambient drift,
/// alive even docked, calm enough to watch with coffee.
const DRIFT: f32 = 0.0032;

/// The stream: near-field flecks the ship actually passes. Count, the
/// radius band they ride in (clear of the widest hull), how far fore and
/// aft the band runs, and how many metres of travel one odometer unit
/// buys.
const STREAM_COUNT: u64 = 150;
const STREAM_NEAR: f32 = 5.0;
const STREAM_FAR: f32 = 34.0;
const STREAM_SPAN: f32 = 110.0;
const STREAM_GAIN: f32 = 26.0;

/// A stream fleck's resting body, metres, and how far one unit of
/// smoothed speed stretches it. At 16× warp the flecks draw honest comet
/// tails; at cruise they are dashes.
const FLECK: f32 = 0.06;
const FLECK_LONG: f32 = 0.30;
const STREAK: f32 = 1.6;

/// Seconds for the smoothed speed to close most of a gap (feedback fast).
const SPEED_EASE: f32 = 0.22;

/// Stream-speed multiplier while the burner is stoked. The sim makes two
/// ticks of way per tick of fire — at cruise and under warp alike — so
/// the void doubles its streaks honestly rather than by vibes.
const STOKED_FACTOR: f32 = 2.0;

/// The idle crawl the stream keeps while parked, in speed units. Space is
/// never quite still, and a dead-still window reads as a broken one.
const IDLE_DRIFT: f32 = 0.05;

/// Where the ship's own middle is, in world units, and how far its nose
/// reaches. Every body outside is placed in this frame: the destination
/// grows off the bow (world −Z, the cabin's front wall), the origin
/// shrinks astern (+Z), the berth hangs off the port flank. Which is why
/// a window rehung on another wall shows a different sky — the sky was
/// never centred on the window.
const SHIP_MID: Vec3 = Vec3::new(0.0, 1.2, 0.2);

/// How far off the ship the three world slots stand, metres.
const AHEAD_AT: Vec3 = Vec3::new(-34.0, 0.0, -260.0);
const ASTERN_AT: Vec3 = Vec3::new(34.0, -12.0, 240.0);
const BERTH_AT: Vec3 = Vec3::new(-140.0, -34.0, -168.0);

/// The destination's radius at the handoff and at arrival, metres —
/// cubed in, so the middle of a long haul stays honestly empty and the
/// world then arrives all at once.
const DEST_R0: f32 = 1.2;
const DEST_R1: f32 = 62.0;

/// The origin's radius as it is cast off, metres; it squares away.
const HOME_R: f32 = 52.0;

/// The berth world's radius, metres — a flank of sky while docked.
const BERTH_R: f32 = 68.0;

/// Leg fraction where the view stops looking back and starts looking
/// ahead. Below it the origin shrinks astern; above it the destination
/// grows. Long hauls should feel long.
const HANDOFF: f32 = 0.15;

/// The jump seen from inside: the aperture floods violet and fades
/// squared.
const JUMP_LEN: f32 = 0.45;

/// The dock's own structure, metres: how far off the port flank the mast
/// stands, how tall it is, and how long its arms reach back toward the
/// hull. Near-field on purpose — this is where a docked crew's parallax
/// actually comes from.
const MAST_AT: Vec3 = Vec3::new(-7.4, -1.4, -3.2);
const MAST_H: f32 = 9.0;
const MAST_ARM: f32 = 3.4;

/// A shell's dressing, metres: how far the plate stands outside the
/// charts it wraps, how thick its ribs and belts are, a running light's
/// radius, and the module and storey its ribs and ports are spaced on.
const HULL_MARGIN: f32 = 0.45;
/// How far past its charts a space's dressing may stand and still be
/// wrapped in its hull, metres.
const DRESS_REACH: f32 = 4.0;
const RIB: f32 = 0.12;
const RUNNING_R: f32 = 0.16;
const MODULE_M: f32 = 2.5;
const STOREY_M: f32 = 3.0;

/// The plate's self-glow, as a multiple of its own colour: enough that a
/// face turned from the starlight is a dark shape against the stars, not
/// a hole in them.
const HULL_GLOW: f32 = 1.6;

/// The porthole's near plane stands this far INBOARD of the glass,
/// metres. The aperture the sky is seen through is the hole in the hull,
/// not the pane sitting proud of it — and a neighbour bolted flush to
/// that wall has its plate inside the hull's own thickness. Cut at the
/// pane and a mated room would be behind the near plane, which is a room
/// you cannot see because it is too close, which is nonsense.
const HULL_REACH: f32 = 0.5;

/// Texels per world metre of aperture. The porthole is crunched exactly
/// like everything else (`docs/ART_DIRECTION_3D.md`) — this is the CRT's
/// "pick a density and stick to it" discipline, chosen so the void reads
/// about as chunky as the room around it from a pace back.
const PANE_DENSITY: f32 = 176.0;

/// Texel bounds per axis: never a smear, never a second render budget.
/// The ceiling is the graceful degradation the whole pass leans on — a
/// sky wider than `PANE_MAX / PANE_DENSITY` metres crunches coarser
/// rather than costing more, which is what stops a wall of glass from
/// quietly becoming the frame budget.
const PANE_MIN: u32 = 32;
const PANE_MAX: u32 = 256;

/// **The hard bound on the whole exterior pass**: how many skies the
/// cabin will draw in one frame, whatever the crew has hung.
///
/// A sky is one render of the outside through one aperture. Panes on the
/// same plane share one ([`Grouping::Wall`]), so this is a count of
/// *walls with glass in them that the eye can actually see*, not of
/// windows — a room has four walls, and a crew would have to be looking
/// at eight window-bearing planes at once to reach it. Beyond it, the
/// remaining panes go dark: honest black glass, never a stale sky or
/// somebody else's. The cameras and their targets are allocated ONCE at
/// boot and reused, so hanging a ninth window allocates nothing at all.
pub const MAX_SKIES: usize = 8;

/// How far apart two panes' planes may drift and still count as one
/// wall, in millimetres of normal and of offset. Rigs bolted to the same
/// chart land on the same plane to the last bit; the tolerance is for
/// float noise, not for architecture.
const PLANE_GRAIN: f32 = 1000.0;

/// The porthole's far plane, metres — past the deep field.
const VOID_FAR: f32 = 4000.0;

/// The emissive multiplier the pane's glass wears. The window is not a
/// tube: no scanlines, no phosphor ramp, and the glass keeps a real
/// specular finish so the crew's own lamps glint off it.
const PANE_GLOW: f32 = 1.0;

/// Starlight: the one light the void owns, and the omen leans on it.
const STARLIGHT: f32 = 22_000.0;

// ------------------------------------------------------------- the plumbing --

/// The pool of exterior renders, allocated once at boot and reused
/// forever. Crate-visible because the transit window is CARGO: a piece
/// rig asks whether the void is available at all, and the glass it hangs
/// is dressed from here every frame ([`aim_skies`]).
///
/// `sizes` is each target's live texel count, tracked so a rehung window
/// re-cuts its sky to the new aperture instead of stretching the old one.
#[derive(Resource)]
pub struct Skies {
    images: [Handle<Image>; MAX_SKIES],
    sizes: [UVec2; MAX_SKIES],
    /// The wall each sky served last frame, which it keeps serving while
    /// that wall is still in sight ([`deal`]).
    served: [Option<Wall>; MAX_SKIES],
    /// The jump's violet, shared by every flood in the pool: one flash,
    /// however many windows it comes through.
    flood: Handle<StandardMaterial>,
    /// How many skies the last frame actually drew — the number the
    /// stress test reads, and the number that must not track pane count.
    lit: usize,
}

impl Skies {
    /// How many skies were drawn last frame.
    #[must_use]
    pub const fn lit(&self) -> usize {
        self.lit
    }
}

/// How panes are gathered into skies. Dev tooling in one respect only:
/// [`Grouping::Pane`] exists so the shipped law can be MEASURED against
/// the thing it replaced, on the same code path, in the same frame loop.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grouping {
    /// **The law.** One sky per wall plane: every co-planar pane reads
    /// its own rectangle out of one render of the outside.
    #[default]
    Wall,
    /// One sky per pane, which is what the first exterior pass did — a
    /// camera and a target apiece. Kept reachable (`--grouping pane`)
    /// because "it scales" is a claim, and a claim wants a control.
    Pane,
}

/// A window's own glass quad. The skies aim through whatever wears this,
/// so hitting the tag is the whole contract between the hull and the
/// view. Nothing wears it while the hull's windows are uncut.
#[derive(Component)]
pub struct SkyPane;

/// One of the pooled cameras that draws the void, and which slot of
/// [`Skies`] it paints.
#[derive(Component, Clone, Copy)]
struct Sky(usize);

/// The flood quad, parented to a sky camera and sized to its near plane.
#[derive(Component)]
struct Flood;

/// The deep field's shell — pinned to the eye every frame, because stars
/// do not parallax for a walk across a freighter.
#[derive(Component)]
struct Deep;

/// One near-field fleck of the stream: its lane around the ship's axis
/// and its resting station along it.
#[derive(Component)]
struct Fleck {
    lane: Vec3,
    along: f32,
}

/// Which world slot a body rig is standing in.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    /// Alongside, while docked.
    Berth,
    /// Growing off the bow.
    Ahead,
    /// Shrinking astern.
    Astern,
}

/// A world rig: the POI it was built for, so a changed leg rebuilds it.
#[derive(Component)]
struct World {
    slot: Slot,
    poi: PoiId,
}

/// The dock's structure alongside, shown only while docked.
#[derive(Component)]
struct Mast;

/// Whatever is calling this leg, as real bodies rather than silhouettes.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Caller {
    Whale,
    /// One of three meteor lanes.
    Meteor(u8),
    /// One of five in the Grand Parade.
    Parade(u8),
}

/// The void's own starlight, dimmed and violet-cast by the omen exactly
/// as the cabin's lamps are.
#[derive(Component)]
struct Starlight;

/// Everything the ship's outside spawned last rebuild, so a graph change
/// retires exactly what it replaces.
#[derive(Component)]
struct Outside;

/// One room's hull — the plate and what is set into its faces — with
/// the box it encloses.
///
/// The plate is double-sided (a neighbour bolted flush to your wall has
/// its shell inside your own hull's thickness, and a single-sided box
/// seen from inside is a room that vanished) — which means the shell of
/// the room you are STANDING IN is a closed box around the eye, and a
/// closed box around the eye is a blindfold. [`mind_the_hull`] drops
/// exactly that one plate each frame, with the ribs and lit ports set
/// into it (they would otherwise stand across your own windows). Its
/// running lights stay: your own hull's corners are a thing you should
/// see out your own window.
#[derive(Component, Clone, Copy)]
struct Plate {
    lo: Vec3,
    hi: Vec3,
}

impl Plate {
    /// Whether the eye is inside this plate.
    fn holds(self, p: Vec3) -> bool {
        p.cmpge(self.lo).all() && p.cmple(self.hi).all()
    }
}

/// The three-slot world query, named so the signature stays readable.
type WorldQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static World,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<Deep>, Without<Fleck>),
>;

/// Whatever is calling this leg, posed each frame.
type CallerQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Caller,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<Deep>, Without<Fleck>, Without<World>, Without<Mast>),
>;

/// The pooled sky cameras: which slot each paints, its aperture, and its
/// pose.
type SkyQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Sky,
        &'static mut Camera,
        &'static mut Projection,
        &'static mut Transform,
    ),
    (Without<Flood>, Without<CabinCamera>),
>;

/// The flood quads riding each sky's near plane, tagged with the slot
/// they belong to.
type FloodQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Sky,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    With<Flood>,
>;

/// The crew's own eye: its pose this frame, and the lens it sees through.
type EyeQuery<'w, 's> =
    Query<'w, 's, (&'static Transform, &'static Projection), (With<CabinCamera>, Without<Sky>)>;

/// Every pane standing this frame: its live pose and the glass material
/// the sky is dressed onto.
type GlassQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Ref<'static, GlobalTransform>,
        &'static MeshMaterial3d<StandardMaterial>,
    ),
    With<SkyPane>,
>;

/// Motion clocks the sim refuses to own: a held phase clock, a streaming
/// odometer, the smoothed stream speed, and the jump-flood timer. Frozen
/// wholesale while paused — a paused world should look paused.
///
/// The two that only ever grow are kept in `f64`: the game is left running
/// for days, and an `f32` odometer forty hours into a haul steps the
/// streaks by a third more or less each frame — the stream visibly
/// stutters — while an `f32` phase clock stops advancing altogether a few
/// days in. The odometer is folded at the stream's own period
/// ([`STREAM_SPAN`] over [`STREAM_GAIN`]), where the fold is invisible.
#[derive(Resource, Default)]
struct SkyClock {
    t: f64,
    run: f64,
    speed: f32,
    jump: f32,
}

impl SkyClock {
    /// Latch cues, then advance every phase — unless the world is paused,
    /// in which case only the latch happens and all motion holds.
    fn update(&mut self, dt: f32, sim: &Sim) {
        if sim.cues().iter().any(|cue| matches!(cue, Cue::Jump)) {
            self.jump = JUMP_LEN;
        }
        if sim.is_paused() {
            return;
        }
        self.jump = (self.jump - dt).max(0.0);
        let target = match sim.ship().state {
            ShipState::Traveling { .. } => {
                let base = if sim.is_warp() { WARP_FACTOR } else { 1.0 };
                if sim.stoked() {
                    base * STOKED_FACTOR
                } else {
                    base
                }
            }
            ShipState::Docked(_) => 0.0,
        };
        let ease = 1.0 - (-dt / SPEED_EASE).exp();
        self.speed = (target - self.speed).mul_add(ease, self.speed);
        self.t += f64::from(dt);
        self.run = (f64::from(dt * (self.speed + IDLE_DRIFT)) + self.run)
            % f64::from(STREAM_SPAN / STREAM_GAIN);
    }

    /// Normalized jump heat.
    fn heat(&self) -> f32 {
        self.jump / JUMP_LEN
    }
}

/// The viewport plugin: build the void once, keep it honest every frame,
/// and aim the porthole through the glass after the transforms settle.
pub struct ViewportPlugin;

impl Plugin for ViewportPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkyClock>()
            .init_resource::<Grouping>()
            .add_systems(PostStartup, spawn_void)
            .add_systems(
                Update,
                // The hull is minded in the frame it is grown: a dock
                // grows the outside again (`hull_outside`), and its new
                // plates stood drawn — the one round the eye included —
                // until `mind_the_hull` next looked, so on the frame of
                // every arrival and cast-off every window aboard looked
                // out at the inside of the ship's own plate and went flat
                // grey. Chained, the plates are spawned before the hiding
                // runs.
                ((hull_outside, mind_the_hull).chain(), drive_void).in_set(Phase::View),
            )
            // **The skies are aimed before the frame's transforms are
            // propagated**, so a sky camera renders from the pose it was
            // given this frame, with the frustum that pose has. The aim
            // used to wait for the propagation instead, to read the eye's
            // settled world pose and frustum, and what it wrote then only
            // reached a camera's world pose (and its culling) the frame
            // after: whenever the pool was dealt out again — a wall of
            // glass coming into view as the crew turned their head, a
            // station's windows arriving at a dock — a sky rendered one
            // frame looking where its last wall had been, through the
            // aperture and onto the glass of its new one, and the window
            // showed somebody else's piece of sky, or black, for a frame.
            // The eye is read off its own `Transform` instead, which the
            // rig has already written (`rig::pose`; it has no parent), and
            // its frustum worked out here from its projection. The glass
            // is bolted to the hull and does not move, so its world pose
            // from the propagation before is its pose now.
            .add_systems(
                PostUpdate,
                aim_skies
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(TransformSystems::Propagate),
            );
    }
}

/// The window's glass, hung DARK: a near-black pane with a real specular
/// finish and no sky on it at all. [`aim_skies`] dresses it every frame —
/// which sky it reads and which rectangle of that sky is its own is a
/// fact about where the crew last hung it, so the rig cannot know it and
/// does not try. Deliberately NOT `crt::tube_glass`: that is a tube
/// showing a rendering, and this is a hole showing space.
///
/// Unlit is also the honest resting state. A pane nobody is looking at,
/// a pane past [`MAX_SKIES`], and a pane facing away all read exactly
/// like this, because in each case the truthful answer is "no view".
#[must_use]
pub fn pane_glass(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: palette::GLASS,
        emissive: LinearRgba::BLACK,
        // Low roughness on purpose: the painted gleam that used to be
        // drawn into the canvas is a real reflection now, and the crew's
        // own lamps make it.
        perceptual_roughness: 0.22,
        metallic: 0.0,
        ..default()
    })
}

// -------------------------------------------------------------- the frustum --

/// An off-axis perspective through a rectangular hole.
///
/// The generalized projection every portal wants: the apex is the eye,
/// the frustum's cross-section at the near plane is the aperture, and the
/// four edges are therefore asymmetric whenever the eye is not square on
/// to the glass. Reverse-Z, finite far, to match the depth conventions
/// the rest of the pipeline is built on.
#[derive(Debug, Clone, Copy)]
struct Aperture {
    left: f32,
    right: f32,
    bottom: f32,
    top: f32,
    near: f32,
    far: f32,
}

impl Aperture {
    /// The frustum an eye at `eye` sees through a quad centred at
    /// `centre` with in-plane half-extents `half_u`/`half_v` — plus the
    /// camera rotation that goes with it (the quad's own frame, turned so
    /// the eye looks OUT through the hole).
    ///
    /// The quad's own facing is `u × v`, which for the pane the rig hangs
    /// is its local +Z: into the room, where the crew is. `None` when the
    /// eye is on the other side of it or flush with its plane — a window
    /// has a front, and there is no view out of one you are standing
    /// behind.
    fn through(eye: Vec3, centre: Vec3, half_u: Vec3, half_v: Vec3) -> Option<(Self, Quat)> {
        let u = half_u.try_normalize()?;
        let v = half_v.try_normalize()?;
        // The pane's own facing, and how far off it the eye stands.
        let facing = u.cross(v);
        let toward = eye - centre;
        let depth = toward.dot(facing);
        if depth <= 1e-3 {
            return None;
        }
        // The camera's own frame: +X along the aperture's u, +Y along its
        // v, +Z back at the eye — so Bevy's own −Z looks out through the
        // hole, which is the whole trick.
        let rot = Quat::from_mat3(&Mat3::from_cols(u, v, facing));
        // The near plane stands inboard of the pane (see HULL_REACH), and
        // the edges scale with it — a frustum's shape is a ratio, not a
        // distance.
        let near = (depth - HULL_REACH).max(0.02);
        let scale = near / depth;
        let (du, dv) = (half_u.length(), half_v.length());
        let centre_u = -toward.dot(u);
        let centre_v = -toward.dot(v);
        Some((
            Self {
                left: (centre_u - du) * scale,
                right: (centre_u + du) * scale,
                bottom: (centre_v - dv) * scale,
                top: (centre_v + dv) * scale,
                near,
                far: VOID_FAR,
            },
            rot,
        ))
    }

    /// The aperture's own span at the near plane — what the flood quad is
    /// cut to, and what the target's texel count is derived from.
    const fn span(self) -> Vec2 {
        Vec2::new(self.right - self.left, self.top - self.bottom)
    }

    /// The aperture's centre at the near plane, in view space.
    const fn mid(self) -> Vec2 {
        Vec2::new(
            f32::midpoint(self.left, self.right),
            f32::midpoint(self.bottom, self.top),
        )
    }
}

impl CameraProjection for Aperture {
    fn get_clip_from_view(&self) -> Mat4 {
        // Kooima's generalized perspective, in the pipeline's own
        // conventions: right-handed, reverse-Z, finite far.
        let wide = self.right - self.left;
        let high = self.top - self.bottom;
        let (near, far) = (self.near, self.far);
        let depth = far - near;
        Mat4::from_cols(
            Vec4::new(2.0 * near / wide, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 2.0 * near / high, 0.0, 0.0),
            Vec4::new(
                (self.right + self.left) / wide,
                (self.top + self.bottom) / high,
                near / depth,
                -1.0,
            ),
            Vec4::new(0.0, 0.0, near * far / depth, 0.0),
        )
    }

    fn get_clip_from_view_for_sub(&self, _sub_view: &SubCameraView) -> Mat4 {
        // The porthole owns its whole target; there is no sub-view to cut.
        self.get_clip_from_view()
    }

    fn update(&mut self, _width: f32, _height: f32) {
        // The aperture is the window's, not the target's: a resized
        // texture must not re-shape the hole in the hull.
    }

    fn far(&self) -> f32 {
        self.far
    }

    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        let a = z_near / self.near;
        let b = z_far / self.near;
        [
            Vec3A::new(self.right * a, self.bottom * a, -z_near),
            Vec3A::new(self.right * a, self.top * a, -z_near),
            Vec3A::new(self.left * a, self.top * a, -z_near),
            Vec3A::new(self.left * a, self.bottom * a, -z_near),
            Vec3A::new(self.right * b, self.bottom * b, -z_far),
            Vec3A::new(self.right * b, self.top * b, -z_far),
            Vec3A::new(self.left * b, self.top * b, -z_far),
            Vec3A::new(self.left * b, self.bottom * b, -z_far),
        ]
    }
}

// ------------------------------------------------------------ one wall, one sky --

/// A pane, reduced to the four facts a sky needs about it: where its
/// glass is, how big, which way it faces, and whose material to dress.
#[derive(Clone)]
struct Pane {
    glass: Handle<StandardMaterial>,
    centre: Vec3,
    /// World half-axes of the quad — the rig scaled a unit rectangle, so
    /// the transform's own axes ARE the extents.
    half_u: Vec3,
    half_v: Vec3,
    /// `half_u × half_v`, normalized: the way the glass looks, which for
    /// the pane the rig hangs is into the room, where the crew is.
    facing: Vec3,
}

impl Pane {
    /// The pane a `SkyPane` entity's live pose stands, or `None` for a
    /// window sold — scaled to nothing, which is not a hole.
    fn of(pose: &GlobalTransform, glass: Handle<StandardMaterial>) -> Option<Self> {
        // The glass is a unit cube the rig scaled to its size, so the
        // transform's own axes ARE its extents.
        let axes = pose.affine().matrix3;
        let half_u = Vec3::from(axes.x_axis) * 0.5;
        let half_v = Vec3::from(axes.y_axis) * 0.5;
        let u = half_u.try_normalize()?;
        let v = half_v.try_normalize()?;
        Some(Self {
            glass,
            centre: pose.translation(),
            half_u,
            half_v,
            facing: u.cross(v),
        })
    }

    /// The quad's four world corners, for measuring a wall's glass.
    fn corners(&self) -> [Vec3; 4] {
        [
            self.centre - self.half_u - self.half_v,
            self.centre + self.half_u - self.half_v,
            self.centre + self.half_u + self.half_v,
            self.centre - self.half_u + self.half_v,
        ]
    }
}

/// Which wall a pane belongs to, quantized to [`PLANE_GRAIN`] so two
/// panes bolted to the same chart key identically.
///
/// Ordered, and the grouping walk sorts on it: a stable order is what
/// keeps a sky slot on the same wall from frame to frame, and a slot that
/// wandered would swap two windows' skies for one frame every time the
/// crew walked past. Nobody would report it as a bug; everybody would
/// feel it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Wall([i32; 4], u64);

impl Wall {
    /// The wall a pane hangs on. `lone` splits every pane onto its own
    /// key — the control arm ([`Grouping::Pane`]), and the only thing
    /// that distinguishes it.
    fn of(pane: &Pane, lone: Option<u64>) -> Self {
        let grain = |v: f32| (v * PLANE_GRAIN).round() as i32;
        Self(
            [
                grain(pane.facing.x),
                grain(pane.facing.y),
                grain(pane.facing.z),
                grain(pane.centre.dot(pane.facing)),
            ],
            lone.unwrap_or(0),
        )
    }
}

/// A wall plane's own in-plane axes, derived from the plane and nothing
/// else — never from a pane, because a pane's frame is a fact about
/// which window happened to be first in a query and the sky must not be.
///
/// `u × v == facing` by construction, which is the handedness
/// [`Aperture::through`] reads. On any upright wall this comes out as
/// "`v` is up, `u` runs along the wall", which is also the least
/// surprising thing for the texel density to be measured along.
fn plane_axes(facing: Vec3) -> (Vec3, Vec3) {
    let up = if facing.y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let u = up.cross(facing).normalize();
    (u, facing.cross(u))
}

/// The affine remap from a pane's own texture coordinates into the sky
/// its wall shares — **the one piece of arithmetic the whole pass rests
/// on**, so it is written out rather than fitted.
///
/// Two co-planar apertures seen from one eye have the same near plane
/// and the same view axis, so their projections differ by an affine map
/// of the near plane, and the wall's render therefore CONTAINS each
/// pane's render exactly. `(u, v)` are the plane's own axes and
/// `(lo, hi)` the wall rectangle's bounds in them; the result takes a
/// pane-local `uv` to the same point in the sky's image (`u` along the
/// aperture's +u, `v` down from its +v, because a render target's first
/// row is the top of the frame).
///
/// **The pane-local `uv` is the cube's, not a rectangle's.** The glass
/// is the skin's unit cube (`look::Window::pose`), and the face turned to
/// the crew is its +Z face, which Bevy paints `u` along local +X and `v`
/// UP from local −Y. A `Rectangle` runs its `v` the other way, down from
/// +Y. The first portal glass was a rectangle and this map was written
/// for it; the glass became a cube and the map did not follow, so every
/// pane aboard showed its sky mirrored top to bottom. A mirrored portal
/// is not a still picture: the eye's height and depth both move the
/// mirror line's reflection, so the stars slid up, down and apart as the
/// crew walked, a different way in every window. The test that pins
/// this (`a_star_holds_still_through_every_pane_from_every_eye`) reads
/// the cube's real coordinates off the mesh, so the next change of glass
/// fails there rather than in a playtest.
fn sub_uv(pane: &Pane, u: Vec3, v: Vec3, lo: Vec2, hi: Vec2) -> Affine2 {
    let span = (hi - lo).max(Vec2::splat(f32::EPSILON));
    let (cu, cv) = (pane.centre.dot(u), pane.centre.dot(v));
    let (uu, uv) = (pane.half_u.dot(u), pane.half_u.dot(v));
    let (vu, vv) = (pane.half_v.dot(u), pane.half_v.dot(v));
    // The face's point (a, b) stands at centre + (2a-1)·half_u +
    // (2b-1)·half_v, which in the wall's plane is
    //   x(a, b) = cu + (2a-1)·uu + (2b-1)·vu
    //   y(a, b) = cv + (2a-1)·uv + (2b-1)·vv
    // and the sky's image reads (x - lo.x) / span.x across and
    // (hi.y - y) / span.y down.
    Affine2::from_mat2_translation(
        Mat2::from_cols(
            Vec2::new(2.0 * uu / span.x, -2.0 * uv / span.y),
            Vec2::new(2.0 * vu / span.x, -2.0 * vv / span.y),
        ),
        Vec2::new(
            (cu - uu - vu - lo.x) / span.x,
            (hi.y - cv + uv + vv) / span.y,
        ),
    )
}

/// **Which sky draws which wall**: for each slot of the pool, the index
/// of the plan it draws this frame, if any.
///
/// A sky keeps the wall it drew last frame for as long as that wall is
/// still being drawn, and only the walls new to the frame take the skies
/// left free. The pool used to be dealt out afresh every frame, nearest
/// wall first, so a wall coming into sight or going out of it as the
/// crew turned their head shifted every wall behind it in the order onto
/// another sky — each re-aimed, most re-cut to another size — and for
/// that frame a window showed what its new sky had drawn the frame
/// before, which was somebody else's wall: a planet gone from the glass,
/// the stream crossing it the wrong way, for a frame at a time.
fn deal(served: &[Option<Wall>; MAX_SKIES], plans: &[SkyPlan]) -> [Option<usize>; MAX_SKIES] {
    let mut dealt = [None; MAX_SKIES];
    let mut placed = vec![false; plans.len()];
    for (slot, wall) in served.iter().enumerate() {
        if let Some(i) = wall.and_then(|wall| plans.iter().position(|plan| plan.wall == wall)) {
            dealt[slot] = Some(i);
            placed[i] = true;
        }
    }
    let taken = dealt;
    let mut free = (0..MAX_SKIES).filter(move |&slot| taken[slot].is_none());
    for (i, _) in plans.iter().enumerate().filter(|&(i, _)| !placed[i]) {
        if let Some(slot) = free.next() {
            dealt[slot] = Some(i);
        }
    }
    dealt
}

/// One wall's sky: the aperture the outside is drawn through, the camera
/// pose that goes with it, the target's texel count, and the panes that
/// will read their own rectangles back out of it.
struct SkyPlan {
    /// The wall it is drawn for.
    wall: Wall,
    aperture: Aperture,
    rot: Quat,
    size: UVec2,
    /// Each pane served, with the remap that picks its rectangle out.
    panes: Vec<(Pane, Affine2)>,
}

/// Gather the standing panes into skies: one per wall, nearest wall first,
/// each drawn through the rectangle that bounds its own glass.
///
/// Everything that cannot be served comes back in the second half of the
/// pair, to be hung as dark glass — a pane the eye is behind, a pane
/// whose wall has no slot left, a pane scaled to nothing by a sold
/// window. There is no third state: a window either shows the actual
/// outside or it shows nothing at all.
fn plan_skies(panes: Vec<(u64, Pane)>, eye: Vec3, how: Grouping) -> (Vec<SkyPlan>, Vec<Pane>) {
    let mut keyed: Vec<(Wall, Pane)> = panes
        .into_iter()
        .map(|(id, pane)| {
            let lone = matches!(how, Grouping::Pane).then_some(id);
            (Wall::of(&pane, lone), pane)
        })
        .collect();
    keyed.sort_by_key(|(key, _)| *key);
    let mut walls: Vec<&[(Wall, Pane)]> = Vec::new();
    let mut rest = keyed.as_slice();
    while let Some((key, _)) = rest.first() {
        let key = *key;
        let end = rest.partition_point(|(k, _)| *k <= key);
        let (wall, tail) = rest.split_at(end);
        walls.push(wall);
        rest = tail;
    }
    // **Nearest wall first.** A hull with glass on every side has more
    // walls in front of the eye than there are skies, and the frustum
    // test cannot see through a deck; the wall a pace away is the one
    // being looked at, and the glass two decks down behind the plating
    // is the one to go dark.
    walls.sort_by(|a, b| {
        let near = |wall: &[(Wall, Pane)]| {
            wall.iter()
                .map(|(_, pane)| pane.centre.distance_squared(eye))
                .fold(f32::INFINITY, f32::min)
        };
        near(a).total_cmp(&near(b))
    });

    let mut plans: Vec<SkyPlan> = Vec::new();
    let mut dark: Vec<Pane> = Vec::new();
    for wall in walls {
        if plans.len() >= MAX_SKIES {
            dark.extend(wall.iter().map(|(_, pane)| pane.clone()));
            continue;
        }
        let facing = wall[0].1.facing;
        let (u, v) = plane_axes(facing);
        // The wall's glass, measured in its own plane: the rectangle that
        // holds every pane on it. One window and this IS the window.
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for (_, pane) in wall {
            for corner in pane.corners() {
                let at = Vec2::new(corner.dot(u), corner.dot(v));
                lo = lo.min(at);
                hi = hi.max(at);
            }
        }
        let mid = (lo + hi) * 0.5;
        let seed = wall[0].1.centre;
        let centre = seed + u * (mid.x - seed.dot(u)) + v * (mid.y - seed.dot(v));
        let half = (hi - lo) * 0.5;
        let Some((aperture, rot)) = Aperture::through(eye, centre, u * half.x, v * half.y) else {
            dark.extend(wall.iter().map(|(_, pane)| pane.clone()));
            continue;
        };
        plans.push(SkyPlan {
            wall: wall[0].0,
            aperture,
            rot,
            // Cut to the GLASS, not to the frustum: the void keeps one
            // texel density whatever wall it ends up on, and a rehung
            // window re-cuts its own texture instead of stretching it.
            size: UVec2::new(
                pane_texels(2.0 * half.x * PANE_DENSITY),
                pane_texels(2.0 * half.y * PANE_DENSITY),
            ),
            panes: wall
                .iter()
                .map(|(_, pane)| (pane.clone(), sub_uv(pane, u, v, lo, hi)))
                .collect(),
        });
    }
    (plans, dark)
}

// ---------------------------------------------------------------- the void --

/// A blank porthole target: small, unsmoothed, the same recipe the crunch
/// itself uses because it is the same discipline.
fn void_target(size: UVec2) -> Image {
    let mut image = Image::new_target_texture(
        size.x,
        size.y,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Build the outside: the target, the porthole camera, the deep field,
/// the stream, the three world slots' rigs (empty until a leg needs
/// them), the dock's mast, the company, the flood, and the one light out
/// there. The ship's own shells arrive with the graph ([`hull_outside`]).
#[allow(clippy::too_many_lines)] // one paragraph per body out there; splitting scatters the census
fn spawn_void(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    // The sky pool, allocated ONCE and never grown: [`MAX_SKIES`]
    // cameras, [`MAX_SKIES`] targets, and that is the whole exterior
    // budget however many windows the crew buys. Each draws BEFORE the
    // cabin camera (order −2 against its −1) so the glass it feeds is
    // this frame's, not last frame's, and each clears to the void because
    // that is what is behind everything.
    let size = UVec2::new(PANE_MIN * 4, PANE_MIN * 2);
    let targets: [Handle<Image>; MAX_SKIES] =
        std::array::from_fn(|_| images.add(void_target(size)));
    // One flood mesh and one flood material for the whole pool: the jump
    // is the same violet in every window at once.
    let sheet = meshes.add(Rectangle::new(1.0, 1.0));
    let flood = materials.add(StandardMaterial {
        base_color: palette::EERIE_BRIGHT.with_alpha(0.0),
        emissive: LinearRgba::BLACK,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.insert_resource(Skies {
        images: targets.clone(),
        sizes: [size; MAX_SKIES],
        served: [None; MAX_SKIES],
        flood: flood.clone(),
        lit: 0,
    });
    for (slot, image) in targets.into_iter().enumerate() {
        let camera = commands
            .spawn((
                Camera3d::default(),
                Camera {
                    order: -2,
                    clear_color: ClearColorConfig::Custom(palette::VOID),
                    is_active: false,
                    ..default()
                },
                Projection::custom(Aperture {
                    left: -1.0,
                    right: 1.0,
                    bottom: -1.0,
                    top: 1.0,
                    near: 0.1,
                    far: VOID_FAR,
                }),
                RenderTarget::Image(image.into()),
                Hdr,
                Bloom::NATURAL,
                Msaa::Off,
                Transform::default(),
                outside(),
                Sky(slot),
            ))
            .id();

        // The jump flood: a quad riding this sky's own near plane, cut to
        // the aperture every frame. It is the last thing between the eye
        // and space, which is exactly what a jump feels like.
        commands.spawn((
            Mesh3d(sheet.clone()),
            MeshMaterial3d(flood.clone()),
            Transform::default(),
            Visibility::Hidden,
            outside(),
            Flood,
            Sky(slot),
            ChildOf(camera),
        ));
    }

    // The deep field: one mesh per tint bucket, pinned to the eye.
    let shell = commands
        .spawn((Transform::default(), Visibility::default(), outside(), Deep))
        .id();
    for bucket in 0..STAR_BUCKETS {
        let tint = star_tint(bucket);
        commands.spawn((
            Mesh3d(meshes.add(star_mesh(bucket))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: palette::SHADOW,
                emissive: tint.to_linear() * STAR_GLOW,
                ..default()
            })),
            Transform::default(),
            outside(),
            ChildOf(shell),
        ));
    }

    // The stream: the ship's own passage, made of things it passes.
    let fleck = meshes.add(Cuboid::new(FLECK, FLECK, FLECK_LONG));
    let fleck_mat = materials.add(StandardMaterial {
        base_color: palette::SHADOW,
        emissive: palette::GLINT.to_linear() * FLECK_GLOW,
        ..default()
    });
    for i in 0..STREAM_COUNT {
        let h = splitmix(STREAM_SEED, i);
        let angle = ((h & 0xFFFF) as f32 / 65_535.0) * TAU;
        let reach =
            (((h >> 16) & 0xFFFF) as f32 / 65_535.0).mul_add(STREAM_FAR - STREAM_NEAR, STREAM_NEAR);
        let along = (((h >> 32) & 0xFFFF) as f32 / 65_535.0) * STREAM_SPAN;
        commands.spawn((
            Mesh3d(fleck.clone()),
            MeshMaterial3d(fleck_mat.clone()),
            Transform::default(),
            outside(),
            Fleck {
                lane: Vec3::new(angle.cos() * reach, angle.sin() * reach * 0.6, 0.0),
                along,
            },
        ));
    }

    // The dock alongside: a real mast with real arms and real lamps, so a
    // docked crew's window has near-field to parallax against.
    berth_mast(&mut commands, &mut meshes, &mut materials);

    // The company, standing by dark until their encounter opens.
    callers(&mut commands, &mut meshes, &mut materials);

    // Starlight. The void owns exactly one source, it casts no shadows
    // (art direction: light volumes, never simulated occlusion), and the
    // omen dims it like everything else aboard.
    commands.spawn((
        DirectionalLight {
            color: palette::PLATE_LIT,
            illuminance: STARLIGHT,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(SHIP_MID).looking_to(Vec3::new(-0.5, -0.35, 0.8), Vec3::Y),
        outside(),
        Starlight,
    ));
}

/// A star bucket's hue: mostly glint-white in two values, with two
/// buckets carrying a faint tint of somewhere you could go. The only
/// green out there is still a whale.
fn star_tint(bucket: u64) -> Color {
    match bucket {
        0 => palette::GLINT,
        1 => palette::ICON_LIT,
        2 => palette::mix(palette::GLINT, palette::ICON_LIT, 0.5),
        3 => palette::mix(palette::GLINT, palette::POI_URANUS, 0.35),
        4 => palette::mix(palette::GLINT, palette::POI_MARS, 0.30),
        _ => palette::mix(palette::ICON_LIT, palette::POI_EARTH, 0.35),
    }
}

/// One bucket of the deep field, as a single mesh of camera-facing quads
/// on the shell. Hashed off [`STAR_SEED`] like every other decoration, so
/// the sky is the same sky every boot.
fn star_mesh(bucket: u64) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(STAR_PER_BUCKET as usize * 4);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(STAR_PER_BUCKET as usize * 4);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(STAR_PER_BUCKET as usize * 4);
    let mut indices: Vec<u32> = Vec::with_capacity(STAR_PER_BUCKET as usize * 6);
    for i in 0..STAR_PER_BUCKET {
        let h = splitmix(STAR_SEED ^ bucket.wrapping_mul(0x9E37_79B9), i);
        // An even scatter over the sphere: the z is uniform, the angle is
        // uniform, which is the one distribution that does not clot at
        // the poles.
        let z = ((h & 0xFFFF) as f32 / 65_535.0).mul_add(2.0, -1.0);
        let angle = (((h >> 16) & 0xFFFF) as f32 / 65_535.0) * TAU;
        let ring = z.mul_add(-z, 1.0).max(0.0).sqrt();
        let dir = Vec3::new(ring * angle.cos(), z, ring * angle.sin());
        let size = if (h >> 40).trailing_zeros() >= 3 {
            STAR_BIG
        } else {
            STAR_SMALL
        };
        // A quad squared to the shell: the eye sits at the centre, so
        // facing the middle is facing the camera.
        let up = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let right = up.cross(dir).normalize() * size;
        let over = dir.cross(right).normalize() * size;
        let at = dir * STAR_SHELL;
        let base = positions.len() as u32;
        for (dx, dy, uv) in [
            (-1.0, -1.0, [0.0, 1.0]),
            (1.0, -1.0, [1.0, 1.0]),
            (1.0, 1.0, [1.0, 0.0]),
            (-1.0, 1.0, [0.0, 0.0]),
        ] {
            let corner = at + right * dx + over * dy;
            positions.push([corner.x, corner.y, corner.z]);
            normals.push([-dir.x, -dir.y, -dir.z]);
            uvs.push(uv);
        }
        // Wound to face the shell's middle, where the eye is: a star
        // squared the other way is a star the culler eats.
        indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The berth's own hardware alongside: a mast, two arms reaching back at
/// the hull, and the amber lamps every dock in the game keeps burning.
/// Hidden until the ship is actually parked at one.
fn berth_mast(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let plate = materials.add(StandardMaterial {
        base_color: palette::PLATE,
        perceptual_roughness: 0.94,
        metallic: 0.18,
        ..default()
    });
    let lamp = materials.add(StandardMaterial {
        base_color: palette::SHADOW,
        emissive: palette::AMBER.to_linear() * 5.0,
        ..default()
    });
    let root = commands
        .spawn((
            Transform::from_translation(SHIP_MID + MAST_AT),
            Visibility::Hidden,
            outside(),
            Mast,
        ))
        .id();
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.7, MAST_H, 0.7))),
        MeshMaterial3d(plate.clone()),
        Transform::default(),
        outside(),
        ChildOf(root),
    ));
    let arm = meshes.add(Cuboid::new(MAST_ARM, 0.28, 0.28));
    let bulb = meshes.add(Sphere::new(0.16).mesh().ico(1).expect("ico in range"));
    for sy in [-1.0_f32, 1.0] {
        commands.spawn((
            Mesh3d(arm.clone()),
            MeshMaterial3d(plate.clone()),
            Transform::from_xyz(MAST_ARM * 0.5, sy * MAST_H * 0.3, 0.0),
            outside(),
            ChildOf(root),
        ));
        commands.spawn((
            Mesh3d(bulb.clone()),
            MeshMaterial3d(lamp.clone()),
            Transform::from_xyz(MAST_ARM, sy * MAST_H * 0.3, 0.0),
            outside(),
            ChildOf(root),
        ));
    }
    // The gantry beam overhead, which is the bit that says "somebody
    // built this" rather than "a pole is here".
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.4, 0.4, 7.0))),
        MeshMaterial3d(plate),
        Transform::from_xyz(0.0, MAST_H * 0.46, 0.0),
        outside(),
        ChildOf(root),
    ));
}

/// Everything that calls on a leg, spawned dark: the whale, three meteor
/// lanes, and five of the Grand Parade. Each is real
/// geometry out there now rather than a silhouette painted on glass —
/// which means the whale passes BEHIND the ship's own hull when it does,
/// and nobody had to write that down.
#[allow(clippy::too_many_lines)] // one caller per paragraph; splitting scatters the census
fn callers(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    // The whale: vast, patient, deep green rising to a lit back.
    let hide = materials.add(StandardMaterial {
        base_color: palette::mix(palette::PHOSPHOR_DIM, palette::ICON_LIT, 0.22),
        perceptual_roughness: 0.95,
        ..default()
    });
    let back = materials.add(StandardMaterial {
        base_color: palette::mix(palette::PHOSPHOR_DIM, palette::ICON_LIT, 0.55),
        perceptual_roughness: 0.9,
        emissive: palette::PHOSPHOR_DIM.to_linear() * 0.4,
        ..default()
    });
    let glint = materials.add(StandardMaterial {
        base_color: palette::SHADOW,
        emissive: palette::GLINT.to_linear() * 4.0,
        ..default()
    });
    let whale = commands
        .spawn((
            Transform::default(),
            Visibility::Hidden,
            outside(),
            Caller::Whale,
        ))
        .id();
    let body = meshes.add(Sphere::new(1.0).mesh().ico(2).expect("ico in range"));
    commands.spawn((
        Mesh3d(body.clone()),
        MeshMaterial3d(hide.clone()),
        Transform::default().with_scale(Vec3::new(15.0, 4.2, 4.6)),
        outside(),
        ChildOf(whale),
    ));
    commands.spawn((
        Mesh3d(body.clone()),
        MeshMaterial3d(back),
        Transform::from_xyz(-1.2, 1.7, 0.0).with_scale(Vec3::new(11.0, 1.6, 3.0)),
        outside(),
        ChildOf(whale),
    ));
    for (at, scale) in [
        (Vec3::new(-17.5, 2.4, 0.0), Vec3::new(4.0, 3.2, 0.5)),
        (Vec3::new(-17.0, -2.0, 0.0), Vec3::new(3.6, 2.6, 0.5)),
        (Vec3::new(1.5, -3.0, 2.6), Vec3::new(4.0, 0.7, 2.4)),
    ] {
        commands.spawn((
            Mesh3d(body.clone()),
            MeshMaterial3d(hide.clone()),
            Transform::from_translation(at).with_scale(scale),
            outside(),
            ChildOf(whale),
        ));
    }
    commands.spawn((
        Mesh3d(body),
        MeshMaterial3d(glint.clone()),
        Transform::from_xyz(11.0, 1.0, 2.0).with_scale(Vec3::splat(0.42)),
        outside(),
        ChildOf(whale),
    ));

    // Meteors: three lanes of gravel weather, each a lit rod.
    let rod = meshes.add(Cuboid::new(0.5, 0.5, 9.0));
    for lane in 0..3_u8 {
        commands.spawn((
            Mesh3d(rod.clone()),
            MeshMaterial3d(glint.clone()),
            Transform::default(),
            Visibility::Hidden,
            outside(),
            Caller::Meteor(lane),
        ));
    }

    // The Grand Parade: eerie heptagons, at distance, explaining nothing.
    let eerie = materials.add(StandardMaterial {
        base_color: palette::SHADOW,
        emissive: palette::EERIE.to_linear() * 2.2,
        ..default()
    });
    let hept = meshes.add(Cylinder::new(1.0, 0.35).mesh().resolution(7).build());
    for i in 0..5_u8 {
        commands.spawn((
            Mesh3d(hept.clone()),
            MeshMaterial3d(eerie.clone()),
            Transform::default(),
            Visibility::Hidden,
            outside(),
            Caller::Parade(i),
        ));
    }
}

// ------------------------------------------------------- the ship, outside --

/// Grow the ship's outside from the plan, whenever the graph changes
/// shape. One shell per attached room, straight off `room::hull_box` —
/// the same pose its interior is built from, which is the whole point:
/// the trade room is bolted where you walked out of it, and nothing here
/// gets to have an opinion about where that is.
fn hull_outside(
    mut commands: Commands,
    plan: Res<Plan>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    standing: Query<Entity, With<Outside>>,
) {
    if !plan.is_changed() {
        return;
    }
    for entity in &standing {
        commands.entity(entity).despawn();
    }
    let kit = HullKit::new(&mut meshes, &mut materials);
    // Scenery (the comet's cut face) is the place itself, not a room
    // bolted to the hull: it has no shell to wrap.
    for placed in plan.rooms.iter().filter(|placed| !placed.is_scenery()) {
        shell_of(&mut commands, &kit, placed);
    }
}

/// A running light's glow, and a lit port's.
const RUNNING_GAIN: f32 = 8.0;
const PORT_GAIN: f32 = 2.2;

/// What every shell outside is made of, made once per rebuild.
struct HullKit {
    cube: Handle<Mesh>,
    bulb: Handle<Mesh>,
    plate: Handle<StandardMaterial>,
    seam: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    green: Handle<StandardMaterial>,
    amber: Handle<StandardMaterial>,
    ports_ship: Handle<StandardMaterial>,
    ports_host: Handle<StandardMaterial>,
}

impl HullKit {
    fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let mut glow = |hue: Color, gain: f32| {
            materials.add(StandardMaterial {
                base_color: palette::GLASS,
                emissive: hue.to_linear() * gain,
                ..default()
            })
        };
        let (red, green, amber) = (
            glow(palette::LAMP_NO, RUNNING_GAIN),
            glow(palette::LAMP_OK, RUNNING_GAIN),
            glow(palette::AMBER, RUNNING_GAIN),
        );
        let (ports_ship, ports_host) = (
            glow(palette::GLINT, PORT_GAIN),
            glow(palette::AMBER, PORT_GAIN),
        );
        Self {
            cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
            bulb: meshes.add(Sphere::new(RUNNING_R).mesh().ico(1).expect("ico in range")),
            // A dark hull that still reads as a shape with its back to
            // the starlight: a faint self-glow is its floor.
            plate: materials.add(StandardMaterial {
                base_color: palette::PLATE_LIT,
                emissive: palette::PLATE.to_linear() * HULL_GLOW,
                perceptual_roughness: 0.9,
                metallic: 0.2,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            seam: materials.add(StandardMaterial {
                base_color: palette::PLATE_SHADE,
                emissive: palette::PLATE_SHADE.to_linear() * HULL_GLOW,
                perceptual_roughness: 0.9,
                metallic: 0.25,
                ..default()
            }),
            red,
            green,
            amber,
            ports_ship,
            ports_host,
        }
    }
}

/// **The box a shell wraps**: the space's charts, grown round the props
/// its look stands on and over them (a roof's trusses, a hulk's ribs),
/// and wide enough to swallow the kit walls' own thickness (their outer
/// faces stand 0.22 m behind the charts), so nothing of the inside pokes
/// through the hull. A prop whose middle stands well clear of the charts
/// is scenery out in the dark (a hangar's heaps, a far rock) and is left
/// outside, as it is.
///
/// A host's dressing is wrapped whole, not cut at the reach: a prop that
/// belongs to the place grows the hull round all of it, and anything
/// standing over or under the charts' own footprint (a well dropping
/// through storey after storey, a parlour upstairs, a roof's tackle) is
/// the building's however far it goes.
fn hull_box(placed: &crate::room::Placed) -> (Vec3, Vec3) {
    // Worked in the space's own frame, where the mouth faces +Z: a host
    // grows round its dressing but never toward the ship.
    let to_local = placed.frame.compute_affine().inverse();
    let host = placed.host.is_some();
    let box_of = |corners: [Vec3; 2], map: &dyn Fn(Vec3) -> Vec3| {
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for corner in 0..8_u8 {
            let pick = |bit: u8, axis: usize| corners[usize::from(corner & bit != 0)][axis];
            let p = map(Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2)));
            lo = lo.min(p);
            hi = hi.max(p);
        }
        (lo, hi)
    };
    let (lo, hi) = box_of(placed.bounds().into(), &|p| to_local.transform_point3(p));
    let (near_lo, near_hi) = (lo - Vec3::splat(DRESS_REACH), hi + Vec3::splat(DRESS_REACH));
    let (near_lo, near_hi) = if host {
        (
            near_lo.with_y(f32::NEG_INFINITY),
            near_hi.with_z(hi.z).with_y(f32::INFINITY),
        )
    } else {
        (near_lo, near_hi)
    };
    // Where a host's hull may go: anywhere but toward the ship.
    let (cap_lo, cap_hi) = if host {
        (Vec3::NEG_INFINITY, Vec3::INFINITY.with_z(hi.z))
    } else {
        (near_lo, near_hi)
    };
    let (mut grown_lo, mut grown_hi) = (lo, hi);
    // Every prop the place can show: its standing dressing, and what a
    // toggle stands or a press jolts (a crane's wire, a dropped load).
    let look = crate::look::of(placed.host);
    let switched = look.switches.iter().flat_map(|s| s.on.iter().chain(s.off));
    let jolted = look.flashes.iter().flat_map(|f| f.kick.iter());
    for prop in look.props.iter().chain(switched).chain(jolted) {
        let Some((p_lo, p_hi)) = prop.extent() else {
            continue;
        };
        let middle = (p_lo + p_hi) * 0.5;
        if middle.cmpge(near_lo).all() && middle.cmple(near_hi).all() {
            grown_lo = grown_lo.min(p_lo.max(cap_lo));
            grown_hi = grown_hi.max(p_hi.min(cap_hi));
        }
    }
    let (lo, hi) = box_of([grown_lo, grown_hi], &|p| placed.frame.transform_point(p));
    (lo - Vec3::splat(HULL_MARGIN), hi + Vec3::splat(HULL_MARGIN))
}

/// **One placed space's outside**: a plate round its charts, ribbed a
/// module apart and belted at every storey, its windows lit from within
/// (or, for a space with no glass, a scatter of lit ports along each
/// storey), and running lights at its eight corners.
fn shell_of(commands: &mut Commands, kit: &HullKit, placed: &crate::room::Placed) {
    let (lo, hi) = hull_box(placed);
    let mid = (lo + hi) * 0.5;
    let span = hi - lo;
    let half = span * 0.5;
    let ship = placed.host.is_none();
    let glass = crate::look::of(placed.host).panes();
    let root = commands
        .spawn((
            Transform::from_translation(mid),
            Visibility::default(),
            outside(),
            Outside,
        ))
        .id();
    // The hull: the plate and everything set into its faces, under one
    // entity that `mind_the_hull` drops whole when the eye is inside it.
    // The plate is DOUBLE-SIDED on purpose: a room mated flush to the
    // wall you are looking out of has its shell inside your own hull's
    // thickness, and a single-sided box seen from inside is a room that
    // vanished.
    let hull = commands
        .spawn((
            Transform::default(),
            Visibility::default(),
            outside(),
            Plate { lo, hi },
            ChildOf(root),
        ))
        .id();
    let mut put = |material: &Handle<StandardMaterial>, at: Vec3, size: Vec3| {
        let mut port = commands.spawn((
            Mesh3d(kit.cube.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at).with_scale(size),
            outside(),
            ChildOf(hull),
        ));
        // The ship's ports are lit by its own lamps, and go dark with
        // them in the blackout (`fx::Mains`).
        if material == &kit.ports_ship {
            port.insert(crate::fx::Powered(palette::GLINT.to_linear() * PORT_GAIN));
        }
    };
    put(&kit.plate, Vec3::ZERO, span);
    // Belts at every storey and round the roof's edge.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let storeys = (span.y / STOREY_M).ceil().max(1.0) as u32;
    for k in 1..=storeys {
        let y = (k as f32).mul_add(STOREY_M, -half.y).min(half.y);
        put(
            &kit.seam,
            Vec3::Y * y,
            Vec3::new(span.x + RIB, RIB, span.z + RIB),
        );
    }
    // Ribs up each side face, a module apart, and a port in each bay of
    // each storey — some dark, by a hash of where they are, so a hull
    // reads as lived in.
    let ports = if ship {
        &kit.ports_ship
    } else {
        &kit.ports_host
    };
    let seed = u64::from(placed.id).wrapping_mul(0x9E37_79B9) ^ 0x0005_EA75;
    let mut n = 0_u64;
    for (along, across, length, depth) in [
        (Vec3::X, Vec3::Z, span.x, half.z),
        (Vec3::X, Vec3::NEG_Z, span.x, half.z),
        (Vec3::Z, Vec3::X, span.z, half.x),
        (Vec3::Z, Vec3::NEG_X, span.z, half.x),
    ] {
        let face = across * depth;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bays = (length / MODULE_M).floor().max(1.0) as u32;
        let pitch = length / bays as f32;
        for b in 0..=bays {
            let s = (b as f32).mul_add(pitch, -length * 0.5);
            put(
                &kit.seam,
                face + along * s,
                along * RIB + across * RIB + Vec3::Y * span.y,
            );
        }
        // The ship shows its real glass, and only it (below); a host's
        // shell is a box round a place much bigger than its few windows,
        // so it keeps the scatter as well.
        for b in (0..bays).filter(|_| !ship || glass.is_empty()) {
            let s = (b as f32 + 0.5).mul_add(pitch, -length * 0.5);
            for k in 0..storeys {
                let y = (k as f32 + 0.55).mul_add(STOREY_M, -half.y);
                n += 1;
                if y < half.y - 0.6 && splitmix(seed, n) % 5 < 2 {
                    put(
                        ports,
                        face + across * 0.03 + along * s + Vec3::Y * y,
                        along * (pitch * 0.45) + across * 0.04 + Vec3::Y * 0.32,
                    );
                }
            }
        }
    }
    // **The real windows, lit from within.** Each pane the look hangs
    // shows on the face of the shell it looks out through, at its own
    // height and its own place along that face, its own size: the shell
    // is a box round the charts, so glass set back in a recess (the hold's
    // fore bulkhead, under the bridge) is carried out to the face it would
    // be seen on.
    for pane in &glass {
        let at = placed.frame.transform_point(pane.at) - mid;
        let out = -(placed.frame.rotation * pane.facing).normalize_or_zero();
        let axis = out.abs().max_position();
        let sign = out[axis].signum();
        let mut on_face = at;
        on_face[axis] = sign * (half[axis] + 0.03);
        let across = Vec3::Y.cross(out).normalize_or_zero();
        let mut size = across.abs() * pane.w * 0.8 + Vec3::Y * pane.h * 0.7;
        size[axis] = 0.04;
        put(ports, on_face, size);
    }
    running_lights(commands, kit, root, half, ship);
}

/// Running lights at a shell's eight corners, standing off the plate:
/// the ship's port red and starboard green, a host's amber. They hang on
/// the shell's root, not its hull, so they stay when the hull is dropped:
/// your own hull's corners are a thing you should see out of your own
/// window.
fn running_lights(commands: &mut Commands, kit: &HullKit, root: Entity, half: Vec3, ship: bool) {
    for sx in [-1.0_f32, 1.0] {
        let lamp = match (ship, sx < 0.0) {
            (true, true) => &kit.red,
            (true, false) => &kit.green,
            (false, _) => &kit.amber,
        };
        for sy in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                let mut bulb = commands.spawn((
                    Mesh3d(kit.bulb.clone()),
                    MeshMaterial3d(lamp.clone()),
                    Transform::from_translation(
                        (half + Vec3::splat(RUNNING_R)) * Vec3::new(sx, sy, sz),
                    ),
                    outside(),
                    ChildOf(root),
                ));
                // Your own running lights die in the blackout with every
                // other electric thing aboard (`fx::Mains`).
                if ship {
                    let hue = if sx < 0.0 {
                        palette::LAMP_NO
                    } else {
                        palette::LAMP_OK
                    };
                    bulb.insert(crate::fx::Powered(hue.to_linear() * RUNNING_GAIN));
                }
            }
        }
    }
}

/// Drop the one plate the eye is standing inside.
///
/// The room you are in is a box around you out there as much as in here,
/// and a double-sided box around the camera hides the entire universe.
/// Every OTHER room's plate stays: a neighbour's shell filling the window
/// is the honest reading of "there is a room bolted to this wall".
fn mind_the_hull(
    eye: Query<&GlobalTransform, With<CabinCamera>>,
    mut plates: Query<(&Plate, &mut Visibility)>,
) {
    let Ok(eye) = eye.single() else {
        return;
    };
    let at = eye.translation();
    for (plate, mut vis) in &mut plates {
        vis.set_if_neq(if plate.holds(at) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

// ---------------------------------------------------------- worlds outside --

/// Which world stands in which slot this frame, straight off the sim.
/// `None` where the slot has nothing to show.
fn slots(sim: &Sim) -> [(Slot, Option<(PoiId, f32)>); 3] {
    match sim.ship().state {
        ShipState::Docked(at) => [
            (Slot::Berth, Some((at, 1.0))),
            (Slot::Ahead, None),
            (Slot::Astern, None),
        ],
        ShipState::Traveling {
            from,
            to,
            progress,
            leg_ticks,
        } => {
            let frac = progress as f32 / leg_ticks.max(1) as f32;
            if frac < HANDOFF {
                [
                    (Slot::Berth, None),
                    (Slot::Ahead, None),
                    (Slot::Astern, Some((from, frac / HANDOFF))),
                ]
            } else {
                [
                    (Slot::Berth, None),
                    (Slot::Ahead, Some((to, (frac - HANDOFF) / (1.0 - HANDOFF)))),
                    (Slot::Astern, None),
                ]
            }
        }
    }
}

/// Where a slot's world stands and how big it reads, given its own
/// growth `g`. The destination cubes in — the middle of a long haul stays
/// honestly empty and the world then arrives all at once — and the origin
/// squares away as it is cast off.
fn world_pose(slot: Slot, g: f32) -> (Vec3, f32) {
    match slot {
        Slot::Berth => (SHIP_MID + BERTH_AT, BERTH_R),
        Slot::Ahead => (
            SHIP_MID + AHEAD_AT,
            (DEST_R1 - DEST_R0).mul_add(g.powi(3), DEST_R0),
        ),
        Slot::Astern => (
            SHIP_MID + ASTERN_AT.lerp(ASTERN_AT * 2.4, g),
            (1.0 - g).powi(2) * HOME_R,
        ),
    }
}

/// One world, as the naked eye sees it: its identity hue and one cheap
/// accent, in unit radius so the slot's own scale sizes it. The 2D
/// glyph vocabulary, kept — Jupiter's bands, the two ring systems, the
/// Guild's heptagon, the comet's thrown tail, and whatever ??? is.
#[allow(clippy::too_many_lines)] // one world per arm; the vocabulary is the point
fn world_rig(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    slot: Slot,
    poi: PoiId,
) -> Entity {
    let hue = palette::poi_color(poi);
    let skin = materials.add(StandardMaterial {
        base_color: hue,
        perceptual_roughness: 0.95,
        metallic: 0.0,
        // Worlds carry a breath of their own light, so a lampless void
        // still shows one. Enamel, not phosphor.
        emissive: hue.to_linear() * 0.22,
        ..default()
    });
    let root = commands
        .spawn((
            Transform::default(),
            Visibility::Hidden,
            outside(),
            World { slot, poi },
        ))
        .id();
    let ball = meshes.add(Sphere::new(1.0).mesh().ico(3).expect("ico in range"));
    let accent = |materials: &mut Assets<StandardMaterial>, color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.9,
            emissive: color.to_linear() * 0.18,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    match poi {
        // Jupiter: two darker bands across the disc.
        3 => {
            commands.spawn((
                Mesh3d(ball),
                MeshMaterial3d(skin),
                Transform::default(),
                outside(),
                ChildOf(root),
            ));
            let band = accent(materials, palette::mix(hue, palette::SHADOW, 0.45));
            for fy in [-0.30_f32, 0.24] {
                let chord = fy.mul_add(-fy, 1.0).sqrt();
                commands.spawn((
                    Mesh3d(meshes.add(Torus::new(chord * 0.97, chord * 1.02))),
                    MeshMaterial3d(band.clone()),
                    Transform::from_xyz(0.0, fy, 0.0),
                    outside(),
                    ChildOf(root),
                ));
            }
        }
        // Uranus and Saturn: a thin tilted ring, and the broad graveyard.
        4 | SATURN => {
            let (body_r, ring_in, ring_out, tilt, tone) = if poi == SATURN {
                (
                    0.85,
                    1.25,
                    1.95,
                    -0.28,
                    accent(materials, palette::accent::SATURN_RING),
                )
            } else {
                (
                    0.9,
                    1.35,
                    1.7,
                    0.32,
                    accent(materials, palette::accent::URANUS_RING),
                )
            };
            commands.spawn((
                Mesh3d(ball),
                MeshMaterial3d(skin),
                Transform::default().with_scale(Vec3::splat(body_r)),
                outside(),
                ChildOf(root),
            ));
            commands.spawn((
                Mesh3d(meshes.add(Torus::new(ring_in, ring_out))),
                MeshMaterial3d(tone),
                Transform::default()
                    .with_rotation(Quat::from_rotation_z(tilt))
                    .with_scale(Vec3::new(1.0, 0.04, 1.0)),
                outside(),
                ChildOf(root),
            ));
        }
        // The Guild: a heptagon on edge, its rim picked out.
        GUILD => {
            commands.spawn((
                Mesh3d(meshes.add(Cylinder::new(1.0, 0.45).mesh().resolution(7).build())),
                MeshMaterial3d(skin),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                outside(),
                ChildOf(root),
            ));
            commands.spawn((
                Mesh3d(meshes.add(Cylinder::new(1.08, 0.18).mesh().resolution(7).build())),
                MeshMaterial3d(accent(materials, palette::accent::GUILD_EDGE)),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                outside(),
                ChildOf(root),
            ));
        }
        // The comet: an icy head with its tail thrown up and away.
        COMET => {
            commands.spawn((
                Mesh3d(ball),
                MeshMaterial3d(skin),
                Transform::default().with_scale(Vec3::splat(0.7)),
                outside(),
                ChildOf(root),
            ));
            let tail = materials.add(StandardMaterial {
                base_color: hue.with_alpha(0.35),
                emissive: hue.to_linear() * 0.5,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                ..default()
            });
            let cone = meshes.add(Cone {
                radius: 0.75,
                height: 4.2,
            });
            for (spread, lean) in [(0.0_f32, 0.0_f32), (0.5, 0.24), (-0.45, -0.2)] {
                commands.spawn((
                    Mesh3d(cone.clone()),
                    MeshMaterial3d(tail.clone()),
                    Transform::from_xyz(spread.mul_add(0.4, 1.4), 1.1, spread * 0.6)
                        .with_rotation(Quat::from_rotation_z(lean - 2.2)),
                    outside(),
                    ChildOf(root),
                ));
            }
        }
        // ???: a diamond that is not entirely committed to existing.
        WANDERER => {
            let ghost = materials.add(StandardMaterial {
                base_color: hue.with_alpha(0.6),
                emissive: hue.to_linear() * 1.2,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                ..default()
            });
            commands.spawn((
                Mesh3d(meshes.add(Cylinder::new(1.0, 1.9).mesh().resolution(4).build())),
                MeshMaterial3d(ghost),
                Transform::from_rotation(Quat::from_rotation_z(PI * 0.25)),
                outside(),
                ChildOf(root),
            ));
        }
        // Everybody else is a world, and a world is a ball.
        _ => {
            commands.spawn((
                Mesh3d(ball),
                MeshMaterial3d(skin),
                Transform::default(),
                outside(),
                ChildOf(root),
            ));
        }
    }
    root
}

// ------------------------------------------------------------ every frame --

/// Advance the clocks and read the whole exterior off the sim: which
/// worlds stand where, how hard the stream runs, who is calling, how far
/// the omen has leaned on the starlight, and how hot the jump is.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn drive_void(
    time: Res<Time>,
    shell: Res<Shell>,
    mut commands: Commands,
    mut clock: ResMut<SkyClock>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    eye: Query<&GlobalTransform, With<CabinCamera>>,
    mut deep: Query<&mut Transform, (With<Deep>, Without<Fleck>)>,
    mut flecks: Query<(&Fleck, &mut Transform), Without<Deep>>,
    mut worlds: WorldQuery,
    mut mast: Query<&mut Visibility, (With<Mast>, Without<World>)>,
    mut callers: CallerQuery,
    mut starlight: Query<&mut DirectionalLight, With<Starlight>>,
) {
    let sim = &shell.bridge.sim;
    clock.update(time.delta_secs(), sim);
    // The encounters' bobs and the parade's turns loop on the
    // decorations' long fold (`glow::LOOP`); the turning field and the
    // worlds are angles, taken whole in `f64` and folded to a turn.
    #[allow(clippy::cast_possible_truncation)] // folded first
    let t = (clock.t % crate::glow::LOOP) as f32;
    #[allow(clippy::cast_possible_truncation)] // folded to a turn first
    let turn = |rate: f64| (clock.t * rate % std::f64::consts::TAU) as f32;

    // The deep field rides the eye and turns on the ambient drift. It
    // hangs on the CREW, not on a sky: every window aboard shares one
    // field, because the stars are at infinity and a freighter is not
    // wide enough to disagree with itself about where infinity is.
    if let Ok(mut shellt) = deep.single_mut() {
        let eye = eye.single().map_or(
            SHIP_MID,
            bevy::transform::components::GlobalTransform::translation,
        );
        shellt.translation = eye;
        shellt.rotation = Quat::from_euler(
            EulerRot::YXZ,
            turn(f64::from(DRIFT)),
            turn(f64::from(DRIFT) * 0.37),
            0.0,
        );
    }

    // The stream: real motion, aft, stretched by the smoothed speed.
    let stretch = clock.speed.mul_add(STREAK, 1.0);
    #[allow(clippy::cast_possible_truncation)] // folded under one span
    let run = clock.run as f32 * STREAM_GAIN;
    for (fleck, mut transform) in &mut flecks {
        let along = STREAM_SPAN.mul_add(-0.5, (fleck.along + run).rem_euclid(STREAM_SPAN));
        transform.translation = SHIP_MID + fleck.lane + Vec3::Z * along;
        transform.scale = Vec3::new(1.0, 1.0, stretch);
    }

    // The worlds. A slot whose POI changed is rebuilt, because a world's
    // accent is its identity and identities do not morph.
    let want = slots(sim);
    let mut standing = [false; 3];
    for (entity, world, mut transform, mut vis) in &mut worlds {
        let index = match world.slot {
            Slot::Berth => 0,
            Slot::Ahead => 1,
            Slot::Astern => 2,
        };
        match want[index].1 {
            Some((poi, g)) if poi == world.poi => {
                standing[index] = true;
                let (at, r) = world_pose(world.slot, g);
                transform.translation = at;
                transform.scale = Vec3::splat(r.max(0.01));
                transform.rotation = Quat::from_rotation_y(turn(0.05));
                vis.set_if_neq(Visibility::Visible);
            }
            Some(_) => commands.entity(entity).despawn(),
            None => {
                vis.set_if_neq(Visibility::Hidden);
                standing[index] = true;
            }
        }
    }
    for (index, (slot, wanted)) in want.into_iter().enumerate() {
        if standing[index] {
            continue;
        }
        if let Some((poi, _)) = wanted {
            world_rig(&mut commands, &mut meshes, &mut materials, slot, poi);
        }
    }

    // The dock's own structure stands only where a dock is.
    let docked = matches!(sim.ship().state, ShipState::Docked(_));
    if let Ok(mut vis) = mast.single_mut() {
        vis.set_if_neq(if docked {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }

    // The company.
    for (caller, mut transform, mut vis) in &mut callers {
        let shown = match *caller {
            Caller::Whale => whale_pose(sim, t, &mut transform),
            Caller::Meteor(lane) => meteor_pose(sim, t, lane, &mut transform),
            Caller::Parade(i) => parade_pose(sim, t, i, &mut transform),
        };
        vis.set_if_neq(if shown {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }

    // The omen leans on space itself: the one light out there dims with
    // the room's and takes the violet, exactly as `fx::dim_cabin` does
    // inside. Nothing gets to opt out of the hum.
    if let Ok(mut light) = starlight.single_mut() {
        light.illuminance = STARLIGHT * sim.light().max(0.25);
        light.color = palette::mix(palette::PLATE_LIT, palette::EERIE, sim.omen() * 0.8);
    }
}

/// The whale, crossing the whole view over its encounter and gone.
fn whale_pose(sim: &Sim, t: f32, transform: &mut Transform) -> bool {
    let ShipState::Traveling { progress, .. } = sim.ship().state else {
        return false;
    };
    let Some(enc) = sim.encounter() else {
        return false;
    };
    if !enc.open() || enc.kind != EncounterKind::Whale {
        return false;
    }
    let frac = progress.saturating_sub(enc.start) as f32 / (enc.end - enc.start).max(1) as f32;
    transform.translation = SHIP_MID
        + Vec3::new(
            frac.mul_add(180.0, -90.0),
            (t * 0.35).sin().mul_add(3.0, -6.0),
            -74.0,
        );
    transform.rotation = Quat::from_rotation_y((t * 0.18).sin() * 0.12);
    true
}

/// Gravel weather: three lanes, each throwing a rod past the hull.
#[allow(clippy::cast_sign_loss)] // cosmetic clocks are non-negative
fn meteor_pose(sim: &Sim, t: f32, lane: u8, transform: &mut Transform) -> bool {
    let Some(enc) = sim.encounter() else {
        return false;
    };
    if !enc.open() || enc.kind != EncounterKind::MeteorShower {
        return false;
    }
    let cyc = t.mul_add(1.0 / 2.6, f32::from(lane) * 0.37);
    let ph = cyc.fract();
    if ph > 0.28 {
        return false;
    }
    let f = ph / 0.28;
    let h = splitmix(METEOR_SEED.wrapping_add(u64::from(lane)), cyc as u64);
    let start = SHIP_MID
        + Vec3::new(
            ((h & 0xFFFF) as f32 / 65_535.0).mul_add(90.0, -45.0),
            (((h >> 16) & 0xFFFF) as f32 / 65_535.0).mul_add(40.0, 6.0),
            -46.0,
        );
    let along = Vec3::new(26.0, -30.0, 12.0);
    transform.translation = start + along * f;
    transform.rotation = Quat::from_rotation_arc(Vec3::Z, along.normalize());
    true
}

/// The Grand Parade at distance, high and unbothered.
fn parade_pose(sim: &Sim, t: f32, i: u8, transform: &mut Transform) -> bool {
    let Some(frac) = sim.parade() else {
        return false;
    };
    let lead = frac.mul_add(300.0, -150.0);
    let x = f32::from(i).mul_add(-11.0, lead);
    if !(-160.0..=160.0).contains(&x) {
        return false;
    }
    let r = if i == 0 {
        3.4
    } else {
        f32::from(i).mul_add(-0.28, 2.4)
    };
    transform.translation = SHIP_MID
        + Vec3::new(
            x,
            t.mul_add(1.3, f32::from(i) * 1.1)
                .sin()
                .mul_add(1.6, f32::from(i).mul_add(2.2, 34.0)),
            -128.0,
        );
    transform.rotation = Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_y(t * 2.0);
    transform.scale = Vec3::splat(r);
    true
}

// ------------------------------------------------------------- the porthole --

/// Aim every sky the standing glass calls for, and dress each pane with
/// its own rectangle of the one its wall shares.
///
/// This is the whole rendering contract in one system:
///
/// 1. **Read the glass.** Every `SkyPane`'s live world pose — its piece
///    rig's, wherever the crew rehung it. A pane the eye stands behind,
///    a pane scaled to nothing, and a pane outside the eye's own frustum
///    are all set aside here: a window nobody can see is a window that
///    costs nothing, which is the only reason the bound in
///    [`MAX_SKIES`] is generous rather than tight.
/// 2. **Gather by wall.** Co-planar panes share one sky ([`plan_skies`]).
/// 3. **Aim.** Park each pooled camera at the eye in its aperture's
///    frame, hand it the off-axis frustum, and re-cut its target to the
///    wall's own glass at [`PANE_DENSITY`].
/// 4. **Dress.** Each pane's material takes the sky as its emissive and
///    the affine remap ([`sub_uv`]) that picks its rectangle out of it.
///    A pane with no sky takes black: no window, no aperture, no camera,
///    no view, and the hull is solid.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // the whole contract, in order (above)
fn aim_skies(
    mut skies: ResMut<Skies>,
    how: Res<Grouping>,
    clock: Res<SkyClock>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    glass: GlassQuery,
    eye: EyeQuery,
    mut cameras: SkyQuery,
    mut floods: FloodQuery,
) {
    let Ok((eye, lens)) = eye.single() else {
        // No eye aboard: nothing to be a hole for.
        skies.lit = 0;
        for (_, mut camera, _, _) in &mut cameras {
            camera.is_active = false;
        }
        for (_, _, glass) in &glass {
            unlit(&mut materials, &glass.0);
        }
        return;
    };
    let at = eye.translation;
    let seen: Frustum = lens.compute_frustum(&GlobalTransform::from(*eye));

    let mut facing_eye: Vec<(u64, Wall, Pane)> = Vec::new();
    let mut in_sight: Vec<Wall> = Vec::new();
    for (entity, pose, glass) in &glass {
        // Glass hung this frame has no world pose yet — the skies are
        // aimed before the propagation that gives it one — and a pane
        // read at the origin would take a sky from the real ones. It is
        // dark for its first frame, as a pane past the pool is.
        if pose.is_added() {
            unlit(&mut materials, &glass.0);
            continue;
        }
        // A window sold, scaled to nothing, is not a hole.
        let Some(pane) = Pane::of(&pose, glass.0.clone()) else {
            unlit(&mut materials, &glass.0);
            continue;
        };
        // A window has a front, and the eye must be in front of it — and
        // it must be somewhere the eye could actually look. A sphere
        // around the glass is the conservative test: it never hides a
        // pane that is really on screen, and it catches every pane on
        // the wall behind the crew's back, which is where the saving is.
        if (at - pane.centre).dot(pane.facing) <= 1e-3 {
            unlit(&mut materials, &glass.0);
            continue;
        }
        let showing = seen.intersects_sphere(
            &Bounds {
                center: pane.centre.into(),
                radius: (pane.half_u + pane.half_v).length(),
            },
            true,
        );
        let id = entity.to_bits();
        let wall = Wall::of(&pane, matches!(*how, Grouping::Pane).then_some(id));
        if showing && !in_sight.contains(&wall) {
            in_sight.push(wall);
        }
        facing_eye.push((id, wall, pane));
    }
    // **A wall in sight is drawn whole.** Every pane of it the eye stands
    // in front of goes into its sky, on screen or not, so the rectangle
    // the sky is cut to is the wall's glass and not the part of it the
    // frame happens to hold. Cut to the panes on screen, the sky re-cut
    // its target to another size whenever a pane of the wall slid in or
    // out at the edge of the frame as the crew turned, and the glass
    // showed the old target's picture for that frame.
    let mut standing: Vec<(u64, Pane)> = Vec::new();
    for (id, wall, pane) in facing_eye {
        if in_sight.contains(&wall) {
            standing.push((id, pane));
        } else {
            unlit(&mut materials, &pane.glass);
        }
    }

    let (plans, dark) = plan_skies(standing, at, *how);
    for pane in &dark {
        unlit(&mut materials, &pane.glass);
    }
    skies.lit = plans.len();
    let dealt = deal(&skies.served, &plans);
    let was = skies.served;
    skies.served = dealt.map(|i| i.map(|i| plans[i].wall));

    for (sky, mut camera, mut projection, mut transform) in &mut cameras {
        let Some(plan) = dealt[sky.0].map(|i| &plans[i]) else {
            camera.is_active = false;
            continue;
        };
        camera.is_active = true;
        transform.translation = at;
        transform.rotation = plan.rot;
        if let Projection::Custom(custom) = &mut *projection
            && let Some(slot) = custom.get_mut::<Aperture>()
        {
            *slot = plan.aperture;
        }
        if plan.size != skies.sizes[sky.0] {
            skies.sizes[sky.0] = plan.size;
            // A dropped handle would mean a sky that no longer exists,
            // which is a slot this loop has already declined to serve.
            drop(images.insert(&skies.images[sky.0], void_target(plan.size)));
        }
        // **A sky dealt a new wall is not worn on its first frame.** What
        // its glass would show is what the sky drew last frame, through
        // the wall it drew then — the camera has only just been turned,
        // and its target, if the new wall is another size, only just
        // re-cut — so the glass of a wall coming into sight is hung dark
        // for that one frame, as a pane past the pool is, rather than
        // flashing another window's view.
        let fresh = was[sky.0] != Some(plan.wall);
        for (pane, uv) in &plan.panes {
            if fresh {
                unlit(&mut materials, &pane.glass);
            } else {
                lit(&mut materials, &pane.glass, &skies.images[sky.0], *uv);
            }
        }
    }

    // The floods ride their own skies' near planes, cut to the aperture
    // exactly. The jump floods every window at once — it is the space
    // between them that lights up, not the glass.
    let heat = clock.heat();
    for (sky, mut quad, mut vis) in &mut floods {
        let Some(plan) = dealt[sky.0].map(|i| &plans[i]) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(if heat > 0.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        let mid = plan.aperture.mid();
        let span = plan.aperture.span();
        quad.translation = Vec3::new(mid.x, mid.y, -plan.aperture.near * 1.001);
        quad.scale = Vec3::new(span.x * 1.02, span.y * 1.02, 1.0);
    }
    let level = heat * heat;
    let (tint, burn) = (
        palette::EERIE_BRIGHT.with_alpha(level * 0.95),
        palette::EERIE_BRIGHT.to_linear() * (level * 3.0),
    );
    // Read before write, like the glass: a jump is a fifth of a second
    // every few legs, and the other 99% of frames have nothing to say.
    let settled = materials
        .get(&skies.flood)
        .is_some_and(|mat| mat.base_color == tint && mat.emissive == burn);
    if !settled && let Some(mut flood) = materials.get_mut(&skies.flood) {
        flood.base_color = tint;
        flood.emissive = burn;
    }
}

/// Hang a sky on a pane: the shared render as emissive, and the affine
/// remap that makes it this pane's rectangle of it.
///
/// The read-before-write is not fussiness — an `Assets` handle taken
/// mutably re-uploads the material, and a window is a thing you stand
/// still and look at, so most frames have nothing to say.
fn lit(
    materials: &mut Assets<StandardMaterial>,
    glass: &Handle<StandardMaterial>,
    sky: &Handle<Image>,
    uv: Affine2,
) {
    let settled = materials.get(glass).is_some_and(|mat| {
        mat.emissive_texture.as_ref() == Some(sky)
            && mat.uv_transform == uv
            && mat.emissive == LinearRgba::WHITE * PANE_GLOW
    });
    if settled {
        return;
    }
    if let Some(mut mat) = materials.get_mut(glass) {
        mat.emissive_texture = Some(sky.clone());
        mat.emissive = LinearRgba::WHITE * PANE_GLOW;
        mat.uv_transform = uv;
    }
}

/// Put a pane out: dark glass, no sky at all. What a sold window, a
/// window on the wall behind you, and a window past the bound all look
/// like, because they are all the same fact.
fn unlit(materials: &mut Assets<StandardMaterial>, glass: &Handle<StandardMaterial>) {
    if materials
        .get(glass)
        .is_some_and(|mat| mat.emissive_texture.is_none())
    {
        return;
    }
    if let Some(mut mat) = materials.get_mut(glass) {
        mat.emissive_texture = None;
        mat.emissive = LinearRgba::BLACK;
        mat.uv_transform = Affine2::IDENTITY;
    }
}

/// One axis of the porthole target, clamped and quantized to a step the
/// texture allocator will not thrash over.
#[allow(clippy::cast_sign_loss)] // the aperture's span is positive by construction
fn pane_texels(raw: f32) -> u32 {
    let stepped = (raw.max(0.0) as u32).div_ceil(8) * 8;
    stepped.clamp(PANE_MIN, PANE_MAX)
}

// ----------------------------------------------------------------- presets --

/// The ship's own glass, in the world: every pane its look hangs. The
/// ship's frame is the world's, so a pane's `at` is where it stands.
fn hull_glass() -> Vec<crate::look::Window> {
    crate::ship::look().panes()
}

/// The pane the `pane` presets stand at: the porthole beside the port
/// airlock, the one every docked station is seen through. Derived, not
/// remembered: it is whichever pane of the hull stands nearest that
/// airlock on the lower deck, so moving the glass moves the shot.
fn porthole() -> Option<crate::look::Window> {
    let airlock = Vec3::new(-5.0, 1.3, 0.0);
    hull_glass()
        .into_iter()
        .filter(|pane| pane.at.y < 2.5)
        .min_by(|a, b| {
            a.at.distance_squared(airlock)
                .total_cmp(&b.at.distance_squared(airlock))
        })
}

/// A `--view` preset standing at the hull's glass: `pane` square on to
/// the porthole beside the port airlock, `pane-port` and `pane-stbd` a
/// stride to either side of it, and `panes` across the well from the
/// glass above it, every pane of that wall's upper deck in one frame.
///
/// Dev tooling, derived like every other preset in the game
/// (`room::preset`): it asks the ship's look where the glass is rather
/// than remembering where it was last time. The two off-centre poses
/// exist to be *compared*: the same pane, two eyes, two cones of space,
/// which is the exterior pass's whole claim.
#[must_use]
pub fn preset(_sim: &Sim, name: &str) -> Option<(Vec3, f32, f32)> {
    let pane = porthole()?;
    let facing = pane.facing.normalize_or_zero();
    let look = |eye: Vec3, at: Vec3| {
        let d = at - eye;
        (eye, (-d.x).atan2(-d.z), d.y.atan2(d.xz().length()))
    };
    // `panes`: the upper-deck glass on the porthole's own wall plane, seen
    // from across the well, which is the one-sky-per-wall law in one
    // frame. The eye stands on the far mezzanine, a storey up.
    if name == "panes" {
        let offset = pane.at.dot(facing);
        let wall: Vec<Vec3> = hull_glass()
            .iter()
            .filter(|other| {
                other.facing.normalize_or_zero().dot(facing) > 0.99
                    && (other.at.dot(facing) - offset).abs() < 0.05
                    && other.at.y > pane.at.y + 1.0
            })
            .map(|other| other.at)
            .collect();
        if wall.is_empty() {
            return None;
        }
        #[allow(clippy::cast_precision_loss)] // a handful of panes
        let mid = wall.iter().copied().sum::<Vec3>() / wall.len() as f32;
        let deck = mid.y - pane.at.y;
        let stand = mid + facing * 8.6;
        return Some(look(
            Vec3::new(stand.x, deck + crate::rig::EYE_HEIGHT, stand.z),
            mid,
        ));
    }
    let aside = match name {
        "pane" => 0.0,
        "pane-port" => -0.95,
        "pane-stbd" => 0.95,
        _ => return None,
    };
    let along = Vec3::Y.cross(facing).normalize_or_zero();
    let stand = pane.at + facing * 1.75 + along * aside;
    let eye = Vec3::new(stand.x, crate::rig::EYE_HEIGHT, stand.z);
    Some(look(eye, pane.at))
}

// ------------------------------------------------------------------ tests --

#[cfg(test)]
mod tests {
    use super::*;
    use space_trucking::sim::{InputFrame, TICK_DT, Vec2 as SimVec2, layout};

    /// A press-and-hold input frame at a world position.
    fn press_at(pos: SimVec2) -> InputFrame {
        InputFrame {
            pointer: pos,
            press: true,
            held: true,
            ..InputFrame::default()
        }
    }

    /// A sim freshly cast off: chart the first POI the dock allows, pull
    /// the launch lever, tick once.
    fn launched(seed: u64) -> Sim {
        let mut sim = Sim::new(seed);
        let ShipState::Docked(at) = sim.ship().state else {
            panic!("a fresh sim starts docked");
        };
        let target = (0..12_u8)
            .find(|&id| id != at && sim.poi_chartable(id))
            .expect("somewhere must be chartable from the starting dock");
        sim.advance(0.0, &press_at(sim.poi_pos(target)));
        sim.advance(
            0.0,
            &press_at(crate::canvas::rect_center(layout::LAUNCH_LEVER)),
        );
        sim.advance(TICK_DT, &InputFrame::default());
        assert!(
            matches!(sim.ship().state, ShipState::Traveling { .. }),
            "the lever should cast off"
        );
        sim
    }

    /// The sim stays the authority: docked hangs a world alongside, the
    /// early leg leaves one astern, and past the handoff one grows ahead.
    #[test]
    fn the_sim_says_which_world_stands_where() {
        let sim = Sim::new(7);
        let parked = slots(&sim);
        assert!(parked[0].1.is_some(), "docked hangs the berth alongside");
        assert!(parked[1].1.is_none() && parked[2].1.is_none());

        let mut sim = launched(7);
        let cast_off = slots(&sim);
        assert!(cast_off[2].1.is_some(), "the origin shrinks astern");
        let ShipState::Traveling { leg_ticks, .. } = sim.ship().state else {
            unreachable!("launched() travels");
        };
        sim.fast_forward(leg_ticks / 2);
        let midway = slots(&sim);
        assert!(midway[1].1.is_some(), "midway the destination grows ahead");
        assert!(midway[2].1.is_none(), "and the origin is gone");
    }

    /// The destination cubes in and the origin squares away — the painted
    /// sky's growth curves, kept, because they carried the leg's shape.
    #[test]
    fn the_destination_arrives_all_at_once() {
        let (_, early) = world_pose(Slot::Ahead, 0.5);
        let (_, late) = world_pose(Slot::Ahead, 1.0);
        assert!(
            early < late * 0.2,
            "half a leg past the handoff must still read empty: {early} vs {late}"
        );
        let (_, cast) = world_pose(Slot::Astern, 0.0);
        let (_, gone) = world_pose(Slot::Astern, 1.0);
        assert!(
            cast > 40.0 && gone < 0.01,
            "the origin must leave: {cast} -> {gone}"
        );
    }

    /// A paused world looks paused: the clocks latch cues and hold.
    #[test]
    fn a_paused_world_holds_its_sky_still() {
        let mut sim = launched(7);
        let mut clock = SkyClock::default();
        clock.update(0.5, &sim);
        let running = (clock.t, clock.run, clock.speed);
        assert!(
            running.0 > 0.0 && running.2 > 0.0,
            "under way, the sky moves"
        );
        sim.advance(
            0.0,
            &InputFrame {
                toggle_pause: true,
                ..InputFrame::default()
            },
        );
        assert!(sim.is_paused(), "the toggle should pause the sim");
        clock.update(0.5, &sim);
        assert_eq!(
            (clock.t, clock.run, clock.speed),
            running,
            "a paused world must hold every phase"
        );
    }

    /// The jump floods and fades squared, inside the half-second law.
    #[test]
    fn the_jump_floods_and_fades() {
        let mut clock = SkyClock {
            jump: JUMP_LEN,
            ..SkyClock::default()
        };
        assert!((clock.heat() - 1.0).abs() < 1e-6);
        let sim = Sim::new(7);
        clock.update(JUMP_LEN * 0.5, &sim);
        assert!(
            (0.4..0.6).contains(&clock.heat()),
            "half spent: {}",
            clock.heat()
        );
        clock.update(JUMP_LEN, &sim);
        assert!(clock.heat() <= 0.0, "the flood must end inside the law");
    }

    // ------------------------------------------------ the stars hold still --

    /// Where a point of the void lands in a sky's own image, as the
    /// texture coordinate a pane samples it at: `u` across from the left,
    /// `v` down from the top, because a render target's first row is the
    /// top of its frame.
    fn image_uv(plan: &SkyPlan, eye: Vec3, at: Vec3) -> Vec2 {
        let view = plan.rot.inverse() * (at - eye);
        let clip = plan.aperture.get_clip_from_view() * view.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        (Vec2::new(ndc.x, -ndc.y) + 1.0) * 0.5
    }

    /// The glass's own face, as the skin's unit cube draws it: the map
    /// from a texture coordinate on its +Z face (the one turned to the
    /// crew) to the point of the cube that coordinate is painted on, on
    /// the glass's middle plane. Read off Bevy's own mesh, not
    /// remembered, because which way a primitive's UVs run is exactly the
    /// fact that went wrong once.
    fn glass_face() -> impl Fn(Vec2) -> Vec3 {
        use bevy::mesh::VertexAttributeValues as Values;
        let mesh = Mesh::from(Cuboid::new(1.0, 1.0, 1.0));
        let (
            Some(Values::Float32x3(at)),
            Some(Values::Float32x3(normal)),
            Some(Values::Float32x2(uv)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
            mesh.attribute(Mesh::ATTRIBUTE_UV_0),
        )
        else {
            panic!("a cuboid has positions, normals and uvs");
        };
        let face: Vec<(Vec3, Vec2)> = at
            .iter()
            .zip(normal)
            .zip(uv)
            .filter(|((_, n), _)| Vec3::from(**n).z > 0.5)
            .map(|((p, _), t)| (Vec3::from(*p), Vec2::from(*t)))
            .collect();
        let (p0, t0) = face[0];
        let &(p1, t1) = face
            .iter()
            .find(|(_, t)| (t.y - t0.y).abs() < 1e-6 && (t.x - t0.x).abs() > 0.5)
            .expect("a face has an edge along u");
        let &(p2, t2) = face
            .iter()
            .find(|(_, t)| (t.x - t0.x).abs() < 1e-6 && (t.y - t0.y).abs() > 0.5)
            .expect("a face has an edge along v");
        move |t: Vec2| {
            let p = p0
                + (p1 - p0) * ((t.x - t0.x) / (t1.x - t0.x))
                + (p2 - p0) * ((t.y - t0.y) / (t2.y - t0.y));
            Vec3::new(p.x, p.y, 0.0)
        }
    }

    /// **A wall keeps its sky while it stays in sight.** Dealt once from
    /// the hold, then again with the nearest wall gone from the frame —
    /// as it is when the crew turns their head away from it — every other
    /// wall is drawn by the sky that drew it before, and when the wall
    /// comes back it takes a sky left free without moving anybody else.
    #[test]
    fn a_wall_keeps_its_sky_while_it_stays_in_sight() {
        let (_, board) = boards().into_iter().next().expect("the ship's glass");
        let eye = Vec3::new(0.0, crate::rig::EYE_HEIGHT, 3.0);
        let standing = |skip: Option<Wall>| -> Vec<(u64, Pane)> {
            board
                .iter()
                .enumerate()
                .filter(|(_, (_, pane))| (eye - pane.centre).dot(pane.facing) > 1e-3)
                .filter(|(_, (_, pane))| Some(Wall::of(pane, None)) != skip)
                .map(|(i, (_, pane))| (i as u64, pane.clone()))
                .collect()
        };
        let walls = |plans: &[SkyPlan], dealt: [Option<usize>; MAX_SKIES]| {
            dealt.map(|i| i.map(|i| plans[i].wall))
        };
        let (first, _) = plan_skies(standing(None), eye, Grouping::Wall);
        assert!(first.len() >= 3, "the hold sees too little glass to test");
        let before = walls(&first, deal(&[None; MAX_SKIES], &first));
        let gone = first[0].wall;
        let (second, _) = plan_skies(standing(Some(gone)), eye, Grouping::Wall);
        let during = walls(&second, deal(&before, &second));
        for (slot, (was, now)) in before.iter().zip(&during).enumerate() {
            if *was != Some(gone)
                && was.is_some_and(|wall| second.iter().any(|plan| plan.wall == wall))
            {
                assert_eq!(was, now, "sky {slot} changed walls when another left");
            }
        }
        let (third, _) = plan_skies(standing(None), eye, Grouping::Wall);
        let after = walls(&third, deal(&during, &third));
        // The pool is the pool: a wall nearer than the farthest one drawn
        // takes that one's place when the pool is full, and the far wall
        // goes dark. Every wall still drawn is drawn by its own sky.
        for (slot, (was, now)) in during.iter().zip(&after).enumerate() {
            if was.is_some_and(|wall| third.iter().any(|plan| plan.wall == wall)) {
                assert_eq!(was, now, "sky {slot} changed walls when another came back");
            }
        }
        assert!(
            after.contains(&Some(gone)),
            "the wall that came back has no sky"
        );
    }

    /// Every pane a crew could stand among, hung exactly where
    /// `look::spawn` hangs it: the ship's own glass, and for each host
    /// the ship's glass beside that host's, berthed in its own slot —
    /// which is every set of windows that is ever lit at once.
    fn boards() -> Vec<(String, Vec<(GlobalTransform, Pane)>)> {
        use space_trucking::sim::hosts::HOSTS;
        use space_trucking::sim::room::Rooms;
        let hang = |look: &crate::look::Look, frame: &Transform| {
            look.panes()
                .iter()
                .filter_map(|window| {
                    let pose = GlobalTransform::from(window.pose(frame));
                    Pane::of(&pose, Handle::default()).map(|pane| (pose, pane))
                })
                .collect::<Vec<_>>()
        };
        let ship = hang(
            crate::look::of(None),
            &crate::room::frame(space_trucking::sim::SHIP),
        );
        let mut boards = vec![("ship".to_owned(), ship.clone())];
        for host in HOSTS {
            let frame = crate::room::frame(Rooms::slot_for(host.role()));
            let own = hang(crate::look::of(Some(host)), &frame);
            if !own.is_empty() {
                boards.push((
                    format!("{host:?}"),
                    ship.iter().cloned().chain(own).collect(),
                ));
            }
        }
        boards
    }

    /// **The stars hold still.** A star is at infinity, so from wherever
    /// the crew stands, the point of the glass it is painted on must lie
    /// on the line from the eye toward it: walk, crouch, press your nose
    /// to the pane, and it stays put in the world while the window frame
    /// slides across it. Turning the head cannot move it either, because
    /// the head is not in this sum at all.
    ///
    /// Checked end to end, on the real thing: every pane of every space,
    /// hung by the function that hangs it, gathered into skies by the
    /// grouping law from dozens of eyes (square on, to either side, high,
    /// low, a hand's breadth off the glass, across the room), every pane
    /// each plan serves, at points across its face. For each, the ray
    /// from the eye through that point of the glass is followed out to the
    /// deep field's shell, projected through the sky's own aperture into
    /// its image, and compared with what the pane's own remap reads at
    /// that point of its face — through the cube's real texture
    /// coordinates, read off the mesh. Any of the ways a portal goes
    /// wrong (a flipped or mirrored face, two walls taken for one, a pane
    /// borrowing a sky aimed through some other hole, a frustum cut at the
    /// wrong place) puts a star somewhere the ray does not go, and shows
    /// up here as a texel count.
    #[test]
    fn a_star_holds_still_through_every_pane_from_every_eye() {
        let face = glass_face();
        let samples = [
            Vec2::new(0.5, 0.5),
            Vec2::new(0.1, 0.12),
            Vec2::new(0.9, 0.2),
            Vec2::new(0.15, 0.88),
            Vec2::new(0.8, 0.95),
        ];
        let mut faults: Vec<String> = Vec::new();
        let mut checked = 0_usize;
        for (name, board) in boards() {
            assert!(!board.is_empty(), "{name} hangs no glass at all");
            for (_, target) in &board {
                let across = Vec3::Y.cross(target.facing).normalize_or(Vec3::X);
                let up = target.facing.cross(across);
                for depth in [0.25, 1.1, 3.4] {
                    for side in [-1.3, 0.0, 0.9] {
                        for rise in [-0.7, 0.0, 0.6] {
                            let eye =
                                target.centre + target.facing * depth + across * side + up * rise;
                            let standing: Vec<(u64, Pane)> = board
                                .iter()
                                .enumerate()
                                .filter(|(_, (_, pane))| {
                                    (eye - pane.centre).dot(pane.facing) > 1e-3
                                })
                                .map(|(i, (_, pane))| (i as u64, pane.clone()))
                                .collect();
                            let (plans, _) = plan_skies(standing, eye, Grouping::Wall);
                            for plan in &plans {
                                for (pane, uv) in &plan.panes {
                                    let (pose, _) = board
                                        .iter()
                                        .find(|(_, p)| p.centre == pane.centre)
                                        .expect("a served pane is a hung pane");
                                    for &at in &samples {
                                        let glass = pose.transform_point(face(at));
                                        let toward = (glass - eye).normalize();
                                        let star = eye + toward * STAR_SHELL;
                                        let want = image_uv(plan, eye, star);
                                        let got = uv.transform_point2(at);
                                        checked += 1;
                                        // A texel of the coarsest sky.
                                        if (got - want).abs().max_element() > 1.0 / 256.0 {
                                            faults.push(format!(
                                                "{name}: pane at {:.2} facing {:.2}, eye {eye:.2}, \
                                                 face {at}: drawn at {got:.3}, belongs at {want:.3}",
                                                pane.centre, pane.facing
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(checked > 100_000, "the check must actually look: {checked}");
        let shown = faults.len().min(12);
        assert!(
            faults.is_empty(),
            "{} of {checked} star sightings land off their ray, e.g.:\n{}",
            faults.len(),
            faults[..shown].join("\n")
        );
    }

    /// **Every pane faces its own crew.** A window has a front, and the
    /// sky is only drawn for an eye standing before it; glass hung facing
    /// out of its space is a window nobody aboard can ever see out of —
    /// black from every eye, which reads as "the stars are broken" just as
    /// surely as stars that swim. The floor the crew walks (the middle
    /// of the space's charts) must be in front of every pane glazed into
    /// it — a wall's window and the hermitage's crack at the back of its
    /// grotto alike, the latter standing well past the charts it looks
    /// back over.
    #[test]
    fn every_pane_looks_into_its_own_space() {
        use space_trucking::sim::hosts::HOSTS;
        use space_trucking::sim::room::Rooms;
        let sim = Sim::new(7);
        let ship = crate::room::Placed::of(sim.rooms(), space_trucking::sim::SHIP)
            .expect("the ship is a space");
        let hosts = HOSTS.into_iter().filter_map(|host| {
            let net = host.net()?;
            let id = Rooms::slot_for(host.role());
            Some(crate::room::Placed {
                id,
                host: Some(host),
                net,
                frame: crate::room::frame(id),
                charts: crate::room::charts(id, net),
            })
        });
        let mut faults = Vec::new();
        for placed in std::iter::once(ship).chain(hosts) {
            let (lo, hi) = placed.bounds();
            for window in crate::look::of(placed.host).panes() {
                let pose = window.pose(&placed.frame);
                let facing = pose.rotation * Vec3::Z;
                // Hung the way it was declared, by a true rotation: a
                // skylight or a well's floor (facing straight up) is a
                // pane too, and once came out of a degenerate frame tilted
                // and shrunk.
                let declared = placed.frame.rotation * window.facing.normalize();
                if !pose.rotation.is_normalized() || facing.dot(declared) < 0.999 {
                    faults.push(format!(
                        "{:?}: pane at {:.2} declared facing {declared:.2}, hung facing {facing:.2}",
                        placed.host, pose.translation,
                    ));
                }
                let floor = (lo + hi) * 0.5;
                if (floor - pose.translation).dot(facing) <= 0.0 {
                    faults.push(format!(
                        "{:?}: pane at {:.2} turns its back on {lo:.2}..{hi:.2}",
                        placed.host, pose.translation,
                    ));
                }
            }
        }
        assert!(
            faults.is_empty(),
            "glass facing the void:\n{}",
            faults.join("\n")
        );
    }

    // ------------------------------------------------------ the hulls --

    /// Every host's shell wraps its own dressing, seen from outside: no
    /// prop that stands about the place (its middle within the reach of
    /// the charts across the floor, at any height) pokes out through the
    /// plate, and nothing at all reaches past the mouth's face toward the
    /// docked ship. Worked in each space's own frame, mouth to +Z.
    #[test]
    fn every_hull_encloses_its_hosts_dressing() {
        use space_trucking::sim::hosts::HOSTS;
        use space_trucking::sim::room::Rooms;
        const SLACK: f32 = 0.01;
        let mut faults = Vec::new();
        for host in HOSTS {
            let Some(net) = host.net() else {
                continue;
            };
            let id = Rooms::slot_for(host.role());
            let placed = crate::room::Placed {
                id,
                host: Some(host),
                net,
                frame: crate::room::frame(id),
                charts: crate::room::charts(id, net),
            };
            let to_local = placed.frame.compute_affine().inverse();
            let local = |(a, b): (Vec3, Vec3)| {
                let (a, b) = (to_local.transform_point3(a), to_local.transform_point3(b));
                (a.min(b), a.max(b))
            };
            let (hull_lo, hull_hi) = local(hull_box(&placed));
            let (chart_lo, chart_hi) = local(placed.bounds());
            let look = crate::look::of(Some(host));
            let switched = look.switches.iter().flat_map(|s| s.on.iter().chain(s.off));
            let jolted = look.flashes.iter().flat_map(|f| f.kick.iter());
            for prop in look.props.iter().chain(switched).chain(jolted) {
                let Some((lo, hi)) = prop.extent() else {
                    continue;
                };
                let mid = ((lo + hi) * 0.5).xz();
                let about = mid.cmpge(chart_lo.xz() - DRESS_REACH).all()
                    && mid.cmple(chart_hi.xz() + DRESS_REACH).all();
                let through =
                    (lo - hull_lo).min_element() < -SLACK || (hull_hi - hi).min_element() < -SLACK;
                if hi.z > hull_hi.z + SLACK || (about && through) {
                    faults.push(format!(
                        "{host:?}: {} at {lo:.2}..{hi:.2} outside {hull_lo:.2}..{hull_hi:.2}",
                        prop.asset
                    ));
                }
            }
        }
        assert!(
            faults.is_empty(),
            "props through the hull:\n{}",
            faults.join("\n")
        );
    }
}
