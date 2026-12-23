# What this is built on

**Documented** means a source says it. **Judgement** means I decided it and it could be wrong. VRChat facts were read on 2026-12-22 from the [creator-docs source](https://github.com/vrchat-community/creator-docs) at commit `6540022`.

## Carrying things together

- **Documented.** In a lab study of pairs moving large objects, neither way of combining two people's movements won overall, and coordination was poor with both. In a tight C-shaped space, having a partner made the task take half to two-thirds longer ([Ruddle, Savage and Jones 2002](https://eprints.whiterose.ac.uk/4965/1)).
- **Documented.** Making people keep a hand within a tolerance of a carried object was two to three times slower than fixing the hand to it, and letting the arms stretch helped around obstacles ([Ruddle et al. 2003](https://eprints.whiterose.ac.uk/1422/1/ruddle.r.a1.pdf)). The partner in that study was simulated.
- **Judgement, following from those.** The piece hangs at the average of the two hands, stretches to twice its length before slipping, and only slips after 0.6 seconds. Either person can place it.
- **Documented.** *Moving Out* has objects that [need two people](https://en.wikipedia.org/wiki/Moving_Out_(video_game)), and its assist mode [makes heavy items lighter](https://gamesradar.com/moving-out-developer-talks-accessibility-we-want-everyone-to-be-able-to-finish-it-and-everyone-to-be-able-to-play) without taking rewards away.
- **Judgement.** Dragging alone is allowed and costs value, instead of being refused.

## Not playing solitaire side by side

- **Documented.** In controlled studies, giving co-op players different roles and information felt more socially engaging than giving them the same ones, and tightening the dependence between them raised connectedness further ([Harris 2019](https://uwspace.uwaterloo.ca/items/3aa63daa-5ba1-4ed7-ba64-813857472cbb), [Harris and Hancock](https://uwaterloo.ca/touchlab/references/asymmetry-and-beyond-improving-social-connectedness)).
- **Documented.** Lessons drawn from co-op board games include some tension between personal and shared gain, acting without asking permission, and tracing the outcome to your own choice. A stated pitfall is one player deciding for everybody ([summary of Zagal, Rick and Hsi](https://grdphil.blogspot.com/2010/11/review-collaborative-games-lessons.html); I read the summary, not the paper).
- **Judgement.** Three dependencies follow: the scope is far from the rack, long pieces need two people, and one pile of goods pays for four different prizes.

## Barter

- **Documented.** Trade needs people to [value the same thing differently](https://ludism.org/gamedesign/DisparityOfValuation). An [analysis of *Bohnanza*](https://www.gamesprecipice.com/bohnanza/) credits limited space, being forced to act, and few rules about what a deal may contain.
- **Judgement.** The trader's tastes reshuffle every haul. The rack holds half of what's on offer. Any mix of goods is a legal offer.
- **From Space Trucking's own history.** The 3D version deleted its counter, dial and patience meter, turned stations into rooms you carry goods into, and settled on carrying as the only gesture (`docs/ROOMS.md` and `docs/BAY.md` there). This slice keeps all of that. The balance replaces the dial.

## Reach and room

- **Documented.** US building code puts unobstructed reach for a wheelchair user at [15 to 48 inches](https://corada.com/documents/guide-to-the-ada-standards/forward-approach-and-reach) and a turning circle at [60 inches](https://www.access-board.gov/aba/guides/chapter-3-clear-floor-or-ground-space-and-turning-space).
- **Judgement.** I used those as a stand-in for a seated VR player. Every hand height and aisle is tested against them in `ShipLayoutTests`.

## VRChat's limits

All documented.

| Fact | Source | What it means here |
| --- | --- | --- |
| Scripts can send about 11 KB/s in total. Manual sync allows about 280 KB per send and continuous about 200 bytes | [Network details](https://creators.vrchat.com/worlds/udon/networking/network-details) | A haul is 448 bytes, sent only when something changes |
| A synced array left uninitialised stops its behaviour from syncing | same | `_state` starts as an empty array |
| Late joiners receive synced variables but not past events | [Late joiners](https://creators.vrchat.com/worlds/udon/networking/late-joiners) | Everything that matters is in the synced array |
| Only an object's owner can change its synced variables, and a new owner is assigned when one leaves | [Ownership](https://creators.vrchat.com/worlds/udon/networking/ownership) | One owner decides, the rest ask, and any client can inherit |
| Network events can carry parameters, at 5 a second by default and 100 at most | [Events](https://creators.vrchat.com/worlds/udon/networking/events/) | Grabs and drops are allowed 20 a second |
| A pickup's movement needs VRC Object Sync to be seen by others | [VRC Pickup](https://creators.vrchat.com/worlds/components/vrc_pickup) | Every grip has one |
| UdonSharp has no generic collections, interfaces or method overloads, and runs 200 to 1000 times slower than C# | [UdonSharp](https://creators.vrchat.com/worlds/udon/udonsharp/), [performance](https://creators.vrchat.com/worlds/udon/udonsharp/performance-tips) | Rules are static methods over one `int[]` and run only on changes |
| ClientSim simulates only the local player | [ClientSim](https://creators.vrchat.com/worlds/clientsim/) | Two-person carrying needs Build & Test, or the practice partner |

UdonSharp's docs and its [migration notes](https://creators.vrchat.com/worlds/udon/udonsharp/migration) disagree in places about what is supported, so I also checked the rules against the [compiler's source](https://github.com/vrchat-community/UdonSharp) (1.1.9; the SDK may ship a newer one). It rejects static fields, local functions, exceptions and object initialisers.

**Older bug reports worth knowing.** Taking a synced pickup straight from someone's hand used to make it [trail behind the new holder](https://feedback.vrchat.com/udon/p/vrcobjectsynced-objects-can-become-lagged-when-transferred) (marked fixed in 2022), so hand-to-hand passing is off here: set it down first. Teleporting while holding something was reported to [break the grip](https://feedback.vrchat.com/udon/p/pickups-break-on-teleport) (2020, no status shown). This slice only teleports people left behind at launch, and they could be holding something.
