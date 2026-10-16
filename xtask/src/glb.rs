//! **Every image once: a converted `.glb` points at its textures, and
//! does not carry them.**
//!
//! Blender embeds every image a mesh uses in the `.glb` it writes, and
//! Bevy uploads every embedded image as a texture of its own. A Synty
//! pack paints hundreds of meshes from one 4096² atlas, so a scene of
//! forty bought props held forty copies of the same 64 MiB picture on the
//! GPU — the ship alone came to about four gigabytes, and a port scene
//! ran a ten-gigabyte card out of memory.
//!
//! So after the converter writes a `.glb`, [`share_textures`] takes each
//! embedded image out into `tex/<digest>.<ext>` beside `glb/` — named by
//! the SHA-256 of its bytes, so the same picture written by forty
//! conversions is one file — rewrites the image to name it by a relative
//! `uri`, and drops its bytes from the binary chunk. Bevy's glTF loader
//! loads a `uri` image through the `AssetServer`, which hands back one
//! handle per path; one path is one texture on the GPU, however many
//! scenes use it.
//!
//! A file that is not a binary glTF — a stand-in converter's copy, an
//! `FBX2glTF` that writes `.gltf` — is left exactly as it is.

use std::path::Path;

use crate::fsx;
use crate::json::{self, Json};
use crate::sha256;

const MAGIC: &[u8; 4] = b"glTF";
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BIN_CHUNK: u32 = 0x004E_4942;

/// Where the shared textures sit, relative to a `.glb` in `glb/`.
pub const FROM_GLB: &str = "../tex/";

/// One binary glTF, split into its two chunks.
struct Glb {
    json: Json,
    bin: Vec<u8>,
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn read(bytes: &[u8]) -> Result<Option<Glb>, String> {
    if bytes.get(..4) != Some(MAGIC.as_slice()) {
        return Ok(None);
    }
    let mut at = 12;
    let mut json = None;
    let mut bin = Vec::new();
    while at + 8 <= bytes.len() {
        let length = u32_at(bytes, at).ok_or("a chunk header cut short")? as usize;
        let kind = u32_at(bytes, at + 4).ok_or("a chunk header cut short")?;
        let body = bytes
            .get(at + 8..at + 8 + length)
            .ok_or("a chunk longer than the file")?;
        match kind {
            JSON_CHUNK => {
                let text =
                    std::str::from_utf8(body).map_err(|_| "a JSON chunk that is not UTF-8")?;
                json = Some(json::parse(text.trim_end_matches([' ', '\0']))?);
            }
            BIN_CHUNK if bin.is_empty() => bin = body.to_vec(),
            _ => {}
        }
        at += 8 + length;
    }
    Ok(json.map(|json| Glb { json, bin }))
}

fn write(glb: &Glb) -> Vec<u8> {
    let mut text = glb.json.write().into_bytes();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut bin = glb.bin.clone();
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let length = |bytes: &[u8]| u32::try_from(bytes.len()).expect("a glb under 4 GiB");
    let mut out = Vec::with_capacity(28 + text.len() + bin.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&2u32.to_le_bytes());
    let total = 12 + 8 + text.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
    out.extend_from_slice(
        &u32::try_from(total)
            .expect("a glb under 4 GiB")
            .to_le_bytes(),
    );
    out.extend_from_slice(&length(&text).to_le_bytes());
    out.extend_from_slice(&JSON_CHUNK.to_le_bytes());
    out.extend_from_slice(&text);
    if !bin.is_empty() {
        out.extend_from_slice(&length(&bin).to_le_bytes());
        out.extend_from_slice(&BIN_CHUNK.to_le_bytes());
        out.extend_from_slice(&bin);
    }
    out
}

fn extension(mime: Option<&str>) -> &'static str {
    match mime {
        Some("image/jpeg") => "jpg",
        Some("image/ktx2") => "ktx2",
        Some("image/webp") => "webp",
        _ => "png",
    }
}

/// **Take every embedded image of `glb` out into `textures`, and point
/// the file at it.** Hands back the shared files it names, whether this
/// call wrote them or found them already there.
pub fn share_textures(glb: &Path, textures: &Path) -> Result<Vec<String>, String> {
    let bytes =
        std::fs::read(glb).map_err(|err| format!("cannot read {}: {err}", glb.display()))?;
    let Some(mut parsed) = read(&bytes).map_err(|why| format!("{}: {why}", glb.display()))? else {
        return Ok(Vec::new());
    };
    let shared = externalise(&mut parsed, &mut |name, data| {
        let path = textures.join(name);
        if !path.is_file() {
            fsx::create_dir_all(textures)?;
            // Written beside and renamed, so a run that dies half way
            // through never leaves a truncated picture under a digest
            // that says it is whole. The partial is named for this thread,
            // since `resolve` converts several meshes at once and two of
            // them can carry the same picture.
            let partial = textures.join(format!(
                "{name}.{}-{:?}.partial",
                std::process::id(),
                std::thread::current().id()
            ));
            std::fs::write(&partial, data)
                .map_err(|err| format!("cannot write {}: {err}", partial.display()))?;
            if let Err(err) = std::fs::rename(&partial, &path) {
                // Another thread got the same picture there first.
                let _ = std::fs::remove_file(&partial);
                if !path.is_file() {
                    return Err(format!("cannot write {}: {err}", path.display()));
                }
            }
        }
        Ok(())
    })?;
    if !shared.is_empty() {
        std::fs::write(glb, write(&parsed))
            .map_err(|err| format!("cannot write {}: {err}", glb.display()))?;
    }
    Ok(shared)
}

/// **The shared textures a `.glb` names that are not on disk.** A cache
/// whose `tex/` was deleted and whose `glb/` was not would otherwise say
/// "already converted" about files that draw untextured.
pub fn missing_textures(glb: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(glb) else {
        return Vec::new();
    };
    let Ok(Some(parsed)) = read(&bytes) else {
        return Vec::new();
    };
    let Some(dir) = glb.parent() else {
        return Vec::new();
    };
    uris(&parsed.json)
        .into_iter()
        .filter(|uri| !dir.join(uri).is_file())
        .collect()
}

