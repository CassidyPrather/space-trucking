//! **Guises: one mesh, many looks** — colourways, tints and sizes, with
//! nothing modelled or converted twice.
//!
//! A Synty pack UVs every mesh into one shared swatch atlas, and most
//! packs ship that atlas again in other colours (`docs/ART_PIPELINE.md`,
//! "Colourways and sizes", counts them). So the breadth of the pool is
//! three cheap multipliers on the meshes already bought:
//!
//! - **a colourway** ([`Prop::skin`]): a `[skin.*]` table names the atlas
//!   the converted files wear and another of the same pack's to wear in
//!   its place. On a prop wearing it, every material whose image is the
//!   one atlas is drawn with the other. The glb is the same file and the
//!   same GPU mesh; the cost is one texture for the whole pack, shrunk on
//!   arrival to [`SKIN_EDGE`] ([`shrink`]), and one small material per
//!   material it recolours.
//! - **a tint** ([`Prop::tint`]): a colour multiplied onto the base
//!   colour. No texture at all — the lightest option, and the coarsest:
//!   it darkens the whole body toward the tint rather than repainting the
//!   panels a colourway repaints.
//! - **a size** ([`Prop::stretch`], [`Guise::size`]): a scale along the
//!   mesh's own axes, uniform or not, which [`Guise::bounds`] carries into
//!   the measured box so `pieces::fit` sees the body that will be drawn.
//!
//! [`Guise`] bundles the three with an asset id: what a look table (the
//! wares) would name instead of a bare id.

// The whitebox build compiles the recolouring out, and with it the only
// reader of the material half.
#![cfg_attr(feature = "whitebox", allow(dead_code))]

use bevy::prelude::*;

use crate::prop::Prop;

/// **One look**: a mesh, and the colourway, tint and size it is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guise {
    /// The manifest id of the mesh.
    pub asset: &'static str,
    /// The colourway, by `[skin.*]` id.
    pub skin: Option<&'static str>,
    /// A colour multiplied onto its base colour.
    pub tint: Option<Color>,
    /// Its size against the mesh as modelled, per axis of the mesh.
    pub size: Vec3,
}

// `crate::wares` names guises and `pieces` fits them through `bounds` and
// `posed`; `fitted` is the two in one for a caller with a berth of its
// own, and only the guards below use it yet.
#[allow(dead_code)]
impl Guise {
    /// The mesh as bought.
    #[must_use]
    pub const fn of(asset: &'static str) -> Self {
        Self {
            asset,
            skin: None,
            tint: None,
            size: Vec3::ONE,
        }
    }

    /// Wearing colourway `skin`.
    #[must_use]
    pub const fn skin(mut self, skin: &'static str) -> Self {
        self.skin = Some(skin);
        self
    }

    /// Tinted `color`.
    #[must_use]
    pub const fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    /// `factor` times the mesh's size on every axis.
    #[must_use]
    pub const fn size(mut self, factor: f32) -> Self {
        self.size = Vec3::splat(factor);
        self
    }

    /// Stretched per axis of the mesh: `[1, 1.5, 1]` is half as tall again.
    #[must_use]
    pub const fn stretch(mut self, stretch: Vec3) -> Self {
        self.size = stretch;
        self
    }

    /// **The guise's measured box**, `(mid, half)`: the mesh's committed
    /// bounds (`prop::bounds`) at the guise's size. This is what to hand
    /// `pieces::fit` in place of the bare asset's bounds, so a stretched
    /// look is fitted as the shape it will be drawn.
    #[must_use]
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        crate::prop::bounds(self.asset).map(|(mid, half)| (mid * self.size, half * self.size))
    }

    /// The guise placed with its origin at `at`: a [`Prop`] carrying its
    /// colourway, tint and size.
    #[must_use]
    pub const fn prop(&self, at: Vec3) -> Prop {
        let mut prop = Prop::new(self.asset, at).stretch(self.size);
        prop.skin = self.skin;
        prop.tint = self.tint;
        prop
    }

    /// **The prop that stands where `pose` says** — the transform a fit
    /// hands back for [`Guise::bounds`] (`pieces::Fit::pose`): its turn,
    /// its uniform scale, and the guise's own size under both.
    #[must_use]
    pub const fn posed(&self, pose: &Transform) -> Prop {
        self.prop(pose.translation)
            .scale(pose.scale.x)
            .tilt(pose.rotation)
    }

    /// **Fitted into a berth box** with `pieces::fit`, measured as the
    /// guise is drawn: the fit and the prop that stands there.
    #[must_use]
    pub fn fitted(
        &self,
        berth: (Vec3, Vec3),
        lie: crate::pieces::Lie,
    ) -> (crate::pieces::Fit, Prop) {
        let measured = self
            .bounds()
            .unwrap_or((Vec3::new(0.0, 0.25, 0.0), Vec3::splat(0.25)));
        let fit = crate::pieces::fit(measured, berth, lie);
        (fit, self.posed(&fit.pose))
    }
}

