//! **What the game draws: every converted file, beside its textures
//! shrunk to the size they are seen at.**
//!
//! A Synty colour atlas is 4096² — 64 MiB of video memory as RGBA8 with
//! no mipmaps, and Bevy makes none for a PNG — and the game renders into
//! a 480×270 target. A prop filling a quarter of that screen samples
//! perhaps 120 texels across a picture 4096 wide; every swatch the
//! packs paint with is still dozens of texels across at 1024². So after
//! the converter has written `glb/` and `tex/`, `resolve` writes the set
//! the game actually loads under `drawn-<edge>/`:
//!
//! ```text
//! drawn-1024/glb/<the same name>.glb   a copy of the converted file
//! drawn-1024/tex/<the same name>.png   its texture, box filtered to 1024
//! ```
//!
//! A converted file names its textures `../tex/<digest>.png`, so a copy
//! one directory down names the shrunk ones with no rewriting at all, and
//! every texture keeps the file name a colourway's `from` is matched on.
//! The index points the game at the copies. `glb/` and `tex/` stay
//! exactly what the converter wrote, so nothing about converting changes
//! and a different edge is a different directory beside this one rather
//! than a cache to throw away.
//!
//! The shrinking is Blender's, because this package has no dependencies
//! and Blender is the one program on an art machine that already decodes
//! and encodes PNG (`xtask/blender/shrink_png.py`). A picture already at
//! the edge or under it is copied, so a pipeline handed nothing large —
//! every fixture this package is tested against — needs no Blender here.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cache::{Cache, Converted};
use crate::fsx;
use crate::glb;

/// The script, carried in the binary like the converter's.
pub const SCRIPT: &str = include_str!("../blender/shrink_png.py");

/// **The longest side a texture is drawn at**, unless `$ART_TEXTURE_EDGE`
/// says otherwise. 1024: every swatch of a 4096² pack atlas is still
/// many texels across, and at the game's 480×270 a 1024² and a 4096²
/// atlas draw the same picture (`docs/ART_PIPELINE.md`, "What the game
/// draws"). It is `guise::SKIN_EDGE` too, so a colourway and the colours
/// it replaces are the same size.
pub const EDGE: u32 = 1024;

/// How many Blender launches shrink at once. Each holds one 4096² atlas
/// as floats and again as integers, about a gigabyte at its peak.
const LAUNCHES: usize = 4;

/// The edge this run draws at: `$ART_TEXTURE_EDGE`, or [`EDGE`].
pub fn edge() -> Result<u32, String> {
    std::env::var("ART_TEXTURE_EDGE").map_or(Ok(EDGE), |text| {
        text.trim()
            .parse::<u32>()
            .ok()
            .filter(|edge| edge.is_power_of_two() && *edge >= 16)
            .ok_or_else(|| {
                format!(
                    "$ART_TEXTURE_EDGE is `{text}`, and it has to be a power of two, 16 or more"
                )
            })
    })
}

/// The directory the game draws from, relative to the cache root.
pub fn drawn(edge: u32) -> String {
    format!("drawn-{edge}")
}

/// Where the game's copy of one converted file is, relative to the cache
/// root: what the index's `glb` line says.
pub fn drawn_glb(edge: u32, converted: &Converted) -> String {
    format!("{}/{}", drawn(edge), converted.relative())
}

/// Where the game's copy of one shared texture is, relative to the cache
/// root, named by its file name in `tex/`.
pub fn drawn_texture(edge: u32, name: &str) -> String {
    format!("{}/tex/{name}", drawn(edge))
}

