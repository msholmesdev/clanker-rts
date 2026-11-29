"""Writes the buildings: assets/forts.sprites (blue) and assets/claims.sprites.

Run from the repository: `python scripts/make_buildings.py`, then
`python scripts/team_colors.py` for red's fort. Edit this script, not the files
it writes. Each building is drawn on a canvas of palette keys from shapes,
back to front, lit from the top left, and seen from the south and above: a
wall shows its face, standing up from where it is on the ground.

- `fort_blue`, 72x82, its origin on the middle of the 48x48 cells of the map's
  fort: a stockade of pointed stakes, a blockhouse at each corner jutting past
  the walls, the barracks with the team's roof, the gate on the right with its
  doors swung open, and the yard's barrels, crates and hay. Frame 0 whole, 1
  and 2 broken and burnt, 3 the ruin: `terrain::fort_frame`.
- `gold_claim`, `water_tower`, `depot`: each stands at the back of its claim's
  ring, its origin below it on the claim's middle, so men on the claim stand in
  front of it. `FLAGS` prints where each claim's flag goes, for
  `ClaimKind::flag`.
"""

import random


class Canvas:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.p = [["."] * w for _ in range(h)]

    def px(self, x, y, c):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.p[y][x] = c

    def get(self, x, y):
        if 0 <= x < self.w and 0 <= y < self.h:
            return self.p[y][x]
        return "."

    def rect(self, x, y, w, h, c):
        for yy in range(y, y + h):
            for xx in range(x, x + w):
                self.px(xx, yy, c)

    def rows(self):
        return ["".join(r) for r in self.p]


# The fort. The footprint, the map's 6x6 cells, is x 12..59, y 24..71.
FW, FH = 72, 82
FX0, FY0, FX1, FY1 = 12, 24, 60, 72


def yard(c, rng):
    for y in range(FY0 + 2, FY1 - 10):
        for x in range(FX0 + 3, FX1 - 3):
            r = rng.random()
            c.px(x, y, "h" if r < 0.06 else "O" if r < 0.12 else "J")
    # Ruts from the gate to the barracks' door.
    for x in range(36, FX1 - 3):
        c.px(x, 50, "h")
        c.px(x, 53, "h")


def stakes(c, x0, x1, base, height, broken, rng, beam=True):
    """A palisade's face: stakes three pixels wide, lit on the left, pointed,
    from `base` up `height`. A broken stake is a jagged stump."""
    i = 0
    for x in range(x0, x1, 3):
        h = height
        jag = False
        if i in broken:
            h = broken[i]
            jag = True
        for y in range(base - h, base):
            top = y == base - h
            cols = ["O", "o", "W"]
            if top and not jag:
                cols = [".", "O", "."]
            elif top and jag:
                cols = [rng.choice(".W"), "W", rng.choice(".o")]
            for k, col in enumerate(cols):
                if x + k < x1:
                    c.px(x + k, y, col)
        # The dark at the foot, and a beam across behind the stakes' faces.
        for k in range(3):
            if x + k < x1:
                c.px(x + k, base - 1, "W")
                if beam and h > 6 and c.get(x + k, base - 5) == "o":
                    c.px(x + k, base - 5, "h")
        i += 1


def side_wall(c, x0, y0, y1, ruin, rng):
    """A wall running north and south, seen along its top: the stakes' tops."""
    for y in range(y0, y1):
        for k, col in enumerate("OooW"):
            ch = "W" if (y - y0) % 3 == 2 else col
            if ruin and rng.random() < 0.45:
                ch = rng.choice("W.h")
            c.px(x0 + k, y, ch)


