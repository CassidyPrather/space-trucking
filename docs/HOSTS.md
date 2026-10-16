# Hosts: designing a place the ship docks at

The brief for whoever designs one host — one of the points of interest
on the chart, or one of the event places met in transit. Read
[SHIP.md](SHIP.md) first for what a space is; this file is the working
contract.

The owner's ask, verbatim: *"Every single one of the POIs looks and feels
samey, cramped, and generally under-designed. I would much prefer each of
those scenes be given a lot more detail… Just needs a way for the player
ship to dock with them, and a minimum of about three interactive
components. The interactive components don't even need to look the same
between POIs. Three is a minimum — can always do more. The POIs can have
much more than just three or four items available, and stuff can be
spread around."*

So: **go big, go strange, go detailed.** A host is a level. It may be a
two-storey bazaar, a chapel, a ruin, a refinery gantry over a drop, a
flooded salon. The provisional box every host wears today is the floor
you are designing up from, not a shape you are dressing.

## What you own

Exactly three files, all created for you as stubs:

| File | What it is |
| --- | --- |
| `src/sim/hosts/<host>.rs` | the **net**: charts, paint, fixtures, walks (`fn net() -> &'static Net`) |
| `crates/cabin/src/poi/<host>.rs` | the **look**: props, lamps, switches, flashes (`fn look() -> &'static Look`) |
| `art/manifest.d/<host>.toml` | the meshes you adopted (`cargo xtask art adopt … --into <host>`) |

Plus `art/bounds.toml`, which `art resolve` rewrites; commit it with your
fragment (merge conflicts there are expected and are fixed by re-running
`cargo xtask art bounds` after the merge).

Do not edit anything else. If you need a change outside your files — a
new verb, a sim rule, a shared helper — **say so in your report**, with
the reason; do not make it.

## A host with no space: the comet

The comet owns no net (`Host::net` is `None`): docking there chips ice
into the hold and attaches nothing, and it trades nothing. It owns a
look all the same, `crates/cabin/src/poi/comet.rs` with its meshes in
`art/manifest.d/comet.toml`, which the presentation stands at the port
mouth as **scenery** (`room::scenery`): a cut face in bright ice inside a
black crust, a few metres out past the sill, lit hard, with a work light,
an ice screw and a line somebody else left. It is seen through the open
airlock and never walked into, so it keeps a scenery's two laws (tested
in that file): nothing of it reaches back past the mouth, and nothing
stands in the doorway.

## The frame

- A host's **mouth** is its origin: the point on its floor where the
  ship's airlock lets a body in. The ship lies at **+Z**; the host's
  depth runs to **−Z**. **Y is up.** A host has no idea which airlock it
  docks at — the presentation turns it.
- Ports dock trading POIs; starboard docks the events. Either way, the
  host frame is the same.
- The sim works in **fine units**: 256 to a cell, a cell is 0.625 m
  (`rig::BAY_CELL`), so a metre is 409.6 fine. `hosts::c(n)` is `n`
  cells in fine units; `hosts::CELL` is one cell.
- The look works in **metres**, in the same frame.
- The structural kit most hosts will want (POLYGON Sci-Fi Horror's
  `Generic/FBX/Base` set) is a **2.5 m module = 4 cells**, with a
  **3 m storey**. The ship is built on it (`crates/cabin/src/ship.rs`
  shows how to tile a net's charts with it automatically — copy that
  function freely).

## The net (`src/sim/hosts/<host>.rs`)

Build it with `hosts::Build` (see `provisional.rs` and `ship.rs` for
worked examples):

- `b.chart(Chart::floor(lo, w, d, reach))`, `Chart::ceiling(…)`,
  `Chart::wall(facing, lo, w, h, reach)` — `lo` is the chart's least
  corner in fine units; `facing` is the wall's **inward** normal; `reach`
  is how many cells of clear air stand in front of it (a lifted piece
  stops there).
- `b.wall(facing, lo, w, h, reach, &[Gap { along, w, h }])` — a wall with
  doorways, split into charts round them. `along` counts from the wall's
  **low corner** (its least x or z), not from the chart's cell `(0, 0)`.
- `.based(Tile::Staging)` on every chart: a host's ordinary fabric is
  **staging** (nothing of the player's may stay on it at launch).
- `b.paint(chart, Rect::new(x, y, w, h), Tile::Stock | Tile::Offer)` —
  the shelf and the counter. Chart cell `(0, 0)` of a floor is its
  **+Z, −X** corner (nearest the mouth, port side); of a wall, its top
  left as seen from *behind* the wall; of a ceiling, its −Z, −X corner.
  When in doubt, screenshot it: the paint is drawn.
- `b.fixture(chart, Rect, Verb)` — click-functional hardware (below).
- `b.walk(lo, hi, rise)` — ground a body may stand on that no cargo
  does: stairs (`rise: Some(dir)`, rising along `dir`), gangways,
  thresholds between floor charts at different heights.

Where a body may walk is **derived**: floor charts and walks are the
ground, wall charts are what it bumps into, and a step of more than
0.45 m is not a step. So a mezzanine needs a walk ramp up to it, and a
doorway is simply a gap in the wall charts.
A body stands on whichever ground is nearest its feet, so a ramp laid
over a floor chart can be walked down but never up: cut the floor chart
round the ramp's footprint. The look still draws a deck there (the kit's
stairs are open treads, and a look that tiles its decks off the floor
charts leaves a hole under every stair), and draws the flight over the
ramp the way it climbs: foot on the floor at the ramp's low edge, head
at the landing. `crates/cabin/src/stairs.rs` checks every stair in every
host for all of it.

