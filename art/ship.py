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
    p.slab(bow_outline(-0.01), 0.004, "glass", at=(0, 0, -0.036), bevel=0)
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


def tube_glass():
    """The lit face of the round screen. Its UVs run 0 to 1, for a shader to draw on."""
    import bmesh
    p = Part("Tube", 13)
    b = bmesh.new()
    layer = b.loops.layers.uv.new("UVMap")
    rings, sides = 5, 24
    rows = [[b.verts.new((0, 0.020, 0))]]
    for r in range(1, rings + 1):
        q = r / rings
        rows.append([b.verts.new((0.106 * q * math.sin(2 * math.pi * k / sides), 0.020 - 0.012 * q * q, 0.106 * q * math.cos(2 * math.pi * k / sides))) for k in range(sides)])
    for low, high in zip(rows, rows[1:]):
        for k in range(sides):
            ring = [low[k % len(low)], high[k], high[(k + 1) % sides], low[(k + 1) % len(low)]]
            b.faces.new([v for i, v in enumerate(ring) if v not in ring[:i]])
    for f in b.faces:
        if f.normal.y < 0:
            f.normal_flip()
        for loop in f.loops:
            loop[layer].uv = (0.5 + loop.vert.co.x / 0.212, 0.5 - loop.vert.co.z / 0.212)
    with p.at((0.50, 0.985, 0.066), (90, 0, 0)):
        p.add(b, "tube", bevel=0, smooth=90, keep_uv=True)
    return p


def eye_sign():
    """Over the theatre: a carved eye that wants you to look."""
    p = Part("Eye sign", 14)
    lid = arc((0, -0.085), 0.155, 30, 150, 12) + arc((0, 0.085), 0.155, 210, 330, 12)
    p.slab([(x * 1.16, y * 1.25) for x, y in lid], 0.022, "gilt", at=(0, 0, -0.011), bevel=0.005)
    p.slab(lid, 0.012, "ceramic", at=(0, 0, 0.006), bevel=0.004)
    p.rod((0, 0, 0.018), 0.046, 0.014, "enamel_blue", axis="z", sides=20, bevel=0.003)
    p.rod((0, 0, 0.026), 0.024, 0.012, "rubber", axis="z", sides=16, bevel=0.003)
    p.ball((-0.014, 0.016, 0.032), 0.008, "glow", tint=(1, 0.95, 0.85), detail=1)
    for k in range(5):
        a = math.radians(50 + 20 * k)
        p.box((math.cos(a) * 0.150, math.sin(a) * 0.118 + 0.004, 0), (0.010, 0.050, 0.012), "gilt", turn=(0, 0, math.degrees(a) - 90), bevel=0.003)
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




# ---- Lived in ------------------------------------------------------------------------


def cushion(p, at, size, surface, turn=(0, 0, 0), tint=(1, 1, 1), sag=0.0, buttons=0):
    """A stuffed thing: fat in the middle, thin at the seams, piped round the edge."""
    import bmesh
    b = bmesh.new()
    sx, sy, sz = size
    nx, nz = 10, 8
    top, low = [], []
    for j in range(nz + 1):
        for i in range(nx + 1):
            u, v = i / nx * 2 - 1, j / nz * 2 - 1
            swell = (1 - abs(u) ** 3.2) * (1 - abs(v) ** 3.2)
            pinch = 1 - 0.05 * (abs(u) * abs(v)) ** 2
            dip = sag * math.exp(-(u * u + v * v) * 3)
            for k in range(buttons):
                bu = (k + 0.5) / buttons * 2 - 1
                dip += 0.30 * math.exp(-(((u - bu) * 5) ** 2 + (v * 4) ** 2))
            x, z = u * sx / 2 * pinch, v * sz / 2 * pinch
            top.append(b.verts.new((x, sy * (0.10 + 0.40 * swell - dip * 0.4) + 0.0, z)))
            low.append(b.verts.new((x, -sy * (0.10 + 0.40 * swell), z)))
    w = nx + 1
    for j in range(nz):
        for i in range(nx):
            a = j * w + i
            b.faces.new((top[a], top[a + w], top[a + w + 1], top[a + 1]))
            b.faces.new((low[a], low[a + 1], low[a + w + 1], low[a + w]))
    rim = [i for i in range(nx)] + [j * w + nx for j in range(nz)] + [nz * w + i for i in range(nx, 0, -1)] + [j * w for j in range(nz, 0, -1)]
    for a, c in zip(rim, rim[1:] + rim[:1]):
        b.faces.new((top[a], top[c], low[c], low[a]))
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    edge = [top[a].co.lerp(low[a].co, 0.5) for a in rim]
    with p.at(at, turn):
        p.add(b, surface, bevel=0, smooth=120, tint=tint)
        p.tube([tuple(e) for e in edge], 0.007, surface, sides=5, bend=0.01, steps=1, closed=True, tint=tuple(t * 0.75 for t in tint))


