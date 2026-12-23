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
    verts, rings = clay.mesh(cell)
    mesh = bpy.data.meshes.new("Clay")
    mesh.from_pydata(verts.tolist(), [], rings)
    b = bmesh.new()
    if triangles and triangles < len(rings) * 2:
        thing = bpy.data.objects.new("Clay", mesh)
        bpy.context.scene.collection.objects.link(thing)
        thin = thing.modifiers.new("Thin", "DECIMATE")
        thin.ratio = triangles / (len(rings) * 2)
        b.from_object(thing, bpy.context.evaluated_depsgraph_get())
        bpy.data.objects.remove(thing)
    else:
        b.from_mesh(mesh)
    bpy.data.meshes.remove(mesh)
    faces = len(part.bm.faces)
    paint(part, b, surface, clay.colour, smooth=smooth)
    # Wrapped from the front wherever the front can be seen, so the skin has few seams.
    part.bm.faces.ensure_lookup_table()
    for face in part.bm.faces[faces:]:
        n = face.normal if face.normal.length > 0.5 else face.calc_center_median()
        u, v = (0, 1) if abs(n.z) > 0.38 else (2, 1) if abs(n.x) > abs(n.y) else (0, 2)
        for loop in face.loops:
            loop[part.uv].uv = (loop.vert.co[u], loop.vert.co[v])


def paint(part, shape, surface, colour, wear=None, **how):
    """`part.add`, but `colour(points)` gives each corner its own tint."""
    shape.verts.ensure_lookup_table()
    tints = colour(np.array([v.co[:] for v in shape.verts]))
    worn = wear(np.array([v.co[:] for v in shape.verts])) if wear else None
    verts, faces = len(part.bm.verts), len(part.bm.faces)
    how.setdefault("smooth", 180)
    part.add(shape, surface, bevel=0, **how)
    part.bm.verts.index_update()
    part.bm.normal_update()
    part.bm.faces.ensure_lookup_table()
    for face in part.bm.faces[faces:]:
        for loop in face.loops:
            i = loop.vert.index - verts
            c = tints[i]
            loop[part.colour] = (c[0], c[1], c[2], worn[i] if wear else 0.0)


# ---- The trader ---------------------------------------------------------------------------
# Built round (0, 0, 0) at the pot's middle, floor level, facing -z, then stood at HOME.

HOME = (-0.64, 0.0, 12.82)
GROWN = 1.36  # built life-size, then scaled about the counter's top so the face reads from the door
SINK = 0.040  # and its head settled a little lower
DUSK, PLUM, PEACH, BLUSH, CREAM = (0.36, 0.37, 0.66), (0.23, 0.10, 0.28), (0.98, 0.70, 0.60), (0.72, 0.27, 0.25), (1.0, 0.90, 0.74)
WINE, OAT, MOSS = (0.36, 0.045, 0.055), (0.80, 0.66, 0.46), (0.13, 0.22, 0.12)
EYES = {"L": ((-0.137, 1.322, -0.150), 0.064), "R": ((0.140, 1.306, -0.150), 0.057)}
SIDE = {"L": -1, "R": 1}

SHOULDER = {s: (k * 0.150, 1.02, -0.03) for s, k in SIDE.items()}
ELBOW = {s: (k * 0.330, 1.235, 0.00) for s, k in SIDE.items()}
WRIST = {s: (k * 0.270, 0.872, -0.095) for s, k in SIDE.items()}
KNUCKLE = {s: (k * 0.245, 0.878, -0.165) for s, k in SIDE.items()}
CURL = {s: (k * 0.290, 0.878, -0.160) for s, k in SIDE.items()}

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
        return deep * fade * wave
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
    c.bump(_folds((0, 1.0, 0), (0.3, 0.14, 0.3), 0.0048, 0.044, 0.25))
    _spots(c, 5, 14, (0, 1.0, 0.03), (0.17, 0.08, 0.16), 0.018, PLUM, 0.5)
    mould(p, c, cell=0.0100, triangles=1500)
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
    mould(p, k, "linen", cell=0.0095, triangles=1250)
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
        c.lump((at[0] * 0.99, at[1] - r * 1.05, at[2] - 0.006), (0.050, 0.020, 0.040), 0.022, turn=(0, 0, k * -8), tint=tuple(0.5 * a + 0.5 * b for a, b in zip(DUSK, PLUM)))
        c.lump((k * 0.130, 1.112, -0.090), (0.072, 0.058, 0.080), 0.05, tint=PEACH)
    # One broad soft muzzle, like something that grazes underwater.
    c.lump((0, 1.132, -0.140), (0.158, 0.064, 0.102), 0.045, tint=PEACH)
    c.lump((0, 1.062, -0.170), (0.108, 0.030, 0.100), 0.012, tint=(0.10, 0.02, 0.03), cut=True)
    # The dark of the mouth, hidden until the jaw drops.
    c.dab((0, 1.035, -0.150), (0.150, 0.058, 0.130), (0.05, 0.010, 0.016), 1.0, 0.9)
    c.bump(_folds((0, 1.262, -0.15), (0.075, 0.045, 0.10), 0.0034, 0.027, -0.35))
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
    mould(p, c, cell=0.0080, triangles=3900)
    return p


def nose():
    """Long, soft and usually in somebody's cargo."""
    p = Part("Nose", 23)
    c = Clay(DUSK)
    c.limb([(0, 1.250, -0.170), (0, 1.222, -0.222), (0, 1.186, -0.262)], [0.046, 0.050, 0.044], 0.02, flat=((0, 0.6, -0.8), 0.72))
    for s in (-1, 1):
        # Two flared wings, wider than the bridge: a snout, not a bulb.
        c.lump((s * 0.036, 1.168, -0.266), (0.036, 0.024, 0.026), 0.022, turn=(0, 0, s * -24), tint=PLUM)
        c.lump((s * 0.037, 1.158, -0.290), (0.0165, 0.0095, 0.016), 0.007, turn=(0, 0, s * -30), tint=(0.03, 0.01, 0.02), cut=True)
    c.lump((0, 1.160, -0.272), (0.020, 0.020, 0.020), 0.014, tint=BLUSH)
    c.bump(_folds((0, 1.218, -0.225), (0.10, 0.030, 0.10), 0.0026, 0.025, -0.35))
    mould(p, c, cell=0.0060, triangles=1700)
    return p


def lip(s):
    """Half a mouth and the whisker that says what it thinks."""
    k = SIDE[s]
    p = Part("Lip" + s, 24)
    c = Clay(PLUM)
    c.limb([(k * -0.004, 1.100, -0.246), (k * 0.055, 1.094, -0.244), (k * 0.108, 1.097, -0.216), (k * 0.150, 1.118, -0.172)], [0.0165, 0.021, 0.017, 0.007], 0.01)
    c.limb([(k * 0.095, 1.096, -0.228), (k * 0.160, 1.086, -0.232), (k * 0.232, 1.045, -0.226), (k * 0.292, 1.025, -0.214), (k * 0.338, 1.052, -0.206), (k * 0.338, 1.088, -0.206), (k * 0.315, 1.086, -0.208)],
           [0.016, 0.0145, 0.0125, 0.0105, 0.0085, 0.0070, 0.0065], 0.012, tint=CREAM)
    mould(p, c, cell=0.0062, triangles=560)
    return p


def jaw():
    """Drops for a laugh or a snore."""
    p = Part("Jaw", 25)
    c = Clay(PEACH)
    c.lump((0, 1.052, -0.140), (0.112, 0.036, 0.098), 0.02)
    c.lump((0, 1.092, -0.150), (0.092, 0.034, 0.080), 0.010, tint=(0.13, 0.025, 0.035), cut=True)
    c.limb([(-0.100, 1.076, -0.165), (-0.062, 1.072, -0.222), (0, 1.070, -0.240), (0.062, 1.072, -0.222), (0.100, 1.076, -0.165)], [0.010, 0.013, 0.015, 0.013, 0.010], 0.008, tint=PLUM)
    c.dab((0, 1.085, -0.150), (0.090, 0.024, 0.078), (0.10, 0.02, 0.03), 1.0, 0.7)
    mould(p, c, cell=0.0068, triangles=850)
    t = Clay((0.66, 0.22, 0.24))
    t.limb([(0, 1.058, -0.090), (0, 1.064, -0.150), (0, 1.062, -0.205)], [0.040, 0.046, 0.034], 0.01, flat=((0, 1, 0), 0.38))
    mould(p, t, cell=0.009, triangles=120)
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
        p.lathe((0, 0, 0), cap(172, 52, 8), "ceramic", sides=24, bevel=0, smooth=80, tint=(0.96, 0.86, 0.66))
        p.lathe((0, 0, 0), cap(52, 46, 1, 1.004), "ceramic", sides=24, bevel=0, smooth=80, tint=(0.10, 0.075, 0.05))
        p.lathe((0, 0, 0), cap(46, 34, 1, 1.008), "ceramic", sides=24, bevel=0, smooth=80, tint=(0.36, 0.30, 0.05))
        p.lathe((0, 0, 0), cap(34, 0, 3, 1.008), "ceramic", sides=24, bevel=0, smooth=80, tint=(0.72, 0.58, 0.10))
    # The pupil lies on the ball like paint, so that it can slide under a lid.
    b = bmesh.new()
    rings = [[b.verts.new((0, 0, -r * 1.022))]]
    for q in (0.5, 1.0):
        ring = []
        for k in range(20):
            t = 2 * math.pi * k / 20
            way = Vector((math.tan(math.radians(27 * q)) * math.cos(t), math.tan(math.radians(18.5 * q)) * math.sin(t), -1)).normalized()
            ring.append(b.verts.new(way * r * 1.022))
        rings.append(ring)
    for k in range(20):
        j = (k + 1) % 20
        b.faces.new((rings[0][0], rings[1][j], rings[1][k]))
        b.faces.new((rings[1][k], rings[1][j], rings[2][j], rings[2][k]))
    b.normal_update()
    if b.faces[:][0].normal.z > 0:
        bmesh.ops.reverse_faces(b, faces=b.faces)
    p.add(b, "rubber", m=place(at), bevel=0, smooth=80, tint=(0.35, 0.35, 0.4))
    p.ball((at[0] + r * 0.29, at[1] + r * 0.35, at[2] - r * 0.87), r * 0.085, "glow", detail=1)
    return p


def _shell(p, at, r, tint, sweep, rim, turn):
    """A slice of a sphere with a fat edge: an eyelid. Its edge lies level when turn is 0."""
    b = bmesh.new()
    across, down = 14, 8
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
        p.tube(edge, lambda t: rim * (0.45 + 0.75 * math.sin(math.pi * t)), "skin", sides=6, bend=0, tint=tuple(x * 0.42 for x in PLUM))


def lid(s):
    at, r = EYES[s]
    p = Part("Lid" + s, 27)
    _shell(p, at, r * 1.110, DUSK, 170, 0.0082, (22, 0, 0))
    return p


def under(s):
    at, r = EYES[s]
    p = Part("Under" + s, 28)
    _shell(p, at, r * 1.080, tuple(0.55 * a + 0.45 * b for a, b in zip(DUSK, PEACH)), 100, 0.0060, (-50, 0, 180))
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
        p.tube([(-0.050, 0.048, 0.03), (-0.064, 0.078, 0.036), (-0.092, 0.112, 0.032)], 0.0022, "leaf", sides=4)
        for i, t in enumerate((0.35, 0.55, 0.75, 1.0)):
            x, y = -0.052 - 0.040 * t, 0.052 + 0.060 * t
            for k in (-1, 1):
                p.ball((x + k * 0.010, y + 0.004, 0.034 + k * 0.005), 0.0105, "leaf", squash=(1.2, 0.35, 0.7), detail=1, turn=(k * 20, 0, k * 35 + 20))
    return p


def loupe():
    """A jeweller's glass on an arm, swung down when something is worth a second look."""
    p = Part("Loupe", 30)
    x, y, z = LOCAL["Loupe"]
    with p.at((x, y, z), (132, 0, 0)):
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
    c.bump(_folds(tuple(a), (0.08, 0.06, 0.08), 0.0028, 0.034))
    _spots(c, 7 + SIDE[s], 6, tuple((a + b) / 2), (0.05, 0.09, 0.05), 0.014, PLUM, 0.7)
    mould(p, c, cell=0.0092, triangles=330)
    return p


def fore(s):
    """A long forearm in a knitted warmer, out at the elbow."""
    p = Part("Fore" + s, 32)
    a, b = np.array(ELBOW[s]), np.array(WRIST[s])
    c = Clay(DUSK)
    c.limb([a, a + (b - a) * 0.30, b], [0.041, 0.034, 0.027], 0.01, smooth=2)
    c.dab(tuple(a), 0.055, PLUM, 0.6, 0.3)
    mould(p, c, cell=0.0092, triangles=200)
    k = Clay(WINE)
    line = [a + (b - a) * t for t in (0.20, 0.45, 0.72, 0.965)]
    k.limb(line, [0.043, 0.044, 0.038, 0.034], 0.01, smooth=3)
    for t, r in ((0.17, 0.047), (0.22, 0.047), (0.97, 0.036)):
        q = a + (b - a) * t
        k.lump(tuple(q), r, 0.012)
    k.colour = _stripes(a, b, [(0.27, OAT), (0.40, WINE), (0.46, OAT), (0.62, WINE), (0.68, OAT), (0.86, WINE), (1.0, OAT)])
    along = (b - a) / np.linalg.norm(b - a)
    k.bump(lambda q: 0.0016 * np.sin(((q - a) @ along) * 2 * math.pi / 0.021))
    mould(p, k, "linen", cell=0.0085, triangles=640)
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
    c.limb([w, (k * 0.268, 0.880, -0.142)], [0.028, 0.030], 0.02)
    c.lump((k * 0.268, 0.877, -0.142), (0.045, 0.024, 0.040), 0.020)
    c.lump((k * 0.266, 0.862, -0.142), (0.034, 0.014, 0.032), 0.012, tint=PEACH)
    _finger(c, [(k * 0.240, 0.872, -0.116), (k * 0.196, 0.868, -0.142), (k * 0.182, 0.838, -0.184)], [0.021, 0.0155, 0.0135], PEACH)
    c.dab((k * 0.268, 0.900, -0.142), (0.03, 0.02, 0.03), PLUM, 0.5, 0.2)
    mould(p, c, cell=0.0070, triangles=520)
    return p


def point(s):
    k = SIDE[s]
    p = Part("Point" + s, 34)
    a = np.array(KNUCKLE[s])
    c = Clay(DUSK)
    _finger(c, [a, a + (k * -0.004, 0.017, -0.052), a + (k * -0.008, -0.004, -0.103), a + (k * -0.008, -0.052, -0.130)], [0.0185, 0.0150, 0.0145, 0.0130], PEACH)
    c.lump(a + (k * -0.004, 0.017, -0.052), 0.017, 0.012, tint=PLUM)
    mould(p, c, cell=0.0066, triangles=300)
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
    mould(p, c, cell=0.0066, triangles=520)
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
    mould(p, c, cell=0.0075, triangles=400)
    return p


