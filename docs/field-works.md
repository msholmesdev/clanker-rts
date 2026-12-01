# Field works: barricade, buried charge, lookout tower and the supply wagon

A plan, approved by the owner on 2026-12-01 and not yet begun. Nothing of it is built. Read `AGENTS.md` and the status in `docs/plan.md` first, as every session does; this file is the work in hand.

## Why

Everything a side builds today stands on a fixed lot (four shops by the fort, one upgrade a claim), and cover is the map's alone. A squad can only move, shoot, throw and change stance. The owner asked for "a few things to do more than move units around", in the spirit of squad-built forward works, and chose:

- **Barricade**, **buried powder charge** and **lookout gun tower**, built by **any foot squad** (the charge by dynamiters).
- A **supply wagon**, the owner's idea, so a tower "can't just shoot for free forever": a tower holds a count of shots and a wagon hauls more from the fort.
- Barbed wire was offered and not chosen. It is out of this work.

Two rules hold throughout:

- **Nothing player-placed is solid.** `Terrain::path` is found once an order, and `squads::step` walks `squad.pos` along its waypoints with no collision (only the men `slide`), so a new solid cell would strand squads and the computer. The tower stands on posts and men pass under it.
- **The computer meets and uses them**, measured with `levels_table` of `tests/balance.rs`.

## What the code is like now (read on 2026-12-01, at f2d64fb)

Checked against the source, so the next session need not find it again. `src/lib.rs`, `scenarios.rs`, `tooltips.rs`, `stances.rs`, `figures.rs`, `wagons.rs` and the tests were not read in full: read them before changing them.