def bunk():
    """Somebody naps here between jolts: drawers below, a rail above, everything mended."""
    p = Part("Bunk", 20)
    z0, z1 = 0.80, 2.92
    mid, long = (z0 + z1) / 2, z1 - z0
    x = -1.31
    p.box((x, 0.21, mid), (0.56, 0.40, long), "wood", grain=2, bevel=0.012)
    p.box((x + 0.01, 0.025, mid), (0.50, 0.05, long - 0.06), "iron", bevel=0.004)
    for i in range(3):
        w = (long - 0.10) / 3
        z = z0 + 0.05 + (i + 0.5) * w
        out = 0.018 if i == 1 else 0.0  # one never shuts
        p.box((x + 0.286 + out, 0.215, z), (0.020, 0.28, w - 0.04), "wood", grain=2, bevel=0.008, tint=(1.10, 1.06, 1.0))
        p.box((x + 0.298 + out, 0.215, z), (0.012, 0.20, w - 0.13), "wood", grain=2, bevel=0.010, tint=(0.9, 0.88, 0.86))
        p.tube([(x + 0.300 + out, 0.235, z - 0.06), (x + 0.335 + out, 0.225, z - 0.05), (x + 0.335 + out, 0.225, z + 0.05), (x + 0.300 + out, 0.235, z + 0.06)],
               0.007, "brass", sides=6, bend=0.02)
    p.box((x + 0.02, 0.425, mid), (0.62, 0.030, long + 0.04), "wood_dark", grain=2, bevel=0.010)
    p.tube([(x + 0.30, 0.445, z0 + 0.02), (x + 0.30, 0.50, z0 + 0.02), (x + 0.30, 0.50, z0 + 0.50), (x + 0.30, 0.445, z0 + 0.50)], 0.010, "brass", bend=0.05)
    cushion(p, (x, 0.500, z0 + 0.54), (0.55, 0.15, 1.02), "leather", sag=0.35, buttons=0)
    cushion(p, (x, 0.500, z1 - 0.54), (0.55, 0.15, 1.02), "leather", sag=0.12, tint=(1.08, 1.0, 0.95))
    # A patch in another cloth, stitched by someone in a hurry.
    p.box((x + 0.06, 0.572, z1 - 0.60), (0.15, 0.006, 0.12), "canvas", turn=(0, 14, 0), bevel=0.002)
    for i in range(10):
        a = i / 10 * 2 * math.pi
        dx, dz = max(-1, min(1, 1.5 * math.cos(a))) * 0.068, max(-1, min(1, 1.5 * math.sin(a))) * 0.053
        p.box((x + 0.06 + dx, 0.577, z1 - 0.60 + dz), (0.016, 0.003, 0.004), "paper", turn=(0, 14 + (0 if abs(dz) > 0.05 else 90), 0), bevel=0)
    cushion(p, (x - 0.10, 0.70, z0 + 0.13), (0.42, 0.15, 0.32), "velvet", turn=(-62, 0, 0), sag=0.2)
    cushion(p, (x - 0.06, 0.66, z0 + 0.33), (0.36, 0.13, 0.28), "canvas", turn=(-48, 9, 0), tint=(1.05, 0.98, 0.78), sag=0.2)
    # A wool blanket, half folded, sliding off the edge.
    import bmesh
    b = bmesh.new()
    grid = []
    for j in range(13):
        v = j / 12
        row = []
        for i in range(9):
            u = i / 8
            over = v * 0.86
            if over < 0.55:
                px, py = x - 0.24 + over, 0.585 + 0.010 * math.sin(u * 9 + v * 4)
            else:
                px, py = x + 0.315 + 0.012 * math.sin(u * 11), 0.585 - (over - 0.55)
            row.append(b.verts.new((px, py + 0.006 * math.sin(v * 13), z1 - 0.92 + u * 0.36 + 0.03 * v * math.sin(v * 5))))
        grid.append(row)
    for j in range(12):
        for i in range(8):
            b.faces.new((grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]))
    b.normal_update()
    made = bmesh.ops.solidify(b, geom=list(b.faces), thickness=0.014)
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    p.add(b, "wool", bevel=0, smooth=100, tint=(1.0, 0.98, 0.92))
    for i in range(3):
        p.box((x - 0.05 + i * 0.05, 0.601, z1 - 0.74), (0.018, 0.004, 0.35), "enamel_red", bevel=0)
    # The shelf over it, railed so nothing falls on the sleeper.
    y = 1.36
    p.box((-1.50, y, mid), (0.20, 0.026, long - 0.1), "wood_dark", grain=2, bevel=0.007)
    for z in (z0 + 0.12, mid, z1 - 0.12):
        p.slab([(0, 0), (0.17, 0), (0.13, -0.035), (0.05, -0.07), (0.025, -0.17), (0, -0.19)], 0.022, "brass", at=(-1.595, y - 0.012, z - 0.011), bevel=0.003)
    p.tube([(-1.58, y + 0.075, z0 + 0.07), (-1.412, y + 0.075, z0 + 0.07), (-1.412, y + 0.075, z1 - 0.07), (-1.58, y + 0.075, z1 - 0.07)], 0.007, "brass", bend=0.03)
    for i in range(7):
        p.rod((-1.412, y + 0.044, z0 + 0.10 + i * (long - 0.20) / 6), 0.004, 0.066, "brass", sides=6, bevel=0)
    return p


def shelf_things():
    """What lives on the bunk shelf: books, tins, a radio, a plant that is doing well, considering."""
    p = Part("Shelf things", 21)
    r = p.random
    y = 1.373
    z = 0.92
    for i in range(9):
        thick, tall, deep = r.uniform(0.018, 0.042), r.uniform(0.13, 0.20), r.uniform(0.10, 0.14)
        lean = (-13, 0, 0) if i == 8 else (0, 0, 0)
        surface = r.choice(("leather", "enamel_blue", "velvet", "canvas", "enamel_green", "enamel_red"))
        with p.at((-1.505, y, z + thick / 2 + (0.012 if i == 8 else 0)), lean):
            p.box((0, tall / 2, 0), (deep, tall, thick), surface, grain=1, bevel=0.004)
            p.box((-0.004, tall / 2, 0), (deep - 0.004, tall - 0.014, thick - 0.008), "paper", bevel=0)
            for h in (0.2, 0.8):
                p.box((deep / 2, tall * h, 0), (0.004, 0.006, thick + 0.002), "gilt", bevel=0)
        z += thick + 0.003
    # A wireless with one big eye.
    with p.at((-1.50, y, 1.56), (0, 0, 0)):
        body = [(-0.13, 0), (0.13, 0), (0.13, 0.10), *arc((0, 0.10), 0.13, 10, 170, 9), (-0.13, 0.10)]
        with p.at((0, 0, 0), (0, 90, 0)):
            p.slab(body, 0.12, "wood", at=(0, 0, -0.06), bevel=0.010, segments=2)
            p.slab(arc((0, 0.145), 0.066, 0, 342, 19), 0.006, "canvas", at=(0, 0, 0.058), bevel=0)
            for i in range(-2, 3):
                p.box((i * 0.024, 0.145, 0.067), (0.007, 2 * math.sqrt(0.066 ** 2 - (i * 0.024) ** 2), 0.007), "wood_dark", bevel=0.002)
            p.box((0, 0.040, 0.061), (0.15, 0.030, 0.006), "glow", tint=(0.85, 0.55, 0.22), bevel=0)
            p.box((0.022, 0.040, 0.0655), (0.003, 0.032, 0.003), "enamel_red", bevel=0)
            for i in (-1, 1):
                p.lathe((i * 0.098, 0.040, 0.060), [(0, 0), (0.016, 0), (0.013, 0.014), (0, 0.016)], "ceramic", sides=10, turn=(90, 0, 0), bevel=0)
        p.tube([(-0.03, 0.21, 0.10), (-0.05, 0.40, 0.16), (-0.02, 0.55, 0.13)], 0.0025, "steel", sides=5, bend=0.1)
    # Tins, stacked; one is a pen pot.
    for at, rad, tall, s in (((-1.51, 0, 1.79), 0.045, 0.11, "enamel_red"), ((-1.51, 0, 1.89), 0.040, 0.085, "enamel_cream"), ((-1.508, 0.088, 1.888), 0.036, 0.06, "enamel_blue")):
        p.lathe((at[0], y + at[1], at[2]), [(0, 0), (rad, 0), (rad, 0.006), (rad * 0.96, 0.010), (rad * 0.96, tall - 0.01), (rad, tall - 0.006), (rad, tall), (rad * 0.88, tall), (rad * 0.88, tall - 0.012), (0, tall - 0.012)], s, sides=16, bevel=0)
    for i in range(4):
        p.rod((-1.51 + r.uniform(-0.02, 0.02), y + 0.16, 1.79 + r.uniform(-0.02, 0.02)), 0.004, 0.14, ("wood_pale", "enamel_blue", "brass", "wood_pale")[i], sides=6, turn=(r.uniform(-14, 14), 0, r.uniform(-14, 14)), bevel=0)
    # The plant.
    with p.at((-1.50, y, 2.62)):
        p.lathe((0, 0, 0), [(0, 0), (0.050, 0), (0.066, 0.095), (0.074, 0.095), (0.074, 0.115), (0.060, 0.115), (0.058, 0.100), (0, 0.100)], "copper", sides=14, bevel=0)
        p.rod((0, 0.098, 0), 0.058, 0.01, "soil", sides=12, bevel=0)
        for i in range(11):
            a, out, drop = i * 2.4, r.uniform(0.09, 0.17), r.uniform(-0.16, 0.12)
            leaf_vine(p, (0, 0.10, 0), a, out, drop, r)
    return p


