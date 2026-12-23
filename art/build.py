"""Makes everything Unity needs: python art/build.py [ship,moving,den,face,quay,view,flight,cargo,sky | all] [samples]

Models go to Art/Models, one file for each thing that moves or that Cor might want
to replace; the light of each room goes to Art/Light.
"""

import sys
import time
from pathlib import Path

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE))
import bpy  # noqa: E402
import kit  # noqa: E402
import light  # noqa: E402
import cargo  # noqa: E402
import harbour  # noqa: E402
import ship  # noqa: E402
import signs  # noqa: E402
import trader  # noqa: E402

ART = HERE.parent / "Packages/net.wirenook.space-trucking/Art"
kit.TEXTURES = ART / "Textures"
MODELS, LIGHT = ART / "Models", ART / "Light"
WARM, COOL, GREEN = (1.0, 0.72, 0.42), (0.42, 0.62, 1.0), (0.35, 1.0, 0.45)
# How bright each room comes out: lamps are in watts, and a screen is not.
GAIN = {"ship": 3.1, "den": 2.2, "quay": 2.4, "flight": 1.6}


def slug(name):
    return name.lower().replace(" ", "-")


def ship_room(samples, size=2048):
    kit.fresh()
    still = [make() for make in ship.CABIN + ship.BAY if make not in (ship.lever, ship.cabin_lamp, ship.bay_lamp, ship.door_bell, ship.tube_glass)]
    doors = [ship.shutter(-1), ship.shutter(1)]  # lit as they stand when shut
    light.unwrap(still + doors, size, weights={"Hull skin": 0.12, "Theatre": 1.6, "Dash": 1.5, "Shelf things": 1.4}, eyes=EYES["ship"])
    things, leaves = [p.finish() for p in still], [p.finish() for p in doors]
    # The doors are lit, but let the quay's lamps through: they stand open half the time.
    for leaf in leaves:
        leaf.visible_shadow = leaf.visible_diffuse = leaf.visible_glossy = False
    kit.lamp((0.0, 2.17, 1.75), WARM, 26, 0.05)
    kit.lamp((0.30, 2.08, 5.60), WARM, 30, 0.05)
    kit.lamp((ship.SCOPE_X, 1.72, 0.38), WARM, 1.7, 0.03)
    for i in range(4):
        kit.lamp((1.38, 1.345, ship.shelf_z(i)), WARM, 0.55, 0.02)
    kit.lamp((-1.33, 1.47, 1.56), WARM, 0.5, 0.05)
    kit.lamp((0.55, 1.75, -0.9), COOL, 34, 1.3, "AREA", aim=(0.3, 0.8, 2.0))
    kit.lamp((2.5, 1.6, 5.55), COOL, 40, 1.6, "AREA", aim=(0.0, 0.5, 5.55))
    kit.lamp((0.0, 1.3, 8.9), WARM, 16, 1.4, "AREA", aim=(0.0, 0.6, 5.0))
    kit.lamp((0.50, 0.985, 0.17), GREEN, 0.45, 0.06)
    kit.picture("/tmp/none.png", (0, 1.5, 3), (0, 1, 0), size=(32, 20), samples=1, sky=(0.03, 0.05, 0.10), strength=0.4)
    LIGHT.mkdir(parents=True, exist_ok=True)
    baked, _ = light.bake(things + leaves, LIGHT / "ship.exr", size, samples, gain=GAIN["ship"])
    light.proof(None, baked, "/tmp/ship-light.png")
    MODELS.mkdir(parents=True, exist_ok=True)
    kit.export(MODELS / "ship.fbx", things)
    for thing, name in zip(leaves, ("stern-door-port", "stern-door-starboard")):
        kit.export(MODELS / f"{name}.fbx", [thing])


def ship_moving():
    """Each of these hangs or turns on its own point."""
    for make, name, pivot in ((ship.lever, "lever", (ship.LEVER_X, ship.LEVER_Y - 0.28, ship.LEVER_Z)),
                              (ship.cabin_lamp, "cabin-lamp", (0.0, 2.44, 1.75)), (ship.bay_lamp, "bay-lamp", (0.30, 2.34, 5.60)),
                              (ship.door_bell, "door-bell", (0, 2.345, ship.BAY_END - 0.13)),
                              (ship.tube_glass, "tube", (0, 0, 0)), (ship.eye_sign, "eye-sign", (0, 0, 0))):
        single(make(), name, pivot)
    for make, name in ((ship.glass, "bow-glass"), (ship.bay_glass, "bay-glass"), (ship.bottle, "bottle-glass")):
        single(make(), name, (0, 0, 0), shade=False)


