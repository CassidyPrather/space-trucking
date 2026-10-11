//! The manifest: what the repository is allowed to know about art it is
//! not allowed to carry.
//!
//! Synty's licence lets their meshes ship inside a built game and forbids
//! redistributing them as source, so the payload cannot live here — not
//! in git, not in LFS on a public remote. What can live here is a
//! *reference*: a stable id somebody types in code, the pack it came out
//! of, the path inside that pack, the hash of the bytes that path held
//! when the line was written, and the handful of numbers that say how the
//! mesh sits in the box the game's own description claims for it.
//!
//! ## The dialect
//!
//! The file is a strict subset of TOML: `# comments`, `[table.id]`
//! headers, and `key = value` where a value is a quoted string or an
//! array of exactly three numbers. Real TOML is a much larger language
//! and none of the rest of it is wanted here, so anything outside the
//! subset is an error naming the line rather than a silently-ignored key.
//! Staying a subset is what buys the comments: the file is a manifest
//! people edit by hand, editors already highlight it, and a bespoke
//! format would have neither property.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// A complaint about a specific line of a specific file.
pub struct Complaint {
    pub file: PathBuf,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Complaint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file.display(), self.line, self.message)
    }
}

/// `Debug` says the same thing `Display` does, so a guard that unwraps a
/// complaint prints the sentence a person would have been shown rather
/// than the struct behind it.
impl fmt::Debug for Complaint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// One `key = value` in one `[table.id]`, with the line it was read from
/// so every later complaint can point at it.
pub struct Entry {
    table: String,
    id: String,
    /// The line the `[table.id]` header is on, which is what a complaint
    /// about the table as a whole should point at.
    header: usize,
    key: String,
    value: Value,
    line: usize,
}

pub enum Value {
    Str(String),
    Triple([f32; 3]),
    /// One number on its own. The manifest asks for this nowhere — its
    /// values are paths, ids and per-axis triples — and it is in the
    /// dialect for the file next door: `art/dex/*.toml` counts triangles
    /// and meshes, and a count written `[412, 412, 412]` to fit a shape
    /// that was never about counts is a worse file than one number.
    ///
    /// Adding it loosens nothing here. Every key in a manifest table asks
    /// for a specific kind, so `scale = 2.0` is still the same refusal it
    /// always was, now naming a number instead of naming nothing — see
    /// the guard at the bottom of this file.
    Number(f64),
    /// Rows of numbers, `[[0.1, 0.2, 0.3, 0.4], [...]]` on one line: an
    /// asset's `unletter` rectangles, and nothing else asks for it.
    Rows(Vec<Vec<f32>>),
    /// Quoted strings in brackets, `["a", "b"]`: an asset's `drop` nodes.
    Words(Vec<String>),
}

impl Value {
    const fn kind(&self) -> &'static str {
        match self {
            Self::Str(_) => "a string",
            Self::Triple(_) => "three numbers",
            Self::Number(_) => "one number",
            Self::Rows(_) => "rows of numbers",
            Self::Words(_) => "a list of strings",
        }
    }
}

/// **One rectangle of an atlas whose lettering a mesh is not to show**
/// (`unletter` in an asset's table). Every face whose texture coordinates
/// all lie inside `rect` — `[u0, v0, u1, v1]`, fractions of the picture
/// with `v` counted down from its top edge, as the PNG is read — has
/// every one of those coordinates moved to `to`, a point of plain colour,
/// so the face keeps its shape and wears one swatch. With no `to` the
/// faces are deleted instead, for lettering that is a decal plane of its
/// own. With `frame` instead of `to`, the rectangle's faces are moved
/// into that rectangle, stretched to fit: a picture with a word along
/// one edge (a slot machine's reels under their banner) keeps the
/// picture and loses the word.
///
/// `on` (the asset's `unletter_on`, one per row) names the picture the
/// row is about, by file name without its extension, or the object:
/// only faces of a material painted with it (or of that object) are
/// touched, for a mesh with two pictures whose words and swatches share
/// the same corner of the square.
#[derive(Clone, Debug, PartialEq)]
pub struct Unletter {
    pub rect: [f32; 4],
    pub to: Option<[f32; 2]>,
    pub frame: Option<[f32; 4]>,
    pub on: Option<String>,
}

/// A pack as downloaded: the directory the owner unzipped it into, and
/// enough English to put in the error when it is not there.
pub struct Pack {
    pub id: String,
    /// What the store calls it, verbatim, so the error names the thing to
    /// click on.
    pub title: String,
    /// The directory under `$SYNTY_STORE` holding it. This is the owner's
    /// own choice, not a guess at Synty's zip naming — the line IS the
    /// contract, so nothing here has to predict what a download unzips to.
    pub dir: String,
    /// Which download of that pack, in the store's own words.
    pub download: String,
    pub line: usize,
}

/// One referenced asset.
pub struct Asset {
    /// The stable id. Code names this, not a path, so re-cutting a mesh
    /// out of a different pack is a manifest edit and not a code edit.
    pub id: String,
    pub pack: String,
    /// Where it lives in the pack's Source Files download, relative to the
    /// pack directory, written with `/` on every platform.
    pub source: String,
    /// Where the same asset lives inside the pack's `.unitypackage`, as
    /// the project-relative path Unity stores (`Assets/...`). Only needed
    /// for a pack whose Source Files download does not carry it.
    pub unity: Option<String>,
    /// A texture to stage beside the mesh before conversion. Synty packs
    /// paint a whole pack from one shared atlas and the FBX names it by a
    /// relative path that only resolves inside the original tree, so a
    /// mesh copied somewhere else converts untextured unless the atlas is
    /// carried along with it.
    pub texture: Option<String>,
    /// **The emissive atlas, where the mesh is meant to glow.**
    ///
    /// The same shape of declaration as `texture` and for the same
    /// reason: Synty assign emission in Unity, so an FBX that glows in
    /// the pack's own screenshots names nothing about it here. A pack
    /// ships this as a second image beside the colour atlas, laid out on
    /// the same swatch grid — black everywhere the mesh is not lit, and
    /// the lamp's own colour where it is — so declaring it lights
    /// exactly the faces Synty meant to light and nothing else.
    ///
    /// Optional and rare: most props do not glow, and a mesh with no
    /// line here converts exactly as it did before this key existed.
    pub emissive: Option<String>,
    /// The digest the line was written against. Empty means "not recorded
    /// yet"; see [`Asset::NO_DIGEST_YET`].
    pub sha256: String,
    /// **What body of the game this mesh stands in for**, as
    /// `<namespace>/<name>` — `cargo/brine_pearls` today. Absent means
    /// the asset is resolved and indexed and nothing draws it yet, which
    /// is a perfectly good state for a line somebody is still measuring.
    ///
    /// The namespace is here from the first line for the reason the
    /// overrides were: cargo is not the only thing in this game with a
    /// description a mesh could be swapped into, and a flat name would
    /// have to be re-spelled everywhere the day a station fitting gets
    /// one. See [`binding_trouble`] for which namespaces exist.
    pub dresses: Option<String>,
    /// **Which room kind this dressing is for**, and only for a `fabric/`
    /// binding: `room = "burner"` says this wall panel is the furnace's,
    /// and a table with no `room` line dresses every room that has no
    /// line of its own. A pack recolours a module by swapping the atlas
    /// it is painted from, so two tables naming one mesh and two
    /// `texture` lines is how a room gets its own colour — and this key
    /// is what tells them apart. Checked for shape here; which kinds the
    /// game has is the cabin's own guard, like a `dresses` name.
    pub room: Option<String>,
    /// **Which node of the mesh is a door's leaf**, and only for a
    /// `fabric/` binding. A kit's door frame ships its leaf as a child
    /// object of the frame, sitting shut over a real opening, so the
    /// same file is a shut door with the leaf drawn and an open doorway
    /// with it hidden — and this line is how the game knows which node
    /// to hide. Checked for shape here, like `room`; which roles draw a
    /// leaf open is the cabin's own question.
    pub leaf: Option<String>,
    /// **Which node of the mesh is a lamp's glass**, and only for a
    /// `cargo/` binding. A bought fitting's shade is a node of its own
    /// in the packs that model one, and naming it is what lets the
    /// cabin draw that node see-through, so the lit body inside it
    /// reads. Whether the node is IN the mesh is, like a leaf, the
    /// cabin's own question.
    pub glass: Option<String>,
    /// **Lettering the conversion takes off the mesh**: the house rule is
    /// that nothing legible is drawn, and a Synty prop's decals are faces
    /// UV-mapped onto words in the shared atlas. See [`Unletter`].
    pub unletter: Vec<Unletter>,
    /// **Nodes the conversion leaves out**, by the name the converted file
    /// gives them: a pane of glass the converted material draws as an
    /// opaque slice of the atlas, words and all.
    pub drop: Vec<String>,
    /// **How hard the mesh's lit faces burn** (`glow`): the conversion
    /// turns the emission of every material wired to an emissive image
    /// up to this, where the pack's own atlas at strength one reads as
    /// paint. For a neon off a pack with no Unity material to say so
    /// (Nightclubs); a Casino neon's is read off its material.
    pub glow: Option<f32>,
    /// Multiplied onto the size the game's own description asks for.
    pub scale: [f32; 3],
    /// Shifted, in the description's frame, after scaling.
    pub offset: [f32; 3],
    /// Degrees about x, y, z.
    pub rotation: [f32; 3],
    /// **What fraction of its drawing frame the imported body actually
    /// fills**, per axis — the same number, meaning the same thing, as
    /// `poi::Shape::fill` in the cabin. A description claims a box; a
    /// purchased mesh occupies some unknown part of it, and until that
    /// part is written down every rule that measures a body is measuring
    /// the frame instead. Five stations paid for learning that with the
    /// whitebox torus.
    ///
    /// **It is a promise, and [`fill_trouble`] is where it is kept.** The
    /// cabin's gauntlet sweeps it out of the manifest in continuous
    /// integration, on a machine with no art on it; the converter
    /// measures the mesh here, where there is one. Both readings are in
    /// the box's own axes, before `rotation` turns anything.
    pub fill: [f32; 3],
    /// The file the table is in: `art/manifest.toml` or one of the
    /// fragments beside it in `art/manifest.d/`. Every complaint about the
    /// asset points here, because a line number in the wrong file is a
    /// line number that sends somebody to the wrong table.
    pub file: PathBuf,
    pub line: usize,
}

impl Asset {
    /// What an unrecorded `sha256` looks like, so the resolver can offer
    /// to fill it in instead of refusing. A manifest line is written
    /// before its pack is on the machine as often as after.
    pub const NO_DIGEST_YET: &'static str = "";

    /// **The fixups this asset asks the conversion for, as the JSON the
    /// converter is handed** (`$ART_FIXUPS`), or `None` for the common
    /// asset that asks for none. The same text is folded into the name of
    /// the converted file, so an edit to a rectangle converts again.
    ///
    /// `glow` is what the pack's own material says a neon burns at
    /// ([`crate::unity::Dressing::glow`]); the manifest's `glow` line
    /// overrules it.
    pub fn fixups(&self, glow: Option<f32>) -> Option<String> {
        let glow = self.glow.or(glow);
        if self.unletter.is_empty() && self.drop.is_empty() && glow.is_none() {
            return None;
        }
        // Through the shortest spelling of the f32, so 0.3 is written 0.3.
        let number =
            |value: f32| crate::json::Json::Number(value.to_string().parse().unwrap_or(0.0));
        let rows = self
            .unletter
            .iter()
            .map(|row| {
                crate::json::Json::List(
                    row.rect
                        .iter()
                        .chain(row.to.iter().flatten())
                        .chain(row.frame.iter().flatten())
                        .copied()
                        .map(number)
                        .collect(),
                )
            })
            .collect();
        let drop = self
            .drop
            .iter()
            .cloned()
            .map(crate::json::Json::Text)
            .collect();
        let mut fields = vec![
            ("unletter".to_owned(), crate::json::Json::List(rows)),
            ("drop".to_owned(), crate::json::Json::List(drop)),
        ];
        if self.unletter.iter().any(|row| row.on.is_some()) {
            let on = self
                .unletter
                .iter()
                .map(|row| crate::json::Json::Text(row.on.clone().unwrap_or_default()))
                .collect();
            fields.push(("unletter_on".to_owned(), crate::json::Json::List(on)));
        }
        // Only when asked for, so the fixups every other asset was
        // converted under are the same text still.
        if let Some(glow) = glow {
            fields.push(("glow".to_owned(), number(glow)));
        }
        Some(crate::json::Json::Map(fields).write())
    }
}

