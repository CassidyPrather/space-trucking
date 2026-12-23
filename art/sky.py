"""The sky: a cloud-sea at the end of the day, drawn by arithmetic, in hard pixels.

Two pictures, 2048x1024, equirectangular, laid out for Unity's Skybox/Panoramic:
the middle column looks along +x, three quarters across looks along -z, which is
"ahead" for the ship, and one quarter across looks along +z, back up the quay.

  sky.png       the harbour at dusk: low sun ahead, banks of cloud, a ringed planet
  sky_deep.png  the voyage: the same place at night, calmer, more stars

Every row is drawn with as many pixels as its circle has room for, so a pixel is
the same size overhead as at the horizon and nothing pinches at the poles.

Run: python art/sky.py <out folder>
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

W, H = 2048, 1024
BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16 - 0.47


def unit(v):
    v = np.asarray(v, float)
    return v / np.linalg.norm(v)


def aim(yaw, up):
    """A direction: yaw in degrees from ahead (-z) turning right as you face it, and up."""
    a, e = np.radians(yaw), np.radians(up)
    return np.array([-np.sin(a) * np.cos(e), np.sin(e), -np.cos(a) * np.cos(e)])


def directions():
    """For every pixel, where it looks, and its place in its own row (for dithering)."""
    lat = (0.5 - (np.arange(H) + 0.5) / H) * np.pi
    d, cell = np.zeros((H, W, 3)), np.zeros((H, W), int)
    for y in range(H):
        count = max(4, int(round(W * np.cos(lat[y]) / 4)) * 4)
        k = np.floor((np.arange(W) + 0.5) / W * count).astype(int)
        lon = (0.5 - (k + 0.5) / count) * 2 * np.pi
        d[y] = np.stack([np.cos(lon) * np.cos(lat[y]), np.full(W, np.sin(lat[y])), np.sin(lon) * np.cos(lat[y])], 1)
        cell[y] = k
    return d, cell


class Noise:
    """Value noise in space, so it runs over the seam and the poles without a mark."""

    def __init__(self, seed):
        self.table = np.random.default_rng(seed).random((32, 32, 32))

    def __call__(self, p):
        i = np.floor(p).astype(int)
        f = p - i
        f = f * f * (3 - 2 * f)
        i &= 31
        j = (i + 1) & 31
        out = 0
        for a in (0, 1):
            for b in (0, 1):
                for c in (0, 1):
                    w = (f[..., 0] if a else 1 - f[..., 0]) * (f[..., 1] if b else 1 - f[..., 1]) * (f[..., 2] if c else 1 - f[..., 2])
                    out = out + w * self.table[(j if a else i)[..., 0], (j if b else i)[..., 1], (j if c else i)[..., 2]]
        return out

    def rough(self, p, octaves=4, puffy=False):
        out, weight, total = 0, 1.0, 0.0
        for o in range(octaves):
            n = self(p * 2 ** o + o * 7.3)
            out = out + (1 - abs(2 * n - 1) if puffy else n) * weight
            total += weight
            weight *= 0.5
        return out / total


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def hexes(*names):
    return np.array([[int(c[i:i + 2], 16) for i in (0, 2, 4)] for c in names], float)


def pick(t, tones, dither, amount=0.55):
    """One of a few tones, with a ragged edge between neighbours."""
    n = len(tones)
    return tones[np.clip(np.floor(t * n + dither * amount), 0, n - 1).astype(int)]


def paint(night):
    d, cell = directions()
    r = np.random.default_rng(11)
    up = np.degrees(np.arcsin(d[..., 1]))
    # 1 looking ahead, 0 looking back.
    flat = np.hypot(d[..., 0], d[..., 2]) + 1e-9
    ahead = 0.5 - 0.5 * d[..., 2] / flat
    dither = BAYER[np.arange(H)[:, None] % 4, cell % 4] * (1 - 0.75 * step(35, 60, abs(up)))
    n1, n2, n3 = Noise(1), Noise(2), Noise(3)

    # ---- Air -------------------------------------------------------------------
    if night:
        high = hexes("4a4a6e", "3a4468", "2c3d60", "223556", "1b2d4b", "162641", "122038", "0f1b30")
        warm = hexes("d9a066", "b97f63", "8f6468", "6a5570", "4c4a6e", "35426a", "27395c", "1c2e4c", "142440", "0f1b30")
    else:
        high = hexes("b06a6e", "8f5a74", "6f5078", "544c78", "3d4a72", "2c4869", "214361", "1b3b58", "17324d", "142a43")
        warm = hexes("ffd98a", "ffc26c", "f7a25a", "e4835a", "c66a62", "9d5a6e", "6f5276", "4a4f78", "2e4a6c", "1d3e5c", "17324d", "142a43")
    bend = (n1.rough(d * (2.2, 5, 2.2), 3) - 0.5) * 0.16
    cool_t = np.clip(np.clip(up, 0, 90) / 62, 0, 1) ** 0.62 + bend
    warm_t = np.clip(np.clip(up, 0, 90) / 66, 0, 1) ** 0.62 + bend
    glow = step(0.45, 1.0, ahead)
    out = pick(cool_t, high, dither)
    mixed = glow + dither * 0.10 + (n2.rough(np.stack([d[..., 0] * 2.5, d[..., 1] * 9, d[..., 2] * 2.5], -1) + 6, 3) - 0.5) * 0.45
    out = np.where((mixed > 0.62)[..., None], pick(warm_t + (1 - glow) * 0.26, warm, dither), out)
    middle = (mixed > 0.30) & (mixed <= 0.62)
    out = np.where(middle[..., None], pick(warm_t + (1 - glow) * 0.24 + 0.02, warm, dither), out)

    # ---- The band, and stars ------------------------------------------------------
    pole = unit((0.80, 0.42, 0.18))
    off = abs(d @ pole + (n2.rough(d * 3.1, 3) - 0.5) * 0.22)
    dust = n3.rough(d * 5.5, 4)
    band = np.clip(1 - off / 0.24, 0, 1) * (0.35 + dust * 1.1) * step(6, 60, up)
    tones = hexes("253a5c", "31476a", "44587a") if night else hexes("28526c", "386078", "527488")
    for i, cut in enumerate((0.42, 0.62, 0.84)):
        out = np.where((band + dither * 0.16 > cut)[..., None], tones[i], out)

    def star(at, tone, size=1, cross=False):
        lat = np.arcsin(at[1])
        y = int((0.5 - lat / np.pi) * H)
        wide = 1 / max(0.05, np.cos(lat))
        x = int((0.5 - np.arctan2(at[2], at[0]) / (2 * np.pi)) * W)
        spots = [(0, 0)] if size == 1 else [(0, 0), (1, 0), (0, 1), (1, 1)]
        if cross:
            spots = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] + [(2, 0), (-2, 0), (0, 2), (0, -2)] * int(size > 1)
        for sx, sy in spots:
            for w in range(int(round(wide))):
                if 0 <= y + sy < H:
                    out[y + sy, (int(x + sx * wide) + w) % W] = tone

    lights = hexes("7f9aa8", "a8bcc0", "dfe6d8", "fff3cf", "ffc98c", "9fd8d8")
    count = 2600 if night else 1500
    for _ in range(count):
        v = unit(r.normal(size=3))
        near_band = abs(v @ pole) < 0.2
        if v[1] < 0.06 or (not near_band and r.random() < 0.45):
            continue
        fade = (0.5 - 0.5 * v[2] / np.hypot(v[0], v[2])) * (1 - v[1])
        if not night and r.random() < fade * 1.5:
            continue
        k = r.random()
        if k < 0.80:
            star(v, lights[r.integers(0, 2)])
        elif k < 0.97:
            star(v, lights[r.integers(2, 6)], size=1 if r.random() < 0.5 else 2)
        else:
            star(v, lights[r.integers(2, 6)], size=r.integers(1, 3), cross=True)

    # ---- The planet and its ring -----------------------------------------------------
    # Behind the quay on the right hand; at night it has sunk back and is smaller.
    where, size = (aim(-104, 25), 7.0) if night else (aim(-128, 23), 14.5)
    side = unit(np.cross(where, (0, 1, 0)))
    top = np.cross(side, where)
    lean = np.radians(-24)
    e1, e2 = side * np.cos(lean) + top * np.sin(lean), top * np.cos(lean) - side * np.sin(lean)
    depth = d @ where
    px = np.where(depth > 0.2, d @ e1 / np.maximum(depth, 0.2), 9) / np.tan(np.radians(size))
    py = np.where(depth > 0.2, d @ e2 / np.maximum(depth, 0.2), 9) / np.tan(np.radians(size))
    disc = px * px + py * py < 1
    pz = np.sqrt(np.clip(1 - px * px - py * py, 0, 1))
    light = unit((0.70, -0.20, 0.42))
    lit = px * light[0] + py * light[1] + pz * light[2]
    curl = n2.rough(np.stack([px * 1.3, py * 6, pz * 1.3], -1) + 4, 3)
    belt = np.sin((py + (curl - 0.5) * 0.30) * 13) * 0.5 + 0.5
    face = hexes("2a3a5c", "3e4468", "62506f", "8c5f6e", "b87a68", "d99c6e", "f0c184") if not night else \
        hexes("17263f", "1f3150", "2f3f60", "4a4e6c", "6b5f70", "8d7672")
    shade = np.clip(lit * 0.80 + 0.12 + (belt - 0.5) * 0.24 + (curl - 0.5) * 0.12, 0, 0.99)
    # The ring: an ellipse, in front below the middle and behind above it, with its shadow on the face.
    round_ = np.hypot(px, py / 0.25)
    grooves = n3(np.stack([round_ * 9, round_ * 0 + 3.5, round_ * 0 + 1.5], -1))
    ring = (round_ > 1.34) & (round_ < 2.28) & ~((round_ > 1.86) & (round_ < 1.94))
    shadow = np.hypot(px + 0.05, (py - 0.16) / 0.25)
    shade = np.where((shadow > 1.34) & (shadow < 2.2) & (py < 0.5), shade * 0.70, shade)
    out = np.where(disc[..., None], pick(shade, face, dither, 0.5), out)
    metal = hexes("5a5674", "8a6f7c", "b88f80", "e0b98c", "f4d9a4") if not night else hexes("2c3b5a", "44506c", "66677a", "8c8580")
    behind = (py > 0) & disc
    dark = (px < -0.2) & (abs(py + px * 0.0) < 0.8) & (py > 0) & (px > -1.6)
    tone = np.clip(grooves * 0.9 + 0.12 - (round_ - 1.4) * 0.10 - dark * 0.35, 0, 0.99)
    out = np.where((ring & ~behind & (grooves > 0.16))[..., None], pick(tone, metal, dither, 0.5), out)
    # Two small moons, one with its own shadowed half.
    for m, (yaw, height, s) in enumerate(((-152, 40, 1.5), (-96, 33, 0.9), (38, 47, 1.9))):
        w = aim(yaw, height)
        angle = np.degrees(np.arccos(np.clip(d @ w, -1, 1)))
        sunny = (d - w) @ unit(aim(0, -4) - w * (aim(0, -4) @ w))
        crater = n1(d * 60) > 0.66
        moon = np.where((sunny > -0.004 * s)[..., None], np.where(crater[..., None], hexes("a89a94"), hexes("e8d8b8")), hexes("3c4a6a" if night else "4a5478"))
        out = np.where((angle < s)[..., None], moon, out)

    # ---- The low sun -------------------------------------------------------------------
    sun = aim(0, 5.5)
    angle = np.degrees(np.arccos(np.clip(d @ sun, -1, 1)))
    if not night:
        for radius, tone in ((21, "ffb765"), (13.5, "ffcb78"), (8.4, "ffdf96"), (5.2, "fff0be")):
            ragged = radius * (1 + (n1(d * 9) - 0.5) * 0.10)
            out = np.where(((angle + dither * radius * 0.16 < ragged) & (up > -1))[..., None], hexes(tone), out)
        out = np.where((angle < 3.3)[..., None], hexes("fffbe6"), out)
    else:
        for radius, tone in ((24, "5b5872"), (15, "8b6a6c"), (9, "c08c68"), (4.6, "eebb7c")):
            ragged = radius * (1 + (n1(d * 9) - 0.5) * 0.12)
            out = np.where(((angle + dither * radius * 0.18 < ragged) & (up > -1))[..., None], hexes(tone), out)
        star(aim(0, 8.0), hexes("fffbe6")[0], size=2, cross=True)

    # ---- High thin streaks, blown along the way we go -------------------------------------
    streak = n2.rough(np.stack([d[..., 0] * 2.0, d[..., 1] * 17, d[..., 2] * 2.0], -1) + 3, 4)
    veil = streak * step(5, 14, up) * (1 - step(30, 52, up))
    if night:
        layers = ((0.66, "2a3d60", "7a6070"), (0.73, "3b4c70", "a87c70"))
    else:
        layers = ((0.60, "7b5a80", "f2a468"), (0.67, "a86a7c", "ffd08a"), (0.74, "d98d78", "ffeab4"))
    for cut, cold, hot in layers:
        on = veil + dither * 0.035 > cut
        tone = np.where((glow + dither * 0.08 + (n3.rough(d * 6, 3) - 0.5) * 0.35 > 0.52)[..., None], hexes(hot), hexes(cold))
        out = np.where((on & (angle > 3.3) & ~disc)[..., None], tone, out)

    # ---- Banks of cloud standing on the horizon, far to near ---------------------------------
    # Heaps of round puffs, painted far to near and top to bottom, each lit from the sun's side.
    # Close to the sun they are dark with a burning rim; away from it, soft and rosy.
    if night:
        cool = hexes("16243f", "1f3050", "2b4062", "3c5076", "56628a", "7f7e9c")
        rose = hexes("26304f", "34395a", "474364", "5f4f6c", "7c6070", "9c7672")
        fire = hexes("3a3452", "54425c", "745262", "9c6c62", "cc9064", "f2c280")
    else:
        cool = hexes("2f4468", "424d76", "5a5a82", "7a6a8c", "a07f90", "c99a92")
        rose = hexes("54466e", "6f5077", "935f7c", "ba7479", "dd9176", "f4b988")
        fire = hexes("74456a", "9a5168", "c4645e", "e88552", "fcb35e", "ffe6a4")
    across = (np.arange(W) + 0.5) / W * 360
    height = up[:, 0]
    grain = n3.rough(d * 26, 2) - 0.5
    for i, (low, tall, wide, many, fade) in enumerate(((2.5, 15, 13, 30, 0.16), (0.8, 9.5, 10, 38, 0.06), (-0.8, 5.0, 8, 54, -0.06))):
        if night:
            tall *= 0.88
        puffs = []
        for c in range(many):
            middle = (c + r.uniform(0.1, 0.9)) * 360 / many
            off_sun = abs((middle - 270 + 180) % 360 - 180)
            room = step(7 + 5 * (2 - i), 42, off_sun) * 0.92 + 0.08
            peak = tall * r.uniform(0.35, 1.0) * room
            spread = wide * r.uniform(0.7, 1.4) * (0.45 + 0.55 * room)
            for _ in range(int(9 + peak * 1.7)):
                e = r.uniform(0, 1) ** 0.8
                size = (0.9 + (1 - e) * 1.6 + peak * 0.12) * r.uniform(0.75, 1.3)
                puffs.append((low + peak * e - size * 0.6, middle + r.normal() * spread * 0.55 * (1.08 - e) , size))
        puffs.sort(reverse=True)
        for e, middle, size in puffs:
            rows = np.nonzero(abs(height - e) < size * 1.2)[0]
            columns = np.arange(int((middle - size * 1.4) / 360 * W), int((middle + size * 1.4) / 360 * W) + 1)
            if len(rows) == 0:
                continue
            x = ((columns + 0.5) / W * 360 - middle)[None, :] / (size * 1.18)
            y = (height[rows] - e)[:, None] / size
            columns = columns % W
            at = np.ix_(rows, columns)
            dist = np.sqrt(x * x + y * y) + grain[at] * 0.42
            inside = dist < 1
            to_sun = ((270 - middle + 180) % 360) - 180
            near = np.clip(1 - abs(to_sun) / 95, 0, 1)
            lean = np.clip(to_sun / 45, -1, 1)
            z = np.sqrt(np.clip(1 - x * x - y * y, 0, 1))
            soft = 0.42 + (x * lean * 0.60 + y * 0.78 + z * 0.12) * 0.58
            rim = np.clip((dist - 0.62) / 0.38, 0, 1) * np.clip(y * 0.9 + x * lean * 0.7 + 0.25, 0, 1)
            t = soft * (1 - near * 0.42) + rim * near * 0.95 + fade + (e / tall) * 0.12 - 0.10
            dith = dither[at]
            warmth = near + dith * 0.16 + grain[at] * 0.16
            tone = np.where((warmth > 0.66)[..., None], pick(np.clip(t, 0, 0.99), fire, dith, 0.45),
                            np.where((warmth > 0.30)[..., None], pick(np.clip(t, 0, 0.99), rose, dith, 0.45), pick(np.clip(t, 0, 0.99), cool, dith, 0.45)))
            out[at] = np.where(inside[..., None], tone, out[at])

    ring_at = np.stack([d[..., 0] / flat, np.zeros((H, W)), d[..., 2] / flat], -1)
    # ---- The cloud-sea, looked down on -----------------------------------------------------------
    down = np.maximum(-d[..., 1], 0.004)
    far = 1 / down
    ground = np.stack([d[..., 0] * far, np.zeros((H, W)), d[..., 2] * far], -1)
    fine = 1 / (1 + (far / 9) ** 2)
    swells = n1.rough(ground * (0.8, 1, 0.8) + 5, 3, puffy=True)
    small = n2.rough(ground * (2.6, 1, 2.6) + 2, 3, puffy=True)
    top_ = swells * 0.66 + (small * fine + 0.62 * (1 - fine)) * 0.34
    haze = np.clip(far / 17, 0, 1)
    if night:
        cold = hexes("0d192d", "122338", "183049", "214059", "31516e", "52658a")
        hot = hexes("1a2743", "2c3452", "4a4462", "765a68", "b0806a")
    else:
        cold = hexes("16324a", "1c3d56", "264a64", "364f70", "51567a", "74607f")
        hot = hexes("33466a", "5e4f70", "94596a", "cf755c", "f6a55e", "ffd68c")
    t = np.clip((top_ - 0.40) * 1.75, 0, 0.99)
    sea = pick(np.clip(t * (1 - haze * 0.55) + haze * 0.42, 0, 0.99), cold, dither, 0.5)
    # A road of light from the sun to under the keel.
    beside = abs(np.degrees(np.arctan2(d[..., 0], -d[..., 2])))
    road = np.clip(1 - beside / (9 + 26 * np.clip(1 - haze, 0, 1) + 13 * small), 0, 1) * step(0, 9, far * 1.6)
    fire = pick(np.clip(t * 0.72 + haze * 0.30 + 0.04, 0, 0.99), hot, dither, 0.5)
    sea = np.where((road * (0.35 + t * 1.2) + haze * step(0.72, 1, ahead) * 0.5 + dither * 0.03 + (n3.rough(np.stack([d[..., 0] * 5, d[..., 1] * 70, d[..., 2] * 5], -1) + 8, 3) - 0.5) * 0.34 + (small - 0.62) * 0.22 * fine > 0.46)[..., None], fire, sea)
    brim = -0.5 + (n1.rough(ring_at * 9, 3, puffy=True) - 0.62) * 2.6
    out = np.where((up <= brim)[..., None], sea, out)
    return np.clip(out, 0, 255).astype(np.uint8)


def main(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for name, night in (("sky", False), ("sky_deep", True)):
        picture = paint(night)
        Image.fromarray(picture).save(folder / f"{name}.png", optimize=True)
        print(name, len(np.unique(picture.reshape(-1, 3), axis=0)), "colours")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
