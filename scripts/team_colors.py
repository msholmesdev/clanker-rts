"""Writes the red twins of the blue sprite files: run after editing either.

`python scripts/team_colors.py` reads assets/units.sprites, wagons.sprites
and forts.sprites and writes units_red.sprites, wagons_red.sprites and
forts_red.sprites, with every sprite name's `_blue` made `_red` and, in the
rows only, blue's keys B b P made red's X x Y.
"""

SWAP = str.maketrans("BbP", "XxY")

for name in ("units", "wagons", "forts"):
    out = [f"# Written by scripts/team_colors.py from {name}.sprites: edit that, not this.\n"]
    with open(f"assets/{name}.sprites") as f:
        for line in f:
            text = line.rstrip("\n")
            if text.startswith("#"):
                continue
            if text.startswith("sprite "):
                out.append(text.replace("_blue", "_red") + "\n")
            elif text and " " not in text:
                out.append(text.translate(SWAP) + "\n")
            else:
                out.append(text + "\n")
    with open(f"assets/{name}_red.sprites", "w", newline="\n") as f:
        f.writelines(out)

print("units_red.sprites, wagons_red.sprites and forts_red.sprites written")
