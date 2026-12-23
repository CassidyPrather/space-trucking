"""The toolbox every model in the ship is built with (Blender's Python, 5.0).

You write in the game's own axes and metres: x right, y up, z forward, the same
numbers as ShipLayout.cs. The kit turns them into Blender's when it exports.

A Part collects shapes. Each shape names a surface from textures.py. What makes a
box look like a thing instead of a box is done here, once, for all of them:

- edges are bevelled, and the bevel is marked worn, so paint chips where hands
  and boots would reach;
- grain runs along the long side, and no two boards share the same stretch of it;
- corners are darkened by how much of the sky they can see (`shade`).

Vertex colours carry it: RGB multiplies the surface, alpha says how worn it is.
"""

import math
import random

import bpy  # first: as a package it brings the others with it
import bmesh
from mathutils import Euler, Matrix, Vector
from mathutils.bvhtree import BVHTree

TEXEL = 128  # pixels to a metre

# What shows where a surface has worn through: linear colour, metal, smoothness.
WORN = {
    "enamel_green": ((0.30, 0.29, 0.27), 0.9, 0.55), "enamel_cream": ((0.30, 0.29, 0.27), 0.9, 0.55),
    "enamel_red": ((0.24, 0.20, 0.18), 0.9, 0.5), "enamel_blue": ((0.30, 0.29, 0.27), 0.9, 0.55),
    "steel": ((0.52, 0.52, 0.50), 1.0, 0.75), "iron": ((0.26, 0.26, 0.26), 0.95, 0.62),
    "brass": ((0.92, 0.70, 0.36), 1.0, 0.85), "copper": ((0.85, 0.45, 0.28), 1.0, 0.8),
    "gilt": ((1.0, 0.82, 0.42), 1.0, 0.9), "rust": ((0.35, 0.33, 0.31), 0.9, 0.5),
    "wood": ((0.33, 0.19, 0.11), 0.0, 0.4), "wood_dark": ((0.17, 0.095, 0.06), 0.0, 0.5),
    "wood_pale": ((0.72, 0.55, 0.36), 0.0, 0.35), "deck": ((0.42, 0.29, 0.19), 0.0, 0.4),
    "leather": ((0.42, 0.26, 0.16), 0.0, 0.4), "stone": ((0.40, 0.39, 0.38), 0.0, 0.3),
    "grating": ((0.52, 0.52, 0.50), 1.0, 0.7), "canvas": ((0.45, 0.40, 0.31), 0.0, 0.1),
}

# Game axes to Blender's. It mirrors, because Unity is left-handed.
TO_BLENDER = Matrix(((-1, 0, 0), (0, 0, -1), (0, 1, 0))).to_4x4()


def turned(degrees):
    """A rotation the way Unity applies Euler angles: z, then x, then y."""
    x, y, z = (math.radians(d) for d in degrees)
    return (Matrix.Rotation(y, 4, "Y") @ Matrix.Rotation(x, 4, "X") @ Matrix.Rotation(z, 4, "Z"))


def place(at=(0, 0, 0), turn=(0, 0, 0), scale=1.0):
    s = Matrix.Scale(scale, 4) if isinstance(scale, (int, float)) else Matrix.Diagonal((*scale, 1))
    return Matrix.Translation(Vector(at)) @ turned(turn) @ s


