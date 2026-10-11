//! **What a shipped build carries**: `cargo xtask art bundle [--out <dir>]`.
//!
//! The cache holds everything a manifest ever named, converted once and
//! kept: every `.glb` any recipe ever wrote, every texture at the size
//! the pack painted it, the unpacked archives, the staging directories.
//! A built game needs a sliver of that — the meshes the game places, the
//! textures those meshes name, at the size they are drawn — and this
//! writes exactly that sliver as a directory the game can be pointed at
//! (`$ART_CACHE`, or `assets/` beside the executable in a package — see
//! `crate::package`), with an index naming only what is in it:
//!
//! ```text
//! <out>/index.toml                 the cache's index, cut to what is placed
//! <out>/drawn-1024/glb/*.glb       those meshes
//! <out>/drawn-1024/tex/*.png       the textures they name, and the placed colourways'
//! ```
//!
//! **What the game places is the cabin's own answer**, not a guess at
//! its text: `crate::placed::every` in the cabin walks every table that
//! places a mesh by id — the cargo pools and their guises, the ship's and
//! every host's look, the `--props` stages — and the cabin's tests keep
//! `art/placed.txt` equal to it (and fail when the cabin's source spells
//! a declared id that walk never reaches). This reads that file, because
//! this package has no Bevy in its graph and cannot call the cabin.
//! Every asset bound to the shell or a station's furniture (`dresses =
//! "fabric/.."`, `"fitting/.."`) is carried too, whether or not code
//! names it, because the cabin loads those at boot by their binding.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::cache::Cache;
use crate::fsx;
use crate::glb;
use crate::manifest::{self, Manifest};

/// Where the cabin writes down what it places.
pub fn placed_path(repo: &Path) -> PathBuf {
    repo.join("art").join("placed.txt")
}

/// **What `art/placed.txt` names**: the asset ids and the colourways.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Placed {
    pub assets: BTreeSet<String>,
    pub skins: BTreeSet<String>,
}

/// `asset <id>` and `skin <id>` lines; `#` comments and blank lines are
/// skipped, and anything else is a refusal naming its line.
pub fn parse_placed(path: &Path, text: &str) -> Result<Placed, String> {
    let mut placed = Placed::default();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.split_once(' ') {
            Some(("asset", id)) => placed.assets.insert(id.trim().to_owned()),
            Some(("skin", id)) => placed.skins.insert(id.trim().to_owned()),
            _ => {
                return Err(format!(
                    "{}:{}: expected `asset <id>` or `skin <id>`, found `{line}`",
                    path.display(),
                    n + 1
                ));
            }
        };
    }
    if placed.assets.is_empty() {
        return Err(format!("{} places nothing", path.display()));
    }
    Ok(placed)
}

/// What one bundle came to.
#[derive(Debug, Default)]
pub struct Written {
    pub files: usize,
    pub bytes: u64,
    /// Of which meshes, as written: slimmed by [`glb::slim`] where it
    /// could, as converted where it could not.
    pub mesh_bytes: u64,
    /// How many meshes [`glb::slim`] rewrote.
    pub slimmed: usize,
    /// The same meshes as the resolver wrote them.
    pub mesh_bytes_as_converted: u64,
}

pub fn run(repo: &Path, manifest: &Manifest, cache: &Cache, words: &[&str]) -> Result<(), String> {
    let out = match words {
        [] => cache.root.join("bundle"),
        ["--out", dir] => PathBuf::from(dir),
        _ => return Err("usage: cargo xtask art bundle [--out <dir>]".to_owned()),
    };
    write(repo, manifest, cache, &out).map(|_| ())
}

