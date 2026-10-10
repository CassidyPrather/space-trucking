"""Convert one mesh exactly as fbx_to_gltf.py does, with fixups first.

Run by `cargo xtask art resolve` in place of fbx_to_gltf.py, with the
same arguments, for an asset whose manifest table asks for fixups; they
arrive as JSON in `$ART_FIXUPS`:

    {"unletter": [[u0, v0, u1, v1, u, v], [u0, v0, u1, v1]], "drop": ["node"]}

`unletter`: every face whose texture coordinates ALL lie inside the
rectangle — fractions of the picture, v counted down from its top edge as
the PNG is read — has each coordinate moved to the point (u, v): the face
keeps its shape and wears one swatch of plain colour. A row of four
numbers deletes those faces instead. `drop`: mesh objects removed by name.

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


def unletter(rows):
    seen = set()
    hits = [0] * len(rows)
    for obj in fbx_to_gltf.mesh_objects():
        mesh = obj.data
        if mesh.name in seen or not mesh.uv_layers:
            continue
        seen.add(mesh.name)
        # Out of edit mode by construction: a background import never
        # enters it, so bmesh.from_mesh reads the real data.
        work = bmesh.new()
        work.from_mesh(mesh)
        layer = work.loops.layers.uv[mesh.uv_layers[0].name]
        doomed = []
        for face in work.faces:
            for number, row in enumerate(rows):
                rect = row[:4]
                if all(inside(loop[layer].uv, rect) for loop in face.loops):
                    hits[number] += 1
                    if len(row) == 6:
                        for loop in face.loops:
                            loop[layer].uv = (row[4], 1.0 - row[5])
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


def apply(fixups):
    drop(fixups.get("drop", []))
    rows = fixups.get("unletter", [])
    if rows:
        unletter(rows)


def main():
    fixups = json.loads(os.environ.get("ART_FIXUPS") or "{}")
    export = fbx_to_gltf.export_glb

    def fixed_then_export(path):
        apply(fixups)
        export(path)

    fbx_to_gltf.export_glb = fixed_then_export
    fbx_to_gltf.main()


main()
