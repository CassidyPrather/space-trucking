"""The ship's inside: a freighter somebody built out of a sailing boat and a submarine.

Positions repeat ShipLayout.cs. Where a number here must agree with the game, it is
named after the constant it copies. Each function returns Parts; `python ship.py`
exports them and `preview.py` looks at them.
"""

import math

from kit import Part, arc, round_rect

CABIN_END, BAY_END, HALF_WIDTH, HEIGHT = 3.2, 8.0, 1.6, 2.5
DOOR_HALF_WIDTH, DOOR_HEIGHT = 0.9, 2.1
SCOPE_X, SCOPE_BOTTOM, SCOPE_TOP, SCOPE_DEPTH, SCOPE_HALF_WIDTH = -0.85, 0.95, 1.80, 0.55, 0.42
LEVER_X, LEVER_Y, LEVER_Z = 0.55, 1.00, 0.25
SHELF_Y = 1.10
CELL_PITCH, RACK_DEPTH, CRATE = 0.70, 0.56, 0.40

# Half of the hull's inside, floor to crown.
PROFILE = [(1.60, 0.0), (1.60, 0.92), (1.60, 1.66), (1.47, 2.06), (1.12, 2.34), (0.60, 2.47), (0.0, 2.50)]
RIBS = [0.06, 1.62, 3.20, 4.20, 5.55, 6.95, 7.94]
WINDOW = (4.27, 6.88, 1.00, 1.88)  # bay window: z from, z to, sill, head


def shelf_z(i):
    return 1.0 + i * 0.5


def spans():
    return list(zip(RIBS, RIBS[1:]))


def shell():
    """Panels between the ribs, and boat-ceiling slats overhead."""
    p = Part("Hull panels", 1)
    for a, b in spans():
        z, length = (a + b) / 2, b - a
        for side in (-1, 1):
            for k, ((x0, y0), (x1, y1)) in enumerate(zip(PROFILE, PROFILE[1:])):
                if k < 2:
                    if side > 0 and a >= 4.2 and b <= 6.95:
                        continue  # the window is here
                    surface = "enamel_green" if k == 0 else "enamel_cream"
                    h = y1 - y0
                    panels = max(1, round(length / 0.75))
                    w = length / panels
                    for i in range(panels):
                        pz = a + (i + 0.5) * w
                        p.box((side * (HALF_WIDTH + 0.02), (y0 + y1) / 2, pz), (0.04, h - 0.012, w - 0.012), surface,
                              grain=2, bevel=0.007)
                        if k == 0:
                            for dy in (-1, 1):
                                edge = [(side * HALF_WIDTH, (y0 + y1) / 2 + dy * (h / 2 - 0.05), pz + (j / 5 - 0.5) * (w - 0.10)) for j in range(6)]
                                p.rivets(edge, (-side, 0, 0), "steel", 0.010)
                else:
                    # Slats running fore and aft, each a real board.
                    run = math.hypot(x1 - x0, y1 - y0)
                    boards = max(1, round(run / 0.115))
                    nx, ny = (y1 - y0) / run, -(x1 - x0) / run
                    turn = math.degrees(math.atan2(y1 - y0, x1 - x0))
                    for i in range(boards):
                        t = (i + 0.5) / boards
                        cx, cy = x0 + (x1 - x0) * t + nx * 0.012, y0 + (y1 - y0) * t + ny * 0.012
                        p.box((side * cx, cy, z), (run / boards - 0.007, 0.024, length - 0.01), "wood", grain=2,
                              turn=(0, 0, turn * side), bevel=0.004, tint=(0.95, 0.92, 0.9))
        # The chair rail that hides the join between green and cream.
        for side in (-1, 1):
            if side > 0 and a >= 4.2 and b <= 6.95:
                continue
            p.box((side * (HALF_WIDTH - 0.016), 0.92, z), (0.034, 0.07, length), "wood_dark", grain=2, bevel=0.010)
            p.box((side * (HALF_WIDTH - 0.012), 0.05, z), (0.026, 0.10, length), "wood_dark", grain=2, bevel=0.008)
    return p


