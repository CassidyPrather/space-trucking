//! **The ship's look** (docs/SHIP.md, "The ship"). Its net is
//! `space_trucking::sim::hosts::ship`; this is what stands on it.
//!
//! Two halves, and the first is derived. **The fabric comes off the
//! net**: every floor, ceiling and full-height wall chart is tiled with
//! the structural kit's own modules (POLYGON Sci-Fi Horror's base set, a
//! 2.5 m module — four cells — and a 3 m storey), so the shape the sim
//! rules on and the shape you see are one declaration. Move a wall in
//! the net and its plating moves with it. **The rest is placed by hand**:
//! the helm's furniture, the furnace, the airlocks, the stair, the
//! railings round the well, and the clutter that says somebody has lived
//! in this hull too long.
//!
//! Every prop is in the ship's frame, in metres: Y up, the bow at −Z,
//! starboard at +X.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::*;

use space_trucking::sim::hosts::ship::STOREY;
use space_trucking::sim::room::{Chart, Plane};

use crate::look::Look;
use crate::prop::Prop;
use crate::rig::BAY_CELL;
use crate::room::{chart_frame, metres};

/// The structural module, in metres.
const MODULE: f32 = 2.5;

/// How far a kit wall's centre line stands behind its chart: half the
/// plate's thickness, so the plate's inner face is the chart.
const WALL_HALF: f32 = 0.11;

/// How thin a bulkhead's plate is pressed, of its own thickness, where a
/// twin plate stands back to back with it (`tile_wall`): each face a
/// couple of centimetres off its own chart.
const TWIN_SQUEEZE: f32 = 0.1;

/// The kit's half-height wall (and quarter) panel, metres tall: what a
/// lintel's stretch is measured against.
const KIT_HALF_WALL: f32 = 1.5;

/// The ship's look, built once.
pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| Look {
        // The kit IS the hull: the derived whitebox stands down.
        hides_shell: true,
        hides_fixtures: false,
        // Every lamp aboard is cargo.
        lamps: &[],
        props: Box::leak(props().into_boxed_slice()),
        switches: &[],
        flashes: &[],
        // Every window wall the fabric hangs glazes itself
        // (`Look::panes`), looking into the ship: see [`glazing`].
        windows: &[],
    })
}

/// **The furniture a body walks round**, as boxes in the ship's frame:
/// the boiler, the flight desk and the pilot's chair, the reactor bank
/// and the radio's pedestal, the bunks and the lockers. The walk
/// envelope stands four walls round each (`room::Envelope::of`).
///
/// The envelope knew the hull and nothing else, so a body walked
/// straight through all of it: across the hopper into the boiler, whose
/// inside is black; up the bridge into the desk; to the loft's back wall
/// through the lockers. The posts under the mezzanines, the suits and
/// the extinguisher are left out: a post is thinner than a body, and
/// the stair's foot is entered between one and the aisle's end wall,
/// where a post's walls would leave a gap narrower than a shoulder.
#[must_use]
pub fn solids() -> &'static [(Vec3, Vec3)] {
    const SOLID: [&str; 8] = [
        "sm_prop_tech_furnace_01",
        "sm_prop_cockpit_l_01",
        "sm_prop_cockpit_r_01",
        "sm_bld_bridge_chair_01",
        "sm_bld_wall_reactor_02",
        "sm_prop_console_03",
        "sm_prop_bunk_bed_01",
        "sm_prop_locker_01",
    ];
    static SOLIDS: OnceLock<Vec<(Vec3, Vec3)>> = OnceLock::new();
    SOLIDS.get_or_init(|| {
        let mut placed = Vec::new();
        helm(&mut placed);
        well(&mut placed);
        furnace(&mut placed);
        airlocks(&mut placed);
        quarters(&mut placed);
        placed
            .iter()
            .filter(|prop| SOLID.contains(&prop.asset))
            .filter_map(Prop::extent)
            .collect()
    })
}

/// A ship point in cells, as metres.
fn cells(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z) * BAY_CELL
}

/// The upper deck's height, metres.
fn up() -> f32 {
    metres(i64::from(STOREY))
}

/// The yaw that turns a kit piece's own +X onto `along` (horizontal).
fn yaw_onto(along: Vec3) -> f32 {
    (-along.z).atan2(along.x)
}

