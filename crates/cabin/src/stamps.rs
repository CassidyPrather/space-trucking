//! **The post's stamps**: one small picture per destination, drawn here
//! at startup into one atlas, which a letter bundle and a parcel wear on
//! their faces (`pieces::stamp`).
//!
//! Nothing in the game is written (docs/ECONOMY.md, 4.3), so a stamp is
//! the address. A colour alone could not carry it: the chart's own hues
//! put Venus, Jupiter and Saturn on three warm tans. So each stamp is a
//! **motif** — the chart glyph's shape, made a little more of (Saturn's
//! rings, Jupiter's bands and spot, Mars's banner sun over a sprout) —
//! in a **pair of inks** no other stamp shares (`palette::stamp`). The
//! ground is what tells two stamps apart across the hold, where a stamp
//! is a dozen pixels; the motif is what a crew leaning over the bundle
//! matches to the chart.
//!
//! **The atlas** is 4×3 cells of 32×32 texels — eleven places and a blank
//! — 48 KB with a hand-baked mip chain, so it holds still at a distance
//! (`wear`'s "flashing" lesson) and stays hard-edged up close. Every cell
//! is framed the same way, a perforated paper margin, so the mips bleeding
//! across a cell's edge bleed paper into paper.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::palette::{self, stamp as ink};

/// Texels along one stamp's edge.
pub const CELL: u32 = 32;
/// Cells across and down the atlas.
const COLS: u32 = 4;
const ROWS: u32 = 3;
/// Destinations with a stamp of their own: every POI index. The cell
/// after them is a blank, worn by an index the chart does not know.
pub const PLACES: usize = 11;
/// Atlas mip levels: 32-texel cells down to 4, and no further — below
/// that a cell is mostly its neighbours.
const MIPS: u32 = 4;
/// Paper margin around the field, in texels: the perforated ring and one
/// of plain paper.
const MARGIN: u32 = 2;
/// Field half-width in texels; the motifs are drawn in `-1..1` over it.
const HALF: f32 = (CELL - 2 * MARGIN) as f32 * 0.5;

/// **The stamps, one material per destination** over the one shared
/// atlas. Nothing writes these after startup, so every piece addressed
/// to one place shares its handle.
#[derive(Resource, Clone, Default)]
pub struct Stamps {
    inks: [Handle<StandardMaterial>; PLACES + 1],
}

impl Stamps {
    /// Bake the atlas and its materials. `glow` is how brightly a stamp
    /// burns of itself, so the address reads in a dark hold.
    pub fn bake(
        images: &mut Assets<Image>,
        materials: &mut Assets<StandardMaterial>,
        glow: f32,
    ) -> Self {
        let atlas = images.add(atlas_image());
        let inks = std::array::from_fn(|i| {
            materials.add(StandardMaterial {
                base_color_texture: Some(atlas.clone()),
                emissive_texture: Some(atlas.clone()),
                emissive: LinearRgba::WHITE * glow,
                perceptual_roughness: 0.9,
                metallic: 0.0,
                uv_transform: cell_uv(i),
                ..default()
            })
        });
        Self { inks }
    }

    /// The stamp for POI `to`; an index past the chart's wears the blank.
    #[must_use]
    pub fn ink(&self, to: u8) -> Handle<StandardMaterial> {
        self.inks[usize::from(to).min(PLACES)].clone()
    }
}

/// The UV transform that crops the atlas to cell `i`, read the right
/// way up on the face a stamp is cut from.
///
/// A stamp is the skin's cube's `+Z` face (`pieces::stamp`), which paints
/// `v` up from its bottom edge, and the atlas's rows run down from its
/// top: cropped bare, every stamp stood on its head — Mars's sun under
/// its sprout, the top stamps' heads toward the aft end they were turned
/// away from. The face is read upright first (`crt::cube_face_upright`,
/// the chart tube's own flip), then cropped.
fn cell_uv(i: usize) -> Affine2 {
    let i = i as u32;
    let (col, row) = (i % COLS, i / COLS);
    Affine2::from_scale_angle_translation(
        Vec2::new(1.0 / COLS as f32, 1.0 / ROWS as f32),
        0.0,
        Vec2::new(col as f32 / COLS as f32, row as f32 / ROWS as f32),
    ) * crate::crt::cube_face_upright()
}

