//! The cabin itself: an enclosed box with flavor, per DESIGN.md's first
//! pass. **The hull owns no panels at all now** — the star tank, the
//! launch handle, and the readings are cargo, and the last fixed panel
//! (the console face, with its toggle plate and hangar strip) came off
//! this pass; its meta-controls live in the `Esc` menu (`crate::menu`),
//! which is overlay, not room. What the ship itself owns is the walkable
//! cargo bay: the sim's room net — an 8×7 floor inside four walls a full
//! storey tall — unfolded onto the whole hull at furniture scale
//! (docs/BAY.md), worked from roam with the crosshair instead of from a
//! focus pose.
//!
//! Two camera postures. **Roaming**: a conventional first-person walk —
//! pointer locked, mouse to look, WASD to move, a crosshair dot; aim at
//! an instrument and its own rig invites with a glint frame
//! (`pieces::hover_glint`). **Focused**: click (or `E`) and the camera
//! glides to that station's viewpoint — wherever the cargo carrying it
//! happens to hang — the cursor frees, and precise sim interaction
//! happens exactly as in 2D. `Esc`, right-click, or `E` steps back out.
//! The camera never trails the cursor — deliberate moves only, nothing
//! to get seasick over.
//!
//! The ship's structure is derived from its charts (`room::shell`) and
//! dressed by its look (`crate::ship`); nothing here cuts a hull. Focus
//! viewpoints are fitted from the live surfaces' extents and the
//! camera's FOV, so a station that rides a crate takes its pose with it.
//!
//! Also home to the pixel crunch (a 480×270 nearest-neighbour target —
//! "smoothing off" applied to the whole world) and the shared low-poly
//! material [`Skin`].

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Hdr, RenderTarget};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

#[cfg(test)]
use space_trucking::sim::room::SHIP;

use crate::palette;
use crate::surface::{SimSurface, Station};

/// The crunch target, in pixels. The window upscales this without
/// smoothing; hard pixel edges everywhere. One knob, like the 2D CRUNCH.
pub const CRUNCH_W: u32 = 480;
pub const CRUNCH_H: u32 = 270;

/// Vertical field of view, radians, of the 16:9 design frame. Focus-distance
/// math depends on it, so it is pinned here rather than left to the
/// projection default. A window squarer than 16:9 opens it ([`fov_for`]).
const FOV: f32 = 0.9;

/// **The crunch's size for a window of `window` pixels**: the 16:9
/// design frame, [`CRUNCH_W`] by [`CRUNCH_H`], grown on whichever axis
/// the window has more of — wider for an ultrawide, taller for a 4:3 —
/// at the same texel size. Never stretched, never cropped: the design
/// frame is always whole inside it (`crate::outline`'s `fit`).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a window's pixels
pub fn crunch_size(window: Vec2) -> UVec2 {
    let design = CRUNCH_W as f32 / CRUNCH_H as f32;
    let aspect = window.x / window.y;
    if !aspect.is_finite() || aspect <= 0.0 {
        return UVec2::new(CRUNCH_W, CRUNCH_H);
    }
    if aspect >= design {
        UVec2::new((CRUNCH_H as f32 * aspect).round() as u32, CRUNCH_H)
    } else {
        UVec2::new(CRUNCH_W, (CRUNCH_W as f32 / aspect).round() as u32)
    }
}

/// The vertical field of view that shows a crunch of `size` texels at the
/// design frame's texel size: [`FOV`] where the crunch is the design
/// frame's height, opened to keep the design frame's width where the
/// crunch is taller.
#[must_use]
pub fn fov_for(size: UVec2) -> f32 {
    let design = CRUNCH_W as f32 / CRUNCH_H as f32;
    let aspect = size.x as f32 / size.y.max(1) as f32;
    if aspect >= design {
        FOV
    } else {
        2.0 * ((FOV * 0.5).tan() * design / aspect).atan()
    }
}

/// Roaming eye height and walk envelope (an AABB the camera may occupy;
/// clear of every slab by construction, asserted by test). The envelope
/// stops short of the bay's floor plates: cargo is walked *up to*, never
/// stood on.
pub const EYE_HEIGHT: f32 = 1.5;

/// A body's eye height sitting down: the pilot in the helm's chair
/// (`crate::helm::seated_eye`). The lowest a focus pose may put the eye
/// over the deck, less a lean ([`pose_is_aboard`]).
pub const SEATED_EYE: f32 = 1.3;

/// How far the eye may drop below [`SEATED_EYE`] or rise past
/// [`EYE_HEIGHT`] in a focus pose: a lean in, a stretch up — a body
/// bending to an instrument, never a camera on a boom.
const LEAN_IN: f32 = 0.15;

// The room grid made the whole floor walkable ground — cargo stands
// among the walker now, not beyond a strip — so the envelope spans the
// room up to body clearance at the walls. The clamp is collision
// with the HULL and nothing else: cargo has no body to bump, and the
// placement law no longer reserves a lane for one either.
// The cabin's own box is AUTHORED, because its hull is; every attached
// room derives its own from its pose, and the doorways join them
// (`room::walk_boxes`).
// The front edge used to stop 0.59 short of the front floor row, on the
// old front wall's account — the wall stood half a metre forward of the
// cabin's floor box across a gutter nothing could reach, and the
// envelope had to clear the wall rather than the room. The gutter went
// with the front wall, so this reaches the front row with the same
// clearance the aft row gets, and `walk_envelope_covers_the_floor` now
// asserts the whole deck is standable rather than merely near.
pub const WALK_SPEED: f32 = 2.1;