def backing():
    """A dark skin outside the panels, so no light comes through the joins."""
    p = Part("Hull skin", 12)
    for side in (-1, 1):
        for k, ((x0, y0), (x1, y1)) in enumerate(zip(PROFILE, PROFILE[1:])):
            run = math.hypot(x1 - x0, y1 - y0)
            nx, ny = (y1 - y0) / run, -(x1 - x0) / run
            turn = math.degrees(math.atan2(y1 - y0, x1 - x0)) - 90 * (k < 0)
            stretches = [(0.0, BAY_END)]
            if side > 0 and k == 1:
                stretches = [(0.0, WINDOW[0] - 0.05), (WINDOW[1] + 0.05, BAY_END)]
            for a, b in stretches:
                p.box((side * ((x0 + x1) / 2 + nx * 0.06), (y0 + y1) / 2 + ny * 0.06, (a + b) / 2),
                      (run + 0.08, 0.03, b - a + 0.2), "iron", turn=(0, 0, turn * side), bevel=0)
    p.box((0, -0.075, BAY_END / 2), (2 * HALF_WIDTH + 0.2, 0.03, BAY_END + 0.2), "iron", bevel=0)
    return p


def ribs():
    """Laminated wood, strapped in brass, like the ribs of a boat."""
    p = Part("Ribs", 2)
    for z in RIBS:
        big = z == 3.20
        deep, wide = (0.13, 0.17) if big else (0.075, 0.09)
        inner = [(x - deep * (1.0 if y < 1.7 else 0.9 * x / 1.6), y - deep * max(0, (y - 1.66) / 0.84)) for x, y in PROFILE]
        outer = [(x + 0.01, y + 0.01 * (y > 0)) for x, y in PROFILE]
        for side in (-1, 1):
            if side > 0 and z == 5.55:
                # Over the window the rib starts at the header.
                keep = 2
                outline = [(x, y) for x, y in outer[keep:]] + [(x, y) for x, y in reversed(inner[keep:])]
                outline[0] = (outline[0][0], WINDOW[3])
                outline[-1] = (outline[-1][0], WINDOW[3])
            else:
                outline = outer + list(reversed(inner))
            outline = [(side * x, y) for x, y in outline]
            if side < 0:
                outline.reverse()
            p.slab(outline, wide, "wood_dark", at=(0, 0, z - wide / 2), bevel=0.012, grain=1)
            # Straps where the bend starts and where it ends.
            for (x, y), turn in (((1.60, 1.60), 0), ((1.20, 2.26), 52), ((1.60, 0.92), 0)):
                if side > 0 and z == 5.55 and y < WINDOW[3]:
                    continue
                if z in (RIBS[0], RIBS[-1]) and y < 1:
                    continue
                reach = deep * 0.5
                cx = x - reach if turn == 0 else x - reach * 0.72
                cy = y if turn == 0 else y - reach * 0.62
                p.box((side * cx, cy, z), (deep + 0.018, 0.052, wide + 0.014), "brass", turn=(0, 0, -turn * side), bevel=0.004)
                face = (side * (cx - (deep / 2 + 0.009) * (1 if turn == 0 else 0.62)), cy - (0 if turn == 0 else 0.055), z)
                p.screw(face, (-side, 0 if turn == 0 else -1.25, 0), "brass", 0.012)
    return p


