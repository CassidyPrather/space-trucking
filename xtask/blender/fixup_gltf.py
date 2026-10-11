"""Convert one mesh exactly as fbx_to_gltf.py does, with fixups first.

Run by `cargo xtask art resolve` in place of fbx_to_gltf.py, with the
same arguments, for an asset whose manifest table asks for fixups; they
arrive as JSON in `$ART_FIXUPS`:

    {"unletter": [[u0, v0, u1, v1, u, v], [u0, v0, u1, v1]], "drop": ["node"], "glow": 4}

`unletter`: every face whose texture coordinates ALL lie inside the
rectangle — fractions of the picture, v counted down from its top edge as
the PNG is read — has each coordinate moved to the point (u, v): the face
keeps its shape and wears one swatch of plain colour. A row of four
numbers deletes those faces instead; a row of eight stretches them into
the second rectangle, so a picture loses the word along its edge.
`unletter_on`, when present, names per row the picture (file name, no
extension) or the object whose faces the row is about; "" for every face.
`drop`: mesh objects removed by name. `glow`: the Emission Strength of
every material whose emission is fed by an image, which the glTF
exporter writes as `KHR_materials_emissive_strength` — a neon at the
pack's own strength one reads as paint.

A separate script rather than an edit to fbx_to_gltf.py, because that
script's digest is in the name of every converted file: changing it
converts all nine hundred again. This one imports it, wraps its export,
and runs its `main`, so a fixed asset converts exactly as it would have
and then has its lettering taken off just before the file is written.
"""

import json
import os
import sys

import bmesh
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fbx_to_gltf  # noqa: E402

EPSILON = 1e-4


def say(text):
    print("fbx_to_gltf: " + text, file=sys.stderr)


def inside(uv, rect):
    u0, v0, u1, v1 = rect
    # Blender counts v up from the bottom; the manifest counts it down.
    u, v = uv[0], 1.0 - uv[1]
    return u0 - EPSILON <= u <= u1 + EPSILON and v0 - EPSILON <= v <= v1 + EPSILON


def stem(path):
    return os.path.splitext(os.path.basename(path or ""))[0].lower()


def pictures(material):
    """The file names (no extension, lower case) of the images painting
    this material's Base Color: what an `unletter_on` names."""
    tree = getattr(material, "node_tree", None) if material is not None else None
    shader = fbx_to_gltf.principled(tree) if tree is not None else None
    if shader is None:
        return set()
    socket = shader.inputs.get("Base Color")
    found = set()
    for node, _ in fbx_to_gltf.feeders(tree, socket):
        image = node.image
        if image is not None:
            found.add(stem(image.filepath) or stem(image.name))
            found.add(stem(image.name))
    return found


def unletter(rows, on):
    seen = set()
    hits = [0] * len(rows)
    on = [stem(name) for name in on] if on else [""] * len(rows)
    for obj in fbx_to_gltf.mesh_objects():
        mesh = obj.data
        if mesh.name in seen or not mesh.uv_layers:
            continue
        seen.add(mesh.name)
        # A row may name the object instead of the picture: a table and the
        # wheel set in it can share one picture and want different rows.
        painted = [pictures(material) | {obj.name.lower()} for material in mesh.materials]
        # Out of edit mode by construction: a background import never
        # enters it, so bmesh.from_mesh reads the real data.
        work = bmesh.new()
        work.from_mesh(mesh)
        layer = work.loops.layers.uv[mesh.uv_layers[0].name]
        doomed = []
        for face in work.faces:
            wears = painted[face.material_index] if face.material_index < len(painted) else set()
            for number, row in enumerate(rows):
                if on[number] and on[number] not in wears:
                    continue
                rect = row[:4]
                if all(inside(loop[layer].uv, rect) for loop in face.loops):
                    hits[number] += 1
                    if len(row) == 6:
                        for loop in face.loops:
                            loop[layer].uv = (row[4], 1.0 - row[5])
                    elif len(row) == 8:
                        u0, v0, u1, v1, f0, g0, f1, g1 = row
                        for loop in face.loops:
                            u, v = loop[layer].uv[0], 1.0 - loop[layer].uv[1]
                            u = f0 + (u - u0) / (u1 - u0) * (f1 - f0)
                            v = g0 + (v - v0) / (v1 - v0) * (g1 - g0)
                            loop[layer].uv = (u, 1.0 - v)
                    else:
                        doomed.append(face)
                    break
        if doomed:
            bmesh.ops.delete(work, geom=doomed, context="FACES")
        work.to_mesh(mesh)
        work.free()
        mesh.update()
    for row, count in zip(rows, hits):
        if count == 0:
            say(f"unletter {row} matched no face; the rectangle is not where the mesh's words are")
        else:
            say(f"unletter {row}: {count} face(s)")


def drop(names):
    for name in names:
        obj = bpy.data.objects.get(name)
        if obj is None:
            present = ", ".join(sorted(o.name for o in fbx_to_gltf.mesh_objects()))
            raise SystemExit(f"drop names `{name}`, and the scene has no such object: {present}")
        bpy.data.objects.remove(obj, do_unlink=True)
        say(f"dropped {name}")


def glow(strength):
    lit = 0
    for material in bpy.data.materials:
        tree = getattr(material, "node_tree", None)
        shader = fbx_to_gltf.principled(tree) if tree is not None else None
        if shader is None:
            continue
        if not fbx_to_gltf.feeders(tree, fbx_to_gltf.emission_socket(shader)):
            continue
        socket = shader.inputs.get("Emission Strength")
        if socket is None or socket.is_linked:
            continue
        socket.default_value = strength
        lit += 1
    if lit == 0:
        say(f"glow {strength} found no material with an emissive image to turn up")
    else:
        say(f"glow {strength}: {lit} material(s)")


def apply(fixups):
    drop(fixups.get("drop", []))
    rows = fixups.get("unletter", [])
    if rows:
        unletter(rows, fixups.get("unletter_on"))
    if fixups.get("glow"):
        glow(float(fixups["glow"]))


def main():
    fixups = json.loads(os.environ.get("ART_FIXUPS") or "{}")
    export = fbx_to_gltf.export_glb

    def fixed_then_export(path):
        apply(fixups)
        export(path)

    fbx_to_gltf.export_glb = fixed_then_export
    fbx_to_gltf.main()


main()
