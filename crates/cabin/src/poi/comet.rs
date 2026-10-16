//! **The comet** — no name on any chart. When it dives near the sun,
//! people go chip ice off it, because it is there and the ice is free.
//! Sometimes there is something else in the ice (DESIGN.md).
//!
//! It brings **no space**: `Host::net` is `None` for it, so the sim docks
//! nothing, harvests the shards straight into the hold (`Cue::Harvest`,
//! the thunk of ice coming aboard) and the port airlock stands open. What
//! the open door looks out on is this look, stood as scenery at the port
//! mouth (`crate::room::scenery`): a **cut face**, seen and never walked
//! into. There is no floor past the sill, no tile, no handshake.
//!
//! What the lore says, and what each line turned into:
//!
//! - *It is not a station.* Nobody built it and nobody maintains it, so
//!   there is no plate, no enamel and no counter: a face somebody cut in
//!   a dirty snowball, and the only human things on it are somebody
//!   else's — a work light on its tripod, an ice screw driven home, a line
//!   strung off it — and almost none of them.
//! - *A dirty snowball.* Bright ice (the alpine pack's ice sheet, near
//!   enough [`palette::POI_COMET`]; the blocks cut out of it tinted
//!   `CometIce`'s own hue) inside a **black crust** ([`palette::SOOT`]) underfoot,
//!   either side and over the top. Bright-inside-dark-edge is nobody
//!   else's reading on the chart.
//! - *It only exists at perihelion.* So it is **lit hard**: two bare
//!   lamps of sunlight raking the face, cold-white, ranged to die before
//!   they reach the ship (a look's lamps throw no shadows, and the sun
//!   must not shine through the hull).
//! - *Sometimes there is something else in the ice.* One cut block at
//!   the foot of the face has a **dark lump frozen into it**, and that is
//!   all the place says. Not violet, not glowing: the omen's register
//!   belongs to the crates and to `???`. This one lets you notice.
//!
//! Everything here is in the comet's frame, in metres: the mouth at the
//! origin, the ship's deck at `y = 0`, the comet out along −Z.

// Layout arithmetic reads as `start + i * step`; fused forms would hide it.
#![allow(clippy::suboptimal_flops)]

use std::f32::consts::PI;
use std::sync::OnceLock;

use bevy::prelude::{Quat, Vec3};
use space_trucking::sim::Kind;

use crate::look::{Lamp, Look};
use crate::palette;
use crate::prop::Prop;

/// The comet's look, built once.
pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| Look {
        hides_shell: true,
        hides_fixtures: true,
        lamps: &LAMPS,
        props: Box::leak(props().into_boxed_slice()),
        switches: &[],
        flashes: &[],
        windows: &[],
    })
}

// ---- Assets ----

const FACE: &str = "comet_ice_face";
const BLOCK: &str = "comet_ice_block";
const CRUST: &str = "comet_crust";
const CRUST_CLIFF: &str = "comet_crust_cliff";
const LUMP: &str = "comet_lump";
const STAND: &str = "comet_light_stand";
const HEAD: &str = "comet_light_head";
const SCREW: &str = "comet_ice_screw";
const LINE: &str = "comet_line";

// ---- Places ----

/// How far the cut face's foot stands out from the mouth.
const FOOT: f32 = -5.0;
/// The crust's floor under the sill: a step down out of the airlock.
const GROUND: f32 = -0.4;
/// A cut block, as stood: the ice column at this scale, cut down.
const BLOCK_SCALE: f32 = 0.14;
const BLOCK_STRETCH: Vec3 = Vec3::new(1.0, 0.75, 0.8);
/// A block's height as stood, its foot under its origin, and its half
/// depth (the column's measured box: 8.49 tall, its foot 1.57 under its
/// origin, 5.14 deep either side).
const BLOCK_H: f32 = 8.49 * BLOCK_SCALE * 0.75;
const BLOCK_FOOT: f32 = 1.57 * BLOCK_SCALE * 0.75;
const BLOCK_HALF_Z: f32 = 5.14 * BLOCK_SCALE * 0.8;
/// Where the work light stands, and how big.
const LIGHT_AT: Vec3 = Vec3::new(2.7, GROUND, -3.4);
const LIGHT_SCALE: f32 = 1.3;
/// The stand's top, over its foot: the head mounts here.
const MAST: f32 = 1.19 * LIGHT_SCALE;

/// The sun, at perihelion, and the work light: cold, hard, and short
/// enough in reach that none of it lands inside the ship.
const LAMPS: [Lamp; 3] = [
    Lamp::new(
        Vec3::new(-3.0, 4.5, -3.2),
        palette::POI_COMET,
        2_400_000.0,
        6.2,
    ),
    Lamp::new(Vec3::new(3.6, 3.2, -3.4), palette::GLINT, 1_200_000.0, 5.4),
    // The work light's own pool on the blocks.
    Lamp::new(
        Vec3::new(LIGHT_AT.x - 0.3, GROUND + MAST, LIGHT_AT.z - 0.5),
        palette::GLINT,
        240_000.0,
        3.2,
    ),
];

const fn p(asset: &'static str, x: f32, y: f32, z: f32) -> Prop {
    Prop::new(asset, Vec3::new(x, y, z))
}

/// The ice, in `CometIce`'s hue.
const fn ice() -> bevy::prelude::Color {
    palette::kind_color(Kind::CometIce)
}

fn props() -> Vec<Prop> {
    let mut out = Vec::new();
    crust(&mut out);
    face(&mut out);
    left_behind(&mut out);
    out
}

