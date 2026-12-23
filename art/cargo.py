"""What the crew hauls, what it hauls it for, and the toys that stand for both.

Goods are made around (0, 0, 0) and carried in the hands, so they are seen from
40 cm. There are two of each kind, `<Kind> 0` and `<Kind> 1`: one outline, two lives.
Every good is a dict of Parts:

  Body      always shown
  Whole     what breaking takes away (only some have it): hide it when Ruined shows
  Heart     the cryo core's sleeper, for the game to make breathe: hide it when Ruined shows
  Scuffed   laid over the body once it has been knocked about
  Ruined    laid over the body when it is spoiled (instead of Scuffed)

Prizes face +z. `gap(i)` is the hole in the cabin wall that prize i fills.
"""

import math

import kit
from kit import Part, arc, round_rect
import bpy
import bmesh
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

ORANGE = (1.0, 0.42, 0.045)  # "put your hand here", and nothing else
kit.WORN.update({"cotton": ((0.42, 0.36, 0.28), 0.0, 0.1), "frost": ((0.93, 0.97, 1.0), 0.0, 0.85),
                 "painted": ((0.52, 0.36, 0.21), 0.0, 0.3), "chalk": ((0.64, 0.60, 0.55), 0.0, 0.3)})

# Vertex colours stop at 1 in the game. To be lighter than a surface, use its pale twin.
PALE = {"stone": ("chalk", (0.318, 0.331, 0.389)), "wood_dark": ("wood", (0.222, 0.231, 0.279)), "leaf": ("foliage", (0.155, 0.442, 0.119))}


# ---- Modelling clay: shapes as distances, for whatever a lathe can't do -----------------
# A field takes an (n, 3) array of points and gives n distances, negative inside.


def _turned(P, c, turn):
    q = P - np.array(c)
    if turn != (0, 0, 0):
        q = q @ np.array(kit.turned(turn).to_3x3())
    return q


def ell(P, c, r, turn=(0, 0, 0)):
    q = _turned(P, c, turn)
    r = np.array(r)
    k = np.linalg.norm(q / r, axis=1)
    g = np.linalg.norm(q / (r * r), axis=1)
    return k * (k - 1) / np.maximum(g, 1e-9)


def cap(P, a, b, ra, rb=None):
    a, b = np.array(a, float), np.array(b, float)
    rb = ra if rb is None else rb
    ab = b - a
    t = np.clip((P - a) @ ab / max(ab @ ab, 1e-12), 0, 1)
    return np.linalg.norm(P - a - t[:, None] * ab, axis=1) - (ra + (rb - ra) * t)


def chain(P, points, radii, k=0.01):
    d = None
    for (a, ra), (b, rb) in zip(list(zip(points, radii)), list(zip(points, radii))[1:]):
        e = cap(P, a, b, ra, rb)
        d = e if d is None else smin(d, e, k)
    return d


def block(P, c, half, r=0.01, turn=(0, 0, 0)):
    q = np.abs(_turned(P, c, turn)) - (np.array(half) - r)
    return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(axis=1), 0) - r


def disc(P, c, radius, half, r=0.005, turn=(0, 0, 0)):
    """A round-edged drum standing on its own y."""
    q = _turned(P, c, turn)
    d = np.stack([np.hypot(q[:, 0], q[:, 2]) - radius + r, np.abs(q[:, 1]) - half + r], 1)
    return np.linalg.norm(np.maximum(d, 0), axis=1) + np.minimum(d.max(axis=1), 0) - r


def ring(P, c, R, r, turn=(0, 0, 0)):
    q = _turned(P, c, turn)
    return np.hypot(np.hypot(q[:, 0], q[:, 2]) - R, q[:, 1]) - r


def smin(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b + (a - b) * h - k * h * (1 - h)


def smax(a, b, k):
    return -smin(-a, -b, k)


def _nets(field, low, high, step):
    low = np.array(low, float)
    n = np.maximum(3, np.ceil((np.array(high) - low) / step).astype(int) + 1)
    axes = [low[i] + np.arange(n[i]) * step for i in range(3)]
    P = np.stack(np.meshgrid(*axes, indexing="ij"), -1).reshape(-1, 3)
    v = field(P).reshape(n)
    v = np.where(v == 0, 1e-9, v)
    s = v < 0
    cells = n - 1
    total, count = np.zeros((*cells, 3)), np.zeros(cells)
    for a in range(3):
        b, c = [i for i in range(3) if i != a]
        for i in (0, 1):
            for j in (0, 1):
                cut = [None] * 3
                cut[a], cut[b], cut[c] = slice(0, -1), slice(i, n[b] - 1 + i), slice(j, n[c] - 1 + j)
                up = list(cut)
                up[a] = slice(1, None)
                v0, v1 = v[tuple(cut)], v[tuple(up)]
                cross = (v0 < 0) != (v1 < 0)
                t = np.where(cross, v0 / np.where(cross, v0 - v1, 1), 0)
                where = np.zeros(3)
                where[b], where[c] = i, j
                p = np.broadcast_to(where, (*cells, 3)).copy()
                p[..., a] = t
                total += p * cross[..., None]
                count += cross
    has = count > 0
    index = np.full(cells, -1)
    index[has] = np.arange(has.sum())
    corner = np.stack(np.nonzero(has), 1)
    points = low + (corner + total[has] / count[has][:, None]) * step
    quads = []
    for a in range(3):
        b, c = (a + 1) % 3, (a + 2) % 3
        take = [slice(None)] * 3
        take[a] = slice(0, -1)
        up = [slice(None)] * 3
        up[a] = slice(1, None)
        s0, s1 = s[tuple(take)], s[tuple(up)]
        where = np.stack(np.nonzero(s0 != s1), 1)
        where = where[(where[:, b] > 0) & (where[:, b] < n[b] - 1) & (where[:, c] > 0) & (where[:, c] < n[c] - 1)]
        inside = s0[tuple(where.T)]
        around = []
        for db, dc in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
            w = where.copy()
            w[:, b] += db
            w[:, c] += dc
            around.append(index[tuple(w.T)])
        q = np.stack(around, 1)
        q[~inside] = q[~inside][:, ::-1]
        quads.append(q)
    return points, np.concatenate(quads)


def _settle(field, X, times=2):
    """Slide points onto the surface."""
    e = 1e-4
    for _ in range(times):
        d = field(X)
        g = np.stack([(field(X + np.eye(3)[i] * e) - field(X - np.eye(3)[i] * e)) / (2 * e) for i in range(3)], 1)
        X = X - np.clip(d / np.maximum((g * g).sum(1), 0.05), -0.01, 0.01)[:, None] * g
    return X


def sculpt(p, field, low, high, surface, tris=800, step=0.006, paint=None, rub=0.0, **how):
    """Clay to triangles. `paint(P)` gives colours to multiply by; `rub` wears what sticks out."""
    points, quads = _nets(field, low, high, step)
    points = _settle(field, points)
    mesh = bpy.data.meshes.new("clay")
    mesh.from_pydata(points.tolist(), [], quads.tolist())
    thing = bpy.data.objects.new("clay", mesh)
    bpy.context.scene.collection.objects.link(thing)
    ratio = tris / max(1, 2 * len(quads))
    if ratio < 1:
        less = thing.modifiers.new("Less", "DECIMATE")
        less.ratio = ratio
    seen = thing.evaluated_get(bpy.context.evaluated_depsgraph_get())
    b = bmesh.new()
    b.from_mesh(seen.to_mesh())
    bpy.data.objects.remove(thing)
    bpy.data.meshes.remove(mesh)
    X = _settle(field, np.array([v.co[:] for v in b.verts]), 1)
    for v, x in zip(b.verts, X):
        v.co = x
    if paint:
        _cut_in(b, paint)
        b.verts.index_update()
        X = np.array([v.co[:] for v in b.verts])
    b.normal_update()
    how.setdefault("bevel", 0)
    how.setdefault("smooth", 85)
    return clay(p, b, surface, X, paint, rub, field, **how)


def _cut_in(b, paint, few=14):
    """Split triangles where two paints meet, so that the line is a brush's and not a blur."""
    def looks(points):
        return [tuple(round(float(c), 3) for c in row) for row in paint(np.array(points))]

    if len(set(looks([v.co[:] for v in b.verts]))) > few:
        return  # a real gradient
    for _ in range(2):
        b.verts.ensure_lookup_table()
        b.verts.index_update()
        side = looks([v.co[:] for v in b.verts])
        edges = [e for e in b.edges if side[e.verts[0].index] != side[e.verts[1].index]]
        if not edges:
            return
        lo = np.array([e.verts[0].co[:] for e in edges])
        hi = np.array([e.verts[1].co[:] for e in edges])
        first = [side[e.verts[0].index] for e in edges]
        t0, t1 = np.zeros(len(edges)), np.ones(len(edges))
        for _ in range(9):
            t = (t0 + t1) / 2
            same = np.array([a == c for a, c in zip(looks(lo + (hi - lo) * t[:, None]), first)])
            t0, t1 = np.where(same, t, t0), np.where(same, t1, t)
        t = (t0 + t1) / 2
        new = []
        for e, k in zip(edges, t):
            if 0.06 < k < 0.94:
                new.append(bmesh.utils.edge_split(e, e.verts[0], float(k))[1])
        if new:
            bmesh.ops.connect_verts(b, verts=new)
            bmesh.ops.triangulate(b, faces=[f for f in b.faces if len(f.verts) > 3])


def clay(p, b, surface, X, paint=None, rub=0.0, field=None, **how):
    twice, seen = [], set()
    for f in b.faces:
        key = frozenset(v.index for v in f.verts)
        if key in seen:
            twice.append(f)
        seen.add(key)
    for f in twice:
        b.faces.remove(f)
    colours = paint(X) if paint else None
    flat = None
    if colours is not None and len({tuple(np.round(c, 3)) for c in colours}) <= 14:
        flat = paint(np.array([f.calc_center_median()[:] for f in b.faces]))
    bulge = None
    if rub and field:
        # How much of a small ball round the point is empty: more on edges.
        n = np.array([v.normal[:] for v in b.verts])
        bulge = np.clip(field(X - n * 0.012) / -0.012, 0, 1)
        bulge = np.clip((0.90 - bulge) * 2.2, 0, 1) * rub
    b.verts.index_update()
    before = len(p.bm.faces)
    b.verts.ensure_lookup_table()
    order = [[l.vert.index for l in f.loops] for f in b.faces]
    p.add(b, surface, **how)
    p.bm.faces.ensure_lookup_table()
    fresh = p.bm.faces[before:]
    if (colours is not None or bulge is not None) and len(fresh) == len(order):
        for at_, (f, ids) in enumerate(zip(fresh, order)):
            loops = list(f.loops)
            flip = p.origin.determinant() < 0
            for l, i in zip(loops, reversed(ids) if flip else ids):
                c = l[p.colour]
                k = flat[at_] if flat is not None else colours[i] if colours is not None else (1, 1, 1)
                l[p.colour] = (c[0] * k[0], c[1] * k[1], c[2] * k[2], c[3] if bulge is None else min(1, c[3] + bulge[i]))
    return fresh


def resurface(p, faces, where, surface):
    """Give some of a sculpture's faces another surface: `where(P)` says which, by their middles."""
    index = p._index(surface)
    for f, yes in zip(faces, where(np.array([f.calc_center_median()[:] for f in faces]))):
        if yes:
            f.material_index = index


def whole(p):
    p.bm.normal_update()
    bmesh.ops.triangulate(p.bm, faces=[f for f in p.bm.faces if len(f.verts) > 4], ngon_method="EAR_CLIP")


def done(p, reach, strength=0.8, rays=28, others=()):
    """Cut up faces with many corners here, so that no importer has to guess how, then shade."""
    whole(p)
    for f in p.bm.faces:
        name = p.surfaces[f.material_index]
        if max(max(l[p.colour][:3]) for l in f.loops) > 1.09 and name in PALE:
            twin, k = PALE[name]
            f.material_index = p._index(twin)
            for l in f.loops:
                c = l[p.colour]
                l[p.colour] = (c[0] * k[0], c[1] * k[1], c[2] * k[2], c[3])
        for l in f.loops:
            c = l[p.colour]
            l[p.colour] = (min(1, c[0]), min(1, c[1]), min(1, c[2]), c[3])
    p.shade(reach=reach, strength=strength, rays=rays, others=others)
    return p


def coat(P, base, *spots):
    """Colours for `paint`: a base, then (where, colour) laid over it."""
    out = np.tile(np.array(base, float), (len(P), 1))
    for where, colour in spots:
        out[where] = colour
    return out


# ---- Rope, straps, knots ------------------------------------------------------------------


def _walk(points, step, closed=False):
    """Even steps along a line."""
    pts = [Vector(q) for q in points]
    if closed:
        pts.append(pts[0])
    runs = [(b - a).length for a, b in zip(pts, pts[1:])]
    total = sum(runs)
    count = max(2, round(total / step))
    out, i, done = [], 0, 0.0
    for k in range(count if closed else count + 1):
        want = total * k / count
        while i < len(runs) - 1 and done + runs[i] < want:
            done += runs[i]
            i += 1
        out.append(pts[i].lerp(pts[i + 1], min(1, (want - done) / max(runs[i], 1e-9))))
    return out


def rope(p, points, r, tint=(1, 1, 1), surface="cotton", bend=0.04, closed=False, step=None, fray=False, **how):
    """Laid rope: three strands you can see going round."""
    step = step or r * 1.4
    turn = min(1.0, 0.42 * step / r)
    path = _walk(kit.rounded([Vector(q) for q in points], bend, 5, closed), step, closed)
    b = bmesh.new()
    rings, up = [], None
    n = len(path)
    for i, q in enumerate(path):
        before = path[i - 1] if i or closed else q
        after = path[(i + 1) % n] if i + 1 < n or closed else q
        along = (after - before).normalized()
        up = along.orthogonal().normalized() if up is None else up
        side = along.cross(up)
        side = side.normalized() if side.length > 1e-4 else along.orthogonal().normalized()
        up = side.cross(along).normalized()
        big = 1.0 if not (fray and i == n - 1) else 1.6
        rings.append([b.verts.new(q + (side * math.cos(t) + up * math.sin(t)) * r * big * (1.08 if k % 2 else 0.74))
                      for k, t in ((k, math.pi * k / 3 + i * turn) for k in range(6))])
    for low, high in list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else []):
        for k in range(6):
            b.faces.new((low[k], low[(k + 1) % 6], high[(k + 1) % 6], high[k]))
    if not closed:
        b.faces.new(list(reversed(rings[0])))
        b.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    how.setdefault("smooth", 75)
    p.add(b, surface, tint=tint, bevel=0, **how)


def knot(p, at, r, size, turn=(0, 0, 0), tint=(1, 1, 1), surface="cotton"):
    """An overhand knot, pulled tight."""
    with p.at(at, turn):
        pts = []
        for i in range(18):
            t = 2 * math.pi * i / 18
            pts.append(((math.sin(t) + 2 * math.sin(2 * t)) * size / 3, (math.cos(t) - 2 * math.cos(2 * t)) * size / 3,
                        -math.sin(3 * t) * size * 0.36))
        p.tube(pts, r, surface, sides=5, bend=0, closed=True, tint=tint, smooth=80)


def ribbon(p, points, wide, thick, surface, side=(0, 0, 1), closed=False, step=0.03, bend=0.03, **how):
    """A strap: flat, following a line, its width along `side`."""
    path = _walk(kit.rounded([Vector(q) for q in points], bend, 4, closed), step, closed)
    s = Vector(side).normalized()
    b = bmesh.new()
    rings, n = [], len(path)
    for i, q in enumerate(path):
        before = path[i - 1] if i or closed else q
        after = path[(i + 1) % n] if i + 1 < n or closed else q
        along = (after - before).normalized()
        w = (s - along * s.dot(along)).normalized()
        up = along.cross(w)
        rings.append([b.verts.new(q + w * x * wide / 2 + up * y * thick / 2) for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))])
    for low, high in list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else []):
        for k in range(4):
            b.faces.new((low[k], low[(k + 1) % 4], high[(k + 1) % 4], high[k]))
    if not closed:
        b.faces.new(list(reversed(rings[0])))
        b.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    how.setdefault("bevel", 0)
    how.setdefault("smooth", 40)
    p.add(b, surface, **how)


def belt_line(p, x, slack=0.0, axis=0):
    """The line a rope takes when pulled tight round everything in `p` at x."""
    hits = []
    u, v = [i for i in range(3) if i != axis]
    for e in p.bm.edges:
        a, b = e.verts[0].co, e.verts[1].co
        if (a[axis] - x) * (b[axis] - x) < 0:
            c = a.lerp(b, (x - a[axis]) / (b[axis] - a[axis]))
            hits.append((c[u], c[v]))
    hits = sorted(set((round(a, 4), round(b, 4)) for a, b in hits))

    def half(points):
        out = []
        for q in points:
            while len(out) > 1 and (out[-1][0] - out[-2][0]) * (q[1] - out[-2][1]) - (out[-1][1] - out[-2][1]) * (q[0] - out[-2][0]) <= 0:
                out.pop()
            out.append(q)
        return out[:-1]

    hull = half(hits) + half(hits[::-1])
    mid = (sum(q[0] for q in hull) / len(hull), sum(q[1] for q in hull) / len(hull))
    out = []
    for q in hull:
        d = math.hypot(q[0] - mid[0], q[1] - mid[1])
        g = 1 + slack / max(d, 1e-6)
        c = [0.0, 0.0, 0.0]
        c[axis], c[u], c[v] = x, mid[0] + (q[0] - mid[0]) * g, mid[1] + (q[1] - mid[1]) * g
        if not out or (Vector(c) - out[-1]).length > 0.012:
            out.append(Vector(c))
    return out


# ---- Marks laid on a body --------------------------------------------------------------------


class Skin:
    """Where a body's surface is, so that marks can follow it."""

    def __init__(self, *parts):
        for q in parts:
            q.bm.normal_update()
        self.trees = [BVHTree.FromBMesh(q.bm) for q in parts]

    def hit(self, at, way, reach=1.0):
        way = Vector(way).normalized()
        best = None
        for tree in self.trees:
            h = tree.ray_cast(Vector(at) - way * reach, way, reach * 2)
            if h[0] is not None and (best is None or h[3] < best[2]):
                best = (h[0], h[1], h[3])
        return best

    def lay(self, at, way, lift, fallback=None):
        h = self.hit(at, way)
        if h is None:
            return fallback
        return h[0] - Vector(way).normalized() * lift


def streak(p, skin, points, way, wide, surface, tint=(1, 1, 1), lift=0.002, step=0.010, ragged=0.35, **how):
    """A crack or a scrape: a ribbon on the surface, seen looking along `way`."""
    r = p.random
    way = Vector(way).normalized()
    path = _walk(points, step)
    n, deep, runs = len(path), None, [[]]
    for i, q in enumerate(path):
        t = i / (n - 1)
        along = (path[min(n - 1, i + 1)] - path[max(0, i - 1)]).normalized()
        side = way.cross(along).normalized()
        w = (wide(t) if callable(wide) else wide * min(1, 5 * t + 0.15, 5 * (1 - t) + 0.15)) * r.uniform(1 - ragged, 1 + ragged) / 2
        a, c = skin.lay(q - side * w, way, lift), skin.lay(q + side * w, way, lift)
        lost = a is None or c is None or abs((a - c).dot(way)) > w * 3 + 0.006
        if lost or (deep is not None and abs((a - deep).dot(way)) > step * 1.6 + 0.004):
            runs.append([])
        deep = None if lost else a
        if not lost:
            runs[-1].append((a, c))
    b = bmesh.new()
    for run in runs:
        if len(run) < 4:
            continue  # a crumb, not a mark
        pairs = [(b.verts.new(a), b.verts.new(c)) for a, c in run]
        for (a0, c0), (a1, c1) in zip(pairs, pairs[1:]):
            b.faces.new((a0, a1, c1, c0))
    _face(b, way)
    if b.faces:
        how.setdefault("smooth", 180)
        p.add(b, surface, tint=tint, bevel=0, **how)
    else:
        b.free()


def _face(b, way):
    b.normal_update()
    for f in b.faces:
        if f.normal.dot(way) > 0:
            f.normal_flip()
    for v in [v for v in b.verts if not v.link_faces]:
        b.verts.remove(v)
    b.normal_update()


def stain(p, skin, at, way, radius, surface, tint=(1, 1, 1), lift=0.0015, squash=(1, 1), ragged=0.3, sides=12, rings=2, dome=0.0, spin=0.0, **how):
    """A ragged patch on the surface: missing paint, frost, soot, spilled flour (with `dome`)."""
    r = p.random
    way = Vector(way).normalized()
    u = way.cross(Vector((0, 1, 0)) if abs(way.y) < 0.9 else Vector((1, 0, 0))).normalized()
    v = u.cross(way)
    u, v = u * math.cos(spin) + v * math.sin(spin), v * math.cos(spin) - u * math.sin(spin)
    at = Vector(at)
    b = bmesh.new()
    mid = skin.lay(at, way, lift + dome)
    if mid is None:
        b.free()
        return
    edge = [r.uniform(1 - ragged, 1 + ragged) for _ in range(sides)]
    layers = [[b.verts.new(mid)] * sides]
    for k in range(1, rings + 1):
        t = k / rings
        line = []
        for i in range(sides):
            a = 2 * math.pi * i / sides
            q = at + (u * math.cos(a) * squash[0] + v * math.sin(a) * squash[1]) * radius * t * (1 + (edge[i] - 1) * t)
            h = skin.lay(q, way, lift + dome * (1 - t * t))
            if h is None or abs((h - mid).dot(way)) > radius * 0.75 + 0.008:
                line.append(None)
            else:
                line.append(b.verts.new(h))
        layers.append(line)
    for low, high in zip(layers, layers[1:]):
        for i in range(sides):
            j = (i + 1) % sides
            f = [low[i], high[i], high[j], low[j]]
            f = [x for k, x in enumerate(f) if x is not None and x not in f[:k]]
            if len(f) > 2:
                try:
                    b.faces.new(f)
                except ValueError:
                    pass
    _face(b, way)
    how.setdefault("smooth", 180)
    if b.faces:
        p.add(b, surface, tint=tint, bevel=0, **how)
    else:
        b.free()


def zigzag(r, a, b, bends, sway):
    """A crack's line between two points, swaying across the way it goes and in y."""
    a, b = Vector(a), Vector(b)
    along = (b - a).normalized()
    side = along.orthogonal().normalized() if abs(along.y) > 0.9 else along.cross(Vector((0, 0, 1)) if abs(along.z) < 0.7 else Vector((1, 0, 0))).normalized()
    out = [a]
    for i in range(1, bends):
        out.append(a.lerp(b, i / bends) + side * sway * (1 if i % 2 else -1) * r.uniform(0.4, 1.0))
    return out + [b]


def crack(p, skin, points, way, wide, dark="rubber", pale=(0.86, 0.80, 0.70), edge=1.0, **how):
    """Black inside, pale where it broke: it has to read on light and dark things alike."""
    if pale:
        streak(p, skin, points, way, lambda t: wide * (0.5 + 1.6 * math.sin(math.pi * min(1, t * 0.94 + 0.06))) * edge, "white", pale, lift=0.0016, ragged=0.4)
    streak(p, skin, points, way, lambda t: wide * (0.12 + math.sin(math.pi * min(1, t * 0.94 + 0.06))), dark, (0.3, 0.3, 0.3), lift=0.0032, ragged=0.35)


def scrapes(p, skin, at, way, long, slope, count=3, wide=0.009, tint=(0.74, 0.70, 0.62), surface="white", dark=True):
    """Something hard dragged past: near-parallel lines, each a little shorter."""
    r = p.random
    way = Vector(way).normalized()
    u = way.cross(Vector((0, 1, 0)) if abs(way.y) < 0.9 else Vector((1, 0, 0))).normalized()
    v = u.cross(way)
    a = math.radians(slope)
    d, s = u * math.cos(a) + v * math.sin(a), v * math.cos(a) - u * math.sin(a)
    for i in range(count):
        l = long * r.uniform(0.55, 1.0)
        c = Vector(at) + s * (i - (count - 1) / 2) * wide * r.uniform(1.7, 2.9) + d * r.uniform(-0.25, 0.25) * long
        lean = s * r.uniform(-0.10, 0.10) * l
        line = [c - d * l / 2 - lean, c + s * r.uniform(-0.3, 0.3) * wide, c + d * l / 2 + lean]
        thin = wide * r.uniform(0.45, 1.05)
        if dark:
            streak(p, skin, [q - s * wide * 0.5 for q in line], way, wide * 1.3, "rubber", (0.45, 0.42, 0.40), lift=0.0015)
        streak(p, skin, line, way, thin, surface, tint, lift=0.0028)


# ---- Small things used more than once -----------------------------------------------------------


def nail(p, at, normal, surface="iron", radius=0.006):
    p.rivets([at], normal, surface, radius, 4)


def leaf(p, base, way, long, wide, droop=0.3, tint=(1, 1, 1), surface="leaf", cup=0.25, steps=4, up=(0, 1, 0)):
    """One leaf, both sides, folded along its rib and hanging by its own weight."""
    d = Vector(way).normalized()
    u = Vector(up)
    s = d.cross(u)
    s = s.normalized() if s.length > 1e-3 else d.orthogonal().normalized()
    n = s.cross(d).normalized()
    for face in (1, -1):
        b = bmesh.new()
        rows = []
        for i in range(steps + 1):
            t = i / steps
            w = wide / 2 * (math.sin(math.pi * min(1, t * 0.86 + 0.09)) ** 0.8) * (1 if i < steps else 0.0)
            c = Vector(base) + d * long * t - u * droop * long * t * t + n * 0.0008 * face
            if w < 1e-4:
                rows.append([b.verts.new(c)] * 3)
            else:
                lift = n * cup * w
                rows.append([b.verts.new(c - s * w + lift), b.verts.new(c), b.verts.new(c + s * w + lift)])
        for low, high in zip(rows, rows[1:]):
            for k in (0, 1):
                f = [low[k], low[k + 1], high[k + 1], high[k]]
                f = [x for i, x in enumerate(f) if x not in f[:i]]
                if len(f) > 2:
                    b.faces.new(f if face > 0 else list(reversed(f)))
        g = 1.0 if face > 0 else 0.82
        p.add(b, surface, tint=tuple(c * g for c in tint), bevel=0, smooth=25, grain=2)


def patch(p, skin, at, way, w, h, surface, tint=(1, 1, 1), spin=0.0, stitch=(0.9, 0.86, 0.75), thick=0.003, n=3):
    """A mend: a square of something else, sewn or riveted on."""
    way = Vector(way).normalized()
    u = way.cross(Vector((0, 1, 0)) if abs(way.y) < 0.9 else Vector((1, 0, 0))).normalized()
    v = u.cross(way)
    u, v = u * math.cos(spin) + v * math.sin(spin), v * math.cos(spin) - u * math.sin(spin)
    b = bmesh.new()
    grid = []
    for j in range(n + 1):
        line = []
        for i in range(n + 1):
            q = Vector(at) + u * (i / n - 0.5) * w + v * (j / n - 0.5) * h
            s = skin.lay(q, way, thick)
            line.append(b.verts.new(s if s is not None else q))
        grid.append(line)
    for j in range(n):
        for i in range(n):
            b.faces.new((grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]))
    _face(b, way)
    p.add(b, surface, tint=tint, bevel=0, smooth=180)
    if stitch:
        for k in range(4):
            for i in range(4):
                t = (i + 0.5) / 4 - 0.5
                x, y = ((t * w, h / 2), (w / 2, t * h), (t * w, -h / 2), (-w / 2, t * h))[k]
                out = v if k % 2 == 0 else u
                sign = 1 if k < 2 else -1
                a = skin.lay(Vector(at) + u * x + v * y - out * 0.006 * sign, way, thick + 0.0015)
                c = skin.lay(Vector(at) + u * x + v * y + out * 0.005 * sign, way, 0.0015)
                if a and c:
                    p.tube([a, c], 0.0016, "cotton", sides=3, bend=0, tint=stitch)


def dial(p, at, turn, radius, needle, rim="brass", hot=(0.72, 1.0)):
    with p.at(at, turn):
        p.lathe((0, 0, 0), [(0, -0.014), (radius * 1.1, -0.012), (radius * 1.2, 0.002), (radius * 1.12, 0.009), (radius * 0.98, 0.010), (radius * 0.95, 0.004)],
                rim, sides=14, bevel=0)
        p.rod((0, 0.002, 0), radius * 0.98, 0.006, "paper", sides=14, bevel=0)
        for i in range(7):
            t = i / 6
            a = math.radians(-120 + 240 * t)
            with p.at((math.sin(a) * radius * 0.74, 0.0058, math.cos(a) * radius * 0.74), (0, math.degrees(a), 0)):
                red = hot[0] <= t <= hot[1]
                p.box((0, 0, 0), (radius * (0.16 if red else 0.09), 0.001, radius * 0.30), "enamel_red" if red else "iron", bevel=0)
        with p.at((0, 0.008, 0), (0, -120 + 240 * needle, 0)):
            p.box((0, 0, radius * 0.28), (radius * 0.10, 0.002, radius * 0.95), "iron", bevel=0)
            p.rod((0, 0, 0), radius * 0.16, 0.005, rim, sides=6, bevel=0)


# ==== Rations: a slatted crate somebody packed for somebody ===================================

RUST_RED, CREAM = (0.62, 0.20, 0.14), (0.95, 0.88, 0.72)


def rope_handle(p, side, y=0.085, z=0.072, x=0.176, drop=0.028, r=0.0125):
    """A loop through two holes, knotted, worn into a sag where people hold it."""
    s = side
    rope(p, [(s * x, y, -z), (s * (x + 0.020), y + 0.002, -z), (s * (x + 0.022), y - drop, -z * 0.5), (s * (x + 0.022), y - drop, z * 0.5),
             (s * (x + 0.020), y + 0.002, z), (s * x, y, z)], r, ORANGE, bend=0.03, step=0.012)
    for k in (-1, 1):
        p.rod((s * (x + 0.003), y, k * z), r * 1.7, 0.006, "brass", axis="x", sides=8, bevel=0)


def larder(p, painted=None, mended=None, slats=3):
    """The crate itself: posts, slats with gaps, skids. Open at the top."""
    r = p.random
    h, low = 0.180, -0.182
    top = 0.040
    pitch = (top - low) / slats
    for sx in (-1, 1):
        for sz in (-1, 1):
            p.box((sx * (h - 0.026), (low + top) / 2 + 0.012, sz * (h - 0.026)), (0.028, top - low + 0.024, 0.028), "wood_dark", grain=1, bevel=0.004)
        p.box((sx * 0.11, -0.192, 0), (0.045, 0.016, 2 * h - 0.02), "wood_dark", grain=2, bevel=0.004)
    p.box((0, -0.178, 0), (2 * h - 0.02, 0.012, 2 * h - 0.02), "wood_dark", bevel=0)
    p.box((0, -0.075, 0), (2 * h - 0.05, 0.18, 2 * h - 0.05), "soil", bevel=0, tint=(0.8, 0.7, 0.6))
    for face in range(4):
        with p.at((0, 0, 0), (0, face * 90, 0)):
            for i in range(slats):
                y = low + (i + 0.5) * pitch
                long = 2 * h - (0 if face % 2 == 0 else 0.028)
                skew = r.uniform(-0.8, 0.8)
                surface, tint = "wood", (r.uniform(0.9, 1.15),) * 3
                if painted and (face, i) in painted:
                    surface, tint = painted[(face, i)]
                if mended == (face, i):
                    continue
                p.box((0, y, h - 0.006), (long, pitch - 0.013, 0.012), surface, grain=0, bevel=0.003, turn=(0, 0, skew), tint=tint)
                for sx in (-1, 1):
                    nail(p, (sx * (h - 0.028), y + r.uniform(-0.012, 0.012), h), (0, 0, 1))
    # The top slat on the sides, where the rope goes through, is a real board.
    for sx in (-1, 1):
        p.box((sx * (h - 0.005), 0.078, 0), (0.014, 0.075, 0.23), "wood", grain=2, bevel=0.006, tint=(1.05, 1.0, 0.95))
        rope_handle(p, sx)