### The laws (tested in `src/sim/hosts/mod.rs` over every host)

1. **The mouth**: a floor chart at `y = 0` touches the mouth (its +Z edge
   within a cell of `z = 0`, spanning `x = 0`).
2. **Trade hosts trade**: at least two `Stock` cells, at least two
   `Offer` cells, exactly one `Handshake`. A wreck has `Stock` and a
   handshake; a parlor `Offer` and a handshake; a pump a handshake.
3. **Three or more interactive things**, counting the handshake, a stock
   shelf and an offer counter. Toggles and presses count one each.
4. **Charts are honest**: every frame keeps the handedness law (the
   constructors do it for you), fixtures lie inside their charts, and
   the packed sheet fits a 128×128-cell lane — a few hundred square
   metres of charts is fine, a stadium is not.

Run them: `cargo test -p space-trucking hosts`.

### Interactive hardware

| Verb | What a press does |
| --- | --- |
| `Handshake` | the role's commit: strike the deal (trade), claim marked salvage (wreck), spin the wager (parlor), top up (pump) |
| `Toggle(n)` | flips bit `n` (0–15) of your space's switch word, `Cue::Switch`; reset when you dock |
| `Press(n)` | momentary: `Cue::Press`, no state |
| `Latch` | the ship's — do not use |

Toggles and presses carry **no economy**: they are things a crew can do
together and see each other do. A bell, a jukebox, a lamp that blacks out
the room, a conveyor that clanks, a vending machine that thunks, a
shutter over a window, a hologram that flickers on. Make them delightful
and make them *visible* (below). Stock (marked by pressing a piece) and
the offer area (cargo set down on it) are the economic interactions; the
handshake commits them.

A fixture's cells refuse cargo, so put fixtures on walls or out of the
way of the deck the crew needs.

### Footing: the deck under your furniture refuses cargo

Your furniture is your look's, and the sim cannot see a prop, so the
deck under a counter, a bench or a bunk would still take a crate — the
player's, a trade's answer, the yard's rubbish, the place's own stock —
standing half inside it.
So every net paints its **footing** `Fixture` last (`b.footing(...)` at
the end of `build()`): the floor cells a standing prop fills, written
down in `src/sim/hosts/footing.rs`. You never type that table. It is
derived from your props and their measured boxes by
`crates/cabin/src/footing.rs` (a prop fills a cell when its box holds
the cell's middle between 0.2 and 0.5 m over the deck: a rug lies under
that, a wall shelf hangs over it), and its test fails when a prop moves
and the table does not. After moving furniture, write it again:

    FOOTING_WRITE=1 cargo test -p cabin footing

then run the sim's tests (a host test that sets cargo out on a cell now
under your furniture wants a cell beside it). The hopper is left as
it is (the furnace stands in it on purpose), and so are open frames (an arch, an
awning on posts: `footing::OPEN`). A switch's `on` props come and go, so
they refuse nothing; its `off` props are the space as it docks, and do.
The footing is not drawn: the furniture is the tell.

## The look (`crates/cabin/src/poi/<host>.rs`)

```rust
pub struct Look {
    pub hides_shell: bool,       // true once your props ARE the walls/floors
    pub hides_fixtures: bool,    // true if you draw your own fixture hardware
    pub lamps: &'static [Lamp],  // Lamp::new(at, color, lumens, range)
    pub props: &'static [Prop],  // Prop::new("asset_id", at).yaw(r).scale(s).tilt(q)
    pub switches: &'static [Switch], // per Toggle bit: props on / off, lamps while on
    pub flashes: &'static [Flash],   // per Press n: a lamp flare and/or props that jolt
    pub windows: &'static [Window],  // glass with the real sky behind it (at, w, h, facing)
}
```

Everything is in your frame, in metres. A `Prop`'s `at` is where the
mesh's **own origin** lands (Synty pivots are usually at the base, often
at a corner — `Prop::extent()` and `art/bounds.toml` tell you the real
box). Build with `const` arrays, or at runtime once (`OnceLock`, then
`Box::leak`) as `ship.rs` does — loops are welcome.
Your `look()` need not be `const` for that: drop the `const` and build
behind the `OnceLock`. Name your switch and press numbers once, as `pub
const`s in `src/sim/hosts/<host>.rs` (the module is public), and use them
from both files rather than copying the numbers.

**Mind the GPU.** Every distinct asset id costs texture memory, and the
card is shared by every agent rendering at once; reuse ids (the ship's
kit is already loaded) rather than adopting a near-twin, and if a shot
fails out of memory, retry before cutting props.

