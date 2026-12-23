# Art

Everything you see and hear is made by the Python in `art/`. No store assets, no downloaded models, no generated pictures. The only recordings are CC0, and [CREDITS.md](../CREDITS.md) lists them.

## Replacing something

This is how Cor's work goes in. Each file in `Packages/net.wirenook.space-trucking/Art/Models/` is one thing. Save an FBX over it with the same name and run **Tools > Space Trucking > Build the world**.

- 1 unit is 1 metre, y is up, and the pivot stays where the old one was.
- Name each material after a surface: a file in `Art/Textures/` without its ending (`brass`, `wood`, `glow`). The builder puts the real material on.
- Vertex colour tints the surface. Its alpha says how worn a corner is: 0 is new, 1 is bare.
- Things that move need nothing else. Something that belongs to a room (`ship`, `den`, `quay`, `view`) also needs its light baked, which means running `art/build.py`, so change those in `art/` or ask first.
- Goods have pieces called `Body`, `Scuffed` and `Ruined`, and sometimes `Whole` (gone once ruined).

## Making it again

```bash
pip install bpy==5.0.1 numpy scipy pillow
python art/textures.py Packages/net.wirenook.space-trucking/Art/Textures
python art/sky.py Packages/net.wirenook.space-trucking/Art/Textures
python art/build.py all 256        # or one of: ship den quay view flight cargo signs face
python art/sound.py <folder of the CC0 recordings>
```

| File | Makes |
| --- | --- |
| `BRIEF.md` | The look, and the rules it follows |
| `kit.py` | The tools: boards, pipes, turned shapes, rivets, wear |
| `textures.py`, `sky.py` | Small hard-pixel surfaces, 128 pixels to the metre, and the two skies |
| `ship.py`, `harbour.py`, `trader.py`, `cargo.py`, `signs.py` | The models |
| `light.py` | One picture of light for each room |
| `build.py` | Puts it all where Unity finds it, with `things.json` (what stands where and how it sways) and `trader.json` (the trader's pieces and feelings) |
| `sound.py` | The noises, the air, and the trader's voice |

`art/*_preview.py` draw a part without Unity.

## Light

There are no lights in the game. Each room carries its light in a picture, because the quay and the trader's den stand in the same place and Unity bakes one scene at a time. `Worn.shader` multiplies that picture with the surface, and works out the glint of up to four lamps on metal, so that it moves as you do. Whatever moves takes its light from probes that Unity bakes in about five seconds during the build.