def floor():
    p = Part("Deck", 3)
    r = p.random
    boards = 18
    w = 2 * HALF_WIDTH / boards
    for i in range(boards):
        x = -HALF_WIDTH + (i + 0.5) * w
        at = 0.0
        while at < BAY_END - 0.01:
            length = min(BAY_END - at, r.choice((1.1, 1.6, 2.0, 2.6)))
            if BAY_END - at - length < 0.4:
                length = BAY_END - at
            # The middle of the bay is diamond plate, let into the boards.
            if abs(x) < 0.56 and at + length > 3.5:
                length = 3.5 - at
                if length <= 0.02:
                    break
            shade = r.uniform(0.86, 1.08)
            p.box((x, -0.025 - r.uniform(0, 0.0015), at + length / 2), (w - 0.005, 0.05, length - 0.004), "wood",
                  grain=2, bevel=0.004, tint=(shade * 0.80, shade * 0.76, shade * 0.74))
            for end in (at + 0.05, at + length - 0.05):
                for dx in (-0.045, 0.045):
                    p.rivets([(x + dx, -0.002, end)], (0, 1, 0), "iron", 0.007, 5)
            at += length
            if abs(x) < 0.56 and at >= 3.5:
                break
    x_edge = 0.62
    for k, z in enumerate((3.5, 5.0, 6.5)):
        p.box((0, -0.02, z + 0.75), (2 * x_edge - 0.01, 0.04, 1.49), "grating", bevel=0.004, grain=2)
        for sx in (-1, 1):
            for dz in (0.08, 0.75, 1.42):
                p.screw((sx * (x_edge - 0.05), 0.0, z + dz), (0, 1, 0), "brass", 0.014)
    for side in (-1, 1):
        p.box((side * (x_edge + 0.012), 0.0, 5.75), (0.03, 0.012, 4.5), "brass", grain=2, bevel=0.004)
    p.box((0, 0.0, 3.488), (2 * x_edge + 0.05, 0.012, 0.03), "brass", bevel=0.004)
    return p


# ---- The front of the cabin ----------------------------------------------------------

BOW = (-0.34, 1.46, 1.20, 2.24)  # window: x from, x to, sill, crown


def bow_outline(grow=0.0, steps=8):
    """The big window: square at the sill, its top following the hull."""
    x0, x1, y0, y1 = BOW
    g = grow
    points = [(x1 + g, y0 - g), (x1 + g, 1.72 + g * 0.6)]
    points += [(1.32 + g * 0.8, 2.02 + g * 0.8), (1.04 + g * 0.4, y1 - 0.04 + g)]
    points += [(0.72, y1 + g), (0.02, y1 + g)]
    points += [(x0 + 0.08 - g * 0.5, y1 - 0.10 + g * 0.8), (x0 - g, y1 - 0.34)]
    points += [(x0 - g, y0 - g)]
    return points


def front():
    """The bow: a wall of boards around one big window, and the prow beyond it."""
    p = Part("Bow", 4)
    wall = [(x, y) for x, y in PROFILE] + [(-x, y) for x, y in reversed(PROFILE[:-1])]
    p.slab(wall, 0.05, "enamel_cream", at=(0, 0, -0.06), holes=[bow_outline(0.03)], bevel=0.0)
    # Green below, in riveted plates.
    for x0, x1 in ((-1.58, -0.45), (-0.43, 0.55), (0.57, 1.58)):
        p.box(((x0 + x1) / 2, 0.46, -0.012), (x1 - x0, 0.90, 0.03), "enamel_green", bevel=0.007)
        p.rivets([(x0 + 0.06 + i * (x1 - x0 - 0.12) / 7, 0.86, 0.003) for i in range(8)], (0, 0, 1), "steel", 0.010)
    # Frame: thick dark wood, then a brass lip holding the glass.
    p.slab(bow_outline(0.085), 0.085, "wood_dark", at=(0, 0, -0.045), holes=[bow_outline(0.0)], bevel=0.012, segments=2)
    p.slab(bow_outline(0.004), 0.035, "brass", at=(0, 0, -0.050), holes=[bow_outline(-0.026)], bevel=0.006)
    outline = bow_outline(0.044)
    count = len(outline)
    for i in range(count):
        a, b = outline[i], outline[(i + 1) % count]
        run = math.hypot(b[0] - a[0], b[1] - a[1])
        for k in range(max(1, round(run / 0.30))):
            t = (k + 0.5) / max(1, round(run / 0.30))
            p.screw((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, 0.042), (0, 0, 1), "brass", 0.015)
    # Glazing bars, a fan: they spring from the middle of the sill.
    for x0, x1 in ((0.32, 0.14), (0.80, 0.98)):
        lean = math.degrees(math.atan2(x0 - x1, BOW[3] - BOW[2]))
        long = math.hypot(x1 - x0, BOW[3] - BOW[2])
        p.box(((x0 + x1) / 2, (BOW[2] + BOW[3]) / 2, -0.030), (0.036, long, 0.045), "brass", turn=(0, 0, lean), bevel=0.010, grain=1)
    rail = [(BOW[0], 1.80, -0.030), (0.2, 1.885, -0.030), (0.56, 1.905, -0.030), (0.92, 1.885, -0.030), (BOW[1], 1.80, -0.030)]
    p.tube(rail, 0.014, "brass", sides=8, bend=0.2)
    return p