def pot():
    """The present address: a stockpot, riveted, soldered, let down over a small fire."""
    p = Part("Pot", 37)
    r = 0.265
    p.lathe((0, 0, 0), [(0, 0.30), (0.150, 0.30), (0.215, 0.325), (0.252, 0.385), (r, 0.47), (r, 0.70), (0.256, 0.80), (0.232, 0.880), (0.212, 0.925), (0.212, 0.945), (0.226, 0.958),
                        (0.236, 0.970), (0.232, 0.982), (0.218, 0.984), (0.204, 0.972), (0.198, 0.940), (0.198, 0.80)], "copper", sides=30, bevel=0)
    for y, q in ((0.47, r + 0.001), (0.715, r + 0.001)):
        p.lathe((0, y, 0), [(q, -0.016), (q + 0.007, -0.013), (q + 0.007, 0.013), (q, 0.016)], "brass", sides=30, bevel=0)
        for i in range(16):
            a = 2 * math.pi * (i + 0.5) / 16
            p.rivets([(math.sin(a) * (q + 0.007), y, math.cos(a) * (q + 0.007))], (math.sin(a), 0, math.cos(a)), "brass", 0.0085, 6)
    # Ears to lift it by, though nobody has lately.
    for a in (-33, 33):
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
    for i in range(9):
        a, d = p.random.uniform(0, 6.28), 0.135 * math.sqrt(p.random.random())
        hot = i % 3 != 0
        p.ball((math.sin(a) * d, 0.135 + p.random.uniform(-0.01, 0.028), math.cos(a) * d), p.random.uniform(0.022, 0.036), "glow" if hot else "soil",
               squash=(1, 0.75, 1), detail=1, tint=(1.0, 0.16, 0.02) if hot else (0.7, 0.6, 0.6), turn=(p.random.uniform(0, 90), 0, p.random.uniform(0, 90)))
    return p


TRADER = {"Pot": pot, "Body": body, "Head": head, "Nose": nose, "LipL": lambda: lip("L"), "LipR": lambda: lip("R"), "Jaw": jaw, "Hat": hat, "Loupe": loupe, "Tail": tail,
          **{n + s: (lambda f=f, s=s: f(s)) for n, f in (("Eye", eye), ("Lid", lid), ("Under", under), ("Arm", arm), ("Fore", fore), ("Hand", hand), ("Point", point), ("Curl", curl)) for s in SIDE}}


HEAD_PIECES = ("Head", "Hat", "Nose", "Jaw", "LipL", "LipR", "Loupe", "EyeL", "EyeR", "LidL", "LidR", "UnderL", "UnderR")


def _world(name, q):
    """From the trader's own frame to the room's."""
    x, y, z = q
    y -= SINK if name in HEAD_PIECES else 0
    if name == "Pot" and y < 0.47:  # its feet stay on the floor
        return (HOME[0] + x * GROWN, y * (0.8 + GROWN * (0.47 - 0.8)) / 0.47, HOME[2] + z * GROWN * 0.84)
    if name in ("Pot", "Body"):  # a little shallower, to fit behind the counter
        z *= 0.84
    return (HOME[0] + x * GROWN, 0.8 + (y - 0.8) * GROWN, HOME[2] + z * GROWN)


def _grown(name):
    p = TRADER[name]()
    p.name = _file(name)
    for v in p.bm.verts:
        v.co = _world(name, v.co)
    for face in p.bm.faces:  # a texture tile stays a metre
        for loop in face.loops:
            loop[p.uv].uv = loop[p.uv].uv * GROWN
    p.bm.normal_update()
    return p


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
    return {"LidL": (lids[0], 0, -brow[0]), "LidR": (lids[1], 0, brow[1]), "UnderL": (unders[0], 0, 0), "UnderR": (unders[1], 0, 0),
            "LipL": (0, 0, -smile[0]), "LipR": (0, 0, smile[1]), "Jaw": (-open, 0, 0), "Nose": nose,
            "EyeL": (eyes[0], eyes[1], 0), "EyeR": (eyes[0], eyes[1], 0)}


REST = {s: dict(to=WRIST[s], elbow=(SIDE[s] * 0.6, 1, 0.1)) for s in SIDE}

POSES = {
    # Elbows up, hands on the counter, one lid lower than the other.
    "idle": _pose(REST, **_face(lids=(0, -12), smile=(2, 7)), Head=(0, 0, -3)),
    # Down come the glass and the long nose.
    "interested": _pose({"L": dict(to=(-0.235, 0.95, -0.30), elbow=(-1, 0.6, 0.2), forward=(0.7, 0.35, -0.7), back=(-0.5, 0.8, 0)), "R": dict(to=(0.30, 0.872, -0.115), elbow=(1, 1, 0.1))},
                        Body=((-13, 0, 0), (0, 0.02, -0.02)), Head=((4, 6, 9), (0, 0.015, -0.03)), Loupe=(-132, 0, 0), Hat=(-3, 0, -4),
                        **_face(lids=(24, 20), brow=(-4, -6), smile=(7, 13), nose=(24, 0, 0), eyes=(-6, 0))),
    "delighted": _pose({s: dict(to=(SIDE[s] * 0.335, 1.215, -0.20), elbow=(SIDE[s], -0.9, 0.1), forward=(SIDE[s] * 0.35, 1, -0.1), back=(0, 0.1, 1)) for s in SIDE},
                       Body=((3, 0, 0), (0, 0.03, 0)), Head=((11, 0, 6), (0, 0.02, 0)), Hat=((4, 0, 14), (0.01, 0.045, 0.01)), Tail=(0, 0, 25),
                       **_face(lids=(30, 30), brow=(-10, -10), unders=(36, 36), smile=27, open=27, nose=(14, 0, 0)),
                       PointL=(28, 0, 0), PointR=(28, 0, 0), CurlL=(22, 0, 0), CurlR=(22, 0, 0)),
    # Arms shut, eyes sideways, chin up, whiskers down.
    "offended": _pose({"L": dict(to=(0.105, 0.985, -0.245), elbow=(-1, -0.2, -0.2), forward=(1, 0.10, 0.1), back=(0, 0.35, -1)),
                       "R": dict(to=(-0.105, 1.025, -0.275), elbow=(1, -0.2, -0.2), forward=(-1, 0.10, 0.1), back=(0, 0.35, -1))},
                      Body=((5, 0, 0), (0, -0.01, 0.02)), Head=((9, -24, -6), (0, 0.0, 0.02)), Hat=((-9, 0, 3), (0, -0.012, -0.015)), Tail=(0, 0, -30),
                      **_face(lids=(-14, -14), brow=(24, 24), unders=(16, 16), smile=-27, nose=(20, 0, 0), eyes=(-2, 34))),
    # One finger at a time, eyes on the goods, lips moving.
    "counting": _pose({"L": dict(to=(-0.345, 1.075, -0.235), elbow=(-0.7, -1, 0.2), forward=(-0.10, 1, -0.10), back=(0.1, 0.1, 1)), "R": dict(to=(0.235, 0.925, -0.200), elbow=(1, 0.5, 0), forward=(-0.25, -0.15, -1), back=(0, 1, -0.1))},
                      Body=((-6, 0, 0), (0, 0, 0)), Head=((-5, 14, 7), (0, 0, 0)), Loupe=(-132, 0, 0),
                      **_face(lids=(-8, 4), brow=(8, 4), unders=(12, 0), smile=(-7, 4), open=8, eyes=(-22, 8)),
                      PointL=(34, 0, 0), CurlL=(-78, 0, 0), PointR=(22, 0, 0), CurlR=(-70, 0, 0)),
    # Down in the warm with the lid nearly on.
    "asleep": _pose({"L": dict(to=(-0.255, 0.862, -0.120), elbow=(-1, 0.05, 0.1)), "R": dict(to=(0.285, 0.862, -0.120), elbow=(1, 0.05, 0.1))},
                    Body=((-10, 0, 0), (0, -0.085, 0)), Head=((-17, 0, 17), (0, -0.045, -0.02)), Hat=((-30, 0, 6), (0.0, 0.0, -0.045)), Tail=(0, 0, -45),
                    **_face(lids=(-50, -50), brow=(-8, -8), unders=(26, 26), smile=(-9, -9), open=17, nose=(-6, 0, 0))),
    # Hands only from here down: lay these over any face.
    "tap": _pose({"L": REST["L"], "R": REST["R"]}, PointL=(26, 0, 0)),
    "beckon": _pose({"L": dict(to=(-0.27, 1.02, -0.36), elbow=(-1, -0.6, 0.2), forward=(0.1, 0.75, -0.65), back=(0, -0.65, -0.75)), "R": REST["R"]}, PointL=(-55, 0, 0), CurlL=(-70, 0, 0)),
    "point": _pose({"L": REST["L"], "R": dict(to=(0.26, 1.00, -0.42), elbow=(1, 0.4, 0.2), forward=(0.1, -0.12, -1), back=(0, 1, -0.1))}, PointR=(20, 0, 0), CurlR=(-80, 0, 0)),
    "ring": _pose({"L": REST["L"], "R": dict(to=(0.86, 1.07, -0.120), elbow=(0, 1, 0.2), forward=(0.72, -0.7, 0), back=(0.7, 0.72, 0))}, Body=((-4, 0, -17), (0.05, 0.02, 0)), Head=((0, 10, 8), (0, 0, 0)), PointR=(14, 0, 0), CurlR=(-55, 0, 0)),
}


# ---- The den ------------------------------------------------------------------------------
# The back room of a very old bazaar: crooked poles, a striped awning for a ceiling, and
# every pot, jug and kettle the trader has ever fancied living in.

ROOM_X, ROOM_FRONT, ROOM_BACK, RIDGE, EAVES = 2.40, 8.10, 13.20, 3.08, 2.42
COUNTER_FRONT, COUNTER_TOP, STANDS, STAND_Z, PAN_Z = 12.45, 0.80, (-1.75, -1.15, 1.15, 1.75), 12.85, 12.70
BELL, BALANCE, DISH_X = (0.60, 0.98, 12.62), (0, 1.95, 13.0), 0.66
ORANGE = (1.0, 0.42, 0.045)
POLES = (8.24, 9.52, 10.80, 12.10)
TEAL, OCHRE, INDIGO, ROSE, ASH = (0.09, 0.24, 0.25), (0.62, 0.40, 0.12), (0.10, 0.12, 0.27), (0.55, 0.20, 0.20), (0.50, 0.46, 0.42)