class Part:
    """One object in the game: many shapes, several surfaces, one mesh."""

    def __init__(self, name, seed=None):
        self.name = name
        self.random = random.Random(seed if seed is not None else name)
        self.bm = bmesh.new()
        self.uv = self.bm.loops.layers.uv.new("UVMap")
        self.colour = self.bm.loops.layers.float_color.new("Col")
        self.surfaces = []
        self.origin = Matrix.Identity(4)

    # ---- Placing groups -----------------------------------------------------------

    def at(self, at=(0, 0, 0), turn=(0, 0, 0), scale=1.0):
        """`with part.at(...):` builds everything inside in that frame."""
        return _Frame(self, place(at, turn, scale))

    # ---- Taking in a shape ----------------------------------------------------------

    def _index(self, surface):
        if surface not in self.surfaces:
            self.surfaces.append(surface)
        return self.surfaces.index(surface)

    def add(self, shape, surface, tint=(1, 1, 1), bevel=0.006, segments=1, wear=0.52, grain=None,
            smooth=50, m=None, keep_uv=False, base_wear=0.0):
        """Bevel, wear, wrap and shade `shape` (a bmesh, which it uses up), then keep it."""
        if bevel > 0:
            shape.normal_update()
            limit = math.radians(35)
            sharp = [e for e in shape.edges if len(e.link_faces) == 2 and e.calc_face_angle(0) > limit]
            if sharp:
                before = set(shape.faces)
                made = bmesh.ops.bevel(shape, geom=sharp, offset=bevel, segments=segments, profile=0.6,
                                       affect="EDGES", clamp_overlap=True, material=-1)
                edges = set(made["faces"])
            else:
                edges = set()
        else:
            edges = set()
        shape.normal_update()

        co = [v.co for v in shape.verts]
        low = Vector([min(c[i] for c in co) for i in range(3)])
        high = Vector([max(c[i] for c in co) for i in range(3)])
        size = high - low
        long_axis = grain if grain is not None else max(range(3), key=lambda i: size[i])
        shift = Vector([self.random.randrange(TEXEL) / TEXEL for _ in range(3)])
        uv_in = shape.loops.layers.uv.active if keep_uv else None

        matrix = self.origin @ (m if m is not None else Matrix.Identity(4))
        flip = matrix.determinant() < 0
        index = self._index(surface)
        wobble = 1.0 + self.random.uniform(-0.07, 0.07)
        verts = {v: self.bm.verts.new(matrix @ v.co) for v in shape.verts}
        limit = math.radians(smooth)
        for face in shape.faces:
            corners = list(face.loops)
            order = list(reversed(corners)) if flip else corners
            try:
                new = self.bm.faces.new([verts[l.vert] for l in order])
            except ValueError:
                continue
            new.material_index = index
            new.smooth = True
            n = face.normal
            axis = max(range(3), key=lambda i: abs(n[i]))
            others = [i for i in range(3) if i != axis]
            if long_axis in others:
                u, v = long_axis, [i for i in others if i != long_axis][0]
            else:
                u, v = others
            worn = face in edges
            for loop, source in zip(new.loops, order):
                p = source.vert.co
                loop[self.uv].uv = source[uv_in].uv if uv_in else (p[u] + shift[u], p[v] + shift[v])
                loop[self.colour] = (tint[0] * wobble, tint[1] * wobble, tint[2] * wobble,
                                     min(1.0, base_wear + (wear if worn else 0.0)))
        for edge in shape.edges:
            if len(edge.link_faces) == 2 and edge.calc_face_angle(0) > limit:
                kept = self.bm.edges.get((verts[edge.verts[0]], verts[edge.verts[1]]))
                if kept:
                    kept.smooth = False
        shape.free()

    # ---- Shapes ---------------------------------------------------------------------

    def box(self, at, size, surface, turn=(0, 0, 0), **how):
        b = bmesh.new()
        bmesh.ops.create_cube(b, size=1.0)
        bmesh.ops.scale(b, vec=Vector(size), verts=b.verts)
        how.setdefault("bevel", min(0.008, min(size) * 0.22))
        self.add(b, surface, m=place(at, turn), **how)

    def rod(self, at, radius, length, surface, axis="y", sides=12, top=None, turn=(0, 0, 0), **how):
        """A cylinder, or a cone when `top` is another radius."""
        b = bmesh.new()
        bmesh.ops.create_cone(b, cap_ends=True, segments=sides, radius1=radius,
                              radius2=radius if top is None else top, depth=length)
        lie = {"x": Matrix.Rotation(math.pi / 2, 4, "Y"), "y": Matrix.Rotation(-math.pi / 2, 4, "X"),
               "z": Matrix.Identity(4)}[axis]
        bmesh.ops.transform(b, matrix=lie, verts=b.verts)
        how.setdefault("bevel", min(0.005, radius * 0.25, length * 0.25))
        how.setdefault("smooth", 50)
        how.setdefault("grain", "xyz".index(axis))
        self.add(b, surface, m=place(at, turn), **how)

    def ball(self, at, radius, surface, squash=(1, 1, 1), detail=2, turn=(0, 0, 0), **how):
        b = bmesh.new()
        bmesh.ops.create_icosphere(b, subdivisions=detail, radius=radius)
        bmesh.ops.scale(b, vec=Vector(squash), verts=b.verts)
        how.setdefault("bevel", 0)
        how.setdefault("smooth", 80)
        self.add(b, surface, m=place(at, turn), **how)

    def lathe(self, at, profile, surface, sides=16, turn=(0, 0, 0), arc=360, **how):
        """Spin (radius, height) points about the upright axis."""
        b = bmesh.new()
        full = arc >= 360
        steps = sides if full else sides + 1
        rings = []
        for r, h in profile:
            if r < 1e-5:
                rings.append([b.verts.new((0, h, 0))])
            else:
                rings.append([b.verts.new((r * math.sin(math.radians(arc) * i / sides), h,
                                           r * math.cos(math.radians(arc) * i / sides))) for i in range(steps)])
        for low, high in zip(rings, rings[1:]):
            for i in range(sides):
                j = (i + 1) % steps
                a = [low[i % len(low)], low[j % len(low)], high[j % len(high)], high[i % len(high)]]
                ring = []
                for v in a:
                    if v not in ring:
                        ring.append(v)
                if len(ring) > 2:
                    b.faces.new(ring)
        bmesh.ops.recalc_face_normals(b, faces=b.faces)
        how.setdefault("bevel", 0.003)
        how.setdefault("smooth", 40)
        how.setdefault("grain", 0)
        self.add(b, surface, m=place(at, turn), **how)

    def tube(self, points, radius, surface, sides=8, bend=0.06, steps=4, closed=False, **how):
        """A pipe or cable through the points, its corners rounded by `bend`."""
        path = rounded([Vector(p) for p in points], bend, steps, closed)
        b = bmesh.new()
        rings = []
        up = None
        count = len(path)
        for i, p in enumerate(path):
            before = path[i - 1] if i or closed else p
            after = path[(i + 1) % count] if i + 1 < count or closed else p
            along = (after - before).normalized()
            if up is None:
                up = along.orthogonal().normalized()
            side = along.cross(up)
            if side.length < 1e-4:
                side = along.orthogonal()
            side.normalize()
            up = side.cross(along).normalized()
            r = radius(i / max(1, count - 1)) if callable(radius) else radius
            rings.append([b.verts.new(p + (side * math.cos(t) + up * math.sin(t)) * r)
                          for t in (2 * math.pi * k / sides for k in range(sides))])
        pairs = list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else [])
        for low, high in pairs:
            for k in range(sides):
                b.faces.new((low[k], low[(k + 1) % sides], high[(k + 1) % sides], high[k]))
        if not closed:
            b.faces.new(list(reversed(rings[0])))
            b.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(b, faces=b.faces)
        how.setdefault("bevel", 0)
        how.setdefault("smooth", 60)
        self.add(b, surface, **how)

    def slab(self, outline, thick, surface, at=(0, 0, 0), turn=(0, 0, 0), holes=(), **how):
        """A flat piece cut to an outline of (x, y) points, `thick` along z, facing -z."""
        b = bmesh.new()
        loops = [outline, *holes]
        edges = []
        for loop in loops:
            ring = [b.verts.new((x, y, 0)) for x, y in loop]
            edges += [b.edges.new((ring[i], ring[(i + 1) % len(ring)])) for i in range(len(ring))]
        bmesh.ops.triangle_fill(b, use_beauty=True, use_dissolve=False, edges=edges)
        bmesh.ops.dissolve_limit(b, angle_limit=0.01, verts=b.verts, edges=b.edges)
        for f in b.faces:
            if f.normal.z > 0:
                f.normal_flip()
        out = bmesh.ops.extrude_face_region(b, geom=list(b.faces))
        bmesh.ops.translate(b, vec=(0, 0, thick), verts=[v for v in out["geom"] if isinstance(v, bmesh.types.BMVert)])
        bmesh.ops.recalc_face_normals(b, faces=b.faces)
        how.setdefault("bevel", min(0.006, thick * 0.2))
        self.add(b, surface, m=place(at, turn), **how)

    def rivets(self, points, normal, surface="steel", radius=0.012, sides=6, **how):
        n = Vector(normal).normalized()
        spin = Vector((0, 1, 0)).rotation_difference(n).to_matrix().to_4x4()
        for p in points:
            b = bmesh.new()
            bmesh.ops.create_cone(b, cap_ends=True, segments=sides, radius1=radius, radius2=radius * 0.55, depth=radius * 0.8)
            bmesh.ops.transform(b, matrix=Matrix.Rotation(-math.pi / 2, 4, "X"), verts=b.verts)
            turn = Matrix.Rotation(self.random.random() * 6, 4, "Y")
            self.add(b, surface, m=Matrix.Translation(Vector(p) + n * radius * 0.35) @ spin @ turn, bevel=0, smooth=30, **how)

    def screw(self, at, normal, surface="brass", radius=0.014):
        """A slotted screw head: a button and a dark groove, never turned alike."""
        n = Vector(normal).normalized()
        spin = Vector((0, 1, 0)).rotation_difference(n).to_matrix().to_4x4()
        spin = Matrix.Translation(Vector(at)) @ spin @ Matrix.Rotation(self.random.random() * 6, 4, "Y")
        b = bmesh.new()
        bmesh.ops.create_cone(b, cap_ends=True, segments=10, radius1=radius, radius2=radius * 0.8, depth=radius * 0.6)
        bmesh.ops.transform(b, matrix=Matrix.Rotation(-math.pi / 2, 4, "X"), verts=b.verts)
        self.add(b, surface, m=spin @ Matrix.Translation((0, radius * 0.3, 0)), bevel=0)
        b = bmesh.new()
        bmesh.ops.create_cube(b, size=1)
        bmesh.ops.scale(b, vec=(radius * 1.5, radius * 0.1, radius * 0.28), verts=b.verts)
        self.add(b, "iron", m=spin @ Matrix.Translation((0, radius * 0.6, 0)), bevel=0)

    # ---- Finishing --------------------------------------------------------------------

    def shade(self, reach=0.35, strength=0.75, rays=40, others=(), floor=None):
        """Darken what is tucked away. For things that move, which get no lightmap."""
        self.bm.normal_update()
        trees = [BVHTree.FromBMesh(self.bm)] + [BVHTree.FromBMesh(o.bm) for o in others]
        r = random.Random(3)
        ways = []
        for i in range(rays):
            h = (i + 0.5) / rays
            a = i * 2.399963
            s = math.sqrt(1 - h * h)
            ways.append(Vector((s * math.cos(a), h, s * math.sin(a))))
        seen = {}
        for face in self.bm.faces:
            for loop in face.loops:
                n = face.normal
                key = (loop.vert.index, round(n.x, 1), round(n.y, 1), round(n.z, 1))
                if key not in seen:
                    spin = Vector((0, 1, 0)).rotation_difference(n).to_matrix()
                    start = loop.vert.co + n * 0.004 + (face.calc_center_median() - loop.vert.co) * 0.04
                    blocked = weight = 0.0
                    for way in ways:
                        d = spin @ way
                        weight += way.y
                        near = reach
                        for tree in trees:
                            hit = tree.ray_cast(start, d, reach)
                            if hit[0] is not None:
                                near = min(near, hit[3])
                        if floor is not None and d.y < 0:
                            near = min(near, max(0, (start.y - floor) / -d.y))
                        blocked += way.y * (1 - near / reach) ** 0.5 if near < reach else 0
                    seen[key] = 1 - strength * blocked / weight
                c = loop[self.colour]
                loop[self.colour] = (c[0] * seen[key], c[1] * seen[key], c[2] * seen[key], c[3])

    def finish(self, collection=None, pivot=(0, 0, 0)):
        """Hand over a Blender object, turned into Blender's axes."""
        self.bm.verts.index_update()
        mesh = bpy.data.meshes.new(self.name)
        move = TO_BLENDER @ Matrix.Translation(-Vector(pivot))
        out = self.bm.copy()
        bmesh.ops.transform(out, matrix=move, verts=out.verts)
        bmesh.ops.reverse_faces(out, faces=out.faces)
        out.to_mesh(mesh)
        out.free()
        for surface in self.surfaces:
            mesh.materials.append(material(surface))
        thing = bpy.data.objects.new(self.name, mesh)
        thing.location = move_point(pivot)
        (collection or bpy.context.scene.collection).objects.link(thing)
        weigh = thing.modifiers.new("Weigh", "WEIGHTED_NORMAL")
        weigh.keep_sharp = True
        weigh.weight = 90
        thing["triangles"] = sum(len(p.vertices) - 2 for p in mesh.polygons)
        return thing