/// **A colourway: one pack atlas painted over another, on meshes that
/// are already converted.**
///
/// A Synty pack UVs every mesh into one shared swatch atlas and ships
/// that atlas again in other colours (`PolygonSciFiHorror_01_A` → `_02_B`,
/// `PolygonFarm_Texture_01_A` → `_03_C`). Same mesh, same UVs, another
/// picture: so a colourway is not a second mesh and not a second
/// conversion. It is two images — the atlas the converted files already
/// point at (`from`) and the one to point at instead (`to`) — and the
/// cabin swaps one for the other on the materials of whichever prop is
/// placed wearing it (`Prop::skin`). The mesh data is read once, however
/// many colourways it is drawn in, and a colourway costs one texture for
/// the whole pack.
///
/// `emissive_from` and `emissive_to` are the same pair for a pack that
/// ships its emission atlases per colourway too, and go together.
pub struct Skin {
    pub id: String,
    pub pack: String,
    /// The atlas the converted files point at, inside the pack.
    pub from: String,
    /// The atlas to point at instead, inside the same pack.
    pub to: String,
    pub emissive_from: Option<String>,
    pub emissive_to: Option<String>,
    pub file: PathBuf,
    pub line: usize,
}

pub struct Manifest {
    pub path: PathBuf,
    pub packs: BTreeMap<String, Pack>,
    pub assets: BTreeMap<String, Asset>,
    /// The colourways, by id — a namespace of their own, since code names
    /// a skin and an asset in different places (`Prop::skin`, `Prop::new`).
    pub skins: BTreeMap<String, Skin>,
}

/// **Where a manifest's fragments live**: `manifest.d/` beside it.
///
/// One file was one place for every agent placing props to collide in.
/// A fragment is the same dialect holding `[asset.*]` tables only, the
/// ids share one namespace with the main file's, and the packs stay in
/// the main file, because a pack is declared once and named by many.
pub fn fragments_dir(main: &Path) -> PathBuf {
    main.parent()
        .unwrap_or_else(|| Path::new("."))
        .join("manifest.d")
}

fn read_text(path: &Path) -> Result<String, Complaint> {
    std::fs::read_to_string(path).map_err(|err| Complaint {
        file: path.to_path_buf(),
        line: 0,
        message: format!("cannot be read ({err})"),
    })
}

impl Manifest {
    /// The main file and every `*.toml` in [`fragments_dir`], in name
    /// order so two machines read them alike.
    pub fn read(path: &Path) -> Result<Self, Complaint> {
        let text = read_text(path)?;
        let mut fragments = Vec::new();
        let mut names: Vec<PathBuf> = std::fs::read_dir(fragments_dir(path))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|one| one.extension().is_some_and(|ext| ext == "toml"))
            .collect();
        names.sort();
        for name in names {
            let text = read_text(&name)?;
            fragments.push((name, text));
        }
        Self::parse_with(path, &text, &fragments)
    }

    #[cfg(test)]
    pub fn parse(path: &Path, text: &str) -> Result<Self, Complaint> {
        Self::parse_with(path, text, &[])
    }

    /// The main file, then each fragment. A fragment may hold assets and
    /// skins and nothing else, and an id already taken — in the main file or in an
    /// earlier fragment — is refused naming both places.
    pub fn parse_with(
        path: &Path,
        text: &str,
        fragments: &[(PathBuf, String)],
    ) -> Result<Self, Complaint> {
        let mut grouped = group(path, scan(path, text)?, &["pack", "asset", "skin"])?;
        let mut manifest = Self {
            path: path.to_path_buf(),
            packs: BTreeMap::new(),
            assets: BTreeMap::new(),
            skins: BTreeMap::new(),
        };
        manifest.read_packs(path, grouped.remove("pack").unwrap_or_default())?;
        manifest.read_assets(path, grouped.remove("asset").unwrap_or_default())?;
        manifest.read_skins(path, grouped.remove("skin").unwrap_or_default())?;
        for (file, text) in fragments {
            let entries = scan(file, text)?;
            if let Some(pack) = entries.iter().find(|entry| entry.table == "pack") {
                return Err(Complaint {
                    file: file.clone(),
                    line: pack.header,
                    message: format!(
                        "`[pack.{}]` is in a fragment, and packs are declared once, in {},                          so that every fragment names the same pack by the same id",
                        pack.id,
                        path.display()
                    ),
                });
            }
            let mut grouped = group(file, entries, &["asset", "skin"])?;
            manifest.read_assets(file, grouped.remove("asset").unwrap_or_default())?;
            manifest.read_skins(file, grouped.remove("skin").unwrap_or_default())?;
        }
        Ok(manifest)
    }

    fn read_packs(&mut self, path: &Path, packs: BTreeMap<String, Draft>) -> Result<(), Complaint> {
        for (id, mut draft) in packs {
            let title = draft.take_str("title", "pack", &id, path)?;
            let dir = draft.take_str("dir", "pack", &id, path)?;
            let download = draft
                .take_optional_str("download", "pack", &id, path)?
                .unwrap_or_else(|| title.clone());
            draft.refuse_leftovers("pack", &id, path)?;
            self.packs.insert(
                id.clone(),
                Pack {
                    id,
                    title,
                    dir,
                    download,
                    line: draft.line,
                },
            );
        }
        Ok(())
    }

    #[allow(clippy::too_many_lines)] // one line per key, and a table has this many keys
    fn read_assets(
        &mut self,
        path: &Path,
        assets: BTreeMap<String, Draft>,
    ) -> Result<(), Complaint> {
        let complain = |line: usize, message: String| Complaint {
            file: path.to_path_buf(),
            line,
            message,
        };
        for (id, mut draft) in assets {
            if let Some(held) = self.assets.get(&id) {
                return Err(complain(
                    draft.line,
                    format!(
                        "`[asset.{id}]` is already declared at {}:{}; an id is what code                          names, so it means one mesh across the manifest and all its fragments",
                        held.file.display(),
                        held.line
                    ),
                ));
            }
            let pack = draft.take_str("pack", "asset", &id, path)?;
            let source = draft.take_str("source", "asset", &id, path)?;
            let unity = draft.take_optional_str("unity", "asset", &id, path)?;
            let texture = draft.take_optional_str("texture", "asset", &id, path)?;
            let emissive = draft.take_optional_str("emissive", "asset", &id, path)?;
            let sha256 = draft
                .take_optional_str("sha256", "asset", &id, path)?
                .unwrap_or_default();
            let dresses = draft.take_optional_str("dresses", "asset", &id, path)?;
            let room = draft.take_optional_str("room", "asset", &id, path)?;
            let leaf = draft.take_optional_str("leaf", "asset", &id, path)?;
            let glass = draft.take_optional_str("glass", "asset", &id, path)?;
            let scale = draft.take_triple("scale", "asset", &id, path, [1.0; 3])?;
            let offset = draft.take_triple("offset", "asset", &id, path, [0.0; 3])?;
            let rotation = draft.take_triple("rotation", "asset", &id, path, [0.0; 3])?;
            let fill = draft.take_triple("fill", "asset", &id, path, [1.0; 3])?;
            let mut unletter = draft.take_unletter(&id, path)?;
            let on = draft.take_words("unletter_on", "asset", &id, path)?;
            if !on.is_empty() {
                if on.len() != unletter.len() {
                    return Err(complain(
                        draft.line,
                        format!(
                            "`unletter_on` in `[asset.{id}]` names {} pictures for {} \
                             `unletter` rows; it is one per row, `\"\"` for a row that \
                             applies to every picture",
                            on.len(),
                            unletter.len()
                        ),
                    ));
                }
                for (row, picture) in unletter.iter_mut().zip(on) {
                    row.on = (!picture.is_empty()).then_some(picture);
                }
            }
            let drop = draft.take_words("drop", "asset", &id, path)?;
            let glow = draft.take_optional_glow(&id, path)?;
            draft.refuse_leftovers("asset", &id, path)?;
            let line = draft.line;
            if !self.packs.contains_key(&pack) {
                return Err(complain(
                    line,
                    format!(
                        "`{id}` comes out of pack `{pack}`, and no `[pack.{pack}]` says where \
                         that is or what to call it when it is missing"
                    ),
                ));
            }
            if let Some(reason) = declared_files_trouble(
                &id,
                &source,
                unity.as_deref(),
                texture.as_deref(),
                emissive.as_deref(),
            ) {
                return Err(complain(line, reason));
            }
            check_binding(
                path,
                line,
                dresses.as_deref(),
                room.as_deref(),
                leaf.as_deref(),
                glass.as_deref(),
            )?;
            if !sha256.is_empty() && !is_digest(&sha256) {
                return Err(complain(
                    line,
                    format!(
                        "`sha256` is `{sha256}`, which is not 64 hex digits; leave it empty \
                         and `cargo xtask art hash {id}` will write one"
                    ),
                ));
            }
            for (name, triple) in [("scale", scale), ("fill", fill)] {
                if let Some(bad) = triple.iter().position(|v| !v.is_finite() || *v <= 0.0) {
                    return Err(complain(
                        line,
                        format!(
                            "`{name}` is {triple:?}, and component {bad} is not a positive \
                             number; a body with no extent on an axis cannot be measured on it"
                        ),
                    ));
                }
            }
            if let Some(bad) = fill.iter().position(|v| *v > 1.0) {
                return Err(complain(
                    line,
                    format!(
                        "`fill` is {fill:?}, and component {bad} is over 1.0; fill is the \
                         fraction of its own frame the mesh occupies, so a mesh that \
                         outgrows its frame wants a bigger frame, not a fill over one"
                    ),
                ));
            }
            self.assets.insert(
                id.clone(),
                Asset {
                    id,
                    pack,
                    source,
                    unity,
                    texture,
                    emissive,
                    sha256,
                    dresses,
                    room,
                    leaf,
                    glass,
                    unletter,
                    drop,
                    glow,
                    scale,
                    offset,
                    rotation,
                    fill,
                    file: path.to_path_buf(),
                    line,
                },
            );
        }
        Ok(())
    }

    /// The `[skin.*]` tables: a pack that exists, two images in it, and
    /// an emissive pair that is a pair. Whether the images are really
    /// there is the resolver's question, asked where the packs are.
    fn read_skins(&mut self, path: &Path, skins: BTreeMap<String, Draft>) -> Result<(), Complaint> {
        for (id, mut draft) in skins {
            let line = draft.line;
            let complain = |message: String| Complaint {
                file: path.to_path_buf(),
                line,
                message,
            };
            if let Some(held) = self.skins.get(&id) {
                return Err(complain(format!(
                    "`[skin.{id}]` is already declared at {}:{}",
                    held.file.display(),
                    held.line
                )));
            }
            let pack = draft.take_str("pack", "skin", &id, path)?;
            let from = draft.take_str("from", "skin", &id, path)?;
            let to = draft.take_str("to", "skin", &id, path)?;
            let emissive_from = draft.take_optional_str("emissive_from", "skin", &id, path)?;
            let emissive_to = draft.take_optional_str("emissive_to", "skin", &id, path)?;
            draft.refuse_leftovers("skin", &id, path)?;
            if !self.packs.contains_key(&pack) {
                return Err(complain(format!(
                    "skin `{id}` comes out of pack `{pack}`, and no `[pack.{pack}]` says \
                     where that is"
                )));
            }
            if let Some(reason) =
                skin_trouble(&from, &to, emissive_from.as_deref(), emissive_to.as_deref())
            {
                return Err(complain(format!("skin `{id}`: {reason}")));
            }
            self.skins.insert(
                id.clone(),
                Skin {
                    id,
                    pack,
                    from,
                    to,
                    emissive_from,
                    emissive_to,
                    file: path.to_path_buf(),
                    line,
                },
            );
        }
        Ok(())
    }

    pub fn pack_of(&self, asset: &Asset) -> &Pack {
        &self.packs[&asset.pack]
    }
}

