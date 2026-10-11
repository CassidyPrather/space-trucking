//! **Purchased art: the declaration, and the loading of it.**
//!
//! The game has two graphical implementations of every object planned:
//! the whitebox this repository cuts in code, and a bought asset. This
//! module is the seam. It has two halves and they are gated differently
//! on purpose.
//!
//! **The declaration half is always here.** `art/manifest.toml` is in
//! the repository — it is the one part of the pipeline the licence lets
//! be public — and an asset in it may carry a `dresses` line saying which
//! body of the game it stands in for, plus the four numbers saying how it
//! sits in that body's box. The payload those numbers describe is not in
//! the repository and never will be.
//!
//! **Cargo is not dressed here any more.** A cargo kind is drawn by
//! props fitted from their bounds (`crate::wares`, `pieces::fit`), one
//! way for both builds; a `cargo/` binding is read as a stranger. What is
//! left here is the shell's `fabric/` namespace, the stations' `fitting/`
//! one, and the shelf every prop is loaded from.
//!
//! **The loading half is in the default build**, and compiled out under
//! `--features whitebox`. That is where
//! `bevy_gltf` comes in, and where the art root's `index.toml`
//! (`cache_root`: `$ART_CACHE`, a package's `assets/`, or `art/cache`)
//! — written by `cargo xtask art resolve` on the machine of somebody who
//! holds the licence — is read at boot. Everything about it fails soft:
//! no cache, no entry, an entry that will not parse, a file that is not
//! there, and the whitebox stands in, because a game that will not start
//! because somebody moved a directory is worse than a game with grey
//! boxes in it. What it never does is put a word on the screen; the
//! zero-text law covers what is drawn, and a complaint belongs on stderr.
//!
//! # The placement frame, which is an API
//!
//! A binding's description claims a box — a run of wall, a deck tile, a
//! doorway. **That box is `[-1, 1]` on every axis of the placement
//! frame**, which is the same normalised frame `poi::Fitting` states a
//! station's hardware in. In it:
//!
//! | | what it means |
//! | --- | --- |
//! | `scale` | the converted file's own units, carried into berth half-units |
//! | `rotation` | degrees about x, then y, then z, taken in the box's own axes |
//! | `offset` | where the body's middle sits, in berth half-units — `poi::Fitting`'s `at` |
//! | `fill` | what the body then occupies of the box, per axis — `poi::Fitting`'s `half`, and `poi::Shape::fill`'s meaning |
//!
//! In that order: the mesh is centred on its own measured middle, scaled,
//! turned, and set down at the offset. `|offset| + fill <= 1` on an axis
//! is exactly "the body stays inside its berth", and it is not enforced
//! here.
//!
//!
//! **A turn turns the frame, not just the body.** `scale` is per-axis in
//! the MESH's frame and `half` is per-axis in the FRAME's, and the mesh
//! is scaled along its own axes before it is turned — so the half-unit
//! `scale` is counted in is the one belonging to the frame axis that
//! mesh axis LANDS on ([`Dressing::landing`]). While every rotated
//! declaration happened to sit in a frame that was square across the
//! pair its turn swapped, the two readings agreed and nothing needed
//! saying. A trade room is not square, so the first station fitting
//! turned a quarter about `y` asked for a `fill` of twenty-three on one
//! axis — refused, and rightly, because a fraction of the wrong axis is
//! not a fraction of a frame. With the frame turned instead,
//! `scale = 1 / measured_half` and `fill = [1, 1, 1]` mean "fills its
//! frame" under **any** quarter turn, which is what the resolver's own
//! advice always claimed.
//!
//! `scale` and `fill` are deliberately **redundant**, and the redundancy
//! is the mechanism: `fill` is a promise living in the repository, and
//! `scale` times the mesh's own measured size is the fact. `cargo xtask
//! art resolve` is where the two are made to meet.
//!
//! One consequence worth knowing before writing numbers: the numbers the
//! game draws are the *index's*, not
//! the manifest's — an edit to the manifest reaches the game through
//! `resolve`, which is also the only moment it is checked.

// The whitebox build compiles the loading half out, and with it the only
// reader of most of the declaration half.
#![cfg_attr(feature = "whitebox", allow(dead_code))]
use bevy::prelude::*;

/// **The six room kinds the `fabric/` namespace was written for.**
///
/// The room graph is gone (`docs/SHIP.md`) and the props replace this
/// namespace (`docs/ART_PIPELINE.md`, "Props"); it is kept, local, so a
/// manifest that still says `room = "cabin"` reads as it always did
/// until the fabric bindings are retired with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomKind {
    Cabin,
    Burner,
    Trade,
    Wreck,
    Parlor,
    Pump,
}

/// Every legacy room kind, in the order the fabric table is slotted.
pub const ROOM_KINDS: [RoomKind; 6] = [
    RoomKind::Cabin,
    RoomKind::Burner,
    RoomKind::Trade,
    RoomKind::Wreck,
    RoomKind::Parlor,
    RoomKind::Pump,
];

/// **The parts of a room's shell a purchased module can stand in for.**
///
/// Cargo is dressed one mesh per kind; the shell is dressed one mesh per
/// *role*, and `room::cladding` decides how many of each a room needs
/// and where each one's frame is — a wall five cells long is one panel
/// stretched, a wall eight cells long is two. The roles are the things
/// the whitebox draws separately: a wall slab, the deck pan, the
/// deckhead pan, and what stands in an opening.
///
/// An **appended table**, like `Kind`: the manifest spells these by
/// name (`fabric/wall`) and a build older than a role reads the binding
/// as a stranger rather than as the wrong role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fabric {
    /// A wall panel, stood between deck and deckhead; also stood over a
    /// mated doorway, upside down, as the lintel.
    Wall,
    /// A deck tile.
    Floor,
    /// A deckhead tile.
    Ceiling,
    /// What fills a door drawn shut: a door frame over the aperture with
    /// its leaf in it. The same frame as [`Fabric::Doorway`]'s, in the
    /// same box, so a door that is shut on one dock and open on the next
    /// is one frame whose leaf comes and goes rather than two frames.
    Door,
    /// A mated doorway's mouth: the same frame, drawn open. A module
    /// with a `leaf` line hides that node here (`loading::Open`); one
    /// without is a frame with a hole in it, which is also open.
    Doorway,
    /// What fills a hatch drawn shut: a cover in the deck's aperture.
    Hatch,
}