/// **The crust**: black underfoot from the sill to the face, either side
/// of the cut, and over the top of it.
fn crust(out: &mut Vec<Prop>) {
    let soot = palette::SOOT;
    // Underfoot: three mounds, their tops just under the sill.
    out.push(p(CRUST, 0.0, GROUND - 1.08, -5.6).tint(soot));
    out.push(p(CRUST, -4.6, GROUND - 1.12, -4.9).yaw(PI).tint(soot));
    out.push(p(CRUST, 4.7, GROUND - 1.16, -4.6).tint(soot));
    // Either side of the cut.
    out.push(
        p(CRUST_CLIFF, -7.6, 1.0, -7.0)
            .scale(0.5)
            .yaw(0.25)
            .tint(soot),
    );
    out.push(
        p(CRUST_CLIFF, 7.8, 0.7, -7.4)
            .scale(0.5)
            .yaw(PI - 0.2)
            .tint(soot),
    );
    // The rind over the top.
    out.push(p(CRUST, 0.4, 4.5, -9.6).scale(1.1).tint(soot));
}

/// **The cut face**, and the blocks sawn out of it standing at its foot.
fn face(out: &mut Vec<Prop>) {
    out.push(p(FACE, 0.0, -0.6, FOOT - 3.0).scale(0.55));
    // A chunk that came away and lay where it fell.
    out.push(
        p(BLOCK, -3.4, GROUND + 0.05, FOOT - 0.2)
            .scale(0.17)
            .yaw(0.35)
            .tilt(Quat::from_rotation_z(0.45)),
    );
    let block = |x: f32, y: f32, z: f32, yaw: f32| {
        p(BLOCK, x, y + BLOCK_FOOT, z)
            .scale(BLOCK_SCALE)
            .stretch(BLOCK_STRETCH)
            .yaw(yaw)
            .tint(ice())
    };
    let sill = GROUND - 0.12;
    out.push(block(-1.7, sill, FOOT + 0.1, 0.1));
    out.push(block(0.1, sill, FOOT, -0.05));
    out.push(block(-0.8, sill + BLOCK_H, FOOT - 0.1, 0.06));
    // **The one with something in it.** A dark lump, most of it inside
    // the block, a shoulder of it at the sawn face.
    let (lx, lz, yaw) = (1.8, FOOT + 0.2, -0.15);
    out.push(block(lx, sill, lz, yaw));
    let front = BLOCK_HALF_Z;
    out.push(
        p(
            LUMP,
            lx + 0.12 + front * yaw.sin(),
            sill + 0.3,
            lz + front - 0.14,
        )
        .yaw(0.7)
        .tint(palette::SOOT),
    );
    // Chips knocked loose, lying where they landed.
    for (x, z, turn) in [(-0.4, -3.9, 0.3), (0.9, -3.5, 2.1), (-2.4, -3.8, 4.0)] {
        out.push(
            p(BLOCK, x, GROUND - 0.02, z)
                .scale(0.022)
                .yaw(turn)
                .tilt(Quat::from_rotation_x(1.2))
                .tint(ice()),
        );
    }
}

/// **What somebody else left**: a work light on its tripod, an ice screw
/// driven into the face over the blocks, and a line strung off the screw
/// to the light. Three things, and none of them ours.
fn left_behind(out: &mut Vec<Prop>) {
    out.push(Prop::new(STAND, LIGHT_AT).scale(LIGHT_SCALE).yaw(PI + 0.5));
    out.push(
        Prop::new(HEAD, LIGHT_AT + Vec3::Y * (MAST - 0.416 * LIGHT_SCALE))
            .scale(LIGHT_SCALE)
            .yaw(0.5),
    );
    // The screw: its bit in the ice, its grip toward the mouth and up.
    out.push(
        p(SCREW, -2.6, 1.5, FOOT - 0.9)
            .scale(0.8)
            .tilt(Quat::from_rotation_x(1.2)),
    );
    // The line, from the screw's eye along the face to the light's head,
    // where its hook is made off. The wire runs 6.85 m up its own +Y, so
    // it is laid along the span and stretched to it. (It ran level along
    // the face from the screw and stopped in the air a metre short of the
    // light, and above it.)
    let eye = Vec3::new(-2.6, 2.0, FOOT + 0.38);
    let made_off = Vec3::new(2.6, 1.2, -3.55);
    let span = made_off - eye;
    out.push(
        Prop::new(LINE, eye)
            .stretch(Vec3::new(0.3, span.length() / 6.85, 0.3))
            .tilt(Quat::from_rotation_arc(Vec3::Y, span.normalize())),
    );
}

#[cfg(test)]
mod tests {
    use space_trucking::sim::room::Host;

    use super::*;

    /// **Scenery, not a space**: the comet still brings no net, so the
    /// sim docks nothing and nobody walks in; and nothing of its look
    /// reaches back past the mouth toward the ship, so the open airlock
    /// frames the face without anything standing in the door.
    #[test]
    fn the_face_stands_off_the_mouth() {
        assert!(Host::Comet.net().is_none(), "the comet brings no space");
        for prop in look().props {
            let (lo, hi) = prop.extent().expect("every comet prop is measured");
            assert!(hi.z < -0.25, "{} reaches the mouth: {lo}..{hi}", prop.asset);
            assert!(
                hi.y < 0.0 || hi.z < -2.5,
                "{} stands in the doorway",
                prop.asset
            );
        }
        for lamp in look().lamps {
            assert!(
                lamp.at.z + lamp.range < 3.5,
                "a lamp at {} reaches into the ship",
                lamp.at
            );
        }
    }
}
