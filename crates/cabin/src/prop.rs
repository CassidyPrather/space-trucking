//! **Props: placed by id, boxed by bounds.**
//!
//! Until this module, every object had two hand-kept implementations: a
//! whitebox somebody cut in code, and a bought mesh scaled to fit it. A
//! scene of a few hundred bought props cannot be kept that way — every
//! prop would be two edits, and the two would drift.
//!
//! So a prop is written once, as an asset id and a transform ([`Prop`]),
//! and the build decides what to draw:
//!
//! - **the mesh**, in the default build, where the art cache has the
//!   converted file (`art::Shelf`);
//! - **its box** everywhere else — `--features whitebox`, no cache, CI —
//!   cut from the measured bounds in `art/bounds.toml`, which is
//!   committed and embedded here at compile time, so the box is the
//!   mesh's own extent with nothing typed by hand;
//! - **a magenta marker** where an id has no bounds at all, with a line
//!   on stderr naming it. Never a panic.
//!
//! The frame is the mesh's own. `at` is where the converted file's
//! origin lands, and Synty put that at the base of a prop (a barrel's box
//! runs from `y = 0` up), so `at` on the deck stands the prop on the
//! deck. A few meshes are pivoted on a face instead — the horror pack's
//! locker sits on its back edge, for wall mounting — and [`bounds`] says
//! which, since `mid` is then off-centre.

use bevy::prelude::*;

use crate::palette;

/// **One placed prop**: which asset, and where its origin goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    /// The manifest id (`art/manifest.toml` or `art/manifest.d/*.toml`).
    pub asset: &'static str,
    /// Where the mesh's own origin lands, in the parent's frame.
    pub at: Vec3,
    /// Turn about +Y, in radians, applied after [`Prop::tilt`].
    pub yaw: f32,
    /// Uniform scale. Synty props arrive in metres, so `1.0` is life size.
    pub scale: f32,
    /// Any further turn, applied in the mesh's own frame before the yaw:
    /// a crate on its side, a panel leant on a wall.
    pub tilt: Quat,
    /// **A stretch along the mesh's own axes**, on top of [`Prop::scale`]:
    /// `[1, 1, 1]` is the mesh as modelled, `[1, 1.6, 1]` the same crate
    /// stood taller. One mesh, several sizes, nothing converted twice.
    pub stretch: Vec3,
    /// **The colourway it wears**, by `[skin.*]` id
    /// (`art/manifest.d/skins.toml`): the pack's atlas swapped for another
    /// of the same pack's on this prop's materials alone. `None` wears the
    /// mesh's own. See `crate::guise`.
    pub skin: Option<&'static str>,
    /// **A colour multiplied onto its base colour** — the lighter-weight
    /// recolour, needing no second texture at all. White is no change.
    pub tint: Option<Color>,
}

impl Prop {
    /// The asset, life size and unturned, with its origin at `at`.
    #[must_use]
    pub const fn new(asset: &'static str, at: Vec3) -> Self {
        Self {
            asset,
            at,
            yaw: 0.0,
            scale: 1.0,
            tilt: Quat::IDENTITY,
            stretch: Vec3::ONE,
            skin: None,
            tint: None,
        }
    }

    /// Stretched along its own axes, on top of its scale.
    #[must_use]
    pub const fn stretch(mut self, stretch: Vec3) -> Self {
        self.stretch = stretch;
        self
    }

    /// Wearing colourway `skin`.
    #[must_use]
    pub const fn skin(mut self, skin: &'static str) -> Self {
        self.skin = Some(skin);
        self
    }