/// **The file names of the shared textures a `.glb` points at** — what a
/// skin's `from` is matched against. Empty for a file that does not read.
pub fn shared_textures(glb: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(glb) else {
        return Vec::new();
    };
    let Ok(Some(parsed)) = read(&bytes) else {
        return Vec::new();
    };
    uris(&parsed.json)
        .into_iter()
        .filter_map(|uri| uri.rsplit('/').next().map(str::to_owned))
        .collect()
}

/// **The `uri`s of the images a `.glb` names**, relative to the file
/// itself — what a bundle has to carry beside it. Empty for a file that
/// does not read.
pub fn texture_uris(glb: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(glb) else {
        return Vec::new();
    };
    let Ok(Some(parsed)) = read(&bytes) else {
        return Vec::new();
    };
    uris(&parsed.json)
}

fn uris(json: &Json) -> Vec<String> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(image) = json.get("images").and_then(|all| all.at(at)) {
        if let Some(uri) = image.get("uri").and_then(Json::text) {
            if !uri.starts_with("data:") {
                found.push(uri.to_owned());
            }
        }
        at += 1;
    }
    found
}

fn list_len(json: Option<&Json>) -> usize {
    match json {
        Some(Json::List(items)) => items.len(),
        _ => 0,
    }
}

/// The pure half of [`share_textures`]: move each `bufferView` image out
/// through `put(name, bytes)`, then rebuild the binary chunk without
/// those bytes and renumber every `bufferView` reference that is left.
/// Where [`externalise`] puts one image: its shared name and its bytes.
type Put<'a> = &'a mut dyn FnMut(&str, &[u8]) -> Result<(), String>;

fn externalise(glb: &mut Glb, put: Put) -> Result<Vec<String>, String> {
    let views = list_len(glb.json.get("bufferViews"));
    let mut dropped = vec![false; views];
    let mut shared = Vec::new();
    let images = list_len(glb.json.get("images"));
    for index in 0..images {
        let Some(image) = glb.json.get("images").and_then(|all| all.at(index)) else {
            continue;
        };
        let Some(view) = image.get("bufferView").and_then(Json::index) else {
            continue;
        };
        let mime = image
            .get("mimeType")
            .and_then(Json::text)
            .map(str::to_owned);
        let (offset, length) = view_span(&glb.json, view)?;
        let data = glb
            .bin
            .get(offset..offset + length)
            .ok_or("an image whose bytes run past the binary chunk")?;
        let name = format!("{}.{}", sha256::of_bytes(data), extension(mime.as_deref()));
        put(&name, data)?;
        if let Some(Json::List(all)) = glb.json.get_mut("images") {
            let image = &mut all[index];
            image.remove("bufferView");
            image.set("uri", Json::Text(format!("{FROM_GLB}{name}")));
        }
        dropped[view] = true;
        shared.push(name);
    }
    if shared.is_empty() {
        return Ok(shared);
    }
    // Any other user of a dropped view — an extension this does not know
    // reading image bytes for its own purposes — keeps it.
    for (index, drop) in dropped.iter_mut().enumerate() {
        if *drop && view_used_elsewhere(&glb.json, index) {
            *drop = false;
        }
    }
    compact(glb, &dropped)?;
    Ok(shared)
}

fn view_span(json: &Json, view: usize) -> Result<(usize, usize), String> {
    let view = json
        .get("bufferViews")
        .and_then(|all| all.at(view))
        .ok_or("an image naming a bufferView that is not there")?;
    if view.get("buffer").and_then(Json::index).unwrap_or(0) != 0 {
        return Err("an image in a buffer other than the binary chunk".to_owned());
    }
    let offset = view.get("byteOffset").and_then(Json::index).unwrap_or(0);
    let length = view
        .get("byteLength")
        .and_then(Json::index)
        .ok_or("a bufferView with no length")?;
    Ok((offset, length))
}

/// Whether anything but an image still names `view`: accessors (and
/// their sparse parts) are renumbered below; anything else is unknown and
/// keeps its bytes.
fn view_used_elsewhere(json: &Json, view: usize) -> bool {
    fn walk(json: &Json, view: usize, inside: &str) -> bool {
        match json {
            Json::Map(members) => members.iter().any(|(key, value)| {
                (key == "bufferView" && inside != "images" && value.index() == Some(view))
                    || walk(value, view, if inside.is_empty() { key } else { inside })
            }),
            Json::List(items) => items.iter().any(|item| walk(item, view, inside)),
            _ => false,
        }
    }
    walk(json, view, "")
}

/// Rebuild the binary chunk from the views that stay, each on a four-byte
/// boundary, and renumber every `bufferView` reference in the document.
fn compact(glb: &mut Glb, dropped: &[bool]) -> Result<(), String> {
    let mut renumber: Vec<Option<usize>> = Vec::with_capacity(dropped.len());
    let mut bin = Vec::new();
    let mut kept = Vec::new();
    let Some(Json::List(views)) = glb.json.get("bufferViews") else {
        return Ok(());
    };
    for (index, view) in views.iter().enumerate() {
        if dropped[index] {
            renumber.push(None);
            continue;
        }
        let (offset, length) = view_span(&glb.json, index)?;
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let mut view = clone(view);
        view.set("byteOffset", Json::Number(bin.len() as f64));
        bin.extend_from_slice(
            glb.bin
                .get(offset..offset + length)
                .ok_or("a bufferView whose bytes run past the binary chunk")?,
        );
        renumber.push(Some(kept.len()));
        kept.push(view);
    }
    glb.json.set("bufferViews", Json::List(kept));
    renumber_views(&mut glb.json, &renumber);
    if let Some(Json::List(buffers)) = glb.json.get_mut("buffers") {
        if let Some(first) = buffers.first_mut() {
            first.set("byteLength", Json::Number(bin.len() as f64));
        }
    }
    glb.bin = bin;
    Ok(())
}

