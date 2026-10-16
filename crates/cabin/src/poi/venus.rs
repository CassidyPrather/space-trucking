//! **Venus's look** (docs/HOSTS.md): the Salon. Its net is
//! `space_trucking::sim::hosts` (`venus.rs`); this is what stands on it.
//!
//! Venus is where the rich went to live, and they are unimaginably tacky
//! (DESIGN.md). So the place is a ballroom somebody bought by the yard:
//! crimson damask on every wall, a carpet in the house's own blood-red and
//! gilt, white-and-gold columns holding up nothing in particular, two
//! sweeping carpeted stairs to a mezzanine lounge, a rearing pegasus in
//! the aisle, a fountain in the grotto under the lounge, a martini glass
//! taller than the crew, plastic flamingos, and chandeliers enough to
//! light a smaller planet. Golden-hour light pours in through the
//! clerestory, which is the one thing here money could not make worse.
//!
//! What the crew does here:
//!
//! - **The offer floor** is the middle of the hall, framed by a velvet
//!   rope on gilt posts: you put your goods down on the red carpet and
//!   the house regards them.
//! - **The boutique** is under the lounge, either side of the fountain,
//!   behind another rope: the walls and the deck along the back, and the
//!   chandelier gallery on the lounge's underside.
//! - **The bell pull** (the handshake) hangs on the port wall by the
//!   concierge's desk. You do not get stamped here; you ring.
//! - **The concierge's bell** (a press) dings and flares on the desk.
//! - **The disco switch** (a toggle) on the starboard wall lowers a
//!   mirror ball out of the ceiling and turns the hall pink.
//! - **The fountain tap** (a toggle) lights the gilt jets round the
//!   pegasus and floods the grotto teal.
//! - **The champagne cord** (a press) in the lounge pops the tower.
//! - **The tassel** (a toggle) beside the proprietor's self-portrait
//!   draws its curtain back and throws a spotlight on him.
//! - **The drapes cord** (a toggle) draws gold drapes across the lounge's
//!   view and turns the lamps down to something intimate.
//!
//! Everything is in the host's frame, in metres: the mouth at the origin,
//! the depth to −Z, Y up. Built at compile time: `poi::look` is a `const
//! fn`, so the props are pushed into one fixed buffer by `const fn`s.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::{Color, Vec3};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

/// The structural module, metres.
const M: f32 = 2.5;
/// The mezzanine's deck.
const MEZZ: f32 = 3.0;
/// The hall's ceiling.
const ROOF: f32 = 6.0;
/// The hall's half-width and depth.
const HALF: f32 = 7.5;
const DEEP: f32 = 20.0;
/// Where the mezzanine's edge is.
const EDGE: f32 = -15.0;
/// How far the gilt cornice's foot hangs under its origin.
const SILL: f32 = 0.233;

/// Venus's look.
pub const fn look() -> &'static Look {
    &LOOK
}

static LOOK: Look = Look {
    hides_shell: true,
    hides_fixtures: false,
    lamps: LAMPS.lamps.split_at(LAMPS.n).0,
    props: PROPS.props.split_at(PROPS.n).0,
    switches: if PREVIEW { &[] } else { &SWITCHES },
    flashes: if PREVIEW { &[] } else { &FLARES },
    windows: WINDOWS.0.split_at(WINDOWS.1).0,
};

// ---------------------------------------------------------------- helpers --

/// A fixed buffer props are pushed into at compile time.
const CAP: usize = 640;
const BLANK: Prop = Prop::new("venus_carpet", Vec3::ZERO);

struct Out {
    props: [Prop; CAP],
    n: usize,
}

impl Out {
    // Only ever evaluated at compile time, into a static.
    #[allow(clippy::large_stack_arrays)]
    const fn new() -> Self {
        Self {
            props: [BLANK; CAP],
            n: 0,
        }
    }