def sheet(p, where, across, down, surface, tint=(1, 1, 1), toward=(0, 0, -1), size=None):
    """Cloth: where(u, v) gives points, u and v from 0 to 1. `tint` may be a rule of (u, v), kept
    hard-edged. Only the side facing `toward` is made."""
    grid = [[Vector(where(i / across, j / down)) for i in range(across + 1)] for j in range(down + 1)]
    index = p._index(surface)
    verts = [[p.bm.verts.new(p.origin @ q) for q in row] for row in grid]
    wide = size[0] if size else sum((a - b).length for a, b in zip(grid[0], grid[0][1:]))
    high = size[1] if size else sum((a[0] - b[0]).length for a, b in zip(grid, grid[1:]))
    middle = grid[down // 2][across // 2]
    n = (grid[down // 2][across // 2 - 1] - middle).cross(grid[down // 2 - 1][across // 2] - middle)
    flip = n.dot(Vector(toward)) < 0
    shift = (p.random.randrange(16) / 16, p.random.randrange(16) / 16)
    for j in range(down):
        for i in range(across):
            corners = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
            if flip:
                corners.reverse()
            face = p.bm.faces.new([verts[b][a] for a, b in corners][::-1])
            face.material_index, face.smooth = index, True
            t = tint((i + 0.5) / across, (j + 0.5) / down) if callable(tint) else tint
            for loop, (a, b) in zip(face.loops, corners[::-1]):
                loop[p.uv].uv = (a / across * wide + shift[0], b / down * high + shift[1])
                loop[p.colour] = (*t, 0.0)


SHAPES = {
    # (radius, height) up the outside and a little way back down the inside; height 1.
    "jar": [(0, 0), (0.24, 0), (0.34, 0.10), (0.40, 0.35), (0.38, 0.62), (0.26, 0.80), (0.23, 0.86), (0.28, 0.90), (0.27, 0.93), (0.20, 0.92), (0.19, 0.80)],
    "urn": [(0, 0), (0.17, 0), (0.19, 0.04), (0.12, 0.10), (0.24, 0.24), (0.33, 0.48), (0.31, 0.66), (0.17, 0.80), (0.14, 0.88), (0.22, 0.98), (0.21, 1.0), (0.12, 0.92), (0.11, 0.8)],
    "bottle": [(0, 0), (0.20, 0), (0.24, 0.05), (0.25, 0.40), (0.20, 0.56), (0.08, 0.68), (0.07, 0.92), (0.10, 0.94), (0.10, 1.0), (0.06, 1.0), (0.05, 0.9)],
    "bowl": [(0, 0), (0.24, 0), (0.26, 0.10), (0.46, 0.40), (0.62, 0.92), (0.64, 1.0), (0.60, 1.0), (0.44, 0.44), (0.18, 0.18), (0, 0.16)],
    "pan": [(0, 0), (0.50, 0), (0.56, 0.08), (0.56, 0.96), (0.60, 1.0), (0.58, 1.03), (0.53, 0.98), (0.53, 0.35), (0, 0.30)],
    "kettle": [(0, 0), (0.42, 0), (0.50, 0.10), (0.52, 0.32), (0.42, 0.62), (0.26, 0.78), (0.24, 0.84), (0.20, 0.84), (0.20, 0.70)],
    "tin": [(0, 0), (0.30, 0), (0.31, 0.02), (0.31, 0.72), (0.33, 0.73), (0.33, 0.95), (0.30, 1.0), (0, 1.0)],
    "gourd": [(0, 0), (0.16, 0.0), (0.33, 0.14), (0.36, 0.34), (0.20, 0.54), (0.17, 0.60), (0.24, 0.72), (0.21, 0.86), (0.09, 0.96), (0.07, 1.0), (0, 1.0)],
}


def lathed(p, shape, at, high, surface, tint=(1, 1, 1), sides=14, turn=(0, 0, 0), wide=1.0, **how):
    how.setdefault("bevel", 0)
    how.setdefault("base_wear", 0.12)
    p.lathe(at, [(r * high * wide, h * high) for r, h in SHAPES[shape]], surface, sides=sides, turn=turn, tint=tint, **how)


def vessel(p, shape, at, high, surface, tint=(1, 1, 1), spin=0.0, turn=(0, 0, 0), sides=10, lidded=True, wide=1.0):
    """A pot with whatever its kind needs: ears, a spout, a lid, a cork."""
    with p.at(at, (turn[0], spin, turn[2])):
        lathed(p, shape, (0, 0, 0), high, surface, tint, sides, wide=wide)
        h, thin = high, max(0.0035, high * 0.022)
        if shape == "kettle":
            p.tube([(0.44 * h, 0.30 * h, 0), (0.66 * h, 0.42 * h, 0), (0.70 * h, 0.70 * h, 0), (0.82 * h, 0.80 * h, 0)], lambda t: h * (0.085 - 0.045 * t), surface, sides=6, steps=2, bend=0.1 * h, tint=tint)
            p.tube([(-0.30 * h, 0.72 * h, 0), (-0.34 * h, 1.10 * h, 0), (0, 1.26 * h, 0), (0.34 * h, 1.10 * h, 0), (0.30 * h, 0.72 * h, 0)], thin * 1.3, "brass", sides=4, steps=3, bend=0.25 * h)
            if lidded:
                p.lathe((0, 0.83 * h, 0), [(0.25 * h, 0), (0.24 * h, 0.03 * h), (0.10 * h, 0.09 * h), (0.03 * h, 0.10 * h), (0.055 * h, 0.15 * h), (0, 0.19 * h)], surface, sides=sides, bevel=0, tint=tint)
        elif shape == "urn":
            for s in (-1, 1):
                p.tube([(s * 0.15 * h, 0.90 * h, 0), (s * 0.36 * h, 0.90 * h, 0), (s * 0.31 * h, 0.55 * h, 0)], thin, surface, sides=5, steps=2, bend=0.12 * h, tint=tint)
        elif shape == "jar" and lidded:
            p.lathe((0, 0.91 * h, 0), [(0.29 * h, 0), (0.30 * h, 0.03 * h), (0.16 * h, 0.09 * h), (0.04 * h, 0.10 * h), (0.07 * h, 0.16 * h), (0, 0.20 * h)], surface, sides=sides, bevel=0, tint=tuple(c * 0.8 for c in tint))
        elif shape == "bottle":
            p.lathe((0, 0.97 * h, 0), [(0.055 * h, 0), (0.065 * h, 0.09 * h), (0, 0.10 * h)], "wood_pale", sides=8, bevel=0)
        elif shape == "pan":
            for s in (-1, 1):
                p.tube([(s * 0.55 * h, 0.80 * h, -0.14 * h), (s * 0.74 * h, 0.80 * h, -0.12 * h), (s * 0.74 * h, 0.80 * h, 0.12 * h), (s * 0.55 * h, 0.80 * h, 0.14 * h)], thin * 1.2, "brass", sides=5, steps=2, bend=0.08 * h)
        elif shape == "gourd":
            p.tube([(0, 0.98 * h, 0), (0.03 * h, 1.10 * h, 0), (0.10 * h, 1.16 * h, 0)], thin, "wood_dark", sides=5, steps=2, bend=0.05 * h)


WARES = [("jar", "enamel_blue", (1, 1, 1)), ("jar", "ceramic", (0.45, 0.55, 0.42)), ("jar", "copper", (1, 1, 1)), ("urn", "brass", (1, 1, 1)), ("urn", "ceramic", (0.60, 0.30, 0.22)),
         ("bottle", "ceramic", (0.16, 0.30, 0.22)), ("bottle", "ceramic", (0.30, 0.15, 0.10)), ("bowl", "ceramic", (0.80, 0.74, 0.60)), ("bowl", "wood_pale", (1, 1, 1)), ("kettle", "enamel_cream", (1, 1, 1)),
         ("kettle", "copper", (1, 1, 1)), ("kettle", "enamel_red", (1, 1, 1)), ("tin", "steel", (1, 1, 1)), ("tin", "enamel_green", (1.3, 1.3, 1.2)), ("tin", "enamel_red", (1, 1, 1)), ("gourd", "wood_pale", (0.9, 0.75, 0.5)),
         ("pan", "iron", (1, 1, 1)), ("pan", "enamel_blue", (1, 1, 1)), ("jar", "stone", (0.9, 0.8, 0.7))]
WIDTH = {"jar": 0.80, "urn": 0.70, "bottle": 0.50, "bowl": 1.28, "pan": 1.50, "kettle": 1.40, "tin": 0.66, "gourd": 0.72}


def stock(p, a, b, y, depth_at, tallest, seed, facing):
    """Fill a shelf from z=a to z=b as a person does: big ones first, small ones in the gaps."""
    r = random.Random(seed)
    z = a + 0.02
    last = None
    while True:
        kind = r.choice([w for w in WARES if w[0] != last])
        last = kind[0]
        high = tallest * r.uniform(0.55, 0.95)
        if kind[0] in ("bowl", "pan"):
            high *= 0.48
        if kind[0] == "kettle":
            high *= 0.62
        wide = min(WIDTH[kind[0]] * high, 0.27)
        high = wide / WIDTH[kind[0]]
        if z + wide > b - 0.01:
            break
        x = depth_at + r.uniform(-0.015, 0.02) * facing
        vessel(p, kind[0], (x, y, z + wide / 2), high, kind[1], kind[2], spin=r.uniform(60, 120) * r.choice((-1, 1)))
        if kind[0] in ("bowl",) and r.random() < 0.7:
            for k in range(1, 3):
                lathed(p, "bowl", (x, y + 0.24 * high * k, z + wide / 2), high * (1 - 0.04 * k), kind[1], tuple(c * (1 - 0.15 * k) for c in kind[2]))
        z += wide + r.uniform(0.004, 0.035)


def pole(p, points, radius, surface="wood", lashings=(), sides=9):
    """A branch that was handy, not a post from a shop."""
    p.tube(points, lambda t: radius * (1.12 - 0.22 * t + 0.05 * math.sin(t * 17)), surface, sides=sides, bend=0.15, steps=2, base_wear=0.10)
    for at, around in lashings:
        for k in range(4):
            with p.at((at[0], at[1] + (k - 1.5) * 0.017, at[2]), around):
                p.lathe((0, 0, 0), [(radius * 1.10, -0.009), (radius * 1.30, 0), (radius * 1.10, 0.009)], "linen", sides=9, bevel=0, tint=(0.55, 0.42, 0.26))


def den_shell():
    """Walls, floor, poles and the awning."""
    p = Part("Den shell", 41)
    r = p.random
    # A dark skin outside everything, so no light leaks between the boards.
    long, mid = ROOM_BACK - ROOM_FRONT, (ROOM_BACK + ROOM_FRONT) / 2
    for s in (-1, 1):
        p.box((s * (ROOM_X + 0.085), 1.6, mid), (0.03, 3.4, long + 0.2), "iron", bevel=0)
    p.box((0, 1.6, ROOM_BACK + 0.085), (5.0, 3.4, 0.03), "iron", bevel=0)
    p.box((0, 3.28, mid), (5.0, 0.03, long + 0.2), "iron", bevel=0)
    p.box((0, -0.075, mid), (5.0, 0.03, long + 0.2), "iron", bevel=0)
    # Floor: short ends of other people's decks.
    x = -ROOM_X
    while x < ROOM_X - 0.02:
        w = min(ROOM_X - x, r.choice((0.14, 0.17, 0.20)))
        z = ROOM_FRONT - 0.02
        while z < 12.62:
            run = min(12.64 - z, r.choice((0.7, 1.1, 1.5, 1.9)))
            tone = r.uniform(0.62, 0.95)
            p.box((x + w / 2, -0.025 - r.uniform(0, 0.004), z + run / 2), (w - 0.006, 0.05, run - 0.006), r.choice(("wood", "wood", "wood_dark", "deck")), grain=2, bevel=0.004, tint=(tone, tone * 0.95, tone * 0.92))
            z += run
        x += w
    # Side walls: boards of every width, none quite upright.
    for s in (-1, 1):
        z = ROOM_FRONT
        while z < ROOM_BACK - 0.02:
            w = min(ROOM_BACK - z, r.uniform(0.13, 0.26))
            surface, tone = r.choice((("wood_dark", 1.2), ("wood_dark", 1.0), ("wood", 0.62), ("enamel_green", 0.8), ("wood_dark", 1.1)))
            p.box((s * (ROOM_X + 0.03), 1.30, z + w / 2), (0.03, 2.70, w - 0.008), surface, grain=1, bevel=0.005, turn=(r.uniform(-0.5, 0.5), 0, 0), tint=(tone, tone, tone))
            z += w
    # Back wall, and the wall round the ship's door.
    x = -ROOM_X
    while x < ROOM_X - 0.02:
        w = min(ROOM_X - x, r.uniform(0.14, 0.24))
        tone = r.uniform(0.85, 1.2)
        p.box((x + w / 2, 1.55, ROOM_BACK + 0.03), (w - 0.008, 3.2, 0.03), "wood_dark", grain=1, bevel=0.005, tint=(tone, tone, tone))
        x += w
    for s in (-1, 1):
        for k in range(8):
            w = 1.5 / 8
            tone = r.uniform(0.8, 1.15)
            p.box((s * (0.92 + (k + 0.5) * w), 1.55, ROOM_FRONT - 0.005), (w - 0.008, 3.2, 0.03), "wood_dark" if k % 3 else "wood", grain=1, bevel=0.005, tint=(tone, tone, tone) if k % 3 else (0.6, 0.6, 0.6))
    p.box((0, 2.66, ROOM_FRONT - 0.005), (1.84, 1.0, 0.03), "wood_dark", grain=0, bevel=0.005)
    for s in (-1, 1):
        p.box((s * 0.965, 1.08, ROOM_FRONT + 0.03), (0.11, 2.16, 0.07), "wood", grain=1, bevel=0.012, turn=(0, 0, s * 0.6))
    p.box((0, 2.185, ROOM_FRONT + 0.035), (2.20, 0.13, 0.08), "wood", grain=0, bevel=0.014, turn=(0, 0, 0.8))
    # Poles up the walls, across under the awning, and one ridge.
    for i, z in enumerate(POLES):
        for s in (-1, 1):
            lean = r.uniform(-0.03, 0.03)
            pole(p, [(s * 2.31, 0, z), (s * 2.33, 1.2, z + lean), (s * 2.30, 2.44, z - lean)], 0.040, "wood" if i % 2 else "wood_dark", lashings=[((s * 2.30, 2.34, z - lean), (0, 0, 0))])
            p.box((s * 2.31, 0.03, z), (0.13, 0.06, 0.13), "stone", bevel=0.015)
        pole(p, [(-2.34, 2.40, z), (-1.2, 2.86, z + 0.02), (0, RIDGE - 0.06, z), (1.2, 2.84, z - 0.02), (2.34, 2.38, z)], 0.034, "wood_dark")
    pole(p, [(0.02, RIDGE - 0.02, ROOM_FRONT), (-0.03, RIDGE, 10.4), (0.02, RIDGE - 0.03, ROOM_BACK)], 0.050, "wood")
    for s in (-1, 1):
        pole(p, [(s * 2.32, 2.38, ROOM_FRONT), (s * 2.30, 2.40, 10.6), (s * 2.32, 2.37, ROOM_BACK)], 0.036, "wood")
    # The awning: broad stripes, sagging between the poles, faded along the ridge.
    ends = [ROOM_FRONT - 0.02, *POLES, ROOM_BACK + 0.02]
    for s in (-1, 1):
        for a, b in zip(ends, ends[1:]):
            def where(u, v, a=a, b=b, s=s):
                sag = 0.13 * math.sin(math.pi * u) * math.sin(math.pi * v) + 0.035 * math.sin(math.pi * u)
                return (s * (0.0 + 2.40 * v), RIDGE + 0.03 - 0.62 * v ** 1.15 - sag, a + (b - a) * u)
            n = max(2, round((b - a) / 0.16))
            first = round((a - ROOM_FRONT) / 0.16)
            sheet(p, where, n * 2, 9, "linen", toward=(-s * 0.4, -1, 0),
                  tint=lambda u, v, n=n, first=first: tuple(c * (0.95 - 0.35 * v) for c in (WINE if (int(u * n) + first) % 2 else OAT)))
        # The scalloped edge that hangs down inside the wall.
        n = 34
        for i in range(n):
            z0 = ROOM_FRONT + (ROOM_BACK - ROOM_FRONT) * i / n
            w = (ROOM_BACK - ROOM_FRONT) / n
            shape = [(z0, 2.42), (z0 + w, 2.42), *[(z0 + w / 2 + q[0], 2.30 + q[1]) for q in arc((0, 0), w / 2, 0, -180, 5)]]
            b = bmesh.new()
            verts = [b.verts.new((s * (2.250 - 0.010 * (i % 2)), y, z)) for z, y in shape]
            face = b.faces.new(verts)
            face.normal_update()
            if face.normal.x * s > 0:
                face.normal_flip()
            p.add(b, "linen", tint=WINE if i % 2 else OAT, bevel=0)
    return unseen(p, lambda n, c: (c.y < 0.2 and n.y < -0.5) or (abs(c.x) > 2.405 and n.x * c.x > 0.1) or (c.z > 13.2 and n.z > 0.5) or (c.z < 8.11 and n.z < -0.5) or (c.y > 3.2 and n.y > 0.5) or (c.y < -0.01 and abs(n.y) < 0.5))


def den_rugs():
    """Rugs on rugs. The path from the door to the counter is worn through to the string."""
    p = Part("Den rugs", 42)
    r = p.random

    def lay(x, z, w, d, turn, y, surface="rug", tint=(1, 1, 1)):
        with p.at((x, y, z), (0, turn, 0)):
            sheet(p, lambda u, v: ((u - 0.5) * w, 0.004 * math.sin(u * 9 + v * 5) + 0.004, (v - 0.5) * d), max(6, int(w / 0.14)), max(6, int(d / 0.14)), surface, tint, (0, 1, 0), size=(w, d))
            for e in (-1, 1):
                p.box((0, 0.004, e * d / 2), (w, 0.010, 0.018), "linen", bevel=0.002, tint=OAT)
                n = int(w / 0.045)
                for i in range(n):
                    x0 = (i + 0.5) / n * w - w / 2
                    p.box((x0, 0.003, e * (d / 2 + 0.028)), (0.012, 0.005, 0.050), "linen", bevel=0, tint=OAT, turn=(0, r.uniform(-18, 18), 0))
    lay(0.10, 10.15, 2.75, 3.55, 1.5, 0.000)
    lay(-0.95, 8.95, 1.15, 0.80, -9, 0.010, tint=(0.75, 1.0, 1.5))
    lay(1.10, 11.75, 1.35, 0.85, 6, 0.010, tint=(1.0, 0.85, 0.6))
    return unseen(p, lambda n, c: n.y < -0.5)


def pallets():
    """Four low pallets. The pale square in brass corners is the size of a crate."""
    p = Part("Pallets", 43)
    r = p.random
    for i in range(4):
        z = 9.3 + 0.6 * i
        with p.at((0, 0, z), (0, r.uniform(-0.7, 0.7), 0)):
            for x in (-0.66, 0, 0.66):
                p.box((x, 0.135, 0), (0.10, 0.15, 0.47), "wood_dark", grain=2, bevel=0.010)
                p.box((x, 0.03, 0), (0.13, 0.06, 0.50), "wood", grain=2, bevel=0.010, tint=(0.7, 0.7, 0.7))
            for z0 in (-0.215, 0.215):
                p.box((0, 0.225, z0), (1.46, 0.045, 0.07), "wood", grain=0, bevel=0.008, tint=(0.75, 0.72, 0.70))
            # Boards across the top; the three under the mark are newer.
            n = 9
            w = 1.50 / n
            for k in range(n):
                near = abs(k - 4) <= 1
                tone = r.uniform(0.72, 0.92)
                p.box((-0.75 + (k + 0.5) * w, 0.272, r.uniform(-0.004, 0.004)), (w - 0.008, 0.052, 0.50), "wood_pale" if near else "wood", grain=2, bevel=0.006, tint=(tone, tone, tone))
                if not near:
                    p.rivets([(-0.75 + (k + 0.5) * w + r.uniform(-0.03, 0.03), 0.298, z0) for z0 in (-0.215, 0.215)], (0, 1, 0), "iron", 0.008, 5)
            # Where the crate goes: a white square, brass at the corners, worn in the middle.
            for s in (-1, 1):
                p.box((s * 0.205, 0.2990, 0), (0.022, 0.003, 0.36), "white", bevel=0, tint=(0.95, 0.90, 0.78))
                p.box((0, 0.2990, s * 0.205), (0.36, 0.003, 0.022), "white", bevel=0, tint=(0.95, 0.90, 0.78))
                for q in (-1, 1):
                    p.box((s * 0.170, 0.3000, q * 0.213), (0.120, 0.006, 0.030), "brass", bevel=0.0015)
                    p.box((s * 0.215, 0.3000, q * 0.168), (0.030, 0.006, 0.120), "brass", bevel=0.0015)
                    p.screw((s * 0.213, 0.3030, q * 0.211), (0, 1, 0), "brass", 0.008)
            # Rope beckets at the ends, for shifting them.
            for s in (-1, 1):
                p.tube([(s * 0.752, 0.235, -0.11), (s * 0.785, 0.17, -0.05), (s * 0.785, 0.17, 0.05), (s * 0.752, 0.235, 0.11)], 0.011, "linen", sides=6, bend=0.05, tint=(0.62, 0.48, 0.30))
                for q in (-0.11, 0.11):
                    p.ball((s * 0.756, 0.235, q), 0.019, "linen", detail=1, tint=(0.62, 0.48, 0.30))
    return unseen(p, lambda n, c: n.y < -0.5)


def _drawer(p, x, y, w, h, z, surface, tint, pull):
    p.box((x, y, z), (w - 0.012, h - 0.012, 0.030), surface, bevel=0.006, grain=0, tint=tint)
    p.box((x, y, z - 0.014), (w - 0.060, h - 0.060, 0.012), surface, bevel=0.005, grain=0, tint=tuple(c * 0.85 for c in tint))
    front = z - 0.020
    if pull == 0:
        p.lathe((x, y, front), [(0, 0), (0.010, 0), (0.008, 0.010), (0.017, 0.022), (0, 0.030)], "brass", sides=10, turn=(-90, 0, 0), bevel=0)
    elif pull == 1:
        p.tube([(x - 0.045, y, front), (x - 0.045, y - 0.012, front - 0.026), (x + 0.045, y - 0.012, front - 0.026), (x + 0.045, y, front)], 0.006, "iron", sides=6, bend=0.02)
    elif pull == 2:  # a teaspoon, bent
        p.tube([(x, y + 0.03, front), (x, y + 0.03, front - 0.022), (x, y - 0.02, front - 0.024)], 0.005, "steel", sides=6, bend=0.02)
        p.ball((x, y - 0.034, front - 0.020), 0.018, "steel", squash=(0.75, 1.1, 0.35), detail=1)
    elif pull == 3:  # a cork on a string
        p.tube([(x, y + 0.01, front), (x + 0.004, y - 0.03, front - 0.008)], 0.003, "linen", sides=4)
        p.rod((x + 0.004, y - 0.045, front - 0.010), 0.013, 0.03, "wood_pale", top=0.010, sides=8)
    else:  # a cup handle
        p.lathe((x, y, front), [(0.017, 0), (0.024, 0.004), (0.017, 0.008), (0.013, 0.004), (0.017, 0)], "ceramic", sides=12, turn=(0, 90, 0), bevel=0)


HOLE = (-1.030, -0.250)  # where the counter opens for the pot


def counter():
    """Nobody made this counter. It is a dresser, a hatch, a chest and a door that met here."""
    p = Part("Counter", 44)
    r = p.random
    f = COUNTER_FRONT
    top = COUNTER_TOP
    # The top: long boards, scooped along the front by elbows, cut away for the pot.
    boards = [(f + 0.045, 0.09), (f + 0.205, 0.23), (f + 0.420, 0.20), (f + 0.625, 0.21)]
    for i, (z, w) in enumerate(boards):
        runs = [(-ROOM_X, ROOM_X)] if i == 0 else [(-ROOM_X, HOLE[0]), (HOLE[1], ROOM_X)]
        for a, b in runs:
            p.box(((a + b) / 2, top - 0.022, z), (b - a - 0.004, 0.044, w - 0.005), "wood", grain=0, bevel=0.009 if i == 0 else 0.005, tint=(0.88, 0.80, 0.76), base_wear=0.10)
    p.box((0, top - 0.055, f + 0.014), (2 * ROOM_X, 0.028, 0.028), "brass", grain=0, bevel=0.006)
    for x in [-2.3 + i * 0.23 for i in range(21)]:
        p.rivets([(x, top - 0.055, f)], (0, 0, -1), "brass", 0.007)
    z = f + 0.055
    # Left: a dresser, once white.
    p.box((-2.02, 0.37, z + 0.03), (0.74, 0.74, 0.03), "wood_dark", bevel=0.006)
    pulls = [0, 2, 1, 3, 4, 0, 3, 2]
    k = 0
    for row, (y, h) in enumerate(((0.62, 0.19), (0.42, 0.19), (0.175, 0.28))):
        for x, w in (((-2.20, 0.36), (-1.84, 0.36)) if row < 2 else ((-2.02, 0.72),)):
            _drawer(p, x, y, w, h, z, "enamel_cream" if row != 1 else "wood_pale", (0.80, 0.78, 0.72), pulls[k])
            k += 1
    # A ship's locker door, green, its porthole blind.
    p.box((-1.36, 0.38, z), (0.56, 0.72, 0.030), "enamel_green", bevel=0.010)
    p.box((-1.36, 0.38, z - 0.016), (0.45, 0.60, 0.014), "enamel_green", bevel=0.010, tint=(0.85, 0.85, 0.85))
    p.lathe((-1.36, 0.42, z - 0.020), [(0.125, 0), (0.125, 0.012), (0.105, 0.020), (0.090, 0.012), (0.088, 0.002), (0, 0.004)], "brass", sides=22, turn=(-90, 0, 0), bevel=0)
    for i in range(6):
        a = math.radians(30 + 60 * i)
        p.screw((-1.36 + math.cos(a) * 0.113, 0.42 + math.sin(a) * 0.113, z - 0.037), (0, 0, -1), "brass", 0.009)
    for y in (0.16, 0.62):
        p.rod((-1.625, y, z - 0.020), 0.012, 0.09, "iron", sides=8)
    # The pot's own archway: two posts and a bowed lintel, sooty on the inside.
    mid = (HOLE[0] + HOLE[1]) / 2
    half = (HOLE[1] - HOLE[0]) / 2
    outer = [(half + 0.05, 0.0), (half + 0.05, 0.742), (-half - 0.05, 0.742), (-half - 0.05, 0.0), (-half + 0.015, 0.0), (-half + 0.015, 0.50),
             *[(q[0], 0.50 + q[1] * 0.50) for q in arc((0, 0), half - 0.015, 180, 0, 14)][1:-1], (half - 0.015, 0.50), (half - 0.015, 0.0)]
    p.slab([(mid + x, y) for x, y in outer], 0.055, "wood", at=(0, 0, z - 0.030), bevel=0.010, tint=(0.82, 0.74, 0.70))
    for s in (-1, 1):
        for y in (0.10, 0.46):
            p.screw((mid + s * (half + 0.016), y, z - 0.030), (0, 0, -1), "brass", 0.011)
    for x in HOLE:
        p.box((x, 0.38, f + 0.40), (0.030, 0.74, 0.68), "wood_dark", grain=2, bevel=0, tint=(0.55, 0.5, 0.5))
    p.box((mid, 0.015, f + 0.40), (half * 2, 0.03, 0.70), "stone", bevel=0.004, tint=(0.75, 0.62, 0.55))
    p.box((mid, 0.055, z + 0.02), (half * 2, 0.05, 0.05), "stone", bevel=0.012)
    # Middle: a chest on its side, brass-bound, behind the plate.
    p.box((0.24, 0.375, z + 0.004), (0.88, 0.73, 0.03), "wood", grain=0, bevel=0.010, tint=(0.80, 0.70, 0.66))
    for x in (-0.13, 0.24, 0.61):
        p.box((x, 0.375, z - 0.016), (0.055, 0.73, 0.012), "brass", bevel=0.003, grain=1)
        p.rivets([(x, 0.06 + i * 0.105, z - 0.023) for i in range(7)], (0, 0, -1), "brass", 0.009)
    for i in range(3):
        p.box((0.24, 0.13 + i * 0.245, z - 0.011), (0.86, 0.006, 0.010), "iron", bevel=0)
    p.slab(round_rect(0.425, 0.40, 0.11, 0.14, 0.03, 4), 0.010, "iron", at=(0, 0, z - 0.024), bevel=0.003)
    p.rod((0.425, 0.41, z - 0.028), 0.014, 0.01, "rubber", axis="z", sides=10, bevel=0)
    # Right: small drawers, every pull a different thing.
    p.box((1.55, 0.375, z + 0.03), (1.66, 0.74, 0.03), "wood_dark", bevel=0.006)
    kinds = [("wood", (0.95, 0.86, 0.8)), ("enamel_red", (0.9, 0.9, 0.9)), ("wood_pale", (0.75, 0.7, 0.65)), ("enamel_blue", (0.95, 0.95, 0.95)), ("wood", (0.75, 0.7, 0.66)), ("enamel_cream", (0.75, 0.72, 0.66))]
    y = 0.03
    n = 0
    for h in (0.24, 0.17, 0.165, 0.145):
        x = 0.735
        count = r.choice((4, 5)) if h < 0.2 else 3
        cuts = [r.uniform(0.8, 1.25) for _ in range(count)]
        for c in cuts:
            w = 1.64 * c / sum(cuts)
            surface, tint = kinds[(n * 5 + r.randrange(2)) % len(kinds)]
            ajar = 0.05 if n == 9 else 0.0
            _drawer(p, x + w / 2, y + h / 2, w, h, z - ajar, surface, tint, r.randrange(5))
            if ajar:
                p.box((x + w / 2, y + h / 2 - 0.01, z + 0.0), (w - 0.03, h - 0.05, 0.08), "wood_dark", bevel=0)
            x += w
            n += 1
        y += h

    # Four stands for four prizes, each with its orange ring.
    for i, x in enumerate(STANDS):
        with p.at((x, top, STAND_Z)):
            p.lathe((0, 0, 0), [(0, 0), (0.178, 0.0), (0.182, 0.008), (0.170, 0.016), (0.150, 0.022), (0.150, 0.030), (0.0, 0.030)], "wood_dark", sides=26, bevel=0, base_wear=0.1)
            p.lathe((0, 0.030, 0), [(0.146, -0.006), (0.158, -0.004), (0.165, 0.004), (0.158, 0.012), (0.146, 0.012), (0.142, 0.006)], "white", sides=28, bevel=0, tint=ORANGE)
            p.lathe((0, 0.031, 0), [(0.143, 0.0), (0.132, 0.006), (0, 0.008)], "velvet", sides=22, bevel=0)
            for k in range(8):
                a = 2 * math.pi * (k + 0.5) / 8
                p.ball((math.sin(a) * 0.172, 0.014, math.cos(a) * 0.172), 0.009, "brass", detail=1)
    # The plate for the one being weighed: brass on a spring, a pale cloth, no orange.
    with p.at((0, top, PAN_Z)):
        p.lathe((0, 0, 0), [(0, 0), (0.115, 0), (0.118, 0.008), (0.060, 0.016), (0.050, 0.024), (0.0, 0.024)], "iron", sides=20, bevel=0)
        p.lathe((0, 0.016, 0), [(0, 0.0), (0.180, 0.0), (0.212, 0.014), (0.226, 0.028), (0.220, 0.031), (0.205, 0.020), (0.178, 0.009), (0, 0.009)], "brass", sides=34, bevel=0, base_wear=0.12)
        p.lathe((0, 0.026, 0), [(0.150, 0.0), (0.145, 0.003), (0, 0.004)], "linen", sides=24, bevel=0, tint=(0.95, 0.90, 0.80))
    supper(p, (-1.45, top, 12.585))
    # The page it works on: a string of knots, because it does not hold with ink.
    with p.at((0.93, top, 12.545), (0, 12, 0)):
        p.box((0, 0.008, 0), (0.17, 0.016, 0.11), "wood_pale", bevel=0.004)
        for j in range(4):
            p.tube([(-0.075, 0.018, -0.036 + j * 0.024), (0.02, 0.020, -0.038 + j * 0.024), (0.075, 0.018, -0.034 + j * 0.024)], 0.0022, "linen", sides=4, tint=(OAT, WINE, (0.2, 0.3, 0.5), OAT)[j])
            for i in range((3, 5, 2, 4)[j]):
                p.ball((-0.055 + i * 0.024 + 0.006 * j, 0.020, -0.037 + j * 0.024), 0.0058, "linen", detail=1, tint=(OAT, WINE, (0.2, 0.3, 0.5), OAT)[j])
    return unseen(p, lambda n, c: (n.z > 0.5 and c.y < 0.79) or (n.y < -0.5 and c.y < 0.82))


def supper(p, at):
    """Noodles, two tails, and a spoon that is really a ladle."""
    with p.at(at, (0, 25, 0)):
        lathed(p, "bowl", (0, 0, 0), 0.125, "ceramic", (0.42, 0.55, 0.60), sides=22, wide=1.35)
        p.lathe((0, 0.082, 0), [(0.092, 0.0), (0.05, 0.014), (0, 0.018)], "wood_pale", sides=16, bevel=0, tint=(1.0, 0.72, 0.32))
        r = random.Random(8)
        for i in range(11):
            a, q = r.uniform(0, 6.28), r.uniform(0.018, 0.060)
            c = (math.cos(a) * q, math.sin(a) * q)
            w = r.uniform(0.018, 0.034)
            p.tube([(c[0] + math.cos(t) * w, 0.096 + 0.008 * math.sin(t * 1.5 + i), c[1] + math.sin(t) * w) for t in (k * 0.9 for k in range(6))], 0.0052, "ceramic", sides=5, bend=0.01, steps=2, tint=(1.0, 0.80, 0.42))
        p.tube([(0.095, 0.09, 0.02), (0.112, 0.118, 0.03), (0.120, 0.06, 0.03), (0.116, 0.030, 0.034)], 0.0052, "ceramic", sides=5, bend=0.02, tint=(1.0, 0.80, 0.42))
        for x, z, turn in ((-0.030, 0.030, (12, 20, 16)), (0.028, 0.042, (4, -30, -20))):
            with p.at((x, 0.10, z), turn):
                p.lathe((0, 0, 0), [(0.026, -0.03), (0.022, 0.02), (0.010, 0.055), (0, 0.06)], "steel", sides=8, bevel=0, tint=(0.75, 0.95, 1.0))
                p.slab([(0, 0.045), (0.036, 0.105), (0.012, 0.088), (0, 0.092), (-0.012, 0.088), (-0.036, 0.105)], 0.005, "steel", at=(0, 0, -0.0025), bevel=0.001, tint=(0.6, 0.85, 0.95))
        p.tube([(0.02, 0.09, -0.04), (0.10, 0.165, -0.085), (0.150, 0.225, -0.10), (0.158, 0.218, -0.115)], 0.0060, "wood_dark", sides=6, bend=0.02)
        p.slab([(0, 0), (0.05, 0.005), (0.055, 0.03), (0.040, 0.026), (0.035, 0.042), (0.018, 0.038), (0.006, 0.05)], 0.014, "wood_pale", at=(-0.155, 0.002, -0.05), turn=(90, 20, 0), bevel=0.003, tint=(1, 0.8, 0.5))


def bell():
    p = Part("Bell", 45)
    x, y, z = BELL
    p.lathe((x, COUNTER_TOP, z), [(0, 0), (0.108, 0), (0.112, 0.008), (0.100, 0.022), (0.080, 0.030), (0.040, 0.034), (0, 0.034)], "wood_dark", sides=24, bevel=0, base_wear=0.1)
    p.lathe((x, COUNTER_TOP + 0.036, z), [(0.080, 0.0), (0.092, -0.004), (0.095, 0.002), (0.088, 0.018), (0.082, 0.052), (0.060, 0.086), (0.028, 0.104), (0.0, 0.108)], "brass", sides=28, bevel=0, base_wear=0.08)
    p.lathe((x, COUNTER_TOP + 0.140, z), [(0.020, 0), (0.022, 0.006), (0.014, 0.012), (0.013, 0.028), (0, 0.028)], "steel", sides=14, bevel=0)
    for k in range(5):
        a = 2 * math.pi * k / 5
        p.rivets([(x + math.sin(a) * 0.094, COUNTER_TOP + 0.026, z + math.cos(a) * 0.094)], (0, 1, 0), "brass", 0.007)
    return p


def bell_button():
    """Orange: press it. Goes down 12 mm."""
    p = Part("Bell button", 46)
    x, y, z = BELL
    p.lathe((x, y - 0.012, z), [(0, 0), (0.026, 0.0), (0.037, 0.010), (0.038, 0.020), (0.030, 0.032), (0.014, 0.038), (0, 0.039)], "white", sides=18, bevel=0, tint=ORANGE)
    return p


def _half_sun(p, side, surface="gilt", glow=(1.0, 0.86, 0.55)):
    """Half a sun, flat edge towards -side. Two of them meet when the beam is level."""
    disc = [(side * a, b) for a, b in arc((0, 0), 0.030, -90, 90, 8)]
    if side < 0:
        disc.reverse()
    p.slab(disc, 0.012, "glow", at=(side * 0.003, 0, -0.012), bevel=0, tint=glow)
    for a in (-72, -36, 0, 36, 72):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        w = 0.009
        ray = [(side * (0.036 * c - w * s), 0.036 * s + w * c), (side * (0.036 * c + w * s), 0.036 * s - w * c), (side * 0.068 * c, 0.068 * s)]
        if side < 0:
            ray.reverse()
        p.slab(ray, 0.008, surface, at=(side * 0.003, 0, -0.010), bevel=0.001)


def balance_post():
    """What the beam hangs from. Each fixed half-sun waits for the other half on the beam."""
    p = Part("Balance post", 47)
    x, y, z = BALANCE
    back = z + 0.075
    p.lathe((0, COUNTER_TOP, back), [(0, 0), (0.105, 0), (0.108, 0.012), (0.085, 0.030), (0.045, 0.045), (0.036, 0.075), (0.050, 0.100), (0.036, 0.125), (0.026, 0.150), (0.030, 0.50), (0.024, 0.90),
                                     (0.040, 0.93), (0.044, 0.95), (0.028, 0.98), (0.020, 1.02), (0.020, 1.40), (0.034, 1.42), (0.030, 1.45), (0, 1.45)], "gilt", sides=16, bevel=0, base_wear=0.05)
    # Two arms like a lyre, carrying the marks in from outside the dishes.
    for s in (-1, 1):
        p.tube([(0, y + 0.23, back), (s * 0.30, y + 0.33, back), (s * 0.70, y + 0.27, back), (s * 0.885, y + 0.12, back), (s * 0.885, y - 0.01, back - 0.02), (s * 0.800, y, z - 0.004)], lambda t: 0.017 - 0.007 * t, "gilt", sides=8, bend=0.10)
        p.tube([(s * 0.30, y + 0.312, back), (s * 0.36, y + 0.40, back), (s * 0.46, y + 0.41, back), (s * 0.47, y + 0.345, back), (s * 0.42, y + 0.335, back)], lambda t: 0.010 - 0.005 * t, "gilt", sides=6, bend=0.04)
        with p.at((s * 0.728, y, z)):
            _half_sun(p, s)
    p.ball((0, y + 0.33, back), 0.050, "enamel_blue", detail=2)
    p.lathe((0, y + 0.33, back), [(0.052, -0.006), (0.060, 0), (0.052, 0.006)], "gilt", sides=18, bevel=0, turn=(0, 0, 20))
    p.tube([(0, y, back), (0, y, z - 0.035)], 0.010, "steel", sides=8)
    p.lathe((0, y, z - 0.030), [(0, 0), (0.022, 0), (0.018, 0.008), (0, 0.012)], "brass", sides=12, turn=(-90, 0, 0), bevel=0)
    return p


def beam():
    """Turns about z at BALANCE, 12 degrees either way."""
    p = Part("Beam", 48)
    x, y, z = BALANCE
    top = [(0, 0.052), (0.05, 0.046), (0.13, 0.022), (0.26, 0.018), (0.42, 0.030), (0.56, 0.030), (0.66, 0.014), (0.715, 0.006)]
    low = [(0.715, -0.006), (0.66, -0.012), (0.56, 0.006), (0.42, 0.004), (0.26, -0.012), (0.13, -0.022), (0.05, -0.044), (0, -0.050)]
    half = top + low
    outline = [(a, b) for a, b in half[:]] + [(-a, b) for a, b in reversed(half)][1:-1]
    p.slab(outline, 0.026, "gilt", at=(0, y, z - 0.013), bevel=0.005, grain=0)
    p.lathe((0, y, z - 0.020), [(0, 0), (0.040, 0), (0.044, 0.006), (0.030, 0.012), (0.018, 0.010), (0, 0.010)], "brass", sides=18, turn=(-90, 0, 0), bevel=0)
    for s in (-1, 1):
        for a in (0.20, 0.34, 0.48):
            p.ball((s * a, y + 0.010, z - 0.014), 0.008, "enamel_red" if a == 0.34 else "brass", detail=1)
        with p.at((s * 0.722, y, z)):
            _half_sun(p, -s)
        p.lathe((s * DISH_X, y - 0.026, z), [(0.010, -0.003), (0.014, 0), (0.010, 0.003), (0.007, 0), (0.010, -0.003)], "steel", sides=10, turn=(90, 0, 0), bevel=0)
    # A needle, long and thin, that swings the other way.
    p.slab([(0.010, -0.04), (0.004, -0.36), (0, -0.40), (-0.004, -0.36), (-0.010, -0.04)], 0.005, "steel", at=(0, y, z - 0.030), bevel=0.001)
    return p


def dish(s):
    """Hangs from its hook at (s * 0.66, 1.914, 13.0). Kept upright by the game."""
    p = Part("Dish " + ("left" if s < 0 else "right"), 49)
    x, y, z = s * DISH_X, BALANCE[1] - 0.036, BALANCE[2]
    drop = 0.185
    p.lathe((x, y - 0.004, z), [(0, 0.006), (0.008, 0.004), (0.011, -0.004), (0.006, -0.012), (0, -0.014)], "brass", sides=10, bevel=0)
    for k in range(3):
        a = math.radians(30 + 120 * k)
        end = Vector((x + math.sin(a) * 0.148, y - drop + 0.012, z + math.cos(a) * 0.148))
        start = Vector((x, y - 0.012, z))
        n = 7
        for i in range(n):
            q = start.lerp(end, (i + 0.5) / n)
            p.ball(q, 0.0062, "brass", detail=0, squash=(0.8, 1.9, 0.8))
        p.ball(end, 0.010, "gilt", detail=1)
    p.lathe((x, y - drop, z), [(0, -0.022), (0.070, -0.018), (0.125, -0.004), (0.158, 0.016), (0.161, 0.021), (0.153, 0.021), (0.120, 0.004), (0.070, -0.008), (0, -0.012)], "brass", sides=26, bevel=0, base_wear=0.1)
    floor_ = y - drop - 0.010
    if s < 0:  # yours: a crate, corded
        with p.at((x, floor_ + 0.054, z), (0, 24, 0)):
            p.box((0, 0, 0), (0.125, 0.105, 0.115), "wood_pale", bevel=0.004)
            for a, b in ((0.036, 0), (-0.036, 0)):
                p.box((a, 0, 0), (0.014, 0.111, 0.121), "wood", bevel=0.002)
            p.box((0, 0, 0), (0.130, 0.009, 0.120), "linen", bevel=0, tint=(0.6, 0.45, 0.25))
    else:  # theirs: something wrapped, with a bow
        with p.at((x, floor_, z), (0, 0, 0), 1.25):
            p.lathe((0, 0, 0), [(0, 0), (0.040, 0.0), (0.056, 0.022), (0.050, 0.055), (0.016, 0.082), (0.014, 0.090), (0.034, 0.112), (0.030, 0.112), (0, 0.094)], "velvet", sides=12, bevel=0, smooth=30)
            p.lathe((0, 0.084, 0), [(0.016, -0.006), (0.021, 0), (0.016, 0.006)], "gilt", sides=10, bevel=0)
    return p


def _outside(shape, high):
    """The outer profile from the rim down, as (radius, height) in metres."""
    points = SHAPES[shape]
    rim = max(range(len(points)), key=lambda i: (points[i][1], points[i][0]))
    return [(q * high, h * high) for q, h in reversed(points[:rim + 1])]


def knit_drape(p, shape, high, angle, wide, drop):
    """A striped blanket hung out over the rim to air: whose bed this was."""
    line = _outside(shape, high)
    steps = [0.0]
    for a, b in zip(line, line[1:]):
        steps.append(steps[-1] + math.dist(a, b))

    def where(u, v):
        t = (v - 0.18) / 0.82 * drop
        if t <= 0:
            q, h = line[0][0] * (1 + 1.4 * t / drop), line[0][1]
        else:
            i = max(k for k in range(len(steps)) if steps[k] <= t)
            j = min(i + 1, len(line) - 1)
            f = (t - steps[i]) / max(1e-6, steps[j] - steps[i]) if j > i else 0
            q, h = (line[i][n] + (line[j][n] - line[i][n]) * f for n in (0, 1))
            if i and q < line[0][0]:  # cloth hangs straight past a neck
                q = line[0][0] + (q - line[0][0]) * 0.35
        q += 0.005 + 0.0025 * math.sin(u * 14)
        a = math.radians(angle) + (u - 0.5) * wide / max(0.02, max(q, line[0][0]))
        return (math.sin(a) * q, h + 0.004, -math.cos(a) * q)
    toward = (math.sin(math.radians(angle)), 0.3, -math.cos(math.radians(angle)))
    sheet(p, where, 6, 11, "linen", toward=toward, tint=lambda u, v: OAT if int(v * 11) % 3 == 0 else WINE)


def window(p, shape, high, angle, at, size):
    """A round hole somebody cut in a pot, with a light left on."""
    line = _outside(shape, high)
    i = min(range(len(line) - 1), key=lambda k: abs((line[k][1] + line[k + 1][1]) / 2 - at * high) if line[k][1] >= at * high >= line[k + 1][1] else 9)
    (q0, h0), (q1, h1) = line[i], line[i + 1]
    f = (h0 - at * high) / max(1e-6, h0 - h1)
    q = q0 + (q1 - q0) * f
    lean = math.degrees(math.atan2(q1 - q0, h0 - h1))
    with p.at((math.sin(math.radians(angle)) * q, at * high, -math.cos(math.radians(angle)) * q), (0, -angle, 0)):
        with p.at((0, 0, 0), (-90 + lean * -1, 0, 0)):
            p.lathe((0, 0, 0), [(size * 0.98, -size * 0.5), (size * 1.22, -size * 0.2), (size * 1.22, size * 0.14), (size * 0.98, size * 0.18), (size * 0.92, 0)], "brass", sides=14, bevel=0)
            p.rod((0, -0.0, 0), size * 0.95, size * 0.10, "glow", sides=14, bevel=0, tint=(0.42, 0.13, 0.018))
            for w, d in ((size * 0.14, size * 1.9), (size * 1.9, size * 0.14)):
                p.box((0, size * 0.09, 0), (w, size * 0.10, d), "wood_dark", bevel=0)


HOMES = [
    # shape, height, x along the shelf, surface, tint, width; smallest first.
    ("bowl", 0.045, 1.72, "ceramic", (0.90, 0.80, 0.60)), ("jar", 0.105, 1.46, "ceramic", (0.42, 0.56, 0.60)), ("kettle", 0.155, 1.12, "ceramic", (0.75, 0.42, 0.32)),
    ("jar", 0.260, 0.70, "stone", (1.0, 0.85, 0.7)), ("kettle", 0.250, 0.22, "enamel_cream", (1, 1, 1)), ("pan", 0.230, -0.34, "enamel_blue", (1, 1, 1)), ("urn", 0.430, -0.92, "brass", (1, 1, 1)), ("jar", 0.440, -1.50, "enamel_red", (1, 1, 1)),
]


def shelf_height(x):
    return 2.30 + 0.085 * math.cos(x * 0.72)


def homes():
    """The long shelf over the balance: every home it has outgrown, first one on the right."""
    p = Part("Homes", 50)
    z = 13.06
    n = 26
    xs = [-2.05 + 4.15 * i / n for i in range(n + 1)]
    outline = [(x, shelf_height(x)) for x in xs] + [(x, shelf_height(x) - 0.035) for x in reversed(xs)]
    outline.reverse()
    p.slab(outline, 0.25, "wood", at=(0, 0, z - 0.115), bevel=0.006, grain=0, tint=(0.9, 0.8, 0.75))
    # A cut-out edge, painted, like the shelf in a doll's house.
    lace = [(x, shelf_height(x) - 0.004) for x in xs]
    m = 78
    for i in range(m + 1):
        x = 2.10 - 4.15 * i / m
        lace.append((x, shelf_height(x) - 0.030 - 0.026 * abs(math.sin(i * math.pi / 3))))
    lace.reverse()
    p.slab(lace, 0.010, "enamel_red", at=(0, 0, z - 0.127), bevel=0)
    for x in (-1.90, -1.20, 1.20, 1.95):
        y = shelf_height(x) - 0.035
        p.tube([(x, y - 0.20, 13.19), (x, y - 0.17, 13.10), (x, y - 0.01, 12.975)], 0.012, "iron", sides=6, bend=0.08)
        p.box((x, y - 0.10, 13.19), (0.030, 0.22, 0.012), "iron", bevel=0.003)
    for i, (shape, high, x, surface, tint) in enumerate(HOMES):
        y = shelf_height(x)
        vessel(p, shape, (x, y, z - 0.01), high, surface, tint, spin=25 if shape == "kettle" else 0, lidded=False, sides=20)
        if i >= 1:
            with p.at((x, y, z - 0.01)):
                knit_drape(p, shape, high, 32 * (-1) ** i, 0.05 + high * 0.30, 0.02 + high * 0.42)
                at = {"jar": 0.42, "kettle": 0.36, "pan": 0.50, "urn": 0.52}[shape]
                window(p, shape, high, -14 * (-1) ** i, at, high * (0.120 if shape != "pan" else 0.18))
    # The first of all: a thimble, in a gilt shrine with a door that locks and a light that is never out.
    x = 1.96
    y = shelf_height(x)
    with p.at((x, y, z - 0.035), (0, 10, 0)):
        p.box((0, 0.012, 0), (0.20, 0.024, 0.15), "wood_dark", bevel=0.005)
        p.box((0, 0.030, 0), (0.17, 0.014, 0.12), "gilt", bevel=0.004)
        arch = [(0.080, 0.036), (0.080, 0.150), *arc((0, 0.150), 0.080, 0, 180, 12)[1:-1], (-0.080, 0.150), (-0.080, 0.036)]
        hole = [(0.058, 0.044), (0.058, 0.150), *arc((0, 0.150), 0.058, 0, 180, 12)[1:-1], (-0.058, 0.150), (-0.058, 0.044)]
        p.slab(arch, 0.012, "gilt", at=(0, 0, -0.055), holes=[hole], bevel=0.002)
        p.slab(arch, 0.010, "velvet", at=(0, 0, 0.045), bevel=0)
        for s in (-1, 1):
            p.box((s * 0.076, 0.095, -0.004), (0.008, 0.115, 0.095), "gilt", bevel=0.001)
        for k in range(12):
            a = math.radians(-8 + 196 * k / 11)
            p.lathe((math.cos(a) * 0.092, 0.152 + math.sin(a) * 0.092, -0.050), [(0.006, -0.012), (0, 0.018)], "gilt", sides=5, turn=(0, 0, math.degrees(a) - 90), bevel=0)
        p.ball((0, 0.046, -0.008), 0.034, "velvet", squash=(1.15, 0.45, 1.0), detail=2, tint=(1.4, 1.2, 1.2))
        p.lathe((0, 0.056, -0.008), [(0.0170, 0), (0.0180, 0.004), (0.0160, 0.006), (0.0140, 0.026), (0.0090, 0.033), (0, 0.035)], "steel", sides=12, bevel=0, base_wear=0.2)
        p.lathe((0, 0.196, -0.006), [(0, 0.020), (0.013, 0.008), (0.010, -0.012), (0, -0.016)], "glow", sides=8, bevel=0, tint=(1.0, 0.80, 0.45))
    return unseen(p, lambda n, c: n.z > 0.45)


def unseen(p, hidden):
    """Drop the faces no player can stand in front of: hidden(normal, middle) -> bool."""
    p.bm.normal_update()
    bmesh.ops.delete(p.bm, geom=[f for f in p.bm.faces if hidden(f.normal, f.calc_center_median())], context="FACES")
    return p


def _plank(p, s, y, a, b, deep=0.27):
    """A shelf on the side wall: board and lip."""
    x = s * (ROOM_X - deep / 2)
    p.box((x, y - 0.014, (a + b) / 2), (deep, 0.028, b - a), "wood", grain=2, bevel=0.005, tint=(0.85, 0.78, 0.74))
    p.box((s * (ROOM_X - deep - 0.006), y + 0.004, (a + b) / 2), (0.014, 0.050, b - a), "wood_dark", grain=2, bevel=0.004)


def _hanging(p, s, a, b, high, low, surface, tint, bulge=0.10, folds=0.0, size=None):
    """Cloth hung on a side wall from a rod, with whatever is behind it pushing out."""
    x = ROOM_X - 0.07
    p.rod((s * (x - 0.01), high + 0.02, (a + b) / 2), 0.014, b - a + 0.10, "brass", axis="z", sides=8, bevel=0)

    def where(u, v):
        z = a + (b - a) * u
        out = bulge * math.sin(math.pi * min(1, v * 1.05)) ** 1.5 * (0.5 + 0.5 * math.sin(math.pi * u)) if v < 0.95 else 0
        out += folds * (0.4 + 0.6 * v) * (1 + math.sin(u * math.pi * 11 + 0.8 * math.sin(v * 3)))
        return (s * (x - 0.02 - out), high - (high - low) * v + 0.02 * math.sin(u * 5) * v, z)
    sheet(p, where, 26 if folds else 10, 10, surface, tint, toward=(-s, 0, 0), size=size)
    for i in range(int((b - a) / 0.13)):
        z = a + 0.06 + i * 0.13
        p.lathe((s * (x - 0.012), high + 0.02, z), [(0.018, -0.004), (0.021, 0), (0.018, 0.004)], "brass", sides=8, turn=(90, 0, 0), bevel=0)
    n = int((b - a) / 0.05)
    for i in range(n):
        q = where((i + 0.5) / n, 1.0)
        p.box((q[0], q[1] - 0.028, q[2]), (0.006, 0.060, 0.014), "linen", bevel=0, tint=OAT, turn=(p.random.uniform(-10, 10), 0, 0))


def left_wall():
    """Stock, a carpet with something behind it, more stock, and the window on the dark."""
    p = Part("Left wall", 51)
    s = -1
    for y, tall, seed in ((0.34, 0.40, 1), (0.86, 0.38, 2), (1.36, 0.34, 3), (1.80, 0.36, 4)):
        _plank(p, s, y, 8.29, 9.47)
        stock(p, 8.31, 9.46, y, s * 2.26, tall, seed, 1)
    for z, w in ((8.52, 0.15), (8.90, 0.17), (9.27, 0.14)):
        basket(p, (s * 2.23, 0, z), w, 0.22)
    _hanging(p, s, 9.60, 10.74, 2.12, 0.42, "rug", (1, 1, 1), bulge=0.16)
    vessel(p, "kettle", (s * 2.21, 0, 10.05), 0.30, "copper", spin=-60)
    vessel(p, "jar", (s * 2.24, 0, 10.45), 0.34, "ceramic", (0.42, 0.55, 0.60))
    for y, tall, seed in ((0.30, 0.36, 5), (0.76, 0.36, 6), (1.22, 0.44, 7)):
        _plank(p, s, y, 10.86, 12.04)
        stock(p, 10.88, 12.03, y, s * 2.26, tall, seed, 1)
    _plank(p, s, 1.76, 10.86, 12.04)
    wools(p, (s * 2.24, 1.76, 11.08))
    stock(p, 11.26, 12.03, 1.76, s * 2.26, 0.34, 18, 1)
    # The window, for the cold light on the trader's shoulder.
    with p.at((s * (ROOM_X - 0.01), 1.52, 12.66), (0, 0, -90)):
        p.lathe((0, 0, 0), [(0.150, 0.02), (0.150, 0.055), (0.175, 0.065), (0.215, 0.060), (0.230, 0.035), (0.230, -0.02)], "brass", sides=26, bevel=0)
    b = bmesh.new()
    face = b.faces.new([b.verts.new((s * (ROOM_X - 0.012), 1.52 + y, 12.66 + z)) for z, y in arc((0, 0), 0.155, 0, 360, 24)[:-1]])
    face.normal_update()
    if face.normal.x < 0:
        face.normal_flip()
    p.add(b, "glow", tint=(0.045, 0.075, 0.16), bevel=0)
    for z, y, w in ((12.60, 1.58, 0.010), (12.72, 1.47, 0.007), (12.70, 1.61, 0.006), (12.57, 1.45, 0.006), (12.64, 1.50, 0.005)):
        p.box((s * (ROOM_X - 0.016), y, z), (0.002, w, w), "glow", bevel=0, tint=(0.8, 0.85, 1.0))
    for a in (0, 90):
        p.box((s * (ROOM_X - 0.030), 1.52, 12.66), (0.014, 0.31, 0.016), "brass", bevel=0.003, turn=(a, 0, 0))
    for i in range(8):
        a = math.radians(22.5 + 45 * i)
        p.screw((s * (ROOM_X - 0.073), 1.52 + math.sin(a) * 0.195, 12.66 + math.cos(a) * 0.195), (1, 0, 0), "brass", 0.012)
    # Its back brush, on a nail, where a long arm finds it.
    with p.at((-1.52, 1.72, 13.09), (0, 0, 9)):
        p.tube([(0, 0, 0), (0.01, -0.22, -0.012), (0, -0.44, 0)], 0.011, "wood_pale", sides=8)
        p.box((0, -0.52, 0), (0.075, 0.18, 0.030), "wood_pale", bevel=0.012)
        p.box((0, -0.52, -0.030), (0.062, 0.165, 0.034), "canvas", bevel=0.004, tint=(1.3, 1.1, 0.8))
        p.tube([(0, 0.0, 0), (0.012, 0.035, 0), (-0.012, 0.035, 0)], 0.003, "linen", sides=4, closed=True, tint=WINE)
    return unseen(p, lambda n, c: n.x < -0.45 or (n.y < -0.9 and c.y < 0.25))


def basket(p, at, r, high, tint=(0.80, 0.62, 0.38)):
    with p.at(at):
        n = 4
        for i in range(n):
            y = high * (i + 0.5) / n
            q = r * (0.80 + 0.22 * math.sin(math.pi * (0.15 + 0.62 * i / n)))
            p.lathe((0, y, 0), [(q, -high / n / 2), (q + 0.010, 0), (q, high / n / 2)], "wood_pale", sides=12, bevel=0, tint=tuple(c * (1 - 0.12 * (i % 2)) for c in tint))
        p.lathe((0, high, 0), [(r * 0.86, -0.012), (r * 0.98, 0.0), (r * 0.86, 0.014), (r * 0.80, 0.0)], "wood_pale", sides=14, bevel=0, tint=tint)
        for i in range(4):
            a, d = i * 1.57 + p.random.uniform(-0.3, 0.3), r * 0.42
            kind, surface, shade = p.random.choice([w for w in WARES if w[0] not in ("bowl", "pan", "kettle")])
            vessel(p, kind, (math.cos(a) * d, high * 0.45, math.sin(a) * d), p.random.uniform(0.15, 0.20), surface, shade, turn=(math.sin(a) * 24, 0, -math.cos(a) * 24), sides=9)


def wools(p, at):
    """Whose scarf? This is whose."""
    with p.at(at):
        lathed(p, "bowl", (0, 0, 0), 0.115, "wood_pale", sides=16, wide=1.25)
        for c, r, tint in (((0.0, 0.115, -0.045), 0.058, WINE), ((0.01, 0.110, 0.050), 0.052, OAT), ((-0.015, 0.170, 0.008), 0.050, WINE)):
            p.ball(c, r, "linen", detail=2, tint=tint)
            for k in range(4):
                with p.at(c, (k * 47, k * 80, 20)):
                    p.lathe((0, 0, 0), [(r * 0.99, -0.004), (r * 1.05, 0), (r * 0.99, 0.004)], "linen", sides=14, bevel=0, tint=tuple(q * 0.75 for q in tint))
        for turn in ((20, 0, 28), (-24, 0, 16)):
            with p.at((0.0, 0.17, 0.0), turn):
                p.rod((0, 0.05, 0), 0.0042, 0.27, "brass", sides=6, bevel=0)
                p.ball((0, 0.19, 0), 0.010, "enamel_red", detail=1)


def right_wall():
    """Rolled rugs and aprons, more stock, a cupboard with a lodger, and things drying."""
    p = Part("Right wall", 52)
    r = p.random
    s = 1
    lathed(p, "pan", (2.23, 0, 8.60), 0.34, "wood", (0.8, 0.75, 0.7), sides=18, wide=0.92)
    for x, z, high, surface, tint, lean in ((2.26, 8.50, 1.62, "rug", (1, 1, 1), (3, 0, -2)), (2.18, 8.63, 1.40, "linen", ROSE, (-2, 0, 3)), (2.29, 8.70, 1.75, "rug", (0.7, 1.0, 1.5), (-4, 0, -1)), (2.17, 8.50, 1.22, "linen", OCHRE, (4, 0, 4))):
        with p.at((x, 0.03, z), lean):
            p.rod((0, high / 2, 0), 0.052, high, surface, sides=12, tint=tint, bevel=0.006)
            for turn in (0.018, 0.034):
                p.lathe((0, high + 0.001, 0), [(turn, 0), (turn + 0.005, 0.003), (turn + 0.010, 0)], "linen", sides=12, bevel=0, tint=OAT)
            p.lathe((0, high * 0.72, 0), [(0.052, -0.012), (0.058, 0), (0.052, 0.012)], "linen", sides=12, bevel=0, tint=(0.6, 0.45, 0.28))
    # Three aprons on hooks: patched, striped, scorched.
    for z, w, low, surface, tint in ((8.95, 0.20, 0.98, "leather", (1, 1, 1)), (9.20, 0.24, 0.78, "linen", lambda u, v: TEAL if int(u * 10) % 2 else OAT), (9.42, 0.20, 1.08, "canvas", (0.95, 0.9, 0.8))):
        p.tube([(2.40, 1.92, z), (2.33, 1.91, z), (2.31, 1.96, z)], 0.009, "brass", sides=6, bend=0.03)
        sheet(p, lambda u, v, z=z, w=w, low=low: (2.325 - 0.05 * math.sin(math.pi * v * 0.9) - 0.020 * math.sin(u * 13), 1.90 - (1.90 - low) * v, z + (u - 0.5) * w * (0.35 + 1.0 * v ** 0.6)), 10, 8, surface, tint, toward=(-1, 0, 0))
    vessel(p, "urn", (2.22, 0, 9.05), 0.62, "brass", spin=40)
    vessel(p, "jar", (2.24, 0, 9.36), 0.34, "ceramic", (0.60, 0.30, 0.22))
    for y, tall, seed in ((0.32, 0.38, 11), (0.80, 0.36, 12), (1.28, 0.32, 13), (1.74, 0.38, 14)):
        _plank(p, s, y, 9.58, 10.74)
        stock(p, 9.60, 10.73, y, s * 2.26, tall, seed, -1)
    # A cupboard of small doors, no two the same; one is open and lit, and is a bedroom.
    z0, z1 = 10.86, 12.04
    p.box((2.29, 1.04, (z0 + z1) / 2), (0.22, 2.00, z1 - z0), "wood_dark", bevel=0.012)
    p.box((2.27, 2.065, (z0 + z1) / 2), (0.29, 0.05, z1 - z0 + 0.06), "wood", bevel=0.014, grain=2)
    p.box((2.27, 0.05, (z0 + z1) / 2), (0.28, 0.10, z1 - z0 + 0.03), "wood", bevel=0.014, grain=2)
    paints = [("enamel_green", (1, 1, 1)), ("wood", (0.9, 0.8, 0.75)), ("enamel_cream", (0.8, 0.78, 0.72)), ("enamel_blue", (1, 1, 1)), ("wood_pale", (0.8, 0.75, 0.7)), ("enamel_red", (0.95, 0.95, 0.95))]
    k = 0
    for y, high, count in ((0.12, 0.50, 2), (0.64, 0.40, 3), (1.06, 0.44, 2), (1.52, 0.48, 3)):
        w = (z1 - z0 - 0.04) / count
        for i in range(count):
            z = z0 + 0.02 + (i + 0.5) * w
            surface, tint = paints[(k * 5 + 2) % 6]
            k += 1
            if (y, i) == (1.06, 0):
                bedroom(p, (2.18, y, z), high, w)
                continue
            with p.at((2.172, y + high / 2, z), (0, -90, 0)):  # doors face the room
                p.box((0, 0, 0), (w - 0.016, high - 0.016, 0.022), surface, bevel=0.006, grain=1, tint=tint)
                kind = k % 3
                if kind == 0:
                    p.box((0, 0, 0.013), (w - 0.09, high - 0.10, 0.010), surface, bevel=0.005, grain=1, tint=tuple(c * 0.85 for c in tint))
                elif kind == 1:
                    for q in (-1, 0, 1):
                        p.box((q * (w - 0.09) / 3, 0, 0.012), ((w - 0.09) / 3 - 0.012, high - 0.09, 0.008), surface, bevel=0.003, grain=1, tint=tuple(c * 0.9 for c in tint))
                else:
                    for q in range(8):
                        p.box((0, (q - 3.5) * (high - 0.09) / 8, 0.013), (w - 0.08, 0.034, 0.008), surface, bevel=0.003, grain=0, tint=tuple(c * 0.9 for c in tint), turn=(35, 0, 0))
                p.lathe((w / 2 - 0.040, 0, 0.012), [(0, 0), (0.012, 0), (0.008, 0.010), (0.016, 0.022), (0, 0.030)], ("brass", "ceramic", "copper")[k % 3], sides=9, turn=(90, 0, 0), bevel=0)
                for q in (-1, 1):
                    p.rod((-w / 2 + 0.010, q * high * 0.32, 0.014), 0.007, 0.05, "brass", sides=6, bevel=0)
    # Over the counter's end: things drying.
    p.tube([(2.36, 2.02, 12.16), (2.20, 1.95, 12.65), (2.36, 2.00, 13.10)], 0.006, "linen", sides=5, bend=0.3, tint=(0.6, 0.45, 0.28))
    for i in range(9):
        t = (i + 0.7) / 9.6
        z = 12.16 + 0.95 * t
        x = 2.36 - 0.14 * math.sin(math.pi * t)
        y = 2.01 - 0.065 * math.sin(math.pi * t)
        if i % 3 == 0:
            dried_fish(p, (x, y - 0.02, z), 0.26 + 0.04 * (i % 2))
        elif i % 3 == 1:
            for q in range(5):
                p.ball((x + r.uniform(-0.01, 0.01), y - 0.04 - q * 0.040, z), 0.022, "ceramic", detail=1, tint=(0.75, 0.55, 0.40), squash=(1, 0.85, 1))
        else:
            for q in range(5):
                a = math.radians(q * 72 + 10)
                with p.at((x, y - 0.03, z), (math.cos(a) * 16, 0, math.sin(a) * 16)):
                    p.lathe((0, 0, 0), [(0.004, 0), (0.014, -0.03), (0.012, -0.09), (0, -0.145)], "enamel_red", sides=6, bevel=0, tint=(1.0, 0.7, 0.6))
    return unseen(p, lambda n, c: n.x > 0.45 or (n.y < -0.9 and c.y < 0.25))


def bedroom(p, at, high, w):
    """One cupboard is let. A cot, a candle, and the door left open."""
    x, y, z = at
    p.box((x + 0.004, y + high / 2, z), (0.012, high - 0.02, w - 0.02), "enamel_blue", bevel=0, tint=(0.8, 0.8, 1.0))
    for q in (-1, 1):
        p.box((x - 0.035, y + high / 2, z + q * (w / 2 - 0.014)), (0.075, high, 0.016), "wood", grain=1, bevel=0.003)
        p.box((x - 0.035, y + high / 2 + q * (high / 2 - 0.008), z), (0.075, 0.016, w - 0.03), "wood", grain=2, bevel=0.003)
    p.box((x - 0.035, y + 0.065, z - 0.04), (0.060, 0.020, 0.30), "wood_pale", bevel=0.004)
    p.box((x - 0.036, y + 0.090, z - 0.02), (0.062, 0.035, 0.25), "linen", bevel=0.012, segments=2, tint=WINE)
    for i in range(3):
        p.box((x - 0.036, y + 0.0905, z + 0.06 - i * 0.075), (0.064, 0.037, 0.022), "linen", bevel=0.010, tint=OAT)
    p.box((x - 0.036, y + 0.100, z - 0.165), (0.055, 0.030, 0.060), "linen", bevel=0.012, segments=2)
    p.lathe((x - 0.035, y + 0.016, z + 0.17), [(0, 0), (0.022, 0), (0.018, 0.09), (0.026, 0.095), (0, 0.10)], "wood_pale", sides=10, bevel=0)
    p.lathe((x - 0.035, y + 0.115, z + 0.17), [(0.006, 0), (0.007, 0.030), (0, 0.032)], "ceramic", sides=7, bevel=0)
    p.lathe((x - 0.035, y + 0.150, z + 0.17), [(0, 0), (0.007, 0.010), (0, 0.034)], "glow", sides=6, bevel=0, tint=(1.0, 0.72, 0.35))
    p.box((x - 0.012 - w * 0.105, y + high / 2, z - w / 2 - 0.004), (w * 0.21, high - 0.02, 0.018), "enamel_cream", bevel=0.005, grain=1, tint=(0.85, 0.82, 0.76))


def dried_fish(p, at, long):
    with p.at(at, (0, 90, 0)):
        p.lathe((0, 0, 0), [(0, 0.02), (0.012, 0), (0.030, -0.25 * long), (0.026, -0.55 * long), (0.008, -0.82 * long), (0, -0.84 * long)], "steel", sides=8, bevel=0, tint=(0.95, 0.80, 0.60))
        p.slab([(0, -0.78 * long), (0.030, -1.0 * long), (0, -0.93 * long), (-0.030, -1.0 * long)], 0.004, "steel", at=(0, 0, -0.002), bevel=0, tint=(0.8, 0.65, 0.5))


def back_curtain():
    """A faded curtain behind the counter, so that the trader and the balance stand clear of it."""
    p = Part("Back curtain", 53)
    x0, x1 = -2.0, 1.98
    p.rod(((x0 + x1) / 2, 2.150, 13.150), 0.013, x1 - x0 + 0.1, "brass", axis="x", sides=8, bevel=0)

    def fold(u, v):
        return math.sin(u * math.pi * 26 + 1.6 * math.sin(v * 2.2) + 1.5 * math.sin(u * 17))

    def where(u, v):
        return (x0 + (x1 - x0) * u, 2.150 - 1.36 * v - 0.03 * abs(math.sin(u * math.pi * 9)) * (1 - v), 13.163 + 0.024 * fold(u, v) * (0.35 + 0.65 * v))

    def tint(u, v):
        pale = 1.25 + 0.5 * math.exp(-((u - 0.345) / 0.10) ** 2)  # rubbed pale by a back
        pale *= 0.80 - 0.32 * fold(u, v)
        return tuple(c * (0.9 - 0.25 * fold(u, v)) for c in OCHRE) if 0.90 < v < 0.95 else tuple(c * pale for c in TEAL)
    sheet(p, where, 100, 20, "linen", tint, toward=(0, 0, -1))
    # Small stars, sewn on by the same hand as the scarf.
    r = random.Random(12)
    for i in range(20):
        x, y = r.uniform(x0 + 0.1, x1 - 0.1), r.uniform(1.05, 2.05)
        size = r.uniform(0.016, 0.030)
        star = []
        for k in range(8):
            a = math.pi * k / 4 + 0.3 * i
            q = size if k % 2 == 0 else size * 0.38
            star.append((x + math.cos(a) * q, y + math.sin(a) * q))
        p.slab(star, 0.003, "linen", at=(0, 0, 13.128), bevel=0, tint=(0.95, 0.78, 0.42))
    return p


def _hook(p, x, y0, y1, z):
    p.tube([(x, y0, z), (x, y1 + 0.03, z)], 0.0035, "iron", sides=5)
    p.tube([(x, y1 + 0.03, z), (x + 0.018, y1 + 0.01, z), (x, y1 - 0.012, z), (x - 0.014, y1, z)], 0.0035, "iron", sides=5, bend=0.01)


def awning_y(x):
    return RIDGE - 0.10 - 0.62 * (abs(x) / 2.40) ** 1.15


def overhead():
    """Everything that would not go on a shelf hangs from the poles, above head height."""
    p = Part("Overhead", 54)
    r = p.random
    things = [
        # pole, x, bottom of the thing, kind, height, surface, tint
        (0, -1.55, 2.22, "kettle", 0.22, "enamel_cream", (1, 1, 1)), (0, -1.10, 2.28, "pan", 0.17, "copper", (1, 1, 1)), (0, 1.25, 2.24, "kettle", 0.26, "copper", (1, 1, 1)), (0, 1.75, 2.18, "gourd", 0.28, "wood_pale", (0.8, 0.6, 0.35)),
        (1, -1.80, 2.16, "pan", 0.15, "iron", (1, 1, 1)), (1, -1.32, 2.24, "kettle", 0.24, "enamel_blue", (1, 1, 1)), (1, -0.80, 2.40, "gourd", 0.30, "wood_pale", (0.9, 0.7, 0.4)), (1, 1.60, 2.18, "kettle", 0.20, "enamel_red", (1, 1, 1)), (1, 1.15, 2.30, "pan", 0.16, "brass", (1, 1, 1)),
        (2, -1.86, 2.15, "gourd", 0.27, "wood_pale", (0.65, 0.45, 0.28)), (2, -1.45, 2.22, "kettle", 0.27, "brass", (1, 1, 1)), (2, 1.85, 2.15, "kettle", 0.22, "steel", (1, 1, 1)),
        (3, -1.95, 2.13, "kettle", 0.19, "enamel_green", (1.2, 1.2, 1.2)), (3, 1.90, 2.14, "pan", 0.14, "copper", (1, 1, 1)),
    ]
    for pole_, x, y, kind, high, surface, tint in things:
        z = POLES[pole_] + r.uniform(-0.02, 0.02)
        spin = r.uniform(-60, 60)
        if kind == "pan":  # by one ear, showing its bottom
            _hook(p, x, awning_y(x), y + high * 1.85, z)
            vessel(p, kind, (x + high * 0.4, y + high * 1.05, z), high, surface, tint, turn=(0, 0, 83), lidded=False)
        else:
            _hook(p, x, awning_y(x), y + high * (1.26 if kind == "kettle" else 1.12), z)
            vessel(p, kind, (x, y, z), high, surface, tint, spin=spin, sides=14)
    # A net of floats and small jugs slung between two poles.
    a, b = Vector((-0.55, 2.86, POLES[0])), Vector((-0.75, 2.84, POLES[1]))
    cols, rows = 11, 7

    def at(i, j):
        return a.lerp(b, i / cols) + Vector(((j / rows - 0.5) * 0.62, -0.36 * math.sin(math.pi * i / cols) * (1 - (2 * j / rows - 1) ** 2) - 0.03, 0))
    for j in range(rows + 1):
        p.tube([at(i, j) for i in range(cols + 1)], 0.0030, "linen", sides=3, bend=0, tint=(0.45, 0.36, 0.24))
    for i in range(1, cols):
        p.tube([at(i, j) for j in range(rows + 1)], 0.0030, "linen", sides=3, bend=0, tint=(0.45, 0.36, 0.24))
    for u, v, size, surface, tint in ((0.35, 0.40, 0.085, "enamel_blue", (1, 1, 1)), (0.50, 0.60, 0.095, "wood_pale", (0.9, 0.7, 0.45)), (0.64, 0.42, 0.080, "enamel_red", (1, 1, 1)), (0.49, 0.36, 0.070, "ceramic", (0.42, 0.56, 0.50)), (0.76, 0.58, 0.060, "brass", (1, 1, 1)), (0.24, 0.58, 0.060, "ceramic", (0.8, 0.7, 0.5))):
        q = at(u * cols, v * rows) + Vector((0, size, 0))
        p.ball(q, size, surface, detail=2 if size > 0.075 else 1, tint=tint)
        p.lathe(q + Vector((0, size * 0.9, 0)), [(size * 0.28, 0), (size * 0.30, size * 0.18), (0, size * 0.2)], "wood_dark", sides=8, bevel=0)
    # The next home, with a bow on. Bought early; it still needs a hole for the tail.
    x, z = -1.62, 12.46
    velvet = (1.6, 1.3, 1.3)
    vessel(p, "pan", (x, 2.36, z), 0.42, "copper", sides=26, lidded=False)
    for a_ in (30, 150, 270):
        c = (math.sin(math.radians(a_)) * 0.24, math.cos(math.radians(a_)) * 0.24)
        p.tube([(x + c[0], 2.78, z + c[1]), (x + c[0] * 0.2, awning_y(x) + 0.12, z + c[1] * 0.2)], 0.007, "linen", sides=5, tint=(0.62, 0.48, 0.30))
    p.lathe((x, 2.55, z), [(0.238, -0.022), (0.244, 0), (0.238, 0.022)], "velvet", sides=26, bevel=0, tint=velvet)
    for s in (-1, 1):
        p.tube([(x + 0.03, 2.55, z - 0.250), (x + 0.03 + s * 0.085, 2.61, z - 0.285), (x + 0.03 + s * 0.095, 2.535, z - 0.285), (x + 0.03, 2.55, z - 0.255)], 0.013, "velvet", sides=6, bend=0.04, tint=velvet)
        p.tube([(x + 0.03, 2.55, z - 0.255), (x + 0.03 + s * 0.045, 2.46, z - 0.262), (x + 0.03 + s * 0.060, 2.38, z - 0.250)], 0.010, "velvet", sides=5, bend=0.03, tint=velvet)
    p.ball((x + 0.03, 2.55, z - 0.262), 0.022, "velvet", detail=1, tint=velvet)
    # Beads tied back on each side of the ship's door.
    for s in (-1, 1):
        for i in range(6):
            n = 15
            tint = (OCHRE, WINE, TEAL, OAT, ROSE)[i % 5]
            for k in range(n):
                t = k / n
                pinch = math.exp(-((t - 0.52) / 0.20) ** 2)
                x = s * (0.95 + 0.040 * i * (1 - 0.75 * pinch))
                p.ball((x, 2.10 - 1.65 * t, 8.185 + 0.012 * (i % 2)), 0.0165 if k % 4 else 0.023, "ceramic" if k % 4 else "wood_pale", detail=0, tint=tint if k % 4 else (0.8, 0.6, 0.4), squash=(1, 1.5, 1))
    return p


HANG = {"colander": (-1.40, 1.80, 12.46), "teapot": (1.32, 2.15, 11.96), "shade": (0.05, 2.46, 9.95)}


def _shade_lamp(p, x, y, z, kind):
    """Lamps are pots too. The mouth of the pot is where the light falls out."""
    p.tube([(x, awning_y(x) + 0.05, z), (x + 0.004, (awning_y(x) + y) / 2, z), (x, y + 0.13, z)], 0.006, "rubber", sides=5)
    turn = (180, 40 if kind == "teapot" else 0, 0)
    with p.at((x, y + 0.13, z), turn):
        if kind == "colander":
            p.lathe((0, 0, 0), [(0, -0.01), (0.05, -0.008), (0.115, 0.022), (0.160, 0.085), (0.172, 0.135), (0.186, 0.140), (0.184, 0.148), (0.164, 0.144), (0.150, 0.088), (0.108, 0.032), (0, 0.006)], "copper", sides=26, bevel=0, base_wear=0.08)
            for q, rise, count in (((0.090, 0.0125), -2.2, 8), ((0.139, 0.054), -0.75, 14)):
                for i in range(count):
                    a = 2 * math.pi * (i + 0.5 * (count > 8)) / count
                    n = Vector((math.sin(a), rise, math.cos(a))).normalized()
                    spin = Vector((0, 1, 0)).rotation_difference(n).to_matrix().to_4x4()
                    b = bmesh.new()
                    bmesh.ops.create_circle(b, cap_ends=True, segments=6, radius=0.010)
                    bmesh.ops.transform(b, matrix=Matrix.Rotation(-math.pi / 2, 4, "X"), verts=b.verts)
                    p.add(b, "glow", m=Matrix.Translation(Vector((math.sin(a) * q[0], q[1], math.cos(a) * q[0])) + n * 0.0035) @ spin, bevel=0, tint=(1.0, 0.62, 0.25))
        elif kind == "teapot":
            p.lathe((0, 0, 0), [(0, -0.02), (0.06, -0.015), (0.115, 0.03), (0.125, 0.075), (0.100, 0.120), (0.104, 0.128), (0.092, 0.124), (0.112, 0.075), (0, 0.010)], "enamel_blue", sides=20, bevel=0, base_wear=0.12)
            p.tube([(0.10, 0.07, 0), (0.17, 0.055, 0), (0.185, -0.01, 0), (0.225, -0.03, 0)], lambda t: 0.022 - 0.011 * t, "enamel_blue", sides=8, bend=0.03)
            p.tube([(-0.105, 0.035, 0), (-0.185, 0.030, 0), (-0.175, 0.100, 0), (-0.100, 0.100, 0)], 0.008, "enamel_blue", sides=6, bend=0.035)
        else:
            p.lathe((0, 0, 0), [(0, -0.03), (0.035, -0.03), (0.045, 0.0), (0.030, 0.015), (0.075, 0.025), (0.150, 0.085), (0.185, 0.135), (0.185, 0.147)], "enamel_green", sides=26, bevel=0, base_wear=0.10)
            p.lathe((0, 0, 0), [(0.183, 0.146), (0.145, 0.095), (0.070, 0.040), (0, 0.032)], "enamel_cream", sides=26, bevel=0, tint=(0.8, 0.72, 0.6))
            p.lathe((0, 0.140, 0), [(0.183, -0.007), (0.192, 0), (0.183, 0.009)], "brass", sides=26, bevel=0)
    r = {"colander": 0.048, "teapot": 0.030, "shade": 0.048}[kind]
    drop = 0.030 if kind == "colander" else 0.062  # the trader's lamp hangs its bulb in plain sight
    p.lathe((x, y + drop - 0.02, z), [(0, -r * 1.2), (r * 0.7, -r * 0.8), (r, 0), (r * 0.72, r * 0.75), (r * 0.4, r * 1.2), (0, r * 1.2)], "glow", sides=12, bevel=0, tint=(1.0, 0.72, 0.38))


def hung_lamps():
    p = Part("Hanging lamps", 55)
    for kind, (x, y, z) in HANG.items():
        _shade_lamp(p, x, y, z, kind)
    return p


FISH = (0.70, 2.86, 10.95)  # where its string is tied


def _fish_skin(p, rings, seed, sides=12):
    """Paper patches on wire hoops: rings are (x, half height, half width, centre y)."""
    r = random.Random(seed)
    index = p._index("glow")
    X, Y, Z = FISH[0], FISH[1] - 0.46, FISH[2]
    grid = [[p.bm.verts.new((X + x, Y + cy + math.cos(2 * math.pi * k / sides) * h, Z + math.sin(2 * math.pi * k / sides) * w)) for k in range(sides)] for x, h, w, cy in rings]
    papers = [(0.150, 0.012, 0.006), (0.190, 0.045, 0.006), (0.200, 0.085, 0.020), (0.110, 0.008, 0.016), (0.160, 0.030, 0.012), (0.040, 0.050, 0.036)]
    for one, two in zip(grid, grid[1:]):
        for k in range(sides):
            j = (k + 1) % sides
            face = p.bm.faces.new((one[k], one[j], two[j], two[k]))
            face.normal_update()
            if face.normal.dot(face.calc_center_median() - Vector((X, Y, Z))) < 0 and abs(face.normal.x) < 0.9:
                face.normal_flip()
            face.material_index, face.smooth = index, False
            tint = r.choice(papers)
            low = 0.75 + 0.45 * (1 - math.cos(2 * math.pi * (k + 0.5) / sides)) / 2  # the flame is low down
            for loop in face.loops:
                loop[p.uv].uv = (loop.vert.co.x, loop.vert.co.y)
                loop[p.colour] = (tint[0] * low, tint[1] * low, tint[2] * low, 0)
    for x, h, w, cy in rings:
        p.tube([(X + x, Y + cy + math.cos(a) * (h + 0.002), Z + math.sin(a) * (w + 0.002)) for a in (2 * math.pi * k / sides for k in range(sides))], 0.0032, "iron", sides=4, bend=0, closed=True)
    return X, Y, Z


def fish_lamp():
    """A paper fish that swims slowly round the end of its string."""
    p = Part("Fish lamp", 56)
    X, Y, Z = _fish_skin(p, [(-0.30, 0.030, 0.020, -0.012), (-0.255, 0.070, 0.055, -0.004), (-0.17, 0.115, 0.085, 0.0), (-0.05, 0.135, 0.095, 0.0), (0.07, 0.115, 0.080, 0.004), (0.17, 0.075, 0.050, 0.008), (0.24, 0.045, 0.026, 0.010)], 4)
    p.tube([(X - 0.302, Y - 0.012 + math.cos(a) * 0.030, Z + math.sin(a) * 0.022) for a in (2 * math.pi * k / 10 for k in range(10))], 0.008, "enamel_red", sides=6, bend=0, closed=True)
    for s in (-1, 1):
        with p.at((X - 0.20, Y + 0.030, Z + s * 0.076), (s * 80, 0, 0)):
            p.lathe((0, 0, 0), [(0, 0.010), (0.013, 0.010), (0.014, 0.004)], "rubber", sides=10, bevel=0)
            p.lathe((0, 0, 0), [(0.014, 0.006), (0.027, 0.004), (0.030, -0.004)], "ceramic", sides=12, bevel=0)
        fin = [(0.0, 0.0), (0.10, -0.035), (0.135, -0.10), (0.075, -0.085), (0.045, -0.115), (0.015, -0.055)]
        p.slab([(X - 0.10 + a, Y - 0.045 + b) for a, b in fin], 0.003, "linen", at=(0, 0, Z + s * 0.094), bevel=0, tint=(0.80, 0.25, 0.18))
    p.slab([(X - 0.13, Y + 0.115), (X - 0.02, Y + 0.215), (X + 0.03, Y + 0.17), (X + 0.08, Y + 0.185), (X + 0.10, Y + 0.10), (X - 0.02, Y + 0.125)], 0.003, "linen", at=(0, 0, Z), bevel=0, tint=(0.80, 0.25, 0.18))
    for x in (-0.12, 0.09):
        p.tube([(X + x, Y + 0.13, Z), (FISH[0], FISH[1] - 0.10, Z)], 0.0022, "linen", sides=4)
    p.tube([(FISH[0], FISH[1] - 0.10, Z), FISH], 0.0026, "linen", sides=4)
    return p


FISH_TAIL = (FISH[0] + 0.24, FISH[1] - 0.45, FISH[2])


def fish_tail():
    p = Part("Fish tail", 57)
    X, Y, Z = _fish_skin(p, [(0.245, 0.043, 0.024, 0.010), (0.32, 0.030, 0.015, 0.010), (0.38, 0.024, 0.010, 0.010)], 5, 10)
    for s in (-1, 1):
        fin = [(0.375, 0.010), (0.47, 0.010 + s * 0.085), (0.60, 0.010 + s * 0.150), (0.54, 0.010 + s * 0.050), (0.50, 0.012)]
        p.slab([(X + a, Y + b) for a, b in fin], 0.003, "linen", at=(0, 0, Z), bevel=0, tint=(0.80, 0.25, 0.18))
    return p


# ---- What the game loads --------------------------------------------------------------------
# Kebab-case names are file names. "l" is the side at smaller x: the left as a customer sees it.


def _file(name):
    return "trader-" + "".join("-" + c.lower() if c.isupper() else c for c in name).lstrip("-")


def _moving(make):
    """Things that move get no lightmap, so their corners are darkened here."""
    def build():
        p = make()
        p.shade(reach=0.12, strength=0.55, rays=20)
        return p
    return build


# Static: one lightmapped room.
ROOM = {"den-shell": den_shell, "den-rugs": den_rugs, "den-pallets": pallets, "den-counter": counter, "den-homes": homes, "den-left-wall": left_wall, "den-right-wall": right_wall,
        "den-back-curtain": back_curtain, "den-overhead": overhead, "den-hanging-lamps": hung_lamps, "bell": bell, "balance-post": balance_post, "trader-pot": lambda: _grown("Pot")}
MOVING = {"bell-button": _moving(bell_button), "balance-beam": _moving(beam), "balance-dish-left": _moving(lambda: dish(-1)), "balance-dish-right": _moving(lambda: dish(1)),
          "fish-lamp": fish_lamp, "fish-lamp-tail": fish_tail,
          **{_file(n): (lambda n=n: _grown(n)) if n.startswith("Eye") else _moving(lambda n=n: _grown(n)) for n in TRADER if n != "Pot"}}
PARTS = {**ROOM, **MOVING}
PIVOTS = {"bell-button": (BELL[0], BELL[1] + 0.02, BELL[2]), "balance-beam": BALANCE, "balance-dish-left": (-DISH_X, BALANCE[1] - 0.036, BALANCE[2]), "balance-dish-right": (DISH_X, BALANCE[1] - 0.036, BALANCE[2]),
          "fish-lamp": FISH, "fish-lamp-tail": FISH_TAIL, **{_file(n): _world(n, at) for n, at in LOCAL.items()}}
PARENTS = {"fish-lamp-tail": "fish-lamp", "balance-dish-left": "balance-beam", "balance-dish-right": "balance-beam",
           **{_file(n): _file(up) for n, up in PARENTS.items() if up}}
POSES = {mood: {_file(n): (turn, tuple(round(v * GROWN, 4) for v in shift)) for n, (turn, shift) in pose.items()} for mood, pose in POSES.items()}

AMBER, CANDLE, EMBER, PINK, SPACE = (1.0, 0.70, 0.38), (1.0, 0.78, 0.50), (1.0, 0.32, 0.08), (1.0, 0.42, 0.30), (0.45, 0.62, 1.0)
# where, colour, watts in Blender. The first is the trader's own and must stay the brightest thing in the room.
LAMPS = [((-1.10, 1.80, 12.05), AMBER, 34), ((0.05, 2.38, 9.95), AMBER, 60), ((1.32, 2.06, 11.90), CANDLE, 30), ((0.68, 2.15, 10.75), PINK, 16),
         ((-2.10, 1.60, 12.60), SPACE, 14), ((-0.64, 0.17, 12.60), EMBER, 3.0), ((1.96, 2.50, 12.92), CANDLE, 0.8)]
