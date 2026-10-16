//! **???** — only there when three mysterious crates hum in a hold at
//! once (DESIGN.md).
//!
//! A sitting room. Pale blue walls with a white dado, a tan sofa with its
//! back to the door, two armchairs, a fire, a clock, a piano under the
//! landing, a television, a table laid for three with four chairs. The
//! walls stop at the height of a room. Above them is open sky, and above
//! the sky, the same room, upside down, a little different.
//!
//! Its net is `space_trucking::sim::hosts::wanderer`; everything here is in
//! its frame, in metres (the mouth at the origin, the depth to −Z, Y up).

// Layout arithmetic reads as `start + i * step`; fused forms would hide it.
#![allow(clippy::suboptimal_flops)]

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use bevy::prelude::{Color, Quat, Vec3};

use space_trucking::sim::hosts::wanderer::{
    BELLOWS, CHAIR, CLOCK, CURTAINS, LAMP, PIANO, TELEVISION,
};

use crate::look::{Flash, Lamp, Look, Switch, Window};
use crate::prop::Prop;

/// ???'s look, built once.
pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| Look {
        hides_shell: true,
        hides_fixtures: false,
        lamps: leak(lamps()),
        props: leak(props()),
        switches: leak(switches()),
        flashes: leak(flashes()),
        windows: leak(windows()),
    })
}

fn leak<T>(v: Vec<T>) -> &'static [T] {
    Box::leak(v.into_boxed_slice())
}

// ---- The frame ----

/// The room's inner faces: port, starboard, the hearth wall.
const X0: f32 = -6.25;
const X1: f32 = 6.25;
const Z1: f32 = -12.5;
/// The kit's module, and one storey of the house's wall.
const M: f32 = 2.5;
const ROW: f32 = 2.9;
/// The landing's floor.
const UP: f32 = ROW;
/// The other room's floor, overhead.
const TOP: f32 = ROW * 4.0;
/// A wall plate's thickness.
const THICK: f32 = 0.2;

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, v(x, y, z))
}

/// **The other room**: this one, turned over about the line through the
/// middle of the sky, so its floor is the ceiling and its port is our
/// starboard.
fn over(prop: Prop) -> Prop {
    let turn = Quat::from_rotation_z(PI);
    Prop {
        at: v(-prop.at.x, TOP - prop.at.y, prop.at.z),
        yaw: 0.0,
        tilt: turn * Quat::from_rotation_y(prop.yaw) * prop.tilt,
        ..prop
    }
}

fn over_all(props: &[Prop]) -> Vec<Prop> {
    props.iter().copied().map(over).collect()
}

fn over_lamp(lamp: Lamp) -> Lamp {
    Lamp {
        at: v(-lamp.at.x, TOP - lamp.at.y, lamp.at.z),
        ..lamp
    }
}

// ---- Assets ----

const WALL: &str = "wanderer_wall";
const FLOOR: &str = "wanderer_floor";
const UNDERSIDE: &str = "wanderer_ceiling";
const STAIRS: &str = "wanderer_stairs";
const STAIR_RAIL: &str = "wanderer_stair_rail";
const RAIL: &str = "wanderer_rail";
const NEWEL: &str = "wanderer_newel";
const HEARTH: &str = "wanderer_fireplace";
const SOFA: &str = "wanderer_couch";
const ARMCHAIR: &str = "wanderer_armchair";
const PIANO_MESH: &str = "wanderer_piano";
const CLOCK_MESH: &str = "wanderer_clock";
const RUG: &str = "wanderer_rug";
const TV: &str = "wanderer_tv";
const TV_ON: &str = "wanderer_tv_static";
const TV_CABINET: &str = "wanderer_tv_cabinet";
const TABLE: &str = "wanderer_table";
const CHAIR_MESH: &str = "wanderer_chair";
const PLATE: &str = "wanderer_plate";
const BOOKSHELF: &str = "wanderer_bookshelf";
const BOOKS: &str = "wanderer_books";
const PLANT: &str = "wanderer_plant";
const TABLE_LAMP: &str = "wanderer_table_lamp";
const SIDE_TABLE: &str = "wanderer_side_table";
const FRAME: &str = "wanderer_frame";
const STANDARD_LAMP: &str = "cargo_floor_lamp_2";
const DRAPE_OPEN: &str = "venus_drape";
const DRAPE_SHUT: &str = "venus_drape_shut";
const FLAME: &str = "jup_flame";
const BIG_CRATE: &str = "specimen_chamber";