class _Frame:
    def __init__(self, part, matrix):
        self.part, self.matrix = part, matrix

    def __enter__(self):
        self.kept = self.part.origin
        self.part.origin = self.kept @ self.matrix
        return self.part

    def __exit__(self, *_):
        self.part.origin = self.kept


def move_point(p):
    return (TO_BLENDER @ Vector(p).to_4d()).to_3d()


def rounded(points, bend, steps, closed=False):
    if len(points) < 3 or bend <= 0:
        return points
    out = []
    count = len(points)
    for i, p in enumerate(points):
        if not closed and i in (0, count - 1):
            out.append(p)
            continue
        a, b = points[i - 1], points[(i + 1) % count]
        reach = min(bend, (a - p).length * 0.49, (b - p).length * 0.49)
        start, end = p + (a - p).normalized() * reach, p + (b - p).normalized() * reach
        for k in range(steps + 1):
            t = k / steps
            out.append(start * (1 - t) ** 2 + p * 2 * t * (1 - t) + end * t * t)
    return out


def arc(centre, radius, start, end, steps):
    """(x, y) points round a circle, degrees anticlockwise from +x."""
    return [(centre[0] + radius * math.cos(math.radians(start + (end - start) * i / steps)),
             centre[1] + radius * math.sin(math.radians(start + (end - start) * i / steps))) for i in range(steps + 1)]


