"""Writes the other sides' twins of the blue sprite files: run after editing either.

`python scripts/team_colors.py` reads assets/units.sprites, wagons.sprites
and forts.sprites and writes, for red, green and yellow, units_SIDE.sprites,
wagons_SIDE.sprites and forts_SIDE.sprites, with every sprite name's `_blue`
made `_SIDE` and, in the rows only, blue's keys B b P made the side's. From
ui.sprites it writes ui_SIDE.sprites, the twins of its sprites named `_blue`
alone: the wagons' icons on the panel, which the side's seat sees.

The palette is full, so green and yellow take ramps it has: green the cactus
greens and the light sage, yellow the gold.
"""

SIDES = {
    "red": str.maketrans("BbP", "XxY"),
    "green": str.maketrans("BbP", "Vvm"),
    "yellow": str.maketrans("BbP", "ZyU"),
}

for side, swap in SIDES.items():
    for name in ("units", "wagons", "forts"):
        out = [f"# Written by scripts/team_colors.py from {name}.sprites: edit that, not this.\n"]
        with open(f"assets/{name}.sprites") as f:
            for line in f:
                text = line.rstrip("\n")
                if text.startswith("#"):
                    continue
                if text.startswith("sprite "):
                    out.append(text.replace("_blue", f"_{side}") + "\n")
                elif text and " " not in text:
                    out.append(text.translate(swap) + "\n")
                else:
                    out.append(text + "\n")
        with open(f"assets/{name}_{side}.sprites", "w", newline="\n") as f:
            f.writelines(out)

    # The panel's icons of a side: only the sprites named `_blue`, a blank line
    # between them.
    out = ["# Written by scripts/team_colors.py from ui.sprites' `_blue` sprites: edit that, not this.\n"]
    keep = False
    with open("assets/ui.sprites") as f:
        for line in f:
            text = line.rstrip("\n")
            if text.startswith("sprite "):
                keep = text.endswith("_blue")
                if keep:
                    if len(out) > 1:
                        out.append("\n")
                    out.append(text.replace("_blue", f"_{side}") + "\n")
            elif keep and text and not text.startswith("#"):
                out.append((text if " " in text else text.translate(swap)) + "\n")
    with open(f"assets/ui_{side}.sprites", "w", newline="\n") as f:
        f.writelines(out)

print("units, wagons, forts and ui sprites written for " + ", ".join(SIDES))
