"""The trader, and the den they trade from.

The trader is a soft old thing that lives in borrowed pots. It has outgrown one home
after another and kept every one of them; the shelf behind it is its life so far.

Positions repeat ShipLayout.cs. PARTS makes the models, PIVOTS says where they hang,
PARENTS says what hangs from what, and POSES turns them. `trader_preview.py` looks.
"""

import math
import random

import bpy  # first: as a package it brings the others with it
import bmesh
import numpy as np
from mathutils import Matrix, Vector

import kit
from kit import Part, arc, place, round_rect

# ---- Clay: soft shapes ------------------------------------------------------------------
# Bodies are lumps melted together, not stacked balls. Each lump is a distance; the skin is
# where the melted distance is zero, found on a grid and pulled tight.


def _unit(v):
    return v / np.maximum(1e-9, np.linalg.norm(v, axis=-1, keepdims=True))


class Clay:
    """Lumps, limbs and cuts, each melted into the last by `blend` metres."""

    def __init__(self, tint=(1, 1, 1)):
        self.steps, self.dabs, self.bumps, self.tint = [], [], [], tint
        self.low, self.high = np.full(3, 1e9), np.full(3, -1e9)

    def _reach(self, points, r):
        points = np.atleast_2d(np.asarray(points, float))
        self.low = np.minimum(self.low, points.min(0) - r)
        self.high = np.maximum(self.high, points.max(0) + r)

    def lump(self, at, size, blend=0.03, turn=(0, 0, 0), tint=None, cut=False):
        """An ellipsoid of half-widths `size`."""
        size = np.array(size if hasattr(size, "__len__") else (size,) * 3, float)
        back = np.array(kit.turned(turn).to_3x3().inverted())
        at = np.array(at, float)

        def far(p):
            q = (p - at) @ back.T
            a = np.linalg.norm(q / size, axis=-1)
            b = np.linalg.norm(q / size ** 2, axis=-1)
            return np.where(b < 1e-6, -size.min(), a * (a - 1) / np.maximum(b, 1e-6))
        self.steps.append((far, blend, tint, cut))
        if not cut:
            self._reach(at, size.max())
        return self

    def limb(self, points, radii, blend=0.03, tint=None, cut=False, smooth=6, flat=None):
        """A tapering limb through the points. `flat` (axis, factor) squashes it."""
        points = np.array(points, float)
        radii = np.array(radii if hasattr(radii, "__len__") else [radii] * len(points), float)
        if smooth and len(points) > 2:
            points, radii = _curve(points, smooth), _curve(radii[:, None], smooth)[:, 0]
        near, factor = (np.array(flat[0], float), flat[1]) if flat else (None, 1)

        def far(p):
            best = np.full(len(p), 1e9)
            for a, b, ra, rb in zip(points, points[1:], radii, radii[1:]):
                ab = b - a
                t = np.clip((p - a) @ ab / max(1e-9, ab @ ab), 0, 1)
                gap = p - a - t[:, None] * ab
                if near is not None:
                    gap = gap + np.outer(gap @ near, near) * (1 / factor - 1)
                best = np.minimum(best, np.linalg.norm(gap, axis=-1) - (ra + (rb - ra) * t))
            return best * (factor if near is not None else 1)
        self.steps.append((far, blend, tint, cut))
        if not cut:
            self._reach(points, radii.max())
        return self

    def dab(self, at, radius, tint, strength=1.0, hard=0.4):
        """Paint only: a soft spot of colour."""
        self.dabs.append((np.array(at, float), np.array(radius if hasattr(radius, "__len__") else (radius,) * 3, float), np.array(tint, float), strength, hard))
        return self

    def bump(self, how):
        """how(points) -> metres to push the skin out."""
        self.bumps.append(how)
        return self

    def far(self, p):
        d = None
        for far, k, _, cut in self.steps:
            e = far(p)
            if d is None:
                d = e
            elif cut:
                h = np.clip(0.5 - 0.5 * (d + e) / k, 0, 1)
                d = d * (1 - h) - e * h + k * h * (1 - h)
            else:
                h = np.clip(0.5 + 0.5 * (d - e) / k, 0, 1)
                d = d * (1 - h) + e * h - k * h * (1 - h)
        for how in self.bumps:
            d = d - how(p)
        return d

    def colour(self, p):
        total, out = np.zeros(len(p)), np.zeros((len(p), 3))
        for far, k, tint, cut in self.steps:
            if tint is None:
                tint = self.tint
            w = np.exp(-np.abs(far(p)) / (max(k, 0.004) * 0.45)) + 1e-9
            total += w
            out += w[:, None] * np.array(tint, float)
        out /= total[:, None]
        for at, radius, tint, strength, hard in self.dabs:
            d = np.linalg.norm((p - at) / radius, axis=-1)
            w = np.clip((1 - d) / max(1e-3, 1 - hard), 0, 1)[:, None] * strength
            out = out * (1 - w) + tint * w
        return out

    def mesh(self, cell):
        """Surface nets: one corner per cell the skin passes through, one face per crossed edge."""
        low, high = self.low - cell * 3, self.high + cell * 3
        count = np.ceil((high - low) / cell).astype(int) + 1
        axes = [low[i] + np.arange(count[i]) * cell for i in range(3)]
        grid = np.stack(np.meshgrid(*axes, indexing="ij"), -1)
        d = np.concatenate([self.far(part) for part in np.array_split(grid.reshape(-1, 3), 8)]).reshape(count)
        inside = d < 0
        cells = count - 1
        total, hits = np.zeros((*cells, 3)), np.zeros(cells)
        corner = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
        cut = lambda o: tuple(slice(o[i], o[i] + cells[i]) for i in range(3))
        for a in corner:
            for axis in range(3):
                if a[axis]:
                    continue
                b = tuple(1 if i == axis else a[i] for i in range(3))
                da, db = d[cut(a)], d[cut(b)]
                crossed = (da < 0) != (db < 0)
                t = np.where(crossed, da / np.where(crossed, da - db, 1), 0)
                spot = np.array(a, float) + t[..., None] * (np.array(b) - np.array(a))
                total += spot * crossed[..., None]
                hits += crossed
        live = hits > 0
        index = np.full(cells, -1)
        index[live] = np.arange(live.sum())
        base = np.stack(np.nonzero(live), -1)
        verts = low + (base + total[live] / hits[live][:, None]) * cell
        for _ in range(3):
            verts = verts - _unit(self.slope(verts)) * self.far(verts)[:, None] * 0.8
        faces = []
        for axis in range(3):
            u, v = (axis + 1) % 3, (axis + 2) % 3
            one = [slice(None)] * 3
            two = [slice(None)] * 3
            one[axis], two[axis] = slice(0, -1), slice(1, None)
            a, b = inside[tuple(one)], inside[tuple(two)]
            for spot in np.stack(np.nonzero(a != b), -1):
                if spot[u] == 0 or spot[v] == 0 or spot[u] >= cells[u] or spot[v] >= cells[v]:
                    continue
                ring = []
                for du, dv in ((1, 1), (0, 1), (0, 0), (1, 0)):
                    c = spot.copy()
                    c[u] -= du
                    c[v] -= dv
                    ring.append(int(index[tuple(c)]))
                faces.append(ring if a[tuple(spot)] else ring[::-1])
        return verts, faces

    def slope(self, p, e=1e-3):
        return np.stack([self.far(p + np.eye(3)[i] * e) - self.far(p - np.eye(3)[i] * e) for i in range(3)], -1)