/// How many fabric roles there are.
pub const FABRIC_COUNT: usize = 6;

/// One slot per room kind and one for "every room": what a `room` line
/// selects among.
const ROOM_SLOTS: usize = ROOM_KINDS.len() + 1;

impl Fabric {
    /// Every role, in table order.
    pub const ALL: [Self; FABRIC_COUNT] = [
        Self::Wall,
        Self::Floor,
        Self::Ceiling,
        Self::Door,
        Self::Doorway,
        Self::Hatch,
    ];

    /// The stable slot.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The name a manifest spells it by, after `fabric/`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Wall => "wall",
            Self::Floor => "floor",
            Self::Ceiling => "ceiling",
            Self::Door => "door",
            Self::Doorway => "doorway",
            Self::Hatch => "hatch",
        }
    }
}

/// **Which fabric role a `dresses` name means.**
#[must_use]
pub fn fabric_named(name: &str) -> Option<Fabric> {
    Fabric::ALL.into_iter().find(|role| role.name() == name)
}

/// **Which room kind a `room` line means**, by the kind's own spelling
/// in snake case — the same derivation [`kind_named`] uses for cargo,
/// for the same reason: a second table would have to be kept in step
/// with `ROOM_KINDS` by hand.
#[must_use]
pub fn room_named(name: &str) -> Option<RoomKind> {
    ROOM_KINDS
        .into_iter()
        .find(|kind| snake_case(&format!("{kind:?}")) == name)
}

/// A room kind's manifest spelling.
#[must_use]
#[cfg_attr(not(test), allow(dead_code))]
pub fn room_snake(kind: RoomKind) -> String {
    snake_case(&format!("{kind:?}"))
}

/// **Which station object a `dresses` name means**, or `None` where no
/// station names one.
///
/// Searched rather than parsed on the underscore, because a host's
/// spelling and an object's are both lowercase words joined by
/// underscores and `venus_mirror_frame` could be split two ways. What
/// the stations actually declare is the list, so it is the list that
/// answers.
#[must_use]
pub const fn piece_named(name: &str) -> Option<(space_trucking::sim::room::Host, &'static str)> {
    // Station furniture is props now, bound by id; no station declares
    // a piece by name any more.
    let _ = name;
    None
}

/// **One purchased body, as declared**: which kind it dresses, and the
/// four numbers that put it in that kind's box.
#[derive(Clone, Debug, PartialEq)]
pub struct Dressing {
    /// The asset's stable id, for saying which line an answer came from.
    pub id: String,
    /// The converted file, relative to the cache root. Only the index
    /// carries one; a manifest declares no such thing.
    pub glb: Option<String>,
    /// The converted file's own units, in berth half-units.
    pub scale: Vec3,
    /// Where the body's middle sits, in berth half-units.
    pub offset: Vec3,
    /// Degrees about x, then y, then z.
    pub rotation: Vec3,
    /// What fraction of the berth box the body occupies, per axis.
    pub fill: Vec3,
    /// The tight box the converter found round the mesh, in the
    /// converted file's own units. `None` where nothing measured it, in
    /// which case the mesh is placed on its own origin rather than on
    /// its own middle — the only honest thing to do with a body whose
    /// size nobody knows.
    pub measured: Option<(Vec3, Vec3)>,
    /// **The node of the scene that is a door's leaf**, where the module
    /// has one. A kit ships a door as a frame with the leaf a child
    /// object of it, shut over a real opening; naming the node is what
    /// lets one bought frame dress both a shut door and an open doorway.
    /// Read by [`Fabric::Doorway`] alone — a doorway hides it — and
    /// carried, unread, on every other binding.
    pub leaf: Option<String>,
}

impl Dressing {}

/// **Every body something is declared to dress.**
///
/// It is a resource as well as a value, and in the default (art) build the
/// index's own copy is inserted at boot: it is **what this run believes
/// the numbers are**, which is the manifest's numbers as `resolve` last
/// carried them across.
#[derive(Resource, Debug, Default)]
pub struct Dressings {
    /// **The shell's dressings**, by room slot and then by role. Slot 0
    /// is the table with no `room` line — every room — and slot `1 + n`
    /// is room kind `n`'s own, which wins where it exists.
    by_fabric: [[Option<Dressing>; FABRIC_COUNT]; ROOM_SLOTS],
    /// **A station's own objects**, by the name a manifest spells them
    /// by ([`piece_binding`]).
    ///
    /// A `Vec` where the shell's is an array, because a piece is named
    /// by a string a station chose rather than by an index. The lookup
    /// is a scan and it is done once per room built.
    by_piece: Vec<(String, Dressing)>,
    /// Bindings that named a body this game does not have, kept rather
    /// than dropped so a guard can be about them. At runtime they are
    /// simply not drawn.
    pub strangers: Vec<String>,
}

/// The slot a `room` line selects: none is every room's.
const fn room_slot(room: Option<RoomKind>) -> usize {
    match room {
        None => 0,
        Some(kind) => 1 + kind as usize,
    }
}

impl Dressings {
    /// **What one role of a room's shell is dressed in**: the room
    /// kind's own table where it has one, the table for every room
    /// otherwise, and nothing where neither was declared.
    ///
    /// The declaration half's answer; the loading half asks its own copy
    /// (`Dressed::of_fabric`) with the scene beside it. Read by the
    /// guards today.
    #[must_use]
    #[allow(dead_code)]
    pub fn of_fabric(&self, room: RoomKind, role: Fabric) -> Option<&Dressing> {
        self.by_fabric[room_slot(Some(room))][role.index()]
            .as_ref()
            .or_else(|| self.by_fabric[room_slot(None)][role.index()].as_ref())
    }

    /// **What one of a station's own objects is dressed in**, by the
    /// name a manifest spells it by ([`piece_binding`]).
    ///
    /// There is no room slot here and there is no fallback: an object
    /// belongs to one station, and a module bought for the Guild's chute
    /// is not a module for anybody else's.
    #[must_use]
    #[allow(dead_code)]
    pub fn of_piece(&self, name: &str) -> Option<&Dressing> {
        self.by_piece
            .iter()
            .find(|(spelled, _)| spelled == name)
            .map(|(_, dressing)| dressing)
    }