def blockhouse(c, cx, base, damage, rng, flag=False):
    """A corner tower of logs, 16 wide, its face 10 high above `base`, and its
    pyramid roof of shingles. damage: 0 whole, 1 a hole in the roof, 2 the roof
    burnt through, 3 fallen to a stump."""
    x0 = cx - 8
    face = 10 if damage < 3 else 3
    for y in range(base - face, base):
        for x in range(x0, x0 + 16):
            row = base - 1 - y
            ch = "W" if row % 3 == 2 else "o"
            if x == x0:
                ch = "O"
            if x == x0 + 15:
                ch = "W"
            c.px(x, y, ch)
    for x in range(x0, x0 + 16):
        c.px(x, base - 1, "W")
    if damage == 3:
        # A mound of its charred logs, lit on the left of its top, and two
        # posts standing out of it.
        for x in range(x0 - 3, x0 + 19):
            h = int(8 * (1 - ((x - cx) / 11) ** 2) + rng.random() * 2)
            for y in range(base - h, base + 1):
                if y == base - h:
                    ch = "O" if x < cx else "o"
                elif y == base - h + 1:
                    ch = rng.choice("oh")
                else:
                    ch = rng.choice("WWhH")
                c.px(x, y, ch)
        for x in (x0 + 1, x0 + 11):
            tall = rng.randrange(11, 15)
            for y in range(base - tall, base - 2):
                c.px(x, y, "o")
                c.px(x + 1, y, "H" if y == base - tall else "W")
        return
    # The gun slit.
    for x in range(cx - 2, cx + 2):
        c.px(x, base - 6, "k")
    # The roof: 9 rows from 18 wide at the eave to 2 at the peak.
    top = base - face
    for j in range(9):
        y = top - 1 - j
        half = 9 - j
        for x in range(cx - half, cx + half):
            left = x < cx
            ch = ("h" if left else "H") if j % 2 == 0 else ("J" if left else "h")
            if j == 0:
                ch = "H"
            if x == cx - half:
                ch = "J" if j else "H"
            c.px(x, y, ch)
    if damage >= 1:
        # A hole, and at 2 most of the roof gone, the logs inside charred.
        holes = 4 if damage == 1 else 26
        for _ in range(holes):
            x = rng.randrange(cx - 6, cx + 6)
            y = rng.randrange(top - 8, top - 1)
            if c.get(x, y) != ".":
                c.px(x, y, rng.choice("kW"))
    if flag and damage < 2:
        for y in range(top - 17, top - 8):
            c.px(cx, y, "g")
        for y in range(3):
            for x in range(cx + 1, cx + 6 - (y == 1) * 0):
                c.px(x, top - 17 + y, "b" if x < cx + 5 or y == 1 else ".")
        c.px(cx + 1, top - 17, "P")


def barracks(c, damage, rng):
    """The house in the yard, its roof the team's color."""
    x0, x1, base = 21, 51, 46
    if damage == 3:
        # Its floor in ash, the roof fallen in aslant, half burnt through, and
        # the posts of its front standing.
        for x in range(x0, x1):
            for y in range(base - 12, base):
                c.px(x, y, rng.choice("WWHh"))
        for x in range(x0 + 3, x1 - 2):
            t = (x - x0) / (x1 - x0)
            top = round(base - 13 + 6 * t)
            for y in range(top, top + 6):
                if rng.random() < 0.18 + 0.5 * t:
                    continue
                c.px(x, y, "P" if y == top else "b" if (x - y) % 4 else "B")
        for x in range(x0, x1):
            c.px(x, base, "H")
        for x in (x0 + 1, x0 + 11, x1 - 10, x1 - 2):
            tall = rng.randrange(8, 13)
            for y in range(base - tall, base):
                c.px(x, y, "o")
                c.px(x + 1, y, "H" if y == base - tall else "W")
        return
    # The front wall, planks, with its door and two windows.
    for y in range(base - 8, base):
        for x in range(x0 + 1, x1 - 1):
            c.px(x, y, "o" if (x - x0) % 3 == 2 else "O")
        c.px(x1 - 2, y, "W")
    for x in range(x0 + 1, x1 - 1):
        c.px(x, base - 8, "W")
        c.px(x, base - 1, "W")
    for y in range(base - 6, base - 1):
        for x in range(34, 38):
            c.px(x, y, "H" if 34 < x < 37 else "W")
    for wx in (25, 44):
        for y in range(base - 6, base - 3):
            for x in range(wx, wx + 3):
                c.px(x, y, "G")
        c.px(wx, base - 6, "L")
        for x in range(wx - 1, wx + 4):
            c.px(x, base - 3, "W")
    # A porch of planks in front.
    for x in range(x0 + 2, x1 - 2):
        c.px(x, base, "O" if x % 4 else "o")
        c.px(x, base + 1, "W")
    # The roof, its ridge at the top, hipped at the ends.
    top = base - 19
    for j in range(11):
        y = top + j
        inset = max(0, 3 - j)
        for x in range(x0 + inset, x1 - inset):
            ch = "B" if j % 3 == 2 else "b"
            if j == 0 or x == x0 + inset:
                ch = "P"
            if x == x1 - inset - 1:
                ch = "B"
            if j == 10:
                ch = "B"
            c.px(x, y, ch)
    if damage >= 1:
        n = 6 if damage == 1 else 40
        for _ in range(n):
            x = rng.randrange(x0 + 3, x1 - 3)
            y = rng.randrange(top + 1, top + 10)
            c.px(x, y, rng.choice("kW"))
            if damage == 2:
                c.px(x + 1, y, "k")


