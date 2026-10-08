//! `cargo xtask art adopt`, driven the way a person drives it: a
//! catalogue, a store and a manifest built for the occasion.

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space-trucking-adopt-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
    std::fs::write(path, text).expect("a file");
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn xtask(arguments: &[&str], environment: &[(&str, &Path)]) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command.args(arguments);
    for variable in [
        "SYNTY_STORE",
        "ART_MANIFEST",
        "ART_CACHE",
        "ART_DEX",
        "ART_BOUNDS",
    ] {
        command.env_remove(variable);
    }
    for (key, value) in environment {
        command.env(key, value);
    }
    let output = command.output().expect("the resolver runs");
    let mut said = String::from_utf8_lossy(&output.stdout).into_owned();
    said.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.success(), said)
}

fn mesh(id: &str, pack: &str, source: &str, atlas: &str) -> String {
    format!(
        "[mesh.{id}]\nname = \"{id}\"\npack = \"{pack}\"\nsource = \"{source}\"\n\
         sha256 = \"{}\"\natlas = \"{atlas}\"\ndescription = \"A box. Of things.\"\n\n",
        "a".repeat(64)
    )
}

/// **Adopting is idempotent, declares a pack the manifest lacks, and
/// never writes an atlas the pack does not carry.**
///
/// Idempotence is the property that lets a person — or several agents —
/// re-run the same adopt line from a script without a second copy of
/// every prop or a refusal on the next resolve. The pack and the atlas
/// are the two things the catalogue knows only approximately: its pack
/// name may be a directory slug, and its atlas is a guess.
#[test]
fn adopting_twice_is_adopting_once() {
    let dir = scratch("twice");
    let store = dir.join("store");
    write(
        &store.join("A Pack/SourceFiles/FBX/SM_Crate.fbx"),
        "a crate",
    );
    write(
        &store.join("A Pack/SourceFiles/Textures/APack_Texture_01_A.png"),
        "an atlas",
    );
    write(
        &store.join("POLYGON - Junk Pack/SourceFiles/FBX/SM_Pipe.fbx"),
        "a pipe",
    );
    write(
        &store.join("POLYGON - Junk Pack/SourceFiles/Textures/PolygonJunk_Texture_01_A.png"),
        "its atlas",
    );
    let manifest = dir.join("art/manifest.toml");
    write(
        &manifest,
        "[pack.demo]\ntitle = \"A Pack\"\ndir = \"A Pack\"\n",
    );
    let dex = dir.join("dex");
    write(
        &dex.join("demo.toml"),
        &mesh(
            "sm_crate",
            "demo",
            "SourceFiles/FBX/SM_Crate.fbx",
            "APack_Texture_01_A.png",
        ),
    );
    write(
        &dex.join("polygon_junk_pack.toml"),
        &mesh(
            "sm_pipe",
            "polygon_junk_pack",
            "SourceFiles/FBX/SM_Pipe.fbx",
            "Missing_Texture.png",
        ),
    );
    let environment = [
        ("ART_MANIFEST", manifest.as_path()),
        ("SYNTY_STORE", store.as_path()),
        ("ART_DEX", dex.as_path()),
        ("ART_CACHE", &dir.join("cache")),
    ];
    let fragment = dir.join("art/manifest.d/props.toml");

    let (ok, said) = xtask(&["art", "adopt", "sm_crate", "sm_pipe"], &environment);
    assert!(ok, "{said}");
    let adopted = read(&fragment);
    assert!(adopted.contains("[asset.sm_crate]"), "{adopted}");
    assert!(
        adopted.contains("texture = \"SourceFiles/Textures/APack_Texture_01_A.png\""),
        "{adopted}"
    );
    assert!(
        adopted.contains("texture = \"SourceFiles/Textures/PolygonJunk_Texture_01_A.png\""),
        "the guess the pack lacks was written, or no atlas was:\n{adopted}"
    );
    let declared = read(&manifest);
    assert!(declared.contains("[pack.junk]"), "{declared}");
    assert!(
        declared.contains("dir = \"POLYGON - Junk Pack\""),
        "{declared}"
    );

    let (ok, said) = xtask(&["art", "adopt", "sm_crate", "sm_pipe"], &environment);
    assert!(ok, "{said}");
    assert!(said.contains("skipped"), "{said}");
    assert_eq!(
        read(&fragment),
        adopted,
        "a second adopt changed the fragment"
    );
    assert_eq!(
        read(&manifest),
        declared,
        "a second adopt changed the manifest"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
