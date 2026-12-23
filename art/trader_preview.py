"""Pictures of the trader and the den: python art/trader_preview.py <view> [out.png] [samples]

Builds first and only then waits for /tmp/render.lock, so others can render meanwhile."""

import fcntl
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bpy  # noqa: E402
import kit  # noqa: E402
import trader  # noqa: E402
from kit import Part, TO_BLENDER, turned  # noqa: E402
from mathutils import Matrix, Vector  # noqa: E402

kit.TEXTURES = Path(__file__).parent.parent / "Packages/net.wirenook.space-trucking/Art/Textures"
WARM, COOL = (1.0, 0.74, 0.45), (0.50, 0.68, 1.0)
HX, HY, HZ = trader.HOME


def shoot(out, *args, **how):
    with open("/tmp/render.lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        kit.picture(out, *args, **how)


def stand(parts, pivots, parents, pose, at=(0, 0, 0), shade=False):
    """Pose the pieces the way the game will: each turned and moved inside its parent."""
    world = {}

    def where(name):
        if name not in world:
            parent = parents.get(name)
            pivot = Vector(pivots.get(name, (0, 0, 0)))
            base = where(parent) if parent else Matrix.Translation(Vector(at))
            rest = pivot - (Vector(pivots.get(parent, (0, 0, 0))) if parent else Vector())
            turn, shift = pose.get(name, ((0, 0, 0), (0, 0, 0)))
            world[name] = base @ Matrix.Translation(rest + Vector(shift)) @ turned(turn)
        return world[name]
    for name, part in parts.items():
        thing = part.finish(pivot=pivots.get(name, (0, 0, 0)))
        thing.matrix_world = TO_BLENDER @ where(name) @ TO_BLENDER.inverted()
        yield name, thing


def backdrop(wide=2.0, x=HX):
    r = Part("Backdrop")
    n = int(wide / 0.16)
    for i in range(n):
        r.box((x - wide / 2 + (i + 0.5) * wide / n, 1.5, 13.25), (wide / n - 0.01, 3, 0.03), "wood_dark")
    r.box((x, 0.78, 12.53), (wide, 0.04, 0.16), "wood", grain=0, bevel=0.01)
    r.box((x, 0.68, 12.50), (wide, 0.16, 0.03), "enamel_green")
    return r.finish()


def light(x=HX, z=11.9):
    kit.lamp((x + 0.55, 1.95, z), WARM, 15, 0.08)
    kit.lamp((x - 1.6, 1.7, z - 0.6), COOL, 14, 0.7, "AREA", aim=(x, 1.1, HZ))
    kit.lamp((HX, 0.22, 12.6), (1.0, 0.35, 0.10), 0.8, 0.05)


def build(pose="idle", at=(0, 0, 0)):
    """The trader, pot and all, in a pose."""
    if not MADE:
        MADE.update({n: make() for n, make in trader.PARTS.items() if n.startswith("trader-")})
    return list(stand(MADE, trader.PIVOTS, trader.PARENTS, trader.POSES[pose], at))


MADE = {}


def face(out, samples, pose="idle", size=(800, 640), eye=(0.12, 1.45, -1.15), look=(0, 1.10, -0.1), lens=30):
    total = 0
    for name, thing in build(pose):
        print(name, thing["triangles"], end="; ")
        total += thing["triangles"]
    print("\ntotal", total)
    backdrop()
    light()
    shoot(out, tuple(a + b for a, b in zip(eye, trader.HOME)), tuple(a + b for a, b in zip(look, trader.HOME)), lens=lens, size=size, samples=samples, sky=(0.05, 0.07, 0.16), exposure=0.6)


STEP = 1.32


def moods(out, samples, names=("idle", "interested", "delighted", "offended", "counting", "asleep")):
    """All six feelings, in two rows."""
    backdrop(4.0, HX + STEP)
    for i in range(3):
        kit.lamp((HX + i * STEP + 0.45, 1.95, 11.9), WARM, 10, 0.08)
    kit.lamp((HX - 1.2, 2.0, 10.8), COOL, 40, 1.0, "AREA", aim=(HX + STEP, 1.1, HZ))
    rows = []
    for row in range((len(names) + 2) // 3):
        for thing in [o for o in bpy.data.objects if o.get("posed")]:
            bpy.data.objects.remove(thing)
        for i, mood in enumerate(names[row * 3:row * 3 + 3]):
            for _, thing in build(mood, (i * STEP, 0, 0)):
                thing["posed"] = True
        rows.append(f"{out}.{row}.png")
        shoot(rows[-1], (HX + STEP, 1.50, 6.4), (HX + STEP, 1.23, HZ), lens=60, size=(1350, 440), samples=samples, sky=(0.05, 0.07, 0.16), exposure=0.6)
    stitch(rows, out)


def lamps(scale=1.0):
    for at, colour, watts in trader.LAMPS:
        kit.lamp(at, colour, watts * scale, 0.07)


EYES = {"door": ((0.15, 1.6, 8.35), (0.0, 1.35, 13.0), 20), "counter": ((-0.15, 1.6, 11.35), (-0.22, 1.33, 13.0), 21), "back": ((-0.3, 1.6, 12.2), (0.1, 1.45, 8.1), 18),
        "left": ((1.2, 1.6, 9.2), (-2.4, 1.3, 11.0), 20), "right": ((-1.2, 1.6, 9.2), (2.4, 1.3, 11.0), 20), "homes": ((0.5, 1.75, 11.0), (0.25, 2.33, 13.1), 24), "face": ((-0.25, 1.62, 11.75), (-0.62, 1.32, 12.8), 34), "near": ((-0.50, 1.50, 12.16), (-0.63, 1.36, 12.62), 30), "pouch": ((-0.95, 1.40, 12.16), (-0.80, 1.38, 12.66), 34), "neck": ((-0.25, 1.35, 12.30), (-0.50, 1.10, 12.80), 30), "reach": ((0.0, 1.6, 11.2), (0.0, 1.25, 12.8), 24),
        "pallets": ((0.9, 1.6, 8.6), (0.0, 0.2, 10.3), 24), "up": ((0.6, 1.6, 9.0), (0.0, 2.9, 11.2), 20)}


def den(out, samples, view="door", pose="idle", size=(800, 500)):
    total = 0
    rest = {n: make() for n, make in trader.PARTS.items() if not n.startswith("trader-")}
    for name, thing in stand(rest, trader.PIVOTS, trader.PARENTS, {}):
        print(name, thing["triangles"], end="; ")
        total += thing["triangles"]
    build(pose)
    print("\nden", total)
    lamps()
    for one in view.split(","):
        eye_, look, lens = EYES[one]
        shoot(out.replace(".png", f"_{one}.png"), eye_, look, lens=lens, size=size, samples=samples, sky=(0.05, 0.07, 0.16), exposure=0.6)


def glances(out, samples):
    """Do the lids still cover eyes turned 25 degrees up, down and to both sides, open and shut?"""
    looks = [("idle", (25, 0)), ("idle", (-25, 0)), ("idle", (0, 25)), ("idle", (0, -25)), ("asleep", (25, 25)), ("asleep", (-25, -25)), ("interested", (25, -25)), ("offended", (-25, 25))]
    kit.lamp((HX + 2.0, 2.2, 11.2), WARM, 60, 0.3)
    kit.lamp((HX - 1.0, 1.8, 11.2), COOL, 30, 0.3)
    for i, (mood, (up, side)) in enumerate(looks):
        before = set(bpy.data.objects)
        pose = dict(trader.POSES[mood])
        for e in "lr":
            pose[f"trader-eye-{e}"] = ((up, side, 0), (0, 0, 0))
        trader.POSES["glance"] = pose
        for name, thing in build("glance", ((i % 4) * 0.80, 0, 0)):
            if any(word in name for word in ("arm", "fore", "hand", "point", "curl", "tail", "pot", "body", "lip")):
                bpy.data.objects.remove(thing)
            else:
                thing.location.z += 0.72 * (1 - i // 4)
    shoot(out, (HX + 1.08, 1.72, 9.6), (HX + 1.08, 1.78, HZ), lens=38, size=(1350, 640), samples=samples, sky=(0.3, 0.32, 0.4), exposure=0.6)


def stitch(rows, out):
    from PIL import Image
    pictures = [Image.open(r).convert("RGB") for r in rows]
    sheet = Image.new("RGB", (pictures[0].width, sum(q.height for q in pictures)))
    y = 0
    for q in pictures:
        sheet.paste(q, (0, y))
        y += q.height
    sheet.save(out)
    for r in rows:
        Path(r).unlink()


def hands(out, samples):
    """The four gestures that go over any face."""
    moods(out, samples, ("tap", "beckon", "point", "ring"))


if __name__ == "__main__":
    kit.fresh()
    view = sys.argv[1]
    extra = {}
    for word in sys.argv[4:]:
        key, value = word.split("=")
        extra[key] = value
    globals()[view](sys.argv[2] if len(sys.argv) > 2 else f"/tmp/{view}.png", int(sys.argv[3]) if len(sys.argv) > 3 else 20, **extra)
