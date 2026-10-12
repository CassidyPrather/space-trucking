# The default economy

> **Status: implemented**, with the departures listed in §6. The
> owner's answers to §5 are in. It replaces the arbitrary prototype kinds
> with an explicit list built from [cargo.md](cargo.md), the lore in
> [DESIGN.md](../DESIGN.md), and the committed mesh catalogue
> (`art/dex/*.toml`). Every place this draft departs from cargo.md is
> marked **⚑** and collected in §4.4.
>
> Where it lives: the kinds and their one table of properties are
> `cargo::Kind` and `cargo::SPECS`; the matrix is `barter::VALUE` (and
> `barter::PUMP_VALUE` for the gas station's shelf); the starting hold is
> `STARTER_GOODS` and `JUNK` in `src/sim/mod.rs`; the event places are
> `encounter::salvage`, `Sim::spin_wager` and `Sim::pump_handshake`; and
> each kind's looks are `crates/cabin/src/wares.rs`.

## 1. Principles

- **A kind is a rule-bearing thing.** It has one row of station values,
  one extent, one mount, one flammability and one set of tags. It must
  read by **shape and colour alone**, because the game has no text. Two
  things that a player cannot tell apart at a glance are one kind. Two
  things that trade differently are two kinds.
- **A variant is how a kind looks.** It can be a tint *or a different
  mesh*. The 33 military rugs are 33 variants of one `Rug`. A bland
  Earth couch, a Saturn mess bench and a casino sofa are all `Couch`.
  Variants are where the breadth lives, so the kind count stays small.
  **A variant has a provenance**: a piece remembers where it was made
  (`cargo::Origin`) and is drawn from that place's own looks for its
  kind (`wares::pool`), so a Saturn bench sold on at Earth is still a
  Saturn bench. Every variant is drawn at its own size inside the kind's
  extent, and scaled down only where it is bigger (`pieces::fit`).
- **Keep the kind count sensible.** This draft has **64 kinds** with
  **339 catalogued variants**. There is no ceiling: the discovery mask
  is a `cargo::KindSet`, as wide as the kind count needs (§5, question
  2), so the next kind is only appended.
- **Cargo is conserved and there is no currency.** A trade moves pieces
  and never creates or deletes them. Values are internal 0–6 weights,
  never shown. The only sinks are the furnace and the Guild hangar. The
  sources are station stock, the comet, derelicts, events and the
  starting hold.
- **A zero is produce.** As in today's `VALUE`, a station values its own
  exports at 0, and that zero is what makes it stock them. Junk has no
  zero anywhere: no station makes rubbish, so it only enters play
  through the starting hold, derelicts and events.
- **Furniture doubles as cosmetics.** Lights, rugs, paintings, couches
  and cabinets stay cargo. The **instruments and windows stop being
  cargo**: `Window`, `Porthole`, `BayWindow`, `ChartTank`, `EtaGauge`,
  `DestPreview` and `LaunchLever` become fixed ship fixtures.
- **Cell = 0.625 m** (`rig::BAY_CELL`). "Extent" is across × deep ×
  tall in cells (`Kind::extent`), **re-derived from the looks' measured
  bounds** (`art/bounds.toml`): roughly each kind's median look, rounded
  up past a fifth of a cell. Things are their own size — a couch is four
  cells by two, a bed four by three, a slot machine four courses tall —
  and small things stay small: a keycard or a pill bottle is drawn at its
  own size in a cell it does not fill (§5, questions 10 and 12). A look
  bigger than its kind's extent is drawn scaled down to fit. The
  appendix's cell counts (`ceil(m / 0.55)` along each of the file's own
  axes; most packs are Y-up, so the middle number is usually height) are
  the catalogue's, from the old 0.55 m cell.

## 2. The kinds

Flam is 0–3, the stoke a piece gives the furnace. Tags use the existing
`Tag` names. "Was" maps each kind to today's `Kind`. Variants are listed
in Appendix A.

