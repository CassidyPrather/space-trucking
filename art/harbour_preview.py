"""Pictures of the harbour without Unity: python art/harbour_preview.py <view> [out.png] [samples] [width]"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bpy  # noqa: E402
import kit  # noqa: E402
import harbour  # noqa: E402
from mathutils import Vector  # noqa: E402

TEXTURES = kit.TEXTURES = Path(__file__).parent.parent / "Packages/net.wirenook.space-trucking/Art/Textures"
WARM, COOL = (1.0, 0.66, 0.36), (0.50, 0.68, 1.0)
SIZE = (800, 500)


def sky(name="sky", strength=1.0):
    """The same picture the game shows, turned to Blender's idea of where its middle is."""
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new("Sky")
    scene.world.use_nodes = True
    t = scene.world.node_tree
    where, turn, picture = t.nodes.new("ShaderNodeTexCoord"), t.nodes.new("ShaderNodeMapping"), t.nodes.new("ShaderNodeTexEnvironment")
    picture.image = bpy.data.images.load(str(TEXTURES / f"{name}.png"))
    picture.interpolation = "Closest"
    turn.inputs["Rotation"].default_value = (0, 0, math.pi)
    t.links.new(where.outputs["Generated"], turn.inputs["Vector"])
    t.links.new(turn.outputs["Vector"], picture.inputs["Vector"])
    t.links.new(picture.outputs["Color"], t.nodes["Background"].inputs[0])


def build(names, at=None, quiet=False):
    """Make models; `at` is (where, turn, scale) for the ones the game places."""
    for name in names:
        made = harbour.PARTS[name]()
        parts = made if isinstance(made, dict) else {name: made}
        for key, part in parts.items():
            pivot = harbour.PIVOTS.get(key, (0, 0, 0)) if at is None else (0, 0, 0)
            if at is not None:
                import bmesh
                bmesh.ops.transform(part.bm, matrix=kit.place(*at), verts=part.bm.verts)
            thing = part.finish(pivot=pivot)
            if not quiet:
                print(f"{key:24s}{thing['triangles']:7d}")


def sun(power=2.2, colour=(1.0, 0.62, 0.34), up=9):
    light = bpy.data.lights.new("Sun", "SUN")
    light.energy, light.color, light.angle = power, colour, 0.03
    thing = bpy.data.objects.new("Sun", light)
    # From ahead (-z), low, a little to the left.
    way = Vector((0.18, -math.sin(math.radians(up)), math.cos(math.radians(up))))
    thing.rotation_euler = (kit.TO_BLENDER.to_3x3() @ way).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(thing)


def quay_lamps():
    kit.lamp((0.30, 2.05, 12.28), WARM, 100, 0.08)
    kit.lamp((-2.05, 1.98, 8.70), WARM, 24, 0.06)
    kit.lamp((2.45, 1.70, 10.25), WARM, 24, 0.06)
    kit.lamp((0, 2.95, 8.95), WARM, 45, 0.08)
    kit.lamp((6.55, -1.45, 9.75), WARM, 14, 0.06)
    kit.lamp((1.66, 0.42, 12.62), (1.0, 0.36, 0.10), 6, 0.06)


def shot(out, samples, eye, look, lens=20, exposure=0.8, **more):
    kit.picture(out, eye, look, lens=lens, samples=samples, size=SIZE, exposure=exposure, **more)


def cargo():
    """Stand-ins for the goods, at the places ShipLayout gives them. The game has its own."""
    p = kit.Part("Stand-in goods", 5)
    for i, z in enumerate(harbour.CRATE_Z):
        for y in (0.45, 1.02):
            p.box((-2.1, y, z), (0.40, 0.40, 0.40), ("wood", "enamel_red", "enamel_blue", "leaf")[i], bevel=0.02)
    for z in harbour.LONG_Z:
        for y in (0.42, 0.98):
            p.box((2.1, y, z), (0.34, 0.34, 1.30), "steel" if y < 0.5 else "stone", bevel=0.03)
    p.finish()


def inside():
    """The ship's own rooms, so the door has something behind it."""
    import ship
    for make in ship.CABIN + ship.BAY:
        make().finish()
    kit.lamp((0.0, 2.15, 1.7), WARM, 22, 0.10)
    kit.lamp((0.0, 2.15, 5.6), WARM, 26, 0.10)


def quay(out, samples, eye, look, lens=19, names=None):
    sky()
    build(names or harbour.HARBOUR)
    cargo()
    if look[2] < eye[2]:
        inside()
    sun()
    quay_lamps()
    shot(out, samples, eye, look, lens)


