"""Pictures of the models without Unity: python art/preview.py <view> [out.png] [samples]"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bpy  # noqa: E402
import kit  # noqa: E402
import ship  # noqa: E402

kit.TEXTURES = Path(__file__).parent.parent / "Packages/net.wirenook.space-trucking/Art/Textures"
WARM, COOL, GREEN = (1.0, 0.74, 0.45), (0.50, 0.68, 1.0), (0.35, 1.0, 0.45)


def cabin_front(out, samples):
    for make in ship.CABIN_FRONT:
        part = make()
        thing = part.finish()
        print(part.name, thing["triangles"])
    kit.lamp((0.1, 2.15, 1.5), WARM, 34, 0.10)
    kit.lamp((ship.SCOPE_X, 1.70, 0.36), WARM, 1.6, 0.03)
    kit.lamp((0.5, 1.8, -1.6), COOL, 60, 0.8, "AREA", aim=(0.4, 1.2, 1.0))
    kit.lamp((0.5, 0.98, 0.16), GREEN, 0.5, 0.05)
    kit.picture(out, (0.15, 1.55, 2.55), (0.0, 1.22, 0.0), lens=21, samples=samples, sky=(0.05, 0.07, 0.16), exposure=0.6)


if __name__ == "__main__":
    kit.fresh()
    view = sys.argv[1]
    globals()[view](sys.argv[2] if len(sys.argv) > 2 else f"/tmp/{view}.png", int(sys.argv[3]) if len(sys.argv) > 3 else 40)