    const fn push(&mut self, prop: Prop) {
        self.props[self.n] = prop;
        self.n += 1;
    }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Yaws that turn a kit wall's own +X along a wall, its face inward:
/// along +X (a wall at the far end, facing the mouth), along −X (the
/// front wall, facing in), along −Z (the port flank, facing starboard),
/// along +Z (the starboard flank, facing port).
const ALONG_X: f32 = 0.0;
const ALONG_NEG_X: f32 = PI;
const ALONG_NEG_Z: f32 = FRAC_PI_2;
const ALONG_Z: f32 = -FRAC_PI_2;

/// How far a wall plate's centre line stands behind its face.
const WALL_HALF: f32 = 0.115;

// ----------------------------------------------------------------- props --

static PROPS: Out = props();

#[allow(clippy::too_many_lines)] // a room, read top to bottom
const fn props() -> Out {
    let mut o = Out::new();
    floors(&mut o);
    walls(&mut o);
    clerestory(&mut o);
    mezzanine(&mut o);
    stairs(&mut o);
    hall(&mut o);
    grotto(&mut o);
    lounge(&mut o);
    if PREVIEW {
        let mut s = 0;
        while s < THROWN.len() {
            let mut k = 0;
            while k < THROWN[s].on.len() {
                o.push(THROWN[s].on[k]);
                k += 1;
            }
            s += 1;
        }
        let mut f = 0;
        while f < FLASHES.len() {
            let mut k = 0;
            while k < FLASHES[f].kick.len() {
                o.push(FLASHES[f].kick[k]);
                k += 1;
            }
            f += 1;
        }
    }
    o
}

/// The carpet on the ground, the parquet on the lounge, and the ceilings
/// over both and under the lounge.
const fn floors(o: &mut Out) {
    let mut col = 0;
    while col < 6 {
        let x = -HALF + col as f32 * M;
        let mut row = 0;
        while row < 8 {
            let z = -DEEP + row as f32 * M;
            o.push(Prop::new("venus_carpet", v(x, 0.0, z)));
            o.push(Prop::new("venus_coffer", v(x, ROOF, z)));
            if row < 2 {
                o.push(Prop::new("venus_parquet", v(x, MEZZ, z)));
                o.push(Prop::new("venus_coffer", v(x, MEZZ - 0.02, z)));
            }
            row += 1;
        }
        col += 1;
    }
}

/// A run of full damask panels along a wall, `n` modules from `from`.
const fn run(o: &mut Out, asset: &'static str, from: Vec3, yaw: f32, n: usize) {
    let (dx, dz) = if yaw == ALONG_X {
        (M, 0.0)
    } else if yaw == ALONG_NEG_X {
        (-M, 0.0)
    } else if yaw == ALONG_NEG_Z {
        (0.0, -M)
    } else {
        (0.0, M)
    };
    let mut i = 0;
    while i < n {
        let f = i as f32;
        o.push(Prop::new(asset, v(from.x + dx * f, from.y, from.z + dz * f)).yaw(yaw));
        i += 1;
    }
}

/// The damask: the ground storey all round, the front wall's upper
/// storey, the lounge's flanks, and the portrait's bay.
const fn walls(o: &mut Out) {
    let w = WALL_HALF;
    // Front wall, faced in (along −X from the starboard end), either side
    // of the mouth: two whole panels and a half each side.
    run(o, "venus_damask", v(HALF, 0.0, w), ALONG_NEG_X, 2);
    o.push(Prop::new("venus_damask_narrow", v(2.5, 0.0, w)).yaw(ALONG_NEG_X));
    o.push(Prop::new("venus_damask_narrow", v(-1.25, 0.0, w)).yaw(ALONG_NEG_X));
    run(o, "venus_damask", v(-2.5, 0.0, w), ALONG_NEG_X, 2);
    // Over the mouth, and the whole upper storey. The half panel is
    // 1.5 m tall and the storey over it starts half a metre up, so it is
    // set a centimetre back into the wall: where the two overlap, the
    // upper panel's face is the one in front, not a flicker of both.
    o.push(Prop::new("venus_damask_half", v(1.25, 2.5, w + 0.01)).yaw(ALONG_NEG_X));
    run(o, "venus_damask", v(HALF, MEZZ, w), ALONG_NEG_X, 6);
    // The flanks' ground storey, the whole depth.
    run(o, "venus_damask", v(-HALF - w, 0.0, 0.0), ALONG_NEG_Z, 8);
    run(o, "venus_damask", v(HALF + w, 0.0, -DEEP), ALONG_Z, 8);
    // The back wall's ground storey (the boutique).
    run(o, "venus_damask", v(-HALF, 0.0, -DEEP - w), ALONG_X, 6);
    // The lounge's flanks.
    run(o, "venus_damask", v(-HALF - w, MEZZ, EDGE), ALONG_NEG_Z, 2);
    run(o, "venus_damask", v(HALF + w, MEZZ, -DEEP), ALONG_Z, 2);
    // The portrait's bay, the back wall's middle two modules.
    run(o, "venus_damask", v(-2.5, MEZZ, -DEEP - w), ALONG_X, 2);
}

/// **The glass.** Six bays a flank over the hall and two a side of the
/// portrait, each a pane between columns, on a gilt sill.
const fn clerestory(o: &mut Out) {
    let mut i = 0;
    while i <= 6 {
        let z = -(i as f32) * M;
        o.push(Prop::new("venus_column", v(-HALF, MEZZ, z)));
        o.push(Prop::new("venus_column", v(HALF, MEZZ, z)));
        i += 1;
    }
    // The sill cornice, both flanks.
    run(o, "venus_cornice", v(-HALF, MEZZ, 0.0), ALONG_NEG_Z, 6);
    run(o, "venus_cornice", v(HALF, MEZZ, EDGE), ALONG_Z, 6);
    run(
        o,
        "venus_cornice",
        v(-HALF, ROOF - 0.17, 0.0),
        ALONG_NEG_Z,
        6,
    );
    run(o, "venus_cornice", v(HALF, ROOF - 0.17, EDGE), ALONG_Z, 6);
    // The lounge's back glass, either side of the portrait: a column at
    // every module but the middle of the portrait's bay. (The loop
    // stopped a module short once, so the column between the two
    // starboard panes was never stood, and a slot the height of the
    // glass looked out past the drapes into nothing.)
    let mut k = 0;
    while k <= 6 {
        if k != 3 {
            let x = -HALF + k as f32 * M;
            o.push(Prop::new("venus_column", v(x, MEZZ, -DEEP)));
        }
        k += 1;
    }
    // Their sill, under the glass: the storey below tops out at the
    // lounge's floor and the panes start a hand's width over it, which
    // left a black strip along the foot of every pane. The cornice's
    // own foot is 0.23 m under its origin, so it is set that far up to
    // stand on the lounge's floor rather than through it.
    run(o, "venus_cornice", v(-HALF, MEZZ + SILL, -DEEP), ALONG_X, 2);
    run(o, "venus_cornice", v(2.5, MEZZ + SILL, -DEEP), ALONG_X, 2);
}

/// The windows' panes, set into the clerestory bays and the lounge's
/// back glass.
static WINDOWS: ([Window; 16], usize) = windows();

const fn windows() -> ([Window; 16], usize) {
    let blank = Window {
        at: Vec3::ZERO,
        w: 0.0,
        h: 0.0,
        facing: Vec3::Z,
    };
    let mut out = [blank; 16];
    let mut count = 0;
    let (mid, width, height) = (4.5, 2.0, 2.7);
    let mut i = 0;
    while i < 6 {
        let z = -(i as f32 + 0.5) * M;
        out[count] = Window {
            at: v(-HALF - 0.05, mid, z),
            w: width,
            h: height,
            facing: Vec3::X,
        };
        out[count + 1] = Window {
            at: v(HALF + 0.05, mid, z),
            w: width,
            h: height,
            facing: Vec3::NEG_X,
        };
        count += 2;
        i += 1;
    }
    let xs = [-6.25, -3.75, 3.75, 6.25];
    let mut k = 0;
    while k < 4 {
        out[count] = Window {
            at: v(xs[k], mid, -DEEP - 0.05),
            w: width,
            h: height,
            facing: Vec3::Z,
        };
        count += 1;
        k += 1;
    }
    (out, count)
}

/// **The mezzanine**: its gilt fascia, the columns it pretends to stand
/// on, and the balustrade between the stair heads.
const fn mezzanine(o: &mut Out) {
    run(o, "venus_cornice", v(-HALF, MEZZ - 0.15, EDGE), ALONG_X, 6);
    let mut i = 0;
    while i < 4 {
        let x = -3.75 + i as f32 * 2.5;
        o.push(Prop::new("venus_column", v(x, 0.0, EDGE)));
        i += 1;
    }
    run(o, "venus_rail", v(-3.75, MEZZ, EDGE - 0.15), ALONG_X, 3);
    let mut k = 0;
    while k < 4 {
        o.push(Prop::new(
            "venus_newel",
            v(-3.75 + k as f32 * 2.5, MEZZ, EDGE),
        ));
        k += 1;
    }
}

/// **The stairs**, up both flanks from the hall to the mezzanine's edge:
/// the carpeted flights, a balustrade down each inner edge, a newel at
/// each foot.
const fn stairs(o: &mut Out) {
    o.push(Prop::new("venus_stair_carpet", v(-6.9, 0.0, -10.0)));
    o.push(Prop::new("venus_stair_carpet", v(4.35, 0.0, -10.0)));
    let mut i = 0;
    while i < 2 {
        let (z, y) = (-10.0 - i as f32 * M, i as f32 * 1.5);
        o.push(Prop::new("venus_stair_rail", v(-3.85, y, z)));
        o.push(Prop::new("venus_stair_rail", v(3.85, y, z)));
        i += 1;
    }
    o.push(Prop::new("venus_stair_post", v(-3.85, 0.0, -9.85)));
    o.push(Prop::new("venus_stair_post", v(3.85, 0.0, -9.85)));
    o.push(Prop::new("venus_candelabra", v(-3.85, 1.25, -9.85)).scale(0.8));
    o.push(Prop::new("venus_candelabra", v(3.85, 1.25, -9.85)).scale(0.8));
}

/// The velvet rope's own length along its +Z, at life size.
const ROPE: f32 = 1.6;

/// **A rope line** from `from` toward `to` (on one axis), `n` spans of
/// rope: a gilt post at `from` and between every span, the cord sagging
/// from each post to the next. The far post is the next line's first.
const fn rope_line(o: &mut Out, from: Vec3, to: Vec3, n: usize) {
    let (dx, dz) = ((to.x - from.x) / n as f32, (to.z - from.z) / n as f32);
    let span = if dx == 0.0 { dz.abs() } else { dx.abs() };
    // A rope's +Z turned onto the run.
    let yaw = if dx > 0.0 {
        FRAC_PI_2
    } else if dx < 0.0 {
        -FRAC_PI_2
    } else if dz < 0.0 {
        PI
    } else {
        0.0
    };
    let mut i = 0;
    while i < n {
        let at = v(from.x + dx * i as f32, from.y, from.z + dz * i as f32);
        o.push(Prop::new("venus_post", at));
        o.push(Prop::new("venus_rope", at).yaw(yaw).scale(span / ROPE));
        i += 1;
    }
}

/// **The hall**: the red-carpet offer floor in its velvet rope, the
/// floral arch round the door, the concierge's desk, the chandeliers, the
/// pegasus, the giant martini, the flamingos, the palms, the mirrors.
const fn hall(o: &mut Out) {
    // The rope round the offer floor, open toward the door.
    rope_line(o, v(-2.6, 0.0, -3.0), v(-2.6, 0.0, -7.0), 3);
    rope_line(o, v(-2.6, 0.0, -7.0), v(2.6, 0.0, -7.0), 4);
    rope_line(o, v(2.6, 0.0, -7.0), v(2.6, 0.0, -3.0), 3);
    o.push(Prop::new("venus_post", v(2.6, 0.0, -3.0)));
    // A wedding arch round the door, because somebody wanted one.
    o.push(Prop::new("venus_arch", v(-0.2, 0.0, -1.1)));
    // A sunburst over it.
    o.push(Prop::new("venus_sunburst", v(0.0, 5.3, -0.02)).scale(0.9));
    // The concierge's desk against the port wall, facing the hall, its
    // candelabra on top (it rattles when the bell is rung).
    o.push(Prop::new("venus_desk", v(-6.8, 0.0, -4.0)).yaw(FRAC_PI_2));
    // The chandeliers over the hall.
    o.push(Prop::new("venus_chandelier", v(0.0, ROOF, -5.0)).scale(1.2));
    o.push(Prop::new("venus_chandelier", v(-4.5, ROOF, -4.0)).scale(0.8));
    o.push(Prop::new("venus_chandelier", v(4.5, ROOF, -4.0)).scale(0.8));
    o.push(Prop::new("venus_chandelier", v(0.0, ROOF, -11.5)));
    // The pegasus, rearing in the aisle on its plinth.
    o.push(Prop::new("venus_pegasus_base", v(0.0, 0.0, -12.2)));
    o.push(Prop::new("venus_pegasus", v(0.0, 1.17, -12.2)));
    // The martini, the flamingos, the palms.
    o.push(Prop::new("venus_martini", v(5.6, 0.0, -2.2)).yaw(-0.5));
    o.push(Prop::new("venus_flamingo", v(-4.4, 0.0, -1.6)).yaw(0.6));
    o.push(Prop::new("venus_flamingo", v(-5.0, 0.0, -2.4)).yaw(-0.9));
    o.push(Prop::new("venus_flamingo", v(4.0, 0.0, -1.4)).yaw(2.4));
    o.push(Prop::new("venus_palm", v(-6.8, 0.0, -0.8)));
    o.push(Prop::new("venus_palm", v(6.8, 0.0, -0.8)));
    o.push(Prop::new("venus_palm", v(6.7, 0.0, -9.2)));
    o.push(Prop::new("venus_palm", v(-6.7, 0.0, -9.2)));
    // A second martini, because one was not enough.
    o.push(
        Prop::new("venus_martini", v(6.4, 0.0, -6.6))
            .yaw(0.9)
            .scale(0.7),
    );
    // Mirrors and sconces down both flanks. A mirror's back is 0.03 m
    // behind its origin, so this hangs it on the flock; at 0.09 it stood
    // six centimetres proud of the wall on nothing.
    let mut i = 0;
    while i < 3 {
        let z = -1.9 - i as f32 * 2.9;
        if i != 1 {
            o.push(Prop::new("venus_mirror", v(-HALF + 0.03, -0.6, z)).yaw(PI));
        }
        o.push(Prop::new("venus_mirror", v(HALF - 0.03, -0.6, z)));
        o.push(Prop::new("venus_sconce", v(-HALF, 2.4, z - 1.45)).yaw(FRAC_PI_2));
        o.push(Prop::new("venus_sconce", v(HALF, 2.4, z - 1.45)).yaw(-FRAC_PI_2));
        i += 1;
    }
    // The front wall's sconces, either side of the arch.
    o.push(Prop::new("venus_sconce", v(-4.6, 2.4, 0.0)).yaw(PI));
    o.push(Prop::new("venus_sconce", v(4.6, 2.4, 0.0)).yaw(PI));
}

/// **The grotto** under the lounge: the fountain, the wine cabinets, the
/// gold, the sconces over the boutique.
const fn grotto(o: &mut Out) {
    o.push(Prop::new("venus_fountain", v(0.0, 0.0, -17.6)).scale(0.72));
    o.push(Prop::new("venus_wine_cabinet", v(-7.05, 0.0, -17.6)).yaw(FRAC_PI_2));
    o.push(Prop::new("venus_wine_cabinet", v(7.05, 0.0, -17.6)).yaw(-FRAC_PI_2));
    o.push(Prop::new("venus_goldpile", v(-2.6, 0.0, -19.2)).yaw(0.3));
    o.push(Prop::new("venus_goldpile", v(2.6, 0.0, -19.2)).yaw(-0.3));
    let xs = [-6.0, -4.5, 4.5, 6.0];
    let mut i = 0;
    while i < 4 {
        o.push(Prop::new("venus_sconce", v(xs[i], 2.55, -DEEP)));
        i += 1;
    }
}

/// **The lounge**: chaises, the piano, palms, a flamingo that wandered
/// upstairs, the champagne, the portrait's frame.
const fn lounge(o: &mut Out) {
    o.push(
        Prop::new("venus_rug", v(0.0, MEZZ, -17.6))
            .yaw(FRAC_PI_2)
            .scale(1.6),
    );
    o.push(Prop::new("venus_chaise", v(-1.6, MEZZ, -16.2)).yaw(PI));
    o.push(Prop::new("venus_chaise", v(1.6, MEZZ, -18.6)));
    o.push(Prop::new("venus_piano", v(5.6, MEZZ, -17.8)).yaw(-0.3));
    o.push(Prop::new("venus_palm", v(3.4, MEZZ, -19.4)));
    o.push(Prop::new("venus_palm", v(-3.4, MEZZ, -19.4)));
    o.push(Prop::new("venus_flamingo", v(-3.4, MEZZ, -16.3)).yaw(2.2));
    o.push(Prop::new("venus_table", v(-5.6, MEZZ, -17.6)));
    o.push(Prop::new("venus_frame", v(0.0, 4.5, -DEEP)).scale(2.0));
    o.push(Prop::new("venus_candelabra", v(-1.9, MEZZ, -19.6)));
    o.push(Prop::new("venus_candelabra", v(1.9, MEZZ, -19.6)));
}

// ------------------------------------------------------------------ light --

const GOLD: Color = Color::srgb(1.0, 0.72, 0.38);
const ROSE: Color = Color::srgb(1.0, 0.55, 0.5);
const WARM: Color = Color::srgb(1.0, 0.86, 0.66);

/// While true, every toggle stands thrown and every flare burns, for a
/// screenshot of what they do. Never true on a commit.
const PREVIEW: bool = false;

const BASE_LAMPS: [Lamp; 18] = [
    // The golden hour, in through both clerestories.
    Lamp::new(v(6.6, 4.8, -6.0), GOLD, 650_000.0, 18.0),
    Lamp::new(v(-6.6, 4.8, -9.0), ROSE, 520_000.0, 18.0),
    // The chandeliers.
    Lamp::new(v(0.0, 3.3, -5.0), WARM, 360_000.0, 12.0),
    Lamp::new(v(0.0, 3.4, -11.5), WARM, 260_000.0, 11.0),
    // The two lesser chandeliers either side of the great one, in their
    // own crystal: gold and dark until these, with the hall's light
    // coming out of the air between them (`crate::fittings`).
    Lamp::new(v(-4.5, 4.5, -4.0), WARM, 150_000.0, 8.0),
    Lamp::new(v(4.5, 4.5, -4.0), WARM, 150_000.0, 8.0),
    // The flanks' sconces at either end of the mirrors, a hand in front
    // of the shade: small, so the mirrors carry a pool each and the
    // golden hour still owns the hall. The middle pair sit under the
    // clerestory lamps and are lit by them.
    Lamp::new(v(-7.05, 2.6, -3.35), GOLD, 60_000.0, 4.0),
    Lamp::new(v(7.05, 2.6, -3.35), GOLD, 60_000.0, 4.0),
    Lamp::new(v(-7.05, 2.6, -9.15), GOLD, 60_000.0, 4.0),
    Lamp::new(v(7.05, 2.6, -9.15), GOLD, 60_000.0, 4.0),
    // The door.
    Lamp::new(v(0.0, 2.6, -1.4), WARM, 140_000.0, 7.0),
    // The pegasus's own spot.
    Lamp::new(v(0.0, 5.4, -9.8), WARM, 260_000.0, 8.0),
    // The stairs.
    Lamp::new(v(-5.6, 2.6, -12.0), GOLD, 150_000.0, 8.0),
    Lamp::new(v(5.6, 2.6, -12.0), GOLD, 150_000.0, 8.0),
    // The grotto.
    Lamp::new(v(0.0, 2.4, -17.5), GOLD, 240_000.0, 10.0),
    // The wine cellar either side of it, under the back wall's sconces:
    // the boutique's racks and cabinets, which the fountain's light does
    // not reach.
    Lamp::new(v(-5.4, 2.2, -18.6), WARM, 300_000.0, 7.0),
    Lamp::new(v(5.4, 2.2, -18.6), WARM, 300_000.0, 7.0),
    // The lounge.
    Lamp::new(v(0.0, 5.4, -17.5), ROSE, 260_000.0, 10.0),
];

struct Lamps {
    lamps: [Lamp; 40],
    n: usize,
}

const fn lamps() -> Lamps {
    let mut out = Lamps {
        lamps: [BASE_LAMPS[0]; 40],
        n: 0,
    };
    let mut i = 0;
    while i < BASE_LAMPS.len() {
        out.lamps[out.n] = BASE_LAMPS[i];
        out.n += 1;
        i += 1;
    }
    if PREVIEW {
        let mut s = 0;
        while s < THROWN.len() {
            let mut k = 0;
            while k < THROWN[s].lamps.len() {
                out.lamps[out.n] = THROWN[s].lamps[k];
                out.n += 1;
                k += 1;
            }
            s += 1;
        }
        let mut f = 0;
        while f < FLASHES.len() {
            if let Some(lamp) = FLASHES[f].lamp {
                out.lamps[out.n] = lamp;
                out.n += 1;
            }
            f += 1;
        }
    }
    out
}

static LAMPS: Lamps = lamps();

// --------------------------------------------------------------- switches --

/// Bits and numbers, as `space_trucking::sim::hosts::venus` declares them.
const UNVEIL: u8 = 0;
const DISCO: u8 = 1;
const JETS: u8 = 2;
const DRAPES: u8 = 3;
const POP: u8 = 0;
const DING: u8 = 1;

/// The switches as thrown. In a [`PREVIEW`] `props` stands every `on`
/// part and `lamps` burns every lamp instead.
const THROWN: [Switch; 4] = [
    Switch {
        bit: UNVEIL,
        on: &[Prop::new("venus_portrait", v(0.0, 4.5, -DEEP + 0.04)).scale(2.2)],
        off: &[Prop::new("venus_drape_shut", v(-1.22, 3.1, -DEEP))],
        lamps: &[Lamp::new(v(0.0, 5.6, -17.6), WARM, 200_000.0, 5.0)],
    },
    Switch {
        bit: DISCO,
        on: &[Prop::new("venus_disco", v(0.0, 3.7, -8.2)).scale(1.6)],
        off: &[],
        lamps: &[
            Lamp::new(
                v(-2.0, 2.2, -6.0),
                Color::srgb(1.0, 0.2, 0.7),
                320_000.0,
                9.0,
            ),
            Lamp::new(
                v(2.0, 2.2, -6.0),
                Color::srgb(0.3, 0.4, 1.0),
                320_000.0,
                9.0,
            ),
        ],
    },
    Switch {
        bit: JETS,
        on: &[Prop::new("venus_jets", v(0.0, 0.1, -12.2)).scale(1.35)],
        off: &[],
        lamps: &[
            Lamp::new(
                v(0.0, 1.0, -14.0),
                Color::srgb(0.3, 0.9, 1.0),
                220_000.0,
                7.0,
            ),
            Lamp::new(
                v(0.0, 1.6, -17.6),
                Color::srgb(0.3, 0.9, 1.0),
                160_000.0,
                6.0,
            ),
        ],
    },
    Switch {
        bit: DRAPES,
        on: &[
            Prop::new("venus_drape_shut", v(-7.5, 3.15, -DEEP)),
            Prop::new("venus_drape_shut", v(-5.0, 3.15, -DEEP)),
            Prop::new("venus_drape_shut", v(2.5, 3.15, -DEEP)),
            Prop::new("venus_drape_shut", v(5.0, 3.15, -DEEP)),
        ],
        off: &[
            Prop::new("venus_drape", v(-7.5, 3.15, -DEEP)),
            Prop::new("venus_drape", v(-5.0, 3.15, -DEEP)),
            Prop::new("venus_drape", v(2.5, 3.15, -DEEP)),
            Prop::new("venus_drape", v(5.0, 3.15, -DEEP)),
        ],
        lamps: &[Lamp::new(
            v(0.0, 4.0, -18.0),
            Color::srgb(0.9, 0.15, 0.25),
            180_000.0,
            8.0,
        )],
    },
];

static SWITCHES: [Switch; 4] = THROWN;

const FLASHES: [Flash; 2] = [
    Flash {
        n: POP,
        lamp: Some(Lamp::new(v(-5.6, 4.6, -17.6), GOLD, 500_000.0, 7.0)),
        kick: &[Prop::new("venus_tower", v(-5.6, MEZZ + 0.52, -17.6))],
        travel: Vec3::new(0.0, 0.25, 0.0),
        secs: 0.9,
    },
    Flash {
        n: DING,
        lamp: Some(Lamp::new(v(-6.2, 1.9, -5.4), WARM, 160_000.0, 4.0)),
        kick: &[Prop::new("venus_candelabra", v(-6.8, 1.28, -5.6)).yaw(FRAC_PI_2)],
        travel: Vec3::new(0.0, 0.12, 0.0),
        secs: 0.5,
    },
];

static FLARES: [Flash; 2] = FLASHES;