/// Holding `Shift` while walking: a brisk trot for crossing the bigger
/// hosts, where a cabin-sized pace made every errand a slog. `Shift`
/// is already the lift and quick-move's modifier with the wheel and the
/// click (`keys::GAME`); with `WASD` down it can only mean hurry.
pub const RUN_SPEED: f32 = 4.2;

/// How fast the eye eases onto a floor it has stepped onto, in metres a
/// second ([`stride`]): a sill or a kerb, the step between two floors. A
/// ramp never asks it for anything — the eye rides a ramp exactly — and
/// neither does a doorway: the stoop retired with the hatches it was cut
/// for, and every doorway now clears a standing head.
pub const CLIMB_RATE: f32 = 3.4;
const LOOK_SPEED: f32 = 0.0026;
pub const PITCH_LIMIT: f32 = 1.35;

// ---- The bay: the hold grid unfolded onto the aft of the cabin ----

/// **The cargo cell's edge, in metres** — square cells at furniture
/// scale. A quarter of the structural kit's 2.5 m module, so a wall panel
/// is four cells and the charts and the plating line up (docs/SHIP.md).
pub const BAY_CELL: f32 = 0.625;

/// The decal ladder: everything drawn flat over a chart quad sits at a
/// named rung along the chart's inward normal, and the z-fight test
/// (`pieces::tests::the_decal_ladder_never_z_fights`) keeps every rung
/// a depth-safe step from its neighbours — the playtest's shimmering
/// doormat is the defect class this retires. Flat paints on the ladder
/// keep their meshes ≤ [`layer::SKIN`] thick so rungs, not luck, decide
/// what draws over what.
///
/// **A reading gets a rung.** Adding one means adding a rung and naming
/// it in the ladder test, which fails the build rather than the eye.
pub mod layer {
    /// Laid coverings' base; a rug's pile rises `RUG_THICK` above it.
    pub const LAID: f32 = 0.014;
    /// The footprint patch: the plate under the berth a carry previews.
    pub const HINT: f32 = 0.030;
    /// The footprint patch's refusal slash.
    pub const SLASH: f32 = 0.034;
    /// The violation flash frame.
    pub const FLASH: f32 = 0.038;
    /// The violation glyph bars.
    pub const GLYPH: f32 = 0.042;
    /// Minimum step between occupied rungs that stays fight-free at
    /// room distances in the depth buffer. Consumed by the ladder test
    /// (`pieces::tests`), which is its whole job.
    #[allow(dead_code)]
    pub const STEP: f32 = 0.004;
    /// Maximum mesh thickness for a flat paint riding a rung.
    pub const SKIN: f32 = 0.0015;
}

/// How far the roaming crosshair can grab or place, in world units —
/// arm's length plus a step, so bay work happens near the body and the
/// far half of the room stays a view, not a reach.
pub const REACH: f32 = 2.0;

// ---- The burner is a room now ----
//
// The incinerator used to be an annex carved off the starboard wall, with
// its own hand-measured chamber, its own doorway constants, and four
// hazard tiles bound to a rail. It is an ordinary room attached at an
// ordinary port (docs/ROOMS.md, "The burner room"), so its box, its
// doorway, and its Consume-tiled deck all come out of the lattice like
// everybody else's, and the AIR_* constants retired with the annex they
// measured. What is left of the airlock module is the furnace's own
// flavour: the firebox glass and the doorway beacon.

/// Focus glide length, seconds. A camera move is feedback: it answers a
/// click and finishes fast.
const GLIDE: f32 = 0.38;

/// Margin factor when fitting a panel into the focused view.
const FIT_MARGIN: f32 = 1.14;

/// How far a physical panel plate extends past its mapped quad. Nothing
/// on the hull wears one any more; the instruments' own rigs keep the
/// margin, and [`focus_pose`] still frames by it.
const PLATE_MARGIN: f32 = 0.03;

// **No panel list.** There used to be one — `panels()` — naming the sim
// regions screwed to the cabin's walls. It is gone, and the emptiness is
// the point: the hold unfolded into the bay ([`bay`]), the instruments
// became cargo (`Station::Map` and `Station::Lever` ride their pieces'
// cells, `pieces::instrument_surface`), the barter counter left with the
// interface it belonged to (docs/ROOMS.md), and the console face left
// with the last controls that were only ever *about* the game rather
// than in it (`crate::menu`). A hull that owns no screens is the ship
// this game was always describing: everything you can read, you can
// also carry, sell, or lose.

/// The cabin's six mapped surfaces: the room net unfolded like an opened
/// box. The first `sim::room::COURSES` rows stand on the aft wall (row 0
/// the cornice, which meets the deckhead), the next seven fold onto the
/// deck and the two side walls, the last `COURSES` stand on the front
/// wall, and the ceiling chart folds on past the starboard cornice. Sim
/// +x runs to the player's right when facing the aft wall; every seam is
/// watertight by test. Cursor rays from roam project through these
/// exactly as focus cursors project through panels, so the sim keeps
/// every ruling.
///
/// Every room folds this way now ([`crate::room::charts`]); the cabin is
/// simply the room you start in, at the lattice origin. This wrapper is
/// what the geometry tests and the fittings measure against.
#[cfg(test)]
#[must_use]
pub fn bay() -> Vec<(Station, SimSurface)> {
    crate::room::charts(SHIP, space_trucking::sim::hosts::ship())
}

// ---- Structural geometry as data ----

// ---- The camera rig ----

/// A focused viewpoint. Two of them, and **both ride cargo**: the face
/// that used to make a third came off the wall this pass, and its
/// controls are overlay now (`crate::menu`). A focus is a thing you own,
/// not a thing the ship came with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Tank,
    Lever,
}