def single(part, name, pivot, shade=True):
    kit.fresh()
    if shade:
        part.shade()
    thing = part.finish(pivot=pivot)
    thing.location = (0, 0, 0)
    MODELS.mkdir(parents=True, exist_ok=True)
    kit.export(MODELS / f"{name}.fbx", [thing])
    print("model:", name, thing["triangles"])


# ---- The harbour, the den, what passes in flight -------------------------------------------
# One list says what stands where and how it moves; Art/things.json carries it to Unity.
# Sway: degrees each way, metres each way, seconds there and back. Spin: degrees a second.

SWAY = {
    "Quay gate": ((0, 1.5, 0), (0, 0, 0), 7), "Roof lamp": ((3, 0, 2), (0, 0, 0), 5), "Rack lamp": ((4, 0, 3), (0, 0, 0), 4.2), "Cradle lamp": ((3, 0, 4), (0, 0, 0), 4.7),
    "Ship rudder": ((0, 12, 0), (0, 0, 0), 11), "Stern lantern": ((3, 0, 2), (0, 0, 0), 4.5), "Prow lantern": ((6, 0, 4), (0, 0, 0), 4),
    "Rowing boat": ((0, 0, 3), (0, 0.06, 0), 5), "Tug": ((0, 0, 2), (0, 0.10, 0), 7), "Tug smoke": ((0, 0, 0), (0, 0.2, 0), 6), "Junk": ((0, 0, 2.5), (0, 0.12, 0), 8),
    "Balloon boat": ((0, 6, 0), (0, 0.35, 0), 13), "Gantry hook": ((2.5, 0, 2.5), (0, 0, 0), 9),
    "Drift buoy": ((9, 0, 7), (0, 0.1, 0), 5), "Leviathan": ((2, 0, 0), (0, 0.4, 0), 12), "Leviathan tail": ((16, 0, 0), (0, 0, 0), 9), "Leviathan fin left": ((0, 0, 14), (0, 0, 0), 7), "Leviathan fin right": ((0, 0, -14), (0, 0, 0), 7),
    "Passing ship": ((0, 0, 4), (0, 0.2, 0), 8), "Tree rock": ((0, 0, 2), (0, 0, 0), 12), "Trader far": ((0, 0, 1), (0, 0, 0), 9),
    "fish-lamp": ((0, 14, 0), (0, 0.01, 0), 9), "fish-lamp-tail": ((0, 17, 0), (0, 0, 0), 2.4),
}
SPIN = {"Lighthouse beam": (0, 24, 0), "Tree rock": (0, 1, 0), "Lost cargo": (2, 3, 0)}
things = []
# Where heads can be while each room is in sight. What none of them sees gets no pixels.
EYES = {
    "ship": light.eyes_in((-1.2, 0.3, 0.45), (1.3, 2.05, 7.9), 60) + light.eyes_in((-1.1, 1.0, 0.5), (-0.6, 1.8, 0.7), 8) + light.eyes_in((-1.5, 0.5, 8.4), (1.5, 1.9, 12), 12),
    "quay": light.eyes_in((-2.2, 0.3, 8.3), (2.2, 2.05, 13.0), 70) + light.eyes_in((-0.8, 0.8, 4.5), (0.9, 1.9, 7.9), 14),
    "view": light.eyes_in((-2.2, 0.8, 8.3), (2.2, 2.05, 13.0), 40) + light.eyes_in((-0.6, 0.8, 0.4), (1.3, 1.9, 7.5), 30),
    "den": light.eyes_in((-2.2, 0.3, 8.2), (2.2, 2.05, 12.4), 80) + light.eyes_in((-0.8, 0.8, 5.0), (0.9, 1.9, 7.9), 10),
}
LAMPS = {
    "ship": [((0.0, 2.17, 1.75), WARM, 26), ((0.30, 2.08, 5.60), WARM, 30), ((ship.SCOPE_X, 1.72, 0.38), WARM, 1.7), ((0.50, 0.985, 0.17), GREEN, 0.45),
             ((0.55, 1.75, -0.3), COOL, 12), ((1.8, 1.6, 5.55), COOL, 12)],
    "quay": [((0.30, 2.05, 12.28), (1.0, 0.66, 0.36), 75), ((0, 2.95, 8.95), (1.0, 0.66, 0.36), 45), ((-2.05, 1.98, 8.70), (1.0, 0.66, 0.36), 16), ((2.45, 1.70, 10.25), (1.0, 0.66, 0.36), 16)],
    "den": trader.LAMPS,
}


