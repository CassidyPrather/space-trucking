"""The few things that point: where a hand goes, where a piece may go, where it may not.

They float in the air, so they are thin and bright, and each has its own shape:
nothing here is told by colour alone.
"""

import math

from kit import Part, arc

ORANGE = (1.0, 0.42, 0.045)
PALE = (0.80, 0.95, 1.0)
RED = (1.0, 0.10, 0.05)


def corners(name, size, tint=PALE, arm=0.09, r=0.006):
    """Eight corner brackets round a box: the outline of what would stand here."""
    p = Part(name, 1)
    x, y, z = (s / 2 for s in size)
    for i in (-1, 1):
        for j in (-1, 1):
            for k in (-1, 1):
                at = (i * x, j * y, k * z)
                for d in ((-i * arm, 0, 0), (0, -j * arm, 0), (0, 0, -k * arm)):
                    p.tube([at, tuple(a + b for a, b in zip(at, d))], r, "glow", sides=5, bend=0, tint=tint)
                p.ball(at, r * 1.9, "glow", detail=1, tint=tint)
    return p


def cell_good():
    """An open pair of brackets lying on the shelf's edge, facing +x: room here."""
    p = Part("Cell good", 2)
    for s in (-1, 1):
        p.tube([(0, 0.21, s * 0.13), (0, 0.21, s * 0.235), (0, 0.19, s * 0.245), (0, -0.19, s * 0.245), (0, -0.21, s * 0.235), (0, -0.21, s * 0.13)], 0.009, "glow", sides=6, bend=0.02, tint=PALE)
        for y in (-0.21, 0.21):
            p.ball((0, y, s * 0.13), 0.015, "glow", detail=1, tint=PALE)
    return p


def cell_bad():
    """Two crossed bones of light, and a drip: it will come to harm here."""
    p = Part("Cell bad", 3)
    for s in (-1, 1):
        a, b = (0, -0.17, -0.17 * s), (0, 0.17, 0.17 * s)
        p.tube([a, tuple((m + n) / 2 + (0.02 if k == 0 else 0) for k, (m, n) in enumerate(zip(a, b))), b], 0.013, "glow", sides=6, bend=0.1, tint=RED)
        for end in (a, b):
            for d in (-0.020, 0.020):
                p.ball((0, end[1] + d, end[2] - math.copysign(d, end[2]) * 0.9), 0.024, "glow", detail=1, tint=RED)
    return p


def beacon():
    """A brass hand, pointing down, with a lit cuff. It bobs over whatever wants you next."""
    p = Part("Beacon", 4)
    # Palm and back of the hand, then one straight finger and three folded ones.
    p.lathe((0, 0, 0), [(0.0, 0.020), (0.026, 0.022), (0.034, 0.045), (0.034, 0.085), (0.026, 0.110), (0.022, 0.118)], "brass", sides=10, bevel=0)
    p.tube([(-0.016, 0.035, 0), (-0.018, -0.02, 0.002), (-0.017, -0.075, 0.0), (-0.016, -0.098, 0)], 0.0125, "brass", sides=8, bend=0.02)
    p.ball((-0.016, -0.098, 0), 0.0095, "brass", detail=1)
    for i, x in enumerate((0.004, 0.021, 0.034)):
        p.tube([(x, 0.032, -0.006), (x, 0.002 + i * 0.005, -0.004), (x, -0.004 + i * 0.005, 0.016), (x, 0.022 + i * 0.004, 0.026)], 0.0105, "brass", sides=7, bend=0.012)
    p.tube([(-0.030, 0.070, 0.006), (-0.046, 0.045, 0.014), (-0.040, 0.018, 0.024)], 0.011, "brass", sides=7, bend=0.015)
    # The cuff: frilled, and lit from inside.
    p.lathe((0, 0, 0), [(0.024, 0.116), (0.046, 0.122), (0.050, 0.140), (0.030, 0.150)], "enamel_red", sides=12, bevel=0)
    p.lathe((0, 0, 0), [(0.022, 0.148), (0.036, 0.156), (0.040, 0.200), (0.030, 0.222), (0.0, 0.226)], "glow", sides=10, bevel=0, tint=ORANGE)
    for i in range(4):
        a = math.pi / 2 * i
        p.tube([(math.cos(a) * 0.038, 0.150, math.sin(a) * 0.038), (math.cos(a) * 0.045, 0.200, math.sin(a) * 0.045), (0, 0.238, 0)], 0.0035, "brass", sides=5, bend=0.03)
    p.ball((0, 0.244, 0), 0.010, "brass", detail=1)
    return p


def bell_cue():
    """A ring of little lamps round the bell: now."""
    p = Part("Bell cue", 5)
    for i in range(9):
        a = 2 * math.pi * i / 9
        p.ball((math.cos(a) * 0.155, 0, math.sin(a) * 0.155), 0.011, "glow", detail=1, tint=ORANGE)
    p.tube([(math.cos(a) * 0.155, -0.008, math.sin(a) * 0.155) for a in (2 * math.pi * k / 20 for k in range(20))], 0.0035, "brass", sides=5, bend=0, closed=True)
    return p


PARTS = {"Ghost crate": lambda: corners("Ghost crate", (0.44, 0.44, 0.44)), "Ghost long": lambda: corners("Ghost long", (1.34, 0.38, 0.38), arm=0.13),
         "Cell good": cell_good, "Cell bad": cell_bad, "Beacon": beacon, "Bell cue": bell_cue}


def bulb():
    """What lights up in a cage on the dash."""
    p = Part("Bulb", 6)
    p.lathe((0, 0, 0), [(0.0, -0.018), (0.008, -0.018), (0.010, -0.010), (0.018, 0.002), (0.017, 0.012), (0.009, 0.020), (0.0, 0.021)], "glow", sides=10, bevel=0, tint=(1.0, 0.62, 0.26))
    return p


PARTS["Bulb"] = bulb


def ship_bead():
    """Our own ship, turned from a cotton reel, sliding along its wire towards +x."""
    p = Part("Ship bead", 7)
    p.lathe((0, 0, 0), [(0.0, -0.062), (0.020, -0.056), (0.031, -0.036), (0.034, -0.005), (0.030, 0.026), (0.018, 0.050), (0.006, 0.062), (0.0, 0.064)], "enamel_green", sides=12, bevel=0, turn=(0, 0, -90))
    for x in (-0.034, 0.0, 0.028):
        p.lathe((x, 0, 0), [(0.0345, -0.003), (0.0365, 0), (0.0345, 0.003)], "gilt", sides=12, bevel=0, turn=(0, 0, -90))
    for s in (-1, 1):
        p.slab([(0, 0), (-0.030, 0.052), (-0.052, 0.046), (-0.040, 0.0)], 0.003, "canvas", at=(-0.030, 0.012, s * 0.026), turn=(s * 50, 0, 0), bevel=0, tint=(1.2, 0.85, 0.5))
        p.lathe((0.016, 0.006, s * 0.031), [(0.0, 0.004), (0.007, 0.004), (0.009, 0)], "glow", sides=10, bevel=0, turn=(s * 90, 0, 0), tint=(1.0, 0.62, 0.26))
    p.box((0.004, 0.036, 0), (0.030, 0.016, 0.026), "enamel_red", bevel=0.003)
    p.tube([(-0.006, 0.042, 0), (-0.006, 0.062, 0), (-0.014, 0.070, 0)], 0.0045, "brass", sides=6, bend=0.004)
    return p


PARTS["Ship bead"] = ship_bead