    /// Tinted: `color` multiplied onto every base colour it has.
    #[must_use]
    pub const fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }

    /// Turned `radians` about +Y.
    #[must_use]
    pub const fn yaw(mut self, radians: f32) -> Self {
        self.yaw = radians;
        self
    }

    /// Scaled uniformly.
    #[must_use]
    pub const fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Turned in its own frame before the yaw.
    #[must_use]
    pub const fn tilt(mut self, tilt: Quat) -> Self {
        self.tilt = tilt;
        self
    }

    /// The transform the prop's root stands at: origin, turn, scale.
    #[must_use]
    pub fn transform(&self) -> Transform {
        Transform {
            translation: self.at,
            rotation: Quat::from_rotation_y(self.yaw) * self.tilt,
            scale: self.stretch * self.scale,
        }
    }

    /// The prop's measured box in its parent's frame, as an axis-aligned
    /// `(min, max)` round the turned box — for laying props out against
    /// walls and each other without the art on the machine.
    #[must_use]
    pub fn extent(&self) -> Option<(Vec3, Vec3)> {
        let (mid, half) = bounds(self.asset)?;
        let pose = self.transform();
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = Vec3::splat(f32::NEG_INFINITY);
        for corner in 0..8 {
            let sign = Vec3::new(
                if corner & 1 == 0 { -1.0 } else { 1.0 },
                if corner & 2 == 0 { -1.0 } else { 1.0 },
                if corner & 4 == 0 { -1.0 } else { 1.0 },
            );
            let point = pose.transform_point(mid + half * sign);
            low = low.min(point);
            high = high.max(point);
        }
        Some((low, high))
    }
}

/// `art/bounds.toml`, as committed. Embedded so that the whitebox build
/// and a machine with no art cache draw the same boxes the art build
/// would have measured.
const BOUNDS: &str = include_str!("../../../art/bounds.toml");

/// **The measured box of one asset**, `(mid, half)`, in the converted
/// file's own units and axes (metres, Y up), unscaled and unturned.
/// `None` for an id `cargo xtask art resolve` has never measured.
#[must_use]
pub fn bounds(asset: &str) -> Option<(Vec3, Vec3)> {
    static TABLE: std::sync::OnceLock<std::collections::HashMap<String, (Vec3, Vec3)>> =
        std::sync::OnceLock::new();
    TABLE
        .get_or_init(|| read_bounds(BOUNDS))
        .get(asset)
        .copied()
}

/// Parse a bounds file. A file that does not read is every prop a marker
/// and one line on stderr — the committed file is written by a tool and
/// read back by it before it lands, so this is a hand edit gone wrong.
fn read_bounds(text: &str) -> std::collections::HashMap<String, (Vec3, Vec3)> {
    match crate::art::tables(text) {
        Ok(tables) => tables
            .into_iter()
            .filter(|table| table.table == "asset")
            .filter_map(|table| {
                let mid = table.triple("mid")?;
                let half = table.triple("half")?;
                Some((table.id, (mid, half)))
            })
            .collect(),
        Err(why) => {
            eprintln!("prop: art/bounds.toml does not read ({why}); every prop is a marker");
            std::collections::HashMap::new()
        }
    }
}

/// **A prop's root**, waiting for [`dress`] to hang the mesh or the box
/// under it. The root carries the prop's transform; what hangs under it
/// is in the mesh's own frame, so the two drawings stand in one place.
#[derive(Component, Clone, Copy, Debug)]
pub struct Placed(pub Prop);

/// Marks a root [`dress`] has already answered, so it is answered once.
#[derive(Component)]
struct Dressed;

/// **Spawn each prop under `parent`.** Returns the roots, in order. What
/// hangs under each is decided in this frame's `PostUpdate` by [`dress`],
/// so a caller needs nothing but `Commands`.
pub fn spawn_props(commands: &mut Commands, parent: Entity, props: &[Prop]) -> Vec<Entity> {
    props
        .iter()
        .map(|prop| {
            commands
                .spawn((
                    Placed(*prop),
                    prop.transform(),
                    Visibility::default(),
                    Name::new(prop.asset),
                    ChildOf(parent),
                ))
                .id()
        })
        .collect()
}