def glass():
    p = Part("Bow glass", 5)
    p.slab(bow_outline(-0.01), 0.004, "white", at=(0, 0, -0.036), bevel=0)
    return p


def gauge(p, at, radius, turn, needle, rim="brass", red=(0.15, 0.35), ticks=11):
    """A dial with no words on it: ticks, a red stretch and a needle."""
    with p.at(at, turn):
        p.lathe((0, 0, 0), [(0, -0.02), (radius * 1.02, -0.02), (radius * 1.18, 0.0), (radius * 1.18, 0.012), (radius * 1.0, 0.022),
                            (radius * 0.94, 0.012)], rim, sides=20, bevel=0)
        p.rod((0, 0.004, 0), radius * 0.97, 0.008, "paper", sides=20, bevel=0)
        for i in range(ticks):
            t = i / (ticks - 1)
            a = math.radians(-130 + 260 * t)
            big = i % 5 == 0
            hot = red[0] <= t <= red[1]
            with p.at((math.sin(a) * radius * 0.78, 0.0095, math.cos(a) * radius * 0.78), (0, math.degrees(a), 0)):
                p.box((0, 0, 0), (radius * (0.07 if big or hot else 0.04), 0.002, radius * (0.26 if big else 0.17)),
                      "enamel_red" if hot else "iron", bevel=0)
        a = -130 + 260 * needle
        with p.at((0, 0.014, 0), (0, a, 0)):
            p.box((0, 0, radius * 0.30), (radius * 0.055, 0.003, radius * 0.95), "enamel_red" if rim != "brass" else "iron", bevel=0)
            p.rod((0, 0, 0), radius * 0.13, 0.010, rim, sides=10, bevel=0)


def switch(p, at, turn, up=True, surface="steel"):
    with p.at(at, turn):
        p.rod((0, 0.004, 0), 0.016, 0.010, "brass", sides=8, bevel=0.002)
        p.rod((0, 0.024, 0.010 if up else -0.010), 0.005, 0.040, surface, sides=6, top=0.008, turn=(25 if up else -25, 0, 0), bevel=0)


