//! **`cargo xtask art adopt`: a catalogued mesh, made a prop.**
//!
//! The catalogue (`art/dex`) already knows where every described mesh is,
//! what its digest was, and which atlas its preview was painted with. A
//! manifest line for a prop is those same four facts and nothing else —
//! a prop is placed by id in code, so it carries no `dresses` line and
//! none of the four overrides. Typing them across by hand was the only
//! work left, and a few hundred props is a few hundred chances to paste
//! the wrong digest.
//!
//! So this copies them, into a fragment under `art/manifest.d/` rather
//! than the main file, which is what lets two people placing props in two
//! scenes never touch the same file. It is idempotent: an id already
//! declared, or a file already named under another id, is said and
//! skipped, so running the same line twice changes nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use crate::cache::Cache;
use crate::dex::{self, Dex, Entry};
use crate::manifest::{self, Manifest, Pack};
use crate::store::{self, Store};

/// The fragment `adopt` writes to when nobody names one.
const DEFAULT_FRAGMENT: &str = "props";

struct Wanted<'a> {
    meshes: Vec<&'a str>,
    into: String,
    alias: Option<String>,
}

fn parse<'a>(words: &[&'a str]) -> Result<Wanted<'a>, String> {
    let mut wanted = Wanted {
        meshes: Vec::new(),
        into: DEFAULT_FRAGMENT.to_owned(),
        alias: None,
    };
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match *word {
            "--into" | "--as" => {
                let value = words
                    .next()
                    .ok_or_else(|| format!("`{word}` wants a name after it"))?;
                let id = dex::id_of(value);
                if id != *value {
                    return Err(format!(
                        "`{value}` is not a name the manifest can carry; names there are \
                         lowercase letters, digits and `_`, like `{id}`"
                    ));
                }
                if *word == "--into" {
                    wanted.into = id;
                } else {
                    wanted.alias = Some(id);
                }
            }
            other if other.starts_with('-') => {
                return Err(format!("`adopt` has no option `{other}`"));
            }
            mesh => wanted.meshes.push(mesh),
        }
    }
    if wanted.meshes.is_empty() {
        return Err("`adopt` wants at least one mesh, by its id in art/dex".to_owned());
    }
    if wanted.alias.is_some() && wanted.meshes.len() > 1 {
        return Err("`--as` names one asset, so it goes with one mesh".to_owned());
    }
    Ok(wanted)
}

pub fn run(words: &[&str]) -> Result<(), String> {
    let wanted = parse(words)?;
    let manifest = crate::read_manifest()?;
    let store = Store::open()?;
    let cache = Cache::open(&crate::repo());
    let (books, trouble) = dex::open_all(&crate::dex_dir());
    for complaint in &trouble {
        eprintln!("art: {complaint}");
    }

    let fragment = manifest::fragments_dir(&manifest.path).join(format!("{}.toml", wanted.into));
    let mut tables = String::new();
    let mut new_packs: BTreeMap<String, Pack> = BTreeMap::new();
    // What this run has already taken, so one command naming a mesh twice
    // is as idempotent as two commands naming it once each.
    let mut taken_ids: BTreeSet<String> = BTreeSet::new();
    let mut taken_files: BTreeSet<(String, String)> = BTreeSet::new();
    let mut images: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut added = 0;

    for mesh in &wanted.meshes {
        let entry = find_entry(&books, mesh)?;
        let pack = manifest_pack(&manifest, &store, &new_packs, &entry.pack)?;
        let id = wanted
            .alias
            .clone()
            .unwrap_or_else(|| dex::id_of(&entry.name));
        if let Some(held) = manifest.assets.get(&id) {
            println!(
                "  skipped  {id:<28} already declared at {}:{}",
                held.file.display(),
                held.line
            );
            continue;
        }
        if let Some(held) = manifest
            .assets
            .values()
            .find(|asset| (&asset.pack, &asset.source) == (&pack.id, &entry.source))
        {
            println!(
                "  skipped  {id:<28} {} is already `{}`, at {}:{}",
                entry.source,
                held.id,
                held.file.display(),
                held.line
            );
            continue;
        }
        if !taken_ids.insert(id.clone())
            || !taken_files.insert((pack.id.clone(), entry.source.clone()))
        {
            println!("  skipped  {id:<28} named twice on this line");
            continue;
        }
        let listing = images
            .entry(pack.dir.clone())
            .or_insert_with(|| crate::pack_images(&store, &cache, &pack));
        let texture = atlas_for(&store, &cache, &pack, listing, entry.atlas.as_deref(), &id);
        if pack.line == 0 {
            new_packs.insert(pack.id.clone(), crate::copy_of(&pack));
        }
        let _ = write!(
            tables,
            "\n# {}\n[asset.{id}]\npack = \"{}\"\nsource = \"{}\"\n",
            first_sentence(&entry.description),
            pack.id,
            entry.source,
        );
        if let Some(texture) = &texture {
            let _ = writeln!(tables, "texture = \"{texture}\"");
        }
        let _ = writeln!(tables, "sha256 = \"{}\"", entry.sha256);
        println!("  adopted  {id:<28} {} {}", pack.id, entry.source);
        added += 1;
    }

    if added == 0 {
        println!("art: nothing to add; {} is unchanged", fragment.display());
        return Ok(());
    }
    write_all(&manifest, &fragment, &new_packs, &tables)?;
    println!(
        "art: {} added to {}. `cargo xtask art resolve` converts {} and measures {}.",
        crate::count(added, "asset"),
        fragment.display(),
        if added == 1 { "it" } else { "them" },
        if added == 1 { "it" } else { "them" },
    );
    Ok(())
}