/// **The atlas, every level**: the cells painted, then the mip chain.
fn atlas_image() -> Image {
    let (w, h) = (CELL * COLS, CELL * ROWS);
    let base = atlas_bytes();
    let mut image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        base.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    // `Image::new` checks the data against level 0 alone, so the chain
    // goes in after.
    image.data = Some(mip_chain(base, w, h));
    image.texture_descriptor.mip_level_count = MIPS;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// Level 0 of the atlas: every cell, row-major RGBA8 (sRGB).
#[must_use]
pub fn atlas_bytes() -> Vec<u8> {
    let w = CELL * COLS;
    let mut out = vec![0_u8; (w * CELL * ROWS * 4) as usize];
    for i in 0..=PLACES {
        let (col, row) = (i as u32 % COLS, i as u32 / COLS);
        for y in 0..CELL {
            for x in 0..CELL {
                let rgba = texel(i, x, y).to_srgba().to_u8_array();
                let at = (((row * CELL + y) * w + col * CELL + x) * 4) as usize;
                out[at..at + 4].copy_from_slice(&rgba);
            }
        }
    }
    out
}

/// The 2×2 box-filtered mip chain of a `w`×`h` level 0, level 0 first.
fn mip_chain(base: Vec<u8>, w: u32, h: u32) -> Vec<u8> {
    let mut data = base;
    let (mut cursor, mut w, mut h) = (0_usize, w, h);
    for _ in 1..MIPS {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = Vec::with_capacity((nw * nh * 4) as usize);
        for y in 0..nh {
            for x in 0..nw {
                for channel in 0..4 {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|&(dx, dy)| {
                            let at =
                                cursor + (((y * 2 + dy) * w + x * 2 + dx) * 4 + channel) as usize;
                            u32::from(data[at])
                        })
                        .sum();
                    next.push(u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX));
                }
            }
        }
        cursor += (w * h * 4) as usize;
        data.extend_from_slice(&next);
        (w, h) = (nw, nh);
    }
    data
}

/// **One texel of stamp `i`**, at `(x, y)` in its cell (y down): the
/// perforated margin, or the field's motif.
#[allow(clippy::many_single_char_names)] // x, y, u, v: the texel's two frames
fn texel(i: usize, x: u32, y: u32) -> Color {
    let last = CELL - 1;
    if x == 0 || y == 0 || x == last || y == last {
        // Perforations: every other texel round the edge is a hole.
        return if (x + y).is_multiple_of(2) {
            ink::PERF
        } else {
            ink::PAPER
        };
    }
    if x < MARGIN || y < MARGIN || x > last - MARGIN || y > last - MARGIN {
        return ink::PAPER;
    }
    let centre = (CELL as f32 - 1.0) * 0.5;
    let u = (x as f32 - centre) / HALF;
    let v = (centre - y as f32) / HALF;
    let draw: fn(f32, f32) -> Color = match i {
        0 => venus,
        1 => earth,
        2 => mars,
        3 => jupiter,
        4 => uranus,
        5 => neptune,
        6 => guild,
        7 => saturn,
        8 => hermitage,
        9 => comet,
        10 => wanderer,
        _ => |_, _| ink::PAPER,
    };
    draw(u, v)
}

// ------------------------------------------------------------- the motifs --
//
// Each draws the field in `u, v` over `-1..1`, v up; one texel is
// `1 / HALF` (a fourteenth). A line one texel wide is `|d| < 0.036`.

/// Inside the ellipse `(rx, ry)` about the origin.
fn oval(u: f32, v: f32, rx: f32, ry: f32) -> bool {
    let (a, b) = (u / rx, v / ry);
    a.mul_add(a, b * b) < 1.0
}

/// `(u, v)` turned by `deg` degrees the other way, so a shape drawn
/// level in the result stands tilted by `deg`.
fn turn(u: f32, v: f32, deg: f32) -> (f32, f32) {
    let (s, c) = (-deg).to_radians().sin_cos();
    (u.mul_add(c, -(v * s)), u.mul_add(s, v * c))
}