/// Fields collected under one `[table.id]` before they are checked
/// against what that table is allowed to hold.
pub struct Draft {
    line: usize,
    fields: BTreeMap<String, (Value, usize)>,
}

impl Draft {
    pub fn take_optional_str(
        &mut self,
        key: &str,
        table: &str,
        id: &str,
        path: &Path,
    ) -> Result<Option<String>, Complaint> {
        match self.fields.remove(key) {
            None => Ok(None),
            Some((Value::Str(value), _)) => Ok(Some(value)),
            Some((other, line)) => Err(Complaint {
                file: path.to_path_buf(),
                line,
                message: format!(
                    "`{key}` in `[{table}.{id}]` is {}, and it has to be a quoted string",
                    other.kind()
                ),
            }),
        }
    }

    pub fn take_str(
        &mut self,
        key: &str,
        table: &str,
        id: &str,
        path: &Path,
    ) -> Result<String, Complaint> {
        self.take_optional_str(key, table, id, path)?
            .ok_or_else(|| Complaint {
                file: path.to_path_buf(),
                line: self.line,
                message: format!("`[{table}.{id}]` says no `{key}`, and it has to"),
            })
    }

    pub fn take_triple(
        &mut self,
        key: &str,
        table: &str,
        id: &str,
        path: &Path,
        fallback: [f32; 3],
    ) -> Result<[f32; 3], Complaint> {
        Ok(self
            .take_optional_triple(key, table, id, path)?
            .unwrap_or(fallback))
    }

    pub fn take_optional_triple(
        &mut self,
        key: &str,
        table: &str,
        id: &str,
        path: &Path,
    ) -> Result<Option<[f32; 3]>, Complaint> {
        match self.fields.remove(key) {
            None => Ok(None),
            Some((Value::Triple(value), _)) => Ok(Some(value)),
            Some((other, line)) => Err(Complaint {
                file: path.to_path_buf(),
                line,
                message: format!(
                    "`{key}` in `[{table}.{id}]` is {}, and it has to be three numbers \
                     like `[1.0, 1.0, 1.0]`",
                    other.kind()
                ),
            }),
        }
    }

    /// One whole number, for the counts the dex carries. Read as a count
    /// rather than as a number because every number in that file is one —
    /// triangles, meshes, materials — and `412.5 triangles` is a file
    /// somebody has edited into meaninglessness rather than a value to
    /// round.
    pub fn take_optional_count(
        &mut self,
        key: &str,
        table: &str,
        id: &str,
        path: &Path,
    ) -> Result<Option<u64>, Complaint> {
        let complain = |line, message| Complaint {
            file: path.to_path_buf(),
            line,
            message,
        };
        match self.fields.remove(key) {
            None => Ok(None),
            Some((Value::Number(value), line)) => {
                if value < 0.0 || value.fract() != 0.0 || value > 2f64.powi(53) {
                    return Err(complain(
                        line,
                        format!(
                            "`{key}` in `[{table}.{id}]` is {value}, and it counts things, \
                             so it has to be a whole number that is not negative"
                        ),
                    ));
                }
                #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                Ok(Some(value as u64))
            }
            Some((other, line)) => Err(complain(
                line,
                format!(
                    "`{key}` in `[{table}.{id}]` is {}, and it has to be one whole number",
                    other.kind()
                ),
            )),
        }
    }

    /// **`unletter`**: rows of four numbers (a rectangle whose faces are
    /// deleted) or six (a rectangle, and the point its faces are moved
    /// to), every number a fraction of the picture. See [`Unletter`].
    pub fn take_unletter(&mut self, id: &str, path: &Path) -> Result<Vec<Unletter>, Complaint> {
        let Some((value, line)) = self.fields.remove("unletter") else {
            return Ok(Vec::new());
        };
        let complain = |message: String| Complaint {
            file: path.to_path_buf(),
            line,
            message,
        };
        let Value::Rows(rows) = value else {
            return Err(complain(format!(
                "`unletter` in `[asset.{id}]` is {}, and it has to be rows of numbers like \
                 `[[u0, v0, u1, v1, u, v]]`",
                value.kind()
            )));
        };
        let mut out = Vec::new();
        for row in rows {
            let fraction = |value: &f32| value.is_finite() && (0.0..=1.0).contains(value);
            if !matches!(row.len(), 4 | 6 | 8) || !row.iter().all(fraction) {
                return Err(complain(format!(
                    "`unletter` in `[asset.{id}]` has the row {row:?}; each row is a rectangle \
                     `u0, v0, u1, v1` and, to move its faces rather than delete them, the point \
                     `u, v` to move them to, or a second rectangle to stretch them into — \
                     four, six or eight numbers, each a fraction of the picture from 0 to 1"
                )));
            }
            let empty = |at: usize| row[at] >= row[at + 2] || row[at + 1] >= row[at + 3];
            if empty(0) || (row.len() == 8 && empty(4)) {
                return Err(complain(format!(
                    "`unletter` in `[asset.{id}]` has the row {row:?}, with a rectangle that \
                     is empty: `u0` has to be under `u1` and `v0` under `v1`"
                )));
            }
            out.push(Unletter {
                rect: [row[0], row[1], row[2], row[3]],
                to: (row.len() == 6).then(|| [row[4], row[5]]),
                frame: (row.len() == 8).then(|| [row[4], row[5], row[6], row[7]]),
                on: None,
            });
        }
        Ok(out)
    }

    /// **`glow`**: one number, how hard a mesh's lit faces burn — over
    /// nought, and no brighter than a sun.
    pub fn take_optional_glow(&mut self, id: &str, path: &Path) -> Result<Option<f32>, Complaint> {
        match self.fields.remove("glow") {
            None => Ok(None),
            #[allow(clippy::cast_possible_truncation)]
            Some((Value::Number(value), _))
                if value.is_finite() && value > 0.0 && value <= 50.0 =>
            {
                Ok(Some(value as f32))
            }
            Some((other, line)) => Err(Complaint {
                file: path.to_path_buf(),
                line,
                message: format!(
                    "`glow` in `[asset.{id}]` is {}, and it has to be one number over 0 and \
                     at most 50, like `glow = 4.0`",
                    match other {
                        Value::Number(value) => value.to_string(),
                        other => other.kind().to_owned(),
                    }
                ),
            }),
        }
    }

    /// A list of quoted strings, or none.
    pub fn take_words(
        &mut self,
        key: &str,
        table: &str,
        id: &str,
        path: &Path,
    ) -> Result<Vec<String>, Complaint> {
        match self.fields.remove(key) {
            None => Ok(Vec::new()),
            Some((Value::Words(words), _)) => Ok(words),
            Some((Value::Str(word), _)) => Ok(vec![word]),
            Some((other, line)) => Err(Complaint {
                file: path.to_path_buf(),
                line,
                message: format!(
                    "`{key}` in `[{table}.{id}]` is {}, and it has to be quoted strings \
                     like `[\"a\", \"b\"]`",
                    other.kind()
                ),
            }),
        }
    }

    /// A key nobody asked for is a typo, and a silently ignored typo in a
    /// manifest is a scale override that never applied.
    pub fn refuse_leftovers(&self, table: &str, id: &str, path: &Path) -> Result<(), Complaint> {
        if let Some((key, (_, line))) = self.fields.iter().next() {
            return Err(Complaint {
                file: path.to_path_buf(),
                line: *line,
                message: format!("`[{table}.{id}]` has no key called `{key}`"),
            });
        }
        Ok(())
    }
}

/// Why a path in the manifest cannot be used, or `None` if it can.
fn unusable_path(value: &str) -> Option<String> {
    if value.is_empty() {
        return Some("is empty".to_owned());
    }
    if value.contains('\\') {
        return Some(format!(
            "is `{value}`, and paths here are written with `/` on every platform \
             so one manifest works on all three"
        ));
    }
    if value.starts_with('/') || value.split('/').any(|part| part == ".." || part == ".") {
        return Some(format!(
            "is `{value}`, and it has to be a plain relative path inside the pack"
        ));
    }
    None
}

/// **Which namespaces a `dresses` line may name.** Three today, and the
/// list is here rather than the check being "anything with a slash in
/// it", because this file's whole personality is that a typo is a
/// refusal: `carg/brine_pearls` is a binding that would silently never
/// apply, and a mesh that never applies looks exactly like a mesh that
/// converted wrong.
///
/// `fabric` is the room's own shell — its walls, deck, deckhead and the
/// hardware in its openings — and a `fabric/` binding may carry a `room`
/// line beside it ([`room_trouble`]), because the shell is the one thing
/// every room has and the one thing a room's colour is read off.
///
/// `fitting` is a station's own furniture, described the same way cargo
/// is (`poi::Fitting`). Its name is the station's spelling and then the
/// object's — `fitting/guild_shopfront` — because a binding is
/// `<namespace>/<name>` with no third part to put the station in, and
/// fifteen stations would otherwise race for the word `counter`. What
/// makes an object is `poi::Fitting::part_of`: a bought module stands in
/// for a whole GROUP of fittings, because a station's shopfront is five
/// bars and a rail and nobody sells a bar.
const NAMESPACES: [&str; 3] = ["cargo", "fabric", "fitting"];

/// The namespace whose bindings a `room` line may qualify.
const ROOMED: &str = "fabric";

/// The namespace whose bindings a `glass` line may name a node of: the
/// lamps are cargo.
const CARGO: &str = "cargo";

/// A `dresses` line and the `room`, `leaf` and `glass` lines beside it,
/// refused together where any cannot be used: the binding's shape first,
/// then each of the others against the binding.
fn check_binding(
    path: &Path,
    line: usize,
    dresses: Option<&str>,
    room: Option<&str>,
    leaf: Option<&str>,
    glass: Option<&str>,
) -> Result<(), Complaint> {
    let complain = |message: String| Complaint {
        file: path.to_path_buf(),
        line,
        message,
    };
    if let Some(binding) = dresses
        && let Some(reason) = binding_trouble(binding)
    {
        return Err(complain(format!("`dresses` {reason}")));
    }
    if let Some(room) = room
        && let Some(reason) = room_trouble(dresses, room)
    {
        return Err(complain(format!("`room` {reason}")));
    }
    if let Some(leaf) = leaf
        && let Some(reason) = leaf_trouble(dresses, leaf)
    {
        return Err(complain(format!("`leaf` {reason}")));
    }
    if let Some(glass) = glass
        && let Some(reason) = glass_trouble(dresses, glass)
    {
        return Err(complain(format!("`glass` {reason}")));
    }
    Ok(())
}