def round_rect(cx, cy, w, h, r, steps=5):
    x, y = w / 2 - r, h / 2 - r
    out = []
    for sx, sy, a in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        out += arc((cx + sx * x, cy + sy * y), r, a, a + 90, steps)
    return out


# ---- Preview materials: the same sums the game's shader does --------------------------

TEXTURES = None
# Seen through: colour and how solid.
CLEAR = {"glass": (0.8, 0.95, 1.0, 0.10), "ice": (0.75, 0.92, 1.0, 0.75)}


def material(name):
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    m = bpy.data.materials.new(name)
    if TEXTURES is None:
        return m
    m.use_nodes = True
    if not (TEXTURES / f"{name}.png").exists() and name not in CLEAR:
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.02, 0.10, 0.04, 1)
        return m
    if name in CLEAR:
        see = m.node_tree.nodes["Principled BSDF"]
        see.inputs["Base Color"].default_value = CLEAR[name]
        see.inputs["Roughness"].default_value = 0.08
        see.inputs["Alpha"].default_value = CLEAR[name][3]
        return m
    t = m.node_tree
    n, link = t.nodes, t.links.new
    out = n["Principled BSDF"]

    def picture(suffix, data):
        node = n.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(str(TEXTURES / f"{name}{suffix}.png"), check_existing=True)
        node.image.colorspace_settings.name = "Non-Color" if data else "sRGB"
        node.image.alpha_mode = "CHANNEL_PACKED"
        node.interpolation = "Closest"
        return node

    colour, mask, normal = picture("", False), picture("_m", True), picture("_n", True)
    paint = n.new("ShaderNodeVertexColor")
    paint.layer_name = "Col"
    split = n.new("ShaderNodeSeparateColor")
    link(mask.outputs["Color"], split.inputs[0])
    # Worn where the corner's wear beats the picture's threshold.
    worn = n.new("ShaderNodeMath")
    worn.operation = "GREATER_THAN"
    link(paint.outputs["Alpha"], worn.inputs[0])
    link(split.outputs["Green"], worn.inputs[1])
    bare, metal, smooth = WORN.get(name, ((0.4, 0.4, 0.4), 0.0, 0.4))
    if name not in WORN:
        worn.inputs[1].default_value = 2
        t.links.remove(worn.inputs[1].links[0])

    def mix(a, b, kind="RGBA"):
        node = n.new("ShaderNodeMix")
        node.data_type = kind
        i = 6 if kind == "RGBA" else 2
        link(worn.outputs[0], node.inputs[0])
        link(a, node.inputs[i])
        node.inputs[i + 1].default_value = b
        return node.outputs[2 if kind == "RGBA" else 0]

    base = mix(colour.outputs["Color"], (*bare, 1))
    tint = n.new("ShaderNodeMix")
    tint.data_type, tint.blend_type = "RGBA", "MULTIPLY"
    tint.inputs[0].default_value = 1
    link(base, tint.inputs[6])
    link(paint.outputs["Color"], tint.inputs[7])
    link(tint.outputs[2], out.inputs["Base Color"])
    link(mix(split.outputs["Red"], metal, "FLOAT"), out.inputs["Metallic"])
    rough = n.new("ShaderNodeMath")
    rough.operation = "SUBTRACT"
    rough.inputs[0].default_value = 1
    link(mix(mask.outputs["Alpha"], smooth, "FLOAT"), rough.inputs[1])
    link(rough.outputs[0], out.inputs["Roughness"])
    bump = n.new("ShaderNodeNormalMap")
    bump.inputs["Strength"].default_value = 0.8
    link(normal.outputs["Color"], bump.inputs["Color"])
    link(bump.outputs[0], out.inputs["Normal"])
    if name == "glow":
        link(tint.outputs[2], out.inputs["Emission Color"])
        out.inputs["Emission Strength"].default_value = 4
    return m