impl Focus {
    /// Which focus a station belongs to. The bay surfaces have none —
    /// cargo is worked from roam, crosshair-first, and the camera never
    /// glides for it — and a standing rig's own face is bay surface
    /// that happens to travel with its piece.
    #[must_use]
    pub const fn of(station: Station) -> Option<Self> {
        match station {
            Station::Map => Some(Self::Tank),
            Station::Lever => Some(Self::Lever),
            Station::Chart(_) | Station::Fixture | Station::Standing => None,
        }
    }
}

/// Camera state machine.
#[derive(Clone, Copy, Debug)]
pub enum Mode {
    /// First-person roam: pointer locked, WASD + mouse look.
    Roam,
    /// Gliding toward a focus viewpoint.
    ToFocus {
        focus: Focus,
        from: (Vec3, Quat),
        t: f32,
    },
    /// Parked at a focus viewpoint; the cursor is free and the sim
    /// receives pointer interaction.
    Focused { focus: Focus },
    /// Gliding back to the roaming pose.
    ToRoam { from: (Vec3, Quat), t: f32 },
}

/// The camera rig: roaming pose plus the current mode.
#[derive(Resource)]
pub struct CameraRig {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub mode: Mode,
    /// Roam-mode cursor parking: `Esc` frees the OS cursor (to reach
    /// other windows); the next click on the game reclaims it.
    pub parked: bool,
    /// Dev tooling only (`--view drydock`): let the cabin camera see the
    /// void layer too, so the ship's own exterior shells can be looked
    /// at from outside. Never set in play.
    pub drydock: bool,
}

impl CameraRig {
    /// Boot pose: standing mid-cabin, facing the wraparound.
    #[must_use]
    pub fn boot(view: Option<Focus>) -> Self {
        Self {
            pos: Vec3::new(0.0, EYE_HEIGHT, 0.9),
            yaw: 0.0,
            pitch: -0.12,
            mode: view.map_or(Mode::Roam, |focus| Mode::Focused { focus }),
            parked: false,
            drydock: false,
        }
    }

    /// Whether the sim should receive pointer interaction this frame.
    #[must_use]
    pub const fn interactive(&self) -> bool {
        matches!(self.mode, Mode::Focused { .. })
    }

    /// Whether the player is actively roaming: first-person, cursor
    /// locked, crosshair live — the regime the bay is worked in.
    #[must_use]
    pub const fn roaming(&self) -> bool {
        matches!(self.mode, Mode::Roam) && !self.parked
    }

    fn roam_rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }
}

/// The pose a focus parks at: ONE panel's extents fitted to the camera
/// FOV, eyed along that panel's normal, up running up-panel.
///
/// The surfaces are whatever is standing right now, not a fixed list:
/// an instrument's station rides its cargo, so its pose is its berth's
/// (BAY.md, "Focus poses become relative to the instrument's berth").
/// `None` when nothing carries that station — jettisoned, sold, or in
/// the player's own hands — and the caller falls back to roam.
///
/// **One instrument, never a group.** This used to widen the fit until
/// it framed *every* face carrying the station at once, on the reading
/// that "the station is the instrument, not the piece". That reading
/// died with the singleton ship. A station rides cargo, cargo lives in
/// rooms, and a room that came alongside can put a second one of your
/// instruments a whole hull away — a market's shelf stocks a chart tank
/// like it stocks anything else (`barter::stock_kind`), and the fit then
/// centred itself between two rooms and parked the eye in the hull
/// between them, looking at neither. So the fit takes the ONE face
/// nearest `from` — the body's own standing position, which is the
/// instrument the player walked up to and clicked — and frames that.
/// Two tanks on one wall now focus the one you are in front of, which is
/// the one you asked for either way.
#[must_use]
pub fn focus_pose(
    focus: Focus,
    panels: &[(Station, SimSurface)],
    from: Vec3,
) -> Option<(Vec3, Quat)> {
    let face = panels
        .iter()
        .filter(|(station, _)| Focus::of(*station) == Some(focus))
        .map(|(_, surface)| surface)
        .min_by(|a, b| {
            a.center
                .distance_squared(from)
                .total_cmp(&b.center.distance_squared(from))
        })?;
    let v = face.half_v.normalize();
    let half_w = face.half_u.length() + PLATE_MARGIN;
    let half_h = face.half_v.length() + PLATE_MARGIN;
    let aspect = CRUNCH_W as f32 / CRUNCH_H as f32;
    let half_hfov = ((FOV * 0.5).tan() * aspect).atan();
    let distance =
        (half_w * FIT_MARGIN / half_hfov.tan()).max(half_h * FIT_MARGIN / (FOV * 0.5).tan());
    let eye = face.center + face.normal() * distance;
    let look = Transform::from_translation(eye).looking_at(face.center, -v);
    Some((eye, look.rotation))
}

/// **The camera stands where a body could stand.** A focus pose that
/// lands outside every room is not a view, it is a wall — and a player
/// looking at the inside of a hull plate has no way to know the state
/// machine thinks everything is fine. Any pose this refuses is treated
/// exactly like an instrument that was carried off: there is no focus,
/// and [`pose`] walks back to roam.
///
/// **And at a body's height over that ground**, seated to standing give
/// or take a lean ([`SEATED_EYE`], [`EYE_HEIGHT`], [`LEAN_IN`]). Being
/// over *some* floor in plan was the whole law once, and it passed the
/// old chart table's pose: fitted along glass that lay nearly flat, the
/// eye parked two and a half metres over the bridge deck, hovering above
/// the table — over ground, and nowhere a person could put their head.
///
/// The law is stated here rather than assumed by [`focus_pose`]'s
/// arithmetic, because arithmetic is what put the camera in the wall.
#[must_use]
pub fn pose_is_aboard(envelope: &crate::room::Envelope, eye: Vec3) -> bool {
    envelope.bears(eye, (SEATED_EYE - LEAN_IN)..=(EYE_HEIGHT + LEAN_IN))
}

