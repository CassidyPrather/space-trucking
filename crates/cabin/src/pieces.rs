//! Cargo pieces, made physical: every [`Piece`] the sim knows becomes a
//! rig on its berth, plus the carried piece standing where its drop would
//! land, the footprint patch under it, and the hard-reject flash with its
//! rule glyphs.
//!
//! Semantics keep the retired 2D console's law: the sim stays the only
//! arbiter — footprints come from `layout::piece_rect`, the piece under
//! the aim from `layout::pick` (asked through `VirtualPointer::aimed`),
//! where a drop would land and whether it may from `drop_preview`,
//! invites from `drop_targets` — and no refusal rides on hue alone:
//! illegality always carries a slash, shapes over colors.
//!
//! **A body is a bought prop, fitted from its bounds** (`docs/ECONOMY.md`,
//! Appendix A; `docs/ART_PIPELINE.md`, "Props"). Each kind lists its looks
//! by asset id (`crate::wares`), a piece draws the one its variant rolls,
//! and [`fit`] scales it uniformly into the kind's berth box and stands
//! it on its surface — the mesh in the art build, its measured box in the
//! whitebox, one placement for both. What is cut here by hand is only
//! what behaves: every lamp's real `PointLight` gated by the sim's
//! `lamp_lit` and dimmed by the omen through `rig::Dimmable`, the bulb it
//! wakes, a plant's blossoms in `lit_within_reach` lamplight, and a coat
//! of paint, which no pack sells.
//!
//! The dressing layer (`docs/BAY.md`) gives a covering two bodies — laid
//! flat into the surface versus packed everywhere else — and the sim's
//! berth class picks which one shows, with luminous coats waking and
//! dimming exactly as lamp glass does.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use space_trucking::sim::layout::{self, Rect};
use space_trucking::sim::room::{Plane, RoomId, Rooms};
use space_trucking::sim::{
    Cue, Kind, Loc, Look, Mount, Piece, Surf, Tag, Turn, Vec2 as SimVec2, Violation, cargo,
};

use crate::coat::Coat;
use crate::rig::{Dimmable, Skin, Unpowered};
use crate::surface::{SimSurface, Station, VirtualPointer};
use crate::{Phase, Shell, glow, palette};

/// How long a piece takes to glide to a new berth, seconds.
const EASE_LEN: f32 = 0.15;

/// Scale-settle (1.1 → 1.0) after `Cue::Place`, seconds.
const SETTLE_LEN: f32 = 0.18;

/// Violation flash length — the 2D juice's clock, kept.
const FLASH_LEN: f32 = 0.45;

/// Where the carried piece floats while the crosshair aims at nothing
/// placeable: ahead of and below the eye, nudged off center, like a box
/// hitched on one arm — carried, never dropped, and never a blindfold.
/// Compacted to a fraction of berth scale so the room stays visible
/// through a couch-sized carry (the occlusion defect class, BAY.md). It
/// is a carry pose and not a placement preview: the ghost, which is one,
/// stands at the destination at full size.
const CARRY_AHEAD: f32 = 0.5;
const CARRY_DOWN: f32 = 0.40;
const CARRY_SIDE: f32 = 0.15;
const CARRY_COMPACT: f32 = 0.45;

/// Extra reach of the focus x-ray test past a piece's half-diagonal,
/// metres: catches a rig's depth off its berth plane.
const XRAY_MARGIN: f32 = 0.10;

/// Fraction of its cells a bay rig fills. Roomier than the desk's [`FIT`]:
/// furniture nearly fills its berth — a couch reads ~1.06 world units
/// wide over its two 0.55 cells.
pub const BAY_FIT: f32 = 0.96;

/// **Where every rig's depth begins**, in rig-local sim units: the near
/// face just behind the berth plane. The far face is the kind's own depth
/// out from it ([`rig_far`]).
///
/// **The band is the kind's depth, and it is derived rather than
/// chosen.** A rig is [`BAY_FIT`] of its cells across, [`BAY_FIT`] of them
/// tall, and [`BAY_FIT`] of them deep, which is the same sentence said on
/// the third axis. The sim states the depth in cells (the middle number
/// of `cargo::Kind::extent`) and the drawing spends exactly that, so a
/// piece's plan on the deck and its body on the deck are one claim. Most
/// things are one cell deep; a couch is two and a bed three (docs/ECONOMY.md, 5,
/// question 10).
pub const RIG_NEAR: f32 = -2.0;

/// **Where `kind`'s depth ends**: its depth in cells out from [`RIG_NEAR`].
#[must_use]
pub fn rig_far(kind: Kind) -> f32 {
    f32::from(kind.extent().1).mul_add(layout::CELL, RIG_NEAR)
}

/// **The middle of the depth `kind` is composed within**, in rig-local
/// sim units — where a rig's body sits along its own `+Z`.
///
/// Zero in a rig's own frame is the **berth plane**, and the band runs
/// from just behind it to one cell out into the room. On a wall that
/// plane is a real thing: the chart the rig is screwed to, with the
/// room in front of it, so the band lands where it belongs and this is
/// simply where the body's middle falls.
///
/// **A chart a body stands ON has no such plane**, and that is what this
/// exists to say. The rect a deck or deckhead berth is given spends the
/// DEPTH (`cargo::Kind::face_on`), so the cells own the ground on both
/// sides of their own middle and there is nothing for a band hung off a
/// plane to hang from. [`site_on`] draws a standing rig back by exactly
/// this, which lands the band on the cells; without it every standing
/// body was composed this far out into the aisle, which is most of half
/// a cell and reads as cargo half a berth off the grid.
#[must_use]
pub fn rig_mid(kind: Kind) -> f32 {
    f32::midpoint(RIG_NEAR, rig_far(kind))
}

/// **How much of the world one rig-local sim unit spends**, in metres.
///
/// A rig is composed in sim units and berthed at [`site_on`]'s scale,
/// which is a property of the chart it hangs on and not of the cell it
/// takes: every chart of every room is laid at `rig::BAY_CELL` to the
/// cell, so there is one number and it is derived rather than restated —
/// a retune of the bay's cell moves the rigs and this together
/// (`tests::a_rig_spends_the_same_metre_on_every_chart`).
///
/// [`BAY_FIT`] is in it because a standing or hanging rig wears it. A
/// laid covering does not, so it is drawn a twenty-fifth bigger than
/// this says; a measure that reads a shade small errs toward reporting,
/// which is the direction a detector is allowed to err in.
pub const RIG_UNIT: f32 = crate::rig::BAY_CELL / layout::CELL * BAY_FIT;

/// A lit wall or floor lamp's honest brightness; the omen scales it
/// via `Dimmable`. Since the ship owns no light of its own (lights are
/// cargo; BAY.md), lamplight is most of what a room ever gets.
const LAMP_LUMENS: f32 = 36_000.0;

/// A wall or floor lamp's reach, metres: a local pool, about one bay
/// cell past its own.
const LAMP_RANGE: f32 = 1.9;

/// The ceiling lamp is the room's key light — the one the ship starts
/// with — so it burns brighter and reaches the whole floor from its
/// pendant height instead of pooling.
const CEILING_LUMENS: f32 = 120_000.0;
const CEILING_RANGE: f32 = 4.6;

/// A slot machine's lights never go out (docs/ECONOMY.md, 5, question 6):
/// a weak lamp, two thirds of a sconce, in the casino's own gaudy colour.
const SLOT_LUMENS: f32 = 24_000.0;

/// Lamp wake/sleep fade, seconds. Placement feedback, so it finishes
/// well inside the half-second law.
const LAMP_WAKE: f32 = 0.3;

/// How far a laid covering sits proud of its chart, metres: a rung of
/// the decal ladder (`rig::layer`), over the tiles and the doormat,
/// still well under anything standing on the same cells.
const LAID_LIFT: f32 = crate::rig::layer::LAID;

/// The footprint patch's rung on the decal ladder (`rig::layer`): above
/// the dressing layer's thickest covering (a laid rug's pile), so a patch
/// over a rug reads instead of burning underneath it.
const OVERLAY_LIFT: f32 = crate::rig::layer::HINT;

/// A laid luminous coat's honest brightness: a tinge on the neighbours
/// the sim already counts lit, an order under [`LAMP_LUMENS`] — ambiance,
/// not gallery lighting; bloom does the halo.
const COAT_LUMENS: f32 = 6_000.0;

/// The coat light's reach, metres: about one bay cell.
const COAT_RANGE: f32 = 1.2;

/// The coat quad's emissive ceiling as a `glow::set_lamp` level: paint
/// that glows, never a lamp pretending to be flat.
const COAT_GLOW: f32 = 0.45;

/// Violation glyph arm length, sim units — the 2D console's `s = 12`.
const GLYPH_S: f32 = 12.0;

/// Most bars any one violation glyph spends; the pool is this deep.
const GLYPH_BARS: u8 = 5;

pub struct PiecesPlugin;

impl Plugin for PiecesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PieceIndex>()
            .init_resource::<HeldMemo>()
            .init_resource::<PendingSettle>()
            .init_resource::<CarryState>()
            .init_resource::<FlashState>()
            .add_systems(PostStartup, spawn_overlays)
            // The surfaces that ride cargo — the standing rigs' faces —
            // move with their pieces, so they are hung before anything
            // reads a surface this frame: the camera's aim, the focus
            // poses, and the pointer all want a surface that agrees with
            // where the body actually is.
            //
            // And they are hung AFTER the rooms are built, because a
            // rider is derived from the chart its berth lies on: with the
            // two unordered, the very first frame could run this one
            // first, find no charts, and hang nothing.
            .add_systems(
                Update,
                ride_pieces
                    .in_set(Phase::Input)
                    .after(crate::room::rebuild)
                    .before(crate::rig::steer),
            )
            .add_systems(
                Update,
                (
                    latch_cues,
                    sync_pieces,
                    wake_fittings,
                    rot_wares,
                    sync_fixtures,
                    sync_screens,
                    sync_dressings,
                    xray_focus,
                    carry_held,
                    footprint_patch,
                    violation_flash,
                )
                    .chain()
                    .in_set(Phase::View),
            )
            // **Before the pass that reads the mark**: a body that landed
            // this frame is marked here and outlined by `paint` in the
            // same frame, rather than whichever frame the scheduler picks.
            .add_systems(
                Update,
                mask_wares.in_set(Phase::View).before(crate::outline::paint),
            );
    }
}

// -------------------------------------------------------------- bookkeeping --

/// Piece id → rig root entity, the diffing map for [`sync_pieces`].
#[derive(Resource, Default)]
struct PieceIndex(HashMap<u32, Entity>);

/// Last frame's carry. `Place` and `Reject` fire after the sim already
/// let go, so the cues need yesterday's grip to know what was carried —
/// the same trick the 2D juice's `held_was` plays — and yesterday's
/// preview to know where a refused drop would have stood.
#[derive(Resource, Default)]
struct HeldMemo {
    grip: Option<u32>,
    /// The ground of the berth the carry previewed last frame
    /// ([`previewed`]): what the ghost stood on and the patch lit.
    berth: Option<Ground>,
}

/// A `Cue::Place` waiting for [`sync_pieces`] to wind the settle on its rig.
#[derive(Resource, Default)]
struct PendingSettle(Option<u32>);

/// The carry: which piece rides the pointer, and the pose it last took —
/// place, turn and scale — so a carry with no crosshair to follow keeps
/// the piece in hand where it was instead of dropping it visually.
#[derive(Resource, Default)]
struct CarryState {
    carrying: Option<u32>,
    last: Option<(Vec3, Quat, Vec3)>,
}

/// The hard-reject flash: the refused footprint, the ground it would have
/// stood on at the turn it was carried at, the rule that refused it (for
/// the glyph and the suspicious violet), and how long the frame keeps
/// burning.
#[derive(Resource, Default)]
struct FlashState {
    left: f32,
    area: Option<Ground>,
    rule: Option<Violation>,
}

/// One spawned piece rig: its sim identity, the eased transform tween, and
/// the child entities the view systems toggle.
#[derive(Component)]
struct PieceRig {
    from: Vec3,
    goal: Vec3,
    rot_from: Quat,
    rot_goal: Quat,
    scale_from: Vec3,
    scale_goal: Vec3,
    /// Seconds since the last berth change, saturating at [`EASE_LEN`].
    ease: f32,
    /// Seconds of settle left after a `Cue::Place`.
    settle: f32,
    /// Every visible part of the piece itself lives under this child, so
    /// the focus x-ray can drop the body wholesale while its outline
    /// and its slash stay.
    body_root: Entity,
    /// The refusal bar struck across a carried piece ([`carry_slash`]).
    slash: Entity,
    /// What the rig was built to show ([`drawn`]): a piece that changes
    /// any of it — a stake turned into a chip, a crate of carrots gone off
    /// — is built again.
    drawn: Drawn,
}

/// **Everything about a piece its body is built from**: its kind, its
/// look, the stamp on a letter, whether its food has gone off.
type Drawn = (Kind, Look, Option<u8>, bool);

/// [`Drawn`], read off `piece`.
const fn drawn(piece: &Piece) -> Drawn {
    (piece.kind, piece.look, piece.addressee, piece.spoiled())
}

/// Marker: this rig is ghosted by the focus x-ray — body hidden, and
/// its own outline lit dim as the "something stands here" reading
/// (`crate::outline`).
#[derive(Component)]
struct XRayed;

/// The footprint patch: the one plate that lights the berth a carry's
/// drop would take ([`footprint_patch`]), with its refusal slash
/// alongside. One for the whole ship, because there is one carry and one
/// drop: it is moved and resized onto whichever chart the preview names
/// rather than spawned per cell, and it belongs to no room, so it
/// outlives every rebuild.
#[derive(Component)]
struct FootPatch {
    slash: Entity,
}

/// One edge bar of the violation flash frame, `0..8`: bars 0–3 are the
/// refused footprint's four edges, corner to corner round it. A
/// footprint lies wholly in one chart, so 4–7 stand idle; they were the
/// second chart's share back when a footprint could straddle the fold.
#[derive(Component)]
struct VioBar(u8);

/// One bar of the violation glyph pool, `0..GLYPH_BARS` — the 2D
/// console's per-rule icons (weight, bracket, hazard, snowflake, and the
/// doorway's mat) restated as emissive hardware over the flash.
#[derive(Component)]
struct GlyphBar(u8);

/// A surface entity a piece carries, by piece id: a standing rig's pick
/// face on its own body. [`ride_pieces`] retires it the moment the piece
/// leaves that berth, so nothing downstream has to ask where the body
/// went.
#[derive(Component)]
pub struct Riding(pub u32);

/// A lamp rig's living parts: `level` eases lit/dark over [`LAMP_WAKE`]
/// seconds and feeds both the point light's [`Dimmable`] base — fx.rs
/// keeps the per-frame omen math — and the bulb glass, which is its own
/// material instance per the shared-handle rule. Lamps burn only while
/// the sim's `lamp_lit` says so: standing in a room, which is everywhere
/// a lamp is set down.
///
/// **`mat` is `None` on a lamp somebody bought, and `lit` is what it
/// has instead.** A purchased lamp's glass arrives as a scene, frames
/// later, painted from the pack's own emissive atlas — and a glTF
/// material is shared by every copy of its scene, so the level cannot
/// be written into the one the loader made. [`wake_fittings`] gives the
/// lamp its own copies of every material the pack lit as the scene
/// lands and files them here; `sync_fixtures` writes the level into
/// them from then on exactly as it writes the whitebox bulb's glass. A
/// bought lamp whose pack lit nothing (no `emissive` line) keeps an
/// empty list and is read by the pool of light under it alone.
#[derive(Component)]
struct LampGlow {
    piece: u32,
    color: Color,
    mat: Option<Handle<StandardMaterial>>,
    /// A bought lamp's own copies of the materials its pack lit.
    lit: Vec<Handle<StandardMaterial>>,
    /// Eased lit level, `0..=1`.
    level: f32,
}

/// **A screen's living glass**: a monitor's or a tower's own copies of
/// the materials its pack lit ([`wake_fittings`]), each with the emissive
/// the pack gave it, and the eased level they burn at. The glass dies
/// where a ruin fragment's hum reaches it (`cargo::hushed`) and in the
/// blackout (`Sim::light`), and comes back when either lets it go.
#[derive(Component)]
struct ScreenGlow {
    piece: u32,
    /// The screen's own material copies, each with its pack emissive.
    lit: Vec<(Handle<StandardMaterial>, LinearRgba)>,
    /// Eased level, `0..=1`.
    level: f32,
}

/// One blossom on a potted plant's rig, visible only while its footprint
/// sits in lamplight (`lit_within_reach`) — presentation only, the 3D
/// reading of the 2D bloom.
#[derive(Component)]
struct Blossom {
    piece: u32,
}

/// One of a covering rig's two bodies: the laid coat or rug versus the
/// rolled/canned shelf form. [`sync_dressings`] shows exactly one, by
/// the sim's berth class — laid only while the piece lies `Loc::Laid`
/// with no hand on it; a carried covering rides packed, roll or tin.
#[derive(Component)]
struct DressForm {
    piece: u32,
    laid: bool,
}

/// A laid luminous coat's living glow: `level` eases with the berth
/// class the way lamp bulbs ease with `lamp_lit`, feeding the same two
/// sinks — the quad's own emissive (its own material instance, per the
/// shared-handle rule) and a faint real point light whose [`Dimmable`]
/// base the omen dims through fx.rs, no special case. Canned, the tin
/// is blacked out and the level falls to dark.
///
/// `mat` would be `None` for the reason [`LampGlow`]'s is, the day a
/// covering is dressed. None is today: what luminous paint lights with
/// is a painted deck cell, and no pack sells a coat (art/manifest.toml,
/// and `docs/ART_PIPELINE.md`'s "Light is not a drawing").
#[derive(Component)]
struct CoatGlow {
    piece: u32,
    color: Color,
    mat: Option<Handle<StandardMaterial>>,
    /// Eased laid level, `0..=1`.
    level: f32,
}

/// Handles shared by the overlay systems: the static refusal-slash
/// phosphor, the one violation-flash material every frame bar burns
/// through, and the glyph pool's ink.
#[derive(Resource)]
struct SharedBits {
    slash: Handle<StandardMaterial>,
    flash: Handle<StandardMaterial>,
    glyph: Handle<StandardMaterial>,
    /// The post's stamps, one material per destination (`crate::stamps`).
    stamps: crate::stamps::Stamps,
}

// ------------------------------------------------------------------ helpers --

/// Which room's lane a chart's rect lies in. Lanes are fixed by id and
/// never overlap (docs/ROOMS.md, "Room grids and colored tiles"), so a
/// chart's own rect says whose room it belongs to — which is why nothing
/// in here has to be told, or to guess.
fn chart_room(surface: &SimSurface) -> Option<RoomId> {
    layout::cell_at(SimVec2::new(surface.rect.x + 1.0, surface.rect.y + 1.0))
        .map(|(room, _, _)| room)
}

/// The net chart a sim point reads through, whichever room's it is. The
/// old wall-band/deck-strip pair generalized first to the cabin's six
/// charts and now to every attached room's: lanes are disjoint, so the
/// rect that CONTAINS the point is the only possible answer. `None` off
/// every net.
fn chart_of(
    surfaces: &Query<(&Station, &SimSurface)>,
    sim: SimVec2,
) -> Option<(Station, SimSurface)> {
    surfaces
        .iter()
        .find(|(station, surface)| station.chart_flipped() && surface.rect.contains(sim))
        .map(|(station, surface)| (*station, *surface))
}

/// **Where a hold footprint (its `layout::piece_rect`) sits in the room
/// at `turn` and `lift`**, as the rig root's (translation, rotation,
/// scale). On the floor chart a rig STANDS: feet on its ground, upright,
/// turned by the piece's own turn ([`turned_frame`]) and keeping its
/// height. On a wall it hangs against the chart, and from the ceiling it
/// hangs pendant. Sizes derive from the surface scales, so retuning
/// `rig::BAY_CELL` re-scales every rig.
fn net_site(
    surfaces: &Query<(&Station, &SimSurface)>,
    kind: Kind,
    rect: Rect,
    (turn, lift): (Turn, u16),
) -> Option<(Vec3, Quat, Vec3)> {
    let (station, surface) = chart_of(surfaces, rect_center(rect))?;
    Some(site_on(station, &surface, kind, rect, (turn, lift)))
}