def scorch(c, rng):
    """The ruin's yard blackened: patches of ash, ragged at their edges."""
    for cx, cy, rx, ry in ((30, 40, 7, 4), (45, 52, 6, 4), (24, 60, 5, 3), (40, 64, 7, 3), (52, 36, 4, 3)):
        for y in range(cy - ry, cy + ry + 1):
            for x in range(cx - rx, cx + rx + 1):
                d = ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2
                if d < 0.5 or d < 1.0 and rng.random() < 0.55:
                    c.px(x, y, "H" if d < 0.3 and rng.random() < 0.6 else "W")


def log(c, a, b):
    """A fallen beam from a to b, three pixels thick, lit on top, its ends burnt."""
    n = max(abs(b[0] - a[0]), abs(b[1] - a[1]))
    for i in range(n + 1):
        x = round(a[0] + (b[0] - a[0]) * i / n)
        y = round(a[1] + (b[1] - a[1]) * i / n)
        end = i < 2 or i > n - 2
        for dy, ch in enumerate("OoW"):
            c.px(x, y + dy, "H" if end and dy < 2 else ch)


def debris(c, rng):
    """What fell in the ruin: beams across the yard, planks and burnt barrels."""
    for a, b in (((23, 53), (37, 60)), ((43, 29), (55, 38)), ((28, 36), (41, 33)),
                 ((16, 62), (27, 57)), ((47, 59), (55, 51)), ((33, 64), (45, 66))):
        log(c, a, b)
    for bx, by in ((18, 52), (50, 56)):
        for y in range(3):
            for x in range(4):
                c.px(bx + x, by + y, "H" if (x + y) % 3 == 0 else "W")
        c.px(bx + 1, by - 1, "G")
        c.px(bx + 2, by - 1, "G")


def props(c, damage, rng):
    """Barrels, crates and hay in the yard; a ruin has none."""
    if damage == 3:
        return
    for bx, by in ((17, 49), (17, 55), (22, 55)):
        for y in range(5):
            for x in range(4):
                ch = "G" if y in (1, 3) else ("O" if x == 0 else "W" if x == 3 else "o")
                if y == 0:
                    ch = "O" if x in (1, 2) else "o"
                c.px(bx + x, by + y, ch)
    for bx, by in ((40, 55), (45, 55)):
        for y in range(4):
            for x in range(4):
                edge = x in (0, 3) or y in (0, 3)
                c.px(bx + x, by + y, "W" if edge else ("O" if x == y else "o"))
    if damage < 2:
        for y in range(3):
            for x in range(6):
                c.px(50 + x, 56 + y, "U" if y == 0 else "a" if y == 1 else "J")


def gate(c, damage, rng):
    """The gate in the right wall, open, its doors swung out."""
    for y in range(41, 55):
        for x in range(FX1 - 4, FX1):
            c.px(x, y, "J" if (x + y) % 5 else "h")
    for y in (39, 40, 55, 56):
        for x in range(FX1 - 4, FX1):
            c.px(x, y, "W" if y in (40, 56) else "o")
    if damage >= 2:
        return
    for top, base in ((31, 41), (45, 55)):
        for y in range(top, base):
            for x in range(FX1, FX1 + 6):
                ch = "o" if x % 2 else "O"
                if y in (top + 2, base - 3):
                    ch = "W"
                c.px(x, y, ch)
            c.px(FX1 + 6, y, "W")
        for x in range(FX1, FX1 + 7):
            c.px(x, base - 1, "W")


def fort(damage):
    rng = random.Random(40 + damage)
    c = Canvas(FW, FH)
    yard(c, rng)
    if damage == 3:
        scorch(c, rng)
    # How broken each wall's stakes are: an index to a stump's height.
    share = [0.0, 0.18, 0.45, 1.0][damage]

    def broken(n):
        return {i: rng.randrange(1, 4 if damage == 3 else 7) for i in range(n) if rng.random() < share}

    stakes(c, FX0, FX1, FY0 + 3, 11, broken(16), rng)
    blockhouse(c, FX0, FY0 + 8, [0, 0, 2, 3][damage], rng)
    blockhouse(c, FX1, FY0 + 8, [0, 1, 2, 3][damage], rng, flag=True)
    barracks(c, damage, rng)
    props(c, damage, rng)
    if damage == 3:
        debris(c, rng)
    side_wall(c, FX0, FY0 + 3, FY1 - 11, damage == 3, rng)
    side_wall(c, FX1 - 4, FY0 + 3, FY1 - 11, damage == 3, rng)
    gate(c, damage, rng)
    stakes(c, FX0, FX1, FY1, 11, broken(16), rng)
    blockhouse(c, FX0, FY1 + 7, [0, 0, 1, 3][damage], rng)
    blockhouse(c, FX1, FY1 + 7, [0, 0, 2, 3][damage], rng)
    return c.rows()