| # | Kind | Category | Mount | Extent | Flam | Tags | Was |
|--:|---|---|---|---|--:|---|---|
| 1 | ProduceCrate | food | floor | 2×1×1 | 2 | | new |
| 2 | GrainSack | food (cheap) | floor | 1×1×1 | 2 | | new |
| 3 | RationBricks | food (cheap) | floor | 1×1×1 | 2 | | keep |
| 4 | CheeseWheel | food (fancy) | floor | 1×1×1 | 1 | | new |
| 5 | FineWine | drink / luxury | floor | 1×1×1 | 2 | | new (takes PerfumeVial's role) |
| 6 | WaterDrum | water | floor | 1×1×2 | 0 | Heavy | new |
| 7 | CometIce | water / mystery | floor | 1×1×2 | 0 | Cryo | keep |
| 8 | MetalIngots | metal | floor | 1×1×1 | 0 | Heavy | new |
| 9 | StoneSlabs | building material | floor | 3×2×2 | 0 | Heavy | new |
| 10 | ScrapAlloy | metal / salvage | floor | 3×2×2 | 0 | Heavy | keep |
| 11 | Gemstones | gems | floor | 1×1×2 | 0 | | rename BrinePearls (was 1×1×2) |
| 12 | Salt | chemical | floor | 1×1×1 | 0 | | new |
| 13 | ChemicalDrum | chemical | floor | 1×1×2 | 2 | Volatile | new |
| 14 | OilDrum | fuel | floor | 1×1×2 | 3 | | new |
| 15 | OxygenTank | fuel / gas | floor | 1×1×2 | 3 | Volatile | rename GasCanister |
| 16 | ReactorCell | fuel (nuclear) | floor | 1×1×2 | 0 | Cryo | rename CryoCore |
| 17 | PaintTin | chemical | covering (any) | 1×1×1 | 1 | Covering(None) | keep |
| 18 | LuminousPaint | chemical | covering (any) | 1×1×1 | 2 | Covering(None) | keep, rehomed ⚑ |
| 19 | CircuitBoards | electronics | floor | 1×1×1 | 1 | | new |
| 20 | Computer | electronics | floor | 1×1×1 | 1 | | new |
| 21 | Monitor | electronics | floor | 1×1×1 | 1 | | new |
| 22 | ShipPart | ship components | floor | 1×1×1 | 0 | | new |
| 23 | LabGlassware | science | floor | 1×1×1 | 1 | | new (gets PerfumeVial's beaker) |
| 24 | LabCabinet | science | floor | 2×1×3 | 1 | | new |
| 25 | Toolbox | tools | floor | 1×1×1 | 0 | | new |
| 26 | PowerTool | tools | floor | 1×1×1 | 0 | | new |
| 27 | ToolCabinet | tools | floor | 2×1×2 | 0 | Heavy | new |
| 28 | Couch | furniture | floor | 4×2×2 | 3 | | keep |
| 29 | Chair | furniture | floor | 1×1×2 | 2 | | new |
| 30 | Table | furniture | floor | 3×2×1 | 2 | | new |
| 31 | Cabinet | furniture | floor | 2×1×3 | 2 | | keep |
| 32 | WallShelf | furniture | wall | 3×1×1 | 2 | Affix(Wall) | new |
| 33 | Bed | furniture | floor | 4×3×2 | 3 | | new |
| 34 | CeilingLamp | light | ceiling | 1×1×1 | 1 | Affix(Ceiling) | keep |
| 35 | WallLamp | light | wall | 1×1×1 | 1 | Affix(Wall) | keep |
| 36 | FloorLamp | light | floor | 1×1×2 | 1 | Affix(Floor) | keep |
| 37 | Chandelier | light (luxury) | ceiling | 3×2×2 | 1 | Affix(Ceiling) | new, lit like a lamp |
| 38 | Painting | decor | wall | 2×1×2 | 2 | Affix(Wall) | keep (well-lit-art bonus kept) |
| 39 | Poster | decor | covering (wall) | 1×1×2 | 3 | Covering(Some(Wall)) | new ⚑ |
| 40 | Rug | decor | covering (floor) | 3×2×1 | 3 | Covering(Some(Floor)) | keep |
| 41 | GildedIdol | decor (tack) | floor | 1×1×2 | 0 | Heavy | keep |
| 42 | PottedPlant | plant | floor | 1×1×2 | 2 | | rename Seedlings (bloom + whale kept) |
| 43 | Medicine | medicine | floor | 1×1×1 | 1 | | new |
| 44 | Firearm | weapon | wall | 2×1×1 | 0 | Affix(Wall) | new ⚑ |
| 45 | AmmoCrate | weapon | floor | 1×1×1 | 3 | Volatile | new |
| 46 | Letters | mail | floor | 1×1×1 | 3 | addressed | new |
| 47 | Parcel | mail | floor | 1×1×1 | 2 | addressed | new |
| 48 | AuthChip | guild | floor | 1×1×1 | 1 | | rename TransitChit (behaviour kept) |
| 49 | SuspiciousCrate | mystery | floor | 2×1×1 | 0 | Suspicious | keep |
| 50 | MysteriousCrate | mystery | floor | 1×1×1 | 1 | | keep |
| 51 | VeryMysteriousCrate | mystery | floor | 2×2×2 | 0 | Suspicious | keep |
| 52 | Specimen | mystery / science | floor | 1×1×1 | 1 | keeps 12 | new ⚑ (§5, question 7) |
| 53 | Fluff | critter | floor | 1×1×1 | 3 | | keep (multiplies) |
| 54 | CasinoChip | casino | floor | 1×1×1 | 1 | | keep |
| 55 | SlotMachine | casino | floor | 2×1×4 | 1 | | new, lit like a weak lamp |
| 56 | TrashBag | junk | floor | 2×1×1 | 3 | | new |
| 57 | RuinedArmchair | junk | floor | 2×2×2 | 3 | | new |
| 58 | OldMattress | junk | floor | 3×2×1 | 3 | | new |
| 59 | EmptyBoxes | junk | floor | 1×1×1 | 3 | | new |
| 60 | CablePile | junk | floor | 2×2×1 | 1 | | new |
| 61 | BrokenPanel | junk | floor | 2×1×1 | 0 | | new |
| 62 | EWaste | junk | floor | 1×1×1 | 1 | | new |
| 63 | ScrapWood | junk | floor | 2×2×1 | 3 | | new |
| 64 | Contraband | guild (fenced) | floor | 2×1×1 | 2 | | new (§5, question 8) |

### 2.1 How the look-alikes stay apart

With no text, a few pairs need a deliberate visual split:

- **WaterDrum, ChemicalDrum and OilDrum** are all barrels. Water is a
  blue drum or a water-cooler jug. Chemicals are hazard yellow or green,
  or Cyber City's tall crates. Oil is a black or rust drum.
- **Salt and GrainSack** are both sacks. Salt is white or pale, with
  lumpy crystals at the mouth. Grain is tan and tied off.
- **MetalIngots** are stacked bars, re-tinted from the military gold
  stacks to steel, copper and nickel. cargo.md suggested plain crates,
  but a crate does not read as metal, so a crate is kept only as one
  variant.
- **Monitor vs EWaste.** A Monitor is a working Sci-Fi Horror console
  screen with emissive glass. EWaste is a CRT, a printer, a keyboard or
  a dead radio, unlit.
- **ShipPart vs BrokenPanel.** A ShipPart is whole and clean (greeble,
  generator, extinguisher). A BrokenPanel is a torn panel, a cracked
  pipe or a bent vent.
- **Letters and Parcel** are coloured by addressee (§4.3), not by
  variant roll.

### 2.2 Every existing kind, accounted for

| Today | Fate | Why |
|---|---|---|
| PerfumeVial | **drop** | It doesn't read without a label. FineWine takes the Venus-luxury role and LabGlassware gets its beaker mesh. |
| GildedIdol | keep | Venus tack ⚑, and the casino's payout. |
| RationBricks | keep | Mars's cheap food. |
| ScrapAlloy | keep | Salvage. No station stocks it (it comes from the meteor shower, derelicts and the starting hold), and Saturn pays 6. |
| Seedlings | rename **PottedPlant** | cargo.md's decorative plants. Keeps the lamp bloom and the whale's interest. |
| GasCanister | rename **OxygenTank** | Jupiter's ring oxygen. Keeps Volatile. |
| CryoCore | rename **ReactorCell** | Uranus fuel, and the nuclear fuel Earth imports. Keeps Cryo. |
| BrinePearls | rename **Gemstones** | Uranus gems. The egg-sack pearl mesh stays as one variant. |
| SuspiciousCrate, MysteriousCrate, VeryMysteriousCrate | keep | Behaviour unchanged. Venus now also exports suspicious crates (cargo.md). |
| CometIce | keep | Comet only, and it is also water (Earth pays 5). |
| BottledMidnight | **drop** | Umbra goods, and the Umbra Market is retconned away. Its bottle mesh becomes a FineWine variant. |
| Fluff | keep | |
| TransitChit | rename **AuthChip** | Cor's name for it. The inner-ring charter behaviour is unchanged. |
| CasinoChip | keep | |
| CeilingLamp, WallLamp, FloorLamp | keep | Earth's bland lights and Saturn's ship lights, as variants. |
| Couch, Painting, Cabinet, Rug, PaintTin | keep | |
| LuminousPaint | keep, **rehome to Uranus** ⚑ | Its maker was the Umbra Market. Uranus makes the complex chemicals, and "strained from something that should not be strained" fits a chemical world. |
| Window, Porthole, BayWindow | **leave cargo** and become fixtures | Owner direction. Saturn's bay-window journey goes with them. |
| ChartTank, EtaGauge, DestPreview, LaunchLever | **leave cargo** and become fixtures | Owner direction. `Kind::vital` and `Violation::Vital` have nothing left to guard. |

## 3. Junk and the starting hold

The ship starts full of rubbish: old damaged furniture, bags of trash
and broken ship components. Each piece can go in the furnace for speed
or be sold, cheaply, to someone who wants it.

| Kind | Flam | Reads as | Who takes it (value) |
|---|--:|---|---|
| TrashBag | 3 | black or green bin bags, 14 shapes | Mars 2 (compost), Saturn 2 |
| RuinedArmchair | 3 | a faded, torn armchair or a splintered chair | Saturn 3, Mars 2, Hermitage 2 |
| OldMattress | 3 | a stained mattress or sleeping bag | Saturn 2, Neptune 2, Hermitage 2 |
| EmptyBoxes | 3 | collapsed cardboard | Earth 2 (recycling), Mars 2, Saturn 2 |
| CablePile | 1 | a tangle of cable or a hose coil | Saturn 3, several 2s |
| BrokenPanel | 0 | a torn panel, a cracked pipe, a bent vent | **Saturn 4** |
| EWaste | 1 | a CRT, a printer, a keyboard, a dead radio | **Saturn 4**, Jupiter 3 (silicon) |
| ScrapWood | 3 | pallets and planks | Mars 3 (fence posts) |

ScrapAlloy (§2) is the ninth piece of rubbish already in the game.

The design tension is this: **what burns well sells badly, and what
sells is slag.** Bags, boxes, mattresses and wood are flammability 3 and
worth 1–3. Panels and e-waste push nothing in the furnace and are worth
4 at Saturn. That gives the crew the decision DESIGN.md asks the engine
for.

**Proposed starting hold** (replacing `Sim::new`'s current cabin, which
holds ScrapAlloy, PerfumeVial, BrinePearls, the lamps, the windows and
the instruments): 3 TrashBag, 2 EmptyBoxes, 1 RuinedArmchair,
1 OldMattress, 1 ScrapWood, 2 BrokenPanel, 1 CablePile, 1 EWaste,
1 ScrapAlloy, plus the two lamps it has today. That is 15 pieces with
28 stoke, against about 4 today.

## 4. The per-POI economy

### 4.1 The value matrix

Rows are kinds in §2 order. Columns follow the map order with the Umbra
Market removed: **Ve**nus, **Ea**rth, **Ma**rs, **Ju**piter,
**Ur**anus, **Ne**ptune, **Gu**ild, **Sa**turn, **He**rmitage,
**Co**met, **??**. That makes `POI_COUNT` 11. Values are 0–6, and a
**0 means it exports the kind** (stocks it). The Comet and ??? never
open a trade room, so their columns are placeholders that keep the
invariants: 2 for goods, 1 for junk and the chip, 4 for the crates.
Transpose it and it is `VALUE`.

| Kind | Ve | Ea | Ma | Ju | Ur | Ne | Gu | Sa | He | Co | ?? |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| ProduceCrate | 4 | 1 | **0** | 4 | 3 | 3 | 3 | 3 | 3 | 2 | 2 |
| GrainSack | 1 | 1 | **0** | 3 | 4 | 4 | 2 | 4 | 2 | 2 | 2 |
| RationBricks | 1 | 1 | **0** | 3 | 4 | 5 | 3 | 5 | 1 | 2 | 2 |
| CheeseWheel | 5 | 1 | **0** | 4 | 2 | 2 | 3 | 2 | 4 | 2 | 2 |
| FineWine | **0** | 3 | 1 | 3 | 2 | 2 | 4 | 3 | 2 | 2 | 2 |
| WaterDrum | 4 | 6 | 5 | 4 | **0** | 3 | 3 | **0** | 3 | 2 | 2 |
| CometIce | 3 | 5 | 4 | 3 | 1 | 2 | 4 | 1 | 4 | 2 | 2 |
| MetalIngots | 1 | 5 | 5 | 5 | 2 | **0** | 4 | 2 | 1 | 2 | 2 |
| StoneSlabs | 1 | 5 | 3 | 2 | 1 | **0** | 1 | 1 | 2 | 2 | 2 |
| ScrapAlloy | 1 | 3 | 3 | 2 | 1 | 1 | 2 | 6 | 1 | 2 | 2 |
| Gemstones | 6 | 3 | 1 | 2 | **0** | 2 | 3 | 3 | 2 | 2 | 2 |
| Salt | 2 | 3 | 4 | 3 | **0** | **0** | 2 | 2 | 3 | 2 | 2 |
| ChemicalDrum | 2 | 3 | 5 | 3 | **0** | 2 | 4 | 2 | 1 | 2 | 2 |
| OilDrum | 1 | 4 | 3 | **0** | 2 | 3 | 3 | 3 | 1 | 2 | 2 |
| OxygenTank | 2 | 3 | 3 | **0** | 2 | 4 | 2 | 3 | 2 | 2 | 2 |
| ReactorCell | 1 | 6 | 3 | 3 | **0** | 3 | 3 | 4 | 1 | 2 | 2 |
| PaintTin | 3 | **0** | 4 | 2 | 2 | 2 | 1 | 3 | 2 | 2 | 2 |
| LuminousPaint | 5 | 3 | 2 | 2 | **0** | 4 | 1 | 3 | 4 | 2 | 2 |
| CircuitBoards | 1 | 5 | 3 | **0** | 2 | 2 | 5 | 3 | 1 | 2 | 2 |
| Computer | 2 | 5 | 3 | **0** | 3 | 3 | 4 | 3 | 1 | 2 | 2 |
| Monitor | 2 | 4 | 3 | 1 | 3 | 3 | 4 | **0** | 1 | 2 | 2 |
| ShipPart | 1 | 3 | 4 | 2 | 3 | 4 | 3 | **0** | 2 | 2 | 2 |
| LabGlassware | 5 | 2 | 2 | 3 | 3 | 1 | 2 | **0** | 1 | 2 | 2 |
| LabCabinet | 4 | 2 | 1 | 2 | 3 | 1 | 1 | **0** | 2 | 2 | 2 |
| Toolbox | 1 | **0** | 3 | 3 | 5 | 5 | 2 | 3 | 3 | 2 | 2 |
| PowerTool | 1 | **0** | 3 | 3 | 5 | 5 | 2 | 3 | 2 | 2 | 2 |
| ToolCabinet | 1 | **0** | 3 | 2 | 4 | 4 | 1 | 4 | 3 | 2 | 2 |
| Couch | 3 | **0** | 2 | 3 | 3 | 3 | 2 | **0** | 6 | 2 | 2 |
| Chair | 2 | **0** | 3 | 3 | 3 | 3 | 2 | 2 | 4 | 2 | 2 |
| Table | 2 | **0** | 3 | 3 | 3 | 3 | 2 | **0** | 4 | 2 | 2 |
| Cabinet | 2 | **0** | 3 | 3 | 3 | 3 | 2 | 3 | 4 | 2 | 2 |
| WallShelf | 2 | **0** | 3 | 2 | 3 | 3 | 1 | 3 | 4 | 2 | 2 |
| Bed | 2 | 3 | 3 | 3 | 4 | 4 | 2 | **0** | 5 | 2 | 2 |
| CeilingLamp | 4 | **0** | 3 | 3 | 3 | 4 | 1 | **0** | 3 | 2 | 2 |
| WallLamp | 4 | **0** | 3 | 3 | 3 | 4 | 1 | **0** | 3 | 2 | 2 |
| FloorLamp | 4 | **0** | 3 | 3 | 3 | 4 | 1 | 3 | 3 | 2 | 2 |
| Chandelier | **0** | 4 | 1 | 4 | 3 | 3 | 2 | 3 | 3 | 2 | 2 |
| Painting | **0** | 4 | 2 | 4 | 3 | 3 | 2 | 3 | 5 | 2 | 2 |
| Poster | 2 | **0** | 4 | 2 | 2 | 2 | 1 | **0** | 2 | 2 | 2 |
| Rug | **0** | 3 | 2 | 3 | 3 | 4 | 1 | 3 | 5 | 2 | 2 |
| GildedIdol | **0** | 3 | 1 | 3 | 2 | 2 | 3 | 4 | 2 | 2 | 2 |
| PottedPlant | 5 | 4 | **0** | 3 | 2 | 3 | 1 | 3 | **0** | 2 | 2 |
| Medicine | **0** | 5 | 4 | 3 | 3 | 3 | 3 | 4 | 2 | 2 | 2 |
| Firearm | 2 | 5 | 6 | 2 | 2 | 2 | **0** | 2 | 1 | 2 | 2 |
| AmmoCrate | 1 | 4 | 5 | 2 | 2 | 2 | **0** | 2 | 1 | 2 | 2 |
| Letters † | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Parcel † | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 |
| AuthChip | 3 | 3 | 3 | 1 | 1 | 1 | **0** | 1 | 1 | 2 | 2 |
| SuspiciousCrate | **0** | 4 | 4 | 4 | 4 | 4 | 0‡ | 4 | 4 | 4 | 4 |
| MysteriousCrate | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 2 | 2 | 2 |
| VeryMysteriousCrate | 4 | 4 | 4 | 4 | 4 | 4 | 0‡ | 4 | 4 | 4 | 4 |
| Specimen | 6 | 3 | 2 | 4 | 4 | 3 | 5 | 3 | 2 | 2 | 2 |
| Fluff | 4 | 2 | 1 | 1 | 1 | 2 | 1 | 1 | 3 | 2 | 2 |
| CasinoChip | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| SlotMachine | 5 | 3 | 1 | 3 | 2 | 2 | 2 | 3 | 1 | 2 | 2 |
| TrashBag | 1 | 1 | 2 | 1 | 1 | 1 | 1 | 2 | 1 | 1 | 1 |
| RuinedArmchair | 1 | 1 | 2 | 1 | 1 | 1 | 1 | 3 | 2 | 1 | 1 |
| OldMattress | 1 | 1 | 1 | 1 | 1 | 2 | 1 | 2 | 2 | 1 | 1 |
| EmptyBoxes | 1 | 2 | 2 | 1 | 1 | 1 | 1 | 2 | 1 | 1 | 1 |
| CablePile | 1 | 2 | 2 | 2 | 1 | 2 | 2 | 3 | 1 | 1 | 1 |
| BrokenPanel | 1 | 2 | 2 | 1 | 1 | 2 | 1 | 4 | 1 | 1 | 1 |
| EWaste | 1 | 2 | 1 | 3 | 1 | 1 | 2 | 4 | 1 | 1 | 1 |
| ScrapWood | 1 | 1 | 3 | 1 | 1 | 1 | 1 | 1 | 2 | 1 | 1 |
| Contraband | 3 | 4 | 5 | 3 | 3 | 5 | **0** | 6 | 1 | 2 | 2 |

† **Mail is priced by address, not by row.** The row is the value
anywhere else. At the addressee the value is **5**. Mail found on a
derelict (a "dead letter") counts as **two deliveries** there, in the
same way the Guild counts a VeryMysteriousCrate four times. That is how
"worth an extra bunch" fits under the 0–6 cap. Mail handed over at its
own address is **delivered**: the addressee keeps it (it goes into the
back room and never comes back on the shelf). Undelivered mail never
goes stale. (`cargo::MAIL_AT_ADDRESS`, `barter::piece_value`.)
‡ The Guild seizes these at the dock. They are pinned to 0 in
`visit_values` as today, and they are not produce.

The invariants hold. Every trading row keeps at least three kinds at 2
or more, and every non-junk kind has at least one importer at 4 or
more. The exceptions are AuthChip, MysteriousCrate and CasinoChip,
whose worth is their behaviour. Exports per station: Venus 7, Earth 13, Mars 5, Jupiter 4,
Uranus 6, Neptune 3, Guild 4, Saturn 11, Hermitage 1.

### 4.2 Each station in a sentence

| POI | Exports (value 0) | Imports (4–6) | What the hold should say |
|---|---|---|---|
| **Venus** | FineWine, Chandelier, Painting, Rug, GildedIdol, Medicine, SuspiciousCrate | Gemstones 6, Specimen 6, CheeseWheel, PottedPlant, LabGlassware, LuminousPaint, SlotMachine 5; ProduceCrate, WaterDrum, LabCabinet, lamps, Fluff 4 | Gold, crystal, pills in bottles and 33 rugs. Tacky beyond reason. |
| **Earth** | Toolbox, PowerTool, ToolCabinet, Couch, Chair, Table, Cabinet, WallShelf, the three lamps, Poster, PaintTin | WaterDrum 6, ReactorCell 6; MetalIngots, StoneSlabs, CircuitBoards, Computer, Medicine, Firearm, CometIce 5; Chandelier, Painting, PottedPlant, OilDrum, Monitor, AmmoCrate, Contraband 4 | Grey office furniture and propaganda posters out; water and concrete in. A megastructure that drinks. No food either way. |
| **Mars** | ProduceCrate, GrainSack, RationBricks, CheeseWheel, PottedPlant | Firearm 6; WaterDrum, MetalIngots, ChemicalDrum, AmmoCrate, Contraband 5; Salt, PaintTin, ShipPart, Medicine, Poster, CometIce 4 | Wooden crates of carrots. A republic arming itself. |
| **Jupiter** | CircuitBoards, Computer, OxygenTank, OilDrum | MetalIngots 5; ProduceCrate, CheeseWheel, WaterDrum, Chandelier, Painting, Specimen 4 | Green boards and beige towers, sold to buy lunch. |
| **Uranus** | WaterDrum, Salt, ChemicalDrum, ReactorCell, Gemstones, LuminousPaint | Toolbox, PowerTool 5; GrainSack, RationBricks, ToolCabinet, Bed, Specimen 4 | Hazard drums and crystals off broken moons. |
| **Neptune** | MetalIngots, StoneSlabs, Salt; a ruin fragment one visit in five, every visit with contraband aboard | RationBricks, Toolbox, PowerTool, Contraband 5; GrainSack, OxygenTank, ShipPart, ToolCabinet, Bed, lamps, LuminousPaint, Rug 4 | Ingot stacks and slab piles; dark, cold, and wants light. Its broken moons are nobody's to watch. |
| **Guild** | AuthChip, Firearm, AmmoCrate, **Contraband** (seizes the crates) | CircuitBoards, Specimen 5; FineWine, CometIce, MetalIngots, ChemicalDrum, Computer, Monitor 4 | Guns, keycards and a fence's cases. Pays poorly and asks nothing. |
| **Saturn** | WaterDrum, Monitor, ShipPart, LabGlassware, LabCabinet, Couch (benches), Table (desks), Bed, CeilingLamp, WallLamp, Poster (Sci-Fi Horror); a ruin fragment one visit in three, every visit with contraband aboard | ScrapAlloy, Contraband 6; RationBricks 5; GrainSack, ReactorCell, ToolCabinet, GildedIdol, Medicine, **BrokenPanel, EWaste** 4 | Everything off a dead research ship, refurbished. Buys your rubbish, and the Guild's cases. |
| **Hermitage** | PottedPlant (gift stock only, as today) | Couch 6; Bed, Painting, Rug 5; CheeseWheel, Chair, Table, Cabinet, WallShelf, CometIce, LuminousPaint 4 | Comfort for one lit window. Grows plants for people who gave first. |
| **Comet** | (no room: the open port airlock looks out on a cut ice face, seen and never entered) It spawns CometIce, sometimes a MysteriousCrate (as today), a Specimen one harvest in eight ⚑ and a ruin fragment (SuspiciousCrate) one in four | — | "Sometimes there is something else in the ice." |
| **???** | (no room) It trades three MysteriousCrates for one VeryMysteriousCrate (as today) | — | |

### 4.3 Event places

These have no `VALUE` row. They place pieces through their own rooms.

| Place | What it puts out | What it takes | Notes |
|---|---|---|---|
| **Derelict** (Wreck room) | Letters and Parcel as dead letters, always 1–2. Salvage that overlaps Saturn's exports: ShipPart, Monitor, CeilingLamp/WallLamp, Bed, LabGlassware, RationBricks, ScrapAlloy, plus junk (TrashBag, BrokenPanel, CablePile). A MysteriousCrate 1 time in 3 (as today), a Specimen 1 in 8, and a ruin fragment (SuspiciousCrate) 1 in 2: its crew was hauling one when the lights went out. | — | Fixtures spawn on their own surfaces, so the lamps are on its ceiling and the posters on its walls. "Everything in its original place." This replaces today's draw of GildedIdol, CryoCore or BrinePearls. |
| **Casino** (Parlor) | On a loss, the stake becomes CasinoChip (as today). On a win, each staked piece comes back with a **casino-themed variant**: Couch becomes Sofa_01, Painting becomes Wall_Decor, CeilingLamp becomes Lights_03/05, GildedIdol becomes CasinoSculpture. When the staked kind has no casino variant, the win is a SlotMachine or a casino GildedIdol. ⚑ | anything | cargo.md: "only place to get casino-themed variants". Today a win pays a plain GildedIdol. |
| **Gas station** (Pump) | A small vending shelf: RationBricks (snack variants) and OilDrum. ⚑ | TrashBag and EmptyBoxes at 1, into its bins as a trade | DESIGN.md says "fuel, snacks". It gives junk a no-questions-asked outlet without breaking conservation. |

**Mail everywhere.** cargo.md says every location may hold mail for
specific destinations. Every trading station's stock roll gets a third
channel next to produce and crates: **one visit in four, one Letters or
Parcel addressed to another POI.** Since nothing can be written, the
address is the **stamp or seal colour, matched to the destination's
colour on the chart.** Implemented: every piece carries an
`addressee: Option<PoiId>` that saves and syncs (`Piece::addressee`),
the shelf channel is `barter::stock_kinds`'s (never at the Hermitage,
which puts nothing out for strangers), addresses are any trading POI
but the sender (`barter::address`), and the cabin draws the
addressee's **stamp** on the top and every side of the piece, faintly
lit (`pieces::stamp`, `crate::stamps`): a 32×32 picture per place, the
chart glyph's shape on a ground no other stamp shares.

**Where the ruin fragments come from** (DESIGN.md, "The suspicious
cargo"). The SuspiciousCrate is a fragment of a ruin, and the Guild is
collecting them. Its official sources are four, and nowhere else sells
one:

| Source | How often | Where |
|---|---|---|
| Venus | one visit in two | the crate offer (`barter::EXPORT_CRATE_CHANCE`) |
| Saturn | one visit in three; every visit with Contraband aboard | the crate offer (`barter::SHADY`) |
| Neptune | one visit in five; every visit with Contraband aboard | the crate offer (`barter::SHADY`) |
| Derelicts | one in two | the wreck's hold (`encounter::FRAGMENT_CHANCE`) |
| The comet | one harvest in four | the ice (`COMET_FRAGMENT_CHANCE`) |

Saturn and Neptune are the outer ring's shady places: Saturn because its
ring-barons sell whatever the rings give up, and Neptune because nobody
lives on its surface to watch what is dug out of its broken moons. The
odds run **Derelict > Saturn > Neptune**: a wreck is where fragments are
found, Saturn harvests the wrecks, and Neptune's diggings turn one up
less often.
Jupiter is too busy and too respectable, and Uranus's moons are as
broken as Neptune's but its surface is busy. The singleton rule still
holds everywhere: one fragment aboard at a time, and no offer while one
rides.

**The hum.** A fragment hums, and the hum stops electric things near it
(`cargo::electric`, `cargo::hushed`): every lamp but the chandelier
(candles), the slot machine, monitors and computers, within **two cells**
of a suspicious piece in the same room, measured in plan
(`cargo::HUM_REACH`). A hushed lamp is dark for every rule that reads
light — the bloom, the well-lit art — and for the eye, and a hushed
screen is dead glass. Move the lamp, or the crate, and it comes back.

**The blackout.** One leg in eight with a fragment aboard
(`event::OMEN_CHANCE`), somewhere in its middle half, the whole ship's
electric light dies for five seconds, the hum swells to full, and then
the lights come back as the jump lands three quarters of the remaining
way on. The firebox, a chandelier's candles and luminous paint burn
through it (`rig::Unpowered`). The ship's instruments die with the
lamps: the chart and preview tubes, the ETA gauge and the lever's knob,
the fixture lamps on the ship's own rooms, the furnace beacon, monitors,
and the hull's running lights and lit ports all read one level
(`fx::Mains`), which stutters on, off, on as the power comes back under
the jump. Rules that read light ignore it: it lasts seconds, and nothing
is priced or bloomed in transit. Nor does anything need gating: the dark
only falls in transit, and the chart and the lever answer a press only
at a dock, so a dead instrument is never one a click could have worked.

### 4.4 Where this departs from cargo.md (⚑)

1. **The Umbra Market is gone, and Mercury with it** (the cargo.md
   retcon). BottledMidnight is dropped. LuminousPaint moves to Uranus.
   The "pays zero for every lamp" lore goes, along with the Umbra
   porthole source.
2. **Venus now exports SuspiciousCrate** (cargo.md). That breaks the
   current comment's invariant that suspicious crates are 4 everywhere
   but the Guild. The far-station crate roll is gone: only Venus, the
   shady places (Saturn, Neptune), derelicts and the comet put one out
   (§4.3).
3. **Venus exports Painting** (cargo.md's "simple wall decor"). Today
   Venus *buys* paintings at 6. The well-lit-art +1 still applies
   everywhere else.
4. **Earth exports lights** (cargo.md's "bland lights"). Today's VALUE
   says "Earth rations light". cargo.md wins.
5. **Saturn exports furniture and lights** (cargo.md's NASA-punk lines).
   Today's VALUE says Saturn "treasures working fixtures". Saturn
   instead **buys scrap and junk**, from DESIGN.md's ring-baron lore
   ("scrap trades like treasure"). cargo.md lists only food as a Saturn
   import.
6. **GildedIdol is a Venus export.** cargo.md doesn't mention it. It is
   kept as tack, and it is the casino's fallback prize.
7. **Science equipment has an exporter**: Saturn, salvaged off research
   wrecks. That matches the Sci-Fi Horror inspiration. cargo.md lists it
   only as a Venus import.
8. **Specimen is new.** It covers the comet's "something else in the
   ice" and the derelicts' research-ship salvage, and it keeps only as
   cold as it came (§5, question 7).
9. **Earth imports StoneSlabs** as megastructure material. cargo.md
   lists the slab pile under Neptune's exports without saying who buys
   it.
10. **Salt importers are invented**: Mars (livestock, curing), Earth,
    Jupiter and the Hermitage.
11. **Earth buys FineWine at 3**, reading it as one of "a few luxuries
    from Venus" rather than food.
12. **Hermitage stock is PottedPlant**, after "shelves slowly grow
    things".
13. **Firearm hangs on a wall**, like a trophy or rack. That makes it
    read differently from a crate. Poster becomes a wall covering, the
    wall's version of a rug.
14. **Mesh substitutions.** These cargo.md meshes are missing or unusable:
    - **Not in the dex** (the pack isn't catalogued):
      `AI_Prop_Painting_01–05` and `AI_Item_Scrap_Electronics_01–02`
      from SimpleApocalypseInteriors. Replaced by Horror Mansion
      paintings and Office server nodes.
    - **Wrong scale for hand cargo:** `SM_Wep_Shotgun_01` in
      `polygon_mech_pack` is a 3.3 m mech weapon. Replaced by the
      Battle Royale and Military shotguns.
    - **Broken dex size (about 0.01, a unit or scale quirk):**
      `SM_Wep_American_MachineGun_01` (`polygon_war_pack`),
      `SM_Prop_Couch_01` (`polygon_city_pack`) and
      `SM_Prop_Crate_Metal_01` (`polygon_dungeon_pack`). Replaced by
      other meshes. Verify before using anything from `polygon_city_pack`,
      `polygon_dungeon_pack`, `polygon_heist_pack`, `polygon_war_pack`,
      `polygon_samurai` or `simple_fantasy*`.
    - **Path mismatch:** cargo.md's "PolygonMilitary … Pills_02" is a
      flat blister pack. The bottle variants come from Gang Warfare.
    - **No sci-fi chandelier exists,** so Venus's chandeliers are the
      Casino, Fantasy Kingdom and Elven ones.
15. **The casino pays out variants rather than plain idols.** The gas
    station gets a shelf. Both are new.

## 5. Open questions (owner and Cor)

Answered questions keep their wording and say what was done.

1. **Variant provenance.** *Answered: yes, more attention to variants.*
   A piece carries a `Look` — where it was made (`cargo::Origin`: a
   station, the yard, a derelict, the casino, the pump) and a 16-bit
   roll — instead of the old flat `VARIANTS = 12` roll, and keeps it for
   good (save `STV28`). Each kind lists its ordinary looks and, where a
   place makes it its own way, that place's pool (`wares::ware`,
   `wares::pool`); a place with no pool of its own draws the ordinary
   looks. The casino's reserved variant became `Origin::Casino`. The
   catalogue was widened where kinds were thin (§6, *Looks*).
2. **Kind count.** 63 needs the `familiar` mask widened from u32 to u64.
   Is 63 right, or should junk fold down? A pair to merge would be
   EmptyBoxes into TrashBag. *Answered: "Let's widen."* No kind folds;
   the cap went instead. The `familiar` mask and anything else kept per
   kind as bits is a `cargo::KindSet`, words of 64 bits whose number
   follows `KIND_COUNT` by const, so a 65th kind needs no other edit. A
   compile-time assertion keeps the set holding every kind, and the
   tests set the highest. The save's `familiar` line is the same hex
   number it was, any width — at 64 kinds byte for byte — so the save
   stays `STV28` and the wire, which never carried the mask, `SNP9`.
3. **Mail.** Is a per-piece `addressee` acceptable (save and lockstep
   state)? Is stamp colour enough to read an address? Should
   undelivered mail go stale? *Answered: per-piece addressee, yes;
   undelivered mail never goes stale.* `Piece::addressee` saves and
   syncs; mail is worth `MAIL_AT_ADDRESS` (5) at its address, ten for
   a dead letter (origin `Wreck`), and its row anywhere else; and
   delivered mail is kept by its addressee (§4.1 †). *Colour alone was
   not enough* — Venus, Jupiter and Saturn's chart colours are three
   warm tans — so the stamp is a picture now: one cell per POI of a
   small atlas baked in Rust at startup (`crate::stamps`, 128×96 with
   mips), worn on the top and sides of the bundle or parcel, lit
   faintly so it reads in a dark hold. Each is the chart glyph's motif
   in a two-ink pair no other stamp shares (`palette::stamp`), and the
   grounds of the nine places that take post sit round the wheel:
   Venus a gold planet with halo and glitter on hot pink; Earth a
   gridded steel-blue globe under a smog arc on concrete grey; Mars the
   banner's gold sun rising behind a green sprout over furrows on red;
   Jupiter the banded ellipse and spot on deep brown; Uranus a teal
   disc in a ring stood on end on ice; Neptune a white trident over the
   brine on deep blue; the Guild an eye in the heptagon on violet;
   Saturn the ringed planet in dark silhouette on pale gold; the
   Hermitage a lumpy rock with one lit window on moss. The comet (an
   ice head and tail on night) and ??? (two diamonds on deep teal) have
   stamps too, though nothing is posted to them. No text, no numerals.
   `--showcase post` lays every stamp out on letters and parcels.
4. **Fixtures retirement.** With the instruments out of cargo, can a
   ship still lose its chart tank or lever (theft, events), or is that
   whole game over? *Answered: the basic instruments are never stolen or
   destroyed.* They are fixtures of the ship, and no event may take
   them.
5. **Food.** Should food spoil, or be gnawed by the rats event? That
   would make Mars's produce a time pressure. *Answered: rats are cut;
   spoilage is in, very generous.* At each arrival every piece of food
   standing aboard gathers rot (`Sim::go_off`, `cargo::chill`): 2 a leg
   in the open hold, 1 against the hull (the cold plating cryo cargo
   needs), and none within a cell of anything cold — a reactor cell,
   comet ice, liquid oxygen (`Kind::cold`). Produce keeps 16 (eight
   legs in the open, sixteen against the hull), cheese 24, grain 40;
   rations and wine keep forever. Food gone off stays its kind but
   trades as a bag of rubbish does at that station (`Piece::spoiled`,
   `barter::piece_value`), and the cabin draws it browned toward olive
   and furred with mould (`pieces::mould`, `pieces::rot_wares`). Legs
   are tens of minutes, so a crate of carrots left in the open lasts an
   evening.
6. **Does the Chandelier and SlotMachine light the room**, as the three
   lamps do? *Answered: yes.* Both are `cargo::lamp`s: they light their
   neighbours for every rule that reads light (the bloom, the well-lit
   art), and the cabin gives each a real light — the chandelier a
   pendant's, the slot machine a weak one (`SLOT_LUMENS`) in the
   casino's colour.
7. **Specimen.** Keep it, or let the comet keep only ice and crates?
   Cor's mysteries may want this slot for something specific.
   *Answered: "do with it as you will."* A Specimen is something in a
   jar: the comet's "something else in the ice" and a derelict lab's
   leftovers, which Venus collects (6) and the Guild studies (5). It is
   kept, and it now **keeps only as cold as it came**: it goes off like
   food (`Kind::keeps`, 12 — six legs in the open hold, twelve against
   the hull, forever within a cell of anything `Kind::cold`), and a
   spoiled one trades as rubbish and is drawn browned and furred like
   spoiled food. The comet's own ice keeps the comet's specimens.
8. **The Guild's three exports.** Is "guns and keycards" the Guild, or
   should it also fence something shadier? *Answered: "Go ahead!"* The
   Guild fences **Contraband** (kind 64, the last appended): a
   guitar case with no guitar in it, a briefcase nobody opens. It is the
   Guild's produce (0) and no other shelf ever rolls it. The black
   markets want it — Saturn 6, Neptune 5, Mars 5 (a blockaded republic),
   Earth 4 — and it closes a loop with the fragments: **dock at a shady
   place with Contraband aboard and the fragment always comes out from
   under the counter** (`barter::crate_chance`). The Guild pays the black
   market in goods it fences, the black market pays in fragments, and
   the fragments go home to the hangar.
9. **ScrapAlloy has no producer.** Is that fine (meteor, derelicts and
   start only), or should Neptune or Saturn stock it? *Answered: fine;
   left as it is.*
10. **Scale-down.** Couches, beds and slot machines draw at well under
    their real size, because everything is one cell deep and at most 2
    across. Is that whimsy, or should the deep limit become 2?
    *Answered: the constraint is rescinded; things can be big.* Every
    extent was re-derived from its looks' bounds (§1, §2); the cabin's
    depth band is the kind's own (`pieces::rig_far`). Shelves set a long
    body a quarter turn on when it will not stand across a narrow shelf
    (`cargo::turned_across`), and a shelf's goods must land their middle
    on the shelf (`Sim::free_berth_in`), so four hosts' Stock paint was
    widened a cell (§6).
11. **Pack declarations.** Most of the packs named here (farm, office,
    military, gang warfare, street racer and so on) need `[pack.*]`
    entries in `art/manifest.toml` before anything can be bound. Is the
    download budget (85 MB) fine with about 20 more atlases? *Answered:
    fine for development; a shipped build's pipeline must cut the bloat
    (only what the game places, at the size it is drawn).*
    This pass declared no new packs: every new look is from a pack
    already in `art/manifest.toml`.
12. **Small things drawn large.** A look is fitted *uniformly* into its
    kind's berth box, as large as fits, so a keycard, a pill bottle or a
    chip pile is drawn the size of its cell, the way the scale-down
    draws a bed small. Is that the whimsy, or should a small look keep
    its own size (scale capped at 1)? *Answered: small things are
    small.* `pieces::fit` never scales a look past its own size
    (`pieces::TRUE_SIZE`), and the small kinds' extents shrank to one
    cell.
13. **Mail stock channel.** *Answered with question 3:* one visit in
    four a market puts out a Letters or a Parcel addressed elsewhere
    (§4.3).
14. **The hull's windows.** The windows left cargo, and nothing cuts
    the hull's own glass yet, so the ship has no window at all and the
    `pane` screenshot presets stand at nothing. *Answered: done.* The
    hull is glazed on its Synty window walls (`ship.rs`, `glazing`), each
    with a sky pane cut to its real opening (docs/SHIP.md).

## 6. What was implemented differently, and why

- **Venus's suspicious crates come through the crate offer**, one
  visit in two, never through the ordinary shelf rolls: a shelf that
  could roll two would break the one-aboard rule. Saturn and Neptune
  use the same offer at one in three and one in five (§4.3), and the
  other stations' old one-in-five offer is gone.
- **Fragment odds run Derelict > Saturn > Neptune** (owner direction):
  a derelict's hold one in two, Saturn one visit in three (it harvests
  the derelicts), Neptune one in five; Venus and the comet are as they
  were. Saturn used to sit below Neptune only because the networking
  harness's scripted Saturn voyage leaned on seed 0's Saturn shelf; the
  harness now searches for its seed (`net::harness::convoy_seed`, the
  first whose solo playout delivers), so stock odds are free to move.
- **The instruments die in the blackout** (owner direction: "yes, they
  should die too"). Before, the tubes went dark with the light but the
  ETA gauge, the lever knob, fixture lamps and the hull's running lights
  burned on; now everything electric reads `fx::Mains` and comes back
  with a stutter. Presentation only; the sim did not move.
- **The blackout replaced the dim.** The omen used to fire on every leg
  with a crate aboard and dim the lights to a fifth for three seconds;
  it now fires one leg in eight, takes the electric light to nothing
  for five, and the jump brings it back. The save format did not move
  (the omen line already carried the schedule and the eased light).
- **Monitors glow, so they can go dead.** The Sci-Fi Space screens
  (`cargo_monitor_3`–`5`) gained their pack's emissive atlas, and a
  screen's lit glass is its own material copy (`pieces::ScreenGlow`),
  dark in the hum and in the blackout. The Horror monitors and the
  computers have no lit faces, so the hum changes nothing you can see
  on them.
- **Contraband is appended**, kind 64, after the junk, so no existing
  kind's index (and no save) moved.
- **What an ordinary shelf may roll** is every kind except junk, mail,
  the mysteries (crates and specimens), the casino's goods, comet ice
  and scrap alloy, each of which has its own door (§3, §4.3). Mail's
  door is the shelf's mail channel.
- **The casino's looks** are its own pool (`Origin::Casino`). Couch,
  Painting, CeilingLamp, GildedIdol and SlotMachine have casino looks;
  any other stake wins a slot machine or a casino idol, half and half.
  A lost stake's chip is a casino chip from the casino.
- **The gas station's shelf** needed somewhere to stand: the provisional
  pump bay gained a stock row and a two-cell counter. It stocks two or
  three of RationBricks and OilDrum, pays 1 for a TrashBag or a stack of
  EmptyBoxes (and the oil drum, and spoiled food), and the handshake
  sells what is on the counter and still tops the tanks up once.
- **The derelict's lamps** needed a deckhead to hang on: the provisional
  wreck gained a stock row on its ceiling. A derelict holds one or two
  dead letters, two or three pieces of salvage, one piece of rubbish, a
  mysterious crate one time in three and a specimen one in eight; the
  comet gives a specimen one apparition in eight.
- **The starting hold** is §3's thirteen pieces of rubbish, set down
  first, then the yard's density pass draws more from the same list
  (one piece per twelve deck cells), a pendant per deckhead and the odd
  sconce on the walls. The painting the yard used to leave is gone.
  With real sizes the pass fits fewer, bigger pieces.
- **Extents are the looks' sizes, with three trims.** The Rug is 3×2
  rather than its looks' 4×3, the Chandelier 3×2×2 rather than 3×3×4,
  and the Fluff stays one cell: a rug stands rolled, a size it does
  not have, on a shelf; the Guild's cage roof, where chandeliers hang,
  is two cells wide; and a fluff buds a cell over. The stone slabs and
  scrap piles are 3×2×2, under their biggest looks.
- **Stock paint widened** (paint lines only): Venus's grotto shelves,
  Jupiter's front and aisle, Saturn's front and back halls and the
  Hermitage's two floors each gained a row or a column, so a bed (4×3)
  can be stocked with its middle on the shelf.
- **Looks.** 311 meshes are bound, 128 newly adopted
  (`art/manifest.d/cargo.toml`) and a few borrowed from the hosts'
  fragments (`parlor_bandit`, `jup_jerrycan`, `earth_desk` …);
  most kinds have three to ten looks, and the places that make a kind
  their own way have pools of their own (Saturn's benches, desks, tanks
  and strip lights; the wreck's cots, gurneys and dead screens; the
  pump's chip bags and soda; the yard's caged bulbs and broken tubes; the
  casino's sofa, prints, sculptures and chairs; Neptune's salt; the
  comet's egg pods; the Hermitage's bonsai and lilies). Retired for
  legible text: both old slot machines ("JACKPOT", an arcade marquee),
  `cargo_poster_1`, the "SYNTO'S" cereal box, the two "NERVNET"
  monitors, the "SYNCOMM" radio and specimen chamber, the stickered
  medkit and tool cabinet, the video poker cabinet (its marquee and
  paytable glow as lettering); and the rat on a tray (rats are cut). The
  slot machines are now a one-armed bandit and a lotto drum, their
  JACKPOT marquee and banner painted plain red (`unletter`). The metal
  ingots are the military gold stacks untinted.
- **Colour means contents.** About eighty looks are guises: bought meshes
  in another of their pack's colourways, a palette-role tint or a
  smaller size (`wares::GUISES`). Where a kind is one thing in many
  variants (alloys, hazards, gases, fuels, gems, paints, chip
  denominations), the colour says which, by the table in Appendix A.
  The ingots are tinted, not recoloured, because the military gold
  plates sit on a swatch no Military colourway moves. The horror gas
  cylinder moved from the derelict's ship parts to the oxygen tanks,
  so that one body is not two kinds.
- **Everything else in the night went with the market:** the input
  frame's night bit and the cabin's clock read (wire `SNP9`).

## Appendix A: variant catalogue

This is generated from `art/dex/*.toml`. Each line gives the dex id,
the pack, the source path, the measured size per file axis in metres,
and the cells per axis (`ceil(m / 0.55)`). The first variant listed is
the default and keeps today's binding where one exists. Runs of five or
more meshes from one pack are collapsed into one line with their size
range. Look at every mesh before binding it, because the descriptions
are a vision model's guesses.

**A look need not be a new mesh.** A pool may name a guise
(`crates/cabin/src/wares.rs`, `GUISES`): a bought mesh in another of its
pack's colourways, tinted, or at another size, spelled
`<asset>+<what changed>` — `cargo_chemical_drum_1+horror_green`,
`crate_small+small`. Nearly every pack ships a dozen colourways
(docs/ART_PIPELINE.md, "Colourways and sizes"), so a kind with one good
mesh can still have several looks.

### The colour language

A kind is still one kind (the count is uncapped, but kept sensible): a "metal" is
`MetalIngots` whatever it is made of. **Its colour says what is inside.**
Where a guise is named for its contents (`+copper`, `+oxidiser`,
`+oxygen`), the colour is this table's, and a new look of the kind keeps
to it. The colours are the packs' own colourways, except the ingots,
which are tinted with palette roles ("Two voices"). Most colours
borrow a real convention, so they read without a legend to anyone who
has seen a gas bottle or a fuel can.

| Kind | Colour → contents | How |
|---|---|---|
| MetalIngots | grey nickel-silver · red copper · pale blue blued steel · gold · dark iron | the fantasy bar as bought and tinted `POI_MARS`, `POI_URANUS`; the military gold bar stack; the dark bar |
| ChemicalDrum | red flammable · ochre oxidiser · olive/green toxic · blue cryogenic · violet exotic | construction drum `_01`/`_04`/`_03`; horror canister green/blue; Cyber City canister `cyber_violet` |
| OxygenTank | white oxygen · black nitrogen · red hydrogen · dark green argon · brown helium (EN 1089-3) | horror gas cylinder in `horror_teal`, `horror_rust`, as bought, `horror_red`, `horror_yellow` |
| OilDrum | red petrol · ochre diesel · blue kerosene · olive lube (fuel-can colours); a black drum is crude | construction jerrycan in its four schemes |
| WaterDrum | blue, and only water is a blue drum | as bought |
| Gemstones | purple amethyst · red ruby · white quartz | dungeon crystals as bought, `dungeon_ruby`, `dungeon_quartz` |
| PaintTin | the drip is the paint: purple, green, pink, orange; red, blue, ochre | construction tins in their schemes |
| CasinoChip | red · rose · violet · gold: four denominations | casino chips in the casino's four schemes |
| FineWine | dark red red wine · green white · violet port · blue sparkling | casino bottle in its schemes |
| LabGlassware, ReactorCell | the reagent's colour; the cell's band (variety) | horror beaker and cell |
| Salt | pale, never coloured (section 2.1) | military sack `military_pale` |

**Origin or variety.** Each kind above is made in one place (Neptune
the metal, Uranus the chemicals and gems, Jupiter the gas), so the
colours sit in the kind's ordinary pool: one station's shelf showing
five alloys. Where colour says *who made it* it is a place's own pool:
the pump's fuel cans come in all four grades, Saturn's benches and
table wear the research ship's deck colours, the derelict's cots have
gone to rust, and the casino's furniture comes in its three other
schemes. Earth's upholstery, the tool trolleys and the rugs are
recoloured for variety alone, and the look ids say only which skin
(`+office_tan`).

**Sizes** are only ever smaller (the fit never scales a look past its
size): a half sack, a small crate of carrots, a short water drum, a
young plant. (A short ingot was tried and dropped: the bar is a hand long, and smaller it was a speck on the shelf.)

**What did not take.** A pack's colourways move its big tiles and keep
its swatch strip, so most props on the strip do not change at all. The
Military pack's gold plate (the old ingot), its ammo boxes, the Farm and
Town packs' props, the Office computers and the Battle Royale guns look
the same in every scheme. That is why the ingots are tinted rather than
skinned. The casino schemes also repaint the casino atlas's slot screens,
which carry words; the two slot machines in the pool read their reels
off the games sheet instead, so they wear the schemes safely.

#### ProduceCrate (6)

- `sm_prop_box_apple_01` … `sm_prop_box_peach_01` (6 meshes) · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_Box_Apple_01.fbx` … `SM_Prop_Box_Peach_01.fbx` · 0.76–1.14 × 0.39–0.58 × 0.45–0.53 m

#### GrainSack (3)

- `sm_prop_grainbag_01` · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_GrainBag_01.fbx` · 0.85 × 0.32 × 0.57 m → 2×1×2
- `sm_prop_sack_01` · polygon_adventure_pack · `SourceFiles/FBX/SM_Prop_Sack_01.fbx` · 0.50 × 0.46 × 0.35 m → 1×1×1
- `sm_prop_sack_03` · polygon_adventure_pack · `SourceFiles/FBX/SM_Prop_Sack_03.fbx` · 0.50 × 0.24 × 0.58 m → 1×1×2

#### RationBricks (4)

- `sm_prop_ration_hub_insert_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Ration_Hub_Insert_01.fbx` · 0.54 × 1.13 × 0.25 m → 1×3×1
- `sm_prop_food_ration_03` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Food_Ration_03.fbx` · 0.28 × 0.11 × 0.61 m → 1×1×2
- `sm_prop_food_box_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Food_Box_01.fbx` · 0.12 × 0.47 × 0.40 m → 1×1×1
- `sm_prop_foodpacket_01` · scifi_space · `SourceFiles/FBX/SM_Prop_FoodPacket_01.fbx` · 0.32 × 0.05 × 0.23 m → 1×1×1

#### CheeseWheel (4)

- `sm_prop_cheese_01` · polygon_adventure_pack · `SourceFiles/FBX/SM_Prop_Cheese_01.fbx` · 0.63 × 0.21 × 0.59 m → 2×1×2
- `sm_item_cheese_wheel_01` · polygon_fantasy_kingdom_pack · `Source_Files/FBX/SM_Item_Cheese_Wheel_01.fbx` · 0.25 × 0.12 × 0.27 m → 1×1×1
- `sm_prop_food_cheese_stack_01` · polygon_shops_pack · `SourceFiles/FBX/SM_Prop_Food_Cheese_Stack_01.fbx` · 0.22 × 0.13 × 0.23 m → 1×1×1
- `sm_prop_cheese_01` · polygon_town_pack · `Source_Files/FBX/SM_Prop_Cheese_01.fbx` · 0.55 × 0.08 × 0.53 m → 2×1×1

#### FineWine (6)

- `sm_item_wine_01` · polygon_adventure_pack · `SourceFiles/FBX/SM_Item_Wine_01.fbx` · 0.14 × 0.30 × 0.14 m → 1×1×1
- `sm_item_wine_02` · polygon_adventure_pack · `SourceFiles/FBX/SM_Item_Wine_02.fbx` · 0.14 × 0.47 × 0.14 m → 1×1×1
- `sm_prop_bar_bottle_01` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Bar_Bottle_01.fbx` · 0.09 × 0.34 × 0.09 m → 1×1×1
- `sm_prop_bar_bottle_02` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Bar_Bottle_02.fbx` · 0.11 × 0.46 × 0.11 m → 1×1×1
- `sm_prop_champagne_bucket_02` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Champagne_Bucket_02.fbx` · 0.62 × 0.71 × 0.61 m → 2×2×2
- `sm_prop_bottle_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Bottle_01.fbx` · 0.23 × 0.41 × 0.23 m → 1×1×1

#### WaterDrum (3)

- `sm_prop_barrel_water_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Barrel_Water_01.fbx` · 0.76 × 1.05 × 0.79 m → 2×2×2
- `sm_prop_watercooler_01` · polygon_apocalypse · `Source_Files/FBX/SM_Prop_WaterCooler_01.fbx` · 0.45 × 1.63 × 0.43 m → 1×3×1
- `sm_prop_watertank_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Watertank_01.fbx` · 1.45 × 1.42 × 1.45 m → 3×3×3

#### CometIce (1)

- `sm_prop_artifact_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Artifact_01.fbx` · 0.47 × 0.91 × 0.43 m → 1×2×1

#### MetalIngots (4)

- `sm_prop_gold_plates_preset_02` · polygon_military_pack · `SourceFiles/Fbx/SM_Prop_Gold_Plates_Preset_02.fbx` · 0.75 × 0.33 × 0.67 m → 2×1×2
- `sm_prop_gold_plates_preset_03` · polygon_military_pack · `SourceFiles/Fbx/SM_Prop_Gold_Plates_Preset_03.fbx` · 0.71 × 0.54 × 0.71 m → 2×1×2
- `sm_prop_gold_plates_preset_04` · polygon_military_pack · `SourceFiles/Fbx/SM_Prop_Gold_Plates_Preset_04.fbx` · 0.75 × 0.86 × 0.75 m → 2×2×2
- `sm_prop_crate_large_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Crate_Large_01.fbx` · 1.08 × 0.95 × 1.46 m → 2×2×3

#### StoneSlabs (4)

- `sm_prop_concrete_slab_pile_02` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Concrete_Slab_Pile_02.fbx` · 3.34 × 2.14 × 2.83 m → 7×4×6
- `sm_prop_concrete_slab_pile_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Concrete_Slab_Pile_01.fbx` · 3.51 × 1.15 × 2.80 m → 7×3×6
- `sm_prop_brick_stack_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Brick_Stack_01.fbx` · 1.48 × 1.05 × 1.42 m → 3×2×3
- `sm_prop_rubble_concrete_02` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Rubble_Concrete_02.fbx` · 1.09 × 0.43 × 1.16 m → 2×1×3

#### ScrapAlloy (3)

- `sm_prop_scav_scrap_11` · polygon_sci_fi_worlds_pack · `Sourcefiles/FBX/SM_Prop_Scav_Scrap_11.fbx` · 6.41 × 5.64 × 4.62 m → 12×11×9
- `sm_prop_junk_stack_07` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Junk_Stack_07.fbx` · 2.02 × 1.59 × 2.45 m → 4×3×5
- `sm_prop_iron_sheet_01` · polygon_apocalypse · `Source_Files/FBX/SM_Prop_Iron_Sheet_01.fbx` · 1.81 × 0.19 × 0.89 m → 4×1×2

#### Gemstones (5)

- `sm_prop_crystal_rock_a_02` · polygon_dungeon_realms · `SourceFiles/FBX/SM_Prop_Crystal_Rock_A_02.fbx` · 0.73 × 0.84 × 0.88 m → 2×2×2
- `sm_prop_crystal_rock_c_02` · polygon_dungeon_realms · `SourceFiles/FBX/SM_Prop_Crystal_Rock_C_02.fbx` · 0.65 × 0.69 × 0.65 m → 2×2×2
- `sm_prop_crystal_03` · polygon_dark_fortress · `SourceFiles/DarkFortress/FBX/SM_Prop_Crystal_03.fbx` · 0.39 × 0.72 × 0.44 m → 1×2×1
- `sm_prop_diamond_01` · polygon_spy_kit · `SourceFiles/FBX/SM_Prop_Diamond_01.fbx` · 0.15 × 0.10 × 0.15 m → 1×1×1
- `sm_env_eggsack_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Environment/SM_Env_EggSack_01.fbx` · 0.56 × 1.18 × 0.62 m → 2×3×2

#### Salt (3)

- `sm_prop_sack_03` · polygon_dark_fantasy · `SourceFiles/FBX/Props/SM_Prop_Sack_03.fbx` · 0.56 × 0.53 × 0.56 m → 2×1×2
- `sm_prop_sack_05` · polygon_military_pack · `SourceFiles/Fbx/SM_Prop_Sack_05.fbx` · 0.46 × 0.53 × 0.48 m → 1×1×1
- `sm_prop_concretebag_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_ConcreteBag_01.fbx` · 0.80 × 0.25 × 0.48 m → 2×1×1

#### ChemicalDrum (7)

- `sm_prop_barrel_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Barrel_01.fbx` · 0.67 × 1.01 × 0.70 m → 2×2×2
- `sm_prop_barrel_03` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Barrel_03.fbx` · 0.73 × 1.05 × 0.75 m → 2×2×2
- `sm_prop_barrel_coloured_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Barrel_Coloured_01.fbx` · 0.73 × 1.05 × 0.71 m → 2×2×2
- `sm_prop_crate_08` · polygon_sci_fi_cyber_city · `SourceFiles/FBX/Props/SM_Prop_Crate_08.fbx` · 0.83 × 1.18 × 0.78 m → 2×3×2
- `sm_prop_crate_09` · polygon_sci_fi_cyber_city · `SourceFiles/FBX/Props/SM_Prop_Crate_09.fbx` · 0.63 × 0.91 × 0.57 m → 2×2×2
- `sm_prop_crate_10` · polygon_sci_fi_cyber_city · `SourceFiles/FBX/Props/SM_Prop_Crate_10.fbx` · 0.66 × 1.12 × 0.60 m → 2×3×2
- `sm_prop_barrelstack_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_BarrelStack_01.fbx` · 1.47 × 1.28 × 1.44 m → 3×3×3

#### OilDrum (3)

- `sm_prop_barrel_oil_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Barrel_Oil_01.fbx` · 0.73 × 1.05 × 0.71 m → 2×2×2
- `sm_prop_rusted_drum_01` · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_Rusted_Drum_01.fbx` · 0.70 × 1.05 × 0.71 m → 2×2×2
- `sm_prop_barrel_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Barrel_01.fbx` · 0.36 × 0.67 × 0.36 m → 1×2×1

#### OxygenTank (4)

- `sm_prop_oxygen_tank` · scifi_space · `SourceFiles/FBX/SM_Prop_Oxygen_Tank.fbx` · 0.34 × 1.04 × 0.34 m → 1×2×1
- `sm_prop_oxygen_tank_large` · scifi_space · `SourceFiles/FBX/SM_Prop_Oxygen_Tank_Large.fbx` · 0.34 × 1.59 × 0.34 m → 1×3×1
- `sm_prop_oxygen_tank_small` · scifi_space · `SourceFiles/FBX/SM_Prop_Oxygen_Tank_Small.fbx` · 0.34 × 0.78 × 0.34 m → 1×2×1
- `sm_prop_propane_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Propane_01.fbx` · 0.45 × 0.62 × 0.45 m → 1×2×1

#### ReactorCell (2)

- `sm_prop_generator_powercell_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Generator_PowerCell_01.fbx` · 0.76 × 0.98 × 0.76 m → 2×2×2
- `sm_prop_battery_02` · scifi_space · `SourceFiles/FBX/SM_Prop_Battery_02.fbx` · 1.10 × 0.44 × 1.38 m → 2×1×3

#### PaintTin (3)

- `sm_prop_paint_can_closed_alt_02` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Paint_Can_Closed_Alt_02.fbx` · 0.36 × 0.36 × 0.31 m → 1×1×1
- `sm_prop_paint_can_closed_alt_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Paint_Can_Closed_Alt_01.fbx` · 0.36 × 0.36 × 0.31 m → 1×1×1
- `sm_prop_paint_bucket_closed_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Paint_Bucket_Closed_01.fbx` · 0.47 × 0.55 × 0.45 m → 1×2×1

#### LuminousPaint (2)

- `sm_prop_paint_can_closed_black_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Paint_Can_Closed_Black_01.fbx` · 0.36 × 0.36 × 0.31 m → 1×1×1
- `sm_prop_paint_can_closed_white_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Paint_Can_Closed_White_01.fbx` · 0.36 × 0.36 × 0.31 m → 1×1×1

#### CircuitBoards (3)

- `sm_prop_server_node_03` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Server_Node_03.fbx` · 0.41 × 0.08 × 0.70 m → 1×1×2
- `sm_prop_server_node_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Server_Node_01.fbx` · 0.80 × 0.20 × 0.70 m → 2×1×2
- `sm_prop_handheld_02` · polygon_sci_fi_cyber_city · `SourceFiles/FBX/Props/SM_Prop_Handheld_02.fbx` · 0.66 × 0.04 × 0.37 m → 2×1×1

#### Computer (3)

- `sm_prop_computer_tower_02` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Computer_Tower_02.fbx` · 0.26 × 0.56 × 0.53 m → 1×2×1
- `sm_prop_computer_tower_flat_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Computer_Tower_Flat_01.fbx` · 0.56 × 0.16 × 0.53 m → 2×1×1
- `sm_prop_computer_tower_modern_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Computer_Tower_Modern_01.fbx` · 0.23 × 0.64 × 0.71 m → 1×2×2

#### Monitor (5)

- `sm_prop_monitor_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Monitor_01.fbx` · 0.81 × 0.53 × 0.82 m → 2×1×2
- `sm_prop_monitor_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Monitor_02.fbx` · 0.79 × 0.60 × 0.48 m → 2×2×1
- `sm_prop_monitor_03` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Monitor_03.fbx` · 0.64 × 0.51 × 0.71 m → 2×1×2
- `sm_prop_monitor_04` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Monitor_04.fbx` · 1.03 × 0.79 × 0.46 m → 2×2×1
- `sm_prop_screen_small_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Screen_Small_01.fbx` · 0.48 × 0.57 × 0.13 m → 1×2×1

#### ShipPart (6)

- `sm_prop_greeble_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Greeble_02.fbx` · 0.29 × 0.89 × 0.26 m → 1×2×1
- `sm_prop_greeble_04` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Greeble_04.fbx` · 0.52 × 0.82 × 0.15 m → 1×2×1
- `sm_prop_generator_small_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Generator_Small_01.fbx` · 0.43 × 0.56 × 0.64 m → 1×2×2
- `sm_prop_radio_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Radio_02.fbx` · 0.68 × 0.34 × 0.57 m → 2×1×2
- `sm_prop_extinguisher_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Extinguisher_02.fbx` · 0.53 × 1.06 × 0.30 m → 1×2×1
- `sm_prop_wall_panel_small_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Wall_Panel_Small_01.fbx` · 0.50 × 0.50 × 0.21 m → 1×1×1

#### LabGlassware (5)

- `sm_prop_lab_beakers_01` · polygon_gang_warfare_pack · `SourceFiles/FBX/Props/SM_Prop_Lab_Beakers_01.fbx` · 0.40 × 0.25 × 0.13 m → 1×1×1
- `sm_prop_beaker_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Beaker_01.fbx` · 0.24 × 0.37 × 0.24 m → 1×1×1
- `sm_prop_microscope_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Microscope_01.fbx` · 0.34 × 0.38 × 0.49 m → 1×1×1
- `sm_prop_testtube_rack_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_TestTube_Rack_01.fbx` · 0.74 × 0.38 × 0.31 m → 2×1×1
- `sm_prop_testtubes_01` · scifi_space · `SourceFiles/FBX/SM_Prop_TestTubes_01.fbx` · 0.52 × 0.31 × 0.52 m → 1×1×1

#### LabCabinet (2)

- `sm_prop_lab_cabinet_01` · polygon_police_station · `SourceFiles/FBX/SM_Prop_Lab_Cabinet_01.fbx` · 0.87 × 1.86 × 0.64 m → 2×4×2
- `sm_prop_lab_cabinet_02` · polygon_police_station · `SourceFiles/FBX/SM_Prop_Lab_Cabinet_02.fbx` · 1.56 × 1.54 × 0.89 m → 3×3×2

#### Toolbox (3)

- `sm_prop_toolbox_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_ToolBox_01.fbx` · 0.66 × 0.14 × 0.26 m → 2×1×1
- `sm_prop_toolbox_01` · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_ToolBox_01.fbx` · 0.27 × 0.33 × 0.72 m → 1×1×2
- `sm_prop_tool_bucket_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Tool_Bucket_01.fbx` · 0.48 × 0.51 × 0.47 m → 1×1×1

#### PowerTool (3)

- `sm_tool_concrete_saw_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Tool_Concrete_Saw_01.fbx` · 0.35 × 0.31 × 0.86 m → 1×1×2
- `sm_tool_concrete_breaker_jackhammer_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Tool_Concrete_Breaker_Jackhammer_01.fbx` · 0.73 × 0.77 × 0.15 m → 2×2×1
- `sm_prop_survey_tool_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Survey_Tool_01.fbx` · 1.05 × 1.61 × 0.92 m → 2×3×2

#### ToolCabinet (2)

- `sm_prop_toolcabinet_01` · polygon_street_racer · `SourceFiles/FBX/SM_Prop_ToolCabinet_01.fbx` · 0.96 × 1.25 × 0.55 m → 2×3×1
- `sm_prop_drawers_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Drawers_01.fbx` · 0.74 × 0.84 × 0.60 m → 2×2×2

#### Couch (5)

- `sm_prop_bench_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Bench_01.fbx` · 2.21 × 1.21 × 0.77 m → 5×3×2
- `sm_prop_bench_03` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Bench_03.fbx` · 2.96 × 1.05 × 0.90 m → 6×2×2
- `sm_prop_couch_03` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Couch_03.fbx` · 2.30 × 0.95 × 0.81 m → 5×2×2
- `sm_prop_couch_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Couch_01.fbx` · 1.16 × 1.00 × 0.90 m → 3×2×2
- `sm_prop_sofa_01` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Sofa_01.fbx` · 2.71 × 0.94 × 0.91 m → 5×2×2

#### Chair (6)

- `sm_prop_chair_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Chair_01.fbx` · 0.53 × 0.97 × 0.63 m → 1×2×2
- `sm_prop_chair_02` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Chair_02.fbx` · 0.68 × 1.01 × 0.69 m → 2×2×2
- `sm_prop_chair_03` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Chair_03.fbx` · 0.68 × 1.06 × 0.72 m → 2×2×2
- `sm_prop_chair_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Chair_02.fbx` · 0.83 × 1.57 × 0.86 m → 2×3×2
- `sm_prop_chair_suite_02` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Chair_Suite_02.fbx` · 1.02 × 1.09 × 0.93 m → 2×2×2
- `sm_prop_chair_folding_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Chair_Folding_01.fbx` · 0.74 × 1.13 × 0.61 m → 2×3×2

#### Table (7)

- `sm_prop_coffeetable_02` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_CoffeeTable_02.fbx` · 0.97 × 0.51 × 0.69 m → 2×1×2
- `sm_prop_table_01` · polygon_military_pack · `SourceFiles/Fbx/SM_Prop_Table_01.fbx` · 2.05 × 0.69 × 0.95 m → 4×2×2
- `sm_prop_table_15` · polygon_nightclubs · `SourceFiles/FBX/Props/SM_Prop_Table_15.fbx` · 1.81 × 1.10 × 0.91 m → 4×3×2
- `sm_prop_table_01` · polygon_sci_fi_city_pack · `Source_Files/FBX/SM_Prop_table_01.fbx` · 2.79 × 0.94 × 2.20 m → 6×2×5
- `sm_prop_table_01` · polygon_police_station · `SourceFiles/FBX/SM_Prop_Table_01.fbx` · 1.54 × 0.78 × 1.05 m → 3×2×2
- `sm_prop_desk_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Desk_01.fbx` · 2.28 × 0.79 × 2.27 m → 5×2×5
- `sm_prop_coffee_table_01` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Coffee_Table_01.fbx` · 0.94 × 0.44 × 0.94 m → 2×1×2

#### Cabinet (6)

- `sm_prop_shelf_02` · polygon_sci_fi_cyber_city · `SourceFiles/FBX/Props/SM_Prop_Shelf_02.fbx` · 0.96 × 2.15 × 0.57 m → 2×4×2
- `sm_prop_shelves_01` · polygon_fantasy_kingdom_pack · `Source_Files/FBX/SM_Prop_Shelves_01.fbx` · 1.60 × 2.19 × 0.44 m → 3×4×1
- `sm_prop_shelves_medium_02` · polygon_street_racer · `SourceFiles/FBX/SM_Prop_Shelves_Medium_02.fbx` · 1.25 × 1.79 × 0.63 m → 3×4×2
- `sm_prop_shelves_short_02` · polygon_street_racer · `SourceFiles/FBX/SM_Prop_Shelves_Short_02.fbx` · 1.24 × 1.06 × 0.63 m → 3×2×2
- `sm_prop_shelves_tall_02` · polygon_street_racer · `SourceFiles/FBX/SM_Prop_Shelves_Tall_02.fbx` · 1.25 × 2.54 × 0.63 m → 3×5×2
- `sm_prop_shelf_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Shelf_01.fbx` · 1.18 × 1.81 × 0.48 m → 3×4×1

#### WallShelf (3)

- `sm_prop_shelf_wall_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Shelf_Wall_01.fbx` · 1.46 × 0.53 × 0.34 m → 3×1×1
- `sm_prop_wallshelves_01` · polygon_street_racer · `SourceFiles/FBX/SM_Prop_WallShelves_01.fbx` · 2.18 × 0.43 × 0.62 m → 4×1×2
- `sm_prop_shelf_wall_01` · polygon_gang_warfare_pack · `SourceFiles/FBX/Props/SM_Prop_Shelf_Wall_01.fbx` · 1.53 × 0.53 × 0.34 m → 3×1×1

#### Bed (3)

- `sm_prop_bed_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Bed_01.fbx` · 1.52 × 0.92 × 2.67 m → 3×2×5
- `sm_prop_bed_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Bed_02.fbx` · 1.47 × 0.72 × 2.66 m → 3×2×5
- `sm_prop_bed_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Bed_01.fbx` · 3.37 × 0.97 × 1.91 m → 7×2×4

#### CeilingLamp (5)

- `sm_prop_lights_06` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Lights_06.fbx` · 0.85 × 1.14 × 0.85 m → 2×3×2
- `sm_prop_light_04` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Light_04.fbx` · 1.25 × 1.25 × 0.18 m → 3×3×1
- `sm_prop_warehouse_light_01` · polygon_gang_warfare_pack · `SourceFiles/FBX/Props/SM_Prop_Warehouse_Light_01.fbx` · 0.73 × 1.63 × 0.73 m → 2×3×2
- `sm_prop_lights_03` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Lights_03.fbx` · 0.57 × 0.95 × 0.49 m → 2×2×1
- `sm_prop_lights_05` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Lights_05.fbx` · 1.41 × 1.05 × 0.98 m → 3×2×2

#### WallLamp (8)

- `sm_prop_lighting_wall_05` · polygon_shops_pack · `SourceFiles/FBX/SM_Prop_Lighting_Wall_05.fbx` · 0.29 × 0.59 × 0.38 m → 1×2×1
- `sm_prop_light_panel_01` … `sm_prop_light_panel_05` (5 meshes) · scifi_space · `SourceFiles/FBX/SM_Prop_Light_Panel_01.fbx` … `SM_Prop_Light_Panel_05.fbx` · 0.40–0.58 × 0.10–0.14 × 1.11–1.24 m
- `sm_prop_light_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Light_02.fbx` · 0.37 × 1.48 × 0.13 m → 1×3×1
- `sm_prop_warehouse_light_03` · polygon_gang_warfare_pack · `SourceFiles/FBX/Props/SM_Prop_Warehouse_Light_03.fbx` · 0.44 × 0.19 × 0.12 m → 1×1×1

#### FloorLamp (4)

- `sm_prop_lamp_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Lamp_01.fbx` · 0.17 × 0.86 × 0.17 m → 1×2×1
- `sm_prop_lampstanding_01` · polygon_town_pack · `Source_Files/FBX/SM_Prop_LampStanding_01.fbx` · 0.36 × 1.69 × 0.42 m → 1×4×1
- `sm_prop_desklamp_06` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_DeskLamp_06.fbx` · 0.21 × 0.49 × 0.25 m → 1×1×1
- `sm_prop_desklamp_07` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_DeskLamp_07.fbx` · 0.17 × 0.49 × 0.20 m → 1×1×1

#### Chandelier (3)

- `sm_prop_chandelier_01` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Chandelier_01.fbx` · 1.15 × 2.74 × 1.16 m → 3×5×3
- `sm_prop_chandelier_01` · polygon_fantasy_kingdom_pack · `Source_Files/FBX/SM_Prop_Chandelier_01.fbx` · 1.62 × 1.92 × 1.62 m → 3×4×3
- `sm_prop_chandelier_01` · polygon_elven_realm · `SourceFiles/FBX/Props/SM_Prop_Chandelier_01.fbx` · 1.73 × 2.76 × 1.54 m → 4×6×3

#### Painting (10)

- `sm_prop_picture_05` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Picture_05.fbx` · 2.49 × 1.87 × 0.18 m → 5×4×1
- `sm_prop_painting_01` … `sm_prop_paintingframe_01` (6 meshes) · polygon_horror_mansion · `SourceFiles/FBX/SM_Prop_Painting_01.fbx` … `SM_Prop_PaintingFrame_01.fbx` · 0.62–1.05 × 0.86–1.27 × 0.00–0.08 m
- `sm_prop_picture_03` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Picture_03.fbx` · 1.42 × 1.02 × 0.12 m → 3×2×1
- `sm_prop_wall_decor_01` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Wall_Decor_01.fbx` · 2.25 × 2.06 × 0.28 m → 5×4×1
- `sm_prop_wall_decor_02` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Wall_Decor_02.fbx` · 1.31 × 1.20 × 0.21 m → 3×3×1

#### Poster (11)

- `sm_prop_poster_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Poster_01.fbx` · 0.83 × 1.11 × 0.08 m → 2×3×1
- `sm_prop_poster_02` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Poster_02.fbx` · 0.96 × 0.56 × 0.08 m → 2×2×1
- `sm_prop_poster_03` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Poster_03.fbx` · 0.79 × 0.56 × 0.06 m → 2×2×1
- `sm_prop_poster_04` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Poster_04.fbx` · 0.65 × 0.46 × 0.05 m → 2×1×1
- `sm_prop_poster_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Poster_01.fbx` · 0.72 × 1.17 × 0.01 m → 2×3×1
- `sm_prop_poster_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Poster_02.fbx` · 0.72 × 1.17 × 0.05 m → 2×3×1
- `sm_prop_poster_03` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Poster_03.fbx` · 0.72 × 1.17 × 0.03 m → 2×3×1
- `sm_prop_poster_04` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Poster_04.fbx` · 0.72 × 1.17 × 0.09 m → 2×3×1
- `sm_prop_poster_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Poster_01.fbx` · 0.85 × 1.20 × 0.11 m → 2×3×1
- `sm_prop_poster_02` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Poster_02.fbx` · 0.83 × 1.21 × 0.05 m → 2×3×1
- `sm_prop_poster_03` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Poster_03.fbx` · 0.76 × 1.20 × 0.10 m → 2×3×1

#### Rug (34)

- `sm_prop_rug_01` · polygon_apocalypse · `Source_Files/FBX/SM_Prop_Rug_01.fbx` · 1.93 × 0.10 × 2.82 m → 4×1×6
- `sm_prop_rug_01` … `sm_prop_rug_33` (33 meshes) · polygon_military_pack · `SourceFiles/Fbx/SM_Prop_Rug_01.fbx` … `SM_Prop_Rug_33.fbx` · 0.71–3.09 × 0.09–0.14 × 1.53–5.64 m

#### GildedIdol (6)

- `sm_prop_bust_01` · polygon_ancient_egypt · `SourceFiles/FBX/Props/SM_Prop_Bust_01.fbx` · 0.38 × 0.83 × 0.42 m → 1×2×1
- `sm_prop_statue_01` · polygon_ancient_egypt · `SourceFiles/FBX/Props/SM_Prop_Statue_01.fbx` · 0.75 × 1.93 × 0.75 m → 2×4×2
- `sm_prop_trophy_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Trophy_01.fbx` · 0.32 × 0.47 × 0.24 m → 1×1×1
- `sm_prop_trophy_01` · polygon_nightclubs · `SourceFiles/FBX/Props/SM_Prop_Trophy_01.fbx` · 0.44 × 0.52 × 0.31 m → 1×1×1
- `sm_prop_casinosculpture_02` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_CasinoSculpture_02.fbx` · 0.80 × 2.80 × 0.77 m → 2×6×2
- `sm_prop_casinosculpture_04` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_CasinoSculpture_04.fbx` · 0.92 × 2.30 × 0.91 m → 2×5×2

#### PottedPlant (7)

- `sm_prop_plant_vase_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Plant_Vase_01.fbx` · 0.92 × 1.15 × 0.90 m → 2×3×2
- `sm_prop_pot_plants_01` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Pot_Plants_01.fbx` · 1.52 × 1.48 × 1.46 m → 3×3×3
- `sm_prop_pot_plants_03` · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Pot_Plants_03.fbx` · 0.96 × 1.84 × 1.00 m → 2×4×2
- `sm_prop_pot_plant_01` · polygon_elven_realm · `SourceFiles/FBX/Props/SM_Prop_Pot_Plant_01.fbx` · 0.92 × 1.04 × 0.92 m → 2×2×2
- `sm_prop_pot_plant_02` · polygon_elven_realm · `SourceFiles/FBX/Props/SM_Prop_Pot_Plant_02.fbx` · 0.64 × 1.81 × 0.63 m → 2×4×2
- `sm_prop_plant_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Plant_01.fbx` · 0.68 × 1.01 × 0.74 m → 2×2×2
- `sm_prop_plant_04` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Plant_04.fbx` · 0.75 × 1.16 × 0.58 m → 2×3×2

#### Medicine (10)

- `sm_prop_pills_01` … `sm_prop_pills_07` (7 meshes) · polygon_gang_warfare_pack · `SourceFiles/FBX/Props/SM_Prop_Pills_01.fbx` … `SM_Prop_Pills_07.fbx` · 0.10–0.15 × 0.17–0.32 × 0.10–0.15 m
- `sm_prop_pills_01` · polygon_military_pack · `SourceFiles/Fbx/SM_Prop_Pills_01.fbx` · 0.15 × 0.23 × 0.15 m → 1×1×1
- `sm_prop_med_kit_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Med_Kit_02.fbx` · 0.50 × 0.49 × 0.20 m → 1×1×1
- `sm_prop_crate_health_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Crate_health_01.fbx` · 0.52 × 0.40 × 0.32 m → 1×1×1

#### Firearm (5)

- `sm_wep_shotgun_01` · polygon_battle_royale_pack · `Source Files/FBX/SM_Wep_Shotgun_01.fbx` · 0.08 × 0.23 × 1.21 m → 1×1×3
- `sm_wep_laser_gun_01` · polygon_sci_fi_cyber_city · `SourceFiles/FBX/Weapons/SM_Wep_Laser_Gun_01.fbx` · 0.12 × 0.43 × 1.04 m → 1×1×2
- `sm_wep_rifle_01` · scifi_space · `SourceFiles/FBX/SM_Wep_Rifle_01.fbx` · 0.26 × 0.38 × 0.75 m → 1×1×2
- `sm_wep_smg_01` · polygon_sci_fi_worlds_pack · `Sourcefiles/FBX/SM_Wep_SMG_01.fbx` · 0.16 × 0.37 × 0.82 m → 1×1×2
- `sm_wep_rifle_01` · polygon_military_pack · `SourceFiles/Fbx/SM_Wep_Rifle_01.fbx` · 0.05 × 0.20 × 1.44 m → 1×1×3

#### AmmoCrate (4)

- `sm_prop_ammobox_01` · polygon_military_pack · `SourceFiles/Fbx/SM_Prop_AmmoBox_01.fbx` · 0.54 × 0.30 × 0.24 m → 1×1×1
- `sm_prop_ammobox_01` · polygon_battle_royale_pack · `Source Files/FBX/SM_Prop_AmmoBox_01.fbx` · 0.45 × 0.30 × 0.20 m → 1×1×1
- `sm_prop_crate_ammo_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Crate_Ammo_01.fbx` · 0.52 × 0.40 × 0.32 m → 1×1×1
- `sm_prop_crate_ammo_02` · scifi_space · `SourceFiles/FBX/SM_Prop_Crate_Ammo_02.fbx` · 1.33 × 0.50 × 0.56 m → 3×1×2

#### Letters (22)

- `sm_item_envelope_01` · polygon_fantasy_kingdom_pack · `Source_Files/FBX/SM_Item_Envelope_01.fbx` · 0.21 × 0.02 × 0.15 m → 1×1×1
- `sm_prop_alien_letter_01` … `sm_prop_alien_letter_20` (20 meshes) · polygon_sci_fi_worlds_pack · `Sourcefiles/FBX/SM_Prop_Alien_Letter_01.fbx` … `SM_Prop_Alien_Letter_20.fbx` · 0.26–0.27 × 0.04–0.04 × 0.35–0.35 m
- `sm_prop_paper_pile_02` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Paper_Pile_02.fbx` · 0.27 × 0.19 × 0.36 m → 1×1×1

#### Parcel (4)

- `sm_prop_package_01` · polygon_police_station · `SourceFiles/FBX/SM_Prop_Package_01.fbx` · 0.32 × 0.17 × 0.44 m → 1×1×1
- `sm_prop_package_pile_01` · polygon_police_station · `SourceFiles/FBX/SM_Prop_Package_Pile_01.fbx` · 0.69 × 0.33 × 0.56 m → 2×1×2
- `sm_prop_package_pile_02` · polygon_police_station · `SourceFiles/FBX/SM_Prop_Package_Pile_02.fbx` · 1.04 × 0.88 × 1.29 m → 2×2×3
- `sm_prop_cardboard_box_04` · polygon_sci_fi_worlds_pack · `Sourcefiles/FBX/SM_Prop_Cardboard_Box_04.fbx` · 0.19 × 0.28 × 0.19 m → 1×1×1

#### AuthChip (3)

- `sm_prop_keycard_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Keycard_01.fbx` · 0.30 × 0.39 × 0.07 m → 1×1×1
- `sm_prop_keycard_02` · scifi_space · `SourceFiles/FBX/SM_Prop_Keycard_02.fbx` · 0.24 × 0.39 × 0.06 m → 1×1×1
- `sm_prop_keycard_03` · scifi_space · `SourceFiles/FBX/SM_Prop_Keycard_03.fbx` · 0.24 × 0.39 × 0.06 m → 1×1×1

#### SuspiciousCrate (2)

- `sm_prop_crate_01_alt_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Crate_01_Alt_01.fbx` · 1.03 × 0.73 × 0.72 m → 2×2×2
- `sm_prop_crate_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Crate_02.fbx` · 1.19 × 0.52 × 0.67 m → 3×1×2

#### MysteriousCrate (1)

- `sm_prop_crate_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Crate_01.fbx` · 0.73 × 0.61 × 0.67 m → 2×2×2

#### VeryMysteriousCrate (1)

- `sm_prop_specimen_chamber_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Specimen_Chamber_01.fbx` · 0.84 × 1.34 × 0.94 m → 2×3×2

#### Specimen (6)

- `sm_prop_alien_specimen_01` … `sm_prop_specimen_chamber_02` (6 meshes) · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Alien_Specimen_01.fbx` … `SM_Prop_Specimen_Chamber_02.fbx` · 0.22–1.24 × 0.11–0.77 × 0.24–0.87 m

#### Contraband (4)

- `sm_prop_guitarcase_01`, `sm_prop_guitarcase_02` · polygon_gang_warfare_pack · `SourceFiles/FBX/Props/SM_Prop_GuitarCase_0{1,2}.fbx` · 0.29–0.47 × 0.06 × 0.77–1.24 m (lying flat)
- `sm_prop_briefcase_01` · polygon_police_station · `SourceFiles/FBX/SM_Prop_Briefcase_01.fbx` · 0.53 × 0.47 × 0.14 m → 1×1×1
- `sm_prop_briefcase_02` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Briefcase_02.fbx` · 0.55 × 0.47 × 0.13 m → 1×1×1

#### Fluff (1)

- `sm_prop_plushie_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Plushie_01.fbx` · 0.83 × 0.34 × 0.78 m → 2×1×2

#### CasinoChip (2)

- `sm_item_casino_chip_pile_02` · polygon_casino · `SourceFiles/FBX/Items/SM_Item_Casino_Chip_Pile_02.fbx` · 0.12 × 0.16 × 0.12 m → 1×1×1
- `sm_item_casino_chip_pile_01` · polygon_casino · `SourceFiles/FBX/Items/SM_Item_Casino_Chip_Pile_01.fbx` · 0.11 × 0.09 × 0.11 m → 1×1×1

#### SlotMachine (5)

- `sm_prop_slot_machine_01` … `sm_prop_arcade_machine_01` (5 meshes) · polygon_casino · `SourceFiles/FBX/Props/SM_Prop_Slot_Machine_01.fbx` … `SM_Prop_Arcade_Machine_01.fbx` · 0.52–1.09 × 0.70–3.79 × 0.47–1.27 m

#### TrashBag (14)

- `sm_prop_trashbag_01` … `sm_prop_trashbag_09` (9 meshes) · polygon_apocalypse · `Source_Files/FBX/SM_Prop_TrashBag_01.fbx` … `SM_Prop_TrashBag_09.fbx` · 0.66–0.88 × 0.38–0.77 × 0.67–1.15 m
- `sm_prop_trashbag_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_TrashBag_01.fbx` · 0.67 × 0.72 × 0.67 m → 2×2×2
- `sm_prop_trashbag_02` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_TrashBag_02.fbx` · 0.76 × 0.77 × 0.68 m → 2×2×2
- `sm_prop_trashbag_01` · polygon_sci_fi_city_pack · `Source_Files/FBX/SM_Prop_TrashBag_01.fbx` · 0.61 × 0.90 × 0.83 m → 2×2×2
- `sm_prop_trashbag_02` · polygon_sci_fi_city_pack · `Source_Files/FBX/SM_Prop_TrashBag_02.fbx` · 0.79 × 0.98 × 0.81 m → 2×2×2
- `sm_prop_trashbag_03` · polygon_sci_fi_city_pack · `Source_Files/FBX/SM_Prop_TrashBag_03.fbx` · 0.71 × 0.77 × 0.85 m → 2×2×2

#### RuinedArmchair (4)

- `sm_prop_chair_soft_damaged_01` · polygon_apocalypse · `Source_Files/FBX/SM_Prop_Chair_Soft_Damaged_01.fbx` · 0.95 × 1.23 × 1.01 m → 2×3×2
- `sm_prop_couch_02` · polygon_apocalypse · `Source_Files/FBX/SM_Prop_Couch_02.fbx` · 0.90 × 1.15 × 1.01 m → 2×3×2
- `sm_prop_chair_broken_01` · polygon_dungeon_realms · `SourceFiles/FBX/SM_Prop_Chair_Broken_01.fbx` · 0.75 × 0.87 × 0.85 m → 2×2×2
- `sm_prop_rubbish_03` · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_Rubbish_03.fbx` · 0.52 × 1.21 × 0.56 m → 1×3×2

#### OldMattress (5)

- `sm_prop_bedmatress_01` · polygon_apocalypse · `Source_Files/FBX/SM_Prop_BedMatress_01.fbx` · 1.90 × 0.20 × 0.95 m → 4×1×2
- `sm_prop_bedmatress_02` · polygon_apocalypse · `Source_Files/FBX/SM_Prop_BedMatress_02.fbx` · 2.19 × 0.10 × 0.78 m → 4×1×2
- `sm_prop_mattress_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Mattress_01.fbx` · 1.16 × 0.23 × 2.31 m → 3×1×5
- `sm_prop_mattress_03` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Mattress_03.fbx` · 1.21 × 0.47 × 1.50 m → 3×1×3
- `sm_prop_sleeping_bag_01` · polygon_apocalypse · `Source_Files/FBX/SM_Prop_Sleeping_Bag_01.fbx` · 2.01 × 0.21 × 0.82 m → 4×1×2

#### EmptyBoxes (8)

- `sm_prop_cardboardbox_01` … `sm_prop_cardboardbox_05` (5 meshes) · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_CardboardBox_01.fbx` … `SM_Prop_CardboardBox_05.fbx` · 0.50–1.08 × 0.35–0.48 × 0.50–0.73 m
- `sm_prop_cardboard_box_01` · polygon_sci_fi_cyber_city · `SourceFiles/FBX/Props/SM_Prop_Cardboard_Box_01.fbx` · 0.47 × 0.32 × 0.72 m → 1×1×2
- `sm_prop_cardboard_box_03` · polygon_sci_fi_cyber_city · `SourceFiles/FBX/Props/SM_Prop_Cardboard_Box_03.fbx` · 0.80 × 0.52 × 0.60 m → 2×1×2
- `sm_prop_cardboard_junk_01` · polygon_police_station · `SourceFiles/FBX/SM_Prop_Cardboard_Junk_01.fbx` · 1.24 × 0.06 × 0.97 m → 3×1×2

#### CablePile (5)

- `sm_prop_cable_pile_07` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Cable_Pile_07.fbx` · 1.04 × 0.10 × 1.58 m → 2×1×3
- `sm_prop_cable_pile_08` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Cable_Pile_08.fbx` · 1.63 × 0.18 × 1.60 m → 3×1×3
- `sm_prop_cable_pile_09` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Cable_Pile_09.fbx` · 1.36 × 0.35 × 2.04 m → 3×1×4
- `sm_prop_wirespool_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Wirespool_01.fbx` · 1.56 × 1.02 × 1.56 m → 3×2×3
- `sm_prop_hose_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Hose_01.fbx` · 1.39 × 0.29 × 1.40 m → 3×1×3

#### BrokenPanel (6)

- `sm_prop_detail_panel_broken_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Detail_Panel_Broken_01.fbx` · 1.00 × 0.33 × 1.00 m → 2×1×2
- `sm_prop_detail_pipe_broken_01` · scifi_space · `SourceFiles/FBX/SM_Prop_Detail_Pipe_Broken_01.fbx` · 0.39 × 0.34 × 1.45 m → 1×1×3
- `sm_prop_pipe_damaged_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Pipe_Damaged_01.fbx` · 0.42 × 0.34 × 0.95 m → 1×1×2
- `sm_prop_pipe_damaged_02` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Pipe_Damaged_02.fbx` · 0.63 × 0.80 × 1.16 m → 2×2×3
- `sm_prop_vent_03` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Vent_03.fbx` · 1.45 × 0.24 × 1.45 m → 3×1×3
- `sm_prop_floor_panel_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Floor_Panel_01.fbx` · 1.42 × 0.04 × 1.42 m → 3×1×3

#### EWaste (5)

- `sm_prop_monitor_crt_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Monitor_Crt_01.fbx` · 0.51 × 0.53 × 0.55 m → 1×1×1
- `sm_prop_printer_01` · polygon_office_pack · `SourceFiles/FBX/SM_Prop_Printer_01.fbx` · 1.10 × 0.27 × 0.32 m → 3×1×1
- `sm_prop_keyboard_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Keyboard_01.fbx` · 0.64 × 0.11 × 0.32 m → 2×1×1
- `sm_prop_radio_03` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Radio_03.fbx` · 0.62 × 0.19 × 0.49 m → 2×1×1
- `sm_prop_communicator_01` · scifi_horror · `SourceFiles/SciFiHorror/FBX/Props/SM_Prop_Communicator_01.fbx` · 0.25 × 0.14 × 0.86 m → 1×1×2

#### ScrapWood (5)

- `sm_prop_pallet_01` · polygon_construction_pack · `SourceFiles/FBX/SM_Prop_Pallet_01.fbx` · 1.44 × 0.23 × 1.42 m → 3×1×3
- `sm_prop_rubbish_02` · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_Rubbish_02.fbx` · 0.46 × 0.09 × 1.04 m → 1×1×2
- `sm_prop_rubbish_06` · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_Rubbish_06.fbx` · 0.68 × 0.62 × 0.18 m → 2×2×1
- `sm_prop_rubbish_07` · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_Rubbish_07.fbx` · 0.17 × 1.64 × 0.04 m → 1×3×1
- `sm_prop_rubbish_pile_04` · polygon_farm_pack · `SourceFiles/FBX/SM_Prop_Rubbish_Pile_04.fbx` · 2.26 × 0.97 × 2.16 m → 5×2×4