fn props() -> Vec<Prop> {
    let mut out = Vec::new();
    fabric(&mut out);
    helm(&mut out);
    well(&mut out);
    furnace(&mut out);
    airlocks(&mut out);
    quarters(&mut out);
    out
}

/// **The fabric, off the net.** Every chart of the ship tiled with the
/// kit: decks and deckheads in 2.5 m squares (a half tile where a chart
/// runs two cells over), walls in 2.5 m panels (two quarter panels
/// stacked where it runs two cells over). Lintels — wall charts that do
/// not stand on a deck — are left to the doorway hardware.
fn fabric(out: &mut Vec<Prop>) {
    let net = space_trucking::sim::hosts::ship();
    let frame = Transform::IDENTITY;
    for chart in net.charts {
        match chart.plane {
            Plane::Floor => tile_flat(out, chart, &frame, true),
            Plane::Ceiling => tile_flat(out, chart, &frame, false),
            Plane::Wall => tile_wall(out, chart, &frame, twinned(net.charts, chart)),
        }
    }
    // The deck under the stair. No chart runs there — a body over it
    // stands on the stair, and a floor chart under a ramp is ground the
    // body would walk along instead of up (docs/HOSTS.md) — but the
    // kit's stair is stringers and open treads, and the eye looks
    // through them to whatever is drawn below. Left undrawn, it is a
    // hole in the deck the stair's foot runs down into.
    for walk in net.walks.iter().filter(|walk| walk.rise.is_some()) {
        let a = Vec3::from_array(walk.lo.map(|n| metres(i64::from(n))));
        let b = Vec3::from_array(walk.hi.map(|n| metres(i64::from(n))));
        tile_rect(out, a.min(b), a.max(b), true);
    }
}

/// **How a run of `length` metres is tiled**: whole modules from its
/// start, then a half module where it runs two cells over. Each entry is
/// an offset and whether that piece is whole. Counted in half modules, so
/// the tiling is integer arithmetic and never a float walked to a bound.
fn spans(length: f32) -> Vec<(f32, bool)> {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    // a length is positive and small
    let halves = (length / (MODULE * 0.5)).round() as u32;
    (0..halves / 2)
        .map(|i| (i as f32 * MODULE, true))
        .chain((halves % 2 == 1).then_some(((halves / 2) as f32 * MODULE, false)))
        .collect()
}

/// Tile one deck or deckhead chart.
fn tile_flat(out: &mut Vec<Prop>, chart: &Chart, frame: &Transform, floor: bool) {
    let (corner, across, down) = chart_frame(frame, chart);
    let far = corner + across + down;
    tile_rect(out, corner.min(far), corner.max(far), floor);
}

/// Tile the level rectangle `lo..hi` (at `lo.y`) as a deck or a deckhead.
fn tile_rect(out: &mut Vec<Prop>, lo: Vec3, hi: Vec3, floor: bool) {
    let (full, half) = if floor {
        ("sm_bld_base_floor_combined_01", "sm_bld_base_floor_half_01")
    } else {
        ("sm_bld_base_ceiling_01", "sm_bld_base_ceiling_half_01")
    };
    for (dx, _) in spans(hi.x - lo.x) {
        for (dz, whole) in spans(hi.z - lo.z) {
            let asset = if whole { full } else { half };
            out.push(Prop::new(asset, Vec3::new(lo.x + dx, lo.y, lo.z + dz)));
        }
    }
}

