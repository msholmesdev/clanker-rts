# Plan

## Status

Written by session 7, 2026-11-28. Read this first, then the milestone in hand.

- Milestone in hand: **M6, finish**, done but for the owner: balance, the title's controls and the figures' shadows are built (see "M6 as built" at the end). What is left is what the owner finds by playing and listening, and the art left open below.
- M1 to M5 are done: see "M1 as built" to "M5 as built" below for what each left and how it is checked.
- Known wrong or thin: see "Open" at the end of each "as built".

## The game

Claim Jumpers: a top-down real-time strategy game in the Old West, the player (blue, `Team::Blue`, the left of the map) against a computer opponent (red, `Team::Red`, the right). The map is 200×120 cells of 8 pixels, 1600×960, about 3½ screens across and 4 down, and point-symmetric: a feature at cell (c, r) has its twin at (199 − c, 119 − r). The canvas is 480×270: the view is the top 230 rows, the panel the bottom 40.

The economy is held ground. Seven claims, a gold claim in the middle, a gold claim near each fort, two water towers and two rail depots, pay their holder every few seconds. Combat is by squads of a few men, each man with his own hit points, firing on his own reload. Cover is rocks, which are solid cells of the map and never break, and fences and barrels, which are entities that TNT breaks. A side wins by destroying the other's fort.

Decided in session 1, so a later session need not decide them again:

- Infantry fire only while their squad stands. A squad given a move goes there without stopping to fight; an idle squad fires at the nearest enemy in range; an attack order walks into range of that squad and fires. The gunner wagon (M4) is the one that fires on the move.
- A shot is aimed at a random man of the target squad, hits by a chance that falls from near to far, and its damage is cut by the best cover on the line from the target toward the shooter, within a few pixels of the target.
- Squads find their way with the engine's distance field from the destination, made once per order and cut down to a few waypoints, kept in the squad.
- The team colors come from one sprite file: `assets/units.sprites` and `assets/forts.sprites` are blue, and `scripts/team_colors.py` writes their red twins. Run it after editing either.
- The map is written by `scripts/make_map.py`, which also writes the minimap sprite. Edit the script, not `assets/world.map`.

Decided in session 2:

- The recruit buttons are always on the panel; blue has one fort, so nothing is selected first. A recruit comes out at the gate and walks 36 pixels out, to a spot no squad of its side holds or is walking to.
- A squad is on a claim when its middle is inside the claim's ring, an ellipse `claim_radius` across and three quarters as tall. One side alone counts up a step a step to `take_steps`, and a claim held by the other side flips straight to it; both sides on it freeze the count; no one on it counts it down a step a step. A side arriving alone where the other had a count starts from 1.
- A fort pays `fort` each pay by itself, so a side with no claims can still recruit.
- An idle squad fires at the enemy fort in its range when no enemy squad is in range. A siege order (right-click on the fort) fires at the fort before any squad, as an attack order does at its squad. Small arms do `small_arms` of their damage to a fort: TNT (M3) is meant to be what breaks forts.
- The win or the loss holds `END_HOLD` steps before a click or `start` leaves it for the title, with a new match and the tuning kept.

Decided in session 3:

- Each dynamiter throws his own stick on his own reload, one man of a squad at a time: no other throws while one is in his throwing pose (`combat::THROW_POSE`), so a volley goes out over about a second and a half. Dynamiters carry no gun.
- A blast hurts everything in its radius, both sides and both forts alike, by `damage × falloff(distance)`, the falloff linear from 1 at the middle to `tnt.edge` at the radius; fences and barrels take `tnt.cover` times that, forts `tnt.fort` times it. Cover does not cut a blast. A dynamiter's `hit_near`/`hit_far` is the chance his stick lands on the spot rather than up to `tnt.scatter` off it.
- Idle dynamiters do not throw where a man of their own side stands within the radius (plus 4); an ordered throw or attack throws regardless, the player's call.
- A throw order (`Order::Throw { at, left }`) is a stick from each man the squad had when it was given; then it is done. A right-click on an enemy is the attack order, and dynamiters attack by throwing at the squad's middle; on the fort, the siege, thrown just inside the wall facing them.
- The Throw button toggles aiming; the next left click in the view is the spot (Shift queues), a right click or Stop puts it away, and losing the last selected dynamiter does too. Aiming shows a banner, a crosshair and the blast's reach at the pointer.
- Combat is timed by `World.clock`, the steps of play, which stands still behind the title, the pause and the end, so a fuse waits out a pause. `tick` still runs everything else.
- The panel: money at 258, recruit buttons from 300 a kind, 36 apart, Stop and Throw stacked at 412. (Moved in session 4.)

