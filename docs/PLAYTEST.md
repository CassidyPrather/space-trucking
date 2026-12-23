# Playtest

## What works

On December 23, 2026, in Unity 2022.3.22f1 with Worlds SDK 3.10.7:

- Everything compiles, and the scene builds from one menu command. The SDK's Builder tab shows no alerts.
- All 51 rules tests pass in Unity's own runtime.
- With all the art in, a script plays whole hauls in ClientSim as a desktop player, once alone and once with the practice partner: load, launch, three jolts, up to three trades, prizes on their shelves, cast off, new haul. It uses ClientSim's own look rays and hands.
- The busiest view has about 270,000 triangles in 520 pieces, before batching. The frame rate has not been measured.

## What nobody knows yet

- Two real players. ClientSim has only one.
- VR. Every check so far played as a desktop user.
- Whether hauling feels good, and whether you would do it again.
- What it sounds like. The sounds were checked by measuring them, and nobody has listened.
- Quest. The art is made for PC.

## Checking it again

After changing anything, use **Tools > Space Trucking**:

- **Rebuild, then check (alone)** or **(with partner)** rebuilds the scene and plays a haul. It takes about three minutes. The result and pictures land in `Temp/playcheck/`; the last line of `log.txt` should say `0 failed, 0 errors logged`.
- **Check the rules** runs the 51 tests and writes `Temp/rulecheck.txt`.

To play it yourself, open `Assets/SpaceTrucking/SpaceTrucking.unity` and press Play. Left click takes, right click drops, click presses. **Practice partner** in the same menu takes the other end of long pieces.

## Two people (Build & Test)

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

## What may still break

| You see | Probably | Try |
| --- | --- | --- |
| `does not belong to a U# assembly` | UdonSharp cached its assembly list before the asset existed | Restart Unity and run the menu command again |
| `is not exposed` | A Unity call Udon doesn't have | Check it in **VRChat SDK > Udon Sharp > Class Exposure Tree** |
| `Could not run the SDK's SetupEditorLayers`, or crates shove you | Layers weren't set up | Let the Control Panel set up layers |
| A crate slides back or jitters after you drop it | Object Sync is fighting the snap | Give `CargoGrip` its `VRCObjectSync` and call `FlagDiscontinuity()` just after it moves in `_Rest` |
| A crate flashes back to an old place as somebody takes it | [A known SDK bug](https://feedback.vrchat.com/udon/p/temporary-position-rollback-of-objects-with-vrcobjectsync-and-vrcpickup) when ownership changes | Ignore it. If it makes girders slip, raise `SLIPS_AFTER` in `LongBody` to 1.5 |
| One window shows a crate frozen while the other carries it, and it stays that way | [Ownership can disagree between clients](https://feedback.vrchat.com/udon/p/network-ownership-desyncs), mostly at low lag, as in Build & Test | Have the other player take it. If the haul itself disagrees, close and rejoin the second window. If it's common, override `OnOwnershipRequest` to return `true` in `CargoGrip` and `HaulGame`; that is reported to help only partly |
| On Vive wands, things drop by themselves | [A known bug](https://feedback.vrchat.com/bug-reports/p/new-pickups-broken-for-vive-wands) in every Auto Hold mode but the old "Sometimes" | In `CargoGrip.Start`, set `VRC_Pickup.AutoHoldMode.Sometimes` for everyone, and choose Version 1.0 on the pickups |
| A girder's loose end stutters for the person **not** dragging it | It is synced a few times a second | Expected. Judge whether it matters |
| A hand still holds something after being brought aboard | An old VRChat bug with teleporting | Drop and retake. If it's common, drop held things first in `_ComeAboard` |
| Something is magenta | A shader in `Art/Shaders` did not compile | The Console names the line |
| A room is flat and evenly lit | Its light picture is missing or an old one | Run `art/build.py` for that room, and rebuild |
| Works in Play mode, does nothing in VRChat | A behaviour crashed | Right Shift + backtick + 3 shows the log |

Change `WorldBuilder.cs` (or `art/`) and rebuild rather than moving things in the scene: the next build overwrites it.

## Before uploading

Uploading needs an [AI usage answer](https://creators.vrchat.com/worlds/ai-usage-disclosure) in the SDK. The scripts, and the code that makes the models, textures and sounds, were written with AI, so **AI Code** and **AI Assets** both apply.