/// A tint as a cache key: its linear components, bit for bit.
#[must_use]
pub fn tint_key(tint: Color) -> [u32; 4] {
    tint.to_linear().to_f32_array().map(f32::to_bits)
}

/// `base` multiplied by `tint`, in linear light; the base's own alpha.
#[must_use]
pub fn multiply(base: Color, tint: Color) -> Color {
    let (b, t) = (base.to_linear(), tint.to_linear());
    Color::LinearRgba(LinearRgba::new(
        b.red * t.red,
        b.green * t.green,
        b.blue * t.blue,
        b.alpha,
    ))
}

/// **What a colourway does to one material**, or `None` where it changes
/// nothing — so a material the skin does not touch stays shared with
/// every other copy of the mesh.
///
/// `skin` is `(from, to)` for the colour atlas and the same for the
/// emission atlas, by file name; `leaf_of` names the image a material
/// already holds. Pure, so the matching can be tested without a renderer.
pub fn recoloured(
    material: &StandardMaterial,
    colour: Option<(&str, &Handle<Image>)>,
    emissive: Option<(&str, &Handle<Image>)>,
    tint: Option<Color>,
    leaf_of: impl Fn(&Handle<Image>) -> Option<String>,
) -> Option<StandardMaterial> {
    let swap = |worn: &Option<Handle<Image>>, pair: Option<(&str, &Handle<Image>)>| {
        let (from, to) = pair?;
        let worn = worn.as_ref()?;
        (leaf_of(worn).as_deref() == Some(from)).then(|| to.clone())
    };
    let base = swap(&material.base_color_texture, colour);
    let glow = swap(&material.emissive_texture, emissive);
    if base.is_none() && glow.is_none() && tint.is_none() {
        return None;
    }
    let mut out = material.clone();
    if base.is_some() {
        out.base_color_texture = base;
    }
    if glow.is_some() {
        out.emissive_texture = glow;
    }
    if let Some(tint) = tint {
        out.base_color = multiply(out.base_color, tint);
    }
    Some(out)
}

/// **The longest edge a colourway's atlas is kept at**, in texels.
///
/// Synty atlases are a grid of flat swatches drawn at 2048 or 4096 — 16
/// or 64 MB of VRAM each, unmipped — for a game drawn at 480×270, where
/// a whole prop is a few dozen pixels across. At 1024 every swatch is
/// still dozens of texels wide, and a colourway costs 4 MB.
pub const SKIN_EDGE: u32 = 1024;

/// **`image` box-filtered down so its longest edge is at most `edge`**,
/// by a power of two; `None` where it is already that small, or is not
/// eight-bit RGBA, or does not divide evenly.
#[must_use]
pub fn shrink(image: &Image, edge: u32) -> Option<Image> {
    use bevy::render::render_resource::TextureFormat;
    let format = image.texture_descriptor.format;
    if !matches!(
        format,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
    ) {
        return None;
    }
    let (w, h) = (image.width(), image.height());
    let mut factor = 1;
    while w.max(h) / factor > edge {
        factor *= 2;
    }
    if factor == 1 || w % factor != 0 || h % factor != 0 {
        return None;
    }
    let data = image.data.as_ref()?;
    let (nw, nh) = (w / factor, h / factor);
    let (w, f) = (w as usize, factor as usize);
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    let area = (f * f) as u32;
    for y in 0..nh as usize {
        for x in 0..nw as usize {
            let mut sum = [0u32; 4];
            for dy in 0..f {
                let row = (y * f + dy) * w;
                for dx in 0..f {
                    let at = (row + x * f + dx) * 4;
                    for (channel, total) in sum.iter_mut().enumerate() {
                        *total += u32::from(data[at + channel]);
                    }
                }
            }
            let at = (y * nw as usize + x) * 4;
            for (channel, total) in sum.iter().enumerate() {
                out[at + channel] = u8::try_from((total + area / 2) / area).unwrap_or(u8::MAX);
            }
        }
    }
    let mut small = image.clone();
    small.texture_descriptor.size.width = nw;
    small.texture_descriptor.size.height = nh;
    small.data = Some(out);
    Some(small)
}