/// Every live surface as a plain pair, for the pose maths — the
/// instruments' stations move, so the fit reads the world instead of a
/// constant.
fn live_panels(
    surfaces: &Query<(&Station, &SimSurface), Without<CabinCamera>>,
) -> Vec<(Station, SimSurface)> {
    surfaces
        .iter()
        .map(|(station, surface)| (*station, *surface))
        .collect()
}

/// The furnace's own lights-out floor, as a `wear::worn` glow level.
///
/// Read against the brass hardware's 0.22 of its own role: a hair
/// brighter, because a room whose every cell will destroy what stands on
/// it has to be findable from the doorway of a dark ship, and because
/// [`palette::EMBER`] over the tape's dark stripes is half a stripe of
/// glow rather than a whole face of it. Still under any real lamp: put
/// one sconce in the chamber and the tape reads as tape again.
const EMBER_FLOOR: f32 = 0.30;

/// Shared meshes and materials for the worn-metal family. Views make
/// their own phosphors; the metal is communal. Nothing ships unweathered:
/// the broad surfaces carry `wear`'s deterministic multiplier textures —
/// the 2D console's scuffed panels, grown a dimension.
#[derive(Resource)]
pub struct Skin {
    /// The hull's own worn plate: the derived shell's walls.
    pub hull: Handle<StandardMaterial>,
    pub plate: Handle<StandardMaterial>,
    /// Desk-class metal: brushed, scuffed where hands and crates live.
    pub desk: Handle<StandardMaterial>,
    /// Painted hazard stripes for accent strips — and, in the tile
    /// vocabulary, the one class allowed to wear them (`room::tiles`).
    /// Stripes are `Consume`'s alone and `Consume` is the furnace's
    /// alone, so this handle is the furnace's iron: see the ember floor
    /// it is built with.
    pub hazard: Handle<StandardMaterial>,
    pub plate_shade: Handle<StandardMaterial>,
    pub socket: Handle<StandardMaterial>,
    pub brass: Handle<StandardMaterial>,
    pub cube: Handle<Mesh>,
}

impl Skin {
    /// Bake the whole skin. `pub(crate)` because a guard that stamps a
    /// real rig has to hand the builders a real one: the parts a kind
    /// draws are cut against these handles, and a stand-in skin would be
    /// a stand-in rig.
    pub(crate) fn build(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        images: &mut Assets<Image>,
    ) -> Self {
        let book = crate::wear::bake(images);
        let metal = |color: Color| StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.92,
            metallic: 0.15,
            ..default()
        };
        Self {
            hull: crate::wear::worn(materials, &book.hull, palette::HULL, 4.0, 0.92, 0.15, None),
            plate: crate::wear::worn(
                materials,
                &book.plate,
                palette::PLATE,
                2.0,
                0.92,
                0.15,
                None,
            ),
            desk: crate::wear::worn(materials, &book.desk, palette::PLATE, 2.0, 0.9, 0.15, None),
            // **Warm iron.** Hazard tape is the furnace's and nobody
            // else's, and the furnace is the one riding room that owns
            // no lamp at all — its light is whatever the crew last fed
            // it. Bank no stoke and the chamber was a black frame: the
            // hopper, the cornices and the fire door were all there and
            // none of them was findable, which is a hazard room that
            // cannot warn anybody. So its tape keeps the same
            // lights-out floor the brass below keeps, in ember rather
            // than brass, because what is banked in there is fire.
            //
            // This is emissive paint and not a lumen: it lights its own
            // face and nothing else, so the lamps-are-cargo law stands
            // exactly as written (docs/BAY.md — the clause that gives
            // the etchings and the hardware a radium glow is this same
            // clause). The fire's own `PointLight` is still the only
            // light the room ever gets, and it is still cargo, burning.
            hazard: crate::wear::worn(
                materials,
                &book.hazard,
                palette::GLINT,
                2.0,
                0.85,
                0.0,
                Some((palette::EMBER, EMBER_FLOOR)),
            ),
            plate_shade: materials.add(metal(palette::PLATE_SHADE)),
            socket: materials.add(StandardMaterial {
                base_color: palette::SOCKET,
                perceptual_roughness: 1.0,
                metallic: 0.0,
                ..default()
            }),
            // Radium-painted hardware: the faint self-glow that keeps
            // every lever and fitting findable with the lights out —
            // the "playable on technicality" floor (BAY.md, "Lights
            // are cargo"). Dim enough to vanish under any real lamp.
            brass: materials.add(StandardMaterial {
                base_color: palette::BRASS,
                perceptual_roughness: 0.45,
                metallic: 0.8,
                emissive: palette::BRASS.to_linear() * 0.22,
                ..default()
            }),
            cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        }
    }
}

/// The in-cabin camera (renders to the crunch target).
#[derive(Component)]
pub struct CabinCamera;

/// Cabin lights the omen may dim, remembering their honest brightness.
#[derive(Component)]
pub struct Dimmable {
    pub intensity: f32,
}

/// **A light that never ran on the ship's power** — the firebox, a
/// chandelier's candles, a luminous coat. The blackout omen takes every
/// electric light aboard to nothing and passes these by (DESIGN.md, Lore:
/// "non-electric light sources would be fine").
#[derive(Component)]
pub struct Unpowered;

/// The roaming crosshair dot (UI, hidden while focused).
#[derive(Component)]
pub struct Crosshair;

// The berth wells — a translucent socket per deck cell, raised while a
// carry was live — retired with the grid (docs/BAY.md, "The grid comes
// out"): a berth is not a cell any more, so there is no lattice of
// places to invite a crate to. Where a carry would land is the
// footprint patch's to say (`pieces::footprint_patch`).