/// Why a `glass` line cannot be used, or `None` if it can.
///
/// [`leaf_trouble`]'s twin on the other side of the namespace line: a
/// lamp is cargo, so a `glass` line beside a fabric or fitting binding,
/// or beside no binding, could never apply. Whether the node is in the
/// mesh is the cabin's question, answered on stderr the way a missing
/// leaf is.
fn glass_trouble(dresses: Option<&str>, glass: &str) -> Option<String> {
    match dresses.and_then(|binding| binding.split_once('/')) {
        Some((namespace, _)) if namespace == CARGO => {}
        Some((namespace, _)) => {
            return Some(format!(
                "is `{glass}`, and a `glass` line goes with a `{CARGO}/` binding, not a \
                 `{namespace}/` one: the lamps are cargo, and a wall has no glass to wake"
            ));
        }
        None => {
            return Some(format!(
                "is `{glass}`, and nothing here dresses anything; a `glass` line names the \
                 node of a bought lamp that is its shade, so it wants a `dresses` line \
                 beside it"
            ));
        }
    }
    if glass.trim().is_empty() {
        return Some(String::from(
            "is empty, and a glass is the name of a node in the mesh, like \
             `SM_Prop_Lighting_Wall_Glass_05`",
        ));
    }
    None
}

/// Why a `leaf` line cannot be used, or `None` if it can.
///
/// The same shape of question as [`room_trouble`], for the same reason:
/// a leaf is a node of a module of the room's fabric, so a `leaf` line
/// beside a cargo binding, or beside no binding, is a line that could
/// never apply. Whether the node is IN the mesh is not asked here — the
/// resolver never opens a converted file — and the game says so on
/// stderr when a doorway it was told to draw open has no such node.
fn leaf_trouble(dresses: Option<&str>, leaf: &str) -> Option<String> {
    match dresses.and_then(|binding| binding.split_once('/')) {
        Some((namespace, _)) if namespace == ROOMED => {}
        Some((namespace, _)) => {
            return Some(format!(
                "is `{leaf}`, and a `leaf` line goes with a `{ROOMED}/` binding, not a \
                 `{namespace}/` one: a leaf is the door of a doorway, and cargo has none"
            ));
        }
        None => {
            return Some(format!(
                "is `{leaf}`, and nothing here dresses anything; a `leaf` line names the \
                 node a `{ROOMED}/doorway` binding draws open, so it wants a `dresses` \
                 line beside it"
            ));
        }
    }
    if leaf.trim().is_empty() {
        return Some(String::from(
            "is empty, and a leaf is the name of a node in the mesh, like \
             `SM_Bld_Wall_Door_01`",
        ));
    }
    None
}

/// Why a `room` line cannot be used, or `None` if it can.
///
/// Shape only, like [`binding_trouble`]: which room kinds exist is the
/// game's question. What IS this file's question is that a `room` line
/// beside a cargo binding, or beside no binding at all, would be a line
/// that silently never applied — and this file's whole personality is
/// that such a line is a refusal.
fn room_trouble(dresses: Option<&str>, room: &str) -> Option<String> {
    match dresses.and_then(|binding| binding.split_once('/')) {
        Some((namespace, _)) if namespace == ROOMED => {}
        Some((namespace, _)) => {
            return Some(format!(
                "is `{room}`, and a `room` line goes with a `{ROOMED}/` binding, not a \
                 `{namespace}/` one: cargo is the same crate in every room"
            ));
        }
        None => {
            return Some(format!(
                "is `{room}`, and nothing here dresses anything; a `room` line says which \
                 room a `{ROOMED}/` binding is for, so it wants a `dresses` line beside it"
            ));
        }
    }
    if room.is_empty()
        || !room
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Some(format!(
            "is `{room}`, which is not a room kind's name; names here are lowercase \
             letters, digits and `_`, like `burner`"
        ));
    }
    None
}

/// **Why one asset's four file lines cannot be used**, or `None` if they
/// can: each path in a shape this resolver can take out of a pack, and
/// an `emissive` with a `texture` beside it.
fn declared_files_trouble(
    id: &str,
    source: &str,
    unity: Option<&str>,
    texture: Option<&str>,
    emissive: Option<&str>,
) -> Option<String> {
    for (part, value) in [
        ("source", Some(source)),
        ("unity", unity),
        ("texture", texture),
        ("emissive", emissive),
    ] {
        if let Some(value) = value
            && let Some(reason) = unusable_path(value)
        {
            return Some(format!("`{part}` {reason}"));
        }
    }
    lone_emissive(id, texture, emissive)
}

/// Why an `emissive` line cannot stand where it is, or `None` if it can.
///
/// The converter takes its images positionally and the emissive rides
/// behind the atlas, so a lone one would arrive in the atlas's own place
/// and be painted on as Base Color — a mesh the colour of its own light.
/// The same shape of refusal as [`room_trouble`] and [`leaf_trouble`]:
/// a line that could never apply is a refusal rather than a silence.
fn lone_emissive(id: &str, texture: Option<&str>, emissive: Option<&str>) -> Option<String> {
    if emissive.is_some() && texture.is_none() {
        return Some(format!(
            "`{id}` names an `emissive` and no `texture`. The converter takes them \
             positionally and the emissive rides behind the atlas, so a lone one would be \
             painted on as Base Color — a mesh the colour of its own light. Declare the \
             colour atlas too."
        ));
    }
    None
}

/// Why a skin's images cannot be used, or `None` if they can.
///
/// PNG only: the cabin's image loader reads PNG and nothing else
/// (`crates/cabin/Cargo.toml`), and a skin is loaded by the game as it
/// stands rather than through the converter, which would have turned a
/// `.tga` into something readable on the way.
fn skin_trouble(
    from: &str,
    to: &str,
    emissive_from: Option<&str>,
    emissive_to: Option<&str>,
) -> Option<String> {
    for (part, value) in [
        ("from", Some(from)),
        ("to", Some(to)),
        ("emissive_from", emissive_from),
        ("emissive_to", emissive_to),
    ] {
        let Some(value) = value else { continue };
        if let Some(reason) = unusable_path(value) {
            return Some(format!("`{part}` {reason}"));
        }
        if !value.to_ascii_lowercase().ends_with(".png") {
            return Some(format!(
                "`{part}` is `{value}`, and a skin is drawn by the game as it stands, \
                 which reads PNG and nothing else"
            ));
        }
    }
    if from == to {
        return Some(format!(
            "`from` and `to` are both `{from}`, which recolours nothing"
        ));
    }
    if emissive_from.is_some() != emissive_to.is_some() {
        return Some(
            "names one of `emissive_from` and `emissive_to` and not the other; an emission \
             atlas is swapped for another, so they go together"
                .to_owned(),
        );
    }
    None
}

/// Why a `dresses` value cannot be used, or `None` if it can.
///
/// The name half is checked for SHAPE and not for meaning. What bodies
/// exist is the game's question, not the resolver's — this package
/// cannot see a `cargo::Kind` and should not learn to — so a name that
/// is well-formed and names nothing is caught on the other side of the
/// wall, by the cabin's own guard over this very file.
fn binding_trouble(value: &str) -> Option<String> {
    let mut parts = value.split('/');
    let (Some(namespace), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return Some(format!(
            "is `{value}`, and a binding is `<namespace>/<name>`, like `cargo/crate_small`"
        ));
    };
    if !NAMESPACES.contains(&namespace) {
        return Some(format!(
            "names `{namespace}`, and the namespaces this file has are {}",
            NAMESPACES
                .iter()
                .map(|one| format!("`{one}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Some(format!(
            "is `{value}`, and `{name}` is not a name; names here are lowercase letters, \
             digits and underscores"
        ));
    }
    None
}

fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// The dialect reader. Everything above this line is about meaning;
/// everything below it is about lines of text.
pub fn scan(path: &Path, text: &str) -> Result<Vec<Entry>, Complaint> {
    let complain = |line: usize, message: String| Complaint {
        file: path.to_path_buf(),
        line,
        message,
    };
    let mut entries = Vec::new();
    let mut table = String::new();
    let mut id = String::new();
    let mut header_line = 0;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(header) = trimmed.strip_prefix('[') {
            let header = header.strip_suffix(']').ok_or_else(|| {
                complain(
                    line,
                    format!("`{trimmed}` opens a table and never closes it"),
                )
            })?;
            let mut parts = header.split('.');
            let (Some(first), Some(second), None) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(complain(
                    line,
                    format!("`[{header}]` is not `[pack.<id>]` or `[asset.<id>]`"),
                ));
            };
            for part in [first, second] {
                if part.is_empty()
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                {
                    return Err(complain(
                        line,
                        format!(
                            "`{part}` in `[{header}]` is not a name; names here are \
                             lowercase letters, digits and underscores"
                        ),
                    ));
                }
            }
            first.clone_into(&mut table);
            second.clone_into(&mut id);
            header_line = line;
            continue;
        }
        if table.is_empty() {
            return Err(complain(
                line,
                format!("`{trimmed}` comes before any `[pack.<id>]` or `[asset.<id>]`"),
            ));
        }
        let (key, rest) = trimmed.split_once('=').ok_or_else(|| {
            complain(
                line,
                format!("`{trimmed}` is neither a table header nor a `key = value`"),
            )
        })?;
        let key = key.trim().to_owned();
        let value = read_value(rest.trim()).map_err(|why| complain(line, why))?;
        entries.push(Entry {
            table: table.clone(),
            id: id.clone(),
            header: header_line,
            key,
            value,
            line,
        });
    }
    Ok(entries)
}

fn read_value(text: &str) -> Result<Value, String> {
    if let Some(rest) = text.strip_prefix('"') {
        let end = rest
            .find('"')
            .ok_or_else(|| format!("`{text}` opens a string and never closes it"))?;
        let value = &rest[..end];
        if value.contains('\\') {
            return Err(format!(
                "`{value}` has a backslash, and strings here carry no escapes"
            ));
        }
        refuse_trailing(&rest[end + 1..])?;
        return Ok(Value::Str(value.to_owned()));
    }
    if let Some(rest) = text.strip_prefix("[[") {
        let end = rest
            .find("]]")
            .ok_or_else(|| format!("`{text}` opens rows and never closes them"))?;
        refuse_trailing(&rest[end + 2..])?;
        let mut rows = Vec::new();
        for row in rest[..end].split(']') {
            let row = row.trim().trim_start_matches(',').trim();
            let Some(row) = row
                .strip_prefix('[')
                .or(Some(row))
                .filter(|row| !row.is_empty())
            else {
                continue;
            };
            let mut numbers = Vec::new();
            for part in row.split(',') {
                let part = part.trim();
                numbers.push(
                    part.parse::<f32>()
                        .map_err(|_| format!("`{part}` is not a number"))?,
                );
            }
            rows.push(numbers);
        }
        return Ok(Value::Rows(rows));
    }
    if let Some(rest) = text.strip_prefix('[')
        && rest.trim_start().starts_with('"')
    {
        let end = rest
            .rfind(']')
            .ok_or_else(|| format!("`{text}` opens a list and never closes it"))?;
        refuse_trailing(&rest[end + 1..])?;
        let mut words = Vec::new();
        for part in rest[..end].split(',') {
            let part = part.trim();
            let word = part
                .strip_prefix('"')
                .and_then(|part| part.strip_suffix('"'))
                .filter(|word| !word.contains('"') && !word.contains('\\'))
                .ok_or_else(|| format!("`{part}` is not a quoted string with no escapes"))?;
            words.push(word.to_owned());
        }
        return Ok(Value::Words(words));
    }
    if let Some(rest) = text.strip_prefix('[') {
        let end = rest
            .find(']')
            .ok_or_else(|| format!("`{text}` opens an array and never closes it"))?;
        refuse_trailing(&rest[end + 1..])?;
        let mut numbers = Vec::new();
        for part in rest[..end].split(',') {
            let part = part.trim();
            numbers.push(
                part.parse::<f32>()
                    .map_err(|_| format!("`{part}` is not a number"))?,
            );
        }
        let triple: [f32; 3] = numbers.try_into().map_err(|got: Vec<f32>| {
            format!(
                "`[{}]` has {} numbers in it, and this is a per-axis value, so it wants three",
                rest[..end].trim(),
                got.len()
            )
        })?;
        return Ok(Value::Triple(triple));
    }
    // A bare number, which only `art/dex/*.toml` writes: a count of
    // triangles or meshes. Split at the comment the same way the two
    // above are, so `triangles = 412 # after decimation` is 412.
    let number = text.split('#').next().unwrap_or(text).trim();
    if let Ok(value) = number.parse::<f64>()
        && value.is_finite()
    {
        return Ok(Value::Number(value));
    }
    Err(format!(
        "`{text}` is not a quoted string, three numbers in brackets, or one number"
    ))
}