// ---- Places ----

/// The starboard window's module, along z.
const WINDOW_Z: f32 = -7.5;
/// The painting over the mantel: its middle, and its glass.
const PAINTING: Vec3 = v(0.0, 2.25, Z1);
/// The picture by the door, on the port wall.
const HALL_PICTURE: Vec3 = v(X0, 1.8, -1.5);
/// Where the standing lamp's shade glows.
const SHADE: Vec3 = v(5.55, 1.55, -11.55);
/// The television, on its cabinet against the starboard wall.
const TV_AT: Vec3 = v(X1 - 0.42, 0.74, -9.06);
/// The fire in the grate.
const GRATE: Vec3 = v(0.0, 0.12, Z1 + 0.35);
/// The table by the door, and the fourth place at it.
const TABLE_AT: Vec3 = v(3.4, 0.0, -2.6);

// ---- The props ----

fn props() -> Vec<Prop> {
    let mut room = Vec::new();
    fabric(&mut room);
    hearth(&mut room);
    sitting(&mut room);
    stair(&mut room);
    table(&mut room);
    let mut out = room.clone();
    out.extend(over_all(&room));
    // The other room's doorway has no ship in it, so no threshold either:
    // a strip of floor across the wall's thickness, or the slot between
    // its floor's edge and the sky beyond looked up into the void.
    out.push(over(p(FLOOR, -M * 0.5, 0.0, THICK).stretch(v(
        1.0,
        1.0,
        THICK / M,
    ))));
    // The one thing the other room has that this one has not.
    out.push(over(p(BIG_CRATE, 0.0, 0.0, -9.7).yaw(0.3)));
    // Its television, which is always on.
    out.push(over(Prop::new(TV_ON, TV_AT).yaw(-FRAC_PI_2)));
    out
}

/// A run of `count` wall plates whose inner face is the chart plane
/// through `start`, facing `inward`, running to the right as seen from
/// the room, the first `skip` modules (by index) left open.
fn walls(out: &mut Vec<Prop>, start: Vec3, inward: Vec3, count: u32, open: &[u32]) {
    let yaw = inward.x.atan2(inward.z);
    let along = v(yaw.cos(), 0.0, -yaw.sin());
    for i in 0..count {
        if open.contains(&i) {
            continue;
        }
        let at = start + along * (i as f32 * M) - inward * THICK;
        out.push(Prop::new(WALL, at).yaw(yaw));
    }
}

/// **The room's shell**: the floor, and one storey of wall round it.
fn fabric(out: &mut Vec<Prop>) {
    for i in 0..5 {
        for j in 0..5 {
            out.push(p(FLOOR, X0 + i as f32 * M, 0.0, Z1 + (j + 1) as f32 * M));
        }
    }
    // The hearth wall, left to right from the room.
    walls(out, v(X0, 0.0, Z1), v(0.0, 0.0, 1.0), 5, &[]);
    // Starboard, from the hearth to the mouth; the window's module open.
    walls(out, v(X1, 0.0, Z1), v(-1.0, 0.0, 0.0), 5, &[2]);
    // The mouth wall, the doorway's module open.
    walls(out, v(X1, 0.0, 0.0), v(0.0, 0.0, -1.0), 5, &[2]);
    // Port, from the mouth to the hearth.
    walls(out, v(X0, 0.0, 0.0), v(1.0, 0.0, 0.0), 5, &[]);
}

