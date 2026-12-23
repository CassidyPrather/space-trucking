"""Bakes the light of one room into one picture.

Every room is baked by itself, because two of them stand in the same place in the
game (the quay and the trader's den both dock at the stern). The picture is light
falling on a white surface; the shader multiplies it with the surface.

`unwrap` lays out a second set of UVs over all the parts of a room at once, giving
every part of the room the same number of pixels to the metre.
"""

import math

import bpy
import bmesh
import numpy as np
from mathutils import Vector

import kit


def laid(bm, group):
    """One chart laid flat. A rope or a ring fills little of its own box, so it is cut until it does."""
    faces = [bm.faces[i] for i in group]
    n = sum((f.normal * f.calc_area() for f in faces), Vector())
    n = n.normalized() if n.length > 1e-9 else faces[0].normal.copy()
    # Along the longest edge, so that long thin things lie straight and pack tight.
    edge = max((e for f in faces[:40] for e in f.edges), key=lambda e: e.calc_length())
    along = edge.verts[1].co - edge.verts[0].co
    u = along - n * along.dot(n)
    u = u.normalized() if u.length > 1e-6 else n.orthogonal().normalized()
    v = n.cross(u)
    pts = [l.vert.co for f in faces for l in f.loops]
    us, vs = [p.dot(u) for p in pts], [p.dot(v) for p in pts]
    w, h = max(us) - min(us), max(vs) - min(vs)
    if h > w:
        u, v, us, vs, w, h = v, -u, vs, [-a for a in us], h, w
    if len(group) > 1 and w * h > 0.0025 and sum(f.calc_area() for f in faces) < 0.42 * w * h:
        middle = (max(us) + min(us)) / 2
        left = [i for i in group if bm.faces[i].calc_center_median().dot(u) < middle]
        right = [i for i in group if i not in set(left)]
        if left and right:
            return laid(bm, left) + laid(bm, right)
    return [(group, (u, v), (min(us), min(vs)), (w, h))]


def charts(part, limit=0.55):
    """Groups of faces that look the same way, flattened: [(faces, axes, low, size)]."""
    bm = part.bm
    bm.faces.ensure_lookup_table()
    bm.faces.index_update()
    bm.normal_update()
    left = set(range(len(bm.faces)))
    order = sorted(left, key=lambda i: -bm.faces[i].calc_area())
    found = []
    for seed in order:
        if seed not in left:
            continue
        n = bm.faces[seed].normal.copy()
        if n.length < 0.5:
            left.discard(seed)
            found.append(([seed], (Vector((1, 0, 0)), Vector((0, 1, 0))), (0, 0), (0, 0)))
            continue
        group, edge = [], [seed]
        left.discard(seed)
        while edge:
            i = edge.pop()
            group.append(i)
            for e in bm.faces[i].edges:
                for f in e.link_faces:
                    if f.index in left and f.normal.dot(n) > limit:
                        left.discard(f.index)
                        edge.append(f.index)
        found += laid(bm, group)
    return found


HIDDEN = 8  # pixels, in the corner of every picture, that all the unseen faces share


def eyes_in(low, high, count, seed=1):
    """Places a head could be: evenly scattered in a box."""
    import random
    r = random.Random(seed)
    return [tuple(r.uniform(a, b) for a, b in zip(low, high)) for _ in range(count)]


def seen(parts, sheets, eyes):
    """For each part, which of its charts any of the eyes can see."""
    from mathutils.bvhtree import BVHTree
    verts, faces = [], []
    for part in parts:
        start = len(verts)
        part.bm.verts.index_update()
        verts += [v.co.copy() for v in part.bm.verts]
        clear = {i for i, name in enumerate(part.surfaces) if name in kit.CLEAR}
        faces += [[start + v.index for v in f.verts] for f in part.bm.faces if f.material_index not in clear]
    tree = BVHTree.FromPolygons(verts, faces)
    eyes = [Vector(e) for e in eyes]
    out = []
    for part, found in zip(parts, sheets):
        bm, answer = part.bm, []
        for group, *_ in found:
            big = sorted(group, key=lambda i: -bm.faces[i].calc_area())[:10]
            spots = []
            for i in big:
                f = bm.faces[i]
                mid = f.calc_center_median()
                spots.append((mid, f.normal))
                if f.calc_area() > 0.0004:
                    spots += [(mid.lerp(v.co, 0.9), f.normal) for v in f.verts]
            yes = False
            for eye in eyes:
                for at, normal in spots:
                    way = eye - at
                    if way.dot(normal) <= 0:
                        continue
                    far = way.length
                    if tree.ray_cast(at + normal * 0.002, way / far, far)[0] is None:
                        yes = True
                        break
                if yes:
                    break
            answer.append(yes)
        out.append(answer)
    return out