def straw(p, spots, count, y, tint=(1.0, 0.82, 0.42)):
    r = p.random
    for _ in range(count):
        x, z = r.choice(spots)
        a, l = r.uniform(0, 6.3), r.uniform(0.05, 0.11)
        q = Vector((x + r.uniform(-0.03, 0.03), y + r.uniform(0, 0.015), z + r.uniform(-0.03, 0.03)))
        d = Vector((math.cos(a), r.uniform(-0.15, 0.35), math.sin(a))) * l / 2
        p.tube([q - d, q + Vector((0, 0.008, 0)), q + d], 0.0024, "paper", sides=3, bend=0.02, steps=2, tint=tint)


def sack(p, at, turn, size, tint, tie=(0.62, 0.20, 0.14), stripe=None, tris=460, lean=(0.0, 0.0)):
    """Tied at the neck, its ears flopping, creased where the cord bites."""
    sx, sy, sz = size

    def field(P):
        a = np.arctan2(P[:, 2], P[:, 0])
        d = ell(P, (0, -0.10 * sy, 0), (sx, sy * 0.80, sz))
        d = smin(d, block(P, (0, -0.55 * sy, 0), (sx * 0.86, sy * 0.38, sz * 0.86), 0.03), 0.04)
        nx, nz = lean
        neck = cap(P, (nx * 0.3, 0.45 * sy, nz * 0.3), (nx, 0.92 * sy, nz), sx * 0.42, sx * 0.21)
        d = smin(d, neck, 0.035)
        top = cap(P, (nx, 0.95 * sy, nz), (nx * 1.5, 1.24 * sy, nz * 1.5), sx * 0.17, sx * 0.46)
        fold = np.cos(a * 7 + 1.0) * 0.006
        d = np.minimum(d, top + fold * 1.4)
        near = np.exp(-((P[:, 1] - 0.72 * sy) / (0.36 * sy)) ** 2)
        return d + np.cos(a * 9) * 0.0045 * near + np.sin(P[:, 1] * 60 + P[:, 0] * 45) * 0.0012

    def paint(P):
        spots = [(P[:, 1] > 1.17 * sy, tuple(c * 0.75 for c in tint))]
        if stripe:
            for c in (-0.022, 0.022):
                spots.append((np.abs(P[:, 0] - c - P[:, 1] * 0.05) < 0.0075, stripe))
        return coat(P, tint, *spots)

    with p.at(at, turn):
        sculpt(p, field, (-sx * 1.5, -sy * 1.05, -sz * 1.5), (sx * 1.5, sy * 1.45, sz * 1.5), "cotton", tris, 0.007, paint, rub=0.35)
        nx, nz = lean
        for k in (0, 1):
            y = (0.93 + 0.055 * k) * sy
            rr = sx * 0.215
            p.tube([(nx + rr * math.cos(t), y, nz + rr * math.sin(t)) for t in (i * math.pi / 4 for i in range(8))], 0.0045, "cotton", sides=4, bend=0, closed=True, tint=tie)
        knot(p, (nx, 0.95 * sy, nz + sx * 0.25), 0.004, 0.016, (0, 0, 20), tie)
        for k in (-1, 1):
            p.tube([(nx, 0.94 * sy, nz + sx * 0.26), (nx + k * 0.015, 0.90 * sy, nz + sx * 0.36), (nx + k * 0.022, 0.70 * sy, nz + sx * 0.52)], 0.0032, "cotton", sides=4, tint=tie)


def cheese(p, at, turn, R=0.092, h=0.030):
    """Red wax, one wedge gone, and the teeth of whoever took it."""
    def field(P):
        d = disc(P, (0, 0, 0), R, h, 0.012)
        a = np.degrees(np.arctan2(P[:, 0], P[:, 2]))
        wedge = np.maximum(np.abs(a) - 30, 0) * R * 0.0174 - 0.0
        inside = np.where(np.abs(a) < 30, -np.minimum(30 - np.abs(a), 30) * 0.0174 * np.hypot(P[:, 0], P[:, 2]), wedge)
        d = smax(d, -inside, 0.003)
        for x, y, z, q in ((0.040, 0.010, 0.040, 0.013), (0.030, -0.012, 0.028, 0.009), (-0.034, 0.006, 0.050, 0.012), (-0.020, -0.010, 0.026, 0.008), (0.052, -0.012, 0.070, 0.008)):
            d = smax(d, -(np.linalg.norm(P - np.array((x, y, z)), axis=1) - q), 0.002)
        return d

    def paint(P):
        a = np.degrees(np.arctan2(P[:, 0], P[:, 2]))
        flesh = (np.abs(a) < 36) & (np.hypot(P[:, 0], P[:, 2]) < R - 0.004) & (np.abs(P[:, 1]) < h - 0.002)
        return coat(P, (0.60, 0.10, 0.08), (flesh, (0.98, 0.78, 0.34)))

    with p.at(at, turn):
        sculpt(p, field, (-R - 0.01, -h - 0.01, -R - 0.01), (R + 0.01, h + 0.01, R + 0.01), "white", 460, 0.0055, paint, smooth=40)


def loaf(p, at, turn, size=(0.105, 0.045, 0.048)):
    def cut(P, x, r):
        y = size[1] * math.sqrt(1 - (x / size[0]) ** 2) + 0.003
        return chain(P, [(x - 0.012, y - 0.012, -0.030), (x, y, 0.0), (x + 0.012, y - 0.012, 0.030)], [r * 0.6, r, r * 0.6], 0.004)

    def field(P):
        d = ell(P, (0, 0, 0), size)
        d = smin(d, block(P, (0, -0.018, 0), (size[0] * 0.80, 0.018, size[2] * 0.8), 0.015), 0.02)
        for x in (-0.060, -0.022, 0.016, 0.054):
            d = smax(d, -cut(P, x, 0.0105), 0.004)
        return d

    def paint(P):
        gash = np.zeros(len(P), bool)
        for x in (-0.060, -0.022, 0.016, 0.054):
            gash |= cut(P, x, 0.0125) < 0
        low = P[:, 1] < -0.022
        return coat(P, (0.62, 0.33, 0.13), (low, (0.80, 0.55, 0.28)), (gash, (0.98, 0.84, 0.58)))

    with p.at(at, turn):
        sculpt(p, field, (-size[0] - 0.01, -0.05, -size[2] - 0.01), (size[0] + 0.01, 0.055, size[2] + 0.01), "white", 460, 0.006, paint)


def sausages(p, points, r=0.0145, count=5):
    """A string of them, tied between."""
    path = _walk(kit.rounded([Vector(q) for q in points], 0.05, 6), 0.004)
    each = len(path) // count
    for i in range(count):
        seg = path[i * each:(i + 1) * each + 1]
        n = len(seg) - 1
        keep = [seg[round(n * t)] for t in (0.0, 0.05, 0.14, 0.3, 0.5, 0.7, 0.86, 0.95, 1.0)]
        rr = (0.16, 0.45, 0.85, 1.0, 1.03, 1.0, 0.85, 0.45, 0.16)
        # the kit's tube takes a radius along the line, so give it even samples
        p.tube(keep, lambda t, rr=rr: r * rr[min(8, round(t * 8))], "white", sides=8, bend=0, tint=(0.42, 0.12, 0.08), smooth=80)


def tin(p, at, turn, r, h, tint, band=(0.93, 0.86, 0.68), open_=False):
    """A tin with a picture-less label: only a band and a coloured blob for what's in it."""
    with p.at(at, turn):
        p.lathe((0, 0, 0), [(0, -h), (r * 0.96, -h), (r * 1.03, -h + 0.003), (r, -h + 0.007), (r, h - 0.007), (r * 1.03, h - 0.003), (r * 0.97, h), (r * 0.92, h - 0.004), (0, h - 0.004)],
                "steel", sides=14, bevel=0, tint=(1, 1, 1))
        p.lathe((0, 0, 0), [(r * 1.012, -h * 0.72), (r * 1.022, -h * 0.70), (r * 1.022, h * 0.70), (r * 1.012, h * 0.72)], "paper", sides=14, bevel=0, tint=tint)
        for a in (0, 180):
            with p.at((0, 0, 0), (0, a, 0)):
                p.ball((0, 0, r * 1.0), h * 0.42, "white", squash=(1, 1, 0.16), detail=1, tint=band)


def cabbage(p, at, r=0.055):
    x, y, z = at
    p.ball(at, r * 0.86, "leaf", detail=2, tint=(0.95, 1.0, 0.75))
    for i in range(7):
        a = i * 2.4
        h = (i % 3) * 0.3 - 0.15
        c, s = math.cos(a), math.sin(a)
        n = Vector((c, 0.55 + h, s)).normalized()
        base = Vector(at) + Vector((c, -0.75, s)).normalized() * r * 0.9
        shell(p, Vector(at), n, r * (0.98 + 0.03 * i / 7), 62, (0.85 + 0.04 * i, 1.0, 0.72))


def shell(p, at, way, r, spread, tint):
    """A leaf hugging a ball: a cap of a sphere with a curling edge."""
    way = Vector(way).normalized()
    spin = Vector((0, 1, 0)).rotation_difference(way).to_matrix().to_4x4()
    b = bmesh.new()
    rings = [[b.verts.new((0, r, 0))] * 9]
    for k, t in enumerate((0.5, 0.85, 1.0)):
        a = math.radians(spread * t)
        rr = r * (1.0 if k < 2 else 1.10)
        rings.append([b.verts.new((rr * math.sin(a) * math.cos(2 * math.pi * i / 9), rr * math.cos(a) * (1 + 0.05 * (i % 2) * k), rr * math.sin(a) * math.sin(2 * math.pi * i / 9))) for i in range(9)])
    for low, high in zip(rings, rings[1:]):
        for i in range(9):
            j = (i + 1) % 9
            f = [low[i], low[j], high[j], high[i]]
            f = [x for q, x in enumerate(f) if x not in f[:q]]
            b.faces.new(f)
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    b.normal_update()
    if sum(f.normal.dot(f.calc_center_median()) for f in b.faces) < 0:
        for f in b.faces:
            f.normal_flip()
    p.add(b, "leaf", m=Matrix.Translation(at) @ spin, bevel=0, smooth=60, tint=tint)


def bottle(p, at, turn, tint=(0.10, 0.22, 0.14)):
    with p.at(at, turn):
        p.lathe((0, 0, 0), [(0, -0.09), (0.026, -0.09), (0.029, -0.084), (0.029, 0.0), (0.024, 0.022), (0.012, 0.040), (0.011, 0.072), (0.014, 0.074), (0.014, 0.082), (0.0, 0.082)],
                "ceramic", sides=12, bevel=0, tint=tint)
        p.rod((0, 0.088, 0), 0.0095, 0.022, "wood_pale", sides=8, top=0.0115, bevel=0)
        p.lathe((0, 0, 0), [(0.0300, -0.066), (0.0306, -0.064), (0.0306, -0.018), (0.0300, -0.016)], "paper", sides=12, bevel=0)


def carrot(p, base, way, long, r=0.017):
    way = Vector(way).normalized()
    p.tube([Vector(base) + way * long * t for t in (0, 0.15, 0.4, 0.7, 1.0)], lambda t: r * (0.75 if t == 0 else 1.05 - 0.9 * t ** 1.6), "white", sides=7, bend=0, tint=(0.40, 0.09, 0.20))
    r_ = p.random
    for i in range(4):
        a = r_.uniform(0, 6.3)
        d = (-way + Vector((math.cos(a), math.sin(a) * 0.5 + 0.35, math.sin(a))) * 0.55).normalized()
        leaf(p, Vector(base), d, r_.uniform(0.05, 0.075), 0.022, 0.4, (0.9, 1.0, 0.7), steps=3)


def nibbler(p, at, turn, s=1.0):
    """The stowaway: all ears, holding on, hoping you haven't seen."""
    fur = (0.50, 0.44, 0.42)

    def field(P):
        d = ell(P, (0, 0, 0), (0.030, 0.027, 0.034))
        d = smin(d, ell(P, (0, -0.007, 0.030), (0.013, 0.011, 0.016)), 0.014)
        for k in (-1, 1):
            ear = smax(ell(P, (k * 0.030, 0.030, -0.006), (0.024, 0.026, 0.008), (0, k * 18, k * -28)),
                       -ell(P, (k * 0.031, 0.031, 0.003), (0.018, 0.020, 0.007), (0, k * 18, k * -28)), 0.002)
            d = smin(d, ear, 0.006)
        return d

    def paint(P):
        inner = np.zeros(len(P), bool)
        for k in (-1, 1):
            inner |= ell(P, (k * 0.031, 0.031, 0.003), (0.019, 0.021, 0.0085), (0, k * 18, k * -28)) < 0
        return coat(P, fur, (P[:, 1] < -0.010, (0.80, 0.74, 0.66)), (inner, (0.80, 0.42, 0.38)))

    with p.at(at, turn, s):
        sculpt(p, field, (-0.065, -0.04, -0.045), (0.065, 0.065, 0.055), "white", 520, 0.0036, paint)
        for k in (-1, 1):
            p.ball((k * 0.0165, 0.006, 0.0255), 0.0075, "rubber", detail=1, tint=(0.4, 0.4, 0.4))
            p.ball((k * 0.0150, 0.0095, 0.0318), 0.0019, "white", detail=1)
            p.ball((k * 0.021, -0.028, 0.032), 0.008, "white", squash=(1, 0.8, 1.3), detail=1, tint=(0.80, 0.50, 0.45))
        p.ball((0, -0.004, 0.047), 0.005, "white", detail=1, tint=(0.75, 0.32, 0.32))


def rations(i):
    p = Part(f"Rations {i}", 100 + i)
    if i == 0:
        larder(p, painted={(0, 2): ("enamel_cream", (1, 1, 1)), (2, 1): ("enamel_cream", (1, 1, 1))})
        sack(p, (-0.085, 0.045, 0.035), (0, 20, 6), (0.082, 0.105, 0.080), (0.92, 0.84, 0.66), stripe=(0.42, 0.16, 0.14), lean=(-0.012, 0.0))
        cheese(p, (0.082, 0.070, 0.072), (40, 12, 0), 0.084, 0.028)
        loaf(p, (0.060, 0.112, -0.035), (8, 24, 22))
        cabbage(p, (0.110, 0.055, -0.105), 0.060)
        bottle(p, (-0.030, 0.095, -0.115), (-10, 0, 9))
        tin(p, (-0.120, 0.060, -0.110), (0, 40, 3), 0.036, 0.042, (0.30, 0.42, 0.52))
        sausages(p, [(-0.02, 0.08, 0.02), (0.0, 0.085, 0.11), (0.012, 0.055, 0.196), (0.022, -0.03, 0.198), (0.050, -0.085, 0.197), (0.085, -0.035, 0.198), (0.100, 0.0, 0.197)], count=5)
        straw(p, [(0.0, 0.05), (0.02, -0.06), (0.13, 0.0), (-0.03, 0.13), (0.14, 0.13)], 14, 0.045)
    else:
        larder(p, mended=(0, 1), painted={(1, 2): ("enamel_blue", (1, 1, 1)), (3, 0): ("enamel_blue", (1, 1, 1))})
        # A short plank across the hole, and what lives behind it.
        p.box((0.075, -0.068, 0.176), (0.215, 0.050, 0.014), "enamel_blue", turn=(0, 0, -7), bevel=0.004, grain=0)
        for x in (-0.016, 0.166):
            for dy in (-0.012, 0.012):
                nail(p, (x, -0.068 + dy - (x - 0.075) * 0.12, 0.183), (0, 0, 1), "brass")
        nibbler(p, (-0.088, -0.070, 0.158), (0, 8, 0), 0.92)
        sack(p, (0.070, 0.045, 0.045), (0, -25, -7), (0.086, 0.105, 0.080), (0.66, 0.60, 0.48), tie=(0.22, 0.30, 0.42), lean=(0.012, 0.0))
        skin = Skin(p)
        patch(p, skin, (0.088, 0.078, 0.2), (0.1, -0.1, -1), 0.044, 0.040, "cotton", (0.42, 0.16, 0.14), 0.2)
        fish(p, (-0.085, 0.088, -0.045), (10, 25, 55))
        for k, (x, z, l) in enumerate(((-0.13, 0.09, 0.12), (-0.095, 0.105, 0.13), (-0.055, 0.115, 0.11))):
            carrot(p, (x, 0.075 + 0.012 * (k % 2), z), (0.25, -0.35, -0.8), l)
        jar(p, (0.115, 0.085, -0.105), (0, 0, -5))
        tin(p, (0.030, 0.070, -0.120), (0, 10, 0), 0.034, 0.042, (0.55, 0.22, 0.18))
        straw(p, [(-0.04, 0.05), (0.0, -0.04), (-0.12, 0.02), (0.13, -0.02), (-0.13, -0.12)], 14, 0.045)
    return p


def fish(p, at, turn):
    """Dried, whole, tail up, unimpressed."""
    def field(P):
        d = ell(P, (0, 0, 0), (0.095, 0.034, 0.018))
        d = smin(d, ell(P, (0.105, 0, 0), (0.030, 0.012, 0.007)), 0.015)
        tail = smax(ell(P, (0.135, 0, 0), (0.030, 0.042, 0.006)), -cap(P, (0.175, 0, -0.1), (0.175, 0, 0.1), 0.026), 0.003)
        d = smin(d, tail, 0.008)
        d = smin(d, ell(P, (-0.005, 0.034, 0), (0.045, 0.018, 0.004)), 0.006)
        return smax(d, -block(P, (-0.095, -0.006, 0), (0.018, 0.0025, 0.03), 0.001), 0.002)

    def paint(P):
        return coat(P, (0.45, 0.52, 0.55), (P[:, 1] < -0.006, (0.82, 0.80, 0.70)), (P[:, 1] > 0.018, (0.24, 0.30, 0.34)), (P[:, 0] < -0.055, (0.55, 0.50, 0.42)))

    with p.at(at, turn):
        sculpt(p, field, (-0.105, -0.055, -0.03), (0.17, 0.06, 0.03), "white", 420, 0.0045, paint)
        for k in (-1, 1):
            p.ball((-0.068, 0.008, k * 0.0125), 0.008, "white", squash=(1, 1, 0.5), detail=1)
            p.ball((-0.068, 0.009, k * 0.0155), 0.0042, "rubber", squash=(1, 1, 0.5), detail=1)


def jar(p, at, turn):
    """Something pickled, looking back."""
    with p.at(at, turn):
        p.lathe((0, 0, 0), [(0, -0.05), (0.042, -0.05), (0.046, -0.043), (0.046, 0.022), (0.036, 0.034), (0.036, 0.040)], "ceramic", sides=14, bevel=0, tint=(0.62, 0.72, 0.40))
        p.lathe((0, 0, 0), [(0.0, 0.058), (0.036, 0.058), (0.041, 0.054), (0.041, 0.038), (0.036, 0.036)], "brass", sides=14, bevel=0)
        for a, y in ((-22, -0.020), (18, 0.004), (150, -0.01), (205, 0.0), (75, -0.02), (285, 0.002)):
            with p.at((0, y, 0), (0, a, 0)):
                p.ball((0, 0, 0.0385), 0.0125, "white", squash=(1, 1, 0.75), detail=1, tint=(0.98, 0.95, 0.80))
                p.ball((0.002, 0.001, 0.0465), 0.0055, "rubber", squash=(1, 1, 0.4), detail=1)


def rations_scuffed(i, skin):
    p = Part(f"Rations {i} Scuffed", 120 + i)
    s = 1 if i == 0 else -1
    crack(p, skin, zigzag(p.random, (-s * 0.02, 0.035, 0.18), (-s * 0.07, -0.105, 0.18), 6, 0.012), (0, 0, -1), 0.012)
    crack(p, skin, zigzag(p.random, (0.08, 0.03, -0.18), (0.02, -0.17, -0.18), 7, 0.012), (0, 0, 1), 0.012)
    for side in (-1, 1):
        crack(p, skin, zigzag(p.random, (side * 0.18, 0.035, 0.12), (side * 0.18, -0.12, 0.09), 6, 0.012), (-side, 0, 0), 0.011)
        scrapes(p, skin, (side * 0.18, -0.10, -0.04), (-side, 0, 0), 0.17, 24, 4)
    scrapes(p, skin, (s * 0.09, -0.135, 0.18), (0, 0, -1), 0.14, 28, 4)
    scrapes(p, skin, (-0.08, -0.06, -0.18), (0, 0, 1), 0.17, -24, 4)
    # A splinter hanging on.
    p.box((-s * 0.105, -0.172, 0.190), (0.10, 0.014, 0.008), "wood_pale", turn=(0, 0, 13 * s), bevel=0.002)
    return p


def splintered(p, a, b, w, thick, surface="wood", tint=(1, 1, 1), up=(0, 0, 1)):
    """A board snapped off: one good end, one end like a comb."""
    a, b = Vector(a), Vector(b)
    long = (b - a).length
    r = p.random
    n = 5
    outline = [(0, -w / 2)]
    for k in range(n + 1):
        y = -w / 2 + w * k / n
        outline.append((long * (r.uniform(0.62, 0.78) if k % 2 else r.uniform(0.9, 1.0)), y))
    outline.append((0, w / 2))
    x = (b - a).normalized()
    z = Vector(up)
    z = (z - x * z.dot(x)).normalized()
    y = z.cross(x)
    m = Matrix((x, y, z)).transposed().to_4x4()
    m.translation = a
    kept = p.origin
    p.origin = kept @ m
    p.slab(outline, thick, surface, bevel=0.0012, grain=0, tint=tint)
    p.box((long * 0.80, 0, thick * 0.5), (long * 0.12, w * 0.8, thick * 0.8), "wood_pale", bevel=0)
    p.origin = kept


def rations_ruined(i, skin):
    p = Part(f"Rations {i} Ruined", 140 + i)
    s = -1 if i == 0 else 1
    r = p.random
    flour = (0.88, 0.80, 0.66)
    # The sack has gone: a black mouth, and flour down the front of everything.
    stain(p, skin, (s * 0.085, 0.060, 0.2), (0, -0.15, -1), 0.050, "rubber", (0.25, 0.22, 0.2), squash=(0.75, 1.0), ragged=0.45, lift=0.004)
    for k in range(3):
        a = k * 1.35 + 0.2
        q = skin.lay((s * 0.085 + 0.045 * math.cos(a), 0.06 + 0.045 * math.sin(a), 0.2), (0, -0.15, -1), 0.002)
        if q:
            leaf(p, q, (math.cos(a) * 0.6, math.sin(a) * 0.5 - 0.2, 0.9), 0.045, 0.045, 0.5, (0.92, 0.84, 0.66) if i == 0 else (0.66, 0.60, 0.48), "cotton")

    def spill(P):
        x = s * 0.085
        F = P * np.array((1, 1, 2.1)) - np.array((0, 0, 1.1 * 0.182))  # a sheet, not a rope
        d = chain(F, [(x, 0.052, 0.110), (x - s * 0.004, 0.040, 0.182), (x + s * 0.006, -0.03, 0.184), (x - s * 0.012, -0.10, 0.186), (x - s * 0.02, -0.17, 0.190)], [0.022, 0.030, 0.036, 0.050, 0.072], 0.03) * 0.6
        d = smin(d, chain(F, [(x - s * 0.03, 0.036, 0.186), (x - s * 0.062, -0.05, 0.186), (x - s * 0.075, -0.15, 0.188)], [0.012, 0.016, 0.030], 0.02) * 0.6, 0.012)
        d = smin(d, ell(P, (x - s * 0.02, -0.199, 0.168), (0.150, 0.050, 0.066)), 0.035)
        d = smin(d, ell(P, (x - s * 0.17, -0.199, 0.196), (0.050, 0.020, 0.032)), 0.02)
        d = d + 0.0024 * np.sin(P[:, 0] * 150 + 9 * np.sin(P[:, 1] * 21)) + 0.0022 * np.sin(P[:, 0] * 67 + P[:, 2] * 90 + P[:, 1] * 31)
        d = smax(d, -(P[:, 1] + 0.200), 0.002)
        return smax(d, P[:, 2] - 0.236, 0.01)

    sculpt(p, spill, (-0.24, -0.205, 0.07), (0.24, 0.10, 0.245), "white", 760, 0.0075, lambda P: coat(P, flour), smooth=60)
    for _ in range(9):
        a = r.uniform(-0.17, 0.17)
        stain(p, skin, (a, r.uniform(-0.15, 0.02), 0.2), (0, 0, -1), r.uniform(0.010, 0.026), "white", flour, dome=0.003, sides=7, rings=1)
    # Slats stove in and sticking out.
    splintered(p, (-s * 0.165, -0.145, 0.186), (-s * 0.02, -0.075, 0.232), 0.055, 0.011)
    splintered(p, (-s * 0.170, -0.020, 0.184), (-s * 0.055, -0.055, 0.236), 0.050, 0.011, "enamel_cream" if i == 0 else "enamel_blue")
    stain(p, skin, (-s * 0.075, -0.050, 0.2), (0, 0, -1), 0.070, "rubber", (0.18, 0.15, 0.13), squash=(1.2, 0.8), ragged=0.4, lift=0.003)
    for side in (-1, 1):
        splintered(p, (side * 0.186, -0.150, -0.150), (side * 0.225, -0.085, 0.02), 0.055, 0.010, up=(side, 0, 0))
        stain(p, skin, (side * 0.2, -0.105, 0.03), (-side, 0, 0), 0.065, "rubber", (0.18, 0.15, 0.13), squash=(1.2, 0.7), ragged=0.45, lift=0.003)
        splintered(p, (side * 0.150, -0.130, -0.186), (side * 0.01, -0.03, -0.226), 0.055, 0.010, up=(0, 0, -1))
    stain(p, skin, (0.0, -0.08, -0.2), (0, 0, 1), 0.085, "rubber", (0.18, 0.15, 0.13), squash=(1.2, 0.8), ragged=0.4, lift=0.003)
    return p


# ==== Gas: a pear with its feet planted ===========================================================

PEAR = [(0.0, -0.170), (0.110, -0.170), (0.150, -0.155), (0.170, -0.115), (0.175, -0.065), (0.166, -0.010), (0.142, 0.045), (0.105, 0.088), (0.066, 0.112), (0.046, 0.122), (0.046, 0.134), (0.0, 0.135)]


def pear(y):
    for (r0, y0), (r1, y1) in zip(PEAR[1:-1], PEAR[2:-1]):
        if y0 <= y <= y1:
            return r0 + (r1 - r0) * (y - y0) / max(1e-6, y1 - y0)
    return PEAR[-2][0]


def girdle(p, y0, y1, out, surface, sides=24, tint=(1, 1, 1), **how):
    """A band that follows the pear."""
    n = 3
    ys = [y0 + (y1 - y0) * k / n for k in range(n + 1)]
    p.lathe((0, 0, 0), [(pear(y0) - 0.002, y0)] + [(pear(y) + out, y) for y in ys] + [(pear(y1) - 0.002, y1)], surface, sides=sides, tint=tint, bevel=0, **how)


def gas(i):
    p = Part(f"Gas {i}", 200 + i)
    paint = "enamel_red" if i == 0 else "enamel_green"
    p.lathe((0, 0, 0), PEAR, paint, sides=24, bevel=0, smooth=60)
    # It stands: a cast skirt and three paws.
    p.lathe((0, 0, 0), [(0.120, -0.166), (0.168, -0.150), (0.182, -0.162), (0.188, -0.182), (0.184, -0.186), (0.150, -0.184), (0.120, -0.180)], "iron", sides=24, bevel=0, smooth=35)

    def paw(P):
        d = ell(P, (0, -0.182, 0.176), (0.040, 0.021, 0.034))
        for x in (-0.024, 0, 0.024):
            d = smin(d, ell(P, (x, -0.188, 0.1955 - abs(x) * 0.25), (0.0125, 0.0125, 0.015)), 0.005)
        return smax(d, -(P[:, 1] + 0.200), 0.001)

    for k in range(3):
        with p.at((0, 0, 0), (0, 60 + 120 * k + (180 if i else 0) * 0, 0)):
            sculpt(p, paw, (-0.05, -0.205, 0.135), (0.05, -0.155, 0.215), "brass", 170, 0.005, rub=0.5)
    # Bands, rivets, the seam where the halves meet.
    if i == 0:
        girdle(p, -0.085, -0.035, 0.0035, "enamel_cream")
        for a in range(12):
            t = math.radians(a * 30 + 15)
            p.rivets([(math.sin(t) * (pear(-0.06) + 0.0035), -0.060, math.cos(t) * (pear(-0.06) + 0.0035))], (math.sin(t), 0, math.cos(t)), "steel", 0.008, 5)
    girdle(p, 0.060, 0.076, 0.003, "brass")
    # Collar with a window for the hand, the valve inside it.
    for a in (0, 180):
        p.lathe((0, 0, 0), [(0.066, 0.108), (0.072, 0.108), (0.075, 0.196), (0.072, 0.202), (0.067, 0.198), (0.064, 0.112)], paint, sides=9, arc=118, turn=(0, a + 31, 0), bevel=0, smooth=50)
    p.lathe((0, 0, 0), [(0.0, 0.130), (0.034, 0.130), (0.034, 0.140), (0.022, 0.146), (0.018, 0.182), (0.0, 0.184)], "brass", sides=10, bevel=0)
    p.rod((0, 0.158, 0.030), 0.010, 0.050, "brass", axis="z", sides=8)
    p.rod((0, 0.158, 0.058), 0.014, 0.014, "brass", axis="z", sides=6, bevel=0.002)
    with p.at((0, 0.206, 0), (6, 20, 0)):
        wheel = [(0.040 * (1 + 0.10 * math.cos(6 * t)) * math.cos(t), 0, 0.040 * (1 + 0.10 * math.cos(6 * t)) * math.sin(t)) for t in (k * math.pi / 9 for k in range(18))]
        p.tube(wheel, 0.0075, "enamel_cream" if i == 0 else "enamel_red", sides=6, bend=0, closed=True)
        for k in range(3):
            p.rod((0, 0, 0), 0.004, 0.074, "steel", axis="x", sides=5, turn=(0, 60 * k, 0), bevel=0)
        p.rod((0, 0, 0), 0.010, 0.022, "brass", sides=6, bevel=0.002)
        p.rod((0, -0.018, 0), 0.005, 0.03, "steel", sides=6, bevel=0)
    # Handles: a bent rail each side, the grip turned like a tool's.
    for s in (-1, 1):
        p.tube([(s * 0.128, 0.052, -0.070), (s * 0.196, 0.064, -0.070), (s * 0.196, 0.064, 0.070), (s * 0.128, 0.052, 0.070)], 0.0075, "steel", sides=7, bend=0.022)
        for z in (-0.070, 0.070):
            n = Vector((s * 0.86, 0.5, 0))
            p.rivets([(s * 0.134, 0.052, z)], n, "steel", 0.016, 8)
        grip = [(0.0, -0.047), (0.0105, -0.047), (0.0135, -0.043), (0.0125, -0.034), (0.0135, -0.026), (0.0120, -0.018), (0.0140, -0.009), (0.0120, 0.0), (0.0140, 0.009), (0.0120, 0.018), (0.0135, 0.026), (0.0125, 0.034), (0.0135, 0.043), (0.0105, 0.047), (0, 0.047)]
        p.lathe((s * 0.196, 0.064, 0), grip, "white", sides=9, turn=(90, 0, 0), bevel=0, tint=ORANGE, smooth=60)
    # A dial, and a level: it minds being tipped.
    y = 0.022
    dial(p, (0, y + 0.004, pear(y) + 0.008), (68, 0, 0), 0.030, 0.42 if i == 0 else 0.66)
    with p.at((0, 0.092, pear(0.092) + 0.012), (0, 0, 0)):
        p.box((0, -0.004, -0.004), (0.088, 0.016, 0.014), "brass", bevel=0.003)
        p.tube([(-0.032, -0.001, 0.003), (0, 0.003, 0.005), (0.032, -0.001, 0.003)], 0.0062, "glow", sides=6, bend=0.03, tint=(0.34, 0.42, 0.06))
        p.ball((0.004, 0.0045, 0.0085), 0.0045, "white", squash=(1.9, 0.8, 0.6), detail=1, tint=(1.0, 1.0, 0.85))
        for x in (-0.013, 0.017):
            p.box((x, 0.002, 0.0055), (0.0022, 0.0135, 0.0135), "iron", bevel=0)
    if i == 0:
        # A dent somebody filled, and an old plate over an old hole.
        skin = Skin(p)
        plate(p, skin, (0.115, -0.115, 0.13), (-0.66, 0, -0.75), 0.075, 0.055, "copper", 0.15)
        # A pressure hose, coiled and hung from the collar at the back.
        for k in range(2):
            pts = [(0.050 * math.cos(t) * (1 - 0.06 * k), 0.038 + 0.052 * math.sin(t) * (1 + 0.05 * k), -0.150 - 0.011 * k + 0.034 * math.sin(t)) for t in (q * math.pi / 7 for q in range(14))]
            p.tube([(x + 0.007 * k, y - 0.006 * k, max(z, -0.198)) for x, y, z in pts], 0.0065, "rubber", sides=6, bend=0, closed=True)
        p.tube([(0, 0.150, -0.066), (0, 0.128, -0.100), (0, 0.092, -0.120)], 0.004, "leather", sides=5)
    else:
        cosy(p)
    return p