/// **The hearth**: the fireplace, the picture over it, the clock in the
/// corner, a low table with a lamp, the bookcase by the door.
fn hearth(out: &mut Vec<Prop>) {
    out.push(p(HEARTH, 0.0, 0.0, Z1 + 0.05));
    out.push(Prop::new(FRAME, PAINTING));
    out.push(p(SIDE_TABLE, 2.6, 0.0, Z1 + 0.45));
    out.push(p(TABLE_LAMP, 2.3, 0.42, Z1 + 0.4));
    out.push(p(BOOKS, 2.9, 0.42, Z1 + 0.4));
    out.push(p(BOOKSHELF, -4.4, 0.0, -0.2).yaw(PI));
    out.push(p(BOOKS, -4.4, 1.2, -0.3).yaw(PI));
    out.push(p(PLANT, 2.1, 0.0, -0.55));
    // By the door: a hall table, a lamp, and a picture of outside.
    out.push(p(SIDE_TABLE, -2.5, 0.0, -0.45).yaw(PI).scale(0.8));
    out.push(p(TABLE_LAMP, -2.8, 0.34, -0.4));
    out.push(Prop::new(FRAME, HALL_PICTURE).yaw(FRAC_PI_2).scale(0.8));
}

/// **The sitting**: the rug where the crates go, the sofa with its back
/// to the door, the armchairs, the standing lamp, the television.
fn sitting(out: &mut Vec<Prop>) {
    // The rug is the offer, so it is drawn to the offer's own measure
    // (x −1.875..1.875, z −8.125..−11.25): at its natural proportions it
    // fell a third of a metre short at either end, and the chalk ran out
    // past it onto the bare boards.
    out.push(
        p(RUG, -0.65, 0.0, -9.75)
            .scale(1.6)
            .stretch(Vec3::new(1.0, 1.0, 1.27)),
    );
    out.push(p(SOFA, -3.15, 0.0, -9.7).yaw(FRAC_PI_2));
    out.push(p(ARMCHAIR, 3.1, 0.0, -9.6).yaw(-1.92));
    out.push(p(ARMCHAIR, 1.9, 0.0, -6.6).yaw(PI + 0.55));
    out.push(p(STANDARD_LAMP, SHADE.x, 0.0, SHADE.z));
    out.push(p(TV_CABINET, X1 - 0.32, 0.0, TV_AT.z).yaw(-FRAC_PI_2));
}

/// **The stair** up the port wall to a landing that goes nowhere.
fn stair(out: &mut Vec<Prop>) {
    let s = ROW / 3.0;
    out.push(p(STAIRS, X0, 0.0, -3.63).scale(s));
    out.push(p(STAIR_RAIL, X0, 0.0, -3.63).scale(s));
    // The landing: boards over, plaster under.
    for j in 0..2 {
        let z = Z1 + (j + 1) as f32 * M;
        out.push(p(FLOOR, X0, UP, z));
        out.push(p(UNDERSIDE, X0, UP - ROW - 0.05, z));
    }
    // Its rail, along the open edge.
    for j in 0..2 {
        out.push(p(RAIL, X0 + M, UP, Z1 + j as f32 * M).yaw(-FRAC_PI_2));
    }
    out.push(p(NEWEL, X0 + M, UP, -7.5));
    out.push(p(NEWEL, X0 + 1.5, UP, -7.5));
    // A chair on it, facing out at the sky, and a lamp left on. The
    // chair stands short of the landing's back half, which is a shelf
    // (the net's stock): a bed the place sets out there wants three
    // clear rows of it, and stood in the chair's footing it had none.
    out.push(p(CHAIR_MESH, X0 + 0.9, UP, -9.35).yaw(FRAC_PI_2 + 0.3));
    out.push(p(SIDE_TABLE, X0 + 0.75, UP, Z1 + 0.45));
    out.push(p(TABLE_LAMP, X0 + 0.5, UP + 0.42, Z1 + 0.4));
    out.push(p(PLANT, X0 + 2.0, UP, Z1 + 0.45).scale(0.8));
    // The piano in the nook under it, and its stool.
    out.push(p(CHAIR_MESH, X0 + 1.5, 0.0, -10.0).yaw(-FRAC_PI_2));
}