def dash():
    """The console under the window. The lever itself moves, so it is a model of its own."""
    p = Part("Dash", 6)
    x0, x1 = -0.38, 1.56
    mid, wide = (x0 + x1) / 2, x1 - x0
    # Cabinet: two wooden cheeks with green doors between them.
    p.box((mid, 0.38, 0.10), (wide - 0.06, 0.72, 0.20), "wood", grain=0, bevel=0.01)
    doors = 4
    w = (wide - 0.10) / doors
    for i in range(doors):
        x = x0 + 0.05 + (i + 0.5) * w
        p.box((x, 0.36, 0.206), (w - 0.03, 0.56, 0.016), "enamel_green", bevel=0.008)
        p.box((x, 0.36, 0.217), (w - 0.13, 0.42, 0.012), "enamel_green", bevel=0.010, tint=(0.88, 0.88, 0.88))
        side = 1 if i % 2 == 0 else -1
        p.rod((x + side * (w / 2 - 0.05), 0.42, 0.236), 0.014, 0.05, "brass", axis="y", sides=8)
        for y in (0.16, 0.56):
            p.rod((x - side * (w / 2 - 0.018), y, 0.215), 0.010, 0.07, "brass", axis="y", sides=8)
    p.box((mid, 0.03, 0.11), (wide - 0.10, 0.06, 0.18), "iron", bevel=0.006)
    # The sloping top, leather-edged, and the upright board behind it.
    p.box((mid, 0.775, 0.17), (wide, 0.035, 0.40), "wood_dark", turn=(-14, 0, 0), bevel=0.010, grain=0)
    p.box((mid, 0.800, 0.165), (wide - 0.08, 0.018, 0.31), "steel", turn=(-14, 0, 0), bevel=0.005, tint=(0.75, 0.78, 0.80))
    p.tube([(x0, 0.722, 0.362), (x1, 0.722, 0.362)], 0.026, "leather", sides=10)
    for i in range(12):
        p.rivets([(x0 + 0.08 + i * (wide - 0.16) / 11, 0.742, 0.378)], (0, 0.7, 0.7), "brass", 0.008)
    p.box((mid, 0.985, 0.035), (wide, 0.33, 0.05), "wood", bevel=0.010, grain=0)
    p.box((mid, 0.985, 0.062), (wide - 0.09, 0.26, 0.012), "steel", bevel=0.005, tint=(0.70, 0.74, 0.76))
    p.box((mid, 1.165, 0.055), (wide + 0.02, 0.035, 0.12), "wood_dark", bevel=0.010, grain=0)
    p.box((mid, 1.186, 0.055), (wide - 0.04, 0.008, 0.075), "brass", bevel=0.003, grain=0)

    # Upright board: dials and lamps, a little too many.
    gauge(p, (-0.24, 0.985, 0.068), 0.080, (90, 0, 0), 0.62, red=(0.75, 1.0))
    gauge(p, (-0.03, 1.035, 0.068), 0.046, (90, 0, 0), 0.30, rim="steel", red=(0.0, 0.2))
    gauge(p, (-0.03, 0.920, 0.068), 0.046, (90, 0, 0), 0.71, rim="steel", red=(0.8, 1.0))
    gauge(p, (1.13, 0.985, 0.068), 0.090, (90, 0, 0), 0.44, red=(0.8, 1.0))
    gauge(p, (1.36, 1.030, 0.068), 0.050, (90, 0, 0), 0.52, rim="copper", red=(0.0, 0.15))
    for i in range(3):
        switch(p, (1.29 + i * 0.07, 0.905, 0.068), (90, 0, 0), up=i != 1)
    for i in range(4):
        switch(p, (0.11 + i * 0.055, 0.900, 0.068), (90, 0, 0), up=i % 3 != 0)
    # Sloping top: a trim wheel, throttles nobody dares touch, a mug ring.
    with p.at((mid, 0.812, 0.165), (-14, 0, 0)):
        for i, height in enumerate((0.3, 0.62, 0.45)):
            x = 0.42 + i * 0.075
            p.box((x, 0.0, 0.0), (0.016, 0.006, 0.17), "iron", bevel=0)
            p.box((x, 0.032, 0.085 - 0.17 * height), (0.010, 0.064, 0.012), "steel", bevel=0.002)
            p.ball((x, 0.072, 0.085 - 0.17 * height), 0.017, ("enamel_red", "wood_pale", "enamel_blue")[i], detail=2)
        for i in range(6):
            tint = [(0.25, 0.9, 0.35), (0.25, 0.9, 0.35), (0.10, 0.12, 0.10), (0.9, 0.35, 0.12), (0.10, 0.12, 0.10), (0.25, 0.9, 0.35)][i]
            lit = max(tint) > 0.3
            x = -0.62 + i * 0.052
            p.rod((x, 0.003, 0.09), 0.017, 0.010, "brass", sides=10, bevel=0.002)
            p.ball((x, 0.008, 0.09), 0.012, "glow" if lit else "rubber", tint=tint, squash=(1, 0.7, 1), detail=1)
        p.lathe((-0.55, 0.0, -0.03), [(0.0, 0.0), (0.052, 0.0), (0.052, 0.014), (0.040, 0.020), (0.0, 0.020)], "brass", sides=16)
        p.lathe((-0.55, 0.020, -0.03), [(0.058, 0.0), (0.070, 0.010), (0.058, 0.022), (0.046, 0.010), (0.058, 0.0)], "wood_dark", sides=18, bevel=0)
        for k in range(3):
            with p.at((-0.55, 0.031, -0.03), (0, k * 60, 0)):
                p.rod((0, 0, 0), 0.006, 0.115, "brass", axis="x", sides=6, bevel=0)
    # A lever needs a quadrant to run in.
    for side in (-1, 1):
        ring = arc((0, 0), 0.115, 10, 170, 12)
        inner = arc((0, 0), 0.086, 170, 10, 12)
        p.slab(ring + inner, 0.010, "brass", at=(LEVER_X + side * 0.036 - 0.005, 0.735, LEVER_Z), turn=(0, 90, 0), bevel=0.002)
    p.box((LEVER_X, 0.770, LEVER_Z), (0.125, 0.030, 0.26), "iron", bevel=0.006)
    for sx in (-1, 1):
        for sz in (-1, 1):
            p.screw((LEVER_X + sx * 0.048, 0.786, LEVER_Z + sz * 0.11), (0, 1, 0), "brass", 0.010)
    return p