/// **Make sure every converted file and every texture named here has its
/// drawn copy.** `pictures` are file names in `tex/` beyond the ones the
/// converted files name — a colourway's.
pub fn publish(
    cache: &Cache,
    edge: u32,
    converted: &[&Converted],
    pictures: &[String],
) -> Result<(), String> {
    let mut wanted: BTreeSet<String> = pictures.iter().cloned().collect();
    for one in converted {
        let from = cache.glb(one);
        let to = cache.root.join(drawn_glb(edge, one));
        if !to.is_file() && from.is_file() {
            copy_whole(&from, &to)?;
        }
        wanted.extend(glb::shared_textures(&from));
    }
    let mut jobs = Vec::new();
    for name in &wanted {
        let from = cache.textures().join(name);
        let to = cache.root.join(drawn_texture(edge, name));
        if to.is_file() || !from.is_file() {
            continue;
        }
        match png_size(&from) {
            Some((width, height)) if width.max(height) > edge => jobs.push((from, to)),
            _ => copy_whole(&from, &to)?,
        }
    }
    if jobs.is_empty() {
        return Ok(());
    }
    let blender = crate::convert::blender().ok_or_else(|| {
        format!(
            "{} textures are larger than {edge}² and nothing here can shrink them: the\n  \
             game draws them from {}/, and Blender is what makes those copies. Install it\n  \
             (https://www.blender.org/download/) or set $BLENDER to it.",
            jobs.len(),
            drawn(edge),
        )
    })?;
    println!(
        "art: shrinking {} to {edge}² with blender {}",
        crate::store::count(jobs.len(), "texture"),
        blender.display()
    );
    let script = cache.root.join("blender").join("shrink_png.py");
    fsx::write(&script, SCRIPT)?;
    fsx::create_dir_all(&cache.root.join(drawn(edge)).join("tex"))?;
    let launches = LAUNCHES.min(jobs.len());
    let chunks: Vec<Vec<&(PathBuf, PathBuf)>> = (0..launches)
        .map(|launch| jobs.iter().skip(launch).step_by(launches).collect())
        .collect();
    let outcomes: Vec<Result<(), String>> = std::thread::scope(|scope| {
        // Collected on purpose: every launch is spawned before the first
        // is waited on, or they would run one after another.
        #[allow(clippy::needless_collect)]
        let running: Vec<_> = chunks
            .iter()
            .enumerate()
            .map(|(launch, chunk)| {
                let (blender, script) = (&blender, &script);
                scope.spawn(move || shrink_chunk(cache, blender, script, launch, chunk, edge))
            })
            .collect();
        running
            .into_iter()
            .map(|launch| {
                launch
                    .join()
                    .unwrap_or_else(|_| Err("a shrinking thread panicked".to_owned()))
            })
            .collect()
    });
    let troubles: Vec<String> = outcomes.into_iter().filter_map(Result::err).collect();
    if troubles.is_empty() {
        Ok(())
    } else {
        Err(troubles.join("\n"))
    }
}

