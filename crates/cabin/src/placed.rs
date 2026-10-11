//! **Every asset id the game can ever place**, and every colourway it can
//! ever put on one — read off the tables that place them, not off the
//! text that spells them.
//!
//! A shipped build carries the meshes in this list and no others
//! (`cargo xtask art bundle`, `docs/ART_PIPELINE.md`). The xtask has no
//! Bevy in its graph and cannot call this, so the list is written down
//! as `art/placed.txt`, and [`tests::the_written_list_is_this_one`]
//! fails when the two disagree. `space-trucking --assets` prints it.
//!
//! What places a mesh by id, and so what is walked:
//!
//! - every cargo kind's pools, ordinary and per origin (`crate::wares`),
//!   each look taken through its guise (`wares::guise_of`), so a
//!   `<asset>+<colourway>` look names its asset and its skin;
//! - the ship's look and every host's (`crate::ship`, `crate::poi`): its
//!   props, each switch's on and off sets, each flash's kick;
//! - the `--props` stages (`prop::demo`), which a shipped executable can
//!   still be asked for.
//!
//! What is *not* here is the shell's fabric and a station's fittings:
//! those are bound in the manifest (`dresses = "fabric/.."`,
//! `"fitting/.."`) and loaded at boot by binding, whatever their id, so
//! the bundle carries every one of them on its own account.

use std::collections::BTreeSet;

use space_trucking::sim::cargo::Kind;
use space_trucking::sim::hosts::HOSTS;

use crate::look::Look;
use crate::prop::Prop;

/// The asset ids and the colourway ids, each once.
#[derive(Debug, Default)]
pub struct Placed {
    pub assets: BTreeSet<&'static str>,
    pub skins: BTreeSet<&'static str>,
}

impl Placed {
    fn guise(&mut self, asset: &'static str, skin: Option<&'static str>) {
        self.assets.insert(asset);
        self.skins.extend(skin);
    }

    fn props(&mut self, props: &[Prop]) {
        for prop in props {
            self.guise(prop.asset, prop.skin);
        }
    }

    fn look(&mut self, look: &Look) {
        self.props(look.props);
        for switch in look.switches {
            self.props(switch.on);
            self.props(switch.off);
        }
        for flash in look.flashes {
            self.props(flash.kick);
        }
    }
}

/// The `--props` sets a shipped executable answers to.
const STAGES: [&str; 3] = ["demo", "walls", "guises"];

/// **Every asset and colourway the game can place.** See the module.
#[must_use]
pub fn every() -> Placed {
    let mut out = Placed::default();
    for kind in Kind::ALL {
        let ware = crate::wares::ware(kind);
        let pools = std::iter::once(ware.looks).chain(ware.from.iter().map(|&(_, looks)| looks));
        for id in pools.flatten() {
            let guise = crate::wares::guise_of(id);
            out.guise(guise.asset, guise.skin);
        }
    }
    // The `--props wares` pages lay out exactly these, beside the mesh
    // as bought, so walking the table is walking every page.
    for (_, guise) in crate::wares::GUISES {
        out.guise(guise.asset, guise.skin);
    }
    out.look(crate::ship::look());
    for host in HOSTS {
        out.look(crate::poi::look(host));
    }
    for stage in STAGES {
        out.props(crate::prop::demo(stage).unwrap_or_default());
    }
    out
}