- **Cover** (`terrain.rs`): `Cover { id, kind, pos, hp }` in `Terrain.cover`, `CoverKind { FenceH, FenceV, Barrel }` with `sprite()` and `size()`, made only from the map's spawns in `Terrain::new`. It is not solid: `Terrain::open` asks the map's cells alone. `Terrain::cover(target, shooter, tuning)` samples the line from the man toward the shooter out to `cover.reach` (10) and takes the best cut of any unbroken piece whose box holds a sample; it loops over every piece for every shot. `tnt::blast` takes `damage * tnt.cover * falloff` off each piece and pushes `Event::CoverBroken`. A broken piece stays in the list, drawn at frame 1.
- **Buildings** (`buildings.rs`): `Building { id, team, kind, pos, hp, stage, claim, bought }` in `Terrain.buildings`, all made from the map's lots in `Terrain::new`; the list never grows or shrinks today. `rect()` is `LOT` (24) square about `pos`. `Stage { Lot, Rising { left }, Standing, Ruin }`. One `buildings.hp` and one `build_steps` for every kind (`begin`, `step`, `most_hp`, `draw`, `raise`). `of(terrain, team, kind)` finds by `claim.is_none() && team && kind`. `NO_SQUAD` (`u32::MAX`) is the thrower of a powder house's sticks, which `step` pushes into `tnt.sticks` with `from == to`.
- **Things that find a building by its place or side**, each of which a tower in the field would be caught by: `control::base_at` (any building of the side with no claim selects the fort), `control::shop_at` (any standing one with no claim is a shop), `control::building_at` (a foe's, up: wanted), `combat::choose_target`'s last choice (a foe's building in range: wanted), `ai::think`'s `Job::Attack` (a foe's building within `engage`: wanted), `tnt::blast` (wanted), `combat::ping_losses` (looks the building up by id after `BuildingLost`).
- **Orders** (`squads.rs`): `Order { Move, Attack, Siege, Raze, Throw }`, walked in `squads::step`'s `loop` over `squad.orders.first()`, each arm either dropping the order, standing (`break None`) or naming a destination. `Target { Squad, Fort, Building, Spot }`. A squad with no orders is `stances::idle`'s.
- **Combat** (`combat.rs`): `choose_target` returns `None` for a squad that walked this step unless `kind.fires_moving()`. `step` works out every `Shot` before dealing any; `Shot::Man` carries the cut of `terrain.cover` and `buildings::stockade_cut`. `fired_at` pairs `(target squad, shooter squad)` for `alarm`, which sets `squad.attacker`.
- **Kinds** (`kinds.rs`): `Kind::ALL` is the five, and the recruit row is `Kind::ALL` in order (`hud::buttons`). `Kind::sprite` and `icon` index tables by `self as usize`. `wagon()`, `throws()`, `fires_moving()`, `body()`, `reach()`. `SquadsTuning` has a field a kind and `of`/`of_mut`; `KindTuning` is `deny_unknown_fields`. About 97 uses of `Kind::ALL`, `wagon()`, `Kind::Gunner` and `Kind::Gatling` across `src` and `tests` (19 in `tests/wagons.rs`, 8 in `tests/balance.rs`): look at each when a sixth kind comes.
- **The panel** (`hud.rs`), 480 wide and 40 tall from `VIEW_H`: the minimap to about 68; the selection (`draw_selection`) from `MINIMAP.right() + 8` to about 214, which with the fort, a claim or a shop selected is the build buttons from `BUILD_X` (76), 32 apart; the money at `MONEY_X` (218); five recruit buttons from `RECRUIT_X` (262), 30 wide and 32 apart, ending at 422; the orders column at `ORDERS_X` (424), 52 wide, three rows 11 high and 12 apart (STOP, THROW, the stance), ending at row 38. **There is no free room**: a sixth recruit button and three works' buttons fit nowhere as it is.
- **The hand** (`control.rs`): `Control.aiming: bool` is the throw being aimed; in `step` the next left press in the view calls `throw`, a right press puts it away. `Control { fort, claim, shop }` are what is selected besides squads. `order` reads a right-click: a foe's squad, then fort, then building, else a move to `free_spread`'s spots. `lib.rs`'s `act(seat, action, events)` does a panel button's `Action`.
- **The computer** (`ai.rs`): `think` sets a `Duty` a squad (`Job { Claim, Defend, Muster, Attack }`) and gives orders only when they change. `threats` is squads only. `worth` and `army` weigh squads; `plan_step` takes the next `Step` of the level's `plan` (a list of names in `[ai.LEVEL]`). `counter` picks among the kinds unlocked.
- **The step** (`lib.rs`, `step_players`): each seat's control, the buttons pressed, `ai::step`, `squads::step`, `combat::step`, `buildings::step`, `improvements::step`, `wagons::step`, `economy::step`, `economy::train`, the pings of buildings lost, then the end.
- **Art**: the palette is full at 32 colors, so new sprites reuse keys. `terrain.sprites`, `tnt.sprites`, `units.sprites` and `ui.sprites` have no script and are edited by hand; `make_buildings.py`, `make_wagons.py` and `team_colors.py` write the rest. `make_wagons.py`'s wagons are 44x24, origin (22, 17), frames 0 still, 1 to 3 rolling, 4 firing, 5 the wreck.

## The design

### One framework: a site, an order, an aim (`src/works.rs`, new)

- `Work { Barricade, Charge, Tower }`, `Site { id, team, work, at, across: bool, left }`, `Charge { id, team, pos }`, `Works { sites, charges }` in `World.works` (`#[serde(default)]`); `WorksTuning` as `[works]` in `tuning.toml`.
- `works::place(world, team, work, at, squads)`: checks (money, `at` open, the work's needs, spacing), pays, pushes the `Site`, gives each chosen squad that can build it `Order::Build { site }`.
- `Order::Build { site }` in `squads.rs`: walk to the site's stand point, on the squad's side of it, so the squad ends behind its own barricade; then stand. `works::step` takes one step off `site.left` for each squad standing within `works.reach` with that order in hand.
- At 0 the work is made (`Event::WorkDone`) and the orders drop. A site no squad holds an order for is removed and its cost paid back.
- Builders do not fire: `combat::choose_target` returns `None` while the order in hand is `Build`.
- A right-click on a site of one's side resumes it (`control::order`, before the move).
- `lib.rs`: `works::step` runs after `squads::step`, before `combat::step`.
- A site is drawn as pegs and a line with a bar of the work done, for every seat.

### Barricade

- A row of `works.barricade_pieces` (4) `Cover` pieces 8 px apart, pushed into `terrain.cover`: the existing system whole. `Terrain::cover` cuts shots for anyone behind it, either side, and `tnt::blast` breaks it.
- New `CoverKind::BarricadeH` / `BarricadeV`, `cover.barricade` (0.5), `cover.barricade_hp`; sprites `barricade_h`, `barricade_v` (whole, broken) in `assets/terrain.sprites`, from the keys the fence and the barrel use.
- It lies across the line from the squad to the click (`Site.across`, by the greater of the two axes).
- A broken piece of a barricade is removed from `terrain.cover`; the map's own stay, drawn broken. So the list `Terrain::cover` scans does not grow over a match.
- To check with a test and a shot: a formation is three across at `squads.spacing` (7) and its rows 5.6 apart, and cover reaches 10 px from a man, so only the men nearest a wall are behind it. That is how the map's fences work too. Choose the stand point so the front men are within reach, and assert it for them.

### Buried powder charge

- Dynamiters only, with the powder house standing; at most `works.charges_most` a side.
- Made, it is a `Charge`. When a foe's man or wagon comes within `works.charge_trigger`, it pushes a `tnt::Stick` lit where it lies (`from == to`, `squad: buildings::NO_SQUAD`, blowing `works.charge_fuse` steps on), as `buildings::step` does for a burning powder house. The blast hurts all in its radius, by the rule of session 3.
- A blast that reaches a charge sets it off.
- `draw_seat` draws a charge only for a seat that is not a foe of its side (tag `"charge"`). It is in the state for both, as lockstep needs.

### Lookout tower

- A `buildings::Building` of new `Kind::Tower`, pushed into `terrain.buildings` already `Standing` when its site is done. Being a `Building` it gets without more work: `Target::Building`, `Order::Raze`, a right-click on a foe's, blast damage, the computer burning it within `engage`, `BuildingLost`, the loss ping, fires and smoke.
- Needs the gunsmith. Not within `works.tower_apart` of another of its alliance.
- New on `Building` (`#[serde(default)]`): `ammo: u32`, `reload: u32`.
- `buildings::Kind::field()` marks it, and the places listed above that assume a lot learn it: `of`, `raise`, `can_build`, `control::base_at`, `control::shop_at`, the computer's `free`. `Kind::FORT` and `Kind::CLAIM` stay as they are.
- Hit points by kind (`BuildingsTuning::hp_of`) in `most_hp` and `draw`.
- A field building's ruin is pruned at the start of the next `buildings::step`, after `combat::ping_losses` has read it.
- It fires in `combat::step` (`works::fire`), with the squads' `Shot::Man`, cover, tracers and alarm (shooter `NO_SQUAD`; check what `stances::answer` does with an attacker that is no squad): at the nearest foe squad within `works.tower_range`, a shot each `works.tower_reload`, while `ammo > 0`. Squads only, never forts or buildings.
- Over it: a bar of its shots under its hit points. `Event::TowerDry` at 0 pings its side's minimap.

### Supply wagon

- `squads::Kind::Supply`: a wagon, unarmed, needing the livery (`buildings::needs`). `Kind::armed()` is false for it. `Kind::ARMED` is the five: the recruit row, the computer's `counter` and the balance duels. `Kind::ALL` is all six. `[squads.supply]` in the tuning, its range, damage and shots 0. `Squad.load: u32` (`#[serde(default)]`), full when it comes out.
- `Order::Supply { building }`, by a right-click on a tower of one's side, and it stays while the tower stands:
  - with a load, it drives to the tower and gives a shot each `works.supply_give` steps to any tower of its alliance within `works.supply_reach`;
  - empty, it drives to its fort, loads within `forts.reach` a shot each `works.supply_load` steps for `works.round_cost` dollars each (no money, no load), and comes back.
  - So the line is on the map and can be raided.
- It takes no claim (`economy::step` counts armed squads only), has no worth to the computer (`ai::worth`), and is chosen as a target like any squad.

### The panel and the hand (`hud.rs`, `control.rs`, `tooltips.rs`)

- The orders column goes to four rows of 9: STOP, THROW, the stance, **WORKS**. Check the fit with `--shot end --scale 3`: the 8 px font in a 9 px button leaves its bottom row on the outline, which capitals do not use. If it does not read, fall back to two columns of two.
- WORKS turns the recruit row to the works' page (`Control.works_page`): Barricade, Charge, Tower (`Action::Place { work }`, an icon and a cost as a recruit button has, greyed with the reason in its tooltip) and the supply wagon (`Action::Recruit { kind: Supply }`, with `draw_training`). WORKS again turns it back.
- `Action::Place` sets `Control.placing: Option<Work>` beside `aiming`. As a throw's aim: a banner, the work's footprint at the pointer (a tower's with its range), the next left click in the view places it, a right click or STOP puts it away, as does losing the last selected squad that can build it.
- `draw_selection`'s line for one squad: "building", "hauling", "loading"; a supply wagon shows `load/most`.
- The title's `CONTROLS`: one line for WORKS.
- `check_control` in `lib.rs`: the new fields' invariants.

### The computer (`ai.rs`)

- All levels:
  - `worth` is 0 for a supply wagon, and no duty takes one.
  - `Job::Burn { building }`: a foe's tower within `guard_fort` of its fort, or within the tower's range of a claim it holds or is sent to, is met as a threat is (`Order::Raze`), dynamiters first.
- `works` (new in `LevelTuning`; false for easy, true for normal and hard):
  - A squad idle on a held claim with no foe within `guard_claim`, and money over `works_above`, builds one barricade on the side of the claim toward `target`'s fort.
  - Plan steps `"tower"` (at the held claim nearest the target's fort, one a claim, by the nearest free foot squad) and `"supply"` (recruited once it has a tower; its `Order::Supply` to its tower of fewest shots).
- The computer plants no charges in this work. Write that under "Open" in `docs/plan.md`.

## Order of work, a commit each

1. **Framework and barricade**: `works.rs`, `Order::Build`, the WORKS page and placing, tooltips, a `works` start in `scenarios.rs`, `tests/works.rs`.
2. **Charge**: the trigger, the hidden draw, tests in `tests/works.rs` and `tests/seats.rs`.
3. **Tower and supply wagon**: `Kind::Tower`, firing and shots, `Kind::Supply`, `Order::Supply`; art from `scripts/make_buildings.py` (`tower_blue`, `tower_shadow`), `scripts/make_wagons.py` (`supply_blue`), icons in `assets/ui.sprites`, then `scripts/team_colors.py`; `tests/towers.rs`.
4. **The computer**: `Job::Burn`, `works`, the plan steps; `tests/ai.rs`, `tests/levels.rs`; `levels_table` before and after.
5. `AGENTS.md` (modules, tuning tables, tests) and `docs/plan.md` (status, "Field works as built", open items), as the working rules ask.

## Files

- New: `src/works.rs`, `tests/works.rs`, `tests/towers.rs`.
- Changed: `src/lib.rs` (`World.works`, `Tuning.works`, events, `act`, the step order, drawing, invariants, sounds), `squads.rs`, `kinds.rs`, `combat.rs`, `terrain.rs`, `buildings.rs`, `control.rs`, `hud.rs`, `tooltips.rs`, `economy.rs`, `ai.rs`, `scenarios.rs`, `figures.rs` and `wagons.rs` where a kind is matched, `tuning.toml`, the sprite files and scripts above, `tests/balance.rs` (`Kind::ARMED`), `tests/common/mod.rs` (helpers to place a work).
- The engine is read-only. No new crates.

## First numbers (`[works]`, guesses to tune)

| | cost | work | other |
|---|---|---|---|
| Barricade | 40 | 240 steps | 4 pieces, cut 0.5, 30 hp each |
| Charge | 60 | 300 steps | damage 9, trigger 12 px, fuse 20 steps, 4 a side |
| Tower | 175 | 900 steps | 140 hp, range 115, damage 3.25, reload 50, 40 shots |
| Supply wagon | 120 | trained | 60 hp, speed 40, load 120 shots, $1 a shot loaded |

For scale: a rifleman's range is 110 and his damage 3.25, a stick's damage 3, a powder house's stick 6, a building's hit points 240. Forty shots at a reload of 50 is about 33 s of fire, and a wagon's load is three fills.

## Verification

- `cargo test` and `cargo lint` pass after each commit.
- Tests written with the code:
  - a barricade's pieces cut a shot at the squad that built it, and a stick breaks them;
  - an abandoned site pays back;
  - a builder does not fire;
  - a charge blows under a foe and not under its own side or an ally, and seat 1's frame has no `"charge"` draw of blue's;
  - a tower fires, runs dry and falls silent;
  - a wagon fills it, goes home empty, loads for money and returns;
  - a supply wagon takes no claim;
  - the computer burns a tower by its claim, and at `works = true` builds a barricade and a tower.
- `cargo sim run --set start=works --shot end --scale 3`, and `--seat 1`, to look at the panel's four rows, the works' page, the art and the hidden charge.
- `cargo sim check --set start=works --frames 1800` and `--set start=match` for determinism and restore.
- `cargo test --release --test balance -- --ignored --nocapture` (`levels_table`) before step 4 and after: each level still beats the one below.
- `cargo test --release --test modes -- --ignored`: self-play in each mode still ends.

## Left to the owner

Choices made in the plan that the owner saw and did not change, and may yet:

- Builders stay and work, and a site left by all is taken away and paid back.
- The supply wagon shuttles by itself on one order.
- A charge is hidden from its foes and hurts its own side in the blast.
- The computer plants no charges.