/// **The table by the door**, laid for three, with four chairs.
fn table(out: &mut Vec<Prop>) {
    let t = TABLE_AT;
    out.push(Prop::new(TABLE, t));
    for (dx, dz, yaw) in [(-0.5, 0.85, PI), (0.5, 0.85, PI), (-0.5, -0.85, 0.0)] {
        out.push(Prop::new(CHAIR_MESH, t + v(dx, 0.0, dz)).yaw(yaw));
        out.push(Prop::new(PLATE, t + v(dx, 0.86, dz * 0.45)));
    }
}

// ---- Light ----

const TUNGSTEN: Color = Color::srgb(1.0, 0.8, 0.55);
const FIRE: Color = Color::srgb(1.0, 0.5, 0.2);
const DAY: Color = Color::srgb(0.95, 0.92, 0.85);
const MINT: Color = Color::srgb(0.55, 1.0, 0.82);
const STARLIGHT: Color = Color::srgb(0.6, 0.72, 1.0);
const SCREEN: Color = Color::srgb(0.6, 0.8, 1.0);

fn lamps() -> Vec<Lamp> {
    let fire = Lamp::new(GRATE + v(0.0, 0.5, 0.6), FIRE, 220_000.0, 8.0);
    vec![
        // The standing lamp, lit.
        Lamp::new(SHADE, TUNGSTEN, 260_000.0, 9.0),
        fire,
        // The room's light, as if from a ceiling it has not got.
        Lamp::new(v(0.0, 2.6, -2.5), DAY, 220_000.0, 10.0),
        Lamp::new(v(0.0, 2.7, -8.0), TUNGSTEN, 320_000.0, 12.0),
        // The lamp on the hall table.
        Lamp::new(v(-2.8, 0.7, -0.7), TUNGSTEN, 70_000.0, 5.0),
        // The landing.
        Lamp::new(v(X0 + 0.6, UP + 0.75, Z1 + 0.6), TUNGSTEN, 110_000.0, 6.0),
        // The other room: its fire, and its light, which is not quite ours.
        over_lamp(fire),
        over_lamp(Lamp::new(v(0.0, 2.7, -7.0), MINT, 520_000.0, 14.0)),
        // Its television, which is always on.
        over_lamp(Lamp::new(TV_AT + v(-0.8, 0.3, 0.0), SCREEN, 120_000.0, 6.0)),
        // Its hall lamp and its landing lamp, burning as ours do: the
        // shades stood dark overhead while ours were lit (`crate::fittings`).
        over_lamp(Lamp::new(v(-2.8, 0.7, -0.7), TUNGSTEN, 70_000.0, 5.0)),
        over_lamp(Lamp::new(
            v(X0 + 0.6, UP + 0.75, Z1 + 0.6),
            TUNGSTEN,
            110_000.0,
            6.0,
        )),
        // The sky between.
        Lamp::new(v(0.0, TOP * 0.5, -6.0), STARLIGHT, 260_000.0, 14.0),
    ]
}

// ---- The toys ----

