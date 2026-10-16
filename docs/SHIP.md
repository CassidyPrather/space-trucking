# The ship: one hull, built on purpose

This file supersedes [ROOMS.md](ROOMS.md)'s graph of rooms, its lattice,
its ports, and its spawn walk. What ROOMS.md decided about the barter
(the six beats, the tile classes, the staging law, the gangway law) still
stands; what it decided about *architecture* does not.

## The decision

The owner, after living with the modular cabin:

> Modular, tiling player modules allow a seamless drop-in and drop-out
> experience, but that leads to something that's just less social, more
> concurrent solitaire. Work hard on designing a good ship that isn't
> tiling or otherwise modular, and that everyone co-exists in as peers with
> no particular ownership. The save-file owner is whoever starts the
> instance, and the instance lives and dies with them.

So:

- **One ship, authored.** Not a graph that grows. Its rooms, its decks,
  its stairs and its clutter are designed, by hand, the way a level is.
- **No major modules, no crew modules, no attach interface.** The
  `InputFrame::attach` field, `Rooms::spawn`, ports, mates, the lattice,
  `PAD`, the passage tubes, the escape-hatch guarantee: all gone. They
  are revisited, if ever, after the core loop is refined.
- **No portable windows and no portable instruments.** The chart tank,
  the launch lever, the ETA gauge, the destination preview, and the three
  window kinds stop being cargo. The helm is a place on the ship; the
  windows are holes in its hull. Lamps, rugs, paint, paintings and
  furniture stay cargo — furniture doubling as cosmetics is the game.
- **The burner stays.** Burn flammable things to go faster, even though
  nothing forces it: the hull is big and starts full of rubbish.
- **The ship starts full of rubbish.** Every room of a new run is
  littered with junk cargo — trash bags, broken furniture, dead
  components — rolled from the seed.

## What a space is

A **space** is somewhere cargo can be: the ship, or a place docked to it.
There are exactly three slots, and the slot is the [`RoomId`]:

| Id | Slot | Holds |
| --- | --- | --- |
| 0 | `SHIP` | the ship, always |
| 1 | `PORT` | the point of interest you are docked at, when docked |
| 2 | `STARBOARD` | the event alongside (derelict, casino, pump), when one is |

Regular POIs dock at the **port airlock**; event encounters at the
**starboard airlock**. Each airlock is a fixed place on the ship, so a
docked space has no pose to compute: it is authored with its own mouth at
its origin, and the presentation stands it at the airlock it docks to.

An airlock with something at it **stands open**: the presentation hides
the airlock's door leaf while its slot holds a space, so the door you
walk through is a door you can see through (`look::open_airlocks`).

One host docks and **brings no space**: the comet (`Host::net` is `None`).
Docking there harvests ice straight into the hold and attaches nothing,
so no slot is filled and the sim has nothing to walk into. The
presentation still stands the comet's look at the port mouth as
**scenery** (`room::scenery`: its frame and its props, no charts), so the
open port airlock looks out on a cut ice face a few metres off rather
than on nothing. Scenery has no floor past the sill, no tiles and no
fixtures; it is seen, never entered.

A space is described by a **`Net`** (`src/sim/room.rs`) — static data,
the same shape for the ship and every host:

- **Charts.** Every surface cargo can stand on, hang from, or be laid
  into is one axis-aligned rectangle of whole cells (`BAY_CELL`,
  0.55 m), with a **plane** (floor, wall, or ceiling), a **3D frame**
  (where its corner is and which way its two axes run, in fine units of
  the space's own frame), and a **reach** (how much clear air stands in
  front of it, which caps a lifted body). A floor that is not a
  rectangle is several floor charts. A mezzanine is a floor chart two
  metres up. A wall with a door in it is two wall charts either side of
  the door. Nothing assumes a box.
- **Paint.** Each chart's base tile class, with rect overrides: the
  furnace hopper is `Consume`, a station's shelf `Stock`, its counter
  `Offer`, a fixture's footprint `Fixture`, and the deck under the
  look's furniture `Fixture` too (its **footing**, derived from the
  props by the cabin and written to `src/sim/hosts/footing.rs`; see
  docs/HOSTS.md). One declaration that the rules and the paint both
  read, exactly as before.
- **Fixtures.** Click-functional hardware set into a chart: a cell rect
  and a **verb**. See *Interactive hardware* below.
- **Walks.** Where a body may stand that is not a chart: the treads of a
  stair, the sill of a doorway, the deck under the helm. The sim ignores
  them; the presentation unions them with the floor charts to get where
  the camera may walk, and walls that off from the ship's own bolted-down
  furniture (the boiler, the flight desk and chair, the bunks and
  lockers: `crate::ship::solids`), so a body walks round them.

The **sheet**: cargo positions are still fine units on a 2D net, because
everything the arbiter does — footprints, turns, lift, volatile spacing —
is 2D and integer and already right. The net is no longer a cross of six
charts; it is the space's charts **packed** onto one sheet, each in its
own rectangle with a gutter around it, so no footprint can ever straddle
two. Packing is automatic and deterministic; nobody authors sheet
positions, and the save stores sheet coordinates of a net that is a pure
function of the code.

Rules that used to lean on the cross's adjacency (a cryo crate touching
the hull, the wall a wardrobe shadows, a lamp lighting the floor beside
its wall) now read either the chart itself (hull = the floor chart's own
edges) or the charts' 3D frames (light reaches across charts by real
distance in the space).