def _curve(points, steps):
    """Catmull-Rom through the points."""
    p = np.vstack([2 * points[0] - points[1], points, 2 * points[-1] - points[-2]])
    out = []
    for i in range(1, len(p) - 2):
        for s in range(steps):
            t = s / steps
            out.append(0.5 * (2 * p[i] + (p[i + 1] - p[i - 1]) * t + (2 * p[i - 1] - 5 * p[i] + 4 * p[i + 1] - p[i + 2]) * t * t
                              + (3 * p[i] - p[i - 1] - 3 * p[i + 1] + p[i + 2]) * t ** 3))
    return np.array(out + [points[-1]])


def mould(part, clay, surface="skin", cell=0.010, triangles=None, smooth=180):
    """Skin the clay, thin it to about `triangles`, paint it, and give it to the part."""
    verts, faces = clay.mesh(cell)
    mesh = bpy.data.meshes.new("Clay")
    mesh.from_pydata(verts.tolist(), [], faces)
    b = bmesh.new()
    if triangles and triangles < len(faces) * 2:
        thing = bpy.data.objects.new("Clay", mesh)
        bpy.context.scene.collection.objects.link(thing)
        thin = thing.modifiers.new("Thin", "DECIMATE")
        thin.ratio = triangles / (len(faces) * 2)
        b.from_object(thing, bpy.context.evaluated_depsgraph_get())
        bpy.data.objects.remove(thing)
    else:
        b.from_mesh(mesh)
    bpy.data.meshes.remove(mesh)
    paint(part, b, surface, clay.colour, smooth=smooth)


def paint(part, shape, surface, colour, wear=None, **how):
    """`part.add`, but `colour(points)` gives each corner its own tint."""
    shape.verts.ensure_lookup_table()
    tints = colour(np.array([v.co[:] for v in shape.verts]))
    worn = wear(np.array([v.co[:] for v in shape.verts])) if wear else None
    verts, faces = len(part.bm.verts), len(part.bm.faces)
    how.setdefault("smooth", 180)
    part.add(shape, surface, bevel=0, **how)
    part.bm.verts.index_update()
    part.bm.faces.ensure_lookup_table()
    for face in part.bm.faces[faces:]:
        for loop in face.loops:
            i = loop.vert.index - verts
            c = tints[i]
            loop[part.colour] = (c[0], c[1], c[2], worn[i] if wear else 0.0)


# ---- The trader ---------------------------------------------------------------------------
# Built round (0, 0, 0) at the pot's middle, floor level, facing -z, then stood at HOME.

HOME = (-0.62, 0.0, 12.86)
DUSK, PLUM, PEACH, BLUSH, CREAM = (0.22, 0.27, 0.42), (0.20, 0.12, 0.24), (0.86, 0.60, 0.48), (0.72, 0.27, 0.25), (0.95, 0.82, 0.66)
WINE, OAT, MOSS = (0.36, 0.045, 0.055), (0.80, 0.66, 0.46), (0.13, 0.22, 0.12)
EYES = {"L": ((-0.137, 1.322, -0.150), 0.064), "R": ((0.140, 1.306, -0.150), 0.057)}
SIDE = {"L": -1, "R": 1}

SHOULDER = {s: (k * 0.150, 1.02, -0.03) for s, k in SIDE.items()}
ELBOW = {s: (k * 0.330, 1.235, 0.00) for s, k in SIDE.items()}
WRIST = {s: (k * 0.270, 0.872, -0.215) for s, k in SIDE.items()}
KNUCKLE = {s: (k * 0.245, 0.878, -0.285) for s, k in SIDE.items()}
CURL = {s: (k * 0.290, 0.878, -0.280) for s, k in SIDE.items()}

# Where each moving piece turns, and what carries it.
LOCAL = {
    "Body": (0, 0.96, 0.02), "Head": (0, 1.12, 0.00), "Hat": (0.01, 1.300, -0.045), "Nose": (0, 1.215, -0.200),
    "Jaw": (0, 1.085, -0.075), "LipL": (0, 1.118, -0.235), "LipR": (0, 1.118, -0.235), "Loupe": (0.205, 1.325, -0.10), "Tail": (0.325, 1.010, 0.10),
    **{f"Eye{s}": at for s, (at, _) in EYES.items()}, **{f"Lid{s}": at for s, (at, _) in EYES.items()},
    **{f"Under{s}": at for s, (at, _) in EYES.items()},
    **{f"Arm{s}": SHOULDER[s] for s in SIDE}, **{f"Fore{s}": ELBOW[s] for s in SIDE}, **{f"Hand{s}": WRIST[s] for s in SIDE},
    **{f"Point{s}": KNUCKLE[s] for s in SIDE}, **{f"Curl{s}": CURL[s] for s in SIDE},
}
PARENTS = {"Body": None, "Head": "Body", "Tail": None, "Pot": None,
           **{n: "Head" for n in ("Hat", "Nose", "Jaw", "LipL", "LipR", "Loupe", "EyeL", "EyeR", "LidL", "LidR", "UnderL", "UnderR")},
           **{f"Arm{s}": "Body" for s in SIDE}, **{f"Fore{s}": f"Arm{s}" for s in SIDE}, **{f"Hand{s}": f"Fore{s}" for s in SIDE},
           **{f"{n}{s}": f"Hand{s}" for n in ("Point", "Curl") for s in SIDE}}