// The glint frame that used to invite a hull panel's focus retired with
// the hull panels. The invitation itself did not: an instrument is cargo,
// and `pieces::hover_glint` lights the piece's own footprint frame — the
// tell now belongs to the thing you could also pick up.

/// Spawn the whole static cabin: crunch pipeline, camera, structure,
/// bay furniture, lights, version text.
#[allow(clippy::too_many_lines)]
pub fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    screen: Res<crate::outline::Screen>,
    rig: Res<CameraRig>,
) {
    let skin = Skin::build(&mut meshes, &mut materials, &mut images);

    // --- The crunch: a small render target, unsmoothed. The cabin
    // draws into it and the outline pass reads it and writes the one
    // the window is shown (`crate::outline`), so the two are built
    // together and the camera takes the first of them.
    let target = screen.crunch.clone();

    // A booted focus (`--view`) has no instrument to aim at yet — every
    // station rides a piece, and the riding surfaces are hung on the
    // first frame — so the camera opens on the roaming pose and `pose`
    // snaps it home a frame later.
    let (pos, rot) = (rig.pos, rig.roam_rotation());
    let camera = commands
        .spawn((
            Camera3d::default(),
            Camera {
                order: -1,
                clear_color: ClearColorConfig::Custom(palette::VOID),
                ..default()
            },
            Projection::Perspective(PerspectiveProjection {
                fov: FOV,
                ..default()
            }),
            RenderTarget::Image(target.into()),
            Hdr,
            Bloom::NATURAL,
            Msaa::Off,
            Transform::from_translation(pos).with_rotation(rot),
            CabinCamera,
        ))
        .id();
    if rig.drydock {
        // The drydock view (`--view drydock`): dev tooling that lets the
        // cabin camera see the VOID layer as well as its own room, and
        // parks it outside. The exterior is normally the porthole's
        // alone; this is the one way to look at the ship's own shells
        // without standing at a window, and it exists so a geometry
        // change to `viewport::hull_outside` can be *looked* at. The
        // cabin's fog stays off with it: hull-toned haze at twelve
        // metres would grey out the very thing being inspected.
        commands
            .entity(camera)
            .insert(RenderLayers::from_layers(&[0, crate::viewport::VOID_LAYER]));
    } else {
        // A breath of particulate: gentle depth haze in hull tones. The
        // far corners of a space soften; panels up close stay crisp. How
        // thick it is and what it greys to belong to the space the eye
        // stands in, so `crate::air` sets both every frame; this is only
        // the air the camera opens on.
        commands.entity(camera).insert(DistanceFog {
            color: crate::air::Air::DEFAULT.color.with_alpha(0.85),
            falloff: FogFalloff::Exponential {
                density: crate::air::Air::DEFAULT.density,
            },
            ..default()
        });
    }
    // The UI camera draws LAST of the three, and says so rather than
    // tying with the outline pass at nought: what it shows is the
    // picture that pass wrote this frame, and a tie is a coin toss for
    // whether it gets this frame's or the last one's.
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            ..default()
        },
    ));
    commands.spawn((
        ImageNode::new(screen.shown.clone()),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },
        // The crunch paints under every other UI root; root order alone
        // is not a stacking guarantee.
        GlobalZIndex(-1),
    ));

    // The roaming crosshair: a small glint dot, dead center, UI-side so
    // it stays crisp. Not text; barely a shape. A full-screen flex
    // container centers it exactly regardless of window size.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
            Visibility::Visible,
            GlobalZIndex(1),
            Crosshair,
        ))
        .with_children(|parent| {
            parent.spawn((
                Node {
                    width: px(4),
                    height: px(4),
                    ..default()
                },
                BackgroundColor(palette::GLINT.with_alpha(0.65)),
            ));
        });

    // One of the game's two pieces of text (the other is the menu's
    // new-run label): the version, bottom-right, outside the crunch —
    // dev information, not part of the fiction.
    commands.spawn((
        Text::new(format!("space-trucking cabin {}", space_trucking::VERSION)),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(palette::VERSION_TEXT),
        Node {
            position_type: PositionType::Absolute,
            right: px(8),
            bottom: px(8),
            ..default()
        },
        GlobalZIndex(2),
    ));

    // --- Structure: none of it here. The ship's shell is stamped by
    // `room::rebuild`, derived from its charts (`room::shell`).

    // --- Light: NONE of the ship's own. Every lumen aboard is cargo —
    // the starter ceiling lamp, sconces, floor lamps, luminous coats,
    // the firebox — and the omen dims them all through `Dimmable`.
    // Lights-out is therefore a legal, playable state: the instruments
    // are emissive (screens, phosphor readings, icon etchings, the
    // radium-painted brass) and carry the game on technicality while
    // the room itself goes black. No shadow maps anywhere, on purpose:
    // DESIGN.md's lighting direction is light *volumes* — authored,
    // placed light, not simulated occlusion.

    // Starlight through the pane: an ambient floor low enough that a
    // lampless room reads as darkness, high enough that silhouettes
    // survive it. The one light the player cannot trade away.
    commands.insert_resource(GlobalAmbientLight {
        color: palette::PLATE_LIT,
        brightness: 16.0,
        ..default()
    });

    commands.insert_resource(skin);
}

