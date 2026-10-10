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
            // that says it is whole.
            let partial = textures.join(format!("{name}.partial"));
            std::fs::write(&partial, data)
                .map_err(|err| format!("cannot write {}: {err}", partial.display()))?;
            std::fs::rename(&partial, &path)
                .map_err(|err| format!("cannot write {}: {err}", path.display()))?;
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
}