def _folds(centre, reach, deep, pitch, lean=0.0):
    """Creases running side to side, fading out from `centre`."""
    centre, reach = np.array(centre, float), np.array(reach, float)

    def how(p):
        q = (p - centre) / reach
        fade = np.exp(-(q ** 2).sum(-1) * 1.6)
        wave = np.sin((p[:, 1] + lean * np.abs(p[:, 0]) + 0.006 * np.sin(p[:, 0] * 60)) * 2 * math.pi / pitch)
        return deep * fade * (np.abs(wave) ** 0.6 * np.sign(wave))
    return how


def _spots(clay, seed, count, centre, spread, size, tint, strength=0.75):
    r = random.Random(seed)
    for _ in range(count):
        a, h = r.uniform(-math.pi, math.pi), r.uniform(-1, 1)
        w = math.sqrt(1 - h * h)
        at = [centre[i] + spread[i] * (w * math.cos(a), h, w * math.sin(a))[i] for i in range(3)]
        s = size * r.uniform(0.6, 1.5)
        clay.dab(at, (s, s * r.uniform(0.7, 1.1), s), tint, strength, 0.55)
    return clay


def _stripes(axis_from, axis_to, bands):
    """Knitting: hard stripes along a line, `bands` of (until, tint)."""
    a, b = np.array(axis_from, float), np.array(axis_to, float)

    def colour(p):
        t = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 0.9999)
        out = np.zeros((len(p), 3))
        last = 0.0
        for until, tint in bands:
            out[(t >= last) & (t < until)] = tint
            last = until
        return out
    return colour


def body():
    """A neck like a sack, folded at the bottom, and a scarf somebody knitted."""
    p = Part("Body", 21)
    c = Clay(DUSK)
    c.limb([(0, 0.90, 0.03), (0, 0.98, 0.03), (0, 1.07, 0.015), (0, 1.15, -0.01)], [0.195, 0.165, 0.110, 0.095], 0.05)
    for s in (-1, 1):
        c.lump((s * 0.135, 1.005, -0.02), (0.075, 0.055, 0.07), 0.05)
    c.lump((0, 0.985, -0.10), (0.12, 0.07, 0.07), 0.05, tint=PEACH)
    c.bump(_folds((0, 1.0, 0), (0.3, 0.14, 0.3), 0.007, 0.034, 0.25))
    _spots(c, 5, 14, (0, 1.0, 0.03), (0.17, 0.08, 0.16), 0.018, PLUM, 0.5)
    mould(p, c, cell=0.011, triangles=1500)
    # Two turns round the neck, one end over the rim.
    k = Clay(WINE)
    ring = lambda y, r, dip, off: [(math.sin(a) * r * 1.10, y + dip * math.cos(a) + off * math.sin(a), -math.cos(a) * r + 0.0) for a in (2 * math.pi * i / 14 for i in range(15))]
    k.limb(ring(1.075, 0.128, -0.018, 0.012), 0.030, 0.008, smooth=2)
    k.limb(ring(1.040, 0.146, -0.022, -0.010), 0.033, 0.008, smooth=2)
    k.lump((0.075, 1.035, -0.145), (0.036, 0.040, 0.034), 0.012)
    k.limb([(0.078, 1.02, -0.150), (0.092, 0.965, -0.190), (0.100, 0.90, -0.205)], [0.026, 0.036, 0.040], 0.010, flat=((0, 0.25, 1), 0.42))
    def knit(q):
        a = np.arctan2(q[:, 0], -q[:, 2])
        out = np.where((np.floor(a * 3.2) % 3 == 0)[:, None], np.array(OAT), np.array(WINE))
        end = (q[:, 1] < 1.0) & (q[:, 2] < -0.15)
        out[end] = np.where((np.floor(q[end][:, 1] * 42) % 3 == 0)[:, None], np.array(OAT), np.array(WINE))
        return out
    k.colour = knit
    k.bump(lambda q: 0.0022 * np.sin(q[:, 1] * 420) * np.sin(np.arctan2(q[:, 0], -q[:, 2]) * 46))
    mould(p, k, "linen", cell=0.0095, triangles=2000)
    for i in range(6):
        p.tube([(0.066 + i * 0.013, 0.872, -0.207), (0.064 + i * 0.0135, 0.835, -0.212 - 0.004 * (i % 2))], 0.0042, "linen", sides=5, tint=OAT if i % 2 else WINE)
    return p


def _head_clay():
    c = Clay(DUSK)
    c.lump((0, 1.205, -0.070), (0.150, 0.100, 0.130), 0.04)
    c.limb([(0, 1.17, -0.02), (0, 1.09, 0.01)], [0.105, 0.080], 0.05)
    for s, (at, r) in EYES.items():
        k = SIDE[s]
        c.limb([(k * 0.085, 1.235, -0.080), (at[0] * 0.97, at[1] - 0.030, at[2] + 0.035)], [0.062, r * 0.90], 0.028)
        # Bags under the eyes: it has been a long week.
        c.lump((at[0] * 1.02, at[1] - r * 1.12, at[2] - 0.022), (0.046, 0.017, 0.032), 0.014, turn=(0, 0, k * -6), tint=PLUM)
        c.lump((k * 0.128, 1.118, -0.118), (0.078, 0.066, 0.082), 0.035, tint=PEACH)
    c.lump((0, 1.140, -0.165), (0.118, 0.066, 0.076), 0.035, tint=PEACH)
    c.lump((0, 1.062, -0.170), (0.108, 0.030, 0.100), 0.012, tint=(0.10, 0.02, 0.03), cut=True)
    c.bump(_folds((0, 1.262, -0.15), (0.075, 0.045, 0.10), 0.0055, 0.022, -0.35))
    return c


def head():
    p = Part("Head", 22)
    c = _head_clay()
    for s, (at, r) in EYES.items():
        k = SIDE[s]
        c.dab((k * 0.165, 1.135, -0.170), (0.050, 0.036, 0.06), BLUSH, 0.62, 0.0)
        c.dab((at[0], at[1], at[2]), r * 1.12, PLUM, 0.85, 0.8)
    _spots(c, 9, 22, (0, 1.235, -0.05), (0.150, 0.085, 0.125), 0.017, PLUM, 0.72)
    _spots(c, 4, 9, (0, 1.255, -0.06), (0.150, 0.080, 0.120), 0.011, CREAM, 0.55)
    mould(p, c, cell=0.0085, triangles=3800)
    # Two bristles on the brow that never lie flat.
    for x, y, lean in ((-0.062, 1.292, -0.018), (-0.050, 1.296, -0.004), (0.070, 1.280, 0.02)):
        p.tube([(x, y - 0.012, -0.125), (x + lean * 0.6, y + 0.014, -0.138), (x + lean * 1.8, y + 0.030, -0.142)], lambda t: 0.0030 * (1.15 - t), "skin", sides=4, tint=CREAM)
    # Strap for the loupe.
    return p