def plate(p, skin, at, way, w, h, surface, spin=0.0):
    """A riveted repair."""
    patch(p, skin, at, way, w, h, surface, spin=spin, stitch=None, thick=0.004)
    way = Vector(way).normalized()
    u = way.cross(Vector((0, 1, 0))).normalized()
    v = u.cross(way)
    u, v = u * math.cos(spin) + v * math.sin(spin), v * math.cos(spin) - u * math.sin(spin)
    for x, y in ((-1, -1), (0, -1), (1, -1), (1, 1), (0, 1), (-1, 1)):
        q = skin.lay(Vector(at) + u * x * (w / 2 - 0.009) + v * y * (h / 2 - 0.009), way, 0.005)
        if q:
            p.rivets([q], -way, "steel", 0.0055, 5)


def cosy(p):
    """Somebody knitted it a jumper. It buttons at the front."""
    y0, y1 = -0.142, 0.012
    rows, cols = 8, 60
    colours = [(0.52, 0.17, 0.14), (0.52, 0.17, 0.14), (0.93, 0.86, 0.70), (0.52, 0.17, 0.14), (0.20, 0.30, 0.40), (0.20, 0.30, 0.40), (0.93, 0.86, 0.70), (0.52, 0.17, 0.14)]
    gap = 0.105
    for j in range(rows):
        b = bmesh.new()
        ya, yb = y0 + (y1 - y0) * j / rows, y0 + (y1 - y0) * (j + 1) / rows
        rim = 0.004 if j in (0, rows - 1) else 0
        lines = []
        for y, puff in ((ya, 0.004), ((ya + yb) / 2, 0.0095 + rim), (yb, 0.004)):
            line = []
            for c in range(cols + 1):
                t = gap + (2 * math.pi - 2 * gap) * c / cols
                r = pear(y) + puff + (0.0028 if c % 2 else 0.0)
                line.append(b.verts.new((r * math.sin(t), y, r * math.cos(t))))
            lines.append(line)
        for low, high in zip(lines, lines[1:]):
            for c in range(cols):
                b.faces.new((low[c], low[c + 1], high[c + 1], high[c]))
        _outward(b)
        before = len(p.bm.faces)
        p.add(b, "cotton", bevel=0, smooth=30, tint=colours[j], grain=1)
        # A row of little fish, or possibly arrows.
        p.bm.faces.ensure_lookup_table()
        for n, f in enumerate(p.bm.faces[before:]):
            c, high = n % cols, n // cols
            fish_ = {(4, 0): (3, 4, 7), (4, 1): (2, 3, 4, 5, 6, 7), (5, 0): (2, 3, 4, 5, 6, 7), (5, 1): (3, 4, 7)}.get((j, high), ())
            if c % 10 in fish_:
                for l in f.loops:
                    l[p.colour] = (0.93, 0.86, 0.70, l[p.colour][3])
    for s in (-1, 1):
        pts = [((pear(y) + 0.007) * math.sin(s * gap * 1.1), y, (pear(y) + 0.007) * math.cos(gap * 1.1)) for y in (y0, -0.10, -0.06, -0.02, y1)]
        rope(p, pts, 0.0062, (0.93, 0.86, 0.70), bend=0)
    for k, y in enumerate((-0.115, -0.065, -0.016)):
        z = pear(y) + 0.010
        p.tube([(-0.020, y, z), (0.022, y + 0.002, z)], 0.0032, "cotton", sides=4, bend=0, tint=(0.93, 0.86, 0.70))
        p.lathe((-0.017, y, z + 0.002), [(0, 0.001), (0.006, 0.001), (0.0095, 0.004), (0.0095, 0.0), (0, -0.002)], "wood_pale" if k != 1 else "enamel_blue", sides=8, turn=(90, 0, 0), bevel=0)


def _outward(b):
    b.normal_update()
    for f in b.faces:
        c = f.calc_center_median()
        if f.normal.x * c.x + f.normal.z * c.z < 0:
            f.normal_flip()


def gas_scuffed(i, skin):
    p = Part(f"Gas {i} Scuffed", 220 + i)
    for a, y, slope in ((38, -0.02, 30), (-42, -0.09, -20), (150, -0.03, 25), (215, -0.08, -28), (270, -0.05, 20)):
        t = math.radians(a)
        way = (-math.sin(t), 0, -math.cos(t))
        scrapes(p, skin, (math.sin(t) * 0.17, y, math.cos(t) * 0.17), way, 0.15, slope, 4)
        stain(p, skin, (math.sin(t + 0.5) * 0.17, y + 0.045, math.cos(t + 0.5) * 0.17), (-math.sin(t + 0.5), 0, -math.cos(t + 0.5)), 0.024, "steel", (1, 1, 1), ragged=0.45, sides=9, rings=1, lift=0.003)
        stain(p, skin, (math.sin(t + 0.5) * 0.17, y + 0.045, math.cos(t + 0.5) * 0.17), (-math.sin(t + 0.5), 0, -math.cos(t + 0.5)), 0.032, "rubber", (0.6, 0.5, 0.45), ragged=0.45, sides=9, rings=1)
    return p


def gas_ruined(i, skin):
    p = Part(f"Gas {i} Ruined", 240 + i)
    r = p.random
    # Split along the shoulder; the metal has peeled outwards and soot has gone up.
    for a, s in ((14, 1), (188, 0.9)):
        t = math.radians(a)
        way = Vector((-math.sin(t), 0, -math.cos(t)))
        u = Vector((math.cos(t), 0, -math.sin(t)))
        c = -way * 0.17 + Vector((0, -0.055, 0))
        stain(p, skin, c + Vector((0, 0.045, 0)), way, 0.105, "rubber", (0.30, 0.27, 0.25), squash=(1.05, 0.98), ragged=0.30, sides=16, rings=4, lift=0.011 if i else 0.005)
        # Paint blistered white round the hole: the part you can see from across the bay.
        stain(p, skin, c, way, 0.090, "white", (0.80, 0.76, 0.68), squash=(1.15, 0.72), ragged=0.38, sides=18, rings=4, lift=0.0165 if i else 0.0065)
        stain(p, skin, c, way, 0.070, "rubber", (0.20, 0.17, 0.15), squash=(1.15, 0.66), ragged=0.22, sides=14, rings=3, lift=0.0185 if i else 0.0080)
        stain(p, skin, c, way, 0.058, "glow", (0.0, 0.0, 0.0), squash=(1.15, 0.62), ragged=0.15, sides=14, rings=2, lift=0.0205 if i else 0.0095)
        for k in range(10):
            q = 2 * math.pi * k / 10 + r.uniform(-0.15, 0.15)
            d = u * math.cos(q) + Vector((0, 1, 0)) * math.sin(q)
            base = skin.lay(c + u * math.cos(q) * 0.060 + Vector((0, 1, 0)) * math.sin(q) * 0.034, way, 0.008 if i else 0.003)
            if base:
                leaf(p, base, d * 1.0 - way * 0.75, r.uniform(0.030, 0.046), 0.040, 0.0, (1, 1, 1), "steel", steps=2, up=d, cup=0.1)
        for k in (-1, 1):
            crack(p, skin, zigzag(r, c + u * k * 0.06, c + u * k * 0.135 + Vector((0, 0.03 * k, 0)), 5, 0.012), way, 0.013)
    # The level has burst and wept.
    stain(p, skin, (0.012, 0.055, 0.2), (0, 0, -1), 0.018, "glow", (0.34, 0.42, 0.06), squash=(0.6, 1.8), sides=8, rings=2, lift=0.004)
    return p


# ==== Cryo: something asleep in a cold ball in a cage =================================================

ICE = (0.50, 0.86, 1.0)


def spring(p, a, b, r, turns=4, wire=0.0030, surface="steel"):
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    u = d.orthogonal().normalized()
    v = d.cross(u)
    n = turns * 7
    pts = [a]
    for i in range(n + 1):
        t = i / n
        q = 2 * math.pi * turns * t
        pts.append(a.lerp(b, 0.12 + 0.76 * t) + (u * math.cos(q) + v * math.sin(q)) * r)
    p.tube(pts + [b], wire, surface, sides=3, bend=0, smooth=80)


def crystal(p, at, way, long, wide, tint=(1, 1, 1)):
    """A blade of ice: six sides and a point."""
    way = Vector(way).normalized()
    spin = Vector((0, 1, 0)).rotation_difference(way).to_matrix().to_4x4()
    kept = p.origin
    p.origin = kept @ Matrix.Translation(Vector(at)) @ spin
    p.lathe((0, 0, 0), [(wide * 0.62, -wide * 0.3), (wide * 0.72, long * 0.55), (0, long)], "frost", sides=5, bevel=0, smooth=15, tint=tint)
    p.origin = kept


def cluster(p, at, way, size, count=5):
    r = p.random
    way = Vector(way).normalized()
    for k in range(count):
        d = (way + Vector((r.uniform(-1, 1), r.uniform(-1, 1), r.uniform(-1, 1))) * (0.0 if k == 0 else 0.62)).normalized()
        crystal(p, at, d, size * (1.0 if k == 0 else r.uniform(0.4, 0.8)), size * r.uniform(0.20, 0.30), (0.85, 0.95, 1.0))


def icicle(p, at, long, r=0.006):
    p.lathe(at, [(r, 0.004), (r * 1.1, 0), (r * 0.62, -long * 0.45), (r * 0.42, -long * 0.6), (0, -long)], "frost", sides=5, bevel=0, smooth=80, tint=(0.85, 0.95, 1.0))


def cryo(i):
    p = Part(f"Cryo {i}", 300 + i)
    metal = "steel" if i == 0 else "copper"
    h, low, high = 0.158, -0.172, 0.176
    pipe = 0.0105
    for y in (low, high):
        p.tube([(-h, y, -h), (h, y, -h), (h, y, h), (-h, y, h)], pipe, metal, sides=8, bend=0.05, steps=3, closed=True)
    for sx in (-1, 1):
        for sz in (-1, 1):
            q = h - 0.013
            p.rod((sx * q, (low + high) / 2, sz * q), pipe, high - low, metal, sides=8, bevel=0)
            for y, d in ((low, 1), (high, -1)):
                p.lathe((sx * q, y, sz * q), [(0, -0.016), (0.017, -0.014), (0.017, 0.014), (0.013, 0.022), (0.013, 0.030), (0, 0.030)], "brass", sides=6, turn=(0 if d > 0 else 180, 0, 0), bevel=0)
            p.lathe((sx * q, low - 0.028, sz * q), [(0, 0), (0.021, 0), (0.021, 0.008), (0.010, 0.016), (0, 0.016)], "rubber", sides=8, bevel=0)

    # The ball: two frosted halves with a portlight on each side.
    R = 0.118

    def hull(P):
        d = np.abs(np.linalg.norm(P, axis=1) - R) - 0.0055
        for axis in ((1, 0, 0), (0, 0, 1)):
            a = np.array(axis, float)
            off = np.linalg.norm(P - (P @ a)[:, None] * a, axis=1)
            d = smax(d, -(off - 0.067), 0.002)
        return d

    def rime(P):
        t = np.clip((-P[:, 1] + 0.02) / 0.12, 0, 1)[:, None]
        inside = np.linalg.norm(P, axis=1) < R - 0.002
        c = np.array([0.36, 0.50, 0.60]) * (1 - t) + np.array([0.95, 1.0, 1.0]) * t
        c[inside] = (0.05, 0.16, 0.24)
        return c

    sculpt(p, hull, (-0.135,) * 3, (0.135,) * 3, "frost", 900, 0.0066, rime, smooth=50)
    for k in range(4):
        with p.at((0, 0, 0), (0, 90 * k, 0)):
            z = math.sqrt(R * R - 0.067 ** 2)
            p.lathe((0, 0, z), [(0.062, -0.006), (0.064, 0.012), (0.074, 0.014), (0.079, 0.006), (0.079, -0.006)], "brass" if i == 0 else "steel", sides=16, turn=(90, 0, 0), bevel=0, smooth=40)
            for a in range(6):
                t = math.radians(60 * a + 30)
                p.rivets([(math.cos(t) * 0.0715, math.sin(t) * 0.0715, z + 0.012)], (0, 0, 1), "steel", 0.0048, 5)
    for y, t in ((R - 0.003, 0), (-R + 0.003, 180)):
        p.lathe((0, y, 0), [(0.046, -0.010), (0.046, 0.004), (0.030, 0.010), (0.030, 0.026), (0.018, 0.030), (0.0, 0.030)], "brass", sides=12, turn=(t, 0, 0), bevel=0)
    # Hung so that nothing wakes it.
    c = h - 0.020
    for sx in (-1, 1):
        for sy in (-1, 1):
            sz = sx * sy
            end = Vector((sx * c, sy * 0.140, sz * c))
            near = end.normalized() * (R + 0.004)
            if i == 0:
                spring(p, end, near, 0.0095, 4)
            else:
                ribbon(p, [end, near], 0.020, 0.004, "leather", side=(sz, 0, -sx))
            p.ball(near, 0.010, "brass", detail=1)
            end2 = Vector((sx * c, sy * 0.140, -sz * c))
            p.tube([end2, end2.normalized() * (R + 0.002)], 0.0024, "steel", sides=4, bend=0)
    # Feed line, and a tap nobody should touch.
    p.tube([(0, 0.142, 0), (0, 0.168, 0), (-0.05, 0.180, -0.05), (-c, 0.165, -c)], 0.0065, "copper" if i == 0 else "steel", sides=7, bend=0.03)
    p.lathe((0, 0.150, 0), [(0.0, 0.0), (0.014, 0), (0.014, 0.016), (0.0, 0.016)], "brass", sides=6, bevel=0)
    # Quilted sleeves, so that hands don't stick.
    for s in (-1, 1):
        x = s * (h + 0.015)
        p.rod((s * (h - 0.004), 0.060, 0), 0.0075, 2 * h - 0.02, metal, axis="z", sides=6, bevel=0)
        prof = [(0.0, -0.080), (0.0185, -0.080), (0.0205, -0.076), (0.0165, -0.069)]
        for k in range(5):
            z = -0.056 + k * 0.028
            prof += [(0.0228, z - 0.007), (0.0228, z + 0.007), (0.0175, z + 0.014)]
        prof += [(0.0205, 0.076), (0.0185, 0.080), (0, 0.080)]
        p.lathe((s * (h + 0.018), 0.060, 0), prof, "cotton", sides=8, turn=(90, 0, 0), bevel=0, tint=ORANGE, smooth=70)
        for z in (-0.072, 0.072):
            p.tube([(s * (h + 0.018) + 0.0195 * math.cos(t), 0.060 + 0.0195 * math.sin(t), z) for t in (q * math.pi / 4 for q in range(8))], 0.003, "leather", sides=4, bend=0, closed=True)
    frostwork(p, i, h, low, high)
    if i == 0:
        thermometer(p, (h - 0.013, 0.0, h - 0.013))
    else:
        mitten(p, (-0.085, high + 0.008, h + 0.004), (0, 12, 0))
    return p


def frostwork(p, i, h, low, high):
    """Cold sinks: rime lies on the bottom rails and hangs from them."""
    r = p.random

    def lump(P):
        d = None
        for a, b in (((-h, -h), (h, -h)), ((h, -h), (h, h)), ((h, h), (-h, h)), ((-h, h), (-h, -h))):
            e = cap(P, (a[0], low + 0.004, a[1]), (b[0], low + 0.004, b[1]), 0.0110)
            d = e if d is None else np.minimum(d, e)
        wave = 0.0040 * np.sin(P[:, 0] * 71 + P[:, 2] * 43 + i) + 0.0035 * np.sin(P[:, 0] * 31 - P[:, 2] * 87 + 2 * i)
        d = d - wave
        for sx in (-1, 1):
            for sz in (-1, 1):
                q = h - 0.013
                tall = 0.05 + 0.05 * ((sx + 2 * sz + i * 3) % 4) / 3
                d = smin(d, cap(P, (sx * q, low, sz * q), (sx * q, low + tall, sz * q), 0.0185, 0.0095), 0.012)
        return smax(d, -(P[:, 1] + 0.1985), 0.002)

    sculpt(p, lump, (-0.20, -0.20, -0.20), (0.20, -0.04, 0.20), "frost", 640, 0.0085, smooth=60)
    for k in range(7):
        t = -0.8 + 1.6 * k / 6 + r.uniform(-0.05, 0.05)
        for s in (-1, 1):
            if r.random() < 0.6:
                icicle(p, (t * h, high - 0.006, s * h), r.uniform(0.018, 0.050), r.uniform(0.0045, 0.0065))
            if r.random() < 0.4:
                icicle(p, (s * h, high - 0.006, t * h), r.uniform(0.018, 0.045), r.uniform(0.0045, 0.0065))
    corners = ((-1, 1), (1, -1)) if i == 0 else ((1, 1), (-1, -1))
    for sx, sz in corners:
        cluster(p, (sx * (h - 0.035), low + 0.012, sz * (h - 0.030)), (-sx * 0.25, 1, sz * 0.35), 0.075, 6)
    cluster(p, (0.09 * (1 if i else -1), low + 0.010, h - 0.004), (0.1, 1, 0.5), 0.045, 4)


def thermometer(p, at):
    """All the way down, and then a little further: someone has added to the bottom of it."""
    x, y, z = at
    n = Vector((0, 0, 1))
    p.box((x - 0.004, 0.060, z + 0.017), (0.034, 0.150, 0.007), "wood_pale", bevel=0.002)
    p.box((x - 0.004, -0.032, z + 0.017), (0.030, 0.040, 0.007), "paper", bevel=0.0, turn=(0, 0, 5))
    p.rod((x - 0.004, 0.050, z + 0.024), 0.0036, 0.150, "ceramic", sides=6, bevel=0)
    p.ball((x - 0.004, -0.032, z + 0.025), 0.0075, "enamel_red", detail=1)
    p.rod((x - 0.004, -0.018, z + 0.0265), 0.0026, 0.030, "enamel_red", sides=5, bevel=0)
    for k in range(9):
        p.box((x + 0.006, 0.120 - k * 0.018, z + 0.0212), (0.012 if k % 4 == 0 else 0.007, 0.002, 0.001), "iron", bevel=0)
    for yy in (0.128,):
        p.screw((x - 0.004, yy, z + 0.0205), n, "brass", 0.006)


def mitten(p, at, turn):
    """Frozen on. Its owner left without it."""
    blue = (0.20, 0.32, 0.46)

    def field(P):
        d = ell(P, (0, 0.012, 0.0), (0.027, 0.016, 0.040))
        d = smin(d, block(P, (0, 0.010, -0.040), (0.023, 0.014, 0.020), 0.010), 0.012)
        d = smin(d, cap(P, (0.022, 0.010, -0.010), (0.040, 0.012, 0.014), 0.0105, 0.010), 0.008)
        d = smin(d, ell(P, (0, -0.004, 0.036), (0.026, 0.024, 0.012)), 0.012)
        return d + 0.0012 * np.cos(P[:, 2] * 420)

    def paint(P):
        return coat(P, blue, (np.abs(P[:, 2] - 0.005) < 0.007, (0.92, 0.88, 0.78)), (P[:, 2] < -0.045, (0.60, 0.18, 0.15)))

    with p.at(at, turn):
        sculpt(p, field, (-0.04, -0.035, -0.07), (0.06, 0.04, 0.06), "cotton", 420, 0.0045, paint)


def sleeper(i):
    """What the cold is for. Curled up, lit from within, not dead."""
    p = Part(f"Cryo {i} Heart", 330 + i)
    if i == 0:
        # One creature, tail to nose, like a fern in bud.
        pts, radii = [], []
        for k in range(20):
            t = k / 19
            a = 0.4 + t * 2 * math.pi * 1.35
            rad = 0.060 - 0.046 * t
            pts.append((math.cos(a) * rad, math.sin(a) * rad, 0.022 * math.sin(t * 5)))
            radii.append(0.005 + 0.0185 * t ** 0.8)

        def field(P):
            d = chain(P, pts, radii, 0.004)
            head = np.array(pts[-1])
            d = smin(d, ell(P, head + (0.0, 0.002, 0.004), (0.030, 0.026, 0.026)), 0.012)
            for k in (3, 6, 9, 12):
                q = np.array(pts[k])
                o = q / np.linalg.norm(q)
                d = smin(d, cap(P, q, q + o * (0.010 + 0.0015 * k), 0.005, 0.0015), 0.006)
            return d

        head = Vector(pts[-1])
        eyes = [head + Vector((sx * 0.013, 0.004, sz * 0.026)) for sx in (-1, 1) for sz in (-1, 1)]
    else:
        # Three, keeping warm.
        spots = [((0.0, 0.030, 0.0), 0.034), ((-0.034, -0.022, 0.006), 0.031), ((0.034, -0.020, -0.004), 0.033)]

        def field(P):
            d = None
            for c, r in spots:
                e = ell(P, c, (r, r * 0.92, r))
                d = e if d is None else smin(d, e, 0.007)
            for k in range(7):
                a = k * 0.9
                q0 = np.array((0.050 * math.cos(a), -0.036, 0.030 * math.sin(a)))
                d = smin(d, chain(P, [q0, q0 + (0.008 * math.sin(a * 3), -0.020, 0.006), q0 + (-0.006, -0.038 - 0.004 * (k % 3), 0.0)], [0.008, 0.005, 0.0022], 0.004), 0.008)
            return d

        eyes = [Vector(c) + Vector((sx * r * 0.36, r * 0.05, sz * r * 0.94)) for c, r in spots for sx in (-1, 1) for sz in (-1, 1)]

    def light(P):
        t = np.clip(np.linalg.norm(P, axis=1) / 0.07, 0, 1)[:, None]
        return np.array([0.030, 0.150, 0.180]) * (1 - t) + np.array([0.002, 0.022, 0.055]) * t

    sculpt(p, field, (-0.092, -0.095, -0.06), (0.092, 0.085, 0.06), "glow", 900, 0.0046, light)
    for e in eyes:
        # Shut: a small dark smile of lashes.
        s = 1 if e.z > 0 else -1
        w = 1.45 if i == 0 else 1.1
        p.tube([e + Vector((x * w, y * w, z * s)) for x, y, z in ((-0.0065, 0.0025, 0), (-0.003, -0.0015, 0.0015), (0.003, -0.0015, 0.0015), (0.0065, 0.0025, 0))],
               0.0017 * w, "rubber", sides=4, bend=0, tint=(0.3, 0.4, 0.5))
    return p


def cryo_scuffed(i, skin):
    p = Part(f"Cryo {i} Scuffed", 320 + i)
    r = p.random
    # The ball is starred, the rails are bent and bandaged.
    for k in range(4):
        a = math.radians(90 * k + 45)
        way = Vector((-math.sin(a), -0.35, -math.cos(a)))
        c = -way.normalized() * 0.118
        for j in range(5):
            q = 2 * math.pi * j / 5 + 0.3
            u = Vector((math.cos(a), 0, -math.sin(a)))
            v = u.cross(way).normalized()
            crack(p, skin, zigzag(r, c, c + (u * math.cos(q) + v * math.sin(q)) * 0.045, 4, 0.006), way, 0.007, pale=(0.95, 1, 1))
    h = 0.158
    for x, z, t in ((h - 0.013, h - 0.013, 20), (-h + 0.013, -h + 0.013, -20)):
        y = -0.045
        for k in range(4):
            rr = 0.0165 + 0.001 * k
            p.tube([(x + rr * math.cos(q), y + k * 0.011 + 0.003 * math.sin(q), z + rr * math.sin(q)) for q in (n * math.pi / 4 for n in range(8))], 0.0065, "cotton", sides=4, bend=0, closed=True, tint=(0.92, 0.88, 0.78))
        p.tube([(x, y + 0.02, z + 0.02), (x + 0.012, y - 0.005, z + 0.030), (x + 0.010, y - 0.045, z + 0.026)], 0.005, "cotton", sides=4, tint=(0.92, 0.88, 0.78))
    for s in (-1, 1):
        p.box((s * 0.06, 0.183, s * 0.158), (0.13, 0.014, 0.026), "rubber", turn=(0, 0, 4 * s), bevel=0.003, tint=(0.7, 0.7, 0.7))
        for k in range(3):
            p.box((s * 0.06 + (k - 1) * 0.034, 0.1885, s * 0.158), (0.008, 0.008, 0.028), "white", turn=(0, 20, 4 * s), bevel=0, tint=(0.9, 0.86, 0.78))
    return p


def cryo_ruined(i, skin):
    p = Part(f"Cryo {i} Ruined", 340 + i)
    r = p.random
    # It got out, or it went out: the ball is dark and the cold has run everywhere.
    p.ball((0, 0, 0), 0.098, "rubber", detail=2, tint=(0.35, 0.40, 0.45))
    for k in range(4):
        a = math.radians(90 * k)
        n = Vector((math.sin(a), 0, math.cos(a)))
        u = Vector((math.cos(a), 0, -math.sin(a)))
        z = 0.1015
        for j in range(6):
            # Teeth of broken glass round each light.
            q = 2 * math.pi * j / 6 + r.uniform(-0.2, 0.2)
            d = u * math.cos(q) + Vector((0, 1, 0)) * math.sin(q)
            b0 = n * z + d * 0.064
            e = Vector((0, 1, 0)).cross(n) if abs(d.y) > 0.99 else d.cross(n)
            tooth = r.uniform(0.022, 0.044)
            b = bmesh.new()
            v = [b.verts.new(b0 + e * 0.020), b.verts.new(b0 - e * 0.020), b.verts.new(b0 - d * tooth + e * r.uniform(-0.01, 0.01)), b.verts.new(b0 + n * 0.004)]
            for f in ((0, 1, 2), (0, 2, 3), (1, 3, 2), (0, 3, 1)):
                b.faces.new([v[x] for x in f])
            bmesh.ops.recalc_face_normals(b, faces=b.faces)
            p.add(b, "frost", bevel=0, smooth=10)

    def flood(P):
        d = ell(P, (0.0, -0.200, 0.0), (0.232, 0.045, 0.225))
        for k, (x, z, w) in enumerate(((0.03, 0.10, 0.040), (-0.05, 0.10, 0.028), (0.105, 0.02, 0.036), (-0.105, -0.03, 0.040), (0.0, -0.105, 0.042), (-0.12, 0.09, 0.02))):
            d = smin(d, chain(P, [(x * 0.95, -0.030, z * 0.95), (x * 1.10, -0.10, z * 1.15), (x * 1.3, -0.19, z * 1.3)], [w * 0.40, w * 0.55, w], 0.02), 0.03)
        d = d + 0.004 * np.sin(P[:, 0] * 60) * np.sin(P[:, 2] * 53 + 1)
        return smax(d, -(P[:, 1] + 0.200), 0.002)

    sculpt(p, flood, (-0.245, -0.205, -0.245), (0.245, 0.0, 0.245), "frost", 1100, 0.0095, lambda P: coat(P, (0.92, 0.98, 1.0)), smooth=70)
    for k in range(9):
        a = 2 * math.pi * k / 9 + r.uniform(-0.2, 0.2)
        q = Vector((math.cos(a) * 0.165, -0.175, math.sin(a) * 0.165))
        cluster(p, q, (math.cos(a) * 0.35, 1, math.sin(a) * 0.35), r.uniform(0.07, 0.13), 4)
    for sx in (-1, 1):
        for z in (-0.08, 0.05):
            icicle(p, (sx * 0.160, 0.170, z), r.uniform(0.08, 0.12), 0.011)
            icicle(p, (z, 0.170, sx * 0.160), r.uniform(0.08, 0.13), 0.011)
    return p


# ==== Seedlings: a tray that somebody worries about =====================================================

GREENS = [(1.0, 1.0, 1.0), (1.25, 1.10, 0.75), (0.80, 1.0, 1.05), (1.35, 1.05, 0.60)]


def tray(p, i):
    r = p.random
    h, y0, y1 = 0.172, -0.186, -0.092
    for s in (-1, 1):
        wood, tint = ("wood", (1.05, 1.0, 0.95)) if i == 0 else ("enamel_blue", (1, 1, 1))
        p.box((0, (y0 + y1) / 2, s * h), (2 * h + 0.022, y1 - y0, 0.014), wood, grain=0, bevel=0.004, tint=tint)
        p.box((s * h, (y0 + y1) / 2, 0), (0.014, y1 - y0, 2 * h - 0.014), wood, grain=2, bevel=0.004, tint=tint)
        p.box((s * 0.11, -0.193, 0), (0.04, 0.014, 2 * h), "wood_dark", grain=2, bevel=0.003)
        for t in (-1, 1):
            # Tin corners.
            p.box((s * (h + 0.0015), (y0 + y1) / 2, t * (h + 0.0015)), (0.034, y1 - y0 + 0.004, 0.034), "copper" if i == 0 else "steel", bevel=0.003)
    p.box((0, -0.180, 0), (2 * h, 0.012, 2 * h), "wood_dark", bevel=0)

    def earth(P):
        d = P[:, 1] + 0.112 - 0.010 * np.sin(P[:, 0] * 31 + i) * np.sin(P[:, 2] * 37) - 0.004 * np.sin(P[:, 0] * 97 + P[:, 2] * 71)
        return smax(d, block(P, (0, -0.13, 0), (h - 0.004, 0.06, h - 0.004), 0.004), 0.002)

    sculpt(p, earth, (-0.18, -0.15, -0.18), (0.18, -0.08, 0.18), "soil", 260, 0.012, tint=(1.0, 1.0, 1.0), smooth=30)
    for _ in range(9):
        p.ball((r.uniform(-0.15, 0.15), -0.106, r.uniform(-0.15, 0.15)), r.uniform(0.006, 0.011), "stone", squash=(1, 0.7, 1), detail=1, smooth=20)
    # Bent-willow hoops; the cord on them is where hands go.
    for s in (-1, 1):
        x = s * (h + 0.014)
        hoop = [(x, -0.150, -0.105), (x + s * 0.004, -0.02, -0.100), (x + s * 0.004, 0.062, -0.072), (x + s * 0.004, 0.062, 0.072), (x + s * 0.004, -0.02, 0.100), (x, -0.150, 0.105)]
        p.tube(hoop, 0.0075, "wood_pale", sides=7, bend=0.05)
        grip(p, (x + s * 0.004, 0.062, -0.056), (x + s * 0.004, 0.062, 0.056), 0.0145)
        for z in (-0.104, 0.104):
            for y in (-0.125, -0.158):
                p.rod((x + s * 0.004, y, z), 0.0105, 0.008, "brass", sides=7, bevel=0)


