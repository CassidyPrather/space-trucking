"""Pictures of the models without Unity: python art/preview.py <view> [out.png] [samples]"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bpy  # noqa: E402
import kit  # noqa: E402
import ship  # noqa: E402

kit.TEXTURES = Path(__file__).parent.parent / "Packages/net.wirenook.space-trucking/Art/Textures"
WARM, COOL, GREEN = (1.0, 0.74, 0.45), (0.50, 0.68, 1.0), (0.35, 1.0, 0.45)


def ship_all(glass=False):
    for make in ship.CABIN + ship.BAY + (ship.GLASS if glass else ()):
        part = make()
        print(part.name, part.finish()["triangles"])
    kit.lamp((0.0, 2.20, 1.75), WARM, 30, 0.06)
    kit.lamp((0.30, 2.12, 5.60), WARM, 34, 0.06)
    kit.lamp((ship.SCOPE_X, 1.70, 0.36), WARM, 1.6, 0.03)
    for i in range(4):
        kit.lamp((1.40, 1.34, ship.shelf_z(i)), WARM, 0.35, 0.02)
    kit.lamp((0.5, 1.8, -1.6), COOL, 60, 0.8, "AREA", aim=(0.4, 1.2, 1.0))
    kit.lamp((2.8, 1.7, 5.6), COOL, 60, 1.2, "AREA", aim=(0.0, 0.8, 5.6))
    kit.lamp((0.5, 0.98, 0.16), GREEN, 0.5, 0.05)


SKY = dict(sky=(0.05, 0.07, 0.16), exposure=0.6)


def cabin_front(out, samples):
    ship_all()
    kit.picture(out, (0.15, 1.55, 2.55), (0.0, 1.22, 0.0), lens=21, samples=samples, **SKY)


def cabin_left(out, samples):
    ship_all()
    kit.picture(out, (1.05, 1.55, 2.5), (-1.6, 0.95, 1.55), lens=20, samples=samples, **SKY)


def cabin_right(out, samples):
    ship_all()
    kit.picture(out, (-0.95, 1.55, 2.7), (1.6, 0.95, 1.55), lens=20, samples=samples, **SKY)


def bay(out, samples):
    ship_all()
    kit.picture(out, (0.35, 1.60, 3.5), (-0.35, 1.05, 8.0), lens=19, samples=samples, **SKY)


def bay_back(out, samples):
    ship_all()
    kit.picture(out, (-0.45, 1.60, 7.7), (0.45, 1.05, 3.0), lens=19, samples=samples, **SKY)


def poster(out, samples):
    ship_all()
    kit.lamp((0.0, 1.9, 3.6), WARM, 14, 0.5)
    kit.picture(out, (-0.45, 1.60, 7.75), (0.42, 1.12, 3.0), lens=20, size=(1400, 875), samples=samples, sky=(0.05, 0.07, 0.16), exposure=1.5)


def ship_tour(out, samples):
    """All of them from one build."""
    ship_all()
    for name, eye, look in (("front", (0.15, 1.55, 2.55), (0.0, 1.22, 0.0)), ("left", (1.05, 1.55, 2.5), (-1.6, 0.95, 1.55)),
                            ("right", (-0.95, 1.55, 2.7), (1.6, 0.95, 1.55)), ("bay", (0.35, 1.60, 3.5), (-0.35, 1.05, 8.0)),
                            ("aft", (-0.45, 1.60, 7.7), (0.45, 1.05, 3.0))):
        kit.picture(out.replace(".png", f"_{name}.png"), eye, look, lens=20, size=(960, 600), samples=samples, **SKY)


if __name__ == "__main__":
    kit.fresh()
    view = sys.argv[1]
    globals()[view](sys.argv[2] if len(sys.argv) > 2 else f"/tmp/{view}.png", int(sys.argv[3]) if len(sys.argv) > 3 else 40)
