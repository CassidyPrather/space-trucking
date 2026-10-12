# The art pipeline: references in, meshes out

Every object in the game has two graphical implementations: a whitebox —
geometry this repository cuts in code, which is why the repository can be
public — and a purchased asset. The default build draws the purchased one
wherever the art cache has it and the whitebox wherever it does not, so a
fresh clone with no cache still runs. This file is about how the
purchased half reaches a build.

## The licence decides the architecture

Synty's terms let their meshes ship inside a **built game** and forbid
redistributing them as **source**. A public repository is source. So the
payload cannot be here: not in git, not in LFS on a public remote, not in
a release branch, not ever.

What can be here is a *reference*. Three places, and the tool that turns
the first into the third:

| | what it is | in git? |
| --- | --- | --- |
| `art/manifest.toml` | ids, packs, paths, digests, per-asset overrides | yes, and heavily commented |
| `$SYNTY_STORE` | the packs exactly as downloaded, on your disk | no — it is your disk |
| `art/cache/` | the few files a manifest named, converted, addressed by content | no — gitignored |

`cargo xtask art resolve` reads the first, looks in the second, and fills
the third.

## What to install

**Almost nothing, for the half that finds and hashes your art.** `cargo
xtask art check` needs one thing, and on macOS and Windows you already
have it.

**Something that opens a zip, because a pack arrives as one.** `tar` is
enough on macOS and on Windows 10 build 1803 and later, whose `tar` is
bsdtar and reads zip as well as tar. Linux ships GNU tar, which reads tar
and not zip, so Linux also wants `unzip` — `apt install unzip`, `dnf
install unzip`. `tar` alone is enough for a `.unitypackage`, which is a
tar. If neither is there the tool says which one to install rather than
reporting your art missing.

**Blender, for the half that converts it.** Bevy loads glTF and Synty
ships FBX, so something has to translate, and `blender --background
--python` is the reliable headless converter. Get it from
<https://www.blender.org/download/>. If it is installed somewhere the
search will not find it, set `$BLENDER` to the executable.