/// Tile one wall chart, if it stands on a deck.
fn tile_wall(out: &mut Vec<Prop>, chart: &Chart, frame: &Transform, twin: bool) {
    let (corner, u, v) = chart_frame(frame, chart);
    let bottom = corner + v;
    let deck = bottom.y;
    let on_deck = deck.abs() < 0.05 || (deck - up()).abs() < 0.05;
    let along = u.normalize();
    let inward = u.cross(v).normalize();
    let yaw = yaw_onto(along);
    // A wall with a twin behind it is half of a bulkhead between two
    // rooms, and each room's chart is that bulkhead's face on its side.
    // A whole plate behind each chart stood each plate's back face in
    // the other room, 22 cm proud of the chart there: from the hold the
    // furnace bulkhead was the furnace's plate seen from behind, and
    // anything hung on the hold's side of it was hung inside it. So a
    // twin's plate is pressed thin, and the pair meet back to back on
    // the one plane both charts lie in.
    let thick = if twin { TWIN_SQUEEZE } else { 1.0 };
    let behind = -inward * (WALL_HALF * thick);
    let squeeze = Vec3::new(1.0, 1.0, thick);
    if !on_deck {
        // **A lintel**: the wall over a doorway that does not run to the
        // deckhead, plated from its foot to the top of its storey (the
        // chart stops at four cells; the kit's storey is 3 m). It was left
        // to "the doorway hardware", and a doorway without any (the
        // furnace's) was a hole to the deckhead, with the sim's lintel
        // chart hanging in it: a painting hung there hung on nothing.
        let top = if deck < up() { up() } else { 2.0 * up() };
        let stand = Vec3::new(1.0, (top - deck) / KIT_HALF_WALL, thick);
        for (s, whole) in spans(u.length()) {
            let asset = if whole {
                "sm_bld_base_wall_half_01"
            } else {
                "sm_bld_base_wall_quarter_01"
            };
            out.push(
                Prop::new(asset, bottom + along * s + behind)
                    .yaw(yaw)
                    .stretch(stand),
            );
        }
        return;
    }
    for (s, whole) in spans(u.length()) {
        let at = bottom + along * s + behind;
        if whole {
            out.push(
                Prop::new(glazing(at + along * (MODULE * 0.5), inward), at)
                    .yaw(yaw)
                    .stretch(squeeze),
            );
        } else {
            for rise in [0.0, 1.5] {
                out.push(
                    Prop::new("sm_bld_base_wall_quarter_01", at + Vec3::Y * rise)
                        .yaw(yaw)
                        .stretch(squeeze),
                );
            }
        }
    }
}

/// **Whether `chart` is one face of a bulkhead**: another wall chart lies
/// in its plane facing the other way, overlapping it.
fn twinned(charts: &[Chart], chart: &Chart) -> bool {
    let frame = Transform::IDENTITY;
    let (corner, u, v) = chart_frame(&frame, chart);
    let inward = u.cross(v).normalize();
    let along = u.normalize();
    let span = |c: Vec3, u: Vec3| {
        let (a, b) = ((c - corner).dot(along), (c + u - corner).dot(along));
        (a.min(b), a.max(b))
    };
    let (a0, a1) = span(corner, u);
    charts
        .iter()
        .filter(|other| other.plane == Plane::Wall && !std::ptr::eq(*other, chart))
        .any(|other| {
            let (c, ou, ov) = chart_frame(&frame, other);
            let facing = ou.cross(ov).normalize();
            let (b0, b1) = span(c, ou);
            let (y0, y1) = (c.y.min((c + ov).y), c.y.max((c + ov).y));
            let (z0, z1) = (corner.y.min((corner + v).y), corner.y.max((corner + v).y));
            facing.dot(inward) < -0.99
                && (c - corner).dot(inward).abs() < 0.01
                && b0 < a1 - 0.01
                && a0 < b1 - 0.01
                && y0 < z1 - 0.01
                && z0 < y1 - 0.01
        })
}

