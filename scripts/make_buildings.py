"""Writes the buildings: assets/forts.sprites (blue), claims.sprites and shadows.sprites.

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
- `gunsmith_blue`, `powder_house_blue`, `livery_blue`, `saloon_blue`, 40x48,
  in the forts' file, each on its lot of 3x3 cells by the fort, 32 wide over
  its 24, its origin on the lot's middle: frame 0 standing, 1 its frame of
  timbers going up, 2 the ruin, 3 the empty lot, pegged out:
  `buildings::frame`.
- `mill_blue`, `stockade_blue`, `hotel_blue`, the claims' upgrades, the same
  size and frames, in the forts' file, each on its claim's lot beside the
  claim's building: never mirrored for red, as a claim is either side's.
- `gold_claim`, `water_tower`, `depot`: each stands at the back of its claim's
  ring, its origin below it on the claim's middle, so men on the claim stand in
  front of it. `FLAGS` prints where each claim's flag goes, for
  `ClaimKind::flag`.
- `tailings`, the middle claim's dump, a low heap on the solid cells in front
  of its ring, the twins of its mine's: the middle claim is its own twin.
- `tower_blue`, the lookout tower a side builds in the field (`works`), 24x46,
  its origin on the middle of its 12x12 footprint: four posts braced, a ladder,
  a platform with the team's rail and roof, a rifleman at the rail. Frame 0
  standing, 1 the same, 2 the ruin, 3 its pegs: `buildings::frame`. It stands
  on posts over open ground: men walk under it.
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


def tailings():
    """The middle mine's dump, in front of its claim: a low heap of waste
    rock on the map's 4x2 solid cells there, the rails from the adit run out
    onto it, a cart tipped at their end. 36x26, its origin on the claim's
    middle, the heap's foot 23 below it."""
    c = Canvas(36, 26)
    rng = random.Random(11)
    for y in range(8, 26):
        for x in range(0, 36):
            dx, dy = (x - 17.5) / 17.5, (y - 18.0) / 9.5
            d = dx * dx + dy * dy
            if d > 1.0 - 0.1 * rng.random() or y > 24:
                continue
            # Lit from the top left, as the knoll it was dug from.
            lit = -0.6 * dx - dy
            ch = "Q" if lit > 0.55 else "R" if lit < -0.45 else "r"
            if rng.random() < 0.16:
                ch = rng.choice("gQRG")
            c.px(x, y, ch)
    # Where the heap meets the ground, dark.
    for x in range(36):
        if c.get(x, 24) != ".":
            c.px(x, 24, "W")
    # Spill down the front from the cart: grey stone among the rock.
    for x, y in ((19, 15), (20, 17), (18, 18), (21, 19), (19, 20), (22, 21), (20, 22)):
        c.px(x, y, rng.choice("gL"))
    # The rails, on ties, onto the heap's top, and their stop block.
    for y in range(2, 13):
        if y % 2 == 0:
            for x in range(13, 22):
                c.px(x, y, "W")
        c.px(14, y, "g")
        c.px(20, y, "g")
    for x in range(14, 21):
        c.px(x, 12, "o")
    # The cart, tipped forward over the stop, its load out.
    for y in range(9, 13):
        for x in range(15, 20):
            c.px(x, y, "G" if y > 9 else "g")
    c.px(14, 12, "k")
    c.px(20, 12, "k")
    for x, y in ((16, 13), (18, 14), (17, 15)):
        c.px(x, y, "g")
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


# The fort's buildings, 40x48: the lot, 24x24, is x 8..31, y 22..45, the origin
# on its middle; a building is 32 wide, overhanging its lot as the fort does
# its cells, and its front wall's foot is on the lot's bottom row but one.
BW, BH = 40, 48
LX0, LY0, LX1, LY1 = 8, 22, 32, 46
FOOT = 44


def planks_v(c, x0, x1, y0, y1):
    """A wall of upright boards, lit on the left, its right edge and foot dark."""
    for y in range(y0, y1):
        for x in range(x0, x1):
            ch = "O" if (x - x0) % 3 == 0 else "o"
            if x == x1 - 1:
                ch = "W"
            c.px(x, y, ch)
    for x in range(x0, x1):
        c.px(x, y1 - 1, "W")


def planks_h(c, x0, x1, y0, y1):
    """A wall of clapboards: a dark line under every third row."""
    for y in range(y0, y1):
        for x in range(x0, x1):
            ch = "W" if (y - y0) % 3 == 2 else ("O" if x == x0 else "o")
            if x == x1 - 1:
                ch = "W"
            c.px(x, y, ch)