/// Venus: a gold planet with a gilt rim, a halo, and glitter, on pink.
fn venus(u: f32, v: f32) -> Color {
    let r = u.hypot(v);
    let glint = [(-0.64, 0.64), (0.66, -0.62), (0.64, 0.68), (-0.6, -0.66)]
        .iter()
        .any(|&(x, y): &(f32, f32)| {
            let (du, dv) = ((u - x).abs(), (v - y).abs());
            (du < 0.04 && dv < 0.2) || (dv < 0.04 && du < 0.2)
        });
    if glint {
        palette::GLINT
    } else if r < 0.44 {
        if (u + 0.15).hypot(v - 0.15) < 0.12 {
            palette::accent::VENUS_HALO
        } else if r > 0.34 {
            ink::VENUS_RIM
        } else {
            ink::VENUS_GOLD
        }
    } else if (0.56..0.7).contains(&r) {
        ink::VENUS_GOLD
    } else {
        ink::VENUS_GROUND
    }
}

/// Earth: a globe gridded like an office floor, under a smog arc.
fn earth(u: f32, v: f32) -> Color {
    let r = u.hypot(v);
    let cell = |t: f32| ((t + 1.0) * HALF).floor() as i32 % 4 == 1;
    if r < 0.62 {
        if cell(u) || cell(v) {
            ink::EARTH_GRID
        } else {
            ink::EARTH_GLOBE
        }
    } else if (0.74..0.9).contains(&r) && v > -0.35 {
        palette::accent::SMOG
    } else {
        ink::EARTH_GROUND
    }
}

/// Mars: the banner's gold sun rising behind a sprout, over furrows.
fn mars(u: f32, v: f32) -> Color {
    let horizon = -0.2;
    // The sprout: a stem, and two leaves.
    let stem = u.abs() < 0.075 && (-0.75..0.05).contains(&v);
    let (lu, lv) = turn(u + 0.24, v - 0.05, 30.0);
    let (ru, rv) = turn(u - 0.24, v - 0.15, -30.0);
    if stem || oval(lu, lv, 0.24, 0.1) || oval(ru, rv, 0.24, 0.1) {
        return ink::MARS_SPROUT;
    }
    if v < horizon {
        let row = ((horizon - v) * HALF).floor() as i32;
        return if row % 3 == 1 {
            ink::MARS_FURROW
        } else {
            ink::MARS_GROUND
        };
    }
    let (du, dv) = (u, v - horizon);
    let r = du.hypot(dv);
    let ray = {
        let a = dv.atan2(du).to_degrees();
        let near = (a / 30.0).round() * 30.0;
        (a - near).abs() < 7.0
    };
    if r < 0.48 || ((0.6..0.88).contains(&r) && ray) {
        ink::MARS_SUN
    } else {
        ink::MARS_GROUND
    }
}

/// Jupiter: a banded ellipse with its spot, on deep brown.
fn jupiter(u: f32, v: f32) -> Color {
    if !oval(u, v, 0.94, 0.8) {
        return ink::JUPITER_GROUND;
    }
    let (su, sv) = ((u - 0.3) / 0.3, (v + 0.3) / 0.16);
    let spot = su.hypot(sv);
    if spot < 1.0 {
        return ink::JUPITER_SPOT;
    }
    if spot < 1.45 {
        return ink::JUPITER_CREAM;
    }
    match v {
        v if v > 0.5 => ink::JUPITER_CREAM,
        v if v > 0.28 => ink::JUPITER_BAND,
        v if v > 0.1 => ink::JUPITER_CREAM,
        v if v > -0.12 => ink::JUPITER_RUST,
        v if v > -0.48 => ink::JUPITER_BAND,
        v if v > -0.6 => ink::JUPITER_CREAM,
        _ => ink::JUPITER_RUST,
    }
}

/// Uranus: a disc whose ring stands nearly on end, on ice.
fn uranus(u: f32, v: f32) -> Color {
    let (a, b) = turn(u, v, 78.0);
    let ring = oval(a, b, 0.96, 0.34) && !oval(a, b, 0.8, 0.2);
    let disc = u.hypot(v) < 0.46;
    // The ring passes behind the disc on one side, before it on the other.
    if ring && !(disc && b > 0.0) {
        ink::URANUS_RING
    } else if disc {
        if (u + 0.16).hypot(v - 0.16) < 0.1 {
            ink::URANUS_GROUND
        } else {
            ink::URANUS_DISC
        }
    } else {
        ink::URANUS_GROUND
    }
}