def nose():
    """Long, soft and usually in somebody's cargo."""
    p = Part("Nose", 23)
    c = Clay(DUSK)
    c.limb([(0, 1.232, -0.185), (0, 1.205, -0.238), (0, 1.160, -0.283), (0, 1.122, -0.305)], [0.040, 0.041, 0.040, 0.043], 0.02)
    for s in (-1, 1):
        c.lump((s * 0.026, 1.122, -0.300), (0.021, 0.022, 0.024), 0.014, tint=BLUSH)
        c.lump((s * 0.017, 1.093, -0.318), (0.0095, 0.018, 0.0085), 0.006, tint=(0.05, 0.02, 0.03), cut=True)
    c.dab((0, 1.112, -0.325), (0.075, 0.058, 0.065), BLUSH, 0.95, 0.15)
    c.bump(_folds((0, 1.185, -0.265), (0.10, 0.045, 0.10), 0.0042, 0.019, -0.5))
    _spots(c, 2, 5, (0, 1.20, -0.22), (0.04, 0.03, 0.05), 0.009, PLUM, 0.6)
    mould(p, c, cell=0.0070, triangles=1100)
    return p


def lip(s):
    """Half a mouth and the whisker that says what it thinks."""
    k = SIDE[s]
    p = Part("Lip" + s, 24)
    c = Clay(PLUM)
    c.limb([(k * -0.004, 1.106, -0.246), (k * 0.060, 1.098, -0.243), (k * 0.115, 1.092, -0.212), (k * 0.158, 1.100, -0.170)], [0.0165, 0.021, 0.017, 0.007], 0.01)
    c.limb([(k * 0.095, 1.096, -0.228), (k * 0.160, 1.086, -0.232), (k * 0.232, 1.045, -0.226), (k * 0.292, 1.025, -0.214), (k * 0.338, 1.052, -0.206), (k * 0.338, 1.088, -0.206), (k * 0.315, 1.086, -0.208)],
           [0.016, 0.0145, 0.0125, 0.0105, 0.0085, 0.0070, 0.0065], 0.012, tint=CREAM)
    mould(p, c, cell=0.0062, triangles=850)
    return p


def jaw():
    """Drops for a laugh or a snore. A fringe of feelers does for a beard."""
    p = Part("Jaw", 25)
    c = Clay(PEACH)
    c.lump((0, 1.052, -0.140), (0.112, 0.036, 0.098), 0.02)
    c.lump((0, 1.092, -0.150), (0.092, 0.034, 0.080), 0.010, tint=(0.13, 0.025, 0.035), cut=True)
    c.limb([(-0.100, 1.076, -0.165), (-0.062, 1.072, -0.222), (0, 1.070, -0.240), (0.062, 1.072, -0.222), (0.100, 1.076, -0.165)], [0.010, 0.013, 0.015, 0.013, 0.010], 0.008, tint=PLUM)
    c.dab((0, 1.085, -0.150), (0.090, 0.024, 0.078), (0.10, 0.02, 0.03), 1.0, 0.7)
    r = p.random
    for i in range(7):
        u = (i - 3) / 3
        x, z = 0.088 * u, -0.215 + 0.055 * u * u
        long = 0.052 - 0.020 * abs(u) + r.uniform(-0.006, 0.006)
        c.limb([(x, 1.045, z), (x * 1.10, 1.030 - long * 0.5, z - 0.014), (x * 1.12 + r.uniform(-0.006, 0.006), 1.030 - long, z - 0.004)], [0.0125, 0.0090, 0.0065], 0.010, tint=CREAM if i % 2 else PEACH)
    mould(p, c, cell=0.0068, triangles=1300)
    t = Clay((0.66, 0.22, 0.24))
    t.limb([(0, 1.058, -0.090), (0, 1.064, -0.150), (0, 1.062, -0.205)], [0.040, 0.046, 0.034], 0.01, flat=((0, 1, 0), 0.38))
    mould(p, t, cell=0.009, triangles=200)
    return p


def eye(s):
    """A marble. The pupil is a slot with round ends, so you can see which way it looks."""
    (at, r), p = EYES[s], Part("Eye" + s, 26)

    def cap(a, b, steps, swell=1.0):
        out = []
        for i in range(steps + 1):
            t = math.radians(a + (b - a) * i / steps)
            out.append((r * swell * math.sin(t), r * swell * math.cos(t)))
        return out
    with p.at(at, (-90, 0, 0)):
        p.lathe((0, 0, 0), cap(150, 47, 7), "ceramic", sides=20, bevel=0, smooth=80, tint=(0.96, 0.86, 0.66))
        p.lathe((0, 0, 0), cap(47, 41, 1, 1.004), "ceramic", sides=20, bevel=0, smooth=80, tint=(0.10, 0.075, 0.05))
        p.lathe((0, 0, 0), cap(41, 30, 1, 1.008), "ceramic", sides=20, bevel=0, smooth=80, tint=(0.36, 0.30, 0.05))
        p.lathe((0, 0, 0), cap(30, 0, 3, 1.008), "ceramic", sides=20, bevel=0, smooth=80, tint=(0.72, 0.58, 0.10))
    with p.at((at[0], at[1], at[2] - r * 0.27), (-90, 0, 0), (1.42, 1.0, 1.0)):
        p.lathe((0, 0, 0), [(q * 0.74, h * 0.785) for q, h in cap(31, 0, 3)], "rubber", sides=18, bevel=0, smooth=80, tint=(0.35, 0.35, 0.4))
    p.ball((at[0] + r * 0.30, at[1] + r * 0.36, at[2] - r * 0.90), r * 0.115, "glow", detail=1)
    return p