def leaf_vine(p, at, a, out, drop, r, surface="leaf"):
    x, y, z = at
    dx, dz = math.cos(a), math.sin(a)
    if x + dx * out < -1.0 and False:
        return
    dx = dx * (0.45 if dx < 0 else 1.0)
    points = [(x, y, z), (x + dx * out * 0.5, y + 0.06 + max(0, drop) * 0.5, z + dz * out * 0.5), (x + dx * out, y + drop, z + dz * out)]
    p.tube(points, 0.0032, surface, sides=4, bend=0.05, steps=3, tint=(0.8, 0.8, 0.7))
    for k in range(3):
        t = (k + 1) / 3
        i = min(1, int(t * 2 - 0.01))
        q = [points[i][j] + (points[i + 1][j] - points[i][j]) * (t * 2 - i) for j in range(3)]
        size = r.uniform(0.035, 0.055)
        leaf = [(0, 0), (size * 0.42, size * 0.35), (size * 0.36, size * 0.8), (0, size * 1.25), (-size * 0.36, size * 0.8), (-size * 0.42, size * 0.35)]
        p.slab(leaf, 0.003, surface, at=q, turn=(r.uniform(25, 95), -math.degrees(a) + 90 + r.uniform(-50, 50), 0), bevel=0, smooth=20)


def left_wall():
    """Hooks, a coat, the speaking tube, the pipes and the wheel that shuts them."""
    p = Part("Cabin fittings", 22)
    # Pipes along the crown, over to the bay.
    for off, rad, s in ((0.0, 0.030, "copper"), (0.085, 0.018, "enamel_red"), (0.140, 0.014, "steel")):
        p.tube([(-1.36 + off * 0.8, 1.98 + off * 0.75, 0.10), (-1.36 + off * 0.8, 1.98 + off * 0.75, 7.90)], rad, s, sides=8)
    for z in (0.62, 2.40, 3.70, 4.88, 6.25, 7.45):
        p.slab([(-0.05, -0.05), (0.20, 0.13), (0.17, 0.17), (-0.08, -0.01)], 0.03, "iron", at=(-1.36, 1.99, z), bevel=0.003)
    for z in (1.10, 3.45, 5.60):
        p.lathe((-1.36, 1.98, z), [(0, -0.030), (0.046, -0.030), (0.050, -0.018), (0.050, 0.018), (0.046, 0.030), (0, 0.030)], "brass", sides=8, turn=(90, 0, 0), bevel=0)
    # A valve wheel over the head of the bunk.
    with p.at((-1.33, 1.90, 0.62), (0, 0, -52)):
        p.rod((0, 0.04, 0), 0.010, 0.10, "brass", bevel=0)
        ring = [(0.075 * math.cos(a), 0.095, 0.075 * math.sin(a)) for a in (2 * math.pi * k / 16 for k in range(16))]
        p.tube(ring, 0.0085, "enamel_red", sides=6, closed=True, bend=0.01, steps=1)
        for k in range(3):
            with p.at((0, 0.095, 0), (0, k * 60, 0)):
                p.rod((0, 0, 0), 0.0055, 0.15, "enamel_red", axis="x", sides=6, bevel=0)
    # Hooks by the bulkhead, and the coat of whoever is on watch.
    p.box((-1.585, 1.52, 3.02), (0.022, 0.07, 0.20), "wood_dark", grain=2, bevel=0.006)
    for z in (2.97, 3.07):
        p.tube([(-1.575, 1.525, z), (-1.53, 1.515, z), (-1.51, 1.545, z)], 0.006, "brass", sides=6, bend=0.03)
    return p


