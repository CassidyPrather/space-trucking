# The first slice

**What it has to prove:** that hauling and bartering work in VR. It does not try to prove that hanging out in the cabin feels good, so there are no seats, music or art.

**What it copies, exactly:** from *Moving Out*, the heavy thing that needs a person at each end. From *Keep Talking and Nobody Explodes*, that the person who can see the answer isn't the person whose hands are busy. From a market stall, a balance: when it's level, the price is fair.

## One haul

Meant to take one to four people about ten minutes (simulated crews take four to six, and I'm guessing real ones take twice that), with the flight shortened to 90 seconds (`flightSeconds` on the `Haul` object; the real game wants 300 to 1800).

1. **Load.** Twelve goods wait on the quay, two each of six kinds. They need sixteen cells and the rack has eight. A scope at the front of the cabin shows how much this trader wants each kind: loved goods stand high, and the unwanted one lies on its side.
2. **Fly.** Three jolts and a rough landing, marked on a wire so everyone can see them coming. Each jolt hurts whatever is riding badly, then shakes one piece onto the deck. Put it back before the next one. Otherwise nothing happens and people talk.
3. **Barter.** Pick a prize and carry goods onto the pallets until the balance is level. Ring the bell and the trader keeps everything on the pallets, so overpaying is lost.
4. **Shelve.** Four prizes, four gaps in the cabin wall cut to their shapes. What's on the wall is the result. There is no score.

| Kind | Rides safely | Hands |
| --- | --- | --- |
| Rations | anywhere | one |
| Gas bottle | on the floor row | one |
| Cryo core | in the one cold column | one |
| Seedlings | not touching a cryo core | one |
| Scrap, idol | across two floor cells | a person at each end |

Bad stowage is allowed; it just costs you. Holding a crate through a jolt keeps it safe.

## What each person decides

- **At the scope:** what to tell the others, without a shared language. Pointing and holding up a crate both work.
- **At the rack:** what to leave behind. Floor space is the squeeze: long pieces are worth two and a half crates, but they take the floor cells that gas needs, and a second one takes the cold cell.
- **At the balance:** which goods go towards which prize. Small and large goods don't add up evenly, so the wrong pairing wastes one.
- **Between you:** whose prize to buy, since four are rarely affordable.

## Why it needs a second person

One person can drag a long piece, with its loose end scraping along the floor. It arrives scuffed and worth half. Two people carry it clean. So a solo haul works and is visibly worse, instead of being blocked. In simulation, a solo player usually finishes with three prizes; a pair gets a fourth about a third of the time.

A third and fourth person make it faster but not richer. See *Weak spots*.

## Learning it without words

- Amber means one thing: put your hand here.
- A white arrow hangs over the next useful thing. A simulated player who only follows the arrow always finishes, usually with one or two prizes.
- While you hold something, an outline shows where it would land. Each cell shows a square if it suits that thing and a cross if it doesn't.
- The lever won't move until something is stowed, so nobody launches by accident. Pull it again during the countdown to stop it.

## Weak spots, known now

- **Nobody has played it.** The bots show that decisions matter. They can't show that it's fun.
- **Three or four people.** The rules only give work to two at a time, plus one at the scope. If that turns into watching, the fix is a rule, not art.
- **Loose cargo is a chore, not a choice.** A crew that always tends it scores the same with the rule removed. It's there to give the flight something to do.
- **The scope's "higher is more wanted" is a guess.** Watch whether a stranger reads it.