fn refuse_trailing(rest: &str) -> Result<(), String> {
    let rest = rest.trim();
    if rest.is_empty() || rest.starts_with('#') {
        return Ok(());
    }
    Err(format!(
        "`{rest}` trails the value, and only a `#` comment may"
    ))
}

/// Print an `f32` so the file it lands in reads like a manifest somebody
/// typed. Rust's own `Display` writes `1` for `1.0`, and a per-axis value
/// spelled `[1, 1, 1]` invites the reader to think it is an integer count
/// of something.
pub fn number(value: f32) -> String {
    let text = format!("{value}");
    if text.contains(['.', 'e', 'E']) {
        text
    } else {
        format!("{text}.0")
    }
}

pub fn triple(value: [f32; 3]) -> String {
    format!(
        "[{}, {}, {}]",
        number(value[0]),
        number(value[1]),
        number(value[2])
    )
}

/// Sort scanned lines into one [`Draft`] per `[table.id]`, refusing a
/// table this file has no meaning for and a key set twice.
pub fn group(
    path: &Path,
    entries: Vec<Entry>,
    tables: &[&str],
) -> Result<BTreeMap<String, BTreeMap<String, Draft>>, Complaint> {
    let mut grouped: BTreeMap<String, BTreeMap<String, Draft>> = BTreeMap::new();
    for entry in entries {
        if !tables.contains(&entry.table.as_str()) {
            return Err(Complaint {
                file: path.to_path_buf(),
                line: entry.line,
                message: format!(
                    "`[{}.{}]` is not a table this file has; it holds {}",
                    entry.table,
                    entry.id,
                    tables
                        .iter()
                        .map(|table| format!("`[{table}.<id>]`"))
                        .collect::<Vec<_>>()
                        .join(" and ")
                ),
            });
        }
        let draft = grouped
            .entry(entry.table.clone())
            .or_default()
            .entry(entry.id.clone())
            .or_insert_with(|| Draft {
                line: entry.header,
                fields: BTreeMap::new(),
            });
        if draft.fields.contains_key(&entry.key) {
            return Err(Complaint {
                file: path.to_path_buf(),
                line: entry.line,
                message: format!(
                    "`{}` is set twice in `[{}.{}]`",
                    entry.key, entry.table, entry.id
                ),
            });
        }
        draft.fields.insert(entry.key, (entry.value, entry.line));
    }
    Ok(grouped)
}

/// One line of the resolved index: an id, the file that answers it, and
/// the numbers the manifest attached to it.
///
/// The index is written in the same dialect as the manifest for one
/// reason: the thing that eventually reads it is the game's build, in a
/// crate that cannot call into this one, and a reader for this dialect is
/// the eighty lines above rather than a dependency.
pub struct Resolved {
    pub id: String,
    /// The converted file, relative to the cache root, with `/`
    /// separators so the index reads the same on every platform.
    pub glb: String,
    /// The digest of the SOURCE the converted file came from, and the
    /// front of the name the cache files that file under — the rest of
    /// that name is what else the conversion read, so `glb` above is the
    /// path and this is the provenance.
    pub sha256: String,
    /// Which body of the game draws this, carried through from the
    /// manifest so the thing that reads the index never has to read the
    /// manifest.
    pub dresses: Option<String>,
    /// Which room kind a `fabric/` binding is for, carried through the
    /// same way. Absent means every room without a line of its own.
    pub room: Option<String>,
    /// Which node of the mesh is a door's leaf, carried through the same
    /// way. Absent means the module has no leaf to draw open.
    pub leaf: Option<String>,
    /// Which node of the mesh is a lamp's glass, carried through the
    /// same way. Absent means nothing on the body is drawn see-through.
    pub glass: Option<String>,
    pub scale: [f32; 3],
    pub offset: [f32; 3],
    pub rotation: [f32; 3],
    pub fill: [f32; 3],
    /// **What the converter actually measured**, in the converted file's
    /// own units: the tight box round the mesh, as a middle and a half.
    /// `None` where the converter did not say — see [`Bounds`].
    pub measured: Option<Bounds>,
}

/// **The tight box round a converted mesh**, in that file's own units.
///
/// This is the FACT half of the fill declaration. `fill` in the manifest
/// is a promise about how much of its berth a body occupies, and until
/// something measured the mesh the promise was the only statement in the
/// system — which is the whole shape of the defect the field exists to
/// stop, one level up.
///
/// It is optional because the converter contract is deliberately open.
/// `$ART_CONVERTER` is documented as any program taking a source and a
/// destination, and `FBX2glTF` has never heard of this repository; the
/// Blender script this package ships reports its bounds, and a converter
/// that says nothing leaves the promise unchecked rather than refused.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bounds {
    pub mid: [f32; 3],
    pub half: [f32; 3],
}

/// The index as text, ready to write.
pub fn render_index(resolved: &[Resolved]) -> String {
    use std::fmt::Write as _;
    let mut text = String::from(
        "# Written by `cargo xtask art resolve`. Not in git, and not editable by hand:\n\
         # every line here is derived from art/manifest.toml and the packs on this\n\
         # machine, and the next resolve overwrites the file.\n\
         #\n\
         # `glb` is relative to this file's own directory. `sha256` is the digest of\n\
         # the SOURCE mesh the glb was converted from, and the front of the name the\n\
         # cache files it under; the rest of that name covers what else the conversion\n\
         # read, so a changed pack OR a changed atlas changes the path and nothing\n\
         # stale is read.\n\
         #\n\
         # `dresses` is which body of the game draws this one, `room` which room\n\
         # kind a `fabric/` binding is for, `leaf` which node of the mesh a\n\
         # doorway draws open, and `glass` which node of a lamp is drawn\n\
         # see-through. `measured_mid` and\n\
         # `measured_half` are the tight box the converter reported round the mesh, in\n\
         # the glb's own units — the fact the `fill` promise beside them was checked\n\
         # against. Both are absent where the converter reported nothing.\n",
    );
    for entry in resolved {
        let _ = write!(
            text,
            "\n[asset.{}]\nglb = \"{}\"\nsha256 = \"{}\"\n",
            entry.id, entry.glb, entry.sha256,
        );
        if let Some(dresses) = &entry.dresses {
            let _ = writeln!(text, "dresses = \"{dresses}\"");
        }
        if let Some(room) = &entry.room {
            let _ = writeln!(text, "room = \"{room}\"");
        }
        if let Some(leaf) = &entry.leaf {
            let _ = writeln!(text, "leaf = \"{leaf}\"");
        }
        if let Some(glass) = &entry.glass {
            let _ = writeln!(text, "glass = \"{glass}\"");
        }
        let _ = write!(
            text,
            "scale = {}\noffset = {}\nrotation = {}\nfill = {}\n",
            triple(entry.scale),
            triple(entry.offset),
            triple(entry.rotation),
            triple(entry.fill),
        );
        if let Some(measured) = entry.measured {
            let _ = write!(
                text,
                "measured_mid = {}\nmeasured_half = {}\n",
                triple(measured.mid),
                triple(measured.half),
            );
        }
    }
    text
}

/// **`art/bounds.toml` as text**: one `[asset.<id>]` per measured asset,
/// its tight box as a middle and a half, in the glb's own units and axes.
///
/// Committed, unlike the index beside it in the cache, for the reason
/// `art/dex` is: these are numbers about a mesh and not the mesh, and
/// they are what lets a build with no art on the machine draw a box the
/// size of the thing it stands in for. A placed prop is then authored
/// once, by id, and the whitebox follows the art instead of the art being
/// scaled to fit a whitebox somebody typed.
pub fn render_bounds(bounds: &BTreeMap<String, Bounds>) -> String {
    use std::fmt::Write as _;
    let mut text = String::from(
        "# Written by `cargo xtask art resolve` and `cargo xtask art bounds`. In git,\n\
         # because these are measurements and not art: one table per asset the\n\
         # manifest (and art/manifest.d/) names, holding the tight box the converter\n\
         # measured round the converted mesh.\n\
         #\n\
         #   mid   the middle of that box\n\
         #   half  its half-extent on each axis\n\
         #\n\
         # Both are in the glb's own units and axes, unscaled and unturned: glTF is\n\
         # Y-up, and Synty's FBX files arrive in metres. The cabin embeds this file\n\
         # (`prop::bounds`), so a build with no art cache draws a box of exactly this\n\
         # size wherever a prop is placed. Do not edit by hand; resolve again.\n",
    );
    for (id, one) in bounds {
        let _ = write!(
            text,
            "\n[asset.{id}]\nmid = {}\nhalf = {}\n",
            triple(one.mid),
            triple(one.half),
        );
    }
    text
}

/// Read `art/bounds.toml` back, in the same strict dialect it was written
/// in: a key that is not `mid` or `half` is a refusal, and so is a table
/// missing either.
pub fn read_bounds(path: &Path, text: &str) -> Result<BTreeMap<String, Bounds>, Complaint> {
    let mut grouped = group(path, scan(path, text)?, &["asset"])?;
    let mut out = BTreeMap::new();
    for (id, mut draft) in grouped.remove("asset").unwrap_or_default() {
        let mid = draft.take_optional_triple("mid", "asset", &id, path)?;
        let half = draft.take_optional_triple("half", "asset", &id, path)?;
        draft.refuse_leftovers("asset", &id, path)?;
        let (Some(mid), Some(half)) = (mid, half) else {
            return Err(Complaint {
                file: path.to_path_buf(),
                line: draft.line,
                message: format!("`[asset.{id}]` wants both `mid` and `half`; a box needs both"),
            });
        };
        out.insert(id, Bounds { mid, half });
    }
    Ok(out)
}

/// **How far a measured body may sit off the `fill` beside it**, in the
/// berth box's own half-units.
///
/// A fiftieth of the half-box: about 5 mm on a one-cell cargo kind,
/// which is the same order as the gauntlet's own clip slack and coarser
/// than the two decimals a `fill` is written with by hand. Tighter than
/// this and a correctly-rounded `0.18` is a refusal; looser and a mesh
/// can be a centimetre bigger than the box every containment rule reads
/// for it, which is the whole defect the field exists to stop.
pub const FILL_SLACK: f32 = 0.02;