def sprout(p, base, tall, lean, leaves=6, size=0.055, tint=(1, 1, 1), stake=None, bloom=None, wide=0.6):
    """A stem with leaves that get smaller as it goes up, and usually something holding it."""
    r = p.random
    b = Vector(base)
    top = b + Vector((lean[0], tall, lean[1]))
    mid = b.lerp(top, 0.5) + Vector((-lean[0] * 0.35 + 0.004, 0, -lean[1] * 0.35))
    path = _walk(kit.rounded([b, mid, top], 0.08, 5), 0.012)
    p.tube(path, lambda t: 0.0040 - 0.0016 * t, "leaf", sides=5, bend=0, tint=(0.95, 1.05, 0.7))
    for k in range(leaves):
        t = 0.30 + 0.66 * k / max(1, leaves - 1)
        q = path[min(len(path) - 1, round(t * (len(path) - 1)))]
        a = k * 2.4 + r.uniform(-0.3, 0.3)
        s = size * 1.38 * (1.12 - 0.50 * t)
        leaf(p, q, (math.cos(a), 0.50 + 0.35 * t, math.sin(a)), s, s * wide, 0.55, tuple(c * r.uniform(0.9, 1.1) for c in tint), steps=3)
    if bloom:
        for k in range(5):
            a = 2 * math.pi * k / 5
            leaf(p, top, (math.cos(a), 0.45, math.sin(a)), 0.022, 0.018, 0.2, bloom, "white", steps=3)
        p.ball(top + Vector((0, 0.005, 0)), 0.0065, "white", detail=1, tint=(0.98, 0.75, 0.25))
    if stake:
        c, colour = stake
        q = b + Vector((0.012, 0, -0.006))
        p.rod((q.x, q.y + tall * 0.42, q.z), 0.0036, tall * 0.95, "wood_pale", sides=5, bevel=0)
        for t in (0.35, 0.70):
            s = path[round(t * (len(path) - 1))]
            w = Vector((q.x, s.y, q.z))
            p.tube([w + Vector((0.006, 0, -0.004)), s + Vector((-0.006, 0, 0.004)), s + Vector((-0.004, 0.003, 0.007)), w + Vector((0.004, 0.003, -0.007))], 0.0020, "cotton", sides=4, bend=0.005, closed=True, tint=colour)
    return top


def seedlings(i):
    p = Part(f"Seedlings {i}", 400 + i)
    tray(p, i)
    if i == 0:
        # A little trellis of sticks, a scarf, a can with a drop left.
        for k, x in enumerate((-0.075, -0.025, 0.025, 0.075)):
            p.rod((x, 0.010 + 0.01 * (k % 2), -0.115), 0.0040, 0.250, "wood_pale", sides=5, turn=(0, 0, (x * -90)), bevel=0)
        for y in (-0.030, 0.040, 0.095):
            p.rod((0, y, -0.110), 0.0036, 0.205, "wood_pale", axis="x", sides=5, turn=(0, 0, 2 - y * 20), bevel=0)
        for x in (-0.075, 0.025):
            knot(p, (x * 1.02, 0.040, -0.104), 0.0020, 0.010, tint=(0.62, 0.20, 0.14))
        watering_can(p, (0.105, -0.108, 0.105), (0, 210, 0))
        snail(p, (-0.172, -0.092, 0.075), (0, 10, 0))
        teacup(p, (-0.108, -0.108, 0.112))
    else:
        # A bent-wire greenhouse nobody finished, a lamp to read by, a moth.
        for z in (-0.125, -0.03):
            p.tube([(-0.150, -0.12, z), (-0.150, 0.09, z), (-0.05, 0.200, z), (0.05, 0.200, z), (0.150, 0.09, z), (0.150, -0.12, z)], 0.0030, "copper", sides=5, bend=0.12)
        p.tube([(0, 0.196, -0.135), (0, 0.196, -0.018)], 0.0030, "copper", sides=5)
        # The lamp hangs from the wire.
        p.tube([(0.0, 0.196, -0.030), (0.004, 0.176, -0.028), (0.0, 0.158, -0.030)], 0.0018, "rubber", sides=4)
        p.lathe((0.0, 0.118, -0.030), [(0.036, 0.0), (0.034, 0.004), (0.012, 0.030), (0.010, 0.042), (0.0, 0.044)], "enamel_cream", sides=12, bevel=0)
        p.lathe((0.0, 0.117, -0.030), [(0.034, 0.001), (0.010, 0.027), (0.0, 0.028)], "white", sides=12, bevel=0, tint=(0.95, 0.85, 0.6))
        p.ball((0.0, 0.121, -0.030), 0.012, "glow", detail=1, tint=(1.0, 0.72, 0.36))
        bootpot(p, (0.105, -0.115, 0.090), (0, -25, 0))
        tin(p, (-0.112, -0.088, 0.105), (0, 160, 4), 0.034, 0.034, (0.55, 0.22, 0.18))
        mushrooms(p, (0.0, -0.106, 0.150))
    return p


def greenery(i):
    """The living part. It goes when the tray is ruined."""
    p = Part(f"Seedlings {i} Whole", 410 + i)
    red = (0.62, 0.20, 0.14)
    if i == 0:
        # Peas up the trellis.
        for k, x in enumerate((-0.080, -0.028, 0.030, 0.080)):
            top = sprout(p, (x, -0.108, -0.100), 0.245 + 0.03 * (k % 2), (0.012 * (-1) ** k, -0.008), 8, 0.052, GREENS[k % 4], bloom=(0.95, 0.75, 0.85) if k % 2 else None)
            tendril(p, top + Vector((0, -0.06, 0.006)), (0.03 * (-1) ** k, 0.02, 0.03))
        a = sprout(p, (0.015, -0.108, 0.030), 0.200, (0.010, 0.020), 7, 0.066, GREENS[1], stake=(0, red))
        scarf(p, (0.017, -0.035, 0.036))
        sprout(p, (-0.085, -0.108, 0.010), 0.120, (-0.02, 0.01), 6, 0.050, GREENS[2], stake=(0, (0.9, 0.85, 0.7)))
        sprout(p, (0.110, -0.108, 0.010), 0.110, (0.015, 0.012), 5, 0.048, GREENS[3])
        sprout(p, (-0.108, -0.075, 0.112), 0.078, (0.006, 0.010), 5, 0.040, GREENS[0], bloom=(1.0, 0.92, 0.55))
        sprout(p, (-0.030, -0.108, 0.115), 0.050, (0.0, 0.012), 3, 0.034, GREENS[1])
        sprout(p, (0.040, -0.108, 0.120), 0.042, (0.004, 0.010), 2, 0.030, GREENS[1])
    else:
        sprout(p, (0.0, -0.108, -0.040), 0.150, (0.004, 0.030), 8, 0.075, GREENS[2], wide=0.75)
        sprout(p, (-0.085, -0.108, -0.080), 0.215, (0.020, 0.006), 9, 0.066, GREENS[0], stake=(0, (0.22, 0.32, 0.46)), bloom=(0.72, 0.62, 0.95))
        sprout(p, (0.085, -0.108, -0.085), 0.200, (-0.012, 0.012), 8, 0.062, GREENS[1], stake=(0, red), bloom=(0.72, 0.62, 0.95))
        sprout(p, (-0.112, -0.060, 0.105), 0.115, (-0.008, 0.016), 6, 0.052, GREENS[3])
        sprout(p, (0.100, -0.055, 0.075), 0.120, (0.016, 0.010), 7, 0.056, GREENS[0], stake=(0, (0.9, 0.85, 0.7)))
        sprout(p, (-0.040, -0.108, 0.080), 0.070, (0.0, 0.016), 4, 0.040, GREENS[1])
        sprout(p, (0.035, -0.108, 0.060), 0.060, (0.006, 0.014), 4, 0.038, GREENS[2])
    return p


def tendril(p, at, way):
    at, way = Vector(at), Vector(way)
    pts = [at]
    for k in range(13):
        t = k / 12
        a = t * 9
        pts.append(at + way * (0.4 + 0.6 * t) + Vector((math.cos(a), math.sin(a), 0)) * 0.012 * (1 - 0.8 * t))
    p.tube(pts, 0.0015, "leaf", sides=3, bend=0, tint=(1.1, 1.1, 0.7), smooth=80)


def scarf(p, at):
    x, y, z = at
    for k, c in enumerate(((0.62, 0.20, 0.14), (0.93, 0.86, 0.70), (0.62, 0.20, 0.14))):
        rr = 0.0135 + 0.001 * (k % 2)
        p.tube([(x + rr * math.cos(t), y + k * 0.0095 + 0.002 * math.sin(t), z + rr * math.sin(t)) for t in (q * math.pi / 4 for q in range(8))], 0.0065, "cotton", sides=5, bend=0, closed=True, tint=c)
    ribbon(p, [(x + 0.010, y + 0.010, z + 0.013), (x + 0.016, y - 0.012, z + 0.024), (x + 0.013, y - 0.045, z + 0.022)], 0.017, 0.005, "cotton", side=(1, 0, -0.4), step=0.012, tint=(0.62, 0.20, 0.14))
    ribbon(p, [(x + 0.004, y + 0.010, z + 0.014), (x - 0.008, y - 0.010, z + 0.026), (x - 0.006, y - 0.034, z + 0.027)], 0.017, 0.005, "cotton", side=(1, 0, 0.3), step=0.012, tint=(0.62, 0.20, 0.14))


def watering_can(p, at, turn):
    with p.at(at, turn):
        p.lathe((0, 0, 0), [(0, 0), (0.030, 0), (0.032, 0.003), (0.027, 0.045), (0.028, 0.048), (0.022, 0.050), (0.022, 0.044), (0, 0.040)], "enamel_blue", sides=12, bevel=0)
        p.tube([(0.024, 0.012, 0), (0.045, 0.030, 0), (0.058, 0.058, 0)], 0.0045, "enamel_blue", sides=6, bend=0.02)
        p.lathe((0.060, 0.063, 0), [(0.004, -0.008), (0.012, 0.003), (0.0, 0.006)], "brass", sides=8, turn=(0, 0, -32), bevel=0)
        p.tube([(-0.026, 0.040, 0), (-0.052, 0.046, 0), (-0.048, 0.012, 0), (-0.029, 0.010, 0)], 0.0034, "steel", sides=5, bend=0.018)
        p.tube([(0, 0.046, -0.022), (0, 0.074, -0.014), (0, 0.074, 0.014), (0, 0.046, 0.022)], 0.0028, "steel", sides=5, bend=0.014)


def snail(p, at, turn):
    """Along for the ride."""
    with p.at(at, turn):
        p.tube([(0, 0.004, -0.030), (0, 0.005, -0.005), (0, 0.007, 0.018), (0, 0.016, 0.026), (0, 0.020, 0.028)], lambda t: 0.0025 + 0.0052 * math.sin(math.pi * min(1, t * 0.8 + 0.1)), "white", sides=6, bend=0.01, tint=(0.62, 0.55, 0.42))
        pts = [(0, 0.024 + (0.016 - 0.0135 * t) * math.sin(t * 13 - 1.2), -0.004 + (0.016 - 0.0135 * t) * math.cos(t * 13 - 1.2)) for t in (k / 18 for k in range(19))]
        p.tube(pts, lambda t: 0.0085 - 0.0045 * t, "white", sides=7, bend=0, tint=(0.62, 0.30, 0.20), smooth=80)
        for s in (-1, 1):
            p.tube([(s * 0.002, 0.020, 0.027), (s * 0.006, 0.032, 0.031)], 0.0012, "white", sides=4, tint=(0.62, 0.55, 0.42))
            p.ball((s * 0.006, 0.033, 0.031), 0.0024, "rubber", detail=1)


def teacup(p, at):
    """Chipped, so it's a plant pot now."""
    with p.at(at, (0, 30, 0)):
        p.lathe((0, 0, 0), [(0, -0.004), (0.020, -0.004), (0.022, 0.004), (0.032, 0.018), (0.036, 0.040), (0.033, 0.040), (0.030, 0.034)], "ceramic", sides=14, bevel=0, smooth=60)
        p.lathe((0, 0, 0), [(0.0355, 0.030), (0.0362, 0.0305), (0.0367, 0.034), (0.0360, 0.0345)], "enamel_blue", sides=14, bevel=0)
        p.rod((0, 0.030, 0), 0.031, 0.006, "soil", sides=12, bevel=0)
        p.tube([(0.034, 0.032, 0), (0.054, 0.030, 0), (0.050, 0.010, 0), (0.028, 0.012, 0)], 0.0036, "ceramic", sides=6, bend=0.014)


def bootpot(p, at, turn):
    """One small boot. The other is presumably on somebody."""
    def field(P):
        d = cap(P, (0, 0.022, -0.012), (0, 0.064, -0.014), 0.023, 0.025)
        d = smin(d, ell(P, (0, 0.016, 0.022), (0.023, 0.019, 0.036)), 0.016)
        d = smax(d, P[:, 1] - 0.070, 0.002)
        d = smax(d, -cap(P, (0, 0.058, -0.014), (0, 0.10, -0.014), 0.0205), 0.002)
        return smax(d, -P[:, 1], 0.002)

    with p.at(at, turn):
        sculpt(p, field, (-0.035, -0.005, -0.05), (0.035, 0.08, 0.065), "leather", 420, 0.005, rub=0.5)
        p.slab([(x * 0.027, z) for x, z in ((-0.7, -0.036), (0.7, -0.036), (0.9, -0.015), (0.8, 0.005), (1.0, 0.030), (0.7, 0.056), (0, 0.063), (-0.7, 0.056), (-1.0, 0.030), (-0.8, 0.005), (-0.9, -0.015))],
               0.007, "rubber", at=(0, 0.002, 0), turn=(90, 0, 0), bevel=0.001)
        p.rod((0, 0.058, -0.014), 0.0205, 0.008, "soil", sides=9, bevel=0)
        for k in range(3):
            y, z = 0.040 + k * 0.011, 0.0165 - k * 0.0025
            p.tube([(-0.012, y, z - 0.002), (0.012, y + 0.004, z - 0.002)], 0.0019, "cotton", sides=4, tint=(0.62, 0.20, 0.14))


def mushrooms(p, at):
    r = p.random
    for k, (x, z, t) in enumerate(((0, 0, 0.034), (0.024, 0.006, 0.024), (-0.020, 0.008, 0.020), (0.010, 0.016, 0.014))):
        q = Vector(at) + Vector((x, 0, z))
        p.rod(q + Vector((0, t / 2, 0)), 0.0045, t, "white", sides=6, bevel=0, tint=(0.92, 0.88, 0.76))
        p.lathe(q + Vector((0, t - 0.003, 0)), [(0.004, 0.0), (0.0145, 0.0), (0.0150, 0.003), (0.010, 0.0105), (0, 0.013)], "white", sides=9, bevel=0, tint=(0.70, 0.55, 0.62), smooth=70, turn=(r.uniform(-8, 8), 0, r.uniform(-8, 8)))


def seedlings_scuffed(i, skin):
    p = Part(f"Seedlings {i} Scuffed", 420 + i)
    r = p.random
    for face in range(4):
        a = math.radians(90 * face)
        n = Vector((math.sin(a), 0, math.cos(a)))
        u = Vector((math.cos(a), 0, -math.sin(a)))
        if face % 2 == 0:
            crack(p, skin, zigzag(r, n * 0.18 + u * 0.04 + Vector((0, -0.092, 0)), n * 0.18 + u * -0.02 + Vector((0, -0.186, 0)), 6, 0.010), -n, 0.012)
        scrapes(p, skin, n * 0.18 + u * -0.085 + Vector((0, -0.135, 0)), -n, 0.11, 22, 3)
        # Soil over the edge.
        for k in range(2):
            x = r.uniform(-0.12, 0.12)
            c = n * 0.180 + u * x

            def slip(P, c=c, n=n):
                d = cap(P, tuple(c + Vector((0, -0.092, 0)) - n * 0.012), tuple(c + Vector((0, -0.145, 0)) + n * 0.002), 0.020, 0.010)
                return d + 0.003 * np.sin(P[:, 0] * 180) * np.sin(P[:, 1] * 160 + P[:, 2] * 170)

            sculpt(p, slip, c + Vector((-0.04, -0.17, -0.04)), c + Vector((0.04, -0.06, 0.04)), "soil", 90, 0.0085, smooth=40)
    # Torn leaves, lying where they fell.
    for k in range(9):
        a = r.uniform(0, 6.3)
        q = Vector((math.cos(a) * r.uniform(0.05, 0.16), -0.088, math.sin(a) * r.uniform(0.05, 0.16)))
        leaf(p, q, (math.cos(a * 3), 0.12, math.sin(a * 3)), 0.050, 0.030, 0.2, (1.5, 1.2, 0.5))
    # A bent stem in a splint.
    p.tube([(0.050, -0.105, 0.085), (0.052, -0.04, 0.095), (0.085, -0.050, 0.120), (0.100, -0.080, 0.130)], 0.0042, "leaf", sides=5, bend=0.008, tint=(1.3, 1.1, 0.6))
    leaf(p, (0.098, -0.076, 0.128), (0.4, -0.8, 0.4), 0.055, 0.034, 0.1, (1.5, 1.2, 0.5))
    p.box((0.052, -0.050, 0.094), (0.008, 0.055, 0.004), "wood_pale", bevel=0.001, turn=(0, 0, 8))
    for y in (-0.062, -0.040):
        p.box((0.051, y, 0.094), (0.014, 0.007, 0.012), "white", bevel=0.001, tint=(0.95, 0.90, 0.82))
    return p


def seedlings_ruined(i, skin):
    p = Part(f"Seedlings {i} Ruined", 440 + i)
    r = p.random
    s = 1 if i == 0 else -1

    def slump(P):
        d = ell(P, (s * 0.02, -0.120, 0.05), (0.150, 0.045, 0.125))
        d = smin(d, chain(P, [(s * 0.03, -0.095, 0.13), (s * 0.04, -0.11, 0.195), (s * 0.03, -0.175, 0.200)], [0.050, 0.030, 0.038], 0.03), 0.03)
        d = smin(d, ell(P, (s * 0.02, -0.205, 0.180), (0.165, 0.045, 0.062)), 0.03)
        d = d + 0.005 * np.sin(P[:, 0] * 90 + 1) * np.sin(P[:, 2] * 80) + 0.003 * np.sin(P[:, 0] * 170 + P[:, 1] * 150)
        d = smax(d, P[:, 2] - 0.238, 0.004)
        return smax(d, -(P[:, 1] + 0.200), 0.002)

    sculpt(p, slump, (-0.21, -0.205, -0.10), (0.21, -0.04, 0.245), "soil", 700, 0.0095, smooth=35, tint=(1, 1, 1))
    dead = [(0.44, 0.33, 0.21), (0.32, 0.23, 0.16), (0.56, 0.46, 0.30)]
    # What stood up now hangs over the side.
    ends = [((0.10, -0.10, -0.08), (0.12, 0.03, -0.07), (0.198, -0.01, -0.05), (0.206, -0.12, -0.04)),
            ((-0.09, -0.10, -0.09), (-0.10, 0.05, -0.08), (-0.190, 0.02, -0.06), (-0.205, -0.10, -0.05)),
            ((-0.02, -0.10, -0.10), (-0.02, 0.09, -0.09), (0.03, 0.09, 0.0), (0.05, -0.02, 0.05)),
            ((0.05, -0.09, 0.07), (0.055, 0.03, 0.09), (0.09, 0.02, 0.185), (0.10, -0.13, 0.206)),
            ((-0.07, -0.09, 0.06), (-0.075, 0.00, 0.09), (-0.095, 0.0, 0.185), (-0.11, -0.12, 0.208)),
            ((0.0, -0.09, -0.10), (0.0, 0.02, -0.12), (0.01, 0.01, -0.195), (0.02, -0.11, -0.206))]
    for k, pts in enumerate(ends):
        path = _walk(kit.rounded([Vector(q) for q in pts], 0.05, 5), 0.014)
        p.tube(path, lambda t: 0.0048 - 0.0018 * t, "leaf", sides=5, bend=0, tint=(1.0, 0.42, 0.25))
        n = len(path)
        for j in range(6):
            q = path[round((0.42 + 0.58 * j / 5) * (n - 1))]
            out = Vector((q.x, 0, q.z)).normalized()
            d = Vector((out.x * 0.35 + r.uniform(-0.5, 0.5), -1.0, out.z * 0.35 + r.uniform(-0.5, 0.5)))
            leaf(p, q, d, r.uniform(0.055, 0.080), 0.030, 0.0, dead[(j + k) % 3], "paper", cup=0.7, up=(out.x, 0.2, out.z))
    # One came right out: its roots are the palest thing here.
    root = Vector((-s * 0.060, -0.066, 0.110))
    p.ball(root, 0.026, "soil", squash=(1.1, 0.8, 1.0), detail=1, smooth=20, tint=(1.6, 1.5, 1.4))
    for k in range(9):
        a = 2 * math.pi * k / 9 + r.uniform(-0.2, 0.2)
        d = Vector((math.cos(a), 0.25 + 0.4 * (k % 2), math.sin(a)))
        side = Vector((-math.sin(a), 0.2, math.cos(a))) * r.uniform(-0.02, 0.02)
        p.tube([root + d * 0.018, root + d * 0.042 + side, root + d * 0.066 - side - Vector((0, 0.022, 0))], lambda t: 0.0034 - 0.0024 * t, "white", sides=4, bend=0.02, steps=2, tint=(0.95, 0.90, 0.78))
    # A pot in three pieces, and the front board off.
    splintered(p, (-s * 0.165, -0.150, 0.188), (-s * 0.02, -0.120, 0.234), 0.070, 0.011, "wood" if i == 0 else "enamel_blue")
    for k, (x, z, t) in enumerate(((s * 0.12, 0.165, 20), (s * 0.075, 0.205, 100), (-s * 0.05, 0.215, 200))):
        p.lathe((x, -0.150, z), [(0.034, -0.030), (0.040, 0.0), (0.044, 0.030), (0.039, 0.030), (0.035, 0.0), (0.030, -0.030)], "ceramic", sides=5, arc=110, turn=(35, t, 25 - 20 * k), bevel=0, tint=(0.95, 0.9, 0.8))
    return p


# ==== Scrap: a ship, folded up =========================================================================


def jagged(r, x, y0, y1, bite=0.03, steps=5):
    """The torn end of a sheet, from y0 to y1."""
    return [(x + r.uniform(-bite, bite) * (1 if 0 < k < steps else 0.4), y0 + (y1 - y0) * k / steps) for k in range(steps + 1)]


def curved_plate(p, x0, x1, radius, a0, a1, centre, surface, thick=0.007, tint=(1, 1, 1), bite=0.03, hole=None, **how):
    """Hull plate, still holding the ship's curve; both ends torn. Angles run from +z up towards +y."""
    r = p.random
    nx, na = 14, 7
    ends = [[r.uniform(-bite, bite) for _ in range(na + 1)] for _ in range(2)]
    b = bmesh.new()

    def at(i, j, d):
        t, u = i / nx, j / na
        x = x0 + ends[0][j] + (x1 + ends[1][j] - x0 - ends[0][j]) * t
        a = math.radians(a0 + (a1 - a0) * u)
        return (x, centre[0] + (radius + d) * math.sin(a), centre[1] + (radius + d) * math.cos(a))

    skins = [[[b.verts.new(at(i, j, d)) for j in range(na + 1)] for i in range(nx + 1)] for d in (thick, 0)]
    gone = set()
    if hole:
        for i in range(nx):
            for j in range(na):
                c = Vector(at(i + 0.5, j + 0.5, 0))
                if (c - Vector(hole[0])).length < hole[1]:
                    gone.add((i, j))
    for i in range(nx):
        for j in range(na):
            if (i, j) in gone:
                continue
            for k, s in enumerate(skins):
                q = (s[i][j], s[i + 1][j], s[i + 1][j + 1], s[i][j + 1])
                b.faces.new(q if k else tuple(reversed(q)))
    o, n = skins
    for i in range(nx):
        for j in (0, na):
            b.faces.new((o[i][j], o[i + 1][j], n[i + 1][j], n[i][j]))
    for j in range(na):
        for i in (0, nx):
            b.faces.new((o[i][j], o[i][j + 1], n[i][j + 1], n[i][j]))
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    p.add(b, surface, bevel=0, smooth=35, tint=tint, base_wear=0.12, **how)

    def on(x, a, d=thick):
        a = math.radians(a)
        return Vector((x, centre[0] + (radius + d) * math.sin(a), centre[1] + (radius + d) * math.cos(a))), Vector((0, math.sin(a), math.cos(a)))
    return on


def portlight(p, at, way, r, glass=(0.10, 0.16, 0.20), lit=None):
    way = Vector(way).normalized()
    kept = p.origin
    p.origin = kept @ Matrix.Translation(Vector(at)) @ Vector((0, 1, 0)).rotation_difference(way).to_matrix().to_4x4()
    p.lathe((0, 0, 0), [(r * 0.80, -0.004), (r * 0.80, 0.010), (r * 0.95, 0.014), (r * 1.18, 0.010), (r * 1.22, 0.0), (r * 1.22, -0.008)], "brass", sides=16, bevel=0, smooth=35)
    p.lathe((0, 0, 0), [(0, 0.004), (r * 0.82, 0.004)], "glow" if lit else "ceramic", sides=16, bevel=0, tint=lit or glass)
    for k in range(6):
        a = math.radians(60 * k)
        p.rivets([(math.cos(a) * r * 1.06, 0.012, math.sin(a) * r * 1.06)], (0, 1, 0), "steel", r * 0.09, 5)
    p.box((r * 1.32, 0.002, 0), (r * 0.25, 0.012, r * 0.55), "brass", bevel=0.002)
    p.origin = kept


def girder(p, x0, x1, at, h, w, surface, turn=(0, 0, 0), tint=(1, 1, 1)):
    """Lightened with holes, so it came off something that had to fly."""
    r = p.random
    long = x1 - x0
    web = [(-long / 2 + a, b) for a, b in jagged(r, 0, h / 2, -h / 2, 0.02, 4)]
    web += [(long / 2 + a, b) for a, b in jagged(r, 0, -h / 2, h / 2, 0.02, 4)]
    n = int(long / 0.17)
    holes = [list(reversed(arc(((k - (n - 1) / 2) * 0.165, 0), h * 0.27, 0, 330, 11))) for k in range(n)]
    with p.at((( x0 + x1) / 2, *at), turn):
        p.slab(web, 0.007, surface, at=(0, 0, -0.0035), holes=holes, bevel=0.0012, tint=tint, grain=0)
        for s in (-1, 1):
            p.box((r.uniform(-0.01, 0.01), s * h / 2, 0), (long - 0.03, 0.008, w), surface, grain=0, bevel=0.002, tint=tint)
        for k in range(n - 1):
            x = (k - (n - 2) / 2) * 0.165
            for s in (-1, 1):
                p.rivets([(x, h / 2 + 0.004, s * w * 0.30)], (0, 1, 0), "steel", 0.006, 5)


def flange(p, at, r, axis="x", turn=(0, 0, 0)):
    p.rod(at, r * 1.75, 0.014, "iron", axis=axis, sides=12, bevel=0.002, turn=turn)
    x, y, z = at
    for k in range(4):
        a = math.radians(90 * k + 20)
        p.rod((x, y + math.cos(a) * r * 1.38, z + math.sin(a) * r * 1.38), 0.0055, 0.024, "steel", axis=axis, sides=6, bevel=0)


def lash(p, x, turns=3, r=0.0085, tint=(0.80, 0.68, 0.48), hitch=True, spread=1.75):
    """Turns pulled tight, finished with a hitch and two ends."""
    lines = []
    for k in range(turns):
        xx = x + (k - (turns - 1) / 2) * r * spread
        line = belt_line(p, xx, r * 0.85)
        lines.append((xx, line))
    top = None
    for xx, line in lines:
        rope(p, line, r, tint, bend=0.012, closed=True, step=0.036)
        top = max(line, key=lambda q: q.y + q.z * 0.8)
    if hitch:
        n = Vector((0, 0.78, 0.62))
        q = top + n * r * 1.3
        knot(p, q, r * 0.95, 0.026, (-50, 0, 25), tint)
        rope(p, [q + Vector((-0.012, 0, 0)), q + Vector((-0.045, 0.006, 0.012)), q + Vector((-0.070, -0.020, 0.030)), q + Vector((-0.078, -0.055, 0.034))], r * 0.85, tint, fray=True)
        rope(p, [q + Vector((0.012, 0, 0)), q + Vector((0.030, 0.004, 0.018)), q + Vector((0.040, -0.030, 0.034))], r * 0.85, tint, fray=True)


def sling(p, side, at=0.55):
    """A canvas strop round everything, with a grip on each flank."""
    for x in (side * (at - 0.085), side * (at + 0.075)):
        line = belt_line(p, x, 0.004)
        ribbon(p, line, 0.030, 0.005, "leather", side=(1, 0, 0), closed=True, bend=0.012, step=0.07, smooth=60)
    for z in (-1, 1):
        a, b = side * (at - 0.085), side * (at + 0.075)
        reach = 0.172
        for q, t in ((a, 1), (b, -1)):
            p.tube([(q, -0.004, z * (reach - 0.020)), (q, 0.012, z * (reach + 0.022)), (q + t * side * 0.020, 0.012, z * (reach + 0.024))], 0.0065, "steel", sides=6, bend=0.018, steps=3)
        grip(p, (side * (at - 0.068), 0.012, z * (reach + 0.024)), (side * (at + 0.058), 0.012, z * (reach + 0.024)), 0.0155)


def grip(p, a, b, r):
    """Orange cord, wound close: something for a whole hand."""
    a, b = Vector(a), Vector(b)
    long = (b - a).length
    n = max(4, round(long / (r * 1.25)))
    prof = [(0, -long / 2), (r * 0.85, -long / 2)]
    for k in range(n):
        y = -long / 2 + long * (k + 0.5) / n
        prof += [(r * 1.05, y), (r * 0.86, y + long * 0.5 / n)]
    prof += [(0, long / 2)]
    kept = p.origin
    p.origin = kept @ Matrix.Translation((a + b) / 2) @ Vector((0, 1, 0)).rotation_difference((b - a).normalized()).to_matrix().to_4x4()
    p.lathe((0, 0, 0), prof, "cotton", sides=6, bevel=0, tint=ORANGE, smooth=35)
    p.origin = kept