def gold_claim():
    """A mine in a sandstone knoll: the timbered adit, its rails, an ore cart."""
    c = Canvas(40, 30)
    rng = random.Random(7)
    for y in range(2, 24):
        for x in range(1, 39):
            dx, dy = (x - 19.5) / 19.0, (y - 23.0) / 21.0
            d = dx * dx + dy * dy
            if d > 1.0 - 0.08 * rng.random():
                continue
            ch = "r"
            if d > 0.82 and (dx < 0 or dy < -0.75):
                ch = "Q"
            elif d > 0.82:
                ch = "R"
            elif rng.random() < 0.1:
                ch = rng.choice("QR")
            c.px(x, y, ch)
    for x in range(1, 39):
        if c.get(x, 23) != ".":
            c.px(x, 23, "W")
    # The adit: posts, a lintel, the dark in.
    for y in range(12, 24):
        for x in range(15, 25):
            c.px(x, y, "k")
    for y in range(11, 24):
        c.px(14, y, "O")
        c.px(15, y, "o")
        c.px(24, y, "o")
        c.px(25, y, "W")
    for x in range(13, 27):
        c.px(x, 10, "O")
        c.px(x, 11, "W")
    for x in (16, 22):
        for y in range(20, 30):
            c.px(x, y, "g")
    for y in range(21, 30, 2):
        for x in range(15, 24):
            if c.get(x, y) != "g":
                c.px(x, y, "W")
    # The ore cart, heaped with gold.
    for y in range(24, 29):
        for x in range(27, 35):
            c.px(x, y, "G" if y > 24 else "g")
    for x, y in ((28, 23), (29, 22), (30, 23), (31, 22), (32, 23), (33, 23)):
        c.px(x, y, "y")
    c.px(29, 22, "U")
    for x in (28, 33):
        c.px(x, 29, "k")
    for x, y in ((8, 14), (9, 15), (31, 12), (30, 13), (11, 8)):
        c.px(x, y, "y")
    return c.rows()


def water_tower():
    """A tank of staves on four legs, a cone of shingles, a trough below."""
    c = Canvas(30, 44)
    # Legs and their bracing.
    for x in (7, 11, 18, 22):
        for y in range(20, 41):
            c.px(x, y, "W" if x > 14 else "o")
    for y in range(22, 40):
        t = (y - 22) / 17.0
        c.px(int(7 + 4 * t), y, "o")
        c.px(int(11 - 4 * t), y, "o")
        c.px(int(18 + 4 * t), y, "W")
        c.px(int(22 - 4 * t), y, "W")
    for x in range(7, 23):
        c.px(x, 30, "W")
    # The tank.
    for y in range(8, 21):
        for x in range(5, 25):
            ch = "O" if (x - 5) % 3 == 0 else "o"
            if x == 5:
                ch = "O"
            if x >= 22:
                ch = "W" if x == 24 else "o"
            if y in (11, 17):
                ch = "G" if x < 22 else "k"
            c.px(x, y, ch)
    for x in range(5, 25):
        c.px(x, 20, "W")
    # The roof.
    for j in range(8):
        half = 11 - j * 1.4
        for x in range(int(15 - half), int(15 + half)):
            ch = "a" if x < 15 else "J"
            if j == 0:
                ch = "H"
            c.px(x, 8 - j, ch)
    c.px(15, 0, "W")
    # The spout and the trough.
    for y in range(21, 36):
        c.px(25, y, "G")
    c.px(24, 20, "G")
    for x in range(20, 29):
        c.px(x, 39, "W")
        c.px(x, 40, "o")
        c.px(x, 41, "W")
    for x in range(21, 28):
        c.px(x, 39, "g")
    c.px(22, 39, "L")
    return c.rows()


