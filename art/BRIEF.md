# What this looks like, and why

**The target, by name:** the inside of the ship in *Outer Wilds*, built by the shipwrights of *Treasure Planet*. A sailing boat and a submarine had a freighter. Seven parts old craft (wood, brass, canvas, enamel, velvet), three parts machine (dials, phosphor, pipes, one thing that hums).

**Whose words:** Cassidy and Cor asked for junky, scrappy, cramped, whimsical first of all, small textures with hard pixels, good light, cheap on the GPU, and no words anywhere. They do not want store assets: "things are made to be consumed and used in a certain context". So everything here was made for the place it stands in. Cor means to model the final art herself. Every model is its own file so that she can replace one at a time.

## Rules

- **Nothing is a box.** It is a crate, a drawer, a hatch. If a shape could come from any game, change it until it could only come from this one.
- **Somebody lives here.** Each area has two or three small things that suggest who: a mend, a mug, a charm, a bad repair. Never a label, letter or number.
- **Silhouette first.** Two things a player must tell apart differ in outline, in the dark, at three metres. Colour comes second and never alone.
- **Orange (`tint=(1.0, 0.42, 0.045)`) means "put your hand here"** and nothing else is that colour. Warm lamplight is fine.
- **Big, middle, small.** One big readable form, a few middle shapes that explain how it is made, then small detail bunched where hands go. Leave calm areas.
- **It was built.** Boards have ends, pipes go somewhere, heavy things are held up, doors have hinges.
- **Wear tells a story:** where feet, hands and ropes go. The kit wears edges by itself.
- One texture tile is a metre, everywhere. Never scale UVs to fit.

## How

`kit.py` builds shapes out of surfaces from `textures.py`, in the game's own axes and metres. `ship.py` is the example to copy. `preview.py` renders without Unity. Look at every model from eye height (1.6 m), close to, and in silhouette, and be harder on it than you want to be.

Triangles, roughly: a crate-sized thing 1,500 to 4,000, a prize 2,000 to 5,000, a character 10,000 to 15,000, a room 40,000 to 80,000.