/// **How far a berth `lift` fine units off its chart stands from it**,
/// in metres: the sim's lift (`cargo::Loc::lift`) read on `surface`'s own
/// scale. Every chart is laid at one `rig::BAY_CELL` to the cell, so a
/// sixteenth of a cell of lift is a sixteenth of a cell of air, on every
/// chart alike.
#[must_use]
pub fn lift_off(surface: &SimSurface, lift: u16) -> f32 {
    f32::from(lift)
        * (layout::CELL / f32::from(cargo::FINE))
        * surface.scale_u().min(surface.scale_v())
}

/// **The way a body berthed on chart `surf` at `turn` lays its across
/// axis, in the world**: the sim's own answer (`cargo::net_angle`, the one
/// mapping from chart to net) read off `surface`'s sheet axes.
///
/// The cabin never decides which way a body faces. It used to: the
/// backing rule lived here and turned a couch's back to
/// whichever wall it stood by. The sim owns that now, for the bodies the
/// game places itself (`cargo::default_turn`), and a body the player set
/// down keeps the turn it was carried at — so all the drawing does is lay
/// the sim's angle on the chart's two axes, the sheet's +x and +y.
fn across_on(surf: Surf, surface: &SimSurface, turn: Turn) -> Vec3 {
    let angle = cargo::net_angle(surf, turn);
    let unit = |v: i64| (v as f64 / cargo::TRIG_ONE as f64) as f32;
    surface.half_u.normalize() * unit(angle.cos()) + surface.half_v.normalize() * unit(angle.sin())
}

/// **A chart's upright frame, turned by a body's own turn**: the rotation
/// a rig berthed on `station`'s chart at `turn` is drawn at. The upright
/// rule's whole job now is the FRAME; which way a body faces in it is the
/// sim's ([`across_on`]).
///
/// Two frames, and how the body meets its chart picks:
///
/// - **Against the chart** — anything on a wall, and anything laid flat
///   into any chart (`laid`): the body's own +Z is the chart's inward
///   normal, its +X the across axis, and its +Y a quarter on from that,
///   which is up the wall at `Turn(0)` because a wall's `Turn(0)` is its
///   upright frame. A turn spins the body about the normal, counter-
///   clockwise as the room sees it, which is the way a `Turn` counts.
/// - **Standing on the deck, hanging from the deckhead**: the body's own
///   +Y is the room's up — a pendant hangs below its canopy, it is not
///   pasted flat against the plane — its +X the across axis, and its face
///   the way that leaves it, which is the room's front at `Turn(0)`.
///
/// The net is one sheet folded into a box, so the charts do not all lie
/// the same way once they stand — the aft wall's rows run level, the
/// front unfolds downward, the flanks' columns run up the wall — and that
/// is all in the mapping's base angles, read off each chart's own axes.
/// Nothing here rolls a body to make it stand up any more: it is drawn
/// upright because its turn is measured from upright.
fn turned_frame(station: Station, surface: &SimSurface, turn: Turn, laid: bool) -> Quat {
    let Some(surf) = station.surf() else {
        return station.face(surface);
    };
    let x = across_on(surf, surface, turn);
    let inward = station.inward(surface);
    let standing = !laid && surf.flat();
    let (y, z) = if standing {
        let up = if surf.plane == Plane::Floor {
            inward
        } else {
            -inward
        };
        (up, x.cross(up))
    } else {
        (inward.cross(x), inward)
    };
    Quat::from_mat3(&Mat3::from_cols(x, y, z))
}

/// [`net_site`]'s pure core, for a known chart — shared with the unit
/// tests, which build charts straight from `rig::bay()`.
///
/// **A flat chart's berth spends two axes and the chart fixes the
/// third**, and getting that backwards on one of them is what stood
/// every crate half a berth out into the aisle. A deck berth's footprint
/// is a plan — across by deep — so the deck fixes the HEIGHT (the rig
/// rises half its own off the plane) and the ground owns the depth. A
/// wall berth's is an elevation — across by tall — so the wall fixes the
/// DEPTH, and that is the one case where the band every rig is composed
/// within ([`RIG_NEAR`], [`RIG_FAR`]) already begins where it should.
/// Everywhere else it has to be drawn back onto the ground ([`rig_mid`]),
/// along whichever way the body is turned to look.
///
/// **And the berth's lift carries all of it off the chart**, along the
/// chart's own inward normal ([`lift_off`]; docs/BAY.md, "Lift"): up off
/// the deck, down from the deckhead, out from a wall. Nothing else about
/// the pose moves — the frame, the turn, the scale, the stand-off onto
/// the plan — so a raised body is the body that stood on the deck, that
/// much higher, and every surface that rides it (an instrument's glass,
/// a standing body's pick face) rides it there.
fn site_on(
    station: Station,
    surface: &SimSurface,
    kind: Kind,
    rect: Rect,
    (turn, lift): (Turn, u16),
) -> (Vec3, Quat, Vec3) {
    let (su, sv) = (surface.scale_u(), surface.scale_v());
    let scale = Vec3::new(su, sv, su.min(sv)) * BAY_FIT;
    // How tall the kind stands, in sim units. A deck berth's footprint is
    // a PLAN — across by deep — so the height a rig rises through is the
    // kind's own and never the footprint's (`cargo::Kind::extent`).
    let tall = f32::from(kind.upright().1) * layout::CELL;
    let rot = turned_frame(station, surface, turn, false);
    // Back onto the plan: the depth band's middle, laid off along the
    // way the rig is turned to look, so the band covers the ground the
    // footprint spent on it instead of reaching out of it.
    let onto_plan = rot * (Vec3::Z * (rig_mid(kind) * scale.z));
    let base =
        surface.to_world(rect_center(rect)) + station.inward(surface) * lift_off(surface, lift);
    match station {
        Station::Chart(surf) if surf.plane == Plane::Floor => (
            base + Vec3::Y * (tall * 0.5 * scale.y) - onto_plan,
            rot,
            scale,
        ),
        Station::Chart(surf) if surf.plane == Plane::Ceiling => (
            base - Vec3::Y * (tall * 0.5 * scale.y) - onto_plan,
            rot,
            scale,
        ),
        _ => (base, rot, scale),
    }
}

/// Whether a berth's rig is drawn off its chart's own lie — turned, or
/// standing up out of it. That is exactly when the rig's frame and the
/// chart's frame stop agreeing about where a sub-rect of the piece lies,
/// and so exactly when the piece must carry its own reading
/// ([`standing_surface`]). The aft wall is the one chart whose lie IS the
/// upright frame, so a wall piece there at `Turn(0)` reads through the
/// chart; every other wall rolls its upright frame off the chart's lie.
fn off_its_chart(station: Station, surface: &SimSurface, turn: Turn) -> bool {
    let base = station.face(surface);
    let rot = turned_frame(station, surface, turn, false);
    (rot * Vec3::Y).dot(base * Vec3::Y) < 0.999
}

/// Where a laid footprint lies at `turn`: flat AGAINST its chart, lifted
/// [`LAID_LIFT`] proud of the quad so the coat clears the room's paint
/// yet stays under everything standing on the same ground. No
/// [`BAY_FIT`] margin — a covering covers; its own geometry insets
/// where the berth edge should still read.
fn net_laid(
    surfaces: &Query<(&Station, &SimSurface)>,
    rect: Rect,
    turn: Turn,
) -> Option<(Vec3, Quat, Vec3)> {
    let (station, surface) = chart_of(surfaces, rect_center(rect))?;
    Some(laid_on(station, &surface, rect, turn))
}

/// The chart a sim point reads through, among a plain list of them —
/// [`chart_of`] for callers holding a snapshot rather than a query.
fn chart_at(charts: &[(Station, SimSurface)], sim: SimVec2) -> Option<(Station, SimSurface)> {
    charts
        .iter()
        .copied()
        .find(|(station, surface)| station.chart_flipped() && surface.rect.contains(sim))
}

/// [`net_laid`]'s pure core, for a known chart — shared with the unit
/// tests. A coat is drawn in the frame a wall body is, turned by its own
/// turn about the chart's normal: paint has a top, and wallpaper will
/// have a pattern.
fn laid_on(station: Station, surface: &SimSurface, rect: Rect, turn: Turn) -> (Vec3, Quat, Vec3) {
    let (su, sv) = (surface.scale_u(), surface.scale_v());
    (
        surface.to_world(rect_center(rect)) + station.inward(surface) * LAID_LIFT,
        turned_frame(station, surface, turn, true),
        Vec3::new(su, sv, su.min(sv)),
    )
}

/// **How far a part stands off the thing it is bolted to**, in rig-local
/// sim units: one fight-free step of the decal ladder
/// (`rig::layer::STEP`), said in the units a rig is composed in.
///
/// Two bodies meeting on one plane is a coin toss in the depth buffer,
/// so a joint that has to READ as a joint — a pane glazed into a bezel,
/// a stud proud of its ring — stands one step off instead of none.
pub const GLAZE: f32 = crate::rig::layer::STEP / RIG_UNIT;

/// **How far a rig's sole is buried in the chart it is berthed on**, in
/// rig-local sim units — [`GLAZE`], because it is the same joint one
/// plane down. A sole flush with the deck shares a plane with it and a
/// sole above it is furniture floating, so a foot meets a floor by going
/// a step into it, exactly as a pane meets the bezel it is glazed into.
///
/// **The sole is whichever face meets the chart**, and gravity is not in
/// the argument: a pendant's canopy meets a deckhead by going a step up
/// into it and a porthole's glass meets a wall by going a step back into
/// it.
pub const SOLE_BURY: f32 = GLAZE;

/// The berth transform for a piece: its own room's net for hold cargo,
/// flat into that net for laid dressings. `None` only where the room is
/// not drawn — a lane no chart stands in yet; the caller hides the rig
/// rather than guess.
///
/// Every attached room is drawn now, so a crate on a station's offer
/// band, a couch in a derelict's hold, and fuel on the furnace's deck
/// all come through this one path — the same rigs, the same rules, one
/// room over.
fn berth_site(
    rooms: &Rooms,
    piece: &Piece,
    surfaces: &Query<(&Station, &SimSurface)>,
) -> Option<(Vec3, Quat, Vec3)> {
    match piece.loc {
        Loc::Hold { turn, lift, .. } => net_site(
            surfaces,
            piece.kind,
            layout::piece_rect(rooms, piece),
            (turn, lift),
        ),
        Loc::Laid { turn, .. } => net_laid(surfaces, layout::piece_rect(rooms, piece), turn),
    }
}

/// **The berth the held piece's drop at `aim` would take, drawn**: that
/// berth's rect on its chart, the ground it would stand on, the turn and
/// the lift it would stand at, and the sim's ruling on it.
///
/// It is `Sim::drop_preview`'s answer, which is the release's own
/// resolution asked early — centred on the aim, clamped into the chart,
/// snapped flush to a wall, the lift held to the cap — so the ghost, the
/// footprint patch, and the refusal flash all stand where the drop lands,
/// to the unit, to the turn and to the lift, and colour themselves with
/// the verdict the release will get. It is asked at the facing and the
/// lift the release will carry ([`crate::bridge::Bridge::facing`],
/// [`crate::bridge::Bridge::lift`]), the carry's own, so a turn of the
/// wheel or a press of a lift key moves the ghost and the patch and
/// re-rules them the same frame. Nothing in here re-derives a footprint
/// from the aimed cell any more: that was the grid's answer, and the grid
/// is gone (docs/BAY.md, "The grid comes out").
///
/// `None` while nothing is held, and off every net.
fn previewed(bridge: &crate::bridge::Bridge, aim: SimVec2) -> Option<Preview> {
    let sim = &bridge.sim;
    let held = sim.held(0)?;
    let piece = sim.pieces().iter().find(|piece| piece.id == held.piece)?;
    let (loc, verdict) = sim.drop_preview(0, aim, bridge.facing(), bridge.lift())?;
    let berth = Piece { loc, ..*piece };
    Some(Preview {
        rect: layout::piece_rect(sim.rooms(), &berth),
        ground: Ground::at(sim.rooms(), &berth)?,
        turn: loc.spot().turn,
        lift: loc.lift(),
        verdict,
    })
}

/// [`previewed`]'s answer: where a drop at the aim would stand, and
/// whether it may.
struct Preview {
    /// The box round the berth on its chart — the footprint itself at a
    /// quarter turn — which is what a pose is read off.
    rect: Rect,
    /// The footprint itself, at the berth's lift, which is what a mark
    /// on the chart is laid on.
    ground: Ground,
    /// The turn it would stand at, which is the carry's facing.
    turn: Turn,
    /// The lift it would stand at: the carry's own, held to the cap.
    lift: u16,
    /// The sim's ruling on it.
    verdict: Result<(), Option<Violation>>,
}

// -------------------------------------------------------- riding surfaces --

/// A quad riding a rig's own berth pose, bound to a sim rect: the frame
/// every rig is authored in — local +X is sim +x, local +Y is up-panel
/// (so the sim's downward y maps to `NEG_Y`), local +Z the depth parts
/// stand proud of the berth plane at. `at` is where the quad's centre
/// sits in that frame and `extent` its size, both in rig-local sim
/// units; `plane` is its depth and `deep` half the body standing either
/// side of it, zero for a pane. The mapping is built from the same
/// transform and the same local units the rig's parts are placed with,
/// so hitbox and geometry cannot drift apart — the fixture sweep's
/// lesson, kept by construction rather than by care.
#[must_use]
fn riding_face(
    rect: Rect,
    at: Vec2,
    extent: (f32, f32),
    plane: f32,
    deep: f32,
    site: (Vec3, Quat, Vec3),
) -> SimSurface {
    let (pos, rot, scale) = site;
    SimSurface {
        center: pos + rot * (Vec3::new(at.x, at.y, plane) * scale),
        half_u: rot * (Vec3::X * (extent.0 * 0.5 * scale.x)),
        half_v: rot * (Vec3::NEG_Y * (extent.1 * 0.5 * scale.y)),
        rect,
        axes: None,
        deep: deep * scale.z,
    }
}

/// **The whole box a rig draws**, as an axis-aligned `(centre, half)` in
/// the rig's own local sim units: the box its look fills once [`fit`]
/// has stood it in its berth. What the pick face is cut from
/// ([`standing_face`]) and what the refusal slash is struck across, so
/// the thing a player can click and the thing that lights up are one
/// shape — derived from the bought mesh's own measured bounds, never
/// declared beside it. A covering answers for its packed body, which is
/// the one that stands.
#[must_use]
pub fn drawn_box(kind: Kind, look: Look) -> (Vec3, Vec3) {
    let fit = fitted(kind, look, Lie::of(kind, false));
    // Held to the kind's own cells across and up, as a face that reached
    // past them would read a neighbour's berth: the sole's step into the
    // deck is drawing, not ground.
    let (across, tall) = kind.upright();
    let cells = Vec2::new(f32::from(across), f32::from(tall)) * (layout::CELL * 0.5);
    let lo = (fit.mid - fit.half).max(Vec3::new(-cells.x, -cells.y, f32::NEG_INFINITY));
    let hi = (fit.mid + fit.half).min(Vec3::new(cells.x, cells.y, f32::INFINITY));
    ((lo + hi) * 0.5, (hi - lo) * 0.5)
}

/// The pick body a rig carries over its OWN: [`drawn_box`], bound to the
/// sub-rect of its OWN rect that box's silhouette covers, cut through
/// the middle of its depth. Whatever the sim hit-tests inside the piece
/// — an instrument's amber handle band — is then read in the very frame
/// the rig drew it in, so the aim lands on the cargo the player is
/// looking at.
///
/// **The region is the body, not the footprint**, and the two are not
/// the same shape. It used to be the footprint, which meant the region
/// that answered for a piece was its plan rather than its picture: the
/// brine pearls are a thin column of three spheres filling 62% of their
/// cells across, and a third of a cell of air on either flank of them
/// picked them up. Binding the sub-rect the silhouette covers rather
/// than the whole rect keeps the mapping one-to-one in rig-local units,
/// which is what the handle band is declared in — the face gets smaller,
/// and nothing declared inside it moves.
///
/// **And it is not a plane, either.** A silhouette is two of a body's
/// three extents, and a quad cut on those two answers only from square
/// on: a column of pearls met from ninety degrees off is a quad seen
/// edge-on, so a ray aimed at the top of it goes straight past and lands
/// on whatever deck cell is behind — the piece the player is looking
/// straight at answers nothing, and the deck answers instead. Which is
/// exactly what the tell says it is not: the tell wraps [`drawn_box`],
/// three axes of it, so the shape that lights up was never the shape
/// that answered. It is one shape now. The quad stays the READING —
/// where on the body the aim landed is still laid back onto the
/// elevation the rig was drawn in — and the body is what the aim has to
/// meet ([`SimSurface::strike`]).
#[must_use]
fn standing_face(kind: Kind, look: Look, ground: Ground, site: (Vec3, Quat, Vec3)) -> SimSurface {
    let (box_mid, box_half) = drawn_box(kind, look);
    let (at, half) = (box_mid.truncate(), box_half.truncate());
    // **The body's box as fractions of the ground it owns.** A rig is
    // composed in its own upright frame ([`Kind::upright`]) and its
    // footprint, in that same frame, may be quite another shape: a deck
    // berth spends a PLAN, across by deep, where the rig is across by
    // tall. So the body is read onto the ground it owns by fraction —
    // its right edge onto the footprint's, and its top and foot onto the
    // footprint's two ends down its own frame — rather than assumed to
    // fill it, which is the whole of the deck apron defect on the pick
    // side: a wardrobe's elevation laid straight onto its plan spilled a
    // cell of bare deck in front of it that answered for the wardrobe.
    // The rig's +Y is up and the frame's runs down, so the box's
    // vertical flips.
    let (a, t) = kind.upright();
    let body = Vec2::new(f32::from(a), f32::from(t)) * (layout::CELL * 0.5);
    let own = (
        Vec2::new(at.x / body.x, -at.y / body.y),
        Vec2::new(half.x / body.x, half.y / body.y),
    );
    let face = riding_face(
        Rect::new(0.0, 0.0, 1.0, 1.0),
        at,
        (half.x * 2.0, half.y * 2.0),
        box_mid.z,
        box_half.z,
        site,
    );
    onto_net(face, ground, own)
}

/// **A pick face's reading, laid onto the net.** `face` reads its body's
/// own frame — its `half_u` runs across the body, its `half_v` down its
/// face — over `own`, the box the body's silhouette covers in the piece's
/// own frame, as fractions of the footprint's half-extents (its offset
/// from the centre, and its half-size). This lays that reading along the
/// footprint's own two half-axes ([`Ground`]), so the point a player
/// aims at on the body is the point of the net the sim hit-tests — and
/// the sim carries it back into the piece's own frame to ask whether it
/// is on the band (`layout::piece_contains`, `layout::piece_frame`).
///
/// **At any angle, and exactly.** The reading is laid along the very
/// half-axes the sim's footprint was rounded to and asks every question
/// with (`cargo::Foot::frame`), not along a fresh turn of the body's
/// size, so a point read a hair right of a cabinet's own middle is a
/// hair right of it to the sim too. It used to be laid along the
/// sheet's own two axes, which can say a turn by quarters and nothing
/// else: a body at any other angle read as though it stood at the
/// nearest quarter, which found the body and lost its handle.
///
/// The net is the room seen from outside, so a face that reads it turns
/// its normal out of the room the way a chart does
/// (`Station::reads_the_net`): one of its two axes runs backwards, and
/// it is the reading's down that does, the quad's and the sheet's
/// together.
fn onto_net(face: SimSurface, ground: Ground, (off, half): (Vec2, Vec2)) -> SimSurface {
    let across = ground.across * half.x;
    let down = ground.down * half.y;
    let mid = ground.centre + ground.across * off.x + ground.down * off.y;
    let reach = SimVec2::new(across.x.abs() + down.x.abs(), across.y.abs() + down.y.abs());
    SimSurface {
        half_v: -face.half_v,
        rect: Rect::new(
            mid.x - reach.x,
            mid.y - reach.y,
            reach.x * 2.0,
            reach.y * 2.0,
        ),
        axes: Some((across, down * -1.0)),
        ..face
    }
}

