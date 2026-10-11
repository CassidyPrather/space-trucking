//! **What a mesh's materials are, read off the pack's Unity prefab.**
//!
//! A Synty FBX does not know its own materials. It names textures by the
//! paths of the machine it was exported on — `U:\Dropbox\...\
//! PolygonShops_Walls_Texture_01.psd`, out of a different pack, for a
//! wall in the horror pack — and across the 1,020 meshes of POLYGON
//! Sci-Fi Horror only about one reference in fifty names a file the pack
//! ships under that name. Looking the names up harder does not help: the
//! names are wrong.
//!
//! The pack does know, in the one place nothing here used to read. Its
//! `.unitypackage` carries a prefab per mesh, and the prefab gives each
//! renderer one Unity material per FBX material slot, in slot order; each
//! `.mat` names its albedo and its emission map. That is how
//! `SM_Bld_Wall_Window_02` gets the colour atlas on slot 0 and the tiling
//! `Wall_01.png` on slots 1 and 2, where the converter used to give every
//! slot the atlas and the tiling faces came out as atlas noise.
//!
//! **Reading it costs four passes over the package, once** — a minute or
//! two for a Synty pack. A `.unitypackage` is a gzipped tar of GUID
//! directories, so the names are inside the `pathname` members and
//! finding anything means reading all of them. [`Package::open`] lists the tar, takes out every `pathname`,
//! then the `asset` of every `.prefab` and `.mat`, then every image a
//! material names — and writes `guids.tsv` last, as the mark that the
//! whole of it is there. A rebuilt tree ([`crate::unitypackage`]) would
//! also do, at the price of writing every mesh in the pack to disk.
//!
//! **Pairing a prefab's renderers with Blender's objects is the weak
//! joint**, and it is done in the converter script, where the objects
//! are. A prefab variant names a renderer by a hashed file id; the root
//! renderer's id is one constant ([`ROOT_RENDERER`]) and the rest are
//! opaque, so the script pairs by name where the prefab gives one, then
//! the root, then a slot count no other renderer shares, and leaves
//! anything it cannot pair to the declared atlas, as before.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use crate::cache::Cache;
use crate::fsx;
use crate::json::quoted;
use crate::manifest::Pack;
use crate::sha256;
use crate::store::{self, Store};

/// **Dressings for one run**: each package read once, each image hashed
/// once, however many assets ask.
pub struct Dresser<'a> {
    store: &'a Store,
    cache: &'a Cache,
    packages: RefCell<BTreeMap<PathBuf, Option<Rc<Package>>>>,
    digests: RefCell<BTreeMap<PathBuf, String>>,
}

impl<'a> Dresser<'a> {
    pub const fn new(store: &'a Store, cache: &'a Cache) -> Self {
        Self {
            store,
            cache,
            packages: RefCell::new(BTreeMap::new()),
            digests: RefCell::new(BTreeMap::new()),
        }
    }

    /// **The dressing the pack's prefab gives `mesh`, or `None`** — for
    /// a pack with no `.unitypackage`, a mesh no prefab names, or a
    /// package that cannot be read, all of which convert exactly as they
    /// did before this existed: every silent material gets the declared
    /// atlas.
    pub fn dress(
        &self,
        pack: &Pack,
        mesh: &Path,
        unity: Option<&str>,
        declared: Option<&Picture>,
        declared_emissive: Option<&Picture>,
    ) -> Option<Dressing> {
        let file_name = mesh.file_name()?.to_str()?;
        let stem = file_name
            .rsplit_once('.')
            .map_or(file_name, |(stem, _)| stem);
        let hash = |path: &Path| -> Result<String, String> {
            if let Some(known) = self.digests.borrow().get(path) {
                return Ok(known.clone());
            }
            let digest = sha256::of_file(path)
                .map_err(|err| format!("cannot hash {}: {err}", path.display()))?;
            self.digests
                .borrow_mut()
                .insert(path.to_path_buf(), digest.clone());
            Ok(digest)
        };
        for package in store::find_packages(&self.store.pack_dir(pack)) {
            let Some(read) = self.package(pack, &package) else {
                continue;
            };
            let Some(guid) = read.mesh(file_name, unity) else {
                continue;
            };
            let Some(prefab) = read.prefab(&guid, stem) else {
                continue;
            };
            match read.dress(&prefab, declared, declared_emissive, &hash) {
                Ok(Some(dressing)) => return Some(dressing),
                Ok(None) => {}
                Err(why) => eprintln!("art: {why}"),
            }
        }
        None
    }

    fn package(&self, pack: &Pack, package: &Path) -> Option<Rc<Package>> {
        if let Some(known) = self.packages.borrow().get(package) {
            return known.clone();
        }
        let leaf = package
            .file_name()
            .map_or_else(|| "package".into(), |name| name.to_string_lossy());
        let opened = match Package::open(package, &self.cache.unity(&pack.id, &leaf)) {
            Ok(opened) => Some(Rc::new(opened)),
            Err(why) => {
                // Said once, and not fatal: a package that cannot be read
                // leaves its meshes painted with the declared atlas, which
                // is how they converted before anything here read one.
                eprintln!("art: {why}\n     its meshes are painted with the declared atlas alone");
                None
            }
        };
        self.packages
            .borrow_mut()
            .insert(package.to_path_buf(), opened.clone());
        opened
    }
}

/// The file id Unity gives the `MeshRenderer` on an imported model's root
/// node. It is a hash of a constant path, so it is the same in every
/// prefab of every pack — 608 of the 961 prefabs in POLYGON Sci-Fi Horror
/// override materials on it.
pub const ROOT_RENDERER: i64 = -7_511_558_181_221_131_132;

/// The image files a material may name and Blender will open.
const IMAGES: [&str; 4] = ["png", "tga", "jpg", "jpeg"];