def unwrap(parts, size=2048, pad=2, weights=None, eyes=None):
    """Writes the layer "Bake" on every part. Returns pixels to the metre."""
    weights = weights or {}
    sheets = [charts(part) for part in parts]
    sight = seen(parts, sheets, eyes) if eyes else [[True] * len(found) for found in sheets]
    todo, unseen = [], []
    for part, found, visible in zip(parts, sheets, sight):
        glows = {i for i, name in enumerate(part.surfaces) if name == "glow"}
        for chart, yes in zip(found, visible):
            if yes and not all(part.bm.faces[i].material_index in glows for i in chart[0]):
                todo.append((part, chart, weights.get(part.name, 1.0)))
            else:
                unseen.append((part, chart))

    def pack(density):
        boxes = []
        for k, (part, chart, weight) in enumerate(todo):
            w, h = chart[3]
            pw, ph = max(1, math.ceil(w * density * weight)) + pad * 2, max(1, math.ceil(h * density * weight)) + pad * 2
            if pw > size or ph > size:
                return None
            boxes.append((ph, pw, k))
        boxes.sort(reverse=True)
        spots, x, y, row = {}, HIDDEN, 0, HIDDEN
        for ph, pw, k in boxes:
            if x + pw > size:
                x, y, row = 0, y + row, 0
            row = max(row, ph)
            if y + ph > size:
                return None
            spots[k] = (x, y)
            x += pw
        return spots

    low, high, best = 4.0, 400.0, None
    for _ in range(14):
        mid = math.sqrt(low * high)
        spots = pack(mid)
        if spots:
            best, low = (mid, spots), mid
        else:
            high = mid
    density, spots = best
    for part in parts:
        if "Bake" not in part.bm.loops.layers.uv:
            part.bm.loops.layers.uv.new("Bake")
    for k, (part, (group, (u, v), (u0, v0), _), weight) in enumerate(todo):
        layer = part.bm.loops.layers.uv["Bake"]
        part.bm.faces.ensure_lookup_table()
        x, y = spots[k]
        d = density * weight
        for i in group:
            for loop in part.bm.faces[i].loops:
                p = loop.vert.co
                loop[layer].uv = ((x + pad + 0.5 + (p.dot(u) - u0) * d) / size, (y + pad + 0.5 + (p.dot(v) - v0) * d) / size)
    for part, (group, *_) in unseen:
        layer = part.bm.loops.layers.uv["Bake"]
        for i in group:
            for loop in part.bm.faces[i].loops:
                loop[layer].uv = (HIDDEN / 2 / size, HIDDEN / 2 / size)
    print(f"unwrap: {len(todo)} charts and {len(unseen)} unseen, {density:.1f} pixels to the metre")
    return density