def trophies():
    """The cabinet on the wall: four lined niches for the only things worth keeping."""
    p = Part("Trophy cabinet", 23)
    z0, z1 = 0.70, 2.80
    mid, long = (z0 + z1) / 2, z1 - z0
    front = 1.255
    deep = HALF_WIDTH - front
    x = (front + HALF_WIDTH) / 2
    # Below: a chest of shallow chart drawers.
    p.box((x + 0.012, 0.41, mid), (deep - 0.02, 0.80, long - 0.04), "wood", grain=2, bevel=0.012)
    p.box((x + 0.02, 0.03, mid), (deep - 0.03, 0.06, long - 0.08), "iron", bevel=0.004)
    for col in range(3):
        w = (long - 0.10) / 3
        z = z0 + 0.05 + (col + 0.5) * w
        rows = (3, 4, 3)[col]
        for row in range(rows):
            h = 0.70 / rows
            y = 0.09 + (row + 0.5) * h
            out = 0.03 if (col, row) == (1, 2) else 0
            p.box((front + 0.004 - out, y, z), (0.022, h - 0.022, w - 0.03), "wood", grain=2, bevel=0.007, tint=(1.08, 1.04, 0.98))
            for dz in (-0.13, 0.13):
                p.lathe((front - 0.006 - out, y, z + dz), [(0, 0), (0.012, 0), (0.008, 0.010), (0.015, 0.022), (0, 0.027)], "brass", sides=8, turn=(0, 0, 90), bevel=0)
    # A corner of a chart, shut in the drawer.
    p.box((front - 0.030, 0.565, 1.86), (0.10, 0.002, 0.13), "paper", turn=(0, 20, 14), bevel=0)
    p.box((x, 0.835, mid), (deep + 0.05, 0.035, long + 0.03), "wood_dark", grain=2, bevel=0.012, segments=2)
    # The niches.
    low, high = 0.865, 1.400
    p.box((HALF_WIDTH - 0.012, (low + high) / 2, mid), (0.018, high - low, long - 0.04), "velvet", grain=2, bevel=0)
    p.box((x + 0.01, 0.885, mid), (deep - 0.03, 0.045, long - 0.04), "wood", grain=2, bevel=0.004)
    p.box((x + 0.01, 0.911, mid), (deep - 0.06, 0.006, long - 0.08), "velvet", grain=2, bevel=0)
    p.box((x, high + 0.020, mid), (deep + 0.03, 0.045, long + 0.02), "wood_dark", grain=2, bevel=0.012, segments=2)
    for i in range(5):
        z = z0 + 0.05 + i * 0.5
        p.box((x + 0.01, (low + high) / 2, z), (deep - 0.02, high - low, 0.034 if 0 < i < 4 else 0.05), "wood", grain=1, bevel=0.007)
        p.box((front + 0.012, (low + high) / 2, z), (0.024, high - low, 0.052), "wood_dark", grain=1, bevel=0.008)
    for i in range(4):
        z = shelf_z(i)
        arch = [(0.226, 0), (0.226, 0.09), (-0.226, 0.09), (-0.226, 0), *[(a, c) for a, c in arc((0, -0.21), 0.30, 135, 45, 10)]]
        p.slab(arch, 0.018, "gilt", at=(front + 0.002, high - 0.092, z), turn=(0, 90, 0), bevel=0.004)
        p.lathe((x, high - 0.004, z), [(0, 0), (0.030, 0), (0.026, -0.016), (0.012, -0.020), (0, -0.018)], "brass", sides=10, bevel=0)
        p.ball((x, high - 0.024, z), 0.011, "glow", tint=(1.0, 0.72, 0.36), detail=1)
        p.box((front - 0.001, 0.868, z), (0.006, 0.030, 0.16), "brass", bevel=0.003)
    # On top: a globe of nowhere, a stoppered bottle with a ship in it, a clock that is asleep.
    top = high + 0.043
    with p.at((x + 0.02, top, 1.02)):
        p.lathe((0, 0, 0), [(0, 0), (0.065, 0), (0.060, 0.014), (0.018, 0.022), (0.012, 0.06), (0, 0.06)], "wood_dark", sides=14, bevel=0)
        p.tube([(math.cos(a) * 0.105, 0.165 + math.sin(a) * 0.105, 0) for a in (math.radians(d) for d in range(-105, 76, 15))], 0.006, "brass", sides=6, bend=0.02, steps=1)
        p.ball((0, 0.165, 0), 0.088, "enamel_blue", detail=3, turn=(0, 0, 23))
        for a, h, s in ((20, 0.02, 0.045), (75, -0.02, 0.06), (150, 0.035, 0.04), (215, -0.01, 0.055), (290, 0.01, 0.05)):
            q = math.sqrt(0.0875 ** 2 - h * h)
            p.ball((math.cos(math.radians(a)) * (q - s * 0.13), 0.165 + h, math.sin(math.radians(a)) * (q - s * 0.13)), s * 0.62, "leaf", squash=(0.55, 0.8, 1.0), detail=1, turn=(0, -a, 0), tint=(1.1, 1.0, 0.7))
    with p.at((x + 0.02, top + 0.052, 2.10), (0, 90, 0)):
        for dx in (-0.09, 0.09):
            p.slab([(-0.05, -0.052), (0.05, -0.052), (0.05, -0.02), (0.02, -0.035), (-0.02, -0.035), (-0.05, -0.02)], 0.018, "wood_dark", at=(dx, 0, 0), turn=(0, 90, 0), bevel=0.003)
        p.box((0, -0.026, 0), (0.17, 0.008, 0.05), "enamel_blue", bevel=0.002)
        p.slab([(-0.06, 0), (0.07, 0), (0.055, -0.018), (-0.045, -0.018)], 0.022, "wood", at=(0, -0.006, -0.011), bevel=0.003)
        for mx, mh in ((-0.022, 0.044), (0.022, 0.038)):
            p.rod((mx, mh / 2 - 0.004, 0), 0.0016, mh, "wood_dark", sides=5, bevel=0)
            p.slab([(-0.017, 0.004), (0.017, 0.004), (0.013, mh - 0.010), (-0.013, mh - 0.010)], 0.002, "canvas", at=(mx, 0, -0.004), bevel=0, tint=(1.2, 1.2, 1.1))
        p.rod((0.178, 0, 0), 0.015, 0.03, "wood_pale", axis="x", sides=8)
    return p


def bottle():
    p = Part("Bottle glass", 24)
    top, x = 1.443, (1.255 + HALF_WIDTH) / 2
    with p.at((x + 0.02, top + 0.052, 2.10), (0, 90, 0)):
        with p.at((0, 0, 0), (0, 0, -90)):
            p.lathe((0, 0, 0), [(0, -0.125), (0.044, -0.125), (0.052, -0.110), (0.052, 0.080), (0.040, 0.110), (0.018, 0.128), (0.018, 0.165), (0.022, 0.172), (0.0, 0.172)], "glass", sides=16, bevel=0, smooth=70)
    return p