Decided in session 4:

- A wagon is a squad of one `Man`, the wagon: its `hp` is the wagon's, `men = 1` in its tuning. Its crew are drawn on it and never fall alone. Every kind has `shots`, `gap` and `small_arms`: a fire is `shots` shots `gap` steps apart (`Man.burst` counts them), each its own roll at a random man; a shot's damage after cover is times the target kind's `small_arms`, 1 for men. A blast does `tnt.wagon` times a man's share to a wagon, measured from its edge (`Kind::reach`).
- Only the gun wagon fires on the move (`Kind::fires_moving`). A wagon heads (`Man.heading`, radians, 0 right) the way it rolls and, standing, turns to its target, both at `squads.wagon_turn`; the turn is for show and does not hold up its fire. Wagons are drawn from above, turned with `rotate` and `rotsprite 32`; the panel uses side-on icons (`Kind::icon`).
- A wagon by its fort gets nothing back: there is no repair.
- The panel: money at 218, five recruit buttons from 262, 30 wide and 32 apart, their costs without the dollar sign, which does not fit; Stop and Throw stacked at 424, 52 wide. A selected wagon shows its hit points, `60/60 hp`.

Decided in session 5:

- The computer plays only in `match` and the title's match, as `ai.red` and `ai.blue` say; the other starts, which the tests of single rules use, have none. The route `route_won.json` keeps red still with `ai.red = false` in its tuning, as M2 asked.
- It thinks every `think_every` steps (red on the multiples of the clock, blue half way between) and keeps a job a squad (`Duty`) between thoughts. It gives the orders a player gives and recruits through `economy::recruit`. It sees what is on the map and the minimap, which the player sees too; there is no fog.
- Its order of business: recruit the next of the plan or save for it; defend (an enemy within `guard_fort` of its fort or `guard_claim` of a claim it holds is met by its nearest squads not attacking or defending until they are worth more); attack with every other squad when they are worth `attack_ratio` times the enemy's army and `attack_at`, until the attackers fall below `retreat` of it; the rest to the nearest claim it does not hold, the fewest sent first. A squad's worth is its cost by its share of hit points left.
- An attacker sieges the enemy fort and turns on an enemy squad within `engage` of it. A claim job ends when the claim is taken; the squad stays there until it is needed.

Decided in session 6, at the owner's word (the sounds were "Galaga, not a western"; the ground flat; the buildings too flat and small; the wagon not readable as a wagon with horses):

- The sounds are WAV files written by `scripts/make_sounds.py`, not sfxr: shots of a crack, a body of noise and a low boom with a canyon's echoes, dynamite a long boom and its debris, the claim a dinner triangle, recruiting two notes of a bugle, the win its charge, the loss a tolling bell. Each is scaled to the energy the sfxr sound it replaced had, a dB or two louder for the shots.
- The ground is drawn in layers: six sands of noise, wide multiplied patches of hardpan, the map's tiles (rock as red sandstone mesas with cliff faces, dry grass, worn trails from each gate to the claims, scatter of plants and stones, mesquite and saguaros on cells of their own), then the mesas' shadows to the bottom right, multiplied. The palette's rock ramp is now sandstone; water and flame took blue-light and gold to make room for two sages.
- Buildings take more room than their cells, upward, over the same solid cells and gate, so nothing the game does changes: the fort is 72x82 over its 48x48, the claim buildings stand at the back of their ring.
- Wagons are drawn side on, as the men are, flipped by `wagons::faces_left`; the heading still turns in the state as M4 made it, and nothing reads the sprite's angle. The M4 decision to draw them from above with `rotate` is undone.