def screwblade(p, x, R, surface="brass", bent=True):
    """The propeller, one blade the worse for something."""
    p.lathe((x, 0, 0), [(0, -0.045), (0.020, -0.040), (0.036, -0.012), (0.038, 0.020), (0.030, 0.030), (0, 0.030)], surface, sides=12, turn=(0, 0, -90), bevel=0, smooth=50)
    for k in range(3):
        b = bmesh.new()
        curl = 0.055 if bent and k == 1 else 0.010
        rows = []
        for j in range(8):
            t = j / 7
            y = 0.022 + (R - 0.022) * t
            w = (0.020 + 0.060 * math.sin(min(1.0, t * 1.02) * 2.55) ** 0.9) * (1 if j < 7 else 0.45)
            twist = math.radians(58 - 40 * t)
            row = []
            for side in (1, -1):
                for m in range(5):
                    u = m / 4 - 0.5
                    thick = side * 0.0055 * (1 - (2 * u) ** 2) * (1.1 - 0.6 * t)
                    lead = 0.018 * t * t
                    v = Vector((math.cos(twist) * thick + math.sin(twist) * u * w, y - 0.030 * t * (2 * u) ** 2 * (j == 7), math.cos(twist) * (u * w + lead) - math.sin(twist) * thick))
                    v.x -= curl * max(0, t - 0.4) ** 2 * 2.6
                    row.append(b.verts.new(v))
            rows.append(row)
        for lo, hi in zip(rows, rows[1:]):
            for o, flip in ((0, False), (5, True)):
                for m in range(4):
                    f = (lo[o + m], lo[o + m + 1], hi[o + m + 1], hi[o + m])
                    b.faces.new(tuple(reversed(f)) if flip else f)
        bmesh.ops.remove_doubles(b, verts=b.verts, dist=0.0002)
        bmesh.ops.holes_fill(b, edges=b.edges)
        bmesh.ops.recalc_face_normals(b, faces=b.faces)
        with p.at((x, 0, 0), (120 * k + 20, 0, 0)):
            p.add(b, surface, bevel=0, smooth=60, base_wear=0.18)


def helm(p, x, R):
    """The wheel, less two spokes and a stretch of rim."""
    with p.at((x, 0, 0), (0, 0, -90)):
        p.lathe((0, 0, 0), [(0, -0.024), (0.034, -0.024), (0.038, -0.012), (0.038, 0.012), (0.034, 0.024), (0.014, 0.026), (0.010, 0.032), (0, 0.032)], "brass", sides=12, bevel=0)
        for k in range(8):
            if k in (2, 3):
                continue
            a = 45 * k + 12
            with p.at((0, 0, 0), (0, a, 0)):
                p.lathe((0, 0, 0.028), [(0.007, 0.0), (0.010, 0.012), (0.006, 0.022), (0.010, 0.045), (0.007, 0.070), (0.009, 0.092), (0.006, 0.098), (0.0105, 0.116), (0.008, 0.134), (0, 0.140)],
                        "wood", sides=7, turn=(90, 0, 0), bevel=0, smooth=60)
        rim = [(R * 0.70, -0.014), (R * 0.82, -0.014), (R * 0.84, 0.0), (R * 0.82, 0.014), (R * 0.70, 0.014), (R * 0.68, 0.0), (R * 0.70, -0.014)]
        p.lathe((0, 0, 0), rim, "wood", sides=20, arc=262, turn=(0, 170, 0), bevel=0, smooth=50)
        for k in (0, 1, 4, 5, 6, 7):
            with p.at((0, 0, 0), (0, 45 * k + 12, 0)):
                for y in (-0.0155, 0.0155):
                    p.rivets([(0, y, R * 0.76)], (0, 1 if y > 0 else -1, 0), "brass", 0.006, 5)


def scrap(i):
    p = Part(f"Scrap {i}", 500 + i)
    r = p.random
    if i == 0:
        girder(p, -0.600, 0.620, (-0.095, 0.050), 0.110, 0.085, "enamel_cream", turn=(4, 0, 0))
        # A rib of the hull, wood, snapped.
        timber = [(-0.60, -0.02), (-0.30, 0.028), (0.0, 0.045), (0.30, 0.036), (0.58, -0.005), (0.632, 0.0), (0.590, 0.020), (0.640, 0.040), (0.575, 0.060), (0.30, 0.100), (0.0, 0.112), (-0.30, 0.096), (-0.60, 0.050)]
        p.slab(timber, 0.060, "wood_dark", at=(0, -0.035, -0.150), bevel=0.006, grain=0, tint=(1.5, 1.4, 1.3))
        for x in (-0.42, -0.12, 0.14, 0.42):
            p.box((x, 0.050, -0.120), (0.036, 0.085, 0.070), "brass", bevel=0.003, turn=(0, 0, -x * 28))
        p.tube([(-0.56, -0.105, -0.075), (0.18, -0.110, -0.080), (0.34, -0.085, -0.080), (0.600, -0.105, -0.070)], 0.033, "copper", sides=10, bend=0.10)
        flange(p, (-0.555, -0.105, -0.075), 0.033)
        flange(p, (0.20, -0.108, -0.080), 0.033)
        p.rod((0.604, -0.105, -0.070), 0.027, 0.006, "rubber", axis="x", sides=10, bevel=0)
        # The sail, rolled, holding everything apart; the plate rides on it.
        p.tube([(-0.440, 0.035, 0.034), (-0.25, 0.046, 0.034), (0.0, 0.040, 0.036), (0.25, 0.047, 0.034), (0.430, 0.036, 0.034)], lambda t: 0.066 * (0.92 + 0.08 * math.cos(t * 25)), "cotton", sides=10, bend=0.1, tint=(0.80, 0.74, 0.60))
        for e in (-1, 1):
            q = [(e * 0.4365, 0.036 + rr * math.sin(a), 0.034 + rr * math.cos(a)) for a, rr in ((k * 0.7, 0.056 - 0.0022 * k) for k in range(22))]
            p.tube(q, 0.0042, "cotton", sides=4, bend=0, tint=(0.95, 0.90, 0.76))
        on = curved_plate(p, -0.235, 0.235, 0.205, 22, 96, (-0.050, -0.060), "enamel_red", bite=0.045)
        for a in (30, 88):
            for k in range(6):
                q, n = on(-0.17 + k * 0.069, a)
                p.rivets([q], n, "steel", 0.0068, 5)
        q, n = on(0.010, 58)
        portlight(p, q, n, 0.056)
        # Somebody's curtain, still up.
        for k, (dx, w) in enumerate(((-0.026, 0.026), (0.030, 0.020))):
            u = Vector((1, 0, 0))
            v = n.cross(u) * -1
            for j in range(3):
                x = dx + (j - 1) * w * 0.42
                p.tube([q + n * 0.0055 + u * x + v * 0.036 * (1 - abs(x) * 6), q + n * 0.0065 + u * (x * 1.15) - v * (0.020 - 0.012 * k)], 0.0062, "cotton", sides=4, bend=0, tint=(0.62, 0.20, 0.14) if j % 2 else (0.93, 0.86, 0.70))
        # A white stripe the paint shop was proud of.
        screwblade(p, -0.590, 0.160)
        p.rod((-0.48, 0, 0), 0.017, 0.26, "steel", axis="x", sides=10)
        rung(p, [(0.24, 0.055, -0.045), (0.62, 0.075, -0.040)], 0.085)
        cable(p, [(0.40, 0.040, 0.055), (0.48, 0.080, 0.080), (0.560, 0.030, 0.100), (0.600, -0.045, 0.105)], ("enamel_blue", "enamel_red", "enamel_cream"))
        nest = (0.505, 0.098, -0.110)
        birdhouse(p, nest)
        xs = (-0.335, 0.325)
    else:
        girder(p, -0.620, 0.580, (-0.090, -0.055), 0.115, 0.085, "rust", turn=(-6, 0, 0))
        # Decking, still nailed to its beam.
        for k, (z, a, b) in enumerate(((0.030, -0.50, 0.600), (0.090, -0.42, 0.630), (0.146, -0.55, 0.520))):
            out = [(x, y + z) for x, y in jagged(r, b, -0.027, 0.027, 0.035, 4)] + [(x, y + z) for x, y in jagged(r, a, 0.027, -0.027, 0.035, 4)]
            p.slab(out, 0.022, "deck", at=(0, -0.130, 0), turn=(90, 0, 0), bevel=0.003, grain=0, tint=(1.35, 1.2, 1.05))
        for x in (-0.30, 0.10, 0.42):
            p.box((x, -0.110, 0.088), (0.045, 0.020, 0.165), "wood_dark", bevel=0.004, grain=2)
        # A boiler, or the half of one worth keeping.
        p.lathe((-0.03, 0.036, 0.034), [(0, -0.42), (0.030, -0.415), (0.062, -0.39), (0.068, -0.37), (0.068, 0.36), (0.062, 0.38), (0.030, 0.405), (0, 0.41)], "copper", sides=12, turn=(0, 0, 90), bevel=0, smooth=50)
        for x in (-0.36, -0.03, 0.31):
            p.rod((x, 0.036, 0.034), 0.0715, 0.030, "iron", axis="x", sides=12, bevel=0.002)
        p.rod((-0.448, 0.036, 0.034), 0.022, 0.020, "brass", axis="x", sides=6, bevel=0.002)
        on = curved_plate(p, -0.420, 0.070, 0.210, 24, 100, (-0.052, -0.060), "enamel_blue", bite=0.050)
        for a in (32, 92):
            for k in range(6):
                q, n = on(-0.35 + k * 0.070, a)
                p.rivets([q], n, "steel", 0.0068, 5)
        # The eye they painted on her, to see where she was going.
        q, n = on(-0.175, 60)
        shipseye(p, q, n)
        p.tube([(-0.600, 0.045, -0.105), (-0.20, 0.052, -0.110), (0.05, 0.075, -0.118), (0.36, 0.070, -0.110), (0.44, 0.045, -0.100), (0.625, 0.045, -0.095)], 0.028, "steel", sides=10, bend=0.08)
        flange(p, (-0.585, 0.045, -0.105), 0.028)
        flange(p, (0.10, 0.075, -0.118), 0.028)
        helm(p, -0.612, 0.165)
        p.rod((-0.50, 0, 0), 0.016, 0.24, "steel", axis="x", sides=10)
        # Chimney cowl, and a drainpipe that somebody nests in.
        cowl(p, (0.440, 0.020, 0.060))
        cable(p, [(0.26, 0.055, 0.055), (0.34, 0.100, 0.070), (0.50, 0.110, -0.010), (0.585, 0.075, -0.030), (0.610, 0.0, -0.035)], ("enamel_red", "enamel_cream", "enamel_green"))
        xs = (-0.345, 0.225)
    for x in xs:
        lash(p, x)
    for s in (-1, 1):
        sling(p, s)
    return p


def rung(p, ends, wide):
    """A bit of ladder."""
    a, b = Vector(ends[0]), Vector(ends[1])
    for s in (-1, 1):
        p.tube([a + Vector((0, 0, s * wide / 2)), b + Vector((0, 0, s * wide / 2))], 0.009, "steel", sides=7, bend=0)
    for t in (0.12, 0.37, 0.62, 0.87):
        q = a.lerp(b, t)
        p.rod(q, 0.0065, wide, "steel", axis="z", sides=6, bevel=0)


def cable(p, points, cores):
    """Cut through, its colours showing."""
    rr = 0.0125
    p.tube(points, rr, "rubber", sides=8, bend=0.05, tint=(1.4, 1.4, 1.4))
    end, before = Vector(points[-1]), Vector(points[-2])
    d = (end - before).normalized()
    u = d.orthogonal().normalized()
    v = d.cross(u)
    for k, c in enumerate(cores):
        a = 2.1 * k
        o = u * math.cos(a) + v * math.sin(a)
        p.tube([end - d * 0.01 + o * 0.0055, end + d * 0.022 + o * 0.009, end + d * (0.034 + 0.006 * k) + o * 0.024], 0.0036, c, sides=5, bend=0.01)
        p.tube([end + d * (0.034 + 0.006 * k) + o * 0.024, end + d * (0.040 + 0.006 * k) + o * 0.033], 0.0018, "copper", sides=4, bend=0)


def birdhouse(p, at):
    """The stowaway: a nest where a pipe joins, two eggs, one of them speckled."""
    r = p.random
    x, y, z = at
    for k in range(16):
        a = r.uniform(0, 6.3)
        rr = r.uniform(0.026, 0.038)
        h = r.uniform(-0.006, 0.014)
        p.tube([(x + rr * math.cos(a + t), y + h + 0.004 * t, z + rr * math.sin(a + t)) for t in (0, 0.55, 1.1, 1.65)], 0.0028, "paper" if k % 3 else "wood_dark", sides=3, bend=0, tint=(0.75, 0.58, 0.34))
    p.rod((x, y - 0.004, z), 0.030, 0.010, "soil", sides=9, bevel=0)
    for dx, dz, c in ((-0.010, 0.004, (0.62, 0.80, 0.82)), (0.012, -0.002, (0.92, 0.88, 0.78))):
        p.ball((x + dx, y + 0.011, z + dz), 0.0125, "ceramic", squash=(0.85, 1.2, 0.85), turn=(30, dx * 2000, 0), detail=2, tint=c)


def shipseye(p, at, n):
    n = Vector(n).normalized()
    kept = p.origin
    x = Vector((1, 0, 0))
    y = n.cross(x).normalized() * -1
    y = y if y.y > 0 else -y
    m = Matrix((x, y, n)).transposed().to_4x4()
    m.translation = Vector(at) + n * 0.002
    p.origin = kept @ m
    white = [(math.cos(t) * 0.098, math.sin(t) * 0.046 * (1 - 0.35 * math.cos(t) ** 2)) for t in (k * math.pi / 9 for k in range(18))]
    p.slab(white, 0.005, "enamel_cream", at=(0, 0, 0), bevel=0.001)
    p.slab(arc((0.012, 0), 0.034, 0, 345, 15), 0.004, "enamel_green", at=(0, 0, 0.004), bevel=0.001)
    p.slab(arc((0.014, 0), 0.017, 0, 330, 11), 0.004, "rubber", at=(0, 0, 0.007), bevel=0.001)
    p.slab(arc((0.024, 0.012), 0.006, 0, 300, 5), 0.003, "white", at=(0, 0, 0.0095), bevel=0)
    # A tired lid.
    lid = [(math.cos(t) * 0.106, math.sin(t) * 0.055 * (1 - 0.30 * math.cos(t) ** 2)) for t in (k * math.pi / 10 for k in range(11))]
    p.slab(lid + [(-0.05, 0.020), (0.0, 0.014), (0.05, 0.020)], 0.007, "enamel_blue", at=(0, 0, 0.0055), bevel=0.0015, tint=(0.75, 0.75, 0.8))
    p.origin = kept


def cowl(p, at):
    """A ventilator, mouth open."""
    with p.at(at, (0, 0, -14)):
        p.lathe((0, 0, 0), [(0.0, -0.075), (0.030, -0.075), (0.030, 0.0)], "enamel_cream", sides=12, bevel=0, turn=(0, 0, 90))
        p.tube([(-0.004, 0, 0), (0.045, 0.0, 0.0), (0.080, 0.012, 0.020), (0.092, 0.030, 0.052)], lambda t: 0.031 + 0.017 * t * t, "enamel_cream", sides=12, bend=0.03)
        d = Vector((0.012, 0.018, 0.032)).normalized()
        kept = p.origin
        p.origin = kept @ Matrix.Translation((0.092, 0.030, 0.052)) @ Vector((0, 1, 0)).rotation_difference(d).to_matrix().to_4x4()
        p.lathe((0, 0, 0), [(0, 0.001), (0.043, 0.001), (0.046, 0.006), (0.052, 0.004), (0.052, -0.004), (0.047, -0.008)], "enamel_red", sides=12, bevel=0)
        p.origin = kept
        p.rod((-0.045, 0, 0), 0.033, 0.010, "brass", axis="x", sides=12, bevel=0.002)


def scrap_scuffed(i, skin):
    p = Part(f"Scrap {i} Scuffed", 520 + i)
    r = p.random
    # A bundle of wreck is hard to insult: new bright gouges, and one plate that has started to lift.
    top, front, back = (0, -0.8, -0.6), (0, 0, -1), (0, 0, 1)
    marks = ((-0.13, top, 0.12, 0.10, 0.17), (0.14, top, 0.09, 0.12, 0.15), (0.02, front, -0.09, 0.15, 0.24), (0.47, front, -0.10, 0.15, 0.10), (0.05, back, 0.01, -0.16, 0.24), (-0.45, back, 0.01, -0.16, 0.12)) if i == 0 else (
        (-0.22, top, 0.10, 0.12, 0.17), (-0.05, top, 0.12, 0.10, 0.14), (0.12, top, 0.08, 0.10, 0.12), (0.05, back, 0.04, -0.16, 0.24), (-0.10, back, -0.09, -0.16, 0.24), (0.36, back, 0.03, -0.16, 0.14))
    for x, way, y, z, long in marks:
        scrapes(p, skin, (x, y, z), way, long, r.choice((28, -30)), 5, 0.012, (0.95, 0.93, 0.88))
    # The end of a lashing has let go.
    x = 0.325 if i == 0 else 0.225
    rope(p, [(x, 0.155, 0.04), (x + 0.05, 0.185, 0.09), (x + 0.02, 0.120, 0.170), (x - 0.05, 0.0, 0.185), (x - 0.03, -0.145, 0.180), (x + 0.06, -0.150, 0.200)], 0.0085, (0.80, 0.68, 0.48), fray=True, step=0.0125)
    return p


def scrap_ruined(i, skin):
    p = Part(f"Scrap {i} Ruined", 540 + i)
    r = p.random
    # Rust has won: great scabs of it, holes through the plate, ends sprung out of the bundle.
    spots = ((-0.20, (0, -0.8, -0.6), 0.11, 0.10, 0.085), (0.02, (0, -0.8, -0.6), 0.11, 0.10, 0.10), (0.24, (0, -0.8, -0.6), 0.10, 0.11, 0.080), (0.12, (0, 0, -1), -0.08, 0.15, 0.09),
             (-0.18, (0, 0, -1), -0.08, 0.15, 0.08), (0.12, (0, 0, 1), 0.0, -0.16, 0.10), (-0.22, (0, 0, 1), 0.0, -0.16, 0.10), (0.42, (0, 0, -1), -0.05, 0.15, 0.06))
    for x, way, y, z, s in spots:
        stain(p, skin, (x, y, z), way, s, "rust", (1.25, 0.95, 0.75), squash=(1.5, 0.9), ragged=0.45, sides=15, rings=3, lift=0.0055)
        stain(p, skin, (x + r.uniform(-0.03, 0.03), y, z), way, s * 0.50, "rubber", (0.12, 0.10, 0.09), squash=(1.5, 0.8), ragged=0.5, sides=12, rings=2, lift=0.0085)
        for k in range(4):
            a = 2 * math.pi * k / 4 + r.uniform(0, 1)
            q = skin.lay(Vector((x + math.cos(a) * s * 0.7, y + math.sin(a) * s * 0.35, z)), way, 0.004)
            if q:
                leaf(p, q, Vector((math.cos(a), math.sin(a) * 0.5, 0)) - Vector(way).normalized() * 0.8, 0.045, 0.045, 0, (1.2, 0.9, 0.7), "rust", steps=2, up=(1, 0, 0))
    for a, b, c in (((0.10, 0.06, 0.12), (0.34, 0.16, 0.20), "wood"), ((-0.05, 0.10, -0.11), (-0.32, 0.19, -0.19), "wood"), ((0.16, 0.10, -0.06), (0.42, 0.215, -0.09), "wood_dark")):
        splintered(p, a, b, 0.060, 0.014, c, up=(0, 1, 0.3))
    p.tube([(0.02, 0.10, 0.12), (0.06, 0.20, 0.16), (0.12, 0.225, 0.14)], 0.0095, "copper", sides=7, bend=0.05)
    p.tube([(-0.10, 0.11, 0.09), (-0.13, 0.20, 0.13), (-0.08, 0.235, 0.17)], 0.0065, "rust", sides=6, bend=0.05)
    # A cut rope, both ends in the air.
    for s in (-1, 1):
        rope(p, [(0.02 + s * 0.02, 0.150, 0.02), (0.02 + s * 0.06, 0.205, 0.05), (0.02 + s * 0.13, 0.215, 0.09), (0.02 + s * 0.15, 0.17, 0.15)], 0.0085, (0.80, 0.68, 0.48), fray=True, step=0.0125)
    return p


# ==== Idol: somebody important, lying on their back =======================================================


def stretcher(p, i):
    r = p.random
    for s in (-1, 1):
        p.rod((0, -0.134, s * 0.168), 0.0145, 1.29, "wood", axis="x", sides=9, bevel=0.003, tint=(1.1, 1.05, 1.0))
        for e in (-1, 1):
            grip(p, (e * 0.475, -0.134, s * 0.168), (e * 0.625, -0.134, s * 0.168), 0.0185)
            p.lathe((e * 0.640, -0.134, s * 0.168), [(0, -0.008), (0.018, -0.008), (0.021, 0.0), (0.018, 0.010), (0, 0.012)], "brass", sides=9, turn=(0, 0, -90 * e), bevel=0)
    for x in (-0.42, 0.0, 0.42):
        p.box((x, -0.152, 0), (0.050, 0.020, 0.335), "wood_dark", bevel=0.004, grain=2, tint=(1.4, 1.3, 1.2))
        for s in (-1, 1):
            p.box((x, -0.137, s * 0.168), (0.034, 0.036, 0.040), "leather", bevel=0.006)
    # Canvas, sagging under the weight.
    b = bmesh.new()
    rows = []
    for a in range(13):
        x = -0.455 + 0.91 * a / 12
        line = []
        for k in range(7):
            z = -0.160 + 0.32 * k / 6
            y = -0.122 - 0.018 * math.cos(z / 0.16 * math.pi / 2) * (0.6 + 0.4 * math.sin(a * 0.9))
            line.append((x, y, z))
        rows.append(line)
    top = [[b.verts.new(q) for q in line] for line in rows]
    for low, high in zip(top, top[1:]):
        for k in range(6):
            b.faces.new((low[k], low[k + 1], high[k + 1], high[k]))
    b.normal_update()
    for f in b.faces:
        if f.normal.y < 0:
            f.normal_flip()
    p.add(b, "canvas", bevel=0, smooth=60, tint=(1.0, 0.98, 0.92) if i == 0 else (0.75, 0.85, 0.80))


def strap(p, x, wide=0.030, buckle=(0.62, 0.78), tint=(1, 1, 1)):
    """Leather over the top, buckled, never quite straight."""
    line = [q for q in belt_line(p, x, 0.004) if q.y > -0.135]
    line.sort(key=lambda q: math.atan2(q.z, q.y + 0.13))
    line = [Vector((x, -0.136, line[0].z - 0.004))] + line + [Vector((x, -0.136, line[-1].z + 0.004))]
    ribbon(p, line, wide, 0.005, "leather", side=(1, 0, 0), bend=0.015, step=0.022, tint=tint)
    up = Vector((0, buckle[0], buckle[1])).normalized()
    best = max(line, key=lambda q: q.dot(up))
    m = Matrix.Translation(best + up * 0.005) @ Vector((0, 0, 1)).rotation_difference(up).to_matrix().to_4x4()
    kept = p.origin
    p.origin = kept @ m
    p.tube([(-0.020, -0.013, 0), (0.020, -0.013, 0), (0.020, 0.013, 0), (-0.020, 0.013, 0)], 0.0032, "brass", sides=5, bend=0.006, closed=True)
    p.box((0, 0, 0.002), (0.004, 0.026, 0.003), "brass", bevel=0)
    p.origin = kept


HEAD_X = -0.285
TILT = 30  # their head has rolled towards you


def headed(v):
    """A point or direction on the face, turned with the head."""
    return kit.turned((TILT, 0, 0)).to_3x3() @ Vector(v)


def noble(i):
    """The figure as a distance: everything about them but the nose, which is its own Part."""
    hx = HEAD_X

    def field(P):
        Q = P.copy()
        Q[:, 2] = np.abs(Q[:, 2])
        d = ell(P, (0.055, -0.015, 0), (0.215, 0.128 if i == 0 else 0.112, 0.142))
        # The robe, with pleats, down to the plinth.
        a = np.arctan2(P[:, 1] + 0.02, P[:, 2])
        pleat = 0.0065 * np.cos(a * (11 if i == 0 else 8)) * np.clip((P[:, 0] - 0.08) / 0.15, 0, 1)
        robe = cap(P, (0.10, -0.028, 0), (0.440, -0.030, 0), 0.100, 0.112) + pleat
        d = smin(d, smax(robe, P[:, 0] - 0.448, 0.008), 0.04)
        # Shoulders, collar.
        d = smin(d, cap(Q, (-0.105, -0.030, 0.0), (-0.090, -0.030, 0.095), 0.058, 0.048), 0.04)
        d = smin(d, ring(P, (-0.165, -0.020, 0), 0.080, 0.020, (0, 0, 90)), 0.012)
        body, P = P, _turned(P, (0, 0, 0), (TILT, 0, 0))
        Q = P.copy()
        Q[:, 2] = np.abs(Q[:, 2])
        # Head: big, soft, hanging back a little.
        d = smin(d, ell(P, (hx, 0.000, 0), (0.118, 0.112, 0.112)), 0.02)
        d = smin(d, ell(Q, (hx + 0.050, 0.030, 0.055), (0.055, 0.060, 0.052)), 0.03)  # jowls
        d = smin(d, ell(P, (hx + 0.085, 0.052, 0), (0.030, 0.032, 0.036)), 0.02)  # chin
        ear = smax(ell(Q, (hx + 0.005, -0.005, 0.116), (0.036, 0.026, 0.012)), -ell(Q, (hx + 0.005, 0.004, 0.128), (0.022, 0.016, 0.010)), 0.003)
        d = smin(d, ear, 0.008)
        # Eyes: sockets, balls, heavy lower lids; they look straight up.
        d = smax(d, -ell(Q, (hx - 0.012, 0.112, 0.045), (0.028, 0.020, 0.030)), 0.014)
        d = smin(d, ell(Q, (hx - 0.012, 0.084, 0.043), (0.0215, 0.0215, 0.0235)), 0.003)
        d = smin(d, chain(Q, [(hx + 0.008, 0.098, 0.020), (hx + 0.016, 0.108, 0.044), (hx + 0.006, 0.090, 0.070)], [0.005, 0.008, 0.005], 0.004), 0.005)
        # Brows, up in the middle: this was not in the plan.
        d = smin(d, chain(Q, [(hx - 0.058, 0.106, 0.012), (hx - 0.044, 0.111, 0.045), (hx - 0.020, 0.086, 0.080)], [0.0095, 0.0125, 0.006], 0.006), 0.006)
        d = smin(d, cap(P, (hx - 0.040, 0.100, 0), (hx + 0.010, 0.112, 0), 0.010, 0.014), 0.014)  # bridge of the nose
        if i == 0:
            for q in (0, 1):
                d = smin(d, chain(Q, [(hx + 0.030, 0.118, 0.006), (hx + 0.038, 0.115, 0.040), (hx + 0.066, 0.085, 0.076), (hx + 0.100, 0.066, 0.092 + 0.006 * q), (hx + 0.092, 0.066, 0.108)], [0.012, 0.015, 0.013, 0.009, 0.005], 0.005), 0.004)
            d = smax(d, -cap(Q, (hx + 0.064, 0.094, 0.0), (hx + 0.070, 0.088, 0.020), 0.0055, 0.004), 0.004)
            # A hat of three storeys.
            hat = disc(P, (hx - 0.108, -0.004, 0), 0.118, 0.018, 0.008, (0, 0, 90))
            hat = smin(hat, disc(P, (hx - 0.165, -0.004, 0), 0.095, 0.050, 0.012, (0, 0, 90)) + 0.003 * np.cos(np.arctan2(P[:, 1], P[:, 2]) * 14), 0.008)
            hat = smin(hat, disc(P, (hx - 0.225, -0.004, 0), 0.103, 0.012, 0.006, (0, 0, 90)), 0.006)
            hat = smin(hat, ell(P, (hx - 0.240, -0.004, 0), (0.050, 0.070, 0.070)), 0.008)
            hat = smin(hat, ell(P, (hx - 0.300, -0.004, 0), (0.024, 0.022, 0.022)), 0.008)
            d = np.minimum(d, hat)
        else:
            # Small mouth, pushed to one side. Hair like a loaf, in coils.
            d = smax(d, -cap(P, (hx + 0.050, 0.108, -0.012), (hx + 0.052, 0.104, 0.024), 0.0050, 0.004), 0.004)
            d = smin(d, cap(P, (hx + 0.060, 0.098, -0.008), (hx + 0.061, 0.096, 0.020), 0.0085, 0.007), 0.005)
            for k, (x, rr, tt) in enumerate(((-0.075, 0.100, 0.030), (-0.122, 0.104, 0.031), (-0.170, 0.095, 0.030), (-0.214, 0.078, 0.028), (-0.252, 0.056, 0.024))):
                lean = 0.012 * k
                h = ring(P, (hx + x, -0.012 + lean * 0.5, 0), rr - tt, tt, (0, 6, 90)) + 0.0025 * np.cos(np.arctan2(P[:, 1], P[:, 2]) * 16 + P[:, 0] * 90)
                d = np.minimum(d, smin(h, ell(P, (hx + x, -0.012, 0), (0.030, rr - tt, rr - tt)), 0.01))
            d = np.minimum(d, ell(P, (hx - 0.285, 0.0, 0), (0.028, 0.030, 0.030)))
        P = body
        Q = P.copy()
        Q[:, 2] = np.abs(Q[:, 2])
        # Arms: folded, as they will have been told to.
        rest = 0.0 if i == 0 else -0.011
        d = smin(d, chain(Q, [(-0.095, -0.010, 0.106), (0.036, -0.022, 0.126), (0.060, 0.062 + rest, 0.108), (0.071, 0.101 + rest, 0.064)], [0.042, 0.037, 0.035, 0.030], 0.02), 0.007)
        # Two feet, toes up.
        d = smin(d, chain(Q, [(0.430, -0.045, 0.052), (0.440, 0.045, 0.054), (0.436, 0.088, 0.056)], [0.036, 0.032, 0.026], 0.01), 0.008)
        # The plinth came too, with a lump of where it stood.
        d = np.minimum(d, block(P, (0.505, -0.010, 0), (0.030, 0.128, 0.132), 0.008))
        d = np.minimum(d, block(P, (0.555, -0.010, 0), (0.024, 0.142, 0.146), 0.008))
        rough = ell(P, (0.590, -0.012, 0.0), (0.042, 0.122, 0.126)) + 0.006 * np.sin(P[:, 1] * 70 + 1) * np.sin(P[:, 2] * 64) + 0.004 * np.sin(P[:, 1] * 140 + P[:, 2] * 111)
        return np.minimum(d, rough)

    return field


def porcelain(P):
    """Idol 0 is gilt but for the face, which was done by somebody better."""
    x, y, z = _turned(P, (0, 0, 0), (TILT, 0, 0)).T
    return (x > HEAD_X - 0.088) & (x < HEAD_X + 0.112) & (y > 0.010 + 0.25 * np.abs(x - HEAD_X)) & (np.abs(z) < 0.102)


def noble_paint(i):
    hx = HEAD_X

    def paint(P):
        body, P = P, _turned(P, (0, 0, 0), (TILT, 0, 0))
        Q = np.abs(P[:, 2])
        lump = P[:, 0] > 0.583
        eye = np.linalg.norm(np.stack([P[:, 0] - hx + 0.012, P[:, 1] - 0.112, Q - 0.043], 1), axis=1) < 0.0135
        if i == 0:
            tash = np.minimum(chain(np.stack([P[:, 0], P[:, 1], Q], 1), [(hx + 0.030, 0.118, 0.006), (hx + 0.038, 0.115, 0.040), (hx + 0.066, 0.085, 0.076), (hx + 0.100, 0.066, 0.092), (hx + 0.092, 0.066, 0.108)], [0.012, 0.015, 0.013, 0.009, 0.005], 0.005), 1) < 0.0035
            brow = chain(np.stack([P[:, 0], P[:, 1], Q], 1), [(hx - 0.058, 0.106, 0.012), (hx - 0.044, 0.111, 0.045), (hx - 0.020, 0.086, 0.080)], [0.0095, 0.0125, 0.006], 0.006) < 0.003
            skin_ = porcelain(body)
            rouge = np.linalg.norm(np.stack([P[:, 0] - hx - 0.030, P[:, 1] - 0.070, Q - 0.086], 1), axis=1) < 0.026
            return coat(P, (1, 1, 1), (lump, (0.42, 0.32, 0.24)), (skin_, (0.98, 0.86, 0.72)), (skin_ & rouge, (0.86, 0.42, 0.34)), (skin_ & tash, (0.10, 0.07, 0.06)), (skin_ & brow, (0.10, 0.07, 0.06)))
        cheek = np.linalg.norm(np.stack([P[:, 0] - hx - 0.045, P[:, 1] - 0.080, Q - 0.066], 1), axis=1) < 0.024
        lips = (((P[:, 0] - hx - 0.055) / 0.0135) ** 2 + ((P[:, 2] - 0.006) / 0.027) ** 2 < 1) & (P[:, 1] > 0.05)
        robe = (P[:, 0] > -0.17) & (P[:, 0] < 0.45)
        hair = P[:, 0] < hx - 0.062
        return coat(P, (1.7, 1.62, 1.5), (robe, (0.85, 1.25, 1.35)), (hair, (1.25, 0.80, 0.55)), (lump, (0.60, 0.48, 0.36)), (cheek, (2.0, 1.05, 0.90)), (lips, (1.6, 0.50, 0.42)))

    return paint