    /// Whether anything at all is dressed. The answer is no in every
    /// build this repository can make on its own, and the sweep leans on
    /// that: a manifest with no `dresses` line in it changes nothing.
    /// Read by the guards that hold that claim, and by nothing else.
    #[must_use]
    #[allow(dead_code)]
    pub fn any(&self) -> bool {
        self.by_fabric
            .iter()
            .any(|slot| slot.iter().any(Option::is_some))
            || !self.by_piece.is_empty()
    }

    /// Read a manifest or an index — they are one dialect, and which
    /// keys are present is the only difference between them.
    ///
    /// # Errors
    /// The line that does not read, and why.
    pub fn read(text: &str) -> Result<Self, String> {
        let mut out = Self::default();
        for table in tables(text)? {
            if table.table != "asset" {
                continue;
            }
            let Some(binding) = table.string("dresses") else {
                continue;
            };
            let mid = table.triple("measured_mid");
            let half = table.triple("measured_half");
            let dressing = Dressing {
                id: table.id.clone(),
                glb: table.string("glb").map(str::to_owned),
                scale: table.triple("scale").unwrap_or(Vec3::ONE),
                offset: table.triple("offset").unwrap_or(Vec3::ZERO),
                rotation: table.triple("rotation").unwrap_or(Vec3::ZERO),
                fill: table.triple("fill").unwrap_or(Vec3::ONE),
                measured: mid.zip(half),
                leaf: table.string("leaf").map(str::to_owned),
            };
            // Cargo is drawn by its props (`crate::wares`), so a
            // `cargo/` binding names a body nothing dresses: a stranger.
            if let Some(name) = binding.strip_prefix("fabric/") {
                let Some(role) = fabric_named(name) else {
                    out.strangers.push(binding.to_owned());
                    continue;
                };
                // A `room` line naming a kind this build has not got is
                // a stranger in the same sense: the binding is real and
                // the body it is for is not here.
                let room = if let Some(spelling) = table.string("room") {
                    let Some(kind) = room_named(spelling) else {
                        out.strangers
                            .push(format!("{binding} in room `{spelling}`"));
                        continue;
                    };
                    Some(kind)
                } else {
                    None
                };
                out.by_fabric[room_slot(room)][role.index()] = Some(dressing);
            } else if let Some(name) = binding.strip_prefix("fitting/") {
                // The name is checked against what the stations actually
                // declare, so a `part_of` nobody wrote is a stranger
                // rather than a table that silently never applies.
                if piece_named(name).is_none() {
                    out.strangers.push(binding.to_owned());
                    continue;
                }
                out.by_piece.push((name.to_owned(), dressing));
            } else {
                // A namespace this build has no bodies for. The resolver
                // refuses one it has never heard of; one it knows and
                // this does not is a build that is simply older.
                out.strangers.push(binding.to_owned());
            }
        }
        Ok(out)
    }
}

/// A `Debug` spelling in snake case: the one derivation behind every
/// name the manifest spells.
fn snake_case(camel: &str) -> String {
    let mut out = String::new();
    for letter in camel.chars() {
        if letter.is_ascii_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.push(letter.to_ascii_lowercase());
    }
    out
}

// ------------------------------------------------------------ the dialect --

/// One `[table.id]` and the keys under it.
///
/// The reader is here rather than shared with `xtask` because the two
/// crates cannot see each other — the resolver has no dependencies at all
/// and the cabin has Bevy — and because eighty lines of reader is a
/// smaller thing to carry than a TOML crate in either graph. The dialect
/// is documented once, in `xtask/src/manifest.rs`.
#[allow(clippy::struct_field_names)]
pub struct Table {
    pub table: String,
    pub id: String,
    keys: Vec<(String, Value)>,
}

enum Value {
    Str(String),
    Triple(Vec3),
}

impl Table {
    fn get(&self, key: &str) -> Option<&Value> {
        self.keys
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, v)| v)
    }

    pub fn string(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Str(value) => Some(value),
            Value::Triple(_) => None,
        }
    }

    pub fn triple(&self, key: &str) -> Option<Vec3> {
        match self.get(key)? {
            Value::Triple(value) => Some(*value),
            Value::Str(_) => None,
        }
    }
}

pub fn tables(text: &str) -> Result<Vec<Table>, String> {
    let mut out: Vec<Table> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(header) = trimmed.strip_prefix('[') {
            let header = header
                .strip_suffix(']')
                .ok_or_else(|| format!("{line}: `{trimmed}` never closes its table"))?;
            let (table, id) = header
                .split_once('.')
                .ok_or_else(|| format!("{line}: `[{header}]` is not `[<table>.<id>]`"))?;
            out.push(Table {
                table: table.to_owned(),
                id: id.to_owned(),
                keys: Vec::new(),
            });
            continue;
        }
        let (key, rest) = trimmed
            .split_once('=')
            .ok_or_else(|| format!("{line}: `{trimmed}` is not a `key = value`"))?;
        let holder = out
            .last_mut()
            .ok_or_else(|| format!("{line}: `{trimmed}` comes before any table"))?;
        let value = read_value(rest.trim()).map_err(|why| format!("{line}: {why}"))?;
        holder.keys.push((key.trim().to_owned(), value));
    }
    Ok(out)
}

fn read_value(text: &str) -> Result<Value, String> {
    if let Some(rest) = text.strip_prefix('"') {
        let end = rest
            .find('"')
            .ok_or_else(|| format!("`{text}` never closes its string"))?;
        return Ok(Value::Str(rest[..end].to_owned()));
    }
    let rest = text
        .strip_prefix('[')
        .ok_or_else(|| format!("`{text}` is neither a string nor three numbers"))?;
    let end = rest
        .find(']')
        .ok_or_else(|| format!("`{text}` never closes its array"))?;
    let numbers: Vec<f32> = rest[..end]
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f32>()
                .map_err(|_| format!("`{}` is not a number", part.trim()))
        })
        .collect::<Result<_, _>>()?;
    let triple: [f32; 3] = numbers
        .try_into()
        .map_err(|got: Vec<f32>| format!("`{text}` has {} numbers, not three", got.len()))?;
    Ok(Value::Triple(Vec3::from(triple)))
}