/// Neptune: a trident standing out of the brine, on deep blue.
fn neptune(u: f32, v: f32) -> Color {
    let shaft = u.abs() < 0.075 && (-0.86..0.3).contains(&v);
    let bar = u.abs() < 0.52 && (0.22..0.36).contains(&v);
    let mid = u.abs() < 0.075 && (0.3..0.86).contains(&v);
    let tip = (0.72..0.86).contains(&v) && u.abs() < 0.15 - (v - 0.72);
    let outer = (u.abs() - 0.45).abs() < 0.075 && (0.3..0.74).contains(&v);
    let barb = (u.abs() - 0.52).abs() < 0.075 && (0.58..0.74).contains(&v);
    if shaft || bar || mid || tip || outer || barb {
        return ink::NEPTUNE_TRIDENT;
    }
    let crest = 0.07f32.mul_add((u * 9.0).sin(), -0.66);
    if (v - crest).abs() < 0.07 {
        ink::NEPTUNE_WAVE
    } else {
        ink::NEPTUNE_GROUND
    }
}

/// The Guild: an eye in the seven-sided mark, on violet.
fn guild(u: f32, v: f32) -> Color {
    // Distance to a heptagon, vertex up: the largest of the seven faces'
    // projections, against the apothem.
    let face = (0..7)
        .map(|k| {
            let a = std::f32::consts::FRAC_PI_2
                + std::f32::consts::PI / 7.0
                + k as f32 * std::f32::consts::TAU / 7.0;
            u.mul_add(a.cos(), v * a.sin())
        })
        .fold(f32::MIN, f32::max);
    if face > 0.78 {
        return ink::GUILD_GROUND;
    }
    if face > 0.62 {
        return ink::GUILD_EDGE;
    }
    let k = u / 0.46;
    let lid = 0.24 * k.mul_add(-k, 1.0);
    if u.hypot(v + 0.02) < 0.12 {
        ink::GUILD_CORE
    } else if v.abs() < lid {
        ink::GUILD_EDGE
    } else {
        ink::GUILD_CORE
    }
}

/// Saturn: the ringed planet in silhouette, on pale gold.
fn saturn(u: f32, v: f32) -> Color {
    let (a, b) = turn(u, v, -20.0);
    let ring = oval(a, b, 0.98, 0.36) && !oval(a, b, 0.66, 0.2);
    let planet = u.hypot(v) < 0.42;
    if ring && !(planet && b > 0.0) {
        return ink::SATURN_RING;
    }
    if planet {
        // A sliver of sky between the near ring and the planet.
        let near = b <= 0.0 && oval(a, b, 1.08, 0.46) && !oval(a, b, 0.56, 0.12);
        return if near {
            ink::SATURN_GROUND
        } else {
            ink::SATURN_BODY
        };
    }
    ink::SATURN_GROUND
}

/// The Hermitage: a lumpy rock in the belt with one lit window, on moss.
fn hermitage(u: f32, v: f32) -> Color {
    let r = u.hypot(v);
    let t = v.atan2(u);
    let rim = 0.05f32.mul_add(
        (5.0 * t).sin(),
        0.08f32.mul_add(3.0f32.mul_add(t, 1.0).sin(), 0.7),
    );
    if r > rim {
        return ink::HERMITAGE_GROUND;
    }
    let window = (0.06..0.34).contains(&u) && (-0.12..0.22).contains(&v);
    let frame = (-0.02..0.42).contains(&u) && (-0.2..0.3).contains(&v);
    let crater = (u + 0.36).hypot(v + 0.22) < 0.13 || (u + 0.12).hypot(v - 0.42) < 0.09;
    if window {
        palette::AMBER
    } else if frame || crater || r > rim - 0.1 {
        ink::HERMITAGE_SHADE
    } else {
        ink::HERMITAGE_ROCK
    }
}