# ---- The bay ---------------------------------------------------------------------------


def cell_z(c):
    return 7.3 - (c % 4) * CELL_PITCH


CELL_X = -HALF_WIDTH + RACK_DEPTH / 2


def rack():
    """Eight places for sixteen cells of goods. The far end is plumbed for cold."""
    p = Part("Rack", 30)
    length = 4 * CELL_PITCH
    mid = (cell_z(0) + cell_z(3)) / 2
    front = CELL_X + RACK_DEPTH / 2
    for row, top in enumerate((0.42 - CRATE / 2, 1.04 - CRATE / 2)):
        # Slats, a lipped front rail, a brass strip where crates drag over it.
        slats = 5
        for i in range(slats):
            x = CELL_X - RACK_DEPTH / 2 + (i + 0.5) * RACK_DEPTH / slats
            for half in (-1, 1):
                p.box((x, top - 0.020, mid + half * length / 4), (RACK_DEPTH / slats - 0.012, 0.028, length / 2 - 0.004), "wood", grain=2, bevel=0.005,
                      tint=(0.92, 0.9, 0.88))
        p.box((front + 0.012, top - 0.035, mid), (0.040, 0.075, length + 0.06), "wood_dark", grain=2, bevel=0.010)
        p.box((front + 0.012, top + 0.004, mid), (0.034, 0.006, length + 0.04), "brass", grain=2, bevel=0.002)
        for i in range(5):
            z = cell_z(0) + CELL_PITCH / 2 - i * CELL_PITCH
            p.box((CELL_X, top - 0.052, z), (RACK_DEPTH, 0.035, 0.050), "iron", bevel=0.006)
            p.rivets([(front + 0.033, top - 0.035, z + d) for d in (-0.045, 0.045)], (1, 0, 0), "brass", 0.011)
    # Posts stand at the back, because long pieces lie across two places.
    for i in range(5):
        z = cell_z(0) + CELL_PITCH / 2 - i * CELL_PITCH
        p.box((-HALF_WIDTH + 0.030, 0.74, z), (0.055, 1.46, 0.062), "wood_dark", grain=1, bevel=0.010)
        for y in (0.30, 0.92, 1.38):
            p.box((-HALF_WIDTH + 0.036, y, z), (0.058, 0.040, 0.074), "brass", bevel=0.004)
        # Feet at the front carry the bottom shelf and stop there.
        p.box((front - 0.02, 0.085, z), (0.050, 0.17, 0.050), "iron", bevel=0.007)
        # A hook and a strap end at every place, for the look of being tied down.
        if i < 4 and i != 0:
            zc = z - CELL_PITCH / 2
            p.tube([(-HALF_WIDTH + 0.03, 1.30, zc - 0.10), (-HALF_WIDTH + 0.07, 1.27, zc - 0.05), (-HALF_WIDTH + 0.075, 1.27, zc + 0.05), (-HALF_WIDTH + 0.03, 1.30, zc + 0.10)], 0.006, "leather", sides=5, bend=0.04)
            p.tube([(-HALF_WIDTH + 0.055, 1.268, zc), (-HALF_WIDTH + 0.075, 1.16, zc + 0.01), (-HALF_WIDTH + 0.06, 1.06, zc - 0.02)], 0.010, "canvas", sides=4, bend=0.05, tint=(1.0, 0.9, 0.7))
    p.box((-HALF_WIDTH + 0.030, 1.485, mid), (0.080, 0.050, length + 0.10), "wood_dark", grain=2, bevel=0.012)
    # Rope lattice at the back of the upper shelf.
    for i in range(1, 4):
        z = cell_z(i)
        for a, b in (((0.90, -0.30), (1.44, 0.30)), ((1.44, -0.30), (0.90, 0.30))):
            p.tube([(-HALF_WIDTH + 0.020, a[0], z + a[1]), (-HALF_WIDTH + 0.028, b[0], z + b[1])], 0.007, "canvas", sides=5, tint=(1.05, 0.92, 0.68))
        p.ball((-HALF_WIDTH + 0.030, 1.17, z), 0.016, "canvas", detail=1, tint=(1.0, 0.86, 0.62))
    return p


def cold():
    """The cold place at the far end: coils, frost and one brave little fan."""
    p = Part("Cold plumbing", 31)
    z = cell_z(0)
    back = -HALF_WIDTH + 0.035
    for low, high in ((0.26, 0.76), (0.88, 1.42)):
        points = []
        runs = 6
        for i in range(runs):
            y = low + (high - low) * i / (runs - 1)
            ends = [z - 0.27, z + 0.27] if i % 2 == 0 else [z + 0.27, z - 0.27]
            points += [(back + 0.02, y, ends[0]), (back + 0.02, y, ends[1])]
        p.tube(points, 0.013, "copper", sides=7, bend=0.05, steps=4)
        for dz in (-0.18, 0.0, 0.18):
            p.box((back + 0.012, (low + high) / 2, z + dz), (0.012, high - low + 0.05, 0.022), "steel", grain=1, bevel=0.003)
    end = z + CELL_PITCH / 2 + 0.030
    p.box((CELL_X, 0.80, end), (RACK_DEPTH, 1.36, 0.035), "enamel_cream", grain=1, bevel=0.010, tint=(0.88, 0.98, 1.06))
    for y in (0.20, 0.80, 1.40):
        p.rivets([(CELL_X - 0.22 + i * 0.11, y, end - 0.018) for i in range(5)], (0, 0, -1), "steel", 0.010)
    # Ice, where the pipes sweat.
    r = p.random
    for _ in range(26):
        y = r.choice((0.26, 0.36, 0.46, 0.56, 0.66, 0.76, 0.88, 0.99, 1.10, 1.21, 1.32, 1.42))
        dz = r.uniform(-0.27, 0.27)
        long = r.uniform(0.02, 0.07)
        p.rod((back + 0.024, y - long / 2 - 0.008, z + dz), 0.002, long, "ice", top=0.009, sides=5, bevel=0, smooth=20)
    for _ in range(16):
        p.ball((CELL_X + r.uniform(-0.26, 0.24), r.choice((0.222, 0.842)), z + 0.29 + r.uniform(-0.03, 0.03)), r.uniform(0.02, 0.05), "ice",
               squash=(1, 0.35, 0.8), detail=1, smooth=20)
    p.tube([(back + 0.02, 0.26, z + 0.27), (back + 0.02, 0.10, z + 0.29), (back + 0.02, 0.10, z + 0.58)], 0.016, "copper", bend=0.05)
    p.tube([(back + 0.02, 1.42, z - 0.27), (back + 0.02, 1.56, z - 0.27), (-1.37, 1.94, z - 0.27)], 0.016, "copper", bend=0.06)
    gauge(p, (back + 0.045, 1.57, z + 0.10), 0.045, (0, 0, -90), 0.08, red=(0.0, 0.2))
    return p