/// **Every converted file the index names, by asset id** — dressed or
/// not. A prop is placed by id (`crate::prop`) and binds to no body of
/// the game, so it has no `dresses` line for [`Dressings::read`] to file
/// it under; this is the reading that does not ask.
///
/// # Errors
/// The line that does not read, and why.
pub fn index_glbs(text: &str) -> Result<Vec<(String, String)>, String> {
    Ok(tables(text)?
        .into_iter()
        .filter(|table| table.table == "asset")
        .filter_map(|table| {
            let glb = table.string("glb")?.to_owned();
            Some((table.id, glb))
        })
        .collect())
}

/// **A colourway as the index carries it** (`[skin.*]`, written by
/// `cargo xtask art resolve` from `art/manifest.d/skins.toml`): the
/// shared texture a converted file's material wears, and the one to wear
/// in its place — both relative to the cache root, so `to` is what the
/// asset server loads and `from` is matched by file name against the
/// image a loaded material already holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinPaths {
    pub from: String,
    pub to: String,
    /// The same swap for the emission atlas, where the pack ships one
    /// per colourway.
    pub emissive: Option<(String, String)>,
}

/// **Every colourway the index names, by skin id.**
///
/// # Errors
/// The line that does not read, and why.
pub fn index_skins(text: &str) -> Result<Vec<(String, SkinPaths)>, String> {
    Ok(tables(text)?
        .into_iter()
        .filter(|table| table.table == "skin")
        .filter_map(|table| {
            let paths = SkinPaths {
                from: table.string("from")?.to_owned(),
                to: table.string("to")?.to_owned(),
                emissive: table
                    .string("emissive_from")
                    .zip(table.string("emissive_to"))
                    .map(|(from, to)| (from.to_owned(), to.to_owned())),
            };
            Some((table.id, paths))
        })
        .collect())
}

// ------------------------------------------------------- the loading half --

#[cfg(not(feature = "whitebox"))]
pub use loading::{Cache, Dressed, Shelf, Worn, cache_root, plugin, shelf_plugin};

#[cfg(not(feature = "whitebox"))]
mod loading {
    use std::path::PathBuf;

    use bevy::prelude::*;
    use bevy::world_serialization::WorldAsset;

    use super::{ROOM_KINDS, RoomKind};

    use super::{Dressing, Dressings, FABRIC_COUNT, Fabric, ROOM_SLOTS, room_slot};
    use crate::Phase;

    /// **Where the resolved art is**, first of:
    ///
    /// 1. `$ART_CACHE`, if it is set;
    /// 2. `assets/` beside the executable, if it holds an `index.toml` —
    ///    a shipped package (`cargo xtask package`), wherever it was
    ///    unzipped and whatever directory it was started from;
    /// 3. `art/cache` beside wherever the game was started — where
    ///    `cargo xtask art resolve` writes, so `cargo run` from the repo.
    ///
    /// A build under `target/` has no `assets/` beside it, so a
    /// developer's run falls through to the third exactly as before.
    ///
    /// The answer comes back absolute, and has to: this path becomes the
    /// asset server's root, and Bevy resolves a *relative* root against
    /// `BEVY_ASSET_ROOT` or `CARGO_MANIFEST_DIR` — under `cargo run`,
    /// this crate's directory — never the working directory. A relative
    /// `art/cache` here and the resolver's `art/cache` beside the repo
    /// root would name two different places while spelled identically.
    #[must_use]
    pub fn cache_root() -> PathBuf {
        let root = std::env::var_os("ART_CACHE").map_or_else(
            || {
                std::env::current_exe()
                    .ok()
                    .and_then(|exe| shipped_beside(&exe))
                    .unwrap_or_else(|| PathBuf::from("art").join("cache"))
            },
            PathBuf::from,
        );
        std::path::absolute(&root).unwrap_or(root)
    }

    /// The directory a shipped package keeps its art in, beside `exe`.
    pub const SHIPPED: &str = "assets";

    /// `assets/` beside `exe`, when it is a package's: one with an index.
    #[must_use]
    pub fn shipped_beside(exe: &std::path::Path) -> Option<PathBuf> {
        let dir = exe.parent()?.join(SHIPPED);
        dir.join("index.toml").is_file().then_some(dir)
    }

    /// **Where this run's resolved art is.** A resource rather than a
    /// call to [`cache_root`] at the point of use, because a guard
    /// cannot set an environment variable: this workspace forbids
    /// `unsafe`, `std::env::set_var` is unsafe, and a seam nothing can
    /// point at a fixture is a seam nothing can test.
    #[derive(Resource, Debug, Clone)]
    pub struct Cache(pub PathBuf);

    impl Default for Cache {
        fn default() -> Self {
            Self(cache_root())
        }
    }

    /// **What the game will draw instead of the whitebox**: one loaded
    /// scene per dressed body of the shell, with the declaration that
    /// places it.
    ///
    /// The resource is inserted whether or not anything resolved, so the
    /// systems that read it need no `Option` and the "no art on this
    /// machine" case is an empty table rather than an absent one.
    /// A loaded scene and the declaration that places it.
    type Bought = (Handle<WorldAsset>, Dressing);

    #[derive(Resource, Default)]
    pub struct Dressed {
        /// The shell's, by room slot and role — `Dressings::by_fabric`
        /// with the loaded scene beside each declaration.
        fabric: [[Option<Bought>; FABRIC_COUNT]; ROOM_SLOTS],
        /// A station's own objects, by the name a manifest spells them
        /// by — `Dressings::by_piece` with the loaded scene beside each.
        pieces: Vec<(String, Bought)>,
    }

    impl Dressed {
        /// **Every scene this run asked for**, shell and station furniture
        /// alike — what a screenshot waits on before it fires.
        pub fn scenes(&self) -> impl Iterator<Item = &Handle<WorldAsset>> {
            self.fabric
                .iter()
                .flatten()
                .flatten()
                .chain(self.pieces.iter().map(|(_, bought)| bought))
                .map(|(scene, _)| scene)
        }