/// One renderer in a prefab: which object it draws, as far as the prefab
/// says, and one material GUID per slot (`None` for a slot it leaves to
/// the model's own import).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renderer {
    /// The `GameObject`'s name, which a plain prefab states and a prefab
    /// variant does not.
    pub name: Option<String>,
    /// Whether this is the renderer on the model's root node.
    pub root: bool,
    pub materials: Vec<Option<String>>,
}

/// What one `.mat` says about colour and light.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub name: String,
    /// The GUID of the albedo map.
    pub albedo: Option<String>,
    /// The GUID of the emission map, only when emission is switched on.
    pub emission: Option<String>,
    /// The base colour, for a material that has no albedo map.
    pub colour: Option<[f32; 3]>,
    /// **How hard a neon burns**: the `_Brightness` of Casino's neon
    /// shader, whose light is its own albedo multiplied up — `emission`
    /// is then the albedo map. `None` for every material whose light,
    /// if any, is an emission map at the pack's own brightness.
    pub glow: Option<f32>,
}

/// One YAML document of a Unity asset: class id, file id, body.
struct Document<'a> {
    class: u32,
    id: i64,
    body: &'a str,
}

fn documents(text: &str) -> Vec<Document<'_>> {
    let mut found = Vec::new();
    let mut starts: Vec<(usize, u32, i64)> = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("--- !u!") {
            let mut words = rest.split_whitespace();
            let class = words.next().and_then(|word| word.parse().ok());
            let id = words
                .next()
                .and_then(|word| word.strip_prefix('&'))
                .and_then(|word| word.parse().ok());
            if let (Some(class), Some(id)) = (class, id) {
                starts.push((at + line.len(), class, id));
            }
        }
        at += line.len();
    }
    for (index, &(begin, class, id)) in starts.iter().enumerate() {
        let end = starts.get(index + 1).map_or(text.len(), |next| {
            text[..next.0].rfind("--- !u!").unwrap_or(next.0)
        });
        found.push(Document {
            class,
            id,
            body: &text[begin..end.max(begin)],
        });
    }
    found
}

