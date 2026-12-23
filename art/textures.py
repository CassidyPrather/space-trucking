"""Draws every surface in the ship: small tiles, few tones, hard pixels.

One tile is 128 pixels and covers one metre, so a pixel is 8 mm everywhere in the
game. Nothing here is a photograph or a generated picture; it is arithmetic with a
fixed seed. Each surface gets three pictures:

  <name>.png         colour, a handful of tones
  <name>_n.png       the normal map its height gives
  <name>_m.png       R metal, G how far wear has to go to reach this pixel, B glow, A smoothness

Run: python art/textures.py <out folder>
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

N = 128


def rng(name):
    return np.random.default_rng(sum(ord(c) * (i + 7) for i, c in enumerate(name)))


def noise(r, cells_x, cells_y=None):
    """Tileable value noise, 0 to 1."""
    cells_y = cells_y or cells_x
    grid = r.random((cells_y, cells_x))
    y = np.arange(N) * cells_y / N
    x = np.arange(N) * cells_x / N
    y0, x0 = y.astype(int), x.astype(int)
    fy, fx = y - y0, x - x0
    fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
    y1, x1 = (y0 + 1) % cells_y, (x0 + 1) % cells_x
    top = grid[np.ix_(y0, x0)] * (1 - fx) + grid[np.ix_(y0, x1)] * fx
    low = grid[np.ix_(y1, x0)] * (1 - fx) + grid[np.ix_(y1, x1)] * fx
    return top * (1 - fy)[:, None] + low * fy[:, None]


def cloud(r, cells=4, octaves=4):
    out, weight, total = np.zeros((N, N)), 1.0, 0.0
    for o in range(octaves):
        c = min(N, cells * 2 ** o)
        out += noise(r, c) * weight
        total += weight
        weight *= 0.55
    out /= total
    return (out - out.min()) / (out.max() - out.min())


def ramp(t, colours):
    """Pick from a short list of tones. No blending: that is the look."""
    tones = np.array([[int(c[i:i + 2], 16) for i in (1, 3, 5)] for c in colours], dtype=np.uint8)
    index = np.clip((t * len(colours)).astype(int), 0, len(colours) - 1)
    return tones[index]


def specks(r, count, size=1):
    out = np.zeros((N, N), bool)
    for _ in range(count):
        y, x = r.integers(0, N, 2)
        for dy in range(size):
            for dx in range(size):
                out[(y + dy) % N, (x + dx) % N] = True
    return out


def scratches(r, count, length=14):
    out = np.zeros((N, N), bool)
    for _ in range(count):
        y, x = r.integers(0, N, 2).astype(float)
        a = r.normal(0.5, 0.5)
        for _ in range(r.integers(4, length)):
            out[int(y) % N, int(x) % N] = True
            x += np.cos(a)
            y += np.sin(a)
    return out


def save(folder, name, colour, height, metal, smooth, wear=None, glow=None, bump=1.0):
    r = rng(name + "wear")
    if wear is None:
        wear = cloud(r, 7, 3) * 0.80 + r.random((N, N)) * 0.20
    glow = np.zeros((N, N)) if glow is None else glow
    Image.fromarray(colour.astype(np.uint8)).save(folder / f"{name}.png")
    gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * bump
    gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * bump
    n = np.dstack([-gx, gy, np.ones((N, N))])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    Image.fromarray(((n * 0.5 + 0.5) * 255).round().astype(np.uint8)).save(folder / f"{name}_n.png")
    full = lambda v: np.broadcast_to(np.asarray(v, float), (N, N))
    mask = np.dstack([full(metal), full(wear), full(glow), full(smooth)])
    Image.fromarray((np.clip(mask, 0, 1) * 255).round().astype(np.uint8), "RGBA").save(folder / f"{name}_m.png")


# ---- Surfaces --------------------------------------------------------------------


def enamel(folder, name, tones, chips=9):
    """Old paint on steel: flat, hand-brushed, chipped, with rust weeping from the chips."""
    r = rng(name)
    base = cloud(r, 3, 3) * 0.55 + noise(r, 4, 64) * 0.25 + cloud(r, 24, 2) * 0.20
    colour = ramp(0.12 + base * 0.8, tones)
    height = base * 0.25
    scratch = scratches(r, 22)
    colour[scratch] = ramp(np.full(1, 0.95), tones)[0]
    chip = cloud(r, 14, 3) + r.random((N, N)) * 0.10 > 0.985
    chip |= specks(r, chips, 2)
    weep = np.zeros((N, N), bool)
    for y, x in zip(*np.nonzero(chip & (r.random((N, N)) < 0.22))):
        for d in range(r.integers(3, 16)):
            weep[(y + d) % N, x] = True
    rust = np.array([0x6B, 0x45, 0x32])
    colour[weep & ~chip] = (colour[weep & ~chip] * 0.62 + rust * 0.38).astype(np.uint8)
    colour[chip] = (ramp(np.zeros(1), tones)[0] * 0.6 + np.array([0x3A, 0x36, 0x32]) * 0.4).astype(np.uint8)
    rim = np.roll(chip, 1, 0) & ~chip
    colour[rim] = ramp(np.full(1, 0.02), tones)[0]
    height = np.where(chip, height - 0.6, height)
    save(folder, name, colour, height, np.where(chip, 0.6, 0.0), np.where(chip, 0.35, 0.42 + base * 0.12), bump=0.8)


def metal(folder, name, tones, smooth, brushed=True, metalness=1.0, spots=None):
    r = rng(name)
    grain = noise(r, 6, 128) if brushed else cloud(r, 32, 2)
    base = cloud(r, 4, 4) * 0.6 + grain * 0.4
    colour = ramp(0.08 + base * 0.86, tones)
    colour[scratches(r, 34, 20)] = ramp(np.full(1, 0.98), tones)[0]
    if spots:
        spot = cloud(r, 10, 4) > 0.80
        colour[spot] = ramp(cloud(r, 20, 2), spots)[spot]
        save(folder, name, colour, base * 0.35 - spot * 0.3, np.where(spot, metalness * 0.3, metalness),
             np.where(spot, smooth * 0.35, smooth * (0.8 + base * 0.3)), bump=0.6)
        return
    save(folder, name, colour, base * 0.35, metalness, smooth * (0.8 + base * 0.3), bump=0.6)


def wood(folder, name, tones, boards=0, smooth=0.32):
    """Grain runs along u. With boards, that many planks across v."""
    r = rng(name)
    v, u = np.mgrid[0:N, 0:N] / N
    lanes = boards or 1
    lane = (v * lanes).astype(int) % lanes
    shift = r.random(lanes)[lane]
    tone = r.normal(0, 0.10, lanes)[lane] if boards else 0
    bend = noise(r, 3, 3) * 0.10 + noise(r, 6, 8) * 0.03
    rings = np.sin((v + bend) * 2 * np.pi * 11 + shift * 40) * 0.5 + 0.5
    fibre = noise(r, 5, 128) * 0.6 + noise(r, 14, 128) * 0.4
    base = rings * 0.38 + fibre * 0.42 + cloud(r, 3, 2) * 0.20 + tone
    colour = ramp(np.clip(0.06 + base * 0.88, 0, 0.999), tones)
    height = base * 0.5
    crack = (noise(r, 4, 128) > 0.93) & (noise(r, 5, 9) > 0.6)
    colour[crack] = ramp(np.zeros(1), tones)[0]
    height = np.where(crack, height - 0.8, height)
    if boards:
        width = N // boards
        row = np.arange(N) % width
        colour[row == 0] = (colour[row == 0] * 0.42).astype(np.uint8)
        colour[row == 1] = np.minimum(255, colour[row == 1] * 1.14).astype(np.uint8)
        height[row == 0] -= 1.6
        for b in range(boards):
            cut = r.integers(0, N)
            rows = slice(b * width + 1, (b + 1) * width)
            colour[rows, cut] = (colour[rows, cut] * 0.45).astype(np.uint8)
            height[rows, cut] -= 1.4
            for side in (-4, 4):
                for q in (width // 4, width - width // 4):
                    colour[b * width + q, (cut + side) % N] = [0x2B, 0x25, 0x22]
    save(folder, name, colour, height, 0.0, smooth * (0.75 + base * 0.5), bump=0.7)


def cloth(folder, name, tones, weave=2, smooth=0.12):
    r = rng(name)
    y, x = np.mgrid[0:N, 0:N]
    thread = (((x // weave) + (y // weave)) % 2) * 0.16
    base = cloud(r, 5, 3) * 0.6 + thread + r.random((N, N)) * 0.12
    colour = ramp(np.clip(0.08 + base * 0.95, 0, 0.999), tones)
    save(folder, name, colour, thread * 3 + base * 0.2, 0.0, smooth, bump=0.5)


def leather(folder, name, tones):
    r = rng(name)
    seeds = r.random((620, 2)) * N
    y, x = np.mgrid[0:N, 0:N]
    near = np.full((N, N), 1e9)
    second = np.full((N, N), 1e9)
    for sy, sx in seeds:
        dy = np.minimum(abs(y - sy), N - abs(y - sy))
        dx = np.minimum(abs(x - sx), N - abs(x - sx))
        d = np.hypot(dx, dy)
        second = np.where(d < near, near, np.minimum(second, d))
        near = np.minimum(near, d)
    crease = second - near < 0.7
    base = cloud(r, 4, 3) * 0.8 + 0.12
    colour = ramp(np.clip(base, 0, 0.999), tones)
    colour[crease] = (colour[crease] * 0.88).astype(np.uint8)
    save(folder, name, colour, np.where(crease, -0.5, 0) + base * 0.2, 0.0, 0.42 + base * 0.15, bump=0.6)


def grating(folder, name):
    """Diamond plate for the deck, polished along the way people walk."""
    r = rng(name)
    y, x = np.mgrid[0:N, 0:N]
    lug = np.zeros((N, N), bool)
    for cy in range(0, N, 16):
        for cx in range(0, N, 16):
            flip = ((cx + cy) // 16) % 2
            for t in range(-4, 5):
                for w in (0, 1):
                    py, px = cy + 8 + (t if flip else -t), cx + 8 + t + w
                    lug[py % N, px % N] = True
    base = cloud(r, 4, 4)
    tones = ["#26282a", "#2f3233", "#383b3c", "#424545", "#4d504f"]
    colour = ramp(0.05 + base * 0.8, tones)
    colour[lug] = ramp(np.clip(base * 0.6 + 0.4, 0, 0.999), ["#4a4d4c", "#5f6260", "#787a75", "#8f8f87"])[lug]
    colour[np.roll(lug, 1, 0) & ~lug] = [0x1C, 0x1D, 0x1F]
    save(folder, name, colour, lug * 1.5 + base * 0.2, 0.85, np.where(lug, 0.55, 0.30), bump=0.8)


def leafy(folder, name, tones):
    r = rng(name)
    v = np.mgrid[0:N, 0:N][0]
    vein = (v % 16 == 0) | (noise(r, 32, 8) > 0.86)
    base = cloud(r, 6, 3)
    colour = ramp(0.05 + base * 0.9, tones)
    colour[vein] = ramp(np.full(1, 0.98), tones)[0]
    save(folder, name, colour, base * 0.4 - vein * 0.3, 0.0, 0.35, bump=0.6)


def stone(folder, name, tones, smooth=0.25):
    r = rng(name)
    base = cloud(r, 6, 5)
    pit = cloud(r, 26, 2) > 0.88
    colour = ramp(0.05 + base * 0.9, tones)
    colour[pit] = ramp(np.zeros(1), tones)[0]
    save(folder, name, colour, base * 1.2 - pit * 1.0, 0.0, smooth, bump=0.9)


def plain(folder, name, tones, smooth=0.5, metalness=0.0):
    r = rng(name)
    base = cloud(r, 5, 3) * 0.7 + r.random((N, N)) * 0.18
    save(folder, name, ramp(0.05 + base * 0.95, tones), base * 0.1, metalness, smooth, bump=0.4)


def glow(folder, name):
    """White, all of it alight. The colour comes from the model."""
    r = rng(name)
    base = 0.88 + cloud(r, 5, 2) * 0.12
    save(folder, name, (np.dstack([base] * 3) * 255), base * 0, 0.0, 0.5, glow=base)


def rug(folder, name, field, line, spot, edge):
    """A flat-woven rug seen from across the room: stepped diamonds, faded where feet go."""
    r = rng(name)
    y, x = np.mgrid[0:N, 0:N] // 2
    dx, dy = abs((x % 32) - 15.5), abs((y % 32) - 15.5)
    step = (dx + dy) // 3
    colours = [np.array(c) for c in (spot, line, field, field, edge, line, field, field, field, spot, spot)]
    colour = np.stack(colours)[np.clip(step.astype(int), 0, 10)].astype(float)
    band = (y % 32) < 3
    colour[band] = np.where(((x[band] // 2) % 2)[:, None], line, edge)
    fade = cloud(r, 4, 3)[..., None]
    grey = colour.mean(-1, keepdims=True) * 0.8 + 20
    colour = colour * (1 - fade * 0.45) + grey * fade * 0.45
    thread = ((np.mgrid[0:N, 0:N][0]) % 2) * 0.10 + r.random((N, N)) * 0.10
    colour = np.round(colour * (0.86 + thread[..., None]) / 9) * 9
    save(folder, name, np.clip(colour, 0, 255), thread * 3 + fade[..., 0] * 0.3, 0.0, 0.08, bump=0.5)


def main(out):
    out.mkdir(parents=True, exist_ok=True)
    enamel(out, "enamel_green", ["#2c4a44", "#33564e", "#3b6158", "#446d62", "#50796c"])
    enamel(out, "enamel_cream", ["#a3957a", "#b3a588", "#c2b496", "#cfc2a4", "#dacfb3"])
    enamel(out, "enamel_red", ["#6b2a25", "#7e322b", "#8f3b31", "#9f4639", "#ad5343"])
    enamel(out, "enamel_blue", ["#2b3d58", "#334967", "#3c5575", "#476284", "#547092"])
    metal(out, "steel", ["#3b3e41", "#474b4d", "#54585a", "#626668", "#747878", "#898c8a"], 0.55)
    metal(out, "iron", ["#1f2022", "#27292b", "#303234", "#3a3c3d", "#464847"], 0.40, brushed=False, metalness=0.8)
    metal(out, "brass", ["#6d4c22", "#85602c", "#9e7538", "#b48a47", "#c89e59", "#dcb673"], 0.68,
          spots=["#4c5a48", "#5d6f58", "#5a4a2c"])
    metal(out, "copper", ["#5c2f1f", "#743d28", "#8d4c32", "#a55d3f", "#bd7150"], 0.62,
          spots=["#4f7a6a", "#5f8f7c", "#452a20"])
    metal(out, "rust", ["#3a251d", "#4d2f22", "#643b28", "#7a4a30", "#8f5a3a"], 0.18, brushed=False, metalness=0.25,
          spots=["#4c4b49", "#5b5a57"])
    metal(out, "gilt", ["#7a5418", "#9a6d20", "#b98729", "#d3a238", "#e8bd55", "#f6d987"], 0.72)
    wood(out, "wood", ["#4a2c1c", "#5b3823", "#6c442b", "#7d5134", "#8f5f3e", "#a06e4a"])
    wood(out, "wood_dark", ["#24160f", "#2e1d14", "#39251a", "#452e20", "#523827"], smooth=0.45)
    wood(out, "wood_pale", ["#8a6b48", "#9a7a54", "#aa8961", "#b9986e", "#c7a77d"])
    wood(out, "deck", ["#3d2a1e", "#4a3425", "#573f2d", "#644a36", "#725640"], boards=8, smooth=0.38)
    grating(out, "grating")
    cloth(out, "canvas", ["#6f6550", "#80745c", "#908469", "#a09477"])
    cloth(out, "velvet", ["#3b1420", "#4b1a29", "#5c2132", "#6f2a3d", "#82354a"], weave=1, smooth=0.25)
    cloth(out, "wool", ["#38424a", "#465159", "#55626a", "#66747b"], weave=3)
    leather(out, "leather", ["#3f2217", "#50301f", "#623c27", "#744a31", "#86593c"])
    plain(out, "rubber", ["#17181a", "#1d1f21", "#242628", "#2c2e30"], smooth=0.28)
    plain(out, "ceramic", ["#c9c6b8", "#d6d3c5", "#e2dfd2", "#eceadf"], smooth=0.75)
    plain(out, "paper", ["#c2b288", "#cfc097", "#dbcda7", "#e6dab8"], smooth=0.10)
    leafy(out, "leaf", ["#2c4a26", "#38602f", "#467639", "#588d45", "#72a657"])
    stone(out, "stone", ["#4c4a4d", "#5a585a", "#696667", "#797574", "#8a8583"])
    stone(out, "soil", ["#1f1610", "#2a1e16", "#36271c", "#443324"], smooth=0.08)
    plain(out, "white", ["#ececec", "#f4f4f4", "#ffffff"], smooth=0.45)
    cloth(out, "cotton", ["#b5b1a8", "#c8c4ba", "#dad6cc", "#ebe8df"], weave=1)
    stone(out, "frost", ["#a9c4d2", "#bfd6e0", "#d3e5ec", "#e6f2f5", "#f8fdff"], smooth=0.55)
    plain(out, "ice", ["#9fc3d6", "#b4d3e2", "#c9e2ec", "#e0f0f5"], smooth=0.85)
    stone(out, "foliage", ["#7d7d70", "#9a9b8a", "#b4b5a2", "#cccdb8", "#e4e5d0"], smooth=0.10)
    plain(out, "cloud", ["#cfccd4", "#d6d3d9", "#dedade", "#e5e0e1"], smooth=0.04)
    wood(out, "painted", ["#b9b5ac", "#c9c6be", "#d8d5ce", "#e4e2dc", "#eeece7", "#f6f5f1"], smooth=0.42)
    stone(out, "chalk", ["#8d867d", "#9c958b", "#aba399", "#b9b1a6", "#c6beb3"])
    glow(out, "glow")
    plain(out, "skin", ["#beb2ae", "#cdc3be", "#dbd2cd", "#e6dfda", "#eee9e5"], smooth=0.42)
    cloth(out, "linen", ["#b8b0a2", "#c9c2b5", "#d8d2c6", "#e6e1d7"], weave=3)
    rug(out, "rug", [0x7A, 0x2B, 0x2A], [0xC9, 0xA8, 0x6E], [0x2F, 0x4C, 0x55], [0x2A, 0x20, 0x24])


if __name__ == "__main__":
    main(Path(sys.argv[1]))
