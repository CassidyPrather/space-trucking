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


def build(names=None):
    parts = {n: p for n, p in trader.trader().items() if names is None or n in names}
    total = 0
    for name, part in parts.items():
        part.shade(reach=0.10, strength=0.55, rays=16)
    pivots = trader.PIVOTS if hasattr(trader, "PIVOTS") else {n: tuple(a + b for a, b in zip(v, trader.HOME)) for n, v in trader.LOCAL.items()}
    return parts, pivots


def face(out, samples, pose="idle", size=(800, 640), eye=(0.12, 1.45, -1.15), look=(0, 1.10, -0.1), lens=30):
    parts, pivots = build()
    total = 0
    for name, thing in stand(parts, pivots, trader.PARENTS, trader.POSES[pose]):
        print(name, thing["triangles"], end="; ")
        total += thing["triangles"]
    print("\ntotal", total)
    backdrop()
    light()
    shoot(out, tuple(a + b for a, b in zip(eye, trader.HOME)), tuple(a + b for a, b in zip(look, trader.HOME)), lens=lens, size=size, samples=samples, sky=(0.05, 0.07, 0.16), exposure=0.6)


def moods(out, samples, names=("idle", "interested", "delighted", "offended", "counting", "asleep"), size=(1500, 900)):
    """All six feelings, in two rows."""
    parts, pivots = build()
    for i, mood in enumerate(names):
        list(stand(parts, pivots, trader.PARENTS, trader.POSES[mood], at=((i % 3) * 1.05, 0, 0)) if i < 3 else
             stand(parts, pivots, trader.PARENTS, trader.POSES[mood], at=((i % 3) * 1.05, -2.0, 0)))
    for row in (0, -2.0):
        for thing in (backdrop(3.4, HX + 1.05),):
            thing.location.z += row
        for i in range(3):
            kit.lamp((HX + i * 1.05 + 0.45, row + 1.95, 11.9), WARM, 9, 0.08)
    kit.lamp((HX - 1.0, 0.8, 10.5), COOL, 60, 1.0, "AREA", aim=(HX + 1.05, 0.1, HZ))
    camera = (HX + 1.05, 0.10, 3.0)
    shoot(out, camera, (HX + 1.05, 0.10, HZ), lens=100, size=(1500, 1500 * 3 // 5), samples=samples, sky=(0.05, 0.07, 0.16), exposure=0.6)


if __name__ == "__main__":
    kit.fresh()
    view = sys.argv[1]
    extra = {}
    for word in sys.argv[4:]:
        extra["pose"] = word
    globals()[view](sys.argv[2] if len(sys.argv) > 2 else f"/tmp/{view}.png", int(sys.argv[3]) if len(sys.argv) > 3 else 20, **extra)
