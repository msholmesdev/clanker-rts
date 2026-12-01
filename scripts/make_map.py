"""Writes assets/world.map and assets/minimap.sprites, the maps of the game:
Twin Mesas (`world`), the duel's, then Three Forks and Four Corners at the end.

Run from the repository: `python scripts/make_map.py`. Edit this script, not the
files it writes. The map is point-symmetric: everything placed on the blue side,
the left, is mirrored to cell (W-1-c, H-1-r) for red. Features of 2x2 cells are
placed by their top-left cell, and their twin's top-left is (W-2-c, H-2-r).
"""

W, H = 200, 120

grid = [["." for _ in range(W)] for _ in range(H)]


def put(c, r, ch):
    if 0 <= c < W and 0 <= r < H:
        grid[r][c] = ch


def put_both(c, r, ch, twin=None):
    put(c, r, ch)
    put(W - 1 - c, H - 1 - r, twin or ch)


def h(c, r):
    """A fixed hash in [0, 1) of a cell, for ragged rock edges."""
    n = (c * 374761393 + r * 668265263) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65536.0


# Points of interest, blue side, by the top-left of their 2x2 cells.
FORT_BLUE = (8, 76)  # the fort is 6x6 cells from here
CLAIMS = [
    ("gold", 99, 59),  # the middle: its own twin
    ("gold", 28, 58),
    ("water", 58, 28),
    ("depot", 80, 102),
]
RAIL_ROW = 106  # the blue side's track; red's is its twin, row 13

# Rock blobs on the blue half: center col, row, radius x, radius y.
ROCKS = [
    (90, 50, 3, 2), (40, 44, 5, 3), (60, 80, 7, 3), (75, 24, 4, 6),
    (20, 30, 6, 5), (36, 96, 4, 3), (82, 72, 3, 6), (52, 60, 3, 3),
    (14, 104, 5, 4), (96, 96, 4, 3), (66, 10, 6, 3), (6, 52, 3, 6),
    (112, 40, 3, 4), (46, 16, 3, 2), (70, 56, 2, 4),
]

# Keep-clear zones: rocks never come within these of a point.
clear = []

fc, fr = FORT_BLUE
clear.append((fc + 3, fr + 3, 7))
for _, c, r in CLAIMS:
    clear.append((c + 1, r + 1, 6))
    clear.append((c - 5, r + 1, 3))


def is_clear(c, r):
    for (x, y, rad) in clear:
        for (px, py) in ((x, y), (W - x, H - y)):
            if (c - px) ** 2 + (r - py) ** 2 <= rad * rad:
                return False
    if abs(r - RAIL_ROW) <= 1 or abs(r - (H - 1 - RAIL_ROW)) <= 1:
        return False
    return True


for (cx, cy, rx, ry) in ROCKS:
    for r in range(cy - ry - 2, cy + ry + 3):
        for c in range(cx - rx - 2, cx + rx + 3):
            d = ((c - cx) / rx) ** 2 + ((r - cy) / ry) ** 2
            if d <= 1.0 + 0.5 * (h(c, r) - 0.5) and is_clear(c, r):
                put_both(c, r, "#")

# A border of rock round the map, ragged.
for c in range(W):
    for r in range(H):
        edge = min(c, r, W - 1 - c, H - 1 - r)
        if edge == 0 or (edge == 1 and h(c, r) < 0.35):
            if is_clear(c, r):
                put_both(c, r, "#")

# Rails: a track across the map on each side, with its depot beside it.
for c in range(1, W - 1):
    put_both(c, RAIL_ROW, "_")

# The fort, 6x6 solid cells, its spawn on its top-left cell.
for r in range(fr, fr + 6):
    for c in range(fc, fc + 6):
        put_both(c, r, "F")
put(fc, fr, "A")
put(W - 6 - fc, H - 6 - fr, "Z")