def put(model, group, room, at=(0, 0, 0), turn=(0, 0, 0), scale=1.0, name=None, parent=""):
    turning, shifting, every = SWAY.get(name or model, ((0, 0, 0), (0, 0, 0), 0))
    things.append(dict(model=slug(model), group=group, room=room, parent=slug(parent), at=xyz(at), turn=xyz(turn), scale=scale,
                       sway=xyz(turning), bob=xyz(shifting), every=every, spin=xyz(SPIN.get(name or model, (0, 0, 0)))))


def xyz(v):
    return dict(x=round(v[0], 4), y=round(v[1], 4), z=round(v[2], 4))


def flat(made, name):
    return made if isinstance(made, dict) else {name: made}


def bake_room(room, group, parts, pivots, lights, size, samples, gain, weights=None, parents=None, extra=(), apart=0, **how):
    """`parts`: name -> Part. What has a pivot of its own becomes a file of its own; the rest is one file."""
    parents = parents or {}
    light.unwrap(list(parts.values()), size, weights=weights, eyes=EYES.get(room))
    done, still = {}, []
    for i, (name, part) in enumerate(parts.items()):
        pivot = pivots.get(name, (0, 0, 0))
        thing = part.finish(pivot=pivot)
        thing.location.x += i * apart
        done[name] = thing
        if not (name in pivots or apart):
            still.append(name)
    for part in extra:  # throws shadows, takes none
        part.finish()
    lights()
    LIGHT.mkdir(parents=True, exist_ok=True)
    baked, _ = light.bake(list(done.values()), LIGHT / f"{room}.exr", size, samples, gain=gain, **how)
    light.proof(None, baked, f"/tmp/{room}-light.png")
    MODELS.mkdir(parents=True, exist_ok=True)
    if still:
        kit.export(MODELS / f"{group}.fbx", [done[n] for n in still])
        put(group, group, room)
    for name, thing in done.items():
        if name in still:
            continue
        thing.location = (0, 0, 0)
        thing.name = slug(name)
        kit.export(MODELS / f"{slug(name)}.fbx", [thing])
        if not apart:
            put(name, group, room, pivots[name], parent=parents.get(name, ""))
    print(room, "triangles", sum(t["triangles"] for t in done.values()))


def harbour_parts(names):
    out = {}
    for name in names:
        out.update(flat(harbour.PARTS[name](), name))
    return out


def evening(deep=False):
    import harbour_preview as h
    h.sky("sky_deep" if deep else "sky")
    h.sun(*((1.2, (1.0, 0.70, 0.45), 14) if deep else ()))
    if not deep:
        h.quay_lamps()


def quay_room(samples, size=2048):
    import harbour_preview as h
    kit.fresh()
    h.cargo()
    bake_room("quay", "quay", harbour_parts(harbour.QUAY + ["Stern doors"] + harbour.SHIP), harbour.PIVOTS, evening, size, samples, GAIN["quay"],
              weights={"Ship hull": 0.35, "Boat roof": 0.8})


def view_room(samples, size=2048):
    kit.fresh()
    parts = harbour_parts(harbour.BOW + harbour.VIEW)
    far = {n: 0.25 for n in parts}
    far.update({"Prow": 1.0, "Prow lantern": 1.5, "Tug": 0.5, "Junk": 0.5, "Balloon boat": 0.4, "Gantry": 0.4, "Cloud sea": 0.05, "Cloud heads": 0.10, "Light streams": 0.04, "Town rock": 0.15, "Harbour mouth": 0.15, "Far wharf": 0.2})
    bake_room("view", "view", parts, harbour.PIVOTS, evening, size, samples, GAIN["quay"], weights=far)


def flight_room(samples, size=1024):
    """The pieces that pass. Each is lit alone, standing far from the others."""
    kit.fresh()
    names = sorted({n for n, *_ in harbour.FLIGHT_LOOP}) + ["Leviathan", "Harbour far", "Trader far"]
    parts = harbour_parts(names)
    bake_room("flight", "flight", parts, {n: harbour.PIVOTS.get(n, (0, 0, 0)) for n in parts}, lambda: evening(True), size, samples, GAIN["flight"],
              weights={"Harbour far": 0.4, "Trader far": 0.4, "Cloud bank": 0.4, "Light ribbon": 0.3}, apart=150)
    for name, at, turn, scale in harbour.FLIGHT_LOOP:
        put(name, "loop", "flight", at, turn, scale)
    put("Leviathan", "leviathan", "flight", harbour.LEVIATHAN_PASS[0])
    for name in parts:
        if name.startswith("Leviathan "):
            put(name, "leviathan", "flight", harbour.PIVOTS[name], parent="Leviathan")
    put("Harbour far", "behind", "flight", *harbour.HARBOUR_FAR_AT)
    put("Trader far", "ahead", "flight", *harbour.TRADER_FAR_AT)