#[cfg(not(feature = "whitebox"))]
pub use loading::{Recolour, plugin};

/// The whitebox draws boxes, which a tint reaches through `prop::dress`
/// and a colourway does not: nothing to add.
#[cfg(feature = "whitebox")]
pub const fn plugin(_: &mut App) {}

#[cfg(not(feature = "whitebox"))]
mod loading {
    use std::collections::{HashMap, HashSet};

    use bevy::prelude::*;

    use crate::art::{Cache, Shelf, Worn};
    use crate::prop::Prop;

    /// **A prop root whose scene is to be recoloured as it lands**: put
    /// there by `prop::dress` beside the scene, and taken off by
    /// [`recolour`] once the scene's materials have been answered.
    #[derive(Component, Clone, Debug)]
    pub struct Recolour {
        asset: &'static str,
        skin: Option<(&'static str, Worn)>,
        tint: Option<Color>,
    }

    impl Recolour {
        /// What `prop` asks to be drawn in, with its colourway loaded off
        /// the shelf; `None` for a prop in the mesh's own colours, or one
        /// whose skin the index does not name (said once on stderr, and
        /// drawn in its own).
        pub fn of(
            prop: &Prop,
            shelf: &mut Shelf,
            cache: &Cache,
            assets: &AssetServer,
            said: &mut HashSet<&'static str>,
        ) -> Option<Self> {
            let skin = prop.skin.and_then(|id| {
                let worn = shelf.skin(id, cache, assets);
                if worn.is_none() && said.insert(id) {
                    eprintln!(
                        "guise: no colourway `{id}` in the art index — `{}` wears its own. \
                         `[skin.{id}]` is declared in art/manifest.d/skins.toml and \
                         `cargo xtask art resolve` indexes it.",
                        prop.asset
                    );
                }
                worn.map(|worn| (id, worn))
            });
            (skin.is_some() || prop.tint.is_some()).then_some(Self {
                asset: prop.asset,
                skin,
                tint: prop.tint,
            })
        }
    }

    /// The material each (original, colourway, tint) became — `None`
    /// where it became nothing new — so a hundred crates in one colourway
    /// share one material per material of the mesh.
    #[derive(Resource, Default)]
    struct Derived {
        #[allow(clippy::type_complexity)] // a cache, keyed as it is drawn
        made: HashMap<
            (
                AssetId<StandardMaterial>,
                Option<&'static str>,
                Option<[u32; 4]>,
            ),
            Option<Handle<StandardMaterial>>,
        >,
        /// (asset, skin) pairs already said to match nothing.
        said: HashSet<(&'static str, &'static str)>,
    }

    /// The file name of the image a handle was loaded from.
    fn leaf_of(handle: &Handle<Image>) -> Option<String> {
        handle
            .path()
            .and_then(|path| path.path().file_name())
            .map(|name| name.to_string_lossy().into_owned())
    }