# The fort's lots, 3x3 solid cells each, two north of the fort and two south,
# a building's spawn on its top-left cell: `buildings::Kind`. Red's are their
# twins, so its gunsmith is south-east of its fort.
LOTS = [("1", 3, 67), ("3", 9, 67), ("2", 3, 85), ("4", 9, 85)]
for key, c, r in LOTS:
    for rr in range(r, r + 3):
        for cc in range(c, c + 3):
            put_both(cc, rr, "L")
    put(c, r, key)
    put(W - 3 - c, H - 3 - r, key)

# Claims: the spawn on the top-left of their 2x2.
KEYS = {"gold": "g", "water": "w", "depot": "d"}
for kind, c, r in CLAIMS:
    put(c, r, KEYS[kind])
    if (W - 2 - c, H - 2 - r) != (c, r):
        put(W - 2 - c, H - 2 - r, KEYS[kind])


def fence_h(c, r, n):
    for i in range(n):
        put_both(c + i, r, "-")


def fence_v(c, r, n):
    for i in range(n):
        put_both(c, r + i, "|")


def barrels(c, r):
    put_both(c, r, "o")


# Cover round each claim: a fence in front, barrels to one side.
for kind, c, r in CLAIMS:
    if (kind, c, r) == ("gold", 99, 59):
        # No fence to the west: each side's lot for the claim's upgrade
        # stands there and at its twin, to the east. The barrel goes on from
        # the fence, clear of both.
        fence_h(c - 2, r - 4, 3)
        barrels(c + 1, r - 4)
    else:
        # The depot's fence is to its north, off the track. The barrels go on
        # from the end of the fence to the east, away from the lot, the 40
        # pixels of whose upgrade hid them, and from red's twin of it.
        fence_h(c - 2, r - 3 if kind == "depot" else r + 4, 6)
        fence_v(c + 5, r - 2, 3)
        barrels(c + 5, r + 1)
        barrels(c + 5, r + 2)

# The claims' buildings stand at the back of their rings, and are solid: two
# rows of cells behind the claim's 2x2, as wide as the building's walls. Every
# claim's is behind it, so a twin's is not the cells' twin. The middle claim is
# its own twin, and both sides fight for it: its mine's cells have their twins
# in front of it, under the heap of tailings the game draws there, so it is as
# hard to come at from the south as from the north. With the mine alone, red,
# coming from the north, won two self-play matches in three.
FOOT = {"gold": range(-1, 3), "water": range(-1, 3), "depot": range(-2, 4)}
for kind, c, r in CLAIMS:
    for cc, rr in {(c, r), (W - 2 - c, H - 2 - r)}:
        for dc in FOOT[kind]:
            for dr in (-2, -1):
                put(cc + dc, rr + dr, "B")
                if (cc, rr) == (W - 2 - cc, H - 2 - rr):
                    put(W - 1 - cc - dc, H - 1 - rr - dr, "B")

# Each claim's lot for its upgrade, 3x3 solid cells beside its ring on the side
# of its half's fort, level with it, the spawn `upgrade` on its top-left: the
# game gives each lot to the claim nearest it. Red's are the twins of blue's.
# The middle claim has two, blue's lot to its west and red's, the twin, to its
# east: each side builds on its own, so neither is in the other's way alone.
for kind, c, r in CLAIMS:
    left, top = c - 6, r
    for rr in range(top, top + 3):
        for cc in range(left, left + 3):
            for x, y in ((cc, rr), (W - 1 - cc, H - 1 - rr)):
                assert grid[y][x] in ".,-|o", (x, y, grid[y][x])
            put_both(cc, rr, "L")
    put(left, top, "5")
    put(W - 3 - left, H - 3 - top, "5")

# Loose cover in the open.
fence_h(44, 64, 6)
fence_v(68, 38, 5)
fence_h(30, 74, 4)
fence_v(88, 82, 4)
barrels(52, 40)
barrels(53, 40)
barrels(76, 64)
barrels(42, 86)
barrels(43, 87)
barrels(18, 66)

# A ridge of rock west of the middle, col 92 and 93 from row 16 to 50, with
# passes at rows 27-28 and 44-45: the path test's wall. Its twin is east of
# the middle.
for r in range(16, 51):
    if r not in (27, 28, 44, 45):
        put_both(92, r, "#")
        put_both(93, r, "#")