fn shrink_chunk(
    cache: &Cache,
    blender: &Path,
    script: &Path,
    launch: usize,
    chunk: &[&(PathBuf, PathBuf)],
    edge: u32,
) -> Result<(), String> {
    let list = cache
        .root
        .join("blender")
        .join(format!("shrink-{launch}.txt"));
    let mut lines = String::new();
    for (from, to) in chunk {
        let _ = writeln!(lines, "{}|{}|{edge}", from.display(), to.display());
    }
    fsx::write(&list, &lines)?;
    let output = command(blender, script, &list)
        .output()
        .map_err(|err| format!("cannot run blender {}: {err}", blender.display()))?;
    let said = String::from_utf8_lossy(&output.stdout);
    let troubles: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("trouble "))
        .collect();
    if !output.status.success() || !troubles.is_empty() {
        return Err(format!(
            "blender could not shrink every texture in {}:\n  {}\n{}",
            list.display(),
            troubles.join("\n  "),
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .filter(|line| line.starts_with("shrink_png:") || line.contains("Error"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    for (_, to) in chunk {
        if !to.is_file() {
            return Err(format!(
                "blender said nothing was wrong and wrote no {}",
                to.display()
            ));
        }
    }
    Ok(())
}

fn command(blender: &Path, script: &Path, list: &Path) -> Command {
    let mut command = Command::new(blender);
    command
        .arg("--background")
        .arg("--factory-startup")
        .arg("--python-exit-code")
        .arg("1")
        .arg("--python")
        .arg(script)
        .arg("--")
        .arg(list);
    command
}

/// Copied beside and renamed, so a run that dies half way leaves nothing
/// under a name that says it is whole.
fn copy_whole(from: &Path, to: &Path) -> Result<(), String> {
    let mut partial = to.as_os_str().to_owned();
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    fsx::copy(from, &partial)?;
    std::fs::rename(&partial, to).map_err(|err| format!("cannot write {}: {err}", to.display()))
}

/// **A PNG's size, off its header**: the first chunk of every PNG is
/// `IHDR`, and its first eight bytes are the width and the height. No
/// decoding, so asking costs one small read. `None` for anything that
/// is not a PNG.
pub fn png_size(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut head = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    if &head[..8] != b"\x89PNG\r\n\x1a\n" || &head[12..16] != b"IHDR" {
        return None;
    }
    let number = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().expect("four bytes"));
    Some((number(16), number(20)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 2, 0, 0, 0]);
        bytes
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xtask-shrink-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        dir
    }

    /// **A PNG's size is read off its header, and anything else has
    /// none.** The whole decision about whether a texture needs Blender
    /// rests on it, so a JPEG or a truncated file must answer "copy it"
    /// rather than a size.
    #[test]
    fn the_size_comes_off_the_header() {
        let dir = scratch("size");
        let at = dir.join("a.png");
        std::fs::write(&at, png(4096, 2048)).expect("a header");
        assert_eq!(png_size(&at), Some((4096, 2048)));
        std::fs::write(&at, b"\xff\xd8\xff\xe0 not a png at all").expect("a jpeg");
        assert_eq!(png_size(&at), None);
        std::fs::write(&at, b"\x89PNG").expect("a stub");
        assert_eq!(png_size(&at), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **A texture already at the edge is copied, and nothing large means
    /// no Blender.** The fixture packs paint with small pictures, and the
    /// guards that resolve them run where there is no Blender at all.
    #[test]
    fn small_pictures_are_copied_without_blender() {
        let dir = scratch("small");
        let cache = Cache { root: dir.clone() };
        std::fs::create_dir_all(cache.textures()).expect("tex/");
        std::fs::write(cache.textures().join("a.png"), png(512, 512)).expect("a texture");
        std::fs::write(cache.textures().join("b.jpg"), b"jpeg").expect("a texture");
        publish(&cache, 1024, &[], &["a.png".to_owned(), "b.jpg".to_owned()])
            .expect("nothing to shrink");
        assert_eq!(
            std::fs::read(dir.join("drawn-1024/tex/a.png")).expect("copied"),
            png(512, 512)
        );
        assert!(dir.join("drawn-1024/tex/b.jpg").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **The copy of a converted file sits one directory down, so the
    /// texture names it carries find the shrunk ones.** A `.glb` in
    /// `glb/` names `../tex/<digest>.png`; one in `drawn-1024/glb/` reads
    /// the same words as `drawn-1024/tex/<digest>.png`.
    #[test]
    fn a_drawn_file_names_its_shrunk_textures_without_rewriting() {
        let converted = Converted::of(&"a".repeat(64), None, None, None);
        let glb = drawn_glb(1024, &converted);
        let dir = Path::new(&glb).parent().expect("a directory");
        let names = dir.join(glb::FROM_GLB).join("x.png");
        let normal: PathBuf = names.components().fold(PathBuf::new(), |mut path, part| {
            if part == std::path::Component::ParentDir {
                path.pop();
            } else {
                path.push(part);
            }
            path
        });
        assert_eq!(normal, Path::new(&drawn_texture(1024, "x.png")));
    }
}