/// Meshes and materials for the boxes, one of each per asset id and tint.
#[derive(Resource, Default)]
struct Kit {
    #[allow(clippy::type_complexity)] // a cache, keyed as it is drawn
    boxes: std::collections::HashMap<
        (&'static str, Option<[u32; 4]>),
        (Handle<Mesh>, Handle<StandardMaterial>),
    >,
    marker: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// Ids already named on stderr, so a missing one is said once.
    said: std::collections::HashSet<&'static str>,
}

/// The marker's edge, in metres.
const MARKER: f32 = 0.25;

/// **Hang the mesh or its box under every new prop root.**
#[allow(clippy::needless_pass_by_value, clippy::too_many_arguments)] // a system: its arguments are its queries
fn dress(
    mut commands: Commands,
    fresh: Query<(Entity, &Placed), Without<Dressed>>,
    mut kit: ResMut<Kit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    #[cfg(not(feature = "whitebox"))] mut shelf: ResMut<crate::art::Shelf>,
    #[cfg(not(feature = "whitebox"))] cache: Res<crate::art::Cache>,
    #[cfg(not(feature = "whitebox"))] assets: Res<AssetServer>,
) {
    for (root, Placed(prop)) in &fresh {
        commands.entity(root).insert(Dressed);
        #[cfg(not(feature = "whitebox"))]
        if let Some(scene) = shelf.scene(prop.asset, &cache, &assets) {
            commands.spawn((
                bevy::world_serialization::WorldAssetRoot(scene),
                Transform::IDENTITY,
                ChildOf(root),
            ));
            if let Some(recolour) =
                crate::guise::Recolour::of(prop, &mut shelf, &cache, &assets, &mut kit.said)
            {
                commands.entity(root).insert(recolour);
            }
            continue;
        }
        if let Some((mid, half)) = bounds(prop.asset) {
            let (mesh, material) = kit
                .boxes
                .entry((prop.asset, prop.tint.map(crate::guise::tint_key)))
                .or_insert_with(|| {
                    let base = palette::whitebox_prop(prop.asset);
                    (
                        meshes.add(Cuboid::from_size(half * 2.0)),
                        materials.add(StandardMaterial {
                            base_color: prop
                                .tint
                                .map_or(base, |tint| crate::guise::multiply(base, tint)),
                            perceptual_roughness: 0.9,
                            ..default()
                        }),
                    )
                })
                .clone();
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_translation(mid),
                ChildOf(root),
            ));
            continue;
        }
        if kit.said.insert(prop.asset) {
            eprintln!(
                "prop: `{}` has no bounds in art/bounds.toml — drawn as a marker. \
                 `cargo xtask art adopt` declares it and `cargo xtask art resolve` measures it.",
                prop.asset
            );
        }
        let (mesh, material) = kit
            .marker
            .get_or_insert_with(|| {
                (
                    meshes.add(Cuboid::from_length(MARKER)),
                    materials.add(StandardMaterial {
                        base_color: palette::PROP_MISSING,
                        unlit: true,
                        ..default()
                    }),
                )
            })
            .clone();
        // The marker is not scaled with the prop: it is a fixed-size flag
        // standing on the spot, whatever size the prop was meant to be.
        let unscale = (prop.stretch * prop.scale).max(Vec3::splat(1e-3));
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_translation(Vec3::Y * MARKER * 0.5 / unscale.y)
                .with_scale(1.0 / unscale),
            ChildOf(root),
        ));
    }
}

/// **A window wall's own glass is not drawn.** The kit's glass is a flat
/// slab (an opaque cyan tint, or a patch of the atlas) standing exactly
/// where the sky pane hangs (`crate::look::Window::in_wall`), so it either
/// hides the view or fights it for the same depth. The pane is the glass
/// (`crate::viewport::pane_glass`: a dark, glossy sheet the real exterior
/// is rendered into), so the node the pack calls its glass is hidden as
/// the scene lands. Nothing is converted differently and nothing costs a
/// blend pass.
#[cfg(not(feature = "whitebox"))]
fn unglaze(mut commands: Commands, fresh: Query<(Entity, &Name), Added<Name>>) {
    for (entity, name) in &fresh {
        if is_window_glass(name.as_str()) {
            commands.entity(entity).insert(Visibility::Hidden);
        }
    }
}

