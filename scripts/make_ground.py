"""Writes assets/ground.sprites: the pieces the map's ground kinds are built from.

Run from the repository: `python scripts/make_ground.py`. Edit this script, not
the file it writes. Each autotiled kind has the engine's five pieces of 8x8, in
its order (fill, outer, across, down, inner), in a few versions:

- `rock_parts`: the top of a sandstone mesa, lit on its top and left edges.
- `trail_parts`: packed dirt, its edges broken into the sand.
- `grass_parts`: dry grass, in tufts with sand between, its edges thinning out.

And the cliff faces, scattered on the rock cells with open ground below
(`world.map`): 8 wide and 12 tall, two rows of the mesa's top, then the face,
which hangs 4 pixels over the cell below, as a wall seen from the south does.
"""

N = 8


def h(*xs):
    """A fixed hash in [0, 1) of a few whole numbers."""
    n = 0x2545F491
    for x in xs:
        n = ((n ^ (x & 0xFFFFFFFF)) * 0x01000193) & 0xFFFFFFFF
        n = ((n ^ (n >> 15)) * 0x2C1B3C6D) & 0xFFFFFFFF
    n ^= n >> 12
    return (n & 0xFFFF) / 65536.0


def inside(piece, x, y, edge):
    """Whether a pixel is in the kind, in one of the five pieces, with edges
    `edge` pixels in from the side that is open."""
    lo, hi = edge, N - 1 - edge
    if piece == "fill":
        return True
    if piece == "across":
        return lo <= y <= hi
    if piece == "down":
        return lo <= x <= hi
    if piece == "outer":
        if not (lo <= x <= hi and lo <= y <= hi):
            return False
        # Round the corners a pixel.
        return not ((x in (lo, hi)) and (y in (lo, hi)))
    if piece == "inner":
        # Open only at the four corners, a notch of `edge` square.
        return not ((x < lo or x > hi) and (y < lo or y > hi))
    raise ValueError(piece)


PIECES = ["fill", "outer", "across", "down", "inner"]


def side_open(piece, x, y, edge):
    """Which sides of a pixel in the kind border the open ground."""
    out = []
    for name, dx, dy in (("up", 0, -1), ("left", -1, 0), ("right", 1, 0), ("down", 0, 1)):
        nx, ny = x + dx, y + dy
        if 0 <= nx < N and 0 <= ny < N:
            if not inside(piece, nx, ny, edge):
                out.append(name)
    return out


def rock(piece, v):
    rows = []
    for y in range(N):
        row = ""
        for x in range(N):
            if not inside(piece, x, y, 1):
                row += "."
                continue
            sides = side_open(piece, x, y, 1)
            if "up" in sides:
                row += "T"
            elif "left" in sides:
                row += "Q"
            elif "right" in sides or "down" in sides:
                row += "R"
            else:
                # The top: sandstone with patches of light and dark, a few
                # pixels each, by a hash of the pixel's 2x2 block.
                b = h(x // 2, y // 2, v, 7)
                p = h(x, y, v, 3)
                if b < 0.12 and p < 0.7:
                    row += "Q"
                elif b > 0.9 and p < 0.7:
                    row += "R"
                else:
                    row += "r"
        rows.append(row)
    return rows


def dirt(piece, v):
    rows = []
    for y in range(N):
        row = ""
        for x in range(N):
            if not inside(piece, x, y, 1):
                # The edge breaks up: a few clumps of dirt past it.
                near = inside(piece, min(max(x, 1), 6), min(max(y, 1), 6), 1)
                row += "J" if near and h(x // 2, y // 2, v, 11) < 0.3 else "."
                continue
            # Clumps of sand eat into the edge, and the dirt is packed smooth
            # with a few darker ruts and pale patches of two pixels or so.
            if side_open(piece, x, y, 1) and h(x // 2, y // 2, v, 13) < 0.2:
                row += "."
                continue
            b = h(x // 2, y, v, 17)
            if b < 0.05:
                row += "h"
            elif b > 0.88:
                row += "O"
            else:
                row += "J"
        rows.append(row)
    return rows


def grass(piece, v):
    rows = []
    for y in range(N):
        row = ""
        for x in range(N):
            if not inside(piece, x, y, 1):
                row += "."
                continue
            # Dry grass, thick, with a little sand between, and blades of
            # darker and sage; it thins in clumps toward its edge.
            edge = not inside(piece, x, y, 2)
            b = h(x // 2, y // 2, v, 23)
            p = h(x, y, v, 29)
            if (edge and b < 0.5) or b < 0.08:
                row += "."
            elif p < 0.10:
                row += "J"
            elif p < 0.16:
                row += "n"
            elif p < 0.30:
                row += "O"
            else:
                row += "a"
        rows.append(row)
    return rows


def face(kind, v):
    """A cliff face 8x12: rows 0 and 1 the mesa's top and its lip, then the
    face, with its layers and cracks, and the dark foot. `kind` is which ends
    are open: mid, l, r, lr."""
    rows = []
    open_l = kind in ("l", "lr")
    open_r = kind in ("r", "lr")
    for y in range(12):
        row = ""
        for x in range(N):
            if (open_l and x == 0 and y in (0, 11)) or (open_r and x == 7 and y in (0, 11)):
                row += "."
                continue
            if y == 0:
                row += "r"
            elif y == 1:
                row += "T"
            elif y == 11:
                row += "W"
            elif open_l and x == 0:
                row += "Q"
            elif open_r and x == 7:
                row += "W"
            else:
                # Sandstone in flutes down the face: each column its own
                # shade, a dark crack here and there with a lit column left
                # of it, one darker layer across, and the foot in shadow.
                col = h(x, v, 31)
                if col < 0.16 and y > 2:
                    row += "W"
                elif h(x + 1, v, 31) < 0.16 and y > 2:
                    row += "r"
                elif y == 2:
                    row += "r" if h(x, v, 37) < 0.6 else "Q"
                elif y == 7 and h(x, v, 43) < 0.6:
                    row += "W"
                elif y >= 9:
                    row += "W" if h(x, y, v, 41) < 0.5 else "R"
                elif col > 0.75:
                    row += "r"
                else:
                    row += "R"
        rows.append(row)
    return rows


out = [
    "# Written by scripts/make_ground.py: edit that, not this. The map's ground:\n",
    "# the pieces of rock, trail and grass, and the rock's cliff faces.\n",
]


def sprite(name, frames, origin=None):
    out.append(f"\nsprite {name}\n")
    if origin:
        out.append(f"origin {origin}\n")
    for i, rows in enumerate(frames):
        if i:
            out.append("\n")
        out.extend(r + "\n" for r in rows)


VERSIONS = 3
sprite("rock_parts", [rock(p, v) for v in range(VERSIONS) for p in PIECES])
sprite("trail_parts", [dirt(p, v) for v in range(VERSIONS) for p in PIECES])
sprite("grass_parts", [grass(p, v) for v in range(VERSIONS) for p in PIECES])
for kind in ("mid", "l", "r", "lr"):
    sprite(f"face_{kind}", [face(kind, v) for v in range(3)])

with open("assets/ground.sprites", "w", newline="\n") as f:
    f.writelines(out)
print("assets/ground.sprites written")