/// The focusable station the roaming crosshair rests on, if any: a ray
/// straight out of the camera against the panel quads. Bay surfaces are
/// skipped — they are worked in roam, never focused — but they also
/// never occlude a panel (they hang on the opposite wall), so skipping
/// is a filter, not an occlusion cheat.
///
/// **Within [`REACH`], like everything else the crosshair works.** A
/// station is hardware you walk up to — the same law the berths and the
/// detach latch already keep — and the arm's length matters twice: a
/// glint frame that invited from across the room was a promise the
/// camera made for the whole far wall, and a CLICK that resolved to a
/// station four metres off was a click the camera ate. `steer` spends
/// this answer before the carry sees the press, so an unbounded one is
/// a grab quietly swallowed by a panel the player was not near.
fn aimed_station(
    camera: &Transform,
    surfaces: &Query<(&Station, &SimSurface), Without<CabinCamera>>,
) -> Option<Station> {
    let ray = Ray3d::new(camera.translation, Dir3::new(camera.forward().into()).ok()?);
    let mut best: Option<(f32, Station)> = None;
    for (station, surface) in surfaces {
        if Focus::of(*station).is_none() {
            continue;
        }
        if let Some((t, _, _)) = surface.project(ray)
            && t <= REACH
            && best.is_none_or(|(bt, _)| t < bt)
        {
            best = Some((t, *station));
        }
    }
    best.map(|(_, station)| station)
}

/// Mode transitions and roaming movement, from this frame's input.
#[allow(clippy::too_many_arguments)]
pub fn steer(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    surfaces: Query<(&Station, &SimSurface), Without<CabinCamera>>,
    pointer: Res<crate::surface::VirtualPointer>,
    shell: Res<crate::Shell>,
    envelope: Res<crate::room::Envelope>,
    menu: Res<crate::menu::Menu>,
    mut rig: ResMut<CameraRig>,
    camera: Single<&Transform, With<CabinCamera>>,
    mut climbing: Local<bool>,
) {
    // While the menu stands it owns the keyboard and the cursor: no look,
    // no walk, no glide, and no click reclaiming the pointer out from
    // under a control the player is aiming at. `menu::keys` runs ahead of
    // this in `Phase::Input` and took the `Esc` that opened it.
    if menu.open {
        return;
    }
    // **Focus wants an empty hand** (docs/BAY.md, "The carry sees the
    // room"). A carry aims through every instrument at the wall behind it,
    // so with a piece in hand a click is the drop, always, and never a
    // glide to the station the drop is aimed through; and `E` is a carry
    // key (`crate::keys` binds the clockwise turn to it by default) or
    // nothing. At a station or mid-glide nothing turns a carry, so there
    // `E` is the way back out, as it always was.
    let toggle = keys.just_pressed(KeyCode::KeyE);
    let holding = shell.bridge.sim.held(0).is_some();
    match rig.mode {
        Mode::Roam => {
            // A parked cursor belongs to the OS until the game is
            // clicked; the click that reclaims it does nothing else. It
            // used to say so here and mean only this system: the body was
            // roaming again by the time `advance` read the same edge, and
            // the click that took the cursor back also lifted the piece
            // under the crosshair, or set down the one in hand. The edge
            // is spent here, as the menu's scrim spends its own
            // (`crate::menu::Menu::dismiss`).
            if rig.parked {
                if buttons.just_pressed(MouseButton::Left) {
                    rig.parked = false;
                    buttons.clear_just_pressed(MouseButton::Left);
                }
                return;
            }
            // The Super/Windows key summons the OS — the overlay may not
            // flip `window.focused`, so treat the key itself as a park:
            // the cursor is the desktop's now, click to reclaim. `Esc`
            // parks too, but by way of the menu (`menu::keys`): the
            // cursor still goes free, it just has something to click.
            if keys.just_pressed(KeyCode::SuperLeft) || keys.just_pressed(KeyCode::SuperRight) {
                rig.parked = true;
                return;
            }
            // Look.
            rig.yaw = motion.delta.x.mul_add(-LOOK_SPEED, rig.yaw);
            rig.pitch = motion
                .delta
                .y
                .mul_add(-LOOK_SPEED, rig.pitch)
                .clamp(-PITCH_LIMIT, PITCH_LIMIT);
            // Walk, on the yaw plane.
            let mut step = Vec3::ZERO;
            let forward = Quat::from_rotation_y(rig.yaw) * Vec3::NEG_Z;
            let right = Quat::from_rotation_y(rig.yaw) * Vec3::X;
            for (key, dir) in [
                (KeyCode::KeyW, forward),
                (KeyCode::KeyS, -forward),
                (KeyCode::KeyA, -right),
                (KeyCode::KeyD, right),
            ] {
                if keys.pressed(key) {
                    step += dir;
                }
            }
            let pace = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                RUN_SPEED
            } else {
                WALK_SPEED
            };
            // A body standing still only finishes a climb its walk began:
            // a dev camera parked at some other height (`--eye`) is not a
            // body halfway up a step, and is left where it was put.
            if step != Vec3::ZERO || *climbing {
                let (pos, left) = stride(&envelope, rig.pos, step, pace, time.delta_secs());
                rig.pos = pos;
                *climbing = left.abs() > 1e-4;
            }
            // Focus what the crosshair rests on, with an empty hand.
            // Because this runs before `advance`, the click that starts
            // a glide never doubles as a grab — and a press on a piece
            // of cargo is the sim's, a carry, never a focus: cargo has
            // no stations (docs/SHIP.md).
            if !holding && (buttons.just_pressed(MouseButton::Left) || toggle) {
                let sim = &shell.bridge.sim;
                let focus = if pointer.aimed(sim).is_some() {
                    None
                } else {
                    aimed_station(&camera, &surfaces).and_then(Focus::of)
                };
                if let Some(focus) = focus {
                    rig.mode = Mode::ToFocus {
                        focus,
                        from: (camera.translation, camera.rotation),
                        t: 0.0,
                    };
                }
            }
        }
        // **The way out is the same three keys from anywhere that is not
        // roam, including mid-glide.** A glide is sub-half-second and
        // used to swallow input on that argument, which is fine right up
        // until the pose at the far end of it is somewhere the player
        // cannot read — and then a swallowed `Esc` is the difference
        // between a bad camera and a soft-lock. `Mode::ToRoam` is
        // already on its way home and needs no second answer.
        //
        // **And a piece in hand is the way out by itself.** Nothing in
        // roam starts a focus with a full hand, but a focused cursor
        // works the room's charts as well as the glass, and a press on
        // cargo beside the panel lifts it. A carry is worked in the room,
        // so the camera walks back there with it in hand rather than
        // parking a carry at a panel; `advance` keeps the grip through
        // the glide.
        Mode::Focused { .. } | Mode::ToFocus { .. } => {
            if toggle
                || holding
                || keys.just_pressed(KeyCode::Escape)
                || buttons.just_pressed(MouseButton::Right)
            {
                rig.mode = Mode::ToRoam {
                    from: (camera.translation, camera.rotation),
                    t: 0.0,
                };
            }
        }
        Mode::ToRoam { .. } => {}
    }
}