def idol(i):
    p = Part(f"Idol {i}", 600 + i)
    stretcher(p, i)
    made = sculpt(p, noble(i), (-0.66, -0.17, -0.18), (0.65, 0.175, 0.18), "gilt" if i == 0 else "stone", 2700, 0.0080, noble_paint(i), rub=0.50 if i == 0 else 0.12, smooth=45)
    if i == 0:
        resurface(p, made, porcelain, "ceramic")
    hands(p, i)
    # Eyes: enamel, set in by a jeweller, and worried.
    with p.at((0, 0, 0), (TILT, 0, 0)):
        for z in (-1, 1):
            e = Vector((HEAD_X - 0.012, 0.0945, z * 0.043))
            p.ball(e, 0.0235, "ceramic", detail=2)
            look = Vector((-0.10, 0.96, 0.16 - z * 0.06)).normalized()
            p.lathe(e + look * 0.0215, [(0, 0.0036), (0.0060, 0.0030), (0.0125, 0.0)], "enamel_blue" if i == 0 else "enamel_green", sides=10, bevel=0, turn=(math.degrees(math.atan2(look.z, look.y)), 0, math.degrees(-look.x)))
            p.ball(e + look * 0.0235, 0.0062, "rubber", detail=1, tint=(0.3, 0.3, 0.3))
            # The upper lid, doing its best.
            p.lathe(e, [(0.0262, -0.001), (0.0262, 0.004), (0.0215, 0.0155), (0.0150, 0.0215)], "ceramic" if i == 0 else "stone", sides=12, turn=(0, 0, 110), bevel=0, smooth=80, tint=(0.80, 0.62, 0.50) if i == 0 else (1.5, 1.4, 1.3))
    # Holding-down bolts, still holding.
    for y, z in ((0.075, 0.085), (0.075, -0.085), (-0.085, 0.09), (-0.085, -0.09)):
        p.tube([(0.600, y, z), (0.632, y * 1.02, z), (0.642, y * 1.10, z * 1.08)], 0.0065, "rust", sides=6, bend=0.01)
    strap(p, -0.020, tint=(1, 1, 1))
    if i == 0:
        strap(p, 0.255)
        # A pillow. It doesn't help, but somebody thought of it.
        cushion(p, (HEAD_X - 0.035, -0.098, 0), (0.135, 0.042, 0.158), "velvet", (1.1, 1.0, 1.0))
        flower(p, (0.050, 0.140, 0.004), (-0.26, 0.030, 0.10))
    else:
        blanket(p, 0.150, 0.420)
        spectacles(p)
        percher(p, (0.500, 0.121, 0.050), (0, 200, 0))
        cushion(p, (HEAD_X - 0.035, -0.100, 0), (0.130, 0.040, 0.155), "wool", (1.3, 1.3, 1.2))
    return p


def hands(p, i):
    """One over the other, fingers a little too fat to lace."""
    top = 0.118 if i == 0 else 0.107

    def field(P):
        d = None
        for s, lift in ((-1, 0.0), (1, 0.014)):
            e = ell(P, (0.071, top - 0.004 + lift * 0.6, s * 0.042), (0.034, 0.017, 0.030), (s * -14, 0, 0))
            for k in range(4):
                x = 0.046 + k * 0.0165
                reach = (0.026, 0.034, 0.035, 0.028)[k]
                e = smin(e, chain(P, [(x, top + 0.004 + lift, s * 0.026), (x + 0.001, top + 0.010 + lift, s * 0.004), (x + 0.001, top + 0.002 + lift, s * (0.004 - reach))], [0.0088, 0.0086, 0.0076], 0.003), 0.0025)
            e = smin(e, chain(P, [(0.044, top + 0.002 + lift, s * 0.052), (0.028, top + 0.006 + lift, s * 0.036), (0.026, top + 0.005 + lift, s * 0.020)], [0.010, 0.0090, 0.0076], 0.003), 0.004)
            d = e if d is None else np.minimum(d, e)
        return d

    # Turned-back cuffs, so that you can see where the sleeves stop.
    for z in (-1, 1):
        way = Vector((0.011, 0.039, z * -0.044)).normalized()
        kept = p.origin
        p.origin = kept @ Matrix.Translation((0.0705, top - 0.0185, z * 0.066)) @ Vector((0, 1, 0)).rotation_difference(way).to_matrix().to_4x4()
        p.lathe((0, 0, 0), [(0.028, -0.013), (0.0365, -0.012), (0.0385, -0.005), (0.0375, 0.008), (0.0345, 0.012), (0.026, 0.012)], "enamel_red" if i == 0 else "enamel_cream", sides=14, bevel=0, smooth=50)
        p.origin = kept
    sculpt(p, field, (0.0, top - 0.035, -0.09), (0.125, top + 0.045, 0.09), "gilt" if i == 0 else "stone", 600, 0.0046, rub=0.25, smooth=60, tint=(1, 1, 1) if i == 0 else (1.7, 1.62, 1.5))


def nose(i):
    """On its own, so that it can come off."""
    p = Part(f"Idol {i} Whole", 610 + i)
    hx = HEAD_X

    def field(P):
        d = ell(P, (hx + 0.014, 0.130, 0), (0.027, 0.034, 0.027) if i == 0 else (0.032, 0.036, 0.019))
        d = smin(d, ell(np.stack([P[:, 0], P[:, 1], np.abs(P[:, 2])], 1), (hx + 0.020, 0.117, 0.020), (0.014, 0.014, 0.011)), 0.008)
        return smin(d, cap(P, (hx - 0.035, 0.100, 0), (hx + 0.005, 0.116, 0), 0.010, 0.016), 0.014)

    kept, p.origin = p.origin, kit.turned((TILT, 0, 0))
    sculpt(p, field, (hx - 0.05, 0.08, -0.035), (hx + 0.055, 0.172, 0.035), "ceramic" if i == 0 else "stone", 260, 0.0045, rub=0.0 if i == 0 else 0.4, tint=(0.88, 0.46, 0.38) if i == 0 else (1.7, 1.62, 1.5))
    if i == 1:
        # It has been off before.
        for z, t in ((0, 35), (0, -35)):
            p.box((hx + 0.004, 0.1605, z), (0.050, 0.004, 0.013), "white", turn=(0, t, -14), bevel=0.001, tint=(0.95, 0.88, 0.78))
    p.origin = kept
    return p


def cushion(p, at, half, surface, tint):
    def field(P):
        q = P - np.array(at)
        u, v = q[:, 0] / half[0], q[:, 2] / half[2]
        t = half[1] * np.sqrt(np.clip((1 - np.abs(u) ** 3) * (1 - np.abs(v) ** 3), 0, 1)) + 0.004
        side = np.maximum(np.abs(q[:, 0]) - half[0], np.abs(q[:, 2]) - half[2])
        return smax((np.abs(q[:, 1]) - t) * 0.6, side, 0.004)

    a, h = Vector(at), Vector(half) + Vector((0.01, 0.01, 0.01))
    sculpt(p, field, a - h, a + h, surface, 260, 0.010, tint=tint)
    for sx in (-1, 1):
        for sz in (-1, 1):
            q = a + Vector((sx * half[0], 0, sz * (half[2] - 0.004)))
            p.lathe(q, [(0, 0.006), (0.006, 0.003), (0.004, -0.003), (0.008, -0.020), (0, -0.019)], "gilt", sides=6, bevel=0)


def flower(p, at, to):
    """Picked this morning."""
    a, d = Vector(at), Vector(to)
    end = a + d * 0.42
    p.tube([a - d * 0.30, a, end], 0.0030, "leaf", sides=5, bend=0.02)
    leaf(p, a - d * 0.12, (0.4, 0.4, 0.9), 0.045, 0.020, 0.3)
    for k in range(9):
        t = 2 * math.pi * k / 9
        leaf(p, end, Vector((math.cos(t) * 0.9, 0.30, math.sin(t))), 0.030, 0.015, 0.1, (0.98, 0.96, 0.90), "white", steps=2)
    p.ball(end + Vector((0, 0.003, 0)), 0.0085, "white", detail=1, squash=(1, 0.7, 1), tint=(0.95, 0.68, 0.16))