/// **Write the pack tables and the fragment, then read the manifest back.**
/// A manifest this run broke is put back the way it was, because a
/// refusal on the next `resolve` is a long way from the command that
/// caused it.
fn write_all(
    manifest: &Manifest,
    fragment: &Path,
    new_packs: &BTreeMap<String, Pack>,
    tables: &str,
) -> Result<(), String> {
    let main_before = crate::fsx::read_to_string(&manifest.path)?;
    let fragment_before = std::fs::read_to_string(fragment).ok();
    if !new_packs.is_empty() {
        let mut packs = String::new();
        for pack in new_packs.values() {
            let _ = write!(
                packs,
                "[pack.{}]\ntitle = \"{}\"\ndir = \"{}\"\ndownload = \"{}\"\n\n",
                pack.id, pack.title, pack.dir, pack.download
            );
            println!(
                "  declared [pack.{}] in {}",
                pack.id,
                manifest.path.display()
            );
        }
        crate::fsx::write(&manifest.path, &with_packs(&main_before, &packs))?;
    }
    let mut text = fragment_before.clone().unwrap_or_else(|| {
        format!(
            "# A manifest fragment: `[asset.*]` tables in art/manifest.toml's dialect, one\n\
             # id namespace with it, and no packs (those stay in the main file).\n\
             # `cargo xtask art adopt <mesh> --into {}` appends here.\n",
            fragment
                .file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
        )
    });
    text.push_str(tables);
    crate::fsx::write(fragment, &text)?;
    if let Err(complaint) = Manifest::read(&manifest.path) {
        crate::fsx::write(&manifest.path, &main_before)?;
        match fragment_before {
            Some(before) => crate::fsx::write(fragment, &before)?,
            None => {
                let _ = std::fs::remove_file(fragment);
            }
        }
        return Err(format!(
            "the manifest this run wrote does not read ({complaint}), so it was put back"
        ));
    }
    Ok(())
}

/// The main file with new pack tables in its pack section: before the
/// banner that opens the assets, where a reader looks for packs, or at the
/// end of a file that has no such banner.
fn with_packs(text: &str, packs: &str) -> String {
    let banner =
        "# ---------------------------------------------------------------------\n# Assets";
    text.find(banner).map_or_else(
        || format!("{}\n\n{packs}", text.trim_end()),
        |at| format!("{}{packs}{}", &text[..at], &text[at..]),
    )
}

/// **One catalogue entry, by its id or its name.** `pack/id` picks one
/// out of two packs that share a mesh name, which Synty packs do often:
/// `SM_Prop_Crate_01` is in Sci-Fi Space and in Sci-Fi Horror, and is a
/// different crate in each.
fn find_entry<'a>(books: &'a [Dex], mesh: &str) -> Result<&'a Entry, String> {
    let (pack, wanted) = mesh
        .split_once('/')
        .map_or((None, mesh), |(pack, id)| (Some(pack), id));
    let wanted = dex::id_of(wanted);
    let hits: Vec<&Entry> = books
        .iter()
        .flat_map(|book| book.entries.values())
        .filter(|entry| entry.id == wanted || dex::id_of(&entry.name) == wanted)
        .filter(|entry| pack.is_none_or(|pack| dex::id_of(pack) == dex::id_of(&entry.pack)))
        .collect();
    match hits.as_slice() {
        [one] => Ok(one),
        [] => Err(format!(
            "nothing in {} is called `{mesh}`. `cargo xtask art dex <text>` searches it.",
            crate::dex_dir().display()
        )),
        many => Err(format!(
            "`{mesh}` is in {} packs; say which, as {}",
            many.len(),
            many.iter()
                .map(|entry| format!("`{}/{}`", entry.pack, entry.id))
                .collect::<Vec<_>>()
                .join(" or ")
        )),
    }
}