/// **A footprint, as the cabin lays things on it**: the sim's own
/// `cargo::Foot` read into world (sim-unit) coordinates — its centre,
/// and the two half-axis vectors it was built from, across the body and
/// down its own frame.
///
/// They are the vectors the sim rounded once and asks every question
/// with, not a fresh turn of the body's size, so whatever the cabin
/// lays along them — a face's reading ([`onto_net`]), the footprint
/// patch, the refusal's frame — lies on the ground the sim rules on, to
/// the unit, at any angle. At a quarter turn it is the berth's rect
/// exactly; at any other the rect is only the box round it.
///
/// And how far off its chart the berth stands (`lift`, in the sim's fine
/// units): the footprint patch and the refusal's frame are laid at their
/// rungs off the berth's own plane — the chart's, carried out by the lift
/// — so they stand where they stand relative to the ghost at every lift
/// ([`Ground::off`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ground {
    centre: SimVec2,
    across: SimVec2,
    down: SimVec2,
    lift: u16,
}

impl Ground {
    /// Footprint `foot`, on room `room`'s net, flat on its chart.
    fn of(room: RoomId, foot: cargo::Foot) -> Self {
        // Corner 0 is the centre plus both half-axes, corner 1 the centre
        // less across and corner 3 less down (`Foot::corners`), so each
        // half-axis is half the difference of two corners, exactly.
        let [c0, c1, _, c3] = foot.corners();
        let unit = layout::CELL / f32::from(cargo::FINE);
        let origin = layout::lane_origin(room);
        let half = |(x0, y0): (i32, i32), (x1, y1): (i32, i32)| {
            SimVec2::new(((x0 - x1) / 2) as f32 * unit, ((y0 - y1) / 2) as f32 * unit)
        };
        Self {
            centre: SimVec2::new(
                (foot.x as f32).mul_add(unit, origin.x),
                (foot.y as f32).mul_add(unit, origin.y),
            ),
            across: half(c0, c1),
            down: half(c0, c3),
            lift: 0,
        }
    }

    /// The ground `piece` stands or lies on, if it stands in a room, at
    /// the lift its berth stands at.
    fn at(rooms: &Rooms, piece: &Piece) -> Option<Self> {
        cargo::Foot::at(rooms, piece).map(|(room, foot)| Self {
            lift: piece.loc.lift(),
            ..Self::of(room, foot)
        })
    }

    /// **How far off `surface` a mark on this ground is laid, before its
    /// own rung**: the berth's lift, in metres ([`lift_off`]). A mark
    /// rides the ghost's lift rather than staying on the chart, so what
    /// stands between it and the ghost's own faces is fixed at every lift,
    /// and a sweep of the ghost at no lift is a sweep at all of them.
    /// A raised ghost's patch lies under it, at its own height.
    fn off(self, surface: &SimSurface) -> f32 {
        lift_off(surface, self.lift)
    }

    /// The four corners, round the footprint in the order
    /// `cargo::Foot::corners` gives them: both half-axes on, across off,
    /// both off, down off.
    fn corners(self) -> [SimVec2; 4] {
        let (a, d, c) = (self.across, self.down, self.centre);
        [c + a + d, c - a + d, c - a - d, c + a - d]
    }
}

/// **The turn a piece's berth stands it at.**
#[must_use]
pub const fn berth_turn(piece: &Piece) -> Turn {
    piece.loc.spot().turn
}

/// **The turn and the lift a piece's berth stands it at**: the two halves
/// of a pose no rect carries, as every pose function takes them.
#[must_use]
pub const fn berth_at(piece: &Piece) -> (Turn, u16) {
    (berth_turn(piece), piece.loc.lift())
}

/// The pick body a hold berth carries, wherever the rig's own frame
/// leaves its chart's. Three ways that happens, one answer.
///
/// A rig that STANDS is nowhere near the flat chart it berths on: floor
/// cargo rises off the deck, a pendant hangs under the ceiling slab, so
/// aiming at the top of a wardrobe and projecting that ray onto the
/// deck answers about a plate two steps behind it, skewed and mirrored
/// (the playtest's top-right cubby selecting the top-left one).
///
/// A wall rig drawn off its chart's own lie — a flank's or the front's
/// upright frame, or any turn of its own — lies in its chart's plane but
/// turned on it, so a point read on the chart is a point of the net and
/// not of the body: the tank on a side wall wears its grab across the
/// bottom and would route carry down one flank. Same defect class, other
/// plane. The face reads the body and lays the reading onto the net
/// ([`onto_net`]), so the sim can carry it back into the piece's frame.
///
/// And a body LIFTED off its chart — a vase raised off the deck, a
/// painting carried out from its wall (docs/BAY.md, "Lift") — is the
/// first case on any chart: the chart is a lift behind it, and a ray
/// through the body meets the chart somewhere else at every angle but
/// square on. Its face rides the lifted pose, so the aim that lands on
/// the body reads the body.
///
/// **Wall cargo drawn on its chart's own lie, at no lift, still carries
/// none, and the
/// reason is the room's own hardware.** There the chart lies in the
/// rig's very plane and answers for the rig's very cells, so the
/// reading is right for anything but a glancing aim at a deep body —
/// and it was measured what curing that costs. A wall berth's cells are
/// where a doorway's amber latch is bolted too, and a latch
/// stands two millimetres proud of the plane a body berthed over it
/// reaches a hand's breadth out of. Give that body a pick region and it
/// outranks the latch from every stance in the room: a pane hung on the
/// aft wall beside a cabin's own doorway stands across that latch, and
/// with one the monkey could not part a seam in nineteen thousand
/// frames. The glancing read is worth less than the seam.
///
/// The showcase used to supply that pane without meaning to — its bay
/// window rode the market and came home onto exactly that berth — and
/// it berths aboard now
/// (`crate::fixture::tests::the_showcase_leaves_every_seam_latch_workable`).
/// That is a debug board fixed, not a rule: the cell is still a berth
/// and a player may still take it.
#[must_use]
pub fn standing_surface(
    charts: &[(Station, SimSurface)],
    (kind, look): (Kind, Look),
    rect: Rect,
    (turn, lift): (Turn, u16),
) -> Option<SimSurface> {
    let (station, surface) = chart_at(charts, rect_center(rect))?;
    let surf = station.surf()?;
    let stands = surf.flat();
    if !(stands || lift > 0 || off_its_chart(station, &surface, turn)) {
        return None;
    }
    // The footprint the sim lays here, planned the way the sim plans it:
    // this chart's, centred on the rect's own middle, at this turn. A
    // rect's middle is a whole fine unit, which `fine_at` names exactly.
    let room = chart_room(&surface)?;
    let foot = cargo::Foot::planned(kind, surf, layout::fine_at(room, rect_center(rect)), turn);
    let site = site_on(station, &surface, kind, rect, (turn, lift));
    Some(standing_face(kind, look, Ground::of(room, foot), site))
}

/// Hang, move, and retire the surfaces that ride the cargo: an
/// instrument's station on its own glass, a standing rig's pick face on
/// its own body. Runs before the pointer so the ray meets surfaces that
/// agree with the hardware they are painted on; a jettisoned (or
/// carried) piece simply has none, and `aimed_station`, the
/// focus poses, and the pointer all skip what is not there.
fn ride_pieces(
    mut commands: Commands,
    shell: Res<Shell>,
    charts: Query<(&Station, &SimSurface), Without<Riding>>,
    mut riders: Query<(Entity, &Riding, &Station, &mut SimSurface)>,
) {
    let charts: Vec<(Station, SimSurface)> = charts
        .iter()
        .map(|(station, surface)| (*station, *surface))
        .collect();
    let sim = &shell.bridge.sim;
    let in_hand = sim.held(0).map(|held| held.piece);
    let mut live: Vec<(u32, Station, SimSurface)> = Vec::new();
    for piece in sim.pieces() {
        // A piece in hand rides the crosshair, not a berth: its surfaces
        // come down until it lands, so the carry never aims at itself.
        if in_hand == Some(piece.id) {
            continue;
        }
        let rect = layout::piece_rect(sim.rooms(), piece);
        // Whichever room the berth is in: an instrument carries its
        // station wherever it hangs, and a standing rig carries its own
        // pick face wherever it stands. A crate staged on the furnace's
        // deck is floor cargo one room over, and is grabbed by its body
        // for exactly the reason floor cargo always was.
        if matches!(piece.loc, Loc::Hold { .. })
            && let Some(face) =
                standing_surface(&charts, (piece.kind, piece.look), rect, berth_at(piece))
        {
            live.push((piece.id, Station::Standing, face));
        }
    }
    // Matched by piece AND station: one piece may carry both a station
    // and a face, and neither may inherit the other's quad.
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

/// Cubic ease-out, the module's one easing curve.
fn ease_out(t: f32) -> f32 {
    let u = 1.0 - t;
    u.mul_add(-u * u, 1.0)
}

/// Centre of a sim rect.
const fn rect_center(rect: Rect) -> SimVec2 {
    SimVec2::new(rect.w.mul_add(0.5, rect.x), rect.h.mul_add(0.5, rect.y))
}

/// A chunky low-poly sphere.
fn ico(radius: f32) -> Mesh {
    Sphere::new(radius)
        .mesh()
        .ico(1)
        .expect("icosphere subdivisions in range")
}

// ----------------------------------------------------------------- overlays --

/// Pre-spawn everything that waits dark for a sim state to light it: the
/// footprint patch and its slash, the violation frame bars, and the
/// glyph bar pool.
fn spawn_overlays(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    skin: Res<Skin>,
) {
    let slash_mat = glow::phosphor(&mut materials, palette::LAMP_NO, 3.0);
    let flash_mat = glow::phosphor(&mut materials, palette::LAMP_NO, 0.0);
    let glyph_mat = glow::phosphor(&mut materials, palette::GLINT, 0.0);
    commands.insert_resource(SharedBits {
        slash: slash_mat.clone(),
        flash: flash_mat.clone(),
        glyph: glyph_mat.clone(),
        stamps: crate::stamps::Stamps::bake(&mut images, &mut materials, STAMP_GLOW),
    });

    // The footprint patch: one plate and one slash, aimed every frame at
    // the berth the carry previews ([`footprint_patch`]). The plate owns
    // its material because it changes hue with the ruling.
    let slash = commands
        .spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(slash_mat),
            Transform::default(),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
        Mesh3d(skin.cube.clone()),
        MeshMaterial3d(glow::phosphor(&mut materials, palette::LAMP_OK, 0.0)),
        Transform::default(),
        Visibility::Hidden,
        FootPatch { slash },
    ));

    // The violation flash's frame bars — four per bay surface — and the
    // glyph pool, all aimed when a hard reject lands. The gantry that
    // used to spawn here is `rig::spawn`'s furniture now: the bay owns
    // its own frame.
    for i in 0..8_u8 {
        commands.spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(flash_mat.clone()),
            Transform::default(),
            Visibility::Hidden,
            VioBar(i),
        ));
    }
    for i in 0..GLYPH_BARS {
        commands.spawn((
            Mesh3d(skin.cube.clone()),
            MeshMaterial3d(glyph_mat.clone()),
            Transform::default(),
            Visibility::Hidden,
            GlyphBar(i),
        ));
    }
}

// -------------------------------------------------------------------- cues --

/// Latch what this frame's cues mean for cargo before the view systems run:
/// the settle target, the violation flash, and yesterday's carry.
fn latch_cues(
    shell: Res<Shell>,
    pointer: Res<VirtualPointer>,
    mut memo: ResMut<HeldMemo>,
    mut settle: ResMut<PendingSettle>,
    mut flash: ResMut<FlashState>,
) {
    let sim = &shell.bridge.sim;
    for cue in sim.cues() {
        match cue {
            Cue::Place => settle.0 = memo.grip,
            Cue::Reject { hard: true } => {
                if let Some(rule) = sim.last_violation() {
                    // The berth the drop would have taken: the one the
                    // carry previewed on its last frame, which is where
                    // the ghost stood and the patch burned red. The
                    // release has already let go, so the preview cannot
                    // be asked again; it ran the release's own function
                    // on the same board, a frame of aim earlier. A
                    // refusal with nothing previewed flashes the one cell
                    // under the hand.
                    flash.left = FLASH_LEN;
                    flash.area = memo.berth.or_else(|| {
                        layout::cell_at(pointer.sim)
                            .map(|(room, x, y)| Ground::of(room, cargo::Foot::cell(x, y)))
                    });
                    // The rule picks the glyph, and Suspicious the violet.
                    flash.rule = Some(rule);
                }
            }
            Cue::Reseed => {
                flash.left = 0.0;
                flash.area = None;
                flash.rule = None;
                settle.0 = None;
            }
            _ => {}
        }
    }
    memo.grip = sim.held(0).map(|held| held.piece);
    memo.berth = previewed(&shell.bridge, pointer.sim).map(|preview| preview.ground);
}

// -------------------------------------------------------------------- sync --