    /// **Recolour every scene that landed this frame.** In `PostUpdate`,
    /// after `SpawnScene` has spawned it and before anything in the next
    /// `Update` copies a material off it (`pieces::wake_fittings` gives a
    /// lamp its own copy of whatever it is wearing by then), so a lamp
    /// wears its colourway and still wakes.
    #[allow(clippy::needless_pass_by_value)] // a system: its arguments are its queries
    fn recolour(
        mut commands: Commands,
        roots: Query<(Entity, &Recolour)>,
        kin: Query<&Children>,
        mut parts: Query<&mut MeshMaterial3d<StandardMaterial>>,
        mut materials: ResMut<Assets<StandardMaterial>>,
        mut derived: ResMut<Derived>,
    ) {
        for (root, recolour) in &roots {
            let mut landed = false;
            let mut matched = false;
            let colour = recolour
                .skin
                .as_ref()
                .map(|(_, worn)| (worn.from.as_str(), &worn.to));
            let emissive = recolour
                .skin
                .as_ref()
                .and_then(|(_, worn)| worn.emissive.as_ref().map(|(from, to)| (from.as_str(), to)));
            let key_skin = recolour.skin.as_ref().map(|(id, _)| *id);
            let key_tint = recolour.tint.map(super::tint_key);
            for part in kin.iter_descendants(root) {
                let Ok(mut worn) = parts.get_mut(part) else {
                    continue;
                };
                let original = worn.0.id();
                let made = if let Some(made) = derived.made.get(&(original, key_skin, key_tint)) {
                    made.clone()
                } else {
                    let Some(material) = materials.get(original) else {
                        continue;
                    };
                    let made =
                        super::recoloured(material, colour, emissive, recolour.tint, leaf_of)
                            .map(|material| materials.add(material));
                    derived
                        .made
                        .insert((original, key_skin, key_tint), made.clone());
                    made
                };
                landed = true;
                if let Some(made) = made {
                    matched = true;
                    worn.0 = made;
                }
            }
            if !landed {
                continue;
            }
            commands.entity(root).remove::<Recolour>();
            if let Some(id) = key_skin
                && !matched
                && derived.said.insert((recolour.asset, id))
            {
                eprintln!(
                    "guise: colourway `{id}` matches no image `{}` wears — it is drawn in \
                     its own. A skin's `from` is the atlas the mesh was converted with.",
                    recolour.asset
                );
            }
        }
    }

    /// **Shrink each colourway's atlas as it arrives**, before it is ever
    /// uploaded: the same frame it is added, so the render world only
    /// ever sees the small one (`super::shrink`). Run before the events
    /// are written, this read them a frame late, and every 4096² atlas
    /// went up whole and then again small — 770 MiB of peak for ten
    /// skins on the `--props guises` stage, where this costs 40.
    #[allow(clippy::needless_pass_by_value)] // a system: its arguments are its queries
    fn shrink_skins(
        mut arrivals: MessageReader<AssetEvent<Image>>,
        shelf: Res<Shelf>,
        mut images: ResMut<Assets<Image>>,
    ) {
        for arrival in arrivals.read() {
            let AssetEvent::Added { id } = arrival else {
                continue;
            };
            if !shelf.images().any(|skin| skin.id() == *id) {
                continue;
            }
            let Some(small) = images
                .get(*id)
                .and_then(|image| super::shrink(image, super::SKIN_EDGE))
            else {
                continue;
            };
            if let Some(mut image) = images.get_mut(*id) {
                *image = small;
            }
        }
    }