def window_side():
    """The bay's long window: a brass-framed strip under the curve of the hull."""
    p = Part("Bay window", 32)
    z0, z1, sill, head = WINDOW
    mid, long = (z0 + z1) / 2, z1 - z0
    x = HALF_WIDTH
    below = (z0 - 0.05, z1 + 0.05)
    panels = 4
    w = (below[1] - below[0]) / panels
    for i in range(panels):
        z = below[0] + (i + 0.5) * w
        p.box((x + 0.02, (sill - 0.06) / 2, z), (0.04, sill - 0.07, w - 0.012), "enamel_green", grain=2, bevel=0.007)
        p.rivets([(x, sill - 0.13, z + (j / 5 - 0.5) * (w - 0.1)) for j in range(6)], (-1, 0, 0), "steel", 0.010)
    p.box((x - 0.012, 0.05, mid), (0.026, 0.10, long + 0.1), "wood_dark", grain=2, bevel=0.008)
    p.box((x - 0.045, sill - 0.022, mid), (0.17, 0.045, long + 0.08), "wood_dark", grain=2, bevel=0.012, segments=2)
    p.box((x - 0.010, head + 0.020, mid), (0.075, 0.050, long + 0.06), "wood_dark", grain=2, bevel=0.010)
    # Two panes with round corners, let into one frame.
    outline = [(z0 - 0.03, sill - 0.01), (z1 + 0.03, sill - 0.01), (z1 + 0.03, head + 0.01), (z0 - 0.03, head + 0.01)]
    half = long / 2
    holes = [round_rect(z0 + half * (k + 0.5), (sill + head) / 2, half - 0.09, head - sill - 0.09, 0.13, 6) for k in range(2)]
    turn = (0, -90, 0)
    p.slab([(z, y) for z, y in outline], 0.045, "enamel_cream", at=(x + 0.050, 0, 0), turn=turn, holes=holes, bevel=0.006)
    for k, hole in enumerate(holes):
        cz, cy = z0 + half * (k + 0.5), (sill + head) / 2
        ring = [(cz + (z - cz) * 1.045, cy + (y - cy) * 1.075) for z, y in hole]
        inner = [(cz + (z - cz) * 0.975, cy + (y - cy) * 0.960) for z, y in hole]
        p.slab(ring, 0.030, "brass", at=(x + 0.020, 0, 0), turn=turn, holes=[inner], bevel=0.006)
        count = len(ring)
        for i in range(0, count, 3):
            z, y = ring[i]
            q = (cz + (z - cz) * 0.985, cy + (y - cy) * 0.972)
            p.screw((x - 0.010, q[1], q[0]), (-1, 0, 0), "brass", 0.012)
    return p


def bay_glass():
    p = Part("Bay glass", 33)
    z0, z1, sill, head = WINDOW
    p.box((HALF_WIDTH + 0.030, (sill + head) / 2, (z0 + z1) / 2), (0.004, head - sill - 0.04, z1 - z0 - 0.04), "glass", bevel=0)
    return p