/// **Where the fact meets the promise**: the converter measured the
/// mesh, the manifest declared what fraction of its berth that mesh
/// occupies, and this is the one place the two are made to agree.
///
/// The units. `scale` carries the converted file's own units into the
/// berth box's half-units — the box is `[-1, 1]` on every axis there, the
/// same normalised frame `poi::Fitting` states a station's hardware in —
/// so the body's half-extent in that frame is its measured half times
/// `scale`, and `fill` is the claim about exactly that number. Both are
/// stated in the box's own axes, before `rotation` turns anything, so the
/// comparison is exact rather than a bound.
///
/// **Only an asset that dresses something is asked.** A line somebody is
/// still measuring carries the identity `fill = [1.0, 1.0, 1.0]` because
/// that is the default, and refusing it before anything draws it would
/// make the manifest impossible to write in the order people write it.
/// The promise starts mattering the moment a `dresses` line makes
/// something read it.
#[must_use]
pub fn fill_trouble(asset: &Asset, measured: Bounds) -> Option<String> {
    asset.dresses.as_ref()?;
    let occupied = [0, 1, 2].map(|axis| measured.half[axis] * asset.scale[axis]);
    let off = [0, 1, 2].map(|axis| occupied[axis] - asset.fill[axis]);
    // The first of the worst, not the last: three axes equally wrong is
    // one mesh at the wrong size, and naming `z` for it reads like a
    // fact about the depth.
    let worst = (0..3).fold(0, |best: usize, axis| {
        if off[axis].abs() > off[best].abs() {
            axis
        } else {
            best
        }
    });
    if !off[worst].abs().is_finite() || off[worst].abs() <= FILL_SLACK {
        return None;
    }
    let fits = [0, 1, 2].map(|axis| {
        if measured.half[axis].abs() > f32::EPSILON {
            1.0 / measured.half[axis]
        } else {
            asset.scale[axis]
        }
    });
    Some(format!(
        "{} is not the size {} says it is.\n\n  \
         axis      {}\n  \
         declared  fill {}\n  \
         measured  {} of its berth box\n  \
         from      a mesh {} half-units across, at scale {}\n  \
         off by    {:+.4}, and {FILL_SLACK} is the slack\n\n  \
         fix       Either the mesh moved under the line or the line was a guess. If the\n            \
                   mesh is the one you want, paste this and the promise is true again:\n\n              \
         fill = {}\n\n            \
                   If it is the SIZE that is wrong rather than the claim, this scale puts\n            \
                   the mesh exactly in its berth, and `fill = [1.0, 1.0, 1.0]` with it:\n\n              \
         scale = {}\n",
        asset.id,
        asset
            .dresses
            .as_deref()
            .unwrap_or("the body it dresses")
            .to_owned(),
        ["x", "y", "z"][worst],
        triple(asset.fill),
        triple(occupied),
        triple(measured.half),
        triple(asset.scale),
        off[worst],
        triple(occupied),
        triple(fits),
    ))
}

/// **One colourway as the index carries it**: both images as paths
/// relative to the cache root, in the shared `tex/` the converted files
/// already point into — so `from` is spelled exactly as a glb's own
/// image is, and the cabin can tell a material wearing it by file name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSkin {
    pub id: String,
    pub from: String,
    pub to: String,
    pub emissive: Option<(String, String)>,
}

/// **The `[skin.*]` tables of an index**, appended after its assets.
pub fn render_skins(skins: &[ResolvedSkin]) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    if skins.is_empty() {
        return text;
    }
    text.push_str(
        "\n# `[skin.*]`: a colourway. A material whose image is `from` draws `to`\n\
         # instead on a prop placed wearing the skin; `emissive` the same for its glow.\n",
    );
    for skin in skins {
        let _ = write!(
            text,
            "\n[skin.{}]\nfrom = \"{}\"\nto = \"{}\"\n",
            skin.id, skin.from, skin.to
        );
        if let Some((from, to)) = &skin.emissive {
            let _ = write!(text, "emissive_from = \"{from}\"\nemissive_to = \"{to}\"\n");
        }
    }
    text
}

/// The `[skin.*]` tables of an index, read back.
pub fn read_index_skins(path: &Path, text: &str) -> Result<Vec<ResolvedSkin>, Complaint> {
    let mut grouped = group(path, scan(path, text)?, &["asset", "skin"])?;
    let mut skins = Vec::new();
    for (id, mut draft) in grouped.remove("skin").unwrap_or_default() {
        let from = draft.take_str("from", "skin", &id, path)?;
        let to = draft.take_str("to", "skin", &id, path)?;
        let emissive_from = draft.take_optional_str("emissive_from", "skin", &id, path)?;
        let emissive_to = draft.take_optional_str("emissive_to", "skin", &id, path)?;
        draft.refuse_leftovers("skin", &id, path)?;
        skins.push(ResolvedSkin {
            id,
            from,
            to,
            emissive: emissive_from.zip(emissive_to),
        });
    }
    Ok(skins)
}