/// Whether a glTF node is a kit window's glass:
/// `SM_Bld_Wall_Window_02_Glass_01`, `SM_Bld_Base_Wall_Window_01_Glass`.
#[cfg(any(test, not(feature = "whitebox")))]
pub fn is_window_glass(node: &str) -> bool {
    node.contains("Window") && node.contains("_Glass")
}

/// **A pack's glass is drawn as glass.** Unity draws a Synty pane with a
/// glass shader; the conversion carries only its colour, so every pane
/// came out as a flat opaque slab — a lab cabinet's doors a blue-grey
/// board, a cooler's a green one, a medicine bottle's body chalk white,
/// the Jupiter pump's sight-glass a sheet of jade. Each such part is
/// given its own glass as its scene lands: the colour it came with, a
/// third of it let through, and a hard sheen the room's lamps can catch.
///
/// A part is glass by what the pack called it: its material
/// (`GlassSHD`, `Glass_MAT`, the horror pack's misspelt `Glsss`) or its
/// node (`…_Glass`, `…_Glass_01`), since a pane that shares the body's
/// atlas material is told apart only by its node. Not glass, whatever
/// the name says: a kit window's pane ([`unglaze`] hides it, and the sky
/// pane is the glass), a lamp's shade (it is lit, and drawn as it came,
/// over its bulb), and a statue of a martini glass. A colourway's or a
/// spoiled body's copy is taken from whatever the part wears when this
/// runs, so the order against `guise` does not matter: each derives its
/// copy from the other's.
#[cfg(not(feature = "whitebox"))]
#[allow(clippy::needless_pass_by_value)] // a system: its arguments are its queries
fn glaze(
    mut fresh: Query<
        (
            &bevy::gltf::GltfMaterialName,
            &ChildOf,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        Added<bevy::gltf::GltfMaterialName>,
    >,
    nodes: Query<&Name>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut made: Local<std::collections::HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>>,
) {
    for (material, parent, mut worn) in &mut fresh {
        let node = nodes.get(parent.parent()).map_or("", |name| name.as_str());
        if !is_glass(node, &material.0) {
            continue;
        }
        let original = worn.0.id();
        let glass = if let Some(glass) = made.get(&original) {
            glass.clone()
        } else {
            let Some(mut glass) = materials.get(original).cloned() else {
                continue;
            };
            glass_from(&mut glass);
            let glass = materials.add(glass);
            made.insert(original, glass.clone());
            glass
        };
        worn.0 = glass;
    }
}

/// How much of the light behind a pane comes through it.
#[cfg(not(feature = "whitebox"))]
const GLASS_LETS_THROUGH: f32 = 0.65;

/// **What a pack's pane becomes**: its own colour, darkened a little so a
/// pale tint does not read as frost, let through by
/// [`GLASS_LETS_THROUGH`], and smooth enough that the lamps glint on it.
#[cfg(not(feature = "whitebox"))]
fn glass_from(material: &mut StandardMaterial) {
    let tint = material.base_color.to_linear();
    material.base_color = Color::LinearRgba(LinearRgba::new(
        tint.red * 0.7,
        tint.green * 0.7,
        tint.blue * 0.7,
        1.0 - GLASS_LETS_THROUGH,
    ));
    material.alpha_mode = AlphaMode::Blend;
    material.perceptual_roughness = 0.08;
    material.metallic = 0.0;
    material.reflectance = 0.6;
}

/// Whether a converted part is a pane of glass, by its node's name and
/// its material's (see [`glaze`]).
#[cfg(not(feature = "whitebox"))]
fn is_glass(node: &str, material: &str) -> bool {
    let named = |name: &str| {
        let name = name.to_ascii_lowercase();
        name.contains("glass") || name.contains("glsss")
    };
    let not = ["Window", "Lighting", "Martini", "Chandelier"];
    (named(node) || named(material)) && !not.iter().any(|word| node.contains(word))
}

/// **Props, in any app**: the box kit, the art shelf where the build has
/// one, and [`dress`] — run before transforms propagate, so a prop
/// spawned in `Update` is drawn in the same frame.
pub struct PropPlugin;

impl Plugin for PropPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(not(feature = "whitebox"))]
        crate::art::shelf_plugin(app);
        crate::guise::plugin(app);
        app.init_resource::<Kit>().add_systems(
            PostUpdate,
            dress.before(bevy::transform::TransformSystems::Propagate),
        );
        // After the frame's scenes have landed (`crate::look::Landed`).
        #[cfg(not(feature = "whitebox"))]
        app.configure_sets(
            PostUpdate,
            crate::look::Landed
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        )
        .add_systems(PostUpdate, (unglaze, glaze).in_set(crate::look::Landed));
    }
}