/// **One frame of the body's walk**: from eye position `pos`, heading
/// `toward` (in plan; zero when no key is down) at `pace` for `dt`
/// seconds, where the eye ends up.
///
/// The envelope is the ship's, not the cabin's: per-room boxes joined at
/// every mated doorway, hull collision only. A step that leaves the union
/// slides along it, so walking into a jamb glances off instead of
/// stopping — and walking THROUGH one carries you into the next room.
///
/// The floor the body stands on decides the eye's height. A ramp carries
/// the eye with it exactly, and the eye eases at [`CLIMB_RATE`] over
/// whatever is left — the step from one floor onto another — so a sill
/// is a step rather than a cut.
///
/// **A ramp is ridden, not eased.** The ease used to take the whole of
/// the climb, at one rate for every slope: the ship's stair rises 0.8 m a
/// metre, which at a run is 3.36 m/s of climb against an ease of 3.4, and
/// the wreck's ladder rises 2.4, which even at a walk left the eye 0.4 m
/// down inside the rungs — within a hair of the 0.45 m past which the
/// body no longer counts as standing on the ladder at all and the walk
/// stops dead (`crate::room::STEP`) — and then bobbed it up at the top.
///
/// **The ease runs whether or not the body is moving.** It used to run
/// only under a held key, so a player who let go of `W` a moment after a
/// step up froze the eye wherever the ease
/// had got to — a head sunk into the step it was climbing, held there
/// until the next keypress, and measured against the floor by every law
/// that asks where the body stands ([`crate::room::Envelope::holds`]).
/// Standing still, the eye finishes the climb it started.
///
/// Returns the new eye position and how far it still has to climb (down
/// is negative) to stand at its height over its floor.
#[must_use]
pub fn stride(
    envelope: &crate::room::Envelope,
    pos: Vec3,
    toward: Vec3,
    pace: f32,
    dt: f32,
) -> (Vec3, f32) {
    let next = if toward == Vec3::ZERO {
        envelope
            .ground_at(pos, pos.y - EYE_HEIGHT)
            .map_or(pos, |(floor, _)| pos.with_y(floor + EYE_HEIGHT))
    } else {
        let want = pos + toward.normalize() * pace * dt;
        envelope.step(pos, want, EYE_HEIGHT)
    };
    // The floor the body stood on carries the eye with it: up a ramp the
    // eye rides the ramp exactly, however steep, and only what is left —
    // a sill, a kerb, the step off one floor onto another — is eased.
    let carried = envelope
        .ground_at(pos, pos.y - EYE_HEIGHT)
        .map_or(0.0, |(_, ground)| {
            ground.height(next.xz()) - ground.height(pos.xz())
        });
    let eye = pos.y + carried;
    let bend = CLIMB_RATE * dt;
    let eye = eye + (next.y - eye).clamp(-bend, bend);
    (next.with_y(eye), next.y - eye)
}

/// Advance glides and write the camera transform for the current mode.
///
/// The poses come from the surfaces standing in the room this frame,
/// not from a constant: an instrument's station rides its cargo, so a
/// tank carried off mid-glide simply has no pose left — the camera
/// lets go and walks back (`Mode::ToRoam`) rather than aiming at a
/// hole in the wall.
///
/// A pose that would put the eye outside every room counts as no pose at
/// all ([`pose_is_aboard`]), and takes the same way out. The camera is
/// never anywhere the body could not be.
pub fn pose(
    time: Res<Time>,
    envelope: Res<crate::room::Envelope>,
    surfaces: Query<(&Station, &SimSurface), Without<CabinCamera>>,
    mut rig: ResMut<CameraRig>,
    mut camera: Single<&mut Transform, With<CabinCamera>>,
) {
    let panels = live_panels(&surfaces);
    let dt = time.delta_secs();
    let (roam_pos, roam_rot) = (rig.pos, rig.roam_rotation());
    // The fit is measured from where the BODY stands, not from where the
    // camera happens to have got to: mid-glide the camera is nowhere in
    // particular, and a fit that chased it would pick a different
    // instrument every frame.
    let aim = |focus| {
        focus_pose(focus, &panels, roam_pos).filter(|(eye, _)| pose_is_aboard(&envelope, *eye))
    };
    // The instrument left with its cargo, or the pose it wants is not a
    // place to stand: let go of the focus here and walk back from
    // wherever the glide had got to.
    let orphaned = match rig.mode {
        Mode::Focused { focus } | Mode::ToFocus { focus, .. } => aim(focus).is_none(),
        Mode::Roam | Mode::ToRoam { .. } => false,
    };
    if orphaned {
        rig.mode = Mode::ToRoam {
            from: (camera.translation, camera.rotation),
            t: 0.0,
        };
    }
    let (pos, rot) = match &mut rig.mode {
        Mode::Roam => (roam_pos, roam_rot),
        Mode::Focused { focus } => aim(*focus).unwrap_or((roam_pos, roam_rot)),
        Mode::ToFocus { focus, from, t } => {
            let (to_pos, to_rot) = aim(*focus).unwrap_or((roam_pos, roam_rot));
            *t = (*t + dt / GLIDE).min(1.0);
            let s = smooth(*t);
            let out = (from.0.lerp(to_pos, s), from.1.slerp(to_rot, s));
            if *t >= 1.0 {
                let focus = *focus;
                rig.mode = Mode::Focused { focus };
            }
            out
        }
        Mode::ToRoam { from, t } => {
            *t = (*t + dt / GLIDE).min(1.0);
            let s = smooth(*t);
            let out = (from.0.lerp(roam_pos, s), from.1.slerp(roam_rot, s));
            if *t >= 1.0 {
                rig.mode = Mode::Roam;
            }
            out
        }
    };
    camera.translation = pos;
    camera.rotation = rot;
}