fn switches() -> Vec<Switch> {
    // The drape is 2.45 m across and the window's module 2.5: hung at its
    // own size it left a slot of the sky down either jamb, which caught
    // the eye from anywhere along the wall. Drawn a little wider, centred
    // on the module, it laps both jambs.
    let lap = 1.05;
    let drape = |asset| {
        p(asset, X1, 0.1, WINDOW_Z + M * 0.5 - 1.248 * lap)
            .yaw(-FRAC_PI_2)
            .stretch(v(lap, 1.0, 1.0))
    };
    let tv = |asset| Prop::new(asset, TV_AT).yaw(-FRAC_PI_2);
    let fourth_tucked = Prop::new(CHAIR_MESH, TABLE_AT + v(0.5, 0.0, -0.85));
    let fourth_out = Prop::new(CHAIR_MESH, TABLE_AT + v(1.0, 0.0, -1.5)).yaw(-0.7);
    let fourth_plate = Prop::new(PLATE, TABLE_AT + v(0.5, 0.86, -0.38));
    vec![
        // Toggle LAMP: the lamp in the other room comes on.
        Switch {
            bit: LAMP,
            on: &[],
            off: &[],
            lamps: leak(vec![over_lamp(Lamp::new(SHADE, TUNGSTEN, 320_000.0, 9.0))]),
        },
        // Toggle CURTAINS: ours open and theirs close.
        Switch {
            bit: CURTAINS,
            on: leak(vec![drape(DRAPE_OPEN), over(drape(DRAPE_SHUT))]),
            off: leak(vec![drape(DRAPE_SHUT), over(drape(DRAPE_OPEN))]),
            lamps: leak(vec![Lamp::new(
                v(X1 - 1.0, 1.6, WINDOW_Z + 1.25),
                STARLIGHT,
                160_000.0,
                7.0,
            )]),
        },
        // Toggle TELEVISION: ours comes on too.
        Switch {
            bit: TELEVISION,
            on: leak(vec![tv(TV_ON)]),
            off: leak(vec![tv(TV)]),
            lamps: leak(vec![Lamp::new(
                TV_AT + v(-0.8, 0.3, 0.0),
                SCREEN,
                120_000.0,
                6.0,
            )]),
        },
        // Toggle CHAIR: somebody's chair is pulled out, and a fourth
        // plate is laid. Upstairs, the other way about.
        Switch {
            bit: CHAIR,
            on: leak(vec![fourth_out, fourth_plate, over(fourth_tucked)]),
            off: leak(vec![fourth_tucked, over(fourth_out), over(fourth_plate)]),
            lamps: &[],
        },
    ]
}

fn flashes() -> Vec<Flash> {
    let clock = p(CLOCK_MESH, 4.4, 1.9, Z1);
    let piano = p(PIANO_MESH, X0 + 0.3, 0.0, -10.0).yaw(FRAC_PI_2);
    let flame = |dx: f32, s: f32, yaw: f32| {
        Prop::new(FLAME, GRATE + v(dx, 0.0, 0.0))
            .tilt(Quat::from_rotation_x(PI))
            .scale(s)
            .yaw(yaw)
    };
    let flames = [
        flame(0.0, 3.0, 0.0),
        flame(-0.15, 2.2, 1.0),
        flame(0.15, 2.4, 2.0),
    ];
    let mut fire = flames.to_vec();
    fire.extend(flames.iter().copied().map(over));
    vec![
        // Press CLOCK: both clocks jump.
        Flash {
            n: CLOCK,
            lamp: Some(Lamp::new(v(4.4, 1.6, Z1 + 0.6), DAY, 120_000.0, 5.0)),
            kick: leak(vec![clock, over(clock)]),
            travel: v(0.0, 0.0, 0.12),
            secs: 0.6,
        },
        // Press BELLOWS: both fires roar.
        Flash {
            n: BELLOWS,
            lamp: Some(Lamp::new(GRATE + v(0.0, 0.6, 0.9), FIRE, 600_000.0, 11.0)),
            kick: leak(fire),
            travel: v(0.0, 0.25, 0.0),
            secs: 1.2,
        },
        // Press PIANO: a note, and both pianos shiver.
        Flash {
            n: PIANO,
            lamp: Some(Lamp::new(v(X0 + 1.0, 1.4, -10.0), TUNGSTEN, 200_000.0, 6.0)),
            kick: leak(vec![piano, over(piano)]),
            travel: v(0.03, 0.0, 0.0),
            secs: 0.9,
        },
    ]
}

// ---- The windows ----