    /// The recolouring, for any app with props.
    pub fn plugin(app: &mut App) {
        app.init_resource::<Derived>()
            .add_systems(
                PostUpdate,
                recolour.before(bevy::transform::TransformSystems::Propagate),
            )
            // After the asset events are written, in the same frame the
            // render world extracts them: so the extraction reads the
            // image already shrunk, and the full atlas is never uploaded.
            .add_systems(
                PostUpdate,
                shrink_skins.after(bevy::asset::AssetEventSystems),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A colourway swaps exactly the atlas it names**, on the colour
    /// slot and the emission slot alike, and leaves a material that wears
    /// neither alone — `None`, so it stays shared — unless it is tinted.
    #[test]
    fn a_skin_swaps_its_own_atlas_and_nothing_else() {
        let mut images = Assets::<Image>::default();
        let atlas = images.add(Image::default());
        let glow = images.add(Image::default());
        let wall = images.add(Image::default());
        let alt = images.add(Image::default());
        let alt_glow = images.add(Image::default());
        let names = [
            (atlas.id(), "aaa.png"),
            (glow.id(), "ggg.png"),
            (wall.id(), "www.png"),
        ];
        let leaf = |handle: &Handle<Image>| {
            names
                .iter()
                .find(|(id, _)| *id == handle.id())
                .map(|(_, name)| (*name).to_owned())
        };
        let painted = StandardMaterial {
            base_color_texture: Some(atlas),
            emissive_texture: Some(glow),
            ..default()
        };
        let swapped = recoloured(
            &painted,
            Some(("aaa.png", &alt)),
            Some(("ggg.png", &alt_glow)),
            None,
            leaf,
        )
        .expect("the atlas it names");
        assert_eq!(swapped.base_color_texture, Some(alt.clone()));
        assert_eq!(swapped.emissive_texture, Some(alt_glow));

        let tiled = StandardMaterial {
            base_color_texture: Some(wall),
            ..default()
        };
        assert!(recoloured(&tiled, Some(("aaa.png", &alt)), None, None, leaf).is_none());
        let red = Color::srgb(1.0, 0.0, 0.0);
        let tinted = recoloured(&tiled, Some(("aaa.png", &alt)), None, Some(red), leaf)
            .expect("a tint changes any material");
        assert_eq!(tinted.base_color_texture, tiled.base_color_texture);
        assert_eq!(tinted.base_color.to_linear().green, 0.0);
        assert!((tinted.base_color.to_linear().red - 1.0).abs() < 1e-6);
    }

    /// **A guise's size reaches its box, its prop and its fit.** A crate
    /// stood half as tall again measures half as tall again, and the
    /// fitted prop stands at the fit's pose with the stretch beneath it,
    /// so its drawn box is the fit's box.
    #[test]
    fn a_guise_size_reaches_its_box_and_its_fit() {
        let asset = "crate_small";
        let (mid, half) = crate::prop::bounds(asset).expect("a committed box");
        let tall = Guise::of(asset)
            .stretch(Vec3::new(1.0, 1.5, 1.0))
            .skin("horror_red");
        let (tmid, thalf) = tall.bounds().expect("the same box, stretched");
        let tall_by = Vec3::new(1.0, 1.5, 1.0);
        assert!(
            thalf.abs_diff_eq(half * tall_by, 1e-6),
            "{thalf} against {half}"
        );
        assert!(
            tmid.abs_diff_eq(mid * tall_by, 1e-6),
            "{tmid} against {mid}"
        );

        let berth = (Vec3::new(0.0, 0.0, 0.5), Vec3::new(1.0, 1.0, 0.5));
        let (fit, prop) = tall.fitted(berth, crate::pieces::Lie::Stand);
        assert_eq!(prop.skin, Some("horror_red"));
        assert_eq!(prop.stretch, tall.size);
        let (low, high) = prop.extent().expect("a box");
        let (want_low, want_high) = (fit.mid - fit.half, fit.mid + fit.half);
        assert!(
            low.abs_diff_eq(want_low, 1e-4) && high.abs_diff_eq(want_high, 1e-4),
            "drawn {low}..{high}, fitted {want_low}..{want_high}"
        );
    }

    /// **A 4096 atlas comes down to [`SKIN_EDGE`] by averaging blocks**,
    /// and an image already small, or not eight-bit RGBA, is left be.
    #[test]
    fn an_atlas_shrinks_by_averaging() {
        use bevy::asset::RenderAssetUsages;
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let image = |w: u32, h: u32, format: TextureFormat, data: Vec<u8>| {
            Image::new(
                Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                data,
                format,
                RenderAssetUsages::default(),
            )
        };
        // Two rows of four texels, two black and two white: halved, one
        // of each; a pair, halved, one grey.
        let mut data = Vec::new();
        for value in [0u8, 0, 255, 255, 0, 0, 255, 255] {
            data.extend([value, value, value, 255]);
        }
        let wide = image(4, 2, TextureFormat::Rgba8UnormSrgb, data);
        assert!(shrink(&wide, 4).is_none(), "already small enough");
        let halved = shrink(&wide, 2).expect("halved");
        assert_eq!((halved.width(), halved.height()), (2, 1));
        assert_eq!(
            halved.data.as_deref(),
            Some(&[0u8, 0, 0, 255, 255, 255, 255, 255][..])
        );
        assert!(shrink(&image(4, 2, TextureFormat::Rgba8UnormSrgb, vec![0; 32]), 2).is_some());
        assert!(shrink(&image(3, 1, TextureFormat::Rgba8UnormSrgb, vec![0; 12]), 1).is_none());
        let half = image(2, 2, TextureFormat::Rgba16Float, vec![0; 32]);
        assert!(shrink(&half, 1).is_none(), "only eight-bit RGBA");

        let mut data = Vec::new();
        for value in [0u8, 255, 0, 255] {
            data.extend([value, value, value, 255]);
        }
        let pair = shrink(&image(2, 2, TextureFormat::Rgba8UnormSrgb, data), 1).expect("one");
        assert_eq!(pair.data.as_deref(), Some(&[128u8, 128, 128, 255][..]));
        let big = image(
            4096,
            16,
            TextureFormat::Rgba8UnormSrgb,
            vec![7; 4096 * 16 * 4],
        );
        let small = shrink(&big, SKIN_EDGE).expect("down to the edge");
        assert_eq!((small.width(), small.height()), (1024, 4));
    }
}
