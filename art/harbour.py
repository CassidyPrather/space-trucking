"""The quay, and everything outside the windows.

A wooden pier in a small freight harbour that stands in a sea of cloud, at the end
of a working day. The near things are for hands and feet, the middle things are the
other boats and the town, and the far things are in the sky picture (sky.py).

Everything in HARBOUR is built where it stands, in the ship's own metres. The pieces
that pass by in flight are built round (0,0,0) with the way we travel along -z, and
FLIGHT_LOOP says where each one goes. PIVOTS says what moves; MOTION says how.
"""

import math
import random

import kit
from kit import arc, round_rect, turned
import bmesh
from mathutils import Matrix, Vector
from mathutils import noise as mnoise

ROPE = (1.45, 1.12, 0.72)       # on canvas
TAR = (0.55, 0.42, 0.32)        # old tarred rope
GREY = (0.78, 0.80, 0.84)       # wood that has stood outside
SILVER = (1.05, 1.08, 1.12)     # wood that has stood outside for longer
LAMPLIGHT = (1.0, 0.47, 0.13)
MOSS, AUTUMN = (0.17, 0.33, 0.10), ((0.80, 0.24, 0.05), (0.62, 0.13, 0.05), (0.85, 0.40, 0.08))  # on foliage
WINDOWS = (0.70, 0.29, 0.06)
STREAM = (0.012, 0.075, 0.072)

SEA = -2.6                      # where the cloud-sea lies, in the ship's metres
EDGE = 2.62                     # half the pier
PIER_FROM, PIER_TO = 8.24, 13.46

# Unity keeps a vertex colour between 0 and 1, so a surface cannot be tinted brighter
# than its picture. Cloth, hide and wood that need it are dyed from a pale one instead:
# the pale surface, and what turns it into the dark one's average.
PALE = {"canvas": ("linen", (0.398, 0.351, 0.248)), "wool": ("linen", (0.127, 0.183, 0.253)),
        "leather": ("skin", (0.158, 0.065, 0.031)), "wood_dark": ("wood", (0.246, 0.282, 0.367))}


class Part(kit.Part):
    def add(self, shape, surface, tint=(1, 1, 1), **how):
        if max(tint) > 1.02 and surface in PALE:
            surface, thin = PALE[surface]
            tint = [a * b for a, b in zip(tint, thin)]
        super().add(shape, surface, tint=tint, **how)

    def finish(self, collection=None, pivot=(0, 0, 0)):
        for face in self.bm.faces:
            for loop in face.loops:
                c = loop[self.colour]
                loop[self.colour] = (min(1, c[0]), min(1, c[1]), min(1, c[2]), c[3])
        return super().finish(collection, pivot)


PIVOTS, MOTION = {}, {}


def moves(name, at, how):
    PIVOTS[name], MOTION[name] = at, how


# ---- Small tools ------------------------------------------------------------------------


def lerp(a, b, t):
    return a + (b - a) * t


def sag(a, b, drop, n=8):
    """A rope hanging between two points."""
    a, b = Vector(a), Vector(b)
    return [a.lerp(b, i / n) - Vector((0, drop * 4 * (i / n) * (1 - i / n), 0)) for i in range(n + 1)]


def rope(p, a, b, drop=0.1, r=0.013, tint=ROPE, n=8, sides=6, **how):
    p.tube(sag(a, b, drop, n), r, "canvas", sides=sides, bend=0, tint=tint, **how)


def coil(p, at, radius, turns, r=0.014, tint=ROPE, turn=(0, 0, 0), steps=12, flat=True):
    """Rope laid down in a coil, a little untidy."""
    with p.at(at, turn):
        path = []
        for i in range(int(turns * steps) + 1):
            a = 2 * math.pi * i / steps
            k = i / (turns * steps)
            rr = radius * (1 - 0.55 * k if flat else 1) + p.random.uniform(-1, 1) * r * 0.5
            y = r + (0 if flat else r * 1.7 * i / steps) + (r * 1.1 * math.sin(a * 0.5) ** 2 if flat else 0)
            path.append((math.cos(a) * rr, y, math.sin(a) * rr))
        p.tube(path, r, "canvas", sides=5, bend=0, tint=tint)


def loft(p, rings, surface, caps=True, closed=True, bevel=0, **how):
    """Skin over a row of rings, each the same number of points."""
    b = bmesh.new()
    vs = [[b.verts.new(q) for q in ring] for ring in rings]
    n = len(rings[0])
    for a, c in zip(vs, vs[1:]):
        for k in range(n if closed else n - 1):
            j = (k + 1) % n
            b.faces.new((a[k], a[j], c[j], c[k]))
    if caps and closed:
        b.faces.new(list(reversed(vs[0])))
        b.faces.new(vs[-1])
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    how.setdefault("smooth", 50)
    p.add(b, surface, bevel=bevel, **how)


def sheet(p, fn, nu, nv, surface, thick=0.012, **how):
    """Cloth: fn(u, v) gives a point. It has two sides, because the game draws only fronts.
    Anything thicker than cloth gets its edges closed; `thick` may be a function of (u, v)."""
    deep = thick if callable(thick) else (lambda u, v: thick)
    solid = callable(thick) or thick > 0.02
    grid = [[Vector(fn(i / nu, j / nv)) for i in range(nu + 1)] for j in range(nv + 1)]
    b = bmesh.new()
    front, back = [], []
    for j in range(nv + 1):
        fr, ba = [], []
        for i in range(nu + 1):
            du = grid[j][min(nu, i + 1)] - grid[j][max(0, i - 1)]
            dv = grid[min(nv, j + 1)][i] - grid[max(0, j - 1)][i]
            n = du.cross(dv)
            n = n.normalized() if n.length > 1e-9 else Vector((0, 1, 0))
            half = deep(i / nu, j / nv) / 2
            fr.append(b.verts.new(grid[j][i] + n * half))
            ba.append(b.verts.new(grid[j][i] - n * half))
        front.append(fr)
        back.append(ba)
    for j in range(nv):
        for i in range(nu):
            b.faces.new((front[j][i], front[j][i + 1], front[j + 1][i + 1], front[j + 1][i]))
            b.faces.new((back[j][i], back[j + 1][i], back[j + 1][i + 1], back[j][i + 1]))
    if solid:
        for i in range(nu):
            b.faces.new((front[0][i + 1], front[0][i], back[0][i], back[0][i + 1]))
            b.faces.new((front[nv][i], front[nv][i + 1], back[nv][i + 1], back[nv][i]))
        for j in range(nv):
            b.faces.new((front[j][0], front[j + 1][0], back[j + 1][0], back[j][0]))
            b.faces.new((front[j + 1][nu], front[j][nu], back[j][nu], back[j + 1][nu]))
    how.setdefault("smooth", 70)
    p.add(b, surface, bevel=0, **how)


def blob(p, at, radius, surface, squash=(1, 1, 1), detail=2, rough=0.25, often=1.5, seed=0, turn=(0, 0, 0), smooth=60, flat_below=None, **how):
    """A lump: a ball pushed about by noise."""
    b = bmesh.new()
    bmesh.ops.create_icosphere(b, subdivisions=detail, radius=1)
    for v in b.verts:
        n = mnoise.noise(v.co * often + Vector((seed * 3.7, seed * 1.3, seed)))
        c = v.co * (1 + n * rough * 2)
        v.co = Vector((c.x * squash[0], c.y * squash[1], c.z * squash[2])) * radius
        if flat_below is not None and v.co.y < flat_below:
            v.co.y = flat_below + (v.co.y - flat_below) * 0.1
    p.add(b, surface, bevel=0, smooth=smooth, m=kit.place(at, turn), **how)


def hull_point(u, v, length, beam, deep, sheer=0.25, rocker=0.25, stern=0.0, bow=2.3, full=0.8):
    """A boat's side. u from stern (-z) to bow (+z), v from keel to gunwale."""
    t = 2 * u - 1
    if t < 0:
        f = 1 - (1 - stern) * abs(t) ** (2.6 if stern else bow)
    else:
        f = 1 - t ** bow
    f = max(f, 0.0)
    x = beam / 2 * f ** (1 + (1 - v) * 0.7) * math.sin(v * math.pi / 2) ** full
    y = deep * (1 - math.cos(v * math.pi / 2)) ** 0.85
    y += rocker * deep * abs(t) ** 3 * (1 - v) + sheer * t * t * v
    z = length / 2 * t * (1 + 0.05 * v * (t > 0))
    return Vector((x, y, z))


def clinker(p, length, beam, deep, surfaces, strakes=7, stations=12, thick=0.022, tints=None, stern=0.0, **shape):
    """A boat built of overlapping planks, seen inside and out."""
    lap = 0.018
    for side in (-1, 1):
        for k in range(strakes):
            v0, v1 = k / strakes, min(1.0, (k + 1) / strakes + 0.02)
            rings = []
            for i in range(stations + 1):
                u = i / stations
                a = hull_point(u, v0, length, beam, deep, stern=stern, **shape)
                c = hull_point(u, v1, length, beam, deep, stern=stern, **shape)
                along = (c - a)
                n = Vector((along.y, -along.x, 0))
                n = n.normalized() if n.length > 1e-6 else Vector((1, 0, 0))
                pts = [a + n * (thick + lap), c + n * thick, c, a + n * lap * 0.4]
                rings.append([Vector((q.x * side, q.y, q.z)) for q in pts])
            surface = surfaces[k % len(surfaces)] if isinstance(surfaces, (list, tuple)) else surfaces
            tint = tints[k % len(tints)] if tints else (1, 1, 1)
            loft(p, rings, surface, grain=2, smooth=30, tint=tint)


def lantern(p, at, size=1.0, frame="brass", tint=LAMPLIGHT, sides=6, turn=(0, 0, 0), hang=True, cheap=False):
    """A ship's lantern: a flame-coloured glass in a cage, with a hat and a ring. `at` is the ring."""
    with p.at(at, turn, size):
        if hang:
            p.tube([(-0.028, -0.030, 0), (-0.024, 0.0, 0), (0.024, 0.0, 0), (0.028, -0.030, 0)], 0.005, frame, sides=5, bend=0.03, steps=3)
        p.lathe((0, -0.10, 0), [(0.0, 0.075), (0.020, 0.072), (0.026, 0.050), (0.050, 0.040), (0.088, 0.0), (0.094, -0.012), (0.070, -0.012), (0, -0.006)],
                frame, sides=sides if cheap else 12, bevel=0)
        p.lathe((0, -0.30, 0), [(0, 0.004), (0.052, 0.004), (0.062, 0.05), (0.062, 0.12), (0.048, 0.175), (0, 0.185)], "glow", sides=8 if not cheap else 6, bevel=0, tint=tint, smooth=70)
        p.lathe((0, -0.32, 0), [(0, -0.018), (0.060, -0.018), (0.078, 0.0), (0.078, 0.020), (0.060, 0.026), (0, 0.026)], frame, sides=sides if cheap else 12, bevel=0)
        if not cheap:
            for k in range(4):
                a = math.radians(45 + 90 * k)
                x, z = math.cos(a), math.sin(a)
                p.tube([(x * 0.070, -0.30, z * 0.070), (x * 0.076, -0.21, z * 0.076), (x * 0.078, -0.112, z * 0.078)], 0.0045, frame, sides=4, bend=0)
            p.lathe((0, -0.215, 0), [(0.072, -0.005), (0.081, 0), (0.072, 0.005), (0.068, 0), (0.072, -0.005)], frame, sides=12, bevel=0)


def bulb(p, at, r=0.030, tint=LAMPLIGHT):
    x, y, z = at
    p.rod((x, y - 0.016, z), 0.012, 0.030, "brass", sides=6, bevel=0)
    p.ball((x, y - 0.030 - r * 0.9, z), r, "glow", squash=(1, 1.2, 1), detail=1, tint=tint)


def wrap(p, at, radius, turns, r=0.012, axis="y", tint=ROPE, sides=10, pitch=1.9):
    """Rope wound round a post."""
    lie = {"y": (0, 0, 0), "x": (0, 0, 90), "z": (90, 0, 0)}[axis]
    with p.at(at, lie):
        n = int(turns * sides)
        p.tube([(math.cos(2 * math.pi * i / sides) * (radius + r * 0.7), (i / n - 0.5) * turns * r * pitch, math.sin(2 * math.pi * i / sides) * (radius + r * 0.7))
                for i in range(n + 1)], r, "canvas", sides=5, bend=0, tint=tint)


def log(p, x, z, low, high, r, surface="wood_dark", sides=10, tint=GREY, lean=(0, 0), cap=None, bevel=0.012):
    """A driven pile: a tree trunk, not a cylinder."""
    rings = []
    seed = p.random.random() * 50
    n = max(2, int((high - low) / 0.9))
    for i in range(n + 1):
        t = i / n
        y = lerp(low, high, t)
        rr = r * (1.10 - 0.14 * t)
        ring = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            w = rr * (1 + 0.10 * mnoise.noise(Vector((math.cos(a) * 1.3, y * 0.6 + seed, math.sin(a) * 1.3))))
            ring.append((x + math.cos(a) * w + lean[0] * (y - low), y, z + math.sin(a) * w + lean[1] * (y - low)))
        rings.append(ring)
    loft(p, rings, surface, grain=1, bevel=bevel, tint=tint)
    if cap:
        top = (x + lean[0] * (high - low), high, z + lean[1] * (high - low))
        p.lathe(top, [(r * 1.08, -0.05), (r * 1.10, 0.0), (r * 0.70, r * 0.36), (0, r * 0.55)], cap, sides=10, bevel=0.004)


def crate(p, at, size, turn=(0, 0, 0), surface="wood", tint=(1, 1, 1), brace=True):
    """A slatted shipping crate, for stacking where nobody will open it."""
    w, h, d = size
    with p.at(at, turn):
        p.box((0, 0, 0), (w - 0.05, h - 0.04, d - 0.05), "wood_dark", bevel=0, tint=(0.5, 0.5, 0.5))
        rows = max(2, round(h / 0.13))
        for i in range(rows):
            y = (i + 0.5) / rows * h - h / 2
            for s in (-1, 1):
                p.box((s * (w / 2 - 0.015), y, 0), (0.02, h / rows - 0.014, d - 0.02), surface, tint=tint, grain=2, bevel=0.004)
                p.box((0, y, s * (d / 2 - 0.015)), (w - 0.02, h / rows - 0.014, 0.02), surface, tint=tint, grain=0, bevel=0.004)
        for i in range(3):
            p.box(((i - 1) * (w / 3), h / 2 - 0.006, 0), (w / 3 - 0.012, 0.022, d - 0.01), surface, tint=tint, grain=2, bevel=0.004)
        for sx in (-1, 1):
            for sz in (-1, 1):
                p.box((sx * (w / 2 - 0.022), 0, sz * (d / 2 + 0.002)), (0.055, h + 0.012, 0.018), surface, tint=[c * 0.86 for c in tint], grain=1, bevel=0.004)
                p.box((sx * (w / 2 + 0.002), 0, sz * (d / 2 - 0.022)), (0.018, h + 0.012, 0.055), surface, tint=[c * 0.86 for c in tint], grain=1, bevel=0.004)
        if brace:
            long = math.hypot(w, h) - 0.12
            p.box((0, 0, d / 2 + 0.004), (long, 0.05, 0.014), surface, turn=(0, 0, math.degrees(math.atan2(h, w))), tint=[c * 0.86 for c in tint], grain=0, bevel=0.004)


def barrel(p, at, r=0.24, h=0.62, turn=(0, 0, 0), surface="wood", hoop="iron", tint=(1, 1, 1), staves=12, lid=True):
    with p.at(at, turn):
        for k in range(staves):
            a0, a1 = 2 * math.pi * (k + 0.03) / staves, 2 * math.pi * (k + 0.97) / staves
            rings = []
            for i in range(5):
                t = i / 4
                rr = r * (0.80 + 0.20 * math.sin(math.pi * (0.12 + t * 0.76)) ** 1.0) / 0.985
                y = t * h
                ring = []
                for a, q in ((a0, rr), (a1, rr), (a1, rr - 0.022), (a0, rr - 0.022)):
                    ring.append((math.cos(a) * q, y, math.sin(a) * q))
                rings.append(ring)
            shade = p.random.uniform(0.85, 1.08)
            loft(p, rings, surface, grain=1, smooth=40, tint=[c * shade for c in tint])
        for t in (0.10, 0.28, 0.72, 0.90):
            rr = r * (0.80 + 0.20 * math.sin(math.pi * (0.12 + t * 0.76))) / 0.985 + 0.004
            p.lathe((0, t * h, 0), [(rr, -0.018), (rr + 0.006, -0.018), (rr + 0.006, 0.018), (rr, 0.018)], hoop, sides=16, bevel=0)
        if lid:
            p.rod((0, h - 0.035, 0), r * 0.86, 0.02, surface, sides=14, bevel=0, tint=[c * 0.8 for c in tint])


def sack(p, at, size=0.22, turn=(0, 0, 0), tint=(1, 0.95, 0.85), seed=1, tie=True, surface="canvas"):
    with p.at(at, turn):
        blob(p, (0, size * 0.75, 0), size, surface, squash=(1.05, 0.85, 0.88), detail=2, rough=0.13, often=1.2, seed=seed, tint=tint, flat_below=-size * 0.70)
        if tie:
            p.lathe((0, size * 1.45, 0), [(size * 0.34, -size * 0.10), (size * 0.15, size * 0.08), (size * 0.22, size * 0.26), (size * 0.30, size * 0.38), (size * 0.12, size * 0.34), (0, size * 0.18)],
                    surface, sides=9, bevel=0, tint=tint)
            wrap(p, (0, size * 1.53, 0), size * 0.15, 2, 0.008, tint=TAR, sides=7)


# ---- The pier ----------------------------------------------------------------------------


def deck():
    """Planks across the pier, worn pale where people walk, on logs that stand in the cloud."""
    p = Part("Quay deck", 21)
    r = p.random
    count = 31
    w = (PIER_TO - PIER_FROM) / count
    new, broken, tin = 9, 23, 16
    for i in range(count):
        z = PIER_FROM + (i + 0.5) * w
        left, right = -EDGE - r.uniform(0.0, 0.10), EDGE + r.uniform(0.0, 0.10)
        if i == broken:
            right = 2.05
        cuts = [left, r.choice((-1.05, 0.0, 1.05)) + r.uniform(-0.01, 0.01), right]
        if i in (0, count - 1):
            cuts = [left, right]
        for a, b in zip(cuts, cuts[1:]):
            shade = r.uniform(0.82, 1.10)
            tint = [c * shade for c in GREY]
            surface = "wood"
            if i == new and a > -0.5:
                surface, tint = "wood_pale", (0.95, 0.92, 0.88)
            p.box(((a + b) / 2, -0.026 - r.uniform(0, 0.004), z), (b - a - 0.006, 0.052, w - 0.012), surface, grain=0, bevel=0.007, tint=tint,
                  turn=(0, r.uniform(-0.12, 0.12), 0))
        for x in (-2.44, -0.85, 0.85, 2.44):
            if i == broken and x > 2.05:
                continue
            p.rivets([(x + r.uniform(-0.01, 0.01), -0.001, z + dz) for dz in (-0.045, 0.045)], (0, 1, 0), "iron", 0.008, 5)
    # The splintered end over the broken board, and a tin patch where somebody went through.
    zb = PIER_FROM + (broken + 0.5) * w
    for k in range(4):
        p.box((2.07 + k * 0.012, -0.028, zb - w * 0.34 + k * w * 0.22), (0.10 + 0.05 * (k % 2), 0.03, w * 0.19), "wood_pale", grain=0, bevel=0.004, turn=(0, r.uniform(-6, 6), r.uniform(-4, 4)))
    zt = PIER_FROM + (tin + 0.5) * w
    p.slab(round_rect(0, 0, 0.42, 0.27, 0.03, 3), 0.006, "copper", at=(-0.72, 0.006, zt), turn=(90, 8, 0), bevel=0.002)
    with p.at((-0.72, 0.006, zt), (0, 8, 0)):
        p.rivets([(sx * 0.18, 0, sz * 0.105) for sx in (-1, 0, 1) for sz in (-1, 1)], (0, 1, 0), "iron", 0.010)
    # Beams along, joists across, and piles.
    for x in (-2.44, -0.85, 0.85, 2.44):
        p.box((x, -0.17, (PIER_FROM + PIER_TO) / 2), (0.17, 0.23, PIER_TO - PIER_FROM + 0.1), "wood_dark", grain=2, bevel=0.015, tint=GREY)
    for side in (-1, 1):
        # A kerb to stop barrels rolling off.
        for a, b in ((8.62, 10.6), (10.7, 13.4)):
            p.box((side * (EDGE - 0.02), 0.052, (a + b) / 2), (0.10, 0.075, b - a), "wood", grain=2, bevel=0.014, tint=GREY)
        for z, top in PILES[side]:
            log(p, side * (EDGE + 0.10), z, SEA - 2.0, top, 0.125, lean=(side * 0.012, 0.004), cap="copper")
        for z in (8.52, 10.95, 13.10):
            p.box((side * 1.4, -0.36, z), (2.7, 0.18, 0.18), "wood_dark", grain=0, bevel=0.015, tint=GREY)
            p.tube([(side * 2.6, -1.75, z), (side * 0.9, -0.42, z)], 0.055, "wood_dark", sides=6, bend=0, tint=GREY)
    # The sill between ship and quay: a plate on hinges, polished by boots.
    p.box((0, 0.006, 8.215), (1.86, 0.016, 0.26), "steel", bevel=0.004, grain=0, turn=(0, 0, 0))
    for i in range(7):
        p.box((-0.78 + i * 0.26, 0.017, 8.215), (0.018, 0.010, 0.20), "steel", bevel=0.003)
    for x in (-0.80, 0.80):
        p.screw((x + 0.06, 0.015, 8.31), (0, 1, 0), "brass", 0.014)
    # Iron bollards, with the ship's lines made fast.
    for side in (-1, 1):
        with p.at((side * 2.24, 0, 8.46)):
            p.lathe((0, 0, 0), [(0, 0), (0.125, 0), (0.125, 0.025), (0.078, 0.05), (0.066, 0.17), (0.075, 0.23), (0.115, 0.265), (0.115, 0.295), (0.07, 0.325), (0, 0.33)], "iron", sides=14)
            p.rivets([(0.10 * math.cos(a), 0.025, 0.10 * math.sin(a)) for a in (k * math.pi / 3 for k in range(6))], (0, 1, 0), "iron", 0.012)
            wrap(p, (0, 0.135, 0), 0.068, 3.2, 0.016, tint=ROPE)
        rope(p, (side * 2.24, 0.14, 8.40), (side * 2.10, 0.62, 7.62), 0.07, 0.017)
    coil(p, (-1.86, 0.0, 8.50), 0.15, 3.4, 0.015)
    return p


PILES = {
    -1: [(8.52, 1.12), (10.15, 0.95), (11.62, 1.24), (13.32, 1.10)],
    1: [(8.52, 1.18), (10.25, 1.00), (11.95, 1.16), (13.32, 1.22)],
}


def rails():
    """What keeps people in: rope and net on the left, timber on the right, and a gate at the end."""
    p = Part("Quay rails", 22)
    r = p.random
    left = [(-(EDGE + 0.10) - 0.012 * (y + 4.6), z) for z, y in PILES[-1]]
    # Left: two slack ropes and a fishing net hung on them to mend.
    for (x0, z0), (x1, z1) in zip(left, left[1:]):
        for y, drop in ((0.90, 0.09), (0.52, 0.12)):
            rope(p, (x0, y, z0), (x1, y, z1), drop, 0.017, n=8)
    for x, z in left:
        for y in (0.90, 0.52):
            wrap(p, (x, y, z), 0.128, 1.6, 0.016, sides=9)
    z0, z1 = 11.75, 13.2
    x = left[2][0] + 0.02
    nu, nv = 13, 8

    def net(u, v):
        top = 0.90 - 0.36 * u * (1 - u)
        return (x + 0.05 * math.sin(v * 3 + u * 5) * v, top - v * (0.80 + 0.10 * math.sin(u * 7)), lerp(z0, z1, u))
    for i in range(nu + 1):
        for way in (1, -1):
            path = [net(min(1, max(0, (i + way * j) / nu)), j / nv) for j in range(nv + 1) if 0 <= i + way * j <= nu]
            if len(path) > 1:
                p.tube(path, 0.0042, "canvas", sides=3, bend=0, tint=(0.55, 0.95, 1.05))
    for i in range(5):
        q = net((i + 0.5) / 5, 0)
        p.ball((q[0], q[1] + 0.01, q[2]), 0.042, "enamel_red" if i != 3 else "wood_pale", squash=(1, 1, 1.35), detail=1, smooth=80)
    # Right: rails let into the piles, one of them mended with a splint.
    right = [((EDGE + 0.10) + 0.012 * (y + 4.6), z) for z, y in PILES[1]]
    for i, ((x0, za), (x1, zb)) in enumerate(zip(right, right[1:])):
        for y, thick in ((0.92, 0.085), (0.50, 0.060)):
            tilt = r.uniform(-1.2, 1.2)
            p.box(((x0 + x1) / 2 - 0.06, y, (za + zb) / 2), (0.045, thick, zb - za + 0.22), "wood", grain=2, bevel=0.012, turn=(tilt, 0, 0), tint=[c * r.uniform(0.85, 1.05) for c in GREY])
            for z in (za, zb):
                p.rivets([(x0 - 0.085, y, z)], (-1, 0, 0), "iron", 0.016)
        if i == 1:
            p.box(((x0 + x1) / 2 - 0.10, 0.93, 11.2), (0.03, 0.07, 0.52), "wood_pale", grain=2, bevel=0.008, turn=(-1, 0, 0))
            for z in (11.03, 11.37):
                wrap(p, (x0 - 0.075, 0.925, z), 0.05, 3, 0.010, axis="z", tint=TAR, sides=8)
    # The far end: short fence, gate, short fence.
    z = 13.34
    for side in (-1, 1):
        for y in (0.42, 0.88):
            p.box((side * 1.70, y, z + 0.03), (1.86, 0.07, 0.04), "wood", grain=0, bevel=0.010, tint=GREY)
        for i in range(8):
            x = side * (0.90 + i * 0.235)
            top = 1.06 + 0.05 * math.sin(i * 2.3 + side) + (0.10 if i == 0 else 0)
            p.slab([(0.052, -top / 2), (0.052, top / 2 - 0.06), (0.0, top / 2), (-0.052, top / 2 - 0.06), (-0.052, -top / 2)], 0.026, "wood",
                   at=(x, top / 2 + 0.02, z - 0.01), turn=(0, 0, r.uniform(-1.6, 1.6)), grain=1, bevel=0.006, tint=[c * r.uniform(0.80, 1.08) for c in GREY])
        log(p, side * 0.72, z + 0.02, -0.5, 1.34 if side < 0 else 1.28, 0.075, sides=9, cap="copper")
    return p