fn renumber_views(json: &mut Json, renumber: &[Option<usize>]) {
    match json {
        Json::Map(members) => {
            for (key, value) in members.iter_mut() {
                if key == "bufferView" {
                    if let Some(new) = value
                        .index()
                        .and_then(|old| renumber.get(old).copied().flatten())
                    {
                        *value = Json::Number(new as f64);
                    }
                } else if key != "bufferViews" {
                    renumber_views(value, renumber);
                }
            }
        }
        Json::List(items) => {
            for item in items {
                renumber_views(item, renumber);
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------------- slimming --

const FLOAT: usize = 5126;
const UNSIGNED_SHORT: f64 = 5123.0;

/// **The same mesh in fewer bytes, as Bevy 0.19 reads it**, or `None`
/// for a file this does not understand well enough to touch (it is then
/// shipped as converted).
///
/// Two things, both lossless as far as anything the game draws:
///
/// - **Attributes nothing reads are dropped**: every `TEXCOORD_n` past
///   the first when no texture in the file names `texCoord` n (Bevy
///   reads a second UV set only for lightmaps and for a texture that
///   asks for it, and this game bakes no lightmaps), and every
///   `COLOR_n` past the first (Bevy's loader maps `COLOR_0` alone).
/// - **The first UV set is stored as normalised 16-bit integers** where
///   every coordinate is inside `[0, 1]`: core glTF 2.0 allows it with no
///   extension, Bevy's loader widens it back to `f32` on load
///   (`into_tex_coord_values`), and one step is 1/65535 — a sixty-fourth
///   of a texel on a 1024² atlas.
///
/// Positions and normals stay `f32`: storing them smaller is
/// `KHR_mesh_quantization`, which Bevy 0.19's loader does not support.
#[must_use]
pub fn slim(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut glb = read(bytes).ok()??;
    slim_glb(&mut glb)?;
    Some(write(&glb))
}

/// Whether every view is read by exactly one accessor and nothing but
/// mesh primitives reads an accessor: the shape Blender writes, and the
/// only one [`slim_glb`] rebuilds.
fn plain_enough(json: &Json) -> Option<()> {
    for refusal in ["skins", "animations", "extensionsRequired"] {
        if json.get(refusal).is_some() {
            return None;
        }
    }
    if list_len(json.get("buffers")) > 1 {
        return None;
    }
    let mut seen = Vec::new();
    let Some(Json::List(accessors)) = json.get("accessors") else {
        return None;
    };
    for accessor in accessors {
        if accessor.get("sparse").is_some() {
            return None;
        }
        let view = accessor.get("bufferView")?.index()?;
        if seen.contains(&view) {
            return None;
        }
        seen.push(view);
    }
    // Every view is some accessor's: none is an image still embedded, or
    // anything else this would drop without knowing.
    if seen.len() != list_len(json.get("bufferViews")) {
        return None;
    }
    for mesh in list(json.get("meshes")) {
        for primitive in list(mesh.get("primitives")) {
            if primitive.get("targets").is_some() {
                return None;
            }
        }
    }
    Some(())
}

fn list(json: Option<&Json>) -> &[Json] {
    match json {
        Some(Json::List(items)) => items,
        _ => &[],
    }
}

/// Every `texCoord` any texture reference in the document names.
fn uv_sets_named(json: &Json, out: &mut Vec<usize>) {
    match json {
        Json::Map(members) => {
            for (key, value) in members {
                if key == "texCoord" {
                    out.extend(value.index());
                } else {
                    uv_sets_named(value, out);
                }
            }
        }
        Json::List(items) => items.iter().for_each(|item| uv_sets_named(item, out)),
        _ => {}
    }
}

/// Whether a primitive attribute is one nothing reads.
fn unread(name: &str, uv_sets: &[usize]) -> bool {
    let set = |prefix: &str| {
        name.strip_prefix(prefix)
            .and_then(|n| n.parse::<usize>().ok())
    };
    set("TEXCOORD_").is_some_and(|n| n > 0 && !uv_sets.contains(&n))
        || set("COLOR_").is_some_and(|n| n > 0)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn slim_glb(glb: &mut Glb) -> Option<()> {
    plain_enough(&glb.json)?;
    let mut uv_sets = Vec::new();
    uv_sets_named(&glb.json, &mut uv_sets);

    // Which accessors stay, and which hold a first UV set.
    let accessor_count = list_len(glb.json.get("accessors"));
    let mut kept = vec![false; accessor_count];
    let mut first_uv = vec![false; accessor_count];
    for mesh in list(glb.json.get("meshes")) {
        for primitive in list(mesh.get("primitives")) {
            if let Some(Json::Map(attributes)) = primitive.get("attributes") {
                for (name, accessor) in attributes {
                    let at = accessor.index().filter(|&at| at < accessor_count)?;
                    if !unread(name, &uv_sets) {
                        kept[at] = true;
                    }
                    if name == "TEXCOORD_0" {
                        first_uv[at] = true;
                    }
                }
            }
            if let Some(indices) = primitive.get("indices") {
                kept[indices.index().filter(|&at| at < accessor_count)?] = true;
            }
        }
    }

    // The new accessors and views, one view each, and the new chunk.
    let accessors = list(glb.json.get("accessors"));
    let mut new_accessors = Vec::new();
    let mut new_views = Vec::new();
    let mut renumber: Vec<Option<usize>> = vec![None; accessor_count];
    let mut bin = Vec::new();
    for (at, accessor) in accessors.iter().enumerate() {
        if !kept[at] {
            continue;
        }
        let view_at = accessor.get("bufferView")?.index()?;
        let view = glb.json.get("bufferViews")?.at(view_at)?;
        let (offset, length) = view_span(&glb.json, view_at).ok()?;
        let mut bytes = glb.bin.get(offset..offset + length)?.to_vec();
        let mut accessor = clone(accessor);
        let mut view = clone(view);
        if first_uv[at] {
            if let Some(narrow) = narrow_uvs(&accessor, &view, &bytes) {
                bytes = narrow;
                accessor.set("componentType", Json::Number(UNSIGNED_SHORT));
                accessor.set("normalized", Json::Bool(true));
                accessor.set("byteOffset", Json::Number(0.0));
                accessor.remove("min");
                accessor.remove("max");
                view.remove("byteStride");
            }
        }
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        view.set("byteOffset", Json::Number(bin.len() as f64));
        view.set("byteLength", Json::Number(bytes.len() as f64));
        bin.extend_from_slice(&bytes);
        accessor.set("bufferView", Json::Number(new_views.len() as f64));
        renumber[at] = Some(new_accessors.len());
        new_views.push(view);
        new_accessors.push(accessor);
    }
    // Point every primitive at the new numbering, without the unread.
    if let Some(Json::List(meshes)) = glb.json.get_mut("meshes") {
        for mesh in meshes {
            let Some(Json::List(primitives)) = mesh.get_mut("primitives") else {
                continue;
            };
            for primitive in primitives {
                if let Some(Json::Map(attributes)) = primitive.get_mut("attributes") {
                    attributes.retain(|(name, _)| !unread(name, &uv_sets));
                    for (_, accessor) in attributes.iter_mut() {
                        let new = renumber[accessor.index()?]?;
                        *accessor = Json::Number(new as f64);
                    }
                }
                if let Some(indices) = primitive.get_mut("indices") {
                    let new = renumber[indices.index()?]?;
                    *indices = Json::Number(new as f64);
                }
            }
        }
    }
    glb.json.set("accessors", Json::List(new_accessors));
    glb.json.set("bufferViews", Json::List(new_views));
    if let Some(Json::List(buffers)) = glb.json.get_mut("buffers") {
        if let Some(first) = buffers.first_mut() {
            first.set("byteLength", Json::Number(bin.len() as f64));
        }
    }
    glb.bin = bin;
    Some(())
}

/// A float `VEC2` accessor's values as normalised `u16`s, when every one
/// is inside `[0, 1]`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn narrow_uvs(accessor: &Json, view: &Json, bytes: &[u8]) -> Option<Vec<u8>> {
    if accessor.get("componentType")?.index()? != FLOAT
        || accessor.get("type")?.text()? != "VEC2"
        || accessor.get("normalized").is_some()
    {
        return None;
    }
    let count = accessor.get("count")?.index()?;
    let offset = accessor
        .get("byteOffset")
        .and_then(Json::index)
        .unwrap_or(0);
    let stride = view.get("byteStride").and_then(Json::index).unwrap_or(8);
    let mut out = Vec::with_capacity(count * 4);
    for n in 0..count {
        for k in 0..2 {
            let at = offset + n * stride + k * 4;
            let value = f32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?);
            if !(0.0..=1.0).contains(&value) {
                return None;
            }
            let short = (value * 65535.0).round() as u16;
            out.extend_from_slice(&short.to_le_bytes());
        }
    }
    Some(out)
}

fn clone(json: &Json) -> Json {
    match json {
        Json::Null => Json::Null,
        Json::Bool(value) => Json::Bool(*value),
        Json::Number(value) => Json::Number(*value),
        Json::Text(value) => Json::Text(value.clone()),
        Json::List(items) => Json::List(items.iter().map(clone).collect()),
        Json::Map(members) => Json::Map(
            members
                .iter()
                .map(|(key, value)| (key.clone(), clone(value)))
                .collect(),
        ),
    }
}

/// **What a converted file's surfaces would draw wrong**, one line per
/// fault, empty for a file that draws as its pack painted it (and for a
/// file that is not a binary glTF at all).
///
/// Every grey crate this pipeline ever shipped was a conversion that
/// succeeded: exit zero, a file of a plausible size, and a material that
/// named no picture, or a picture that was not there, or the colour atlas
/// wired into the wrong slot (`docs/ART_PIPELINE.md`, "The converter
/// contract, extended"). The converter refuses the first of those, but
/// only for the materials it can see while it runs; this reads the file
/// the game will load, after `tex/` and `drawn-1024/` have had their say,
/// and asks of every surface it draws:
///
/// - **it has a material**: a primitive with none draws the engine's
///   default, a flat grey;
/// - **its material is painted**: a colour texture, or a flat colour the
///   pack chose (glass, a lacquer). A material with neither — white, or
///   the importer's own 0.8 grey — is a material whose picture was lost;
/// - **every picture it names is there and has pixels**: a file in the
///   cache, whose PNG header gives it a size;
/// - **every picture is in the slot it was painted for**: the colour
///   atlas read as a normal map shades every face as if it were turned
///   away from its lamps (the Guild's shutter: 111 meshes did it), and
///   read as metal-and-roughness or occlusion it is noise;
/// - **every texture has the UV set it reads**: one with none samples
///   one texel for the whole mesh;
/// - **every vertex can be shaded** ([`geometry_faults`]): no number
///   that is not finite, and every normal (and tangent, where a file
///   carries them) of unit length.
pub fn surface_faults(glb: &Path) -> Vec<String> {
    // A file that is not there is the resolver's complaint, made where
    // it converts; this asks only what a file that is there would draw.
    let Ok(bytes) = std::fs::read(glb) else {
        return Vec::new();
    };
    let parsed = match read(&bytes) {
        Ok(Some(parsed)) => parsed,
        Ok(None) => return Vec::new(),
        Err(why) => return vec![why],
    };
    let dir = glb.parent().unwrap_or_else(|| Path::new("."));
    let mut out = faults(&parsed.json, &mut |uri| png_size(&dir.join(uri)));
    out.extend(geometry_faults(&parsed.json, &parsed.bin));
    out
}

/// **What in a file's vertices would shade as nothing**: one line per
/// attribute of a primitive that holds a number that is not finite, a
/// normal that is not of unit length, or a tangent with no direction or
/// a handedness that is not ±1.
///
/// These are the ways a face's own data can draw it black in this
/// renderer. A NaN anywhere in the lighting sum is a black pixel, and
/// `normalize` of a zero normal is a NaN; a broken tangent does the same
/// to a normal-mapped surface. What is *not* here, on purpose, is a face
/// whose texture coordinates all sit on one point. That is how the packs
/// paint flat colour — 537 of the 935 assets this machine's index names
/// carry such faces as bought — and it is what an `unletter` row of six numbers
/// does on purpose: a face sampling one texel draws that texel's colour,
/// lit like its neighbours. A locker side that once drew black after a
/// six-number row was a different boot of the game with its lamp on the
/// other side (`docs/ART_PIPELINE.md`, "`unletter` and `drop`").
///
/// Only float attributes are read (a normalised integer cannot be NaN),
/// and only through a buffer view of the file's own binary chunk, which
/// is every attribute Blender writes.
fn geometry_faults(json: &Json, bin: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut mesh = 0;
    while let Some(one) = json.get("meshes").and_then(|all| all.at(mesh)) {
        let mut prim = 0;
        while let Some(primitive) = one.get("primitives").and_then(|all| all.at(prim)) {
            if let Some(Json::Map(attributes)) = primitive.get("attributes") {
                for (name, at) in attributes {
                    let Some(values) = at.index().and_then(|at| floats(json, bin, at)) else {
                        continue;
                    };
                    let (width, rows) = values;
                    let place = format!("mesh {mesh} primitive {prim}'s {name}");
                    let wild = rows.iter().flatten().filter(|n| !n.is_finite()).count();
                    if wild > 0 {
                        out.push(format!(
                            "{place} holds {wild} number(s) that are not finite: a NaN in \
                             the shading draws its faces black"
                        ));
                        continue;
                    }
                    let length =
                        |row: &[f32]| row.iter().take(3).map(|n| n * n).sum::<f32>().sqrt();
                    let unit = |row: &[f32]| (length(row) - 1.0).abs() <= 0.01;
                    let bad = match (name.as_str(), width) {
                        ("NORMAL", 3) => rows.iter().filter(|row| !unit(row)).count(),
                        ("TANGENT", 4) => rows
                            .iter()
                            .filter(|row| !unit(row) || (row[3].abs() - 1.0).abs() > 0.01)
                            .count(),
                        _ => 0,
                    };
                    if bad > 0 {
                        out.push(format!(
                            "{place} has {bad} of {} vertices not of unit length (or a \
                             tangent's handedness not ±1): a zero one normalises to NaN and \
                             shades black",
                            rows.len()
                        ));
                    }
                }
            }
            prim += 1;
        }
        mesh += 1;
    }
    out
}

/// The rows of float accessor `at` of a parsed file, with its width
/// (`VEC3` is 3), or `None` for one that is not floats in the file's own
/// binary chunk, or that runs off its end.
fn floats(json: &Json, bin: &[u8], at: usize) -> Option<(usize, Vec<Vec<f32>>)> {
    const FLOAT: usize = 5126;
    let accessor = json.get("accessors")?.at(at)?;
    if accessor.get("componentType").and_then(Json::index)? != FLOAT {
        return None;
    }
    let width = match accessor.get("type").and_then(Json::text)? {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => return None,
    };
    let count = accessor.get("count").and_then(Json::index)?;
    let view = json
        .get("bufferViews")?
        .at(accessor.get("bufferView").and_then(Json::index)?)?;
    if view.get("buffer").and_then(Json::index).unwrap_or(0) != 0 {
        return None;
    }
    let start = view.get("byteOffset").and_then(Json::index).unwrap_or(0)
        + accessor
            .get("byteOffset")
            .and_then(Json::index)
            .unwrap_or(0);
    let stride = view
        .get("byteStride")
        .and_then(Json::index)
        .unwrap_or(4 * width);
    let mut rows = Vec::with_capacity(count);
    for row in 0..count {
        let base = start + row * stride;
        let one: Option<Vec<f32>> = (0..width)
            .map(|k| {
                let at = base + 4 * k;
                Some(f32::from_le_bytes(bin.get(at..at + 4)?.try_into().ok()?))
            })
            .collect();
        rows.push(one?);
    }
    Some((width, rows))
}

/// The width and height a PNG's header gives, or `None` for a file that
/// is not there or is not a PNG.
fn png_size(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read as _;
    let mut head = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    if &head[..8] != b"\x89PNG\r\n\x1a\n" || &head[12..16] != b"IHDR" {
        return None;
    }
    let be = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    Some((be(16), be(20)))
}

/// The texture slots a glTF material has, by name, in the order
/// [`faults`] reads them: the colour first.
const SLOTS: [&str; 5] = [
    "baseColorTexture",
    "metallicRoughnessTexture",
    "normalTexture",
    "occlusionTexture",
    "emissiveTexture",
];

/// One slot of `material`, by its name in [`SLOTS`].
fn slot<'a>(material: &'a Json, name: &str) -> Option<&'a Json> {
    match name {
        "baseColorTexture" | "metallicRoughnessTexture" => {
            material.get("pbrMetallicRoughness")?.get(name)
        }
        _ => material.get(name),
    }
}

/// Whether `material` is painted no colour at all: no colour picture,
/// and a colour factor that is white (the glTF default) or the
/// importer's 0.8 grey, on a surface that is not see-through.
///
/// A material its pack named glass is let off: Synty's glass is a Unity
/// shader the converter cannot carry, so a pane arrives as a flat tint —
/// and once, on the sixth medicine cabinet (`GlassSHD`), as flat white.
/// That is a pane drawn opaque, which is a different defect from a lost
/// picture, and it is said in `docs/ART_PIPELINE.md` rather than refused.
fn blank(material: &Json) -> bool {
    let glass = material
        .get("name")
        .and_then(Json::text)
        .is_some_and(|name| name.to_ascii_lowercase().contains("glass"));
    if glass
        || slot(material, "baseColorTexture").is_some()
        || material.get("alphaMode").and_then(Json::text) == Some("BLEND")
    {
        return false;
    }
    let factor: Vec<f64> = material
        .get("pbrMetallicRoughness")
        .and_then(|pbr| pbr.get("baseColorFactor"))
        .map_or_else(
            || vec![1.0; 3],
            |list| {
                (0..3)
                    .filter_map(|i| match list.at(i) {
                        Some(Json::Number(n)) => Some(*n),
                        _ => None,
                    })
                    .collect()
            },
        );
    factor.len() == 3
        && factor.iter().all(|c| (c - factor[0]).abs() < 1e-3)
        && ((factor[0] - 1.0).abs() < 1e-3 || (factor[0] - 0.8).abs() < 1e-3)
}

/// The pure half of [`surface_faults`]: `size(uri)` answers for a shared
/// picture what its file says its size is.
fn faults(json: &Json, size: &mut dyn FnMut(&str) -> Option<(u32, u32)>) -> Vec<String> {
    let mut out = Vec::new();
    let image_of = |texture: &Json| -> Option<usize> {
        let at = texture.get("index").and_then(Json::index)?;
        json.get("textures")?.at(at)?.get("source")?.index()
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut mesh = 0;
    while let Some(one) = json.get("meshes").and_then(|all| all.at(mesh)) {
        let mut prim = 0;
        while let Some(primitive) = one.get("primitives").and_then(|all| all.at(prim)) {
            prim += 1;
            let Some(at) = primitive.get("material").and_then(Json::index) else {
                out.push(format!(
                    "mesh {mesh} has a primitive with no material: it draws the engine's \
                     default grey"
                ));
                continue;
            };
            let Some(material) = json.get("materials").and_then(|all| all.at(at)) else {
                out.push(format!(
                    "mesh {mesh} names material {at}, which is not there"
                ));
                continue;
            };
            let what = material.get("name").and_then(Json::text).map_or_else(
                || format!("material {at}"),
                |name| format!("material `{name}`"),
            );
            for name in SLOTS {
                let Some(texture) = slot(material, name) else {
                    continue;
                };
                let set = texture.get("texCoord").and_then(Json::index).unwrap_or(0);
                if primitive
                    .get("attributes")
                    .and_then(|all| all.get(&format!("TEXCOORD_{set}")))
                    .is_none()
                {
                    out.push(format!(
                        "{what}'s {name} reads UV set {set}, which mesh {mesh} does not \
                         have: one texel for the whole surface"
                    ));
                }
            }
            if !seen.insert(at) {
                continue;
            }
            let colour = slot(material, "baseColorTexture").and_then(image_of);
            for name in &SLOTS[1..4] {
                if colour.is_some() && slot(material, name).and_then(image_of) == colour {
                    out.push(format!(
                        "{what} wears its colour picture as its {name}: an albedo read as \
                         something else"
                    ));
                }
            }
            if blank(material) {
                out.push(format!(
                    "{what} has no colour picture and no colour of its own: it draws flat \
                     white or grey"
                ));
            }
            for name in SLOTS {
                let Some(uri) = slot(material, name)
                    .and_then(image_of)
                    .and_then(|image| json.get("images")?.at(image)?.get("uri"))
                    .and_then(Json::text)
                else {
                    continue;
                };
                if uri.starts_with("data:") {
                    continue;
                }
                match size(uri) {
                    None => out.push(format!(
                        "{what}'s {name} names {uri}, which is not there or is not a PNG"
                    )),
                    Some((0, _) | (_, 0)) => out.push(format!(
                        "{what}'s {name} names {uri}, a picture with no pixels"
                    )),
                    Some(_) => {}
                }
            }
        }
        mesh += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A glb the way Blender writes one: a mesh's two accessors and an
    /// embedded image, in that order, in one binary chunk.
    fn blender_like(image: &[u8]) -> Vec<u8> {
        let mut bin = vec![1u8; 12]; // positions
        bin.extend_from_slice(&[2u8; 6]); // indices
        bin.extend_from_slice(&[0, 0]); // padding to four
        let image_at = bin.len();
        bin.extend_from_slice(image);
        let document = format!(
            "{{\"asset\":{{\"version\":\"2.0\"}},\
             \"accessors\":[{{\"bufferView\":0,\"count\":1}},{{\"bufferView\":2,\"count\":3}}],\
             \"bufferViews\":[{{\"buffer\":0,\"byteLength\":12}},\
             {{\"buffer\":0,\"byteOffset\":{image_at},\"byteLength\":{}}},\
             {{\"buffer\":0,\"byteOffset\":12,\"byteLength\":6}}],\
             \"images\":[{{\"bufferView\":1,\"mimeType\":\"image/png\",\"name\":\"atlas\"}}],\
             \"buffers\":[{{\"byteLength\":{}}}]}}",
            image.len(),
            bin.len()
        );
        write(&Glb {
            json: json::parse(&document).expect("the fixture is JSON"),
            bin,
        })
    }

    /// **An embedded image leaves the file under its digest, and the
    /// mesh's own bytes stay exactly where its accessors find them.**
    #[test]
    fn an_embedded_image_leaves_under_its_digest_and_the_mesh_stays_whole() {
        let picture = b"a 4096 square atlas, nominally";
        let mut glb = read(&blender_like(picture)).expect("reads").expect("a glb");
        let mut written: Vec<(String, Vec<u8>)> = Vec::new();
        let shared = externalise(&mut glb, &mut |name, data| {
            written.push((name.to_owned(), data.to_vec()));
            Ok(())
        })
        .expect("externalised");
        let name = format!("{}.png", sha256::of_bytes(picture));
        assert_eq!(shared, std::slice::from_ref(&name));
        assert_eq!(written, [(name.clone(), picture.to_vec())]);

        // Read back from bytes, as Bevy would.
        let again = read(&write(&glb)).expect("reads").expect("a glb");
        let image = again
            .json
            .get("images")
            .and_then(|all| all.at(0))
            .expect("an image");
        assert_eq!(
            image.get("uri").and_then(Json::text),
            Some(format!("../tex/{name}").as_str())
        );
        assert!(image.get("bufferView").is_none());
        let view = |accessor: usize| {
            let index = again
                .json
                .get("accessors")
                .and_then(|all| all.at(accessor))
                .and_then(|one| one.get("bufferView"))
                .and_then(Json::index)
                .expect("a view");
            view_span(&again.json, index).expect("a span")
        };
        let (positions, indices) = (view(0), view(1));
        assert_eq!(
            &again.bin[positions.0..positions.0 + positions.1],
            &[1u8; 12]
        );
        assert_eq!(&again.bin[indices.0..indices.0 + indices.1], &[2u8; 6]);
        assert!(again.bin.len() < 24, "the image bytes stayed in the chunk");
        assert_eq!(
            again
                .json
                .get("buffers")
                .and_then(|all| all.at(0))
                .and_then(|one| one.get("byteLength"))
                .and_then(Json::index),
            // The twelve bytes and the six, padded to four between and
            // not after: the chunk's own padding is the chunk's.
            Some(18)
        );
    }

    /// **Two conversions of the same picture name one file.** The whole
    /// point: forty props off one atlas are forty references to one path,
    /// and one path is one handle and one texture.
    #[test]
    fn two_conversions_of_the_same_picture_name_one_file() {
        let one = read(&blender_like(b"the atlas")).unwrap().unwrap();
        let mut two = read(&blender_like(b"the atlas")).unwrap().unwrap();
        let mut one = one;
        let a = externalise(&mut one, &mut |_, _| Ok(())).unwrap();
        let b = externalise(&mut two, &mut |_, _| Ok(())).unwrap();
        assert_eq!(a, b);
        let c = externalise(
            &mut read(&blender_like(b"another atlas")).unwrap().unwrap(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert_ne!(a, c);
    }

    /// A mesh the way Blender writes one with its textures shared: one
    /// triangle with positions, two UV sets, and indices, each in a view
    /// of its own.
    fn two_uv_sets(uv: [f32; 6], material: &str) -> Vec<u8> {
        let floats = |values: &[f32]| -> Vec<u8> {
            values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect()
        };
        let mut bin = floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]); // 36
        bin.extend(floats(&uv)); // 24, at 36
        bin.extend(floats(&[0.5; 6])); // 24, at 60
        bin.extend([0u8, 0, 1, 0, 2, 0]); // 6, at 84
        let document = format!(
            "{{\"asset\":{{\"version\":\"2.0\"}},\
             \"meshes\":[{{\"primitives\":[{{\"attributes\":{{\"POSITION\":0,\"TEXCOORD_0\":1,\
             \"TEXCOORD_1\":2}},\"indices\":3,\"material\":0}}]}}],\
             \"materials\":[{material}],\
             \"accessors\":[\
             {{\"bufferView\":0,\"componentType\":5126,\"count\":3,\"type\":\"VEC3\",\
             \"min\":[0,0,0],\"max\":[1,1,0]}},\
             {{\"bufferView\":1,\"componentType\":5126,\"count\":3,\"type\":\"VEC2\"}},\
             {{\"bufferView\":2,\"componentType\":5126,\"count\":3,\"type\":\"VEC2\"}},\
             {{\"bufferView\":3,\"componentType\":5123,\"count\":3,\"type\":\"SCALAR\"}}],\
             \"bufferViews\":[{{\"buffer\":0,\"byteLength\":36}},\
             {{\"buffer\":0,\"byteOffset\":36,\"byteLength\":24}},\
             {{\"buffer\":0,\"byteOffset\":60,\"byteLength\":24}},\
             {{\"buffer\":0,\"byteOffset\":84,\"byteLength\":6}}],\
             \"buffers\":[{{\"byteLength\":90}}]}}"
        );
        write(&Glb {
            json: json::parse(&document).expect("the fixture is JSON"),
            bin,
        })
    }

    fn accessor(glb: &Glb, at: usize) -> &Json {
        glb.json
            .get("accessors")
            .and_then(|all| all.at(at))
            .expect("an accessor")
    }

    fn attribute(glb: &Glb, name: &str) -> Option<usize> {
        glb.json
            .get("meshes")?
            .at(0)?
            .get("primitives")?
            .at(0)?
            .get("attributes")?
            .get(name)?
            .index()
    }

    /// **A slimmed mesh drops the UV set nothing reads and stores the
    /// one it does as 16-bit**, and its positions and indices are the
    /// bytes they were.
    #[test]
    fn a_slimmed_mesh_keeps_what_is_drawn_in_fewer_bytes() {
        let fat = two_uv_sets([0.0, 0.0, 1.0, 0.0, 0.25, 0.5], "{}");
        let thin = slim(&fat).expect("slims");
        assert!(thin.len() < fat.len(), "{} !< {}", thin.len(), fat.len());
        let glb = read(&thin).expect("reads").expect("a glb");
        assert_eq!(attribute(&glb, "TEXCOORD_1"), None);
        assert_eq!(list_len(glb.json.get("accessors")), 3);
        let uv = attribute(&glb, "TEXCOORD_0").expect("a first UV set");
        let uv = accessor(&glb, uv);
        assert_eq!(uv.get("componentType").and_then(Json::index), Some(5123));
        assert_eq!(uv.get("normalized"), Some(&Json::Bool(true)));
        let span = |accessor: &Json| {
            let view = accessor.get("bufferView").and_then(Json::index).unwrap();
            let (at, len) = view_span(&glb.json, view).unwrap();
            glb.bin[at..at + len].to_vec()
        };
        let shorts: Vec<u16> = span(uv)
            .chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        assert_eq!(shorts, [0, 0, 65535, 0, 16384, 32768]);
        let position = accessor(&glb, attribute(&glb, "POSITION").unwrap());
        assert_eq!(span(position).len(), 36);
        let indices = glb.json.get("meshes").unwrap().at(0).unwrap();
        let indices = indices.get("primitives").unwrap().at(0).unwrap();
        let indices = accessor(&glb, indices.get("indices").and_then(Json::index).unwrap());
        assert_eq!(span(indices), [0, 0, 1, 0, 2, 0]);
    }

    /// **What could be drawn is kept as it was**: a UV set a texture
    /// names, and coordinates outside `[0, 1]` (a tiling texture), which
    /// sixteen normalised bits cannot hold.
    #[test]
    fn a_slimmed_mesh_keeps_what_a_texture_names_and_what_tiles() {
        let named = two_uv_sets(
            [0.0; 6],
            r#"{"pbrMetallicRoughness":{"baseColorTexture":{"index":0,"texCoord":1}}}"#,
        );
        let glb = read(&slim(&named).expect("slims")).unwrap().unwrap();
        assert!(attribute(&glb, "TEXCOORD_1").is_some());

        let tiled = two_uv_sets([0.0, 0.0, 2.0, 0.0, 0.0, -1.0], "{}");
        let glb = read(&slim(&tiled).expect("slims")).unwrap().unwrap();
        let uv = accessor(&glb, attribute(&glb, "TEXCOORD_0").unwrap());
        assert_eq!(uv.get("componentType").and_then(Json::index), Some(5126));

        assert!(slim(b"not a glb").is_none());
    }

    /// One triangle: positions, normals and texture coordinates as
    /// floats in a binary chunk, with `normal` as every vertex's normal
    /// and all three corners' UVs on one point, as a six-number
    /// `unletter` row leaves a face.
    fn triangle(normal: [f32; 3]) -> (Json, Vec<u8>) {
        let mut bin = Vec::new();
        for corner in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for n in corner {
                bin.extend_from_slice(&f32::to_le_bytes(n));
            }
        }
        for _ in 0..3 {
            for n in normal {
                bin.extend_from_slice(&f32::to_le_bytes(n));
            }
        }
        for _ in 0..3 {
            for n in [0.436_f32, 0.3892] {
                bin.extend_from_slice(&f32::to_le_bytes(n));
            }
        }
        let json = json::parse(
            r#"{"meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}}]}],
                "accessors":[
                  {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},
                  {"bufferView":1,"componentType":5126,"count":3,"type":"VEC3"},
                  {"bufferView":2,"componentType":5126,"count":3,"type":"VEC2"}],
                "bufferViews":[
                  {"buffer":0,"byteOffset":0,"byteLength":36},
                  {"buffer":0,"byteOffset":36,"byteLength":36},
                  {"buffer":0,"byteOffset":72,"byteLength":24}]}"#,
        )
        .expect("the fixture is JSON");
        (json, bin)
    }

    /// **A face shaded from its own data passes, a point of UVs and
    /// all** — the packs' flat colour, and a six-number `unletter` row —
    /// **and a zero or NaN normal is named**, which is what draws black.
    #[test]
    fn a_vertex_that_cannot_be_shaded_is_named() {
        let (json, bin) = triangle([0.0, 0.0, 1.0]);
        assert_eq!(geometry_faults(&json, &bin), Vec::<String>::new());
        let (json, bin) = triangle([0.0, 0.0, 0.0]);
        let found = geometry_faults(&json, &bin);
        assert!(
            found.len() == 1 && found[0].contains("NORMAL has 3 of 3"),
            "{found:?}"
        );
        let (json, bin) = triangle([f32::NAN, 0.0, 1.0]);
        let found = geometry_faults(&json, &bin);
        assert!(
            found.len() == 1 && found[0].contains("not finite"),
            "{found:?}"
        );
    }

    /// **A file that is not a binary glTF is left alone**: the stand-in
    /// converters copy their source, and `FBX2glTF` may write `.gltf`.
    #[test]
    fn a_file_that_is_not_a_binary_gltf_is_left_alone() {
        assert!(
            read(b"a crate whose material names no image")
                .unwrap()
                .is_none()
        );
    }

    /// One primitive with UV set 0 wearing `material`, beside the two
    /// pictures `atlas.png` and `noise.png`, as a parsed document.
    fn worn(material: &str) -> Json {
        json::parse(&format!(
            "{{\"meshes\":[{{\"primitives\":[{{\"attributes\":{{\"POSITION\":0,\
             \"TEXCOORD_0\":1}},\"material\":0}}]}}],\
             \"materials\":[{material}],\
             \"textures\":[{{\"source\":0}},{{\"source\":1}},{{\"source\":2}}],\
             \"images\":[{{\"uri\":\"../tex/atlas.png\"}},{{\"uri\":\"../tex/noise.png\"}},\
             {{\"uri\":\"../tex/gone.png\"}}]}}"
        ))
        .expect("the fixture is JSON")
    }

    fn faults_of(material: &str) -> Vec<String> {
        faults(&worn(material), &mut |uri| match uri {
            "../tex/atlas.png" => Some((1024, 1024)),
            "../tex/noise.png" => Some((0, 0)),
            _ => None,
        })
    }

    /// **A painted surface passes**: the atlas as its colour, a flat
    /// colour of the pack's own, or see-through glass.
    #[test]
    fn a_painted_surface_has_no_faults() {
        assert!(
            faults_of(r#"{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}}}"#).is_empty()
        );
        assert!(
            faults_of(r#"{"pbrMetallicRoughness":{"baseColorFactor":[0.1,0.26,0.24,1]}}"#)
                .is_empty()
        );
        assert!(faults_of(r#"{"alphaMode":"BLEND"}"#).is_empty());
        // A screen lit by its own picture is a screen, not a fault.
        assert!(
            faults_of(
                r#"{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}},
                    "emissiveTexture":{"index":0}}"#
            )
            .is_empty()
        );
    }

    /// **The colour atlas in the normal slot is refused** — the Guild's
    /// shutter, lit from the hall whichever way it hung — and so is a
    /// material with nothing in it, a picture that is not there, one
    /// with no pixels, and a texture reading a UV set the mesh lacks.
    #[test]
    fn every_way_a_surface_was_ever_drawn_wrong_is_named() {
        let one = |material: &str, says: &str| {
            let found = faults_of(material);
            assert!(
                found.iter().any(|line| line.contains(says)),
                "{material}: {found:?}"
            );
        };
        one(
            r#"{"pbrMetallicRoughness":{"baseColorTexture":{"index":0}},"normalTexture":{"index":0}}"#,
            "as its normalTexture",
        );
        one(r#"{"name":"lambert2"}"#, "no colour picture");
        one(
            r#"{"pbrMetallicRoughness":{"baseColorFactor":[0.8,0.8,0.8,1]}}"#,
            "no colour picture",
        );
        one(
            r#"{"pbrMetallicRoughness":{"baseColorTexture":{"index":2}}}"#,
            "not there",
        );
        one(
            r#"{"pbrMetallicRoughness":{"baseColorTexture":{"index":1}}}"#,
            "no pixels",
        );
        one(
            r#"{"pbrMetallicRoughness":{"baseColorTexture":{"index":0,"texCoord":1}}}"#,
            "UV set 1",
        );
        let bare =
            json::parse(r#"{"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#).unwrap();
        assert!(faults(&bare, &mut |_| None)[0].contains("default grey"));
    }

    /// **Every file this machine's index names draws as painted.** The
    /// same question `resolve` asks before it writes the index, asked of
    /// the index already written — so a cache resolved before the check
    /// existed, or by another worktree's converter, is held to it too.
    /// Nothing to ask where there is no cache (CI, a fresh clone).
    #[test]
    fn every_file_the_index_names_draws_as_painted() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("art")
            .join("cache");
        let Ok(index) = std::fs::read_to_string(root.join("index.toml")) else {
            return;
        };
        let mut found = Vec::new();
        for line in index.lines() {
            let Some(path) = line
                .strip_prefix("glb = \"")
                .and_then(|rest| rest.strip_suffix('"'))
            else {
                continue;
            };
            for fault in surface_faults(&root.join(path)) {
                found.push(format!("{path}: {fault}"));
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }
}