def screen():
    """A round tube, seen from the pilot's side. The green is drawn by its own shader in the game."""
    p = Part("Scope tube", 7)
    with p.at((0.50, 0.985, 0.066), (90, 0, 0)):
        p.lathe((0, 0, 0), [(0.0, -0.01), (0.125, -0.01), (0.140, 0.0), (0.140, 0.020), (0.118, 0.034), (0.104, 0.018)], "copper", sides=24, bevel=0)
        for k in range(8):
            a = math.radians(22.5 + 45 * k)
            p.screw((math.sin(a) * 0.129, 0.027, math.cos(a) * 0.129), (0, 1, 0), "brass", 0.009)
    return p


def lever():
    """Pivots at (LEVER_X, 0.72, LEVER_Z). Amber, because a hand goes here."""
    p = Part("Lever", 8)
    y = LEVER_Y - 0.28
    p.rod((LEVER_X, y + 0.02, LEVER_Z), 0.020, 0.075, "steel", axis="x", sides=12)
    p.box((LEVER_X, y + 0.13, LEVER_Z), (0.022, 0.24, 0.034), "brass", bevel=0.007, grain=1)
    p.box((LEVER_X, y + 0.19, LEVER_Z + 0.026), (0.012, 0.12, 0.014), "steel", bevel=0.003)
    p.lathe((LEVER_X, y + 0.24, LEVER_Z), [(0, 0), (0.020, 0.0), (0.026, 0.012), (0.018, 0.024), (0.030, 0.042), (0.044, 0.068),
                                          (0.044, 0.088), (0.030, 0.110), (0.0, 0.118)], "white", tint=(1.0, 0.42, 0.045), sides=14)
    return p


def lantern_row():
    """Five bulbs on the sill count down to the launch: cages here, bulbs in the game."""
    p = Part("Countdown cages", 9)
    for i in range(5):
        x = LEVER_X - 0.24 + i * 0.12
        p.lathe((x, 1.190, 0.055), [(0, 0), (0.034, 0.0), (0.034, 0.012), (0.024, 0.020), (0.0, 0.020)], "brass", sides=12)
        for k in range(3):
            with p.at((x, 1.206, 0.055), (0, k * 60, 0)):
                p.tube([(-0.027, 0, 0), (-0.027, 0.060, 0), (0.027, 0.060, 0), (0.027, 0, 0)], 0.0024, "brass", sides=5, bend=0.026)
    return p