/// Diff the sim's pieces against the spawned rigs: spawn the new, despawn
/// the gone (everything on `Cue::Reseed`), re-aim each rig at its berth,
/// and run the glide/settle tweens. The tween interpolates scale along
/// with position, so a piece changing scale between berths grows or
/// shrinks across the same glide.
#[allow(clippy::too_many_arguments)]
fn sync_pieces(
    mut commands: Commands,
    time: Res<Time>,
    shell: Res<Shell>,
    skin: Res<Skin>,
    shared: Res<SharedBits>,
    surfaces: Query<(&Station, &SimSurface)>,
    mut index: ResMut<PieceIndex>,
    mut settle: ResMut<PendingSettle>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut rigs: Query<(&mut PieceRig, &mut Transform, &mut Visibility)>,
) {
    let sim = &shell.bridge.sim;

    // A new world means new cargo: clear everything and respawn below.
    if sim.cues().iter().any(|cue| matches!(cue, Cue::Reseed)) {
        for (_, entity) in index.0.drain() {
            commands.entity(entity).despawn();
        }
    }

    for piece in sim.pieces() {
        // A piece that has become something else to look at is built
        // again from scratch: a rig is never patched.
        if let Some(&entity) = index.0.get(&piece.id)
            && rigs
                .get(entity)
                .is_ok_and(|(rig, _, _)| rig.drawn != drawn(piece))
        {
            commands.entity(entity).despawn();
            index.0.remove(&piece.id);
        }
        let Some((goal, rot, scale)) = berth_site(sim.rooms(), piece, &surfaces) else {
            // A berth with no chart under it this frame: hide, never
            // crash — the sim's rules say this cannot happen, and the
            // view's job is to stay standing if it somehow does.
            if let Some(&entity) = index.0.get(&piece.id)
                && let Ok((_, _, mut vis)) = rigs.get_mut(entity)
            {
                vis.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        if let Some(&entity) = index.0.get(&piece.id) {
            let Ok((mut rig, transform, mut vis)) = rigs.get_mut(entity) else {
                continue;
            };
            vis.set_if_neq(Visibility::Visible);
            if (goal - rig.goal).length_squared() > 1e-8 {
                rig.from = transform.translation;
                rig.rot_from = transform.rotation;
                rig.scale_from = transform.scale;
                rig.goal = goal;
                rig.rot_goal = rot;
                rig.scale_goal = scale;
                rig.ease = 0.0;
            }
            if settle.0 == Some(piece.id) {
                rig.settle = SETTLE_LEN;
                settle.0 = None;
            }
        } else {
            let place = Transform::from_translation(goal)
                .with_rotation(rot)
                .with_scale(scale);
            let entity = spawn_rig(
                &mut commands,
                &mut meshes,
                &mut materials,
                &skin,
                &shared,
                piece,
                place,
            );
            index.0.insert(piece.id, entity);
        }
    }

    // Despawn whatever the sim no longer knows.
    index.0.retain(|id, entity| {
        let live = sim.pieces().iter().any(|piece| piece.id == *id);
        if !live {
            commands.entity(*entity).despawn();
        }
        live
    });

    // The tweens: glide to the berth, settle after a place.
    let dt = time.delta_secs();
    for (mut rig, mut transform, _) in &mut rigs {
        rig.ease = (rig.ease + dt).min(EASE_LEN);
        rig.settle = (rig.settle - dt).max(0.0);
        let eased = ease_out(rig.ease / EASE_LEN);
        let heat = rig.settle / SETTLE_LEN;
        let settle_scale = (heat * heat).mul_add(0.1, 1.0);
        transform.translation = rig.from.lerp(rig.goal, eased);
        transform.rotation = rig.rot_from.slerp(rig.rot_goal, eased);
        transform.scale = rig.scale_from.lerp(rig.scale_goal, eased) * settle_scale;
    }
}

// ---------------------------------------------------------------- fixtures --

/// The fixtures' live state, read fresh from the sim's own predicates
/// each frame: lamp bulbs and their point lights ease between lit and
/// dark glass over [`LAMP_WAKE`] seconds (`lamp_lit` — hold only; a lamp
/// riding a shelf or pad is dark), and potted plants blossom exactly
/// where `lit_within_reach` says the lamplight falls.
///
/// The lights themselves are gated through [`Dimmable`]'s base intensity:
/// fx.rs's `dim_cabin` overwrites `PointLight::intensity` from it every
/// frame, so the omen keeps dimming fixture light with no special case.
fn sync_fixtures(
    time: Res<Time>,
    shell: Res<Shell>,
    mains: Res<crate::fx::Mains>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lamps: Query<(&mut LampGlow, &mut Dimmable)>,
    mut blossoms: Query<(&Blossom, &mut Visibility)>,
) {
    let pieces = shell.bridge.sim.pieces();
    let rooms = shell.bridge.sim.rooms();
    let power = mains.level;
    let step = time.delta_secs() / LAMP_WAKE;
    for (mut lamp, mut dimmable) in &mut lamps {
        let piece = pieces.iter().find(|piece| piece.id == lamp.piece);
        // Lit, and not hushed by a ruin fragment's hum beside it.
        let lit = piece.is_some_and(|piece| cargo::lamp_burning(rooms, pieces, piece));
        lamp.level = if lit {
            (lamp.level + step).min(1.0)
        } else {
            (lamp.level - step).max(0.0)
        };
        // The glass goes with the power in the blackout, as the light
        // under it does (fx.rs); candles keep theirs.
        let shine = if piece.is_some_and(|piece| cargo::electric(piece.kind)) {
            lamp.level * power
        } else {
            lamp.level
        };
        let lumens = match piece.map(|piece| piece.kind) {
            Some(Kind::CeilingLamp | Kind::Chandelier) => CEILING_LUMENS,
            Some(Kind::SlotMachine) => SLOT_LUMENS,
            _ => LAMP_LUMENS,
        };
        dimmable.intensity = lumens * lamp.level;
        if let Some(glass) = &lamp.mat
            && let Some(mut mat) = materials.get_mut(glass)
        {
            glow::set_lamp(&mut mat, lamp.color, shine);
        }
        for fitting in &lamp.lit {
            if let Some(mut mat) = materials.get_mut(fitting) {
                glow::set_fitting(&mut mat, shine);
            }
        }
    }
    for (blossom, mut visibility) in &mut blossoms {
        let blooming = pieces.iter().any(|piece| {
            piece.id == blossom.piece
                && matches!(piece.loc, Loc::Hold { .. })
                && cargo::Foot::at(rooms, piece).is_some_and(|(room, foot)| {
                    rooms
                        .net(room)
                        .is_some_and(|host| cargo::lit_within_reach(host, pieces, room, foot))
                })
        });
        *visibility = if blooming {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

/// **Screens go dead in the hum and the blackout**: each monitor's and
/// tower's lit glass eases toward dark while a ruin fragment stands within
/// its reach (`cargo::hushed_in`) or the ship's power is out
/// (`Sim::light`), and back as either passes — the pack's own glow, never
/// brighter.
fn sync_screens(
    time: Res<Time>,
    shell: Res<Shell>,
    mains: Res<crate::fx::Mains>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut screens: Query<&mut ScreenGlow>,
) {
    let sim = &shell.bridge.sim;
    let (pieces, rooms) = (sim.pieces(), sim.rooms());
    let step = time.delta_secs() / LAMP_WAKE;
    for mut screen in &mut screens {
        let alive = pieces
            .iter()
            .find(|piece| piece.id == screen.piece)
            .is_some_and(|piece| {
                matches!(piece.loc, Loc::Hold { .. }) && !cargo::hushed_in(rooms, pieces, piece)
            });
        let target = if alive { mains.level } else { 0.0 };
        screen.level = if screen.level < target {
            (screen.level + step).min(target)
        } else {
            (screen.level - step).max(target)
        };
        for (glass, pack) in &screen.lit {
            if let Some(mut mat) = materials.get_mut(glass) {
                mat.emissive = *pack * screen.level;
            }
        }
    }
}

/// Show each covering's berth-true body — laid flat versus rolled or
/// canned — and ease every luminous coat between dark and burning. A
/// carried covering rides packed even though the sim parks its `Loc` at
/// the origin mid-drag, so the hand never holds a flattened coat. The
/// glow feeds the same two sinks a lamp does: its own glass instance and
/// the tinge light's [`Dimmable`] base (fx.rs owns the omen math).
fn sync_dressings(
    time: Res<Time>,
    shell: Res<Shell>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut forms: Query<(&DressForm, &mut Visibility)>,
    mut coats: Query<(&mut CoatGlow, &mut Dimmable)>,
) {
    let sim = &shell.bridge.sim;
    let pieces = sim.pieces();
    let in_hand = |id: u32| sim.held(0).is_some_and(|held| held.piece == id);
    let lies = |id: u32| {
        pieces
            .iter()
            .find(|piece| piece.id == id)
            .is_some_and(|piece| matches!(piece.loc, Loc::Laid { .. }))
            && !in_hand(id)
    };
    for (form, mut vis) in &mut forms {
        vis.set_if_neq(if lies(form.piece) == form.laid {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let step = time.delta_secs() / LAMP_WAKE;
    for (mut coat, mut dimmable) in &mut coats {
        let burning = lies(coat.piece);
        coat.level = if burning {
            (coat.level + step).min(1.0)
        } else {
            (coat.level - step).max(0.0)
        };
        dimmable.intensity = COAT_LUMENS * coat.level;
        if let Some(glass) = &coat.mat
            && let Some(mut mat) = materials.get_mut(glass)
        {
            glow::set_lamp(&mut mat, coat.color, coat.level * COAT_GLOW);
        }
    }
}

// ------------------------------------------------------------------- carry --

/// The held piece rides the hand, wearing its legality frame — `LAMP_OK`
/// glow for a drop that would land, `LAMP_NO` plus a diagonal slash for
/// one that would not. A carry is worked in the room and nowhere else:
///
/// - **Roaming**: the ghost, standing on the berth the drop at the
///   crosshair would take, exactly as it will land there; aimed at
///   nothing placeable — the pointer parks off the bay constantly
///   mid-walk — it floats low-center ahead of the camera, carried in both
///   arms rather than visually dropped.
/// - **Parked**, with the menu or the desktop holding the cursor and the
///   camera standing still: where it last stood, ghost or arm.
/// - **Gliding** back out of a focus a press there lifted it in
///   (`rig::steer`): on the arm, which goes with the camera.
///
/// There is no focus drag. A carry never glides to a station any more —
/// a click with a piece in hand is the drop — so nothing is carried over
/// a station's glass, and a focus a piece is lifted in lets go of it.
#[allow(clippy::too_many_arguments)]
fn carry_held(
    shell: Res<Shell>,
    pointer: Res<VirtualPointer>,
    camera_rig: Res<crate::rig::CameraRig>,
    camera: Single<&Transform, With<crate::rig::CabinCamera>>,
    surfaces: Query<(&Station, &SimSurface)>,
    index: Res<PieceIndex>,
    mut carry: ResMut<CarryState>,
    mut rigs: Query<(&mut PieceRig, &mut Transform), Without<crate::rig::CabinCamera>>,
    mut vis: Query<&mut Visibility, Without<PieceRig>>,
) {
    let sim = &shell.bridge.sim;
    let held = sim.held(0);

    // The previous carry ended (or swapped): put its refusal away.
    if let Some(prev) = carry.carrying
        && held.map(|held| held.piece) != Some(prev)
        && let Some(&entity) = index.0.get(&prev)
        && let Ok((rig, _)) = rigs.get_mut(entity)
        && let Ok(mut shown) = vis.get_mut(rig.slash)
    {
        *shown = Visibility::Hidden;
    }

    let Some(held) = held else {
        carry.carrying = None;
        carry.last = None;
        return;
    };
    carry.carrying = Some(held.piece);
    let Some(&entity) = index.0.get(&held.piece) else {
        return;
    };
    let Ok((mut rig, mut transform)) = rigs.get_mut(entity) else {
        return;
    };

    let kind = sim
        .pieces()
        .iter()
        .find(|piece| piece.id == held.piece)
        .map(|piece| piece.kind);

    // Aimed at nothing placeable — off every net — or carried along by a
    // glide: hitched low on one arm, off center and compact, its open face
    // turned back toward the carrier, so the carrier keeps their view
    // (occlusion, BAY.md). A carry pose, not a preview, and the one place
    // a carried piece is not at full size.
    let hitched = || {
        let forward = *camera.forward();
        let level = Vec3::new(forward.x, 0.0, forward.z).normalize_or(Vec3::NEG_Z);
        (
            camera.translation + forward * CARRY_AHEAD + *camera.right() * CARRY_SIDE
                - Vec3::Y * CARRY_DOWN,
            Quat::from_rotation_y((-level.x).atan2(-level.z)),
            rig.scale_goal * CARRY_COMPACT,
        )
    };
    let (pos, rot, scale) = if camera_rig.roaming() {
        // **The ghost stands EXACTLY where and how the piece will land**:
        // the berth's own pose ([`site_on`]) — its place, its turn, its
        // lift, its scale — and nothing added (docs/BAY.md, "Lift, and
        // the keys"). The owner never liked the re-scaling, and a ghost a
        // tenth large and a lift proud of its berth promised a pose the
        // piece would not take. It reads as a ghost by its outline, which
        // wears the drop's ruling (`crate::outline`), and its refusal
        // slash, not by its size.
        //
        // The berth is the sim's own answer for this aim ([`previewed`]),
        // so the ghost slides a fine unit at a time as the aim does, turns
        // as the wheel does and rises as the lift keys do, and the release
        // cannot put the piece anywhere the ghost was not. The aim is the
        // room's own, read through whatever cargo stands in the way
        // (`surface::pick`), so the ghost goes where the crosshair meets
        // the room and never onto another piece's ground for being in
        // front of it.
        let ghost = kind.and_then(|kind| {
            let preview = previewed(&shell.bridge, pointer.sim)?;
            let (berth, plane) = chart_of(&surfaces, rect_center(preview.rect))?;
            Some(site_on(
                berth,
                &plane,
                kind,
                preview.rect,
                (preview.turn, preview.lift),
            ))
        });
        ghost.unwrap_or_else(hitched)
    } else if camera_rig.parked
        && let Some(last) = carry.last
    {
        last
    } else {
        hitched()
    };
    carry.last = Some((pos, rot, scale));

    transform.translation = pos;
    transform.rotation = rot;
    transform.scale = scale;
    // Keep the tween anchored to the hand, so the eventual drop glides
    // from here to the berth instead of teleporting — growing back to
    // full size out of a compact carry, and going nowhere at all from a
    // ghost, which already stands where the piece lands.
    rig.from = pos;
    rig.rot_from = rot;
    rig.scale_from = scale;
    rig.ease = 0.0;

    // The ruling itself is the outline's ([`crate::outline`]): a
    // refused carry wears the red line and a legal one the green. What
    // stays here is the SHAPE half of it, because a ruling that rode
    // hue alone would be a ruling half the room could not read.
    if let Ok(mut v) = vis.get_mut(rig.slash) {
        *v = if held.legal {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }
}

// -------------------------------------------------------------------- x-ray --

/// Distance from `p` to the segment `a..b`, metres.
fn segment_distance(a: Vec3, b: Vec3, p: Vec3) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - ab.mul_add(Vec3::splat(t), a)).length()
}

/// The focus x-ray (the occlusion defect class, BAY.md): while the
/// camera glides to or parks at a focus, any room cargo standing
/// between the eye and the focused panels goes see-through — body
/// hidden, its footprint frame lit dim glint as the "something stands
/// here" outline. Placement is never refused for camera reasons; the
/// renderer copes, and the outline keeps the ghost honest.
///
/// Desk rows are exempt (they are the focused content), coverings lie
/// flat and cannot blind, and the held piece is the player's own hand.
#[allow(clippy::too_many_arguments)]
fn xray_focus(
    mut commands: Commands,
    shell: Res<Shell>,
    camera_rig: Res<crate::rig::CameraRig>,
    camera: Single<&Transform, With<crate::rig::CabinCamera>>,
    surfaces: Query<(&Station, &SimSurface)>,
    index: Res<PieceIndex>,
    mut ghosts: ResMut<crate::outline::Ghosts>,
    rigs: Query<(&PieceRig, &Transform, Option<&XRayed>), Without<crate::rig::CabinCamera>>,
    mut vis: Query<&mut Visibility, Without<PieceRig>>,
) {
    use crate::rig::{Focus, Mode};
    ghosts.0.clear();
    let focus = match camera_rig.mode {
        Mode::ToFocus { focus, .. } | Mode::Focused { focus } => Some(focus),
        Mode::Roam | Mode::ToRoam { .. } => None,
    };
    // Sightline targets: the focused panel group's centers and corners.
    let mut targets: Vec<Vec3> = Vec::new();
    if let Some(focus) = focus {
        for (station, surface) in &surfaces {
            if Focus::of(*station) == Some(focus) {
                targets.push(surface.center);
                for (su, sv) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    targets.push(surface.center + surface.half_u * su + surface.half_v * sv);
                }
            }
        }
    }
    let sim = &shell.bridge.sim;
    let held = sim.held(0).map(|held| held.piece);
    let eye = camera.translation;
    for piece in sim.pieces() {
        let Some(&entity) = index.0.get(&piece.id) else {
            continue;
        };
        let Ok((rig, transform, xrayed)) = rigs.get(entity) else {
            continue;
        };
        let candidate = matches!(piece.loc, Loc::Hold { .. }) && held != Some(piece.id);
        let occludes = candidate && !targets.is_empty() && {
            let (w, h) = piece.kind.upright();
            let radius = Vec2::new(
                f32::from(w) * layout::CELL * transform.scale.x,
                f32::from(h) * layout::CELL * transform.scale.y,
            )
            .length()
            .mul_add(0.5, XRAY_MARGIN);
            targets
                .iter()
                .any(|&target| segment_distance(eye, target, transform.translation) < radius)
        };
        if occludes {
            // Asserted every ghosted frame, not just on the transition:
            // `carry_held` may hide the frame the same frame a drop
            // lands, and idempotent writes cost nothing.
            if xrayed.is_none() {
                commands.entity(entity).insert(XRayed);
            }
            if let Ok(mut v) = vis.get_mut(rig.body_root) {
                *v = Visibility::Hidden;
            }
            // The outline shows only during the glide ("something
            // stands here, you are flying through it"); parked at the
            // focus, the ghost goes fully clear — nothing draws over
            // the interface being worked (playtest call-out).
            if matches!(camera_rig.mode, Mode::ToFocus { .. }) {
                ghosts.0.push(piece.id);
            }
        } else if xrayed.is_some() {
            commands.entity(entity).remove::<XRayed>();
            if let Ok(mut v) = vis.get_mut(rig.body_root) {
                *v = Visibility::Visible;
            }
        }
    }
}

// -------------------------------------------------------------------- hints --

/// **The footprint patch**: while a piece is held, one plate lies on the
/// chart under the berth its drop would take ([`previewed`]), the shape
/// of that berth's footprint at the turn it is carried at — `LAMP_OK`
/// for a drop that would land, `LAMP_NO` and a slash corner to corner
/// for one the arbiter refuses (shape channel: illegality never rides
/// hue alone). A soft miss — a room's own goods, which cross only at the
/// handshake — lights nothing, because nothing would be refused: the
/// piece simply goes home.
///
/// It replaces a plate per cell. Those lit the cells a footprint
/// anchored on the aimed cell would cover, and a berth is not a cell any
/// more: a drop centres, clamps, and snaps, so per-cell plates lit
/// ground the drop never took. One plate moved onto the berth itself
/// cannot disagree with the drop, and the ruling it wears is the drop's
/// own.
///
/// **It is the footprint, not the box round it.** The plate is laid
/// along the footprint's own two half-axes ([`Ground`]), so a crate
/// carried a seventh of a turn round lights the seventh-turned quad it
/// would stand on, and its slash runs from the footprint's own top left
/// to its own bottom right and turns with it.
///
/// **It rides the lift, and the ghost does not move for it.** The ghost
/// stands exactly where the piece lands ([`carry_held`]), so it is the
/// patch that keeps out of the ghost's way: it is laid at its rung off
/// the berth's own plane — the chart's, carried out by the berth's lift
/// ([`Ground::off`]) — so it stands in the same place against the
/// ghost's faces at every lift, and one sweep of every kind's rig at no
/// lift proves it never shares a plane with one at any lift.
/// Against the surface it is a rung of the decal ladder at no lift and
/// further off it at any other. A raised piece's patch lies under it,
/// at its own height.
fn footprint_patch(
    shell: Res<Shell>,
    pointer: Res<VirtualPointer>,
    surfaces: Query<(&Station, &SimSurface)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    patch: Single<(
        &FootPatch,
        &MeshMaterial3d<StandardMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
    mut slashes: Query<(&mut Transform, &mut Visibility), Without<FootPatch>>,
) {
    let (patch, material, mut transform, mut visibility) = patch.into_inner();
    let lit = previewed(&shell.bridge, pointer.sim).and_then(|preview| {
        let legal = match preview.verdict {
            Ok(()) => true,
            Err(Some(_)) => false,
            Err(None) => return None,
        };
        let (station, surface) = chart_of(&surfaces, preview.ground.centre)?;
        Some((preview.ground, legal, station, surface))
    });
    let Some((ground, legal, station, surface)) = lit else {
        visibility.set_if_neq(Visibility::Hidden);
        if let Ok((_, mut slash)) = slashes.get_mut(patch.slash) {
            slash.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    // Two sim units in from the footprint's edge all round, so the plate
    // reads as laid under the piece rather than painted to its rim.
    let off = ground.off(&surface);
    *transform = plate(
        station,
        &surface,
        ground.centre,
        (stretched(ground.across, -2.0), stretched(ground.down, -2.0)),
        (OVERLAY_LIFT + off, crate::rig::layer::SKIN),
    );
    visibility.set_if_neq(Visibility::Visible);
    if let Some(mut mat) = materials.get_mut(&material.0) {
        let col = if legal {
            palette::LAMP_OK
        } else {
            palette::LAMP_NO
        };
        glow::set_lamp(&mut mat, col, 0.8);
    }
    if let Ok((mut slash, mut shown)) = slashes.get_mut(patch.slash) {
        let corner = ground.across + ground.down;
        *slash = plate(
            station,
            &surface,
            ground.centre,
            (corner * 0.82, square_to(corner, 1.3)),
            (crate::rig::layer::SLASH + off, crate::rig::layer::SKIN),
        );
        shown.set_if_neq(if legal {
            Visibility::Hidden
        } else {
            Visibility::Visible
        });
    }
}

/// **A flat bar laid on a chart**, as a unit cube's transform: the sim
/// parallelogram `centre ± along ± across` read onto `surface`, lifted
/// `lift` into the room and `thick` deep. The footprint patch, its slash
/// and the refusal frame are all one of these, laid along the sim's own
/// vectors, so each turns with the footprint it marks.
fn plate(
    station: Station,
    surface: &SimSurface,
    centre: SimVec2,
    (along, across): (SimVec2, SimVec2),
    (lift, thick): (f32, f32),
) -> Transform {
    let mid = surface.to_world(centre);
    let (u, v) = (
        surface.to_world(centre + along) - mid,
        surface.to_world(centre + across) - mid,
    );
    let inward = station.inward(surface);
    let x = u.normalize_or(Vec3::X);
    Transform::from_translation(mid + inward * lift)
        .with_rotation(Quat::from_mat3(&Mat3::from_cols(
            x,
            inward.cross(x),
            inward,
        )))
        .with_scale(Vec3::new(u.length() * 2.0, v.length() * 2.0, thick))
}

/// `v`, `by` sim units longer — shorter, for a negative `by`.
fn stretched(v: SimVec2, by: f32) -> SimVec2 {
    v * ((v.length() + by) / v.length().max(f32::EPSILON))
}

/// A vector `length` long, square to `v` on the sheet.
fn square_to(v: SimVec2, length: f32) -> SimVec2 {
    SimVec2::new(-v.y, v.x) * (length / v.length().max(f32::EPSILON))
}

// ------------------------------------------------------------ drop targets --

// -------------------------------------------------------------------- flash --

/// A glyph bar spanning `a` to `b` with `girth`, as the (centre, size,
/// tilt) triple the flash system turns into a cube transform. Endpoints
/// are panel-local sim units, +y up.
fn bar_between(a: Vec2, b: Vec2, girth: f32) -> (Vec2, Vec2, f32) {
    let d = b - a;
    ((a + b) * 0.5, Vec2::new(girth, d.length()), -d.x.atan2(d.y))
}

/// The violation glyphs, one small bar-built icon per refused rule — the
/// 2D console's hand-drawn set (the kettlebell, the mount bracket, the
/// hazard triangle, the snowflake) carried over, plus the doorway's mat.
/// Bounds and the suspicious objection stay glyphless:
/// the frame — and its violet — already says everything those rules
/// mean. Offsets are panel-local sim units, +y up; the footprint's
/// `centre` steers the affix bracket toward the surface it missed.
fn glyph_spec(rule: Option<Violation>, centre: SimVec2) -> Vec<(Vec2, Vec2, f32)> {
    let s = GLYPH_S;
    match rule {
        // The hazard triangle, chevron nosing down its middle.
        Some(Violation::Volatile) => vec![
            bar_between(
                Vec2::new(-s * 0.9, -s * 0.7),
                Vec2::new(s * 0.9, -s * 0.7),
                s * 0.18,
            ),
            bar_between(Vec2::new(-s * 0.9, -s * 0.7), Vec2::new(0.0, s), s * 0.18),
            bar_between(Vec2::new(s * 0.9, -s * 0.7), Vec2::new(0.0, s), s * 0.18),
            bar_between(
                Vec2::new(-s * 0.35, s * 0.35),
                Vec2::new(0.0, -s * 0.1),
                s * 0.16,
            ),
            bar_between(
                Vec2::new(0.0, -s * 0.1),
                Vec2::new(s * 0.35, s * 0.35),
                s * 0.16,
            ),
        ],
        // The snowflake: three arms through the centre.
        Some(Violation::Cryo) => (0..3_u8)
            .map(|i| {
                let angle = f32::from(i).mul_add(PI / 3.0, FRAC_PI_2);
                let tip = Vec2::new(angle.cos(), angle.sin()) * s;
                bar_between(-tip, tip, s * 0.16)
            })
            .collect(),
        // The bracket the fixture failed to reach, turned toward the
        // missed surface, bolts just inside the stub.
        Some(Violation::Affix(mount)) => {
            let grid_mid_x =
                f32::from(layout::GRID_COLS).mul_add(layout::CELL * 0.5, layout::GRID_ORIGIN.x);
            // `out` points off the mount surface into the room.
            let out = match mount {
                Mount::Ceiling => Vec2::new(0.0, -1.0),
                Mount::Floor => Vec2::new(0.0, 1.0),
                Mount::Wall => {
                    let left = centre.x < grid_mid_x;
                    Vec2::new(if left { 1.0 } else { -1.0 }, 0.0)
                }
            };
            let along = out.perp();
            let base = -out * (s * 0.6);
            let mut bars = vec![bar_between(base - along * s, base + along * s, s * 0.22)];
            for bolt in [-0.5_f32, 0.5] {
                bars.push((
                    base + along * (s * bolt) + out * (s * 0.3),
                    Vec2::splat(s * 0.3),
                    0.0,
                ));
            }
            bars
        }
        // Off the net, the violet objection, and a cell the room's own
        // hardware already fills: the frame alone. (Fixture is a rule
        // still owed its own glyph — the frame and the buzz carry it
        // meanwhile.)
        Some(Violation::Bounds | Violation::Suspicious | Violation::Fixture) | None => vec![],
    }
}

/// Glyph ink per rule, the 2D icons' own colors: GLINT hardware, AMBER
/// hazard, frost in the cryo core's hue.
const fn glyph_color(rule: Option<Violation>) -> Color {
    match rule {
        Some(Violation::Volatile) => palette::AMBER,
        Some(Violation::Cryo) => palette::kind_color(Kind::ReactorCell),
        _ => palette::GLINT,
    }
}

/// The hard-reject flash: a frame burning over the attempted footprint
/// for just under half a second — `LAMP_NO`, or `EERIE` when the hold
/// itself objected to a second suspicious crate — with the refused
/// rule's glyph over its middle. The frame is the footprint's own four
/// edges at the turn it was carried at, so a refusal a seventh of a turn
/// round burns round the seventh-turned ground it would have stood on;
/// the glyph keeps up as up.
fn violation_flash(
    time: Res<Time>,
    shared: Res<SharedBits>,
    surfaces: Query<(&Station, &SimSurface)>,
    mut flash: ResMut<FlashState>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bars: Query<(&VioBar, &mut Transform, &mut Visibility), Without<GlyphBar>>,
    mut glyphs: Query<(&GlyphBar, &mut Transform, &mut Visibility), Without<VioBar>>,
) {
    flash.left = (flash.left - time.delta_secs()).max(0.0);
    let live = flash.left > 0.0;
    // The room-grid law says a footprint lies wholly in one chart, so
    // the frame no longer splits over the fold: four bars on the one
    // chart, four spare bars idle. A refused drop with its middle off
    // the net (a hole, dead space) shows nothing — the buzz carries it.
    let Some((ground, (station, surface))) = flash
        .area
        .filter(|_| live)
        .and_then(|ground| Some((ground, chart_of(&surfaces, ground.centre)?)))
    else {
        for (_, _, mut visibility) in &mut bars {
            *visibility = Visibility::Hidden;
        }
        for (_, _, mut visibility) in &mut glyphs {
            *visibility = Visibility::Hidden;
        }
        return;
    };
    let heat = flash.left / FLASH_LEN;
    let color = if matches!(flash.rule, Some(Violation::Suspicious)) {
        palette::EERIE
    } else {
        palette::LAMP_NO
    };
    if let Some(mut mat) = materials.get_mut(&shared.flash) {
        glow::set_lamp(&mut mat, color, heat);
    }
    let corners = ground.corners();
    // At the lift the refused berth stood at, as the patch it burns over
    // was ([`Ground::off`]).
    let off = ground.off(&surface);
    for (bar, mut transform, mut visibility) in &mut bars {
        if bar.0 >= 4 {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Visible;
        // One edge of the footprint, corner to corner round it, run three
        // sim units past each end so the four bars meet at the corners.
        let (from, to) = (
            corners[usize::from(bar.0)],
            corners[usize::from(bar.0 + 1) % 4],
        );
        let half = (to - from) * 0.5;
        *transform = plate(
            station,
            &surface,
            from + half,
            (stretched(half, 3.0), square_to(half, 1.5)),
            (crate::rig::layer::FLASH + off, 0.003),
        );
    }

    let spec = glyph_spec(flash.rule, ground.centre);
    if let Some(mut mat) = materials.get_mut(&shared.glyph) {
        glow::set_lamp(&mut mat, glyph_color(flash.rule), heat);
    }
    let (su, sv) = (surface.scale_u(), surface.scale_v());
    // The frame follows the footprint and the GLYPH does not: a hazard
    // triangle points somewhere and a crate has a lid, so the icon is
    // drawn in its chart's upright frame over the footprint's middle,
    // whatever turn the refused piece was carried at, on every wall the
    // net folds up (charts whose columns run sideways, and the front's
    // rows that climb).
    let rot = turned_frame(station, &surface, Turn::ZERO, true);
    let anchor = surface.to_world(ground.centre)
        + station.inward(&surface) * (crate::rig::layer::GLYPH + off);
    for (bar, mut transform, mut visibility) in &mut glyphs {
        let Some(&(offset, size, tilt)) = spec.get(usize::from(bar.0)) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Visible;
        transform.translation = anchor + rot * Vec3::new(offset.x * su, offset.y * sv, 0.0);
        transform.rotation = rot * Quat::from_rotation_z(tilt);
        transform.scale = Vec3::new(size.x * su, size.y * sv, 0.003);
    }
}

// ------------------------------------------------------------------- rigs --

/// Everything the rig builder needs in one grip.
struct RigParts<'w, 's, 'a> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<StandardMaterial>,
    skin: &'a Skin,
    /// The post's stamps, for a letter's address.
    stamps: &'a crate::stamps::Stamps,
    root: Entity,
    /// Whose rig this is. Every body a rig draws is marked with it, so
    /// that the outline pass can find the parts of one piece when it has
    /// something to say about that piece (`crate::outline`).
    piece: u32,
}

impl RigParts<'_, '_, '_> {
    /// **Say that this part is part of a body worth outlining.** No
    /// second copy is drawn here and none exists until something is
    /// said about the piece: the outline pass cuts one when it needs
    /// one and leaves it (`crate::outline`), so a cabin nobody is
    /// pointing at carries no mask at all.
    fn mask(&mut self, part: Entity) {
        self.commands
            .entity(part)
            .insert(crate::outline::MaskBody::of(self.piece));
    }
}

/// **The refusal slash**: one bar drawn corner to corner across the
/// body of the piece in hand, hidden until the drop under the crosshair
/// would be refused.
///
/// It is what is LEFT of the carry tell. The frame it used to be struck
/// through is the outline pass's line now (`crate::outline`), which
/// follows the body rather than the box round it and takes the ruling's
/// hue with it. The slash stays because the ruling may not ride hue
/// alone: red and green are one channel, and a bar across a thing is
/// another.
///
/// Cut from the body's own box ([`drawn_box`]) so it reaches corner to
/// corner of whatever is being carried, and stood a little proud of it
/// so it reads as struck THROUGH the piece rather than painted on it.
fn carry_slash(
    rig: &mut RigParts<'_, '_, '_>,
    piece: &Piece,
    root: Entity,
    shared: &SharedBits,
) -> Entity {
    let (mid, half) = drawn_box(piece.kind, piece.look);
    let (hx, hy) = (half.x + SLASH_OUT, half.y + SLASH_OUT);
    rig.commands
        .spawn((
            Mesh3d(rig.skin.cube.clone()),
            MeshMaterial3d(shared.slash.clone()),
            Transform::from_xyz(mid.x, mid.y, mid.z + half.z + SLASH_OUT)
                .with_rotation(Quat::from_rotation_z((hy / hx).atan()))
                .with_scale(Vec3::new((hx * 2.0).hypot(hy * 2.0), 3.0, 3.0)),
            Visibility::Hidden,
            ChildOf(root),
        ))
        .id()
}

/// How far past the body's own rim the slash runs, in rig sim units, so
/// its ends read as clear of the thing it strikes through.
const SLASH_OUT: f32 = 2.0;

/// Spawn one piece's whole rig at `place`: its body (the prop its
/// variant draws, and whatever behaves) under one child the focus x-ray
/// can hide in a single write, and the hidden refusal slash beside it.
fn spawn_rig(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    skin: &Skin,
    shared: &SharedBits,
    piece: &Piece,
    place: Transform,
) -> Entity {
    let root = commands.spawn((place, Visibility::default())).id();
    let body_root = commands
        .spawn((Transform::default(), Visibility::default(), ChildOf(root)))
        .id();
    let mut rig = RigParts {
        commands: &mut *commands,
        meshes: &mut *meshes,
        materials: &mut *materials,
        skin,
        stamps: &shared.stamps,
        root: body_root,
        piece: piece.id,
    };
    build_kind(&mut rig, piece);
    let slash = carry_slash(&mut rig, piece, root, shared);
    commands.entity(root).insert(PieceRig {
        from: place.translation,
        goal: place.translation,
        rot_from: place.rotation,
        rot_goal: place.rotation,
        scale_from: place.scale,
        scale_goal: place.scale,
        ease: EASE_LEN,
        settle: 0.0,
        body_root,
        slash,
        drawn: drawn(piece),
    });
    root
}

// ------------------------------------------------------------- the bodies --

/// **How a body meets the chart it is berthed on**, which decides the
/// face of its berth box it is set against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lie {
    /// Standing on a deck: its sole on the box's floor.
    Stand,
    /// Hanging from a deckhead: its top against the box's ceiling.
    Hang,
    /// Hung on a wall: its back against the berth plane.
    Hung,
    /// Laid flat into a chart, a covering's dressing: its underside on
    /// the chart. `flat` turns a mesh modelled standing (a rug lies in
    /// its own `x/z`) onto the chart's plane; a wall covering is
    /// modelled facing out already (a poster's face is its `+z`).
    Laid { flat: bool },
}

impl Lie {
    /// How `kind` lies in its berth: laid where it is `laid`, and
    /// otherwise as its mount stands it.
    #[must_use]
    pub const fn of(kind: Kind, laid: bool) -> Self {
        if laid {
            return Self::Laid {
                flat: matches!(kind.tag(), Some(Tag::Covering(Some(Mount::Floor)))),
            };
        }
        match kind.mount() {
            Mount::Floor => Self::Stand,
            Mount::Ceiling => Self::Hang,
            Mount::Wall => Self::Hung,
        }
    }
}

/// **The box a kind's berth gives its body**, as `(middle, half)` in the
/// rig's local sim units: its cells across and up, and its cells of
/// depth from [`RIG_NEAR`] to [`rig_far`]; for a laid covering, the
/// footprint it covers and a sliver of height off the chart.
#[must_use]
pub fn berth_box(kind: Kind, lie: Lie) -> (Vec3, Vec3) {
    let cells = |n: u8| f32::from(n) * layout::CELL * 0.5;
    if let Lie::Laid { flat } = lie {
        let (across, span) = if flat {
            let (across, deep, _) = kind.extent();
            (across, deep)
        } else {
            kind.upright()
        };
        let rise = layout::CELL * 0.25;
        return (
            Vec3::new(0.0, 0.0, rise),
            Vec3::new(cells(across), cells(span), rise),
        );
    }
    let (across, tall) = kind.upright();
    (
        Vec3::new(0.0, 0.0, rig_mid(kind)),
        Vec3::new(cells(across), cells(tall), (rig_far(kind) - RIG_NEAR) * 0.5),
    )
}

/// **A prop fitted to a berth**: the transform its root stands at in the
/// rig's local frame, and the box it then fills there, `(middle, half)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub pose: Transform,
    pub mid: Vec3,
    pub half: Vec3,
}

/// **Fit a mesh measured as `(mid, half)` (metres, its own frame) into
/// berth box `(bmid, bhalf)` lying `lie`**: scaled uniformly as large as
/// fits but never past its own size ([`TRUE_SIZE`]), turned a quarter
/// about its up where that fits it larger, and set against the berth's
/// face — stood on its sole, hung by its top, backed onto its wall, or
/// laid on its chart.
///
/// **A small thing is drawn small** (docs/ECONOMY.md, 5, question 12): a
/// keycard or a pill bottle stands at its own size in the middle of its
/// cell rather than blown up to fill it, and only a look bigger than its
/// kind's berth is drawn down.
///
/// The whole of the drawing's claim about size, derived from the
/// committed bounds of the bought mesh (`prop::bounds`), so the art build
/// and the whitebox build stand the same box in the same place, and a
/// new variant is a line in [`crate::wares`] rather than a new rig.
#[must_use]
pub fn fit(measured: (Vec3, Vec3), (bmid, bhalf): (Vec3, Vec3), lie: Lie) -> Fit {
    let (mid, half) = measured;
    let half = half.max(Vec3::splat(1e-4));
    let (base, spin_axis) = match lie {
        Lie::Laid { flat: true } => (Quat::from_rotation_x(FRAC_PI_2), Vec3::Z),
        Lie::Laid { flat: false } => (Quat::IDENTITY, Vec3::Z),
        _ => (Quat::IDENTITY, Vec3::Y),
    };
    let reach = |turn: Quat| {
        let m = Mat3::from_quat(turn);
        m.x_axis.abs() * half.x + m.y_axis.abs() * half.y + m.z_axis.abs() * half.z
    };
    let true_size = match lie {
        Lie::Laid { .. } => TRUE_SIZE * BAY_FIT,
        _ => TRUE_SIZE,
    };
    let scale_of = |turn: Quat| {
        let r = reach(turn);
        (bhalf.x / r.x)
            .min(bhalf.y / r.y)
            .min(bhalf.z / r.z)
            .min(true_size)
    };
    let square = base;
    let quarter = Quat::from_axis_angle(spin_axis, FRAC_PI_2) * base;
    // The square lie wins a tie, and a quarter turn must buy a real
    // gain: a body is drawn the way its maker modelled it unless that
    // would draw it much smaller.
    let turn = if scale_of(quarter) > scale_of(square) * 1.02 {
        quarter
    } else {
        square
    };
    let scale = scale_of(turn);
    let filled = reach(turn) * scale;
    let centre = match lie {
        Lie::Stand => Vec3::new(bmid.x, bmid.y - bhalf.y + filled.y - SOLE_BURY, bmid.z),
        Lie::Hang => Vec3::new(bmid.x, bmid.y + bhalf.y - filled.y + SOLE_BURY, bmid.z),
        Lie::Hung => Vec3::new(bmid.x, bmid.y, filled.z - SOLE_BURY),
        Lie::Laid { .. } => Vec3::new(bmid.x, bmid.y, filled.z),
    };
    Fit {
        pose: Transform {
            translation: centre - turn * (mid * scale),
            rotation: turn,
            scale: Vec3::splat(scale),
        },
        mid: centre,
        half: filled,
    }
}

/// **A bought mesh's own size**, as a [`fit`] scale: metres into rig-local
/// sim units for a body that stands, hangs or is hung ([`RIG_UNIT`]). A
/// laid covering's rig wears no [`BAY_FIT`], so its own size is that much
/// smaller a scale.
pub const TRUE_SIZE: f32 = 1.0 / RIG_UNIT;

/// **What one piece's body is measured as**: its look's committed bounds
/// at its guise's size (`guise::Guise::bounds`), or, for a look nobody
/// has measured, a half-metre cube — which the prop layer draws as its
/// magenta marker, and which fits the berth anyway.
fn measured(guise: &crate::guise::Guise) -> (Vec3, Vec3) {
    guise
        .bounds()
        .unwrap_or((Vec3::new(0.0, 0.25, 0.0), Vec3::splat(0.25)))
}

/// **The fit of `kind` drawn in `look`, lying `lie`.**
#[must_use]
pub fn fitted(kind: Kind, look: Look, lie: Lie) -> Fit {
    fit(
        measured(&crate::wares::guise(kind, look)),
        berth_box(kind, lie),
        lie,
    )
}

/// A prop root standing in for a piece's body: the root `prop::dress`
/// hangs the mesh or its box under, marked so that whatever it hangs
/// there wears the piece's outline mark ([`mask_wares`]) and, under a
/// lamp, wakes with the lamp ([`wake_fittings`]).
#[derive(Component)]
pub struct WareBody;

/// **Hang `kind`'s look under `parent`, fitted lying `lie`.**
fn ware(rig: &mut RigParts<'_, '_, '_>, piece: &Piece, parent: Entity, lie: Lie) -> Fit {
    let fit = fitted(piece.kind, piece.look, lie);
    // The guise's colourway, tint and size ride on the prop; its size is
    // already in the fit, through `measured`.
    let prop = crate::wares::guise(piece.kind, piece.look).posed(&fit.pose);
    for root in crate::prop::spawn_props(rig.commands, parent, &[prop]) {
        rig.commands.entity(root).insert(WareBody);
        rig.mask(root);
    }
    fit
}

/// **Carry a rig's mark onto the bodies its props arrive as.** A prop's
/// mesh, or its box, is hung under its root by `prop::dress` a frame
/// after the root is spawned, and a bought mesh's bodies arrive frames
/// later still, when the loader has read the file; so the root wears the
/// mark and this hands it down to every body under it that has none.
///
/// **The copies are not bodies**, and skipping them is load-bearing:
/// `outline::paint` cuts each mask proxy as a CHILD of the body it
/// copies, so marking one would make a body with a copy of its own,
/// every frame, forever.
/// A body a prop has hung that carries no mark yet, and is not one of
/// the outline's own copies.
type Unmarked = (
    With<Mesh3d>,
    Without<crate::outline::MaskBody>,
    Without<crate::outline::MaskProxy>,
);

fn mask_wares(
    mut commands: Commands,
    roots: Query<(Entity, &crate::outline::MaskBody), With<WareBody>>,
    kin: Query<&Children>,
    bare: Query<(), Unmarked>,
) {
    for (root, mark) in &roots {
        for part in kin.iter_descendants(root) {
            if bare.contains(part) {
                commands
                    .entity(part)
                    .insert(crate::outline::MaskBody::of(mark.piece()));
            }
        }
    }
}

/// **Build one piece's body**: its look, fitted to its berth, and the
/// few hand-cut parts that are behaviour rather than drawing — a lamp's
/// light and bulb, a plant's blossoms, a coat of paint.
fn build_kind(rig: &mut RigParts, piece: &Piece) {
    let kind = piece.kind;
    let home = rig.root;
    if kind.covering() {
        // Two bodies, and the berth's layer shows one ([`sync_dressings`]).
        let packed = dress_form(rig, piece, home, false);
        ware(rig, piece, packed, Lie::of(kind, false));
        let laid = dress_form(rig, piece, home, true);
        if matches!(kind, Kind::PaintTin | Kind::LuminousPaint) {
            coat(rig, piece, laid);
        } else {
            ware(rig, piece, laid, Lie::of(kind, true));
        }
        return;
    }
    let lie = Lie::of(kind, false);
    let fit = ware(rig, piece, home, lie);
    if cargo::lamp(kind) {
        lamp(rig, piece, &fit, lie);
    } else if cargo::electric(kind) {
        rig.commands.spawn((
            ScreenGlow {
                piece: piece.id,
                lit: Vec::new(),
                level: 1.0,
            },
            ChildOf(rig.root),
        ));
    }
    if kind == Kind::PottedPlant {
        blossoms(rig, piece, &fit);
    }
    if let Some(to) = piece.addressee {
        stamp(rig, to, &fit);
    }
    if piece.spoiled() {
        mould(rig, &fit);
    }
}

/// **A letter's stamp**: the address, which is a picture, because nothing
/// in the game is written (docs/ECONOMY.md, 4.3). One stamp of the
/// destination's own (`crate::stamps`) square on the top of the bundle,
/// as large as the top allows, and one on each side, so whichever way the
/// piece is turned the address faces the crew; each lit faintly, so it
/// reads across a dim hold.
fn stamp(rig: &mut RigParts<'_, '_, '_>, to: u8, fit: &Fit) {
    let (mid, half) = (fit.mid, fit.half);
    let ink = rig.stamps.ink(to);
    let thin: f32 = 0.6;
    let proud = thin * 0.5;
    let top = half.x.min(half.z) * STAMP_SPAN;
    let front = half.x.min(half.y) * STAMP_SPAN;
    let flank = half.z.min(half.y) * STAMP_SPAN;
    // Every stamp is the cube's +z face, turned to look out of its own
    // face of the body, which is the one face a cube shows upright: up
    // the sides, and on the top with its head away from the hold's aft
    // end, where a crew mostly stands.
    let face = |at: Vec3, turn: Quat, span: f32| Transform {
        translation: at,
        rotation: turn,
        scale: Vec3::new(span, span, thin),
    };
    let mut places = vec![face(
        Vec3::new(mid.x, mid.y + half.y + proud, mid.z),
        Quat::from_rotation_x(-FRAC_PI_2),
        top,
    )];
    // A flat envelope's edges are too thin to carry one: its top does.
    for side in [-1.0_f32, 1.0] {
        if front >= STAMP_LEAST {
            places.push(face(
                Vec3::new(mid.x, mid.y, side.mul_add(half.z + proud, mid.z)),
                Quat::from_rotation_y(if side > 0.0 { 0.0 } else { PI }),
                front,
            ));
        }
        if flank >= STAMP_LEAST {
            places.push(face(
                Vec3::new(side.mul_add(half.x + proud, mid.x), mid.y, mid.z),
                Quat::from_rotation_y(side * FRAC_PI_2),
                flank,
            ));
        }
    }
    for place in places {
        let body = rig
            .commands
            .spawn((
                Mesh3d(rig.skin.cube.clone()),
                MeshMaterial3d(ink.clone()),
                place,
                ChildOf(rig.root),
            ))
            .id();
        rig.mask(body);
    }
}

/// How much of a face a stamp spans, of the face's shorter side.
const STAMP_SPAN: f32 = 1.5;

/// The smallest stamp worth sticking on a side, in rig units (about
/// seven centimetres): under that it is a speck, not a picture.
const STAMP_LEAST: f32 = 4.0;

/// How brightly a stamp burns of itself: enough to read in a dark hold,
/// not enough to be mistaken for a lamp.
const STAMP_GLOW: f32 = 0.6;

/// **Food gone off** (docs/ECONOMY.md, 5, question 5): its own body
/// browned and greened ([`rot_wares`]), and furred over the top with
/// mould, so a spoiled crate reads at a glance as the rubbish it now
/// trades as.
fn mould(rig: &mut RigParts<'_, '_, '_>, fit: &Fit) {
    let (mid, half) = (fit.mid, fit.half);
    let top = mid.y + half.y;
    let fur = Coat::enamel(palette::ROT).material(rig.materials);
    let r = half.x.min(half.z).clamp(1.5, 6.0) * 0.45;
    let mesh = rig.meshes.add(ico(r));
    for (bx, bz) in [
        (-0.55, 0.3),
        (0.4, -0.35),
        (0.1, 0.5),
        (0.6, 0.45),
        (-0.3, -0.5),
    ] {
        let body = rig
            .commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(fur.clone()),
                Transform::from_xyz(half.x.mul_add(bx, mid.x), top, half.z.mul_add(bz, mid.z))
                    .with_scale(Vec3::new(1.0, 0.55, 1.0)),
                ChildOf(rig.root),
            ))
            .id();
        rig.mask(body);
    }
    rig.commands.entity(rig.root).insert(Rotten);
}

/// Marks a spoiled piece's body root, whose bought prop [`rot_wares`]
/// browns as it lands.
#[derive(Component)]
struct Rotten;

/// A body [`rot_wares`] has already browned.
#[derive(Component)]
struct Browned;

/// **Brown a spoiled piece's bought body as its scene lands**: every
/// material under a [`Rotten`] root gets its own copy, its base colour
/// pulled toward [`palette::ROT`] — the same walk `wake_fittings` makes
/// for a lamp's glass, and for the same reason: a glTF material is shared
/// by every copy of its scene, so browning it in place would rot every
/// crate of carrots aboard.
fn rot_wares(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<Entity, With<Rotten>>,
    kin: Query<&Children>,
    bodies: Query<
        &MeshMaterial3d<StandardMaterial>,
        (Without<Browned>, Without<crate::outline::MaskProxy>),
    >,
) {
    for root in &roots {
        for part in kin.iter_descendants(root) {
            let Ok(handle) = bodies.get(part) else {
                continue;
            };
            let Some(base) = materials.get(&handle.0).cloned() else {
                continue;
            };
            let mut rotted = base;
            rotted.base_color = palette::mix(rotted.base_color, palette::ROT, ROT_TINT);
            let copy = materials.add(rotted);
            commands
                .entity(part)
                .insert((MeshMaterial3d(copy), Browned));
        }
    }
}

/// How far a spoiled body's colours are pulled toward [`palette::ROT`].
const ROT_TINT: f32 = 0.6;

/// **A lamp's live bulb**: dark glass that wakes warm, with the real
/// point light under it, seated where the lamp's light comes from — under
/// a hanging shade, in front of a sconce, at the head of a standing lamp.
/// The light rests dark ([`Dimmable`] base 0) and `sync_fixtures` eases
/// both toward `lamp_lit`; no shadow maps, per the art direction: the
/// pool of light is the point.
fn lamp(rig: &mut RigParts<'_, '_, '_>, piece: &Piece, fit: &Fit, lie: Lie) {
    let (mid, half) = (fit.mid, fit.half);
    let at = match lie {
        Lie::Hang => Vec3::new(mid.x, half.y.mul_add(-0.7, mid.y), mid.z),
        Lie::Hung => Vec3::new(mid.x, mid.y, half.z.mul_add(0.8, mid.z)),
        _ => Vec3::new(mid.x, half.y.mul_add(0.7, mid.y), mid.z),
    };
    let color = palette::mix(palette::kind_color(piece.kind), palette::GLINT, 0.35);
    let range = if matches!(lie, Lie::Hang) {
        CEILING_RANGE
    } else {
        LAMP_RANGE
    };
    let glass = Coat::phosphor(color, 0.0).material(rig.materials);
    let bulb = rig.meshes.add(ico(BULB_R));
    let ball = rig
        .commands
        .spawn((
            Mesh3d(bulb),
            MeshMaterial3d(glass.clone()),
            Transform::from_translation(at),
            ChildOf(rig.root),
        ))
        .id();
    rig.mask(ball);
    let light = rig
        .commands
        .spawn((
            PointLight {
                color,
                intensity: 0.0,
                range,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(at),
            Dimmable { intensity: 0.0 },
            LampGlow {
                piece: piece.id,
                color,
                mat: Some(glass),
                lit: Vec::new(),
                level: 0.0,
            },
            ChildOf(rig.root),
        ))
        .id();
    if !cargo::electric(piece.kind) {
        // A chandelier's candles: the blackout passes them by.
        rig.commands.entity(light).insert(Unpowered);
    }
}

/// A bulb's radius, rig sim units.
const BULB_R: f32 = 2.6;

/// **A plant's blossoms**: three buds over the top of its body, shown only
/// while its footprint sits in lamplight (`lit_within_reach`) — the 3D
/// reading of the bloom.
fn blossoms(rig: &mut RigParts<'_, '_, '_>, piece: &Piece, fit: &Fit) {
    let (mid, half) = (fit.mid, fit.half);
    let top = mid.y + half.y;
    let bud = Coat::enamel(palette::BLOSSOM).material(rig.materials);
    let mesh = rig.meshes.add(ico(2.4));
    for (bx, by, bz) in [(-0.4, 0.5, 0.3), (0.35, 1.5, -0.25), (0.05, 3.0, 0.45)] {
        let entity = rig
            .commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(bud.clone()),
                Transform::from_xyz(
                    half.x.mul_add(bx, mid.x),
                    top + by,
                    half.z.mul_add(bz, mid.z),
                ),
                Visibility::Hidden,
                Blossom { piece: piece.id },
                ChildOf(rig.root),
            ))
            .id();
        rig.mask(entity);
    }
}

/// **A laid coat of paint**: enamel a hair inside its cell so the berth
/// edge still reads, coloured by the tin's roll — or, for luminous paint,
/// glass that wakes with a faint real light under it, fed by
/// [`sync_dressings`] exactly as a lamp is fed. No pack sells a coat, so
/// this is cut here, and it is behaviour: the coat is the one state in
/// which luminous paint lights anything.
fn coat(rig: &mut RigParts<'_, '_, '_>, piece: &Piece, laid: Entity) {
    let (mid, half) = berth_box(piece.kind, Lie::of(piece.kind, true));
    let size = Vec3::new(half.x * 1.68, half.y * 1.68, 0.4);
    let at = Vec3::new(mid.x, mid.y, 0.2);
    let mesh = rig.meshes.add(Cuboid::from_size(size));
    if piece.kind == Kind::LuminousPaint {
        let hue = palette::mix(
            palette::kind_color(Kind::LuminousPaint),
            palette::PHOSPHOR,
            0.35,
        );
        let glass = Coat::phosphor(hue, 0.0).material(rig.materials);
        let body = rig
            .commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(glass.clone()),
                Transform::from_translation(at),
                ChildOf(laid),
            ))
            .id();
        rig.mask(body);
        rig.commands.spawn((
            PointLight {
                color: hue,
                intensity: 0.0,
                range: COAT_RANGE,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(mid.x, mid.y, 6.0),
            Dimmable { intensity: 0.0 },
            // Luminous paint glows on its own; the blackout cannot touch it.
            Unpowered,
            CoatGlow {
                piece: piece.id,
                color: hue,
                mat: Some(glass),
                level: 0.0,
            },
            ChildOf(laid),
        ));
    } else {
        let enamel = Coat::enamel(palette::enamel_color(piece.look.roll)).material(rig.materials);
        let body = rig
            .commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(enamel),
                Transform::from_translation(at),
                ChildOf(laid),
            ))
            .id();
        rig.mask(body);
    }
}