/// The number after `fileID:` in a `{fileID: N, ...}` reference.
fn file_id(text: &str) -> Option<i64> {
    let rest = &text[text.find("fileID:")? + "fileID:".len()..];
    let rest = rest.trim_start();
    let end = rest
        .find(|c: char| c != '-' && !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// The GUID in a `{..., guid: G, ...}` reference: thirty-two hex digits,
/// or nothing.
fn guid(text: &str) -> Option<String> {
    let rest = &text[text.find("guid:")? + "guid:".len()..];
    let rest = rest.trim_start();
    let candidate: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
    (candidate.len() == 32).then_some(candidate)
}

/// The value of a `  key: value` line at the top of a document body.
fn field<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    body.lines().find_map(|line| {
        line.strip_prefix("  ")
            .and_then(|rest| rest.strip_prefix(key))
            .and_then(|rest| rest.strip_prefix(':'))
            .map(str::trim)
    })
}

/// **Every renderer a prefab gives materials to**, in the order the file
/// names them.
///
/// Two shapes. A plain prefab carries its `GameObject`s and
/// `MeshRenderer`s whole, so each renderer comes with its object's name
/// and its full material list. A prefab variant — every prefab in Sci-Fi
/// Horror — carries a `PrefabInstance` of the model and a list of
/// modifications, and a renderer is the set of `m_Materials.Array.data[i]`
/// modifications aimed at one target file id.
pub fn renderers(prefab: &str) -> Vec<Renderer> {
    let documents = documents(prefab);
    let mut names: BTreeMap<i64, String> = BTreeMap::new();
    let mut fathers: BTreeMap<i64, bool> = BTreeMap::new();
    for document in &documents {
        match document.class {
            1 => {
                if let Some(name) = field(document.body, "m_Name") {
                    names.insert(document.id, name.to_owned());
                }
            }
            4 => {
                if let (Some(object), Some(father)) = (
                    field(document.body, "m_GameObject").and_then(file_id),
                    field(document.body, "m_Father").and_then(file_id),
                ) {
                    fathers.insert(object, father == 0);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for document in &documents {
        match document.class {
            // MeshRenderer and SkinnedMeshRenderer.
            23 | 137 => {
                let object = field(document.body, "m_GameObject").and_then(file_id);
                found.push(Renderer {
                    name: object.and_then(|id| names.get(&id).cloned()),
                    root: object.is_some_and(|id| fathers.get(&id).copied().unwrap_or(false)),
                    materials: material_list(document.body),
                });
            }
            1001 => found.extend(modified(document.body)),
            _ => {}
        }
    }
    found.retain(|renderer| renderer.materials.iter().any(Option::is_some));
    found
}

/// The `m_Materials:` list of a whole renderer.
fn material_list(body: &str) -> Vec<Option<String>> {
    let mut lines = body
        .lines()
        .skip_while(|line| line.trim() != "m_Materials:");
    lines.next();
    lines
        .take_while(|line| line.trim_start().starts_with("- {") || line.trim().is_empty())
        .filter(|line| !line.trim().is_empty())
        .map(|line| (file_id(line) != Some(0)).then(|| guid(line)).flatten())
        .collect()
}

/// The renderers a `PrefabInstance`'s modifications give materials to.
fn modified(body: &str) -> Vec<Renderer> {
    // One modification is several lines, and the target reference wraps
    // onto a second one, so each is gathered whole before it is read.
    let mut entries: Vec<String> = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("- target:") {
            entries.push(trimmed.to_owned());
        } else if let Some(last) = entries.last_mut() {
            if trimmed.starts_with("- ") || !line.starts_with("      ") {
                // The next list, or the end of this one: stop adding to
                // the entry, and let the next `- target:` start another.
                entries.push(String::new());
            } else {
                last.push(' ');
                last.push_str(trimmed);
            }
        }
    }
    let mut order: Vec<i64> = Vec::new();
    let mut slots: BTreeMap<i64, BTreeMap<usize, Option<String>>> = BTreeMap::new();
    for entry in entries
        .iter()
        .filter(|entry| entry.starts_with("- target:"))
    {
        let Some(target) = file_id(entry) else {
            continue;
        };
        let Some(path) = entry
            .split("propertyPath:")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
        else {
            continue;
        };
        let Some(index) = path
            .strip_prefix("m_Materials.Array.data[")
            .and_then(|rest| rest.strip_suffix(']'))
            .and_then(|index| index.parse::<usize>().ok())
        else {
            continue;
        };
        let reference = entry.split("objectReference:").nth(1).unwrap_or("");
        let material = (file_id(reference) != Some(0))
            .then(|| guid(reference))
            .flatten();
        if !order.contains(&target) {
            order.push(target);
        }
        slots.entry(target).or_default().insert(index, material);
    }
    order
        .into_iter()
        .map(|target| {
            let by_index = &slots[&target];
            let count = by_index.keys().max().map_or(0, |last| last + 1);
            Renderer {
                name: None,
                root: target == ROOT_RENDERER,
                materials: (0..count)
                    .map(|index| by_index.get(&index).cloned().flatten())
                    .collect(),
            }
        })
        .collect()
}

/// **What a `.mat` paints with.**
///
/// The property names are Synty's own shader's (`_Albedo_Map`,
/// `_Emission_Map`, switched by `_Enable_Emission`) and Unity's standard
/// and URP ones (`_MainTex`, `_BaseMap`, `_EmissionMap`, switched by the
/// `_EMISSION` keyword). An emission map on a material whose emission is
/// off is not a light, and is left out.
///
/// **And Casino's neon shader** (`SyntyStudios_Polygon_NeonShader`):
/// `_AlbedoMap`, and an `_Emission` map that is not a picture of the
/// light at all but a chase pattern scrolled along the second UV set,
/// multiplied by the albedo (saturated) and by `_Brightness`. A still
/// frame cannot scroll, so the light is the albedo itself and the
/// brightness rides along as [`Material::glow`]. Missing both of these
/// is what drew every casino neon as flat paint.
pub fn material(text: &str) -> Material {
    let name = documents(text)
        .into_iter()
        .find(|document| document.class == 21)
        .and_then(|document| field(document.body, "m_Name").map(str::to_owned))
        .unwrap_or_default();
    let texture = |property: &str| -> Option<String> {
        let at = text.find(&format!("- {property}:"))?;
        let rest = &text[at..];
        let line = rest.lines().find(|line| line.contains("m_Texture:"))?;
        (file_id(line) != Some(0)).then(|| guid(line)).flatten()
    };
    let float = |property: &str| -> Option<f32> {
        text.lines().find_map(|line| {
            line.trim_start()
                .strip_prefix(&format!("- {property}:"))
                .and_then(|value| value.trim().parse().ok())
        })
    };
    let albedo = [
        "_Albedo_Map",
        "_AlbedoMap",
        "_BaseMap",
        "_MainTex",
        "_BaseColorMap",
    ]
    .iter()
    .find_map(|property| texture(property));
    let glow = texture("_Emission")
        .and_then(|_| float("_Brightness"))
        .filter(|brightness| brightness.is_finite() && *brightness > 0.0 && albedo.is_some());
    let emission = match float("_Enable_Emission").map(|on| on != 0.0) {
        _ if glow.is_some() => albedo.clone(),
        Some(false) => None,
        Some(true) => ["_Emission_Map", "_EmissionMap"]
            .iter()
            .find_map(|property| texture(property)),
        None => texture("_Emission_Map").or_else(|| {
            text.contains("_EMISSION")
                .then(|| texture("_EmissionMap"))
                .flatten()
        }),
    };
    let colour = ["_BaseColor", "_Color", "_Albedo_Colour", "_Albedo_Color"]
        .iter()
        .find_map(|property| {
            let line = text
                .lines()
                .find(|line| line.trim_start().starts_with(&format!("- {property}:")))?;
            let inside = line.split_once('{')?.1.split('}').next()?;
            let channel = |key: &str| -> Option<f32> {
                inside.split(',').find_map(|pair| {
                    let (name, value) = pair.split_once(':')?;
                    (name.trim() == key).then(|| value.trim().parse().ok())?
                })
            };
            Some([channel("r")?, channel("g")?, channel("b")?])
        });
    Material {
        name,
        albedo,
        emission,
        colour,
        glow,
    }
}

/// **The colourway family of a texture's file name**: the name with its
/// trailing variant tokens — numbers, single capital letters, `Alt` —
/// taken off. `PolygonSciFiHorror_01_A.png` and
/// `PolygonSciFiHorror_02_B.png` are one family and `Wall_01.png` is
/// another, which is how a manifest that declares a colourway of the
/// pack's atlas keeps its colourway on the slots the prefab paints with
/// the pack's default one, and does not repaint the tiling wall beside
/// them.
pub fn family(file_name: &str) -> String {
    let stem = file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem);
    let mut tokens: Vec<&str> = stem.split('_').collect();
    while tokens.len() > 1 {
        let last = tokens[tokens.len() - 1];
        let variant = last.chars().all(|c| c.is_ascii_digit())
            || (last.len() == 1 && last.chars().all(|c| c.is_ascii_uppercase()))
            || last.eq_ignore_ascii_case("alt");
        if !variant {
            break;
        }
        tokens.pop();
    }
    tokens.join("_").to_ascii_lowercase()
}

/// **Whether a texture is a swatch atlas rather than a tiling texture**,
/// by the names Synty give them: `PolygonSciFiHorror_01_A`,
/// `Generic_01_A`, `PolygonCity_Texture_01_A` against `Wall_01`,
/// `Floor_01`, `Generic_Brick`, `Screen_01`. A name is all there is to go
/// on — the two kinds are both PNGs — and the names are consistent across
/// every pack this repository has read.
pub fn is_atlas(file_name: &str) -> bool {
    let stem = file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem);
    let lower = stem.to_ascii_lowercase();
    if lower.contains("texture") || lower.contains("atlas") {
        return true;
    }
    let tokens: Vec<&str> = stem.split('_').collect();
    matches!(tokens.as_slice(), [.., number, letter]
        if number.chars().all(|c| c.is_ascii_digit())
            && letter.len() == 1
            && letter.chars().all(|c| c.is_ascii_uppercase()))
}

/// **Whether the manifest's declared texture paints a slot the prefab
/// paints with `prefab`.** The declaration keeps the meaning it always
/// had wherever it can be right: on a colourway of the same atlas (a
/// manifest that chose `_02_B` keeps it), and wherever both are tiling
/// textures (the ship re-skins the Generic kit's brick and plaster with
/// `Wall_01.png`, on purpose). Where one is a swatch atlas and the other
/// is not — or they are atlases of different packs — the declared image
/// would be sampled through UVs drawn for a different picture, which is
/// the atlas noise this module exists to end, so the prefab's own wins.
pub fn declared_wins(declared: &str, prefab: &str) -> bool {
    family(declared) == family(prefab) || !(is_atlas(declared) || is_atlas(prefab))
}

/// An image a conversion reads, found and hashed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub from: PathBuf,
    pub digest: String,
}

impl Picture {
    pub fn name(&self) -> String {
        self.from
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// What one material slot is painted with.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    /// The Unity material's name, for the converter's report.
    pub material: String,
    pub albedo: Option<Picture>,
    /// A flat colour, for a material with no map at all.
    pub colour: Option<[f32; 3]>,
    pub emissive: Option<Picture>,
    /// A neon's brightness ([`Material::glow`]); `emissive` is then the
    /// albedo, and the conversion turns its emission up to this.
    pub glow: Option<f32>,
}

/// A renderer with its slots resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct Dressed {
    pub name: Option<String>,
    pub root: bool,
    pub slots: Vec<Option<Slot>>,
}

/// **Everything one mesh's prefab says about its materials**, with every
/// image found on disk and hashed.
#[derive(Debug, Clone, PartialEq)]
pub struct Dressing {
    /// The prefab it was read from, as Unity names it.
    pub prefab: String,
    pub renderers: Vec<Dressed>,
}

impl Dressing {
    /// **The dressing as a number, for the cache.** Everything the
    /// converter is handed — which slot gets which image, by digest, and
    /// which colour — and nothing of this machine, so the same pack
    /// converts to the same file name everywhere.
    pub fn recipe(&self) -> String {
        let mut text = format!("prefab {}\n", self.prefab);
        let picture = |picture: &Option<Picture>| {
            picture
                .as_ref()
                .map_or_else(|| "-".to_owned(), |one| one.digest.clone())
        };
        for renderer in &self.renderers {
            let _ = writeln!(
                text,
                "renderer {} {}",
                renderer.name.as_deref().unwrap_or("-"),
                renderer.root
            );
            for (index, slot) in renderer.slots.iter().enumerate() {
                let _ = match slot {
                    None => writeln!(text, "slot {index} -"),
                    Some(slot) => writeln!(
                        text,
                        "slot {index} {} albedo={} colour={} emissive={}{}",
                        slot.material,
                        picture(&slot.albedo),
                        slot.colour
                            .map_or_else(|| "-".to_owned(), |rgb| format!("{rgb:?}")),
                        picture(&slot.emissive),
                        // Only where there is one, so every recipe written
                        // before neon was read is the same recipe still.
                        slot.glow
                            .map_or_else(String::new, |glow| format!(" glow={glow}")),
                    ),
                };
            }
        }
        sha256::of_bytes(text.as_bytes())
    }

    /// **How hard this mesh's neon burns**, if any slot is neon: the
    /// brightest, handed to the conversion as the `glow` fixup.
    pub fn glow(&self) -> Option<f32> {
        self.renderers
            .iter()
            .flat_map(|renderer| renderer.slots.iter().flatten())
            .filter_map(|slot| slot.glow)
            .reduce(f32::max)
    }

    /// Every image the converter will read, each once.
    pub fn pictures(&self) -> Vec<&Picture> {
        let mut found: Vec<&Picture> = Vec::new();
        for slot in self
            .renderers
            .iter()
            .flat_map(|renderer| renderer.slots.iter().flatten())
        {
            for picture in [&slot.albedo, &slot.emissive].into_iter().flatten() {
                if !found.iter().any(|one| one.from == picture.from) {
                    found.push(picture);
                }
            }
        }
        found
    }

    /// **The plan the converter script reads**, as JSON, with each image
    /// at the path `staged` says it was copied to.
    pub fn plan(&self, staged: &dyn Fn(&Picture) -> PathBuf) -> String {
        let picture = |picture: &Option<Picture>| {
            picture.as_ref().map_or_else(
                || "null".to_owned(),
                |one| quoted(&staged(one).to_string_lossy()),
            )
        };
        let renderers: Vec<String> = self
            .renderers
            .iter()
            .map(|renderer| {
                let slots: Vec<String> = renderer
                    .slots
                    .iter()
                    .map(|slot| {
                        slot.as_ref().map_or_else(
                            || "null".to_owned(),
                            |slot| {
                                format!(
                                    "{{\"material\": {}, \"albedo\": {}, \"colour\": {}, \
                                     \"emissive\": {}}}",
                                    quoted(&slot.material),
                                    picture(&slot.albedo),
                                    slot.colour.map_or_else(
                                        || "null".to_owned(),
                                        |[r, g, b]| format!("[{r}, {g}, {b}]")
                                    ),
                                    picture(&slot.emissive),
                                )
                            },
                        )
                    })
                    .collect();
                format!(
                    "{{\"name\": {}, \"root\": {}, \"slots\": [{}]}}",
                    renderer
                        .name
                        .as_deref()
                        .map_or_else(|| "null".to_owned(), quoted),
                    renderer.root,
                    slots.join(", ")
                )
            })
            .collect();
        format!(
            "{{\"prefab\": {}, \"renderers\": [\n  {}\n]}}\n",
            quoted(&self.prefab),
            renderers.join(",\n  ")
        )
    }
}

/// **A pack's `.unitypackage`, read as far as materials and no further.**
pub struct Package {
    dir: PathBuf,
    /// GUID to the project path Unity gives it, for every asset with
    /// bytes in the package.
    paths: BTreeMap<String, String>,
    /// Which prefabs mention which GUID, built on first use.
    mentions: RefCell<Option<BTreeMap<String, Vec<String>>>>,
}

/// The file that marks a package as read, written last.
const INDEX: &str = "guids.tsv";

impl Package {
    /// Read `package` into `dir`, or find it already read there.
    ///
    /// What was read is kept beside a stamp of the package's size and
    /// modification time, and read again when either moves. That is the
    /// one place this trusts a timestamp, and only to decide whether to
    /// re-read: every image a conversion takes from here is still hashed
    /// on every run, and it is those digests that name what was converted.
    pub fn open(package: &Path, dir: &Path) -> Result<Self, String> {
        let index = dir.join(INDEX);
        let stamp = stamp(package)?;
        let stamped = dir.join("package.stamp");
        if !index.is_file() || std::fs::read_to_string(&stamped).ok().as_deref() != Some(&stamp) {
            eprintln!(
                "art: reading the prefabs and materials inside {} (once per pack, then cached)",
                package.display()
            );
            read_package(package, dir)?;
            fsx::write(&stamped, &stamp)?;
        }
        let paths = fsx::read_to_string(&index)?
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(guid, path)| (guid.to_owned(), path.to_owned()))
            .collect();
        Ok(Self {
            dir: dir.to_path_buf(),
            paths,
            mentions: RefCell::new(None),
        })
    }

    /// The bytes of one asset, if this package carries them and they were
    /// taken out.
    pub fn file(&self, guid: &str) -> Option<PathBuf> {
        let path = self.dir.join("raw").join(guid).join("asset");
        path.is_file().then_some(path)
    }

    fn text(&self, guid: &str) -> Option<String> {
        std::fs::read_to_string(self.file(guid)?).ok()
    }

    /// The GUID of the mesh an asset is: by its Unity path where the
    /// manifest gives one, and otherwise by file name, when exactly one
    /// model in the package has it.
    pub fn mesh(&self, file_name: &str, unity: Option<&str>) -> Option<String> {
        if let Some(unity) = unity {
            return self
                .paths
                .iter()
                .find(|(_, path)| path.eq_ignore_ascii_case(unity))
                .map(|(guid, _)| guid.clone());
        }
        let mut found = self.paths.iter().filter(|(_, path)| {
            path.rsplit('/')
                .next()
                .is_some_and(|leaf| leaf.eq_ignore_ascii_case(file_name))
        });
        let first = found.next()?;
        found.next().is_none().then(|| first.0.clone())
    }

    /// **The prefab that dresses a mesh**: one that mentions the mesh and
    /// is named after it, or failing that the only one that mentions it.
    pub fn prefab(&self, mesh: &str, stem: &str) -> Option<(String, String)> {
        let mut mentions = self.mentions.borrow_mut();
        let mentions = mentions.get_or_insert_with(|| self.index_mentions());
        let candidates = mentions.get(mesh)?;
        let named = candidates.iter().find(|guid| {
            self.paths[*guid]
                .rsplit('/')
                .next()
                .and_then(|leaf| leaf.rsplit_once('.'))
                .is_some_and(|(leaf, _)| leaf.eq_ignore_ascii_case(stem))
        });
        let chosen = named.or_else(|| (candidates.len() == 1).then(|| &candidates[0]))?;
        Some((chosen.clone(), self.paths[chosen].clone()))
    }

    fn index_mentions(&self) -> BTreeMap<String, Vec<String>> {
        let mut mentions: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (prefab, _) in self
            .paths
            .iter()
            .filter(|(_, path)| has_extension(path, &["prefab"]))
        {
            let Some(text) = self.text(prefab) else {
                continue;
            };
            let mut seen: Vec<String> = Vec::new();
            for piece in text.split("guid:").skip(1) {
                let candidate: String = piece
                    .trim_start()
                    .chars()
                    .take_while(char::is_ascii_hexdigit)
                    .collect();
                if candidate.len() == 32 && !seen.contains(&candidate) {
                    seen.push(candidate);
                }
            }
            for guid in seen {
                mentions.entry(guid).or_default().push(prefab.clone());
            }
        }
        mentions
    }

    /// **One mesh's dressing, resolved.**
    ///
    /// `declared` is the manifest's `texture`, and it paints every slot
    /// [`declared_wins`] gives it — a colourway of the slot's own atlas,
    /// or a tiling texture over a tiling texture — with a declared
    /// `emissive` beside it on those slots. Every other slot is the
    /// prefab's.
    pub fn dress(
        &self,
        prefab: &(String, String),
        declared: Option<&Picture>,
        declared_emissive: Option<&Picture>,
        hash: &dyn Fn(&Path) -> Result<String, String>,
    ) -> Result<Option<Dressing>, String> {
        let Some(text) = self.text(&prefab.0) else {
            return Ok(None);
        };
        let picture = |guid: &Option<String>| -> Result<Option<Picture>, String> {
            let Some(guid) = guid else {
                return Ok(None);
            };
            if !self
                .paths
                .get(guid)
                .is_some_and(|path| has_extension(path, &IMAGES))
            {
                return Ok(None);
            }
            let Some(from) = self.file(guid) else {
                return Ok(None);
            };
            let digest = hash(&from)?;
            // Staged under the name Unity gives it rather than `asset`,
            // so the stage directory and the report read as files.
            let name = self.paths[guid].rsplit('/').next().unwrap_or(guid);
            let named = from.with_file_name(name);
            if !named.is_file() {
                fsx::copy(&from, &named)?;
            }
            Ok(Some(Picture {
                from: named,
                digest,
            }))
        };
        let mut renderers = Vec::new();
        let mut anything = false;
        for renderer in self::renderers(&text) {
            let mut slots = Vec::new();
            for material in &renderer.materials {
                let Some(text) = material.as_ref().and_then(|guid| self.text(guid)) else {
                    slots.push(None);
                    continue;
                };
                let unity = self::material(&text);
                let mut albedo = picture(&unity.albedo)?;
                let mut emissive = picture(&unity.emission)?;
                if let (Some(declared), Some(prefab)) = (declared, &albedo) {
                    if declared_wins(&declared.name(), &prefab.name()) {
                        albedo = Some(declared.clone());
                        if let Some(declared_emissive) = declared_emissive {
                            emissive = Some(declared_emissive.clone());
                        }
                    }
                }
                if unity.glow.is_some() {
                    // A neon's light is its own paint, whichever atlas
                    // won the paint: never the declared emissive atlas,
                    // which is laid out for the pack's lamps.
                    emissive.clone_from(&albedo);
                }
                let colour = if albedo.is_none() { unity.colour } else { None };
                if albedo.is_none() && colour.is_none() {
                    slots.push(None);
                    continue;
                }
                anything = true;
                slots.push(Some(Slot {
                    material: unity.name,
                    albedo,
                    colour,
                    emissive,
                    glow: unity.glow,
                }));
            }
            renderers.push(Dressed {
                name: renderer.name,
                root: renderer.root,
                slots,
            });
        }
        Ok(anything.then(|| Dressing {
            prefab: prefab.1.clone(),
            renderers,
        }))
    }
}