// ------------------------------------------------------------ the demo --

/// **`--props demo`**: ten props off two packs on a bare deck, one of them
/// again smaller and laid on its side, and one id nobody declared — every
/// drawing and every builder. Shot in both builds, the boxes should stand
/// exactly where the meshes do.
const DEMO: [Prop; 12] = [
    Prop::new("crate_small", Vec3::new(-3.0, 0.0, 0.0)),
    Prop::new("sm_prop_barrel_01", Vec3::new(-2.0, 0.0, 0.0)),
    Prop::new("sm_bld_bridge_chair_01", Vec3::new(-1.0, 0.0, 0.0)).yaw(0.5),
    Prop::new("sm_prop_desk_small_01", Vec3::new(0.5, 0.0, 0.0)),
    Prop::new("sm_prop_stool_01", Vec3::new(2.0, 0.0, 0.0)),
    Prop::new("plant_vase", Vec3::new(3.2, 0.0, 0.0)),
    Prop::new("sm_prop_locker_01", Vec3::new(-2.5, 0.0, -2.0)),
    Prop::new("sm_prop_console_01", Vec3::new(-1.0, 0.0, -2.0)).yaw(-0.6),
    Prop::new("sm_prop_specimen_tank_02", Vec3::new(1.0, 0.0, -2.4)),
    Prop::new("sm_prop_chair_02", Vec3::new(3.0, 0.0, -2.0)).yaw(std::f32::consts::PI),
    Prop::new("no_such_prop", Vec3::new(0.5, 0.0, 1.4)),
    // A quarter turn about z lays the crate's base against -x; lifted by
    // its scaled half-width so it rests on the deck.
    Prop::new("crate_small", Vec3::new(-2.6, 0.218, 1.3))
        .scale(0.6)
        .tilt(Quat::from_xyzw(
            0.0,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
        )),
];

/// **`--props walls`**: the horror pack's multi-material walls in a row —
/// the Generic kit's window wall, a window wall, the airlock, the Generic
/// kit's plain wall — with a console and the supercomputer before them.
/// Every one has slots that wear a tiling texture or a screen beside the
/// pack atlas, which is what to look at: panels, floor plate and screens,
/// not atlas noise. Synty pivot a wall on its left foot, so each stands
/// from its `at` to the right.
const WALLS: [Prop; 6] = [
    Prop::new("sm_bld_base_wall_window_01", Vec3::new(-5.25, 0.0, -2.6)),
    Prop::new("sm_bld_wall_window_02", Vec3::new(-2.75, 0.0, -2.6)),
    Prop::new("sm_bld_airlock_01", Vec3::new(-0.25, 0.0, -2.6)),
    Prop::new("sm_bld_base_wall_01", Vec3::new(2.75, 0.0, -2.6)),
    // The console hangs below its origin, for mounting on a desk.
    Prop::new("sm_prop_console_01", Vec3::new(-1.6, 0.74, 0.2)).yaw(0.3),
    Prop::new("sm_prop_supercomputer_01", Vec3::new(2.6, 0.0, 0.4))
        .scale(0.55)
        .yaw(-0.5),
];

