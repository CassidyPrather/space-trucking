//! **A folder that runs**: `cargo xtask package [--out <dir>]`.
//!
//! ```text
//! <out>/space-trucking[.exe]   the release build of the cabin
//! <out>/assets/                `cargo xtask art bundle`'s output
//! <out>/LICENSE, CREDITS.md
//! ```
//!
//! The executable finds `assets/` beside itself (`art::cache_root` in the
//! cabin: `$ART_CACHE` first, then `assets/` beside the executable when
//! it holds an `index.toml`, then `art/cache` beside the working
//! directory), so the folder can be zipped, unzipped anywhere and run
//! with no environment at all. The default `<out>` is `dist/space-trucking`,
//! which git ignores.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bundle;
use crate::cache::Cache;
use crate::fsx;
use crate::json;
use crate::manifest::Manifest;

/// The cabin's binary, by the name `[[bin]]` gives it.
const BIN: &str = "space-trucking";

pub fn run(repo: &Path, manifest: &Manifest, cache: &Cache, words: &[&str]) -> Result<(), String> {
    let out = match words {
        [] => repo.join("dist").join(BIN),
        ["--out", dir] => PathBuf::from(dir),
        _ => return Err("usage: cargo xtask package [--out <dir>]".to_owned()),
    };
    let exe = build(repo)?;
    fsx::remove_dir_all(&out)?;
    let art = bundle::write(repo, manifest, cache, &out.join("assets"))?;
    let name = exe
        .file_name()
        .ok_or_else(|| format!("{} names no file", exe.display()))?;
    fsx::copy(&exe, &out.join(name))?;
    for doc in ["LICENSE", "CREDITS.md"] {
        let from = repo.join(doc);
        if from.is_file() {
            fsx::copy(&from, &out.join(doc))?;
        }
    }
    let exe_bytes = bundle::size(&exe);
    println!(
        "package: {} — {} executable, {} of art; run {} (no environment needed)",
        out.display(),
        bundle::mib(exe_bytes),
        bundle::mib(art.bytes),
        out.join(name).display()
    );
    Ok(())
}

/// **`cargo build --release -p cabin`**, and the executable it wrote, as
/// cargo reports it — so `$CARGO_TARGET_DIR`, a target triple or a
/// workspace move cannot put it somewhere this did not look.
fn build(repo: &Path) -> Result<PathBuf, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    println!("package: cargo build --release -p cabin");
    let output = Command::new(cargo)
        .current_dir(repo)
        .args([
            "build",
            "--release",
            "-p",
            "cabin",
            "--message-format=json-render-diagnostics",
        ])
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|err| format!("cannot run cargo: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo build --release -p cabin failed ({})",
            output.status
        ));
    }
    executable(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| format!("cargo built the cabin but reported no `{BIN}` executable"))
}

/// The `executable` of the `compiler-artifact` message for [`BIN`].
fn executable(messages: &str) -> Option<PathBuf> {
    messages
        .lines()
        .filter_map(|line| json::parse(line).ok())
        .filter(|message| {
            message.get("reason").and_then(json::Json::text) == Some("compiler-artifact")
                && message
                    .get("target")
                    .and_then(|target| target.get("name"))
                    .and_then(json::Json::text)
                    == Some(BIN)
        })
        .find_map(|message| {
            message
                .get("executable")
                .and_then(json::Json::text)
                .map(PathBuf::from)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_executable_is_read_off_cargos_messages() {
        let messages = r#"{"reason":"compiler-artifact","target":{"name":"space_trucking"},"executable":null}
{"reason":"compiler-artifact","target":{"name":"space-trucking"},"executable":"C:\\t\\release\\space-trucking.exe"}
{"reason":"build-finished","success":true}"#;
        assert_eq!(
            executable(messages),
            Some(PathBuf::from(r"C:\t\release\space-trucking.exe"))
        );
        assert_eq!(executable(r#"{"reason":"build-finished"}"#), None);
    }
}
