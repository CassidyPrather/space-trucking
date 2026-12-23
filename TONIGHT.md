# Tonight: first run in Unity

For whoever is at the Windows machine. Nothing here has been compiled against Unity or the VRChat SDK yet, so expect the first compile to need a fix or two. The rules underneath are tested, so when something looks wrong, suspect the glue in `Runtime/*.cs` first.

**Needed:** Unity 2022.3.22f1 with an activated licence, ALCOM (or VCC), and git. For step 6 only: VRChat installed, and Cassidy signed in to the SDK's Control Panel. **Do not upload the world.**

## 1. Get the project

```bash
git clone -b space-trucking-slice space-trucking-vrc.bundle C:/dev/space-trucking-vrc
```

Keep the path short: Unity trips over long Windows paths.

## 2. Swap the SDK, before opening Unity

The template is set up for avatars, and the two SDKs refuse to share a project. In ALCOM, add the folder as an existing project, open **Manage**, then in this order:

1. Remove **Modular Avatar** (and NDMF, if it stays behind).
2. Remove **VRChat SDK - Avatars**.
3. Install **VRChat SDK - Worlds**, 3.10.6 or the newest 3.10.x. If Base is offered at a different version, take the matching one.

lilToon can stay. Commit the changed `Packages/vpm-manifest.json`.

## 3. Open it and build the scene

1. Open the project from ALCOM. The first import takes a while. Decline any offer to move to Unity 6.
2. If Unity offers Safe Mode, there are C# errors. Go to the table below.
3. Run **Tools > Space Trucking > Build grey-box scene**. It creates the UdonSharp assets, compiles them, builds `Assets/SpaceTrucking/SpaceTrucking.unity` and checks every reference.

**It worked if** the Console's last line is `[Space Trucking] Grey box built`, with no red. Yellow lines saying `has no X; left as it was` name an SDK field I guessed wrong. Note them and carry on.

Unattended, the same thing is:

```bash
Unity.exe -batchmode -projectPath C:/dev/space-trucking-vrc -executeMethod Wirenook.SpaceTrucking.Editor.GreyBoxBuilder.BuildFromCommandLine -quit -logFile build.log
```

Then commit what Unity made: the `.asset` files beside the scripts, `Assets/SpaceTrucking/`, `Assets/SerializedUdonPrograms/` if it appears, and every new `.meta`. `scripts/check-meta.sh` says if you missed one.

## 4. Run the tests

**Window > General > Test Runner > EditMode > Run All.** All 51 should pass. They passed on .NET 10, so a failure here means Unity's runtime disagrees, which matters.

## 5. Play it alone (Press Play, about 15 minutes)

Left click takes, right click drops, click presses. On a desktop, things land where you look, so look at the shelf.

First turn on **Tools > Space Trucking > Practice partner** (outside Play mode), which holds the other end of long pieces for you. Turn it off again to feel dragging. To see jolts sooner, set `flightSeconds` to 30 on the `Haul` object.

- [ ] You start in the cabin and only one room shows behind the bay door.
- [ ] The eye over the scope stops waving once you have looked in.
- [ ] The scope shows six goods at different heights and at least one lying down.
- [ ] The lever can't be pressed yet.
- [ ] Take a crate from the quay. An outline follows your gaze to a cell; squares and crosses appear on the rack. It snaps in when you drop it.
- [ ] **You can reach the floor row on a desktop.** I'm least sure of this one.
- [ ] A gas bottle on the top row leaves a cross on its cell.
- [ ] A girder carried with the practice partner arrives without gashes. Dragged alone, its loose end follows along the floor and it arrives gashed.
- [ ] Lever: five bulbs light, the door shuts, stars go past. Pulling again during the count stops it.
- [ ] Each jolt thuds, swings the lamp and drops one piece in the aisle.
- [ ] At the trader, pressing a prize puts it on the plate. The balance starts down on the prize's side and comes level as you add goods.
- [ ] The bell gets an outline when the offer is fair, and ringing it empties the pallets.
- [ ] The lever stays stiff until you take the prize. It fits only the gap in its own shape.
- [ ] Two more pulls start a new haul with the scope rearranged.

## 6. Two people (Build & Test)

This is the part that answers the question. **VRChat SDK > Show Control Panel > Builder**, set **Number of Clients** to 2, tick **Force Non-VR** and press **Build & Test**.

- [ ] A crate moved in one window moves in the other.
- [ ] Both grab one crate at once: within about three seconds only one has it.
- [ ] Each takes an end of a girder and walks. It stays between them, and either can place it.
- [ ] Close the first window while the second is carrying something. The second keeps it, and the haul goes on.
- [ ] Launch while one stands on the quay. They are brought aboard.

Then one headset and one desktop, or two headsets. Questions for Cassidy:

1. Does carrying a girder with somebody feel like carrying, or like dragging a cursor?
2. Could you tell the other person what the trader wants without words?
3. **Again, or no?**

## What is likely to break

| You see | Probably | Try |
| --- | --- | --- |
| `does not belong to a U# assembly` | UdonSharp cached its assembly list before the asset existed | Restart Unity and run the menu command again |
| `... is not exposed to Udon` in `CargoGrip.Start` | `AutoHold` can't be set at run time | Delete that line and add `Put(pickup, VRC.SDKBase.VRC_Pickup.AutoHoldMode.Yes, "AutoHold");` in the builder's `Grip` |
| `is not exposed` elsewhere | A Unity call Udon doesn't have | Check it in **VRChat SDK > Udon Sharp > Class Exposure Tree** |
| No overload of `SendCustomNetworkEvent` takes those arguments | SDK older than 3.8.1 | Update the Worlds SDK |
| `Could not run the SDK's SetupEditorLayers`, or crates shove you | Layers weren't set up | Let the Control Panel set up layers |
| Crates can't be highlighted at all | Pickups may not accept trigger colliders | Set `touch.isTrigger = false` in `Grip` and rebuild |
| Only the floor row can't be reached | The rack's planks block the look ray | Make the two rack `Plank` boxes non-solid in `BuildRack` |
| A crate slides back or jitters after you drop it | Object Sync is fighting the snap | Give `CargoGrip` its `VRCObjectSync` and call `FlagDiscontinuity()` just after it moves in `_Rest` |
| A girder's loose end stutters for the person **not** dragging it | It is synced a few times a second | Expected. Judge whether it matters |
| A hand still holds something after being brought aboard | An old VRChat bug with teleporting | Drop and retake. If it's common, drop held things first in `_ComeAboard` |
| Everything is magenta | The Standard shader wasn't found | Reimport `Assets/SpaceTrucking/Materials` |
| Works in Play mode, does nothing in VRChat | A behaviour crashed | Right Shift + backtick + 3 shows the log |

Change `GreyBoxBuilder.cs` and rebuild rather than moving things in the scene: the next build overwrites it.

## Later, not tonight

Uploading needs an [AI usage answer](https://creators.vrchat.com/worlds/ai-usage-disclosure) in the SDK. These scripts were written with AI, so **AI Code** applies.