/// A sub-root for one of a covering's two bodies; [`sync_dressings`]
/// shows exactly one per piece.
fn dress_form(rig: &mut RigParts, piece: &Piece, home: Entity, laid: bool) -> Entity {
    rig.commands
        .spawn((
            Transform::IDENTITY,
            Visibility::Hidden,
            DressForm {
                piece: piece.id,
                laid,
            },
            ChildOf(home),
        ))
        .id()
}

/// A bought body that already carries its lamp's own material copy
/// ([`wake_fittings`]), so the walk that copies leaves it be.
#[derive(Component)]
struct Woken;

/// **A bought lamp's own glass, found as its scene lands.**
///
/// The hand-cut bulb owns a material instance from the frame it is cut,
/// and `sync_fixtures` writes the eased level into it. A purchased lamp
/// arrives frames later as a scene, and a glTF material is shared by
/// every copy of that scene — write a level into it and every lamp of
/// that look aboard wakes at once. So this walks each lamp's prop and
/// gives the lamp its own copy of every material the pack lit: one whose
/// emissive is a texture, which is the manifest's `emissive` atlas —
/// black everywhere the pack meant no light — so the level scales
/// exactly the faces Synty lit and nothing else. The copy is filed on
/// the lamp's [`LampGlow`] and written from then on like the bulb's
/// glass, and the body is marked [`Woken`] so it is not copied again. A
/// prop under anything that is not a lamp is left on the shared
/// material, burning flat as the pack meant.
fn wake_fittings(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<(Entity, &crate::outline::MaskBody), With<WareBody>>,
    kin: Query<&Children>,
    parts: Query<&MeshMaterial3d<StandardMaterial>, Without<Woken>>,
    mut lamps: Query<&mut LampGlow>,
    mut screens: Query<&mut ScreenGlow>,
) {
    for (root, mark) in &roots {
        let mut lamp = lamps.iter_mut().find(|lamp| lamp.piece == mark.piece());
        let mut screen = screens
            .iter_mut()
            .find(|screen| screen.piece == mark.piece());
        if lamp.is_none() && screen.is_none() {
            continue;
        }
        for part in kin.iter_descendants(root) {
            let Ok(worn) = parts.get(part) else {
                continue;
            };
            let lit = materials
                .get(&worn.0)
                .is_some_and(|material| material.emissive_texture.is_some());
            if !lit {
                // Nothing the pack lit: looked at once, and left be.
                commands.entity(part).insert(Woken);
                continue;
            }
            let Some(mut own) = materials.get(&worn.0).cloned() else {
                continue;
            };
            let pack = own.emissive;
            if let Some(lamp) = lamp.as_mut() {
                glow::set_fitting(&mut own, lamp.level);
            } else if let Some(screen) = screen.as_ref() {
                own.emissive = pack * screen.level;
            }
            let handle = materials.add(own);
            if let Some(lamp) = lamp.as_mut() {
                lamp.lit.push(handle.clone());
            } else if let Some(screen) = screen.as_mut() {
                screen.lit.push((handle.clone(), pack));
            }
            commands
                .entity(part)
                .insert((MeshMaterial3d(handle), Woken));
        }
    }
}