/// One mesh four times down a column, back to front: two colourways, as
/// bought, and tinted. `y` lifts a mesh pivoted above its foot.
const fn column(
    asset: &'static str,
    x: f32,
    y: f32,
    skins: [&'static str; 2],
    tint: Color,
) -> [Prop; 4] {
    [
        Prop::new(asset, Vec3::new(x, y, -2.1)).skin(skins[1]),
        Prop::new(asset, Vec3::new(x, y, -1.0)).skin(skins[0]),
        Prop::new(asset, Vec3::new(x, y, 0.1)),
        Prop::new(asset, Vec3::new(x, y, 1.2)).tint(tint),
    ]
}

/// A warm and a cool tint, for the tinted row: palette roles, because a
/// tint is a colour the cabin authors (`docs/ART_DIRECTION_3D.md`, "Two
/// voices") — here, two ports' own colours.
const RUST: Color = palette::POI_MARS;
const SEA: Color = palette::POI_URANUS;

/// **`--props guises`**: what a colourway, a tint and a size make of
/// meshes already bought (`crate::guise`). Columns, left to right: the
/// horror locker, the horror console (lifted: it hangs below its origin,
/// for a desk), the horror barrel (a chemical drum's look), the
/// construction toolbox and oil drum. Rows, back to front: two
/// colourways, as bought, and tinted. On the right, one crate in three
/// sizes and stretched tall.
const GUISES: [Prop; 24] = {
    let locker = column(
        "sm_prop_locker_01",
        -2.7,
        0.0,
        ["horror_green", "horror_red"],
        RUST,
    );
    let console = column(
        "sm_prop_console_01",
        -1.6,
        0.74,
        ["horror_blue", "horror_yellow"],
        SEA,
    );
    let barrel = column(
        "cargo_chemical_drum_1",
        -0.6,
        0.0,
        ["horror_green", "horror_blue"],
        SEA,
    );
    let toolbox = column(
        "cargo_toolbox_1",
        0.3,
        0.0,
        ["construction_orange", "construction_green"],
        SEA,
    );
    let drum = column(
        "cargo_oil_drum_1",
        1.2,
        0.0,
        ["construction_orange", "construction_green"],
        SEA,
    );
    [
        locker[0],
        locker[1],
        locker[2],
        locker[3],
        console[0],
        console[1],
        console[2],
        console[3],
        barrel[0],
        barrel[1],
        barrel[2],
        barrel[3],
        toolbox[0],
        toolbox[1],
        toolbox[2],
        toolbox[3],
        drum[0],
        drum[1],
        drum[2],
        drum[3],
        // One crate, four sizes: small, as bought, large, and stood tall.
        Prop::new("crate_small", Vec3::new(2.2, 0.0, 1.2)).scale(0.6),
        Prop::new("crate_small", Vec3::new(2.3, 0.0, 0.1)),
        Prop::new("crate_small", Vec3::new(2.5, 0.0, -1.5)).scale(1.5),
        crate::guise::Guise::of("crate_small")
            .stretch(Vec3::new(1.0, 1.8, 1.0))
            .prop(Vec3::new(3.3, 0.0, 0.4)),
    ]
};

/// The prop sets `--props` knows by name.
#[must_use]
pub fn demo(name: &str) -> Option<&'static [Prop]> {
    match name {
        "demo" => Some(&DEMO),
        "walls" => Some(&WALLS),
        "guises" => Some(&GUISES),
        _ => {
            let page = name.strip_prefix("wares")?;
            let page = if page.is_empty() {
                1
            } else {
                page.parse().ok().filter(|&page| page > 0)?
            };
            Some(wares(page))
        }
    }
}