/// Cursor grab and crosshair follow the mode.
pub fn present_mode(
    rig: Res<CameraRig>,
    mut window: Single<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut crosshair: Single<&mut Visibility, With<Crosshair>>,
    mut was_focused: Local<bool>,
) {
    let (window, cursor) = &mut *window;
    let roaming = matches!(rig.mode, Mode::Roam);
    let focused = rig.interactive();
    if roaming && window.focused && !rig.parked {
        // Windows' winit cannot Lock the cursor, only Confine it — and a
        // confined, hidden cursor still wanders (to the taskbar, where a
        // click steals the window), so it gets pinned to center every
        // frame instead. Look input reads raw deltas and never notices.
        if cfg!(target_os = "windows") {
            cursor.grab_mode = CursorGrabMode::Confined;
            // Warp only while the cursor is actually ours (inside the
            // window) — never wrestle an OS overlay for it.
            if window.cursor_position().is_some() {
                let center = window.size() * 0.5;
                window.set_cursor_position(Some(center));
            }
        } else {
            cursor.grab_mode = CursorGrabMode::Locked;
        }
        cursor.visible = false;
    } else {
        // Focused stations and unfocused windows both hand the cursor
        // back — the player must always be able to click their way home.
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
    if focused && !*was_focused {
        // Hand the freed cursor to the player mid-panel, not wherever the
        // lock left it.
        let center = window.size() * 0.5;
        window.set_cursor_position(Some(center));
    }
    *was_focused = focused;
    // The crosshair marks a live aim, so it goes with the lock: a freed
    // cursor (parked to the desktop, or standing in front of the menu)
    // has a real pointer to aim with and does not want a second one
    // painted at screen centre.
    **crosshair = if rig.roaming() {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
}

/// The glide's easing: smoothstep, no overshoot.
fn smooth(t: f32) -> f32 {
    t * t * 2.0f32.mul_add(-t, 3.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The plate-ray helper retired with the plates: no surface in the
    // cabin has a physical panel slab behind it any more, so there is
    // nothing but hull left to occlude a sightline.

    // The "no slab swallows a panel face" regression retired with the
    // panels: there is no hull-owned face left for a slab to eat, and a
    // riding instrument's face moves with its cargo, which the placement
    // rules (not the hull) answer for.

    /// A station with nothing carrying it has no pose at all, and the
    /// camera falls back to roam rather than aiming at a bare wall: an
    /// instrument is cargo, and cargo can be sold. **Every focus is
    /// jettisonable now** — sell the lot and the cabin keeps not one
    /// focusable surface, which is the ship this pass finished building.
    #[test]
    fn a_jettisoned_instrument_leaves_no_pose() {
        for focus in [Focus::Tank, Focus::Lever] {
            assert!(
                focus_pose(focus, &[], BOOT_EYE).is_none(),
                "{focus:?} found a pose on a hull that owns no panels"
            );
        }
    }

    /// **Every shape of window sees the whole design frame, unstretched.**
    /// The crunch keeps the window's own shape (so a texel is square on
    /// the screen), keeps the design frame's texel size on the axis it
    /// matches, and the field of view it is drawn with takes in at least
    /// the design frame's in both directions — the frame every focus is
    /// fitted to.
    #[test]
    fn every_window_sees_the_design_frame_whole() {
        let design_h = FOV;
        let design_w = 2.0 * ((FOV * 0.5).tan() * CRUNCH_W as f32 / CRUNCH_H as f32).atan();
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
            (1024.0, 768.0),
            (3440.0, 1440.0),
            (800.0, 600.0),
            (640.0, 480.0),
            (720.0, 1280.0),
        ] {
            let size = crunch_size(Vec2::new(w, h));
            let aspect = size.x as f32 / size.y as f32;
            assert!(
                (aspect - w / h).abs() / (w / h) < 0.005,
                "{w}x{h}: a {size} crunch is stretched to fit"
            );
            assert!(size.x >= CRUNCH_W && size.y >= CRUNCH_H, "{w}x{h}: {size}");
            assert!(size.x == CRUNCH_W || size.y == CRUNCH_H, "{w}x{h}: {size}");
            let vfov = fov_for(size);
            let hfov = 2.0 * ((vfov * 0.5).tan() * aspect).atan();
            assert!(vfov >= design_h - 1e-5, "{w}x{h}: sees {vfov} high");
            assert!(hfov >= design_w - 1e-3, "{w}x{h}: sees {hfov} wide");
        }
    }

    /// Where the body stands when the fit is measured, for the tests
    /// that do not walk: the boot pose, mid-cabin.
    const BOOT_EYE: Vec3 = Vec3::new(0.0, EYE_HEIGHT, 0.9);
}
