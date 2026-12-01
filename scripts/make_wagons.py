"""Writes assets/wagons.sprites, the wagons, blue, seen from the side as the men
are, facing right; the game flips them to face left (`wagons::faces_left`).

Run from the repository: `python scripts/make_wagons.py`, then
`python scripts/team_colors.py` for red's. Edit this script, not the file it
writes. Each is 44x24, its origin (22, 17), six pixels above where its wheels
meet the ground. A pair of horses pulls it by its tongue, the bay nearer, the
chestnut beyond, each with its head up, its mane and tail, a collar and a white
blaze, and its legs in a gallop of three frames.

Frames as a man's: 0 still, 1 to 3 rolling (the spokes turn, the horses
gallop), 4 firing, 5 the wreck, the horses gone.

- `gunner_blue`: a wagon of planks with the team's stripe, two riflemen in the
  bed and the driver on his seat with the reins.
- `gatling_blue`: a wagon plated in steel with the team's stripe, the gun on
  its mount behind a shield, its barrels out over the horses, its brass
  hopper, and the gunner behind it.
- `supply_blue`: a wagon under a canvas cover on its hoops, the team's stripe
  along it, crates of rounds at its tail and the driver with the reins. It
  carries no gun: its frame 4 is its frame 0.
"""

W, H = 44, 24
GROUND = 23


class Canvas:
    def __init__(self):
        self.p = [["."] * W for _ in range(H)]

    def px(self, x, y, c):
        if 0 <= x < W and 0 <= y < H and c != ".":
            self.p[y][x] = c

    def art(self, x0, y0, rows, colors=None):
        for dy, row in enumerate(rows):
            for dx, ch in enumerate(row):
                if colors:
                    ch = colors.get(ch, ch)
                self.px(x0 + dx, y0 + dy, ch)

    def rows(self):
        return ["".join(r) for r in self.p]


# A horse facing right, 18 wide: `m` its coat, `l` lit, `d` shaded, `H` its
# mane, tail and hooves, `w` the blaze, `a` the collar. Rows 0 to 9 the head
# and body, then the legs, four rows, for each gait.
HORSE = [
    "..............H.H.",
    ".............Hmlm.",
    "............Hmmmmw",
    "...........Hmmm.dw",
    "..........Hmma....",
    "..llllllllHmma....",
    "lHmmmmmmmmmmad....",
    "HHmmmmmmmmmmd.....",
    "H.mmmmmmmmmd......",
    "H..ddddddddd......",
]
LEGS = {
    "stand": [
        "...d.d....d.d.....",
        "...d.d....d.d.....",
        "...d.d....d.d.....",
        "...H.H....H.H.....",
    ],
    "reach": [
        "..d..d....d..d....",
        ".d....d...d...d...",
        "d......d..d....d..",
        "H......H..H....H..",
    ],
    "gather": [
        "...dd.....dd......",
        "...dd.....dd......",
        "...d.d...d.d......",
        "...H.H...H.H......",
    ],
    "push": [
        "...d.d...d.d......",
        "..d...d.d...d.....",
        ".d....d.d....d....",
        ".H....H.H.....H...",
    ],
}
GAITS = {0: "stand", 1: "reach", 2: "gather", 3: "push", 4: "stand"}
BAY = {"m": "h", "l": "J", "d": "H"}
CHESTNUT = {"m": "S", "l": "s", "d": "o"}


def horse(c, x0, y0, coat, gait, bob=0):
    c.art(x0, y0 + bob, HORSE, coat)
    c.art(x0, y0 + 10, LEGS[gait], coat)


def horses(c, frame):
    gait = GAITS[frame]
    other = {"stand": "stand", "reach": "push", "gather": "reach", "push": "gather"}[gait]
    bob = 1 if gait == "gather" else 0
    # The chestnut beyond, a hand higher, so its back, neck and head show
    # over the bay's; the bay nearer.
    horse(c, 26, GROUND - 18, CHESTNUT, other, 1 - bob if gait != "stand" else 0)
    horse(c, 25, GROUND - 13, BAY, gait, bob)


def wheel(c, cx, cy, r, phase, hub):
    """A wheel side on: its rim, four spokes turned by `phase` eighths of a
    quarter turn, its hub."""
    import math
    for a in range(0, 360, 4):
        t = math.radians(a)
        c.px(round(cx + r * math.cos(t)), round(cy + r * math.sin(t)), "W")
    for k in range(4):
        t = math.radians(k * 90 + phase * 30)
        for s in range(1, r):
            c.px(round(cx + s * math.cos(t)), round(cy + s * math.sin(t)), "o")
    c.px(cx, cy, hub)


def wheels(c, frame, hub="G"):
    phase = 0 if frame in (0, 4) else frame - 1
    wheel(c, 6, GROUND - 5, 5, phase, hub)
    wheel(c, 19, GROUND - 4, 4, (phase + 1) % 3, hub)


def man(c, x, y, rifle=False, reins=False):
    """A man seated, from his hat at (x, y): hat, face, shirt in the team's
    color down to row y + 8."""
    c.art(x, y, [
        ".aa..",
        "aaaa.",
        ".sk..",
        ".ss..",
        "Bbbb.",
        "bbbb.",
        "bbbb.",
        "Bbbb.",
    ])
    c.px(x + 4, y + 1, "a")
    if rifle:
        for i in range(5):
            c.px(x + 3 + i, y + 6 - i, "G")
        c.px(x + 3, y + 5, "s")
    if reins:
        c.px(x + 4, y + 5, "s")