## Interactive hardware

A fixture is `(chart, cell rect, verb)`. Its cells paint `Fixture` and
refuse cargo; a press on any of them runs the verb. The verbs:

| Verb | What a press does | Where |
| --- | --- | --- |
| `Handshake` | strikes the deal / claims the salvage / spins the wager / tops up | every host that trades, once |
| `Toggle(n)` | flips bit `n` of the space's switch word; `Cue::Switch` | anywhere — station flavour, ship lights, hatches |
| `Press(n)` | momentary: `Cue::Press`, no state | bells, buzzers, a vending machine's thunk |
| `Latch` | the free way out: parts the docked space (`InputFrame::detach`) | each airlock |

The helm's chart and launch lever stay on the logical rects they have
always had (`layout::MAP_PANEL`, `layout::LAUNCH_LEVER`); the
presentation binds them to the helm console instead of to a cargo piece.

A **switch word** is per-space state, saved, reset when the space docks.
It carries no economy: a toggle is a thing a crew can do together and
see each other do, which is the point. A host that wants a toggle to
*mean* something argues for the sim change in its own commit.

A POI's minimum is **three interactive things**, and the handshake, its
shelf (marking), and its offer area already count. Toggles and presses
are where a station gets to be itself.

## The host contract

A host is a place a space can be: the twelve POIs, and the three event
places. Its identity is a `Host` (moved from the cabin to the sim: the
sim must know which net is docked). Its behaviour is its `Role` —
`Trade`, `Wreck`, `Parlor`, `Pump` — which replaces `RoomKind` in every
rule that dispatched on it. Each host owns exactly three files:

- `src/sim/hosts/<host>.rs` — its `Net`: charts, paint, fixtures, walks.
- `crates/cabin/src/poi/<host>.rs` — its look: props placed by asset id
  (see ART_PIPELINE.md, *Props*), lights, exterior, how each fixture
  looks and moves.
- `art/manifest.d/<host>.toml` — the meshes it adopted.

The laws a host keeps (tested in `src/sim/hosts/mod.rs` over every
host):

1. **The mouth.** The space's origin is its airlock mouth, on its floor,
   and it extends toward −Z (away from the ship, which lies at +Z). A
   floor chart touches the mouth so the crew can walk in.
2. **Trade hosts trade.** A `Trade` host declares at least two `Stock`
   cells and at least two `Offer` cells reachable from the mouth, and
   exactly one `Handshake`. Event roles keep their own beats (a wreck
   has `Stock` and a handshake, a parlor `Offer` and a handshake, a pump
   a handshake).
3. **Three or more interactive things**, counting the above.
4. **Charts are honest.** Whole cells; a chart's sheet never overlaps
   another's; a fixture lies inside its chart; nothing is authored past
   the sheet's 255-cell bound.

Everything else — size, shape, how many floors, how much stuff — is the
host's to decide, and bigger and stranger is welcome.

## The ship

The ship's net is `src/sim/hosts/ship.rs`; its look is
`crates/cabin/src/ship.rs`. Its brief: a junky long-haul freighter,
cramped but not square, at most two decks with the verticality *inside*
one volume (a mezzanine over the hold, a catwalk, a ladder well) rather
than stacked boxes. The helm forward, the furnace aft, an airlock on
each flank, and every room born full of rubbish.

**The helm is a seat.** The pilot's chair stands in the nose square to
the flight desk, and the instruments are on that desk: the chart's CRT
on its front lip, the launch lever on its starboard wing at the right
hand, the destination preview and the ETA gauge standing on its top
either side of the chart, the octagon windows beyond. Each focus pose
is fitted from where a body in the chair has its eyes
(`helm::seated_eye`) — the chart's *is* the seated eye, the lever's a
lean toward it — and `rig::pose_is_aboard` refuses any pose that is not
over walkable deck at a seated-to-standing eye height, so a camera can
never again park hovering over a table. The bridge deck between the
chair and the rail over the well is open floor: the room you walk up
to the helm through.

**The windows are wall modules.** The fabric tiler picks, per 2.5 m
module, plate or glass (`glazing` in `crates/cabin/src/ship.rs`), so the
whitebox and the hull keep one outline and a window is never a part bolted
on. The glass, by where a crew would want it:

| Where | Piece | Looks |
| --- | --- | --- |
| Bridge, nose and wing fronts | octagon (`sm_bld_wall_window_02`) | ahead |
| Hold's fore bulkhead, under the bridge | two wide panes (`sm_bld_wall_window_01`) | ahead, down the well |
| Port mezzanine, its whole length | three wide panes | out over the port airlock, at the station docked there |
| Starboard mezzanine, either side of the stair head | two wide panes | to starboard, at the event alongside |
| Aft loft, over each bunk | two wide panes | astern, over the furnace roof |
| Furnace room's aft wall | two wide panes, the boiler black against them | astern |
| Port airlock's vestibule; both ends of each aisle; each side of the furnace | portholes (`sm_bld_base_wall_window_01`) | out of their own side |

Each opening is a sky pane (`look::Window`, rendered by
`crate::viewport`), and the outside of the hull shows each one lit, where
it really is.

## Save and tape

The save loses its `rooms` block and gains `dock <slot> <host>` lines;
pieces keep `hold room x y turn lift` / `laid room x y turn` with the new
sheets' coordinates. Magic bumps. The tape loses the attach field. There
is no migration: an old save starts a new run.
