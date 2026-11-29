"""Writes assets/ground.sprites: the cliff face of the mesas.

Run from the repository: `python scripts/make_ground.py`. Edit this script, not
the file it writes. The sand, trails, grass and the mesas' tops are drawn by the
`ground` lines of `world.map` (written by `make_map.py`), pixel by pixel, with
no sprites. This is the one sprite they use: `cliff`, the face of a mesa, which
the rock's `face cliff` draws inside the rock along its southern edge, its
bottom row on the edge, repeated along it by world x.

The face is WIDTH wide, so it repeats seldom, and HEIGHT tall: the lip, a
lit row where the top breaks off; the sandstone in vertical flutes, lit on
their left and dark on their right, crossed by two bedding layers; and the
foot, darker, with the talus. A transparent pixel shows the mesa's top.
"""

WIDTH, HEIGHT = 64, 12


def h(*xs):
    """A fixed hash in [0, 1) of a few whole numbers."""
    n = 0x2545F491
    for x in xs:
        n = ((n ^ (x & 0xFFFFFFFF)) * 0x01000193) & 0xFFFFFFFF
        n = ((n ^ (n >> 15)) * 0x2C1B3C6D) & 0xFFFFFFFF
    n ^= n >> 12
    return (n & 0xFFFF) / 65536.0


def flutes():
    """The face's columns, each a flute 2 to 4 wide: for each x, its place in
    its flute (0 the lit left edge), the flute's width and its number."""
    out = []
    i = 0
    while len(out) < WIDTH:
        w = min(2 + int(h(i, 1) * 3), WIDTH - len(out))
        out += [(k, w, i) for k in range(w)]
        i += 1
    return out


def cliff():
    cols = flutes()
    rows = []
    for y in range(HEIGHT):
        row = ""
        for x in range(WIDTH):
            k, w, i = cols[x]
            # How far the lip comes down here: the top breaks off unevenly,
            # a pixel lower in places, the mesa's top showing above.
            lip = 1 if h(x // 2, 3) < 0.3 else 0
            if y < lip:
                row += "."
            elif y == lip:
                row += "T" if h(x, 5) < 0.7 else "Q"
            elif y == lip + 1:
                row += "Q" if k == 0 or h(x, 7) < 0.4 else "r"
            elif y >= HEIGHT - 1:
                row += "W"
            elif y >= HEIGHT - 3:
                # The foot: in shade, with a few lit stones of the talus.
                row += "r" if h(x, y, 11) < 0.12 else ("W" if h(x, y, 13) < 0.35 else "R")
            elif k == w - 1 and w > 2:
                # The groove between flutes, in shadow.
                row += "W" if h(i, 17) < 0.5 and y > lip + 2 else "R"
            elif y in (5, 8) and h(i, y, 19) < 0.7:
                # The bedding: a darker layer across, broken.
                row += "R"
            elif k == 0:
                row += "Q" if y < 6 else "r"
            elif k < w // 2 + 1 and h(i, 23) < 0.6:
                row += "r"
            else:
                row += "R"
        rows.append(row)
    return rows


out = [
    "# Written by scripts/make_ground.py: edit that, not this. The mesas' cliff\n",
    "# face, which world.map's rock draws along its southern edge.\n",
    "\nsprite cliff\n",
]
out.extend(r + "\n" for r in cliff())

with open("assets/ground.sprites", "w", newline="\n") as f:
    f.writelines(out)
print("assets/ground.sprites written")