def theatre():
    """What the trader wants, as a toy theatre you put your face in."""
    p = Part("Theatre", 10)
    x, d, hw = SCOPE_X, SCOPE_DEPTH, SCOPE_HALF_WIDTH
    b, t = SCOPE_BOTTOM, SCOPE_TOP
    # The cupboard it stands on.
    p.box((x, 0.44, d / 2 - 0.02), (2 * hw - 0.02, 0.88, d - 0.06), "wood", grain=1, bevel=0.012)
    p.box((x, 0.035, d / 2 - 0.02), (2 * hw + 0.02, 0.07, d - 0.02), "wood_dark", bevel=0.010)
    for side in (-1, 1):
        p.box((x + side * 0.195, 0.44, d - 0.044), (0.35, 0.68, 0.016), "wood", grain=1, bevel=0.008, tint=(1.08, 1.05, 1.0))
        p.box((x + side * 0.195, 0.44, d - 0.032), (0.24, 0.56, 0.014), "wood", grain=1, bevel=0.012, tint=(0.88, 0.86, 0.84))
        p.lathe((x + side * 0.045, 0.50, d - 0.036), [(0, 0), (0.012, 0), (0.008, 0.012), (0.018, 0.026), (0.0, 0.034)], "brass", sides=10, turn=(90, 0, 0))
    p.box((x, b - 0.035, d / 2 + 0.005), (2 * hw + 0.07, 0.07, d + 0.05), "wood_dark", bevel=0.014, segments=2)
    # Cheeks, lid and the painted sky at the back.
    for side in (-1, 1):
        p.box((x + side * (hw + 0.005), (b + t) / 2, d / 2 - 0.01), (0.05, t - b, d - 0.04), "enamel_red", grain=1, bevel=0.010)
        for y in (b + 0.10, t - 0.10):
            p.rivets([(x + side * (hw + 0.030), y, 0.08 + i * 0.12) for i in range(4)], (side, 0, 0), "brass", 0.010)
    p.box((x, t + 0.02, d / 2 - 0.01), (2 * hw + 0.10, 0.05, d), "enamel_red", bevel=0.012)
    p.box((x, (b + t) / 2, 0.025), (2 * hw - 0.02, t - b, 0.012), "enamel_blue", bevel=0, tint=(0.62, 0.66, 0.80))
    r = p.random
    for _ in range(34):
        sx, sy = r.uniform(-0.37, 0.37), r.uniform(0.30, 0.82)
        s = r.choice((0.006, 0.006, 0.010))
        p.box((x + sx, b + sy, 0.033), (s, s, 0.002), "glow", bevel=0, tint=(0.75, 0.72, 0.55))
    # Four steps cut out of painted ply: how high a puppet stands is how much it is wanted.
    for step in range(4):
        y = b + 0.09 + step * 0.15 - 0.075
        wave = []
        for i in range(25):
            u = i / 24
            wave.append((-hw + 0.03 + u * (2 * hw - 0.06), y + 0.006 + 0.007 * math.sin(u * 2 * math.pi * 6 + step * 1.7)))
        outline = [(hw - 0.03, y - 0.012), *[(a, c) for a, c in reversed(wave)], (-hw + 0.03, y - 0.012)]
        outline = [(x + a, c) for a, c in outline]
        p.slab(outline, 0.012, "enamel_cream" if step % 2 else "white", at=(0, 0, 0.058 + 0.004 * (3 - step)), bevel=0.0,
               tint=(1, 1, 1) if step % 2 else (0.85, 0.72, 0.42))
    # Proscenium: an arch with a carved top, and curtains tied back.
    face = d + 0.005
    outer = [(x + hw + 0.045, b), (x + hw + 0.045, t + 0.02), *[(x + a, t + 0.02 + c) for a, c in arc((0, -0.42), 0.62, 45, 135, 10)],
             (x - hw - 0.045, t + 0.02), (x - hw - 0.045, b)]
    hole = [(x + hw - 0.05, b + 0.03), (x + hw - 0.05, t - 0.16), *[(x + a, t - 0.16 + c) for a, c in arc((0, -0.26), 0.45, 35, 145, 10)],
            (x - hw + 0.05, t - 0.16), (x - hw + 0.05, b + 0.03)]
    p.slab(outer, 0.030, "gilt", at=(0, 0, face - 0.030), holes=[hole], bevel=0.007)
    ring = [(a, c, face + 0.004) for a, c in hole]
    p.tube(ring, 0.011, "gilt", sides=8, bend=0.02, closed=True, tint=(1.1, 1.05, 1.0))
    for k in range(9):
        a = math.radians(45 + 90 * k / 8)
        p.ball((x + math.cos(a) * 0.565, t + 0.02 - 0.42 + math.sin(a) * 0.565, face + 0.004), 0.013, "glow", tint=(1.0, 0.72, 0.36), detail=1)
    for side in (-1, 1):
        for y in (b + 0.10, b + 0.27, b + 0.44):
            p.lathe((x + side * (hw - 0.002), y, face), [(0, 0), (0.026, 0), (0.020, 0.012), (0.012, 0.010), (0.0, 0.020)], "gilt", sides=8, turn=(90, 0, 0), bevel=0)
    for side in (-1, 1):
        curtain(p, x + side * (hw - 0.03), -side, b + 0.02, t - 0.02, d - 0.075)
    for i in range(12):
        u = (i + 0.5) / 12
        px = x - hw + 0.04 + u * (2 * hw - 0.08)
        drop = 0.10 + 0.035 * abs(math.sin(u * math.pi * 3))
        p.rod((px, t - 0.01 - drop / 2, d - 0.075), 0.036, drop, "velvet", sides=8, squash=None, bevel=0) if False else \
            p.ball((px, t - 0.03, d - 0.075), 0.045, "velvet", squash=(0.95, drop / 0.09 + 0.3, 0.5), detail=2)
    return p


