//! **`cargo xtask art prune`: forget what the index no longer names.**
//!
//! A converted file is named by everything that made it
//! ([`crate::cache::Converted`]), so a change to the converter, an atlas
//! or a recipe makes a new file beside the old one and never overwrites
//! it. That is what makes a resolve safe to interrupt and cheap to
//! repeat, and it is also why the cache only ever grows: every converter
//! fix leaves a full set of the meshes it fixed behind.
//!
//! The index the last resolve wrote is the whole of what is still wanted:
//! each asset's drawn mesh and the textures it names, the converted
//! originals they were copied or shrunk from (`glb/`, its `.aabb`
//! measurement, `tex/`), each colourway's images, and the staging
//! directory of each source still converted from. Everything else under
//! `glb/`, `tex/`, `drawn-*/` and `stage/` goes. The pack extracts
//! (`unpacked/`, `unity/`) and the catalogue (`dex/`) are inputs rather
//! than outputs, slow to make again, and are left alone.
//!
//! It only reports unless given `--apply`, and it refuses while an agent
//! worktree is checked out: those share this cache through junctions and
//! may be resolving a manifest this index has never seen.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::bundle::{mib, size};
use crate::cache::Cache;
use crate::fsx;
use crate::glb;
use crate::manifest;

pub fn run(repo: &Path, cache: &Cache, words: &[&str]) -> Result<(), String> {
    let apply = match words {
        [] => false,
        ["--apply"] => true,
        _ => return Err("usage: cargo xtask art prune [--apply]".to_owned()),
    };
    let sharing = worktrees(repo);
    if apply && !sharing.is_empty() {
        return Err(format!(
            "{} worktree(s) under .claude/worktrees may share this cache and resolve a \
             manifest this index has never seen ({}). Remove them first.",
            sharing.len(),
            sharing.join(", ")
        ));
    }
    let wanted = wanted(cache)?;
    let mut doomed: Vec<PathBuf> = Vec::new();
    for dir in candidates(&cache.root) {
        sweep(&cache.root, &dir, &wanted, &mut doomed);
    }
    let bytes: u64 = doomed.iter().map(|path| tree_size(path)).sum();
    println!(
        "art: {} of the cache's outputs are named by nothing in the index ({})",
        doomed.len(),
        mib(bytes)
    );
    if !apply {
        println!("art: nothing removed; `cargo xtask art prune --apply` removes them");
        return Ok(());
    }
    for path in &doomed {
        if path.is_dir() {
            fsx::remove_dir_all(path)?;
        } else {
            std::fs::remove_file(path)
                .map_err(|err| format!("cannot remove {}: {err}", path.display()))?;
        }
    }
    println!("art: removed them");
    Ok(())
}

/// **Every path under the cache root the index still needs**, relative
/// to it with `/` separators: files, and the `stage/<digest>` directories.
fn wanted(cache: &Cache) -> Result<BTreeSet<String>, String> {
    let index_path = cache.index();
    let text = fsx::read_to_string(&index_path)
        .map_err(|why| format!("{why}\n  `cargo xtask art resolve` writes the index first"))?;
    let resolved = manifest::read_index(&index_path, &text).map_err(|c| c.to_string())?;
    let skins = manifest::read_index_skins(&index_path, &text).map_err(|c| c.to_string())?;
    let mut keep = BTreeSet::new();
    let both = |file: &str, keep: &mut BTreeSet<String>| {
        keep.insert(file.to_owned());
        keep.insert(undrawn(file).to_owned());
    };
    for entry in &resolved {
        both(&entry.glb, &mut keep);
        if let Some(stem) = undrawn(&entry.glb).strip_suffix(".glb") {
            keep.insert(format!("{stem}.aabb"));
        }
        keep.insert(format!("stage/{}", entry.sha256));
        let dir = Path::new(&entry.glb)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        // The drawn copy and the original name the same images, but a
        // drawn copy that never got made still leaves its original's.
        for glb in [&entry.glb, &undrawn(&entry.glb).to_owned()] {
            for uri in glb::texture_uris(&cache.root.join(glb)) {
                both(&normal(&dir.join(uri)), &mut keep);
            }
        }
    }
    for skin in &skins {
        both(&skin.from, &mut keep);
        both(&skin.to, &mut keep);
        if let Some((from, to)) = &skin.emissive {
            both(from, &mut keep);
            both(to, &mut keep);
        }
    }
    Ok(keep)
}