If you would rather not install 300 MB to convert a crate, `$ART_CONVERTER`
takes any program run as `<program> <source> <destination.glb> [texture]`,
which is very nearly what FBX2glTF and its forks already are — the third
argument is the atlas the manifest declared, and a converter that ignores
it still conforms. See [the converter
contract](#the-converter-contract-extended).

## Where to put packs

Pick a directory and export it:

```bash
export SYNTY_STORE="$HOME/art/synty"
```

**On Windows, a path in one of these variables has to be one Windows can
open.** `cargo` and the resolver it builds are native programs, and a
native program is handed the value verbatim: it does not know Git Bash's
`$HOME`, its `/c/...` or its `/tmp`. That is true of every variable here
— `$SYNTY_STORE`, `$ART_MANIFEST`, `$ART_CACHE`, `$BLENDER`,
`$ART_CONVERTER` — and forward slashes are fine in a Windows path, so
only the `/c/` prefix has to go:

```bash
export SYNTY_STORE="C:/Art/Synty"
```

A relative path sidesteps the question entirely, which is what the
examples further down use.

Under it, one directory per pack. **Do not unzip anything.** Put the
download in exactly as it arrived — the `.unitypackage`, the icon, the
zip of raw assets — and leave it there:

```
$SYNTY_STORE/
  POLYGON - Sci-Fi Space Pack/       <- dir = "POLYGON - Sci-Fi Space Pack"
    icon.png
    POLYGON Sci-Fi Space.unitypackage
    POLYGON Sci-Fi Space.zip         <- the raw assets, still zipped
  POLYGON - Sci-Fi Horror/           <- dir = "POLYGON - Sci-Fi Horror"
    ...
```

The directory names are **yours**: `art/manifest.toml` records the name
you chose on each pack's `dir` line, so nothing has to predict what a
download unpacks to, and rearranging your downloads folder is an edit to
that line. Spaces, capitals and punctuation in the name are ordinary —
the name the store gave the pack is a fine name for the directory, and
the two above are the real ones this repository's manifest carries. The
file names *inside* a pack directory are recorded nowhere: the archives
are found by their extension, so a download keeps whatever it arrived as.

The tool reads inside the archives and takes out only the files the
manifest names. A manifest naming fifty props out of a five-thousand-file
pack costs fifty files on disk, not an unzipped pack, and that is the
whole reason the store is left alone.

A tree you *have* unzipped still works, and answers first. So unzipping a
pack is never wrong, only unnecessary.

## What answers first

A pack can carry the same mesh in three places, and the resolver looks in
this order:

1. **A loose Source Files tree** in the pack directory, if you unzipped
   one. Nothing to open and nothing to reconstruct.
2. **The pack's raw archive.** The same Source Files download, still
   zipped. The file named is taken out into the cache and the archive is
   left alone.
3. **A `.unitypackage`**, rebuilt into the cache. This needs a `unity =
   "Assets/..."` line in the manifest, and it is for the packs that ship
   no source download at all.

The first two are the same download and rank together. The third ranks
last, and not because it is slower: a `.unitypackage` is a Unity project
fragment — prefabs and materials as well as meshes — and rebuilding the
tree recovers the meshes while dropping the assembly. A Synty prop is
often a prefab combining several meshes against a shared material, so the
archive route is not a richer answer than the FBX. It is the same answer
through more machinery.

**Prefer each pack's "Source Files" download** for that reason, zipped or
not.

## The seven commands

`cargo xtask` is an alias defined in `.cargo/config.toml`; without it the
long spelling is `cargo run -p xtask -- art check`.

```bash
cargo xtask art check          # find every asset, hash it, report; converts nothing
cargo xtask art resolve        # check, then convert what is not cached, then write the index
cargo xtask art hash [id ...]  # print the `sha256` lines to paste into the manifest
cargo xtask art find <text>    # search the packs by file name, print the manifest lines
cargo xtask art unpack <pack>  # rebuild the trees inside one pack's .unitypackage files
cargo xtask art describe [text]# render each mesh, measure it, write what it looks like
cargo xtask art dex [text]     # read that catalogue back, searching what it says
```

The last two are [the catalogue](#the-catalogue-searching-art-by-what-it-looks-like),
and they are the only ones that write outside the cache: `art/dex/` is in
git, because what it holds is names, numbers and English rather than
anything derived from a mesh. Two more, `bounds` and `adopt`, came later
with [props](#props-placed-by-id-boxed-by-bounds) and write to git for
the same reason. And `bundle` ([what a shipped build
carries](#what-a-shipped-build-carries-cargo-xtask-art-bundle)) writes
the release asset directory, which `cargo xtask package` ([a folder that
runs](#a-folder-that-runs-cargo-xtask-package)) puts beside a release
executable.

Everything else they write goes under `art/cache/`, which is gitignored
and disposable:

```
art/cache/
  unpacked/<pack>/<archive file name>/
                               what came out of one of the pack's archives: the
                               files a manifest named, out of a zip, or a whole
                               tree rebuilt out of a .unitypackage
  stage/<digest>/              a mesh and its textures, as the converter saw them
  glb/<digest>-<recipe>.glb    the converted asset. <digest> is the source mesh's
                               and <recipe> covers what else the conversion read:
                               the declared atlas and the converter script. See
                               "What the cache is addressed by" below
  glb/<digest>-<recipe>.aabb   the tight box the converter measured round it
  tex/<sha256>.png             every image those files name, as the pack painted it
  drawn-1024/glb, drawn-1024/tex
                               what the game loads: the same files, the textures
                               shrunk to 1024 (see "What the game draws")
  bundle/                      what a shipped build carries, written by `bundle`
  index.toml                   what resolved, the overrides for each, and what
                               each one dresses
  dex/<digest>/preview.png     the four views of one mesh a describer was shown
  dex/<digest>/prompt.txt      what it was asked, response.json what came back,
                               and request.json only when the call went wrong
  dex/<digest>/jobs.txt        the chunk of meshes one previewer launch was given,
                               filed under the first of them
  blender/fbx_to_gltf.py       the converter script, written out from the binary
  blender/fbx_to_preview.py    the preview script, which imports the converter's
  blender/fixup_gltf.py        the converter with an asset's `unletter`/`drop` applied
  blender/shrink_png.py        the box filter that writes drawn-1024/tex
  fixtures/                    the same layout again, written by the fixture run
                               in "Proving the pipeline" below
```

Deleting the whole directory costs one `resolve`. The staging directories
are kept rather than cleaned on purpose: when a conversion comes out
wrong, that is the directory to open.

## Adding the first asset

The packs are large and their file names are not guessable, so the flow
starts with a search rather than with a store page. `find` reads the
names inside the archives too, which is the only way to search a store
nothing has been unzipped in — and it reads them without extracting
anything, because a zip keeps a table of its members at the end of the
file.

```bash
$ cargo xtask art find crate
art: `crate` matches 452 files, in 37 pack directories under /home/you/art/synty

In the 2 packs art/manifest.toml declares:

pack = "scifi_space"                             38 matches
  source = "POLYGON Sci-Fi Space/SourceFiles/FBX/SM_Prop_Crate_01.fbx"
  source = "POLYGON Sci-Fi Space/SourceFiles/FBX/SM_Prop_Crate_02.fbx"
  ...

In 35 directories it does not:

POLYGON - Sci-Fi City                            41 matches
  source = "SourceFiles/FBX/SM_Crate_Stack.fbx"
  ... and 37 more here
```

The two forms there are the two places a file can be. A path found
**loose** is printed from the pack directory down, so it has no leading
folder. A path found **inside an archive** is printed as the archive
stores it, which means it carries the folder the zip wraps everything in
— and *that folder is the zip's own name for itself, not the directory
you filed the pack under*. `POLYGON Sci-Fi Space` above is what is
inside the zip; `POLYGON - Sci-Fi Space Pack` is what the directory is
called, and `dir` is the only one of the two the manifest records.

Paste either as it comes; a shorter tail works too, as long as it is
whole folders — `SourceFiles/FBX/SM_Prop_Crate_01.fbx` names the same
file whichever way it was found, which is why it is the spelling the
manifest below carries.

A library is a hundred packs and `crate` is a word four hundred files in
it are called, so the answer is grouped by the pack holding it and cut at
a hundred lines. **The packs `art/manifest.toml` declares are printed
first and cut last**, because that file is this project's own statement
of which packs it cares about. And **every directory that matched says
how many matches it has**, whether or not any of them fit — so a pack is
never simply absent from the answer, which is what cutting a flat list in
walk order did, and it made the pack being worked in read as though it
held no crates at all.

A pack's `.unitypackage` is read only when it is the only archive that
pack has, which is the order [the resolver already looks
in](#what-answers-first). Listing a zip is a seek to the table at its
end, however large the zip is. A `.unitypackage` is a gzipped tar and
keeps no table, so its names cost the whole file — about a second per
hundred and fifty megabytes, which over a hundred and fifteen packs is
two minutes rather than two seconds. The Source Files archive beside it
holds the same meshes. `find` says how many it left unread, and `cargo
xtask art unpack <pack>` rebuilds one into the cache, which `find`
searches.

Paste the two lines it prints into a new table in `art/manifest.toml`,
give the table the stable id that code will use, and add the atlas the
mesh is painted from:

```toml
[asset.crate_small]
pack = "scifi_space"
source = "SourceFiles/FBX/SM_Prop_Crate_01.fbx"
texture = "SourceFiles/Textures/PolygonSciFiSpace_Texture_01_A.png"
```

Then record the digest and resolve:

```bash
cargo xtask art hash crate_small   # paste the `sha256 = "..."` line it prints
cargo xtask art resolve
```

The numbers that put the mesh in its berth come last, and for now they
are typed by hand into this very table (see "Adjusting the numbers",
below).

## Props: placed by id, boxed by bounds

Everything above binds a mesh to a body the game already describes — a
cargo kind, a wall, a station's fitting — and scales the mesh into the
box that description claims. That is two implementations of every
object, kept in step by hand. A room furnished with two hundred bought
props cannot be kept that way, so a prop works the other way round: the
mesh is the description, and the whitebox is derived from it.

**`art/bounds.toml` is the derivation.** `resolve` writes it (and
`cargo xtask art bounds` rewrites it from the index without converting
anything): one `[asset.<id>]` per manifest asset, `mid` and `half` of
the box the converter measured, in the glb's own units and axes —
metres, Y up, unscaled. It is committed, because it is numbers about a
mesh and not the mesh, and the cabin embeds it at compile time. A
machine missing a pack keeps the numbers another machine wrote; an id
the manifest drops is dropped. With `$ART_MANIFEST` set nothing is
written unless `$ART_BOUNDS` says where.

**`art/manifest.d/*.toml` are fragments**: `[asset.*]` tables (and
`[skin.*]` ones, below) in the same dialect, read after `art/manifest.toml` in name order. One id
namespace — an id declared twice is refused naming both files — and no
packs, which are declared once, in the main file. A fragment per scene
is what lets several people place props without editing one file.

**`cargo xtask art adopt <mesh>... [--into <fragment>] [--as <id>]`**
writes those tables. It finds the mesh in `art/dex` (by id or by name;
`scifi_space/sm_prop_crate_01` where several packs share a name, which
they often do), maps the catalogue's pack to the manifest's — the same id,
or the pack whose `dir` slugs to it — and declares a `[pack.*]` in the
main file when there is none. The entry it appends is the minimum:
`pack`, `source`, `texture`, `sha256`. The texture is the catalogue's
atlas guess, found in the pack; a guess the pack does not carry (one in
another pack, or a name the pack no longer uses) is replaced by the
pack's main atlas, and the swap is said. It is idempotent: an id already
declared, or a file already declared under another id, is skipped.

**The cabin places them with `prop::Prop`** — an asset id, `at` (where
the mesh's origin lands), `yaw`, uniform `scale`, and an optional `tilt`
— and `prop::spawn_props(commands, parent, &[Prop])`. The art build
draws the converted mesh, loaded the first time anything places it
(`art::Shelf`); without the file — whitebox build, no cache, CI — it
draws the measured box in `palette::whitebox_prop`, a grey nudged per id
so neighbours read apart. An id with no bounds is a magenta marker and a
line on stderr, never a panic. Synty puts a prop's origin at its base, so
`at` on the deck stands it on the deck; a few are pivoted on a face
instead (the horror locker sits on its back edge), and `mid` says so.

`cargo run -p cabin -- --props demo --shot out.png` is the check: ten
props on a bare deck, shot once in each build, and the boxes stand where
the meshes do.

**Cargo is props** (docs/ECONOMY.md, Appendix A). `crates/cabin/src/wares.rs`
lists each kind's looks by asset id — one `match`, so a kind the sim adds
is a compile error there — and a piece draws the look its variant rolls
(`variant % looks`, with `cargo::CASINO_VARIANT` drawing the kind's
casino look where it has one). `pieces::fit` stands that prop in the
kind's berth box from its committed bounds: scaled uniformly as large as
fits, turned a quarter about its up where that fits it larger, and set
against its face — stood on the deck, hung from the deckhead, backed onto
the wall, laid flat for a covering. One placement for both builds: the
art build draws the mesh there and the whitebox its measured box, and the
outline, the pick face and the refusal slash are cut from the same fitted
box (`pieces::drawn_box`). Adding a look is `cargo xtask art adopt
<pack>/<mesh> --into cargo --as cargo_<kind>_<n>`, a `resolve`, and one id
in the table. What is still cut by hand is only what behaves: a lamp's
light and bulb, a plant's blossoms, a coat of paint.

## Colourways and sizes: one mesh, many looks

The pool is wider than the manifest's 937 meshes, because every Synty
pack is built to be recoloured: each mesh is UV-mapped onto flat
swatches of one shared atlas, and the pack ships that atlas again in
other colours with the swatch layout held fixed. Same mesh, another
picture. Three multipliers come out of that, none of which models or
converts anything twice (`crates/cabin/src/guise.rs`):

**A colourway** is a `[skin.*]` table — in `art/manifest.d/skins.toml`
or any fragment — naming two pictures in one pack:

```toml
[skin.horror_red]
pack = "scifi_horror"
from = "SourceFiles/SciFiHorror/Textures/Alts/PolygonSciFiHorror_01_A.png"
to = "SourceFiles/SciFiHorror/Textures/Alts/PolygonSciFiHorror_03_B.png"
emissive_from = "SourceFiles/SciFiHorror/Textures/Emissive/PolygonSciFiHorror_Emissive_01_A.png"
emissive_to = "SourceFiles/SciFiHorror/Textures/Emissive/PolygonSciFiHorror_Emissive_03_B.png"
```

`from` is the atlas the converted files already wear (the asset's own
`texture` line, nearly always the pack's `_01_A`); `to` is the one to
wear instead; the `emissive_` pair is optional and goes together. PNG
only, because the game loads `to` itself. `resolve` finds both in the
pack, copies `to` into `tex/` under its digest — the same naming the
converted files' own images get, so the index can spell `from` exactly
as a glb does — writes a `[skin.*]` table into the index, and says how
many of the manifest's meshes wear `from`:

```text
  skin horror_red               recolours 113 of 937 assets  (PolygonSciFiHorror_01_A.png -> PolygonSciFiHorror_03_B.png)
```

A count of zero is a skin whose `from` no mesh wears: said, not refused.

The cabin places a prop wearing one with `Prop::new(id, at).skin("horror_red")`.
When the prop's scene lands, every material whose image is `from` is
drawn with a copy whose image is `to` (and the same for the emission
slot); materials that wear anything else — a wall's tiling texture, a
screen — keep the shared original. The copies are cached per material
and colourway, so a hundred red lockers share one material per material
of the locker. The `.glb`, its mesh buffers and its own atlas are the
same files as the uncoloured prop's.

**This is the cheap form of `room`** ("`room`: one mesh, many colours",
below): there a second `texture` line converts the mesh again into a
second `.glb`. A skin is a manifest table, no conversion, and any prop
off the pack can wear it.

**What it costs: one texture per colourway for the whole pack**, and
that texture is shrunk on arrival. A Synty colour atlas is 4096² (the
Sci-Fi Space one 2048²): 64 MiB of VRAM unmipped. A skin's atlas is box
filtered to `guise::SKIN_EDGE` (1024²) in the frame it loads, before the
render world ever sees it — 4 MiB, with every swatch still dozens of
texels across. (It has to happen after `AssetEventSystems` in the frame
the image is added: run a frame late, the whole atlas was uploaded first
and the `--props guises` stage peaked 770 MiB higher.) Measured on that
stage, six colourways and four emission atlases: 24 images and 269 MiB
of texture against 14 and 229 MiB in the bought colours — exactly ten
4 MiB images — and peak process VRAM within run-to-run noise (600 and
660 MiB). Twelve colourways of one pack would cost 48 MiB, under one of
the pack's own atlases. `--shot` prints that texture line on every shot.
(The bought colours now arrive at 1024² too, shrunk by `resolve` rather
than in the cabin — "What the game draws", below — so the two are the
same size, and a skin read out of `drawn-1024/` is already small.)

**A tint** is `Prop::tint(color)`: a colour multiplied onto every base
colour of the prop, no texture at all. It is coarser: it moves the
whole body, greys and all, where a colourway repaints the panels and
leaves the metal metal. On the shot at 480×270 it reads on a pale body
(the cream barrel goes sea-green, the locker rust) and only muddies a
saturated one (a red drum tinted blue is a darker red). And it is the
cabin authoring a colour on a bought material, which
`docs/ART_DIRECTION_3D.md` ("Two voices") keeps for the palette: a tint
is a palette role (the demo's are two ports' own `POI_*` colours), never
a literal. In the whitebox build the tint reaches the box; a colourway
does not, since a box has no atlas.

**What reads at 480×270**: a colourway that moves a body's main swatch
reads at once (the construction drum and toolbox go blue or yellow; the
horror barrel's bands go green or blue); one that moves only accents is
a detail you find by looking (the horror locker's stripes), and some
meshes do not sit on the swatches a scheme moves at all (the horror
console is the same grey in all three). A skin is named after what it
does to the pack's paint, not to every mesh: look at the mesh in it.

**A size** is `Prop::stretch(Vec3)`, per axis of the mesh, on top of the
uniform `scale`: a crate half as tall again, a drum squatter.
`guise::Guise` bundles the three with an asset id —
`Guise::of("crate_small").size(0.7)` — and `Guise::bounds` is the
mesh's committed box at that size, which is what `pieces::fit` is
handed, so a stretched look is fitted as the shape it is drawn and a
small one is drawn small (the fit honours real sizes: it never scales a
look past its own size).

**In the look table** (`crates/cabin/src/wares.rs`), a pool names a
guise like any asset id, by a row of `wares::GUISES`:

```rust
("cargo_chemical_drum_1+horror_green", Guise::of("cargo_chemical_drum_1").skin("horror_green")),
("crate_small+small", Guise::of("crate_small").size(0.7)),
```

and `pieces` fits and places `wares::guise(kind, look)` — its size in
the fit, its colourway and tint on the prop. A guard checks every row
names a measured mesh, a declared skin, an id no asset has, and a pool
that draws it.

`cargo run -p cabin --release -- --props guises --shot out.png` is the
check: lockers, consoles, drums and toolboxes in two colourways each,
as bought, and tinted, front to back; a crate in four sizes.

### What the packs ship

Read off the Source Files zips in `$SYNTY_STORE` for the 30 packs this
manifest declares (a colour atlas counts when it is a whole-pack atlas
in the pack's own `NN_X` naming; the bought one included):

| colourways | packs |
| --- | --- |
| 24 | Sci-Fi Space (`Texture_01..04` × `A..F`, plus six of its signs atlas) — but only its accent strips change |
| 15 | Ancient Egypt (12, and `_01_A` in Gold, Onyx and Stone), Police Station (`01..05` × `A..C`), Apocalypse Wasteland (`01..05`, plus 12 for its characters and 12 for its oasis) |
| 13 | Horror Mansion (12 and a `Basic`) |
| 12 | Sci-Fi Horror (each with its own emission atlas, and five alternates each of `Wall_01` and `Trims_01`), Apocalypse (and a `Burnt`, and six vehicle `Mud`s), Casino, Construction, Sci-Fi Cyber City (and 39 wall, brick and wood alternates), Sci-Fi Worlds (and 12 skin-tone alternates), Shops, Dungeon Realms, Farm, Fantasy Kingdom, Military (and 13 for its aircraft), Dark Fortress, Office, Street Racer, Gang Warfare, Town, Elven Realm (and 24 roof and brick tiles), Battle Royale, Nightclubs, Alpine Mountain, Snow Kit, Pirate Realm |
| 1 | Adventure, Icons, Dwarven Dungeon |

**27 of the 30 packs ship a dozen colourways or more: about 320
alternate atlases over 27 bought ones, and 891 of the manifest's 937
meshes (95%) come out of a pack that has them.** How far a colourway
moves a mesh depends on the pack: Sci-Fi Horror's repaint the panels
(orange, green, blue, yellow, red — a different owner at a glance),
Construction's the machinery paint, Sci-Fi Space's only the accent
strips. Look before declaring; `--props guises` is the place.

**What a sweep of the cargo looks found** (every look of the wares in
every colourway of its pack, rendered side by side in Blender, October
2026). Three rules held across the packs:

- **The number moves the props; the letter moves the ground.** In
  Construction and Office, `_02_B` and `_02_C` paint the props exactly
  as `_02_A` does and change only the floor and wall tiles, and the
  other packs' atlases show the same layout, so `_0N_A` is the one
  worth declaring. Sci-Fi Horror and Police Station are the
  exceptions: every letter is a different scheme there.
- **The swatch strip does not move.** Each atlas keeps its strip of
  colour ramps and changes its big tiles, so a mesh UV'd onto the strip
  wears the same colours in every scheme. The Military pack's gold plate
  and ammo boxes, the Farm and Town packs' props, the Office computers
  and the Battle Royale guns are the same in all of them. The Military
  sacks and rugs, which sit on the camouflage tiles, do change.
- **The red-blue-olive-ochre family.** Many packs cycle one swatch
  through red, blue, olive and ochre across `_01` to `_04`:
  Construction's drums, cans, tins and toolboxes, Street Racer's tool
  trolleys, Apocalypse's armchair and toolbox, and Gang Warfare's
  jerrycan. That is the hazard and fuel-grade palette the wares use
  (docs/ECONOMY.md, Appendix A, "The colour language"). The
  Construction skins are named after the site huts (`construction_orange`
  is `_02`), so on a drum `construction_orange` is blue, and
  `construction_green` is ochre.
- **The Casino skins are named after the chips**, and only the chips
  wear those colours: on the sofa `casino_rose` is taupe and
  `casino_gold` petrol blue (dark green under the parlor's rose fill).
  Name a look for the colour it shows (`cargo_couch_4+gold` wears
  `casino_gilt`), and before naming one, sample the mesh's swatches in
  both atlases or shoot `--props wares` — the skin's name is no guide.

The skins declared from that sweep are in `art/manifest.d/skins.toml`,
each with a note on what it does to the bodies that wear it. `cargo run
-p cabin --release -- --props wares --shot out.png` (and `wares2`,
`wares3` …) shows every guise in `wares::GUISES` beside its mesh as
bought, each fitted into one cell.

## The catalogue: searching art by what it looks like

`find` answers the question a file name can answer. Ask it for a barrel
across a hundred packs and it says there are a hundred and fifty-five of
them, all called `SM_Prop_Barrel_01`, `SM_Prop_BarrelStack_01`,
`SM_Prop_Barrel_02`. Which of those is one barrel, which is a stack of
six on a pallet, and which is a tarpaulin thrown over a stack, is not in
any of those names — and the only way to find out used to be opening
Blender a hundred and fifty-five times.

So there is a second index, filed beside the manifest:

```bash
cargo xtask art describe                    # every asset art/manifest.toml names
cargo xtask art describe --pack scifi_space # one whole pack, which is the usual unit
cargo xtask art describe barrel             # whatever is in the packs, up to --limit
cargo xtask art dex "hazard stripe"         # search what was written, not the names
```

**`--pack` is the one to reach for.** A pack is what somebody buys,
catalogues and stops caring about, so naming one means all of it rather
than the two dozen a bare search is capped at — and it reads that pack's
own directory instead of walking a hundred of them, which is twelve
seconds of every search that a named pack simply does not spend. Either
spelling works: the id `art/manifest.toml` gives the pack, or the
directory's own name under `$SYNTY_STORE`.

`describe` renders each mesh, measures it, shows the picture to a vision
model, and writes one `[mesh.<id>]` table per mesh into
`art/dex/<pack>.toml`:

```toml
[mesh.sm_prop_barrelstack_01_tarp]
name = "SM_Prop_BarrelStack_01_Tarp"
pack = "polygon_apocalypse"
source = "Source_Files/FBX/SM_Prop_BarrelStack_01_Tarp.fbx"
sha256 = "491aeefb52ea9e0432b96026206a793866996a626a82984939be2c607eaa8fa4"
atlas = "PolygonApocalypse_Texture_01_A.png"
textures = "PolygonApocalypse_Texture_01_A.png"
description = "A low, wide, roughly rectangular mound of heavy blue-grey tarp, draped with stiff, angular folds that hang down at the corners and edges. Dark, square patches are scattered across the top surface, suggesting wear or repairs, while the underside is shadowed and uneven, hinting at the stacked barrels hidden beneath."
described_by = "deepseek/deepseek-v4-flash-vision-exp"
triangles = 476
meshes = 1
materials = 1
size = [6.5787573, 5.29675, 6.981569]
```

That is a real entry, written by the real command against a real pack.
`source` is the line to paste into `art/manifest.toml`, and an entry for a
mesh the manifest already names carries an `asset` line saying which.

### It is hybrid, and the numbers are the half that is true

A vision model shown a picture of a crate writes a confident sentence
about a crate. It cannot tell you the crate is 476 triangles or 6.6 units
across, and asked, it will guess. So the two halves come from two places
and stay in separate fields: **Blender measures**, with the file open, and
the model is asked only for what a picture can answer — shape, markings,
colour, wear, and what the thing appears to be for. The measurements are
also in the prompt, so the model has no reason to invent them.

**And the model is told what it is looking at.** That is the difference
between a catalogue worth searching and four hundred lines reading "a
low-poly 3D model of a tree". The prompt carries the pack's own name for
the asset — `SM_Tree_Pine_04`, and `Tree Pine 04` beside it — the pack it
came from, and every measurement, and then asks for the sentence the name
does *not* contain, with "do not begin with 'This is'" and "do not repeat
the name" spelled out. There is a guard on it in
`xtask/src/describe.rs` and another end to end in `xtask/tests/dex.rs`,
because it is the single assumption the whole command is worth anything
under.

### The second look: what tells the variants apart

A description is written about one mesh, and **six tenths of a real
library is numbered variants of something** — 29,479 meshes in 8,158
families, median size three. Describing those one at a time does not work,
and it fails in a way that is worse than a blank. Five light panels,
described in isolation:

```text
_01  A slim, elongated rectangular fixture with a dark grey, bevelled frame and a
     recessed, pale grey translucent panel...
_03  A low, elongated surface-mounted fixture with a dark grey housing and a bright,
     recessed white strip, framed by a raised rim...
```

All five said the same thing. Worse, where they differ — "translucent
panel" against "bright white strip" — a reader cannot tell whether that is
a difference between the meshes or between two rolls of the same die. The
model never saw the others; it had nothing to compare against.

So a **second pass looks at a whole family at once** and writes one line
per member into `differs`:

```text
_01  The only unlit, frosted panel; plainest and most minimal, for ambient wall mounting.
_02  The only one with blocky feet and a single emissive strip, a floor-mounted utility light.
_03  The only one with a bright white lens and lighter bezel; the most standard ceiling light.
_04  The only one with an orange stripe and cylindrical nodes, a damaged or tech-accented look.
_05  The only one with three parallel glowing tubes; the most detailed and largest.
```

Those are real, from the real command. Each one agrees with what the
isolated pass independently noticed about that mesh, which is the reason
to believe them.

It costs **no new rendering at all**: a chat message may carry several
images, so the pass sends the preview sheets already on the disk. One call
per family, about $0.0008 for a family of five.

Three rules it keeps:

- **Answers are matched by name, never by position.** The model is told to
  begin each line with the asset's own name; a line naming nothing in the
  family is dropped, and a member nobody wrote a line for keeps nothing. A
  differentiator filed against the wrong sibling sends somebody to the
  wrong mesh, confidently, and is worse than the blank it replaced.
- **A family is a shared name plus a trailing `_NN` or `_A`, in one
  pack**, and only the last part comes off — `SM_Bld_Wall_Corner_01` is
  not a variant of `SM_Bld_Wall_01`. A family past eight is compared in
  groups, because ninety-two modular pieces is not a question anybody can
  ask in one message.
- **A comparison outlives a re-description of the same bytes.** It is
  bought separately, so `--force` over one member does not throw away the
  comparison for the family — unless the mesh itself changed, when a
  comparison of the old geometry is not a fact about the new.

**And identical bytes are one mesh, however many names a pack gives it.**
A pack ships the same geometry under two names about one time in a
hundred; those are looked at once and every name gets the same answer.
That is cheaper, and it is the truer answer — describing one mesh twice
produces two sentences differing in adjectives and not in fact, which is
the same defect arriving from the other direction. It was found the hard
way: three copies of one mesh, and the third came back describing the
second, because the picture and the prompt beside it are addressed by the
digest of the geometry.

### What it needs, and what it costs

| | |
| --- | --- |
| Blender | the same install `resolve` converts with. `$ART_PREVIEW` overrides it with any program run as `<program> <jobs file>` |
| `$OPENROUTER_API_KEY` | a hosted vision model, reached with `curl`. `--model` or `$ART_DESCRIBER_MODEL` picks another; the default is a cheap one that reads pictures |
| `$ART_DESCRIBER` | instead of that: any program run as `<program> <prompt.txt> <picture.png>` that prints a description — a local model, or something of your own |
| neither of those two | `--offline`, or simply no key: the entry is written from the measurements and `described_by` says `measurements alone` |

A run over found meshes stops at **24** and says how many it left, because
`describe crate` over a library is hundreds of renders and hundreds of
model calls — a bill arriving because somebody typed a common word.
`--limit` raises it. `--jobs` (eight by default) is how many chunks are
looked at at once. A mesh already described against the bytes on this
machine is skipped, so a second run costs nothing and `--force` is how you
overrule that.

**The catalogue is written as it goes**, at the end of every chunk, so a
sweep is something you can interrupt and pick up again: what was described
stays described, and the next run skips exactly those.

One thing worth knowing about the count: a Source Files download ships
the same mesh as `FBX/X.fbx` **and** `OBJ/X.obj`, and describing both
would spend two renders and two model calls writing the same sentence
twice. The FBX wins. Two different meshes that merely share a name —
`Props/SM_Crate.fbx` and `Buildings/SM_Crate.fbx` — are both kept, and
the second gets `sm_crate_2`.

### What a whole library costs

Measured on a twelve-core Windows machine against 115 packs holding
**49,398** describable meshes — one entry per `(pack, name)`, FBX
preferred over OBJ:

| | per mesh | 49,398 meshes |
| --- | --- | --- |
| time, `--jobs 8` | 0.54 s | **7.4 hours** |
| hosted model | $0.000085 | **$4.20** |
| preview cache | 70 KB | **3.3 GB**, gitignored |
| catalogue text | 786 bytes | **37 MB**, in git |

The comparison pass is on top of that and needs no rendering: about
8,158 calls for the families, roughly **$5 and half an hour** — call the
whole thing **eight hours and under ten dollars**.

A single pack is the practical unit: the median pack is 225 meshes — two
minutes and two cents — and the largest is 2,593, about twenty-three
minutes. Only 2.5% of the library is collision geometry and none of it is
LOD copies, so there is little to be gained by filtering those out.

Two of those numbers were four times worse before they were measured, and
the fixes are worth knowing because they are the levers if this ever needs
to be faster again:

- **One launch per chunk, not per mesh.** Blender costs about 2.2 seconds
  to start before it has looked at anything, against about 5 seconds of
  work, so a third of a sweep went on starting up. Chunks of up to 32 took
  the per-mesh cost from 5.05 s to 0.82 s at the same `--jobs 4`.
- **One extraction per archive, not per file.** Taking a mesh out of a
  zip is a `tar` launch, about four tenths of a second, and the first
  pack-wide sweep spent half its wall clock doing that one file at a
  time. The members one archive has to give up now come out together, a
  hundred to a command line — which is what a command line will hold.
- **256 pixels square, not 1024.** Cycles time, PNG bytes and the tokens
  an image costs all scale with the pixel count, and the descriptions do
  not get better with more of them: on the one mesh where a 512 and a 256
  run disagreed — a crate of drums — the 256 answer was the more accurate,
  having seen an olive drum the 512 answer missed. What neither size fixes
  is counting: "three hoops" and "four hoops" came from the same barrel,
  because that is the model rather than the pixels. `$ART_PREVIEW_SIZE`
  raises it for a pack of something more detailed.

### The picture

Four views of the mesh in one 256-pixel PNG, turned a quarter turn
between them, on a plain grey ground, painted with the atlas: a model
shown one three-quarter view of a crate can say nothing about the back of
it, and four views cost one render because the copies share their mesh
data. It is `art/cache/dex/<digest>/preview.png`, and it stays there —
with the prompt and the answer — for the same reason the staging
directories do. **A description that reads wrong is usually a right
description of a bad render**, and that directory is where you find out
which.

The previewer is handed a **file of jobs** rather than one mesh, which is
what lets one Blender launch cover a chunk of them:

```text
<program> <jobs file>          # one `source|picture.png|texture` per line
```

and it answers with a `look <n>` block per job, headed by the job's line
number, carrying the same `tris`/`meshes`/`materials`/`image`/`aabb`
lines. A job it cannot do prints `trouble <n> <why>` and the launch
carries on, because one unreadable FBX in a chunk of thirty-two is not a
reason to lose the other thirty-one. `|` is the separator because Windows
forbids it in a path and a shell stand-in can split on it in one line.

One Windows trap is worth knowing, because it looks like a broken pack.
A path into the cache is a cache root plus a pack plus the archive's own
name plus the tree inside it, which goes past Windows' 260-character
limit on ordinary packs — `POLYGON - Alpine Mountain`'s ice axe does it at
268. Rust's standard library reaches those files without being asked and
Blender's Python does not, so the resolver found, hashed and handed over
meshes that then came back as `no such source file`: a quarter of one
sweep. Both scripts now spell a long path with the `\\?\` prefix
(`openable` in `fbx_to_gltf.py`), so this is fixed rather than something
to work around — but it is why a very deep `$ART_CACHE` is worth avoiding.

The atlas is the manifest's `texture` line for an asset that has one, and
otherwise the pack's own shared atlas, picked by name. That guess is
recorded as `atlas` in the entry, because a preview rendered untextured
is a grey mesh that a model then describes, accurately and uselessly, as
grey — and the entry should say when the colours it describes came from a
guess. `textures` is what the scene actually bore.

**Picking that atlas is the guess that has been wrong most often**, and
each way it was wrong is now a rule. It was "the shortest name with
`texture` in it", which painted a thousand meshes of `POLYGON - Sci-Fi
Horror` with `Generic_Water_Texture.png` — one entry says "a subtle,
generic water texture" outright. It is now the file sharing the most
words with the pack's own directory name, `texture` breaking ties, then
the **fewest other words**, because the main atlas is the least qualified
name in a pack: `..._Signs_Texture_01_A` is the atlas for the signs.
Normal maps are excluded (they paint a mesh lavender) and so is the
pack's own store icon, which is named exactly after the pack and sits at
the top of its directory — both were found by their winning.

### When a mesh asks for a texture of its own

A pack's shared atlas is not the only texture in a pack, and only the
mesh is taken out of the archive — so a mesh whose material names its own
texture has a reference that dangles, gets the pack atlas painted over it
instead, and has its coordinates land wherever they land.

So the previewer says `wants <file name>` for every image reference it
could not load, **and a mesh that says it is not described yet**. What it
asked for comes out of the pack — into the tree it was exported from,
where the mesh's own relative path finds it — and the mesh is looked at a
second time. That costs one extra render for about one mesh in forty, and
no model call at all for the look that asked.

**A name the pack does not carry** is the ordinary case, not the odd one.
Synty's exporters name the `.psd` they painted from
(`PolygonGeneric_Texture_01_A.psd`), or the name a pack's atlas had two
versions ago (`PolygonHorrorSpace_Texture_01_A.png` in a pack that now
spells it `PolygonSciFiHorror_01_A.png`). No file placement can satisfy a
reference to a `.psd`, so the nearest thing the pack does carry is handed
to that mesh as *its* atlas instead — matched on the words the two names
share, with `polygon` and `texture` thrown away first because nearly
every Synty texture has them, and never on fewer than two words.

### The pack next door

**Synty build every pack in one project, so a pack's meshes name the
other packs' atlases as readily as their own.** The horror pack asks for
`PolygonVikings2_Texture_01.psd`, `PolygonShops_Texture_01.psd`,
`PolygonAncientEgypt_Texture_01.psd` and `city.psd`; its brick pillars
ask for `Brick_Small_01.png`, which lives in Dark Fantasy. On a machine
holding the library there is nothing to guess at — **the file name says
which pack it belongs to**, and that pack is on the disk.

So the search widens, weakest assumption last:

1. the file, exactly, in the mesh's own pack — this one also makes the
   mesh's own reference resolve, so nothing has to be substituted
2. the file it *meant* in its own pack, by shared words
3. those same two questions in the pack the **name** points at, best-named
   first: `PolygonApocalypse_Texture_01.psd` names four packs with
   `apocalypse` in them, and `POLYGON - Apocalypse` is the one with
   nothing else in its name
4. **that pack's own atlas.** A pack's textures are not always named after
   it — the Vikings pack calls its atlas `Texture_01.png` — so the name
   can identify the pack and never the file. Knowing the pack is enough
5. failing every hint, the exact file name in any pack at all, and never a
   near match at that range: that is how a mesh comes to be painted with
   something out of a different game

A borrowed atlas **names its lender** —
`atlas = "POLYGON - Vikings Pack/Texture_01.png"` — because
`Texture_01.png` on its own says nothing about where a mesh's colours came
from, and a texture out of another pack is a weaker answer than one out of
this one.

Over the two sci-fi packs this took the flagged lines from 35 to **2**,
and it is not cosmetic: `SM_Bld_Base_Pillar_01` wanted `Brick_Small_01.png`,
got it out of Dark Fantasy, and is now catalogued as "a tall, slender
square column of grey brickwork, weathered and chipped" instead of
whatever the sci-fi atlas made of it.

**What is left is what nothing can answer**: `Image`, `skybox.tif` — names
that point at no pack and match no file. Those stay flagged, which is what
a flag is for.

One thing none of this fixes: **coordinates that point somewhere dark.** A
cutout card whose UVs address a region of an atlas it was not drawn
against still renders black, and a describer will faithfully report a
black shape. The run names the file that was missing; the catalogue line
is the honest description of a wrong picture.

### What it is, and is not

`art/dex/` is **in git**, and it holds the same kind of thing
`art/manifest.toml` holds: file names, digests, counts and English. No
geometry, no pixels, nothing that could be turned back into a mesh. It is
tracked rather than cached because each line costs a Blender launch and a
hosted model call, and a gitignored copy would be bought again on every
clone.

It is a **catalogue, not a manifest**. Every line of the manifest is a
promise somebody typed and something checks; every `description` here is
a sentence a language model wrote about a picture, and nothing in this
repository can check it. Search it, read it, then look at the mesh —
`described_by` says what saw it, and an entry nothing looked at says so
in the description itself rather than reading like one that did.

### What is proved, and what needs your disk

`xtask/tests/dex.rs` runs the whole command against the fixture packs
with stand-ins for the two things CI has not got: a previewer and a
describer. The describer stand-in answers with the prompt it was handed,
which is what lets a guard read the catalogue and prove the asset's own
name and pack reached the model. Proved there: that a run writes a
catalogue that reads back, that measured numbers reach it, that a pack
the manifest never declared is still catalogued, that a described mesh is
left alone until it changes or `--force` says otherwise, that the search
answers a word from a description, that a describer answering nothing
writes nothing, and that a mistyped option is a refusal.

Not proved there, and only provable on a machine with the packs: that
Blender renders four legible views of a Synty prop, and that a hosted
model writes something true about the picture. Both were checked by hand
against `POLYGON - Apocalypse` and `POLYGON Sci-Fi Space` on the owner's
machine — the tarpaulin entry above is one of the answers.

## What a successful run looks like

```
$ cargo xtask art resolve
art: 1 asset over 2 packs, from /home/you/art/synty
art: taking POLYGON - Sci-Fi Space Pack/SourceFiles/FBX/SM_Prop_Crate_01.fbx out of
     /home/you/art/synty/POLYGON - Sci-Fi Space Pack/POLYGON Sci-Fi Space.zip (the archive stays as it is)
  crate_small              in POLYGON Sci-Fi Space.zip  9f2c1d4ab077  /home/you/space-trucking/art/cache/unpacked/...
art: converting 1 of 1 with blender /usr/bin/blender
  converted crate_small              -> glb/9f2c1d4ab077...-36488a626354.glb
art: wrote /home/you/space-trucking/art/cache/index.toml
```

Exit status 0, and `art/cache/index.toml` holds one `[asset.<id>]` table
per line of the manifest with the converted file and the four overrides.
A second `resolve` converts nothing, takes nothing out of any archive,
and needs no converter at all: the cache is addressed by everything the
conversion read, and the file an archive would be opened for is the file
that is looked for first, so both "already converted" and "already taken
out" are questions about a path rather than about a timestamp.

## What a failure looks like

This is the message the tool exists for, because on a fresh machine it is
the first thing it will ever do:

```
crate_small is not on this machine.

  pack      POLYGON Sci-Fi Space
  download  POLYGON Sci-Fi Space, the Source Files download
  declared  art/manifest.toml:114
  wanted    /home/you/art/synty/POLYGON - Sci-Fi Space Pack/SourceFiles/FBX/SM_Prop_Crate_01.fbx
  found     nothing: /home/you/art/synty/POLYGON - Sci-Fi Space Pack does not exist

  fix       Download "POLYGON Sci-Fi Space, the Source Files download" from your Synty
            account's downloads and put it, exactly as it arrives, at
            /home/you/art/synty/POLYGON - Sci-Fi Space Pack
            Leave it zipped if it came zipped; the archives are read where they lie.
            The directory is $SYNTY_STORE (/home/you/art/synty) plus
            `dir = "POLYGON - Sci-Fi Space Pack"` on art/manifest.toml:39.
```

Every missing asset is reported in one run, not one per run. A pack that
is present and does not carry the path reads differently from one that
was never downloaded — the first is a search and the second is a
download, and they have nothing in common. A download sitting loose in
`$SYNTY_STORE` with no directory of its own is named, and the fix is to
make the directory and move it in; it is not to unzip it.

Three more refusals worth knowing:

- **Nothing that opens a zip** names both programs that do, says which
  platforms already have which, and does not report your art missing —
  the pack is here and it is the reader that is not. That distinction is
  the difference between a package manager and an afternoon in your
  downloads folder.

- **A digest that no longer matches** stops the run and prints both, with
  the command that rewrites the line. A pack updated in the store is
  otherwise a mesh that silently became a different mesh, with override
  numbers beside it measured against the old one.
- **No converter** names Blender, its download page, both override
  variables, and the fact that `check` works without any of them.

## Proving the pipeline, with no Synty art at all

There are two fixture packs in the repository, both of them geometry this
project wrote, so the whole thing can be proved before any pack is
downloaded. One is a loose Source Files tree. The other is shaped like a
download nobody has touched: a directory the store named, spaces and
capitals in it, holding an icon and a zip with the assets wrapped in a
folder inside it.

Run it from the repository root. Every path in it is relative to that
root, so the block works as written on Windows, macOS and Linux:

```bash
SYNTY_STORE=xtask/tests/fixtures/store \
ART_MANIFEST=xtask/tests/fixtures/manifest.toml \
ART_CACHE=art/cache/fixtures \
  cargo xtask art resolve
```

Success is exit 0, a `converted unit_cube` line and a `converted
unit_pyramid` line, and two non-empty `.glb` files under
`art/cache/fixtures/glb/`. The pyramid is the one that proves the
interesting half: it came out of `A Zipped Pack/POLYGON Fixture
Pack.zip`, which is still a zip afterwards, and
`art/cache/fixtures/unpacked/` holds the two files the manifest named out
of the five in it — the mesh and its texture — and nothing else.

`ART_CACHE` is set only to keep the fixture run out of the cache a real
`resolve` fills: without it the run would write its own two assets over
`art/cache/index.toml`. Both are under `art/cache/`, which is gitignored
and disposable.

If that works, the pipeline works and what is left is finding the right
paths inside your packs:

```bash
SYNTY_STORE="$HOME/art/synty" cargo xtask art find crate
```

## The four overrides, and the frame they are written in

Every asset table carries four per-axis numbers:

```toml
scale = [1.0, 1.0, 1.0]
offset = [0.0, 0.0, 0.0]
rotation = [0.0, 0.0, 0.0]
fill = [1.0, 1.0, 1.0]
```

They were here from the first day, before anything read them, and the
reason is worth keeping said. Geometry in this game is a *pure
description* — `pieces::parts`, `room::seam_parts`, `room::charts`,
`poi::character_of` — that something else stamps into the world. That
is what makes swapping in a bought mesh a swap rather than a rewrite:
the description does not change, only what gets stamped.

But a description claims a **box**, and an imported mesh occupies some
unknown fraction of it. `poi::Shape::fill` is the existing precedent, and
it cost something to learn: five stations each wrote a hoop "set into the
deck", drew a wafer floating in the middle of its frame, and could not
write any number that cured it, because the containment law was reading
the frame and not the body. The fix was a field saying what fraction of
its frame a body actually fills. The whole cost of that was **the field
not existing when the descriptions were authored**.

### The placement frame

Something reads them now, so the frame they are written in is an API, and
this is it.

A cargo kind's description claims a box: its `Kind::upright` cells across
and up, and the one cell of depth every rig is composed within
(`pieces::RIG_NEAR..RIG_FAR`). **That box is `[-1, 1]` on every axis of
the placement frame** — the same normalised frame `poi::Fitting` states a
station's hardware in, one box down, so the vocabulary is one vocabulary.

| | what it means |
| --- | --- |
| `scale` | the converted file's own units, carried into berth half-units |
| `rotation` | degrees about x, then y, then z, taken in the box's own axes |
| `offset` | where the body's middle sits, in berth half-units — this is `poi::Fitting`'s `at` |
| `fill` | what the body then occupies of the box, per axis — this is `Fitting`'s `half`, and `Shape::fill`'s meaning |

In that order. The mesh is carried onto its own measured middle, scaled,
turned, and set down at the offset:

```text
world = berth pose ∘ T(offset ⊙ berth half) ∘ R(rotation) ∘ S(scale ⊙ berth half) ∘ T(−measured middle)
```

`|offset| + fill ≤ 1` on an axis is exactly "the body stays inside its
berth". It is **not enforced**.

Three consequences to know before writing numbers.

**The mesh is centred on its own bounds, not on its origin.** A Synty
prop often sits on its own base. `offset = [0, 0, 0]` has to mean
"centred in its berth" for the arithmetic above it to mean anything, so
the converter's measured middle is subtracted first. A converter that
reports no bounds leaves the mesh on its own origin, which is the only
honest thing to do with a body whose size nobody knows.

**A berth box is a cube for a one-cell kind and 1:2:1 for a `1×2` one**,
so the frame is anisotropic on the tall kinds. A rotation that is not a
quarter turn shears a body there. A per-axis `scale` is how to answer
that, or turn the mesh in Blender and leave `rotation` alone.

**A quarter turn turns the frame with the body.** `scale` is per-axis in
the mesh's own frame; `half` is per-axis in the frame's; and the mesh is
scaled along its own axes *before* it is turned. So the half-unit `scale`
is counted in is the one belonging to the frame axis that mesh axis lands
on — `art::Dressing::landing`, which is the identity when `rotation` is
zero. That is why nothing needed it for a year: every rotated declaration
in the manifest sat in a frame that happened to be square across the pair
its turn swapped, so the two readings agreed. A trade room is 4.4 m
across and 3.85 m deep and is not square, and the first station fitting
turned a quarter about `y` — Venus's rope line — asked for a `fill` of
twenty-three on one axis. The resolver refused it and was right to: a
`fill` is a fraction of a frame, and a fraction of the wrong axis is not
one. With the frame turned instead, `scale = 1 / measured_half` with
`fill = [1, 1, 1]` means "fills its frame" under **any** quarter turn,
which is exactly what the refusal above already prints as its advice.

The one declaration this moved was the gas canister, whose berth is
`1:2:1` across the pair its quarter turn about `z` swaps: its `scale`
came out of the old reading with the anisotropy hand-cancelled into it,
`x` and `y` in the ratio 2, and the cure is the two numbers swapped. Its
body is in the same place, the same size, to five decimal places; only
the bookkeeping changed.

**The game draws the index's numbers, not the manifest's.** An edit to
`art/manifest.toml` reaches the game through `resolve`, which is also the
only moment it is checked, so an edit is followed by a `resolve` before
it shows.

### `dresses`: which body a mesh stands in for

One optional key per asset says what the mesh is *for*:

```toml
dresses = "cargo/suspicious_crate"
```

The namespace is there from the first line so that a second and a third
kind of body can exist without re-spelling anything. There are three the
resolver accepts: `cargo`, `fabric`
([walls, deck, deckhead and doorways](#the-fabric-namespace-walls-deck-deckhead-and-doorways))
and `fitting`
([a station's own furniture](#the-fitting-namespace-a-stations-own-furniture)),
and anything else is a refusal naming what it knows.

**Nothing dresses cargo any more.** A cargo kind is drawn by props fitted
from their bounds (see [Props](#props-placed-by-id-boxed-by-bounds),
"Cargo is props"), so the cabin reads a `cargo/` binding as a *stranger*
and draws nothing from it. The namespace stays valid in the resolver only
so that an older manifest still reads.

The resolver checks the *shape* of a binding and deliberately not its
meaning. The other half is the cabin's reader, which names on stderr any
binding the game has no body for — a *stranger* — and leaves that body
undressed.

### The `fitting` namespace: a station's own furniture

Cargo is dressed one mesh per kind and the shell one mesh per role. A
station's furniture is dressed one mesh per **object**, and an object is
a *group* of `poi::Fitting`s:

```toml
[asset.cell_grille]
pack = "police_station"
source = "SourceFiles/FBX/SM_Bld_Wall_Cell_02.fbx"
texture = "SourceFiles/Textures/Alts/PolygonPoliceStation_Texture_01_A.png"
dresses = "fitting/guild_shopfront"
```

**A `Fitting` is a primitive and an object is several of them.** The
Guild's shopfront is five brass bars and the rail they hang from; its
chute is a drum, a collar and a throat; its plaque is a frame and the
enamel in it. Nobody sells a bar. So the thing a binding names is the
OBJECT, and what says which fittings are pieces of one is
`poi::Fitting::part_of` — every fitting in one station's
`Character::decor` sharing a name there is one object, and a bought
module stands in for the whole group at once. The whitebox draws exactly
the pieces no module stands in for (`room::furnish`), so a station whose
chute is bought and whose plaque is not keeps its cut plaque.

**It is deliberately not `Fitting::called`.** That name is a *seat's*
address and the two answer different questions: the plaque's enamel is
seated `On("plaque frame")` and is `part_of("plaque")` — one name for
what holds it up, one for what it is part of. Fused into a single field
the enamel would be seated on its own group, and nothing holds itself up.

**The name is the station's spelling and then the object's** —
`fitting/guild_shopfront`, from `art::piece_binding` — because a binding
is `<namespace>/<name>` with no third part to put the station in, and
fifteen stations would otherwise race for the word `counter`. The
station half is derived from `Host`'s own `Debug`, for the reason the
cargo half is derived from `Kind`'s: a second table is a table that falls
out of step. `art::piece_named` answers a name by searching what the
stations actually declare, so a `part_of` nobody wrote is a stranger
rather than a table that silently never applies.

**The frame is the object's own box** (`poi::piece_box`): the union of
its pieces' `Fitting::span`s — the bodies, not the frames they are drawn
in, for the reason `span` exists — in the room's own fractions, carried
into the world by `room::fit`. So the four numbers mean exactly what they
mean in a berth and in a run of wall, and because the frame is derived
from the whitebox object itself, `scale = 1 / measured_half` with
`fill = [1, 1, 1]` is usually right here: the bought body should occupy
the space the cut one occupied. That is the number `resolve` prints when
it refuses.

There is no `room` line and no fallback: an object belongs to one
station, and a module bought for the Guild's chute is not a module for
anybody else's.

#### What is deliberately not dressed, and why

**Anything whose reading is its light.** A Synty atlas carries no
emissive, so a bought body cannot glow ("Light is not a drawing", below),
and a cargo lamp survives being bought only because `build_kind` keeps
the parts that *light* and drops the parts that *draw*. A station's lit
decor has no such split — it is one `Coat::phosphor` slab and nothing
else — so buying it would put a dark prop exactly where the room's whole
meaning was. Left cut, everywhere: the Guild's seizure beacon and the
violet throat of its chute, Venus's picture light, Earth's dying grow
strip, Jupiter's pilot slit and furnace port, the Umbra's leaking tins,
Neptune's rim lamps, the Parlor's cove and its seven.

**The Wanderer, entirely.** Its pillars hold nothing up, its fourth
collar has nothing under it, and its free-standing panel is "the only
surface in the game with no visible way it was made". A purchased body
arrives with a way it was made written all over it, so buying one would
answer the question the room exists to ask. It names no objects at all,
which is how a station says so.

**And a pick whose mesh fights the object's box.** The frame is the
whitebox object's own proportions and `scale` is per-axis, so a mesh
whose aspect is a long way off gets stretched into something else: a
sagging casino cord is long along its own `z` and Venus's rope line is
long along the room's `x`, which per-axis fitting turns into a squashed
disc. Two picks were dropped for this rather than shipped bent —
`venus_rope` and `mars_counter` — and both stay named objects with no
table, which is exactly what an object nobody has picked a mesh for looks
like. The cure when it matters is a `rotation`, and a quarter turn there
makes `scale` depend on the room's own aspect rather than only the
mesh's, which is a thing to work out in Blender and not in a text
editor.

Two constraints ride on every pick and both come from the art direction:
**no hazard striping**, which is `Consume`'s alone, and **no legible
text**, which the zero-text law forbids anywhere a player can see it.

### The fabric namespace: walls, deck, deckhead and doorways

Cargo is dressed one mesh per kind. The room's shell is dressed one mesh
per **role**, and the room decides how many of each it needs:

```toml
[asset.wall_panel]
pack = "scifi_space"
source = "SourceFiles/FBX/SM_Bld_Wall_01.fbx"
texture = "SourceFiles/Textures/PolygonSciFiSpace_Texture_01_A.png"
dresses = "fabric/wall"
```

That one table dresses every wall of every room aboard. `room::cladding`
turns each placed room into a list of **frames** — a box with a middle,
half-extents and a turn, the same vocabulary a berth is — and `rebuild`
stands the declared module in each frame with the same four numbers and
the same arithmetic that stands a crate in a berth
(`art::Dressing::pose_in`). `scale` is mesh units per frame half-unit, so
a panel declared to fill its frame fills a long wall and a short one
alike, stretched to each. The six roles:

| role | what fills it | the frame |
| --- | --- | --- |
| `fabric/wall` | a wall panel | a run of wall: from the chart plane out to the middle of the padding cell; from a skirt under the deck to the deckhead; as wide as the run divided by the nearest whole number of panels. Local `+z` points **into the room**. Also stood, upside down, over every mated doorway as the lintel |
| `fabric/floor` | a deck tile | a rectangle of the deck pan, cut round the hatch; the pan's own thickness, top at the deck |
| `fabric/ceiling` | a deckhead tile | the same over the deckhead, cut round the ladder port; also the cover over a ladder port drawn shut |
| `fabric/door` | a door frame, leaf and all | a door drawn shut: the aperture grown a cell each flank, three quarters of a cell under the deck and a cell over the head, in the wall's own depth slice |
| `fabric/doorway` | the same frame, leaf hidden | a mated door: **the same box**, drawn by each of the two rooms. The `leaf` line names the node to hide |
| `fabric/hatch` | a hatch cover | a hatch drawn shut: its aperture, the pan's thickness |

Two numbers about the frames are the pack's and not the room's, and they
are constants in `room.rs` with the reason beside them: a wall panel is
**five cells** wide at its natural size (this kit is built to a grid, and
the grid is the cargo cell — one Synty unit is 0.55 m, a panel is 5 × 4
above the deck and a room is 4 high), and a panel carries a **skirt a
quarter of its height** under the floor line. The frame reaches under
the deck by that much so that `fill = 1` on the height axis means the
whole module, because `fill` may not exceed one: a module that outgrows
its frame wants a bigger frame, and this is it.

**Where a module sits in its frame is the manifest's business**, exactly
as it is for cargo, and the shipped numbers make one choice worth
knowing about. Every panel in this kit carries a plinth at the floor
line and a cornice under the deckhead that stand a fifth of a metre
proud of the panel body. The game hangs cargo on its walls with its back
a hair in front of the hull's own face and stands cargo on the deck's
edge cells, so a plinth at natural depth is a shelf through every crate
along the wall. The shipped `scale` on `z` squeezes the relief to about
an eighth, which keeps every bit of it inside the notch the room's paint
already rides in (`room::NOTCH`): the panel body lands on the box face
where the whitebox hull's face was, the cornice reaches the chart plane,
and nothing a berth composes is touched. A wall reads as panelling. It
is a number on a line, and a wall that may protrude is a different
number.

**A shut door and an open one are the same mesh, and the pack decided
that too.** Every `SM_Bld_Wall_Doorframe_0N` in this kit is a panel with
a real opening cut through it and the leaf hung in that opening **as its
own child object**, named `SM_Bld_Wall_Door_0N`. Measure the file as one
body and it reads sealed; measure the frame alone, by raycast, and the
opening is there. Synty ship no blendshape and no animation clip for it,
in the source download or the `.unitypackage` — the slide is the
buyer's — but the leaf is a node, and a node can be hidden.

So the two states are one module in one box. `fabric/door` is the mesh
as it comes and `fabric/doorway` is the same mesh with the leaf hidden,
which is what the manifest's `leaf` line names and `art::Open` does once
the scene has landed. Each of the two rooms draws its own mouth, both
reaching the middle of the padding cell, so they meet back to back where
nothing sees the join.

That is worth stating as a *rule about kits* and not as a fact about one
file: **a module's states are its nodes**. This repository read "every
Doorframe is sealed" off a measurement of the whole file for a while,
and paid for it with a doorway that swapped one mesh for a different one
at every dock — the wall appeared to change shape when a room came
alongside. `cargo xtask art dex` counts a file's meshes and does not name
its objects, which is how the leaf went unseen; when a kit part has a
moving half, look for it as a child object before concluding it has none.

The whitebox parts a module stands in for say so on the part
(`room::SeamPart::replaced_by`): the stiles, lintel and passage of a
doorway, the leaf and rivets of a shut door, the sunk leaf, coaming,
hinges and pull of a shut hatch. The parts that are *readings* — the
jamb lamp, the amber latch and its plate, the tread — name nothing and
are drawn under any dressing. A role nobody declared is drawn by the
whitebox, so a manifest with walls and no floor stands bought walls on
a cut deck, and a doorway nobody bought a frame for keeps its stiles.

#### `leaf`: the node a doorway draws open

```toml
[asset.door_frame_open]
source = "SourceFiles/FBX/SM_Bld_Wall_Doorframe_02.fbx"
dresses = "fabric/doorway"
leaf = "SM_Bld_Wall_Door_01"
```

One optional key, and only beside a `fabric/` binding — a `leaf` next to
a crate, or next to no binding at all, is refused the way a stray `room`
line is, because it is a line that could never apply.

The resolver checks that shape and **never opens the mesh to look for
the node**: it has no reader for a converted file and wants none. So the
first place the name meets the file is the running game, and a doorway
whose leaf is misspelled is a doorway drawn shut — which is the one
thing the key exists to prevent. `art::open_doors` therefore says so on
stderr, once, naming the node it could not find, and leaves the frame as
it came.

The key is carried on every binding and read by `fabric/doorway` alone.
That asymmetry is deliberate: the shut table and the open table are the
same mesh with the same four overrides, and what separates them is the
role, not the numbers.

#### `room`: one mesh, many colours

```toml
[asset.wall_panel_burner]
pack = "scifi_space"
source = "SourceFiles/FBX/SM_Bld_Wall_01.fbx"
texture = "SourceFiles/Textures/Alts/PolygonSciFiSpace_Texture_02_A.png"
dresses = "fabric/wall"
room = "burner"
```

A `fabric/` binding may carry a `room` line naming a room kind by its
own spelling in snake case (`cabin`, `burner`, `trade`, `wreck`,
`parlor`, `pump`), and a table with one dresses that kind alone, winning
over the table without one. **That is how a room gets its own colour,
and it is the only way a bought mesh gets one.** Synty's UV strategy is
that every face of every mesh in a pack is mapped onto a flat swatch of
one shared atlas, and the pack ships the same atlas repainted under
`Textures/Alts` — `_01_B` through `_01_F` recolour the accents, `_02`,
`_03` and `_04` change the family — with the swatch layout held fixed so
that any mesh reads correctly against any of them. A recolour is
therefore a second `texture` line on the same mesh and nothing else. The
cache is addressed by the atlas as well as the mesh, so the two tables
are two `.glb` files and the mesh is converted once per colour.

The manifest repaints nothing, and will not: the palette governs the
materials the cabin authors, a bought mesh speaks its atlas, and
choosing which atlas is the whole of the cabin's say
(docs/ART_DIRECTION_3D.md, "Two voices"). `room` is refused beside a
`cargo/` binding and beside no binding at all, because a crate is the
same crate in every room and a line that could never apply is this
file's idea of a bug.

The cabin's reader takes the roles and the room kinds the same way it
takes cargo names: a `fabric/gable`, or a `room = "attic"`, is a
stranger it names on stderr.

One thing about looking at it: **`--shot` waits for the art.** The
screenshot's settle is forty-five pinned frames, and on a small machine a
dozen scenes with a 2048² atlas each are still loading then, so a shot of
a dressed room used to be a picture of the void. In the default build
the shot fires once every scene the index named has loaded (or failed,
which is a whitebox and a sentence on stderr). The first dressed room
was photographed on a 7 GB laptop, where the dressed build also runs
close to the memory the integrated GPU shares with everything else — a
dressed session there is worth keeping short.

**What is not there yet**, said plainly: a wall is one panel repeated,
with no alternation between variants; and the pack's emissive strips
are painted, not lit, because the converter carries the base atlas and
nothing else — which is also what the lamps-are-cargo law would want.

#### `unletter` and `drop`: no words on anything

The house rule is that nothing legible is drawn, and a Synty prop's
decals are faces UV-mapped onto words in the shared atlas — Sci-Fi
Horror's decal sheet carries `NERVNET`, `SYNCOMM` and `NO STEP` in each
of its three colours, the room-name column, crew names, packaging. Two
per-asset lines take them off in the conversion, so the mesh keeps its
shape and the atlas stays the pack's:

```toml
[asset.sm_prop_cockpit_l_01]
...
unletter = [[0.25, 0.44, 0.31, 0.475, 0.2817, 0.4397], [0.428, 0.366, 0.46, 0.428, 0.436, 0.3892]]

[asset.sm_prop_cage_01]
...
drop = ["SM_Prop_Cage_01_Glass_01", "SM_Prop_Cage_01_Glass_02"]
```

**`unletter`** is rows of `u0, v0, u1, v1, u, v`: every face whose
texture coordinates *all* lie in the rectangle has each of them moved to
the point `(u, v)`, so the face wears one swatch of plain colour. Numbers
are fractions of the picture with `v` counted **down from the top**, the
way the PNG reads in an image viewer — find the words there, then pick a
point of the panel's own background colour nearby (one at least a dozen
texels clear of anything at 1024², so the shrunk atlas still reads it
plain). A row of four numbers deletes the faces instead, for lettering
that is a decal plane of its own. "All inside" rather than "centred
inside" because some faces are mapped across half the atlas, and a
generous rectangle should never catch them. The rectangle applies to
every material's coordinates, which is right as long as it sits on the
picture the words are on; the run says how many faces each row moved,
and a row that moved none is a rectangle in the wrong place.

**`drop`** removes mesh objects by name before export: the cage's two
panes of glass, which Unity draws with a glass material and the
conversion draws as an opaque slice of the atlas, room names and all.

Both run in `xtask/blender/fixup_gltf.py`, which imports
`fbx_to_gltf.py`, wraps its export, and runs its `main`, so a fixed
asset converts exactly as before and is edited just before the file is
written. A separate script on purpose: `fbx_to_gltf.py`'s digest is in
every converted file's name, and editing it would convert all nine
hundred again. The fixups' JSON (`$ART_FIXUPS`) and that script's digest
are folded into the recipe of only the assets that ask
(`Converted::fixed`), so an edit to a rectangle converts that one mesh.
A manifest asking for fixups needs Blender; `$ART_CONVERTER` is refused
for it rather than silently leaving the words on.

Fixed so far: the ship's flight desk (`sm_prop_cockpit_l_01`, `NERVNET`
on the side tower and `SYNCOMM` on two panels), `sm_prop_workbench_03`
and `sm_prop_supercomputer_01` (`NERVNET`, on the eye too, and
`SYNCOMM`), `sm_prop_cage_01` (the panes) and `parlor_video_poker` (the
`VIDEO POKER $$$` marquee, painted its own red). The screens' own
pictures (`SYSTEM CONTROL`, `SYNCOMM.NET`) are separate textures and are
not touched: at 480×270 they are a few pixels of grey.

**A row of eight numbers reframes**: `u0, v0, u1, v1, f0, g0, f1, g1`
stretches the rectangle's faces into the second rectangle, so a picture
with a word along one edge keeps the picture — the slot cabinet's
temple topper without `ANCIENT TREASURE` under it, its reels without the
`SPIN2WIN` banner, the prize wheel's `LUCKY SPIN!` board slid onto its
own sunburst. **`unletter_on`** is one string per row naming the
picture (file name, no extension) or the object the row is about, `""`
for every face: a mesh wearing two pictures can have a word on one in
the same corner of the square as the other's swatches (the slot
cabinet's `games_01` screen over 46 atlas faces), and a table and the
wheel set in it share one picture.

The Parlor's second pass: the prize wheel's numbers (each segment its
own plain colour), the roulette, craps and blackjack felts plain green,
the ATM's sign blank, and the arcade cabinet's `BOOP-A-MOLE` and score
digits (`cargo_slot_machine_2`, still retired as a cargo look but
standing in the Parlor's banks).

#### `glow`: a neon is not paint

A neon converted at the pack's own emission strength of one reads as
paint in this renderer — the cabin's own lit things run at 4 and over
(`glow.rs`), which is where the bloom starts. **`glow = 4.0`** in an
asset's table is a fixup like the two above: `fixup_gltf.py` turns the
Emission Strength of every material whose emission is fed by an image
up to it, and the exporter writes it as
`KHR_materials_emissive_strength`, which Bevy reads.

Casino's neons need no line: their Unity material is the pack's neon
shader (`SyntyStudios_Polygon_NeonShader`), which `unity.rs` now reads —
`_AlbedoMap` for the paint, and an `_Emission` that is a chase pattern
scrolled along the second UV set, multiplied by the (saturated) albedo
and `_Brightness`. A still frame cannot scroll, so the light is the
albedo itself and `_Brightness` arrives as the asset's `glow`. Before,
neither property name was known, so the slot was silence, the declared
atlas painted it, and the declared emissive atlas lit it at one.
Nightclubs ships no `.unitypackage` here, so its neon shapes carry the
line by hand.

### The promise, and where it meets the fact

`scale` and `fill` are **redundant on purpose**, and the redundancy is
the mechanism. `fill` is a promise living in a public repository,
readable with no art on the machine.
`scale` times the mesh's own measured size is the fact, and it lives on
the owner's disk. `cargo xtask art resolve` is the one place both exist
at once, so it is where they are made to meet:

```text
crate_small is not the size cargo/suspicious_crate says it is.

  axis      x
  declared  fill [1.0, 1.0, 1.0]
  measured  [0.5, 0.5, 0.5] of its berth box
  from      a mesh [0.5, 0.5, 0.5] half-units across, at scale [1.0, 1.0, 1.0]
  off by    -0.5000, and 0.02 is the slack

  fix       Either the mesh moved under the line or the line was a guess. If the
            mesh is the one you want, paste this and the promise is true again:

              fill = [0.5, 0.5, 0.5]

            If it is the SIZE that is wrong rather than the claim, this scale puts
            the mesh exactly in its berth, and `fill = [1.0, 1.0, 1.0]` with it:

              scale = [2.0, 2.0, 2.0]
```

The slack is **0.02 of a berth half-extent** — a fiftieth of the
half-box, about 5 mm on a one-cell kind. That is coarser than the two
decimals a `fill` is written with by hand; tighter and a correctly-rounded `0.18` is a
refusal, looser and a mesh can be a centimetre bigger than the box every
containment rule reads for it.

**Only an asset with a `dresses` line is asked.** The identity
`fill = [1.0, 1.0, 1.0]` is the default, and it is the claim most
imported meshes turn out to break; refusing it before anything reads it
would make the manifest impossible to write in the order people write it
— a path first, a digest second, the numbers last.

### The converter contract, extended

A converter is run with the mesh, the file to write, and — when the
manifest declared them — the atlas to paint with and the emissive atlas
to light with, in that order:

```text
<program> <source> <destination.glb> [texture [emissive]]
```

and, when the pack's prefab dressed the mesh, with `$ART_MATERIALS`
naming the plan described under "one atlas is not every material"
below. An environment variable rather than a fifth positional, so a
converter that has never heard of it is exactly as conforming as before.

**The `texture` line is a declaration, and this is where it is spoken.**
It used to be a hint acted on by arrangement: the resolver copied the
atlas beside the mesh and into a `Textures/` folder, and left it to the
FBX's own relative texture reference to find one of them. That works for
a mesh file that names its atlas, and Synty's commonly do not — they
assign their materials in Unity, through the `.unitypackage`'s `.mat`
files, so the FBX carries a bare material naming no image. A file that
names nothing resolves nothing, and the crate renders grey.

So the atlas is now an argument, and the Blender script this repository
ships assigns it as the **Base Color of every material that has no image
texture of its own**, creating a material where a mesh has none, before
it exports. The staged copies stay exactly where they were, because **an
FBX that names its own texture still wins**: it resolves against them
during import, the material comes out of the importer already carrying an
image, and `paint_with` leaves it alone. The declaration fills a silence;
it never overrules a statement.

**A reference is not knowledge.** That distinction cost a second grey
crate. Synty's FBX files often DO name a texture — by the path of the
tree they were exported from, sometimes a `.psd` that was never in the
pack — and Blender answers a reference it cannot resolve with a
placeholder image datablock: a name, a filepath pointing nowhere, no
pixels. The old rule asked "is there an image on this node?", the
placeholder answered yes, and the material was skipped as one that knew
its own texture. So what `usable_image` asks now is whether the pixels
can be got at at all — decoded in memory, packed into the file,
generated, or a filepath that resolves to a file that is there — and a
material whose every image reference is a placeholder counts as silence.
Such a material has the atlas **rebound onto the importer's own node**,
because the nodes, links and UV coordinates around it are exactly what
the FBX asked for and only the pixels are missing.

The boundary is deliberate: **one loadable image anywhere in a material
leaves the whole of it alone**, even if another slot is broken.
Overruling half of what a file says is how a fallback turns into a
correction.

**And a flag is not pixels.** That cost a third. With the atlas declared,
staged, handed over and the rebind in place, the same crate came out grey
under Blender 5.0, whose importer answers the same unresolvable `.psd`
reference with a placeholder that reports `has_data` — and a size of
nought by nought. The rule that asked whether the pixels were already in
memory took the flag at its word, and the refusal below, asking the same
question, agreed with it. So `usable_image` now asks for the image's
**size**, which Blender can only answer by opening the file: a reference
that resolves nowhere comes back 0×0, and 0×0 is silence whatever the
flag beside it says.

**And a colour is not a light.** That cost a fourth conversion, and it
was not grey: a floor lamp came out lit all over, at the brightness of
its own paint. Its FBX names *two* textures it cannot find — the colour
atlas and, because the pack lights the fitting, the emissive atlas
beside it, which the importer wires into the material's emission with
the strength turned up — and the rebind, asking only which nodes held no
pixels, fed the colour atlas to both. An image node feeding emission is
never a place for the colour atlas. Where the manifest declares an
`emissive`, `light_with` rebinds *that* onto the importer's node, the
way the colour one is rebound; where it declares none, `unlight_strays`
unwires the reference, turns the strength back to nought, and says on
stderr which file the FBX asked for — because the pack almost certainly
ships it and one line is the cure. The mesh is converted unlit rather
than lit with the wrong picture. Forty-odd bodies in this manifest had
been doing the same thing quietly — every fitting off a pack whose FBX
names its emissive — and read flat and bright in a room whose lamps
they ignored; they are lit by the room now, which is what the
lights-are-cargo law was always owed.

**And one atlas is not every material.** The fifth defect was walls
painted with noise. A Synty wall has several material slots —
`SM_Bld_Wall_Window_02` wears the pack atlas on its trim and the tiling
`Walls/Wall_01.png` on its panels — and its FBX names neither: its
references are `.psd` files from *other packs* on Synty's Dropbox
(`PolygonShops_Walls_Texture_01.psd`). Every slot was silence, every slot
got the declared atlas, and the panels' tiling UVs sampled the whole
atlas. Looking the names up by file name does not fix it, because the
names are wrong: across the 1,020 FBX files in Sci-Fi Horror, about one
reference in fifty names a file the pack ships.

The pack does know, in its `.unitypackage`: each mesh has a prefab, the
prefab gives each renderer one Unity material per slot in the FBX's own
slot order, and each `.mat` names its albedo and its emission map. So
`resolve` now reads that (`xtask/src/unity.rs`). Once per package it lists
the tar and takes out every `pathname`, every `.prefab` and `.mat`, and
every image a material names, into `art/cache/unity/<pack>/<package>/`
— a minute or two per pack, once, which made the first `resolve` over
this manifest's twelve packs about twelve minutes longer. It re-reads
only when the package's size or date changes. For each asset it finds the prefab, and
hands the converter a plan — `$ART_MATERIALS`, a JSON file in the stage
directory — saying which image, flat colour and emissive each slot
wears. `dress_from` in the script pairs the plan's renderers with the
scene's objects (by name, then the root renderer, then a slot count no
other renderer shares), paints each silent slot as Unity would, and
lights only the slots whose Unity material emits — so the atlas trim's
lamps glow and the tiling wall beside them does not. `paint_with` and
`light_with` then fill whatever is still silent, exactly as before; a
pack with no `.unitypackage` converts exactly as before.

The declared `texture` still decides where it can be right: on a
colourway of the slot's own atlas (a manifest that chose `_02_B` keeps
it), and on any slot where both it and the prefab's image are tiling
textures — the ship re-skins the Generic kit's brick and plaster with
`Wall_01.png`, on purpose. Where one is a swatch atlas and the other is
not, or they are two packs' atlases, the prefab's image wins, because the
declared one would be sampled through UVs drawn for a different picture.
"Atlas" is read off the name (`…_01_A`, `…Texture…`), which is all there
is to go on. The script says on stderr what it dressed, slot by slot,
and what it could not pair.

Only `resolve` reads the packages; `check` still never opens a
`.unitypackage` for a mesh its Source Files carry.

**And a colour is not a surface.** The sixth defect was the Guild's
hangar shutter, lit only from the hangar's side whichever way its leaves
were hung. Its FBX names a normal map it cannot find as well as the
colour atlas, the importer wires that placeholder through a Normal Map
node into the shader's Normal, and the rebind fed the colour atlas to it
too — so the `.glb` carried the albedo as its `normalTexture`. A dark
rust swatch decodes to a tangent-space normal pointing *into* the
surface: every face shaded as if turned away from its own lamps, lit by
what stood behind it. 111 of the 940 meshes carried it — 54 of them Sci-Fi
Horror's (the wreck, the shutter), the rest Sci-Fi Worlds, Apocalypse,
Cyber City and a few more — and they read dark under the room's lamps
and lit by whatever stood behind them. `unwire_normals` now takes every
silent image off the shader's normal inputs before the colour rebind,
and the mesh shades by its own vertex normals; a normal map that loads
is a statement and is left alone with the rest of its material.

Editing the converter converts everything again, so `resolve` converts
several meshes at once: `$ART_JOBS` of them, by default half the
machine's threads. Each is its own Blender in its own stage directory;
they share only `tex/`, whose pictures are named for their content and
written under a per-thread partial name, then renamed.

**And a conversion handed an atlas it painted nothing with is refused.**
Before exporting, the script checks that at least one material in the
scene bears an image that can be loaded, and if none does it exits
nonzero, names the atlas, and writes no file:

```text
the declared atlas reached no material: <path to the staged atlas>
  <source> exported N material(s), and not one of them bears
  an image that can be loaded — so this .glb would be grey wherever the
  atlas should be. A conversion handed a texture and painting nothing is
  the defect the texture argument exists to fix, and it is silent, so it
  is refused here rather than discovered in the cabin.
```

This is part of the converter contract and not a nicety. All three grey
crates were conversions that **succeeded**: exit zero, a measurement
printed, a file of an entirely plausible size — and a `.glb` with no
image in it is a perfectly valid `.glb`, so nothing between the converter
and the cabin could tell. The script is the only program in the pipeline
that can see a material, so the check belongs there and nowhere else. It
applies only when a texture was handed over: a manifest with no `texture`
line has declared nothing, and a grey result there is an unfinished
manifest rather than a failed conversion.

It is also exactly as sharp as the question it asks. The third crate
walked through it, because the refusal counts an image by `usable_image`
and `usable_image` was the thing that was wrong. That is deliberate and
stays so: one predicate, used by the painter and the refusal alike, so
the two can never disagree about what counts as painted — which means a
fix to what counts is a fix to that one function.

A converter that ignores the third argument is **not in breach** — the
atlas simply resolves nothing, which is the honest outcome for a program
that has never heard of this repository. One thing to know if you wrote a
converter against the older contract: `ART_CONVERTER=/bin/cp` no longer
works, because `cp` means something specific by a third argument. A
two-line shim does:

```sh
#!/bin/sh
cp "$1" "$2"
```

The measurement has to come from the only program in the pipeline that
can see a mesh. So a converter may print one line on standard output:

```text
aabb <min x> <min y> <min z> <max x> <max y> <max z>
```

in the **converted file's** axes, not Blender's — `export_yup` turns
Z-up into Y-up on the way out, and a number that names the wrong axis is
worse than no number. The Blender script this repository ships does it
(`report_bounds` in `xtask/blender/fbx_to_gltf.py`). The whole of a
conforming converter is still `cp` and a `printf`, which is the property
the contract was shaped for.

A converter that prints nothing is **not in breach** either: FBX2glTF has
never heard of this repository. The run says which promises went
unchecked and what to print to be checked, rather than refusing what it
cannot see.

The measurement is filed under the same name the converted file is, as
`glb/<name>.aabb`, so a warm cache keeps the check running. A check that
only ran on the run that happened to convert would be a check that stops
running the moment the cache is warm.

### Every image once: `tex/`

Blender embeds every image a mesh uses in the `.glb` it writes, and Bevy
uploads every embedded image as a texture of its own. A Synty pack
paints hundreds of meshes from one 4096² atlas — 64 MiB on the GPU as
RGBA8 with no mipmaps — so a scene of forty props off one pack held forty
copies of it. On the port view that came to 6.6 GB of one process's
video memory, with the card at 9.9 of its 10 GB.

So after the converter writes a `.glb`, the resolver takes each embedded
image out into `art/cache/tex/<sha256 of its bytes>.png`, rewrites the
image as `"uri": "../tex/<that>.png"`, and drops its bytes from the
binary chunk (`xtask/src/glb.rs`). Blender writes the same source image
as the same bytes every time, so across this manifest 443 image
references are 69 files. Bevy's glTF loader loads a `uri` image through
the `AssetServer`, and the server hands back one handle per path —
including, in 0.19, for two loads of one path with different loader
settings (its own `same_asset_different_settings` test asserts it) — so
one file is one texture however many scenes use it. The same port view
now peaks at 2.4 GB: 65 images instead of 163, 32 of them 2048² or
larger instead of 124.

A `.glb` whose `tex/` files are missing is converted again rather than
called done, and a file that is not a binary glTF — a stand-in
converter's copy — is left exactly as it is.

### What the game draws: `drawn-1024/`

`tex/` still held 73 distinct 4096² pictures at 64 MiB each with no
mipmaps (Bevy generates none for a PNG), so a scene touching a few
packs cost a gigabyte and a half of texture. The game renders into
480×270; a prop filling a quarter of that screen samples perhaps a
hundred and twenty texels across a 4096-wide atlas. So after converting,
`resolve` writes the set the game loads (`xtask/src/shrink.rs`):

```text
drawn-1024/glb/<the same name>.glb   a copy of the converted file
drawn-1024/tex/<the same name>.png   its texture, box filtered to 1024
```

A converted file names its pictures `../tex/<digest>.png`, so a copy
one directory down names the shrunk ones with no rewriting, and every
picture keeps the file name a colourway's `from` is matched on. The
index's `glb` and skin lines point into `drawn-1024/`; `glb/` and `tex/`
stay exactly what the converter wrote. The filter is the cabin's own
(`guise::shrink`: two-by-two blocks of the stored bytes, averaged,
halved until the longer side is 1024), done by Blender
(`xtask/blender/shrink_png.py`, four launches at once, about four
minutes for the 108 large pictures) because this package has no
dependencies and Blender is the one program here that reads and writes
PNG. Anything already at or under the edge is copied, so the fixture
packs need no Blender for it. `$ART_TEXTURE_EDGE` picks another power of
two, into `drawn-<edge>/` beside this one.

Measured with `--shot` (its texture line) and the process's dedicated
GPU memory sampled while it ran:

| scene | texture, 4096 | texture, 1024 | peak VRAM, 4096 | peak VRAM, 1024 |
| --- | --- | --- | --- | --- |
| `--docked 6 --view trade` | 1569 MiB | 171 MiB | 2144 MiB | 607 MiB |
| `--docked 7` | 1317 MiB | 159 MiB | 1892 MiB | 665 MiB |
| `--alongside parlor` | 1681 MiB | 199 MiB | 2404 MiB | 664 MiB |
| `--view hold` | 1538 MiB | 176 MiB | 2408 MiB | 665 MiB |

Shot against shot at 480×270, 1024 is indistinguishable from 4096: a
mean difference of 0.05 to 0.13 levels in 255, all of it single texels
on edges. **512 is not**: 47 MiB of texture, but swatches only a few
texels wide bleed into their neighbours, and the Guild's ticket console
came out white instead of grey. So 1024 for every pack, which is also
`guise::SKIN_EDGE`; nothing needed a per-pack size.

Still on the table, and why it waited: **KTX2 with BC7 and a mip chain**
is a quarter of 1024² RGBA8 again (1 MiB instead of 4) and the mips stop
distant props shimmering, but it wants an encoder on the art machine
(`toktx` or `basisu`; neither is installed here) and the `ktx2` and
`zstd` Bevy features, and BC formats are not on WebGL2. At 171 MiB of
texture against a 600 MiB process the textures are no longer what the
memory is; the remaining 400-odd MiB is meshes, render targets and the
engine.

### What a shipped build carries: `cargo xtask art bundle`

The cache is everything a manifest ever named, converted and kept —
gigabytes of stale `glb/` recipes, `tex/` at the packs' own size, the
unpacked archives. `cargo xtask art bundle [--out <dir>]` (default
`art/cache/bundle`) writes the sliver a built game needs, as a
directory the game reads as its art cache:

```text
<out>/index.toml              the index, cut to what the game places
<out>/drawn-1024/glb/*.glb    those meshes, slimmed (below)
<out>/drawn-1024/tex/*.png    the textures they name, and the placed colourways'
```

**What the game places is the cabin's own answer.** `placed::every`
(`crates/cabin/src/placed.rs`) walks every table that places a mesh by
id — each cargo kind's pools, ordinary and per origin, through their
guises (so `cargo_chemical_drum_1+horror_green` names a mesh and a
colourway); the ship's look and every host's `poi::look`, with each
switch's on and off sets and each flash's kick; and the `--props`
stages, which a shipped executable still answers to. The xtask has no
Bevy in its graph and cannot call it, so the list is written down in
git as `art/placed.txt` (ids are names, not art), and three cabin tests
hold it to the code:

- `the_written_list_is_this_one` — the file is the walk. After changing
  a pool or a look, `ART_PLACED_WRITE=1 cargo test -p cabin placed`
  writes it again.
- `every_id_the_source_spells_is_placed` — any manifest id spelled as a
  string anywhere in `crates/cabin/src` must be in the walk, or be named
  in the test with its reason. So a new way of placing a mesh that the
  walk does not know is a failing test, not a whitebox in a shipped
  build. Today eight are spelled and never placed, and the old text scan
  shipped all of them: the half-height window wall whose hole
  `look::OPENINGS` measures but no look hangs, and the seven looks
  `wares::tests::no_look_carries_lettering` keeps retired.
- `every_placed_id_is_declared` — a typo in a table fails, except
  `no_such_prop`, the demo stage's deliberate stranger.

`space-trucking --assets` prints the same list.

Every `fabric/` and `fitting/` binding is carried as well, whatever its
id, because the cabin loads those at boot by binding rather than by id.

**The meshes are slimmed on the way out** (`glb::slim`), lossless for
anything drawn: a second UV set is dropped when no texture names
`texCoord` 1 (Bevy reads one only for lightmaps, and this game bakes
none), so are colour sets past the first (the loader maps `COLOR_0`
alone), and the first UV set is stored as normalised 16-bit integers
wherever every coordinate is inside `[0, 1]` — core glTF, no extension,
widened back to `f32` by the loader, one step a sixty-fourth of a texel
at 1024². A file shaped any other way than Blender writes it (skins,
morph targets, shared or sparse views, an image still embedded) is
shipped as converted. Shot against shot, the package's
`--docked 6 --view trade` differs from the cache's by a mean of 0.07
levels in 255 (0.15% of pixels by more than 8, scattered texels along
edges, nothing visible side by side), and the
boot view not at all; two runs of either are identical.

Today: **844 of 940 assets and all 20 colourways, 978 files,
68.7 MiB** — 32.9 MiB of meshes (39.4 MiB as converted), 35.5 MiB of
textures — against 347 MiB for the same meshes with their textures as
converted. The 96 left out are adopted props nothing places yet.

#### Meshes: what was weighed

Measured over the bundle's meshes as converted (39.4 MiB, 1,265
primitives):

| what | MiB | note |
| --- | --- | --- |
| `POSITION` | 13.5 | `f32`; smaller needs `KHR_mesh_quantization` |
| `NORMAL` | 13.5 | the same |
| `TEXCOORD_0` | 9.0 | 8.8 of it inside `[0, 1]`: now 16-bit |
| `TEXCOORD_1` | 2.7 | 323 primitives, read by nothing: dropped |
| indices | 3.6 | already 16-bit |
| JSON | 1.8 | |
| tangents | 0 | Blender writes none |

- **Bevy 0.19 reads none of the compression extensions.** Its glTF
  loader's own table marks `KHR_draco_mesh_compression`,
  `KHR_mesh_quantization` and `EXT_meshopt_compression` unsupported, and
  its attribute conversion takes only `f32` positions and normals. So
  each would mean decoding in our own loader, or Bevy growing it.
- **Deduplicating identical meshes across files** saves 0.6 MiB: not
  worth sharing buffers between files for.
- **Deflate does most of what meshopt would**: the slimmed meshes zip to
  9.6 MiB (11.2 as converted), while the PNGs barely move (35.5 →
  34.7). Zipped, textures are three quarters of a download, so the next
  real saving is texture compression, not meshes.

### A folder that runs: `cargo xtask package`

```sh
cargo xtask package [--out <dir>]     # default dist/space-trucking (gitignored)
```

builds the cabin in release (`cargo build --release -p cabin`, finding
the executable from cargo's own report, so `$CARGO_TARGET_DIR` is
honoured) and writes:

```text
<out>/space-trucking.exe     the game (no extension off Windows)
<out>/assets/                the bundle above
<out>/LICENSE, CREDITS.md
```

Today that is 150 MiB — an 81 MiB executable and 69 MiB of art — and
69 MiB zipped. Zip the folder, unzip it anywhere, run the executable:
no environment variables, any working directory. The cabin's art root
(`art::cache_root`) is, first of:

1. `$ART_CACHE`, if set;
2. `assets/` beside the executable, if it holds an `index.toml`;
3. `art/cache` under the working directory — a build under `target/`
   has no `assets/` beside it, so `cargo run` from the repository is
   exactly what it was.

To check one by hand: copy `<out>` somewhere outside the repository and
run `space-trucking --shot shot.png` there; the Guild's trade room
should come out dressed, not whitebox. A package is a built game, which
Synty's licence allows; never commit one.

### What the cache is addressed by

A converted file is named after **everything that conversion read**:

```text
glb/<source digest>-<recipe>.glb
```

The source digest is the front of it, because that is the number a person
can check by hand — the manifest carries it, the index records it, and
`sha256sum` prints it. The twelve hex digits after it are a digest of
what else went in: the digest of the declared atlas and emissive, the
dressing the prefab gave it — every slot's image **by content digest**,
so the same pack converts to the same name on any machine and a pack
whose `Wall_01.png` changed converts again — and the digest of the
Blender script this binary carries.

That second half is not decoration. Before it existed the cache was
addressed by the source mesh alone, so the fix above would have reached
nobody: the owner's crate is converted from a mesh that did not change,
and the next `resolve` after pulling a fix to the *script* would have
said "already converted" and left the grey crate where it was. Folding
the script and the atlas into the name means **nothing has to be deleted
by hand**. Old entries are not cleaned up either; they are simply at
names nothing looks at any more, and `art/cache/` is gitignored and
disposable in one command.

What is deliberately *not* in the name is which program on your machine
did the converting. Answering that would mean finding a converter on
every run, including the runs with nothing to do — and "a second
`resolve` needs no converter at all" is a property worth more than
noticing that you swapped Blender for FBX2glTF. If you do swap, delete
`art/cache/glb/`.

## The loading path: what the default build turns on

The art seam was declared long before anything read it, because the seam
is the expensive half. It is the default build now; `--features whitebox`
is the development alternative that compiles the loading half out.

**One Bevy feature, not the three that were predicted.** `bevy_gltf`
brings `bevy_world_serialization` with it, and in Bevy 0.19 a loaded
glTF scene is a `WorldAsset` spawned through a `WorldAssetRoot` — so
`bevy_scene`, which is now the BSN authoring language, stays out; this
game authors no scenes. And no image decoder was added: `png` has been on
the cabin's list since screenshots needed it to *write*, Bevy's `png`
feature is `image/png`, and a Blender-exported `.glb` embeds its textures
as PNG unless the source was a JPEG. If a pack ever ships one that is
not, `"jpeg"` beside `"bevy_gltf"` in the cabin's Bevy features is the
fix.

**That prediction stayed a prediction for two fixes longer than it
should have.** It was written down as checked, on the day the atlas first
became an argument — and it was not, because that conversion painted
nothing, and neither did the one after it: each `.glb` was byte for byte
the size of the colourless one before it, with no PNG signature anywhere
inside. It is a fact now. The first `resolve` after the third fix ("a
flag is not pixels", above) wrote a `.glb` eleven times the size of the
grey ones, with the atlas embedded as `image/png` and bound as the one
material's base colour; the cabin read it through the loader with no
complaint on stderr and drew the crate in the atlas's colours — checked
on the owner's machine with `--fixture --shot`, which is the only place
it can be. The reasoning that held it up in the meantime still holds: a
glTF with an embedded image is read by the same loader as one without,
the image chunk is decoded by the same registry `--shot` writes through,
and the atlases the manifest names are PNG
(`PolygonSciFiSpace_Texture_01_A.png`, on `art/manifest.toml`'s only
asset line), so `"jpeg"` stays one word away and unneeded.

Eight crates: `bevy_gltf`, `bevy_world_serialization`, `gltf`,
`gltf-json`, `gltf-derive`, `base64`, `byteorder`, `inflections`.

They are in every build, the whitebox one included: `bevy_gltf` is an
unconditional dependency, and `--features whitebox` changes only the
cabin's own `cfg`, so switching between the two recompiles one crate.

At boot, in every build but the whitebox one, the cabin reads
`index.toml` out of its art root (`$ART_CACHE`, a package's `assets/`,
or `art/cache`; see [a folder that
runs](#a-folder-that-runs-cargo-xtask-package)) and asks the asset
server for every `.glb` a `dresses` line names. The art cache is the
asset root — nothing else in this game reads a file through the asset
server, so there is no other `assets/` to share and a path out of the
index is a path the
server takes verbatim. `pieces::build_kind` then spawns that scene in the
rig's place **instead of** stamping the whitebox parts: two graphical
implementations of one object means the player sees one of them. With one
exception, and it is the next section.

**Everything about it fails soft.** No cache directory, no index, an
index that will not parse, an entry naming a file that is not there, a
`dresses` naming a body this build has no kind for: each leaves the kind
undressed, draws the whitebox, and puts a sentence on stderr. Nothing
reaches the screen as text — the zero-text law covers what is drawn.

### Light is not a drawing

Three cargo kinds are lamps and a fourth is paint that glows, and every
one of them hangs a real `PointLight` in the room. For a year that was
the reason none of the four could be dressed: a purchased mesh replaces
the parts a kind draws, the light is spawned by one of those parts, and
so a bought lamp was a lamp that lit nothing. `art/manifest.toml` said
so, in a comment listing the four kinds it must not name.

The rule it was breaking is real and stays: **a bought body replaces the
description.** What was wrong was the reading of it, because a lamp's
pool of light on the deck is not a picture of a lamp. It is the sim's
`lamp_lit` answered in the world — the same predicate the seedlings'
bloom and the well-lit-art bonus read — and where it
comes from and how far it carries are facts about the KIND, written once
in that kind's description. Buying a mesh does not buy new answers to
them.

So the light is cut by hand and the drawing is a prop: `pieces::lamp`
hangs a `PointLight` and a small bulb against the fitted box of whatever
look the lamp draws — under a hanging shade, in front of a sconce, at the
head of a standing lamp — with one colour, one reach and the `Dimmable`
the omen dims through `fx.rs`, whichever look it is.

**A purchased lamp wakes its own glass too.** The packs ship an
emissive atlas beside the colour one, laid out on the same swatch grid
and black everywhere the mesh is not a lamp, and the `emissive` line
declares it, lighting exactly the faces Synty lit: the pendant's frosted
panels, the sconce's bulb, the column's band. The LEVEL is the cabin's.
A glTF material is shared by every copy of its scene, so
`pieces::wake_fittings` walks each lamp's prop as it lands and gives the
lamp its own copy of every material whose emissive is a texture, files
the copies on the lamp's `LampGlow`, and marks the body so it is copied
once; `sync_fixtures` writes the level into them from then on. A lamp
aboard burns, one on the counter is dark, and the omen dims both. A prop
under anything that is not a lamp keeps the shared material.

The `glass` line, which named a lamp shade's node to draw see-through,
went with the `cargo/` bindings it stood beside: the sconce's shade is
drawn as it came, over its bulb.

**What the sconce also taught: the catalogue's atlas is a guess.** Its
FBX names `PolygonShops_Texture_01` — a `.psd` on Synty's disk — and the
dex had guessed the pack's *building* atlas, which is not laid out on
the same grid and painted the whole fitting one brown ("muted brown
metal finish", said the description, of a fitting that is orange, tan
and dark grey with teal glass). The `texture` line is the one the FBX
asked for now, under the name the pack ships it by. When a mesh names a
texture, that name is the answer, however it is spelled.

**The luminous paint's coat is cut by hand**, because what it lights
with is a painted deck cell and nobody models a coat. Its packed body,
the tin, is a prop like any other look.

## Adjusting the numbers

The four numbers are edited by hand in the asset's table in
`art/manifest.toml`, then `cargo xtask art resolve` and a relaunch to
look — a minute-long loop for a change worth a thousandth of a berth.
It is not expected to last: a Blender-first workflow is expected to
replace it (not designed yet). An in-game placement bench was built and
taken out again, because placement tooling inside the game was a pale
imitation of doing it in Blender or Unity.

`resolve` still refuses a `fill` the measured mesh disagrees with, and
prints the line to paste. And the crosshair picks a dressed body by its
**whitebox** box, because the pick face comes from `pieces::drawn_box`,
which is a pure function of `Kind`: a bought mesh much smaller than its
berth is taken by aiming where the whitebox was.

## What continuous integration does, and does not

CI **never** resolves art and never will: the payload is not in the
repository, so there is nothing for it to resolve. It builds and tests
the default build, which finds no cache and so draws the whitebox, and
lints the `--features whitebox` build beside it.

What CI does run is `xtask`'s own guards, which are about the resolver's
rules and need no art: the manifest dialect, the missing-asset message,
the order the three places are looked in, the reconstruction of a tree
out of a synthetic `.unitypackage`, reading names out of a zip without
extracting it, taking only the named files out of one, refusing a member
name that would climb out of the tree, content addressing, the digest
check, that a search ranks the packs the manifest declares above the rest
and counts every directory it cut, that a `.unitypackage` beside a Source
Files archive goes unread, that a partial resolve indexes nothing, that a
`dresses` line and a measured size reach the index, that a `fill` which
disagrees with a measured mesh stops the run, that a declared atlas is
handed to the converter as an argument and a manifest declaring none
hands it nothing, and that a conversion made before the atlas was
declared — or under a name the older pipeline used — is made again. The
zips and the recording, measuring and copying converters those guards run
against are written in the guard file, so they depend on nothing this
repository did not write.

It runs [the catalogue's](#the-catalogue-searching-art-by-what-it-looks-like)
guards the same way, through the same kind of seam: `$ART_PREVIEW` stands
in for Blender and `$ART_DESCRIBER` for a hosted model, and the describer
stand-in answers with the prompt it was handed — which is what lets a
guard read the written catalogue and prove the model was told the asset's
own name. No key is ever needed, and every variable this command reads is
cleared before each run, so a developer with `$OPENROUTER_API_KEY`
exported does not have the suite spend money on a fixture cube.

**There is no Blender in continuous integration or in the container this
was written in**, and for a while that meant those guards stopped at the
argument. They no longer do. All three grey crates were defects in the
converter script's **control flow** rather than in anything Blender did,
and control flow is a thing a fake `bpy` can execute:
`xtask/tests/fixtures/blender/bpy.py` builds a scene, records every image
binding and node the script makes, and `xtask/tests/converter_script.rs`
runs the real `fbx_to_gltf.py` against it under `python3` and reads the
decisions back. Proved there: that a broken texture reference is
repainted rather than skipped, that a placeholder claiming data and
measuring nought by nought is repainted too, that the repaint reuses the
importer's own node instead of building a second one beside it, that a
reference which resolves is left alone, that a material naming nothing
still gets a node built for it, that an atlas which reached no material
is refused and no file written, that a conversion handed no texture is
unchanged, and that a Blender which has shed `Material.use_nodes` — 5.0
deprecates it and expects 6.0 to remove it — is painted rather than
crashed. A machine with no Python says so and skips, rather than passing
quietly.

One lesson of the third crate is about the fake itself. Its `Image`
answered `has_data` the way the script hoped a placeholder would, so the
guard for the second crate passed against a Blender that does not exist.
The fake now answers `size` the way Blender does — by whether the file is
there — and the scene for the third crate pins the flag high over a size
of nothing, which is what Blender 5.0 actually hands back.

What that stops at is Blender itself. That a repainted material survives
`export_scene.gltf`, that the resulting `.glb` carries the PNG, and that
it renders in colour is proved on the owner's machine and nowhere else —
`cargo xtask art resolve` and then a look at the crate in the cabin.

**It does build and test the art seam**, because the default build is
the art build. That proves nothing about a Synty mesh; what it proves is
that the seam compiles, that its guards pass, and that the cabin's own
glTF path reads a binary glTF — because the test writes one, byte by
byte: a unit cube, header, both chunks, accessors, a mesh, a node and a
scene, with no new dependency. A fixture built by the library under test
would only prove that the library agrees with itself.

## The three claims, checked

**"A `.unitypackage` is a gzipped tar of GUID-named directories, each
containing `asset`, `asset.meta` and `pathname`."** This holds, with
three qualifications the code carries:

- The tar is *usually* gzipped and not always, so nothing here passes
  `-z`; both GNU tar and the bsdtar Windows ships sniff it themselves.
- An entry with a `pathname` and no `asset` is a **folder**, not a
  corrupt entry, and there are many of them.
- `pathname` has a trailing newline and sometimes a second line that is
  not a path. Only the first line is the answer.

And one thing the claim does not say, which matters more than any of
them: a `pathname` is a string chosen by whoever built the archive, and
this tool writes files at whatever it says. `../../.ssh/authorized_keys`
is a well-formed string. Anything with a `..`, a leading `/` or a drive
letter in it is refused rather than skipped.

**"Synty's Source Files download usually contains the raw FBX and
textures directly, which skips the unitypackage entirely."** True, and
the right default — but "usually" is load-bearing and the *reason* to
prefer it is not the one it sounds like. It is not that the unitypackage
is harder to read; reconstruction is about eighty lines. It is that a
`.unitypackage` is a Unity project fragment — prefabs and materials as
well as meshes — and rebuilding the tree recovers the meshes while
dropping the assembly. A Synty prop is often a prefab combining several
meshes against a shared material, so the archive route is not a richer
answer than the FBX. It is the same answer through more machinery.

That last sentence was half wrong, and the walls found it: for the
*mesh* it is the same answer, but the prefabs and materials the rebuild
dropped are the only place a Synty pack says which texture each
material slot wears. So the mesh still comes from the Source Files, and
`resolve` reads the `.unitypackage` for its materials — see "one atlas
is not every material" under the converter contract.

The layout inside a Source Files download is not fixed either. That is
why `art/manifest.toml` stores a **path you pasted** rather than a layout
this tool assumes, and why `cargo xtask art find` exists.

**"`tar` sniffs the format, so the call that opens a `.unitypackage` will
open a zip too."** *False*, and it was run rather than assumed. GNU tar
1.35 answers `tar: This does not look like a tar archive` and exits 2.
The hope was reasonable — bsdtar is libarchive and libarchive reads zip
— and bsdtar is indeed `tar` on macOS and `tar.exe` on Windows 10 build
1803 and later, where the trick does extend. It is Linux, which ships GNU
tar, where it does not.

So a zip is offered to `tar` first, because where that works there is
nothing to install, and to `unzip` second, which is what Linux has. The
alternative was a vendored inflate, and it is the wrong trade here:
DEFLATE, the central directory and Zip64 for the packs past four
gigabytes are several hundred lines whose bugs are silently wrong bytes
in a mesh, in a repository with no Synty pack to test any of it against.
Shelling out keeps the same bargain `tar` already had — the failure is
loud, immediate, and names the program to install.

`.7z` and `.rar` are recognised and refused by name rather than ignored,
because a pack reported missing when its archive is sitting right there
is the worst answer available.

One consequence of preferring source files is real and worth stating: a
Synty pack paints itself from one shared atlas, and an FBX names its
texture by a path relative to the tree it was exported in. Copy the mesh
out of that tree and the reference dangles. Hence `texture` in the
manifest, and hence the resolver staging the atlas beside the mesh before
the converter sees either.

**And a fourth claim, which was wrong: "an FBX names its own texture, so
staging the atlas beside it is enough."** It is not, and the first real
Synty mesh this pipeline converted proved it — the crate came out
colourless. Synty assign their materials in **Unity**, through the
`.unitypackage`'s `.mat` files, and the FBX commonly carries a bare
material naming no image at all. A file that names nothing resolves
nothing, however carefully the file beside it was staged. See
[the converter contract](#the-converter-contract-extended) for what the
`texture` line does now.

**And a fifth, which was the same mistake one level in: "a material that
names an image knows where its texture is."** It does not. The second
real Synty mesh came out grey with the atlas declared, staged and handed
over, because that FBX named a texture by a path from the machine it was
exported on and Blender turned the unresolvable reference into an empty
placeholder image — which the skip rule read as knowledge. A reference is
not knowledge; only pixels are. Same section.

**And a sixth, from Blender 5.0: "an image whose `has_data` is true has
pixels."** It does not. The new FBX importer's placeholder for a
reference it cannot resolve says `has_data` and measures nought by
nought, while the atlas the script loads itself says the opposite — no
data yet, two thousand and forty-eight square — because it has not been
read into memory. The flag says whether Blender holds a buffer; the size
says whether there is anything in it. That was the third grey crate, and
the one the refusal did not catch, because the refusal asked the same
flag. Same section.

## Where it lives, and what that costs

The resolver is `xtask/`, a workspace member with **no dependencies at
all** — the TOML subset, the SHA-256, the tar reconstruction and the
converter search are each a few dozen lines rather than a dependency
graph.

A member rather than a loose script, because its rules get named guards
like every other rule in this repository and `cargo test --workspace` is
what runs them. The cost is that `cargo clippy --workspace --all-targets`
and `cargo test --workspace` compile one more crate, which for a
dependency-free package is a second or two, and that CI's cache carries
nothing new.

The alternative was a script. A shell script cannot be tested the way
this repository tests things, and a Python one would put a second
language and a second dependency story in a tree that has neither.