SHOTS = {
    "from_door": ((0.0, 1.6, 8.0), (0.0, 1.45, 13), 19), "from_end": ((0.35, 1.6, 12.6), (0.0, 1.75, 8), 19),
    "left": ((1.0, 1.6, 10.9), (-3.0, 1.15, 9.9), 19), "right": ((-1.2, 1.6, 10.0), (3.0, 1.2, 11.0), 19),
    "corner": ((-0.5, 1.6, 10.6), (2.1, 1.0, 13.2), 24), "stern": ((0.6, 1.6, 11.0), (0.0, 2.6, 8), 18), "sea": ((1.9, 1.7, 9.9), (9.0, -0.8, 13.5), 20),
    "head": ((0.5, 1.7, -1.2), (0.05, 1.9, -5), 26), "rest": ((-0.2, 1.6, 12.4), (0.3, 1.2, 8), 19),
    "supper": ((0.75, 1.25, 11.5), (1.85, 0.35, 12.8), 30), "stack": ((-0.6, 1.4, 11.3), (-2.1, 0.55, 12.8), 30), "name": ((0.3, 1.7, 9.6), (0.0, 2.65, 8.1), 28),
    "leaf": ((-0.6, 1.5, 9.4), (-1.45, 1.1, 8.1), 28), "rack": ((-0.9, 1.35, 9.3), (-2.4, 0.6, 10.2), 26), "ribs": ((0.9, 1.35, 11.9), (2.4, 0.6, 10.4), 26),
    "rower": ((2.25, 1.72, 10.55), (6.2, -2.0, 11.2), 28), "roof": ((-0.6, 1.3, 11.2), (0.5, 3.0, 12.6), 20), "prop": ((-1.7, 1.6, 9.1), (-2.8, 1.9, 7.8), 28), "floor": ((0.2, 1.5, 9.8), (-0.6, 0.0, 11.3), 26),
}


def tour(where, samples):
    """Several looks at one building of the quay: tour <name,name> [samples]. Saves /tmp/quay_<name>.png"""
    global CARGO
    CARGO = not where.startswith("-")
    names = where.lstrip("-").split(",")
    sky()
    build(harbour.HARBOUR, quiet=True)
    if CARGO:
        cargo()
    inside()
    sun()
    quay_lamps()
    for name in names:
        eye, look, lens = SHOTS[name]
        shot(f"/tmp/quay_{name}.png", samples, eye, look, lens)


def from_door(out, samples):
    quay(out, samples, (0.0, 1.6, 8.0), (0.0, 1.45, 13))


def from_end(out, samples):
    quay(out, samples, (0.35, 1.6, 12.6), (0.0, 1.75, 8))


def left(out, samples):
    quay(out, samples, (1.0, 1.6, 10.9), (-3.0, 1.15, 9.9))


def right(out, samples):
    quay(out, samples, (-1.2, 1.6, 10.0), (3.0, 1.2, 11.0))


def corner(out, samples):
    quay(out, samples, (-0.5, 1.6, 10.6), (2.1, 1.0, 13.2), 24)


def stern(out, samples):
    quay(out, samples, (0.6, 1.6, 11.0), (0.0, 2.6, 8), 18)


def bow(out, samples):
    """Through the bow window, with the ship's own front round it."""
    import ship
    sky()
    build(harbour.BOW + ["Harbour mouth", "Cloud sea", "Light streams"])
    for make in (ship.front, ship.dash):
        make().finish()
    sun()
    kit.lamp((0.1, 2.15, 1.5), WARM, 20, 0.10)
    kit.lamp((0.2, 2.2, -6.4), WARM, 14, 0.08)
    kit.lamp((0.0, 2.9, -5.1), WARM, 10, 0.08)
    shot(out, samples, (0.35, 1.58, 1.25), (0.5, 1.62, -2), 20)


def bay(out, samples):
    """Through the bay window, at the quay."""
    import ship
    sky()
    build(["Ship hull", "Junk", "Tug", "Gantry", "Gantry hook", "Cloud sea", "Light streams", "Harbour mouth", "Quay rails", "Rowing boat"])
    for make in (ship.shell, ship.backing, ship.ribs, ship.floor):
        make().finish()
    sun()
    kit.lamp((0.0, 2.15, 5.5), WARM, 24, 0.10)
    shot(out, samples, (-0.4, 1.6, 5.4), (3, 1.5, 5.6), 20)


def flight(out, samples, back=1, ahead=3, slide=0.0, eye=(-0.4, 1.6, 5.4), look=(3, 1.5, 5.6), lens=20, frame=True):
    import ship
    sky("sky_deep")
    for copy in range(-ahead, back + 1):
        for name, (x, y, z), turn, scale in harbour.FLIGHT_LOOP:
            build([name], at=((x, y, z + slide + copy * harbour.LOOP_LENGTH), turn, scale), quiet=True)
    if frame:
        build(["Ship hull"])
        for make in (ship.shell, ship.backing, ship.ribs, ship.floor):
            make().finish()
        kit.lamp((0.0, 2.15, 5.5), WARM, 24, 0.10)
    sun(1.2, (1.0, 0.70, 0.45), 14)
    kit.lamp((3, 9, 8), COOL, 900, 5, "AREA", aim=(9, 0, 8))
    shot(out, samples, eye, look, lens, 0.8)