fn windows() -> Vec<Window> {
    let mid = TOP * 0.5;
    // The sky stands behind the walls' whole height on three sides, from
    // our floor to theirs, and on the mouth's from over our doorway to
    // under theirs: a wall plate is a slab with an open head, and cut to
    // the gap between the rooms, the sky met each wall's head at an edge
    // and a ray up the slab's open head, or along the seam, found the
    // void behind both. Behind a plate it is never seen.
    let mouth = ROW.mul_add(2.0, 0.6);
    let mut out = vec![
        // The sky between the rooms, all the way round.
        Window {
            at: v(0.0, mid, Z1 - THICK),
            w: X1 - X0 + 2.0 * THICK + 0.05,
            h: TOP,
            facing: v(0.0, 0.0, 1.0),
        },
        Window {
            at: v(0.0, mid, THICK),
            w: X1 - X0 + 2.0 * THICK + 0.05,
            h: mouth,
            facing: v(0.0, 0.0, -1.0),
        },
        Window {
            at: v(X0 - THICK, mid, Z1 * 0.5),
            w: -Z1 + 2.0 * THICK + 0.05,
            h: TOP,
            facing: v(1.0, 0.0, 0.0),
        },
        Window {
            at: v(X1 + THICK, mid, Z1 * 0.5),
            w: -Z1 + 2.0 * THICK + 0.05,
            h: TOP,
            facing: v(-1.0, 0.0, 0.0),
        },
    ];
    // The painting over the mantel, and the window behind the curtains:
    // here, and in the other room.
    let painting = Window {
        at: PAINTING + v(0.0, 0.0, 0.03),
        w: 1.0,
        h: 1.25,
        facing: v(0.0, 0.0, 1.0),
    };
    let window = Window {
        at: v(X1 + 0.05, ROW * 0.5, WINDOW_Z + M * 0.5),
        w: M,
        h: ROW,
        facing: v(-1.0, 0.0, 0.0),
    };
    // The other room's doorway, overhead, opens on nothing. Its sky
    // runs on past the threshold, behind the other room's floor: cut at
    // the floor's edge, a slot between the two looked up into the void.
    let door = Window {
        at: v(0.0, (ROW - 0.3) * 0.5, THICK),
        w: M,
        h: ROW + 0.3,
        facing: v(0.0, 0.0, -1.0),
    };
    let hall = Window {
        at: HALL_PICTURE + v(0.03, 0.0, 0.0),
        w: 0.8,
        h: 1.0,
        facing: v(1.0, 0.0, 0.0),
    };
    for w in [painting, window, door, hall] {
        out.push(w);
        out.push(Window {
            at: v(-w.at.x, TOP - w.at.y, w.at.z),
            facing: v(-w.facing.x, -w.facing.y, w.facing.z),
            ..w
        });
    }
    // Our own doorway is the ship's; only the other room's is a window.
    out.retain(|w| !(w.at.y < ROW && w.at.z > 0.0));
    out
}

#[cfg(test)]
mod tests {
    use bevy::prelude::Vec3;
    use space_trucking::sim::room::{Host, Rooms};

    use crate::rig::EYE_HEIGHT;
    use crate::room::{Envelope, Placed};

    /// A body walks in from the airlock to the hearth, and from the
    /// stair's foot up onto the landing.
    #[test]
    fn the_room_is_walkable_from_the_mouth_to_the_landing() {
        let mut rooms = Rooms::new();
        let id = rooms.dock(Host::Wanderer).expect("??? docks");
        let plan: Vec<Placed> = (0..3).filter_map(|i| Placed::of(&rooms, i)).collect();
        let envelope = Envelope::of(&plan);
        let here = plan.iter().find(|p| p.id == id).expect("placed").frame;
        let at = |x: f32, y: f32, z: f32| here.transform_point(Vec3::new(x, y + EYE_HEIGHT, z));
        let walk = |from: Vec3, to: Vec3| {
            let mut eye = from;
            for _ in 0..1200 {
                let dir = (to - eye).with_y(0.0).normalize_or_zero();
                eye = envelope.step(eye, eye + dir * 0.02, EYE_HEIGHT);
            }
            eye
        };
        let mouth = at(0.0, 0.0, -0.2);
        assert!(envelope.holds(mouth), "no ground at the mouth");
        let hearth = walk(mouth, at(0.0, 0.0, -11.0));
        assert!(
            hearth.distance(at(0.0, 0.0, -11.0)) < 0.1,
            "stopped at {hearth}"
        );
        let foot = walk(hearth, at(-5.5, 0.0, -3.2));
        assert!(
            foot.distance(at(-5.5, 0.0, -3.2)) < 0.1,
            "stopped at {foot}"
        );
        let want = at(-5.5, 2.9, -10.0);
        let top = walk(foot, want);
        assert!(top.distance(want) < 0.1, "stopped at {top}, wanted {want}");
    }
}