Decided in session 7:

- Balance is judged by `tests/balance.rs`: duels of each kind against each other at 600 a side in the open, each side sent at the nearest enemy, scored by the share of its worth each side has left. Every kind beats one kind and loses to another (a test asserts five pairs), and no kind's mean margin is past 0.2. A duel is a charge in the open, so it says nothing of cover, claims or forts.
- A wagon that fires on the move (the gun wagon), on an attack order, backs away from the squad it attacks when nearer than `squads::KITE` (0.7) of its range, straight away or aslant past rock, and fires as it goes. Slower squads cannot close on it; riflemen out-range it.
- The blue bias of M5 was the sample: over seeds 1 to 20 self-play is 10 to 10 before the retune and 8 to 12 after.

## Milestones

Each ends with `cargo test` and `cargo lint` passing and its check.

### M1, squads on the map — done

The map with rocks, fences, barrels, forts and claims, desert ground, the view moved by keys and by the pointer at an edge, the minimap; the title screen and the pause; pistoleros and riflemen of both sides; select by click, by box and with Shift, Ctrl and a digit for groups; right-click to move, round rocks, or to attack, Shift to queue; idle squads fire, men fall, cover cuts damage; shot sounds. Check: a test per rule, `cargo sim check` over a skirmish, and the screenshots.

### M2, held ground and forts — done

- A claim is taken by a squad standing on it, within its radius, with no enemy squad inside it, for a few seconds; it pays its holder every few seconds, the amounts in `[economy]`; the ring and flag show the holder and the progress. Events and sounds `claim_taken`.
- Money on the panel. Recruit buttons on the panel when the fort is selected or always (decide), each with its cost, greyed when short; a recruited squad walks out of the fort's gate. Sound `recruited`.
- A squad of its own side standing within reach of its fort gets a man back every few seconds for a part of the squad's cost.
- Forts have hit points, draw their damage, can be attacked by right-click; a destroyed fort ends the match: the win and the loss screens, each with a sound, and a click or `start` back to the title.
- Check: tests of capture, contested capture, income, recruit, reinforce and a fort's fall; a route from the title to the win against a red side that stands still, kept in `scripts/routes/` (declare a goal `won`).

### M3, dynamiters and TNT — done

- The dynamiter squad: its sprites, a throw at a spot with a fuse and an arc, a blast that hurts every man, wagon, fence, barrel and fort in its radius, falling off with distance, a crater for a while, bursts, and the `blast` sound. Fences and barrels break and stop giving cover.
- The panel's Throw button and its key-free targeting: click the button, then left-click the spot; right-click on an enemy by a selected dynamiter squad throws at it. Idle dynamiters throw at enemies in range on their own.
- Check: tests of the blast's damage, of cover broken, and of a throw ordered from the panel.

### M4, wagons — done

- The gunner wagon, fast, its riflemen firing while it moves; the Gatling wagon, slow and tough, its burst strong against infantry. One wagon a squad, with hit points of its own. Turned with `.rotate()` and `rotsprite`, wheels and dust. TNT strong against them, small arms weak.
- Recruit buttons and costs. Sounds `gatling` and the gunner's shots.
- Check: tests of firing on the move, of the Gatling against infantry, and of TNT against a wagon.