With `hides_shell: false` the derived whitebox plate stands behind every
chart; with `true` your props are the fabric, so cover every chart a
player can see. With `hides_fixtures: false` each fixture gets a brass
plate, a throwing knob and a lamp that reads the sim (lit while a
handshake would commit, while a toggle is on); with `true`, draw your own
hardware over the fixture's rect and make its state visible through a
`Switch` or `Flash`.

**Windows are real.** A `Window` is a pane the exterior is rendered
through, with true parallax — stars, the planet you are docked at, the
ship's own hull. A place with a view out is a place; use them.

**A kit window wall glazes itself.** Hang one of the window walls
`look::opening` knows (`sm_bld_wall_window_01`/`_02`,
`sm_bld_base_wall_window_01`, `sm_bld_base_wall_window_half_01`) and a
pane is stood in its hole, sized to it, looking out of the kit's −Z face
(`Look::panes`). The pack's own glass node is never drawn (`prop::unglaze`):
it was an opaque slab of tint in front of the sky. To look out of the other
face, declare a `Window` in the same opening facing your way; its facing is
taken and the hole's own measure is kept. A pane in any other hole (a
porthole you cut yourself) is a `Window` as before.

**Light it.** A place you visit lights itself (the ship's own lamps are
cargo; yours are not). Keep it to roughly 4–10 lamps, mind the colour,
and remember the 480×270 pixel crunch flattens subtlety — contrast
reads, gradients do not.

**No text.** The game has no rendered words; Synty signs with English on
them are out. Icons, colour, shape, motion, light.

## Art

- Search the catalogue: `cargo xtask art dex <words>` (it searches the
  vision-model descriptions as well as names; ~48k meshes across ~100
  packs). Name the pack when a name is shared: `pack/id`.
- Adopt: `cargo xtask art adopt <pack/id>... --into <host>`, then
  `cargo xtask art resolve` (Blender converts, measures, and writes
  `art/bounds.toml`). Read `art/bounds.toml` for each mesh's true box.
- An adopted mesh you place but did not resolve shows as a magenta cube;
  the whitebox build (and CI) draws every prop as its measured box.
- Pick a coherent palette of packs for your place; mixing packs is fine
  when it is on purpose. `docs/cargo.md` and `docs/ECONOMY.md` name the
  meshes the economy uses — a market can show its own goods as set
  dressing.

## Looking at it

```bash
# Docked at POI n (0 Venus, 1 Earth, 2 Mars, 3 Jupiter, 4 Uranus,
# 5 Neptune, 6 Guild, 7 Saturn, 8 Hermitage, 10 ???). The Umbra Market
# that stood at 8 went with Mercury (docs/ECONOMY.md, 4.4):
cargo run --release -p cabin -- --docked 7 --view trade --shot out.png
cargo run --release -p cabin -- --docked 7 --view deep --shot out.png
# An event alongside:
cargo run --release -p cabin -- --alongside wreck --view wreck --shot out.png
# Anywhere, in your own frame (metres): eye, look-at point, which airlock.
cargo run --release -p cabin -- --docked 7 --eye 0,1.6,-1 --at 0,1,-8 --in port --shot out.png
cargo run --release -p cabin -- --alongside pump --eye 2,4,2 --at 0,0,-4 --in starboard --shot out.png
# Your outside (the void layer too), from off your far end:
cargo run --release -p cabin -- --docked 7 --eye 6,6,-20 --at 0,1,-5 --in port --outside --shot out.png
# Your toggles already thrown (bits of your space's switch word, or `all`);
# from PowerShell, quote comma lists: --throw '0,2'
cargo run --release -p cabin -- --docked 7 --throw 0,2 --view trade --shot out.png
# Your shelf set with one piece of every look your exports draw (`all`),
# or of the kinds named, under your own light; `--stock-skip n` pages on
# when the shelf is short. Each piece's place (in --eye metres) is printed:
cargo run --release -p cabin -- --docked 4 --stock ChemicalDrum,Gemstones --shot out.png
cargo run --release -p cabin -- --alongside pump --stock all --shot out.png
# The Guild's delivery tally set (its hangar lamps light at 1 2 4 8 16 32):
cargo run --release -p cabin -- --docked 6 --deliveries 4 --shot out.png
# The whitebox build, which is what CI sees:
cargo run --release -p cabin --features whitebox -- --docked 7 --view trade --shot out.png
```

Look at every screenshot you take. Judge it the way a player would:
can you tell what the place is, where to put your cargo, where the goods
are, what you can press? Is it lit? Is anything floating, buried,
clipping through a wall, or hanging in the doorway?

## Lore

The world is in [DESIGN.md](../DESIGN.md) (Lore, Tidbits) and
[cargo.md](cargo.md) (what each place makes and wants). The previous
pass wrote a short design note for every station — what its ledger row
says and what each visual choice meant — at the top of its old look
file: `git show 83058f1:crates/cabin/src/poi/<host>.rs`. Read yours;
keep what still holds, throw away the box it was written for.

Whimsy is the first requirement. Junky and scrappy is the house style;
each place is its own genre inside it.