#[cfg(test)]
mod tests {
    use space_trucking::sim::room::{Plane, SHIP as CABIN};
    use space_trucking::sim::{Sim, placement_check};

    use super::*;
    use crate::rig;

    /// The ship's net.
    fn ship() -> &'static space_trucking::sim::room::Net {
        space_trucking::sim::hosts::ship()
    }

    /// The first chart aboard of `plane`, `w` by `h` cells, as a station.
    fn station_of(plane: Plane, w: u8, h: u8) -> Station {
        let net = ship();
        net.surfs()
            .find(|surf| {
                let (_, _, cw, ch) = net.chart_rect(*surf);
                surf.plane == plane && (cw, ch) == (w, h)
            })
            .map(Station::Chart)
            .expect("the ship has such a chart")
    }

    /// The well's deck.
    fn floor_station() -> Station {
        station_of(Plane::Floor, 8, 12)
    }

    /// A wall four long.
    fn starboard_station() -> Station {
        station_of(Plane::Wall, 4, 4)
    }

    /// A station's chart's sheet rect.
    fn rect_of(station: Station) -> (u8, u8, u8, u8) {
        ship().chart_rect(station.surf().expect("a chart"))
    }

    /// The well deck's sheet rect.
    fn well_rect() -> (u8, u8, u8, u8) {
        rect_of(floor_station())
    }

    fn chart(want: Station) -> SimSurface {
        rig::bay()
            .into_iter()
            .find(|(station, _)| *station == want)
            .map(|(_, surface)| surface)
            .expect("chart spawned")
    }

    /// Whether `sub` lies wholly inside `whole` — the claim a pick face
    /// makes about the cells it may answer for.
    fn within(sub: Rect, whole: Rect) -> bool {
        const SLACK: f32 = 1e-3;
        sub.x >= whole.x - SLACK
            && sub.y >= whole.y - SLACK
            && sub.x + sub.w <= whole.x + whole.w + SLACK
            && sub.y + sub.h <= whole.y + whole.h + SLACK
    }

    /// Well deck cell `(i, j)`, as a sheet cell of the ship.
    fn deck(i: u8, j: u8) -> (u8, u8) {
        let (x, y, _, _) = well_rect();
        (x + i, y + j)
    }

    /// Course `course` of a wall four long, `along` cells from its
    /// sheet-left end.
    fn starboard_cell(along: u8, course: u8) -> (u8, u8) {
        let (x, y, _, h) = rect_of(starboard_station());
        (x + along, y + h - 1 - course)
    }

    /// The berth `kind` takes with its footprint's top-left on cell
    /// `(x, y)` aboard, turned the way the game would turn it there
    /// (`cargo::anchored`): its rect, and its turn.
    fn berth_of((x, y): (u8, u8), kind: Kind) -> (Rect, Turn) {
        let (cx, cy, turn) = cargo::anchored(ship(), kind, cargo::fine(x), cargo::fine(y))
            .expect("the tests berth on real cells");
        (rect_at(cx, cy, kind, turn), turn)
    }

    /// The rect `kind` takes centred on fine `(x, y)` aboard at `turn`.
    fn rect_at(x: u16, y: u16, kind: Kind, turn: Turn) -> Rect {
        let foot =
            cargo::Foot::of(ship(), kind, x, y, turn).expect("the tests berth on real cells");
        layout::foot_rect(CABIN, foot)
    }

    /// [`site_on`] at the berth `kind` takes on cell `(x, y)` of the
    /// cabin's net, on `station`'s chart ([`berth_of`]).
    fn site_at(station: Station, at: (u8, u8), kind: Kind) -> (Vec3, Quat, Vec3) {
        let (rect, turn) = berth_of(at, kind);
        site_on(station, &chart(station), kind, rect, (turn, 0))
    }

    /// **The deck in front of a wardrobe is deck.**
    ///
    /// The apron again, this time as the player meets it: a crosshair
    /// aimed at bare deck a step in front of a standing piece used to
    /// read that piece, and reading a cabinet then reached into the
    /// cubbies it had — so a click on the floor came back holding a
    /// transit chit. Driven
    /// through [`crate::surface::pick`] from a standing eye, because
    /// that is the path the aim actually takes.
    #[test]
    fn the_deck_in_front_of_a_standing_piece_is_deck() {
        use crate::room::InRoom;
        use crate::surface::{Aimable, pick};

        // A bare deck with one wardrobe on well cell (3, 1): one cell of
        // deck, two tall. The cell beside it is bare deck.
        let (cx, cy, turn) = cargo::anchored(
            ship(),
            Kind::Cabinet,
            cargo::fine(deck(3, 1).0),
            cargo::fine(deck(3, 1).1),
        )
        .expect("on the deck");
        let board = [Piece {
            id: 0,
            kind: Kind::Cabinet,
            look: Look::PLAIN,
            addressee: None,
            rot: 0,
            loc: Loc::Hold {
                room: CABIN,
                x: cx,
                y: cy,
                turn,
                lift: 0,
            },
        }];
        let ship_rooms = Rooms::new();
        let (rooms, pieces) = (&ship_rooms, &board[..]);
        let charts = rig::bay();
        let aims: Vec<Aimable> = charts
            .iter()
            .map(|(station, surface)| Aimable {
                station: *station,
                surface: *surface,
                riding: None,
                in_room: Some(InRoom {
                    room: CABIN,
                    net: ship(),
                }),
            })
            // Standing berths only, as `ride_pieces` hangs them: a laid
            // piece lies in its chart, and carries no face.
            .chain(
                pieces
                    .iter()
                    .filter(|piece| matches!(piece.loc, Loc::Hold { .. }))
                    .filter_map(|piece| {
                        let rect = layout::piece_rect(rooms, piece);
                        standing_surface(&charts, (piece.kind, piece.look), rect, berth_at(piece))
                            .map(|surface| Aimable {
                                station: Station::Standing,
                                surface,
                                riding: Some(piece.id),
                                in_room: None,
                            })
                    }),
            )
            .collect();
        let cabinet = &board[0];
        let Loc::Hold { x, y, .. } = cabinet.loc else {
            panic!("it stands on the deck");
        };
        let (x, y) = (cargo::coarse(x), cargo::coarse(y));
        let floor = chart(floor_station());
        let eye = Vec3::new(0.0, crate::rig::EYE_HEIGHT, 0.0);
        let read_at = |cell: (u8, u8)| {
            let at = rect_center(layout::cell_rect(CABIN, cell.0, cell.1));
            let target = floor.to_world(at);
            let dir = Dir3::new(target - eye).expect("the eye is not on the deck");
            let hit = pick(
                Ray3d::new(eye, dir),
                true,
                f32::INFINITY,
                false,
                aims.iter().copied(),
            );
            layout::pick(rooms, pieces, hit.sim, hit.piece).copied()
        };
        // Its own cell answers with the wardrobe.
        let on_it = read_at((x, y)).expect("the wardrobe answers for its own cell");
        assert_eq!(
            on_it.id, cabinet.id,
            "aiming at the wardrobe read {on_it:?}"
        );
        // The next cell toward the front wall is bare deck, and bare
        // deck answers for nobody.
        assert_eq!(
            read_at((x, y + 1)).map(|piece| piece.id),
            None,
            "the deck a step in front of the wardrobe answered for something",
        );
    }

    /// The standing rule: a rig that stands OFF its chart is picked on
    /// its own face, so what the aim lands on is what the player is
    /// looking at. The hard case is the cabinet the backing rule turns —
    /// berthed against the port seam it yaws to face starboard, and the
    /// deck chart behind it can only answer about a plate two steps
    /// away, skewed and mirrored (the playtest's top-right cubby
    /// selecting the top-left one, back when it had cubbies).
    #[test]
    fn a_yawed_cabinet_is_read_on_its_own_face() {
        let charts = rig::bay();
        let floor = chart(floor_station());
        // One column wide against the port seam: the game turns it its
        // quarter, and the cabinet faces starboard.
        let (rect, turn) = berth_of(deck(0, 1), Kind::Chair);
        let (pos, rot, scale) = site_on(floor_station(), &floor, Kind::Chair, rect, (turn, 0));
        assert!(
            (rot * Vec3::Z).x > 0.9,
            "the backing rule must turn this cabinet to starboard: {:?}",
            rot * Vec3::Z
        );
        let face = standing_surface(&charts, (Kind::Chair, Look::PLAIN), rect, (turn, 0))
            .expect("a standing rig carries a face");
        assert!(
            within(face.rect, rect),
            "the face binds the silhouette's own cells, {:?} inside {rect:?}",
            face.rect
        );
        let n = Station::Standing.inward(&face);
        assert!(
            n.dot(rot * Vec3::Z) > 0.99,
            "the face must look the way the rig looks"
        );
        // Where on its own face the sim reads a point: the cabinet's own
        // frame, `(0, 0)` its top left as a person facing it sees it.
        let (rooms, cabinet) = standing(rect, turn, Kind::Chair);
        let own = |sim: SimVec2| layout::piece_frame(&rooms, &cabinet, sim);
        // Every quarter of the body the rig DRAWS is that quarter of the
        // face the sim reads, in the rig's own frame: +X its right, +Y up.
        for (sx, sy) in [(-1.0_f32, 1.0_f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let local = Vec3::new(sx * layout::CELL * 0.22, sy * layout::CELL * 0.47, 3.4);
            let drawn = pos + rot * (local * scale);
            let ray = Ray3d::new(drawn + n * 0.6, Dir3::new(-n).expect("a unit normal"));
            let (_, sim, _) = face.project(ray).expect("the face takes the aim");
            let at = own(sim).expect("on the cabinet");
            assert_eq!(
                (at.x > 0.5, at.y < 0.5),
                (sx > 0.0, sy > 0.0),
                "the ({sx}, {sy}) quarter is drawn where the sim reads {at:?}"
            );
        }
        // And the report itself, put to the test: standing in front of
        // the cabinet and aiming at the TOP-RIGHT of what is on show
        // reads the top right of its face — not its mirror.
        let eye = face.center + n * 0.9 + Vec3::Y * 0.25;
        let right = (-n).cross(Vec3::Y).normalize();
        let (across, up) = (
            face.half_u.dot(right).abs() + face.half_v.dot(right).abs(),
            face.half_u.y.abs() + face.half_v.y.abs(),
        );
        let target = face.center + right * (across * 0.5) + Vec3::Y * (up * 0.5);
        let ray = Ray3d::new(eye, Dir3::new(target - eye).expect("a look direction"));
        let (_, sim, _) = face.project(ray).expect("the aim meets the face");
        let top_right = |sim: SimVec2| own(sim).is_some_and(|at| at.x > 0.5 && at.y < 0.5);
        assert!(top_right(sim), "the top-right quadrant read {:?}", own(sim));
        // The defect it retires: that same ray, read through the flat
        // deck chart, cannot name the part the player is looking at.
        let flat = floor.project(ray).map(|(_, sim, _)| sim);
        assert!(
            flat.is_none_or(|sim| !top_right(sim)),
            "the deck chart must not be able to answer for a standing rig: {flat:?}"
        );
    }

    /// A `kind` standing on `rect` at `turn`, on the ship the boot
    /// builds: the board a face is read off.
    fn standing(rect: Rect, turn: Turn, kind: Kind) -> (Rooms, Piece) {
        let rooms = Rooms::new();
        let (x, y) = layout::fine_at(CABIN, rect_center(rect));
        let piece = Piece {
            id: 1,
            kind,
            look: Look::PLAIN,
            addressee: None,
            rot: 0,
            loc: Loc::Hold {
                room: CABIN,
                x: u16::try_from(x).expect("on the net"),
                y: u16::try_from(y).expect("on the net"),
                turn,
                lift: 0,
            },
        };
        (rooms, piece)
    }

    /// A rolled wall piece's face stands PROUD of the wall it hangs on:
    /// coplanar quads are settled by query order, which is not an
    /// answer, so the standoff is what makes the face outrank the chart
    /// for a crosshair coming out of the room.
    #[test]
    fn a_wall_face_outranks_the_chart_it_hangs_on() {
        let charts = rig::bay();
        let starboard = chart(starboard_station());
        // Turned a quarter, so the rig leaves the chart's own lie and
        // carries a face of its own.
        let (rect, _) = berth_of(starboard_cell(2, 1), Kind::WallShelf);
        let turn = Turn::QUARTER;
        let face = standing_surface(&charts, (Kind::WallShelf, Look::PLAIN), rect, (turn, 0))
            .expect("the turned shelf carries a face");
        let inward = starboard_station().inward(&starboard);
        let off = (face.center - starboard.to_world(rect_center(rect))).dot(inward);
        assert!(off > 0.02, "the face sits in the wall: {off}");
        assert!(
            Station::Standing.inward(&face).dot(inward) > 0.99,
            "the face must look into the room"
        );
        // A ray in from the room meets the face first, every time.
        let eye = face.center + inward * 1.2 + Vec3::Y * 0.2;
        let ray = Ray3d::new(eye, Dir3::new(face.center - eye).expect("a look direction"));
        let near = face.project(ray).expect("the face takes the aim").0;
        let far = starboard.project(ray).expect("the chart is behind it").0;
        assert!(near < far, "the chart answered first: {near} vs {far}");
    }

    /// **Selection follows the drawing where bodies share ground**: a
    /// vial set down in the middle of a couch is two pieces under one
    /// point, and the one the crosshair meets first is the one the aim
    /// names (`surface::VirtualPointer::aimed`). Struck on the couch's
    /// face, the couch; struck on the vial's, the vial; with no aim at
    /// all, the sim's point-pick order — the smaller piece.
    #[test]
    fn the_aim_names_the_body_the_ray_met_where_two_share_ground() {
        use crate::room::InRoom;
        use crate::surface::{Aimable, pick};

        let charts = rig::bay();
        let (rect, turn) = berth_of(deck(2, 3), Kind::Couch);
        let (rooms, couch) = standing(rect, turn, Kind::Couch);
        let vial = Piece {
            id: 2,
            kind: Kind::FineWine,
            ..couch
        };
        let board = [couch, vial];
        let face_of = |piece: &Piece| {
            let rect = layout::piece_rect(&rooms, piece);
            Aimable {
                station: Station::Standing,
                surface: standing_surface(&charts, (piece.kind, piece.look), rect, berth_at(piece))
                    .expect("a standing rig carries a face"),
                riding: Some(piece.id),
                in_room: None,
            }
        };
        let floor = Aimable {
            station: floor_station(),
            surface: chart(floor_station()),
            riding: None,
            in_room: Some(InRoom {
                room: CABIN,
                net: ship(),
            }),
        };
        // From in front of each body, at the middle of its own face: the
        // pointer lands on the one cell both stand on, and only the face
        // the ray met can say which of the two it was.
        let aimed = |piece: &Piece| {
            let face = face_of(piece).surface;
            let n = Station::Standing.inward(&face);
            let eye = face.center + n * 0.9 + Vec3::Y * 0.3;
            let ray = Ray3d::new(eye, Dir3::new(face.center - eye).expect("a look direction"));
            let hit = pick(ray, true, f32::INFINITY, false, [floor, face_of(piece)]);
            assert_eq!(
                hit.piece,
                Some(piece.id),
                "the ray met {:?}'s face",
                piece.kind
            );
            assert_eq!(
                layout::piece_at(&rooms, &board, hit.sim).map(|piece| piece.id),
                Some(vial.id),
                "the point alone is on both, and names the smaller"
            );
            layout::pick(&rooms, &board, hit.sim, hit.piece).map(|piece| piece.id)
        };
        assert_eq!(aimed(&couch), Some(couch.id));
        assert_eq!(aimed(&vial), Some(vial.id));
    }

    /// The carried ghost promises the berth it would take: it is
    /// [`site_on`]'s pose, so a piece hovering over a starboard cell
    /// stands upright (its chart's upright frame) and one hovering over a
    /// front-row floor cell at the turn the game would give it there has
    /// turned its back to the wall it would stand against.
    #[test]
    fn the_carry_preview_promises_the_berth() {
        let starboard = chart(starboard_station());
        let floor = chart(floor_station());
        let hover = |station: Station, surface: &SimSurface, kind: Kind, at: (u8, u8)| {
            let (rect, turn) = berth_of(at, kind);
            site_on(station, surface, kind, rect, (turn, 0)).1
        };
        let up = hover(
            starboard_station(),
            &starboard,
            Kind::Painting,
            starboard_cell(2, 1),
        );
        assert!(
            (up * Vec3::Y).y > 0.9,
            "a hovered painting must stand up, not lie on its side: {:?}",
            up * Vec3::Y
        );
        assert!(
            (up * Vec3::Z).dot(starboard_station().inward(&starboard)) > 0.9,
            "and still face into the room"
        );
        // The placed transform is the same one, to the last bit.
        let placed = site_at(starboard_station(), starboard_cell(2, 1), Kind::Painting).1;
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            assert!(
                (up * axis - placed * axis).length() < 1e-5,
                "the preview's {axis:?} ({:?}) drifted from the berth's ({:?})",
                up * axis,
                placed * axis
            );
        }
        // The turn the game gives a front-row body is the ghost's too.
        let backed = hover(floor_station(), &floor, Kind::Couch, deck(0, 11));
        assert!(
            (backed * Vec3::Z).z > 0.9,
            "a couch hovered on the front row must already have its back to the wall"
        );
    }

    /// **The four systems a carry is drawn by**, running headless over the
    /// cabin's own charts and holding `sim`'s carry: the cue latch, the
    /// carried ghost, the footprint patch and the refusal flash, with the
    /// handles a test reads them back by.
    struct Drawing {
        app: App,
        /// The carried piece's rig.
        carried: Entity,
        /// The footprint patch, its slash, and the patch's own material.
        patch: Entity,
        slash: Entity,
        patch_mat: Handle<StandardMaterial>,
    }

    impl Drawing {
        /// The systems, a stand-in rig for piece `held`, and a bridge
        /// holding `sim`. The fixture boot is a fresh sim from the save,
        /// and a save holds no carry, so the carry is handed over after.
        fn of(sim: Sim, held: u32) -> Self {
            let mut app = App::new();
            app.init_resource::<Time>()
                .init_resource::<Assets<StandardMaterial>>()
                .init_resource::<PieceIndex>()
                .init_resource::<HeldMemo>()
                .init_resource::<PendingSettle>()
                .init_resource::<CarryState>()
                .init_resource::<FlashState>()
                .init_resource::<VirtualPointer>()
                .insert_resource(crate::rig::CameraRig::boot(None))
                .add_systems(
                    Update,
                    (latch_cues, carry_held, footprint_patch, violation_flash).chain(),
                );
            let (slash_mat, flash, glyph, patch_mat) = {
                let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
                (
                    materials.add(StandardMaterial::default()),
                    materials.add(StandardMaterial::default()),
                    materials.add(StandardMaterial::default()),
                    materials.add(StandardMaterial::default()),
                )
            };
            app.insert_resource(SharedBits {
                slash: slash_mat,
                flash,
                glyph,
                stamps: crate::stamps::Stamps::default(),
            });
            let world = app.world_mut();
            world.spawn((crate::rig::CabinCamera, Transform::default()));
            for (station, surface) in rig::bay() {
                world.spawn((station, surface));
            }
            for i in 0..8_u8 {
                world.spawn((Transform::default(), Visibility::Hidden, VioBar(i)));
            }
            let slash = world.spawn((Transform::default(), Visibility::Hidden)).id();
            let patch = world
                .spawn((
                    MeshMaterial3d(patch_mat.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                    FootPatch { slash },
                ))
                .id();
            let mut part = || world.spawn(Visibility::Hidden).id();
            let (body_root, rig_slash) = (part(), part());
            let carried = world
                .spawn((
                    PieceRig {
                        from: Vec3::ZERO,
                        goal: Vec3::ZERO,
                        rot_from: Quat::IDENTITY,
                        rot_goal: Quat::IDENTITY,
                        scale_from: Vec3::ONE,
                        scale_goal: Vec3::ONE,
                        ease: 0.0,
                        settle: 0.0,
                        body_root,
                        slash: rig_slash,
                        drawn: (Kind::Toolbox, Look::PLAIN, None, false),
                    },
                    Transform::default(),
                ))
                .id();
            world.resource_mut::<PieceIndex>().0.insert(held, carried);
            let mut bridge = crate::bridge::Bridge::boot_fixture(&sim.save_string());
            bridge.steady();
            bridge.sim = sim;
            app.insert_resource(Shell {
                bridge,
                outcome: crate::bridge::FrameOutcome::default(),
                muted: false,
            });
            Self {
                app,
                carried,
                patch,
                slash,
                patch_mat,
            }
        }

        fn bridge(&self) -> &crate::bridge::Bridge {
            &self.app.world().resource::<Shell>().bridge
        }

        /// Aim the crosshair at `at` on the deck and run a frame: what the
        /// sim previews there, at the facing and the lift the carry is
        /// sent at.
        fn aim(&mut self, at: SimVec2) -> (Loc, Result<(), Option<Violation>>) {
            *self.app.world_mut().resource_mut::<VirtualPointer>() = VirtualPointer {
                sim: at,
                station: Some(floor_station()),
                ..default()
            };
            self.app.update();
            let bridge = self.bridge();
            bridge
                .sim
                .drop_preview(0, at, bridge.facing(), bridge.lift())
                .expect("the aim is on the deck")
        }

        /// The ground the held piece would stand on at `loc`.
        fn ground(&self, loc: Loc) -> Ground {
            let sim = &self.bridge().sim;
            let held = sim.held(0).expect("a carry").piece;
            let piece = sim
                .pieces()
                .iter()
                .find(|piece| piece.id == held)
                .expect("aboard");
            Ground::at(sim.rooms(), &Piece { loc, ..*piece }).expect("on the deck")
        }

        fn shown(&self, entity: Entity) -> Visibility {
            *self
                .app
                .world()
                .entity(entity)
                .get::<Visibility>()
                .expect("a visibility")
        }

        fn placed(&self, entity: Entity) -> Transform {
            *self
                .app
                .world()
                .entity(entity)
                .get::<Transform>()
                .expect("a transform")
        }

        fn hue(&self) -> LinearRgba {
            self.app
                .world()
                .resource::<Assets<StandardMaterial>>()
                .get(&self.patch_mat)
                .expect("the patch's own material")
                .emissive
        }

        /// Whether a flat plate's four world corners are `ground`'s,
        /// pulled `inset` sim units in along both of its own axes, read
        /// onto the deck — in any order, because a plate has no first
        /// corner. A plate is a rectangle, and a footprint turned off
        /// square has its half-axes rounded to the unit and so is a
        /// rectangle only to the unit: there the corners agree to two.
        fn lies_on(&self, plate: Entity, ground: Ground, inset: f32) -> bool {
            let floor = chart(floor_station());
            let square = [ground.across, ground.down]
                .iter()
                .all(|v| v.x.abs() < 1e-6 || v.y.abs() < 1e-6);
            let slack = if square {
                1e-4
            } else {
                2.0 * floor.scale_u() * layout::CELL / f32::from(cargo::FINE)
            };
            let at = self.placed(plate);
            let (a, d) = (
                stretched(ground.across, -inset),
                stretched(ground.down, -inset),
            );
            let want: Vec<Vec3> = [a + d, a - d, d - a, (a + d) * -1.0]
                .into_iter()
                .map(|v| floor.to_world(ground.centre + v))
                .collect();
            [(0.5, 0.5), (0.5, -0.5), (-0.5, 0.5), (-0.5, -0.5)]
                .into_iter()
                .all(|(x, y)| {
                    let corner = at.transform_point(Vec3::new(x, y, 0.0));
                    // Off the deck by the plate's own lift, and nothing else.
                    let flat = corner
                        - floor_station().inward(&floor)
                            * floor_station().inward(&floor).dot(corner - floor.center);
                    want.iter().any(|w| w.distance(flat) < slack)
                })
        }
    }

    /// **The ghost, the patch, and the flash stand where the drop lands**,
    /// asked of the running systems rather than of the maths beneath
    /// them: a crate carried over the cabin's deck stands over the berth
    /// the sim previews for the aim, off the grid and following the aim
    /// a fine unit at a time; the one footprint patch
    /// lies under it in `LAMP_OK`; aimed onto a neighbour the patch burns
    /// `LAMP_NO` with its slash struck; aimed at nothing the patch goes
    /// dark; and a refused release flashes the berth the ghost was
    /// standing on, not the cell under the hand. The crate is a gas
    /// canister beside another, because volatile spacing is the one rule
    /// left that a neighbour can break (docs/BAY.md, "Cargo stops
    /// colliding").
    #[test]
    #[allow(clippy::too_many_lines)] // one carry, walked through four aims and a release
    fn the_ghost_and_its_patch_stand_where_the_drop_lands() {
        use space_trucking::sim::InputFrame;

        let floor = chart(floor_station());
        let kind = Kind::OxygenTank;
        // A point on the deck, `cells` in from its own top-left corner.
        let deck = |across: f32, down: f32| {
            SimVec2::new(
                across.mul_add(layout::CELL, floor.rect.x),
                down.mul_add(layout::CELL, floor.rect.y),
            )
        };
        let (fx, fy) = layout::fine_at(CABIN, deck(2.0, 1.5));
        let neighbour = Loc::Hold {
            room: CABIN,
            x: u16::try_from(fx).expect("on the net"),
            y: u16::try_from(fy).expect("on the net"),
            turn: Turn::ZERO,
            lift: 0,
        };
        let rooms = Sim::new(1).rooms().clone();
        let neighbour_piece = Piece {
            id: 0,
            kind,
            look: Look::PLAIN,
            addressee: None,
            rot: 0,
            loc: neighbour,
        };
        let spot = cargo::first_fit(&rooms, &[neighbour_piece], 1, kind)
            .expect("the cabin has room for a second crate");
        let mut sim = board_of(&[(kind, neighbour), (kind, spot.hold())]);
        lift(&mut sim, 1);
        let mut drawn = Drawing::of(sim, 1);
        let berth = |at: Loc| {
            let Loc::Hold { x, y, turn, .. } = at else {
                panic!("a crate on the deck previews a berth on it: {at:?}");
            };
            (rect_at(x, y, kind, turn), (x, y))
        };

        // Aimed at open deck, off the grid: the ghost stands over the
        // berth the sim previews, a unit at a time.
        let open = deck(4.4, 3.0);
        let (loc, verdict) = drawn.aim(open);
        let (rect, (x, _)) = berth(loc);
        assert_eq!(verdict, Ok(()), "open deck takes the crate");
        assert_ne!(x % cargo::FINE, 0, "the aim was meant to land off the grid");
        let (pos, rot, scale) = site_on(floor_station(), &floor, kind, rect, (spot.turn, 0));
        let ghost = drawn.placed(drawn.carried);
        assert!(
            ghost.translation == pos && ghost.rotation == rot && ghost.scale == scale,
            "the ghost stands at {ghost:?}, and the berth the drop previews puts it at \
             {pos:?} {rot:?} {scale:?}: no tenth large, no lift proud"
        );
        let nudged = SimVec2::new(open.x + layout::CELL / f32::from(cargo::FINE), open.y);
        let (_, (x2, _)) = berth(drawn.aim(nudged).0);
        assert_eq!(x2, x + 1, "a unit of aim is a unit of berth");
        let step = drawn.placed(drawn.carried).translation - ghost.translation;
        let unit = floor.scale_u() * layout::CELL / f32::from(cargo::FINE);
        assert!(
            (step.length() - unit).abs() < 1e-5,
            "the ghost moved {step:?} for a unit of aim, not {unit} m"
        );
        let (loc, _) = drawn.aim(open);
        let (rect, _) = berth(loc);
        let at = drawn.placed(drawn.patch);
        assert_eq!(
            drawn.shown(drawn.patch),
            Visibility::Visible,
            "a legal drop lights its patch"
        );
        assert_eq!(
            drawn.shown(drawn.slash),
            Visibility::Hidden,
            "and strikes nothing"
        );
        let middle = floor.to_world(rect_center(rect));
        assert!(
            (at.translation - middle).dot(floor_station().inward(&floor)) > 0.0
                && (at.translation - middle)
                    .cross(floor_station().inward(&floor))
                    .length()
                    < 1e-5,
            "the patch lies at {:?}, which is not over the berth's middle {middle:?}",
            at.translation
        );
        assert!(
            drawn.lies_on(drawn.patch, drawn.ground(loc), 2.0),
            "the patch is not the berth's own footprint: {at:?}"
        );
        let ok = drawn.hue();
        assert!(ok.green > ok.red, "a legal patch burns green: {ok:?}");

        // Aimed onto the neighbour: refused, red, and struck through.
        let onto = rect_center(layout::piece_rect(&rooms, &neighbour_piece));
        let (refused, verdict) = drawn.aim(onto);
        assert_eq!(verdict, Err(Some(Violation::Volatile)));
        assert_eq!(
            drawn.shown(drawn.patch),
            Visibility::Visible,
            "a refusal is shown"
        );
        assert_eq!(
            drawn.shown(drawn.slash),
            Visibility::Visible,
            "and never by hue alone"
        );
        let no = drawn.hue();
        assert!(no.red > no.green, "a refused patch burns red: {no:?}");

        // Aimed at nothing: no berth, no patch.
        *drawn.app.world_mut().resource_mut::<VirtualPointer>() = VirtualPointer::default();
        drawn.app.update();
        assert_eq!(
            drawn.shown(drawn.patch),
            Visibility::Hidden,
            "a parked aim lights nothing"
        );
        assert_eq!(drawn.shown(drawn.slash), Visibility::Hidden);

        // Back onto the neighbour, and let go: the release is refused, and
        // the flash burns over the berth the ghost was standing on.
        let _ = drawn.aim(onto);
        let refused = drawn.ground(refused);
        drawn
            .app
            .world_mut()
            .resource_mut::<Shell>()
            .bridge
            .sim
            .advance(
                space_trucking::sim::TICK_DT,
                &InputFrame {
                    pointer: onto,
                    release: true,
                    ..default()
                },
            );
        drawn.app.update();
        let flash = drawn.app.world().resource::<FlashState>();
        assert_eq!(
            flash.rule,
            Some(Violation::Volatile),
            "the release was refused"
        );
        assert_eq!(
            flash.area,
            Some(refused),
            "the flash burns where the drop would have stood"
        );
    }

    /// **Lifted, the ghost stands exactly where the drop lands, and the
    /// patch rides with it** (docs/BAY.md, "Lift, and the keys"). A crate
    /// is raised a few presses of a lift key the way the bridge takes
    /// them; the ghost the running systems draw is the berth's own pose at
    /// that lift, to the bit — no tenth large, no lift proud — and its
    /// scale is the berth's; the patch lies at its rung off the lifted
    /// plane, not on the deck; and the release lands the crate on the very
    /// berth, so the pose the rig settles into is the ghost's.
    #[test]
    fn a_lifted_ghost_stands_where_the_drop_lands_and_its_patch_rides_with_it() {
        use crate::bridge::{FrameInput, Hands, LIFT_STEP};

        let floor = chart(floor_station());
        let kind = Kind::ScrapAlloy;
        let rooms = Sim::new(1).rooms().clone();
        let spot = cargo::first_fit(&rooms, &[], 0, kind).expect("the cabin takes a crate");
        let mut sim = board_of(&[(kind, spot.hold())]);
        lift(&mut sim, 0);
        let mut drawn = Drawing::of(sim, 0);
        let open = SimVec2::new(
            4.4_f32.mul_add(layout::CELL, floor.rect.x),
            3.0_f32.mul_add(layout::CELL, floor.rect.y),
        );
        for _ in 0..5 {
            drawn.app.world_mut().resource_mut::<Shell>().bridge.frame(
                0.0,
                &FrameInput {
                    pointer: open,
                    held: true,
                    hands: Hands {
                        lift: 1,
                        ..Hands::default()
                    },
                    ..FrameInput::default()
                },
            );
        }
        assert_eq!(
            drawn.bridge().lift(),
            5 * LIFT_STEP,
            "the keys lifted the carry"
        );
        let (loc, verdict) = drawn.aim(open);
        assert_eq!(verdict, Ok(()), "open deck takes a lifted crate");
        assert_eq!(loc.lift(), 5 * LIFT_STEP, "the preview dropped the lift");
        let Loc::Hold { x, y, turn, .. } = loc else {
            panic!("a crate on the deck previews a berth on it: {loc:?}");
        };
        let rect = rect_at(x, y, kind, turn);
        let (pos, rot, scale) = site_on(floor_station(), &floor, kind, rect, (turn, loc.lift()));
        let ghost = drawn.placed(drawn.carried);
        assert!(
            ghost.translation == pos && ghost.rotation == rot && ghost.scale == scale,
            "the lifted ghost stands at {ghost:?}, and the lifted berth at {pos:?} {rot:?} \
             {scale:?}"
        );
        let inward = floor_station().inward(&floor);
        let off = (drawn.placed(drawn.patch).translation - floor.center).dot(inward);
        let want = OVERLAY_LIFT + lift_off(&floor, loc.lift());
        assert!(
            (off - want).abs() < 1e-5,
            "the patch lies {off} m off the deck, not at its rung off the lifted plane ({want} m)"
        );
        assert!(
            drawn.lies_on(drawn.patch, drawn.ground(loc), 2.0),
            "the lifted patch is not the berth's own footprint"
        );

        drawn.app.world_mut().resource_mut::<Shell>().bridge.frame(
            0.0,
            &FrameInput {
                pointer: open,
                release: true,
                ..FrameInput::default()
            },
        );
        let landed = drawn.bridge().sim.pieces()[0].loc;
        assert_eq!(landed, loc, "the crate landed somewhere the ghost was not");
        let settled = site_on(
            floor_station(),
            &floor,
            kind,
            rect_at(x, y, kind, landed.spot().turn),
            (landed.spot().turn, landed.lift()),
        );
        assert!(
            settled == (pos, rot, scale),
            "the settled pose {settled:?} is not the ghost's"
        );
    }

    /// **Turned off square, the ghost, the patch and the flash turn with
    /// the carry.** A couch is lifted, and the hands turn it the way the
    /// bridge takes them — a notch of the wheel up, four degrees back —
    /// to eleven degrees off its own turn. The ghost stands at the berth
    /// the sim previews at that facing, turned those eleven degrees; the
    /// patch is the couch's own turned footprint, not the box round it;
    /// onto the deck's hatch its slash runs the footprint's own diagonal;
    /// and the refused release burns a frame round the turned ground it
    /// would have stood on, one bar to an edge.
    #[test]
    #[allow(clippy::too_many_lines)] // one carry, turned, then aimed twice and let go
    fn the_ghost_and_its_patch_turn_with_the_carry() {
        use crate::bridge::{FrameInput, Hands};

        let floor = chart(floor_station());
        let deck = |across: f32, down: f32| {
            SimVec2::new(
                across.mul_add(layout::CELL, floor.rect.x),
                down.mul_add(layout::CELL, floor.rect.y),
            )
        };
        let (fx, fy) = layout::fine_at(CABIN, deck(2.0, 1.5));
        let neighbour = Loc::Hold {
            room: CABIN,
            x: u16::try_from(fx).expect("on the net"),
            y: u16::try_from(fy).expect("on the net"),
            turn: Turn::ZERO,
            lift: 0,
        };
        let rooms = Sim::new(1).rooms().clone();
        let crate_piece = Piece {
            id: 0,
            kind: Kind::ScrapAlloy,
            look: Look::PLAIN,
            addressee: None,
            rot: 0,
            loc: neighbour,
        };
        let kind = Kind::Couch;
        let spot = cargo::first_fit(&rooms, &[crate_piece], 1, kind)
            .expect("the cabin has room for a couch");
        let mut sim = board_of(&[(Kind::ScrapAlloy, neighbour), (kind, spot.hold())]);
        lift(&mut sim, 1);
        let mut drawn = Drawing::of(sim, 1);
        let open = deck(4.5, 3.5);
        let turn = |drawn: &mut Drawing, hands: Hands| {
            drawn.app.world_mut().resource_mut::<Shell>().bridge.frame(
                0.0,
                &FrameInput {
                    pointer: open,
                    held: true,
                    hands,
                    ..FrameInput::default()
                },
            );
        };
        turn(
            &mut drawn,
            Hands {
                wheel: 1.0,
                ..Hands::default()
            },
        );
        turn(
            &mut drawn,
            Hands {
                wheel: -4.0,
                fine: true,
                ..Hands::default()
            },
        );
        let facing = drawn.bridge().facing();
        let off = (facing - spot.turn).radians();
        assert!(
            (off - 11_f32.to_radians()).abs() < 1e-3 && !facing.square(),
            "the hands left the couch at {facing:?}, not eleven degrees off {:?}",
            spot.turn
        );

        // Open deck: the ghost stands at the berth previewed at that
        // facing, eleven degrees round from the pose its own turn gives.
        let (loc, verdict) = drawn.aim(open);
        assert_eq!(verdict, Ok(()), "open deck takes the turned couch");
        let Loc::Hold { x, y, turn: at, .. } = loc else {
            panic!("a couch on the deck previews a berth on it: {loc:?}");
        };
        assert_eq!(at, facing, "the preview was asked at some other turn");
        let rect = rect_at(x, y, kind, facing);
        let (pos, rot, _) = site_on(floor_station(), &floor, kind, rect, (facing, 0));
        let ghost = drawn.placed(drawn.carried);
        assert!(
            (ghost.translation - pos).length() < 1e-5
                && [Vec3::X, Vec3::Y, Vec3::Z]
                    .into_iter()
                    .all(|axis| (ghost.rotation * axis - rot * axis).length() < 1e-5),
            "the ghost stands at {ghost:?}, and the turned berth puts it at {pos:?} {rot:?}"
        );
        let square = site_on(floor_station(), &floor, kind, rect, (spot.turn, 0)).1;
        assert!(
            (ghost.rotation.angle_between(square) - 11_f32.to_radians()).abs() < 1e-3,
            "the ghost did not turn with the carry"
        );
        let ground = drawn.ground(loc);
        assert!(
            drawn.lies_on(drawn.patch, ground, 2.0),
            "the patch is not the turned footprint: {:?}",
            drawn.placed(drawn.patch)
        );
        // And not the box round it, which is what it used to be.
        let boxed = Ground {
            centre: rect_center(rect),
            across: SimVec2::new(rect.w * 0.5, 0.0),
            down: SimVec2::new(0.0, rect.h * 0.5),
            lift: 0,
        };
        assert!(
            !drawn.lies_on(drawn.patch, boxed, 2.0),
            "the patch lit the box round the turned couch"
        );
    }

    /// One seventh of a turn, about 51°: no convenient angle at all, and
    /// thirty-nine degrees from the nearest quarter.
    const SEVENTH: Turn = Turn(9362);

    /// A hair: a tenth of a sim unit of a rig's own, under a unit of the
    /// net.
    const HAIR: f32 = 0.1;

    /// Where the aim lands, square on to the point `local` of a rig's own
    /// body posed at `site`, read through its pick `face`.
    fn read_body(face: &SimSurface, (pos, rot, scale): (Vec3, Quat, Vec3), local: Vec2) -> SimVec2 {
        let n = Station::Standing.inward(face);
        let drawn = pos + rot * (local.extend(0.0) * scale);
        let ray = Ray3d::new(drawn + n * 0.6, Dir3::new(-n).expect("a normal"));
        face.project(ray).expect("the aim meets the body").1
    }

    /// **A cabinet a seventh of a turn round is read exactly**: the aim
    /// lands on the point of the net the sim carries back into the
    /// cabinet's own frame, wherever on the body it lands.
    ///
    /// The face used to read a body as though it stood at the nearest
    /// quarter, which found the cabinet and lost its parts, thirty-nine
    /// degrees out. So this asks the hard places: the middle of every
    /// quarter the rig draws, and a hair either side of the body's own
    /// middle lines, where the sim's own frame decides.
    #[test]
    fn a_cabinet_a_seventh_round_is_read_exactly() {
        let charts = rig::bay();
        let (fx, fy, fw, fh) = well_rect();
        let (x, y) = (cargo::fine(fx + fw / 2), cargo::fine(fy + fh / 2));
        let rect = rect_at(x, y, Kind::Cabinet, SEVENTH);
        let spot = cargo::Spot {
            room: CABIN,
            x,
            y,
            turn: SEVENTH,
        };
        assert!(placement_check(&Rooms::new(), &[], 0, Kind::Cabinet, spot).is_ok());
        let floor = chart(floor_station());
        let site = site_on(floor_station(), &floor, Kind::Cabinet, rect, (SEVENTH, 0));
        let face = standing_surface(&charts, (Kind::Cabinet, Look::PLAIN), rect, (SEVENTH, 0))
            .expect("a standing rig carries a face");
        let (rooms, cabinet) = standing(rect, SEVENTH, Kind::Cabinet);
        // Which quarter of its own face the sim reads a point in: right
        // of its middle, and above it.
        let quarter = |sim: SimVec2| {
            layout::piece_frame(&rooms, &cabinet, sim).map(|at| (at.x > 0.5, at.y < 0.5))
        };
        for (across, up) in [(-1.0_f32, 1.0_f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let want = Some((across > 0.0, up > 0.0));
            let middle = Vec2::new(across * layout::CELL * 0.22, up * layout::CELL * 0.47);
            let sim = read_body(&face, site, middle);
            assert_eq!(
                quarter(sim),
                want,
                "the ({across}, {up}) quarter reads {sim:?}"
            );
            // A hair off the body's own middle lines, the same quarter.
            let sim = read_body(&face, site, Vec2::new(across, up) * HAIR);
            assert_eq!(
                quarter(sim),
                want,
                "a hair into the ({across}, {up}) quarter from the middle reads {sim:?}"
            );
        }
    }

    /// **The boot's own ship with nothing aboard but `cargo`**, ids in
    /// order: a board a carry can be asked about without the starter
    /// cargo's neighbours in the answer. The other rooms keep what the
    /// boot gave them, minus their goods.
    fn board_of(cargo: &[(Kind, Loc)]) -> Sim {
        use std::fmt::Write as _;

        let mut save = String::new();
        for line in Sim::new(1).save_string().lines() {
            if line.starts_with("piece ") {
                continue;
            }
            if line.starts_with("next_piece") {
                // Writing into a String cannot fail.
                for (id, (kind, loc)) in cargo.iter().enumerate() {
                    let layer = if matches!(loc, Loc::Laid { .. }) {
                        "laid"
                    } else {
                        "hold"
                    };
                    let cargo::Spot { room, x, y, turn } = loc.spot();
                    // A standing berth carries its lift; a laid one has
                    // none to carry.
                    let lift = if layer == "hold" {
                        format!(" {}", loc.lift())
                    } else {
                        String::new()
                    };
                    let _ = writeln!(
                        save,
                        "piece {id} {} 100 0 - 0 {layer} {room} {x} {y} {}{lift}",
                        kind.index(),
                        turn.0
                    );
                }
                let _ = writeln!(save, "next_piece {}", cargo.len());
                continue;
            }
            save.push_str(line);
            save.push('\n');
        }
        Sim::from_save(&save).expect("a hand-laid board parses")
    }

    /// Player 0 presses on piece `id`, and must come away holding it.
    fn lift(sim: &mut Sim, id: u32) {
        let piece = *sim
            .pieces()
            .iter()
            .find(|piece| piece.id == id)
            .expect("the piece is aboard");
        let at = rect_center(layout::piece_rect(sim.rooms(), &piece));
        sim.advance(
            space_trucking::sim::TICK_DT,
            &space_trucking::sim::InputFrame {
                pointer: at,
                press: true,
                held: true,
                ..default()
            },
        );
        assert_eq!(
            sim.held(0).map(|held| held.piece),
            Some(id),
            "{:?} could not be lifted at {at:?}",
            piece.kind
        );
    }

    /// **A look is fitted to its berth from its bounds** (`fit`):
    /// uniformly scaled, as large as fits, and set against the face its
    /// berth gives it — stood on the deck, hung from the deckhead, backed
    /// onto the wall, laid flat on the chart.
    #[test]
    fn a_look_is_fitted_to_its_berth_and_stood_on_its_surface() {
        // Two metres across, one tall and half a metre deep, on its base.
        let couch = (Vec3::new(0.0, 0.5, 0.0), Vec3::new(1.0, 0.5, 0.25));
        let berth = berth_box(Kind::Couch, Lie::Stand);
        let (bmid, bhalf) = berth;
        let stood = fit(couch, berth, Lie::Stand);
        let s = stood.pose.scale;
        assert!(
            (s.x - s.y).abs() < 1e-6 && (s.y - s.z).abs() < 1e-6,
            "{s:?}"
        );
        for axis in 0..3 {
            assert!(stood.half[axis] <= bhalf[axis] + 1e-4, "{stood:?}");
        }
        assert!(
            (0..3).any(|axis| (stood.half[axis] - bhalf[axis]).abs() < 1e-3)
                || (s.x - TRUE_SIZE).abs() < 1e-4,
            "as large as fits, or its own size: {stood:?}"
        );
        // A keycard is drawn a keycard, not blown up to fill its cell.
        let card = (Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.04, 0.05, 0.005));
        let small = fit(card, berth_box(Kind::AuthChip, Lie::Stand), Lie::Stand);
        assert!((small.pose.scale.x - TRUE_SIZE).abs() < 1e-4, "{small:?}");
        // And a sofa bigger than its berth is drawn down into it.
        let long = (Vec3::new(0.0, 0.5, 0.0), Vec3::new(3.0, 0.5, 0.4));
        let drawn = fit(long, berth, Lie::Stand);
        assert!(drawn.pose.scale.x < TRUE_SIZE, "{drawn:?}");
        // Its sole is on the floor of the box, a step into it, and the
        // mesh's own base is what stands there.
        let sole = stood.mid.y - stood.half.y;
        assert!((sole - (bmid.y - bhalf.y - SOLE_BURY)).abs() < 1e-3);
        assert!((stood.pose.translation.y - sole).abs() < 1e-3);
        // A pendant hangs from the top of its box.
        let (hmid, hhalf) = berth_box(Kind::CeilingLamp, Lie::Hang);
        let hung = fit(couch, (hmid, hhalf), Lie::Hang);
        assert!(((hung.mid.y + hung.half.y) - (hmid.y + hhalf.y + SOLE_BURY)).abs() < 1e-3);
        // A long gun on a wall turns to lie along it, its back on the wall.
        let rifle = (Vec3::ZERO, Vec3::new(0.04, 0.1, 0.6));
        let racked = fit(rifle, berth_box(Kind::Firearm, Lie::Hung), Lie::Hung);
        assert!(racked.half.x > racked.half.z * 3.0, "{racked:?}");
        assert!(((racked.mid.z - racked.half.z) + SOLE_BURY).abs() < 1e-3);
        // A rug lies flat: its thin axis is the chart's normal, and it
        // lies on the chart.
        let rug = (Vec3::new(0.0, 0.05, 0.0), Vec3::new(1.0, 0.05, 1.4));
        let flat = Lie::Laid { flat: true };
        let laid = fit(rug, berth_box(Kind::Rug, flat), flat);
        assert!(laid.half.z < laid.half.x.min(laid.half.y), "{laid:?}");
        assert!((laid.mid.z - laid.half.z).abs() < 1e-4);
    }
}