/// The directories whose entries are outputs: `glb`, `tex`, `stage`, and
/// `glb` and `tex` under every `drawn-<edge>`.
fn candidates(root: &Path) -> Vec<String> {
    let mut dirs = vec!["glb".to_owned(), "tex".to_owned(), "stage".to_owned()];
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("drawn-") && entry.path().is_dir() {
                dirs.push(format!("{name}/glb"));
                dirs.push(format!("{name}/tex"));
            }
        }
    }
    dirs
}

/// Each entry of `dir` that `wanted` does not name, onto `doomed`.
fn sweep(root: &Path, dir: &str, wanted: &BTreeSet<String>, doomed: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !wanted.contains(&format!("{dir}/{name}")) {
            doomed.push(entry.path());
        }
    }
}

/// `drawn-1024/glb/x.glb` as `glb/x.glb`: the original a drawn file was
/// copied or shrunk from. Anything else is its own original.
fn undrawn(file: &str) -> &str {
    match file.split_once('/') {
        Some((head, tail)) if head.starts_with("drawn-") => tail,
        _ => file,
    }
}

/// `a/b/../c` as `a/c`, with `/` separators.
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

/// The bytes under `path`, a file or a directory.
fn tree_size(path: &Path) -> u64 {
    if !path.is_dir() {
        return size(path);
    }
    std::fs::read_dir(path).map_or(0, |entries| {
        entries
            .flatten()
            .map(|entry| tree_size(&entry.path()))
            .sum()
    })
}

/// The agent worktrees checked out under `.claude/worktrees`.
fn worktrees(repo: &Path) -> Vec<String> {
    std::fs::read_dir(repo.join(".claude").join("worktrees")).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().join("art").join("cache").exists())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawn_file_is_kept_with_its_original() {
        assert_eq!(undrawn("drawn-1024/glb/a-b.glb"), "glb/a-b.glb");
        assert_eq!(undrawn("drawn-1024/tex/x.png"), "tex/x.png");
        assert_eq!(undrawn("glb/a-b.glb"), "glb/a-b.glb");
        assert_eq!(
            normal(Path::new("drawn-1024/glb/../tex/x.png")),
            "drawn-1024/tex/x.png"
        );
    }

    #[test]
    fn only_what_the_index_does_not_name_is_swept() {
        let root = std::env::temp_dir().join(format!("prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in [
            "glb/keep-1.glb",
            "glb/keep-1.aabb",
            "glb/old-1.glb",
            "drawn-1024/glb/keep-1.glb",
            "drawn-1024/glb/old-1.glb",
            "tex/old.png",
            "stage/keep/a.fbx",
            "stage/old/a.fbx",
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"x").unwrap();
        }
        let wanted: BTreeSet<String> = [
            "drawn-1024/glb/keep-1.glb",
            "glb/keep-1.glb",
            "glb/keep-1.aabb",
            "stage/keep",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let mut doomed = Vec::new();
        for dir in candidates(&root) {
            sweep(&root, &dir, &wanted, &mut doomed);
        }
        let mut doomed: Vec<String> = doomed
            .iter()
            .map(|path| normal(path.strip_prefix(&root).unwrap()))
            .collect();
        doomed.sort();
        assert_eq!(
            doomed,
            [
                "drawn-1024/glb/old-1.glb",
                "glb/old-1.glb",
                "stage/old",
                "tex/old.png"
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