def bed(c, wood, light, edge, stripe=("b", "B")):
    """The wagon's bed side on, a little from above: the inside over its side."""
    for x in range(1, 24):
        c.px(x, 10, "H")
        c.px(x, 11, light)
        for y in range(12, 17):
            c.px(x, y, wood)
        c.px(x, 13, stripe[0])
        c.px(x, 14, stripe[1])
        c.px(x, 17, edge)
    for y in range(10, 18):
        c.px(0, y, edge)
        c.px(24, y, edge)
    # The tongue to the horses.
    for x in range(24, 30):
        c.px(x, 16 - (x - 24) // 3, "W")


def gunner(frame):
    c = Canvas()
    if frame == 5:
        return wreck(c, "o", "O")
    horses(c, frame)
    man(c, 4, 4, rifle=True)
    man(c, 11, 4, rifle=True)
    # The driver on his seat, the reins to the horses.
    for x in range(17, 24):
        c.px(x, 9, "W")
    man(c, 18, 1, reins=True)
    for x in range(23, 39):
        c.px(x, 6 + (x - 23) // 5, "W")
    bed(c, "o", "O", "W")
    for x in range(3, 24, 5):
        c.px(x, 15, "W")
    wheels(c, frame)
    if frame == 4:
        for x, y in ((12, 4), (13, 3), (19, 4), (20, 3), (12, 3)):
            c.px(x, y, "U" if (x + y) % 2 else "y")
    return c.rows()


def gatling(frame):
    c = Canvas()
    if frame == 5:
        return wreck(c, "g", "L")
    horses(c, frame)
    # The gunner behind the gun, the reins tied off at the front.
    man(c, 2, 3)
    for x in range(22, 39):
        c.px(x, 9 + (x - 22) // 6, "W")
    # The mount, the breech and hopper, the barrels.
    for y in range(6, 10):
        c.px(9, y, "G")
        c.px(10, y, "g")
    for y in range(4, 7):
        for x in range(6, 12):
            c.px(x, y, "G" if y == 6 else "g")
    for x in range(12, 29):
        c.px(x, 4, "L")
        c.px(x, 5, "g")
    for x in (16, 22, 28):
        c.px(x, 4, "G")
        c.px(x, 5, "G")
    c.art(8, 1, ["yU", "Zy", "Zy"])
    # The shield before the gunner.
    for y in range(3, 10):
        c.px(12, y, "L")
        c.px(13, y, "G")
    bed(c, "g", "L", "G")
    for x in range(3, 24, 4):
        c.px(x, 12, "L")
        c.px(x, 16, "L")
    wheels(c, frame, "L")
    if frame == 4:
        c.art(29, 3, ["Uy.", "yUy", "Uy."])
    return c.rows()


def supply(frame):
    c = Canvas()
    if frame == 5:
        return wreck(c, "O", "J")
    horses(c, 0 if frame == 4 else frame)
    # The driver on his seat, the reins to the horses.
    for x in range(17, 24):
        c.px(x, 9, "W")
    man(c, 19, 1, reins=True)
    for x in range(23, 39):
        c.px(x, 6 + (x - 23) // 5, "W")
    # The canvas over its hoops, lit from the top left, the team's stripe.
    for x in range(1, 19):
        top = 3 if 3 <= x <= 15 else 4 if 2 <= x <= 16 else 6
        for y in range(top, 11):
            ch = "w" if (x < 9 or y < 6) else "L"
            if y == top:
                ch = "w"
            if x in (5, 10, 15):
                ch = "g"
            c.px(x, y, ch)
        c.px(x, 8, "b")
        c.px(x, 9, "B")
    # Crates of rounds at its tail.
    c.art(0, 6, ["Oo", "oW", "Oo", "oW"])
    bed(c, "o", "O", "W")
    for x in range(3, 24, 5):
        c.px(x, 15, "W")
    wheels(c, 0 if frame == 4 else frame)
    return c.rows()


def wreck(c, wood, light):
    """The bed broken and burnt where it fell, a wheel off, the horses gone."""
    import random
    rng = random.Random(len(wood) + ord(wood))
    for x in range(1, 24):
        top = 12 + (x % 5 == 0) * 2
        for y in range(top, 18):
            r = rng.random()
            if r < 0.15:
                continue
            c.px(x, y, "k" if r < 0.45 else "W" if r < 0.65 else wood)
        if rng.random() < 0.5:
            c.px(x, top - 1, light)
    wheel(c, 18, GROUND - 4, 4, 1, "G")
    # The other wheel on its side by it.
    for x in range(1, 10):
        c.px(x, GROUND, "W")
        c.px(x, GROUND - 1, "o" if x % 3 else "W")
    for x in range(24, 31):
        c.px(x, GROUND - 1, "W")
    return c.rows()


out = [
    "# The wagons, blue. Written by scripts/make_wagons.py: edit that, not this, then\n",
    "# run scripts/team_colors.py. Seen from the side, facing right; flipped to face\n",
    "# left. Frames as a man's: 0 still, 1 to 3 rolling, 4 firing, 5 the wreck.\n",
]
for name, make in (("gunner_blue", gunner), ("gatling_blue", gatling), ("supply_blue", supply)):
    out.append(f"\nsprite {name}\norigin 22 17\noutline ramp k\n")
    for f in range(6):
        if f:
            out.append("\n")
        out.extend(r + "\n" for r in make(f))
with open("assets/wagons.sprites", "w", newline="\n") as f:
    f.writelines(out)
print("assets/wagons.sprites written")