def window(c, x0, y0, w, h, lit=False):
    """Panes in a dark frame, a glint top left, or lit from inside."""
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            if lit:
                ch = "y" if x == x0 + w // 2 or y == y0 + h // 2 else "U"
            else:
                ch = "W" if x == x0 + w // 2 else "G"
            c.px(x, y, ch)
    if not lit:
        c.px(x0, y0, "L")
        c.px(x0 + 1, y0, "L")
        c.px(x0, y0 + 1, "L")
    for x in range(x0 - 1, x0 + w + 1):
        c.px(x, y0 + h, "W")
        c.px(x, y0 - 1, "W")


def boardwalk(c, x0, x1):
    for x in range(x0, x1):
        c.px(x, FOOT - 1, "W" if x % 4 == 3 else "O")
        c.px(x, FOOT, "o")
        c.px(x, FOOT + 1, "W")


def false_front(c, x0, x1, y0, y1, crown):
    """A false front of clapboards over the roof, its cornice jutting, a
    stepped crown `crown` wide on top."""
    planks_h(c, x0, x1, y0, y1)
    mid = (x0 + x1) // 2
    planks_h(c, mid - crown // 2, mid + crown // 2, y0 - 4, y0)
    for x in range(mid - crown // 2 - 1, mid + crown // 2 + 1):
        c.px(x, y0 - 5, "W")
    for x in range(mid - crown // 2, mid + crown // 2):
        c.px(x, y0 - 4, "O")
    for x in range(x0 - 1, x1 + 1):
        c.px(x, y0, "O")
        c.px(x, y0 + 1, "W")


def gunsmith():
    """A shop under a false front, a rifle painted on its sign, the team's
    awning, rifles in its window, a boardwalk."""
    c = Canvas(BW, BH)
    planks_v(c, 4, 36, 24, FOOT + 1)
    false_front(c, 5, 35, 10, 24, 18)
    # The sign: a rifle on a board.
    for y in range(13, 21):
        for x in range(8, 32):
            c.px(x, y, "W" if y in (13, 20) or x in (8, 31) else "a")
    for x in range(11, 25):
        c.px(x, 16, "G")
    c.px(11, 15, "G")
    for x in range(22, 29):
        c.px(x, 17, "h")
    for x in range(25, 29):
        c.px(x, 18, "h")
    c.px(28, 16, "h")
    c.px(20, 17, "G")
    # The awning, scalloped, on two posts.
    for x in range(3, 37):
        c.px(x, 25, "P")
        c.px(x, 26, "b")
        c.px(x, 27, "b" if x % 3 else "P")
        if x % 2 == 0:
            c.px(x, 28, "B")
    for x in (5, 34):
        for y in range(28, FOOT - 1):
            c.px(x, y, "W")
    window(c, 8, 32, 8, 6)
    for x in range(8, 16):
        c.px(x, 34, "g")
        c.px(x, 36, "h")
    window(c, 28, 32, 4, 6)
    # The door.
    for y in range(30, FOOT - 1):
        for x in range(19, 26):
            c.px(x, y, "H" if x in (19, 25) or y == 30 else ("h" if y not in (35, 36) else "H"))
    c.px(24, 37, "y")
    boardwalk(c, 2, 38)
    return c.rows()


def powder_house():
    """A squat magazine of stone under a tin roof, its iron-banded door under
    a red board, crates of TNT and a keg by it, the team's pennant on top."""
    c = Canvas(BW, BH)
    for y in range(26, FOOT + 1):
        row = y - 26
        for x in range(7, 33):
            ch = "R" if row % 4 == 3 or (x + (row // 4) * 3) % 6 == 0 else "r"
            if x == 7:
                ch = "Q"
            if x == 32:
                ch = "R"
            c.px(x, y, ch)
    for x in range(7, 33):
        c.px(x, FOOT, "R")
        c.px(x, FOOT + 1, "W")
    # The roof: tin, in rows to its ridge.
    for j in range(11):
        y = 25 - j
        for x in range(4 + j, 36 - j):
            ch = "L" if x == 4 + j else ("G" if x % 3 == 0 else "g")
            if j == 0 or x == 35 - j:
                ch = "G"
            c.px(x, y, ch)
    for x in range(15, 25):
        c.px(x, 14, "L" if x < 20 else "g")
    # The pennant.
    for y in range(3, 15):
        c.px(20, y, "g")
    for y, w in ((3, 6), (4, 5), (5, 3), (6, 1)):
        for x in range(21, 21 + w):
            c.px(x, y, "P" if y == 3 else "b")
    # The red board and the door.
    for x in range(14, 26):
        c.px(x, 28, "t")
        c.px(x, 29, "w" if x % 2 else "t")
        c.px(x, 30, "t")
    for y in range(32, FOOT):
        for x in range(17, 23):
            c.px(x, y, "G" if y in (34, 40) else ("h" if x < 22 else "H"))
        c.px(16, y, "W")
        c.px(23, y, "W")
    c.px(21, 37, "L")
    # Two crates of TNT stacked, and a keg.
    for bx, by in ((29, 38), (31, 33)):
        for y in range(by, by + 6):
            for x in range(bx, bx + 6):
                c.px(x, y, "W" if y == by or x == bx + 5 else ("t" if y == by + 2 else "o"))
    for y in range(38, FOOT + 1):
        for x in range(2, 7):
            c.px(x, y, "G" if y in (39, 43) else ("O" if x == 2 else ("W" if x == 6 else "o")))
    return c.rows()


def livery():
    """A barn, its gable to the south under the team's roof, its hay door and
    hoist, the big doors braced, a horseshoe over them, a bale and a trough."""
    c = Canvas(BW, BH)
    planks_v(c, 4, 36, 22, FOOT + 1)
    # The gable, and the roof's two slopes over it.
    for y in range(2, 22):
        hw = 3 + (y - 2) * 0.82
        x0, x1 = int(20 - hw), int(20 + hw)
        for x in range(x0, x1):
            if x - x0 < 3:
                ch = "P"
            elif x1 - 1 - x < 3:
                ch = "b" if x1 - 1 - x == 2 else "B"
            else:
                ch = "O" if x % 3 == 0 else "o"
            c.px(x, y, ch)
    for x in range(1, 39):
        c.px(x, 21, "P" if x < 20 else "b")
        c.px(x, 22, "B")
    # The hay door, the hay, and the hoist over it.
    for x in range(17, 24):
        c.px(x, 7, "W")
    c.px(20, 8, "J")
    c.px(20, 9, "J")
    for y in range(11, 18):
        for x in range(16, 24):
            c.px(x, y, "W" if x in (16, 23) or y == 11 else "H")
    for x in range(17, 23):
        c.px(x, 15, "a")
        c.px(x, 16, "J" if x % 2 else "a")
        c.px(x, 17, "a")
    c.px(18, 14, "U")
    c.px(21, 14, "a")
    # The big doors, braced, and the horseshoe over them.
    for y in range(29, FOOT):
        t = (y - 29) / 14.0
        for x in range(10, 30):
            ch = "o"
            if x in (10, 19, 20, 29) or y == 29:
                ch = "W"
            elif x in (int(10 + 9 * t), int(19 - 9 * t), int(20 + 9 * t), int(29 - 9 * t)):
                ch = "O"
            c.px(x, y, ch)
    for x in (18, 21):
        c.px(x, 25, "L")
        c.px(x, 26, "g")
    for x in (19, 20):
        c.px(x, 27, "g")
    # A bale, and a trough.
    for y in range(38, FOOT + 1):
        for x in range(31, 38):
            c.px(x, y, "W" if y == FOOT else ("U" if y == 38 else ("J" if x in (33, 35) else "a")))
    for y in range(40, FOOT + 1):
        for x in range(1, 9):
            if y == 40:
                ch = "O"
            elif y == 41 and 1 < x < 8:
                ch = "L" if x < 3 else "g"
            else:
                ch = "W" if x in (1, 8) or y == FOOT else "o"
            c.px(x, y, ch)
    return c.rows()


def saloon():
    """Two floors behind a tall false front with its gilt sign, the team's
    balcony on posts, lit windows and the swinging doors, a boardwalk."""
    c = Canvas(BW, BH)
    planks_h(c, 4, 36, 13, FOOT + 1)
    false_front(c, 6, 34, 4, 13, 16)
    for y in range(5, 11):
        for x in range(9, 31):
            if y in (5, 10) or x in (9, 30):
                ch = "Z"
            elif (y in (7, 8)) and x % 3 != 0 and 11 <= x <= 28:
                ch = "W"
            else:
                ch = "y"
            c.px(x, y, ch)
    for x in (8, 18, 28):
        window(c, x, 15, 4, 5)
    # The balcony and its posts.
    for x in range(3, 37):
        c.px(x, 22, "P")
        c.px(x, 23, "b" if x % 2 else "B")
        c.px(x, 24, "b" if x % 2 else "B")
        c.px(x, 25, "B")
        c.px(x, 26, "W")
    for x in (5, 34):
        for y in range(27, FOOT - 1):
            c.px(x, y, "W")
    # The lit windows below, and the doors.
    window(c, 8, 31, 6, 6, lit=True)
    window(c, 26, 31, 6, 6, lit=True)
    for y in range(29, FOOT - 1):
        for x in range(16, 24):
            c.px(x, y, "H")
    for y in range(32, 39):
        for x in range(16, 24):
            c.px(x, y, "W" if x in (16, 19, 20, 23) else ("O" if y % 2 else "o"))
    c.px(18, 33, "U")
    c.px(21, 33, "U")
    boardwalk(c, 2, 38)
    return c.rows()


def rising(seed):
    """A frame of timbers going up on its floor: posts, beams, a brace, a
    ladder, planks stacked in front."""
    rng = random.Random(seed)
    c = Canvas(BW, BH)
    for y in range(36, FOOT + 1):
        for x in range(4, 36):
            c.px(x, y, "W" if y == FOOT else ("o" if (x + y) % 5 else "O"))
    tops = [18 + rng.randrange(0, 5) for _ in range(4)]
    for x, top in zip((5, 14, 24, 33), tops):
        for y in range(top, 37):
            c.px(x, y, "O")
            c.px(x + 1, y, "W")
    for x in range(5, 35):
        c.px(x, 27, "o")
        c.px(x, 28, "W")
    for x in range(5, 26):
        c.px(x, max(tops[:3]), "o")
        c.px(x, max(tops[:3]) + 1, "W")
    for i in range(9):
        c.px(15 + i, 35 - i, "O")
        c.px(16 + i, 35 - i, "W")
    # The ladder.
    for y in range(22, 37):
        c.px(28, y, "h")
        c.px(30, y, "h")
        if y % 3 == 0:
            c.px(29, y, "J")
    # Planks stacked in front, and a sawhorse.
    for y, ch in ((41, "O"), (42, "o"), (43, "W")):
        for x in range(1, 14):
            c.px(x, y, ch)
    for x in range(30, 38):
        c.px(x, 40, "O")
    for x, y in ((31, 41), (31, 42), (36, 41), (36, 42)):
        c.px(x, y, "W")
    return c.rows()


def ruin(seed, kind):
    """Ash on the lot, charred posts and beams, and what was left of it."""
    rng = random.Random(seed)
    c = Canvas(BW, BH)
    for _ in range(5):
        cx, cy = rng.randrange(10, 30), rng.randrange(32, 42)
        rx, ry = rng.randrange(6, 11), rng.randrange(3, 5)
        for y in range(cy - ry, cy + ry + 1):
            for x in range(cx - rx, cx + rx + 1):
                if ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1 and LY0 + 6 <= y <= FOOT + 1:
                    c.px(x, y, rng.choice("WWHH"))
    if kind == "powder":
        # Blown: stones flung about a hole.
        for y in range(34, 42):
            for x in range(13, 28):
                if ((x - 20) / 6.5) ** 2 + ((y - 38) / 3.5) ** 2 <= 1:
                    c.px(x, y, "k" if ((x - 20) / 5) ** 2 + ((y - 38) / 2.5) ** 2 <= 1 else "H")
        for _ in range(34):
            x, y = rng.randrange(1, 38), rng.randrange(28, FOOT + 2)
            if ((x - 20) / 6.5) ** 2 + ((y - 38) / 3.5) ** 2 <= 1:
                continue
            c.px(x, y, "r")
            c.px(x + 1, y, "R")
            c.px(x, y - 1, "Q")
    posts = (9,) if kind == "powder" else (5, 33)
    for x in posts:
        top = rng.randrange(20, 30)
        for y in range(top, FOOT):
            c.px(x, y, "W")
            c.px(x + 1, y, "H")
    for a, b in ((7, 37), (17, 42)):
        for x in range(a, a + 17):
            y = b - (x - a) // 3
            c.px(x, y, "o")
            c.px(x, y + 1, "W")
            c.px(x, y + 2, "H")
    if kind == "livery":
        # The roof fallen in, half burnt.
        for y in range(31, 37):
            for x in range(10 + (y - 31), 29 - (y - 31) // 2):
                c.px(x, y, rng.choice("BHHWW") if x > 19 else rng.choice("bBBHW"))
    if kind == "saloon":
        # The sign, fallen face up.
        for x in range(12, 26):
            c.px(x, 39, "Z")
            c.px(x, 40, "y" if x % 3 else "W")
            c.px(x, 41, "W")
    return c.rows()


def lot():
    """The empty lot: a peg at each corner, a line between them, a few stones."""
    c = Canvas(BW, BH)
    for i, x in enumerate(range(LX0 + 1, LX1 - 1)):
        if i % 2 == 0:
            c.px(x, LY0 + 1, "a")
            c.px(x, FOOT, "J")
    for i, y in enumerate(range(LY0 + 2, FOOT)):
        if i % 2 == 0:
            c.px(LX0, y, "a")
            c.px(LX1 - 1, y, "J")
    for x, y in [(LX0, LY0 + 1), (LX1 - 1, LY0 + 1), (LX0, FOOT), (LX1 - 1, FOOT)]:
        c.px(x, y - 2, "O")
        c.px(x, y - 1, "o")
        c.px(x, y, "W")
    for x, y in ((14, 30), (23, 36), (17, 40)):
        c.px(x, y, "r")
        c.px(x + 1, y, "R")
    return c.rows()


BUILDINGS = [
    ("gunsmith", gunsmith, "gun"),
    ("powder_house", powder_house, "powder"),
    ("livery", livery, "livery"),
    ("saloon", saloon, "saloon"),
]


def mill():
    """A stamp mill: a tall shed of boards under the team's roof, its stamps
    in their frame under a lean-to, an iron stack smoking, the ore chute and a
    cart of ore in front."""
    c = Canvas(BW, BH)
    # The tall shed on the left, its gable to the south.
    planks_v(c, 4, 22, 16, FOOT + 1)
    for y in range(6, 17):
        hw = 2 + (y - 6) * 0.85
        x0, x1 = int(13 - hw), int(13 + hw)
        for x in range(x0, x1):
            if x - x0 < 2:
                ch = "P"
            elif x1 - 1 - x < 2:
                ch = "B"
            else:
                ch = "b" if (x + y) % 4 else "B"
            c.px(x, y, ch)
    for x in range(2, 24):
        c.px(x, 16, "P" if x < 13 else "b")
        c.px(x, 17, "B")
    # A window high in the gable, and the shed's door.
    window(c, 11, 10, 4, 3)
    for y in range(32, FOOT):
        for x in range(8, 14):
            c.px(x, y, "W" if x in (8, 13) or y == 32 else "H")
    c.px(12, 38, "L")
    # The iron stack, its cap, and its smoke's soot.
    for y in range(2, 26):
        c.px(29, y, "L" if y > 3 else "G")
        c.px(30, y, "g")
        c.px(31, y, "G")
    for x in range(28, 33):
        c.px(x, 3, "G")
    c.px(28, 1, "k")
    c.px(30, 0, "k")
    # The lean-to over the stamps, sloping down to the right.
    for x in range(21, 37):
        y = 23 + (x - 21) // 5
        c.px(x, y, "P" if x < 26 else "b")
        c.px(x, y + 1, "B")
    for x in (22, 35):
        for y in range(25, FOOT):
            c.px(x, y, "W")
    # The stamps: a beam, five iron rods with their heads, the mortar box.
    for x in range(23, 35):
        c.px(x, 28, "o")
        c.px(x, 29, "W")
    for i, x in enumerate(range(24, 34, 2)):
        lift = (i % 2) * 2
        for y in range(29, 37 - lift):
            c.px(x, y, "L" if y < 31 else "g")
        c.px(x, 37 - lift, "G")
        c.px(x, 38 - lift, "G")
    for y in range(39, FOOT):
        for x in range(23, 35):
            c.px(x, y, "W" if y == 39 or x in (23, 34) else ("o" if y % 2 else "h"))
    # The chute from the shed to the stamps.
    for i in range(8):
        c.px(15 + i, 25 + i // 2, "O")
        c.px(15 + i, 26 + i // 2, "W")
    # A cart of ore in front.
    for y in range(40, FOOT + 1):
        for x in range(14, 21):
            if y == 40:
                ch = "Z" if x % 2 else "y"
            else:
                ch = "G" if y == FOOT or x in (14, 20) else "g"
            c.px(x, y, ch)
    c.px(15, FOOT + 1, "k")
    c.px(19, FOOT + 1, "k")
    return c.rows()


def stockade():
    """A blockhouse of logs, its upper floor jutting over the lower, loopholes
    in both, under the team's roof and pennant, stakes by its foot."""
    c = Canvas(BW, BH)

    def logs(x0, x1, y0, y1):
        for y in range(y0, y1):
            row = y - y0
            for x in range(x0, x1):
                ch = "W" if row % 3 == 2 else ("O" if row % 3 == 0 else "o")
                if x == x0:
                    ch = "J" if row % 3 != 2 else "h"
                if x == x1 - 1:
                    ch = "W"
                c.px(x, y, ch)
        for x in range(x0, x1):
            c.px(x, y1 - 1, "W")

    logs(9, 31, 29, FOOT + 1)
    # The upper floor, wider, and its shadow under it.
    logs(5, 35, 15, 29)
    for x in range(9, 31):
        c.px(x, 29, "H")
    for x in (5, 34):
        c.px(x, 29, "W")
    # Loopholes.
    for x0, y0 in ((9, 20), (18, 20), (27, 20), (13, 34), (25, 34)):
        for x in range(x0, x0 + 4):
            c.px(x, y0, "k")
    # The door, iron-banded.
    for y in range(36, FOOT):
        for x in range(18, 23):
            c.px(x, y, "G" if y in (38, 42) else ("h" if x < 22 else "H"))
        c.px(17, y, "W")
        c.px(23, y, "W")
    # The roof: a pyramid of the team's shingles.
    for j in range(9):
        y = 14 - j
        half = 17 - 2 * j
        for x in range(20 - half, 20 + half):
            left = x < 20
            ch = ("b" if left else "B") if j % 2 == 0 else ("P" if left else "b")
            if j == 0:
                ch = "B"
            if x == 20 - half:
                ch = "P" if j else "B"
            c.px(x, y, ch)
    # The pennant.
    for y in range(0, 7):
        c.px(20, y, "g")
    for y, w in ((0, 6), (1, 5), (2, 3)):
        for x in range(21, 21 + w):
            c.px(x, y, "P" if y == 0 else "b")
    # Stakes at its foot, either side of the door.
    for x0 in (1, 32):
        for x in range(x0, x0 + 7, 3):
            for y in range(37, FOOT + 1):
                cols = [".", "O", "."] if y == 37 else ["O", "o", "W"]
                for k, col in enumerate(cols):
                    if col != ".":
                        c.px(x + k, y, col)
    return c.rows()


def hotel():
    """Three floors of clapboard under a pitched roof and a chimney, a sign
    board, rows of windows, the team's porch roof on posts, a boardwalk."""
    c = Canvas(BW, BH)
    planks_h(c, 4, 36, 10, FOOT + 1)
    # The roof, pitched to a ridge, its gable end dark.
    for j in range(6):
        y = 9 - j
        for x in range(3 + 2 * j, 37 - 2 * j):
            c.px(x, y, "W" if j == 0 else ("H" if x % 4 == 0 else "h"))
    for x in range(3, 37):
        c.px(x, 10, "W")
    # The chimney.
    for y in range(0, 7):
        for x in range(28, 31):
            c.px(x, y, "R" if y % 2 else "r")
    c.px(28, 0, "Q")
    # Two floors of windows, shuttered in the team's color.
    for y0 in (12, 20):
        for x0 in (7, 15, 23, 31):
            if x0 == 31:
                x0 = 30
            window(c, x0, y0, 3, 4, lit=(x0 == 15 and y0 == 20))
            c.px(x0 - 1, y0 + 1, "b")
            c.px(x0 - 1, y0 + 2, "B")
            c.px(x0 + 3, y0 + 1, "b")
            c.px(x0 + 3, y0 + 2, "B")
    # The sign board between the floors.
    for y in range(26, 30):
        for x in range(10, 30):
            if y in (26, 29) or x in (10, 29):
                ch = "W"
            elif y in (27, 28) and x % 3 != 0 and 12 <= x <= 27:
                ch = "w"
            else:
                ch = "o"
            c.px(x, y, ch)
    # The porch roof and its posts.
    for x in range(2, 38):
        c.px(x, 30, "P")
        c.px(x, 31, "b" if x % 3 else "B")
        c.px(x, 32, "B")
    for x in (4, 35):
        for y in range(33, FOOT - 1):
            c.px(x, y, "W")
    # The ground floor: two lit windows and the double door.
    window(c, 7, 35, 5, 4, lit=True)
    window(c, 28, 35, 5, 4, lit=True)
    for y in range(34, FOOT - 1):
        for x in range(16, 24):
            c.px(x, y, "W" if x in (16, 19, 20, 23) or y == 34 else ("G" if y < 37 else "h"))
    c.px(18, 39, "y")
    c.px(21, 39, "y")
    boardwalk(c, 2, 38)
    return c.rows()


# The lookout tower, 24x46: its footprint, 12x12, is x 6..17, y 34..45, the
# origin (12, 40) on its middle; its feet on row 45.
TW, TH = 24, 46
TFOOT = 45


def tower():
    c = Canvas(TW, TH)
    # The back posts, in shade, then the front posts and their braces.
    for x in (6, 17):
        for y in range(20, TFOOT - 2):
            c.px(x, y, "W")
    for x in (3, 20):
        for y in range(20, TFOOT + 1):
            c.px(x, y, "O" if x == 3 else "o")
            c.px(x + 1, y, "W")
    for i in range(0, 12):
        c.px(5 + i, 23 + i, "h")
        c.px(18 - i, 23 + i, "W")
    for x in range(4, 20):
        c.px(x, 34, "o")
        c.px(x, 35, "W")
    # The ladder up the front.
    for y in range(18, TFOOT + 1):
        c.px(10, y, "h")
        c.px(13, y, "h")
        if y % 3 == 0:
            for x in (11, 12):
                c.px(x, y, "J")
    # The platform, its planks' ends lit.
    for x in range(1, 23):
        c.px(x, 18, "O")
        c.px(x, 19, "o" if x % 3 else "W")
        c.px(x, 20, "W")
    # The lookout behind the rail: his hat and shoulders, his rifle out.
    for (x, y, ch) in ((14, 9, "a"), (15, 9, "a"), (13, 10, "a"), (14, 10, "a"), (15, 10, "a"), (16, 10, "a"),
                       (14, 11, "s"), (15, 11, "k"), (13, 12, "b"), (14, 12, "b"), (15, 12, "b"), (16, 12, "B")):
        c.px(x, y, ch)
    for i in range(7):
        c.px(16 + i, 12 - i // 2, "G")
    # The rail: posts, a top rail and the team's boards.
    for y in range(12, 18):
        for x in range(1, 23):
            ch = "b" if y in (14, 15) else ("W" if x in (1, 11, 22) else ".")
            if y == 12:
                ch = "O"
            if y == 13:
                ch = "W" if x in (1, 11, 22) else "."
            if y in (16, 17):
                ch = "B" if y == 17 else "P"
            if ch != ".":
                c.px(x, y, ch)
    # The roof on its corner posts, the team's, a peak over the middle.
    for y in range(6, 12):
        c.px(2, y, "W")
        c.px(21, y, "W")
    for y in range(1, 7):
        half = 3 + (y - 1) * 2
        for x in range(12 - half, 12 + half):
            c.px(x, y, "B" if y == 6 else ("P" if x < 12 else "b"))
    for x in range(0, 24):
        c.px(x, 6, "B")
    return c.rows()


def tower_ruin():
    """Charred stumps of its posts, the platform fallen across them."""
    rng = random.Random(91)
    c = Canvas(TW, TH)
    for x, top in ((3, 37), (20, 39), (6, 40), (17, 41)):
        for y in range(top, TFOOT + 1):
            c.px(x, y, "W")
            c.px(x + 1, y, "H")
    for x in range(1, 23):
        y = 40 + x // 6
        c.px(x, y, rng.choice("oWH"))
        c.px(x, y + 1, "W")
    for _ in range(12):
        c.px(rng.randrange(2, 22), rng.randrange(41, TFOOT + 1), rng.choice("HWk"))
    return c.rows()


def tower_pegs():
    c = Canvas(TW, TH)
    for x, y in ((6, 34), (17, 34), (6, TFOOT), (17, TFOOT)):
        c.px(x, y - 2, "O")
        c.px(x, y - 1, "o")
        c.px(x, y, "W")
    return c.rows()


UPGRADES = [
    ("mill", mill, "mill"),
    ("stockade", stockade, "stockade"),
    ("hotel", hotel, "hotel"),
]


def sprite(name, origin, frames, extra=""):
    out = [f"\nsprite {name}\norigin {origin[0]} {origin[1]}\n{extra}"]
    for i, rows in enumerate(frames):
        if i:
            out.append("\n")
        out.extend(r + "\n" for r in rows)
    return out


# Shadows: a building's silhouette with the building's origin, one for both
# teams, in shadows.sprites. The game draws them with the engine's
# `Blend::Darker` (its rule 25), which ignores the key and darkens what is under
# a shadow one step of its ramp, sand, grass or rock alike, as the mesas'
# `shadow` does; moved to the bottom right, the light from the top left
# (`terrain::SHADOW_AT`), so it falls the same way when red's is flipped.
SHADOW_KEY = "o"


def shadow(frames):
    return [["".join(SHADOW_KEY if c != "." else "." for c in r) for r in rows] for rows in frames]


fort_file = [
    "# The forts, blue. Written by scripts/make_buildings.py: edit that, not this,\n",
    "# then run scripts/team_colors.py for forts_red.sprites. 72x82, the origin on the\n",
    "# middle of the map's 6x6 fort cells, the gate on the right. Frame 0 whole, 1 and 2\n",
    "# broken, 3 fallen: `terrain::fort_frame`. Its shadow is in shadows.sprites.\n",
]
shadow_file = [
    "# The shadows of the forts, their buildings, the claims' upgrades and the claims,\n",
    "# one for both teams. Written by scripts/make_buildings.py: edit that, not this.\n",
    "# Each is its building's silhouette with the building's origin, a frame for each\n",
    "# of the building's but the empty lot, drawn with Blend::Darker: the key does\n",
    "# not matter.\n",
]
forts = [fort(d) for d in range(4)]
fort_file += sprite("fort_blue", (36, 48), forts)
shadow_file += sprite("fort_shadow", (36, 48), shadow(forts))
fort_file.append("\n# The fort's buildings, 40x48, the origin on the middle of their 3x3 lot: frame 0\n")
fort_file.append("# standing, 1 going up, 2 the ruin, 3 the empty lot: `buildings::frame`; each\n")
fort_file.append("# over its shadow.\n")
for i, (name, draw, kind) in enumerate(BUILDINGS):
    frames = [draw(), rising(50 + i), ruin(60 + i, kind), lot()]
    fort_file += sprite(f"{name}_blue", (20, 34), frames)
    # Its shadow standing, going up and in ruins; an empty lot casts none.
    shadow_file += sprite(f"{name}_shadow", (20, 34), shadow(frames[:3]))
fort_file.append("\n# The claims' upgrades, on the claims' lots, the same, each over its shadow.\n")
for i, (name, draw, kind) in enumerate(UPGRADES):
    frames = [draw(), rising(70 + i), ruin(80 + i, kind), lot()]
    fort_file += sprite(f"{name}_blue", (20, 34), frames)
    shadow_file += sprite(f"{name}_shadow", (20, 34), shadow(frames[:3]))
fort_file.append("\n# The lookout tower a side builds in the field, 24x46, the origin on its 12x12\n")
fort_file.append("# footprint's middle, over its shadow; frame 1 is frame 0, 3 its pegs.\n")
standing = tower()
tower_frames = [standing, standing, tower_ruin(), tower_pegs()]
fort_file += sprite("tower_blue", (12, 40), tower_frames)
shadow_file += sprite("tower_shadow", (12, 40), shadow(tower_frames[:3]))
with open("assets/forts.sprites", "w", newline="\n") as f:
    f.writelines(fort_file)

# Each claim building's base sits this far above the claim's middle.
BACK = 7
claims = [
    "# The claims: a gold mine, a water tower and a rail depot. Written by\n",
    "# scripts/make_buildings.py: edit that, not this. Each stands at the back of\n",
    "# its claim's ring, its origin on the claim's middle, over its shadow. The\n",
    "# flag shows the holder: frame 0 nobody, 1 blue, 2 red, 3 green, 4 yellow.\n",
]
for name, origin, frame in (
    ("gold_claim", (20, 29 + BACK), gold_claim()),
    ("water_tower", (15, 43 + BACK), water_tower()),
    ("depot", (24, 27 + BACK), depot()),
):
    claims += sprite(name, origin, [frame])
    shadow_file += sprite(name + "_shadow", origin, shadow([frame]))
claims.append("\n# The middle claim's tailings, in front of it: `terrain::TAILINGS`.\n")
heap = tailings()
claims += sprite("tailings", (18, 1), [heap])
shadow_file += sprite("tailings_shadow", (18, 1), shadow([heap]))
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

gvvv.
gvvvv
gvvv.
g....
g....
g....
g....
G....

gyyy.
gyyyy
gyyy.
g....
g....
g....
g....
G....
""")
with open("assets/claims.sprites", "w", newline="\n") as f:
    f.writelines(claims)
with open("assets/shadows.sprites", "w", newline="\n") as f:
    f.writelines(shadow_file)

# Where each flag's foot goes, from the claim's middle: on the knoll's top, on
# the tank's roof, on the station's roof.
FLAGS = {"gold": (7, -31), "water": (1, -49), "depot": (-12, -32)}
print("assets/forts.sprites, claims.sprites and shadows.sprites written; flags at", FLAGS)
