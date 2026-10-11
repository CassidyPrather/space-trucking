"""Shrink pictures for the game: box-filter each PNG down to an edge.

Run by `cargo xtask art resolve` as

    blender --background --factory-startup --python shrink_png.py -- <jobs file>

with one `source|destination|edge` per line of the jobs file. Each source
is halved, by averaging two-by-two blocks of texels in the bytes it was
stored as, until its longer side is at most `edge` — exactly what
`guise::shrink` does to a colourway in the cabin, so a shrunk atlas and a
shrunk skin agree texel for texel. The destination is written beside
and renamed, so a run that dies half way leaves no truncated picture
under a name that says it is whole.

A source whose sides do not halve evenly that far is resized by
Blender's own scaler instead, and says so. A source already at the edge
or under it is copied.

Blender, because it is the one program on an art machine that already
decodes and encodes PNG: the resolver has no dependencies, and an
inflate written for it would be a second PNG reader to trust.
"""

import os
import shutil
import sys

import bpy
import numpy


def say(text):
    print("shrink_png: " + text, file=sys.stderr)


def shrink(source, destination, edge):
    image = bpy.data.images.load(source, check_existing=False)
    width, height = image.size
    if width == 0 or height == 0:
        raise RuntimeError("not a picture Blender can read: " + source)
    factor = 1
    while max(width, height) // factor > edge:
        factor *= 2
    partial = destination + ".partial"
    if factor == 1:
        bpy.data.images.remove(image)
        shutil.copyfile(source, partial)
        os.replace(partial, destination)
        return (width, height)
    alpha = image.depth in (32, 64, 128)
    new_width, new_height = width // factor, height // factor
    if width % factor == 0 and height % factor == 0:
        pixels = numpy.empty(width * height * 4, dtype=numpy.float32)
        image.pixels.foreach_get(pixels)
        # Bytes again, so the average is the cabin's: integers in the
        # stored encoding, rounded half up.
        stored = numpy.rint(pixels * 255.0).astype(numpy.uint32)
        blocks = stored.reshape(new_height, factor, new_width, factor, 4)
        area = factor * factor
        averaged = (blocks.sum(axis=(1, 3)) + area // 2) // area
        small = bpy.data.images.new(
            "shrunk", new_width, new_height, alpha=alpha, float_buffer=False
        )
        small.colorspace_settings.name = image.colorspace_settings.name
        small.pixels.foreach_set((averaged.astype(numpy.float32) / 255.0).ravel())
    else:
        say(
            "%s is %dx%d, which does not halve evenly to %d; Blender's scaler did it"
            % (os.path.basename(source), width, height, edge)
        )
        image.scale(new_width, new_height)
        small = image
    small.filepath_raw = partial
    small.file_format = "PNG"
    small.save()
    os.replace(partial, destination)
    bpy.data.images.remove(small)
    if small is not image:
        bpy.data.images.remove(image)
    return (new_width, new_height)


def main():
    arguments = sys.argv[sys.argv.index("--") + 1 :]
    if len(arguments) != 1:
        say("usage: shrink_png.py -- <jobs file>")
        sys.exit(2)
    failed = 0
    with open(arguments[0], encoding="utf-8") as jobs:
        for number, line in enumerate(jobs, start=1):
            line = line.strip()
            if not line:
                continue
            source, destination, edge = line.split("|")
            try:
                width, height = shrink(source, destination, int(edge))
                print("shrunk %d %dx%d" % (number, width, height))
            except Exception as trouble:  # one bad picture is not every picture
                failed += 1
                print("trouble %d %s" % (number, trouble))
    sys.exit(1 if failed else 0)


main()