/// **`--props wares`, `wares2` …: every guise of the look table**
/// (`crate::wares::GUISES`) beside the mesh as bought, one run per mesh,
/// each fitted into one cell so a slab pile and a pill bottle can be
/// compared side by side. A page holds what fits the stage's frame; the
/// later pages carry on where it stopped, and an empty one is none.
fn wares(page: usize) -> &'static [Prop] {
    const CELL: f32 = 0.5;
    const ACROSS: usize = 16;
    const DEEP: usize = 7;
    let mut runs: Vec<Vec<crate::guise::Guise>> = Vec::new();
    for (_, guise) in crate::wares::GUISES {
        match runs.iter_mut().find(|run| run[0].asset == guise.asset) {
            Some(run) => run.push(*guise),
            None => runs.push(vec![crate::guise::Guise::of(guise.asset), *guise]),
        }
    }
    // Pack the runs into rows of `ACROSS` cells, a gap between runs.
    let mut rows: Vec<Vec<Option<crate::guise::Guise>>> = vec![Vec::new()];
    for run in runs {
        let row = rows.last_mut().expect("a row");
        let needs = run.len() + usize::from(!row.is_empty());
        if row.len() + needs > ACROSS && !row.is_empty() {
            rows.push(Vec::new());
        }
        let row = rows.last_mut().expect("a row");
        if !row.is_empty() {
            row.push(None);
        }
        row.extend(run.into_iter().map(Some));
    }
    let mut props = Vec::new();
    for (r, row) in rows.iter().skip((page - 1) * DEEP).take(DEEP).enumerate() {
        for (c, guise) in row.iter().enumerate() {
            let Some(guise) = guise else { continue };
            let Some((mid, half)) = guise.bounds() else {
                continue;
            };
            // Scaled by the mesh as bought, so a guise's own size shows.
            let bought = bounds(guise.asset).map_or(half, |(_, half)| half);
            let scale = 0.9 * CELL / (2.0 * bought.max_element().max(1e-3));
            #[allow(clippy::cast_precision_loss)] // a few dozen cells
            let cell = Vec3::new(
                (c as f32 - (ACROSS as f32 - 1.0) / 2.0) * CELL,
                0.0,
                (r as f32).mul_add(CELL * 1.25, -2.4),
            );
            let foot = Vec3::new(mid.x, mid.y - half.y, mid.z) * scale;
            props.push(guise.prop(cell - foot).scale(scale));
        }
    }
    Box::leak(props.into_boxed_slice())
}

/// The set the stage spawns.
#[derive(Resource)]
struct Showing(&'static [Prop]);

/// **A bare stage for a prop set**: a deck, a light, a camera standing
/// back and above, and the props. Dev tooling, for `--props <name>`.
pub fn stage(app: &mut App, props: &'static [Prop]) {
    app.insert_resource(Showing(props))
        .insert_resource(ClearColor(palette::VOID))
        .insert_resource(GlobalAmbientLight {
            color: palette::GLINT,
            brightness: 400.0,
            ..default()
        })
        .add_systems(Startup, set_stage);
}

#[allow(clippy::needless_pass_by_value)]
fn set_stage(
    mut commands: Commands,
    showing: Res<Showing>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let deck = commands
        .spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(9.0, 7.0))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: palette::PLATE,
                perceptual_roughness: 1.0,
                ..default()
            })),
            Transform::from_xyz(0.0, 0.0, -0.8),
        ))
        .id();
    let anchor = commands
        .spawn((Transform::IDENTITY, Visibility::default()))
        .id();
    spawn_props(&mut commands, anchor, showing.0);
    let _ = deck;
    commands.spawn((
        DirectionalLight {
            color: palette::GLINT,
            illuminance: 6000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(2.0, 6.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 3.4, 5.6).looking_at(Vec3::new(0.0, 0.6, -0.9), Vec3::Y),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The committed bounds file reads, and a prop's box is its own.**
    /// The file is the whole of what the whitebox build knows about a
    /// prop; one that stopped parsing would turn every prop in every
    /// scene into a marker with no compile error to say so.
    #[test]
    fn the_committed_bounds_read_and_a_box_follows_its_prop() {
        let table = read_bounds(BOUNDS);
        assert!(!table.is_empty(), "art/bounds.toml holds no boxes");
        let parsed = read_bounds(
            "# a comment\n[asset.thing]\nmid = [0.0, 0.5, 0.0]\nhalf = [0.25, 0.5, 1.0]\n",
        );
        assert_eq!(
            parsed.get("thing"),
            Some(&(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.25, 0.5, 1.0)))
        );
        assert!(bounds("no_such_prop").is_none());
    }
}