/// **Where the hull is glass**, by the middle of a wall module (on the
/// wall's centre line) and the way its inner face looks. Everything else
/// is plate.
///
/// - The bridge's forward faces: the octagons, as ever.
/// - The fore bulkhead under the bridge, at the end of the hold: two wide
///   panes, so the whole hold looks down the well at what is ahead.
/// - The mezzanines' hull: the port side glazed its whole length, over
///   the airlock where every station docks; starboard either side of the
///   stair head.
/// - The aft loft: a wide pane over each bunk.
/// - The furnace room: its aft wall glazed both sides, so the boiler
///   stands black against the wake, and a porthole each side of it.
/// - Portholes along the lower aisles: one beside the port airlock, and
///   one at each end of each aisle, either side of the bulkheads.
fn glazing(mid: Vec3, inward: Vec3) -> &'static str {
    const WIDE: &str = "sm_bld_wall_window_01";
    const PORTHOLE: &str = "sm_bld_base_wall_window_01";
    const BRIDGE: &str = "sm_bld_wall_window_02";
    const PLATE: &str = "sm_bld_base_wall_01";
    let near = |a: f32, b: f32| (a - b).abs() < 0.3;
    let upper = mid.y > 1.0;
    // Which way the wall looks out: the opposite of its inner face.
    let fore = inward.z > 0.5;
    let aft = inward.z < -0.5;
    let port = inward.x > 0.5;
    let stbd = inward.x < -0.5;
    let hull_x = mid.x.abs() > 4.9;
    if upper {
        if fore && mid.z < -6.0 {
            BRIDGE
        } else if (port && hull_x && mid.z.abs() < 4.0)
            || (stbd && hull_x && near(mid.z.abs(), 2.5))
            || (aft && near(mid.z, 6.36) && mid.x.abs() > 2.4)
        {
            WIDE
        } else {
            PLATE
        }
    } else if (fore && mid.z < -6.0) || (aft && mid.z > 8.5) {
        WIDE
    } else if (port && hull_x && near(mid.z, -2.5))
        || ((fore || aft) && near(mid.z.abs(), 3.86) && mid.x.abs() > 2.4)
        || ((port || stbd) && near(mid.x.abs(), 2.61) && near(mid.z, 7.5))
    {
        PORTHOLE
    } else {
        PLATE
    }
}

/// **The helm**, forward on the bridge: the flight desk in the nose, its
/// wings, the pilot's chair square to it (the instruments on the desk
/// are `crate::helm`'s), a reactor bank on the port shoulder and the
/// radio on its pedestal to starboard. The kit's supercomputer
/// ("NERVNET") and workbench ("SYNCOMM") stood there once and went for
/// their lettering.
///
/// A chart table stood aft of the chair once, with the chart's CRT laid
/// in it facing the rail; it went when the chart moved onto the desk,
/// and took the only thing between the chair and the well with it. The
/// deck aft of the chair is the helm's standing room now.
fn helm(out: &mut Vec<Prop>) {
    let deck = up();
    // The flight desk: the kit's two corner consoles, which meet at their
    // shared origin (the aft middle of the pair) and wrap forward round
    // the pilot. Their feet stand 0.27 m under that origin; the pair is
    // 3.8 m across and 2 m deep at full size, so at 0.8 it fills the
    // nose under the glass and stops short of the chair.
    let size = 0.8;
    let console = Vec3::new(0.0, 0.27f32.mul_add(size, deck), -7.1);
    out.push(Prop::new("sm_prop_cockpit_l_01", console).scale(size));
    out.push(Prop::new("sm_prop_cockpit_r_01", console).scale(size));
    // The chair, swivelled a little to starboard — toward the stair head,
    // the way a body comes up to the bridge — so its back does not stand
    // square between the deck and the chart.
    out.push(Prop::new("sm_bld_bridge_chair_01", crate::helm::seat()).yaw(PI - 0.35));
    // The reactor bank against the port hull and the radio's pedestal
    // against the starboard one, each a hand's width aft of its wing's
    // forward wall. They stood a third of a metre further forward once,
    // and the wall there is an octagon: the bank's end stood in the
    // window's reveal and out through the glass, and the pedestal's
    // corner in the other's (`tests::nothing_stands_through_the_hull`).
    let s = 0.6;
    out.push(
        Prop::new(
            "sm_bld_wall_reactor_02",
            Vec3::new(3.13f32.mul_add(s, -4.55), deck, -5.25),
        )
        .scale(s)
        .yaw(FRAC_PI_2),
    );
    out.push(
        Prop::new(
            "sm_prop_console_03",
            Vec3::new(3.7, 1.857f32.mul_add(s, deck), -5.45),
        )
        .scale(s),
    );
    out.push(Prop::new("sm_prop_radio_01", Vec3::new(3.7, deck + 1.14, -5.45)).yaw(FRAC_PI_2));
}