# Grass: patches of dry grass where a smooth noise of the cells is high, on the
# open sand of the blue half, mirrored.


def smooth(c, r, size, salt):
    """Value noise of the cells, `size` cells between its corners, in [0, 1)."""
    gx, gy = c / size, r / size
    x0, y0 = int(gx), int(gy)
    fx, fy = gx - x0, gy - y0
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    v = lambda x, y: h(x * 31 + salt, y * 17 - salt)
    top = v(x0, y0) + (v(x0 + 1, y0) - v(x0, y0)) * fx
    bottom = v(x0, y0 + 1) + (v(x0 + 1, y0 + 1) - v(x0, y0 + 1)) * fx
    return top + (bottom - top) * fy


for r in range(H):
    for c in range(W // 2):
        n = 0.65 * smooth(c, r, 9, 5) + 0.35 * smooth(c, r, 4, 9)
        if n > 0.66 and grid[r][c] == ".":
            put_both(c, r, ",")

# Trails: worn dirt from the fort's gate to each claim on its side and to the
# middle, found round the rock by a search whose cost wanders with a noise, so
# they bend, then smoothed and two or three cells wide. Mirrored for red. They
# cover only sand and grass, and stop short of a claim, which stays on sand.
import heapq


def search(start, goal):
    best = {start: 0.0}
    came = {}
    heap = [(0.0, start)]
    while heap:
        cost, (c, r) = heapq.heappop(heap)
        if (c, r) == goal:
            break
        if cost > best[(c, r)]:
            continue
        for dc in (-1, 0, 1):
            for dr in (-1, 0, 1):
                if dc == dr == 0:
                    continue
                nc, nr = c + dc, r + dr
                if not (2 <= nc < W - 2 and 2 <= nr < H - 2):
                    continue
                if grid[nr][nc] in "#FAZBL12345":
                    continue
                step = (1.414 if dc and dr else 1.0) * (1.0 + 2.5 * smooth(nc, nr, 6, 77))
                # Keep off the rock's foot.
                if any(grid[nr + a][nc + b] == "#" for a in (-1, 0, 1) for b in (-1, 0, 1)):
                    step += 3.0
                if cost + step < best.get((nc, nr), 1e9):
                    best[(nc, nr)] = cost + step
                    came[(nc, nr)] = (c, r)
                    heapq.heappush(heap, (cost + step, (nc, nr)))
    path = [goal]
    while path[-1] != start:
        path.append(came[path[-1]])
    return path[::-1]


def catmull(points, steps=6):
    out = []
    pts = [points[0]] + points + [points[-1]]
    for i in range(1, len(pts) - 2):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[i + 1], pts[i + 2]
        for k in range(steps):
            t = k / steps
            out.append(tuple(
                0.5 * (2 * p1[j] + (-p0[j] + p2[j]) * t + (2 * p0[j] - 5 * p1[j] + 4 * p2[j] - p3[j]) * t * t
                       + (-p0[j] + 3 * p1[j] - 3 * p2[j] + p3[j]) * t * t * t)
                for j in (0, 1)))
    out.append(points[-1])
    return out


trail_cells = set()
GATE = (fc + 7, fr + 3)
ends = [(c + 1, r + 1) for _, c, r in CLAIMS]
for goal in ends:
    path = search(GATE, goal)
    # Stop a few cells short of the claim's middle.
    path = [p for p in path if (p[0] - goal[0]) ** 2 + (p[1] - goal[1]) ** 2 > 9]
    points = path[::5] + [path[-1]]
    width = 1.5 if goal != (100, 60) else 1.8
    for (x, y) in catmull([(float(a), float(b)) for a, b in points]):
        for r in range(int(y) - 2, int(y) + 3):
            for c in range(int(x) - 2, int(x) + 3):
                if (c - x) ** 2 + (r - y) ** 2 <= width * width:
                    trail_cells.add((c, r))
for (c, r) in trail_cells:
    if 0 <= c < W and 0 <= r < H and grid[r][c] in ".,":
        put_both(c, r, ":")

# Trees and tall saguaros: on open sand or grass, a cell of their own, away from
# the trails, the claims, the forts and each other, beside rock more often.
plants = []
for r in range(4, H - 6):
    for c in range(4, W // 2):
        near_rock = any(grid[r + a][c + b] == "#" for a in range(-4, 5) for b in range(-4, 5))
        if h(c * 7 + 3, r * 13 + 1) > (0.035 if near_rock else 0.008):
            continue
        if not is_clear(c, r) or abs(r - RAIL_ROW) <= 3:
            continue
        if any(grid[r + a][c + b] not in ".," for a in range(-2, 3) for b in range(-2, 3)):
            continue
        if any((c - x) ** 2 + (r - y) ** 2 < 36 for x, y in plants):
            continue
        plants.append((c, r))
        # A tree stands on a patch of grass of its own (the ground of `tree`),
        # a saguaro on the bare sand, so never in the grass.
        grassy = any(grid[r + a][c + b] == "," for a in range(-1, 2) for b in range(-1, 2))
        put_both(c, r, "T" if grassy or h(c, r * 3) < 0.5 else "S")

WORLD = grid

# The maps of three and four forts: Three Forks and Four Corners. Each is
# laid out from a part of it and its twins under the map's mirrors, so the
# forts that face each other have the same ground. A fort is placed by the
# top-left of its 6x6 cells with its four lots, and its spawn `fort_N` names
# its place, which the game's `Mode` gives a side. A claim's lot is beside it
# on the side of the map's middle line its half is on, west of a claim on the
# west half, as Twin Mesas' blue claims; a claim's building is behind it, at
# its north, and the middle claim's twin cells are in front, under its
# tailings.


def mirror_x(c, r, size):
    return (W - size - c, r)


def mirror_y(c, r, size):
    return (c, H - size - r)


def mirror_xy(c, r, size):
    return (W - size - c, H - size - r)


def build(name, mirrors, forts, claims, rocks, ridge=None):
    """A map of forts [(key, c, r, gate_east)], claims [(kind, c, r)] and rock
    blobs [(c, r, rx, ry)], each with its twins under `mirrors`, functions of
    a block's top-left and size. `ridge` is (c0, c1, r0, r1), a wall of rock
    from column c0 to the east edge between rows r0 and r1."""
    global grid
    grid = [["." for _ in range(W)] for _ in range(H)]
    images = [lambda c, r, size: (c, r)] + mirrors

    def twins(c, r, size=1):
        return {m(c, r, size) for m in images}

    claim_list = sorted({(kind, *t) for kind, c, r in claims for t in twins(c, r, 2)}, key=lambda k: (k[2], k[1]))
    keep = []
    for key, fc, fr, east in forts:
        keep.append((fc + 3, fr + 3, 10))
        gate = fc + 7 if east else fc - 2
        keep.append((gate + (3 if east else -3), fr + 3, 4))
    for kind, c, r in claim_list:
        keep.append((c + 1, r + 1, 7))
        lot = c - 6 if c + 1 <= W // 2 else c + 5
        keep.append((lot + 1, r + 1, 3))

    def clear(c, r):
        return all((c - x) ** 2 + (r - y) ** 2 > rad * rad for x, y, rad in keep)

    for cx, cy, rx, ry in rocks:
        for r in range(cy - ry - 2, cy + ry + 3):
            for c in range(cx - rx - 2, cx + rx + 3):
                d = ((c - cx) / rx) ** 2 + ((r - cy) / ry) ** 2
                if d <= 1.0 + 0.5 * (h(c, r) - 0.5):
                    for tc, tr in twins(c, r):
                        if 0 <= tc < W and 0 <= tr < H and clear(tc, tr):
                            put(tc, tr, "#")
    if ridge:
        c0, c1, r0, r1 = ridge
        for r in range(r0, r1 + 1):
            # Ragged at its west end and its edges, the same top and bottom.
            rr = min(r - r0, r1 - r)
            start = c0 + int(4 * h(rr, 7)) + (3 if rr == 0 else 0)
            for c in range(start, c1 + 1):
                if rr == 0 and h(c, 11) < 0.3:
                    continue
                if clear(c, r) and clear(c, H - 1 - r):
                    put(c, r, "#")
                    put(c, H - 1 - r, "#")
    for c in range(W):
        for r in range(H):
            edge = min(c, r, W - 1 - c, H - 1 - r)
            if edge == 0 or (edge == 1 and h(c, r) < 0.35):
                put(c, r, "#")

    # The forts and their lots: blue's of Twin Mesas, or their twin across
    # the fort for a gate facing west.
    gates = []
    for key, fc, fr, east in forts:
        for r in range(fr, fr + 6):
            for c in range(fc, fc + 6):
                put(c, r, "F")
        put(fc, fr, key)
        for lot_key, dc, dr in LOTS:
            dc, dr = dc - FORT_BLUE[0], dr - FORT_BLUE[1]
            if not east:
                dc = 3 - dc
            if fr + 3 > H // 2:
                dr = 3 - dr
            for rr in range(fr + dr, fr + dr + 3):
                for cc in range(fc + dc, fc + dc + 3):
                    put(cc, rr, "L")
            put(fc + dc, fr + dr, lot_key)
        gates.append((fc + 7 if east else fc - 2, fr + 3))

    for kind, c, r in claim_list:
        put(c, r, KEYS[kind])
        west = c + 1 <= W // 2
        # Its building behind it; the middle claim's twin cells in front.
        middle = (W - 2 - c, H - 2 - r) == (c, r)
        for dc in FOOT[kind]:
            for dr in (-2, -1):
                put(c + dc, r + dr, "B")
                if middle:
                    put(W - 1 - c - dc, H - 1 - r - dr, "B")
        lot = c - 6 if west else c + 5
        for rr in range(r, r + 3):
            for cc in range(lot, lot + 3):
                assert grid[rr][cc] in ".#", (name, cc, rr, grid[rr][cc])
                put(cc, rr, "L")
        put(lot, r, "5")
        # Cover: a fence in front, and one with barrels on the side away from
        # the lot; the middle claim's fence behind, its tailings in front.
        side = c + 5 if west else c - 4

        def cover(cc, rr, ch):
            if 0 <= cc < W and 0 <= rr < H and grid[rr][cc] == ".":
                put(cc, rr, ch)

        if middle:
            for i in range(3):
                cover(c - 2 + i, r - 4, "-")
            cover(c + 1, r - 4, "o")
        else:
            for i in range(6):
                cover(c - 2 + i, r + 4, "-")
            for i in range(3):
                cover(side, r - 2 + i, "|")
            cover(side, r + 1, "o")
            cover(side, r + 2, "o")

    # Grass where the noise is high, the same on every twin.
    for r in range(H):
        for c in range(W):
            n = 0.65 * smooth(c, r, 9, 5) + 0.35 * smooth(c, r, 4, 9)
            if n > 0.66 and all(grid[tr][tc] == "." for tc, tr in twins(c, r)):
                for tc, tr in twins(c, r):
                    put(tc, tr, ",")

    # Trails from each gate to the claims nearest it and the middle.
    trail = set()
    for gate in gates:
        ends = sorted(claim_list, key=lambda k: (k[1] - gate[0]) ** 2 + (k[2] - gate[1]) ** 2)[:4]
        goals = {(c + 1, r + 1) for _, c, r in ends} | {(W // 2, H // 2)}
        for goal in sorted(goals):
            path = search(gate, goal)
            path = [p for p in path if (p[0] - goal[0]) ** 2 + (p[1] - goal[1]) ** 2 > 9]
            if len(path) < 2:
                continue
            points = path[::5] + [path[-1]]
            for (x, y) in catmull([(float(a), float(b)) for a, b in points]):
                for r in range(int(y) - 2, int(y) + 3):
                    for c in range(int(x) - 2, int(x) + 3):
                        if (c - x) ** 2 + (r - y) ** 2 <= 1.5 * 1.5:
                            trail.add((c, r))
    for (c, r) in trail:
        if 0 <= c < W and 0 <= r < H and grid[r][c] in ".,":
            put(c, r, ":")

    # Trees and saguaros, as Twin Mesas' but over the whole map.
    plants = []
    for r in range(4, H - 6):
        for c in range(4, W - 4):
            near_rock = any(grid[r + a][c + b] == "#" for a in range(-4, 5) for b in range(-4, 5))
            if h(c * 7 + 3, r * 13 + 1) > (0.035 if near_rock else 0.008):
                continue
            if not clear(c, r):
                continue
            if any(grid[r + a][c + b] not in ".," for a in range(-2, 3) for b in range(-2, 3)):
                continue
            if any((c - x) ** 2 + (r - y) ** 2 < 36 for x, y in plants):
                continue
            plants.append((c, r))
            grassy = any(grid[r + a][c + b] == "," for a in range(-1, 2) for b in range(-1, 2))
            put(c, r, "T" if grassy or h(c, r * 3) < 0.5 else "S")

    # Every gate reaches every claim and every other gate.
    solid = set("#FAZEYBLT S12345")
    start = gates[0]
    seen = {start}
    todo = [start]
    while todo:
        c, r = todo.pop()
        for dc, dr in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (c + dc, r + dr)
            if 0 <= n[0] < W and 0 <= n[1] < H and n not in seen and grid[n[1]][n[0]] not in solid:
                seen.add(n)
                todo.append(n)
    for gate in gates:
        assert gate in seen, (name, "gate", gate)
    for kind, c, r in claim_list:
        assert (c, r + 1) in seen or (c, r) in seen, (name, kind, c, r)
    return grid


FORKS = build(
    "forks",
    [mirror_y],
    [("A", 32, 57, True), ("Z", 156, 14, False), ("E", 156, 100, False)],
    [("gold", 99, 59), ("gold", 12, 59), ("gold", 178, 32), ("water", 88, 22), ("depot", 128, 38)],
    [
        (60, 30, 5, 4), (74, 46, 3, 5), (110, 28, 5, 3), (46, 14, 4, 3), (100, 9, 6, 2),
        (22, 30, 4, 6), (118, 48, 3, 3), (140, 8, 3, 2), (56, 50, 3, 2), (186, 46, 4, 2),
    ],
    ridge=(132, 199, 50, 69),
)

CORNERS = build(
    "corners",
    [mirror_x, mirror_y, mirror_xy],
    [("A", 10, 14, True), ("Z", 184, 14, False), ("E", 10, 100, True), ("Y", 184, 100, False)],
    [("gold", 99, 59), ("gold", 34, 30), ("water", 99, 12), ("depot", 16, 59)],
    [
        (52, 20, 5, 3), (70, 36, 4, 5), (42, 48, 6, 3), (86, 24, 3, 5), (24, 40, 4, 3),
        (62, 54, 3, 2), (84, 46, 3, 3), (30, 8, 4, 2), (118, 28, 3, 4),
    ],
)

# The look of the ground, by kind: `ground KIND KEYS TEXTURE ...` of the
# engine's guide, "Ground". The keys are palette keys, dark to light; a key
# written twice is drawn more.
SAND = "JOOO streaks 32 8 2"
TRAIL = "hJJJ streaks 12 2 1"
GRASS = "JOaO streaks 5 2 2"
ROCK = "RrrrQQ noise 6 edge 3 12 rim topleft face cliff shadow 5 topleft"

# What the map scatters: `scatter KIND SPRITE CHANCE [conditions] [spacing S
# [clump C] [near KIND N]]`. Points with `spacing` stand off the grid; the
# trees and saguaros are each on a solid cell of their own.
SCATTER = """scatter sand tuft 12 spacing 24
scatter sand pebble 12 spacing 24
scatter sand grass_tuft 30 spacing 14 clump 48
scatter sand sagebrush 30 spacing 24 clump 96
scatter sand stones 45 spacing 10 near rock 6
scatter sand bones 12 spacing 24 near rock 10
scatter sand crack 5 spacing 32
scatter sand tumbleweed 3 spacing 40
scatter sand boulder 4 spacing 40
scatter sand cactus 5 spacing 40
scatter grass grass_tuft 25 spacing 8 clump 24
scatter grass sagebrush 10 spacing 16 clump 32
scatter grass flowers 12 spacing 12 clump 24
scatter trail hoofprints 20 spacing 16
scatter trail pebble 10 spacing 20
scatter tree mesquite 100
scatter saguaro saguaro 100"""

HEADER = """# The maps of the game: world (Twin Mesas), forks (Three Forks) and corners
# (Four Corners). Written by scripts/make_map.py: edit that, not this.
kind sand
kind rock solid
kind fort solid
kind rail
kind trail
kind grass
kind tree solid
kind saguaro solid
kind building solid
kind lot solid

tile fort .
tile rail rail
tile saguaro .
tile building .
tile lot .

# The ground, lowest first: sand under the whole map, the trails worn into it,
# the dry grass, a tree's own patch of it, and the mesas, lit at the top left,
# their cliff face along their southern edge and their shadow to the bottom right.
ground sand {SAND}
ground trail {TRAIL}
ground grass {GRASS}
ground tree {GRASS}
ground rock {ROCK}

{SCATTER}
"""

# A map's legend. A fort's spawn `fort_N` is its place, which a `Mode` gives a
# side: Twin Mesas' west and east, Three Forks' west, north-east and
# south-east, Four Corners' north-west, north-east, south-west and south-east.
LEGEND = """
map {NAME}
cell 8 8
at 0 0
legend . = sand
legend # = rock
legend F = fort
legend _ = rail
legend : = trail
legend , = grass
legend T = tree
legend S = saguaro
legend B = building
legend L = lot
legend 1 = lot + gunsmith
legend 2 = lot + powder_house
legend 3 = lot + livery
legend 4 = lot + saloon
legend 5 = lot + upgrade
legend A = fort + fort_1
legend Z = fort + fort_2
legend E = fort + fort_3
legend Y = fort + fort_4
legend g = sand + gold
legend w = sand + water
legend d = sand + depot
legend - = sand + fence_h
legend | = sand + fence_v
legend o = sand + barrel
"""

MAPS = [("world", WORLD, "minimap"), ("forks", FORKS, "minimap_forks"), ("corners", CORNERS, "minimap_corners")]

with open("assets/world.map", "w", newline="\n") as f:
    f.write(HEADER.format(SAND=SAND, TRAIL=TRAIL, GRASS=GRASS, ROCK=ROCK, SCATTER=SCATTER))
    for name, rows, _ in MAPS:
        f.write(LEGEND.format(NAME=name))
        for row in rows:
            f.write("".join(row) + "\n")

# The minimaps: one pixel for 25x25 world pixels, 64x38, the cell under each
# pixel's middle. `R` rock, `O` sand, `J` trail, `a` grass, `g` rail, `o` fort ground, its lots and the claims' buildings.
MINI = {"#": "R", "_": "g", "F": "o", "A": "o", "Z": "o", "E": "o", "Y": "o", "B": "o", "L": "o", "1": "o", "2": "o", "3": "o", "4": "o", "5": "o", ":": "J", ",": "a"}
with open("assets/minimap.sprites", "w", newline="\n") as f:
    f.write("# The minimaps' ground, a map each. Written by scripts/make_map.py.\n")
    for name, rows, sprite in MAPS:
        f.write(f"sprite {sprite}\n")
        for y in range(38):
            line = ""
            for x in range(64):
                c = int((x * 25 + 12) / 8)
                r = int((y * 25 + 12) / 8)
                line += MINI.get(rows[r][c], "O")
            f.write(line + "\n")
        f.write("\n")

print("assets/world.map and assets/minimap.sprites written: " + ", ".join(name for name, _, _ in MAPS))