        /// **Put one station object's scene and numbers in.**
        pub fn furnish(&mut self, name: String, scene: Handle<WorldAsset>, dressing: Dressing) {
            self.pieces.push((name, (scene, dressing)));
        }

        /// **Put one shell role's scene and numbers in**, for one room
        /// kind or for every room.
        pub fn clad(
            &mut self,
            room: Option<RoomKind>,
            role: Fabric,
            scene: Handle<WorldAsset>,
            dressing: Dressing,
        ) {
            self.fabric[room_slot(room)][role.index()] = Some((scene, dressing));
        }
    }

    /// **Every converted file the index names, by id, loaded on demand**:
    /// the art half of `crate::prop`.
    ///
    /// [`Dressed`] holds the scenes a body of the game is bound to, asked
    /// for at boot because every one of them is drawn. A prop is named by
    /// id from code, and a manifest of several hundred of them is several
    /// hundred files nobody may be looking at, so a scene is asked for the
    /// first time something places it and kept from then on.
    #[derive(Resource, Default)]
    pub struct Shelf {
        glb: std::collections::HashMap<String, String>,
        loaded: std::collections::HashMap<String, Handle<WorldAsset>>,
        /// The colourways the index names, by skin id, and the ones a
        /// prop has asked to wear so far, loaded.
        skins: std::collections::HashMap<String, super::SkinPaths>,
        worn: std::collections::HashMap<String, Worn>,
    }

    /// **A colourway, loaded**: the file name of the shared texture it
    /// replaces, and the image it replaces it with — the colour atlas,
    /// and the emission atlas where the skin swaps one.
    #[derive(Clone, Debug)]
    pub struct Worn {
        pub from: String,
        pub to: Handle<Image>,
        pub emissive: Option<(String, Handle<Image>)>,
    }

    /// The file name a cache-relative path ends in: what a loaded
    /// material's image path is matched on.
    fn leaf(path: &str) -> String {
        path.rsplit('/').next().unwrap_or(path).to_owned()
    }

    impl Shelf {
        /// **The colourway `id`, loaded the first time it is asked for**;
        /// `None` where the index names no such skin or its picture is
        /// not on the disk — the prop then wears its own colours.
        pub fn skin(&mut self, id: &str, cache: &Cache, assets: &AssetServer) -> Option<Worn> {
            if let Some(worn) = self.worn.get(id) {
                return Some(worn.clone());
            }
            let paths = self.skins.get(id)?;
            let on_disk = |path: &str| cache.0.join(path).is_file();
            if !on_disk(&paths.to) {
                return None;
            }
            let worn = Worn {
                from: leaf(&paths.from),
                to: assets.load(paths.to.clone()),
                emissive: paths
                    .emissive
                    .as_ref()
                    .filter(|(_, to)| on_disk(to))
                    .map(|(from, to)| (leaf(from), assets.load(to.clone()))),
            };
            self.worn.insert(id.to_owned(), worn.clone());
            Some(worn)
        }

        /// Every colourway image asked for so far — what a screenshot
        /// waits on beside [`Shelf::scenes`].
        pub fn images(&self) -> impl Iterator<Item = &Handle<Image>> {
            self.worn.values().flat_map(|worn| {
                std::iter::once(&worn.to).chain(worn.emissive.as_ref().map(|(_, to)| to))
            })
        }

        /// The scene for one asset id, asked of the asset server the
        /// first time, or `None` where the index names no file for it or
        /// the file it names is not on the disk — which is the whitebox's
        /// cue, never a panic.
        pub fn scene(
            &mut self,
            id: &str,
            cache: &Cache,
            assets: &AssetServer,
        ) -> Option<Handle<WorldAsset>> {
            if let Some(handle) = self.loaded.get(id) {
                return Some(handle.clone());
            }
            let glb = self.glb.get(id)?;
            if !cache.0.join(glb).is_file() {
                return None;
            }
            let handle: Handle<WorldAsset> = assets.load(format!("{glb}#Scene0"));
            self.loaded.insert(id.to_owned(), handle.clone());
            Some(handle)
        }

        /// Every scene asked for so far — what a screenshot waits on.
        pub fn scenes(&self) -> impl Iterator<Item = &Handle<WorldAsset>> {
            self.loaded.values()
        }
    }

    /// Read the index for the shelf. Fails soft like [`load_index`], and
    /// says less: a missing index is already a sentence from that one,
    /// or — in the prop view, which has no bindings — simply every prop
    /// drawn as its box.
    fn stock_shelf(cache: Res<Cache>, mut shelf: ResMut<Shelf>) {
        let index = cache.0.join("index.toml");
        let Ok(text) = std::fs::read_to_string(&index) else {
            return;
        };
        match super::index_glbs(&text) {
            Ok(found) => shelf.glb = found.into_iter().collect(),
            Err(why) => eprintln!(
                "art: {} does not read ({why}) — every prop draws as its box",
                index.display()
            ),
        }
        if let Ok(skins) = super::index_skins(&text) {
            shelf.skins = skins.into_iter().collect();
        }
    }

    /// The shelf alone: what `crate::prop` needs, without the bindings
    /// [`plugin`] reads. Safe to add beside it.
    pub fn shelf_plugin(app: &mut App) {
        app.init_resource::<Cache>()
            .init_resource::<Shelf>()
            .add_systems(Startup, stock_shelf);
    }

    /// **A purchased panel of a room's shell, as it stands in the
    /// world.** Put on the entity `room::rebuild` spawns a module's scene
    /// under, so what a room is clad in can be found.
    #[derive(Component, Clone, Copy, Debug)]
    #[allow(dead_code)]
    pub struct Clad(pub Fabric);

    /// **A purchased piece of a station's furniture, as it stands in
    /// the world**, by the name a manifest spells it by: the
    /// counterpart of [`Clad`] for `fitting/`.
    #[derive(Component, Clone, Debug)]
    #[allow(dead_code)]
    pub struct Fitted(pub String);