/// **Write the bundle into `out`**, replacing whatever was there, and say
/// how large it came out.
pub fn write(
    repo: &Path,
    manifest: &Manifest,
    cache: &Cache,
    out: &Path,
) -> Result<Written, String> {
    let index_path = cache.index();
    let text = fsx::read_to_string(&index_path)
        .map_err(|why| format!("{why}\n  `cargo xtask art resolve` writes the index first"))?;
    let resolved = manifest::read_index(&index_path, &text).map_err(|c| c.to_string())?;
    let skins = manifest::read_index_skins(&index_path, &text).map_err(|c| c.to_string())?;
    let list = placed_path(repo);
    let wanted = parse_placed(&list, &fsx::read_to_string(&list)?)?;

    let unresolved: Vec<&str> = wanted
        .assets
        .iter()
        .filter(|id| manifest.assets.contains_key(*id))
        .filter(|id| !resolved.iter().any(|entry| &entry.id == *id))
        .map(String::as_str)
        .collect();
    let placed: Vec<manifest::Resolved> = resolved
        .into_iter()
        .filter(|entry| {
            wanted.assets.contains(&entry.id)
                || entry
                    .dresses
                    .as_deref()
                    .is_some_and(|binding| !binding.starts_with("cargo/"))
        })
        .collect();
    let worn: Vec<manifest::ResolvedSkin> = skins
        .into_iter()
        .filter(|skin| wanted.skins.contains(&skin.id))
        .collect();

    // Every file, relative to the cache root, that the cut index needs.
    let mut files: BTreeSet<String> = BTreeSet::new();
    for entry in &placed {
        files.insert(entry.glb.clone());
        let at = cache.root.join(&entry.glb);
        let dir = Path::new(&entry.glb)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        for uri in glb::texture_uris(&at) {
            files.insert(normal(&dir.join(uri)));
        }
    }
    for skin in &worn {
        files.insert(skin.to.clone());
        if let Some((_, to)) = &skin.emissive {
            files.insert(to.clone());
        }
    }

    fsx::remove_dir_all(out)?;
    let mut written = Written {
        files: files.len(),
        ..Written::default()
    };
    let mut whole = 0u64;
    for file in &files {
        carry(&cache.root.join(file), &out.join(file), &mut written)?;
        whole += size(&full_size(cache, file));
    }
    let index = manifest::render_index(&placed) + &manifest::render_skins(&worn);
    fsx::write(&out.join("index.toml"), &index)?;
    written.bytes += index.len() as u64;

    let unplaced = manifest.assets.len() - placed.len();
    println!(
        "art: bundled {} of {} assets and {} of {} colourways into {}",
        placed.len(),
        manifest.assets.len(),
        worn.len(),
        manifest.skins.len(),
        out.display()
    );
    println!(
        "art: {} files, {} ({} of it meshes, {} as converted, {} of them slimmed); the same \
         meshes with their textures as converted would be {}",
        written.files,
        mib(written.bytes),
        mib(written.mesh_bytes),
        mib(written.mesh_bytes_as_converted),
        written.slimmed,
        mib(whole)
    );
    if unplaced > 0 {
        println!(
            "art: {unplaced} declared assets are placed nowhere (art/placed.txt) and were left out"
        );
    }
    if !unresolved.is_empty() {
        println!(
            "art: warning: {} placed assets are not in the index and will draw the whitebox \
             (`cargo xtask art resolve` first): {}",
            unresolved.len(),
            unresolved.join(", ")
        );
    }
    Ok(written)
}

/// One file into the bundle: a mesh slimmed ([`glb::slim`]) where it can
/// be, anything else copied.
fn carry(from: &Path, to: &Path, written: &mut Written) -> Result<(), String> {
    if from
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("glb"))
    {
        let converted =
            std::fs::read(from).map_err(|err| format!("cannot read {}: {err}", from.display()))?;
        let slim = glb::slim(&converted);
        if let Some(parent) = to.parent() {
            fsx::create_dir_all(parent)?;
        }
        std::fs::write(to, slim.as_deref().unwrap_or(&converted))
            .map_err(|err| format!("cannot write {}: {err}", to.display()))?;
        written.slimmed += usize::from(slim.is_some());
        written.mesh_bytes_as_converted += converted.len() as u64;
        written.mesh_bytes += size(to);
    } else {
        fsx::copy(from, to)?;
    }
    written.bytes += size(to);
    Ok(())
}

/// The converted, unshrunk file a drawn one was copied or shrunk from:
/// `drawn-1024/tex/x.png` is `tex/x.png`.
fn full_size(cache: &Cache, file: &str) -> PathBuf {
    let tail = file.split_once('/').map_or(file, |(head, tail)| {
        if head.starts_with("drawn-") {
            tail
        } else {
            file
        }
    });
    cache.root.join(tail)
}

pub fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}

#[allow(clippy::cast_precision_loss)]
pub fn mib(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
}

/// `a/b/../c` as `a/c`, with `/` separators: a texture's path relative to
/// the cache root, out of the `.glb` that names it relative to itself.
fn normal(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::Normal(name) => parts.push(name.to_string_lossy().into_owned()),
            _ => {}
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_placed_list_is_read_line_by_line() {
        let path = Path::new("placed.txt");
        let placed = parse_placed(
            path,
            "# a header\n\nasset crate_small\nasset sm_prop_cage_01\nskin horror_green\n",
        )
        .expect("a list");
        assert_eq!(
            placed.assets,
            BTreeSet::from(["crate_small".to_owned(), "sm_prop_cage_01".to_owned()])
        );
        assert_eq!(placed.skins, BTreeSet::from(["horror_green".to_owned()]));
        let refused = parse_placed(path, "asset a\ncrate_small\n").expect_err("a stray line");
        assert!(refused.contains("placed.txt:2"), "{refused}");
        assert!(parse_placed(path, "# nothing\n").is_err());
    }

    /// **The list the cabin wrote is one this reads.**
    #[test]
    fn the_cabins_list_parses() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let path = placed_path(&repo);
        let text = std::fs::read_to_string(&path).expect("art/placed.txt");
        let placed = parse_placed(&path, &text).expect("the cabin's list");
        assert!(placed.assets.contains("crate_small"));
    }

    #[test]
    fn a_texture_path_is_taken_relative_to_the_cache_root() {
        assert_eq!(
            normal(Path::new("drawn-1024/glb/../tex/a.png")),
            "drawn-1024/tex/a.png"
        );
    }
}