def gate():
    """A garden gate, on a rope loop. It is shut; the harbour is for looking at."""
    p = Part("Quay gate", 23)
    z = 13.36
    curve = [(-0.60, 0.98), (-0.40, 0.88), (-0.2, 0.82), (0, 0.80), (0.2, 0.82), (0.40, 0.88), (0.60, 0.98)]
    for i in range(7):
        x, top = curve[i]
        p.box((x, 0.08 + top / 2, z), (0.105, top, 0.024), "enamel_green", grain=1, bevel=0.008)
    p.tube([(x, y + 0.10, z) for x, y in curve], 0.026, "wood_dark", sides=8, bend=0.05)
    for y in (0.24, 0.66):
        p.box((0, y, z - 0.026), (1.28, 0.065, 0.028), "enamel_green", grain=0, bevel=0.007, tint=(0.85, 0.85, 0.85))
        p.box((-0.56, y, z - 0.046), (0.26, 0.036, 0.010), "iron", bevel=0.003)
        p.rod((-0.655, y, z - 0.035), 0.016, 0.09, "iron", sides=8)
    p.box((0, 0.45, z - 0.026), (1.22, 0.06, 0.024), "enamel_green", grain=0, bevel=0.007, turn=(0, 0, 18), tint=(0.85, 0.85, 0.85))
    # A round hole for looking through, at the height of somebody small.
    p.lathe((0.0, 0.52, z - 0.044), [(0.085, -0.004), (0.115, 0.0), (0.115, 0.012), (0.090, 0.018), (0.085, -0.004)], "brass", sides=16, turn=(-90, 0, 0), bevel=0)
    p.rod((0.0, 0.52, z - 0.044), 0.088, 0.012, "iron", axis="z", sides=16, bevel=0, tint=(0.3, 0.3, 0.3))
    p.tube([(0.60, 0.86, z - 0.05), (0.76, 0.90, z - 0.10), (0.84, 0.84, z), (0.72, 0.86, z + 0.10), (0.60, 0.88, z + 0.04)], 0.012, "canvas", sides=6, bend=0.06, closed=True, tint=ROPE)
    return p


moves("Quay gate", (-0.655, 0, 13.36), "stays shut; may shiver, y +-1.5 degrees")


# ---- Quayside furniture --------------------------------------------------------------------

CRATE_Z = [9.1, 9.8, 10.5, 11.2]
LONG_Z = [9.4, 11.1]


def crate_rack():
    """Left. Two shelves held only from behind, so there is nothing between a hand and a crate."""
    p = Part("Crate rack", 24)
    posts = (8.78, 10.15, 11.52)
    for i, z in enumerate(posts):
        p.box((-2.46, 0.76, z), (0.095, 1.52, 0.115), "wood", grain=1, bevel=0.014, tint=GREY, turn=(0, 0, 0))
        p.box((-2.46, 1.53, z), (0.13, 0.028, 0.15), "wood_dark", bevel=0.008)
        for top in (0.215, 0.785):
            # A ship's knee: a crook of wood, thick at the root.
            knee = [(-2.415, top), (-1.945, top), (-1.935, top - 0.045), (-2.10, top - 0.070), (-2.24, top - 0.110), (-2.33, top - 0.190), (-2.36, top - 0.200 - (0.05 if top > 0.5 else -0.01)), (-2.415, top - 0.200 - (0.05 if top > 0.5 else -0.01))]
            p.slab(list(reversed(knee)), 0.062, "wood_dark", at=(0, 0, z - 0.031), grain=0, bevel=0.010)
            p.rivets([(-2.35, top - 0.05, z - 0.034), (-2.20, top - 0.035, z - 0.034)], (0, 0, -1), "brass", 0.012)
            p.rivets([(-2.35, top - 0.05, z + 0.034), (-2.20, top - 0.035, z + 0.034)], (0, 0, 1), "brass", 0.012)
    for level, top in enumerate((0.247, 0.817)):
        for k, x in enumerate((-2.315, -2.155, -1.990)):
            w = 0.125 if k < 2 else 0.115
            if level == 1 and k == 1:
                # This one snapped; the two halves do not match.
                p.box((x, top - 0.016, 9.44), (w, 0.032, 1.52), "wood", grain=2, bevel=0.008, tint=GREY)
                p.box((x, top - 0.016, 10.90), (w - 0.012, 0.032, 1.36), "enamel_blue", grain=2, bevel=0.008)
            else:
                p.box((x, top - 0.016, 10.15), (w, 0.032, 2.94 + 0.05 * k), "wood", grain=2, bevel=0.008, tint=[c * (0.92 + 0.06 * k) for c in GREY])
            for z in posts:
                p.rivets([(x, top, z)], (0, 1, 0), "iron", 0.010, 5)
        # Low chocks between the places. They say how many without a number.
        for z in (8.75, 9.45, 10.15, 10.85, 11.55):
            p.slab([(-0.13, 0), (0.13, 0), (0.10, 0.034), (-0.10, 0.034)], 0.030, "wood_pale", at=(-2.13, top, z - 0.015), bevel=0.006, grain=0)
    # Behind the goods: boards low down, and a rope lacing above.
    for y, z, n in ((0.40, 10.15, 2.80), (0.98, 10.15, 2.80)):
        p.box((-2.425, y, z), (0.022, 0.16, n), "wood", grain=2, bevel=0.006, tint=(0.62, 0.64, 0.68))
    path = []
    for i in range(15):
        path.append((-2.44, 1.10 if i % 2 else 1.44, 8.84 + i * 0.187))
    p.tube(path, 0.009, "canvas", sides=5, bend=0.02, steps=2, tint=ROPE)
    p.tube([(-2.44, 1.46, 8.78), (-2.44, 1.445, 10.15), (-2.44, 1.46, 11.52)], 0.013, "canvas", sides=6, bend=0, tint=ROPE)
    return p


def long_cradles():
    """Right. Four ribs out of a dead ship stand on the quay; the long pieces lie on their pegs."""
    p = Part("Long cradles", 25)
    curve = [(2.50, 0.0), (2.475, 0.35), (2.455, 0.80), (2.475, 1.22), (2.56, 1.62), (2.74, 2.00), (2.98, 2.28)]
    for i, z in enumerate((9.12, 9.68, 10.82, 11.38)):
        grow = (1.0, 0.92, 1.0, 0.70)[i]
        deep = [0.075, 0.075, 0.07, 0.062, 0.055, 0.045, 0.030]
        pts = [(x, y * (1 if y < 1 else grow)) for x, y in curve]
        inner = [(x - d * 0.55, y) for (x, y), d in zip(pts, deep)]
        outer = [(x + d, y - 0.01 * k) for k, ((x, y), d) in enumerate(zip(pts, deep))]
        p.slab(inner + list(reversed(outer)), 0.085, "wood_dark", at=(0, 0, z - 0.0425), grain=1, bevel=0.012, tint=(1.25, 1.2, 1.15))
        # Trenail holes and old iron, from when it was a ship.
        for y in (0.62, 1.36):
            p.rivets([(2.43 if y < 1 else 2.45, y, z)], (-1, 0, 0), "rust", 0.016)
        for top in (0.243, 0.803):
            arm = [(2.45, top + 0.02), (2.41, top), (1.955, top), (1.925, top + 0.022), (1.895, top + 0.016), (1.905, top - 0.030), (2.02, top - 0.060), (2.20, top - 0.085), (2.33, top - 0.135), (2.45, top - 0.20)]
            p.slab(arm, 0.060, "wood", at=(0, 0, z - 0.030), grain=0, bevel=0.010, tint=GREY)
            p.box((2.12, top - 0.030, z), (0.06, 0.095, 0.072), "leather", bevel=0.006)
            p.box((2.10, top + 0.004, z), (0.28, 0.012, 0.068), "leather", bevel=0.004, grain=0)
            p.rivets([(1.985, top + 0.010, z), (2.215, top + 0.010, z)], (0, 1, 0), "brass", 0.008)
        p.box((2.47, 0.03, z), (0.26, 0.06, 0.16), "iron", bevel=0.008)
    # Stringers tie the ribs, one of them still painted from its old life.
    for z in (9.40, 11.10):
        p.box((2.525, 1.08, z), (0.035, 0.13, 0.92), "enamel_blue" if z < 10 else "wood", grain=2, bevel=0.010, tint=(1, 1, 1) if z < 10 else GREY)
        p.box((2.545, 0.52, z), (0.030, 0.11, 0.86), "wood", grain=2, bevel=0.010, tint=GREY)
    # A line from tip to tip with floats drying on it.
    tips = [(2.96, 2.24, 9.12), (2.93, 2.10, 9.68), (2.96, 2.24, 10.82), (2.84, 1.60, 11.38)]
    for a, b in zip(tips, tips[1:]):
        rope(p, a, b, 0.10 if b[2] - a[2] < 1 else 0.24, 0.009, n=8)
    for t, tint in ((0.28, "enamel_red"), (0.42, "enamel_cream"), (0.60, "enamel_red")):
        q = sag(tips[1], tips[2], 0.24, 50)[int(t * 50)]
        p.ball((q.x, q.y - 0.085, q.z), 0.075, tint, detail=2, squash=(1, 1.1, 1))
        p.rod((q.x, q.y - 0.005, q.z), 0.014, 0.03, "iron", sides=6, bevel=0)
    return p


# ---- The roof: somebody's old boat ------------------------------------------------------------

ROOF_Z, ROOF_Y, ROOF_LONG, ROOF_BEAM, ROOF_DEEP = 12.28, 2.50, 6.2, 2.35, 0.86


def boat_roof():
    """An old boat upside down on two beams: it keeps the rain off as well as it ever kept the sea out."""
    p = Part("Boat roof", 26)
    r = p.random
    shape = dict(sheer=0.20, rocker=0.30, stern=0.62, bow=2.6, full=0.62)
    with p.at((0.05, ROOF_Y + ROOF_DEEP + 0.03, ROOF_Z), (0, 90, 181.6)):
        red, cream = "enamel_red", "enamel_cream"
        clinker(p, ROOF_LONG, ROOF_BEAM, ROOF_DEEP, [red, red, red, red, red, cream, "enamel_green"], strakes=7, stations=14, thick=0.020,
                tints=[(0.8, 0.8, 0.8), (1, 1, 1), (0.92, 0.92, 0.92), (1.05, 1.05, 1.05), (0.95, 0.95, 0.95), (1, 1, 1), (1, 1, 1)], **shape)

        def at(u, v, inward=0.0, side=1):
            q = hull_point(u, v, ROOF_LONG, ROOF_BEAM, ROOF_DEEP, **shape)
            q.x = max(0.0, q.x - inward)
            return Vector((q.x * side, q.y + inward * (1 - v) * 0.8, q.z))
        # Ribs inside, gunwale, keel, and a transom.
        for i in range(1, 12):
            u = i / 12
            path = [at(u, 1 - k / 6, 0.012, 1) for k in range(7)] + [at(u, k / 6, 0.012, -1) for k in range(1, 7)]
            p.tube(path, 0.019, "wood_dark", sides=4, bend=0, tint=(1.3, 1.25, 1.2), smooth=30)
        for side in (-1, 1):
            p.tube([at(i / 14, 1.0, -0.012, side) + Vector((0, 0.012, 0)) for i in range(15)], 0.036, "wood_dark", sides=6, bend=0, smooth=40, tint=(1.2, 1.1, 1.0))
            p.tube([at(i / 14, 0.70, 0.03, side) for i in range(1, 14)], 0.020, "wood", sides=4, bend=0, smooth=30)
        keel = [Vector((0, hull_point(i / 14, 0, ROOF_LONG, ROOF_BEAM, ROOF_DEEP, **shape).y - 0.035, hull_point(i / 14, 0, ROOF_LONG, ROOF_BEAM, ROOF_DEEP, **shape).z)) for i in range(15)]
        p.tube(keel, 0.045, "wood_dark", sides=4, bend=0, smooth=30)
        end = [at(0, k / 8, 0, 1) for k in range(9)]
        outline = [(q.x, q.y) for q in end] + [(-q.x, q.y) for q in reversed(end[1:])]
        p.slab(outline, 0.04, "wood", at=(0, 0, -ROOF_LONG / 2 - 0.02), bevel=0.006, grain=0)
        # Thwarts, still where the rowers sat; the lamp hangs from one.
        for u, wide in ((0.30, 0.22), (0.52, 0.26), (0.74, 0.20)):
            q = hull_point(u, 0.72, ROOF_LONG, ROOF_BEAM, ROOF_DEEP, **shape)
            p.box((0, q.y, q.z), (2 * q.x - 0.03, 0.036, wide), "wood", grain=0, bevel=0.008)
        # Mends on the bottom: tin, and a square of new boards.
        def patch(u, v, w, h, surface, side, spin=0):
            a, b = at(u, v, 0, side), at(u, v + 0.12, 0, side)
            c = at(u + 0.03, v, 0, side)
            up_, along = (b - a).normalized(), (c - a).normalized()
            out = up_.cross(along).normalized()
            if out.x * side < 0:
                out = -out
            m = Matrix((along, up_, out)).transposed().to_4x4()
            m.translation = (a + b) / 2 + out * 0.052
            with p.at():
                kept = p.origin
                p.origin = kept @ m
                p.box((0, 0, 0), (w, h, 0.010), surface, bevel=0.003, turn=(0, 0, spin))
                with p.at((0, 0, 0), (0, 0, spin)):
                    s = 1 if m.to_3x3().determinant() > 0 else 1
                    p.rivets([(sx * (w / 2 - 0.03), sy * (h / 2 - 0.03), 0.006 * s) for sx in (-1, -0.33, 0.33, 1) for sy in (-1, 1)], (0, 0, 1), "iron", 0.010, 5)
                p.origin = kept
        patch(0.40, 0.55, 0.44, 0.30, "copper", 1, 5)
        patch(0.66, 0.40, 0.34, 0.26, "steel", 1, -7)
        patch(0.55, 0.62, 0.40, 0.24, "wood_pale", -1, 3)
    # Beams, posts, and crooked knees between them.
    for z in (11.46, 13.10):
        p.box((0, ROOF_Y - 0.075, z), (5.30, 0.13, 0.11), "wood", grain=0, bevel=0.016, tint=GREY, turn=(0, 0, -1.0))
        for side in (-1, 1):
            x = side * 2.50
            p.box((x, 1.18, z), (0.12, 2.38, 0.12), "wood", grain=1, bevel=0.016, tint=GREY, turn=(0, 0, side * -0.4))
            p.box((x, 0.05, z), (0.19, 0.10, 0.19), "iron", bevel=0.010)
            crook = [(0.0, 0.0), (0.0, -0.50), (0.045, -0.50), (0.075, -0.30), (0.17, -0.13), (0.34, -0.055), (0.52, -0.045), (0.52, 0.0)]
            p.slab([(x - side * (0.055 + a), ROOF_Y - 0.14 + b) for a, b in (crook if side > 0 else list(reversed(crook)))], 0.060, "wood_dark", at=(0, 0, z - 0.03), bevel=0.012, grain=1, tint=(1.2, 1.15, 1.1))
            wrap(p, (x, ROOF_Y - 0.20, z), 0.075, 4, 0.013, sides=8)
    # Lashings over the gunwale at the beams.
    for x in (-1.45, 1.35):
        for z in (11.46, 13.10):
            wrap(p, (x, ROOF_Y - 0.06, z), 0.085, 4.4, 0.013, axis="x", sides=8)
    # Weeds that have taken to the keel, and a nest nobody has the heart to move.
    for i in range(16):
        x = r.uniform(-1.5, 2.2)
        y = ROOF_Y + 0.92 - 0.02 * abs(x) + r.uniform(-0.03, 0.0)
        tuft(p, (x, y, ROOF_Z + r.uniform(-0.10, 0.10)), r.uniform(0.07, 0.16), 4)
    with p.at((-1.05, ROOF_Y + 0.95, ROOF_Z)):
        for k in range(9):
            a = k * 0.7
            p.tube([(math.cos(a + j * 0.8) * 0.16, 0.02 + 0.018 * k * 0.5 + 0.02 * (j % 2), math.sin(a + j * 0.8) * 0.16) for j in range(5)], 0.010, "wood_pale" if k % 2 else "wood", sides=3, bend=0, tint=(0.8, 0.75, 0.6))
        for k in range(2):
            p.ball((0.05 * (k * 2 - 1), 0.07, 0.02 * k), 0.045, "ceramic", squash=(0.85, 1.15, 0.85), detail=1, tint=(0.72, 0.92, 0.95))
    # The stove's pipe comes out through the bottom boards with a pitch collar and a tin hat.
    px, pz = 2.02, 12.70
    p.tube([(px, 0.95, pz), (px, 3.05, pz)], 0.052, "iron", sides=10, bend=0)
    p.tube([(px, 3.02, pz), (px, 3.42, pz), (px + 0.10, 3.62, pz)], 0.050, "rust", sides=10, bend=0.1)
    p.lathe((px, 2.98, pz), [(0.055, 0.10), (0.075, 0.04), (0.16, -0.04), (0.10, -0.06)], "rubber", sides=12, bevel=0)
    p.lathe((px + 0.11, 3.66, pz), [(0.115, 0.0), (0.110, 0.012), (0, 0.09)], "copper", sides=10, bevel=0, turn=(0, 0, -14))
    for y in (1.55, 2.25):
        p.lathe((px, y, pz), [(0.054, -0.012), (0.062, 0), (0.054, 0.012)], "iron", sides=10, bevel=0)
    return p


def tuft(p, at, h, blades=5, surface="leaf", tint=(0.9, 1.0, 0.8), wide=0.010):
    r = p.random
    for k in range(blades):
        a = r.random() * 6.28
        out = h * r.uniform(0.2, 0.7)
        x, y, z = at
        dx, dz = math.cos(a), math.sin(a)
        sheet(p, lambda u, v: (x + dx * out * v * v + (-dz) * (u - 0.5) * wide * 2 * (1.05 - v), y + h * v * (1 - 0.25 * v), z + dz * out * v * v + dx * (u - 0.5) * wide * 2 * (1.05 - v)), 1, 3, surface, 0.003, tint=tint)


def lamp_parts():
    """The lamps that hang. Each swings from its ring."""
    out = {}
    roof = Part("Roof lamp", 27)
    x, y, z = 0.30, 2.62, ROOF_Z
    roof.tube([(x, y, z), (x, y - 0.24, z)], 0.006, "iron", sides=5, bend=0)
    roof.tube([(x - 0.012, y + 0.16, z), (x, y, z)], 0.006, "iron", sides=5, bend=0)
    lantern(roof, (x, y - 0.24, z), 1.35)
    out["Roof lamp"] = roof
    moves("Roof lamp", (0.30, 2.78, ROOF_Z), "x and z, +-3 degrees, slow; 7 when the ship leaves")

    rack = Part("Rack lamp", 28)
    lantern(rack, (-2.18, 2.16, 8.62), 1.05, frame="copper")
    out["Rack lamp"] = rack
    moves("Rack lamp", (-2.18, 2.16, 8.62), "x and z, +-4 degrees")

    cradle = Part("Cradle lamp", 29)
    lantern(cradle, (2.62, 2.02, 10.25), 0.95)
    out["Cradle lamp"] = cradle
    moves("Cradle lamp", (2.62, 2.02, 10.25), "x and z, +-4 degrees")
    for p in out.values():
        p.shade()
    return out


def lamp_string():
    """Little lamps on a string from the roof to the ship's stern, and the posts the others hang on."""
    p = Part("Lamp string", 30)
    lines = [((-2.44, 2.62, 11.40), (-1.55, 3.05, 8.20), 0.42), ((2.44, 2.62, 11.40), (1.55, 3.05, 8.20), 0.36)]
    for a, b, drop in lines:
        path = sag(a, b, drop, 14)
        p.tube(path, 0.007, "rubber", sides=5, bend=0)
        for i in range(1, 14, 2):
            q = path[i]
            dead = i == 9 and a[0] > 0
            bulb(p, (q.x, q.y, q.z), 0.028, (0.10, 0.09, 0.08) if dead else (LAMPLIGHT if i % 4 == 1 else (1.0, 0.74, 0.42)))
    # The post by the crate rack: a bent bit of mast with an iron hook.
    p.tube([(-2.50, 0.0, 8.60), (-2.49, 1.9, 8.60), (-2.44, 2.28, 8.60), (-2.18, 2.26, 8.61), (-2.18, 2.16, 8.62)], lambda t: 0.036 - 0.024 * t, "iron", sides=8, bend=0.16)
    p.box((-2.50, 0.03, 8.60), (0.15, 0.06, 0.15), "iron", bevel=0.008)
    # And by the cradles, an oar with a nail in it.
    p.tube([(2.70, -0.1, 10.25), (2.665, 2.02, 10.25)], 0.028, "wood_pale", sides=8, bend=0, tint=GREY)
    p.slab([(-0.03, 0), (0.03, 0), (0.075, 0.18), (0.080, 0.50), (0.04, 0.56), (-0.04, 0.56), (-0.080, 0.50), (-0.075, 0.18)], 0.020, "enamel_cream", at=(2.665, 2.0, 10.24), turn=(0, 0, 1), bevel=0.005, grain=1)
    p.tube([(2.67, 2.04, 10.25), (2.62, 2.045, 10.25), (2.62, 2.02, 10.25)], 0.006, "iron", sides=5, bend=0.01)
    return p