    /// **A bought door frame standing in a mated doorway**, with the name
    /// of the node in its scene that is the leaf. Put beside [`Clad`] on
    /// the root of a `fabric/doorway` module whose declaration carries a
    /// `leaf` line, and read by [`open_doors`], which hides that node
    /// once the scene has landed.
    ///
    /// The state is the role's, not the module's: the same file is a
    /// shut door in a `fabric/door` frame and an open one here, and what
    /// differs is exactly this component being on the root.
    #[derive(Component, Clone, Debug)]
    pub struct Open {
        /// The node to hide, by its glTF name.
        pub leaf: String,
        /// Whether the scene has arrived and been looked through once —
        /// so a doorway with no such node is said on stderr once rather
        /// than every frame.
        looked: bool,
    }

    /// Read the index at boot and ask for every scene it names.
    ///
    /// **Every way this can go wrong ends in the whitebox.** No cache
    /// directory, no index, an index that will not parse, an entry
    /// naming a file that is not there: each one leaves the kind
    /// undressed and puts a sentence on stderr. The game is playable
    /// without any of this and always will be — that is the whole point
    /// of cutting the geometry in code — so nothing here is worth a
    /// panic, and nothing here is worth a word on screen either.
    pub fn plugin(app: &mut App) {
        app.init_resource::<Cache>()
            .init_resource::<Dressed>()
            .init_resource::<Dressings>()
            .add_systems(Startup, load_index)
            .add_systems(Update, open_doors.in_set(Phase::View));
    }

    pub(super) fn load_index(
        cache: Res<Cache>,
        assets: Res<AssetServer>,
        mut dressed: ResMut<Dressed>,
        mut declared: ResMut<Dressings>,
    ) {
        let index = cache.0.join("index.toml");
        let Ok(text) = std::fs::read_to_string(&index) else {
            eprintln!(
                "art: no {} — drawing the whitebox. `cargo xtask art resolve` writes one.",
                index.display()
            );
            return;
        };
        let read = match Dressings::read(&text) {
            Ok(read) => read,
            Err(why) => {
                eprintln!(
                    "art: {} does not read ({why}) — drawing the whitebox. It is written \
                     by `cargo xtask art resolve` and rewritten by the next one.",
                    index.display()
                );
                return;
            }
        };
        for stranger in &read.strangers {
            eprintln!(
                "art: {} dresses `{stranger}`, which this build has no body for",
                index.display()
            );
        }
        // The shell's, slot by slot: the table for every room and then
        // each kind's own, each asked directly rather than through the
        // fallback so a kind without a table of its own loads nothing
        // twice.
        for (slot, roles) in read.by_fabric.iter().enumerate() {
            let room = (slot > 0).then(|| ROOM_KINDS[slot - 1]);
            for role in Fabric::ALL {
                let Some(dressing) = &roles[role.index()] else {
                    continue;
                };
                let Some(glb) = &dressing.glb else {
                    eprintln!(
                        "art: `{}` dresses fabric/{} and names no converted file — drawing \
                         the whitebox",
                        dressing.id,
                        role.name()
                    );
                    continue;
                };
                dressed.clad(
                    room,
                    role,
                    assets.load(format!("{glb}#Scene0")),
                    dressing.clone(),
                );
            }
        }
        // The stations' own furniture. One flat list, because a piece
        // is named by a station and not indexed by the sim.
        for (name, dressing) in &read.by_piece {
            let Some(glb) = &dressing.glb else {
                eprintln!(
                    "art: `{}` dresses fitting/{name} and names no converted file —                      drawing the whitebox",
                    dressing.id
                );
                continue;
            };
            dressed.furnish(
                name.clone(),
                assets.load(format!("{glb}#Scene0")),
                dressing.clone(),
            );
        }
        // The numbers, kept where something with no asset server can
        // read them.
        *declared = read;
    }