/// A package's size and modification time, as one line.
fn stamp(package: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(package)
        .map_err(|err| format!("cannot read {}: {err}", package.display()))?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());
    Ok(format!("{} {modified}\n", meta.len()))
}

fn has_extension(path: &str, extensions: &[&str]) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| extensions.iter().any(|one| one.eq_ignore_ascii_case(ext)))
}

/// **The four passes**: a listing, every `pathname`, every prefab and
/// material, and every image a material names. Each extraction is one `tar -xf`
/// handed its members by `-T`, because a tar is a stream and naming
/// members on the command line in batches would decompress the package
/// once per batch.
fn read_package(package: &Path, dir: &Path) -> Result<(), String> {
    fsx::remove_dir_all(dir)?;
    let raw = dir.join("raw");
    fsx::create_dir_all(&raw)?;
    let listing = tar(Command::new("tar").arg("-tf").arg(package), package)?;
    // GUID to the exact member names the archive spells, so a package
    // that wraps everything in `./` is read as readily as one that does
    // not.
    let mut members: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for line in listing.lines().map(str::trim_end) {
        let mut parts = line.trim_end_matches('/').rsplit('/');
        let (Some(leaf), Some(guid)) = (parts.next(), parts.next()) else {
            continue;
        };
        if guid.len() == 32 && guid.chars().all(|c| c.is_ascii_hexdigit()) {
            members
                .entry(guid.to_owned())
                .or_default()
                .insert(leaf.to_owned(), line.to_owned());
        }
    }
    let take = |names: Vec<&String>, what: &str| -> Result<(), String> {
        if names.is_empty() {
            return Ok(());
        }
        let list = dir.join(format!("{what}.txt"));
        let mut text = String::new();
        for name in &names {
            let _ = writeln!(text, "{name}");
        }
        fsx::write(&list, &text)?;
        tar(
            Command::new("tar")
                .arg("-xf")
                .arg(package)
                .arg("-C")
                .arg(&raw)
                .arg("-T")
                .arg(&list),
            package,
        )?;
        std::fs::remove_file(&list).map_err(|err| format!("cannot clear {}: {err}", list.display()))
    };
    take(
        members
            .values()
            .filter_map(|one| one.get("pathname"))
            .collect(),
        "pathnames",
    )?;
    let mut paths: BTreeMap<String, String> = BTreeMap::new();
    for (guid, inside) in &members {
        if !inside.contains_key("asset") {
            continue;
        }
        let file = raw.join(guid).join("pathname");
        if let Ok(text) = std::fs::read_to_string(&file) {
            let path = text.lines().next().unwrap_or("").trim().replace('\\', "/");
            if !path.is_empty() {
                paths.insert(guid.clone(), path);
            }
        }
    }
    let asset = |guid: &String| members.get(guid).and_then(|one| one.get("asset"));
    take(
        paths
            .iter()
            .filter(|(_, path)| has_extension(path, &["prefab", "mat"]))
            .filter_map(|(guid, _)| asset(guid))
            .collect(),
        "assets",
    )?;
    let mut images: Vec<&String> = Vec::new();
    for (guid, _) in paths
        .iter()
        .filter(|(_, path)| has_extension(path, &["mat"]))
    {
        let Ok(text) = std::fs::read_to_string(raw.join(guid).join("asset")) else {
            continue;
        };
        let unity = material(&text);
        for image in [unity.albedo, unity.emission].into_iter().flatten() {
            if paths
                .get(&image)
                .is_some_and(|path| has_extension(path, &IMAGES))
            {
                if let Some(member) = asset(&image) {
                    if !images.contains(&member) {
                        images.push(member);
                    }
                }
            }
        }
    }
    take(images, "images")?;
    let mut index = String::new();
    for (guid, path) in &paths {
        let _ = writeln!(index, "{guid}\t{path}");
    }
    fsx::write(&dir.join(INDEX), &index)
}