/// Read an index back. Only the guard below and a future art build need
/// this, and both need it to be the same dialect the manifest is.
pub fn read_index(path: &Path, text: &str) -> Result<Vec<Resolved>, Complaint> {
    let mut grouped = group(path, scan(path, text)?, &["asset", "skin"])?;
    let assets = grouped.remove("asset").unwrap_or_default();
    let mut resolved = Vec::new();
    for (id, mut draft) in assets {
        let glb = draft.take_str("glb", "asset", &id, path)?;
        let sha256 = draft.take_str("sha256", "asset", &id, path)?;
        let dresses = draft.take_optional_str("dresses", "asset", &id, path)?;
        let room = draft.take_optional_str("room", "asset", &id, path)?;
        let leaf = draft.take_optional_str("leaf", "asset", &id, path)?;
        let glass = draft.take_optional_str("glass", "asset", &id, path)?;
        let scale = draft.take_triple("scale", "asset", &id, path, [1.0; 3])?;
        let offset = draft.take_triple("offset", "asset", &id, path, [0.0; 3])?;
        let rotation = draft.take_triple("rotation", "asset", &id, path, [0.0; 3])?;
        let fill = draft.take_triple("fill", "asset", &id, path, [1.0; 3])?;
        let mid = draft.take_optional_triple("measured_mid", "asset", &id, path)?;
        let half = draft.take_optional_triple("measured_half", "asset", &id, path)?;
        let entry = Resolved {
            glb,
            sha256,
            dresses,
            room,
            leaf,
            glass,
            scale,
            offset,
            rotation,
            fill,
            measured: mid.zip(half).map(|(mid, half)| Bounds { mid, half }),
            id,
        };
        draft.refuse_leftovers("asset", &entry.id, path)?;
        resolved.push(entry);
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Manifest, Complaint> {
        Manifest::parse(Path::new("manifest.toml"), text)
    }

    const PACK: &str = "[pack.demo]\ntitle = \"A Pack\"\ndir = \"a-pack\"\n";

    /// **Lettering is taken off by rectangle, and a pane by name.** Rows
    /// of six move a rectangle's faces to a swatch, rows of four delete
    /// them; a rectangle outside the picture or turned inside out is
    /// refused; and an asset asking for nothing hands the converter
    /// nothing, so its converted name does not move.
    #[test]
    fn unletter_and_drop_reach_the_converter_as_json() {
        let asset = "[asset.desk]\npack = \"demo\"\nsource = \"FBX/Desk.fbx\"\n";
        let read = parse(&format!(
            "{PACK}{asset}unletter = [[0.25, 0.44, 0.31, 0.475, 0.28, 0.4], [0.0, 0.1, 0.2, 0.3]] \
             # NERVNET\ndrop = [\"Glass_01\", \"Glass_02\"]\n"
        ))
        .expect("fixups that read");
        let desk = &read.assets["desk"];
        assert_eq!(
            desk.unletter,
            vec![
                Unletter {
                    rect: [0.25, 0.44, 0.31, 0.475],
                    to: Some([0.28, 0.4]),
                    frame: None,
                    on: None,
                },
                Unletter {
                    rect: [0.0, 0.1, 0.2, 0.3],
                    to: None,
                    frame: None,
                    on: None,
                },
            ]
        );
        assert_eq!(desk.drop, ["Glass_01", "Glass_02"]);
        assert_eq!(
            desk.fixups(None).as_deref(),
            Some(
                "{\"unletter\":[[0.25,0.44,0.31,0.475,0.28,0.4],[0,0.1,0.2,0.3]],\
                 \"drop\":[\"Glass_01\",\"Glass_02\"]}"
            )
        );
        let plain = parse(&format!("{PACK}{asset}")).expect("no fixups");
        assert_eq!(plain.assets["desk"].fixups(None), None);
        // A neon the pack's material lights, and one the manifest does:
        // the line overrules the material.
        assert_eq!(
            plain.assets["desk"].fixups(Some(3.5)).as_deref(),
            Some("{\"unletter\":[],\"drop\":[],\"glow\":3.5}")
        );
        let reframed = parse(&format!(
            "{PACK}{asset}unletter = [[0.0, 0.8, 0.3, 1.0, 0.0, 0.85, 0.3, 1.0]]\n\
             unletter_on = [\"games_01\"]\nglow = 4.0\n"
        ))
        .expect("a frame, its picture and a glow that read");
        let reframed = &reframed.assets["desk"];
        assert_eq!(reframed.unletter[0].frame, Some([0.0, 0.85, 0.3, 1.0]));
        assert_eq!(reframed.unletter[0].on.as_deref(), Some("games_01"));
        assert_eq!(
            reframed.fixups(Some(3.5)).as_deref(),
            Some(
                "{\"unletter\":[[0,0.8,0.3,1,0,0.85,0.3,1]],\"drop\":[],\
                 \"unletter_on\":[\"games_01\"],\"glow\":4}"
            )
        );
        assert!(
            parse(&format!(
                "{PACK}{asset}unletter = [[0.0, 0.8, 0.3, 1.0]]\nunletter_on = [\"a\", \"b\"]\n"
            ))
            .is_err(),
            "two pictures for one row were accepted"
        );
        for bad in [
            "unletter = [[0.5, 0.5, 0.4, 0.6]]",
            "unletter = [[0.1, 0.1, 1.5, 0.6]]",
            "unletter = [[0.1, 0.1, 0.5]]",
            "unletter = [[0.0, 0.8, 0.3, 1.0, 0.3, 0.85, 0.0, 1.0]]",
            "unletter = \"everywhere\"",
            "glow = 0.0",
            "glow = \"bright\"",
        ] {
            assert!(
                parse(&format!("{PACK}{asset}{bad}\n")).is_err(),
                "{bad} was accepted"
            );
        }
    }

    /// **A skin is two pictures out of one pack, and reaches the index
    /// as two shared textures.** Declared in the main file or a
    /// fragment; refused when it names no pack, a picture the game
    /// cannot read, the same picture twice, or half an emissive pair.
    #[test]
    fn a_skin_is_two_pictures_of_one_pack_and_survives_the_index() {
        let skin = "[skin.demo_b]\npack = \"demo\"\nfrom = \"T/Atlas_01_A.png\"\n\
                    to = \"T/Atlas_01_B.png\"\n";
        let main = Path::new("manifest.toml");
        let read = parse(&format!("{PACK}{skin}")).expect("a skin in the main file");
        assert_eq!(read.skins["demo_b"].to, "T/Atlas_01_B.png");
        assert!(read.skins["demo_b"].emissive_from.is_none());
        let fragment = (PathBuf::from("manifest.d/skins.toml"), skin.to_owned());
        let read = Manifest::parse_with(main, PACK, std::slice::from_ref(&fragment))
            .expect("a skin in a fragment");
        assert_eq!(read.skins["demo_b"].file, fragment.0);
        let twice = Manifest::parse_with(main, &format!("{PACK}{skin}"), &[fragment]);
        assert!(twice.is_err(), "one skin id declared twice");

        for (body, wrong) in [
            (
                "pack = \"nope\"\nfrom = \"a.png\"\nto = \"b.png\"\n",
                "nope",
            ),
            ("pack = \"demo\"\nfrom = \"a.png\"\nto = \"b.tga\"\n", "PNG"),
            (
                "pack = \"demo\"\nfrom = \"a.png\"\nto = \"a.png\"\n",
                "nothing",
            ),
            (
                "pack = \"demo\"\nfrom = \"a.png\"\nto = \"b.png\"\nemissive_to = \"c.png\"\n",
                "together",
            ),
            ("pack = \"demo\"\nfrom = \"a.png\"\n", "to"),
            (
                "pack = \"demo\"\nfrom = \"a.png\"\nto = \"b.png\"\ntint = \"red\"\n",
                "tint",
            ),
        ] {
            let complaint = parse(&format!("{PACK}[skin.bad]\n{body}"))
                .err()
                .expect(body)
                .to_string();
            assert!(complaint.contains(wrong), "{body}: {complaint}");
        }

        let skins = [
            ResolvedSkin {
                id: "demo_b".to_owned(),
                from: "tex/aaa.png".to_owned(),
                to: "tex/bbb.png".to_owned(),
                emissive: None,
            },
            ResolvedSkin {
                id: "demo_c".to_owned(),
                from: "tex/aaa.png".to_owned(),
                to: "tex/ccc.png".to_owned(),
                emissive: Some(("tex/ddd.png".to_owned(), "tex/eee.png".to_owned())),
            },
        ];
        let text = render_index(&[]) + &render_skins(&skins);
        assert_eq!(
            read_index_skins(Path::new("index.toml"), &text).expect("its own dialect"),
            skins
        );
        assert!(
            read_index(Path::new("index.toml"), &text)
                .expect("an index with skins still reads its assets")
                .is_empty()
        );
    }

    /// **A fragment shares the main file's id namespace, and holds no
    /// packs.** Code names an asset by id alone, so two fragments each
    /// declaring `crate` would make one of two meshes silently win; the
    /// refusal names both files, because the fix is in one of them and
    /// nobody can know which without seeing both.
    #[test]
    fn a_fragment_may_not_reuse_an_id_or_declare_a_pack() {
        let main = Path::new("manifest.toml");
        let table = "[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\n";
        let one = (PathBuf::from("manifest.d/one.toml"), table.to_owned());
        let two = (PathBuf::from("manifest.d/two.toml"), table.to_owned());

        let read = Manifest::parse_with(main, PACK, std::slice::from_ref(&one))
            .expect("a fragment beside its main file");
        assert_eq!(
            read.assets["crate"].file, one.0,
            "a complaint must point at the fragment"
        );

        let twice = Manifest::parse_with(main, PACK, &[one.clone(), two])
            .err()
            .expect("one id in two fragments");
        let said = twice.to_string();
        assert!(
            said.contains("one.toml") && said.contains("two.toml"),
            "{said}"
        );

        let clash = Manifest::parse_with(main, &format!("{PACK}\n{table}"), &[one])
            .err()
            .expect("an id the main file already has");
        assert!(clash.to_string().contains("manifest.toml"), "{clash}");

        let pack = (
            PathBuf::from("manifest.d/packs.toml"),
            "[pack.other]\ntitle = \"B\"\ndir = \"b\"\n".to_owned(),
        );
        assert!(Manifest::parse_with(main, PACK, &[pack]).is_err());
    }

    /// **`art/bounds.toml` reads back as it was written**, and a table
    /// missing half its box is refused rather than read as a box of
    /// nothing — the cabin draws exactly these numbers with no art to
    /// check them against.
    #[allow(clippy::float_cmp)]
    #[test]
    fn the_bounds_file_survives_being_written_down_and_read_back() {
        let mut written = BTreeMap::new();
        written.insert(
            "barrel".to_owned(),
            Bounds {
                mid: [0.0, 0.332_858_5, 0.000_000_506_639_5],
                half: [0.182_405, 0.332_858_5, 0.182_404_49],
            },
        );
        let text = render_bounds(&written);
        let read = read_bounds(Path::new("bounds.toml"), &text).expect("its own dialect");
        assert_eq!(read, written);
        assert!(
            read_bounds(
                Path::new("bounds.toml"),
                "[asset.barrel]\nmid = [0.0, 0.0, 0.0]\n"
            )
            .is_err()
        );
    }

    /// **The manifest that ships in this repository is one the resolver
    /// can read.** Read, and nothing beyond read: this asks the parser
    /// about the file and never asks a disk about the art. The art is
    /// the one thing a machine running these guards cannot have — the
    /// licence is why the payload is not in the repository, so continuous
    /// integration is the place it is guaranteed absent — and a guard
    /// here that went looking for it would go red on the day the manifest
    /// first named something, which is the day the tool started being
    /// used for its purpose.
    ///
    /// Reading is not the weak half of the claim. It is the whole of what
    /// this file can get wrong on its own: a key nobody asked for, an
    /// asset out of a pack nobody declared, a digest that is not a
    /// digest, a path that leaves its pack or is spelled for one
    /// platform, an override missing an axis. Whether the file it names
    /// is on this machine is what `cargo xtask art check` answers, at the
    /// keyboard of somebody who holds the licence.
    #[test]
    fn the_manifest_in_the_repository_is_one_the_resolver_can_read() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits in the workspace root")
            .join("art")
            .join("manifest.toml");
        let manifest = Manifest::read(&path).unwrap_or_else(|complaint| panic!("{complaint}"));
        assert!(
            !manifest.packs.is_empty(),
            "{} declares no packs, and it is the file every reader copies a table out of",
            path.display()
        );
    }

    /// **A key nobody asked for is a refusal, not a shrug.** The whole
    /// value of the override fields is that somebody can write one down
    /// and have it apply; a manifest that ignores `scal = [2,2,2]` is a
    /// manifest where the override silently never happened, and the
    /// symptom is a mesh the wrong size two slices later.
    #[test]
    fn a_key_this_file_has_no_meaning_for_is_refused() {
        let complaint = parse(&format!(
            "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\nscal = [2.0, 2.0, 2.0]\n"
        ))
        .err()
        .expect("a manifest with a typo in it is not a manifest");
        assert!(complaint.message.contains("scal"), "{complaint}");
        assert_eq!(complaint.line, 8, "{complaint}");
    }

    /// **An asset names a pack that says where it is and what to call
    /// it.** The pack table is the only place the download instruction
    /// lives, so an asset pointing at a pack nobody declared is an asset
    /// whose missing-file message would have nothing useful in it.
    #[test]
    fn an_asset_out_of_an_undeclared_pack_is_refused() {
        let complaint = parse("[asset.crate]\npack = \"nope\"\nsource = \"a.fbx\"\n")
            .err()
            .expect("a pack that does not exist cannot be downloaded");
        assert!(complaint.message.contains("nope"), "{complaint}");
    }

    /// **Fill is a fraction of a frame, so it cannot be more than the
    /// frame.** `poi::Shape::fill` is per-axis and at most one by
    /// construction — a torus fills 0.18 of its box on the axis it lies
    /// about — and a mesh that genuinely outgrows its frame wants a
    /// bigger frame, which is `scale`. Letting `fill` exceed one would
    /// make every containment rule that reads it read a body larger than
    /// the room it was checked against.
    #[test]
    fn a_fill_larger_than_its_own_frame_is_refused() {
        let bad = parse(&format!(
            "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\nfill = [1.0, 1.2, 1.0]\n"
        ));
        assert!(bad.is_err(), "fill over one was accepted");
        let zero = parse(&format!(
            "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\nfill = [1.0, 0.0, 1.0]\n"
        ));
        assert!(
            zero.is_err(),
            "a body with no extent on an axis was accepted"
        );
        assert!(parse(&format!(
            "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\nfill = [1.0, 0.18, 1.0]\n"
        ))
        .is_ok());
    }

    /// **A `leaf` line goes with a fabric binding, and is carried
    /// through.** The leaf is the whole of how one bought door frame is
    /// both a shut door and an open doorway, so a line naming one beside
    /// a crate — or beside nothing — is a line that could never apply,
    /// which is this file's idea of a bug; and one beside a doorway
    /// reaches the index verbatim, because the game reads the index and
    /// never the manifest.
    #[test]
    fn a_leaf_goes_with_a_fabric_binding_and_survives_the_index() {
        for (tail, wrong) in [
            (
                "dresses = \"cargo/crate_small\"\nleaf = \"SM_Door\"\n",
                "cargo",
            ),
            ("leaf = \"SM_Door\"\n", "dresses"),
            ("dresses = \"fabric/doorway\"\nleaf = \"\"\n", "empty"),
        ] {
            let complaint = parse(&format!(
                "{PACK}\n[asset.door]\npack = \"demo\"\nsource = \"a.fbx\"\n{tail}"
            ))
            .err()
            .unwrap_or_else(|| panic!("a leaf that never applies was accepted: {tail}"));
            assert!(
                complaint.message.starts_with("`leaf`") && complaint.message.contains(wrong),
                "{complaint}"
            );
        }
        let manifest = parse(&format!(
            "{PACK}\n[asset.door]\npack = \"demo\"\nsource = \"a.fbx\"\n\
             dresses = \"fabric/doorway\"\nleaf = \"SM_Bld_Wall_Door_01\"\n"
        ))
        .expect("a leaf beside a doorway");
        assert_eq!(
            manifest.assets["door"].leaf.as_deref(),
            Some("SM_Bld_Wall_Door_01")
        );
        let text = render_index(&[Resolved {
            id: "door".to_owned(),
            glb: "glb/door.glb".to_owned(),
            sha256: "b".repeat(64),
            dresses: Some("fabric/doorway".to_owned()),
            room: None,
            leaf: Some("SM_Bld_Wall_Door_01".to_owned()),
            glass: None,
            scale: [1.0; 3],
            offset: [0.0; 3],
            rotation: [0.0; 3],
            fill: [1.0; 3],
            measured: None,
        }]);
        assert!(text.contains("leaf = \"SM_Bld_Wall_Door_01\""), "{text}");
        let read = read_index(Path::new("index.toml"), &text).expect("its own dialect");
        assert_eq!(read[0].leaf.as_deref(), Some("SM_Bld_Wall_Door_01"));
    }

    /// **A `glass` line goes with a cargo binding, and is carried
    /// through.** The lamps are cargo, so a glass named beside a wall
    /// panel — or beside nothing — is a line that could never apply;
    /// one beside a lamp reaches the index verbatim, because the game
    /// reads the index and never the manifest.
    #[test]
    fn a_glass_goes_with_a_cargo_binding_and_survives_the_index() {
        for (tail, wrong) in [
            (
                "dresses = \"fabric/wall\"\nglass = \"SM_Glass\"\n",
                "fabric",
            ),
            ("glass = \"SM_Glass\"\n", "dresses"),
            ("dresses = \"cargo/wall_lamp\"\nglass = \"\"\n", "empty"),
        ] {
            let complaint = parse(&format!(
                "{PACK}\n[asset.lamp]\npack = \"demo\"\nsource = \"a.fbx\"\n{tail}"
            ))
            .err()
            .unwrap_or_else(|| panic!("a glass that never applies was accepted: {tail}"));
            assert!(
                complaint.message.starts_with("`glass`") && complaint.message.contains(wrong),
                "{complaint}"
            );
        }
        let manifest = parse(&format!(
            "{PACK}\n[asset.lamp]\npack = \"demo\"\nsource = \"a.fbx\"\n\
             dresses = \"cargo/wall_lamp\"\nglass = \"SM_Prop_Lighting_Wall_Glass_05\"\n"
        ))
        .expect("a glass beside a lamp");
        assert_eq!(
            manifest.assets["lamp"].glass.as_deref(),
            Some("SM_Prop_Lighting_Wall_Glass_05")
        );
        let text = render_index(&[Resolved {
            id: "lamp".to_owned(),
            glb: "glb/lamp.glb".to_owned(),
            sha256: "c".repeat(64),
            dresses: Some("cargo/wall_lamp".to_owned()),
            room: None,
            leaf: None,
            glass: Some("SM_Prop_Lighting_Wall_Glass_05".to_owned()),
            scale: [1.0; 3],
            offset: [0.0; 3],
            rotation: [0.0; 3],
            fill: [1.0; 3],
            measured: None,
        }]);
        assert!(
            text.contains("glass = \"SM_Prop_Lighting_Wall_Glass_05\""),
            "{text}"
        );
        let read = read_index(Path::new("index.toml"), &text).expect("its own dialect");
        assert_eq!(
            read[0].glass.as_deref(),
            Some("SM_Prop_Lighting_Wall_Glass_05")
        );
    }

    /// **A path in the manifest is a relative path inside its pack,
    /// spelled with `/`.** One manifest is read on three platforms, and
    /// the two ways to break that are a backslash, which is not a
    /// separator on two of them, and a `..`, which walks out of the pack
    /// the manifest said the asset was in.
    #[test]
    fn a_path_in_the_manifest_stays_inside_its_pack() {
        for path in [
            "../elsewhere/a.fbx",
            "/etc/passwd",
            "SourceFiles\\a.fbx",
            "",
        ] {
            assert!(
                parse(&format!(
                    "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"{path}\"\n"
                ))
                .is_err(),
                "`{path}` was accepted as a source"
            );
        }
    }

    /// **The numbers written into the index are the numbers the manifest
    /// gave.** The index is the one artefact something else parses
    /// later, and the four overrides are the whole reason it carries
    /// more than a path. A float that does not survive being printed and
    /// read back is a mesh that arrives at the wrong size on the machine
    /// that reads the index rather than on the one that wrote it.
    // Exact equality is the law here, not an approximation of it: the
    // point of the round trip is that the number that comes back IS the
    // number that went in.
    #[allow(clippy::float_cmp)]
    #[test]
    fn the_overrides_survive_being_written_down_and_read_back() {
        let written = vec![Resolved {
            id: "crate_small".to_owned(),
            glb: "glb/abc.glb".to_owned(),
            sha256: "a".repeat(64),
            dresses: Some("cargo/suspicious_crate".to_owned()),
            room: None,
            leaf: None,
            glass: None,
            scale: [0.013_7, 1.0, 2.5],
            offset: [-0.25, 0.0, 0.125],
            rotation: [0.0, -90.0, 0.0],
            fill: [1.0, 0.18, 1.0],
            measured: Some(Bounds {
                mid: [0.0, 0.5, -0.125],
                half: [36.5, 0.18, 0.4],
            }),
        }];
        let text = render_index(&written);
        let read = read_index(Path::new("index.toml"), &text).expect("its own dialect");
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].id, written[0].id);
        assert_eq!(read[0].glb, written[0].glb);
        assert_eq!(read[0].sha256, written[0].sha256);
        assert_eq!(read[0].dresses, written[0].dresses);
        assert_eq!(read[0].scale, written[0].scale);
        assert_eq!(read[0].offset, written[0].offset);
        assert_eq!(read[0].rotation, written[0].rotation);
        assert_eq!(read[0].fill, written[0].fill);
        assert_eq!(read[0].measured, written[0].measured);

        // An asset nothing draws yet, and a converter that measured
        // nothing: both absences survive the trip as absences, rather
        // than coming back as an empty string or a box of zero size.
        let bare = render_index(&[Resolved {
            dresses: None,
            measured: None,
            ..written.into_iter().next().expect("the one written above")
        }]);
        // Asked of the lines and not of the file, because the file's own
        // header explains both keys and would answer for them.
        let keys = |text: &str| -> Vec<String> {
            text.lines()
                .filter_map(|line| line.split_once(" = "))
                .map(|(key, _)| key.to_owned())
                .collect()
        };
        assert!(!keys(&bare).iter().any(|key| key == "dresses"), "{bare}");
        assert!(
            !keys(&bare).iter().any(|key| key.starts_with("measured")),
            "{bare}"
        );
        let read = read_index(Path::new("index.toml"), &bare).expect("its own dialect");
        assert_eq!(read[0].dresses, None);
        assert_eq!(read[0].measured, None);
    }

    /// **A binding names a namespace this file has and a name that could
    /// be one.** The `dresses` key is the whole of how a mesh finds the
    /// body it stands in for, and a binding that never applies is
    /// indistinguishable, on screen, from a mesh that converted wrong:
    /// the whitebox is what you see either way.
    ///
    /// What is NOT checked here is whether the name is a body the game
    /// has. This package cannot see a `cargo::Kind` and should not learn
    /// to; that half is the cabin's own guard over this very file.
    #[test]
    fn a_binding_that_names_nothing_this_file_has_is_refused() {
        let one = |dresses: &str| {
            parse(&format!(
                "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\n\
                 dresses = \"{dresses}\"\n"
            ))
        };
        for bad in ["carg/crate", "crate_small", "cargo/", "cargo/Crate", "/x"] {
            assert!(one(bad).is_err(), "`{bad}` was accepted as a binding");
        }
        let complaint = one("carg/crate")
            .err()
            .expect("a namespace nobody has is not a namespace");
        assert!(complaint.message.contains("cargo"), "{complaint}");
        assert_eq!(
            one("cargo/suspicious_crate").expect("a binding").assets["crate"].dresses,
            Some("cargo/suspicious_crate".to_owned())
        );
        assert_eq!(
            one("fabric/wall").expect("a binding").assets["crate"].dresses,
            Some("fabric/wall".to_owned())
        );
    }

    /// **A `room` line qualifies a `fabric/` binding and nothing else.**
    /// The shell is the one thing a room's colour is read off, and a pack
    /// recolours a module by swapping the atlas it is painted from — so
    /// two tables naming one mesh, two `texture` lines and two `room`
    /// lines is how the furnace and the cabin come to wear different
    /// walls. A `room` line beside a cargo binding, or beside no binding,
    /// is a line that would never apply, and is refused for it.
    #[test]
    fn a_room_line_goes_with_a_fabric_binding_and_nowhere_else() {
        let one = |lines: &str| {
            parse(&format!(
                "{PACK}\n[asset.panel]\npack = \"demo\"\nsource = \"a.fbx\"\n{lines}"
            ))
        };
        let furnace = one("dresses = \"fabric/wall\"\nroom = \"burner\"\n").expect("a binding");
        assert_eq!(furnace.assets["panel"].room, Some("burner".to_owned()));
        let everyone = one("dresses = \"fabric/wall\"\n").expect("a binding");
        assert_eq!(everyone.assets["panel"].room, None);
        for (bad, why) in [
            (
                "dresses = \"cargo/suspicious_crate\"\nroom = \"burner\"\n",
                "cargo",
            ),
            ("room = \"burner\"\n", "dresses"),
            (
                "dresses = \"fabric/wall\"\nroom = \"Burner\"\n",
                "lowercase",
            ),
            ("dresses = \"fabric/wall\"\nroom = \"\"\n", "lowercase"),
        ] {
            let complaint = one(bad)
                .err()
                .unwrap_or_else(|| panic!("`{bad}` was accepted"));
            assert!(complaint.message.contains(why), "{complaint}");
        }
    }

    /// **A mesh that is not the size its `fill` says it is stops the
    /// run.** The promise is the only thing in the system that says how
    /// much of its berth a purchased body occupies; the converter is the
    /// only thing that can see the mesh. If the two are never made to
    /// meet, `fill` is a number somebody typed once and every containment
    /// rule downstream reads it as a fact.
    ///
    /// **And a line nothing draws yet is not asked.** The identity
    /// `fill = [1.0, 1.0, 1.0]` is the default, so refusing it before a
    /// `dresses` line makes something read it would make the manifest
    /// impossible to write in the order people write it — a path first, a
    /// digest second, the numbers last.
    #[test]
    fn a_mesh_that_is_not_the_size_its_fill_claims_is_refused() {
        let asset = |dresses: &str, scale: &str, fill: &str| {
            let binding = if dresses.is_empty() {
                String::new()
            } else {
                format!("dresses = \"{dresses}\"\n")
            };
            parse(&format!(
                "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\n\
                 {binding}scale = {scale}\nfill = {fill}\n"
            ))
            .expect("a manifest")
        };
        // A mesh a quarter of a metre across each way, at unit scale: it
        // occupies a quarter of its berth box and the line says so.
        let measured = Bounds {
            mid: [0.0; 3],
            half: [0.25; 3],
        };
        let truthful = asset(
            "cargo/suspicious_crate",
            "[1.0, 1.0, 1.0]",
            "[0.25, 0.25, 0.25]",
        );
        assert!(fill_trouble(&truthful.assets["crate"], measured).is_none());

        let boastful = asset(
            "cargo/suspicious_crate",
            "[1.0, 1.0, 1.0]",
            "[0.25, 1.0, 0.25]",
        );
        let trouble = fill_trouble(&boastful.assets["crate"], measured)
            .expect("a body a quarter of the height it claims");
        for wanted in [
            "crate",
            "cargo/suspicious_crate",
            "fill = ",
            "scale = ",
            "y",
        ] {
            assert!(trouble.contains(wanted), "no `{wanted}` in:\n{trouble}");
        }

        // The same wrong numbers, on a line nothing draws yet.
        let undrawn = asset("", "[1.0, 1.0, 1.0]", "[0.25, 1.0, 0.25]");
        assert!(fill_trouble(&undrawn.assets["crate"], measured).is_none());

        // Inside the slack, which is where a hand-written two-decimal
        // fill against a measured mesh actually lands.
        let rounded = asset(
            "cargo/suspicious_crate",
            "[1.0, 1.0, 1.0]",
            "[0.26, 0.24, 0.25]",
        );
        assert!(fill_trouble(&rounded.assets["crate"], measured).is_none());
    }

    /// **A manifest is a commented file, so a comment is never part of a
    /// value.** The whole file is explanation; a `#` that ended up
    /// inside a path would make the explanation change the meaning.
    #[allow(clippy::float_cmp)]
    #[test]
    fn a_comment_is_not_part_of_the_value_beside_it() {
        let manifest = parse(&format!(
            "{PACK}\n# why this one\n[asset.crate]  \n\
             pack = \"demo\" # the sci-fi one\n\
             source = \"a#b.fbx\"   # a hash is legal in a file name\n\
             scale = [1.0, 2.0, 3.0] # twice as tall\n"
        ))
        .expect("comments are not values");
        let asset = &manifest.assets["crate"];
        assert_eq!(asset.pack, "demo");
        assert_eq!(asset.source, "a#b.fbx");
        assert_eq!(asset.scale, [1.0, 2.0, 3.0]);
    }

    /// **A per-axis value has three axes.** Two numbers in a `scale`
    /// would otherwise silently become something, and the something
    /// would be wrong on whichever axis was left out.
    ///
    /// `2.0` is in the list because the dialect learned to read a bare
    /// number for the dex next door, and a shared reader is only safe
    /// while every key in a manifest table still asks for the kind it
    /// wants: a scale written as one number is a mesh at the wrong size
    /// on two axes, and it stays a refusal.
    #[test]
    fn a_per_axis_value_names_all_three_axes() {
        for value in ["[1.0, 1.0]", "[1.0, 1.0, 1.0, 1.0]", "\"1.0\"", "2.0"] {
            assert!(
                parse(&format!(
                    "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\nscale = {value}\n"
                ))
                .is_err(),
                "`{value}` was accepted as a scale"
            );
        }
    }

    /// **A digest is either sixty-four hex digits or absent.** The
    /// halfway state — a truncated or pasted-wrong digest — would make
    /// every resolve fail with a mismatch that looks like a corrupted
    /// download.
    #[test]
    fn a_digest_is_a_whole_digest_or_none_at_all() {
        let short = format!(
            "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\nsha256 = \"abc123\"\n"
        );
        assert!(parse(&short).is_err());
        let upper = format!(
            "{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\nsha256 = \"{}\"\n",
            "A".repeat(64)
        );
        assert!(
            parse(&upper).is_err(),
            "an uppercase digest never matches one we print"
        );
        let absent = format!("{PACK}\n[asset.crate]\npack = \"demo\"\nsource = \"a.fbx\"\n");
        assert_eq!(
            parse(&absent).expect("no digest yet").assets["crate"].sha256,
            ""
        );
    }
}