def flight_bay(out, samples):
    flight(out, samples)


def loop(back, ahead):
    for copy in range(-ahead, back + 1):
        for name, (x, y, z), turn, scale in harbour.FLIGHT_LOOP:
            build([name], at=((x, y, z + copy * harbour.LOOP_LENGTH), turn, scale), quiet=True)


def flight_strip(out, samples):
    """What the bay window sees at four moments of the loop, without the cabin round it."""
    sky("sky_deep")
    loop(1, 1)
    sun(1.2, (1.0, 0.70, 0.45), 14)
    kit.lamp((3, 9, 8), COOL, 900, 5, "AREA", aim=(9, 0, 8))
    for i, z in enumerate((5.4, 14, 24, 34)):
        shot(out.replace(".png", f"_{i}.png"), samples, (1.0, 1.6, z), (6, 1.0, z), 20, 0.8)


def flight_bow(out, samples):
    """Ahead, through the bow window: our prow, what comes, and the trader's lights."""
    import ship
    sky("sky_deep")
    build(harbour.BOW)
    build(["Trader far"], at=((7.5, 1.0, -70), (0, 186, 0), 1.0))
    for make in (ship.front, ship.dash):
        make().finish()
    loop(0, 2)
    sun(1.2, (1.0, 0.70, 0.45), 14)
    kit.lamp((0.1, 2.15, 1.5), WARM, 14, 0.10)
    kit.lamp((0.2, 2.2, -6.4), WARM, 14, 0.08)
    kit.lamp((0.0, 2.9, -5.1), WARM, 10, 0.08)
    shot(out, samples, (0.35, 1.6, 0.85), (0.5, 1.62, -2), 20, 0.8)


def alone(name, out, samples, eye, look, lens=35, at=None, deep=False):
    sky("sky_deep" if deep else "sky")
    build([name], at=at)
    kit.lamp((eye[0] - 2, eye[1] + 2.5, eye[2] + 0.5), WARM, 160, 0.15)
    kit.lamp((eye[0] + 5, eye[1] + 1, eye[2] + 3), COOL, 160, 1.0, "AREA", aim=look)
    shot(out, samples, eye, look, lens)


def sheet_of(names, out, samples, gap, eye, look, lens=30, turn=(0, 0, 0)):
    """Several of the pieces the game places, in a row."""
    sky()
    for i, name in enumerate(names):
        build([name], at=(((i - (len(names) - 1) / 2) * -gap, 0, 0), turn, 1))
    sun(1.6)
    kit.lamp((6, 7, -9), WARM, 900, 0.8)
    kit.lamp((-10, 3, -7), COOL, 900, 2.0, "AREA", aim=(0, 0, 0))
    shot(out, samples, eye, look, lens)


def passing(out, samples):
    sheet_of(["Drift buoy", "Lost cargo", "Tree rock"], out, samples, 5.2, (0, 1.4, -13), (0, 0.2, 0), 32)


def passing_big(out, samples):
    sheet_of(["Passing ship"], out, samples, 0, (-10, 1.6, -8), (0, 1.0, 0), 30)


def beast(out, samples):
    sheet_of(["Leviathan"], out, samples, 0, (-15, 1.6, -9), (0, 0.4, 0.8), 32)


def distant(out, samples):
    sheet_of(["Harbour far", "Trader far"], out, samples, 27, (0, 4, -52), (0, 2.5, 0), 34)


def sea(out, samples):
    quay(out, samples, (1.9, 1.7, 9.9), (9.0, -0.8, 13.5), 20)


def town(out, samples):
    sky()
    build(["Town rock", "Town houses low", "Town houses high", "Lighthouse", "Boardwalk", "Cloud sea", "Light streams"])
    sun()
    shot(out, samples, (0.0, 1.6, 13.0), (0.0, 5.5, 45), 28)


def boats(out, samples):
    sky()
    build(["Tug", "Tug smoke", "Balloon boat", "Far wharf", "Cloud sea", "Light streams"])
    sun()
    shot(out, samples, (-1.5, 1.6, 10.5), (-12, 1.6, 14), 22)


def counts(out, samples):
    build(list(harbour.PARTS))


if __name__ == "__main__":
    kit.fresh()
    view = sys.argv[1]
    if len(sys.argv) > 4:
        SIZE = (int(sys.argv[4]), int(int(sys.argv[4]) * 0.625))
    globals()[view](sys.argv[2] if len(sys.argv) > 2 else f"/tmp/quay_{view}.png", int(sys.argv[3]) if len(sys.argv) > 3 else 16)