fn tar(command: &mut Command, package: &Path) -> Result<String, String> {
    let output = command
        .output()
        .map_err(|err| format!("cannot run tar: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "tar could not read {}: {}",
            package.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESH: &str = "b36c0970a0380b24faee590eba161f04";
    const ATLAS_MAT: &str = "2a5e4e6d34099fb438c3e89a80ddc457";
    const WALL_MAT: &str = "0af0d17455d6fc74e98a32aaaa0e4eca";
    const GLASS_MAT: &str = "07c07dd8965e2da41af69c90756be953";

    /// The prefab variant POLYGON Sci-Fi Horror ships for
    /// `SM_Bld_Wall_Window_02`, cut to the lines that matter — including
    /// the target reference that wraps onto a second line, as Unity
    /// writes it.
    fn variant() -> String {
        let modification = |target: &str, index: usize, material: &str| {
            format!(
                "    - target: {{fileID: {target}, guid: {MESH},\n        type: 3}}\n      \
                 propertyPath: m_Materials.Array.data[{index}]\n      value: \n      \
                 objectReference: {{fileID: 2100000, guid: {material}, type: 2}}\n"
            )
        };
        format!(
            "%YAML 1.1\n--- !u!1001 &1775641760844018598\nPrefabInstance:\n  m_Modification:\n    \
             m_Modifications:\n    - target: {{fileID: -8679921383154817045, guid: {MESH},\n        \
             type: 3}}\n      propertyPath: m_LocalPosition.x\n      value: 0\n      \
             objectReference: {{fileID: 0}}\n{}{}{}{}    m_RemovedComponents: []\n  \
             m_SourcePrefab: {{fileID: 100100000, guid: {MESH}, type: 3}}\n",
            modification("-7511558181221131132", 0, ATLAS_MAT),
            modification("-7511558181221131132", 1, WALL_MAT),
            modification("-7511558181221131132", 2, WALL_MAT),
            modification("7277632893442934208", 0, GLASS_MAT),
        )
    }

    /// **A prefab variant's material overrides are read as renderers,
    /// slot by slot.** The whole fix rests on this: the wall's tiling
    /// slots are slots 1 and 2 of the root renderer, and the glass is a
    /// second renderer of one slot.
    #[test]
    fn a_variants_material_overrides_are_read_slot_by_slot() {
        let found = renderers(&variant());
        assert_eq!(
            found,
            [
                Renderer {
                    name: None,
                    root: true,
                    materials: vec![
                        Some(ATLAS_MAT.to_owned()),
                        Some(WALL_MAT.to_owned()),
                        Some(WALL_MAT.to_owned())
                    ],
                },
                Renderer {
                    name: None,
                    root: false,
                    materials: vec![Some(GLASS_MAT.to_owned())],
                },
            ]
        );
    }

    /// **A plain prefab's renderers come with their objects' names**, and
    /// the root is the one whose transform has no father — the shape the
    /// Generic kit's prefabs take.
    #[test]
    fn a_plain_prefabs_renderers_come_with_their_names() {
        let prefab = format!(
            "--- !u!1 &10\nGameObject:\n  m_Name: SM_Bld_Base_Wall_01\n\
             --- !u!4 &11\nTransform:\n  m_GameObject: {{fileID: 10}}\n  m_Father: {{fileID: 0}}\n\
             --- !u!23 &12\nMeshRenderer:\n  m_GameObject: {{fileID: 10}}\n  m_Materials:\n  \
             - {{fileID: 2100000, guid: {WALL_MAT}, type: 2}}\n  - {{fileID: 0}}\n  \
             m_StaticBatchInfo:\n\
             --- !u!1 &20\nGameObject:\n  m_Name: SM_Bld_Base_Wall_01_Glass\n\
             --- !u!4 &21\nTransform:\n  m_GameObject: {{fileID: 20}}\n  m_Father: {{fileID: 11}}\n\
             --- !u!23 &22\nMeshRenderer:\n  m_GameObject: {{fileID: 20}}\n  m_Materials:\n  \
             - {{fileID: 2100000, guid: {GLASS_MAT}, type: 2}}\n"
        );
        let found = renderers(&prefab);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert_eq!(found[0].name.as_deref(), Some("SM_Bld_Base_Wall_01"));
        assert!(found[0].root);
        assert_eq!(found[0].materials, [Some(WALL_MAT.to_owned()), None]);
        assert_eq!(found[1].name.as_deref(), Some("SM_Bld_Base_Wall_01_Glass"));
        assert!(!found[1].root);
    }

    /// **A material's emission map counts only when emission is on.**
    /// Synty's shader keeps the map assigned and switches it with
    /// `_Enable_Emission`, so a map alone would light faces the pack
    /// leaves dark.
    #[test]
    fn an_emission_map_counts_only_when_emission_is_on() {
        let mat = |enabled: &str| {
            format!(
                "--- !u!21 &2100000\nMaterial:\n  m_Name: PolygonSciFiHorror_01_A\n  \
                 m_SavedProperties:\n    m_TexEnvs:\n    - _Albedo_Map:\n        \
                 m_Texture: {{fileID: 2800000, guid: {ATLAS_MAT}, type: 3}}\n    - _Emission_Map:\n        \
                 m_Texture: {{fileID: 2800000, guid: {WALL_MAT}, type: 3}}\n    m_Floats:\n    \
                 - _Enable_Emission: {enabled}\n    m_Colors:\n    - _BaseColor: {{r: 1, g: 0.5, b: 0.25, a: 0}}\n"
            )
        };
        let lit = material(&mat("1"));
        assert_eq!(lit.name, "PolygonSciFiHorror_01_A");
        assert_eq!(lit.albedo.as_deref(), Some(ATLAS_MAT));
        assert_eq!(lit.emission.as_deref(), Some(WALL_MAT));
        assert_eq!(lit.colour, Some([1.0, 0.5, 0.25]));
        assert_eq!(material(&mat("0")).emission, None);
        assert_eq!(lit.glow, None);
    }

    /// **A casino neon burns its own paint.** The neon shader's albedo is
    /// `_AlbedoMap` and its `_Emission` is a chase pattern on the second
    /// UV set, so the light is the albedo, at the shader's brightness.
    #[test]
    fn a_casino_neon_burns_its_own_paint() {
        let neon = format!(
            "--- !u!21 &2100000\nMaterial:\n  m_Name: Neon_Mat_02\n  \
             m_SavedProperties:\n    m_TexEnvs:\n    - _AlbedoMap:\n        \
             m_Texture: {{fileID: 2800000, guid: {ATLAS_MAT}, type: 3}}\n    - _Emission:\n        \
             m_Texture: {{fileID: 2800000, guid: {WALL_MAT}, type: 3}}\n    m_Floats:\n    \
             - _Brightness: 3.74\n    - _Saturation: 2\n    m_Colors:\n    - _Tint: {{r: 1, g: 0, b: 0.98, a: 0}}\n"
        );
        let lit = material(&neon);
        assert_eq!(lit.albedo.as_deref(), Some(ATLAS_MAT));
        assert_eq!(lit.emission.as_deref(), Some(ATLAS_MAT));
        assert_eq!(lit.glow, Some(3.74));
    }

    /// **A colourway is one family and a tiling texture is another.** The
    /// rule that keeps a manifest's chosen colourway on the atlas slots
    /// without repainting the wall beside them.
    #[test]
    fn a_colourway_is_one_family_and_a_tiling_texture_another() {
        assert_eq!(
            family("PolygonSciFiHorror_01_A.png"),
            family("PolygonSciFiHorror_02_B.png")
        );
        assert_eq!(family("Wall_01.png"), family("Wall_01_Alt_03.png"));
        assert_ne!(family("Wall_01.png"), family("PolygonSciFiHorror_01_A.png"));
        assert_ne!(family("Generic_01_A.png"), family("Generic_Brick.png"));
    }

    /// **The declaration paints where it can be right, and nowhere
    /// else.** A colourway of the slot's own atlas, and a tiling texture
    /// over a tiling texture, are the manifest's to choose — the ship
    /// re-skins the Generic kit's plaster with `Wall_01.png` — but an
    /// atlas over a tiling slot, a tiling texture over an atlas slot, or
    /// one pack's atlas over another's, samples a picture through UVs
    /// drawn for a different one: the atlas noise on every Horror wall.
    #[test]
    fn the_declaration_paints_where_it_can_be_right_and_nowhere_else() {
        let atlas = "PolygonSciFiHorror_01_A.png";
        assert!(declared_wins("PolygonSciFiHorror_02_B.png", atlas));
        assert!(declared_wins("Wall_01.png", "Generic_Plaster.png"));
        assert!(!declared_wins(atlas, "Wall_01.png"));
        assert!(!declared_wins("Wall_01.png", "Generic_01_A.png"));
        assert!(!declared_wins(atlas, "Generic_01_A.png"));
        assert!(is_atlas("PolygonApocalypseWasteland_Texture_05_B.png"));
        assert!(!is_atlas("Screen_01.png"));
        assert!(!is_atlas("Trims_01_Alt_02.png"));
    }

    fn picture(name: &str, digest: char) -> Picture {
        Picture {
            from: PathBuf::from(format!("/cache/{name}")),
            digest: digest.to_string().repeat(64),
        }
    }

    fn dressing(wall: Picture) -> Dressing {
        Dressing {
            prefab: "Assets/Synty/SM_Bld_Wall_Window_02.prefab".to_owned(),
            renderers: vec![Dressed {
                name: None,
                root: true,
                slots: vec![
                    Some(Slot {
                        material: "PolygonSciFiHorror_01_A".to_owned(),
                        albedo: Some(picture("PolygonSciFiHorror_01_A.png", 'a')),
                        colour: None,
                        emissive: Some(picture("PolygonSciFiHorror_Emissive_01_A.png", 'e')),
                        glow: None,
                    }),
                    Some(Slot {
                        material: "Wall_01".to_owned(),
                        albedo: Some(wall),
                        colour: None,
                        emissive: None,
                        glow: None,
                    }),
                ],
            }],
        }
    }

    /// **An extra image the conversion reads is in the recipe, by
    /// content.** The wall texture changing — a pack update, or the
    /// prefab pointing at another — is a different conversion, and the
    /// same texture found at another path on another machine is not.
    #[test]
    fn an_extra_image_is_in_the_recipe_by_content_not_by_path() {
        let one = dressing(picture("Wall_01.png", 'w'));
        let moved = dressing(Picture {
            from: PathBuf::from("/elsewhere/Wall_01.png"),
            digest: "w".repeat(64),
        });
        let changed = dressing(picture("Wall_01.png", 'x'));
        assert_eq!(one.recipe(), moved.recipe());
        assert_ne!(one.recipe(), changed.recipe());
        assert_eq!(one.pictures().len(), 3);
    }

    /// **The plan names every slot, and an empty one as `null`**, so the
    /// script's slot index is the prefab's slot index.
    #[test]
    fn the_plan_keeps_slot_positions() {
        let mut one = dressing(picture("Wall_01.png", 'w'));
        one.renderers[0].slots.insert(1, None);
        let plan = one.plan(&|picture| PathBuf::from("/stage").join(picture.name()));
        let parsed = crate::json::parse(&plan).expect("the plan is JSON");
        let slots = parsed
            .get("renderers")
            .and_then(|all| all.at(0))
            .and_then(|renderer| renderer.get("slots"))
            .expect("slots");
        assert!(
            matches!(slots.at(1), Some(crate::json::Json::Null)),
            "{plan}"
        );
        assert_eq!(
            slots
                .at(2)
                .and_then(|slot| slot.get("material"))
                .and_then(crate::json::Json::text),
            Some("Wall_01")
        );
    }
}
