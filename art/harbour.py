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
from kit import Part, arc, round_rect, turned, TO_BLENDER  # noqa: F401
import bmesh
from mathutils import Matrix, Vector
from mathutils import noise as mnoise

kit.WORN.setdefault("cloud", ((0.5, 0.5, 0.5), 0.0, 0.1))
del kit.WORN["cloud"]  # cloud never wears

ROPE = (1.45, 1.12, 0.72)       # on canvas
TAR = (0.55, 0.42, 0.32)        # old tarred rope
GREY = (0.78, 0.80, 0.84)       # wood that has stood outside
SILVER = (1.05, 1.08, 1.12)     # wood that has stood outside for longer
LAMPLIGHT = (1.0, 0.60, 0.26)
WINDOWS = (0.95, 0.55, 0.22)
STREAM = (0.10, 0.34, 0.36)

SEA = -2.6                      # where the cloud-sea lies, in the ship's metres
EDGE = 2.62                     # half the pier
PIER_FROM, PIER_TO = 8.24, 13.46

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
    """Cloth: fn(u, v) gives a point. It has two sides, because the game draws only fronts."""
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
            fr.append(b.verts.new(grid[j][i] + n * thick / 2))
            ba.append(b.verts.new(grid[j][i] - n * thick / 2))
        front.append(fr)
        back.append(ba)
    for j in range(nv):
        for i in range(nu):
            b.faces.new((front[j][i], front[j][i + 1], front[j + 1][i + 1], front[j + 1][i]))
            b.faces.new((back[j][i], back[j + 1][i], back[j + 1][i + 1], back[j][i + 1]))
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


def log(p, x, z, low, high, r, surface="wood_dark", sides=10, tint=GREY, lean=(0, 0), cap=None):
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
    loft(p, rings, surface, grain=1, bevel=0.012, tint=tint)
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
    with p.at((0.05, ROOF_Y, ROOF_Z), (0, 90, 181.6)):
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
    for i, (x, turn) in enumerate(((1.62, 62), (1.70, 84))):
        boot(p, (x, 0, 12.34 + i * 0.05), turn, 0 if i else 0)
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
    with p.at(at, (0, yaw, lean)):
        rings = []
        for y, back, front, half in ((0.0, -0.050, 0.170, 0.046), (0.030, -0.055, 0.180, 0.050), (0.070, -0.055, 0.155, 0.048), (0.105, -0.052, 0.085, 0.044), (0.150, -0.050, 0.055, 0.044), (0.27, -0.058, 0.060, 0.052), (0.285, -0.060, 0.062, 0.055)):
            mid, reach = (back + front) / 2, (front - back) / 2
            rings.append([(math.cos(t) * half, y, mid + math.sin(t) * reach) for t in (2 * math.pi * k / 10 for k in range(10))])
        loft(p, rings, "leather", tint=(0.75, 0.7, 0.7))
        p.slab([(math.cos(t) * 0.049, 0.062 + math.sin(t) * 0.122) for t in (2 * math.pi * k / 12 for k in range(12))], 0.020, "rubber", at=(0, 0.022, 0), turn=(90, 0, 0), bevel=0.003)
        p.box((0, 0.27, -0.065), (0.018, 0.06, 0.008), "leather", bevel=0)


def bucket(p, at):
    """The catch: three small stars, still going."""
    with p.at(at, (0, 30, 0)):
        p.lathe((0, 0, 0), [(0, 0), (0.092, 0), (0.128, 0.22), (0.135, 0.225), (0.128, 0.232), (0.120, 0.222), (0.110, 0.15), (0, 0.145)], "steel", sides=14, bevel=0)
        p.lathe((0, 0.07, 0), [(0.103, -0.008), (0.110, 0), (0.106, 0.010)], "steel", sides=14, bevel=0)
        p.tube([(-0.130, 0.215, 0), (-0.12, 0.12, 0.13), (0.0, 0.085, 0.175), (0.12, 0.12, 0.13), (0.130, 0.215, 0)], 0.0045, "iron", sides=5, bend=0.1)
        for x, z, s, turn in ((0.02, 0.03, 0.055, (62, 10, 8)), (-0.045, -0.02, 0.045, (80, 50, 0)), (0.045, -0.050, 0.040, (70, -40, 12))):
            star(p, (x, 0.185, z), s, turn)


def star(p, at, size, turn, tint=(0.62, 0.95, 0.80), thick=0.4):
    b = bmesh.new()
    ring = [b.verts.new((math.cos(math.radians(90 + 36 * k)) * size * (1 if k % 2 == 0 else 0.48), math.sin(math.radians(90 + 36 * k)) * size * (1 if k % 2 == 0 else 0.48), 0)) for k in range(10)]
    top, low = b.verts.new((0, 0, size * thick)), b.verts.new((0, 0, -size * thick))
    for k in range(10):
        b.faces.new((ring[k], ring[(k + 1) % 10], top))
        b.faces.new((ring[(k + 1) % 10], ring[k], low))
    p.add(b, "glow", bevel=0, smooth=10, tint=tint, m=kit.place(at, turn))


exec(open(__file__.replace("harbour.py", "harbour_ship.py")).read()) if False else None