/// **The well**: railings round every edge of the upper deck that looks
/// down into it, the posts the mezzanines stand on, the stair up the
/// starboard aisle, and the pipe bundle that runs the length of its
/// deckhead.
fn well(out: &mut Vec<Prop>) {
    let deck = up();
    let rail = |out: &mut Vec<Prop>, from: Vec3, along: Vec3, length: f32| {
        let yaw = yaw_onto(along);
        for (s, whole) in spans(length) {
            let asset = if whole {
                "sm_bld_railing_01"
            } else {
                "sm_bld_railing_half_01"
            };
            out.push(Prop::new(asset, from + along * s).yaw(yaw));
        }
    };
    // Port mezzanine's edge, the whole length of the well.
    rail(out, cells(-4.0, 0.0, -6.0) + Vec3::Y * deck, Vec3::Z, 7.5);
    // Starboard mezzanine's edge, as far as the stair head.
    rail(out, cells(4.0, 0.0, -6.0) + Vec3::Y * deck, Vec3::Z, 3.75);
    // The bridge's aft edge, over the well.
    rail(out, cells(-4.0, 0.0, -6.0) + Vec3::Y * deck, Vec3::X, 5.0);
    // The loft's forward edge, over the well and the stair hole.
    rail(out, cells(-4.0, 0.0, 6.0) + Vec3::Y * deck, Vec3::X, 7.5);
    // The posts under the mezzanine edges.
    for z in [-6.0, -2.0, 2.0, 6.0] {
        for x in [-4.0, 4.0] {
            out.push(Prop::new("sm_prop_industrialwalkway_beam_01", cells(x, 0.0, z)).scale(1.06));
        }
    }
    // The stair: up the starboard aisle, rising toward the bow.
    let s = 1.031;
    out.push(
        Prop::new(
            "sm_bld_walkway_stairs_01",
            Vec3::new(2.5, 0.29f32.mul_add(-s, deck), -0.31),
        )
        .scale(s),
    );
    // The pipe bundle along the well's deckhead, and the cable swags.
    // The bundle's top is half a metre over its origin and the swag's
    // ends 0.14 m over its own: each is set so that it meets the
    // deckhead. (They hung 0.2 m and a metre under it, the swags at head
    // height over the bridge with nothing holding either end.)
    for x in [-1.6, 1.6] {
        out.push(
            Prop::new(
                "sm_prop_pipe_large_bundle_01",
                Vec3::new(x, 2.0f32.mul_add(deck, -0.5), -2.5),
            )
            .yaw(-FRAC_PI_2),
        );
    }
    for x in [-1.2, 1.2] {
        out.push(
            Prop::new(
                "sm_prop_cable_01",
                Vec3::new(x, 2.0f32.mul_add(deck, -0.14), -3.75),
            )
            .yaw(FRAC_PI_2),
        );
    }
    // Nothing of the look's stands on the well deck. Two strapped
    // bundles used to — the hold's own — and a bundle nobody can lift is
    // a fake crate in the one floor the hold is for: the yard's rubbish
    // stood half inside them, and their footing (`crate::footing`) would
    // have refused a dozen of the well's cells to everything the player
    // brings aboard. The yard's own rubbish says the hold is lived in.
}

/// **The furnace**, aft: the boiler on its legs against the back wall
/// with its fire door facing forward over the hopper, and an
/// extinguisher nobody has ever checked.
fn furnace(out: &mut Vec<Prop>) {
    out.push(Prop::new("sm_prop_tech_furnace_01", Vec3::new(0.0, 0.0, 7.95)).scale(0.8));
    // On the aisle's bulkhead (x = 2.5 m), its bracket at its origin.
    out.push(Prop::new("sm_prop_extinguisher_02", Vec3::new(2.49, 1.2, 4.4)).yaw(-FRAC_PI_2));
    out.push(Prop::new("sm_prop_vent_01", Vec3::new(-2.4, 1.0, 6.5)).yaw(FRAC_PI_2));
}