def blanket(p, x0, x1):
    """Tucked in as far as the hands. Patchwork; whoever made it ran out of blue."""
    r = p.random
    skin = Skin(p)
    nx, nz = 7, 12
    grid = []
    for a in range(nx + 1):
        line = []
        for k in range(nz + 1):
            t = -1 + 2 * k / nz
            x = x0 + (x1 - x0) * a / nx + 0.006 * math.sin(k * 1.3)
            ang = t * 1.75
            way = Vector((0, -math.cos(ang), -math.sin(ang)))
            h = skin.hit(Vector((x, -0.02, 0)) , way)
            q = (h[0] - way * (0.007 + 0.004 * math.sin(a * 2.1 + k * 1.7) ** 2)) if h else Vector((x, -0.12, 0.15 * t))
            q.y = max(q.y, -0.122)
            q.z = max(-0.160, min(0.160, q.z))
            line.append(q)
        grid.append(line)
    tones = [("cotton", (0.30, 0.42, 0.55)), ("cotton", (0.93, 0.86, 0.70)), ("cotton", (0.62, 0.20, 0.14)), ("wool", (1.2, 1.2, 1.1)), ("cotton", (0.55, 0.60, 0.42))]
    for a in range(nx):
        for k in range(nz):
            b = bmesh.new()
            q = [b.verts.new(v) for v in (grid[a][k], grid[a][k + 1], grid[a + 1][k + 1], grid[a + 1][k])]
            b.faces.new(q)
            b.normal_update()
            c = (grid[a][k] + grid[a + 1][k + 1]) / 2
            if b.faces[:][0].normal.dot(Vector((0, c.y + 0.03, c.z))) < 0:
                b.faces[:][0].normal_flip()
            surface, tint = tones[(a // 1 * 3 + (k // 2) * 2 + (a * k) % 2) % 5]
            p.add(b, surface, bevel=0, tint=tint)
    hem = [q + Vector((0, 0.002, 0)) for q in grid[0]]
    p.tube(hem, 0.0085, "cotton", sides=6, bend=0, tint=(0.93, 0.86, 0.70))
    p.tube([q + Vector((0, 0.001, 0)) for q in grid[-1]], 0.0055, "cotton", sides=5, bend=0, tint=(0.93, 0.86, 0.70))


def spectacles(p):
    """Real ones. Two sizes too small."""
    y = 0.1235
    kept, p.origin = p.origin, p.origin @ kit.turned((TILT, 0, 0))
    for s in (-1, 1):
        with p.at((HEAD_X - 0.010, y, s * 0.041), (s * -8, 0, 0)):
            p.tube([(0.0285 * math.cos(t), 0, 0.0285 * math.sin(t)) for t in (k * math.pi / 7 for k in range(14))], 0.0026, "brass", sides=5, bend=0, closed=True)
        p.tube([(HEAD_X - 0.012, y - 0.004, s * 0.069), (HEAD_X - 0.010, 0.085, s * 0.104), (HEAD_X + 0.000, 0.020, s * 0.122)], 0.0022, "brass", sides=4, bend=0.03)
    p.tube([(HEAD_X - 0.014, y, -0.013), (HEAD_X - 0.018, y + 0.006, 0), (HEAD_X - 0.014, y, 0.013)], 0.0026, "brass", sides=5, bend=0.006)
    p.origin = kept


def percher(p, at, turn):
    """A small round bird that has decided this is a cliff."""
    def field(P):
        d = ell(P, (0, 0.022, 0), (0.020, 0.0195, 0.024))
        d = smin(d, ell(P, (0, 0.036, 0.012), (0.0145, 0.013, 0.0145)), 0.010)
        d = smin(d, cap(P, (0, 0.024, -0.018), (0, 0.030, -0.042), 0.009, 0.004), 0.010)
        d = smin(d, cap(P, (0, 0.036, 0.024), (0, 0.034, 0.033), 0.0045, 0.0008), 0.002)
        return smax(d, -P[:, 1] + 0.003, 0.002)

    def paint(P):
        return coat(P, (0.30, 0.36, 0.44), ((P[:, 1] < 0.028) & (P[:, 2] > 0.0), (0.92, 0.84, 0.70)), (P[:, 2] > 0.0265, (0.90, 0.70, 0.22)))

    with p.at(at, turn, 1.1):
        sculpt(p, field, (-0.03, -0.002, -0.05), (0.03, 0.055, 0.04), "white", 260, 0.0035, paint)
        for s in (-1, 1):
            p.ball((s * 0.0115, 0.039, 0.019), 0.0026, "rubber", detail=1, tint=(0.3, 0.3, 0.3))


def idol_scuffed(i, skin):
    p = Part(f"Idol {i} Scuffed", 620 + i)
    r = p.random
    hx = HEAD_X
    under = ("stone", (1.6, 1.5, 1.35)) if i == 0 else ("ceramic", (0.80, 0.77, 0.72))
    down = (0, -1, 0)
    # Knocks through to what they're really made of.
    for x, y, z, way, s in ((0.150, 0.1, 0.060, (0, -0.9, -0.45), 0.027), (-0.105, 0.1, 0.058, (0, -0.85, -0.5), 0.032), (hx - 0.150, 0.12, 0.030, (0, -1, -0.2), 0.030), (hx + 0.070, 0.12, -0.050, (0, -0.9, 0.4), 0.017),
                            (0.505, 0.12, 0.040, down, 0.020), (0.200, 0.0, 0.14, (0, -0.2, -1), 0.028), (0.110, 0.0, -0.14, (0, -0.2, 1), 0.034), (-0.09, 0.0, -0.14, (0, -0.3, 1), 0.030), (0.30, 0.0, -0.14, (0, -0.2, 1), 0.026)):
        if x < -0.17:
            (x, y, z), way = headed((x, y, z)), headed(way)
        stain(p, skin, (x, y, z), way, s * 1.28, "rubber", (0.5, 0.42, 0.36), ragged=0.22, sides=14, rings=3, lift=0.003)
        stain(p, skin, (x, y, z), way, s, *under, ragged=0.26, sides=14, rings=3, lift=0.005)
    scrapes(p, skin, (-0.09, 0.1, 0.03), down, 0.14, 55, 4, 0.009)
    scrapes(p, skin, (0.32, 0.1, -0.02), down, 0.16, -40, 4, 0.010)
    # A plaster on the brow, by someone who meant well.
    kept, p.origin = p.origin, kit.turned((TILT, 0, 0))
    for t in (40, -40):
        p.box((hx - 0.058, 0.1175, 0.058), (0.056, 0.004, 0.017), "white", turn=(24, t, 10), bevel=0.001, tint=(0.96, 0.80, 0.66))
    p.origin = kept
    return p


def idol_ruined(i, skin):
    p = Part(f"Idol {i} Ruined", 640 + i)
    r = p.random
    hx = HEAD_X
    down = Vector((0, -1, 0))
    pale = (0.95, 0.90, 0.80) if i == 0 else (0.98, 0.97, 0.95)
    # Straight through the face, crown to chin, by way of one eye.
    line = [(hx - 0.200, 0.2, 0.060), (hx - 0.145, 0.2, 0.030), (hx - 0.105, 0.2, 0.056), (hx - 0.060, 0.2, 0.022), (hx - 0.030, 0.2, 0.048), (hx + 0.010, 0.2, 0.012), (hx + 0.045, 0.2, 0.034), (hx + 0.075, 0.2, -0.008), (hx + 0.115, 0.2, 0.016), (hx + 0.150, 0.2, -0.02)]
    line, face = [headed(q) for q in line], headed(down)
    streak(p, skin, line, face, lambda t: 0.034 * (0.55 + 0.6 * math.sin(math.pi * t)), "white", pale, lift=0.003, step=0.008, ragged=0.3)
    streak(p, skin, line, face, lambda t: 0.020 * (0.35 + 0.9 * math.sin(math.pi * t)), "rubber", (0.08, 0.07, 0.07), lift=0.006, step=0.008, ragged=0.25)
    for a, b in (((hx - 0.060, 0.2, 0.022), (hx - 0.085, 0.2, -0.085)), ((hx + 0.010, 0.2, 0.012), (hx + 0.030, 0.2, -0.090)), ((hx - 0.030, 0.2, 0.048), (hx - 0.010, 0.2, 0.105)), ((hx + 0.045, 0.2, 0.034), (hx + 0.070, 0.2, 0.09))):
        crack(p, skin, zigzag(r, headed(a), headed(b), 6, 0.010), face, 0.011, pale=pale, dark="rubber")
    # Where the nose was; and where it is.
    stain(p, skin, headed((hx + 0.008, 0.2, 0)), face, 0.027, "stone", (1.3, 1.25, 1.15) if i == 0 else (1.5, 1.45, 1.4), ragged=0.3, sides=9, rings=2, lift=0.006, dome=0.003)

    def lost(P):
        d = ell(P, (0, 0, 0), (0.024, 0.030, 0.024) if i == 0 else (0.030, 0.034, 0.018))
        return smax(d, -(P[:, 1] + 0.012) + 0.003 * np.sin(P[:, 0] * 300), 0.002)

    q = skin.lay((-0.120, 0.2, 0.075), down, 0.012) or Vector((-0.12, 0.05, 0.07))
    with p.at(q, (70, 40, 20)):
        sculpt(p, lost, (-0.035, -0.02, -0.03), (0.035, 0.04, 0.03), "ceramic" if i == 0 else "stone", 200, 0.0045, tint=(0.88, 0.46, 0.38) if i == 0 else (1.7, 1.62, 1.5))
    # The body has gone too, in two places.
    for x in (0.155, -0.100):
        for w, a, b in ((down, (x, 0.2, -0.10), (x + 0.03, 0.2, 0.10)), ((0, 0, -1), (x + 0.03, 0.09, 0.2), (x + 0.01, -0.10, 0.2)), ((0, 0, 1), (x, 0.09, -0.2), (x - 0.02, -0.10, -0.2))):
            crack(p, skin, zigzag(r, a, b, 7, 0.016), w, 0.020, pale=pale)
    for _ in range(12):
        x, z = r.uniform(hx - 0.1, 0.35), r.choice((-1, 1)) * r.uniform(0.135, 0.158)
        p.ball((x, -0.112, z), r.uniform(0.007, 0.018), "stone", squash=(1, 0.7, 0.8), detail=1, smooth=15, tint=(1.25, 1.2, 1.1), turn=(r.uniform(0, 90), r.uniform(0, 90), 0))
    return p


# ==== Prizes: what all this hauling is for ==============================================================
# Each is on the wall for the rest of the evening, so each keeps one thing back.

PRIZE_TINTS = {"night": (0.10, 0.13, 0.30), "sea": (0.10, 0.34, 0.46), "land": (0.30, 0.46, 0.20), "sand": (0.86, 0.72, 0.44), "snow": (0.96, 0.96, 0.98)}


def house(p, at, turn=(0, 0, 0), s=1.0):
    """The size of a thumbnail, and somebody is up late."""
    with p.at(at, turn, s):
        p.box((0, 0.010, 0), (0.026, 0.020, 0.018), "enamel_cream", bevel=0.0008)
        p.slab([(-0.016, 0.019), (0.016, 0.019), (0.0, 0.036)], 0.022, "enamel_red", at=(0, 0, -0.011), bevel=0.0008)
        p.box((0.007, 0.034, -0.002), (0.005, 0.016, 0.005), "enamel_cream", bevel=0)
        for x in (-0.0065, 0.0070):
            p.box((x, 0.012, 0.0093), (0.0055, 0.0065, 0.001), "glow", bevel=0, tint=(0.55, 0.34, 0.12))
        p.box((0.0, 0.006, 0.0093), (0.0050, 0.012, 0.001), "wood_dark", bevel=0)


def person(p, at, turn, coat_, s=1.0, sit=False):
    """A centimetre high and unmistakably pleased."""
    with p.at(at, turn, s):
        if sit:
            for k in (-1, 1):
                p.tube([(k * 0.0022, 0.002, 0), (k * 0.0024, 0.002, 0.006), (k * 0.0024, -0.005, 0.0065)], 0.0014, "wool", sides=4, bend=0.002)
            p.rod((0, 0.0055, 0), 0.0036, 0.009, "cotton", sides=6, top=0.0022, bevel=0, tint=coat_)
            y = 0.0125
        else:
            p.rod((0, 0.006, 0), 0.0040, 0.012, "cotton", sides=6, top=0.0022, bevel=0, tint=coat_)
            y = 0.0150
        p.ball((0, y, 0), 0.0032, "white", detail=1, tint=(0.80, 0.55, 0.40))
        p.rod((0, y + 0.0026, 0), 0.0038, 0.0012, "wood_dark", sides=6, bevel=0)
        p.rod((0, y + 0.0040, 0), 0.0024, 0.0028, "wood_dark", sides=6, bevel=0)


def marble():
    """0: a world somebody was keeping, on a dish, with its own moon."""
    p = Part("Prize 0", 700)
    c, R = Vector((0, 0.018, 0)), 0.104

    def hull(P):
        d = np.abs(np.linalg.norm(P - np.array(c), axis=1) - R + 0.005) - 0.005
        off = np.hypot(P[:, 0], P[:, 1] - c.y)
        return smax(d, -np.maximum(off - 0.066, -P[:, 2]), 0.002)

    def swirl(P):
        q = P - np.array(c)
        a = np.arctan2(q[:, 0], q[:, 2])
        v = np.sin(a * 3 + q[:, 1] * 38 + 0.5 * np.sin(a * 2 + q[:, 1] * 30)) + 0.25 * np.sin(a * 5)
        T = PRIZE_TINTS
        inner = np.linalg.norm(q, axis=1) < R - 0.004
        return coat(P, T["sea"], (v > 0.35, (0.05, 0.16, 0.40)), (v > 0.88, (0.90, 0.84, 0.70)), (v < -0.80, (0.55, 0.16, 0.12)), (np.abs(q[:, 1]) > 0.098, (0.90, 0.84, 0.70)), (inner, (0.05, 0.07, 0.17)))

    sculpt(p, hull, c - Vector((0.112,) * 3), c + Vector((0.112,) * 3), "ceramic", 1000, 0.006, swirl, smooth=50)
    z = math.sqrt(R * R - 0.066 ** 2)
    p.lathe((0, c.y, z), [(0.060, -0.008), (0.062, 0.006), (0.070, 0.011), (0.076, 0.004), (0.074, -0.006)], "brass", sides=20, turn=(90, 0, 0), bevel=0, smooth=50)
    p.slab(arc((0, c.y), 0.071, 0, 345, 23), 0.002, "glow", at=(0, 0, -0.060), bevel=0, tint=(0.006, 0.012, 0.040))
    p.slab([(x, y) for x, y in arc((0, c.y), 0.070, 180, 360, 14)], 0.002, "glow", at=(0, 0, -0.0585), bevel=0, tint=(0.030, 0.022, 0.040))
    # Inside: a hill, a house, a tree, a pond with somebody fishing in it.
    y0 = c.y - 0.030

    def hill(P):
        d = np.linalg.norm(P - np.array(c), axis=1) - (R - 0.008)
        top = P[:, 1] - (y0 - 0.008 + 0.034 * np.exp(-((P[:, 0] + 0.020) ** 2 + (P[:, 2] + 0.018) ** 2) / 0.0011) + 0.018 * np.exp(-((P[:, 0] - 0.045) ** 2 + (P[:, 2] + 0.045) ** 2) / 0.0016))
        return smax(d, top * 0.7, 0.002)

    def turf(P):
        path = np.abs(P[:, 0] + 0.020 - 0.020 * np.sin((P[:, 2] + 0.01) * 38)) < 0.0055
        return coat(P, (1.1, 1.2, 0.8), (path & (P[:, 2] > -0.012), (2.2, 1.7, 1.1)))

    sculpt(p, hill, c - Vector((0.1,) * 3), c + Vector((0.1, 0.03, 0.1)), "leaf", 460, 0.0065, turf)
    house(p, (-0.020, y0 + 0.022, -0.016), (0, 12, 0), 1.25)
    p.rod((0.030, y0 - 0.0065, 0.038), 0.020, 0.004, "ceramic", sides=12, bevel=0, tint=(0.12, 0.30, 0.42))
    p.lathe((0.030, y0 - 0.006, 0.038), [(0.019, 0.0), (0.0225, 0.002), (0.0235, -0.002)], "stone", sides=9, bevel=0, smooth=20)
    person(p, (0.004, y0 - 0.002, 0.044), (0, 80, 0), (0.62, 0.20, 0.14), 1.1, sit=True)
    p.tube([(0.008, y0 + 0.006, 0.0445), (0.022, y0 + 0.018, 0.043), (0.028, y0 + 0.018, 0.042), (0.031, y0 - 0.004, 0.041)], 0.0006, "wood_pale", sides=3, bend=0.008)
    p.rod((0.045, y0 + 0.017, -0.034), 0.0022, 0.022, "wood_dark", sides=5, bevel=0)
    for dx, dy, r in ((0, 0.034, 0.012), (0.006, 0.026, 0.009), (-0.007, 0.027, 0.009)):
        p.ball((0.045 + dx, y0 + dy, -0.034), r, "leaf", detail=1, smooth=30)
    for k, (dx, dy, r) in enumerate(((0.002, 0, 0.0028), (0.006, 0.008, 0.0038), (0.004, 0.018, 0.005))):
        p.ball((-0.011 + dx, y0 + 0.074 + dy * 0.8, -0.020), r, "white", detail=1, tint=(0.7, 0.7, 0.75))
    r = p.random
    for _ in range(22):
        a, h = r.uniform(-1.25, 1.25), r.uniform(-0.05, 0.98)
        d = Vector((math.sin(a) * math.cos(h), math.sin(h), 0))
        s = r.choice((0.0010, 0.0010, 0.0017))
        q = c + d * r.uniform(0.02, 0.067) + Vector((0, 0, -0.057))
        p.box(q, (s * 1.8, s * 1.8, s), "glow", tint=(0.36, 0.36, 0.26), bevel=0, turn=(0, 0, 45))
    p.ball(c + Vector((0.030, 0.034, -0.052)), 0.0085, "glow", detail=2, tint=(0.24, 0.21, 0.12))
    # The dish: beaten brass on three tired beetles.
    dish = [(0.0, -0.106), (0.060, -0.104), (0.118, -0.094), (0.160, -0.070), (0.166, -0.072), (0.162, -0.080), (0.122, -0.106), (0.060, -0.118), (0.0, -0.120)]
    p.lathe((0, 0, 0), dish, "brass", sides=28, bevel=0, smooth=50)
    p.lathe((0, -0.100, 0), [(0.030, 0.0), (0.046, 0.0), (0.050, 0.012), (0.044, 0.028), (0.036, 0.024)], "velvet", sides=14, bevel=0)
    for k in range(3):
        with p.at((0, 0, 0), (0, 60 + 120 * k, 0)):
            beetle(p, (0, -0.180, 0.098))
    # The moon, on a wire, in the wrong place for the time of year.
    p.tube([(0.150, -0.080, 0.0), (0.165, 0.030, 0.0), (0.140, 0.125, 0.0), (0.088, 0.152, 0.0)], 0.0036, "brass", sides=6, bend=0.09, steps=5)
    p.ball((0.074, 0.152, 0.0), 0.0195, "stone", detail=2, tint=(1.9, 1.8, 1.6))
    for a, b, q in ((0.3, 0.4, 0.006), (1.3, -0.1, 0.004), (-0.5, -0.4, 0.005)):
        d = Vector((math.sin(a) * math.cos(b), math.sin(b), math.cos(a) * math.cos(b)))
        p.ball(Vector((0.074, 0.152, 0)) + d * 0.0178, q, "stone", detail=1, tint=(0.9, 0.85, 0.8))
    p.lathe((0.150, -0.074, 0), [(0, -0.008), (0.009, -0.006), (0.009, 0.006), (0, 0.009)], "brass", sides=8, bevel=0)
    return p


def beetle(p, at):
    with p.at(at):
        p.ball((0, 0.034, 0), 0.030, "copper", squash=(0.92, 0.82, 1.25), detail=2)
        p.box((0, 0.0585, -0.006), (0.0024, 0.003, 0.050), "iron", bevel=0)
        p.ball((0, 0.026, 0.040), 0.0145, "iron", detail=1, smooth=60)
        for s in (-1, 1):
            p.ball((s * 0.0085, 0.031, 0.050), 0.0040, "brass", detail=1)
            p.tube([(s * 0.004, 0.036, 0.050), (s * 0.012, 0.050, 0.060), (s * 0.020, 0.052, 0.058)], 0.0014, "iron", sides=4, bend=0.008)
            for z in (-0.020, 0.004, 0.026):
                p.tube([(s * 0.022, 0.026, z), (s * 0.040, 0.030, z * 1.4), (s * 0.046, 0.0015, z * 1.7)], 0.0034, "iron", sides=4, bend=0.008, steps=2)


def ziggurat():
    """1: from the front, a temple. Turn it round."""
    p = Part("Prize 1", 701)
    r = p.random
    low = -0.180
    p.box((0, low + 0.008, 0), (0.340, 0.016, 0.300), "wood_dark", bevel=0.005)
    tiers = [(0.310, 0.090, 0.268, "stone", (1.5, 1.40, 1.22)), (0.222, 0.080, 0.196, "stone", (1.65, 1.35, 1.05)), (0.142, 0.070, 0.128, "enamel_red", (1.15, 1.0, 0.95))]
    y = low + 0.016
    fronts = []
    for k, (w, h, d, surface, tint) in enumerate(tiers):
        t = 0.010
        # Walls lean in; the back stays open.
        inset = 0.010
        for s in (-1, 1):
            p.slab([(-d / 2, 0), (d / 2, 0), (d / 2 - inset, h - 0.012), (-d / 2, h - 0.012)], t, surface, at=(s * (w / 2) - (t if s > 0 else 0), y, 0), turn=(0, -90, 0), bevel=0.0015, tint=tint)
        p.slab([(-w / 2, 0), (w / 2, 0), (w / 2 - inset * 0.8, h - 0.012), (-w / 2 + inset * 0.8, h - 0.012)], t, surface, at=(0, y, d / 2 - t - 0.001), bevel=0.0015, tint=tint)
        p.box((0, y + h - 0.007, 0), (w + 0.014, 0.014, d + 0.012), "copper" if k < 2 else "gilt", bevel=0.003)
        p.box((0, y + 0.002, 0), (w - 0.004, 0.004, d - 0.004), "wood", bevel=0)
        fronts.append((y, w, h, d))
        # Courses of block, and little windows either side of the stair.
        if surface == "stone":
            for j in range(1, 3):
                p.box((0, y + (h - 0.012) * j / 3, d / 2 - 0.002), (w - 0.012, 0.0022, 0.002), "soil", bevel=0)
            for j in range(3):
                n = 5 if k == 0 else 4
                for m in range(n):
                    x = (m + 0.5 + 0.5 * (j % 2)) / n * w - w / 2
                    if abs(x) > 0.032 and abs(x) < w / 2 - 0.02:
                        p.box((x, y + (h - 0.012) * (j + 0.5) / 3, d / 2 - 0.002), (0.0022, (h - 0.012) / 3, 0.002), "soil", bevel=0)
        for s in (-1, 1):
            for m in range(2 - (k > 0)):
                x = s * (0.062 + m * 0.050) if k == 0 else s * (0.066 if k == 1 else 0.044)
                q = (x, y + h * 0.42, d / 2 - 0.0005)
                p.box(q, (0.017, 0.026, 0.004), "wood_dark", bevel=0.0015)
                p.box((q[0], q[1] - 0.001, q[2] + 0.0018), (0.011, 0.020, 0.002), "glow", bevel=0, tint=(0.50, 0.30, 0.10) if (m + k + (s > 0)) % 3 else (0.03, 0.04, 0.07))
                p.box((q[0], q[1] - 0.001, q[2] + 0.003), (0.0015, 0.020, 0.0015), "wood_dark", bevel=0)
        y += h
    top = y
    # The stair, from the ground to the red room.
    y0, _, _, d0 = fronts[0]
    y2, _, h2, d2 = fronts[2]
    n = 15
    z0, z1 = d0 / 2 + 0.026, d2 / 2 + 0.004
    for k in range(n):
        yy = y0 + (y2 - y0) * (k + 1) / n
        z = z0 + (z1 - z0) * k / (n - 1)
        p.box((0, yy - 0.008, z - 0.004), (0.044, 0.016, 0.018), "stone", bevel=0.0012, tint=(1.75, 1.6, 1.35))
    for s in (-1, 1):
        p.tube([(s * 0.026, y0 + 0.012, z0 + 0.004), (s * 0.026, y2 + 0.006, z1 + 0.004)], 0.0055, "copper", sides=6, bend=0)
        p.ball((s * 0.026, y0 + 0.018, z0 + 0.006), 0.0095, "gilt", detail=1, smooth=70)
    p.slab([(-0.012, 0), (0.012, 0), *arc((0, 0.030), 0.012, 0, 180, 6)], 0.004, "wood_dark", at=(0, y2 + 0.002, d2 / 2 - 0.001), bevel=0.001)
    p.slab([(-0.008, 0), (0.008, 0), *arc((0, 0.029), 0.008, 0, 180, 6)], 0.003, "glow", at=(0, y2 + 0.002, d2 / 2 + 0.002), bevel=0, tint=(0.50, 0.30, 0.10))
    # The bell on the roof.
    p.tube([(0.030, top, 0), (0.030, top + 0.040, 0), (0.006, top + 0.066, 0), (0.0, top + 0.088, 0)], 0.0036, "wood_dark", sides=6, bend=0.02)
    p.tube([(0.006, top + 0.066, 0), (0.0, top + 0.050, 0), (0.0, top + 0.040, 0)], 0.0016, "brass", sides=4, bend=0.008)
    # Somebody's umbrella keeps the rain off it.
    for k in range(8):
        for side_ in (0, 1):
            b = bmesh.new()
            rows = []
            for j in range(5):
                t = j / 4
                rr, yy = 0.068 * math.sin(t * 1.35) / math.sin(1.35), top + 0.092 - 0.044 * (1 - math.cos(t * 1.35)) / (1 - math.cos(1.35))
                line = []
                for m in range(3):
                    a = 2 * math.pi * (k + m / 2) / 8
                    pinch = 1 - (0.10 * t if m == 1 else 0)
                    line.append(b.verts.new((rr * pinch * math.cos(a), yy + (0.004 * t if m == 1 else 0) - 0.0012 * side_, rr * pinch * math.sin(a))) if j or m == 0 else line[0])
                rows.append(line)
            for lo, hi in zip(rows, rows[1:]):
                for m in range(2):
                    f = [lo[m], lo[m + 1], hi[m + 1], hi[m]]
                    f = [v for q, v in enumerate(f) if v not in f[:q]]
                    b.faces.new(f)
            b.normal_update()
            for f in b.faces:
                if (f.normal.y > 0) == bool(side_):
                    f.normal_flip()
            p.add(b, "cotton", bevel=0, smooth=30, tint=((0.62, 0.20, 0.14), (0.93, 0.86, 0.70))[k % 2])
        a = 2 * math.pi * k / 8
        p.ball((0.069 * math.cos(a), top + 0.047, 0.069 * math.sin(a)), 0.0024, "brass", detail=1)
    p.tube([(0, top + 0.088, 0), (0, top + 0.104, 0)], lambda t: 0.0030 - 0.002 * t, "brass", sides=6, bend=0)
    p.lathe((0, top + 0.012, 0), [(0.017, 0.0), (0.0145, 0.008), (0.0095, 0.026), (0.004, 0.032), (0, 0.032)], "brass", sides=10, bevel=0)
    p.ball((0, top + 0.012, 0), 0.0045, "iron", detail=1)
    # A washing line, a tree in a pot.
    ya, wa, _, da = fronts[1]
    a, b = Vector((-0.142, ya + 0.052, 0.114)), Vector((-0.050, ya + 0.046, 0.114))
    for q in (a, b):
        p.rod((q.x, (ya + q.y) / 2, q.z), 0.0020, q.y - ya + 0.002, "wood_pale", sides=5, bevel=0)
    p.tube([a, (a + b) / 2 + Vector((0, -0.007, 0)), b], 0.0008, "cotton", sides=3, bend=0.03)
    for t, w, h, c in ((0.20, 0.012, 0.020, (0.62, 0.20, 0.14)), (0.42, 0.018, 0.014, (0.95, 0.92, 0.85)), (0.64, 0.010, 0.022, (0.30, 0.42, 0.55)), (0.80, 0.010, 0.012, (0.95, 0.92, 0.85))):
        q = a.lerp(b, t) + Vector((0, -0.005 - h / 2, 0))
        p.box(q, (w, h, 0.0012), "cotton", bevel=0, tint=c, turn=(6, 0, r.uniform(-4, 4)))
    p.rod((0.126, ya + 0.008, 0.112), 0.010, 0.016, "copper", sides=8, top=0.013, bevel=0)
    for dy, rr in ((0.026, 0.0155), (0.044, 0.0115), (0.057, 0.0065)):
        p.ball((0.126, ya + dy, 0.112), rr, "leaf", detail=1, smooth=30)
    rooms(p, fronts)
    return p


def rooms(p, fronts):
    """The back: three floors of somebody's perfectly ordinary evening."""
    (y0, w0, h0, d0), (y1, w1, h1, d1), (y2, w2, h2, d2) = fronts
    lampglow = (0.50, 0.30, 0.10)
    paper = ((0.95, 0.62, 0.45), (0.72, 0.85, 0.62), (0.98, 0.74, 0.42))
    for (y, w, h, d), c in zip(fronts, paper):
        p.box((0, y + h / 2 - 0.004, d / 2 - 0.0165), (w - 0.022, h - 0.016, 0.003), "glow", bevel=0, tint=tuple(v * v * 0.065 for v in c))
        for s in (-1, 1):
            p.box((s * (w / 2 - 0.0125), y + h / 2 - 0.004, -0.004), (0.003, h - 0.016, d - 0.024), "glow", bevel=0, tint=tuple(v * v * 0.04 for v in c))
    # Ground floor: a bath, with somebody in it, and a stove.
    z = -0.055
    p.slab(round_rect(0, 0, 0.066, 0.034, 0.016, 4), 0.022, "ceramic", at=(-0.080, y0 + 0.032, z), turn=(90, 0, 0), bevel=0.003)
    p.slab(round_rect(0, 0, 0.056, 0.024, 0.011, 3), 0.002, "ceramic", at=(-0.080, y0 + 0.0335, z), turn=(90, 0, 0), bevel=0, tint=(0.35, 0.62, 0.70))
    for sx in (-1, 1):
        for sz in (-1, 1):
            p.ball((-0.080 + sx * 0.024, y0 + 0.008, z + sz * 0.010), 0.0052, "brass", detail=1)
    p.ball((-0.098, y0 + 0.045, z), 0.0095, "white", detail=2, tint=(0.80, 0.55, 0.40))
    for k in range(5):
        p.ball((-0.098 + (k - 2) * 0.004, y0 + 0.0535 + 0.0015 * (k % 2), z + 0.001), 0.0042, "white", detail=1)
    p.ball((-0.063, y0 + 0.037, z), 0.0042, "white", detail=1, tint=(0.95, 0.75, 0.2))
    p.box((0.060, y0 + 0.022, 0.050), (0.044, 0.040, 0.034), "iron", bevel=0.002)
    p.box((0.060, y0 + 0.022, 0.0325), (0.022, 0.018, 0.002), "glow", bevel=0, tint=(0.60, 0.22, 0.05))
    p.rod((0.070, y0 + 0.060, 0.056), 0.0060, 0.040, "iron", sides=7, bevel=0)
    p.lathe((0.052, y0 + 0.042, 0.050), [(0, 0), (0.0095, 0), (0.0110, 0.006), (0.006, 0.012), (0, 0.013)], "copper", sides=9, bevel=0)
    p.box((0.105, y0 + 0.012, -0.050), (0.020, 0.003, 0.020), "wood", bevel=0)
    for sx in (-1, 1):
        for sz in (-1, 1):
            p.rod((0.105 + sx * 0.008, y0 + 0.007, -0.050 + sz * 0.008), 0.0015, 0.012, "wood", sides=4, bevel=0)
    p.box((0.105, y0 + 0.017, -0.050), (0.014, 0.007, 0.010), "cotton", bevel=0.001, tint=(0.30, 0.42, 0.55))
    p.rod((0.010, y0 + 0.003, -0.030), 0.034, 0.003, "cotton", sides=14, bevel=0, tint=(0.62, 0.20, 0.14))
    p.rod((0.010, y0 + 0.0036, -0.030), 0.024, 0.003, "cotton", sides=14, bevel=0, tint=(0.93, 0.86, 0.70))
    # First floor: books, and a chair by the lamp.
    p.box((-0.060, y1 + 0.032, 0.066), (0.060, 0.058, 0.014), "wood_dark", bevel=0.001)
    r = p.random
    for j in range(3):
        x = -0.086
        while x < -0.038:
            w = r.uniform(0.0035, 0.0065)
            h = r.uniform(0.010, 0.0145)
            p.box((x + w / 2, y1 + 0.0065 + j * 0.0185 + h / 2, 0.0580), (w * 0.9, h, 0.006), "white", bevel=0, tint=r.choice([(0.62, 0.20, 0.14), (0.30, 0.42, 0.55), (0.86, 0.74, 0.46), (0.30, 0.42, 0.28), (0.45, 0.28, 0.20)]))
            x += w
    p.box((0.030, y1 + 0.012, 0.020), (0.034, 0.016, 0.030), "velvet", bevel=0.004, tint=(1.3, 1.2, 1.2))
    p.box((0.030, y1 + 0.028, 0.034), (0.034, 0.040, 0.010), "velvet", bevel=0.004, tint=(1.3, 1.2, 1.2))
    for s in (-1, 1):
        p.box((0.030 + s * 0.018, y1 + 0.020, 0.018), (0.007, 0.016, 0.030), "velvet", bevel=0.002, tint=(1.3, 1.2, 1.2))
    person(p, (0.030, y1 + 0.021, 0.016), (0, 180, 0), (0.30, 0.42, 0.28), 1.25, sit=True)
    p.rod((0.072, y1 + 0.026, 0.026), 0.0016, 0.048, "brass", sides=5, bevel=0)
    p.rod((0.072, y1 + 0.054, 0.026), 0.0130, 0.014, "glow", sides=9, top=0.007, bevel=0, tint=lampglow)
    # Attic: a bed with the covers thrown back, and the bell rope coming through the roof.
    p.box((-0.020, y2 + 0.012, 0.016), (0.052, 0.012, 0.050), "wood", bevel=0.002)
    p.box((-0.020, y2 + 0.021, 0.016), (0.050, 0.008, 0.048), "cotton", bevel=0.003)
    p.box((-0.010, y2 + 0.026, 0.016), (0.030, 0.005, 0.050), "cotton", bevel=0.002, tint=(0.30, 0.42, 0.55), turn=(0, 0, 5))
    p.box((-0.038, y2 + 0.027, 0.016), (0.012, 0.006, 0.028), "cotton", bevel=0.002, tint=(0.95, 0.92, 0.85))
    p.rod((0.034, y2 + 0.036, 0.010), 0.0015, 0.044, "cotton", sides=5, bevel=0, tint=(0.62, 0.20, 0.14))
    p.ball((0.034, y2 + 0.013, 0.010), 0.0035, "gilt", detail=1)


def duck():
    """2: a decoy, and what is inside it."""
    p = Part("Prize 2", 702)
    green, cream, brown, grey, teal = (0.07, 0.24, 0.17), (0.92, 0.86, 0.72), (0.42, 0.20, 0.12), (0.62, 0.60, 0.56), (0.12, 0.30, 0.44)

    def body(P):
        d = ell(P, (-0.008, -0.062, 0), (0.138, 0.074, 0.088))
        d = smin(d, ell(P, (0.062, -0.052, 0), (0.068, 0.070, 0.072)), 0.03)
        d = smin(d, cap(P, (-0.105, -0.050, 0), (-0.168, 0.002, 0), 0.042, 0.014), 0.035)
        d = smin(d, chain(P, [(0.078, -0.020, 0), (0.092, 0.020, 0), (0.094, 0.060, 0)], [0.050, 0.036, 0.040], 0.02), 0.022)
        d = smin(d, ell(P, (0.096, 0.078, 0), (0.054, 0.048, 0.044)), 0.012)
        d = smin(d, ell(P, (0.082, 0.112, 0), (0.026, 0.017, 0.012), (0, 0, 24)), 0.010)
        d = smax(d, -(P[:, 1] + 0.128), 0.004)
        # The knife that made it.
        d = d + 0.0010 * np.sin(P[:, 0] * 130 + P[:, 1] * 60) * np.sin(P[:, 2] * 110 + P[:, 1] * 90)
        # A hatch in the back.
        return smax(d, -block(P, (-0.036, 0.010, 0), (0.030, 0.050, 0.028), 0.008), 0.002)

    def livery(P):
        x, y, z = P.T
        head = (y > 0.030) & (x > 0.03)
        ringed = (y > 0.018) & (y < 0.031) & (x > 0.03)
        breast = (x > 0.062) & (y <= 0.018)
        tail = x < -0.128
        under = y < -0.098
        hole = (np.abs(x + 0.036) < 0.0295) & (np.abs(z) < 0.0275) & (y < 0.001) & (y > -0.045)
        return coat(P, grey, (under, cream), (breast, brown), (tail, (0.16, 0.13, 0.12)), (head, green), (ringed, cream), (hole, (0.30, 0.18, 0.10)))

    sculpt(p, body, (-0.19, -0.135, -0.10), (0.16, 0.135, 0.10), "painted", 1050, 0.0058, livery, rub=0.35, grain=0)
    # Bill, a little open. It is about to say something.
    def bill(P):
        up = ell(P, (0.158, 0.071, 0), (0.030, 0.0085, 0.022), (0, 0, 4))
        up = smin(up, ell(P, (0.140, 0.078, 0), (0.016, 0.014, 0.017)), 0.010)
        low = ell(P, (0.152, 0.054, 0), (0.024, 0.0055, 0.017), (0, 0, -8))
        return np.minimum(up, low)

    sculpt(p, bill, (0.12, 0.04, -0.03), (0.195, 0.10, 0.03), "white", 280, 0.004, tint=(0.86, 0.62, 0.16))
    for s in (-1, 1):
        p.ball((0.156, 0.080, s * 0.0085), 0.0022, "rubber", detail=1)
    # One eye open. The other side is off duty.
    p.lathe((0.112, 0.086, 0.0385), [(0, 0.004), (0.0085, 0.0035), (0.0125, 0.0), (0.0125, -0.006)], "brass", sides=12, turn=(82, 0, 0), bevel=0)
    p.ball((0.112, 0.086, 0.0405), 0.0085, "rubber", squash=(1, 1, 0.55), detail=2)
    p.ball((0.1145, 0.0890, 0.0445), 0.0022, "white", detail=1)
    p.tube([(0.101, 0.086, -0.0430), (0.107, 0.0810, -0.0436), (0.117, 0.0810, -0.0424), (0.123, 0.086, -0.0398)], 0.0022, "rubber", sides=4, bend=0.004)
    for k in range(3):
        x = 0.105 + k * 0.007
        p.tube([(x, 0.0810, -0.0436), (x + (k - 1) * 0.0025, 0.0745, -0.0450)], 0.0013, "rubber", sides=3, bend=0)
    # Wings: shingles, each its own piece of wood.
    skin = Skin(p)
    for s in (-1, 1):
        for row, (y, n, x0, c, w, long) in enumerate((( -0.078, 5, -0.030, (0.92, 0.86, 0.72), 0.030, 0.062), (-0.058, 5, -0.018, teal, 0.030, 0.060), (-0.036, 4, -0.004, (0.50, 0.34, 0.22), 0.032, 0.058), (-0.016, 3, 0.006, (0.36, 0.23, 0.15), 0.032, 0.052))):
            for k in range(n):
                x = x0 - k * 0.026
                way = (0, -0.25 - 0.10 * row, -s)
                q = skin.lay((x, y + k * 0.0045, s * 0.1), way, 0.0015 + 0.0022 * row + 0.0009 * (n - k))
                q2 = skin.lay((x - long, y + 0.012 + k * 0.0045, s * 0.1), way, 0.0060 + 0.0022 * row + 0.0009 * (n - k))
                if q and q2:
                    feather(p, q, q2, -Vector(way), w, c, p.random.uniform(0.88, 1.10))
    # Lit portholes along the waterline: it is somebody's ship.
    for s in (-1, 1):
        for k in range(4):
            x, y = ((0.108, -0.036), (0.079, -0.050), (0.046, -0.057), (0.013, -0.058))[k]
            h = skin.hit((x, y, s * 0.1), (0, 0.0, -s))
            if h:
                n = Vector((0, 0, 0))
                for dx, dy in ((0, 0), (0.012, 0), (-0.012, 0), (0, 0.012), (0, -0.012)):
                    near = skin.hit((x + dx, y + dy, s * 0.1), (0, 0.0, -s))
                    n += near[1] if near[1].z * s > 0 else -near[1]
                n.normalize()
                kept = p.origin
                p.origin = kept @ Matrix.Translation(h[0] + n * 0.0022) @ Vector((0, 1, 0)).rotation_difference(n).to_matrix().to_4x4()
                p.lathe((0, 0, 0), [(0.0098, 0.001), (0.0108, 0.0040), (0.0145, 0.0035), (0.0155, -0.004)], "brass", sides=12, bevel=0)
                p.lathe((0, 0, 0), [(0, 0.0016), (0.0102, 0.0016)], "glow", sides=12, bevel=0, tint=(0.20, 0.115, 0.035) if (k + (s > 0)) % 4 else (0.010, 0.016, 0.030))
                p.box((0, 0.0025, 0), (0.0016, 0.0016, 0.020), "brass", bevel=0)
                p.origin = kept
    # The captain. Also a duck.
    c = Vector((-0.036, 0.004, 0))
    p.box((-0.036, -0.026, 0), (0.058, 0.006, 0.054), "wood", bevel=0)
    def small(P):
        d = ell(P, c, (0.0165, 0.020, 0.0150))
        d = smin(d, ell(P, c + Vector((0.004, 0.024, 0.003)), (0.0125, 0.0118, 0.0118)), 0.006)
        return d
    sculpt(p, small, c - Vector((0.02, 0.025, 0.02)), c + Vector((0.025, 0.045, 0.02)), "white", 200, 0.0035, tint=(0.95, 0.78, 0.26))
    p.lathe(c + Vector((0.0165, 0.0225, 0.003)), [(0, -0.002), (0.0052, 0.0), (0, 0.0022)], "white", sides=6, bevel=0, tint=(0.70, 0.36, 0.14))
    for s in (-1, 1):
        p.ball(c + Vector((0.0115, 0.0270, 0.003 + s * 0.0070)), 0.0018, "rubber", detail=1)
    p.lathe(c + Vector((0.003, 0.0335, 0.003)), [(0.0125, 0.0), (0.0120, 0.002), (0.0100, 0.003), (0.0115, 0.008), (0, 0.009)], "enamel_blue", sides=9, bevel=0, turn=(0, 0, -8))
    p.tube([c + Vector((0.012, 0.010, 0.012)), c + Vector((0.022, 0.020, 0.010)), c + Vector((0.046, 0.026, 0.008))], 0.0028, "brass", sides=6, bend=0)
    # Hatch cover, thrown open.
    p.box((-0.072, 0.024, 0), (0.007, 0.050, 0.056), "wood", bevel=0.002, turn=(0, 0, 14))
    p.box((-0.0755, 0.024, 0), (0.004, 0.044, 0.050), "white", bevel=0.001, turn=(0, 0, 14), tint=grey)
    p.rod((-0.066, 0.002, 0), 0.0032, 0.050, "brass", axis="z", sides=6, bevel=0)
    for t in range(4):
        y = -0.020 + t * 0.008
        p.box((-0.009, y, 0), (0.002, 0.0022, 0.022), "wood_pale", bevel=0)
    # Wheels, and the key.
    for x in (-0.078, 0.066):
        p.rod((x, -0.147, 0), 0.0055, 0.142, "steel", axis="z", sides=7, bevel=0)
        p.box((x, -0.136, 0), (0.022, 0.024, 0.070), "wood_dark", bevel=0.003)
        for s in (-1, 1):
            p.lathe((x, -0.147, s * 0.070), [(0, -0.008), (0.026, -0.008), (0.033, -0.006), (0.033, 0.006), (0.026, 0.008), (0.022, 0.005), (0.010, 0.005), (0.009, 0.010), (0, 0.011)],
                    "enamel_red", sides=16, turn=(90 * s, 0, 0), bevel=0, smooth=35)
            for k in range(4):
                a = math.radians(45 + 90 * k)
                p.rivets([(x + math.cos(a) * 0.0165, -0.147 + math.sin(a) * 0.0165, s * 0.0755)], (0, 0, s), "brass", 0.0032, 5)
    p.tube([(-0.128, 0.000, 0), (-0.137, 0.052, 0)], 0.0050, "brass", sides=7, bend=0)
    for s in (-1, 1):
        ringp = [(-0.142 + s * 0.024 + 0.019 * math.cos(t), 0.074 + s * 0.004 + 0.017 * math.sin(t), 0) for t in (k * math.pi / 6 for k in range(12))]
        p.tube(ringp, 0.0052, "brass", sides=6, bend=0, closed=True)
    p.ball((-0.140, 0.064, 0), 0.0095, "brass", detail=1, smooth=70)
    return p


def feather(p, a, b, out, w, tint, shade_):
    """A shingle from a to b, its free end lifted and rounded."""
    d = b - a
    long = d.length
    d.normalize()
    side = d.cross(Vector(out)).normalized()
    n = side.cross(d).normalized()
    if n.dot(Vector(out)) < 0:
        n = -n
    outline = [(0, -w * 0.36), (long * 0.55, -w * 0.5), (long * 0.85, -w * 0.38), (long, 0), (long * 0.85, w * 0.38), (long * 0.55, w * 0.5), (0, w * 0.36)]
    m = Matrix((d, side, n)).transposed().to_4x4()
    m.translation = a
    kept = p.origin
    p.origin = kept @ m
    p.slab(outline, 0.0035, "painted", bevel=0.0010, tint=tuple(c * shade_ for c in tint), grain=0)
    p.origin = kept


def clock():
    """3: it stopped because somebody inside asked it to."""
    p = Part("Prize 3", 703)
    r = p.random
    low = -0.180
    # Feet, waist, shoulders: a small stout person.
    for s in (-1, 1):
        def claw(P, s=s):
            d = cap(P, (s * 0.046, low + 0.050, 0.010), (s * 0.060, low + 0.018, 0.018), 0.017, 0.017)
            for t in (-32, 0, 32):
                a = math.radians(t + s * 14)
                tip = (s * 0.062 + math.sin(a) * 0.050, low + 0.007, 0.022 + math.cos(a) * 0.050)
                d = smin(d, chain(P, [(s * 0.060, low + 0.016, 0.018), ((s * 0.060 + tip[0]) / 2, low + 0.020, (0.018 + tip[2]) / 2), tip], [0.013, 0.0115, 0.0065], 0.005), 0.008)
            d = smin(d, cap(P, (s * 0.060, low + 0.014, 0.014), (s * 0.074, low + 0.008, -0.034), 0.011, 0.006), 0.008)
            return smax(d, -(P[:, 1] - low), 0.001)
        sculpt(p, claw, (min(s * 0.02, s * 0.12), low - 0.005, -0.05), (max(s * 0.02, s * 0.12), low + 0.07, 0.09), "brass", 420, 0.0048, rub=0.4)
    w, d = 0.124, 0.088
    y0, y1 = low + 0.046, 0.010
    side = [(-w / 2 - 0.006, y0), (w / 2 + 0.006, y0), (w / 2, y0 + 0.030), (w / 2 - 0.008, -0.050), (w / 2 + 0.004, y1), (-w / 2 - 0.004, y1), (-w / 2 + 0.008, -0.050), (-w / 2, y0 + 0.030)]
    window = [(-0.040, y0 + 0.022), (0.040, y0 + 0.022), (0.040, -0.040), *arc((0, -0.040), 0.040, 0, 180, 8)[1:-1], (-0.040, -0.040)]
    p.slab(side, 0.012, "wood", at=(0, 0, d / 2 - 0.012), holes=[window], bevel=0.003, grain=1, tint=(1.15, 1.05, 1.0))
    p.slab(side, 0.010, "wood", at=(0, 0, -d / 2), holes=[round_rect(0, -0.068, 0.076, 0.090, 0.012, 3)], bevel=0.003, grain=1)
    for s in (-1, 1):
        p.box((s * (w / 2 - 0.009), (y0 + y1) / 2, 0), (0.010, y1 - y0 - 0.004, d - 0.018), "wood", grain=1, bevel=0.001)
    for y, g in ((y0 - 0.002, 0.024), (y0 + 0.010, 0.012)):
        p.box((0, y, 0), (w + g, 0.013, d + g), "wood_dark", bevel=0.004)
    p.box((0, y0 + 0.018, 0), (w - 0.02, 0.004, d - 0.022), "wood_dark", bevel=0)
    p.tube([(a, b, d / 2 + 0.0005) for a, b in window], 0.0030, "brass", sides=6, bend=0.004, closed=True)
    for s in (-1, 1):
        p.box((s * (w / 2 - 0.0155), -0.062, 0), (0.002, 0.120, d - 0.026), "glow", bevel=0, tint=(0.045, 0.022, 0.009))
    p.box((0, y1 - 0.004, 0), (w - 0.03, 0.002, d - 0.026), "glow", bevel=0, tint=(0.030, 0.014, 0.006))
    # The glass door stands open on its hinges.
    with p.at((-0.043, 0, d / 2 + 0.003), (0, -112, 0)):
        frame = [(a + 0.043, b) for a, b in window]
        p.slab(frame, 0.008, "wood", at=(0, 0, -0.004), holes=[[(0.040 + (a - 0.040) * 0.80, -0.078 + (b + 0.078) * 0.86) for a, b in frame]], bevel=0.0015, tint=(1.15, 1.05, 1.0))
        p.box((0.040, -0.078, 0), (0.0030, 0.112, 0.004), "brass", bevel=0)
        p.box((0.040, -0.072, 0), (0.066, 0.0030, 0.004), "brass", bevel=0)
        for y in (-0.110, -0.050):
            p.rod((-0.002, y, 0), 0.0038, 0.016, "brass", sides=6, bevel=0)
        p.ball((0.080, -0.075, 0.004), 0.0045, "brass", detail=1)
    # The head: a drum, a dial, two bells for ears.
    kept, p.origin = p.origin, kit.place((0, 0.0165, 0), scale=0.92)
    c = Vector((0, 0.052, 0))
    p.lathe(c, [(0.0, -0.046), (0.082, -0.046), (0.092, -0.036), (0.092, 0.040), (0.098, 0.044), (0.098, 0.056), (0.088, 0.060), (0.080, 0.050)], "enamel_green", sides=28, turn=(90, 0, 0), bevel=0, smooth=35)
    p.lathe(c, [(0.0985, 0.043), (0.1015, 0.050), (0.0985, 0.058), (0.088, 0.063), (0.081, 0.055), (0.081, 0.048)], "brass", sides=28, turn=(90, 0, 0), bevel=0, smooth=50)
    p.rod(c + Vector((0, 0, 0.049)), 0.083, 0.004, "paper", axis="z", sides=28, bevel=0)
    for k in range(12):
        a = math.radians(30 * k)
        big = k % 3 == 0
        q = c + Vector((math.sin(a) * 0.070, math.cos(a) * 0.070, 0.0518))
        p.box(q, (0.0065 if big else 0.0032, 0.015 if big else 0.010, 0.0014), "iron", bevel=0, turn=(0, 0, -30 * k))
    # Keyholes for eyes, hands for a moustache: ten to two, for good.
    for s in (-1, 1):
        q = c + Vector((s * 0.029, 0.024, 0.052))
        p.rod(q, 0.0085, 0.002, "brass", axis="z", sides=12, bevel=0)
        p.rod(q + Vector((0, 0.001, 0.0012)), 0.0045, 0.002, "rubber", axis="z", sides=9, bevel=0)
        p.box(q + Vector((0, -0.004, 0.0012)), (0.0036, 0.008, 0.002), "rubber", bevel=0)
        p.tube([c + Vector((s * 0.018, 0.038, 0.053)), c + Vector((s * 0.030, 0.043 + 0.002 * s, 0.053)), c + Vector((s * 0.042, 0.036, 0.053))], 0.0020, "iron", sides=4, bend=0.01)
    for a, long in ((-62, 0.060), (62, 0.044)):
        with p.at(c + Vector((0, 0, 0.0545)), (0, 0, -a)):
            hand = [(-0.0025, -0.010), (0.0025, -0.010), (0.0040, 0.004), (0.0065, long * 0.45), (0.0028, long * 0.72), (0.0, long), (-0.0028, long * 0.72), (-0.0065, long * 0.45), (-0.0040, 0.004)]
            p.slab(hand, 0.0016, "iron", bevel=0)
    p.rod(c + Vector((0, 0, 0.056)), 0.0070, 0.006, "gilt", axis="z", sides=10, bevel=0.0015)
    for s in (-1, 1):
        with p.at((s * 0.066, 0.128, 0.004), (0, 0, -s * 36)):
            p.rod((0, 0.006, 0), 0.0045, 0.024, "steel", sides=6, bevel=0)
            p.lathe((0, 0.014, 0), [(0.040, 0.0), (0.041, 0.003), (0.037, 0.014), (0.025, 0.026), (0.008, 0.032), (0.0, 0.032)], "brass", sides=16, bevel=0, smooth=60)
            p.lathe((0, 0.014, 0), [(0.0395, 0.0005), (0.034, 0.012), (0.0, 0.026)], "iron", sides=16, bevel=0)
            p.ball((0, 0.049, 0), 0.0058, "brass", detail=1, smooth=70)
    p.tube([(0, 0.135, 0.004), (0, 0.158, 0.004)], 0.0036, "steel", sides=6, bend=0)
    p.rod((0, 0.158, 0.004), 0.0085, 0.022, "leather", axis="x", sides=8, bevel=0.002)
    head, p.origin = p.origin, kept
    with p.at((0, -0.004, 0.004)):
        inside(p, y0, d)
    p.origin = head
    # The back of the head: the works, and the key left in.
    for x, y, rr, n in ((-0.024, 0.066, 0.034, 14), (0.026, 0.040, 0.026, 11), (0.030, 0.082, 0.016, 8)):
        teeth = []
        for k in range(n):
            for t, q in ((0.0, 0.86), (0.25, 1.0), (0.5, 1.0), (0.75, 0.86)):
                a = 2 * math.pi * (k + t) / n
                teeth.append((x + math.cos(a) * rr * q, y + math.sin(a) * rr * q))
        p.slab(teeth, 0.005, "brass" if n != 11 else "copper", at=(0, 0, -0.054 - (0.004 if n == 11 else 0)), bevel=0)
        p.rod((x, y, -0.056), 0.005, 0.014, "steel", axis="z", sides=7, bevel=0)
    p.rod((0.0, 0.020, -0.062), 0.004, 0.034, "steel", axis="z", sides=6, bevel=0)
    for s in (-1, 1):
        p.tube([(s * 0.012 + 0.010 * math.cos(t), 0.020 + 0.008 * math.sin(t), -0.080) for t in (k * math.pi / 4 for k in range(8))], 0.003, "steel", sides=5, bend=0, closed=True)
    p.origin = kept
    return p


def inside(p, y0, d):
    """The pendulum is tied back with a ribbon. There is a hammock."""
    a, b = Vector((-0.050, -0.052, -0.004)), Vector((0.050, -0.046, -0.004))
    # Hammock: a sling of striped cloth.
    m = bmesh.new()
    rows = []
    for i in range(11):
        t = i / 10
        q = a.lerp(b, t)
        sag = 0.040 * (1 - (2 * t - 1) ** 2)
        wide = 0.004 + 0.021 * math.sin(math.pi * t) ** 0.7
        rows.append([m.verts.new((q.x, q.y - sag + 0.012 * abs(k) * math.sin(math.pi * t), q.z + k * wide)) for k in (-1, -0.5, 0, 0.5, 1)])
    for lo, hi in zip(rows, rows[1:]):
        for k in range(4):
            m.faces.new((lo[k], lo[k + 1], hi[k + 1], hi[k]))
    m.normal_update()
    two = m.copy()
    for f in m.faces:
        if f.normal.y < 0:
            f.normal_flip()
    for f in two.faces:
        if f.normal.y > 0:
            f.normal_flip()
    p.add(m, "cotton", bevel=0, smooth=80, tint=(0.62, 0.20, 0.14))
    p.add(two, "cotton", bevel=0, smooth=80, tint=(0.93, 0.80, 0.62), m=Matrix.Translation((0, -0.0012, 0)))
    for q, s in ((a, -1), (b, 1)):
        p.ball(q, 0.0040, "brass", detail=1)

    # The sleeper: nose, ears, a blanket, one foot out.
    def dozer(P):
        e = ell(P, (0.004, -0.076, -0.004), (0.028, 0.0125, 0.0165), (0, 0, 6))
        e = smin(e, ell(P, (-0.026, -0.066, -0.002), (0.0135, 0.0125, 0.0135)), 0.006)
        e = smin(e, cap(P, (-0.026, -0.064, 0.010), (-0.024, -0.064, 0.017), 0.0050, 0.0030), 0.003)
        for z in (-0.011, 0.007):
            e = smin(e, cap(P, (-0.032, -0.058, z), (-0.041, -0.046, z * 1.3), 0.0048, 0.0030), 0.003)
        return smin(e, cap(P, (0.028, -0.072, 0.008), (0.036, -0.070, 0.024), 0.0048, 0.0052), 0.004)

    def paint(P):
        return coat(P, (0.72, 0.52, 0.36), ((P[:, 0] > -0.012) & (P[:, 0] < 0.030), (0.30, 0.42, 0.55)), ((P[:, 0] > -0.012) & (P[:, 0] < -0.005), (0.93, 0.86, 0.70)))

    sculpt(p, dozer, (-0.05, -0.095, -0.03), (0.045, -0.035, 0.032), "white", 420, 0.0034, paint)
    p.ball((-0.0235, -0.0635, 0.0195), 0.0026, "rubber", detail=1)
    p.tube([(-0.034, -0.0625, 0.0105), (-0.0305, -0.0655, 0.0118), (-0.0275, -0.0630, 0.0122)], 0.0010, "rubber", sides=3, bend=0)
    # Night light, slippers, a book face down.
    p.rod((0.028, y0 + 0.031, 0.004), 0.0085, 0.014, "copper", sides=8, bevel=0)
    p.ball((0.028, y0 + 0.044, 0.004), 0.0070, "glow", detail=1, tint=(0.50, 0.30, 0.10))
    for z in (0.004, 0.017):
        p.ball((-0.022, y0 + 0.024, z), 0.0055, "white", squash=(1.7, 0.7, 0.8), detail=1, tint=(0.62, 0.20, 0.14))
    p.box((0.004, y0 + 0.0225, 0.018), (0.018, 0.003, 0.013), "enamel_blue", turn=(0, 20, 0), bevel=0)
    # The pendulum, drawn aside.
    p.tube([(0.0, 0.005, -0.028), (0.028, -0.062, -0.026)], 0.0020, "brass", sides=5, bend=0)
    p.lathe((0.033, -0.072, -0.026), [(0, -0.004), (0.014, -0.002), (0.014, 0.002), (0, 0.004)], "gilt", sides=14, turn=(90, 0, 0), bevel=0)
    p.tube([(0.030, -0.056, -0.022), (0.052, -0.048, -0.020)], 0.0020, "cotton", sides=4, bend=0, tint=(0.62, 0.20, 0.14))


PRIZES = (marble, ziggurat, duck, clock)


def made_to_fit(i):
    p = PRIZES[i]()
    p.name = f"Prize {i}"
    if p.name == "Prize 2":
        bmesh.ops.transform(p.bm, matrix=kit.place((0, -0.009, 0), scale=0.95), verts=p.bm.verts)
    return p


def prize(i):
    p = made_to_fit(i)
    return done(p, 0.05, 0.7)


# ---- The gaps they leave -------------------------------------------------------------------------------


def outline(part, grow=1.0, spread=0.0, cell=0.0015, close=0.006):
    """The part's shadow on a wall, as one loop of (x, y) points, anticlockwise."""
    from PIL import Image, ImageDraw, ImageFilter
    half = 0.26
    n = int(2 * half / cell)
    image = Image.new("L", (n, n), 0)
    draw = ImageDraw.Draw(image)
    for f in part.bm.faces:
        draw.polygon([((l.vert.co.x * grow + half) / cell, (l.vert.co.y * grow + half) / cell) for l in f.loops], fill=255, outline=255)
    odd = lambda r: 2 * max(1, round(r / cell)) + 1

    def disk(img, r, bigger):
        a = np.array(img) > 127
        k = max(1, round(r / cell))
        out = a.copy()
        for dy in range(-k, k + 1):
            for dx in range(-k, k + 1):
                if dx * dx + dy * dy <= k * k:
                    moved = np.roll(np.roll(a, dy, 0), dx, 1)
                    out = (out | moved) if bigger else (out & moved)
        return Image.fromarray((out * 255).astype(np.uint8))

    image = disk(disk(image, close + spread, True), close, False)
    a = np.pad(np.array(image) > 127, 1)
    # Walk the edge between in and out.
    step = {}
    ys, xs = np.nonzero(a)
    for y, x in zip(ys.tolist(), xs.tolist()):
        if not a[y - 1, x]:
            step.setdefault((x, y), []).append((x + 1, y))
        if not a[y, x + 1]:
            step.setdefault((x + 1, y), []).append((x + 1, y + 1))
        if not a[y + 1, x]:
            step.setdefault((x + 1, y + 1), []).append((x, y + 1))
        if not a[y, x - 1]:
            step.setdefault((x, y + 1), []).append((x, y))
    loops = []
    while step:
        start = next(iter(step))
        at, loop = start, []
        while at in step:
            loop.append(at)
            nexts = step[at]
            to = nexts.pop()
            if not nexts:
                del step[at]
            at = to
            if at == start:
                break
        loops.append(loop)
    loop = np.array(max(loops, key=len), float)
    for _ in range(6):
        loop = (np.roll(loop, 1, 0) + 2 * loop + np.roll(loop, -1, 0)) / 4
    points = [((x - 1) * cell - half, (y - 1) * cell - half) for x, y in loop]
    # Keep only the points that matter.
    def thin(q, eps):
        if len(q) < 3:
            return q
        p0, p1 = np.array(q[0]), np.array(q[-1])
        d = p1 - p0
        rel = np.array(q) - p0
        off = np.abs(rel[:, 0] * d[1] - rel[:, 1] * d[0]) / (np.hypot(*d) + 1e-12)
        k = int(off.argmax())
        if off[k] < eps:
            return [q[0], q[-1]]
        return thin(q[:k + 1], eps)[:-1] + thin(q[k:], eps)

    m = len(points) // 2
    return (thin(points[:m + 1], 0.0010)[:-1] + thin(points[m:] + points[:1], 0.0010)[:-1])


def gap(i):
    """The hole in the wall that prize i fills: same axes, same origin, a little larger, lying in x-y from z = 0 to 0.02."""
    line = outline(made_to_fit(i), 1.08)
    p = Part(f"Gap {i}", 750 + i)
    p.slab(line, 0.014, "rubber", at=(0, 0, 0), bevel=0, tint=(0.55, 0.55, 0.60))
    p.tube([(x, y, 0.0145) for x, y in line], 0.0048, "brass", sides=5, bend=0, closed=True, smooth=50)
    whole(p)
    return p


# ==== Puppets for the toy theatre ===========================================================================
# Fretsawn ply, painted by someone patient, each on a stick in a foot. Feet at the origin.

PLY = 0.0045


def ply(p, points, tint, layer=0, surface="painted", thick=PLY, edge=True, bevel=0.0006):
    """One painted shape. Layer 0 is the backing ply; each layer after it sits on the last."""
    z = layer * 0.0022
    p.slab(points, thick if layer == 0 else 0.0024, surface, at=(0, 0, z - (thick if layer == 0 else 0)), bevel=bevel, tint=tint)


def oval(x, y, rx, ry=None, n=14, a0=0, a1=360):
    ry = ry or rx
    full = abs(a1 - a0) >= 360
    m = n if full else n + 1
    return [(x + rx * math.cos(math.radians(a0 + (a1 - a0) * k / n)), y + ry * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(m)]


def footing(p, y, wide=0.030):
    p.rod((0, y / 2 + 0.004, -0.007), 0.0032, y + 0.012, "wood_pale", sides=6, bevel=0)
    p.box((0, 0.004, -0.007), (wide, 0.008, 0.020), "wood_dark", bevel=0.002)
    p.ball((0, y + 0.012, -0.0075), 0.0035, "brass", detail=1)


def puppet(k):
    names = ("Rations", "Gas", "Cryo", "Seedlings", "Scrap", "Idol")
    p = Part(f"Puppet {names[k]}", 800 + k)
    b = 0.018
    dark, cream, red, blue = (0.20, 0.14, 0.11), (0.93, 0.86, 0.70), (0.62, 0.18, 0.13), (0.22, 0.34, 0.46)
    if k == 0:
        footing(p, b)
        ply(p, [(-0.038, b), (0.038, b), (0.040, b + 0.040), (0.044, b + 0.064), (0.040, b + 0.074), (0.024, b + 0.074), (0.002, b + 0.066), (-0.001, b + 0.078), (-0.002, b + 0.096), (-0.031, b + 0.096), (-0.028, b + 0.078), (-0.040, b + 0.060), (-0.040, b + 0.040)], dark)
        ply(p, [(x - 0.018, y + b + 0.058) for x, y in ((-0.017, -0.022), (0.017, -0.022), (0.019, 0.0), (0.006, 0.018), (0.013, 0.034), (0.0, 0.029), (-0.011, 0.034), (-0.005, 0.018), (-0.019, 0.0))], cream, 1, "cotton")
        ply(p, [(-0.025, b + 0.0745), (-0.011, b + 0.0745), (-0.011, b + 0.0775), (-0.025, b + 0.0775)], red, 2)
        ply(p, [(0.0155 + x * 0.94 - y * 0.34, b + 0.056 + x * 0.34 + y * 0.94) for x, y in oval(0, 0, 0.0255, 0.0135, n=16)], (0.66, 0.38, 0.17), 1)
        for x in (-0.012, 0.0, 0.012):
            ply(p, [(0.0155 + (x + u) * 0.94 - v * 0.34, b + 0.056 + (x + u) * 0.34 + v * 0.94) for u, v in ((-0.0045, -0.007), (-0.0015, -0.007), (0.0045, 0.008), (0.0015, 0.008))], cream, 2)
        for j in range(3):
            ply(p, [(-0.037, b + 0.0015 + j * 0.0135), (0.037, b + 0.001 + j * 0.0135), (0.037, b + 0.0125 + j * 0.0135), (-0.037, b + 0.012 + j * 0.0135)], (0.60, 0.36, 0.20) if j != 1 else (0.72, 0.47, 0.28), 2)
        for x, y in ((0.000, 0.047), (0.004, 0.033), (0.009, 0.019), (0.019, 0.012), (0.028, 0.021)):
            ply(p, oval(x, b + y, 0.0050 if y > 0.013 else 0.0070, 0.0078 if y > 0.013 else 0.0045, n=9), (0.50, 0.13, 0.09), 3)
    elif k == 1:
        footing(p, b)
        ply(p, [(-0.030, b), (0.030, b), (0.031, b + 0.007), (0.036, b + 0.020), (0.036, b + 0.036), (0.026, b + 0.054), (0.013, b + 0.064), (0.014, b + 0.080), (0.008, b + 0.080), (0.008, b + 0.086), (0.019, b + 0.088), (0.019, b + 0.095), (-0.019, b + 0.095), (-0.019, b + 0.088), (-0.008, b + 0.086), (-0.008, b + 0.080), (-0.014, b + 0.080), (-0.013, b + 0.064), (-0.026, b + 0.054), (-0.036, b + 0.036), (-0.036, b + 0.020), (-0.031, b + 0.007)], dark)
        ply(p, [(-0.027, b + 0.008), (0.027, b + 0.008), (0.033, b + 0.021), (0.033, b + 0.035), (0.023, b + 0.052), (0.009, b + 0.061), (-0.009, b + 0.061), (-0.023, b + 0.052), (-0.033, b + 0.035), (-0.033, b + 0.021)], red, 1)
        ply(p, [(-0.0335, b + 0.019), (0.0335, b + 0.019), (0.0338, b + 0.030), (-0.0338, b + 0.030)], cream, 2)
        ply(p, oval(0, b + 0.044, 0.0095), (0.75, 0.52, 0.20), 2, "brass")
        ply(p, oval(0, b + 0.044, 0.0070), cream, 3)
        ply(p, [(-0.0008, b + 0.043), (0.0010, b + 0.043), (0.0045, b + 0.049), (0.0035, b + 0.0495)], dark, 4)
        ply(p, [(-0.017, b + 0.0893), (0.017, b + 0.0893), (0.017, b + 0.0938), (-0.017, b + 0.0938)], cream, 1)
        ply(p, [(-0.010, b + 0.066), (0.010, b + 0.066), (0.011, b + 0.078), (-0.011, b + 0.078)], red, 1)
        for s in (-1, 1):
            ply(p, oval(s * 0.024, b + 0.0045, 0.0105, 0.0050), (0.75, 0.52, 0.20), 1, "brass")
    elif k == 2:
        footing(p, b)
        q = 0.039
        ply(p, [(-q, b), (q, b), (q, b + 0.080), (-q, b + 0.080)], (0.10, 0.12, 0.16))
        for x0, y0, x1, y1 in ((-q, 0.072, q, 0.080), (-q, 0.0, -q + 0.008, 0.074), (q - 0.008, 0.0, q, 0.074), (-q, 0.0, q, 0.010)):
            ply(p, [(x0, b + y0), (x1, b + y0), (x1, b + y1), (x0, b + y1)], (0.55, 0.56, 0.58), 2, "steel")
        ply(p, [(-q, b), (q, b), (q, b + 0.016), (0.026, b + 0.011), (0.018, b + 0.018), (0.008, b + 0.010), (-0.006, b + 0.013), (-0.016, b + 0.009), (-0.028, b + 0.020), (-q, b + 0.012)], (0.92, 0.98, 1.0), 3, "frost")
        for j, l in enumerate((0.014, 0.008, 0.017, 0.007, 0.012)):
            x = -0.026 + j * 0.013
            ply(p, [(x - 0.0035, b + 0.074), (x, b + 0.074 - l), (x + 0.0035, b + 0.074)], (0.92, 0.98, 1.0), 3, "frost")
        ply(p, oval(0, b + 0.040, 0.0265, n=18), (0.42, 0.62, 0.74), 1, "frost")
        ply(p, oval(0, b + 0.040, 0.0175, n=16), (0.012, 0.10, 0.16), 2, "glow")
        spiral = [((0.0125 - 0.0100 * t) * math.cos(t * 8), b + 0.040 + (0.0125 - 0.0100 * t) * math.sin(t * 8), 0.0085) for t in (j / 14 for j in range(15))]
        p.tube(spiral, 0.0020, "glow", sides=4, bend=0, tint=(0.10, 0.34, 0.40))
    elif k == 3:
        footing(p, b)
        ply(p, [(-0.036, b), (0.036, b), (0.038, b + 0.026), (-0.038, b + 0.026)], (0.55, 0.32, 0.18), 1, "wood")
        ply(p, [(-0.035, b + 0.024), (0.035, b + 0.024), (0.030, b + 0.030), (-0.030, b + 0.030)], (0.16, 0.10, 0.07))
        for x, tall, lean, c in ((-0.022, 0.044, -0.006, (0.34, 0.50, 0.22)), (0.002, 0.062, 0.002, (0.22, 0.40, 0.18)), (0.024, 0.040, 0.007, (0.42, 0.56, 0.24))):
            y = b + 0.024
            ply(p, [(x - 0.0014, y), (x + 0.0014, y), (x + lean + 0.0011, y + tall), (x + lean - 0.0011, y + tall)], (0.24, 0.36, 0.14))
            n = 3 if tall > 0.05 else 2
            for j in range(n):
                t = 0.30 + 0.45 * j / max(1, n - 1)
                for s in (-1, 1):
                    cx, cy = x + lean * t, y + tall * t + (0.004 if s > 0 else 0)
                    l = 0.0185 - 0.0035 * j
                    ply(p, [(cx, cy), (cx + s * l * 0.35, cy + 0.0005), (cx + s * l * 0.85, cy + l * 0.38), (cx + s * l, cy + l * 0.75), (cx + s * l * 0.55, cy + l * 0.62), (cx + s * l * 0.15, cy + l * 0.32)][::s], c, 0 if s < 0 else 1)
            tx, ty = x + lean, y + tall
            if tall > 0.05:
                for j in range(5):
                    a = 90 + 72 * j
                    ply(p, oval(tx + 0.0052 * math.cos(math.radians(a)), ty + 0.002 + 0.0052 * math.sin(math.radians(a)), 0.0042, n=7), cream, 1)
                ply(p, oval(tx, ty + 0.002, 0.0034, n=8), (0.90, 0.66, 0.20), 2)
            else:
                ply(p, [(tx, ty - 0.004), (tx + 0.006, ty + 0.004), (tx, ty + 0.014), (tx - 0.006, ty + 0.004)], c, 1)
        ply(p, [(-0.003, b + 0.048), (0.0075, b + 0.048), (0.0075, b + 0.054), (-0.003, b + 0.054)], red, 2)
        ply(p, [(0.0030, b + 0.050), (0.0080, b + 0.050), (0.0095, b + 0.036), (0.0045, b + 0.036)], red, 2)
        for s in (-1, 1):
            p.tube([(s * 0.036, b + 0.006, 0.001), (s * 0.041, b + 0.046, 0.001), (s * 0.034, b + 0.060, 0.001)], 0.0018, "wood_pale", sides=5, bend=0.012)
    elif k == 4:
        b = 0.024
        footing(p, b, 0.044)
        c = b + 0.026
        ply(p, [(-0.074, c - 0.020), (0.068, c - 0.024), (0.080, c - 0.014), (0.072, c - 0.008), (0.086, c + 0.004), (0.070, c + 0.010), (0.076, c + 0.022), (0.030, c + 0.026), (-0.030, c + 0.022), (-0.074, c + 0.016)], dark)
        blades = []
        for j in range(3):
            a = math.radians(90 + 120 * j)
            u, v = (math.cos(a), math.sin(a)), (-math.sin(a), math.cos(a))
            ply(p, [(-0.074 + u[0] * t * 0.034 + v[0] * w * 0.013, c + u[1] * t * 0.034 + v[1] * w * 0.013) for t, w in ((0.1, -0.3), (0.55, -0.9), (0.95, -0.5), (1.0, 0.2), (0.75, 0.8), (0.3, 0.4))], (0.85, 0.62, 0.28), 1, "brass")
        ply(p, oval(-0.074, c, 0.008), (1, 1, 1), 2, "brass")
        girder_ = [(-0.058, c - 0.022), (0.070, c - 0.024), (0.076, c - 0.017), (0.068, c - 0.010), (-0.058, c - 0.008)]
        ply(p, girder_, cream, 1)
        for j in range(6):
            ply(p, oval(-0.046 + j * 0.021, c - 0.0155, 0.0042, n=8), dark, 2)
        ply(p, [(-0.052, c - 0.004), (0.078, c - 0.003), (0.082, c + 0.004), (0.074, c + 0.006), (-0.052, c + 0.005)], (0.55, 0.28, 0.18), 1, "copper")
        ply(p, [(-0.040, c - 0.004), (0.030, c - 0.006), (0.036, c + 0.004), (0.028, c + 0.012), (0.034, c + 0.024), (-0.030, c + 0.026), (-0.044, c + 0.016), (-0.036, c + 0.006)], red, 2)
        ply(p, oval(-0.004, c + 0.010, 0.0095), (1, 1, 1), 3, "brass")
        ply(p, oval(-0.004, c + 0.010, 0.0065), (0.10, 0.14, 0.18), 4)
        for x in (-0.050, 0.050):
            for j in range(3):
                xx = x + (j - 1) * 0.0045
                ply(p, [(xx - 0.0017, c - 0.027), (xx + 0.0017, c - 0.027), (xx + 0.0017, c + 0.027), (xx - 0.0017, c + 0.027)], (0.80, 0.68, 0.48), 3, "cotton", bevel=0)
            knot(p, (x, c + 0.006, 0.013), 0.0017, 0.009, tint=(0.80, 0.68, 0.48))
    else:
        b = 0.024
        footing(p, b, 0.044)
        gold, shade_, light = (0.80, 0.56, 0.17), (0.50, 0.32, 0.10), (0.92, 0.74, 0.34)
        c = b + 0.020
        ply(p, [(-0.090, b), (0.090, b), (0.090, b + 0.005), (-0.090, b + 0.005)], (0.60, 0.36, 0.20), 1, "wood")
        # Hat, head, belly, robe, feet, plinth: lying down, nose to the sky.
        fig = [(-0.082, c - 0.006), (-0.086, c + 0.002), (-0.080, c + 0.010), (-0.066, c + 0.014), (-0.064, c + 0.018), (-0.058, c + 0.018), (-0.054, c + 0.016), (-0.048, c + 0.019), (-0.044, c + 0.027), (-0.039, c + 0.024), (-0.036, c + 0.016), (-0.026, c + 0.008),
               (-0.018, c + 0.014), (0.000, c + 0.024), (0.016, c + 0.020), (0.030, c + 0.011), (0.050, c + 0.009), (0.053, c + 0.023), (0.060, c + 0.024), (0.063, c + 0.010), (0.066, c + 0.022), (0.082, c + 0.022), (0.082, c - 0.014), (-0.030, c - 0.014), (-0.036, c - 0.010), (-0.062, c - 0.010)]
        ply(p, fig, gold, 0)
        ply(p, [(-0.062, c - 0.008), (-0.058, c - 0.008), (-0.056, c + 0.015), (-0.061, c + 0.016)], shade_, 1)
        ply(p, [(-0.074, c - 0.006), (-0.071, c - 0.007), (-0.069, c + 0.011), (-0.073, c + 0.010)], shade_, 1)
        ply(p, oval(-0.047, c + 0.0125, 0.0036, 0.0036, n=9), cream, 1)
        ply(p, oval(-0.047, c + 0.0140, 0.0018, 0.0018, n=7), dark, 2)
        ply(p, [(-0.039, c + 0.016), (-0.034, c + 0.013), (-0.033, c + 0.004), (-0.030, c - 0.003), (-0.034, c - 0.001), (-0.037, c + 0.006), (-0.040, c + 0.010)], dark, 1)
        ply(p, [(-0.022, c - 0.008), (0.012, c - 0.006), (0.018, c + 0.012), (0.006, c + 0.019), (-0.002, c + 0.017), (0.008, c + 0.009), (0.004, c + 0.001), (-0.020, c + 0.000)], light, 1)
        ply(p, [(0.066, c - 0.014), (0.082, c - 0.014), (0.082, c + 0.022), (0.066, c + 0.022)], shade_, 1)
        ply(p, [(0.071, c - 0.012), (0.077, c - 0.012), (0.077, c + 0.020), (0.071, c + 0.020)], light, 2)
        ply(p, [(0.020, b + 0.003), (0.026, b + 0.003), (0.0245, c + 0.0165), (0.019, c + 0.0190)], (0.42, 0.26, 0.16), 2, "leather")
        ply(p, [(-0.066, c - 0.015), (-0.030, c - 0.015), (-0.028, c - 0.009), (-0.066, c - 0.009)], (1.1, 1, 1), 2, "velvet")
        p.tube([(0.003, c + 0.017, 0.004), (-0.004, c + 0.030, 0.005), (-0.010, c + 0.036, 0.005)], 0.0011, "leaf", sides=4, bend=0.01)
        for j in range(5):
            a = math.radians(72 * j)
            ply(p, oval(-0.0115 + 0.0035 * math.cos(a), c + 0.0375 + 0.0035 * math.sin(a), 0.0028, n=6), cream, 2)
        ply(p, oval(-0.0115, c + 0.0375, 0.0022, n=6), (0.90, 0.66, 0.20), 3)
    return done(p, 0.03, 0.6, 20)


# ==== For the scale: one crate, one thing worth having =============================================================


def token_crate():
    """Brass, 12 cm, sat in the dish by its feet and tied to nothing: the ring is for lifting it out."""
    p = Part("Balance crate", 900)
    h = 0.046
    for sx in (-1, 1):
        for sz in (-1, 1):
            p.box((sx * (h - 0.004), -0.012, sz * (h - 0.004)), (0.014, 0.092, 0.014), "brass", bevel=0.003, grain=1)
            p.ball((sx * (h - 0.004), 0.037, sz * (h - 0.004)), 0.0072, "brass", detail=1, smooth=70)
    p.box((0, -0.014, 0), (2 * h - 0.014, 0.076, 2 * h - 0.014), "iron", bevel=0)
    for f in range(4):
        with p.at((0, 0, 0), (0, 90 * f, 0)):
            for k in range(3):
                p.box((0, -0.040 + k * 0.0265, h - 0.002), (2 * h - 0.004, 0.022, 0.006), "brass", bevel=0.002, grain=0, turn=(0, 0, (-1.5, 1.0, 0.0)[k]))
                for s in (-1, 1):
                    nail(p, (s * (h - 0.006), -0.040 + k * 0.0265, h + 0.001), (0, 0, 1), "steel", 0.0032)
            if f % 2 == 0:
                p.box((0, -0.013, h + 0.002), (0.108, 0.010, 0.004), "brass", turn=(0, 0, 38), bevel=0.0015, grain=0)
    p.box((0, 0.026, 0), (2 * h - 0.006, 0.008, 2 * h - 0.006), "brass", bevel=0.003)
    p.lathe((0, 0.030, 0), [(0, 0), (0.012, 0), (0.008, 0.006), (0, 0.008)], "steel", sides=8, bevel=0)
    p.tube([(0.013 * math.cos(t), 0.049 + 0.013 * math.sin(t), 0) for t in (k * math.pi / 6 for k in range(12))], 0.0030, "steel", sides=6, bend=0, closed=True)
    return done(p, 0.04, 0.7, 24)


def token_prize():
    """A gilt star on a cushion. Nobody has ever been asked to say what it is a prize for."""
    p = Part("Balance prize", 901)
    cushion(p, (0, -0.046, 0), (0.046, 0.016, 0.046), "velvet", (1.3, 1.1, 1.1))
    p.lathe((0, -0.034, 0), [(0.0, 0.0), (0.020, 0.0), (0.021, 0.004), (0.010, 0.009), (0.007, 0.018), (0, 0.018)], "brass", sides=10, bevel=0)
    star = []
    for k in range(16):
        a = math.radians(90 + 22.5 * k)
        rr = (0.040 if k % 4 == 0 else 0.030) if k % 2 == 0 else 0.0165
        star.append((rr * math.cos(a), 0.018 + rr * math.sin(a)))
    b = bmesh.new()
    ring_ = [b.verts.new((x, y, 0)) for x, y in star]
    for z in (0.011, -0.011):
        tip = b.verts.new((0, 0.018, z))
        for k in range(16):
            f = (ring_[k], ring_[(k + 1) % 16], tip)
            b.faces.new(f if z > 0 else tuple(reversed(f)))
    p.add(b, "gilt", bevel=0, smooth=5, tint=(1.0, 0.98, 0.92))
    for z in (1, -1):
        p.ball((0, 0.018, z * 0.0095), 0.0082, "enamel_red", squash=(1, 1, 0.6), detail=1, smooth=20)
    return done(p, 0.04, 0.7, 24)


# ==== The list =====================================================================================


def good(body, scuffed, ruined, i, whole=None, heart=None, reach=0.10):
    """Body and its overlays, shaded. The overlays follow the body's own surface."""
    b = body(i)
    out = {"Body": b}
    if whole:
        out["Whole"] = whole(i)
    if heart:
        out["Heart"] = heart(i)
    skin = Skin(b)
    out["Scuffed"], out["Ruined"] = scuffed(i, skin), ruined(i, skin)
    for key, part in out.items():
        if key != "Heart":
            done(part, reach, others=[] if key == "Body" else [b])
        else:
            done(part, 0.02, 0.3)
    return out


PARTS, PIVOTS = {}, {}
for _i in (0, 1):
    PARTS[f"Rations {_i}"] = lambda i=_i: good(rations, rations_scuffed, rations_ruined, i)
    PARTS[f"Gas {_i}"] = lambda i=_i: good(gas, gas_scuffed, gas_ruined, i)
    PARTS[f"Cryo {_i}"] = lambda i=_i: good(cryo, cryo_scuffed, cryo_ruined, i, heart=sleeper)
    PARTS[f"Seedlings {_i}"] = lambda i=_i: good(seedlings, seedlings_scuffed, seedlings_ruined, i, whole=greenery)
    PARTS[f"Scrap {_i}"] = lambda i=_i: good(scrap, scrap_scuffed, scrap_ruined, i)
    PARTS[f"Idol {_i}"] = lambda i=_i: good(idol, idol_scuffed, idol_ruined, i, whole=nose)

KINDS = ("Rations", "Gas", "Cryo", "Seedlings", "Scrap", "Idol")
for _i in range(4):
    PARTS[f"Prize {_i}"] = lambda i=_i: prize(i)
    PARTS[f"Gap {_i}"] = lambda i=_i: gap(i)
for _k, _name in enumerate(KINDS):
    PARTS[f"Puppet {_name}"] = lambda k=_k: puppet(k)
PARTS["Balance crate"], PARTS["Balance prize"] = token_crate, token_prize
PIVOTS = {name: (0.0, 0.0, 0.0) for name in PARTS}