def den_room(samples, size=2048):
    kit.fresh()
    parts = {}
    for name, make in trader.ROOM.items():
        parts.update(flat(make(), name))

    def lights():
        for at, colour, watts in trader.LAMPS:
            kit.lamp(at, colour, watts, 0.07)
        kit.picture("/tmp/none.png", (0, 1.5, 9), (0, 1, 12), size=(32, 20), samples=1, sky=(0.05, 0.04, 0.09), strength=0.5)
    # The trader stands there while it bakes, so that they have a shadow.
    bake_room("den", "den", parts, {}, lights, size, samples, GAIN["den"], weights={"Den shell": 0.6})


def den_moving():
    """The balance, the bell, the lamp that swims, and the trader, each piece on its own pivot."""
    names, up = list(trader.MOVING), trader.PARENTS
    for name, make in trader.MOVING.items():
        single(make(), name, trader.PIVOTS[name], shade=False)
    for name in names:
        if name.startswith("trader-"):
            continue
        put(name, "den", "moving", trader.PIVOTS[name], parent=up.get(name, ""))
    face = [n for n in names if n.startswith("trader-")]
    face.sort(key=lambda n: depth(n, up))
    zero = ((0, 0, 0), (0, 0, 0))
    moods = []
    for mood, pose in trader.POSES.items():
        how = [pose.get(n, zero) for n in face]
        moods.append(dict(name=mood, turns=[xyz(t) for t, _ in how], shifts=[xyz(s) for _, s in how]))
    save("trader.json", dict(parts=[dict(name=n, parent=up.get(n, ""), at=xyz(trader.PIVOTS[n])) for n in face], moods=moods))


def depth(name, up):
    return 1 + depth(up[name], up) if name in up else 0


def cargo_models(only=None):
    """What you carry, win and look for: lit by probes, dark corners painted in."""
    total = 0
    for name, make in {**cargo.PARTS, **signs.PARTS}.items():
        if only and name not in only:
            continue
        kit.fresh()
        parts = flat(make(), name)
        if len(parts) == 1 and not name.startswith("Gap"):
            next(iter(parts.values())).shade(reach=0.08, strength=0.8)
        out = []
        for key, part in parts.items():
            thing = part.finish()
            thing.name = key
            out.append(thing)
            total += thing["triangles"]
        kit.export(MODELS / f"{slug(name)}.fbx", out)
    print("cargo triangles", total)


def save(name, what):
    import json
    (ART / name).write_text(json.dumps(what, indent=1) + "\n")


def save_things(things):
    """Keeps the entries of rooms that were not made this time."""
    import json
    path = ART / "things.json"
    old = json.loads(path.read_text())["things"] if path.exists() else []
    made = {t["group"] for t in things}
    lamps = [dict(room=room, at=xyz(at), tint=xyz(tint), watts=watts) for room, some in LAMPS.items() for at, tint, watts in some]
    save("things.json", dict(things=[t for t in old if t["group"] not in made] + things, lamps=lamps))


def surfaces():
    """What Unity needs to know about each surface, so the numbers live in one place."""
    import json
    names = sorted(f.stem for f in (ART / "Textures").glob("*.png") if not f.stem.endswith(("_n", "_m")) and not f.stem.startswith("sky"))
    out = []
    for name in names:
        colour, metal, smooth = kit.WORN.get(name, ((1.0, 1.0, 1.0), 0.0, 0.45))
        out.append(dict(name=name, worn=name in kit.WORN, r=colour[0], g=colour[1], b=colour[2], metal=metal, smooth=smooth))
    (ART / "surfaces.json").write_text(json.dumps(dict(surfaces=out), indent=1) + "\n")


def main():
    what = sys.argv[1] if len(sys.argv) > 1 else "all"
    samples = int(sys.argv[2]) if len(sys.argv) > 2 else 96
    start = time.time()
    steps = {"ship": lambda: (ship_room(samples), ship_moving()), "moving": ship_moving, "den": lambda: (den_room(samples), den_moving()), "face": den_moving,
             "quay": lambda: quay_room(samples), "view": lambda: view_room(samples), "flight": lambda: flight_room(samples), "cargo": cargo_models, "signs": lambda: cargo_models(signs.PARTS)}
    if what in ("sky", "all"):
        import subprocess
        subprocess.run([sys.executable, str(HERE / "sky.py"), str(ART / "Textures")], check=True)
    for step in ("ship", "den", "quay", "view", "flight", "cargo") if what == "all" else [w for w in what.split(",") if w in steps]:
        steps[step]()
    save_things(things)
    surfaces()
    print(f"done in {time.time() - start:.0f} s")


if __name__ == "__main__":
    main()