def depot():
    """A station on its platform: a tin roof, an awning, crates and a sign."""
    c = Canvas(48, 30)
    # The platform.
    for y in range(22, 28):
        for x in range(0, 48):
            c.px(x, y, "W" if y == 27 else ("o" if x % 6 == 5 else "O"))
    # The building's front.
    for y in range(11, 22):
        for x in range(7, 40):
            c.px(x, y, "o" if (x - 7) % 3 == 2 else "O")
        c.px(39, y, "W")
    for x in range(7, 40):
        c.px(x, 21, "W")
    for y in range(15, 21):
        for x in range(21, 25):
            c.px(x, y, "H" if 21 < x < 24 else "W")
    for wx in (11, 31):
        for y in range(15, 18):
            for x in range(wx, wx + 4):
                c.px(x, y, "G")
        c.px(wx, 15, "L")
    # The sign over the door.
    for x in range(17, 29):
        c.px(x, 12, "W")
        c.px(x, 13, "a" if x % 2 else "U")
    # The tin roof.
    for j in range(10):
        y = 1 + j
        inset = max(0, 3 - j)
        for x in range(5 + inset, 42 - inset):
            ch = "L" if j == 0 or x == 5 + inset else ("G" if x % 3 == 0 else "g")
            if x == 41 - inset:
                ch = "G"
            c.px(x, y, ch)
    c.px(34, 0, "W")
    c.px(35, 0, "W")
    # The awning over the platform, on posts, beside the house.
    for x in range(0, 7):
        c.px(x, 11, "h")
        c.px(x, 12, "H")
    for x in range(40, 48):
        c.px(x, 11, "h")
        c.px(x, 12, "H")
    for x in (1, 46):
        for y in range(13, 22):
            c.px(x, y, "W")
    # Crates and a barrel on the platform.
    for bx in (41, 43):
        for y in range(18, 22):
            for x in range(bx, bx + 3):
                c.px(x, y, "W" if y == 18 or x == bx + 2 else "o")
    for y in range(17, 22):
        for x in range(3, 6):
            c.px(x, y, "G" if y in (17, 21) else ("O" if x == 3 else "o"))
    return c.rows()


def sprite(name, origin, frames, extra=""):
    out = [f"\nsprite {name}\norigin {origin[0]} {origin[1]}\n{extra}"]
    for i, rows in enumerate(frames):
        if i:
            out.append("\n")
        out.extend(r + "\n" for r in rows)
    return out


# Shadows: a building's silhouette moved SHADOW_AT to the bottom right, the light
# from the top left, in SHADOW_KEY, the ground's own shadow on sand (the mesas'
# `shadow` darkens sand `O` to `o`), with the building's origin, drawn under it.
SHADOW_AT = (6, 5)
SHADOW_KEY = "o"


def shadow(frames, at=SHADOW_AT):
    dx, dy = at
    out = []
    for rows in frames:
        w, h = len(rows[0]), len(rows)
        out.append([
            "".join(
                SHADOW_KEY if 0 <= x - dx < w and 0 <= y - dy < h and rows[y - dy][x - dx] != "." else "."
                for x in range(w + dx))
            for y in range(h + dy)])
    return out


fort_file = [
    "# The forts, blue. Written by scripts/make_buildings.py: edit that, not this,\n",
    "# then run scripts/team_colors.py for forts_red.sprites. 72x82, the origin on the\n",
    "# middle of the map's 6x6 fort cells, the gate on the right. Frame 0 whole, 1 and 2\n",
    "# broken, 3 fallen: `terrain::fort_frame`. Its shadow, a frame each, under it.\n",
]
forts = [fort(d) for d in range(4)]
fort_file += sprite("fort_blue", (36, 48), forts)
fort_file += sprite("fort_shadow_blue", (36, 48), shadow(forts))
with open("assets/forts.sprites", "w", newline="\n") as f:
    f.writelines(fort_file)

# Each claim building's base sits this far above the claim's middle.
BACK = 7
claims = [
    "# The claims: a gold mine, a water tower and a rail depot. Written by\n",
    "# scripts/make_buildings.py: edit that, not this. Each stands at the back of\n",
    "# its claim's ring, its origin on the claim's middle, over its shadow. The\n",
    "# flag shows the holder: frame 0 nobody, 1 blue, 2 red.\n",
]
for name, origin, frame in (
    ("gold_claim", (20, 29 + BACK), gold_claim()),
    ("water_tower", (15, 43 + BACK), water_tower()),
    ("depot", (24, 27 + BACK), depot()),
):
    claims += sprite(name, origin, [frame])
    claims += sprite(name + "_shadow", origin, shadow([frame]))
claims.append("""
sprite flag
origin 0 8
gwww.
gwwww
gwww.
g....
g....
g....
g....
G....

gbbb.
gbbbb
gbbb.
g....
g....
g....
g....
G....

gxxx.
gxxxx
gxxx.
g....
g....
g....
g....
G....
""")
with open("assets/claims.sprites", "w", newline="\n") as f:
    f.writelines(claims)

# Where each flag's foot goes, from the claim's middle: on the knoll's top, on
# the tank's roof, on the station's roof.
FLAGS = {"gold": (7, -31), "water": (1, -49), "depot": (-12, -32)}
print("assets/forts.sprites and assets/claims.sprites written; flags at", FLAGS)