def bake(things, path, size=2048, samples=96, gain=1.0, knee=1.1):
    """Bakes what falls on `things` (Blender objects sharing one layout) and saves an EXR."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.max_bounces = 6
    scene.cycles.diffuse_bounces = 5
    scene.cycles.sample_clamp_indirect = 2.0
    scene.cycles.sample_clamp_direct = 0
    scene.cycles.caustics_reflective = scene.cycles.caustics_refractive = False
    target = bpy.data.images.new("Light", size, size, alpha=True, float_buffer=True)
    target.colorspace_settings.name = "Linear Rec.709"
    target.generated_color = (0, 0, 0, 0)
    for m in bpy.data.materials:
        if m.use_nodes:
            node = m.node_tree.nodes.new("ShaderNodeTexImage")
            node.name = "Bake target"
            node.image = target
            m.node_tree.nodes.active = node
            shine = m.node_tree.nodes.get("Principled BSDF")
            if shine and m.name == "glow":
                shine.inputs["Emission Strength"].default_value = 0.6
            # Metal has no colour of its own to light, and would bake black.
            for link in [k for k in m.node_tree.links if k.to_node == shine and k.to_socket.name == "Metallic"]:
                m.node_tree.links.remove(link)
            if shine:
                shine.inputs["Metallic"].default_value = 0
    bpy.ops.object.select_all(action="DESELECT")
    for thing in things:
        thing.select_set(True)
    bpy.context.view_layer.objects.active = things[0]
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, uv_layer="Bake", margin=0, use_clear=False)
    data = np.array(target.pixels[:], dtype=np.float32).reshape(size, size, 4)
    light, cover = data[..., :3], data[..., 3] > 0.5
    light = smooth(despeckle(light, cover), cover)
    light = spread(light, cover, 6)
    light *= gain
    # A soft shoulder: lamps don't burn out, corners keep their colour.
    peak = light.max(axis=2, keepdims=True)
    squeezed = np.where(peak > knee * 0.6, knee * 0.6 + (knee * 1.4) * (1 - np.exp(-(peak - knee * 0.6) / (knee * 1.4))), peak)
    light *= squeezed / np.maximum(peak, 1e-6)
    light[:HIDDEN, :HIDDEN] = light[cover].mean(axis=0) * 0.4
    out = np.dstack([light, np.ones((size, size), np.float32)])
    target.pixels[:] = out.ravel()
    target.update()
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.image_settings.color_depth = "16"
    scene.render.image_settings.exr_codec = "ZIP"
    target.save_render(str(path), scene=scene)
    for m in bpy.data.materials:
        if m.use_nodes and "Bake target" in m.node_tree.nodes:
            m.node_tree.nodes.remove(m.node_tree.nodes["Bake target"])
    print(f"bake: {path} mean {light[cover].mean():.3f} top {np.percentile(light[cover], 99):.3f}")
    return light, cover


def despeckle(light, cover, rounds=2):
    """Lone pixels that disagree with all their neighbours are bad luck, not light. Edges stay."""
    around = [(y, x) for y in (-1, 0, 1) for x in (-1, 0, 1)]
    for _ in range(rounds):
        base = light.mean(axis=2)
        near = np.stack([np.where(np.roll(cover, o, (0, 1)), np.roll(base, o, (0, 1)), np.nan) for o in around])
        with np.errstate(all="ignore"):
            middle = np.nanmedian(near, axis=0)
        middle = np.where(np.isfinite(middle), middle, base)
        wrong = cover & (np.abs(base - middle) > 0.18 * middle + 0.004)
        # Take the whole colour from the neighbour that sits in the middle.
        pick = np.nanargmin(np.where(np.isnan(near), np.inf, np.abs(near - middle)), axis=0)
        fixed = light.copy()
        for k, o in enumerate(around):
            here = wrong & (pick == k)
            fixed[here] = np.roll(light, o, (0, 1))[here]
        light = fixed
    return light


def smooth(light, cover, rounds=2):
    """Takes the grain out without smearing across charts or shadow edges."""
    for _ in range(rounds):
        total, weight = light.copy() * cover[..., None], cover.astype(np.float32)[..., None].copy()
        base = light.mean(axis=2)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)):
            other, near = np.roll(light, (dy, dx), (0, 1)), np.roll(cover, (dy, dx), (0, 1))
            gap = np.abs(np.roll(base, (dy, dx), (0, 1)) - base) / (base + 0.05)
            w = (near & cover) * np.exp(-(gap / 0.35) ** 2)
            total += other * w[..., None]
            weight += w[..., None]
        light = np.where(cover[..., None], total / np.maximum(weight, 1e-6), 0)
    return light


def spread(light, cover, rounds):
    """Fills the gaps between charts with their neighbours, so filtering finds light there."""
    cover = cover.copy()
    for _ in range(rounds):
        total, count = np.zeros_like(light), np.zeros(cover.shape, np.float32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            near = np.roll(cover, (dy, dx), (0, 1))
            total += np.roll(light, (dy, dx), (0, 1)) * near[..., None]
            count += near
        fill = ~cover & (count > 0)
        light[fill] = total[fill] / count[fill][..., None]
        cover |= fill
    return light


def proof(path, light, out):
    """The bake as a picture a person can look at."""
    from PIL import Image
    shown = np.clip(light, 0, 1) ** (1 / 2.2)
    Image.fromarray((shown[::-1] * 255).astype(np.uint8)).save(out)