/// **The airlocks**: the hazard-striped frames in each flank, with the
/// suits hung beside them.
fn airlocks(out: &mut Vec<Prop>) {
    // Port: in the hull at x = −5 m, its opening z −1.25..1.25.
    out.push(Prop::new("sm_bld_airlock_01", Vec3::new(-5.0, 0.0, -1.5)).yaw(yaw_onto(Vec3::Z)));
    // Starboard: at x = 5 m, z −3.75..−1.25, faced the other way.
    out.push(Prop::new("sm_bld_airlock_01", Vec3::new(5.0, 0.0, -1.0)).yaw(yaw_onto(Vec3::NEG_Z)));
    // **The sills.** Between the hull (x = ±5 m) and the mouth a docked
    // space stands at (±5.625 m) is a cell of threshold the sim walks
    // (the net's two flat walks) and nothing tiles: the deck stops at the
    // hull and every host's floor starts at its mouth. The airlock's own
    // frame covers the inboard two-thirds of it, so from aboard nothing
    // shows; from inside a host, looking back at the door, the last
    // twenty centimetres were a black slot into the void under every
    // docked doorway. A half deck tile, squeezed to the cell and turned
    // across the opening, floors it.
    let sill = |at: Vec3, along: Vec3| {
        Prop::new("sm_bld_base_floor_half_01", at)
            .stretch(Vec3::new(1.0, 1.0, 0.5))
            .yaw(yaw_onto(along))
    };
    out.push(sill(Vec3::new(-5.625, 0.0, 1.25), Vec3::NEG_Z));
    out.push(sill(Vec3::new(5.0, 0.0, -1.25), Vec3::NEG_Z));
    // Their backs on the hull's inner face (x = −5 m): the mesh is 0.12 m
    // deep behind its origin.
    for z in [1.77, 2.43] {
        out.push(Prop::new("sm_prop_space_suit_01", Vec3::new(-4.875, 0.3, z)).yaw(FRAC_PI_2));
    }
    out.push(Prop::new("sm_prop_locker_01", Vec3::new(4.95, 0.0, -0.4)).yaw(-FRAC_PI_2));
    out.push(Prop::new("sm_prop_locker_01", Vec3::new(4.95, 0.0, 0.5)).yaw(-FRAC_PI_2));
}

