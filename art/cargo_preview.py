"""Pictures of the cargo and prizes, and checks on their size.

  python art/cargo_preview.py show out.png "Gas 0" "Gas 1:Ruined" [--turn 30] [--near] [--grey] [--eye] [--shape] [--back] [--samples 20]
  python art/cargo_preview.py check
  python art/cargo_preview.py shots list.txt    one `show` a line, building without holding up other renders
"""

import fcntl
import shlex
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bpy  # noqa: E402
import kit  # noqa: E402
import cargo  # noqa: E402

kit.TEXTURES = Path(__file__).parent.parent / "Packages/net.wirenook.space-trucking/Art/Textures"
WARM, COOL = (1.0, 0.74, 0.45), (0.50, 0.68, 1.0)


def pieces(spec):
    """"Gas 1:Ruined" gives the Parts the game would show."""
    name, _, state = spec.partition(":")
    made = cargo.PARTS[name]()
    if isinstance(made, Part):
        return [made]
    show = [made["Body"]]
    if state != "Ruined":
        show += [made[k] for k in ("Whole", "Heart") if k in made]
    return show + ([made[state]] if state else [])


Part = kit.Part


def option(args, name, default=None):
    if name in args:
        i = args.index(name)
        value = args[i + 1]
        del args[i:i + 2]
        return type(default)(value) if default is not None else value
    return default


def flag(args, name):
    if name in args:
        args.remove(name)
        return True
    return False


def picture(*how, **more):
    """One render at a time on this machine. Don't also wrap this script in `flock`: it would wait for itself."""
    with open("/tmp/render.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        kit.picture(*how, **more)


def shots(args):
    for line in Path(args[0]).read_text().splitlines():
        if line.strip():
            kit.fresh()
            show(shlex.split(line))


def show(args):
    turn, samples = option(args, "--turn", 0.0), option(args, "--samples", 20)
    zoom, pitch, gap = option(args, "--zoom", 1.0), option(args, "--pitch", 24.0), option(args, "--gap", 0.0)
    size, aim, near = option(args, "--size", "800x500"), option(args, "--look", ""), option(args, "--dist", 0.0)
    side = option(args, "--side", 0.0)
    grey, eye, shape, tall = flag(args, "--grey"), flag(args, "--eye"), flag(args, "--shape"), flag(args, "--wall")
    out, specs = args[0], args[1:]
    long = any(s.startswith(("Scrap", "Idol")) for s in specs)
    tiny = any(s.startswith(("Puppet", "Balance")) for s in specs)
    pitch_x = gap or (0.24 if tiny and not long else 1.5 if long else 0.52)
    rows = 1
    low = -0.17 if long else 0.0 if specs[0].startswith("Puppet") else -0.06 if tiny else -0.20
    if any(s.startswith(("Prize", "Gap")) for s in specs):
        low = -0.18
    stack = long and len(specs) == 2 and not eye
    for i, spec in enumerate(specs):
        at = ((i - (len(specs) - 1) / 2) * -pitch_x, 0, 0)
        if stack:
            at = (0, 0, 0) if i else (0, 0.0, -0.62)
        for part in pieces(spec):
            thing = part.finish()
            thing.rotation_euler[2] = -__import__("math").radians(turn)
            thing.location = kit.move_point(at)
            print(spec, part.name, thing["triangles"])
            if shape:
                black = bpy.data.materials.get("Black") or bpy.data.materials.new("Black")
                black.diffuse_color = (0, 0, 0, 1)
                black.use_nodes = True
                black.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0, 0, 0, 1)
                black.node_tree.nodes["Principled BSDF"].inputs["Specular IOR Level"].default_value = 0
                for k in range(len(thing.data.materials)):
                    thing.data.materials[k] = black
    wide = max(1, len(specs)) * pitch_x if not stack else 1.5
    if shape:
        picture(out, (0, 0.0, 6), (0, 0.0, 0), lens=36 * 6 / (wide * 1.05), size=(800, 400), samples=4, sky=(1, 1, 1), strength=1)
        return
    set_ = Part("Table", 5)
    n = 9
    for i in range(n):
        set_.box((0, low - 0.02, -0.8 + i * 0.2), (wide + 3, 0.04, 0.196), "wood", grain=0, bevel=0.004, tint=(0.8, 0.76, 0.74))
    for i in range(12):
        set_.box((-3.3 + i * 0.6, low + 0.6, -1.15), (0.59, 1.2, 0.04), "enamel_green" if tall else "enamel_cream", bevel=0.006, grain=1)
    set_.finish()
    s = wide / 1.04
    k = max(0.45, s)
    kit.lamp((-0.55 * k, 0.85 * k ** 0.7, 0.75 * k), WARM, 16 * k * k, 0.07)
    kit.lamp((1.3 * k, 0.7, 0.2), COOL, 9 * k * k, 0.7, "AREA", aim=(0, 0, 0))
    kit.lamp((0.2, 0.5, 2.2 * k), COOL, 4 * k * k, 0.9, "AREA", aim=(0, 0, 0))
    m = __import__("math")
    dist = (3.0 if long else 2.0) if eye else 1.25 * wide / zoom
    if eye:
        where = (0.2, low + 1.6 - 0.35, dist)
    else:
        where = (0, m.sin(m.radians(pitch)) * dist, m.cos(m.radians(pitch)) * dist)
    if aim:
        look = tuple(float(v) for v in aim.split(","))
        d = near or 0.45
        a, b = m.radians(pitch), m.radians(side)
        where = (look[0] + m.sin(b) * m.cos(a) * d, look[1] + m.sin(a) * d, look[2] + m.cos(b) * m.cos(a) * d)
    if grey:
        scene = bpy.context.scene
        scene.view_settings.look = "None"
    w, h = (int(v) for v in size.split("x"))
    picture(out, where, look if aim else (0, 0.0 if not tiny else 0.05, -0.2 if stack else 0), lens=30 if eye else 42, size=(w, h), samples=samples, sky=(0.05, 0.06, 0.10), exposure=0.5)
    if grey:
        from PIL import Image
        Image.open(out).convert("L").save(out)


def check(names):
    """Triangles and extent of everything, against the brief."""
    for name, make in cargo.PARTS.items():
        if names and not any(name.startswith(n) for n in names):
            continue
        made = make()
        parts = made if isinstance(made, dict) else {"": made}
        total = []
        for key, part in parts.items():
            co = [v.co for v in part.bm.verts]
            lo = [min(c[i] for c in co) for i in range(3)]
            hi = [max(c[i] for c in co) for i in range(3)]
            tris = sum(len(f.verts) - 2 for f in part.bm.faces)
            total.append(tris)
            print(f"{name:16s} {key:8s} {tris:6d}  x {lo[0]:+.3f} {hi[0]:+.3f}  y {lo[1]:+.3f} {hi[1]:+.3f}  z {lo[2]:+.3f} {hi[2]:+.3f}")


if __name__ == "__main__":
    kit.fresh()
    args = sys.argv[2:]
    {"show": show, "check": check, "shots": shots}[sys.argv[1]](args)