def curtain(p, x, inward, low, high, z):
    """Velvet in folds, gathered at the waist by a gold cord."""
    import bmesh
    from mathutils import Vector
    b = bmesh.new()
    rows, folds = 12, 22
    grid = []
    for j in range(rows + 1):
        v = j / rows
        waist = 1 - 0.62 * math.exp(-((v - 0.42) / 0.20) ** 2)
        wide = 0.16 * waist * (0.80 + 0.35 * v)
        line = []
        for i in range(folds + 1):
            u = i / folds
            line.append(b.verts.new((x + inward * u * wide, low + v * (high - low), z + 0.022 * math.sin(u * math.pi * 7) * (0.45 + 0.55 * waist))))
        grid.append(line)
    for j in range(rows):
        for i in range(folds):
            f = (grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i])
            b.faces.new(f if inward < 0 else tuple(reversed(f)))
    p.add(b, "velvet", bevel=0, smooth=120, grain=1)
    y = low + 0.42 * (high - low)
    p.tube([(x, y, z + 0.03), (x + inward * 0.07, y - 0.012, z + 0.034), (x + inward * 0.075, y, z - 0.02), (x, y + 0.01, z - 0.02)],
           0.008, "gilt", sides=6, bend=0.02, closed=True)
    p.ball((x + inward * 0.035, y - 0.03, z + 0.036), 0.013, "gilt", squash=(1, 1.6, 1), detail=1)


def track():
    """The flight as a brass wire across the window, a bump for every jolt."""
    p = Part("Track", 11)
    y, z, a, b = 1.95, 0.07, -0.2, 1.35
    p.rod(((a + b) / 2, y, z), 0.0055, b - a, "brass", axis="x", sides=8, bevel=0)
    for x in (a - 0.02, b + 0.02):
        p.tube([(x, y, z), (x, y, -0.01)], 0.007, "brass", sides=6)
        p.lathe((x, y, 0.036), [(0, 0), (0.026, 0), (0.018, 0.012), (0, 0.014)], "brass", sides=12, turn=(90, 0, 0), bevel=0)
    p.lathe((a, y, z), [(0, -0.055), (0.030, -0.045), (0.052, -0.012), (0.052, 0.012), (0.030, 0.045), (0, 0.055)], "wood_pale", sides=14, bevel=0, smooth=70)
    p.ball((b, y, z), 0.085, "enamel_blue", detail=3)
    p.lathe((b, y, z), [(0.100, -0.004), (0.150, -0.002), (0.150, 0.002), (0.100, 0.004), (0.100, -0.004)], "gilt", sides=24, turn=(14, 0, 22), bevel=0)
    for i in range(1, 4):
        x = a + (b - a) * i / 4
        with p.at((x, y, z), (0, 0, 45)):
            for turn in (0, 45):
                p.lathe((0, 0, 0), [(0, -0.042), (0.034, 0), (0, 0.042)], "enamel_red", sides=4, turn=(0, turn, 0), bevel=0, smooth=10)
    return p


CABIN_FRONT = (shell, backing, ribs, floor, front, dash, screen, lever, lantern_row, theatre, track)