/// **The quarters**: bunks in the aft loft, lockers between them.
fn quarters(out: &mut Vec<Prop>) {
    let deck = up();
    out.push(Prop::new("sm_prop_bunk_bed_01", Vec3::new(-3.9, deck, 5.0)).yaw(FRAC_PI_2));
    out.push(Prop::new("sm_prop_bunk_bed_01", Vec3::new(3.9, deck, 5.0)).yaw(-FRAC_PI_2));
    out.push(Prop::new("sm_prop_locker_01", Vec3::new(-1.0, deck, 6.2)).yaw(PI));
    out.push(Prop::new("sm_prop_locker_01", Vec3::new(0.0, deck, 6.2)).yaw(PI));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ship's furniture: everything placed by hand, without the fabric
    /// and without the airlocks' own frames and sills, which are built into
    /// the hull on purpose.
    fn furniture() -> Vec<Prop> {
        let mut out = Vec::new();
        helm(&mut out);
        well(&mut out);
        furnace(&mut out);
        airlocks(&mut out);
        quarters(&mut out);
        out.retain(|prop| {
            !matches!(
                prop.asset,
                "sm_bld_airlock_01" | "sm_bld_base_floor_half_01"
            )
        });
        out
    }

    /// **Nothing aboard stands through the hull.** Every hand-placed prop
    /// is boxed and set against every wall chart it stands in front of:
    /// it may lean into a plain plate's thickness (a bunk's end, a stair's
    /// stringer butted to the wall), since nothing of that shows from
    /// either side, but not through the plate's outer face, where it is a
    /// piece of furniture sticking out of the ship; and not into a glazed
    /// module at all, where the window's reveal shows it from aboard and
    /// the glass shows it from outside.
    #[test]
    fn nothing_stands_through_the_hull() {
        // A hair of modelling slack either way.
        const SLACK: f32 = 0.02;
        let net = space_trucking::sim::hosts::ship();
        let mut faults = Vec::new();
        for prop in furniture() {
            let Some((lo, hi)) = prop.extent() else {
                continue;
            };
            let mid = (lo + hi) * 0.5;
            for chart in net.charts.iter().filter(|c| c.plane == Plane::Wall) {
                let (corner, u, v) = chart_frame(&Transform::IDENTITY, chart);
                let bottom = corner + v;
                let along = u.normalize();
                let inward = u.cross(v).normalize();
                // Only a wall the prop stands in front of.
                if (mid - bottom).dot(inward) <= 0.0 {
                    continue;
                }
                let (y0, y1) = (bottom.y.min(corner.y), bottom.y.max(corner.y) + 0.5);
                if hi.y <= y0 + SLACK || lo.y >= y1 - SLACK {
                    continue;
                }
                let corners = (0..8).map(|i| {
                    Vec3::new(
                        if i & 1 == 0 { lo.x } else { hi.x },
                        if i & 2 == 0 { lo.y } else { hi.y },
                        if i & 4 == 0 { lo.z } else { hi.z },
                    )
                });
                let mut depth = f32::NEG_INFINITY;
                let (mut s0, mut s1) = (f32::INFINITY, f32::NEG_INFINITY);
                for p in corners {
                    depth = depth.max(-(p - bottom).dot(inward));
                    let s = (p - bottom).dot(along);
                    s0 = s0.min(s);
                    s1 = s1.max(s);
                }
                if depth <= SLACK {
                    continue;
                }
                // Each module of the chart the box overlaps, plate or glass.
                for (s, whole) in spans(u.length()) {
                    let width = if whole { MODULE } else { MODULE * 0.5 };
                    if s1 <= s + SLACK || s0 >= s + width - SLACK {
                        continue;
                    }
                    // Glass, where the box overlaps the module's opening
                    // (`look::opening`, in the kit piece's own frame: +X
                    // along the wall from the module's start, +Y up).
                    let opening = whole
                        .then(|| {
                            crate::look::opening(glazing(
                                bottom + along * MODULE.mul_add(0.5, s) - inward * WALL_HALF,
                                inward,
                            ))
                        })
                        .flatten();
                    let glass = opening.is_some_and(|(mid, size)| {
                        let (g0, g1) = (
                            size.x.mul_add(-0.5, s + mid.x),
                            size.x.mul_add(0.5, s + mid.x),
                        );
                        let (h0, h1) = (
                            size.y.mul_add(-0.5, bottom.y + mid.y),
                            size.y.mul_add(0.5, bottom.y + mid.y),
                        );
                        s0 < g1 && s1 > g0 && lo.y < h1 && hi.y > h0
                    });
                    let allowed = if glass {
                        SLACK
                    } else {
                        WALL_HALF.mul_add(2.0, -SLACK)
                    };
                    if depth > allowed {
                        faults.push(format!(
                            "{} at {:.2}..{:.2} stands {depth:.2} m into the {} wall at {:.2} facing {inward:.0}",
                            prop.asset,
                            lo,
                            hi,
                            if glass { "glazed" } else { "plated" },
                            bottom + along * width.mul_add(0.5, s),
                        ));
                    }
                }
            }
        }
        assert!(
            faults.is_empty(),
            "furniture through the hull:\n{}",
            faults.join("\n")
        );
    }

    /// **A body walks round the furniture, not into it.** From every side
    /// of every solid piece that a body can stand at, a walk straight at
    /// its middle stops outside it.
    #[test]
    fn nobody_walks_into_the_furniture() {
        use crate::rig::EYE_HEIGHT;
        use space_trucking::sim::room::{Rooms, SHIP};
        let plan: Vec<_> = crate::room::Placed::of(&Rooms::new(), SHIP)
            .into_iter()
            .collect();
        let envelope = crate::room::Envelope::of(&plan);
        let mut approaches = 0;
        let mut faults = Vec::new();
        for &(lo, hi) in solids() {
            let mid = (lo + hi) * 0.5;
            let half = (hi - lo) * 0.5;
            for side in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                let start = Vec3::new(mid.x, lo.y + EYE_HEIGHT, mid.z)
                    + side * (side.abs().dot(half) + 0.5);
                if !envelope.holds(start) {
                    continue;
                }
                approaches += 1;
                let target = Vec3::new(mid.x, start.y, mid.z);
                let mut at = start;
                for _ in 0..60 {
                    let want = at + (target - at).normalize_or_zero() * 0.05;
                    at = envelope.step(at, want, EYE_HEIGHT);
                }
                if at.x > lo.x && at.x < hi.x && at.z > lo.z && at.z < hi.z {
                    faults.push(format!(
                        "walked from {start:.2} into the box {lo:.2}..{hi:.2}, to {at:.2}"
                    ));
                }
            }
        }
        assert!(
            approaches > 10,
            "only {approaches} sides could be walked up to"
        );
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }
}