def bay_things():
    """Along the window wall: the tool rack, a bucket for leaks, the fire axe nobody has needed."""
    p = Part("Bay things", 34)
    r = p.random
    x = HALF_WIDTH
    # Heating pipes under the sill, with a drying sock and a pair of gloves.
    for y in (0.24, 0.38, 0.52):
        p.tube([(x - 0.075, y, 4.45), (x - 0.075, y, 6.70)], 0.022, "enamel_cream", sides=10, tint=(0.95, 0.93, 0.88))
    for z in (4.45, 5.00, 5.55, 6.10, 6.70):
        p.box((x - 0.075, 0.38, z), (0.045, 0.40, 0.055), "enamel_cream", grain=1, bevel=0.012)
        p.box((x - 0.030, 0.38, z), (0.06, 0.05, 0.03), "iron", bevel=0.004)
    p.lathe((x - 0.075, 0.62, 4.45), [(0, 0), (0.018, 0), (0.018, 0.02), (0.034, 0.026), (0.034, 0.045), (0, 0.045)], "brass", sides=10, bevel=0)
    sock = [(-0.035, 0), (0.035, 0), (0.035, -0.15), (0.085, -0.20), (0.075, -0.245), (0.0, -0.235), (-0.035, -0.17)]
    p.slab(sock, 0.018, "wool", at=(x - 0.100, 0.555, 5.30), turn=(0, -90, 3), bevel=0.006, segments=2)
    p.box((x - 0.110, 0.445, 5.30), (0.021, 0.022, 0.074), "enamel_red", bevel=0.004)
    # Between the window and the bulkhead: tools on leather loops.
    p.box((x - 0.012, 1.32, 3.72), (0.024, 0.62, 0.78), "wood", grain=2, bevel=0.008)
    for y in (1.52, 1.22):
        p.box((x - 0.030, y, 3.72), (0.010, 0.035, 0.74), "leather", grain=2, bevel=0.002)
    for i, kind in enumerate(("spanner", "hammer", "driver", "spanner", "saw")):
        z = 3.44 + i * 0.135
        with p.at((x - 0.045, 1.37, z), (0, -90, r.uniform(-3, 3))):
            if kind == "spanner":
                p.box((0, 0, 0), (0.022, 0.26, 0.008), "steel", bevel=0.003)
                p.slab([(0.0, 0.0), (0.030, 0.012), (0.034, 0.045), (0.016, 0.052), (0.012, 0.030), (-0.012, 0.030), (-0.016, 0.052), (-0.034, 0.045), (-0.030, 0.012)], 0.010, "steel", at=(0, 0.115, -0.005), bevel=0.002)
            elif kind == "hammer":
                p.rod((0, -0.02, 0), 0.011, 0.30, "wood_pale", sides=8)
                p.box((0, 0.14, 0), (0.115, 0.036, 0.034), "iron", bevel=0.006)
            elif kind == "driver":
                p.rod((0, 0.06, 0), 0.004, 0.16, "steel", sides=6, bevel=0)
                p.lathe((0, -0.12, 0), [(0, 0), (0.014, 0.004), (0.017, 0.05), (0.013, 0.09), (0.006, 0.10), (0, 0.10)], "enamel_red", sides=8, bevel=0)
            else:
                p.slab([(-0.045, 0.14), (0.045, 0.14), (0.018, -0.12), (-0.030, -0.12)], 0.003, "steel", at=(0, 0, 0), bevel=0)
                p.slab(round_rect(0, 0.18, 0.10, 0.09, 0.02, 3), 0.018, "wood_pale", at=(0, 0, -0.008), holes=[round_rect(0, 0.18, 0.055, 0.045, 0.015, 3)], bevel=0.003)
    p.box((x - 0.070, 0.965, 3.72), (0.14, 0.030, 0.78), "wood_dark", grain=2, bevel=0.007)
    # A mug, still warm.
    p.lathe((x - 0.080, 0.980, 3.98), [(0, 0), (0.036, 0), (0.040, 0.090), (0.035, 0.090), (0.032, 0.012), (0, 0.012)], "enamel_cream", sides=14, bevel=0)
    p.rod((x - 0.080, 1.052, 3.98), 0.034, 0.002, "soil", sides=12, bevel=0)
    p.tube([(x - 0.080, 1.055, 3.942), (x - 0.080, 1.050, 3.912), (x - 0.080, 1.010, 3.912), (x - 0.080, 1.000, 3.944)], 0.005, "enamel_cream", sides=6, bend=0.015)
    # The bucket under the drip, and the axe.
    with p.at((x - 0.22, 0, 7.42), (0, 25, 0)):
        p.lathe((0, 0, 0), [(0, 0.005), (0.095, 0.005), (0.125, 0.23), (0.131, 0.235), (0.118, 0.235), (0.090, 0.018), (0, 0.018)], "steel", sides=16, bevel=0)
        p.rod((0, 0.10, 0), 0.105, 0.003, "enamel_blue", sides=14, bevel=0, tint=(0.5, 0.6, 0.7))
        p.tube([(-0.125, 0.215, 0), (-0.13, 0.19, 0.10), (0, 0.18, 0.165), (0.13, 0.19, 0.10), (0.125, 0.215, 0)], 0.004, "iron", sides=5, bend=0.08)
    p.box((x - 0.014, 1.45, 7.42), (0.028, 0.56, 0.22), "enamel_red", grain=1, bevel=0.010)
    with p.at((x - 0.050, 1.42, 7.42), (0, -90, 6)):
        p.box((0, 0, 0), (0.026, 0.46, 0.020), "wood_pale", grain=1, bevel=0.007)
        p.slab([(0.012, 0.17), (0.080, 0.135), (0.088, 0.235), (0.012, 0.205), (-0.012, 0.205), (-0.055, 0.195), (-0.012, 0.17)], 0.016, "steel", at=(0, 0, -0.008), bevel=0.004)
    # Overhead: a chain hoist parked on its beam, a net of oranges for the scurvy.
    p.box((0.30, 2.355, 5.75), (0.070, 0.012, 4.30), "iron", grain=2, bevel=0.003)
    p.box((0.30, 2.395, 5.75), (0.014, 0.080, 4.30), "iron", grain=2, bevel=0.003)
    p.box((0.30, 2.435, 5.75), (0.070, 0.012, 4.30), "iron", grain=2, bevel=0.003)
    p.box((0.30, 2.31, 7.35), (0.12, 0.11, 0.16), "enamel_red", bevel=0.014)
    for i in range(9):
        p.lathe((0.30, 2.235 - i * 0.022, 7.35), [(0.009, -0.003), (0.013, 0), (0.009, 0.003), (0.006, 0), (0.009, -0.003)], "steel", sides=8, turn=(90, i * 90, 0), bevel=0)
    p.tube([(0.30, 2.04, 7.35), (0.30, 2.00, 7.35), (0.335, 1.965, 7.35), (0.30, 1.930, 7.35), (0.268, 1.955, 7.35)], 0.010, "steel", sides=7, bend=0.03)
    with p.at((1.02, 2.20, 3.62)):
        for i in range(7):
            a = i * 2.4
            s = 0.045 if i < 6 else 0
            p.ball((math.cos(a) * s, -0.24 + (i // 3) * 0.062, math.sin(a) * s), 0.042, "enamel_red", detail=2, tint=(1.45, 1.15, 0.35))
        for k in range(8):
            a = 2 * math.pi * k / 8
            p.tube([(0, 0.05, 0), (math.cos(a) * 0.075, -0.09, math.sin(a) * 0.075), (math.cos(a + 0.4) * 0.092, -0.20, math.sin(a + 0.4) * 0.092), (0, -0.31, 0)], 0.0028, "canvas", sides=4, bend=0.10, tint=(1.1, 1.0, 0.8))
    return p


def stern():
    """The wall with the way out in it."""
    p = Part("Stern wall", 35)
    z = BAY_END
    wall = [(x, y) for x, y in PROFILE] + [(-x, y) for x, y in reversed(PROFILE[:-1])]
    w, h = DOOR_HALF_WIDTH, DOOR_HEIGHT
    door = [(w, -0.02), (w, h - 0.42), *[(a, c) for a, c in arc((w - 0.42, h - 0.42), 0.42, 0, 90, 6)][1:],
            *[(a, c) for a, c in arc((-w + 0.42, h - 0.42), 0.42, 90, 180, 6)][:-1], (-w, h - 0.42), (-w, -0.02)]
    p.slab([(1.60, -0.03), *wall[1:-1], (-1.60, -0.03)], 0.10, "enamel_cream", at=(0, 0, z), holes=[[(x, max(y, -0.01)) for x, y in door]], bevel=0)
    for side in (-1, 1):
        p.box((side * 1.26, 0.45, z - 0.012), (0.62, 0.88, 0.028), "enamel_green", grain=0, bevel=0.007)
        p.rivets([(side * (0.99 + i * 0.09), 0.86, z - 0.027) for i in range(7)], (0, 0, -1), "steel", 0.010)
        p.box((side * 1.27, 0.92, z - 0.016), (0.66, 0.07, 0.034), "wood_dark", grain=0, bevel=0.010)
    grow = lambda g: [(x * (1 + g / w), y * (1 + g / h) if y > 0 else y) for x, y in door]
    p.slab(grow(0.12), 0.16, "wood_dark", at=(0, 0, z - 0.045), holes=[grow(0.0)], bevel=0.014, segments=2)
    p.slab(grow(0.035), 0.03, "brass", at=(0, 0, z - 0.062), holes=[grow(0.004)], bevel=0.005)
    ring = grow(0.078)
    for i in range(1, len(ring) - 1):
        p.screw((ring[i][0], ring[i][1], z - 0.046), (0, 0, -1), "brass", 0.018)
    for side in (-1, 1):
        for y in (0.30, 0.75, 1.20):
            p.screw((side * (w + 0.075), y, z - 0.046), (0, 0, -1), "brass", 0.018)
    p.box((0, -0.004, z + 0.03), (2 * w + 0.1, 0.012, 0.18), "brass", grain=0, bevel=0.003)
    # A bell over the door that rings itself on every jolt.
    p.tube([(0, 2.36, z - 0.02), (0, 2.38, z - 0.11), (0, 2.345, z - 0.13)], 0.008, "iron", sides=6, bend=0.03)
    return p


def door_bell():
    p = Part("Door bell", 36)
    p.lathe((0, 2.225, BAY_END - 0.13), [(0, 0.115), (0.016, 0.112), (0.030, 0.090), (0.036, 0.045), (0.052, 0.008), (0.056, 0.0), (0.048, 0.0), (0.032, 0.040), (0.0, 0.095)], "brass", sides=14, bevel=0)
    p.ball((0, 2.222, BAY_END - 0.13), 0.013, "iron", detail=1)
    return p


def shutter(side):
    """Half the stern door. It slides into the wall; the wheel is on the starboard half."""
    p = Part("Stern door " + ("port" if side < 0 else "starboard"), 37 + (side > 0))
    w, h = DOOR_HALF_WIDTH, DOOR_HEIGHT
    z = BAY_END + 0.055
    outline = [(0.002, 0), (w, 0), (w, h - 0.42), *[(a, c) for a, c in arc((w - 0.42, h - 0.42), 0.42, 0, 90, 6)][1:], (0.002, h)]
    outline = [(x * side, y) for x, y in outline]
    if side < 0:
        outline.reverse()
    p.slab(outline, 0.05, "enamel_red", at=(0, 0, z - 0.025), bevel=0.008)
    for y0, y1 in ((0.10, 0.92), (1.06, 1.88)):
        p.box((side * 0.45, (y0 + y1) / 2, z - 0.032), (0.68, y1 - y0, 0.016), "enamel_red", bevel=0.012, tint=(0.86, 0.86, 0.86))
        for dx in (0.17, 0.73):
            p.rivets([(side * dx, y0 + 0.08 + i * (y1 - y0 - 0.16) / 4, z - 0.041) for i in range(5)], (0, 0, -1), "steel", 0.011)
    p.box((side * 0.45, 0.99, z - 0.034), (0.88, 0.09, 0.022), "steel", bevel=0.006)
    p.box((side * 0.022, h / 2, z - 0.030), (0.044, h - 0.06, 0.024), "rubber", bevel=0.006)
    if side > 0:
        with p.at((0.26, 0.99, z - 0.045), (-90, 0, 0)):
            p.lathe((0, 0, 0), [(0, 0), (0.055, 0), (0.050, 0.020), (0.022, 0.026), (0.020, 0.070), (0, 0.072)], "brass", sides=14, bevel=0)
            wheel = [(0.135 * math.cos(a), 0.060, 0.135 * math.sin(a)) for a in (2 * math.pi * k / 18 for k in range(18))]
            p.tube(wheel, 0.012, "steel", sides=7, closed=True, bend=0.01, steps=1)
            for k in range(5):
                with p.at((0, 0.060, 0), (0, k * 72, 0)):
                    p.rod((0.068, 0, 0), 0.008, 0.13, "steel", axis="x", sides=6, bevel=0)
    return p


def lantern(name, at, seed, drop=0.16):
    """A ship's lamp on a hook. Hangs from `at`, which is where it swings."""
    p = Part(name, seed)
    x, y, z = at
    with p.at((x, y - drop, z)):
        p.tube([(0, drop, 0), (0, 0.055, 0)], 0.005, "iron", sides=6)
        p.lathe((0, 0, 0), [(0, 0.060), (0.014, 0.058), (0.030, 0.036), (0.078, 0.010), (0.084, 0.0), (0.060, -0.004), (0, -0.004)], "brass", sides=14, bevel=0)
        p.lathe((0, -0.165, 0), [(0, -0.022), (0.030, -0.020), (0.064, -0.006), (0.066, 0.012), (0.050, 0.018), (0, 0.018)], "brass", sides=14, bevel=0)
        for k in range(4):
            a = math.pi / 4 + math.pi / 2 * k
            p.tube([(math.cos(a) * 0.058, 0.0, math.sin(a) * 0.058), (math.cos(a) * 0.070, -0.080, math.sin(a) * 0.070), (math.cos(a) * 0.058, -0.160, math.sin(a) * 0.058)], 0.004, "brass", sides=5, bend=0.05)
        p.lathe((0, -0.148, 0), [(0, 0), (0.018, 0.004), (0.030, 0.034), (0.024, 0.075), (0.008, 0.112), (0, 0.120)], "glow", sides=10, bevel=0, smooth=80, tint=(1.0, 0.70, 0.34))
    return p


def cabin_lamp():
    return lantern("Cabin lamp", (0.0, 2.44, 1.75), 40, 0.13)


def bay_lamp():
    return lantern("Bay lamp", (0.30, 2.34, 5.60), 41, 0.10)


CABIN = (shell, backing, ribs, floor, front, dash, screen, tube_glass, lever, lantern_row, theatre, track,
         bunk, shelf_things, left_wall, trophies, cabin_lamp)
BAY = (rack, cold, window_side, bay_things, stern, door_bell, bay_lamp)
GLASS = (glass, bottle, bay_glass)
