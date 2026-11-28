# Plan

## Status

Written by session 1, 2026-11-28. Read this first, then the milestone in hand.

- Milestone in hand: **M2, held ground and forts**. Nothing of it is built.
- M1 is done: see "M1 as built" below for what it left and how it is checked.
- Known wrong or thin: see "Open" at the end of M1 as built.

## The game

Claim Jumpers: a top-down real-time strategy game in the Old West, the player (blue, `Team::Blue`, the left of the map) against a computer opponent (red, `Team::Red`, the right). The map is 200×120 cells of 8 pixels, 1600×960, about 3½ screens across and 4 down, and point-symmetric: a feature at cell (c, r) has its twin at (199 − c, 119 − r). The canvas is 480×270: the view is the top 230 rows, the panel the bottom 40.

The economy is held ground. Seven claims, a gold claim in the middle, a gold claim near each fort, two water towers and two rail depots, pay their holder every few seconds. Combat is by squads of a few men, each man with his own hit points, firing on his own reload. Cover is rocks, which are solid cells of the map and never break, and fences and barrels, which are entities that TNT breaks. A side wins by destroying the other's fort.

Decided in session 1, so a later session need not decide them again:

- Infantry fire only while their squad stands. A squad given a move goes there without stopping to fight; an idle squad fires at the nearest enemy in range; an attack order walks into range of that squad and fires. The gunner wagon (M4) is the one that fires on the move.
- A shot is aimed at a random man of the target squad, hits by a chance that falls from near to far, and its damage is cut by the best cover on the line from the target toward the shooter, within a few pixels of the target.
- Squads find their way with the engine's distance field from the destination, made once per order and cut down to a few waypoints, kept in the squad.
- The team colors come from one sprite file: `assets/units.sprites` and `assets/forts.sprites` are blue, and `scripts/team_colors.py` writes their red twins. Run it after editing either.
- The map is written by `scripts/make_map.py`, which also writes the minimap sprite. Edit the script, not `assets/world.map`.

## Milestones

Each ends with `cargo test` and `cargo lint` passing and its check.

### M1, squads on the map — done

The map with rocks, fences, barrels, forts and claims, desert ground, the view moved by keys and by the pointer at an edge, the minimap; the title screen and the pause; pistoleros and riflemen of both sides; select by click, by box and with Shift, Ctrl and a digit for groups; right-click to move, round rocks, or to attack, Shift to queue; idle squads fire, men fall, cover cuts damage; shot sounds. Check: a test per rule, `cargo sim check` over a skirmish, and the screenshots.

### M2, held ground and forts

- A claim is taken by a squad standing on it, within its radius, with no enemy squad inside it, for a few seconds; it pays its holder every few seconds, the amounts in `[economy]`; the ring and flag show the holder and the progress. Events and sounds `claim_taken`.
- Money on the panel. Recruit buttons on the panel when the fort is selected or always (decide), each with its cost, greyed when short; a recruited squad walks out of the fort's gate. Sound `recruited`.
- A squad of its own side standing within reach of its fort gets a man back every few seconds for a part of the squad's cost.
- Forts have hit points, draw their damage, can be attacked by right-click; a destroyed fort ends the match: the win and the loss screens, each with a sound, and a click or `start` back to the title.
- Check: tests of capture, contested capture, income, recruit, reinforce and a fort's fall; a route from the title to the win against a red side that stands still, kept in `scripts/routes/` (declare a goal `won`).

### M3, dynamiters and TNT

- The dynamiter squad: its sprites, a throw at a spot with a fuse and an arc, a blast that hurts every man, wagon, fence, barrel and fort in its radius, falling off with distance, a crater for a while, bursts, and the `blast` sound. Fences and barrels break and stop giving cover.
- The panel's Throw button and its key-free targeting: click the button, then left-click the spot; right-click on an enemy by a selected dynamiter squad throws at it. Idle dynamiters throw at enemies in range on their own.
- Check: tests of the blast's damage, of cover broken, and of a throw ordered from the panel.

### M4, wagons

- The gunner wagon, fast, its riflemen firing while it moves; the Gatling wagon, slow and tough, its burst strong against infantry. One wagon a squad, with hit points of its own. Turned with `.rotate()` and `rotsprite`, wheels and dust. TNT strong against them, small arms weak.
- Recruit buttons and costs. Sounds `gatling` and the gunner's shots.
- Check: tests of firing on the move, of the Gatling against infantry, and of TNT against a wagon.

### M5, the computer opponent

- Red recruits by a plan in tuning, sends squads to the claims it does not hold, defends a claim under attack and its fort, and attacks with a group when it is strong enough. It sees no more than a player would use.
- Check: a test where red against a still blue takes claims and destroys the fort within a bound of frames; a test of a whole match of red against a copy of itself on the blue side, which ends with a winner within a bound. Measure the cost of a step with a full map and write it here.

### M6, finish

- Balance from the self-play numbers, the art and sound pass (`look` lines, `sim assets` numbers, energies), controls on the title screen, and anything the owner found.

## M1 as built

Session 1, 2026-11-28. `cargo test` (26 tests) and `cargo lint` pass; `cargo sim check --set start=skirmish --frames 900` and `cargo sim fuzz --set start=skirmish --runs 40` pass.

Where things are:

- The flow of a step is in `lib.rs`: the screen (title, play, paused), then `control::step` (input to selection and orders), `squads::step` (orders to walking), `combat::step` (targets, shots, the fallen), `control::prune`. M2's economy goes after combat, as `economy::step`, with its state in `World` as `economy`.
- Ids come from one `Ids` in `World`: cover and claims take theirs first, in `Terrain::new`, so squad ids start after them (about 135). Tests find squads by `common::ids(&world, team)`, never by number.
- `Claim` already has `owner: Option<Team>`, which the ring, the flag and the minimap draw; nothing sets it yet. `KindTuning::cost` is there and unused. `CoverTuning::fence_hp` and `barrel_hp` are there for M3; a cover's frame 1 is its broken look.
- `sounds.toml` already has `blast`, `claim`, `recruit`, `win` and `loss`; `Game::sound` plays only the shots so far.
- Panel buttons are `hud::buttons`, a list of `Button { rect, label, action, enabled }`, and `control::press` does each `Action`. Recruiting and the throw are new `Action`s there.
- The map's places: blue's fort is cells 8-13 by 76-81 (middle 88,632), red's the twin (1512,328). Claims by the top-left of their 2�2: gold 99,59 (the middle), gold 28,58, water 58,28, depot 80,102, and red's twins. A ridge, cols 92-93 from row 16 to 50, has passes at rows 27-28 and 44-45; its twin is cols 106-107. `scripts/make_map.py` lists every rock.
- The starts: `match` (three squads a side outside each gate), `skirmish` (two a side at 568,728, the riflemen in range), `cover` (riflemen behind the fence at cells 44-49 of row 64 against riflemen in the open), `path` (a squad west of the ridge), `crowd` (six blue squads at 880,640).
- Measured: a step of a match with six squads costs under 0.2 ms; under `sim check` about 3.7 ms, most of it the 24 KB map serialized each step. A whole match of 36,000 steps under the checks is two minutes, so the M5 self-play test runs without them, as the guide says.

Open: known thin, none of it wrong by a test.

- A squad fired on from beyond its own range does not answer or close in; only an attack order makes it walk to a target. M5 may want a "return fire" rule for both sides.
- Squads ordered at different times to one spot stand on each other; only one order spreads its squads.
- Men do not look for the cover beside them: a squad's formation is fixed about its middle, so the player places it.
- The selection marks under the men are faint; the bar over a selected squad is what reads.
- The owner has not played it yet.