/// **The manifest's pack for a catalogue's pack name.**
///
/// The catalogue spells a pack by the manifest's id where the manifest
/// declared it at the time, and by the directory's slug where it did not
/// — so `polygon_sci_fi_cyber_city` in the dex is `cyber_city` here, and
/// the two are matched through the directory both of them name. A pack
/// the manifest has never heard of is declared, under a short id made of
/// its directory name, and a `line` of nought marks it as new.
fn manifest_pack(
    manifest: &Manifest,
    store: &Store,
    planned: &BTreeMap<String, Pack>,
    dex_pack: &str,
) -> Result<Pack, String> {
    if let Some(pack) = manifest.packs.get(dex_pack) {
        return Ok(crate::copy_of(pack));
    }
    let slug = dex::id_of(dex_pack);
    if let Some(pack) = manifest
        .packs
        .values()
        .chain(planned.values())
        .find(|pack| pack.dir == dex_pack || dex::id_of(&pack.dir) == slug)
    {
        return Ok(crate::copy_of(pack));
    }
    let found = crate::by_directory(manifest, store, dex_pack);
    if !store.pack_dir(&found).is_dir() {
        return Err(format!(
            "the catalogue's pack `{dex_pack}` is not declared in {} and no directory \
             under {} answers to it",
            manifest.path.display(),
            store.root.display()
        ));
    }
    let mut id = short_id(&found.dir);
    while manifest.packs.contains_key(&id) {
        id.push_str("_pack");
    }
    let title = found.dir.replace(" - ", " ");
    Ok(Pack {
        id,
        download: format!("{title}, the Source Files download"),
        title,
        dir: found.dir,
        line: 0,
    })
}

/// `POLYGON - Sci-Fi City Pack` as `sci_fi_city`: the directory's slug
/// without the two words nearly every Synty directory carries.
fn short_id(dir: &str) -> String {
    let slug = dex::id_of(dir);
    let slug = slug.strip_prefix("polygon_").unwrap_or(&slug);
    let slug = slug.strip_suffix("_pack").unwrap_or(slug);
    slug.to_owned()
}

/// **The `texture` line for an adopted mesh.**
///
/// The catalogue's `atlas` is a file name and a guess, and sometimes a
/// file in somebody else's pack (`POLYGON - Apocalypse/...`), which a
/// manifest line cannot name — a texture comes out of the asset's own
/// pack. So the guess is looked for in the pack, and where it is not
/// there the pack's own main atlas is taken instead and the swap is said.
fn atlas_for(
    store: &Store,
    cache: &Cache,
    pack: &Pack,
    images: &[String],
    guess: Option<&str>,
    id: &str,
) -> Option<String> {
    if let Some(guess) = guess.filter(|guess| !guess.contains('/')) {
        let named: Vec<&String> = images
            .iter()
            .filter(|path| {
                path.rsplit('/')
                    .next()
                    .is_some_and(|leaf| leaf.eq_ignore_ascii_case(guess))
            })
            .collect();
        if let Some(found) = nearest(store, cache, pack, &named) {
            return Some(found);
        }
    }
    let wanted = crate::words(&pack.dir);
    let mut ranked: Vec<&String> = images
        .iter()
        .filter(|name| !crate::is_other_map(name))
        .collect();
    ranked.sort_by_key(|name| crate::atlas_rank(&wanted, name));
    let picked = nearest(store, cache, pack, &ranked);
    match (&picked, guess) {
        (Some(picked), Some(guess)) => println!(
            "  atlas    {id:<28} the catalogue guessed `{guess}`, which {} does not carry; \
             took its main atlas `{picked}`",
            pack.id
        ),
        (Some(picked), None) => println!(
            "  atlas    {id:<28} the catalogue named no atlas; took {}'s main atlas `{picked}`",
            pack.id
        ),
        (None, _) => println!(
            "  atlas    {id:<28} found no atlas in {}; it will convert grey until a \
             `texture` line is written",
            pack.id
        ),
    }
    picked
}

/// The first candidate the pack actually yields, nearest the root first,
/// spelled from its `SourceFiles` folder down where it has one — the
/// spelling the rest of the manifest uses.
fn nearest(store: &Store, cache: &Cache, pack: &Pack, candidates: &[&String]) -> Option<String> {
    let mut sorted: Vec<&String> = candidates.to_vec();
    sorted.sort_by_key(|path| (path.matches('/').count(), path.to_ascii_lowercase()));
    sorted.into_iter().find_map(|path| {
        let tail = from_source_folder(path);
        store::find_relative(store, cache, pack, &tail).map(|_| tail)
    })
}

fn from_source_folder(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    parts
        .iter()
        .position(|part| part.to_ascii_lowercase().starts_with("source"))
        .filter(|at| *at + 1 < parts.len())
        .map_or_else(|| path.to_owned(), |at| parts[at..].join("/"))
}

/// The description's first sentence, as the comment above a table, so a
/// fragment of two hundred props can be skimmed for what is in it.
fn first_sentence(description: &str) -> String {
    let line = description.lines().next().unwrap_or_default();
    let sentence = line
        .split_once(". ")
        .map_or(line, |(first, _)| first)
        .trim_end_matches('.');
    // Cut on a word, so a long one ends in an ellipsis and not mid-word.
    let mut short = String::new();
    for word in sentence.split_whitespace() {
        if short.len() + word.len() > 90 {
            short.push_str(" …");
            break;
        }
        if !short.is_empty() {
            short.push(' ');
        }
        short.push_str(word);
    }
    short
}