# ---- Looking and leaving ---------------------------------------------------------------


def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def lamp(at, colour, watts, size=0.12, kind="POINT", aim=None):
    light = bpy.data.lights.new("Lamp", kind)
    light.energy, light.color = watts, colour
    if kind == "AREA":
        light.size = size
    else:
        light.shadow_soft_size = size
    thing = bpy.data.objects.new("Lamp", light)
    thing.location = move_point(at)
    if aim is not None:
        thing.rotation_euler = (move_point(aim) - thing.location).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(thing)
    return thing


def picture(path, eye, look, lens=22, size=(1200, 750), samples=48, sky=(0.01, 0.012, 0.02), strength=1.0, exposure=0.0):
    scene = bpy.context.scene
    camera = bpy.data.objects.get("Eye")
    if camera is None:
        camera = bpy.data.objects.new("Eye", bpy.data.cameras.new("Eye"))
        scene.collection.objects.link(camera)
    camera.data.lens, camera.data.sensor_width = lens, 36
    camera.data.clip_start = 0.01
    camera.location = move_point(eye)
    camera.rotation_euler = (move_point(look) - camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.cycles.sample_clamp_indirect = 4
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = exposure
    if scene.world is None:
        scene.world = bpy.data.worlds.new("Sky")
        scene.world.use_nodes = True
    back = scene.world.node_tree.nodes.get("Background")
    if back:
        back.inputs[0].default_value = (*sky, 1)
        back.inputs[1].default_value = strength
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def export(path, things):
    """One FBX, pivots where they were put, for Unity to import without a rotated root."""
    bpy.ops.object.select_all(action="DESELECT")
    for thing in things:
        thing.select_set(True)
    bpy.ops.export_scene.fbx(filepath=str(path), use_selection=True, apply_unit_scale=True,
                             apply_scale_options="FBX_SCALE_ALL", axis_forward="-Z", axis_up="Y",
                             bake_space_transform=True, use_mesh_modifiers=True, mesh_smooth_type="OFF",
                             use_tspace=False, colors_type="LINEAR", add_leaf_bones=False, bake_anim=False,
                             object_types={"MESH", "EMPTY"}, use_custom_props=False)