/// The comet: an ice head throwing its tail down-left, on night.
fn comet(u: f32, v: f32) -> Color {
    let (hu, hv) = (u - 0.42, v - 0.42);
    let r = hu.hypot(hv);
    if r < 0.2 {
        return ink::COMET_HEAD;
    }
    // Along the tail, and across it.
    let along = -(hu + hv) * std::f32::consts::FRAC_1_SQRT_2;
    let across = (hu - hv) * std::f32::consts::FRAC_1_SQRT_2;
    let width = 0.18f32.mul_add(along, 0.1);
    if r < 0.3 || ((0.0..1.5).contains(&along) && across.abs() < width * 0.5) {
        return ink::COMET_TAIL;
    }
    if (0.2..1.2).contains(&along) && (across.abs() - width).abs() < 0.05 {
        return ink::COMET_TAIL;
    }
    let star = [(-0.7, 0.6), (0.2, -0.7), (0.75, -0.2), (-0.3, 0.82)]
        .iter()
        .any(|&(x, y): &(f32, f32)| (u - x).abs() < 0.04 && (v - y).abs() < 0.04);
    if star {
        palette::GLINT
    } else {
        ink::COMET_GROUND
    }
}

/// ???: two diamonds, one inside the other, and a point, on deep teal.
fn wanderer(u: f32, v: f32) -> Color {
    let d = u.abs() + v.abs();
    if (0.7..0.86).contains(&d) {
        palette::POI_WANDERER
    } else if (0.36..0.48).contains(&d) {
        ink::WANDERER_DIM
    } else if d < 0.1 {
        palette::GLINT
    } else {
        ink::WANDERER_GROUND
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A stamp stands the right way up on its face.** The cube face's
    /// top corners (`v` = 1 on Bevy's `+Z` face, which runs `v` up) read
    /// the top row of their own cell, and its bottom corners the bottom
    /// row, for every cell of the atlas.
    #[test]
    fn a_stamp_reads_its_cell_head_up() {
        for i in 0..=PLACES {
            let (col, row) = (i as u32 % COLS, i as u32 / COLS);
            let (left, top) = (col as f32 / COLS as f32, row as f32 / ROWS as f32);
            let (right, bottom) = (left + 1.0 / COLS as f32, top + 1.0 / ROWS as f32);
            for (face, want) in [
                (Vec2::new(0.0, 1.0), Vec2::new(left, top)),
                (Vec2::new(1.0, 1.0), Vec2::new(right, top)),
                (Vec2::new(0.0, 0.0), Vec2::new(left, bottom)),
            ] {
                let read = cell_uv(i).transform_point2(face);
                assert!(
                    read.distance(want) < 1e-6,
                    "stamp {i}: the face's {face} reads {read}, not {want}"
                );
            }
        }
    }

    /// The texel counts of each cell's two most common inks: its pair.
    fn pair(i: usize) -> [[u8; 4]; 2] {
        let mut counts: Vec<([u8; 4], u32)> = Vec::new();
        for y in MARGIN..CELL - MARGIN {
            for x in MARGIN..CELL - MARGIN {
                let rgba = texel(i, x, y).to_srgba().to_u8_array();
                match counts.iter_mut().find(|(c, _)| *c == rgba) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((rgba, 1)),
                }
            }
        }
        counts.sort_by_key(|c| std::cmp::Reverse(c.1));
        [counts[0].0, counts.get(1).map_or(counts[0].0, |c| c.0)]
    }

    #[test]
    fn no_two_stamps_share_a_pair_or_a_ground() {
        let pairs: Vec<_> = (0..PLACES).map(pair).collect();
        for i in 0..PLACES {
            for j in (i + 1)..PLACES {
                assert_ne!(
                    pairs[i][0], pairs[j][0],
                    "stamps {i} and {j} share a ground"
                );
                let (mut a, mut b) = (pairs[i], pairs[j]);
                a.sort_unstable();
                b.sort_unstable();
                assert_ne!(a, b, "stamps {i} and {j} share a pair");
            }
        }
    }

    #[test]
    fn the_atlas_and_its_chain_are_the_size_wgpu_expects() {
        let (w, h) = (CELL * COLS, CELL * ROWS);
        let base = atlas_bytes();
        assert_eq!(base.len(), (w * h * 4) as usize);
        let chain = mip_chain(base, w, h);
        let expected: u32 = (0..MIPS).map(|l| (w >> l) * (h >> l) * 4).sum();
        assert_eq!(chain.len(), expected as usize);
        assert!(PLACES < (COLS * ROWS) as usize, "the blank needs a cell");
    }

    #[test]
    fn every_cell_wears_the_same_perforated_margin() {
        for i in 0..=PLACES {
            for k in 0..CELL {
                assert_eq!(texel(i, k, 0), texel(0, k, 0));
                assert_eq!(texel(i, 1, k), texel(0, 1, k));
            }
        }
    }
}
