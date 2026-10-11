//! **What a shipped build carries**: `cargo xtask art bundle [--out <dir>]`.
//!
//! The cache holds everything a manifest ever named, converted once and
//! kept: every `.glb` any recipe ever wrote, every texture at the size
//! the pack painted it, the unpacked archives, the staging directories.
//! A built game needs a sliver of that — the meshes the game places, the
//! textures those meshes name, at the size they are drawn — and this
//! writes exactly that sliver as a directory the game can be pointed at
//! (`$ART_CACHE`), with an index naming only what is in it:
//!
//! ```text
//! <out>/index.toml                 the cache's index, cut to what is placed
//! <out>/drawn-1024/glb/*.glb       those meshes
//! <out>/drawn-1024/tex/*.png       the textures they name, and the placed colourways'
//! ```
//!
//! **What the game places is read off its source.** Every asset the
//! cabin draws is named by a string literal — `Prop::new("crate_small",
//! ..)`, a look in `wares.rs`, a station's `p("sm_prop_cage_01", ..)` —
//! so a manifest id that appears as a literal in `crates/cabin/src` is
//! placed, and one that appears nowhere is not. A literal in a comment or
//! a demo set counts too: the scan errs towards carrying a mesh nothing
//! draws, never towards leaving out one something does. Every asset
//! bound to the shell or a station's furniture (`dresses = "fabric/.."`,
//! `"fitting/.."`) is carried whether or not code names it, because the
//! cabin loads those at boot by their binding. A colourway is carried
//! when its id is a literal.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::cache::Cache;
use crate::fsx;
use crate::glb;
use crate::manifest::{self, Manifest};

pub fn run(repo: &Path, manifest: &Manifest, cache: &Cache, words: &[&str]) -> Result<(), String> {
    let out = match words {
        [] => cache.root.join("bundle"),
        ["--out", dir] => PathBuf::from(dir),
        _ => return Err("usage: cargo xtask art bundle [--out <dir>]".to_owned()),
    };
    let index_path = cache.index();
    let text = fsx::read_to_string(&index_path)
        .map_err(|why| format!("{why}\n  `cargo xtask art resolve` writes the index first"))?;
    let resolved = manifest::read_index(&index_path, &text).map_err(|c| c.to_string())?;
    let skins = manifest::read_index_skins(&index_path, &text).map_err(|c| c.to_string())?;
    let literals = literals(&repo.join("crates").join("cabin").join("src"))?;

    let placed: Vec<manifest::Resolved> = resolved
        .into_iter()
        .filter(|entry| {
            literals.contains(&entry.id)
                || entry
                    .dresses
                    .as_deref()
                    .is_some_and(|binding| !binding.starts_with("cargo/"))
        })
        .collect();
    let worn: Vec<manifest::ResolvedSkin> = skins
        .into_iter()
        .filter(|skin| literals.contains(&skin.id))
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

    fsx::remove_dir_all(&out)?;
    let mut bytes = 0u64;
    let mut whole = 0u64;
    for file in &files {
        let from = cache.root.join(file);
        fsx::copy(&from, &out.join(file))?;
        bytes += size(&from);
        whole += size(&full_size(cache, file));
    }
    let index = manifest::render_index(&placed) + &manifest::render_skins(&worn);
    fsx::write(&out.join("index.toml"), &index)?;
    bytes += index.len() as u64;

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
        "art: {} files, {}; the same meshes with their textures as converted would be {}",
        files.len(),
        mib(bytes),
        mib(whole)
    );
    if unplaced > 0 {
        println!(
            "art: {unplaced} declared assets are named nowhere in crates/cabin/src and were left out"
        );
    }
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

fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}

#[allow(clippy::cast_precision_loss)]
fn mib(bytes: u64) -> String {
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

/// **Every double-quoted string of identifier characters in the cabin's
/// source** — the ids the game names its art by.
fn literals(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    let mut trouble = None;
    fsx::walk(root, &mut |path| {
        if path.extension().is_none_or(|ext| ext != "rs") {
            return;
        }
        match std::fs::read_to_string(path) {
            Ok(text) => found.extend(quoted_words(&text)),
            Err(err) => trouble = Some(format!("cannot read {}: {err}", path.display())),
        }
    })?;
    if found.is_empty() {
        return Err(format!(
            "no source under {} names anything; is this the repository root?",
            root.display()
        ));
    }
    trouble.map_or(Ok(found), Err)
}

/// Every stretch between two quote marks, inside a string or not: a
/// `'"'` char literal would put a parity count out of step for the rest
/// of the file, and code between two strings is never one bare id with
/// no spaces, brackets or dots in it — so taking all of them costs
/// nothing and can miss nothing.
fn quoted_words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split('"')
        .filter(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        })
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **An id is placed when the cabin spells it as a string.** The scan
    /// is the whole of how a shipped build decides what to carry, so it
    /// must find the ids in the shapes the cabin writes them, and must
    /// not take prose or format strings for ids.
    #[test]
    fn ids_are_read_off_string_literals() {
        let source = r#"
            k.put(p("sm_prop_workbench_03", 1.6, UP, -18.9));
            ("cargo_chemical_drum_1+horror_green", Guise::of("cargo_chemical_drum_1").skin("horror_green")),
            eprintln!("no prop called `{name}`");
        "#;
        let words: BTreeSet<String> = quoted_words(source).collect();
        for id in [
            "sm_prop_workbench_03",
            "cargo_chemical_drum_1",
            "horror_green",
        ] {
            assert!(words.contains(id), "{id} not found in {words:?}");
        }
        assert!(!words.iter().any(|word| word.contains(' ')), "{words:?}");
    }

    #[test]
    fn a_texture_path_is_taken_relative_to_the_cache_root() {
        assert_eq!(
            normal(Path::new("drawn-1024/glb/../tex/a.png")),
            "drawn-1024/tex/a.png"
        );
    }
}