def _shell(p, at, r, tint, sweep, rim, turn):
    """A slice of a sphere with a fat edge: an eyelid. Its edge lies level when turn is 0."""
    b = bmesh.new()
    across, down = 14, 6
    rows = []
    for j in range(down + 1):
        a = math.radians(sweep * j / down)  # from the edge in front, up and over
        rows.append([b.verts.new((r * math.cos(t), r * math.sin(a) * math.sin(t), -r * math.cos(a) * math.sin(t)))
                     for t in (math.pi * i / across for i in range(across + 1))])
    for one, two in zip(rows, rows[1:]):
        for i in range(across):
            ring = []
            for v in (one[i], two[i], two[i + 1], one[i + 1]):
                if not any((v.co - w.co).length < 1e-6 for w in ring):
                    ring.append(v)
            if len(ring) > 2:
                b.faces.new(ring)
    bmesh.ops.remove_doubles(b, verts=b.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    if sum(f.normal.dot(f.calc_center_median()) for f in b.faces) < 0:
        bmesh.ops.reverse_faces(b, faces=b.faces)
    p.add(b, "skin", tint=tint, bevel=0, smooth=80, m=place(at, turn))
    edge = [(r * 1.0 * math.cos(t), 0, -r * 1.0 * math.sin(t)) for t in (math.pi * (0.03 + 0.94 * i / 12) for i in range(13))]
    with p.at(at, turn):
        p.tube(edge, lambda t: rim * (0.45 + 0.75 * math.sin(math.pi * t)), "skin", sides=6, bend=0, tint=tuple(x * 0.62 for x in tint))


def lid(s):
    at, r = EYES[s]
    p = Part("Lid" + s, 27)
    _shell(p, at, r * 1.085, DUSK, 170, 0.0068, (22, 0, 0))
    return p


def under(s):
    at, r = EYES[s]
    p = Part("Under" + s, 28)
    _shell(p, at, r * 1.055, tuple(0.55 * a + 0.45 * b for a, b in zip(DUSK, PEACH)), 100, 0.0060, (52, 0, 180))
    return p


def hat():
    """The lid of the pot. It is only good manners to wear it."""
    p = Part("Hat", 29)
    with p.at((0.012, 1.302, -0.045), (6, 0, -9)):
        p.lathe((0, 0, 0), [(0, -0.004), (0.100, -0.012), (0.112, -0.016), (0.122, -0.010), (0.124, 0.000), (0.114, 0.008), (0.104, 0.012), (0.096, 0.028), (0.074, 0.046),
                            (0.042, 0.058), (0.0, 0.062)], "copper", sides=26, bevel=0, base_wear=0.10)
        p.lathe((0, 0.007, 0), [(0.106, 0.0), (0.111, 0.004), (0.106, 0.009), (0.101, 0.005), (0.106, 0.0)], "brass", sides=26, bevel=0)
        p.lathe((0, 0.058, 0), [(0, 0), (0.020, 0.0), (0.022, 0.005), (0.010, 0.010), (0.009, 0.018), (0.020, 0.027), (0.022, 0.038), (0.013, 0.047), (0, 0.049)], "brass", sides=14, bevel=0)
        # A mend: a scrap of tin, five rivets, one of them missing.
        for k, (a, h, r) in enumerate(((-38, 0.031, 0.093),)):
            with p.at((math.sin(math.radians(a)) * r, h, -math.cos(math.radians(a)) * r), (40, -a, 12)):
                p.box((0, 0, 0), (0.050, 0.036, 0.004), "steel", bevel=0.0015)
                p.rivets([(x, y, -0.002) for x, y in ((-0.020, 0.012), (0.020, 0.012), (-0.020, -0.012), (0.020, -0.012))], (0, 0, -1), "brass", 0.0035, 5)
        # The hole steam comes out of, and a sprig tucked in it.
        p.tube([(0.055, 0.048, 0.02), (0.070, 0.078, 0.026), (0.098, 0.112, 0.022)], 0.0022, "leaf", sides=4)
        for i, t in enumerate((0.35, 0.55, 0.75, 1.0)):
            x, y = 0.058 + 0.040 * t, 0.052 + 0.060 * t
            for k in (-1, 1):
                p.ball((x + k * 0.010, y + 0.004, 0.024 + k * 0.005), 0.0105, "leaf", squash=(1.2, 0.35, 0.7), detail=1, turn=(k * 20, 0, k * 35 + 20))
    return p


def loupe():
    """A jeweller's glass on an arm, swung down when something is worth a second look."""
    p = Part("Loupe", 30)
    x, y, z = LOCAL["Loupe"]
    with p.at((x, y, z), (78, 0, 0)):
        p.rod((-0.004, 0, 0), 0.0135, 0.020, "brass", axis="x", sides=10)
        p.screw((0.007, 0, 0), (1, 0, 0), "brass", 0.008)
        p.tube([(0.002, 0, 0), (0.004, -0.004, -0.075), (-0.010, -0.010, -0.128)], 0.0042, "brass", sides=6, bend=0.03)
        with p.at((-0.064, -0.019, -0.137), (-90, 0, 0)):
            p.lathe((0, 0, 0), [(0.040, 0.030), (0.052, 0.010), (0.056, 0.0), (0.060, -0.006), (0.055, -0.013), (0.047, -0.010), (0.045, 0.004), (0.037, 0.026), (0.040, 0.030)], "brass", sides=22, bevel=0, base_wear=0.1)
            p.lathe((0, 0.010, 0), [(0.052, 0.0), (0.056, 0.004), (0.052, 0.009)], "copper", sides=22, bevel=0)
    return p


def _arm_colour(p):
    t = np.clip((1.16 - p[:, 1]) / 0.16, 0, 1)[:, None]
    return np.array(DUSK) * (1 - t * 0.2) + np.array(PLUM) * t * 0.2


def arm(s):
    p = Part("Arm" + s, 31)
    a, b = np.array(SHOULDER[s]), np.array(ELBOW[s])
    c = Clay(DUSK)
    c.limb([a, a + (b - a) * 0.35 + (0, 0.012, 0.006), a + (b - a) * 0.72, b], [0.052, 0.045, 0.036, 0.040], 0.02)
    c.bump(_folds(tuple(a), (0.08, 0.06, 0.08), 0.004, 0.026))
    _spots(c, 7 + SIDE[s], 6, tuple((a + b) / 2), (0.05, 0.09, 0.05), 0.014, PLUM, 0.7)
    mould(p, c, cell=0.0092, triangles=500)
    return p


def fore(s):
    """A long forearm in a knitted warmer, out at the elbow."""
    p = Part("Fore" + s, 32)
    a, b = np.array(ELBOW[s]), np.array(WRIST[s])
    c = Clay(DUSK)
    c.limb([a, a + (b - a) * 0.30, b], [0.041, 0.034, 0.027], 0.01, smooth=2)
    c.dab(tuple(a), 0.055, PLUM, 0.6, 0.3)
    mould(p, c, cell=0.0092, triangles=360)
    k = Clay(WINE)
    line = [a + (b - a) * t for t in (0.20, 0.45, 0.72, 0.965)]
    k.limb(line, [0.043, 0.044, 0.038, 0.034], 0.01, smooth=3)
    for t, r in ((0.17, 0.047), (0.22, 0.047), (0.97, 0.036)):
        q = a + (b - a) * t
        k.lump(tuple(q), r, 0.012)
    k.colour = _stripes(a, b, [(0.27, OAT), (0.40, WINE), (0.46, OAT), (0.62, WINE), (0.68, OAT), (0.86, WINE), (1.0, OAT)])
    along = (b - a) / np.linalg.norm(b - a)
    k.bump(lambda q: 0.0016 * np.sin(((q - a) @ along) * 2 * math.pi / 0.021))
    mould(p, k, "linen", cell=0.0085, triangles=1000)
    return p


def _finger(c, points, radii, tip):
    c.limb(points, radii, 0.010)
    c.lump(points[-1], (radii[-1] * 1.28, radii[-1] * 1.05, radii[-1] * 1.35), 0.008, tint=tip)


def hand(s):
    """Palm and thumb. The pointing finger and the other two are models of their own."""
    k = SIDE[s]
    p = Part("Hand" + s, 33)
    w = np.array(WRIST[s])
    c = Clay(DUSK)
    c.limb([w, (k * 0.268, 0.880, -0.262)], [0.028, 0.030], 0.02)
    c.lump((k * 0.268, 0.877, -0.262), (0.045, 0.024, 0.040), 0.020)
    c.lump((k * 0.266, 0.862, -0.262), (0.034, 0.014, 0.032), 0.012, tint=PEACH)
    _finger(c, [(k * 0.240, 0.872, -0.236), (k * 0.196, 0.868, -0.262), (k * 0.182, 0.838, -0.304)], [0.021, 0.0155, 0.0135], PEACH)
    c.dab((k * 0.268, 0.900, -0.262), (0.03, 0.02, 0.03), PLUM, 0.5, 0.2)
    mould(p, c, cell=0.0070, triangles=760)
    return p


def point(s):
    k = SIDE[s]
    p = Part("Point" + s, 34)
    a = np.array(KNUCKLE[s])
    c = Clay(DUSK)
    _finger(c, [a, a + (k * -0.004, 0.017, -0.052), a + (k * -0.008, -0.004, -0.103), a + (k * -0.008, -0.052, -0.130)], [0.0185, 0.0150, 0.0145, 0.0130], PEACH)
    c.lump(a + (k * -0.004, 0.017, -0.052), 0.017, 0.012, tint=PLUM)
    mould(p, c, cell=0.0066, triangles=430)
    if s == "L":
        # A thimble, for tapping. It was somebody's front door once.
        with p.at(a + (k * -0.008, -0.036, -0.123), (150, 0, 0)):
            p.lathe((0, 0, 0), [(0.0195, -0.010), (0.0205, -0.006), (0.0190, -0.003), (0.0175, 0.018), (0.0120, 0.026), (0, 0.028)], "brass", sides=14, bevel=0, base_wear=0.15)
    return p


def curl(s):
    k = SIDE[s]
    p = Part("Curl" + s, 35)
    a = np.array(CURL[s])
    c = Clay(DUSK)
    for dx, dz, long in ((-0.006, 0.0, 1.0), (0.024, 0.012, 0.86)):
        q = a + (k * dx, 0, dz)
        c.limb([q, q + (k * (0.006 + dx * 0.5), 0.016, -0.050 * long), q + (k * (0.010 + dx), -0.006, -0.100 * long), q + (k * (0.010 + dx), -0.054, -0.124 * long)],
               [0.0175, 0.0145, 0.0140, 0.0125], 0.006)
        c.lump(q + (k * (0.010 + dx), -0.054, -0.124 * long), (0.0165, 0.0135, 0.0170), 0.008, tint=PEACH)
        c.lump(q + (k * (0.006 + dx * 0.5), 0.016, -0.050 * long), 0.0165, 0.012, tint=PLUM)
    mould(p, c, cell=0.0066, triangles=760)
    if s == "R":
        q = a + (k * 0.000, 0.012, -0.034)
        p.lathe(q, [(0.0165, -0.004), (0.0195, -0.002), (0.0195, 0.002), (0.0165, 0.004)], "gilt", sides=12, turn=(80, 0, 0), bevel=0)
        p.ball(q + (0, 0.021, 0.002), 0.0075, "enamel_blue", detail=1)
    return p


def tail():
    """What does not fit comes out of the spout."""
    p = Part("Tail", 36)
    x, y, z = LOCAL["Tail"]
    c = Clay(DUSK)
    c.limb([(x - 0.045, y - 0.075, z), (x, y, z), (x + 0.030, y + 0.070, z - 0.01), (x + 0.018, y + 0.135, z - 0.02), (x - 0.030, y + 0.160, z - 0.03), (x - 0.050, y + 0.125, z - 0.035)],
           [0.027, 0.026, 0.022, 0.018, 0.014, 0.010], 0.01)
    c.lump((x - 0.050, y + 0.120, z - 0.035), (0.014, 0.016, 0.014), 0.01, tint=CREAM)
    c.dab((x - 0.040, y + 0.14, z - 0.035), 0.040, CREAM, 0.9, 0.5)
    c.bump(lambda q: 0.0018 * np.sin(q[:, 1] * 330 + q[:, 0] * 120))
    _spots(c, 3, 6, (x, y + 0.06, z), (0.03, 0.06, 0.03), 0.012, PLUM, 0.7)
    mould(p, c, cell=0.0075, triangles=560)
    return p


def pot():
    """The present address: a stockpot, riveted, soldered, let down over a small fire."""
    p = Part("Pot", 37)
    r = 0.265
    p.lathe((0, 0, 0), [(0, 0.30), (0.150, 0.30), (0.215, 0.325), (0.252, 0.385), (r, 0.47), (r, 0.70), (0.256, 0.80), (0.232, 0.880), (0.212, 0.925), (0.212, 0.945), (0.226, 0.958),
                        (0.236, 0.970), (0.232, 0.982), (0.218, 0.984), (0.204, 0.972), (0.198, 0.940), (0.198, 0.80)], "copper", sides=36, bevel=0)
    for y, q in ((0.47, r + 0.001), (0.715, r + 0.001)):
        p.lathe((0, y, 0), [(q, -0.016), (q + 0.007, -0.013), (q + 0.007, 0.013), (q, 0.016)], "brass", sides=36, bevel=0)
        p.rivets([(math.sin(a) * (q + 0.007), y, math.cos(a) * (q + 0.007)) for a in (2 * math.pi * i / 18 for i in range(18))], (0, 0, -1), "copper", 0.001, 4) if False else None
        for i in range(20):
            a = 2 * math.pi * (i + 0.5) / 20
            p.rivets([(math.sin(a) * (q + 0.007), y, math.cos(a) * (q + 0.007))], (math.sin(a), 0, math.cos(a)), "brass", 0.0085, 6)
    # Ears to lift it by, though nobody has lately.
    for a in (-62, 62):
        s, c = math.sin(math.radians(a)), -math.cos(math.radians(a))
        with p.at((s * 0.246, 0.850, c * 0.246), (0, -a, 0)):
            p.box((0, 0, 0.0), (0.075, 0.045, 0.012), "brass", bevel=0.003, turn=(-14, 0, 0))
            p.tube([(-0.040, 0.004, -0.004), (-0.048, -0.002, -0.034), (-0.040, -0.052, -0.044), (0.040, -0.052, -0.044), (0.048, -0.002, -0.034), (0.040, 0.004, -0.004)], 0.0075, "brass", sides=8, bend=0.03)
    # A patch, badly soldered, over the hole the last tenant left.
    with p.at((0.115, 0.60, -0.240), (0, -25.5, 8)):
        p.slab(round_rect(0, 0, 0.120, 0.095, 0.012, 3), 0.007, "steel", at=(0, 0, -0.008), bevel=0.002)
        p.rivets([(x, y, -0.008) for x in (-0.048, 0, 0.048) for y in (-0.036, 0.036)], (0, 0, -1), "steel", 0.0065, 6)
    # The spout it cannot get its tail out of.
    p.tube([(0.195, 0.72, 0.085), (0.262, 0.80, 0.10), (0.285, 0.90, 0.10), (0.325, 1.010, 0.10)], lambda t: 0.052 - 0.016 * t, "copper", sides=14, bend=0.05)
    with p.at((0.325, 1.010, 0.10), (0, 0, -20)):
        p.lathe((0, 0, 0), [(0.030, -0.004), (0.037, -0.010), (0.044, 0.0), (0.040, 0.008), (0.029, 0.006), (0.027, -0.03)], "brass", sides=16, bevel=0)
    # Legs and the fire basket.
    for a in (45, 135, 225, 315):
        s, c = math.sin(math.radians(a)), math.cos(math.radians(a))
        p.tube([(s * 0.20, 0.36, c * 0.20), (s * 0.245, 0.25, c * 0.245), (s * 0.215, 0.10, c * 0.215), (s * 0.235, 0.0, c * 0.235)], lambda t: 0.019 - 0.005 * t, "iron", sides=8, bend=0.06)
        p.ball((s * 0.237, 0.012, c * 0.237), 0.024, "iron", squash=(1, 0.6, 1), detail=1)
    p.lathe((0, 0.10, 0), [(0, 0), (0.12, 0.0), (0.165, 0.03), (0.175, 0.085), (0.182, 0.085), (0.172, 0.022), (0.12, -0.008), (0, -0.008)], "iron", sides=18, bevel=0)
    for i in range(16):
        a, d = p.random.uniform(0, 6.28), 0.135 * math.sqrt(p.random.random())
        hot = i % 3 != 0
        p.ball((math.sin(a) * d, 0.135 + p.random.uniform(-0.01, 0.028), math.cos(a) * d), p.random.uniform(0.022, 0.036), "glow" if hot else "soil",
               squash=(1, 0.75, 1), detail=1, tint=(1.0, 0.16, 0.02) if hot else (0.7, 0.6, 0.6), turn=(p.random.uniform(0, 90), 0, p.random.uniform(0, 90)))
    return p


TRADER = {"Pot": pot, "Body": body, "Head": head, "Nose": nose, "LipL": lambda: lip("L"), "LipR": lambda: lip("R"), "Jaw": jaw, "Hat": hat, "Loupe": loupe, "Tail": tail,
          **{n + s: (lambda f=f, s=s: f(s)) for n, f in (("Eye", eye), ("Lid", lid), ("Under", under), ("Arm", arm), ("Fore", fore), ("Hand", hand), ("Point", point), ("Curl", curl)) for s in SIDE}}


def trader():
    """Every piece of the trader, stood where the game wants it."""
    out = {}
    for name, make in TRADER.items():
        small = make()
        shift = Matrix.Translation(Vector(HOME))
        bmesh.ops.transform(small.bm, matrix=shift, verts=small.bm.verts)
        small.name = "Trader " + name.lower()
        out[name] = small
    return out


# ---- What it feels ------------------------------------------------------------------------
# Every pose is part -> (euler degrees the way Unity applies them, offset in metres), both on
# top of how the part was built, in its parent's frame. Arms are easier to say as "put the
# hand there", so `_reach` works the three angles out.


def _frame(a, b):
    """A rotation whose first axis is a and whose second leans towards b."""
    a = Vector(a).normalized()
    c = a.cross(Vector(b)).normalized()
    return Matrix((a, c.cross(a), c)).transposed()


def euler(m):
    """Matrix to Unity's degrees (z, then x, then y)."""
    x = math.asin(max(-1, min(1, -m[1][2])))
    return tuple(round(math.degrees(v), 1) for v in (x, math.atan2(m[0][2], m[2][2]), math.atan2(m[1][0], m[1][1])))


def _reach(pose, s, to, elbow, forward=(0, -0.05, -1), back=(0, 1, 0)):
    """Put a wrist at `to` (trader's own frame), elbow leaning towards `elbow`."""
    tilt, shift = pose.get("Body", ((0, 0, 0), (0, 0, 0)))
    pivot = Vector(LOCAL["Body"])
    carry = kit.turned(tilt).to_3x3()
    shoulder, bend, wrist = (Vector(v[s]) for v in (SHOULDER, ELBOW, WRIST))
    start = carry @ (shoulder - pivot) + pivot + Vector(shift)
    upper, lower = bend - shoulder, wrist - bend
    line = Vector(to) - start
    far = min(line.length, (upper.length + lower.length) * 0.999)
    line.normalize()
    lean = Vector(elbow) - line * Vector(elbow).dot(line)
    lean.normalize()
    along = (upper.length ** 2 - lower.length ** 2 + far ** 2) / (2 * far)
    high = math.sqrt(max(0, upper.length ** 2 - along ** 2))
    new_upper = line * along + lean * high
    new_lower = line * far - new_upper
    a = _frame(new_upper, new_lower) @ _frame(upper, lower).transposed()
    f = _frame(new_lower, -new_upper) @ _frame(lower, -upper).transposed()
    h = _frame(forward, back) @ _frame((0, 0, -1), (0, 1, 0)).transposed()
    zero = (0, 0, 0)
    pose[f"Arm{s}"] = (euler(carry.transposed() @ a), zero)
    pose[f"Fore{s}"] = (euler(a.transposed() @ f), zero)
    pose[f"Hand{s}"] = (euler(f.transposed() @ h), zero)


def _pose(arms, **parts):
    pose = {n: (v if isinstance(v[0], tuple) else (v, (0, 0, 0))) for n, v in parts.items()}
    for s, how in arms.items():
        _reach(pose, s, **how)
    return pose


def _face(lids=(0, 0), brow=(0, 0), unders=(0, 0), smile=0, open=0, nose=(0, 0, 0), eyes=(0, 0)):
    """Lids: + opens, - shuts. Brow: + cross, - soft. Smile: degrees the corners rise."""
    smile = smile if isinstance(smile, tuple) else (smile, smile)
    return {"LidL": (lids[0], 0, -brow[0]), "LidR": (lids[1], 0, brow[1]), "UnderL": (-unders[0], 0, 0), "UnderR": (-unders[1], 0, 0),
            "LipL": (0, 0, -smile[0]), "LipR": (0, 0, smile[1]), "Jaw": (-open, 0, 0), "Nose": nose,
            "EyeL": (eyes[0], eyes[1], 0), "EyeR": (eyes[0], eyes[1], 0)}


REST = {s: dict(to=WRIST[s], elbow=(SIDE[s] * 0.6, 1, 0.1)) for s in SIDE}

POSES = {
    # Elbows up, hands on the counter, one lid lower than the other.
    "idle": _pose(REST, **_face(lids=(0, -12), smile=(2, 7)), Head=(0, 0, -3)),
    # Down come the glass and the long nose.
    "interested": _pose({"L": dict(to=(-0.235, 0.95, -0.30), elbow=(-1, 0.6, 0.2), forward=(0.7, 0.35, -0.7), back=(-0.5, 0.8, 0)), "R": dict(to=(0.30, 0.872, -0.235), elbow=(1, 1, 0.1))},
                        Body=((-13, 0, 0), (0, 0.02, -0.02)), Head=((4, 6, 9), (0, 0.015, -0.03)), Loupe=(-78, 0, 0), Hat=(-3, 0, -4),
                        **_face(lids=(24, 20), brow=(-4, -6), smile=(7, 13), nose=(24, 0, 0), eyes=(-6, 0))),
    "delighted": _pose({s: dict(to=(SIDE[s] * 0.335, 1.215, -0.20), elbow=(SIDE[s], -0.9, 0.1), forward=(SIDE[s] * 0.35, 1, -0.1), back=(0, 0.1, 1)) for s in SIDE},
                       Body=((3, 0, 0), (0, 0.03, 0)), Head=((11, 0, 6), (0, 0.02, 0)), Hat=((4, 0, 14), (0.01, 0.045, 0.01)), Tail=(0, 0, 25),
                       **_face(lids=(24, 24), brow=(-13, -13), unders=(34, 34), smile=33, open=27, nose=(14, 0, 0)),
                       PointL=(28, 0, 0), PointR=(28, 0, 0), CurlL=(22, 0, 0), CurlR=(22, 0, 0)),
    # Arms shut, eyes sideways, chin up, whiskers down.
    "offended": _pose({"L": dict(to=(0.105, 0.985, -0.245), elbow=(-1, -0.2, -0.2), forward=(1, 0.10, 0.1), back=(0, 0.35, -1)),
                       "R": dict(to=(-0.105, 1.025, -0.275), elbow=(1, -0.2, -0.2), forward=(-1, 0.10, 0.1), back=(0, 0.35, -1))},
                      Body=((5, 0, 0), (0, -0.01, 0.02)), Head=((9, -24, -6), (0, 0.0, 0.02)), Hat=((-9, 0, 3), (0, -0.012, -0.015)), Tail=(0, 0, -30),
                      **_face(lids=(-14, -14), brow=(24, 24), unders=(16, 16), smile=-27, nose=(20, 0, 0), eyes=(-2, 34))),
    # One finger at a time, eyes on the goods, lips moving.
    "counting": _pose({"L": dict(to=(-0.225, 1.02, -0.300), elbow=(-1, -0.1, 0.2), forward=(0.15, 1, -0.15), back=(0.1, 0.1, 1)), "R": dict(to=(0.02, 0.955, -0.315), elbow=(1, 0.3, 0), forward=(-0.95, 0.35, -0.1), back=(0.2, 0.7, -0.6))},
                      Body=((-6, 0, 0), (0, 0, 0)), Head=((-5, 14, 7), (0, 0, 0)), Loupe=(-78, 0, 0),
                      **_face(lids=(-8, 4), brow=(8, 4), unders=(12, 0), smile=(-6, 3), open=7, eyes=(-20, 12)),
                      PointL=(30, 0, 0), CurlL=(-62, 0, 0), PointR=(14, 0, 0), CurlR=(-80, 0, 0)),
    # Down in the warm with the lid nearly on.
    "asleep": _pose({"L": dict(to=(-0.255, 0.862, -0.235), elbow=(-1, 0.05, 0.1)), "R": dict(to=(0.285, 0.862, -0.235), elbow=(1, 0.05, 0.1))},
                    Body=((-10, 0, 0), (0, -0.085, 0)), Head=((-17, 0, 17), (0, -0.045, -0.02)), Hat=((-30, 0, 6), (0.0, 0.0, -0.045)), Tail=(0, 0, -45),
                    **_face(lids=(-46, -46), brow=(-8, -8), smile=(-9, -9), open=17, nose=(-6, 0, 0))),
}