/// The list as `art/placed.txt` spells it: a header, then `asset <id>`
/// and `skin <id>` lines, sorted.
#[must_use]
pub fn render() -> String {
    let placed = every();
    let mut out = String::from(
        "# Every asset id the cabin can place, and every colourway it can put on\n\
         # one: `crate::placed::every`. Not edited by hand. `cargo xtask art\n\
         # bundle` carries these (and every fabric/ and fitting/ binding); the\n\
         # cabin's tests fail when this file and the code disagree, and\n\
         # `ART_PLACED_WRITE=1 cargo test -p cabin placed` writes it again.\n",
    );
    for asset in &placed.assets {
        out.push_str("asset ");
        out.push_str(asset);
        out.push('\n');
    }
    for skin in &placed.skins {
        out.push_str("skin ");
        out.push_str(skin);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::*;

    /// Deliberately placed ids that name no manifest entry: the demo
    /// stage's marker for "an id the cache has never heard of".
    const UNDECLARED: [&str; 1] = ["no_such_prop"];

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The `[asset.<id>]` and `[skin.<id>]` headers of the manifest and
    /// every file in `manifest.d`.
    fn declared() -> (BTreeSet<String>, BTreeSet<String>) {
        let art = repo().join("art");
        let mut files = vec![art.join("manifest.toml")];
        let mut more: Vec<PathBuf> = std::fs::read_dir(art.join("manifest.d"))
            .expect("art/manifest.d")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
            .collect();
        more.sort();
        files.extend(more);
        let (mut assets, mut skins) = (BTreeSet::new(), BTreeSet::new());
        for file in files {
            let text = std::fs::read_to_string(&file).expect("a manifest file");
            for line in text.lines() {
                let line = line.trim();
                if let Some(id) = line
                    .strip_prefix("[asset.")
                    .and_then(|l| l.strip_suffix(']'))
                {
                    assets.insert(id.to_owned());
                } else if let Some(id) = line
                    .strip_prefix("[skin.")
                    .and_then(|l| l.strip_suffix(']'))
                {
                    skins.insert(id.to_owned());
                }
            }
        }
        (assets, skins)
    }

    /// Every stretch between quote marks in the cabin's source that is
    /// an identifier — `cargo xtask art bundle`'s old scan, kept as the
    /// net this list is checked against.
    fn literals() -> BTreeSet<String> {
        fn walk(dir: &Path, out: &mut BTreeSet<String>) {
            for entry in std::fs::read_dir(dir).expect("a source dir") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    // This file names ids in its own tests; they are not
                    // placements.
                    if path.file_name().is_some_and(|name| name == "placed.rs") {
                        continue;
                    }
                    let text = std::fs::read_to_string(&path).expect("a source file");
                    out.extend(
                        text.split('"')
                            .filter(|word| {
                                !word.is_empty()
                                    && word.bytes().all(|b| {
                                        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'
                                    })
                            })
                            .map(str::to_owned),
                    );
                }
            }
        }
        let mut out = BTreeSet::new();
        walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
        out
    }

    /// **Every id the list names is declared**, so a typo in a table is
    /// a failing test rather than a whitebox in a shipped build.
    #[test]
    fn every_placed_id_is_declared() {
        let (assets, skins) = declared();
        let placed = every();
        let stray: Vec<_> = placed
            .assets
            .iter()
            .filter(|id| !assets.contains(**id) && !UNDECLARED.contains(id))
            .collect();
        assert!(
            stray.is_empty(),
            "placed but not in the manifest: {stray:?}"
        );
        let stray: Vec<_> = placed
            .skins
            .iter()
            .filter(|id| !skins.contains(**id))
            .collect();
        assert!(stray.is_empty(), "worn but not in the manifest: {stray:?}");
    }

    /// **Code that names a declared id is code that places it.** Any
    /// manifest id spelled as a string in the cabin's source must be in
    /// the list, or be one of the few spelled for another reason —
    /// which this names, so a new one is a decision rather than a
    /// silently missing mesh.
    #[test]
    fn every_id_the_source_spells_is_placed() {
        // Spelled, never placed. The text scan the bundle used to be
        // carried every one of these.
        const SPELLED_NOT_PLACED: [&str; 8] = [
            // `look::OPENINGS`: the kit window walls `Window::in_wall`
            // knows the hole of. The half-height strip is measured and
            // ready, and no look hangs one yet.
            "sm_bld_base_wall_window_half_01",
            // `wares::tests::no_look_carries_lettering`: looks retired for
            // their lettering, named so they stay retired.
            "cargo_poster_1",
            "cargo_poster_2",
            "cargo_ration_bricks_2",
            "cargo_monitor_1",
            "cargo_monitor_2",
            "cargo_e_waste_4",
            "cargo_specimen_2",
        ];
        let (assets, skins) = declared();
        let placed = every();
        let words = literals();
        let missing: Vec<_> = words
            .iter()
            .filter(|word| assets.contains(*word) && !placed.assets.contains(word.as_str()))
            .filter(|word| !SPELLED_NOT_PLACED.contains(&word.as_str()))
            .collect();
        assert!(
            missing.is_empty(),
            "the cabin's source spells these asset ids but `placed::every` never reaches them; \
             walk whatever places them, or name them here: {missing:?}"
        );
        let missing: Vec<_> = words
            .iter()
            .filter(|word| skins.contains(*word) && !placed.skins.contains(word.as_str()))
            .collect();
        assert!(
            missing.is_empty(),
            "the cabin's source spells these colourways but nothing placed wears them: {missing:?}"
        );
    }

    /// **`art/placed.txt` is this list**, so the xtask, which cannot run
    /// the cabin, bundles what the cabin places.
    /// `ART_PLACED_WRITE=1` writes it instead of checking it.
    #[test]
    fn the_written_list_is_this_one() {
        let path = repo().join("art").join("placed.txt");
        let want = render();
        if std::env::var_os("ART_PLACED_WRITE").is_some() {
            std::fs::write(&path, &want).expect("art/placed.txt");
            return;
        }
        let have = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            have == want,
            "art/placed.txt is stale; `ART_PLACED_WRITE=1 cargo test -p cabin placed` writes it"
        );
    }
}