### M5, the computer opponent — done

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
- The map's places: blue's fort is cells 8-13 by 76-81 (middle 88,632), red's the twin (1512,328). Claims by the top-left of their 2×2: gold 99,59 (the middle), gold 28,58, water 58,28, depot 80,102, and red's twins. A ridge, cols 92-93 from row 16 to 50, has passes at rows 27-28 and 44-45; its twin is cols 106-107. `scripts/make_map.py` lists every rock.
- The starts: `match` (three squads a side outside each gate), `skirmish` (two a side at 568,728, the riflemen in range), `cover` (riflemen behind the fence at cells 44-49 of row 64 against riflemen in the open), `path` (a squad west of the ridge), `crowd` (six blue squads at 880,640).
- Measured: a step of a match with six squads costs under 0.2 ms; under `sim check` about 3.7 ms, most of it the 24 KB map serialized each step. A whole match of 36,000 steps under the checks is two minutes, so the M5 self-play test runs without them, as the guide says.

Open: known thin, none of it wrong by a test.

- A squad fired on from beyond its own range does not answer or close in; only an attack order makes it walk to a target. M5 may want a "return fire" rule for both sides.
- Squads ordered at different times to one spot stand on each other; only one order spreads its squads.
- Men do not look for the cover beside them: a squad's formation is fixed about its middle, so the player places it.
- The selection marks under the men are faint; the bar over a selected squad is what reads.
- The owner has not played it yet.

## M2 as built

Session 2, 2026-11-28. `cargo test` (42 tests) and `cargo lint` pass; `cargo sim check --set start=match --frames 1800`, `cargo sim check --from scripts/routes/route_won.json` and `cargo sim fuzz --set start=match --runs 40` pass.

Where things are:

- `economy.rs` holds the money (`World.economy`, `money[team.index()]`), the claims' taking (on each `Claim`: `owner`, `taker`, `progress`), the pay, `recruit(world, team, kind, events)` and men back (`Squad.mend` counts toward `forts.mend_every`). M5's red calls `economy::recruit` with `Team::Red`; its sound plays only for blue.
- `[economy]` and `[forts]` in `tuning.toml` are the numbers. A fort's hit points are `Fort.hp`, its walls `Fort::rect`, its gate `Fort::gate`; `terrain::fort_frame` picks its look, frames 0 to 3 of `fort_blue`, poses of broken parts in `assets/forts.sprites` (run `scripts/team_colors.py` after editing it). Fires and smoke are drawn from the tick, with no state.
- The panel: money at x 268, the recruit buttons at 338 and 380 (`hud::buttons(world)`, `hud::button(world, action)` for tests), Stop at the right. `control::step` returns the button pressed, and `World::act` does it, since recruiting needs the whole world.
- Events: `claim_taken` (sound `claim`), `paid` every pay for both sides, `recruited` (`recruit`, blue's only), `reinforced`, `fort_destroyed` (`win` or `loss`). Screens `won` and `lost`, with `screen_since`.
- Goals: `claim_taken` (blue holds a claim), `recruited` (blue has more than three squads), `won`. `scripts/routes/route_won.json` is hand-scripted, not searched: from the title, recruit two pistoleros, box-select all five, right-click the minimap south-east of red's fort, Shift-right-click it east of the fort, centre the view on it and Shift-right-click the fort; red's fort falls at frame 5885 with no man lost. It replays in under a second under the checks.
- The starts `claim` (blue pistoleros by blue's water tower) and `siege` (blue riflemen and pistoleros by the east wall of red's fort, red's three squads 30 further out from its gate than in `match`).

Open: known thin, none of it wrong by a test.

- Squads still stack when ordered to one spot at different times; the route's five squads crowd the east wall of red's fort, against the map's edge.
- Red does nothing with its money until M5.
- A siege order whose wall point cannot be reached would make a path again every step.
- `paid` is two events every five seconds; a run's event list is mostly shots and pays.
- The fires and the hit-point bar are plain rects; the damaged frames are the M6 art pass's to improve.
- (Fixed in session 3: `AGENTS.md` and this file are UTF-8 now.)
- The owner has not played M1 or M2 yet.

## M3 as built

Session 3, 2026-11-28. `cargo test` (53 tests) and `cargo lint` pass; `cargo sim check --set start=dynamite --frames 1200`, `cargo sim check --set start=match --frames 1800`, `cargo sim check --from scripts/routes/route_won.json`, and `cargo sim fuzz` of 60 runs over `dynamite` and 40 over `match` pass.

Where things are:

- `tnt.rs` holds `Tnt` (in `World.combat.tnt`: `sticks`, `craters`, `bursts`), `TntTuning` and its `falloff`, `throw` (a `Stick` with its flight, fuse and arc), `step` (the sticks that blow) and `blast`, which takes hit points off men, cover and forts and leaves the fallen to `combat`. Wagons (M4) go into `blast` beside the men, with a `tnt.wagon` share.
- `combat::step` picks targets (`choose_target` now takes a `safe` radius), fires guns, calls `throw` for dynamiters, applies the shots, runs `tnt::step`, then takes the fallen away. `Fort::hurt` is the one way a fort loses hit points.
- `[squads.dynamiter]` and `[tnt]` in `tuning.toml`. As tuned: a stick does 3 at the middle, a volley of four nearly kills a squad that stands still, a barrel breaks to one stick at its middle, a fence cell to two, and a squad of dynamiters breaks a fort about five times as fast as one of riflemen (`tests/tnt.rs` asserts three). Riflemen still beat dynamiters standing in the open in front of them.
- Events: `thrown` (no sound), `blast` (sound `blast`, at -17 dB the loudest), `cover_broken`. The sprites: `dynamiter_blue` in `units.sprites` (a grey bowler, a sash of red sticks; frame 4 the throw, a lit stick over his head), `tnt` and `crater` in `tnt.sprites`, `cursor_throw` in `ui.sprites`.
- The start `dynamite`: red riflemen behind the fence at row 64, blue dynamiters 62 north of them. The route `route_won.json` got the new tuning tables and its recruit clicks moved to the new button; it still wins at frame 5893.

Open: known thin, none of it wrong by a test.

- Dynamiters walk into rifle range to throw and die there: nothing makes them keep their distance, and they are not in the route or in red's hands yet. M5 and M6 judge whether they are worth their 150.
- A blast's flash is three plain circles and its fire, smoke and dirt are bursts; no light. The crater is drawn under the claims' rings and over the ground only.
- A stick in the air is not a target and nothing can dodge it but by walking; squads ordered to move get out, standing ones do not.
- Squads still stack when ordered to one spot at different times.
- `squads.rs` was 467 lines, past the guide's 400: split in M4 into `kinds.rs`, `squads.rs` and `wagons.rs`.
- The owner has not played M1, M2 or M3 yet.

## M4 as built

Session 4, 2026-11-28. `cargo test` (62 tests) and `cargo lint` pass; `cargo sim check --set start=wagons --frames 1200`, `cargo sim check --set start=match --frames 1800`, `cargo sim check --from scripts/routes/route_won.json`, and `cargo sim fuzz` of 60 runs over `wagons` and 40 over `match` pass.

Where things are:

- `squads.rs` is split: `kinds.rs` holds `Team`, `Kind` and the tuning (`squads` re-exports them), `wagons.rs` the turning, the dust (`World.wagons.dust`, timed by `World.clock`) and the drawing. `squads.rs` is 386 lines.
- `[squads.gunner]` and `[squads.gatling]`, `squads.wagon_turn` and `tnt.wagon` in `tuning.toml`. As tuned: the gun wagon is fast (52), 60 hit points, three shots 10 steps apart a fire, on the move; the Gatling slow (16), 90 hit points, a burst of 12 shots 3 steps apart and a reload of 40. Small arms do a quarter (gun wagon) or a fifth (Gatling) of their damage; a blast does four times a man's. A Gatling finishes a rifle squad 90 off sooner than two rifle squads of about its cost and keeps more than 80% of its hit points; dynamiters wreck a Gatling more than three times as fast as riflemen (`tests/wagons.rs` asserts each).
- Events: `shot` with kind `gunner` (sound `gunner`) or `gatling` (sound `gatling`, short, one a shot, so a burst rattles). A fallen wagon leaves a wreck (frame 5) in `combat.fallen`, turned as it was.
- The sprites: `gunner_blue` and `gatling_blue` in `wagons.sprites` (frames 0 still, 1 to 3 rolling, 4 firing, 5 the wreck), `icon_gunner` and `icon_gatling` in `ui.sprites`.
- The start `wagons`: a blue gun wagon and Gatling west of two red rifle squads and a pistolero squad in the open of the skirmish. The route got the new tuning fields and its recruit clicks moved to x 277; it still wins at frame 5893, as infantry with `shots = 1` and `small_arms = 1` fire exactly as before.

Open: known thin, none of it wrong by a test.

- Wagons do not block one another or men, and stack as squads do; a wagon finds its way as a point, so it can scrape past a rock's corner with its bed over it.
- A wagon's turn is for show: it rolls the path at once and fires whichever way it faces. The shading is baked for heading 0, so a turned wagon is lit from the wrong side.
- No repair, and no smoke or fire on a wreck. The gun wagon's three riflemen are one hit-point pool.
- The wagons are in no route and red does not recruit yet; M5 and M6 judge whether 200 and 260 are right. The Gatling is very strong against men by design: TNT is the answer.
- The owner has not played M1 to M4 yet.

## M5 as built

Session 5, 2026-11-28. `cargo test` (70 tests, and one ignored, `step_cost`) and `cargo lint` pass; `cargo sim check --set start=match --frames 3600`, the same with `--set ai.blue=true`, and `cargo sim fuzz` of 40 runs over `match` and 20 of self-play, 3000 frames each, pass. The route still wins at frame 5893.

Where things are:

- `ai.rs`: `AiTuning` (`[ai]`), `Ai` in `World.ai` with a `Side` a team (`on`, `next` in the plan, `duties`), `step` (each side on its turn), `think`, `prune` (duties of the fallen, after combat), `worth` and `army`. `lib.rs` runs it after the panel's button and before the squads, and checks that duties name live squads of their side, one each, and none while a side is off.
- As tuned: plan pistolero, rifleman, pistolero, dynamiter, rifleman, gunner, rifleman, Gatling, dynamiter; thinks every 30 steps; attacks at 1.4 times the enemy's army and 700; retreats below 0.5.
- Against a blue that stands still (seed 1), red takes 4 claims by frame 1803, loses its first attack, and burns blue's fort at frame 7522, about 2 minutes. `tests/ai.rs` asserts it within 20000 frames and 3 claims.
- Self-play (`ai.blue = true`), seeds 1 to 5: the fort falls at frames 14048, 10550, 13224, 15365 and 13646, 3 to 4½ minutes; blue won four of the five. `tests/ai.rs` asserts a winner within 30000 frames for seeds 1 and 2.
- The cost of a step, measured by `cargo test --test ai step_cost -- --ignored --nocapture` over three self-play matches of up to 80 men and wagons: 0.02 ms on the mean, 4 to 9 ms at worst, a step where a thought gives several squads new paths (a distance field over the map each).

Open: known thin, none of it wrong by a test.

- Blue won four of five self-play matches though the map is point-symmetric: blue thinks 15 steps after red, and the squads step in the order they were raised. Look at it in M6 with more seeds.
- The computer's dynamiters siege and attack among its own men and blast them; its attackers trickle in as they are recruited once an attack is on, and it never pulls a squad back to mend by the fort. It does not use the Throw button's spot, nor hold a reserve at home.
- A thought that gives many orders is the slowest step, up to 9 ms; spreading the orders over steps would cut it.
- The owner has not played M1 to M5 yet.

## M6 as built

Sessions 6 and 7, 2026-11-28. `cargo test` (74 tests, and three ignored: `step_cost`, `duel_table`, `self_play_table`) and `cargo lint` pass; `cargo sim check --set start=match --frames 1800`, the same with `--set ai.blue=true --frames 3600`, `--set start=wagons --frames 900` and `--from scripts/routes/route_won.json`, and `cargo sim fuzz` of 20 runs over `match` and 30 over `wagons` pass. The route still wins at frame 5893. Nobody has heard the sounds: `cargo sim sound` gives their numbers and pictures, and the owner should listen in `cargo play`.

Session 6, the art and sound pass:

- The scripts: `make_sounds.py`, `make_ground.py`, `make_buildings.py`, `make_wagons.py`, as AGENTS.md lists. `ClaimKind::flag` places each claim's flag on its building, by the numbers `make_buildings.py` prints. A wagon's body box (clicks, its selection, its bar) is 36x22 to cover the horses.
- The `look` line of a match's first frame went from 41% one color to 18%.

Session 7, balance, the title and shadows:

- `tests/balance.rs`: `cargo test --release --test balance -- --ignored --nocapture` prints the duel table and 20 seeds of self-play; `BALANCE_SET="squads.gatling.damage=2.5 tnt.wagon=4"` tries numbers, as `--set` takes them, without editing `tuning.toml`. Each takes a few seconds in release.
- Before, the Gatling beat every kind but dynamiters by margins of 0.8, and the gun wagon beat none (mean margins 0.60 and -0.71). Retuned: riflemen 3.25 damage on a reload of 80; the gun wagon 3.5 damage and 75 hit points, and its back-off; the Gatling 2 damage, 10 shots, range 90, 80 hit points, small arms 0.3; `tnt.wagon` 3. The table now, blue's kind a row, red's a column, and the mean:

  ```
              Pistoleros   Riflemen Dynamiters  Gun wagon    Gatling
   Pistoleros      -0.05       0.23       0.37      -0.49      -0.42   -0.08
     Riflemen      -0.28      -0.13       0.24       0.08      -0.41   -0.11
   Dynamiters      -0.32      -0.26      -0.01      -0.35       0.55   -0.09
    Gun wagon       0.48       0.16       0.28       0.02      -0.49    0.09
      Gatling       0.41       0.40      -0.56       0.50       0.03    0.19
  ```

  Pistoleros beat riflemen and dynamiters close up, riflemen dynamiters, dynamiters the Gatling, the gun wagon pistoleros and dynamiters by keeping off, the Gatling infantry and the gun wagon. The diagonal is not 0 to about 0.13: the ground of the duel is not the same both sides.
- Self-play over seeds 1 to 20: blue 8, red 12, the median match 17169 frames, 4¾ minutes (12872 before). The step costs 0.02 to 0.035 ms on the mean, 4 to 7 ms at worst.
- The title lists every control in two columns (`hud::CONTROLS`), the rule of the claims, and a blinking prompt on the panel.
- Each man and wagon casts a shadow, multiplied, to the bottom right, under every figure. Drawing the figures moved from `squads.rs` to `figures.rs`, which kept `squads.rs` under 400 lines.

Open:

- The owner has not played or heard any of it. What the owner finds is the rest of M6.
- The fort's footprint is still 6x6 cells; the owner said buildings may take more room. Making the solid cells bigger moves the gate and the recruits' spot and needs the route searched again.
- Units walk over the claim buildings and the trees, which are not solid. The far horse is mostly hidden by the near one. The ruin of the fort is thin.
- The `look` line still puts a squad of blue dynamiters on the trail at contrast 1.0: grey hats and brown on brown ground.
- The computer's dynamiters still blast its own men, its attackers trickle in, it never pulls back to mend, and its plan was not retuned with the kinds. Nothing kites but the gun wagon, and only on an attack order; an idle one stands.
- A squad fired on from beyond its range still does not answer (M1's open list), so a Gatling, now out-ranged by riflemen, stands under their fire unless ordered.
