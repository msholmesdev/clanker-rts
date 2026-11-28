"""Writes assets/world.map and assets/minimap.sprites, the map of the game.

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
        fence_h(c - 2, r - 4, 3)
        fence_v(c - 5, r - 1, 3)
        barrels(c + 4, r - 3)
    else:
        # The depot's fence is to its north, off the track.
        fence_h(c - 2, r - 3 if kind == "depot" else r + 4, 6)
        fence_v(c + 5, r - 2, 3)
        barrels(c - 4, r - 2)
        barrels(c - 4, r - 1)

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

HEADER = """# The map of the game. Written by scripts/make_map.py: edit that, not this.
kind sand
kind rock solid
kind fort solid
kind rail

tile sand .
autotile rock rock_parts versions 2
tile fort .
tile rail rail

scatter sand tuft 4
scatter sand pebble 3
scatter sand cactus 1 up:sand down:sand left:sand right:sand
scatter sand bones 8 down:rock

map world
cell 8 8
at 0 0
legend . = sand
legend # = rock
legend F = fort
legend _ = rail
legend A = fort + fort_blue
legend Z = fort + fort_red
legend g = sand + gold
legend w = sand + water
legend d = sand + depot
legend - = sand + fence_h
legend | = sand + fence_v
legend o = sand + barrel
"""

with open("assets/world.map", "w", newline="\n") as f:
    f.write(HEADER)
    for row in grid:
        f.write("".join(row) + "\n")

# The minimap: one pixel for 25x25 world pixels, 64x38, the cell under each
# pixel's middle. `r` rock, `O` sand, `g` rail, `o` fort ground.
MINI = {"#": "r", "_": "g", "F": "o", "A": "o", "Z": "o"}
with open("assets/minimap.sprites", "w", newline="\n") as f:
    f.write("# The minimap's ground. Written by scripts/make_map.py.\n")
    f.write("sprite minimap\n")
    for y in range(38):
        line = ""
        for x in range(64):
            c = int((x * 25 + 12) / 8)
            r = int((y * 25 + 12) / 8)
            line += MINI.get(grid[r][c], "O")
        f.write(line + "\n")

print("assets/world.map and assets/minimap.sprites written")