    /// **Draw every open doorway open**: hide the leaf of each bought
    /// door frame standing in a mated doorway.
    ///
    /// The frame arrives as a scene, frames after its root was spawned,
    /// so this walks the root's descendants rather than acting at spawn
    /// — and re-walks every frame, so a scene that lands late or is
    /// copied in fresh by a hot reload gets its leaf hidden again for
    /// nothing. The walk is a handful of
    /// door roots with a couple of nodes each.
    ///
    /// **A doorway with no such node is said once and drawn as it
    /// came.** The manifest names the leaf and the resolver checks the
    /// line's shape and never opens the mesh, so the first place the
    /// name meets the file is here; a frame whose leaf is misspelled is
    /// a doorway drawn shut, which is the one thing a `leaf` line exists
    /// to prevent, and it is worth a sentence on stderr.
    pub(super) fn open_doors(
        mut doorways: Query<(Entity, &mut Open, &Name)>,
        kin: Query<&Children>,
        mut nodes: Query<(&Name, &mut Visibility)>,
    ) {
        for (root, mut open, what) in &mut doorways {
            let mut landed = false;
            let mut hidden = 0;
            for node in kin.iter_descendants(root) {
                landed = true;
                let Ok((name, mut visibility)) = nodes.get_mut(node) else {
                    continue;
                };
                if name.as_str() != open.leaf {
                    continue;
                }
                hidden += 1;
                if *visibility != Visibility::Hidden {
                    *visibility = Visibility::Hidden;
                }
            }
            if !landed || open.looked {
                continue;
            }
            open.looked = true;
            if hidden == 0 {
                eprintln!(
                    "art: `{what}` is drawn open, and its scene has no node called `{}` to \
                     hide — the doorway keeps its leaf. The manifest's `leaf` line names a \
                     node of the mesh; `cargo xtask art dex` lists what a file is made of.",
                    open.leaf
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A unit cube as a binary glTF**, written here byte by byte.
    ///
    /// There is no purchased mesh in this repository and there never will
    /// be, so the only way to prove that the loading path loads anything
    /// is to write a file it has to accept. A `.glb` is a twelve-byte
    /// header and two chunks — the JSON that describes the scene, and the
    /// buffer the vertex data lives in — and a cube with positions and
    /// indices is the smallest thing that exercises the whole of it:
    /// header, chunk framing, accessors, a buffer view, a mesh, a node
    /// and a scene.
    ///
    /// Byte by byte rather than through a crate for the reason the zip
    /// fixture in `xtask/tests/pipeline.rs` is: a fixture built by the
    /// same library the code under test uses proves that the library
    /// agrees with itself.
    #[cfg(not(feature = "whitebox"))]
    fn unit_cube_glb() -> Vec<u8> {
        cube_glb("\"scenes\":[{\"nodes\":[0]}],\"nodes\":[{\"mesh\":0}],")
    }

    /// The cube above, in whatever scene and node graph is handed in.
    #[cfg(not(feature = "whitebox"))]
    fn cube_glb(scene: &str) -> Vec<u8> {
        // Eight corners of a cube half a unit each way, so the tight box
        // round it is exactly `[-0.5, 0.5]` — the number the index
        // fixture below declares it measured.
        // Twelve triangles, two per face, wound so the outside faces
        // out. The corner index is a bit per axis: 1 is +x, 2 is +y,
        // 4 is +z.
        const FACES: [[u16; 4]; 6] = [
            [0, 2, 3, 1], // -z
            [5, 7, 6, 4], // +z
            [4, 6, 2, 0], // -x
            [1, 3, 7, 5], // +x
            [0, 1, 5, 4], // -y
            [2, 6, 7, 3], // +y
        ];
        let mut bin: Vec<u8> = Vec::new();
        for z in [-0.5_f32, 0.5] {
            for y in [-0.5_f32, 0.5] {
                for x in [-0.5_f32, 0.5] {
                    for value in [x, y, z] {
                        bin.extend_from_slice(&value.to_le_bytes());
                    }
                }
            }
        }
        for [a, b, c, d] in FACES {
            for corner in [a, b, c, a, c, d] {
                bin.extend_from_slice(&corner.to_le_bytes());
            }
        }
        let positions = 8 * 3 * 4;
        let indices = bin.len() - positions;
        let json = format!(
            "{{\"asset\":{{\"version\":\"2.0\"}},\"scene\":0,{scene}\
             \"meshes\":[{{\"primitives\":[{{\"attributes\":{{\"POSITION\":0}},\
             \"indices\":1}}]}}],\
             \"accessors\":[\
             {{\"bufferView\":0,\"componentType\":5126,\"count\":8,\"type\":\"VEC3\",\
             \"min\":[-0.5,-0.5,-0.5],\"max\":[0.5,0.5,0.5]}},\
             {{\"bufferView\":1,\"componentType\":5123,\"count\":36,\"type\":\"SCALAR\"}}],\
             \"bufferViews\":[\
             {{\"buffer\":0,\"byteOffset\":0,\"byteLength\":{positions},\"target\":34962}},\
             {{\"buffer\":0,\"byteOffset\":{positions},\"byteLength\":{indices},\
             \"target\":34963}}],\
             \"buffers\":[{{\"byteLength\":{}}}]}}",
            bin.len()
        );
        // Both chunks are padded to four bytes — JSON with spaces and the
        // buffer with zeros, which is what the specification asks for and
        // what every reader checks.
        let mut json = json.into_bytes();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2_u32.to_le_bytes());
        let total = 12 + 8 + json.len() + 8 + bin.len();
        out.extend_from_slice(&u32::try_from(total).expect("a small fixture").to_le_bytes());
        out.extend_from_slice(&u32::try_from(json.len()).expect("small").to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&json);
        out.extend_from_slice(&u32::try_from(bin.len()).expect("small").to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out
    }

    /// **The smallest app that can read a glTF**, pointed at one cache.
    ///
    /// A task pool for the load to run on, the asset server, the two
    /// asset kinds a mesh becomes, and the loader itself. `finish` is
    /// not optional — `GltfPlugin` only registers its loader there, and
    /// an app that never finishes waits for a loader that was never
    /// installed.
    #[cfg(not(feature = "whitebox"))]
    fn stand(root: &std::path::Path) -> App {
        use bevy::asset::AssetPlugin;
        use bevy::world_serialization::WorldSerializationPlugin;

        let mut app = App::new();
        app.add_plugins((
            bevy::app::TaskPoolPlugin::default(),
            AssetPlugin {
                file_path: root.display().to_string(),
                ..default()
            },
            WorldSerializationPlugin,
            bevy::mesh::MeshPlugin,
            bevy::gltf::GltfPlugin::default(),
        ))
        .insert_resource(super::loading::Cache(root.to_path_buf()));
        plugin(&mut app);
        app.finish();
        app.cleanup();
        app
    }

    /// **A converted mesh in the cache is loaded, and the whitebox is
    /// what happens when it is not.**
    ///
    /// The end of the loading path, proved against a file this test
    /// wrote. What it establishes is exactly three things and no more:
    /// that the feature's Bevy list can decode a binary glTF at all, that
    /// the index this repository's own resolver writes is read back into
    /// a handle for the body it names, and that every way the cache can
    /// be missing or wrong leaves the body undressed instead of bringing
    /// the game down.
    ///
    /// What it does not prove, and cannot: that a real Synty FBX comes
    /// out of Blender looking right. That needs the owner's disk, and
    /// `docs/ART_PIPELINE.md` says which command closes it.
    #[cfg(not(feature = "whitebox"))]
    #[test]
    fn a_converted_mesh_in_the_cache_is_what_a_dressed_body_draws() {
        use bevy::asset::LoadState;
        use bevy::world_serialization::WorldAsset;

        let dir = std::env::temp_dir().join("space-trucking-art-cabin-load");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("glb")).expect("a scratch cache");
        std::fs::write(dir.join("glb/cube.glb"), unit_cube_glb()).expect("a fixture mesh");
        std::fs::write(
            dir.join("index.toml"),
            "[asset.panel]\nglb = \"glb/cube.glb\"\n\
             sha256 = \"0000000000000000000000000000000000000000000000000000000000000000\"\n\
             dresses = \"fabric/wall\"\n\
             measured_mid = [0.0, 0.0, 0.0]\nmeasured_half = [0.5, 0.5, 0.5]\n",
        )
        .expect("a fixture index");

        let mut app = stand(&dir);
        app.update();
        let handle = app
            .world()
            .resource::<Dressed>()
            .scenes()
            .next()
            .expect("the index dresses the wall")
            .clone();

        // Asset loading is asynchronous, so the frames are pumped until
        // the server has an answer either way rather than once.
        let mut state = LoadState::NotLoaded;
        for _ in 0..10_000 {
            app.update();
            state = app
                .world()
                .resource::<AssetServer>()
                .get_load_state(&handle)
                .unwrap_or(LoadState::NotLoaded);
            if matches!(state, LoadState::Loaded | LoadState::Failed(_)) {
                break;
            }
        }
        assert!(
            matches!(state, LoadState::Loaded),
            "the cabin could not load a glTF it wrote itself: {state:?}"
        );
        assert_eq!(
            app.world().resource::<Assets<WorldAsset>>().len(),
            1,
            "the scene the mesh describes did not become an asset"
        );

        // And every way the cache can be absent or wrong leaves the body
        // undressed rather than bringing the game down.
        for (what, root) in [
            ("a cache that is not there", dir.join("nowhere")),
            ("a cache with no index in it", dir.join("glb")),
        ] {
            let mut app = stand(&root);
            app.update();
            assert!(
                app.world().resource::<Dressed>().scenes().next().is_none(),
                "{what} dressed something"
            );
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **A shell binding is read into its role and its room, and the
    /// room's own table wins over the table for every room.** The
    /// fallback is the whole reason a manifest can dress every wall in
    /// one line and then give the furnace its own; a fallback that did
    /// not fall back, or a kind's table that did not win, would each be
    /// a colour quietly wrong in one room.
    #[test]
    fn a_fabric_binding_is_read_by_role_and_by_room() {
        let declared = Dressings::read(
            "[asset.panel]\ndresses = \"fabric/wall\"\nglb = \"glb/a.glb\"\n\
             [asset.panel_hot]\ndresses = \"fabric/wall\"\nroom = \"burner\"\n\
             glb = \"glb/b.glb\"\n\
             [asset.tile]\ndresses = \"fabric/floor\"\nglb = \"glb/c.glb\"\n\
             [asset.odd]\ndresses = \"fabric/wall\"\nroom = \"attic\"\n\
             [asset.odder]\ndresses = \"fabric/gable\"\n\
             [asset.mouth]\ndresses = \"fabric/doorway\"\nglb = \"glb/d.glb\"\n\
             leaf = \"SM_Bld_Wall_Door_01\"\n",
        )
        .expect("the dialect");
        // A leaf is read where it is named and absent where it is not.
        assert_eq!(
            declared
                .of_fabric(RoomKind::Cabin, Fabric::Doorway)
                .and_then(|one| one.leaf.as_deref()),
            Some("SM_Bld_Wall_Door_01")
        );
        assert_eq!(
            declared
                .of_fabric(RoomKind::Cabin, Fabric::Wall)
                .and_then(|one| one.leaf.as_deref()),
            None
        );
        assert_eq!(
            declared
                .of_fabric(RoomKind::Cabin, Fabric::Wall)
                .map(|one| one.id.as_str()),
            Some("panel")
        );
        assert_eq!(
            declared
                .of_fabric(RoomKind::Burner, Fabric::Wall)
                .map(|one| one.id.as_str()),
            Some("panel_hot")
        );
        assert_eq!(
            declared
                .of_fabric(RoomKind::Burner, Fabric::Floor)
                .map(|one| one.id.as_str()),
            Some("tile")
        );
        assert_eq!(
            declared
                .of_fabric(RoomKind::Trade, Fabric::Door)
                .map(|one| one.id.as_str()),
            None
        );
        assert!(declared.any());
        assert_eq!(
            declared.strangers,
            vec!["fabric/wall in room `attic`", "fabric/gable"]
        );
        // Every role and every room round-trips its own spelling.
        for role in Fabric::ALL {
            assert_eq!(fabric_named(role.name()), Some(role));
        }
        for kind in ROOM_KINDS {
            assert_eq!(room_named(&room_snake(kind)), Some(kind), "{kind:?}");
        }
        assert_eq!(room_named("Burner"), None);
    }

    /// **A binding that names nothing is caught, and a binding that
    /// names something is read.** The non-vacuity of the guard above:
    /// the shipped manifest cannot exercise either branch, so a manifest
    /// written here does.
    #[test]
    fn a_binding_naming_no_body_this_game_has_is_a_stranger() {
        let one = |dresses: &str| {
            Dressings::read(&format!(
                "[asset.crate_small]\nsource = \"a.fbx\"\ndresses = \"{dresses}\"\n"
            ))
            .expect("a manifest in the dialect")
        };
        let stranger = one("cargo/crate_of_holding");
        assert_eq!(stranger.strangers, vec!["cargo/crate_of_holding"]);
        assert!(!stranger.any());

        // Cargo is drawn by its props now (`crate::wares`): a binding to
        // a real kind is a stranger too.
        let cargo = one("cargo/suspicious_crate");
        assert_eq!(cargo.strangers, vec!["cargo/suspicious_crate"]);
        assert!(!cargo.any());

        // A real namespace and an object no station declares. `beacon`
        // is short a station: every piece is spelled `<host>_<piece>`,
        // so a bare object name can never be one and this is also the
        // shape a build older than the station that named it reads.
        assert_eq!(one("fitting/beacon").strangers, vec!["fitting/beacon"]);

        // A namespace nothing here has ever had, which a build older
        // than a namespace still has to survive reading.
        assert_eq!(one("rigging/mast").strangers, vec!["rigging/mast"]);
        // And the shell's namespace, which this build does have.
        let clad = one("fabric/wall");
        assert!(clad.strangers.is_empty(), "{:?}", clad.strangers);
        assert!(clad.any());
    }

    /// **A package's art is found beside its executable**, and only a
    /// package's: an `assets/` with no index in it is somebody's
    /// unrelated folder, and a build under `target/` has none at all.
    #[cfg(not(feature = "whitebox"))]
    #[test]
    fn a_package_finds_its_art_beside_the_executable() {
        use super::loading::shipped_beside;

        let dir = std::env::temp_dir().join("space-trucking-art-package");
        let _ = std::fs::remove_dir_all(&dir);
        let exe = dir.join("space-trucking.exe");
        std::fs::create_dir_all(dir.join("assets")).expect("a scratch package");
        assert_eq!(shipped_beside(&exe), None, "no index, no package");
        std::fs::write(dir.join("assets").join("index.toml"), "").expect("an index");
        assert_eq!(shipped_beside(&exe), Some(dir.join("assets")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