def goods():
    """What stands about at the end of the day: other people's cargo on the left, supper on the right."""
    p = Part("Quay goods", 31)
    r = p.random
    # Left rear: a stack under a net, waiting for a ship that is late.
    crate(p, (-2.10, 0.29, 12.86), (0.62, 0.56, 0.60), (0, 4, 0), tint=GREY)
    crate(p, (-2.16, 0.79, 12.90), (0.46, 0.42, 0.46), (0, -11, 0), surface="wood_pale", tint=(0.9, 0.86, 0.8), brace=False)
    barrel(p, (-1.52, 0.0, 12.98), 0.22, 0.60, tint=(0.95, 0.9, 0.85))
    sack(p, (-2.20, 0.0, 12.24), 0.21, (0, 20, 0), seed=3)
    sack(p, (-1.90, 0.0, 12.36), 0.17, (0, 80, 0), seed=5, tint=(0.85, 0.72, 0.55))
    with p.at((-2.02, 0.26, 12.24), (0, 30, 82)):
        sack(p, (0, 0, 0), 0.17, seed=8, tint=(1.0, 0.95, 0.85))
    # On the barrel: a potted plant travelling alone, with a rope round its middle.
    p.lathe((-1.52, 0.585, 12.98), [(0, 0), (0.075, 0), (0.105, 0.13), (0.115, 0.135), (0.115, 0.165), (0.098, 0.165), (0.09, 0.14), (0, 0.14)], "copper", sides=12, tint=(0.9, 0.75, 0.68))
    for k in range(9):
        a, h = k * 2.4, r.uniform(0.16, 0.34)
        leaf(p, (-1.52, 0.72, 12.98), a, h, r.uniform(0.08, 0.18), 0.045)
    # A birdcage with the door open, on top of the stack.
    cage(p, (-2.17, 1.00, 12.90))
    # Right rear: stove, kettle, stool, mug, and a line over the rail.
    stove(p, (2.02, 0, 12.70))
    with p.at((1.48, 0, 12.84), (0, 25, 0)):
        for k in range(3):
            a = 2 * math.pi * k / 3
            p.rod((math.cos(a) * 0.115, 0.20, math.sin(a) * 0.115), 0.018, 0.42, "wood", sides=7, turn=(math.sin(a) * 9, 0, -math.cos(a) * -9), tint=GREY)
        p.lathe((0, 0.40, 0), [(0, 0), (0.16, 0.0), (0.175, 0.018), (0.17, 0.036), (0.0, 0.028)], "wood", sides=14)
        blob(p, (0.0, 0.445, 0.0), 0.15, "velvet", squash=(1, 0.24, 1), detail=2, rough=0.10, seed=4)
    # Someone's boots, set to dry with the toes at the stove.
    boot(p, (1.50, 0, 12.46), 64)
    boot(p, (1.54, 0, 12.29), 82)
    # A rod propped on the end fence, and a bucket for what it catches.
    p.tube([(1.24, 0.02, 12.98), (1.27, 1.15, 13.30), (1.32, 2.05, 14.05), (1.35, 2.22, 14.75)], lambda t: 0.014 - 0.010 * t, "wood_pale", sides=6, bend=0.7, steps=6)
    p.rod((1.247, 0.34, 13.05), 0.032, 0.05, "brass", axis="x", sides=10)
    wrap(p, (1.243, 0.20, 13.03), 0.014, 5, 0.006, tint=TAR, sides=6)
    p.tube([(1.35, 2.22, 14.75), (1.36, 0.0, 14.80), (1.36, SEA - 0.4, 14.82)], 0.0022, "white", sides=3, bend=0)
    bucket(p, (1.02, 0, 13.02))
    # A broom, because the harbourmaster cares.
    p.rod((-0.98, 0.76, 13.20), 0.013, 1.36, "wood_pale", sides=7, turn=(8, 0, 4))
    for k in range(12):
        p.rod((-0.94 + (k % 6 - 2.5) * 0.022, 0.08, 13.09 + (k // 6) * 0.03), 0.010, 0.17, "wood_pale", sides=4, turn=(8, 0, (k % 6 - 2.5) * 5), tint=(0.95, 0.75, 0.40), bevel=0)
    return p


def leaf(p, at, a, h, out, wide, surface="leaf", tint=(1, 1, 1)):
    x, y, z = at
    dx, dz = math.cos(a), math.sin(a)

    def shape(u, v):
        w = wide * math.sin(math.pi * min(1, v * 0.92 + 0.08)) ** 0.8 * (u - 0.5) * 2
        d = out * v ** 1.6
        hh = h * (v * 1.6 - 0.6 * v * v * 1.25)
        return (x + dx * d - dz * w, y + hh + abs(u - 0.5) * wide * 0.5, z + dz * d + dx * w)
    sheet(p, shape, 2, 4, surface, 0.004, tint=tint, grain=1)


def cage(p, at):
    with p.at(at, (0, 20, 0)):
        p.lathe((0, 0, 0), [(0, 0), (0.135, 0), (0.135, 0.022), (0.12, 0.026), (0, 0.026)], "brass", sides=14)
        for k in range(12):
            a = 2 * math.pi * k / 12
            if k == 9:
                continue
            path = [(math.cos(a) * 0.122 * q, y, math.sin(a) * 0.122 * q) for q, y in ((1, 0.02), (1, 0.20), (0.86, 0.275), (0.5, 0.325), (0.08, 0.345))]
            p.tube(path, 0.0032, "brass", sides=3, bend=0)
        p.lathe((0, 0.20, 0), [(0.121, -0.004), (0.127, 0), (0.121, 0.004)], "brass", sides=14, bevel=0)
        p.lathe((0, 0.345, 0), [(0, 0.03), (0.016, 0.018), (0.022, 0), (0, -0.004)], "brass", sides=8, bevel=0)
        p.tube([(-0.018, 0.37, 0), (0, 0.405, 0), (0.018, 0.37, 0)], 0.004, "brass", sides=4, bend=0.02)
        p.rod((0, 0.13, 0), 0.006, 0.17, "wood_pale", axis="z", sides=5, bevel=0)


def stove(p, at):
    """A pot-bellied stove made out of a mooring buoy. It has eyes, if you look at it too long."""
    with p.at(at):
        p.box((0, 0.012, 0), (0.56, 0.024, 0.52), "copper", bevel=0.006)
        for k in range(3):
            a = math.radians(-90 + 120 * k)
            p.tube([(math.cos(a) * 0.12, 0.22, math.sin(a) * 0.12), (math.cos(a) * 0.19, 0.12, math.sin(a) * 0.19), (math.cos(a) * 0.22, 0.02, math.sin(a) * 0.22)], 0.018, "iron", sides=6, bend=0.05)
        p.lathe((0, 0.18, 0), [(0, 0.0), (0.12, 0.0), (0.19, 0.08), (0.215, 0.20), (0.20, 0.32), (0.15, 0.43), (0.155, 0.455), (0.19, 0.46), (0.19, 0.485), (0, 0.50)], "iron", sides=18)
        p.lathe((0, 0.395, 0), [(0.212, -0.014), (0.224, 0), (0.212, 0.014)], "iron", sides=18, bevel=0)
        p.lathe((0, 0.66, 0), [(0.052, 0.0), (0.070, 0.0), (0.060, 0.05), (0.054, 0.30)], "iron", sides=10, bevel=0)
        # The door, ajar a finger's width of firelight; it faces the aisle.
        with p.at((-0.205, 0.40, -0.05), (0, -14, 0)):
            p.box((0.012, 0, 0), (0.02, 0.15, 0.17), "glow", bevel=0, tint=(1.0, 0.36, 0.08))
            for k in range(4):
                p.box((-0.004, 0, -0.057 + k * 0.038), (0.016, 0.16, 0.013), "iron", bevel=0)
            p.box((-0.004, 0.082, 0), (0.030, 0.026, 0.21), "iron", bevel=0.006)
            p.box((-0.004, -0.082, 0), (0.030, 0.026, 0.21), "iron", bevel=0.006)
            for s in (-1, 1):
                p.box((-0.004, 0, s * 0.095), (0.030, 0.18, 0.024), "iron", bevel=0.006)
            p.tube([(-0.020, 0.0, -0.095), (-0.055, 0.0, -0.10), (-0.058, 0.06, -0.10)], 0.007, "brass", sides=5, bend=0.02)
        # Kettle, dented.
        with p.at((-0.075, 0.685, -0.06), (0, 40, 0)):
            p.lathe((0, 0, 0), [(0, 0), (0.085, 0), (0.098, 0.03), (0.088, 0.085), (0.052, 0.112), (0.045, 0.122), (0.0, 0.130)], "copper", sides=14)
            p.ball((0, 0.138, 0), 0.013, "wood_dark", detail=1)
            p.tube([(0.078, 0.045, 0), (0.125, 0.070, 0), (0.145, 0.118, 0)], lambda t: 0.019 - 0.009 * t, "copper", sides=7, bend=0.04)
            p.tube([(-0.055, 0.10, 0), (-0.07, 0.20, 0), (0.05, 0.215, 0), (0.05, 0.105, 0)], 0.007, "iron", sides=5, bend=0.06)
        # And a mug keeping warm on the shoulder.
        mug(p, (0.09, 0.685, 0.08), "enamel_blue")


def mug(p, at, surface="enamel_blue", turn=200):
    with p.at(at, (0, turn, 0)):
        p.lathe((0, 0, 0), [(0, 0), (0.036, 0), (0.040, 0.008), (0.040, 0.084), (0.043, 0.088), (0.036, 0.088), (0.035, 0.072), (0, 0.072)], surface, sides=12, bevel=0)
        p.tube([(0.038, 0.070, 0), (0.068, 0.068, 0), (0.066, 0.026, 0), (0.038, 0.020, 0)], 0.006, surface, sides=5, bend=0.02)


def boot(p, at, yaw, lean=0):
    """A deck boot: long toe, thick sole, the top turned down and dark inside."""
    with p.at(at, (0, yaw, lean)):
        rings = []
        for y, back, front, half in ((0.028, -0.062, 0.205, 0.052), (0.060, -0.066, 0.212, 0.058), (0.100, -0.064, 0.180, 0.052), (0.130, -0.060, 0.110, 0.046), (0.165, -0.056, 0.062, 0.045), (0.25, -0.066, 0.064, 0.055)):
            mid, reach = (back + front) / 2, (front - back) / 2
            rings.append([(math.cos(t) * half * (1.12 if math.sin(t) > 0.3 and y < 0.11 else 1), y, mid + math.sin(t) * reach) for t in (2 * math.pi * k / 12 for k in range(12))])
        loft(p, rings, "leather", tint=(1.15, 1.0, 0.9))
        p.lathe((0, 0.262, 0), [(0.057, -0.060), (0.064, -0.058), (0.069, -0.010), (0.063, 0.004), (0.055, 0.000)], "leather", sides=12, bevel=0, tint=(1.35, 1.1, 0.9))
        p.lathe((0, 0.262, 0), [(0.0555, 0.0), (0.050, -0.03), (0.046, -0.13), (0, -0.14)], "rubber", sides=12, bevel=0, tint=(0.22, 0.18, 0.16))
        p.tube([(0, 0.215, -0.066), (0, 0.300, -0.074), (0, 0.300, -0.058), (0, 0.235, -0.050)], 0.005, "leather", sides=4, bend=0.01, tint=(0.7, 0.7, 0.7))
        p.slab([(math.cos(t) * (0.060 if math.sin(t) > 0 else 0.054), 0.073 + math.sin(t) * 0.146) for t in (2 * math.pi * k / 14 for k in range(14))], 0.026, "rubber", at=(0, 0.030, 0), turn=(90, 0, 0), bevel=0.004)
        p.box((0, 0.012, -0.030), (0.092, 0.024, 0.075), "rubber", bevel=0.004)
        for k in range(3):
            p.tube([(-0.034, 0.118 + k * 0.022, 0.100 - k * 0.026), (0.034, 0.124 + k * 0.022, 0.092 - k * 0.026)], 0.005, "canvas", sides=4, bend=0, tint=ROPE)


def bucket(p, at):
    """The catch: three small stars, still going."""
    with p.at(at, (0, 30, 0)):
        p.lathe((0, 0, 0), [(0, 0), (0.092, 0), (0.128, 0.22), (0.135, 0.225), (0.128, 0.232), (0.120, 0.222), (0.110, 0.15), (0, 0.145)], "steel", sides=14, bevel=0)
        p.lathe((0, 0.07, 0), [(0.103, -0.008), (0.110, 0), (0.106, 0.010)], "steel", sides=14, bevel=0)
        p.tube([(-0.130, 0.215, 0), (-0.12, 0.12, 0.13), (0.0, 0.085, 0.175), (0.12, 0.12, 0.13), (0.130, 0.215, 0)], 0.0045, "iron", sides=5, bend=0.1)
        for x, z, s, turn in ((0.02, 0.03, 0.055, (62, 10, 8)), (-0.045, -0.02, 0.045, (80, 50, 0)), (0.045, -0.050, 0.040, (70, -40, 12))):
            star(p, (x, 0.185, z), s, turn)


def star(p, at, size, turn, tint=(0.16, 0.50, 0.38), thick=0.4):
    b = bmesh.new()
    ring = [b.verts.new((math.cos(math.radians(90 + 36 * k)) * size * (1 if k % 2 == 0 else 0.48), math.sin(math.radians(90 + 36 * k)) * size * (1 if k % 2 == 0 else 0.48), 0)) for k in range(10)]
    top, low = b.verts.new((0, 0, size * thick)), b.verts.new((0, 0, -size * thick))
    for k in range(10):
        b.faces.new((ring[k], ring[(k + 1) % 10], top))
        b.faces.new((ring[(k + 1) % 10], ring[k], low))
    p.add(b, "glow", bevel=0, smooth=10, tint=tint, m=kit.place(at, turn))


# ---- Our own ship, from outside ------------------------------------------------------------------

# Half the hull, keel to crown. It stays clear of the inside (x 1.75, y 2.75).
SECTION = [(0.0, -1.50), (0.85, -1.38), (1.62, -0.85), (2.00, -0.10), (2.08, 0.92), (1.98, 1.68), (1.80, 2.12), (1.36, 2.60), (0.72, 2.83), (0.0, 2.88)]
STERN = 8.05
DOOR_W, DOOR_H = 0.93, 2.13


def half_width(y):
    for (x0, y0), (x1, y1) in zip(SECTION, SECTION[1:]):
        if y0 <= y <= y1:
            return lerp(x0, x1, (y - y0) / (y1 - y0))
    return 0.0


def ship_stern():
    """The back of the ship: a round-shouldered old freighter with a snail for a name."""
    p = Part("Ship stern", 41)
    r = p.random
    outline = [(x, y) for x, y in SECTION] + [(-x, y) for x, y in reversed(SECTION[1:-1])]
    hole = [(DOOR_W, -0.02), (DOOR_W, DOOR_H), (-DOOR_W, DOOR_H), (-DOOR_W, -0.02)]
    p.slab(outline, 0.03, "wood_dark", at=(0, 0, STERN), holes=[hole], bevel=0)
    # Planks across, each cut to the curve; green to the rail, cream above it, bare wood round the crown.
    y = -0.42
    while y < 2.78:
        h = 0.165
        mid = y + h / 2
        wide = min(half_width(y + 0.01), half_width(min(2.87, y + h - 0.01))) - 0.02
        surface = "enamel_green" if mid < 0.92 else ("enamel_cream" if mid < 2.10 else "wood")
        tint = (1, 1, 1) if surface != "wood" else (0.95, 0.9, 0.88)
        spans = [(-wide, -DOOR_W - 0.05), (DOOR_W + 0.05, wide)] if y < DOOR_H and mid > 0 else [(-wide, wide)]
        for a, b in spans:
            shade = r.uniform(0.92, 1.05)
            p.box(((a + b) / 2, mid, STERN + 0.045 + r.uniform(0, 0.004)), (b - a, h - 0.010, 0.030), surface, grain=0, bevel=0.006, tint=[c * shade for c in tint])
            for x in (a + 0.10, b - 0.10):
                p.rivets([(x, mid, STERN + 0.062)], (0, 0, 1), "steel" if surface != "wood" else "brass", 0.011)
        y += h
    # The fashion piece: a heavy laminated rim round the whole stern, strapped in brass.
    ring = outline[1:]
    grown = [(x * 1.035, y + 0.045 * (1 if y > 0 else -1)) for x, y in outline]
    shrunk = [(x * 0.945, y - 0.055 * (1 if y > 0.9 else -1)) for x, y in outline]
    p.slab(grown, 0.13, "wood_dark", at=(0, 0, STERN - 0.03), holes=[shrunk], bevel=0.016, segments=2, grain=1, tint=(1.25, 1.2, 1.15))
    for x, y, turn in ((2.055, 0.92, 0), (1.89, 1.88, 14), (1.56, 2.38, 44), (1.03, 2.73, 68)):
        for side in (-1, 1):
            p.box((side * x, y, STERN + 0.035), (0.20, 0.075, 0.155), "brass", turn=(0, 0, side * turn), bevel=0.006)
            p.rivets([(side * (x + dx * math.cos(math.radians(turn))), y + dx * math.sin(math.radians(turn)), STERN + 0.114) for dx in (-0.06, 0.06)], (0, 0, 1), "brass", 0.014)
    # Door case and its header, worn low down on both sides by a great many crates.
    for side in (-1, 1):
        p.box((side * (DOOR_W + 0.045), DOOR_H / 2, STERN + 0.05), (0.09, DOOR_H + 0.02, 0.11), "wood", grain=1, bevel=0.014)
        p.box((side * (DOOR_W + 0.040), 0.42, STERN + 0.055), (0.094, 0.78, 0.115), "brass", grain=1, bevel=0.006)
        p.rivets([(side * (DOOR_W + 0.045), 0.10 + 0.128 * k, STERN + 0.113) for k in range(6)], (0, 0, 1), "brass", 0.010)
    head = [(-1.06, 0.0), (1.06, 0.0), (1.10, 0.045), (1.02, 0.095), (0.5, 0.135), (0, 0.150), (-0.5, 0.135), (-1.02, 0.095), (-1.10, 0.045)]
    p.slab(head, 0.12, "wood_dark", at=(0, DOOR_H, STERN), bevel=0.012, grain=0, tint=(1.2, 1.15, 1.1))
    name_board(p, (0, 2.525, STERN + 0.085))
    # A bracket for the lantern, forged like a fern.
    p.tube([(0, 2.80, STERN + 0.08), (0, 3.36, STERN + 0.12), (0, 3.50, STERN + 0.30), (0, 3.44, STERN + 0.46), (0, 3.36, STERN + 0.46)], 0.018, "iron", sides=8, bend=0.10)
    p.tube([(0, 3.02, STERN + 0.10), (0, 3.18, STERN + 0.30), (0, 3.34, STERN + 0.32), (0, 3.33, STERN + 0.24)], 0.010, "iron", sides=6, bend=0.07)
    # Tail fans: canvas on battens, like a fish. The left one is older than the right.
    for side in (-1, 1):
        fan(p, side)
    # Roof slats near the stern, a chimney, and a stubby fixed fin that the rudder hangs on.
    for (x0, y0), (x1, y1) in list(zip(SECTION, SECTION[1:]))[6:]:
        run = math.hypot(x1 - x0, y1 - y0)
        turn = math.degrees(math.atan2(y1 - y0, x1 - x0))
        boards = max(1, round(run / 0.17))
        for i in range(boards):
            t = (i + 0.5) / boards
            for side in (-1, 1):
                p.box((side * lerp(x0, x1, t), lerp(y0, y1, t), 6.0), (run / boards - 0.008, 0.035, 4.0), "wood", grain=2, turn=(0, 0, side * turn), bevel=0.006, tint=GREY)
    p.slab([(5.6, 2.80), (7.24, 2.80), (7.24, 4.06), (6.95, 3.98), (6.35, 3.42)], 0.07, "enamel_green", at=(-0.035, 0, 0), turn=(0, -90, 0), bevel=0.012)
    p.tube([(0, 2.80, 7.27), (0, 4.20, 7.27)], 0.035, "brass", sides=8, bend=0)
    p.tube([(-1.02, 2.50, 6.9), (-1.02, 3.55, 6.9), (-0.98, 3.72, 6.9)], 0.085, "copper", sides=10, bend=0.1)
    p.lathe((-0.97, 3.86, 6.9), [(0.15, 0.0), (0.145, 0.016), (0, 0.11)], "copper", sides=10, bevel=0)
    for k in range(3):
        a = k * 2.1
        p.rod((-0.97 + math.cos(a) * 0.08, 3.80, 6.9 + math.sin(a) * 0.08), 0.006, 0.16, "copper", sides=4, bevel=0)
    # Fenders: rope sausages between hull and quay, and one old tyre.
    for side in (-1, 1):
        for k, x in enumerate((1.25, 1.72)):
            p.tube([(side * x, 0.02, 8.17), (side * x, -0.12, 8.17)], 0.012, "canvas", sides=5, bend=0, tint=ROPE)
            p.lathe((side * x, -0.52, 8.17), [(0, 0), (0.05, 0.02), (0.085, 0.10), (0.085, 0.32), (0.05, 0.40), (0, 0.42)], "canvas", sides=9, tint=TAR, bevel=0)
    # A boathook and a long broom clipped by the door, where they always are.
    p.rod((1.915, 1.18, STERN + 0.125), 0.014, 1.75, "wood_pale", sides=7, turn=(0, 0, 3))
    p.tube([(1.87, 2.04, STERN + 0.125), (1.862, 2.16, STERN + 0.125), (1.90, 2.17, STERN + 0.125), (1.92, 2.10, STERN + 0.125)], 0.010, "brass", sides=5, bend=0.02)
    for y in (0.70, 1.62):
        p.box((1.915, y, STERN + 0.112), (0.075, 0.035, 0.05), "brass", bevel=0.006)
    return p


def name_board(p, at):
    """Instead of a name: a snail under way with everything it owns, by starlight."""
    with p.at(at):
        w, h = 1.02, 0.235
        shape = [(-w, -0.02), (-w + 0.05, -0.13), (-w + 0.16, -0.17)] + [(x, -h + 0.05 * (abs(x) / 0.8) ** 2) for x in (-0.7, -0.35, 0, 0.35, 0.7)] + \
                [(w - 0.16, -0.17), (w - 0.05, -0.13), (w, -0.02), (w - 0.03, 0.08), (w - 0.14, 0.12)] + [(x, h - 0.09 * (abs(x) / 0.8) ** 2) for x in (0.7, 0.35, 0, -0.35, -0.7)] + [(-w + 0.14, 0.12), (-w + 0.03, 0.08)]
        p.slab(shape, 0.045, "gilt", at=(0, 0, -0.005), bevel=0.014, segments=2, grain=0)
        inner = [(x * 0.945, y * 0.83) for x, y in shape]
        p.slab(inner, 0.012, "enamel_blue", at=(0, 0, 0.036), bevel=0, tint=(0.62, 0.70, 0.85))
        z = 0.060
        # Shell: a spiral, then the foot, neck and stalks.
        spiral = []
        for i in range(34):
            a = -1.15 + i / 33 * 2 * math.pi * 2.35
            q = 0.150 * (1 - i / 33) ** 0.85 + 0.006
            spiral.append((0.03 + math.cos(a) * q, 0.030 + math.sin(a) * q * 0.96, z + 0.020 * i / 33))
        p.rod((0.03, 0.030, z - 0.008), 0.142, 0.014, "gilt", axis="z", sides=18, bevel=0.003, tint=(0.75, 0.62, 0.5))
        p.tube(spiral, lambda t: 0.026 - 0.014 * t, "gilt", sides=7, bend=0)
        p.tube([(-0.36, -0.150, z), (-0.20, -0.128, z), (0.05, -0.125, z), (0.20, -0.115, z), (0.285, -0.03, z), (0.355, 0.045, z)], lambda t: 0.012 + 0.032 * math.sin(math.pi * min(1, t * 0.95 + 0.08)) ** 0.5, "gilt", sides=8, bend=0.06)
        p.ball((0.37, 0.052, z), 0.040, "gilt", squash=(1.2, 0.95, 0.9), detail=2)
        for tip in ((0.395, 0.165), (0.455, 0.140)):
            p.tube([(0.385, 0.07, z + 0.01), (tip[0], tip[1], z + 0.008)], 0.007, "gilt", sides=5, bend=0)
            p.ball((tip[0], tip[1], z + 0.008), 0.016, "gilt", detail=1)
        # Its luggage, roped on top.
        p.box((-0.045, 0.190, z), (0.085, 0.060, 0.03), "copper", turn=(0, 0, 14), bevel=0.004)
        p.box((0.055, 0.200, z), (0.060, 0.045, 0.03), "gilt", turn=(0, 0, -8), bevel=0.004)
        p.tube([(-0.12, 0.10, z + 0.02), (-0.045, 0.228, z + 0.018), (0.05, 0.232, z + 0.018), (0.145, 0.12, z + 0.02)], 0.005, "canvas", sides=4, bend=0.03, tint=ROPE)
        for x, y, s in ((-0.62, 0.05, 0.034), (-0.48, -0.06, 0.020), (-0.78, -0.05, 0.022), (0.62, 0.06, 0.024), (0.76, -0.04, 0.034), (0.55, -0.09, 0.018), (-0.33, 0.10, 0.018)):
            for t in (0, 45):
                p.box((x, y, z - 0.010), (s * (2 if t == 0 else 1.3), s * 0.28, 0.010), "gilt", turn=(0, 0, t), bevel=0)
                p.box((x, y, z - 0.010), (s * 0.28, s * (2 if t == 0 else 1.3), 0.010), "gilt", turn=(0, 0, t), bevel=0)
        for x in (-0.90, 0.90):
            p.screw((x, -0.02, 0.048), (0, 0, 1), "brass", 0.018)


def fan(p, side):
    """One half of the tail: five battens spread from a brass knuckle, canvas between them."""
    root = Vector((side * 1.62, 2.44, 7.70))
    tips = []
    for k in range(6):
        a = math.radians(8 + k * 17)
        long = (1.55, 1.75, 1.85, 1.80, 1.62, 1.35)[k] * (1 if side > 0 else 0.97)
        tips.append(root + Vector((side * math.cos(a) * long, math.sin(a) * long, -0.35 + 0.10 * k)))
    for k in range(5):
        a, b = tips[k], tips[k + 1]

        def cloth(u, v):
            q = a.lerp(b, u)
            out = root.lerp(q, 0.10 + v * (0.90 - 0.13 * math.sin(math.pi * u)))
            out.z += 0.10 * math.sin(math.pi * u) * v
            return out
        old = side < 0 and k == 2
        surface = "wool" if old else "canvas"
        tint = (0.9, 0.9, 1.0) if old else ((1.55, 0.92, 0.50) if k % 2 == 0 else (1.65, 1.25, 0.82))
        sheet(p, cloth, 4, 5, surface, 0.010, tint=tint, grain=1)
    for k, tip in enumerate(tips):
        p.tube([root, root.lerp(tip, 1.04)], lambda t: 0.026 - 0.012 * t, "wood", sides=6, bend=0, tint=(1.05, 1.0, 0.95))
        p.ball(root.lerp(tip, 1.045), 0.024, "brass", detail=1)
    p.ball(root, 0.095, "brass", detail=2)
    p.tube([root, root + Vector((-side * 0.25, -0.02, 0.0))], 0.06, "iron", sides=8, bend=0)
    edge = []
    for k in range(5):
        a, b = tips[k], tips[k + 1]
        for i in range(4):
            u = i / 4
            q = root.lerp(a.lerp(b, u), 1.0 - 0.13 * math.sin(math.pi * u))
            q.z += 0.10 * math.sin(math.pi * u)
            edge.append(q)
    edge.append(tips[-1])
    p.tube(edge, 0.010, "canvas", sides=4, bend=0, tint=ROPE)
    if side < 0:
        a = root.lerp(tips[3].lerp(tips[4], 0.5), 0.62)
        p.box(a + Vector((0, 0, 0.10)), (0.26, 0.22, 0.006), "velvet", turn=(6, 0, 28), bevel=0)


def ship_hull():
    """The ship's flanks, back to the bow, with the bay window's frame. Mostly seen along its length."""
    p = Part("Ship hull", 42)
    r = p.random
    wz0, wz1, wy0, wy1 = 4.20, 6.95, 0.955, 1.925
    pieces = list(zip(SECTION, SECTION[1:]))
    for side in (-1, 1):
        for k, ((x0, y0), (x1, y1)) in enumerate(pieces[:7]):
            run = math.hypot(x1 - x0, y1 - y0)
            turn = math.degrees(math.atan2(y1 - y0, x1 - x0))
            surface = "wood_dark" if k < 3 else ("enamel_green" if k == 3 else ("enamel_cream" if k < 6 else "wood"))
            boards = max(1, round(run / (0.24 if k < 3 else (0.52 if k == 3 else 0.30))))
            for i in range(boards):
                t = (i + 0.5) / boards
                cx, cy = lerp(x0, x1, t), lerp(y0, y1, t)
                z = -0.10
                while z < STERN - 0.02:
                    long = min(STERN - 0.02 - z, r.choice((1.3, 1.7, 2.1)))
                    if STERN - z - long < 0.5:
                        long = STERN - 0.02 - z
                    if side > 0 and k in (4, 5):
                        if z < wz0 < z + long:
                            long = wz0 - z
                        elif wz0 <= z < wz1:
                            z = wz1
                            continue
                    shade = r.uniform(0.88, 1.06)
                    p.box((side * cx, cy, z + long / 2), (run / boards - 0.008, 0.045, long - 0.008), surface, grain=2, turn=(0, 0, side * turn), bevel=0.007, tint=[shade] * 3 if k >= 3 else [shade * c for c in GREY])
                    if k == 3:
                        for dz in (0.06, long - 0.06):
                            p.rivets([(side * (cx + 0.026), cy + dy, z + dz) for dy in (-0.16, 0, 0.16)], (side, 0, 0), "steel", 0.013)
                    z += long
        # Rubbing strakes: thick timber with an iron band, scraped where quays have been.
        for y, x, big in ((0.92, 2.10, 0.13), (-0.10, 2.03, 0.11)):
            p.box((side * x, y, 4.0), (0.10, big, 8.1), "wood_dark", grain=2, bevel=0.020, tint=(1.2, 1.15, 1.1))
            p.box((side * (x + 0.052), y, 4.0), (0.012, 0.045, 8.1), "iron", grain=2, bevel=0.003)
    # The bay window from outside: sill, header, jambs, and a rail for the shutter.
    for y in (wy0, wy1):
        p.box((1.93, y, (wz0 + wz1) / 2), (0.36, 0.055, wz1 - wz0 + 0.12), "wood_dark", grain=2, bevel=0.012, tint=(1.2, 1.15, 1.1))
    for z in (wz0, wz1):
        p.box((1.93, (wy0 + wy1) / 2, z), (0.36, wy1 - wy0, 0.07), "wood_dark", grain=1, bevel=0.012, tint=(1.2, 1.15, 1.1))
    p.box((1.95, 2.03, (wz0 + wz1) / 2), (0.05, 0.16, wz1 - wz0), "enamel_cream", grain=2, bevel=0.008)
    # Engine arms: a strut and a copper pod on each quarter, to carry the propellers.
    for side in (-1, 1):
        cx, cy = side * PROP_X, PROP_Y
        for (a, b) in (((side * 1.98, 1.55, 7.05), (cx, cy - 0.05, 7.30)), ((side * 1.72, 2.25, 7.05), (cx, cy + 0.10, 7.30)), ((side * 1.98, 1.55, 7.55), (cx, cy - 0.05, 7.45))):
            p.tube([a, b], 0.030, "iron", sides=6, bend=0)
        p.lathe((cx, cy, 7.06), [(0, -0.10), (0.08, -0.07), (0.15, 0.02), (0.175, 0.16), (0.175, 0.42), (0.14, 0.58), (0.075, 0.68), (0, 0.69)], "copper", sides=14, turn=(90, 0, 0))
        for z in (7.18, 7.46):
            p.lathe((cx, cy, z), [(0.176, -0.018), (0.190, -0.012), (0.190, 0.012), (0.176, 0.018)], "brass", sides=14, turn=(90, 0, 0), bevel=0)
        p.tube([(cx, cy + 0.17, 7.28), (cx, cy + 0.34, 7.28), (cx + side * 0.02, cy + 0.38, 7.12)], 0.030, "iron", sides=7, bend=0.06)
        for k in range(4):
            p.box((cx + side * 0.178, cy, 7.24 + k * 0.05), (0.014, 0.15, 0.018), "iron", bevel=0)
    # A line of small iron-lidded scuttles on the left, and a ladder of cleats up to the roof.
    for z in (2.2, 4.4, 6.4):
        p.lathe((-2.035, 1.36, z), [(0, 0.05), (0.11, 0.045), (0.13, 0.02), (0.17, 0.02), (0.17, -0.02)], "brass", sides=14, turn=(0, 0, 90), bevel=0)
    for k in range(5):
        p.box((-(half_width(0.55 + k * 0.36) + 0.06), 0.55 + k * 0.36, 7.7), (0.07, 0.04, 0.30), "wood", grain=2, bevel=0.010, tint=GREY)
    return p


PROP_X, PROP_Y, PROP_Z = 2.74, 1.98, 7.84


def propellers():
    """One on each quarter. The right one has had a blade replaced by a carpenter."""
    out = {}
    for name, side in (("Propeller left", -1), ("Propeller right", 1)):
        p = Part(name, 43 + side)
        x, y, z = side * PROP_X, PROP_Y, PROP_Z
        for k in range(4):
            wooden = side > 0 and k == 1
            with p.at((x, y, z), (0, 0, 45 + 90 * k + 7 * side)):
                def blade(u, v):
                    chord = 0.075 + 0.125 * math.sin(math.pi * min(1, v * 0.86 + 0.10)) ** 0.8
                    if v > 0.92:
                        chord *= 0.72
                    twist = side * math.radians(48 - 28 * v)
                    c = (u - 0.5) * 2 * chord
                    return (c * math.cos(twist) + 0.05 * v * v * side, 0.05 + v * 0.50, c * math.sin(twist))
                if wooden:
                    sheet(p, blade, 3, 6, "wood_pale", 0.028, grain=1)
                    wrap(p, (0, 0.16, 0), 0.052, 4, 0.010, tint=TAR, sides=8)
                else:
                    sheet(p, blade, 3, 6, "brass", 0.016, grain=1, base_wear=0.05)
        p.lathe((x, y, z - 0.06), [(0, -0.02), (0.085, -0.02), (0.098, 0.03), (0.092, 0.09), (0.062, 0.16), (0.018, 0.20), (0, 0.205)], "brass", sides=14, turn=(90, 0, 0))
        p.shade()
        out[name] = p
        moves(name, (x, y, z), "z, idling at 40 degrees a second at the quay, 720 in flight; left and right turn opposite ways")
    return out


def rudder():
    """Canvas and battens on a brass pin, over the roof."""
    p = Part("Ship rudder", 45)
    outline = [(7.32, 2.98), (8.02, 2.98), (8.30, 3.35), (8.44, 3.86), (8.46, 4.52), (8.16, 4.42), (7.72, 4.22), (7.32, 4.12)]
    p.slab(outline, 0.030, "canvas", at=(0.015, 0, 0), turn=(0, -90, 0), bevel=0.004, tint=(1.55, 0.92, 0.50))
    p.tube([(0, y, z) for z, y in outline], 0.026, "wood", sides=6, bend=0.03, closed=True)
    for a, b in (((7.32, 3.28), (8.24, 3.28)), ((7.32, 3.60), (8.36, 3.68)), ((7.32, 3.90), (8.43, 4.12))):
        for s in (-1, 1):
            p.tube([(s * 0.024, a[1], a[0]), (s * 0.024, b[1], b[0])], 0.014, "wood", sides=5, bend=0)
    for y in (3.10, 3.96):
        p.box((0, y, 7.33), (0.10, 0.10, 0.14), "brass", bevel=0.010)
    p.box((0.02, 3.50, 7.92), (0.006, 0.24, 0.28), "wool", bevel=0, turn=(12, 0, 0))
    p.box((-0.02, 3.50, 7.92), (0.006, 0.24, 0.28), "wool", bevel=0, turn=(12, 0, 0))
    p.shade()
    moves("Ship rudder", (0, 2.98, 7.27), "y, +-12 degrees, lazily")
    return p


def stern_lantern():
    p = Part("Stern lantern", 46)
    lantern(p, (0, 3.36, STERN + 0.46), 1.55, frame="brass")
    p.shade()
    moves("Stern lantern", (0, 3.36, STERN + 0.46), "x and z, +-3 degrees")
    return p


def stern_doors():
    """Two leaves, folded back flat against the stern while the ship is loading."""
    out = {}
    for name, side in (("Stern door left", -1), ("Stern door right", 1)):
        p = Part(name, 47 + side)
        r = p.random
        x0, x1, z = DOOR_W + 0.02, DOOR_W + 0.90, STERN + 0.150
        mid, wide, tall = (x0 + x1) / 2, x1 - x0, DOOR_H - 0.07
        planks = 6
        for i in range(planks):
            w = wide / planks
            x = x0 + (i + 0.5) * w
            for low, high, surface in ((0.05, 1.02, "enamel_green"), (1.02, tall + 0.02, "enamel_cream")):
                swap = side > 0 and i == 4 and surface == "enamel_green"
                p.box((side * x, (low + high) / 2, z), (w - 0.006, high - low - 0.004, 0.034), "wood_pale" if swap else surface, grain=1, bevel=0.006, tint=[r.uniform(0.92, 1.05)] * 3)
        for y, h in ((0.12, 0.13), (1.02, 0.12), (tall - 0.05, 0.13)):
            p.box((side * mid, y, z + 0.026), (wide - 0.02, h, 0.022), "wood", grain=0, bevel=0.008)
        slope = math.degrees(math.atan2(0.78, wide - 0.1))
        p.box((side * mid, 0.57, z + 0.024), (math.hypot(0.78, wide - 0.16), 0.10, 0.018), "wood", grain=0, turn=(0, 0, side * slope), bevel=0.008)
        for y in (0.12, tall - 0.05):
            strap = [(x0 - 0.02, -0.032), (x0 + 0.40, -0.022), (x0 + 0.46, -0.036), (x0 + 0.52, 0.0), (x0 + 0.46, 0.036), (x0 + 0.40, 0.022), (x0 - 0.02, 0.032)]
            strap = [(side * a, b) for a, b in strap]
            p.slab(strap if side > 0 else list(reversed(strap)), 0.010, "iron", at=(0, y, z + 0.037), bevel=0.002, grain=0)
            p.rivets([(side * (x0 + q), y, z + 0.048) for q in (0.08, 0.20, 0.32)], (0, 0, 1), "iron", 0.012)
            p.rod((side * (x0 - 0.012), y, z + 0.028), 0.017, 0.11, "iron", sides=8)
        # The round light in each leaf.
        with p.at((side * mid, 1.52, z + 0.012), (90, 0, 0)):
            p.lathe((0, 0, 0), [(0.150, 0.0), (0.205, 0.004), (0.205, 0.022), (0.185, 0.032), (0.158, 0.026), (0.150, 0.0)], "brass", sides=20, bevel=0)
            p.rod((0, 0.012, 0), 0.155, 0.012, "enamel_blue", sides=20, bevel=0, tint=(0.35, 0.42, 0.55))
            for k in range(6):
                a = math.radians(60 * k + 15)
                p.screw((math.sin(a) * 0.190, 0.026, math.cos(a) * 0.190), (0, 1, 0), "brass", 0.010)
        p.rod((side * mid, 1.52, z + 0.038), 0.008, 0.31, "brass", sides=6, bevel=0)
        p.rod((side * mid, 1.52, z + 0.038), 0.008, 0.31, "brass", axis="x", sides=6, bevel=0)
        # A bolt that shoots into the other leaf, and a ring to pull.
        p.box((side * (x1 - 0.09), 1.02, z + 0.044), (0.20, 0.05, 0.018), "iron", bevel=0.004)
        p.rod((side * (x1 - 0.07), 1.02, z + 0.058), 0.012, 0.20, "brass", axis="x", sides=8)
        p.lathe((side * (x1 - 0.24), 0.93, z + 0.050), [(0.040, -0.005), (0.050, 0), (0.040, 0.005), (0.036, 0), (0.040, -0.005)], "iron", sides=14, turn=(80, 0, 0), bevel=0)
        if side < 0:
            # A string of paper birds somebody's child made, one bird per haul.
            for k in range(4):
                bx = -(x0 + 0.16 + k * 0.17)
                by = 1.27 - 0.03 * math.sin(math.pi * (k + 0.5) / 4)
                p.slab([(0, 0), (0.045, 0.018), (0.02, 0.022), (0.03, 0.052), (0.0, 0.026), (-0.04, 0.030), (-0.018, 0.008)], 0.004, ("paper", "enamel_red", "paper", "enamel_blue")[k], at=(bx, by - 0.055, z + 0.048), bevel=0)
            p.tube(sag((-(x0 + 0.06), 1.285, z + 0.046), (-(x0 + 0.82), 1.285, z + 0.046), 0.035, 8), 0.003, "canvas", sides=3, bend=0, tint=ROPE)
        p.shade()
        out[name] = p
        moves(name, (side * (x0 - 0.012), 0, z + 0.028), "y, %d degrees to shut" % (-180 * side))
    return out


# ---- The prow, seen through the bow window -----------------------------------------------------------


def prow_half(z):
    return 1.78 * max(0.0, 1 - (max(0.0, -z) / 4.9) ** 2.5) + 0.05


def prow_deck(z):
    return 0.93 + 0.30 * (-z / 4.9) ** 2


def prow():
    """Our foredeck: planks, a windlass, a crooked bowsprit, and the back of a wooden snail's head."""
    p = Part("Prow", 51)
    r = p.random
    # Deck boards run fore and aft and are cut off by the curve of the bow.
    w = 0.145
    for i in range(-12, 13):
        x = i * w
        z0, z1 = -0.12, -0.12
        while z1 > -4.8 and prow_half(z1 - 0.1) - 0.07 > abs(x) + w * 0.4:
            z1 -= 0.1
        if z0 - z1 < 0.25:
            continue
        z = z0
        while z > z1 + 0.02:
            long = min(z - z1, r.choice((1.2, 1.7, 2.2)))
            if z - long - z1 < 0.4:
                long = z - z1
            a, b = Vector((x, prow_deck(z), z)), Vector((x, prow_deck(z - long), z - long))
            tilt = math.degrees(math.atan2(b.y - a.y, long))
            shade = r.uniform(0.84, 1.08)
            p.box((a + b) / 2, (w - 0.008, 0.045, (b - a).length - 0.006), "wood", grain=2, turn=(tilt, 0, 0), bevel=0.006, tint=[c * shade for c in GREY])
            z -= long
    # Tarred felt under the boards, so that no light comes up between them.
    under = [-0.10 - 4.6 * i / 9 for i in range(10)]
    loft(p, [[(sx * (prow_half(z) - 0.02), prow_deck(z) - dy, z) for sx, dy in ((-1, 0.035), (1, 0.035), (1, 0.08), (-1, 0.08))] for z in under], "rubber", tint=(0.5, 0.5, 0.5))
    # Bulwarks: a green plank, a cream one, a rail on stanchions, following the curve in.
    stations = [-0.10 - 4.75 * i / 13 for i in range(14)]
    for side in (-1, 1):
        for low, high, surface, thick in ((-0.55, 0.02, "enamel_green", 0.05), (0.02, 0.22, "enamel_cream", 0.045)):
            rings = []
            for z in stations:
                x, y = prow_half(z), prow_deck(z)
                rings.append([(side * (x + 0.02), y + low, z), (side * (x + 0.045 + 0.05 * (high > 0.1)), y + high, z), (side * (x - thick + 0.05 * (high > 0.1)), y + high, z), (side * (x - thick), y + low, z)])
            loft(p, rings, surface, grain=2, bevel=0.004, smooth=35)
        cap = [(side * (prow_half(z) + 0.03), prow_deck(z) + 0.40 + 0.06 * (-z / 4.9) ** 2, z) for z in stations]
        p.tube(cap, 0.034, "wood_dark", sides=7, bend=0, tint=(1.3, 1.2, 1.1))
        for i in range(1, 13, 2):
            z = stations[i]
            x, y = prow_half(z), prow_deck(z)
            p.lathe((side * (x + 0.03), y + 0.20, z), [(0.030, 0), (0.030, 0.02), (0.016, 0.05), (0.024, 0.10), (0.014, 0.15), (0.022, 0.20)], "brass", sides=8, bevel=0)
    # Stem post.
    p.tube([(0, -0.3, -4.95), (0, 0.8, -4.98), (0, 1.52, -4.84)], 0.10, "wood_dark", sides=6, bend=0.2, tint=(1.3, 1.2, 1.1))
    snail(p, (0.0, 1.50, -4.86))
    # The bowsprit goes past on the right, because the snail was there first.
    a, b = Vector((0.52, 1.10, -2.55)), Vector((0.52, 2.02, -9.0))
    p.tube([a, b], lambda t: 0.105 - 0.055 * t, "wood", sides=9, bend=0, tint=(1.05, 1.0, 0.95))
    for t in (0.10, 0.36, 0.62, 0.90):
        q = a.lerp(b, t)
        rr = 0.105 - 0.055 * t
        p.lathe(q, [(rr, -0.030), (rr + 0.012, -0.030), (rr + 0.012, 0.030), (rr, 0.030)], "brass", sides=10, turn=(82, 0, 0), bevel=0)
    p.box((0.52, prow_deck(-2.7) + 0.10, -2.72), (0.34, 0.24, 0.16), "wood_dark", bevel=0.018, tint=(1.2, 1.15, 1.1))
    p.box((0.52, prow_deck(-4.1) + 0.14, -4.05), (0.30, 0.26, 0.10), "wood_dark", bevel=0.018, tint=(1.2, 1.15, 1.1))
    q = a.lerp(b, 0.5)
    wrap(p, a.lerp(b, 0.24), 0.096, 6, 0.013, axis="z", sides=9)
    # Lamp-iron, up out of the bowsprit, and the stays.
    foot = a.lerp(b, 0.60)
    p.tube([foot, foot + Vector((0, 0.95, 0)), foot + Vector((-0.12, 1.09, 0)), foot + Vector((-0.30, 1.05, 0)), foot + Vector((-0.30, 0.98, 0))], 0.016, "iron", sides=6, bend=0.12)
    tip = a.lerp(b, 0.97)
    for x, y in ((-1.62, 2.10), (1.86, 1.95)):
        end = Vector((x, y, -0.16))
        rope(p, tip, end, 0.10, 0.013, n=10, tint=TAR)
        for t in (0.25, 0.42, 0.59, 0.76):
            q = tip.lerp(end, t) - Vector((0, 0.4 * t * (1 - t), 0))
            if x > 0:
                p.slab([(0, 0), (0.17, -0.02), (0.02, -0.20)], 0.004, ("enamel_red", "canvas", "enamel_blue", "canvas")[int(t * 5.8) % 4], at=q, turn=(0, 80, 0), bevel=0, tint=(1.1, 1.0, 0.85))
                p.slab([(0, 0), (0.02, -0.20), (0.17, -0.02)], 0.004, ("enamel_red", "canvas", "enamel_blue", "canvas")[int(t * 5.8) % 4], at=q + Vector((0.004, 0, 0)), turn=(0, 80, 0), bevel=0, tint=(1.1, 1.0, 0.85))
    for side in (-1, 1):
        rope(p, tip, (side * prow_half(-3.2), prow_deck(-3.2) + 0.42, -3.2), 0.12, 0.010, n=8, tint=TAR)
    # Windlass with chain, left of the middle.
    with p.at((-0.62, prow_deck(-2.3), -2.3)):
        for s in (-1, 1):
            p.slab([(-0.16, 0), (0.16, 0), (0.09, 0.36), (0.05, 0.42), (-0.05, 0.42), (-0.09, 0.36)], 0.055, "wood_dark", at=(s * 0.40 - 0.027, 0, 0), turn=(0, 90, 0), bevel=0.010, tint=(1.3, 1.2, 1.1))
        p.rod((0, 0.30, 0), 0.085, 0.72, "wood", axis="x", sides=8)
        for s in (-0.22, 0.22):
            p.lathe((s, 0.30, 0), [(0.087, -0.03), (0.11, -0.025), (0.11, 0.025), (0.087, 0.03)], "iron", sides=10, turn=(0, 0, 90), bevel=0)
        p.rod((0.47, 0.30, 0), 0.030, 0.16, "iron", axis="x", sides=8)
        p.box((0.52, 0.42, 0.02), (0.026, 0.34, 0.030), "iron", bevel=0.005)
        wrap(p, (0, 0.30, 0), 0.085, 7, 0.016, axis="x", tint=ROPE, sides=10)
    chain(p, [(-0.62, prow_deck(-2.4) + 0.22, -2.40), (-0.60, prow_deck(-3.0) + 0.03, -2.9), (-0.42, prow_deck(-3.8) + 0.03, -3.8)], 0.034)
    # A hatch with a round skylight, a coil, and a lemon tree that likes the view.
    with p.at((0.92, prow_deck(-1.35), -1.45), (-2, 8, 0)):
        p.box((0, 0.06, 0), (0.56, 0.13, 0.56), "wood_dark", bevel=0.014, tint=(1.25, 1.2, 1.1))
        p.box((0, 0.14, 0), (0.60, 0.030, 0.60), "enamel_green", bevel=0.010)
        p.lathe((0, 0.155, 0), [(0.20, 0), (0.20, 0.03), (0.165, 0.045), (0.15, 0.03)], "brass", sides=16, bevel=0)
        p.lathe((0, 0.155, 0), [(0.16, 0.02), (0.11, 0.065), (0, 0.085)], "glow", sides=12, bevel=0, tint=(0.36, 0.20, 0.08))
    coil(p, (0.10, prow_deck(-1.5) + 0.02, -1.62), 0.20, 4, 0.018)
    with p.at((-1.12, prow_deck(-1.15) + 0.02, -1.2)):
        barrel(p, (0, 0, 0), 0.17, 0.26, lid=False, staves=10)
        p.rod((0, 0.21, 0), 0.14, 0.03, "soil", sides=10, bevel=0)
        trunk = [(0, 0.2, 0), (0.03, 0.42, 0.01), (-0.02, 0.60, 0.0), (0.02, 0.74, 0.02)]
        p.tube(trunk, lambda t: 0.020 - 0.008 * t, "wood", sides=6, bend=0.06)
        for k in range(26):
            a = k * 2.4
            h = 0.56 + 0.30 * r.random()
            leaf(p, (math.cos(a) * 0.05, h, math.sin(a) * 0.05), a, r.uniform(-0.02, 0.10), r.uniform(0.10, 0.20), 0.034)
        for x, y, z in ((0.13, 0.62, 0.06), (-0.10, 0.70, 0.10), (0.02, 0.58, -0.13)):
            p.ball((x, y, z), 0.030, "glow", squash=(1, 1.25, 1), detail=1, tint=(0.20, 0.16, 0.03))
        rope(p, (0.16, 0.12, 0), (-0.62, 0.36, 0.1), 0.02, 0.008, n=4)
    return p


def chain(p, points, size=0.034):
    path = kit.rounded([Vector(q) for q in points], 0.2, 6)
    lengths = [0.0]
    for a, b in zip(path, path[1:]):
        lengths.append(lengths[-1] + (b - a).length)
    n = int(lengths[-1] / (size * 1.55))
    for i in range(n):
        d = (i + 0.5) / n * lengths[-1]
        k = max(j for j in range(len(path) - 1) if lengths[j] <= d)
        t = (d - lengths[k]) / max(1e-6, lengths[k + 1] - lengths[k])
        q, along = path[k].lerp(path[k + 1], t), (path[k + 1] - path[k]).normalized()
        side = along.cross(Vector((0, 1, 0))).normalized()
        if i % 2:
            side = side.cross(along).normalized()
        ring = [q + along * math.cos(a) * size + side * math.sin(a) * size * 0.62 for a in (2 * math.pi * j / 8 for j in range(8))]
        p.tube(ring, size * 0.24, "iron", sides=4, bend=0, closed=True)


def snail(p, at):
    """The figurehead from behind: neck, collar, and two stalks that end in lamps."""
    with p.at(at):
        p.tube([(0, -0.35, 0.05), (0, 0.10, -0.02), (0, 0.42, -0.14), (0, 0.60, -0.34)], lambda t: 0.205 - 0.055 * t, "enamel_cream", sides=12, bend=0.2, steps=6, smooth=80)
        blob(p, (0, 0.63, -0.40), 0.20, "enamel_cream", squash=(0.95, 0.82, 1.15), detail=2, rough=0.05, smooth=90)
        for y, r, tilt in ((0.02, 0.212, 5), (0.09, 0.205, 10)):
            p.lathe((0, y, -0.02), [(r - 0.012, -0.022), (r + 0.016, 0), (r - 0.012, 0.022)], "gilt", sides=16, turn=(-tilt, 0, 0), bevel=0)
        # The shell, coopered like a barrel and leaning to one side: the anchor lives in it.
        with p.at((-0.17, -0.10, 0.40), (0, -48, 12), 0.72):
            line, n = [], 44
            for i in range(n):
                t = i / (n - 1)
                a, q = math.radians(-70 + 360 * 2.4 * t), 0.36 * (1 - t) ** 0.9 + 0.012
                line.append((0.05 + 0.25 * t, 0.10 + math.sin(a) * q, math.cos(a) * q))
            p.tube(line, lambda t: 0.185 * (1 - t) ** 0.8 + 0.035, "wood", sides=10, bend=0, smooth=70, tint=(1.0, 0.92, 0.88))
            for i in range(2, n - 6, 4):
                a, b = Vector(line[i]), Vector(line[i + 1])
                rr = 0.185 * (1 - i / (n - 1)) ** 0.8 + 0.035 + 0.006
                way = (b - a).normalized()
                e = way.orthogonal().normalized()
                g = way.cross(e)
                p.tube([a + (e * math.cos(w) + g * math.sin(w)) * rr for w in (2 * math.pi * k / 10 for k in range(10))], 0.011, "brass", sides=4, bend=0, closed=True)
            p.ball((line[-1][0] + 0.03, line[-1][1], line[-1][2]), 0.055, "brass", detail=1)
        # Folds of the neck, cut with a gouge and gilded a long time ago.
        for k in range(5):
            y = 0.17 + k * 0.075
            z = -0.045 - 0.055 * k - 0.02 * k * k * 0.5
            p.tube([(math.cos(a) * (0.185 - 0.006 * k), y + 0.02 * math.sin(a) - 0.015, z + math.sin(a) * (0.185 - 0.006 * k)) for a in (math.radians(20 + 140 * j / 8) for j in range(9))], 0.009, "gilt", sides=5, bend=0)
        for side, tall in ((-1, 0.62), (1, 0.52)):
            p.tube([(side * 0.09, 0.72, -0.42), (side * 0.17, 0.98, -0.44), (side * 0.25, 0.72 + tall, -0.40)], lambda t: 0.042 - 0.020 * t, "enamel_cream", sides=8, bend=0.2, smooth=80)
            x, y, z = side * 0.25, 0.72 + tall, -0.40
            p.lathe((x, y, z), [(0, -0.02), (0.045, -0.01), (0.075, 0.03), (0.070, 0.045)], "brass", sides=10, bevel=0)
            p.ball((x, y + 0.085, z), 0.070, "glow", detail=2, tint=(1.0, 0.66, 0.30))
            for k in range(4):
                a = math.radians(45 + 90 * k)
                p.tube([(x + math.cos(a) * 0.072, y + 0.03, z + math.sin(a) * 0.072), (x + math.cos(a) * 0.084, y + 0.09, z + math.sin(a) * 0.084), (x, y + 0.175, z)], 0.005, "brass", sides=4, bend=0.05)


def prow_lantern():
    p = Part("Prow lantern", 52)
    a, b = Vector((0.52, 1.10, -2.55)), Vector((0.52, 2.02, -9.0))
    at = a.lerp(b, 0.60) + Vector((-0.30, 0.98, 0))
    lantern(p, at, 1.5, frame="copper")
    p.shade()
    moves("Prow lantern", tuple(at), "x and z, +-6 degrees in flight, 14 on a jolt")
    return p


# ---- Cheap building blocks for things far away -------------------------------------------------------

FAR = dict(bevel=0)


def shell(p, length, beam, deep, surface, stations=10, levels=4, tint=(1, 1, 1), smooth=50, **shape):
    """A plain closed hull: bow at +z, keel at y 0, flat deck."""
    rings = []
    for i in range(stations + 1):
        u = lerp(0.015, 0.985, i / stations)
        half = [hull_point(u, k / levels, length, beam, deep, **shape) for k in range(levels + 1)]
        rings.append([(q.x, q.y, q.z) for q in reversed(half)] + [(-q.x, q.y, q.z) for q in half[1:]])
    loft(p, rings, surface, tint=tint, smooth=smooth, grain=2)


def gunwale(p, length, beam, deep, surface, r=0.06, stations=10, v=1.0, tint=(1, 1, 1), sides=4, **shape):
    for side in (-1, 1):
        path = [hull_point(lerp(0.015, 0.985, i / stations), v, length, beam, deep, **shape) for i in range(stations + 1)]
        p.tube([(side * (q.x + r * 0.4), q.y, q.z) for q in path], r, surface, sides=sides, bend=0, tint=tint, smooth=30)


def pane(p, at, w, h, turn=(0, 0, 0), tint=WINDOWS, frame="wood_dark"):
    """A lit window: a glowing pane and a cross. Faces -z until turned."""
    with p.at(at, turn):
        p.box((0, 0, 0), (w * 1.22, h * 1.18, 0.05), frame, **FAR)
        p.box((0, 0, -0.02), (w, h, 0.05), "glow", tint=tint, **FAR)
        p.box((0, 0, -0.045), (w * 0.10, h, 0.02), frame, **FAR)


def gable(p, w, d, wall, rise, surface, over=0.18, tint=(1, 1, 1), thick=0.10):
    """A pitched roof on walls `wall` high; the ridge runs along z."""
    outline = [(-w / 2 - over, wall - over * rise / (w / 2)), (0, wall + rise), (w / 2 + over, wall - over * rise / (w / 2)),
               (w / 2 + over, wall - over * rise / (w / 2) + thick), (0, wall + rise + thick * 1.3), (-w / 2 - over, wall - over * rise / (w / 2) + thick)]
    p.slab(outline, d + 2 * over, surface, at=(0, 0, -d / 2 - over), tint=tint, grain=2, **FAR)


def house(p, at, w, h, d, yaw=0, wall="enamel_cream", roof="enamel_red", rise=None, windows=((-0.25, 0.55), (0.25, 0.55)), tint=(1, 1, 1), rooftint=(1, 1, 1), legs=0, lean=0, chimney=True, lit=None):
    """A house on a ledge, facing -z before it is turned. A little wider at the top than the bottom."""
    rise = rise or w * 0.55
    with p.at(at, (0, yaw, lean)):
        b = bmesh.new()
        low = [b.verts.new((sx * w * 0.46, 0, sz * d * 0.48)) for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        top = [b.verts.new((sx * w * 0.5, h, sz * d * 0.5)) for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        ridge = [b.verts.new((0, h + rise, -d * 0.5)), b.verts.new((0, h + rise, d * 0.5))]
        for i in range(4):
            b.faces.new((low[i], low[(i + 1) % 4], top[(i + 1) % 4], top[i]))
        b.faces.new((top[0], top[1], ridge[0]))
        b.faces.new((top[2], top[3], ridge[1]))
        b.faces.new((top[1], top[2], ridge[1], ridge[0]))
        b.faces.new((top[3], top[0], ridge[0], ridge[1]))
        b.faces.new(low)
        bmesh.ops.recalc_face_normals(b, faces=b.faces)
        p.add(b, wall, bevel=0, tint=tint, smooth=20)
        gable(p, w, d, h, rise, roof, over=w * 0.09, tint=rooftint, thick=w * 0.05)
        for i, (x, y) in enumerate(windows):
            on = lit is None or lit[i]
            pane(p, (x * w, y * h, -d * 0.495), w * 0.15, h * 0.24, tint=WINDOWS if on else (0.02, 0.03, 0.05))
        if chimney:
            p.box((w * 0.24, h + rise * 0.85, d * 0.15), (w * 0.13, rise * 0.9, w * 0.13), "stone", **FAR)
        for k in range(legs):
            for sx in (-1, 1):
                p.rod((sx * w * 0.38, -1.1, lerp(-0.42, 0.3, k / max(1, legs - 1)) * d), w * 0.035, 2.4, "wood_dark", sides=5, turn=(8, 0, 0), tint=GREY, **FAR)


def rock(p, at, rings, surface="stone", sides=14, seed=1, rough=0.22, turn=(0, 0, 0), tint=(1, 1, 1), smooth=22):
    """A crag: (height, radius, radius z, shift x, shift z) rings with a broken outline."""
    out = []
    for j, (y, rx, rz, sx, sz) in enumerate(rings):
        ring = []
        for k in range(sides):
            a = 2 * math.pi * (k + 0.5 * (j % 2) * 0.6) / sides
            n = mnoise.noise(Vector((math.cos(a) * 1.7 + seed, y * 0.35, math.sin(a) * 1.7)))
            q = 1 + rough * 2 * n
            dy = 0 if j in (0, len(rings) - 1) else rough * 1.6 * mnoise.noise(Vector((math.cos(a) * 2.6, y, math.sin(a) * 2.6 + seed)))
            ring.append((sx + math.cos(a) * rx * q, y + dy, sz + math.sin(a) * rz * q))
        out.append(ring)
    with p.at(at, turn):
        loft(p, out, surface, smooth=smooth, tint=tint, grain=0)


def repaint(p, start, fn):
    """Colour the faces added since `start` by where they are."""
    for face in list(p.bm.faces)[start:]:
        for loop in face.loops:
            c = loop[p.colour]
            t = fn(loop.vert.co)
            loop[p.colour] = (c[0] * t[0], c[1] * t[1], c[2] * t[2], c[3])


# ---- The cloud-sea ----------------------------------------------------------------------------------


BILLOWS = 13                    # heads of cloud in one turn about the pier


def _billow(x, z):
    """How far up its own head of cloud a point is, 0 in the crease to 1 on the crown, and how big that head is.
    Heads grow with distance, so they look the same size, and cost the same, near and far."""
    d = max(1.5, math.hypot(x, z - 10))
    u, v = (math.atan2(x, z - 10) / (2 * math.pi) % 1.0) * BILLOWS, math.log(d) * BILLOWS / (2 * math.pi)
    best = 9.0
    for i in range(int(u) - 1, int(u) + 3):
        for j in range(int(v) - 1, int(v) + 3):
            r = random.Random((i % BILLOWS) * 101 + j * 7)
            du, dv = i + r.uniform(0.1, 0.9) - u, j + r.uniform(0.1, 0.9) - v
            best = min(best, (du * du + dv * dv) * r.uniform(0.75, 1.5))
    dome = max(0.0, 1 - best * 1.75) ** 0.55
    return dome, 2 * math.pi * d / BILLOWS


def sea_height(x, z):
    dome, size = _billow(x, z)
    d = math.hypot(x, z - 10)
    lump = mnoise.noise(Vector((x * 0.9, z * 0.9, 1.7))) * 0.10
    return SEA + min(1.1, d * 0.032) + (dome - 0.90) * min(3.4, size * 0.40) + lump * min(1.0, d / 8)


def cloud_sea():
    """The floor of the harbour: heads of slow cloud, finest near the pier. It may drift but not turn."""
    p = Part("Cloud sea", 61)
    b = bmesh.new()
    around, out = 66, 34
    rows = []
    for j in range(out + 1):
        d = 1.8 * (100 / 1.8) ** (j / out)
        row = []
        for i in range(around):
            a = 2 * math.pi * (i + 0.5 * (j % 2)) / around
            x, z = math.sin(a) * d, 10 + math.cos(a) * d
            row.append(b.verts.new((x, sea_height(x, z) - (2.5 if j == out else 0), z)))
        rows.append(row)
    b.faces.new(rows[0])
    for j in range(out):
        for i in range(around):
            k = (i + 1) % around
            if j % 2 == 0:
                b.faces.new((rows[j][i], rows[j + 1][i], rows[j][k]))
                b.faces.new((rows[j][k], rows[j + 1][i], rows[j + 1][k]))
            else:
                b.faces.new((rows[j][i], rows[j + 1][i], rows[j + 1][k]))
                b.faces.new((rows[j][i], rows[j + 1][k], rows[j][k]))
    p.add(b, "cloud", bevel=0, smooth=180)
    p.bm.normal_update()
    if sum(f.normal.y for f in p.bm.faces) < 0:
        bmesh.ops.reverse_faces(p.bm, faces=p.bm.faces)
    tones = [Vector(c) for c in ((0.020, 0.11, 0.17), (0.035, 0.17, 0.27), (0.085, 0.24, 0.40), (0.24, 0.33, 0.56), (0.70, 0.56, 0.74))]

    def tone(q):
        dome, _ = _billow(q.x, q.z)
        t = max(0.0, min(0.999, dome * 1.02 + 0.10 * mnoise.noise(q * 0.7))) ** 2.2 * 4
        # Far off it settles into the colour of the painted sea it joins.
        d = math.hypot(q.x, q.z - 10)
        c = tones[int(t)].lerp(tones[int(t) + 1], t - int(t))
        return c.lerp(Vector((0.10, 0.24, 0.40)), max(0.0, min(0.7, (d - 45) / 45)))
    repaint(p, 0, tone)
    return p


def streams():
    """Currents of light in the cloud. Ships follow them out; all of them lead ahead (-z)."""
    p = Part("Light streams", 62)
    ways = [
        [(-9, 58), (-12, 40), (-7.5, 26), (-5.2, 14), (-6.5, 2), (-3.0, -12), (1.5, -28), (0.0, -52), (0.5, -84)],
        [(22, 48), (17, 32), (10.0, 22), (9.0, 10), (9.4, -2), (5.0, -16), (2.0, -30), (1.0, -54), (0.8, -84)],
        [(-44, 20), (-30, 10), (-20, 2), (-12, -8), (-5, -20), (0.5, -36), (0.6, -60)],
        [(46, 6), (30, 1), (17, -8), (8, -20), (2.5, -36), (0.9, -62)],
    ]
    for w, way in enumerate(ways):
        path = kit.rounded([Vector((x, 0, z)) for x, z in way], 14, 7)
        fine = []
        for q0, q1 in zip(path, path[1:]):
            n = max(1, round((q1 - q0).length / 3.4))
            fine += [q0.lerp(q1, k / n) for k in range(n)]
        for strand in range(3 if w < 2 else 2):
            line, phase = [], strand * 1.9 + w
            for i, q in enumerate(fine):
                ahead = (fine[min(len(fine) - 1, i + 1)] - fine[max(0, i - 1)]).normalized()
                off = (strand - 1.0) * 0.36 + 0.50 * math.sin(i * 0.42 + phase) + 0.2 * math.sin(i * 1.03 + phase * 2)
                line.append(Vector((q.x - ahead.z * off, SEA + 0.75 + 0.16 * math.sin(i * 0.55 + phase * 1.7) + 0.10 * strand, q.z + ahead.x * off)))
            size = (0.016, 0.034, 0.011, 0.022)[strand]
            n = len(line)
            thick = [size * (1 + min(3.5, math.hypot(q.x, q.z - 9) / 14)) * min(1, (k + 0.2) / 5, (n - k - 0.8) / 5) * (0.7 + 0.3 * math.sin(k * 0.9 + phase)) for k, q in enumerate(line)]
            p.tube(line, lambda t: thick[min(n - 1, int(round(t * (n - 1))))], "glow", sides=3, bend=0, smooth=180, tint=[c * (1.0, 1.7, 0.8, 1.2)[strand] for c in STREAM])
            # Motes carried along in it.
            r = random.Random(w * 9 + strand)
            for k in range(2, n - 2, 3):
                q = line[k] + Vector((r.uniform(-0.3, 0.3), r.uniform(-0.05, 0.35), r.uniform(-0.3, 0.3)))
                b = bmesh.new()
                bmesh.ops.create_cone(b, cap_ends=False, segments=3, radius1=thick[k] * 0.8, radius2=0, depth=thick[k] * 1.6)
                p.add(b, "glow", bevel=0, m=Matrix.Translation(q), tint=[c * 3 for c in STREAM])
    return p


# ---- The other boats ----------------------------------------------------------------------------------


def rowing_boat():
    """Tied to the quay, and rowed today: wet blades, a cushion, a lunch tin, a lamp for going home."""
    p = Part("Rowing boat", 63)
    at, yaw = (6.1, SEA + 0.16, 11.3), 160
    shape = dict(sheer=0.26, rocker=0.30, stern=0.66, bow=2.5, full=0.62)
    L_, B, D = 3.5, 1.30, 0.56
    with p.at(at, (0, yaw, 1.5)):
        clinker(p, L_, B, D, ["enamel_blue"] * 4 + ["enamel_cream"], strakes=5, stations=9, thick=0.016, **shape)
        for i in range(1, 9):
            u = i / 9
            pts = [hull_point(u, 1 - k / 4, L_, B, D, **shape) for k in range(5)]
            path = [(q.x - 0.012, q.y + 0.01, q.z) for q in pts[:-1]] + [(0, pts[-1].y + 0.02, pts[-1].z)] + [(-q.x + 0.012, q.y + 0.01, q.z) for q in reversed(pts[:-1])]
            p.tube(path, 0.013, "wood_dark", sides=3, bend=0, smooth=30, tint=(1.3, 1.2, 1.1))
        gunwale(p, L_, B, D, "wood_dark", 0.028, 9, sides=5, tint=(1.3, 1.2, 1.1), **shape)
        end = [hull_point(0, k / 5, L_, B, D, **shape) for k in range(6)]
        p.slab([(q.x, q.y) for q in end] + [(-q.x, q.y) for q in reversed(end[1:])], 0.035, "wood", at=(0, 0, -L_ / 2 - 0.02), bevel=0.005, grain=0)
        for u, w in ((0.20, 0.24), (0.47, 0.20), (0.74, 0.20)):
            q = hull_point(u, 0.74, L_, B, D, **shape)
            p.box((0, q.y, q.z), (2 * q.x - 0.02, 0.030, w), "wood", grain=0, bevel=0.006)
        p.box((0, 0.10, -0.1), (0.46, 0.025, 2.0), "wood_pale", grain=2, bevel=0.005, tint=GREY)
        # A cushion where the rower sits, and the blanket they left.
        blob(p, (0.0, 0.40, -0.10), 0.19, "velvet", squash=(1, 0.28, 0.75), detail=2, rough=0.10, seed=3)
        sheet(p, lambda u, v: (-0.34 + 0.68 * u, 0.405 + 0.012 * math.sin(u * 9 + v * 4) - (0.16 * max(0, v - 0.6) / 0.4 if v > 0.6 else 0) + (0.0 if v > 0.1 else -0.06), -1.20 + 0.34 * v), 6, 6, "wool", 0.018, tint=(1.4, 0.8, 0.6))
        # Oars, one laid in and one still in its lock.
        for side in (-1, 1):
            a, b = ((0.30, 0.50, -1.1), (0.16, 0.56, 1.15)) if side > 0 else ((0.10, 0.62, -0.30), (-1.75, 0.10, 0.35))
            p.tube([a, b], 0.017, "wood_pale", sides=6, bend=0)
            d = (Vector(b) - Vector(a)).normalized()
            q = Vector(b)
            p.tube([q - d * 0.02, q + d * 0.12, q + d * 0.42, q + d * 0.48], lambda t: (0.02, 0.062, 0.066, 0.045)[min(3, int(t * 3.99))], "enamel_red", sides=5, bend=0, smooth=30)
            p.tube([(side * 0.655, 0.56, 0.05), (side * 0.655, 0.64, 0.05)], 0.012, "brass", sides=5, bend=0)
        # Lunch tin, flask, and a bow lamp on a stick.
        p.box((0.17, 0.44, 0.83), (0.20, 0.09, 0.13), "enamel_green", turn=(0, 14, 0), bevel=0.012)
        p.tube([(0.13, 0.485, 0.83), (0.13, 0.52, 0.83), (0.21, 0.52, 0.82), (0.21, 0.485, 0.82)], 0.005, "steel", sides=4, bend=0.02)
        p.lathe((-0.10, 0.415, 0.84), [(0, 0), (0.036, 0), (0.036, 0.14), (0.026, 0.16), (0.028, 0.20), (0, 0.205)], "steel", sides=9, bevel=0)
        p.tube([(0, 0.25, 1.48), (0, 1.22, 1.52), (0, 1.32, 1.66), (0, 1.28, 1.74)], 0.013, "iron", sides=5, bend=0.1)
        lantern(p, (0, 1.28, 1.74), 0.85, cheap=True)
        coil(p, (0, 0.13, 1.05), 0.10, 2.5, 0.012)
        p.box((-0.30, 0.13, -0.85), (0.18, 0.012, 0.14), "copper", bevel=0, turn=(0, 0, -20))
    p.shade()
    moves("Rowing boat", at, "bob y +-0.06 m in 5 s; roll z +-3 degrees in 4 s")
    return p


def mooring_line():
    """Rowing boat to quay, and a rope ladder to climb down to it."""
    p = Part("Boat ladder", 64)
    rope(p, (2.78, 0.75, 11.95), (5.55, SEA + 0.80, 12.92), 0.45, 0.013, n=10)
    for z in (10.62, 10.96):
        p.tube([(2.60, 0.08, z), (2.80, 0.02, z), (2.86, -0.5, z), (2.88, SEA + 0.25, z)], 0.013, "canvas", sides=5, bend=0.06, tint=ROPE)
    for k in range(8):
        y = -0.16 - k * 0.29
        p.box((2.86, y, 10.79), (0.07, 0.028, 0.44), "wood", grain=2, bevel=0.007, turn=(p.random.uniform(-3, 3), 0, 0), tint=GREY)
    return p


def tug():
    """Short, fat, in love with its own funnel."""
    p = Part("Tug", 65)
    at, yaw = (-8.4, SEA - 0.55, 14.6), 142
    shape = dict(sheer=0.75, rocker=0.35, stern=0.80, bow=2.8, full=0.5)
    L_, B, D = 6.6, 3.0, 1.7
    with p.at(at, (0, yaw, -2)):
        shell(p, L_, B, D, "enamel_red", 9, 4, **shape)
        gunwale(p, L_, B, D, "wood_dark", 0.11, 9, tint=(1.2, 1.1, 1.0), **shape)
        gunwale(p, L_, B * 1.02, D, "enamel_cream", 0.05, 9, v=0.84, **shape)
        for side in (-1, 1):
            for u in (0.2, 0.42, 0.64, 0.82):
                q = hull_point(u, 0.9, L_, B, D, **shape)
                p.lathe((side * (q.x + 0.10), q.y - 0.18, q.z), [(0.13, -0.07), (0.27, -0.07), (0.27, 0.07), (0.13, 0.07), (0.13, -0.07)], "rubber", sides=8, turn=(0, 0, 90), bevel=0)
        for z, w, h, d, surface in ((0.35, 1.7, 0.95, 2.5, "enamel_cream"), (0.95, 1.35, 0.95, 1.2, "wood")):
            y = D + (0.05 if d > 2 else 0.98)
            p.box((0, y + h / 2, z), (w, h, d), surface, grain=0, **FAR)
            p.box((0, y + h + 0.04, z), (w + 0.28, 0.09, d + 0.28), "enamel_green", **FAR)
        for x in (-0.42, 0, 0.42):
            pane(p, (x, D + 1.52, 1.57), 0.27, 0.42, (0, 180, 0))
        for side in (-1, 1):
            pane(p, (side * 0.69, D + 1.52, 0.95), 0.42, 0.42, (0, -90 * side, 0))
            pane(p, (side * 0.87, D + 0.55, 0.0), 0.26, 0.28, (0, -90 * side, 0), frame="brass")
            pane(p, (side * 0.87, D + 0.55, 0.8), 0.26, 0.28, (0, -90 * side, 0), frame="brass", tint=(0.03, 0.05, 0.07))
        p.tube([(0, D + 0.9, -0.35), (0, D + 3.1, -0.62)], lambda t: 0.30 + 0.05 * t, "enamel_cream", sides=10, bend=0)
        p.tube([(0, D + 2.35, -0.53), (0, D + 2.75, -0.58)], 0.355, "enamel_red", sides=10, bend=0)
        p.lathe((0, D + 3.12, -0.62), [(0.36, -0.05), (0.42, 0.0), (0.40, 0.10), (0.30, 0.10), (0.28, -0.1)], "iron", sides=10, bevel=0)
        p.tube([(0, D + 2.0, 1.2), (0, D + 4.0, 1.1)], 0.045, "wood_dark", sides=5, bend=0)
        p.box((0, D + 3.1, 1.15), (1.3, 0.05, 0.05), "wood_dark", **FAR)
        for x, tint in ((-0.6, (0.9, 0.12, 0.05)), (0.6, (0.08, 0.6, 0.25)), (0, LAMPLIGHT)):
            p.ball((x, D + 3.0 + (1.0 if x == 0 else 0), 1.15), 0.10, "glow", detail=1, tint=tint)
        rope(p, (0, D + 3.9, 1.1), (0, D + 0.75, 3.1), 0.1, 0.02, n=4, sides=3)
        p.rod((0, D + 0.25, -2.2), 0.14, 0.5, "iron", sides=7, **FAR)
        blob(p, (0.05, D + 0.40, 2.35), 0.34, "canvas", detail=1, rough=0.12, squash=(1, 0.7, 1), tint=TAR)
    moves("Tug", (at[0], SEA, at[2]), "bob y +-0.10 m in 7 s; roll z +-2 degrees in 6 s")
    return p


def puff():
    """The tug's smoke, one plume in lumps, rooted in the funnel's mouth."""
    p = Part("Tug smoke", 66)
    for i in range(8):
        t = i / 7
        x, y, z = 1.5 * t ** 1.6, 0.05 + 2.5 * t, -0.5 * t
        start = len(p.bm.faces)
        for k in range(2):
            blob(p, (x + (k - 0.5) * 0.30 * t, y + 0.12 * k, z + 0.12 * (k - 0.5)), (0.17 + 0.34 * t * (1.25 - t * 0.55)) * (1 - 0.25 * k), "cloud", squash=(1.05, 0.9, 1), detail=1, rough=0.14, seed=i * 2 + k, smooth=180)
        shade = lerp(0.42, 1.1, t)
        repaint(p, start, lambda v: (shade, shade * 0.86, shade * 0.96))
    with_yaw = turned((0, 142, 0)) @ Vector((0, 0, -0.62))
    moves("Tug smoke", (-8.4 + with_yaw.x, SEA - 0.55 + 4.9, 14.6 + with_yaw.z), "drift up 0.2 m in 6 s and ease back; scale 0.95 to 1.05")
    for v in p.bm.verts:
        v.co += Vector(PIVOTS["Tug smoke"])
    return p


def sloop():
    """Long and thin with two battened sails, for the bay window."""
    p = Part("Junk", 67)
    at, yaw = (16.0, SEA - 0.35, 5.0), 14
    shape = dict(sheer=1.1, rocker=0.5, stern=0.72, bow=2.2, full=0.6)
    L_, B, D = 9.5, 2.5, 1.5
    with p.at(at, (0, yaw, 2)):
        shell(p, L_, B, D, "wood", 10, 4, tint=(0.8, 0.75, 0.75), **shape)
        gunwale(p, L_, B, D, "enamel_green", 0.09, 10, **shape)
        gunwale(p, L_, B * 1.01, D, "gilt", 0.035, 10, v=0.86, sides=3, **shape)
        # A stern castle with lit windows, bent like a slipper.
        p.slab([(-4.6, D + 0.55), (-2.2, D + 0.05), (-2.1, D + 1.25), (-4.75, D + 1.9)], 1.7, "enamel_blue", at=(0.85, 0, 0), turn=(0, -90, 0), grain=0, **FAR)
        p.slab([(-4.95, D + 1.86), (-1.95, D + 1.16), (-1.95, D + 1.28), (-4.95, D + 2.02)], 2.1, "enamel_red", at=(1.05, 0, 0), turn=(0, -90, 0), **FAR)
        for side in (-1, 1):
            for z, y in ((-3.95, 1.22), (-3.25, 1.02), (-2.6, 0.82)):
                pane(p, (side * 0.87, D + y, z), 0.30, 0.42, (0, -90 * side, 0), frame="gilt")
        for x in (-0.4, 0.4):
            pane(p, (x, D + 1.22, -4.72), 0.32, 0.5, (0, 0, 0), frame="gilt")
        for z, tall, wide, lean in ((1.9, 6.0, 2.3, 4), (-1.2, 7.6, 3.1, 1)):
            p.tube([(0, D - 0.1, z), (0, D + tall, z - 0.1 * lean)], 0.075, "wood_dark", sides=6, bend=0)
            rows = 5
            for k in range(rows):
                t0, t1 = k / rows, (k + 1) / rows
                y0, y1 = D + 0.9 + t0 * (tall - 1.1), D + 0.9 + t1 * (tall - 1.1)
                w0, w1 = wide * (1 - 0.35 * t0 ** 2), wide * (1 - 0.35 * t1 ** 2)

                def cloth(u, v):
                    w = lerp(w0, w1, v)
                    y = lerp(y0, y1, v) + (0.45 + 0.25 * lerp(t0, t1, v)) * (1 - u) * 0.9
                    return (0.16 + 0.34 * math.sin(math.pi * u) * (0.6 + 0.4 * math.sin(math.pi * v)), y, z + 0.28 * wide - u * w)
                tint = ((2.1, 0.62, 0.22), (2.2, 1.45, 0.72), (1.9, 0.50, 0.22), (2.1, 0.95, 0.36), (2.2, 1.45, 0.72))[(k + 2 * (z > 0)) % 5]
                if k == 2 and z < 0:
                    tint = (0.70, 0.62, 1.35)
                sheet(p, cloth, 3, 2, "canvas", 0.02, tint=tint)
                a, b = cloth(0, 0), cloth(1, 0)
                p.tube([a, cloth(0.5, 0), b], 0.035, "wood_pale", sides=4, bend=0)
        p.tube([(0, D + 1.0, 4.3), (0, D + 1.7, 5.9)], 0.05, "wood_dark", sides=5, bend=0)
        lantern(p, (0, D + 1.65, 5.75), 1.8, cheap=True)
        p.tube([(0, D + 1.9, -4.7), (0, D + 2.9, -5.0)], 0.03, "iron", sides=4, bend=0)
        lantern(p, (0, D + 2.95, -5.05), 2.0, cheap=True)
    moves("Junk", (at[0], SEA, at[2]), "bob y +-0.12 m in 8 s; roll z +-2.5 degrees in 7 s")
    return p


def balloon():
    """A boat that gave up on the sea. It hangs from a quilted balloon with a warm belly."""
    p = Part("Balloon boat", 68)
    at = (-15.5, 3.4, 23.0)
    with p.at(at, (0, 35, 0)):
        gores, rows = 12, 7
        for g in range(gores):
            rings = []
            for j in range(rows + 1):
                t = j / rows
                y = 3.1 + 5.6 * t
                rr = 3.0 * math.sin(math.pi * (0.06 + 0.94 * t) ** 0.80) ** 0.75 if 0 < j < rows else (0.75 if j == 0 else 0.05)
                pts = []
                for i in range(3):
                    a = 2 * math.pi * (g + i / 2) / gores
                    q = rr * (1.0 if i != 1 else 1.055)
                    pts.append((math.cos(a) * q * 1.12, y, math.sin(a) * q * 1.12))
                rings.append(pts)
            tint = ((1.7, 0.45, 0.32), (1.8, 1.35, 0.85), (0.45, 0.75, 0.85))[(g * 2 + g // 5) % 3]
            b = bmesh.new()
            vs = [[b.verts.new(q) for q in ring] for ring in rings]
            for lo, hi in zip(vs, vs[1:]):
                for i in range(2):
                    b.faces.new((lo[i + 1], lo[i], hi[i], hi[i + 1]))
            p.add(b, "canvas", bevel=0, smooth=80, tint=tint, grain=1)
        p.lathe((0, 3.05, 0), [(0.82, 0.12), (0.88, 0.0), (0.70, 0.0), (0.66, 0.14)], "brass", sides=12, bevel=0)
        p.ball((0, 2.95, 0), 0.34, "glow", detail=1, squash=(1, 1.5, 1), tint=(1.0, 0.42, 0.10))
        shape = dict(sheer=0.45, rocker=0.4, stern=0.6, bow=2.4, full=0.6)
        shell(p, 4.6, 1.7, 0.95, "wood", 8, 3, **shape)
        gunwale(p, 4.6, 1.7, 0.95, "enamel_cream", 0.06, 8, **shape)
        for sx, sz in ((-1, -1), (1, -1), (-1, 1), (1, 1), (-1, 0), (1, 0)):
            p.tube([(sx * (0.80 if sz == 0 else 0.55), 1.0 + 0.2 * abs(sz), sz * 1.7), (sx * 0.72, 3.1, sz * 0.5)], 0.022, "canvas", sides=3, bend=0, tint=ROPE)
        house(p, (0, 0.92, -0.95), 1.15, 0.75, 1.2, 0, wall="enamel_blue", roof="copper", windows=((-0.22, 0.5), (0.22, 0.5)), chimney=False)
        for side in (-1, 1):
            pane(p, (side * 0.58, 1.32, -0.95), 0.26, 0.26, (0, -90 * side, 0))
        for k in range(5):
            p.ball((-0.9 + (k % 2) * 1.8, 0.35, -1.1 + k * 0.55), 0.20, "canvas", detail=1, squash=(0.9, 1.25, 0.9), tint=(1.1, 0.95, 0.7))
        p.tube([(0, 1.1, 2.2), (0, -3.0, 2.4), (0.5, -6.0, 2.6)], 0.025, "canvas", sides=3, bend=1, tint=ROPE)
    moves("Balloon boat", at, "bob y +-0.35 m in 11 s; turn y +-6 degrees in 17 s")
    return p


def gantry():
    """A crane made of a ship's mast and stubbornness, over the far wharf."""
    p = Part("Gantry", 69)
    at, yaw = (17.0, SEA, 24.0), -128
    with p.at(at, (0, yaw, 0)):
        for sx in (-1, 1):
            for sz in (-1, 1):
                p.tube([(sx * 2.0, -1.5, sz * 1.6), (sx * 0.7, 7.5, sz * 0.6)], 0.17, "wood_dark", sides=5, bend=0, tint=GREY)
            p.tube([(sx * 1.72, 0.5, -1.36), (sx * 1.1, 4.6, 0.93)], 0.08, "wood_dark", sides=4, bend=0, tint=GREY)
            p.tube([(sx * 1.72, 0.5, 1.36), (sx * 1.1, 4.6, -0.93)], 0.08, "wood_dark", sides=4, bend=0, tint=GREY)
        for y, w in ((2.4, 1.42), (5.0, 1.06)):
            for s in (-1, 1):
                p.box((0, y, s * w * 0.82), (2 * w, 0.14, 0.12), "wood", grain=0, tint=GREY, **FAR)
                p.box((s * w, y, 0), (0.12, 0.14, 1.64 * w), "wood", grain=2, tint=GREY, **FAR)
        p.rod((0, 7.7, 0), 1.1, 0.35, "iron", sides=10, **FAR)
        house(p, (0, 7.9, -0.9), 1.7, 1.5, 2.0, 180, wall="enamel_green", roof="rust", windows=((-0.22, 0.55), (0.22, 0.55)), chimney=True)
        for side in (-1, 1):
            pane(p, (side * 0.83, 8.75, -0.9), 0.5, 0.45, (0, -90 * side, 0))
        # Jib with its stays, and a counterweight that used to be an anchor stone.
        for s in (-1, 1):
            p.tube([(s * 0.42, 8.2, 0.4), (s * 0.08, 12.4, 8.4)], 0.10, "wood", sides=4, bend=0, tint=GREY)
        for k in range(6):
            t = (k + 0.5) / 6
            p.box((0, lerp(8.2, 12.4, t), lerp(0.4, 8.4, t)), (0.86 * (1 - t * 0.8), 0.09, 0.09), "wood_dark", **FAR)
        p.tube([(0, 8.0, -1.8), (0, 12.8, -2.4)], 0.09, "wood_dark", sides=4, bend=0)
        rope(p, (0, 12.7, -2.4), (0, 12.4, 8.3), 0.3, 0.035, n=5, sides=3, tint=TAR)
        rope(p, (0, 12.7, -2.4), (0, 8.6, -4.2), 0.0, 0.035, n=1, sides=3, tint=TAR)
        blob(p, (0, 7.7, -4.2), 0.95, "stone", squash=(0.9, 1.1, 0.8), detail=1, rough=0.12, smooth=20)
        p.lathe((0, 12.45, 8.45), [(0.10, -0.08), (0.34, -0.10), (0.26, 0), (0.34, 0.10), (0.10, 0.08)], "iron", sides=9, turn=(0, 0, 90), bevel=0)
        p.ball((0, 12.9, 8.5), 0.16, "glow", detail=1, tint=(0.9, 0.14, 0.05))
        # Its own bit of wharf.
        p.box((0, -0.1, 0.2), (6.5, 0.25, 6.0), "wood_dark", grain=0, tint=GREY, **FAR)
        for sx in (-1, 1):
            for sz in (-1, 1):
                p.rod((sx * 3.0, -1.4, 0.2 + sz * 2.7), 0.2, 3.0, "wood_dark", sides=6, tint=GREY, **FAR)
        for x, z, s in ((-2.5, 1.9, 0.9), (-2.4, 2.8, 0.7), (2.5, -1.8, 1.0)):
            p.box((x, s / 2 + 0.03, z), (s, s, s), "wood", turn=(0, x * 9, 0), **FAR)
    return p


def _gantry_point(x, y, z):
    q = kit.place((17.0, SEA, 24.0), (0, -128, 0)) @ Vector((x, y, z))
    return (q.x, q.y, q.z)


def hook():
    p = Part("Gantry hook", 70)
    x, y, z = _gantry_point(0, 12.25, 8.78)
    p.tube([(x, y, z), (x, y - 5.4, z)], 0.03, "iron", sides=4, bend=0)
    p.rod((x, y - 5.5, z), 0.16, 0.34, "iron", sides=7, **FAR)
    for k in range(4):
        a = math.radians(45 + 90 * k)
        p.tube([(x, y - 5.6, z), (x + math.cos(a) * 0.75, y - 6.7, z + math.sin(a) * 0.75), (x + math.cos(a) * 0.55, y - 7.6, z + math.sin(a) * 0.55)], 0.025, "canvas", sides=3, bend=0, tint=ROPE)
    p.box((x - 0.25, y - 7.05, z), (0.72, 0.68, 0.8), "wood", turn=(0, 12, 0), **FAR)
    p.box((x + 0.42, y - 7.15, z + 0.1), (0.5, 0.5, 0.6), "wood_pale", turn=(0, -20, 0), **FAR)
    barrel(p, (x + 0.1, y - 6.72, z - 0.1), 0.26, 0.6, (0, 0, 78), staves=7, lid=False)
    p.box((x, y - 7.44, z), (1.5, 0.08, 1.2), "wood_dark", **FAR)
    moves("Gantry hook", (x, y, z), "x and z, +-2.5 degrees in 9 s")
    return p


# ---- The town ---------------------------------------------------------------------------------------------

TOWN = (-1.5, SEA - 1.0, 45.0)


def town_rock():
    """The rock the town holds on to: shelves for houses, a stair up the front, and a hole right through it."""
    p = Part("Town rock", 71)
    with p.at(TOWN):
        rock(p, (0, 0, 0), [(-3, 9, 8, 0, 0), (0.5, 11.5, 9.0, 0, 0), (2.6, 11.0, 8.6, 0.2, 0.2), (3.0, 9.2, 7.4, 0.3, 1.0), (6.6, 8.2, 6.5, 0.8, 1.2), (7.0, 6.2, 5.2, 1.4, 2.0),
                            (11.0, 5.2, 4.6, 2.0, 2.2), (11.4, 3.9, 3.6, 2.6, 2.6), (14.6, 2.9, 2.8, 3.2, 2.8), (15.0, 2.2, 2.2, 3.4, 2.8)], sides=16, seed=4, rough=0.13, tint=(0.95, 0.85, 0.95))
        rock(p, (-13.5, 0, 6.0), [(-3, 4, 4, 0, 0), (1.5, 5.0, 4.4, 0, 0), (5.0, 3.6, 3.2, 0.4, 0), (5.4, 2.6, 2.4, 0.5, 0.2), (8.4, 1.5, 1.6, 1.0, 0.4), (8.8, 0.8, 0.9, 1.1, 0.4)], sides=10, seed=9, rough=0.16, tint=(0.95, 0.85, 0.95))
        rock(p, (15.5, 0, 8.0), [(-3, 3, 3, 0, 0), (1.0, 4.0, 3.6, 0, 0), (3.4, 2.7, 2.5, -0.3, 0), (3.8, 1.8, 1.7, -0.3, 0.2)], sides=9, seed=13, rough=0.16, tint=(0.95, 0.85, 0.95))
        # Grass where nobody built.
        for x, y, z, s in ((-6.6, 3.1, -5.0, 1.5), (6.9, 3.2, -4.6, 1.8), (-3.4, 7.1, -2.2, 1.3), (6.2, 7.0, -1.6, 1.2), (5.4, 11.4, 0.8, 0.9), (-12.6, 5.4, 4.8, 1.5), (14.6, 3.8, 6.8, 1.3)):
            blob(p, (x, y, z), s, "foliage", squash=(1.3, 0.28, 0.9), detail=1, rough=0.15, seed=int(x * 3), smooth=60, tint=MOSS)
        # Stairs: from the boardwalk to the first shelf, along it, and up again.
        for a, b, n in (((-0.2, 1.0, -11.2), (-2.6, 3.2, -8.2), 9), ((3.0, 3.2, -6.6), (5.2, 7.2, -4.4), 11), ((3.6, 7.2, -3.2), (1.0, 11.5, -1.0), 11)):
            a, b = Vector(a), Vector(b)
            yaw = math.degrees(math.atan2(b.x - a.x, b.z - a.z))
            for k in range(n):
                q = a.lerp(b, k / (n - 1))
                p.box(q, (1.3, 0.16, 0.42), "wood", turn=(0, yaw, 0), grain=0, tint=GREY, **FAR)
            side = (b - a).cross(Vector((0, 1, 0))).normalized() * 0.62
            for s in (-1, 1):
                p.tube([a + side * s + Vector((0, 0.75, 0)), b + side * s + Vector((0, 0.75, 0))], 0.05, "wood_dark", sides=3, bend=0)
    return p


def town_low():
    """The bottom street: an inn, a net loft, a chandler, all lit and all leaning."""
    p = Part("Town houses low", 72)
    with p.at(TOWN):
        house(p, (-5.4, 2.7, -7.0), 3.4, 2.6, 3.0, 8, "enamel_cream", "enamel_red", windows=((-0.28, 0.66), (0.28, 0.66), (0.0, 0.66), (-0.28, 0.26), (0.26, 0.26)), lit=(1, 1, 0, 1, 1), legs=2, lean=1.5)
        house(p, (-8.6, 2.5, -5.0), 2.2, 3.3, 2.4, 24, "enamel_blue", "wood_dark", windows=((0, 0.75), (-0.2, 0.35), (0.2, 0.35)), lit=(1, 0, 1), legs=2, lean=-2.5, rise=2.0)
        house(p, (1.4, 2.8, -6.9), 2.4, 2.1, 2.4, -4, "enamel_red", "copper", windows=((-0.22, 0.55), (0.22, 0.55)), lit=(1, 1), lean=-1.0)
        house(p, (7.6, 2.8, -5.9), 3.0, 2.3, 2.6, -18, "wood", "enamel_green", windows=((-0.26, 0.58), (0.05, 0.58), (0.30, 0.58)), lit=(1, 0, 1), legs=2, lean=1.0)
        house(p, (10.2, 2.4, -3.0), 1.9, 2.8, 2.0, -40, "enamel_cream", "wood_dark", windows=((0, 0.70), (0, 0.30)), legs=2, lean=2.5, rise=1.6)
        # An awning, a hanging sign with a kettle on it, and lamps along the street.
        p.box((-5.4, 4.2, -9.0), (3.3, 0.10, 1.2), "canvas", turn=(-16, 8, 0), tint=(1.7, 0.6, 0.35), **FAR)
        p.tube([(-3.4, 5.0, -8.2), (-3.4, 5.0, -9.4)], 0.05, "iron", sides=3, bend=0)
        p.lathe((-3.4, 4.35, -9.2), [(0, 0), (0.26, 0.02), (0.30, 0.18), (0.16, 0.40), (0, 0.44)], "copper", sides=7, bevel=0)
        for x, z in ((-7.6, -7.6), (-2.6, -8.2), (0.4, -8.6), (4.2, -8.0), (9.2, -6.2)):
            p.tube([(x, 2.6, z), (x, 4.6, z)], 0.05, "iron", sides=3, bend=0)
            p.ball((x, 4.75, z), 0.17, "glow", detail=1, tint=LAMPLIGHT)
    return p


def town_high():
    """The upper shelves: smaller, older, and a clock that only ever says nearly."""
    p = Part("Town houses high", 73)
    with p.at(TOWN):
        house(p, (-4.4, 6.7, -3.3), 2.5, 2.2, 2.3, 14, "enamel_green", "enamel_red", windows=((-0.22, 0.55), (0.22, 0.55)), lit=(0, 1), legs=2, lean=-1.5)
        house(p, (-1.4, 6.8, -3.8), 2.0, 3.0, 2.0, 2, "enamel_cream", "wood_dark", windows=((0, 0.72), (-0.2, 0.32), (0.22, 0.32)), lit=(1, 1, 0), lean=1.5, rise=1.7)
        house(p, (5.8, 6.9, -2.2), 2.2, 2.0, 2.0, -22, "enamel_blue", "copper", windows=((-0.2, 0.55), (0.2, 0.55)), lit=(1, 1), legs=2, lean=2)
        house(p, (-0.4, 11.0, 0.2), 1.7, 1.7, 1.7, 12, "wood", "enamel_green", windows=((0, 0.6),), legs=2, lean=-2)
        house(p, (-12.7, 5.1, 3.6), 1.9, 1.7, 1.8, 24, "enamel_red", "wood_dark", windows=((-0.2, 0.55), (0.22, 0.55)), lit=(1, 0), legs=2)
        # Clock tower, on the shelf's corner.
        with p.at((2.2, 7.0, -3.4), (0, -6, -1.5)):
            p.box((0, 2.2, 0), (1.5, 4.4, 1.5), "stone", tint=(1.1, 1.0, 1.0), **FAR)
            p.box((0, 4.45, 0), (1.9, 0.18, 1.9), "wood_dark", **FAR)
            p.box((0, 5.25, 0), (1.45, 1.5, 1.45), "enamel_cream", **FAR)
            p.rod((0, 5.25, -0.74), 0.58, 0.06, "glow", axis="z", sides=14, tint=(0.75, 0.52, 0.26), **FAR)
            p.lathe((0, 5.25, -0.76), [(0.56, 0), (0.70, 0.02), (0.70, 0.08), (0.56, 0.08)], "brass", sides=14, turn=(-90, 0, 0), bevel=0)
            for a, long in ((35, 0.46), (-62, 0.32)):
                p.box((math.sin(math.radians(a)) * long / 2, 5.25 + math.cos(math.radians(a)) * long / 2, -0.80), (0.07, long, 0.03), "iron", turn=(0, 0, -a), **FAR)
            p.lathe((0, 6.0, 0), [(1.25, 0.0), (0.7, 0.55), (0.22, 1.7), (0, 2.5)], "copper", sides=8, bevel=0, turn=(0, 22.5, 0), smooth=20)
            p.ball((0, 8.55, 0), 0.13, "gilt", detail=1)
        for x, y, z in ((-2.9, 6.9, -5.4), (4.2, 7.0, -4.8), (1.4, 11.2, -1.6)):
            p.tube([(x, y, z), (x, y + 1.7, z)], 0.045, "iron", sides=3, bend=0)
            p.ball((x, y + 1.85, z), 0.15, "glow", detail=1, tint=LAMPLIGHT)
        # Washing, between the green house and the tall one.
        for k in range(5):
            p.box((-3.3 + k * 0.36, 9.0 - 0.10 * math.sin(math.pi * k / 4), -4.9), (0.28, 0.42, 0.02), ("canvas", "enamel_red", "wool", "canvas", "enamel_blue")[k], tint=(1.5, 1.4, 1.3), **FAR)
    return p


LIGHT = (TOWN[0] + 3.4, TOWN[1] + 14.9, TOWN[2] + 2.8)


def lighthouse():
    """On top of everything, a little out of true, painted in one stripe that goes round like peel."""
    p = Part("Lighthouse", 74)
    with p.at(LIGHT, (0, 0, -1.5)):
        sides, rows = 14, 14

        def skin(a, y):
            t = y / 7.0
            r = 1.55 - 0.68 * t + 0.22 * (1 - t) ** 4
            return (math.cos(a) * r, y, math.sin(a) * r)
        for j in range(rows):
            for k in range(sides):
                stripe = ((k - j * 1.0) % sides) < sides * 0.42
                a0, a1 = 2 * math.pi * k / sides, 2 * math.pi * (k + 1) / sides
                y0, y1 = 7.0 * j / rows, 7.0 * (j + 1) / rows
                b = bmesh.new()
                b.faces.new([b.verts.new(skin(a, y)) for a, y in ((a1, y0), (a0, y0), (a0, y1), (a1, y1))])
                p.add(b, "enamel_red" if stripe else "enamel_cream", bevel=0, smooth=80, grain=1)
        p.lathe((0, 7.0, 0), [(0.8, -0.35), (1.35, 0.0), (1.35, 0.14), (0.6, 0.14)], "wood_dark", sides=12, bevel=0)
        for k in range(8):
            a = 2 * math.pi * k / 8
            p.tube([(math.cos(a) * 1.28, 7.1, math.sin(a) * 1.28), (math.cos(a) * 1.28, 7.75, math.sin(a) * 1.28)], 0.035, "iron", sides=3, bend=0)
            b0, b1 = a, a + 2 * math.pi / 8
            p.tube([(math.cos(b0) * 1.28, 7.75, math.sin(b0) * 1.28), (math.cos(b1) * 1.28, 7.75, math.sin(b1) * 1.28)], 0.03, "iron", sides=3, bend=0)
            p.tube([(math.cos(a) * 0.66, 7.1, math.sin(a) * 0.66), (math.cos(a) * 0.66, 8.5, math.sin(a) * 0.66)], 0.04, "brass", sides=3, bend=0)
        p.rod((0, 7.78, 0), 0.52, 1.30, "glow", sides=10, tint=(1.0, 0.72, 0.36), **FAR)
        p.lathe((0, 8.48, 0), [(0.95, 0.0), (0.80, 0.25), (0.35, 0.78), (0.10, 1.05), (0, 1.6)], "copper", sides=12, bevel=0, smooth=30)
        for y, a in ((2.0, -100), (4.4, -78)):
            r = 1.55 - 0.68 * y / 7 + 0.05
            pane(p, (math.cos(math.radians(a)) * r, y, math.sin(math.radians(a)) * r), 0.30, 0.50, (0, -a - 90, 0))
        p.box((0.05, 0.75, -1.66), (0.75, 1.5, 0.25), "wood_dark", **FAR)
    return p


def beam():
    """Two long fans of light. In the game: see-through, added to what is behind, fading along its length."""
    p = Part("Lighthouse beam", 75)
    x, y, z = LIGHT[0] + 0.2, LIGHT[1] + 7.8, LIGHT[2]
    for s in (-1, 1):
        rings = []
        for t in (0.02, 0.35, 1.0):
            rings.append([(x + s * 34 * t, y + math.sin(a) * lerp(0.35, 1.7, t), z + math.cos(a) * lerp(0.35, 1.7, t)) for a in (2 * math.pi * k / 10 for k in range(10))])
        loft(p, rings, "glow", tint=(0.10, 0.07, 0.035), smooth=180)
    moves("Lighthouse beam", (x, y, z), "y, 24 degrees a second, always the same way")
    return p


def boardwalk():
    """On from the gate: a crooked walk on stilts to the foot of the town, with lamps on strings."""
    p = Part("Boardwalk", 76)
    r = p.random
    path = kit.rounded([Vector(q) for q in ((0, -0.05, 13.5), (0, -0.05, 17.0), (2.6, -0.4, 21.5), (1.8, -1.0, 27.0), (-1.4, -2.0, 32.0), (-1.7, -2.5, 34.6))], 2.6, 5)
    lengths = [0.0]
    for a, b in zip(path, path[1:]):
        lengths.append(lengths[-1] + (b - a).length)

    def along(d):
        k = max(j for j in range(len(path) - 1) if lengths[j] <= d)
        t = (d - lengths[k]) / max(1e-6, lengths[k + 1] - lengths[k])
        return path[k].lerp(path[k + 1], t), (path[k + 1] - path[k]).normalized()
    total = lengths[-1] - 0.05
    d = 0.1
    while d < total:
        w = 0.24 if d < 6 else 0.42
        q, way = along(d)
        p.box((q.x, q.y - 0.03 + r.uniform(-0.01, 0.01), q.z), (1.75 + r.uniform(-0.1, 0.1), 0.06, w - 0.03), "wood", turn=(0, math.degrees(math.atan2(way.x, way.z)) + r.uniform(-1.5, 1.5), 0), grain=0, tint=[c * r.uniform(0.75, 1.08) for c in GREY], **FAR)
        d += w
    tops = {-1: [], 1: []}
    n = 7
    for k in range(n + 1):
        q, way = along(0.5 + k * (total - 0.8) / n)
        side = Vector((way.z, 0, -way.x))
        for s in (-1, 1):
            tall = 2.5 if (k + (s > 0)) % 2 else 1.0
            c = q + side * s * 0.95
            log(p, c.x, c.z, SEA - 1.5, q.y + tall, 0.075, sides=6, lean=(r.uniform(-0.01, 0.01), 0), bevel=0)
            tops[s].append((c, tall, q.y))
    for s in (-1, 1):
        for (a, ta, ya), (b, tb, yb) in zip(tops[s], tops[s][1:]):
            p.tube(sag((a.x, ya + 0.85, a.z), (b.x, yb + 0.85, b.z), 0.14, 4), 0.02, "canvas", sides=3, bend=0, tint=ROPE)
    lamps = [(c, y + t) for k in range(n + 1) for s in (-1, 1) for (c, t, y) in [tops[s][k]] if t > 2]
    for (a, ya), (b, yb) in zip(lamps, lamps[1:]):
        path_ = sag((a.x, ya - 0.05, a.z), (b.x, yb - 0.05, b.z), 0.5, 6)
        p.tube(path_, 0.012, "rubber", sides=3, bend=0)
        for i in (1, 2, 3, 4, 5):
            c = path_[i]
            p.ball((c.x, c.y - 0.06, c.z), 0.055, "glow", detail=1, tint=LAMPLIGHT)
    return p


def far_wharf():
    """Across the water on the left: sheds on stilts, a string of lamps, two masts belonging to somebody."""
    p = Part("Far wharf", 77)
    with p.at((-26.0, SEA, 10.0), (0, -72, 0)):
        for k in range(12):
            p.box((-11 + k * 2.0, 1.5, 0), (1.94, 0.18, 4.6), "wood_dark", grain=2, tint=GREY, **FAR)
        for k in range(7):
            for z in (-2.1, 2.1):
                p.rod((-11 + k * 3.7, 0.0, z), 0.16, 3.4, "wood_dark", sides=5, tint=GREY, **FAR)
        house(p, (-7.4, 1.6, 0.6), 4.6, 2.6, 3.0, 0, "wood", "rust", windows=((-0.30, 0.55), (0.0, 0.55), (0.30, 0.55)), lit=(1, 0, 1), lean=-1)
        house(p, (-2.6, 1.6, 0.8), 3.0, 3.6, 2.6, 0, "enamel_green", "wood_dark", windows=((-0.2, 0.70), (0.2, 0.70), (0, 0.30)), lit=(0, 1, 1), lean=1.2, rise=2.1)
        house(p, (3.6, 1.6, 0.6), 5.2, 2.0, 3.0, 0, "enamel_cream", "enamel_blue", windows=((-0.34, 0.5), (-0.12, 0.5), (0.12, 0.5), (0.34, 0.5)), lit=(1, 1, 0, 1), lean=0.6, rise=1.3)
        for x, tall in ((8.2, 9.5), (11.5, 8.0)):
            shape = dict(sheer=0.6, rocker=0.4, stern=0.6, bow=2.3, full=0.6)
            with p.at((x, -0.4, -3.6 if x < 9 else 3.4), (0, 100, 3 if x < 9 else -4)):
                shell(p, 5.5, 1.8, 1.1, "enamel_red" if x < 9 else "wood", 7, 3, **shape)
                p.tube([(0, 1, 0.4), (0, tall, 0.1)], 0.07, "wood_dark", sides=4, bend=0)
                p.box((0, tall * 0.72, 0.2), (2.6, 0.08, 0.08), "wood_dark", turn=(0, 90, 6), **FAR)
                p.tube([(0, tall * 0.70, -1.0), (0, tall * 0.70 - 0.08, 0.2), (0, tall * 0.70, 1.4)], 0.13, "canvas", sides=5, bend=0, tint=(1.5, 1.1, 0.7))
        poles = [(-11, 4.6), (-5, 5.4), (0.4, 5.0), (6.6, 5.2), (11, 4.6)]
        for x, y in poles:
            p.tube([(x, 1.5, -2.2), (x, y, -2.2)], 0.06, "wood_dark", sides=4, bend=0)
        for (x0, y0), (x1, y1) in zip(poles, poles[1:]):
            path = sag((x0, y0, -2.2), (x1, y1, -2.2), 0.7, 6)
            p.tube(path, 0.02, "rubber", sides=3, bend=0)
            for q in path[1:-1]:
                p.ball((q.x, q.y - 0.1, q.z), 0.10, "glow", detail=1, tint=LAMPLIGHT)
        for x, s in ((-10.4, 1.0), (-9.6, 0.7), (7.6, 0.9), (0.3, 0.8)):
            p.box((x, 1.6 + s / 2, -1.4), (s, s, s), "wood_pale", turn=(0, x * 7, 0), tint=GREY, **FAR)
    return p


def harbour_mouth():
    """Two leaning beacons with fires in them. You go out between."""
    p = Part("Harbour mouth", 78)
    for x, z, tall, lean, seed in ((-9.5, -30, 6.5, 3, 3), (10.5, -35, 8.0, -4, 7)):
        with p.at((x, SEA - 0.6, z), (0, 0, lean)):
            rock(p, (0, 0, 0), [(-2, 2.4, 2.2, 0, 0), (0.6, 2.8, 2.5, 0, 0), (1.8, 1.7, 1.6, 0.1, 0), (2.1, 1.1, 1.1, 0.1, 0)], sides=9, seed=seed, rough=0.18, tint=(0.95, 0.85, 0.95))
            p.lathe((0, 1.9, 0), [(0.95, 0), (0.70, tall * 0.5), (0.55, tall * 0.86), (0.95, tall * 0.92), (0.95, tall * 0.96), (0.4, tall * 0.96)], "stone", sides=8, bevel=0, smooth=25)
            top = 1.9 + tall * 0.96
            for k in range(4):
                a = math.radians(45 + 90 * k)
                p.tube([(math.cos(a) * 0.72, top, math.sin(a) * 0.72), (math.cos(a) * 0.66, top + 1.3, math.sin(a) * 0.66)], 0.07, "iron", sides=4, bend=0)
            blob(p, (0, top + 0.55, 0), 0.42, "glow", squash=(1, 1.3, 1), detail=1, rough=0.2, tint=(1.0, 0.50, 0.14) if x < 0 else (0.20, 0.85, 0.62))
            p.lathe((0, top + 1.25, 0), [(1.0, 0), (0.55, 0.45), (0, 1.1)], "copper", sides=8, bevel=0, smooth=20)
            for k in range(6):
                p.box((0.0, 2.3 + k * 0.62, 0.90 - k * 0.055), (0.5, 0.07, 0.10), "iron", **FAR)
    return p


# ---- What goes by in flight ----------------------------------------------------------------------------------
# Built round (0,0,0) with the way we travel along -z.


def drift_buoy():
    """A bell in a basket. Something has been nesting in it."""
    p = Part("Drift buoy", 81)
    p.lathe((0, 0, 0), [(0, -0.95), (0.16, -0.90), (0.42, -0.30), (0.62, 0.0), (0.66, 0.12), (0.50, 0.24), (0, 0.28)], "enamel_red", sides=14, bevel=0, smooth=35)
    p.lathe((0, 0.05, 0), [(0.655, -0.06), (0.71, -0.04), (0.71, 0.06), (0.655, 0.08)], "rubber", sides=14, bevel=0)
    for k in range(5):
        a = 2 * math.pi * k / 5
        p.tube([(math.cos(a) * 0.44, 0.24, math.sin(a) * 0.44), (math.cos(a) * 0.36, 0.95, math.sin(a) * 0.36), (math.cos(a) * 0.09, 1.52, math.sin(a) * 0.09)], 0.026, "iron", sides=5, bend=0.2)
    p.lathe((0, 0.72, 0), [(0.375, -0.02), (0.41, 0), (0.375, 0.02)], "iron", sides=12, bevel=0)
    p.lathe((0, 0.78, 0), [(0.215, 0.0), (0.225, 0.02), (0.15, 0.10), (0.125, 0.26), (0.06, 0.33), (0, 0.34)], "brass", sides=12, bevel=0)
    p.rod((0, 1.24, 0), 0.012, 0.28, "iron", sides=5, bevel=0)
    p.ball((0.04, 0.76, 0), 0.05, "iron", detail=1)
    lantern(p, (0, 1.95, 0), 1.25, frame="copper", hang=False)
    p.tube([(0, -0.9, 0), (0.05, -1.5, 0.05), (-0.10, -2.3, 0.02), (0.06, -3.2, 0.0)], lambda t: 0.035 - 0.02 * t, "canvas", sides=5, bend=0.4, tint=TAR)
    for k in range(9):
        a, y = k * 2.4, -0.12 - 0.06 * k
        r_ = 0.60 + y * 0.52
        p.lathe((math.cos(a) * r_, y, math.sin(a) * r_), [(0.055, 0), (0.030, 0.045), (0.018, 0.045)], "ceramic", sides=6, turn=(90 * math.sin(a), 0, -90 * math.cos(a)), bevel=0, tint=(0.8, 0.75, 0.7))
    for k in range(7):
        a = k * 0.9
        p.tube([(math.cos(a + j) * 0.24, 0.30 + 0.02 * (k % 3) + 0.03 * (j % 2), math.sin(a + j) * 0.24) for j in range(4)], 0.013, "wood_pale", sides=3, bend=0, tint=(0.8, 0.7, 0.5))
    p.shade()
    moves("Drift buoy", (0, 0, 0), "lean x and z +-9 degrees in 5 s, out of step")
    return p


def smooth_line(points, t):
    """A curve through (t, value) points, without corners."""
    k = max(1, min(len(points) - 1, next((i for i, q in enumerate(points) if q[0] >= t), len(points) - 1)))
    (t0, v0), (t1, v1) = points[k - 1], points[k]
    before, after = points[max(0, k - 2)], points[min(len(points) - 1, k + 1)]
    m0 = (v1 - before[1]) / max(1e-6, t1 - before[0]) * (t1 - t0)
    m1 = (after[1] - v0) / max(1e-6, after[0] - t0) * (t1 - t0)
    x = max(0.0, min(1.0, (t - t0) / (t1 - t0)))
    return (2 * x ** 3 - 3 * x * x + 1) * v0 + (x ** 3 - 2 * x * x + x) * m0 + (3 * x * x - 2 * x ** 3) * v1 + (x ** 3 - x * x) * m1


BEAST_LONG = 16.0
GIRTH = [(0, 0.35), (0.03, 1.05), (0.09, 1.65), (0.20, 2.15), (0.33, 2.25), (0.47, 1.95), (0.62, 1.38), (0.78, 0.76), (0.90, 0.40), (1.0, 0.26)]
SPINE = [(0, 0.10), (0.10, 0.0), (0.33, 0.0), (0.55, 0.12), (0.75, 0.55), (0.90, 1.10), (1.0, 1.42)]


def beast(t):
    """The leviathan's girth, the height of its middle, and where along z that is. Nose at -z."""
    return smooth_line(GIRTH, t), smooth_line(SPINE, t), (t - 0.42) * BEAST_LONG


def beast_skin(t, degrees, out=1.0):
    """A point on its hide. 0 is its left or right side by the sign of the cosine, 90 the back."""
    r, y, z = beast(t)
    a = math.radians(degrees)
    jaw = 1.06 - 0.12 * max(0, (t - 0.4)) if math.sin(a) < 0 else 0.92
    return Vector((math.cos(a) * r * 1.06 * out, y + math.sin(a) * r * jaw * out, z))


def leviathan():
    """Whale-sized, in no hurry, with a house on its back whose owner is in. Body, two fins and a tail."""
    out = {}
    p = Part("Leviathan", 82)
    sides, along = 20, 22
    start = len(p.bm.faces)
    loft(p, [[beast_skin((i / along) ** 1.25, 360 * k / sides) for k in range(sides)] for i in range(along + 1)], "skin", smooth=180, grain=2)

    def hide(q):
        t = max(0, min(1, q.z / BEAST_LONG + 0.42))
        r, y, _ = beast(t)
        h = (q.y - y) / max(0.1, r)
        dark, side, pale = Vector((0.050, 0.120, 0.190)), Vector((0.090, 0.235, 0.300)), Vector((0.66, 0.66, 0.60))
        c = side.lerp(dark, max(0, min(1, h * 1.5)))
        n = mnoise.noise(Vector((q.x * 0.55, q.y * 0.8, q.z * 0.55)))
        if n > 0.22 and h > -0.05:
            c = c * 1.9
        belly = -0.28 - 0.55 * max(0, t - 0.45) + 0.10 * n
        return c.lerp(pale, max(0, min(1, (belly - h) * 6)))
    repaint(p, start, hide)
    # Pleats under the chin, a long patient mouth, and an eye with a brow.
    for k in range(-4, 5):
        p.tube([beast_skin(0.035 + i * 0.075 * (1 - abs(k) * 0.05), -90 + k * 12.5, 1.004) for i in range(7)], lambda t: 0.035 * math.sin(math.pi * (0.1 + 0.85 * t)) + 0.006, "skin", sides=3, bend=0, tint=(0.22, 0.30, 0.34))
    for s in (-1, 1):
        flip = (lambda a: a) if s > 0 else (lambda a: 180 - a)
        lip = [beast_skin(0.004 + i * 0.0245, flip(-17 - 5 * math.sin(i * 0.42) + (16 if i == 9 else 5 if i == 8 else 0)), 1.004) for i in range(10)]
        p.tube(lip, lambda t: 0.045 + 0.03 * math.sin(math.pi * t), "skin", sides=5, bend=0, tint=(0.030, 0.065, 0.095))
        e = beast_skin(0.235, flip(-3), 0.985)
        p.ball(e, 0.30, "skin", detail=2, squash=(0.55, 0.85, 1.15), tint=(0.07, 0.17, 0.24))
        p.ball(e + Vector((s * 0.09, -0.01, 0)), 0.185, "glow", detail=2, squash=(0.55, 0.95, 1.0), tint=(0.50, 0.27, 0.06))
        p.ball(e + Vector((s * 0.175, -0.02, -0.02)), 0.085, "rubber", detail=1, squash=(0.3, 1.15, 0.9), tint=(0.3, 0.3, 0.3))
        p.tube([e + Vector((s * 0.02, 0.06, -0.36)), e + Vector((s * 0.12, 0.21, -0.05)), e + Vector((s * 0.03, 0.06, 0.36))], 0.075, "skin", sides=6, bend=0.25, tint=(0.05, 0.12, 0.18))
        p.tube([e + Vector((s * 0.02, -0.12, -0.28)), e + Vector((s * 0.10, -0.20, 0.0)), e + Vector((s * 0.02, -0.14, 0.30))], 0.045, "skin", sides=5, bend=0.2, tint=(0.09, 0.22, 0.30))
        # Lights along the flank, like portholes, but it grew them.
        for i in range(8):
            p.ball(beast_skin(0.36 + i * 0.066, flip(4 + 6 * math.sin(i * 1.1)), 1.0), 0.085 - 0.006 * i, "glow", detail=1, tint=(0.10, 0.50, 0.46))
        # Feelers from the corners of the mouth, a small light at the end of each.
        c = beast_skin(0.05, flip(-40), 1.0)
        path = [c, c + Vector((s * 0.7, -0.75, -0.1)), c + Vector((s * 1.15, -1.0, 1.2)), c + Vector((s * 1.0, -1.35, 2.7)), c + Vector((s * 1.25, -1.05, 3.9))]
        p.tube(path, lambda t: 0.075 - 0.055 * t, "skin", sides=5, bend=0.8, steps=4, tint=(0.09, 0.22, 0.30))
        p.ball(path[-1], 0.10, "glow", detail=1, tint=(1.0, 0.50, 0.16))
        # The little fins far back stay still.
        root = beast_skin(0.66, flip(-28), 0.95)
        sheet(p, lambda u, v: root + Vector((s * 1.25 * v, -0.45 * v ** 1.4, (u - 0.5) * lerp(0.75, 0.20, v) + 0.85 * v ** 1.3)), 3, 5, "skin", lambda u, v: 0.12 * (1 - 0.7 * v) * (0.25 + math.sin(math.pi * u)), tint=(0.07, 0.18, 0.26), smooth=120)
    # Knuckles of the spine, from the garden to the tail.
    for i in range(9):
        t = 0.60 + i * 0.042
        q = beast_skin(t, 90, 0.97)
        p.ball(q, 0.24 - 0.018 * i, "skin", squash=(0.55, 0.75, 1.3), detail=1, tint=(0.05, 0.12, 0.19), smooth=120)
    garden(p)
    for k in range(9):
        t, a = 0.10 + 0.022 * k, 58 + (k * 41) % 68
        q = beast_skin(t, a, 1.0)
        p.lathe(q, [(0.15, -0.05), (0.085, 0.10), (0.045, 0.085)], "ceramic", sides=6, turn=(0, 0, a - 90), bevel=0, tint=(0.75, 0.72, 0.66))
    p.shade(reach=0.8, rays=24, strength=0.6)
    out["Leviathan"] = p
    moves("Leviathan", (0, 0, 0), "rise and fall 0.4 m in 12 s, nose x +-2 degrees")
    for name, s in (("Leviathan fin left", -1), ("Leviathan fin right", 1)):
        f = Part(name, 83 + s)
        root = beast_skin(0.36, -32 if s > 0 else 212, 0.93)

        def fin(u, v):
            chord = 1.75 * (1 - v) ** 0.45 * (0.75 + 0.45 * math.sin(math.pi * min(1, v * 1.1))) + 0.05
            ragged = 0.10 * math.sin(v * 21) * (u > 0.8) * (v > 0.15)
            return root + Vector((s * 4.3 * v * (1 - 0.10 * v), -1.35 * v ** 1.5, (u - 0.42) * chord + 1.9 * v ** 1.7 + ragged))
        start = len(f.bm.faces)
        sheet(f, fin, 5, 11, "skin", lambda u, v: 0.30 * (1 - 0.75 * v) * (0.12 + math.sin(math.pi * min(1, u * 0.9 + 0.08)) ** 0.7), smooth=120)
        repaint(f, start, lambda q: Vector((0.085, 0.21, 0.29)).lerp(Vector((0.42, 0.52, 0.52)), max(0, min(1, abs(q.x - root.x) / 4.3 * 1.6 - 0.75))))
        for k in range(4):
            u = 0.22 + 0.19 * k
            f.tube([Vector(fin(u, v / 8)) + Vector((0, 0.11 * (1 - v / 9), 0)) for v in range(1, 8)], lambda t: 0.05 - 0.035 * t, "skin", sides=4, bend=0, tint=(0.05, 0.13, 0.19))
        f.shade(reach=0.5, rays=20, strength=0.5)
        out[name] = f
        moves(name, tuple(root), "z, +-14 degrees in 9 s, both sides rising together")
    q = Part("Leviathan tail", 86)
    r, y, z = beast(0.985)
    root = Vector((0, y, z))
    for s in (-1, 1):
        def fluke(u, v):
            chord = 1.25 * (1 - v) ** 0.6 * (0.8 + 0.5 * math.sin(math.pi * v)) + 0.04
            return root + Vector((s * 3.0 * v, 0.40 * v ** 2, 0.15 + (u - 0.30) * chord + 1.35 * v ** 1.5 + 0.08 * math.sin(v * 17) * (u > 0.8)))
        start = len(q.bm.faces)
        sheet(q, fluke, 4, 9, "skin", lambda u, v: 0.26 * (1 - 0.7 * v) * (0.12 + math.sin(math.pi * min(1, u * 0.9 + 0.08))), smooth=120)
        repaint(q, start, lambda c: Vector((0.075, 0.19, 0.27)).lerp(Vector((0.42, 0.52, 0.52)), max(0, min(1, abs(c.x) / 3.0 * 1.6 - 0.8))))
    q.shade(reach=0.5, rays=20, strength=0.5)
    out["Leviathan tail"] = q
    moves("Leviathan tail", tuple(root), "x, +-16 degrees in 9 s, a quarter behind the fins")
    return out


def garden(p):
    """On the leviathan's back: moss, a bent tree, a crooked house, a lamp, a chair facing the way it goes."""
    top = beast_skin(0.36, 90, 1.0)
    for x, dz, s, big in ((0, 0.1, 1.45, 2), (0.45, 1.6, 1.15, 2), (-0.45, -1.3, 0.95, 1), (0.1, 2.9, 0.85, 1), (-0.8, 0.9, 0.8, 1)):
        q = beast_skin(0.36 + dz / BEAST_LONG, 90 - x * 20, 0.97)
        blob(p, q, s, "foliage", squash=(1, 0.24, 1.15), detail=big, rough=0.16, seed=int(dz * 5), smooth=80, tint=[c * (0.85 + 0.12 * big) for c in MOSS])
    with p.at(top + Vector((0.05, 0.12, 0.55)), (0, 14, -3)):
        house(p, (0, 0, 0), 1.25, 1.05, 1.15, 0, "enamel_cream", "enamel_red", windows=((-0.22, 0.52), (0.24, 0.52)))
        for s in (-1, 1):
            pane(p, (s * 0.62, 0.55, 0), 0.28, 0.30, (0, -90 * s, 0))
        p.box((0, 0.36, 0.60), (0.34, 0.72, 0.06), "enamel_green", **FAR)
        p.tube([(0.30, 1.65, 0.17), (0.32, 2.05, 0.20), (0.45, 2.12, 0.20)], 0.05, "iron", sides=5, bend=0.05)
    t = top + Vector((0, 0, 0))
    p.tube([t + Vector(q) for q in ((-0.75, -0.05, 2.0), (-0.72, 0.75, 2.05), (-0.25, 1.35, 2.25), (0.15, 2.05, 2.55))], lambda k: 0.12 - 0.07 * k, "wood", sides=6, bend=0.3, tint=GREY)
    p.tube([t + Vector(q) for q in ((-0.40, 1.15, 2.2), (-0.95, 1.65, 2.35))], lambda k: 0.06 - 0.03 * k, "wood", sides=5, bend=0, tint=GREY)
    for i, (x, y, z, s) in enumerate(((0.15, 2.25, 2.55, 0.72), (-0.45, 1.95, 2.35, 0.48), (0.62, 1.95, 2.75, 0.45), (-1.05, 1.85, 2.38, 0.42))):
        blob(p, t + Vector((x, y, z)), s, "foliage", squash=(1.2, 0.60, 1.1), detail=2 if i == 0 else 1, rough=0.20, often=2.2, seed=i + 40, smooth=60, tint=AUTUMN[i % 3])
    p.tube([t + Vector(q) for q in ((0.45, 0.0, -1.05), (0.42, 1.25, -1.08), (0.28, 1.36, -1.22))], 0.026, "iron", sides=4, bend=0.08)
    p.ball(t + Vector((0.26, 1.26, -1.24)), 0.10, "glow", detail=1, tint=LAMPLIGHT)
    with p.at(t + Vector((-0.30, 0.10, -0.95)), (0, 8, 0)):
        p.box((0, 0.18, 0), (0.34, 0.05, 0.32), "wood", **FAR)
        p.box((0, 0.42, 0.16), (0.34, 0.46, 0.04), "wood", turn=(12, 0, 0), **FAR)
        for sx in (-1, 1):
            p.box((sx * 0.14, 0.06, 0), (0.04, 0.24, 0.28), "wood", **FAR)
    for k in range(6):  # a picket of driftwood round the edge
        a = math.radians(200 + k * 28)
        q = top + Vector((math.cos(a) * 1.15, -0.10 - 0.18 * math.cos(a) ** 2, 0.4 + math.sin(a) * 1.6))
        p.box(q + Vector((0, 0.16, 0)), (0.07, 0.42, 0.05), "wood_pale", turn=(k * 3 - 8, k * 20, 6 - k * 3), **FAR)


def tree_rock():
    """A lump of somewhere else, with its tree, and a swing that somebody hung."""
    p = Part("Tree rock", 87)
    strata = [(-4.0, 0.10, 0.10, 0.55, 0.1), (-3.2, 0.42, 0.38, 0.40, 0.1), (-2.75, 0.50, 0.50, 0.36, 0.05), (-2.6, 0.80, 0.70, 0.25, 0.0), (-1.9, 1.05, 0.95, 0.12, 0.05),
              (-1.75, 1.45, 1.25, 0.05, 0.0), (-1.05, 1.60, 1.45, 0.0, 0.0), (-0.92, 2.05, 1.75, 0.0, 0.0), (-0.35, 2.28, 1.92, 0.0, 0.0), (-0.05, 2.10, 1.80, 0.0, 0.0), (0.12, 1.3, 1.1, 0, 0)]
    rock(p, (0, 0, 0), strata, sides=17, seed=21, rough=0.17, tint=(1.0, 0.92, 0.98), smooth=28)
    for k in range(5):  # crumbs that broke off and stayed
        a = k * 2.2
        blob(p, (math.cos(a) * (1.5 + 0.25 * k), -2.3 - 0.45 * k, math.sin(a) * 1.3), 0.26 - 0.035 * k, "stone", squash=(1, 1.3, 0.9), detail=1, rough=0.2, seed=k, smooth=20)
    blob(p, (0, 0.06, 0), 1.95, "foliage", squash=(1.02, 0.15, 0.88), detail=3, rough=0.13, often=2.2, seed=2, smooth=80, tint=MOSS)
    for k in range(9):  # moss hanging over the lip
        a = k * 0.72
        drop = 0.35 + 0.28 * (k % 3)
        q = Vector((math.cos(a) * 2.04, 0.02 - drop * 0.55, math.sin(a) * 1.74))
        blob(p, q, 0.36, "foliage", squash=(1.0, drop * 1.5, 1.0), detail=1, rough=0.15, seed=k + 9, smooth=80, tint=[c * 0.8 for c in MOSS])
    p.random.seed(4)
    for k in range(10):
        a, d = k * 2.4, 0.6 + 0.11 * k
        tuft(p, (math.cos(a) * d * 1.1, 0.25 - 0.06 * d, math.sin(a) * d * 0.9), 0.26, 3, wide=0.022)
    p.tube([(-0.35, 0.0, 0.1), (-0.45, 0.9, 0.05), (-0.05, 1.7, 0.0), (0.35, 2.4, -0.1), (0.30, 3.1, -0.1)], lambda t: 0.21 - 0.14 * t, "wood", sides=7, bend=0.4, steps=4, tint=GREY)
    p.tube([(-0.08, 1.65, 0), (0.75, 2.05, 0.15), (1.65, 2.15, 0.1)], lambda t: 0.10 - 0.055 * t, "wood", sides=6, bend=0.3, tint=GREY)
    p.tube([(-0.35, 1.15, 0.03), (-0.95, 1.75, -0.2), (-1.25, 2.3, -0.3)], lambda t: 0.09 - 0.05 * t, "wood", sides=5, bend=0.3, tint=GREY)
    for k in range(4):
        a = k * 1.7
        p.tube([(-0.35, 0.18, 0.1), (-0.35 + math.cos(a) * 0.35, 0.12, 0.1 + math.sin(a) * 0.35), (-0.35 + math.cos(a) * 0.65, 0.02, 0.1 + math.sin(a) * 0.65)], lambda t: 0.09 - 0.05 * t, "wood", sides=4, bend=0.1, tint=GREY)
    for i, (x, y, z, s) in enumerate(((0.35, 3.45, -0.1, 0.82), (-0.38, 3.10, 0.30, 0.60), (1.00, 3.05, -0.30, 0.58), (0.15, 3.00, -0.65, 0.50), (0.55, 3.00, 0.52, 0.48), (-1.30, 2.60, -0.3, 0.52), (-1.62, 2.42, 0.0, 0.32), (1.72, 2.45, 0.1, 0.46), (1.30, 2.62, 0.0, 0.34))):
        blob(p, (x, y, z), s, "foliage", squash=(1.2, 0.68, 1.1), detail=2 if s > 0.45 else 1, rough=0.17, seed=i + 3, often=2.6, smooth=60, tint=AUTUMN[(i * 2) % 3])
    for dx in (-0.16, 0.16):
        p.tube([(1.28 + dx, 2.12, 0.12), (1.28 + dx, 0.62, 0.12)], 0.012, "canvas", sides=3, bend=0, tint=ROPE)
    p.box((1.28, 0.60, 0.12), (0.46, 0.04, 0.18), "wood", grain=0, bevel=0.006)
    p.ball((-1.30, 1.92, -0.30), 0.10, "glow", detail=1, tint=LAMPLIGHT)
    p.tube([(-1.22, 2.28, -0.3), (-1.30, 2.0, -0.3)], 0.008, "iron", sides=3, bend=0)
    p.tube([(0.35, -3.2, 0.1), (0.5, -4.1, 0.2), (0.35, -4.9, 0.1)], lambda t: 0.05 - 0.04 * t, "wood", sides=4, bend=0.3, tint=GREY)
    p.tube([(0.1, -2.6, -0.2), (-0.2, -3.5, -0.3), (0.0, -4.2, -0.4)], lambda t: 0.04 - 0.03 * t, "wood", sides=4, bend=0.3, tint=GREY)
    p.shade(reach=0.7, rays=24)
    moves("Tree rock", (0, 0, 0), "turn y 1 degree a second; lean z +-2 degrees")
    return p


def lost_cargo():
    """Somebody's load went over the side: an armchair, a trunk, barrels, still roped together."""
    p = Part("Lost cargo", 88)
    with p.at((0, 0.1, 0), (18, 30, -14)):
        blob(p, (0, 0.18, 0), 0.40, "velvet", squash=(1.0, 0.34, 0.95), detail=2, rough=0.06, smooth=80)
        blob(p, (0, 0.55, 0.32), 0.42, "velvet", squash=(1.0, 1.05, 0.30), detail=2, rough=0.06, seed=2, smooth=80)
        for s in (-1, 1):
            blob(p, (s * 0.40, 0.32, 0.02), 0.26, "velvet", squash=(0.42, 0.80, 1.35), detail=2, rough=0.05, seed=3, smooth=80)
            for z in (-0.28, 0.28):
                p.rod((s * 0.30, -0.08, z), 0.022, 0.20, "wood_dark", sides=6, top=0.035)
        p.box((0, 0.05, 0.02), (0.72, 0.12, 0.66), "wood_dark", bevel=0.012)
    with p.at((-1.45, -0.35, 0.5), (-24, 60, 20)):
        p.box((0, 0, 0), (0.95, 0.42, 0.52), "leather", bevel=0.02, grain=0)
        p.slab(arc((0, 0), 0.26, 0, 180, 8), 0.95, "leather", at=(0.475, 0.21, 0), turn=(0, -90, 0), bevel=0.008, tint=(0.8, 0.8, 0.8))
        for x in (-0.32, 0.32):
            p.box((x, -0.01, 0), (0.07, 0.45, 0.55), "brass", bevel=0.005)
        p.box((0, 0.14, -0.27), (0.12, 0.13, 0.03), "brass", bevel=0.006)
    barrel(p, (1.25, -0.6, 0.35), 0.28, 0.72, (40, 20, 35), staves=10)
    barrel(p, (1.55, 0.55, -0.65), 0.22, 0.55, (-70, 10, 15), staves=9)
    crate(p, (-0.55, -1.05, -0.45), (0.62, 0.55, 0.55), (20, 15, 32), tint=GREY)
    with p.at((0.75, 1.15, 0.65), (35, 40, 20)):
        for k in range(8):
            a0, a1 = 2 * math.pi * k / 8, 2 * math.pi * (k + 1) / 8
            sheet(p, lambda u, v: (math.cos(lerp(a0, a1, u)) * 0.62 * v, 0.30 - 0.30 * v * v - 0.03 * math.sin(math.pi * u) * v, math.sin(lerp(a0, a1, u)) * 0.62 * v), 2, 3, "canvas", 0.008, tint=(1.6, 0.55, 0.35) if k % 2 else (1.6, 1.4, 1.05))
        p.rod((0, -0.12, 0), 0.012, 0.85, "wood_pale", sides=5)
        p.tube([(0, -0.52, 0), (0, -0.64, 0), (0.09, -0.64, 0), (0.09, -0.56, 0)], 0.014, "wood", sides=5, bend=0.05)
    for a, b in (((0.3, 0.1, 0), (-1.2, -0.2, 0.4)), ((0.3, 0.0, 0.1), (1.2, -0.3, 0.3)), ((1.3, 0.0, 0.2), (1.5, 0.6, -0.5)), ((-0.3, 0, 0), (-0.5, -0.9, -0.4))):
        rope(p, a, b, 0.28, 0.018, n=7, sides=5)
    rope(p, (1.7, 0.7, -0.8), (3.0, 1.0, -2.0), 0.35, 0.018, n=6, sides=5)
    p.shade()
    moves("Lost cargo", (0, 0, 0), "tumble slowly: x 2 and y 3 degrees a second")
    return p


def passing_ship():
    """Another crew going the other way, home by lantern."""
    p = Part("Passing ship", 89)
    shape = dict(sheer=0.8, rocker=0.45, stern=0.7, bow=2.4, full=0.6)
    L_, B, D = 7.5, 2.4, 1.5
    with p.at((0, -1.2, 0), (0, 0, 0)):
        shell(p, L_, B, D, "enamel_blue", 9, 4, **shape)
        gunwale(p, L_, B, D, "enamel_cream", 0.08, 9, **shape)
        house(p, (0, D - 0.05, -1.7), 1.7, 1.25, 2.4, 0, "wood", "enamel_red", windows=((-0.22, 0.55), (0.22, 0.55)), rise=0.6)
        for s in (-1, 1):
            for z in (-2.3, -1.4):
                pane(p, (s * 0.85, D + 0.65, z), 0.36, 0.40, (0, -90 * s, 0))
        p.tube([(0, D, 0.6), (0, D + 5.6, 0.3)], 0.07, "wood_dark", sides=5, bend=0)

        def main_(u, v):
            wide = lerp(2.9, 0.25, v)
            return (0.12 + 0.55 * math.sin(math.pi * u) * math.sin(math.pi * min(1, v * 0.8 + 0.15)), D + 1.55 + 3.9 * v, 0.35 - u * wide)
        sheet(p, main_, 5, 6, "canvas", 0.02, tint=(1.6, 1.25, 0.85))

        def jib(u, v):
            wide = lerp(2.7, 0.05, v)
            return (0.05 + 0.45 * math.sin(math.pi * u) * (1 - v), D + 0.9 + 4.2 * v, 0.7 + u * wide)
        sheet(p, jib, 4, 5, "canvas", 0.02, tint=(1.55, 0.72, 0.36))
        p.tube([(0, D + 1.5, 0.45), (0.1, D + 1.45, -2.6)], 0.05, "wood", sides=5, bend=0)
        p.tube([(0, D + 0.7, 3.0), (0, D + 1.3, 5.0)], 0.06, "wood_dark", sides=5, bend=0)
        lantern(p, (0, D + 1.15, 4.7), 1.9)
        p.tube([(0, D + 0.5, -3.5), (0, D + 1.9, -3.8)], 0.03, "iron", sides=4, bend=0)
        lantern(p, (0, D + 2.0, -3.85), 1.6, cheap=True)
        for x, z in ((0.5, 1.6), (-0.45, 1.9)):
            p.lathe((x, D - 0.05, z), [(0.20, 0), (0.26, 0.3), (0.21, 0.6), (0, 0.6)], "wood", sides=9, bevel=0)
        p.box((-0.55, D + 0.25, 0.9), (0.6, 0.55, 0.6), "wood_pale", turn=(0, 20, 0), **FAR)
        p.tube([(0, D + 5.6, 0.3), (0, D + 0.9, 3.4)], 0.015, "canvas", sides=3, bend=0, tint=TAR)
    moves("Passing ship", (0, 0, 0), "bob y +-0.2 m in 8 s; roll z +-4 degrees in 7 s; its bow is at +z, so it comes towards us and goes by")
    return p


def cloud_bank(name="Cloud bank", seed=90, towers=3, long=9.0):
    """Cloud with a flat foot and round heads, for going by close to the window."""
    p = Part(name, seed)
    r = p.random
    balls = []
    for i in range(towers):
        t = (i + 0.5) / towers
        s = (1.15 + 0.75 * math.sin(math.pi * t)) * r.uniform(0.9, 1.1)
        x, z = r.uniform(-0.4, 0.4), (t - 0.5) * long * 0.72 + r.uniform(-0.4, 0.4)
        balls.append((x, s * 0.42, z, s, 2))
        balls.append((x + r.uniform(-0.3, 0.3), s * 1.15, z + r.uniform(-0.5, 0.5) * s, s * 0.62, 2 if i == towers // 2 else 1))
        for k in range(4):
            a = 2 * math.pi * (k + r.random() * 0.6) / 4
            q = s * r.uniform(0.40, 0.60)
            balls.append((x + math.cos(a) * s * 0.85, q * r.uniform(0.25, 0.9), z + math.sin(a) * s * 1.05, q, 1))
    for x, y, z, q, fine in balls:
        b = bmesh.new()
        bmesh.ops.create_icosphere(b, subdivisions=fine, radius=q)
        bmesh.ops.rotate(b, verts=b.verts, cent=(0, 0, 0), matrix=turned((r.random() * 90, r.random() * 90, 0)).to_3x3())
        for v in b.verts:
            v.co *= 1 + 0.10 * mnoise.noise(v.co * 1.4 / q + Vector((x, y, z)))
            v.co = Vector((v.co.x * 1.05, v.co.y * 0.88, v.co.z * 1.12))
            if v.co.y + y < -0.12:
                v.co.y = -0.12 - y + (v.co.y + y + 0.12) * 0.10
        start = len(p.bm.faces)
        p.add(b, "cloud", bevel=0, smooth=180, m=Matrix.Translation(Vector((x, y, z))))
        # Each head is pale on top; the hollows between them, and the foot, are in blue shade.
        repaint(p, start, lambda v: Vector((0.16, 0.24, 0.46)).lerp(Vector((1.0, 0.80, 0.86)), max(0.0, min(1.0, 0.60 * ((v.y - y) / q * 0.5 + 0.5) + 0.40 * (v.y + 0.12) / 2.3)) ** 1.15))
    moves(name, (0, 0, 0), "none; slide by at 0.7 of the others' speed")
    return p


def cloud_small():
    return cloud_bank("Cloud scrap", 97, 2, 4.2)


def light_ribbon():
    """A thread of the current we are riding, 40 m long; its two ends meet."""
    p = Part("Light ribbon", 91)
    for s, (x0, y0, wide, tone) in enumerate(((0, 0, 0.07, 1.4), (0.8, 0.25, 0.03, 0.9), (-0.6, -0.2, 0.04, 0.8))):
        def way(u, v):
            a = 2 * math.pi * v
            return (x0 + 0.7 * math.sin(a + s) + 0.25 * math.sin(3 * a + s) + (u - 0.5) * wide * 2, y0 + 0.35 * math.sin(2 * a + s * 2), -20 + 40 * v)
        sheet(p, way, 1, 48, "glow", 0.01, tint=[c * tone for c in STREAM])
    moves("Light ribbon", (0, 0, 0), "slides with the loop; pulse the brightness gently")
    return p


# ---- Seen from far off --------------------------------------------------------------------------------------------


def harbour_far():
    """The harbour going away astern: the rock, its lights and the lamp on top, all one lump. 20 m across."""
    p = Part("Harbour far", 92)
    rock(p, (0, 0, 0), [(-6.5, 0.8, 0.7, 0.5, 0), (-4, 3.4, 3.0, 0, 0), (-1.2, 7.5, 6.0, 0, 0), (0.4, 8.6, 6.6, 0, 0), (0.8, 6.8, 5.4, 0.2, 0.4), (3.4, 5.8, 4.4, 0.6, 0.6), (3.8, 4.0, 3.2, 1.0, 0.8), (6.8, 2.8, 2.4, 1.6, 1.0), (7.2, 1.7, 1.6, 1.8, 1.0)], sides=13, seed=4, rough=0.14, tint=(0.8, 0.75, 0.95))
    spots = [(-5.2, 0.6, -4.2, 2.2, 1.7, 12), (-2.4, 0.7, -5.2, 1.8, 2.2, 4), (0.8, 0.7, -5.0, 2.0, 1.5, -4), (4.2, 0.7, -4.4, 2.2, 1.7, -14), (6.8, 0.6, -2.6, 1.5, 2.0, -34),
             (-3.0, 3.6, -2.6, 1.7, 1.5, 10), (-0.2, 3.7, -3.0, 1.4, 2.2, 0), (3.4, 3.7, -2.2, 1.6, 1.5, -16), (0.4, 7.0, -0.4, 1.3, 1.2, 6)]
    walls = ("enamel_cream", "enamel_blue", "enamel_red", "enamel_cream", "wood", "enamel_green", "enamel_cream", "enamel_blue", "wood")
    for i, (x, y, z, w, h, yaw) in enumerate(spots):
        for back in (0, 1):
            with p.at((x, y, z), (0, yaw + 180 * back, (i % 3 - 1) * 2)):
                if back == 0:
                    p.box((0, h / 2, 0), (w, h, w), walls[i], **FAR)
                    gable(p, w, w, h, w * 0.6, ("enamel_red", "wood_dark", "copper")[i % 3], over=0.12, thick=0.12)
                p.box((-0.24 * w, h * 0.55, -w * 0.505), (w * 0.2, h * 0.26, 0.05), "glow", tint=WINDOWS, **FAR)
                if i % 2 == 0:
                    p.box((0.24 * w, h * 0.55, -w * 0.505), (w * 0.2, h * 0.26, 0.05), "glow", tint=WINDOWS, **FAR)
    p.lathe((1.9, 7.1, 1.0), [(0.95, 0), (0.62, 2.4), (0.52, 4.0), (0.85, 4.1), (0.85, 4.25), (0.4, 4.25)], "enamel_cream", sides=9, bevel=0)
    p.lathe((1.9, 8.6, 1.0), [(0.80, 0), (0.72, 0.8)], "enamel_red", sides=9, bevel=0)
    p.ball((1.9, 11.7, 1.0), 0.50, "glow", detail=1, tint=(1.0, 0.75, 0.40))
    p.lathe((1.9, 12.0, 1.0), [(0.75, 0), (0.3, 0.5), (0, 1.2)], "copper", sides=8, bevel=0)
    for s in (-1, 1):
        for k in range(5):
            p.box((s * (8.5 + k * 1.6), -0.4, -1.0 - k * 0.5), (1.55, 0.12, 0.9), "wood_dark", **FAR)
            p.ball((s * (8.5 + k * 1.6), 0.8, -1.0 - k * 0.5), 0.13, "glow", detail=1, tint=LAMPLIGHT)
            p.box((s * (8.5 + k * 1.6), -0.1, -1.0 - k * 0.5), (0.07, 1.7, 0.07), "wood_dark", **FAR)
        p.tube([(s * 12.5, -0.6, -4), (s * 12.7, 4.0, -4)], 0.08, "wood_dark", sides=4, bend=0)
        shell_at = kit.place((s * 12.5, -1.3, -4), (0, 40, 0))
        with p.at((s * 12.5, -1.4, -4), (0, 40 * s, 0)):
            shell(p, 4.0, 1.4, 0.9, "wood", 6, 3, sheer=0.5, rocker=0.4, stern=0.6, bow=2.3)
    moves("Harbour far", (0, 0, 0), "shrink from 1 to 0.15 over the first third of the flight")
    return p


def trader_far():
    """Where we are going: a heap of roofs on an old ship's back, under a balance you can see from anywhere."""
    p = Part("Trader far", 93)
    shape = dict(sheer=1.6, rocker=0.7, stern=0.85, bow=3.0, full=0.5)
    with p.at((0, -2.8, 0), (0, 90, 0)):
        shell(p, 13, 5.4, 3.0, "wood_dark", 9, 4, tint=(1.3, 1.1, 1.1), **shape)
        gunwale(p, 13, 5.4, 3.0, "gilt", 0.13, 9, **shape)
    stack = [((-3.6, 0.3, 0), 2.9, 2.0, 2.8, "enamel_red", "wood_dark"), ((-0.4, 0.2, 0), 3.4, 2.6, 3.2, "wood", "enamel_green"), ((3.2, 0.3, 0), 3.0, 1.8, 2.6, "enamel_blue", "enamel_red"),
             ((-1.8, 3.4, 0.2), 2.3, 1.8, 2.2, "enamel_cream", "copper"), ((1.4, 3.3, 0), 2.5, 1.6, 2.3, "enamel_green", "wood_dark"), ((-0.3, 5.8, 0.1), 1.9, 1.5, 1.8, "enamel_red", "enamel_blue")]
    for i, (at, w, h, d, wall, roof) in enumerate(stack):
        for back in (0, 180):
            if back == 0:
                house(p, at, w, h, d, 0, wall, roof, windows=((-0.22, 0.5), (0.24, 0.5)), lit=(1, i % 2), lean=(-3, 1, 3, -4, 4, 2)[i], chimney=i in (0, 3))
            else:
                with p.at(at, (0, 180, -(-3, 1, 3, -4, 4, 2)[i])):
                    p.box((0, h * 0.5, -d * 0.505), (w * 0.22, h * 0.26, 0.05), "glow", tint=WINDOWS, **FAR)
    # The balance on top, level for once, with a lamp in each pan.
    p.tube([(-0.3, 7.6, 0.1), (-0.3, 11.2, 0.1)], 0.14, "gilt", sides=6, bend=0)
    p.tube([(-3.9, 10.55, 0.1), (-2.0, 10.95, 0.1), (-0.3, 10.7, 0.1), (1.4, 10.95, 0.1), (3.3, 10.55, 0.1)], 0.12, "gilt", sides=5, bend=0.6)
    p.ball((-0.3, 11.4, 0.1), 0.30, "gilt", detail=1)
    for x in (-3.9, 3.3):
        for k in range(3):
            a = 2 * math.pi * k / 3
            p.tube([(x, 10.5, 0.1), (x + math.cos(a) * 0.95, 8.3, 0.1 + math.sin(a) * 0.95)], 0.03, "gilt", sides=3, bend=0)
        p.lathe((x, 8.0, 0.1), [(0, 0), (0.7, 0.08), (1.05, 0.32), (1.0, 0.34), (0.6, 0.18), (0, 0.12)], "gilt", sides=10, bevel=0)
        p.ball((x, 8.55, 0.1), 0.42, "glow", detail=1, tint=(1.0, 0.45, 0.16) if x < 0 else (0.16, 0.75, 0.62))
    for (a, b) in (((-6.4, 1.6, 0), (-3.9, 6.6, 0.1)), ((6.4, 1.6, 0), (3.0, 6.4, 0.1))):
        path = sag(a, b, 0.5, 6)
        p.tube(path, 0.025, "rubber", sides=3, bend=0)
        for q in path[1:-1]:
            p.ball((q.x, q.y - 0.12, q.z), 0.13, "glow", detail=1, tint=LAMPLIGHT)
    moves("Trader far", (0, 0, 0), "grow from 0.1 to 1 over the last third of the flight; sway z +-1 degree")
    return p


# ---- What there is ----------------------------------------------------------------------------------------------

PARTS = {
    "Quay deck": deck, "Quay rails": rails, "Quay gate": gate, "Crate rack": crate_rack, "Long cradles": long_cradles,
    "Boat roof": boat_roof, "Quay lamps": lamp_parts, "Lamp string": lamp_string, "Quay goods": goods, "Boat ladder": mooring_line,
    "Ship stern": ship_stern, "Ship hull": ship_hull, "Propellers": propellers, "Ship rudder": rudder, "Stern lantern": stern_lantern, "Stern doors": stern_doors,
    "Prow": prow, "Prow lantern": prow_lantern,
    "Rowing boat": rowing_boat, "Tug": tug, "Tug smoke": puff, "Junk": sloop, "Balloon boat": balloon, "Gantry": gantry, "Gantry hook": hook,
    "Town rock": town_rock, "Town houses low": town_low, "Town houses high": town_high, "Lighthouse": lighthouse, "Lighthouse beam": beam,
    "Boardwalk": boardwalk, "Far wharf": far_wharf, "Harbour mouth": harbour_mouth, "Cloud sea": cloud_sea, "Light streams": streams,
    "Drift buoy": drift_buoy, "Leviathan": leviathan, "Tree rock": tree_rock, "Lost cargo": lost_cargo, "Passing ship": passing_ship,
    "Cloud bank": cloud_bank, "Cloud scrap": cloud_small, "Light ribbon": light_ribbon,
    "Harbour far": harbour_far, "Trader far": trader_far,
}

QUAY = ["Quay deck", "Quay rails", "Quay gate", "Crate rack", "Long cradles", "Boat roof", "Quay lamps", "Lamp string", "Quay goods", "Boat ladder", "Rowing boat"]
SHIP = ["Ship stern", "Ship hull", "Propellers", "Ship rudder", "Stern lantern"]
BOW = ["Prow", "Prow lantern"]
VIEW = ["Tug", "Tug smoke", "Junk", "Balloon boat", "Gantry", "Gantry hook", "Town rock", "Town houses low", "Town houses high", "Lighthouse",
        "Boardwalk", "Far wharf", "Harbour mouth", "Cloud sea", "Light streams"]
HARBOUR = QUAY + SHIP + ["Stern doors"] + BOW + VIEW

# (model, where, turn, scale). Slide the lot towards +z and wrap at 40 m: copies stand
# 40 m apart, so the wrap cannot be seen. x > 0 is the bay window's side.
LOOP_LENGTH = 40.0
FLIGHT_LOOP = [
    # The bay window's side: near things to look at, cloud behind and under them.
    ("Drift buoy", (5.4, 0.2, 2.5), (6, 20, -8), 1.0),
    ("Lost cargo", (6.9, 0.9, 11.5), (0, 70, 0), 1.0),
    ("Tree rock", (12.0, -0.9, 20.0), (0, 60, 0), 1.0),
    ("Passing ship", (15.5, -0.6, 32.0), (0, 0, 0), 1.0),
    ("Cloud scrap", (8.5, -1.5, 26.5), (0, 0, 0), 0.9),
    ("Cloud scrap", (11.5, 2.6, 38.0), (0, 180, 0), 0.9),
    ("Cloud bank", (13.5, -3.1, 7.0), (0, 0, 0), 1.3),
    ("Cloud bank", (24.0, -4.4, 20.0), (0, 180, 0), 2.1),
    ("Cloud bank", (22.0, -4.0, 37.0), (0, 10, 0), 1.8),
    # The other side is only seen past the prow.
    ("Drift buoy", (-8.5, -1.4, 15.0), (-8, 200, 6), 1.0),
    ("Cloud bank", (-13.0, -4.6, 28.0), (0, 180, 0), 1.4),
    ("Tree rock", (-17.0, 2.4, 4.0), (0, 230, 0), 0.9),
    ("Light ribbon", (4.2, -2.6, 0.0), (0, 0, 0), 1.0),
    ("Light ribbon", (-4.6, -3.0, 0.0), (0, 180, 0), 1.0),
]
# Once in a flight, not in the loop: it overtakes slowly on the bay window's side.
LEVIATHAN_PASS = ((15.0, -1.2, 45.0), (15.0, -0.4, -60.0))
HARBOUR_FAR_AT = ((0, -4.0, 70.0), (0, 180, 0))
TRADER_FAR_AT = ((9.5, 1.0, -90.0), (0, 186, 0))
