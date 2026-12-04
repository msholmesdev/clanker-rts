# Plan

## Status

Written by session 10, 2026-11-29. Read this first, then the milestone in hand.

- **Four seats** (2026-12-04, at the owner's word: "multiplayer is auto starting when 1 person joins. can we wait till someone hits start so we can have 2v2"): `Game::PLAYERS` is 4 (`SEATS`), seat 2 green and 3 yellow (`Team::of_seat`), so a hosted match waits on the engine's front until four are in or the host chooses `Start with N players` (A134), and the seats past them are away, played by their side's computer. Each side's computer gives way to its seat's first input (`give_way`), as red's always did, and each seat's camera starts at its fort. A seat whose side has no fort in the mode (green and yellow in a duel, yellow in Three Forks) watches (`World::seated`): no buttons, no money or hints on its panel, a banner, an end of its own (`draw_watched_end`), and on the title a line that says so; any seat may still choose a mode there. The title's line under the prompt names a seat's allies and foes (`hud::riders_line`). `match-check` chooses `Start with 2 players`, and passes `PLAYERS` to the engine's newer `DirectLobby::open`. Tests: `tests/seats.rs`, the four seats in 2v2, a watcher, four tracks under the engine's checks. Not played by people yet, nor `match-check` run; `cargo play --connect` (lockstep, to try a match) may wait for all four seats.

- **Matches in the hub** (2026-12-03, from the engine's A140, done from the engine's session at the owner's word "You do it here"): a rollback game's matches are in `clanker-hub`, which every game shares, so `Game::SERVER` is gone and there is no module to publish; `match-check` uses the hub's database. The engine is pinned at its A140. Released as v5; `clanker-rts` on Maincloud, where v4 and older met, is deleted.

- **Rollback** (session 22, 2026-12-02, at the owner's word: matches are for playing with friends, no ranked matchmaking): `Game::NETCODE` is `Netcode::Rollback` (the engine's A128) and `play` has the `direct` feature, so a match goes from player to player over iroh and SpacetimeDB only signs in, lists the matches and introduces the players. First measured too dear late in a match (rollback frames to 32 ms, from paths), so `Terrain::path` now walks an A* search in place of a field over the whole map, with the very same paths: the worst late rollback frame of two people is 5.4 ms. See "Rollback as built" at the end of "Multiplayer as built". The web page plays alone. Not pushed or tagged; nobody has played a match over iroh with this game.

- **Sounds by place** (session 21, 2026-12-01, from the engine's A113 part 2, at the owner's word "Yes, do the RTS"): `Event::Shot` and `Event::TowerShot` carry where they were fired from, as `Blast` did, and `sound_at` places those three; `ear` is the middle of a seat's view. A seat hears a fight quieter the farther it is from its view and to its side: a quarter quieter and half to the side at the view's edge, silent past `HEARING`, the engine's default of 720 pixels, a screen and a half. The news has no place and is heard wherever a seat looks: a claim taken, a building lost, men under fire, hammers, recruits, the till, the win and the loss. `tests/seats.rs` checks it. In self-play of seed 1 to frame 7200 the most sounds at once went from 21 to 10 and the mix's peak from 0.84 to 0.54; but self-play never moves blue's camera from its fort, so 439 of its 792 shots and blasts were out of hearing, which a player looking at the fight would hear. `HEARING` is the number to change if distant fights should stay faint rather than silent. The owner has not heard it. The engine is pinned at 072deda, which is pushed, and that pin brings A125's sign-in and A127's build names into the next tagged release: publish the module again with it (`cargo ship module`), since A125's module refuses a build from before it.

- **Field works** (session 20, 2026-12-01, at the owner's word, "a few things to do more than move units around"): the barricade, the buried charge, the lookout tower and the supply wagon, built by squads in the field, by the owner's plan `docs/field-works.md`. All four stages are built and committed; see "Field works as built" at the end for the decisions, the numbers and what is open.

- The computer's levels (session 19, 2026-12-01, at the owner's word, "a pass on the enemies, maybe add multiple difficulty levels to choose from"): the title chooses how well the computer plays red, the Greenhorn, the Gunhand or the Desperado, and the Gunhand already beats the computer of session 18 in nine matches of ten. See "The computer's levels as built" at the end. It was made on the branch `ai-levels` beside the maps of `maps` and both were merged into `main` the same day, at the owner's word; with more than two sides the level is every computer side's (red's, green's and yellow's, `World::set_level`), and the row of levels shows while the computer plays any side but blue's, "Bots are" with more than two. The owner has not played any level.
- Maps and modes (session 19, 2026-12-01, at the owner's word, "can we add some more maps? maybe a 1v1v1 and also like a 2v2 option. allow vs bots or people"), built on branch `maps`:
  - `Mode` (`src/modes.rs`, the tuning's `mode`, five buttons on the title): `duel` on Twin Mesas, the map there was; `three`, blue, red and green each alone on Three Forks; `teams`, blue and green against red and yellow, and `allies`, blue and red against green and yellow, on Four Corners; `free`, all four alone on Four Corners. `make_map.py` writes the two new maps into `world.map` beside the old, which is cell for cell as it was; its forts' spawns are `fort_1`, `fort_2` now, and a mode gives each place a side.
  - People and the computer: the engine's match waits until every seat is taken (A120), so `PLAYERS` stays 2: seat 0 blue, seat 1 red, in every mode, and green and yellow are always the computer's. So a match has one or two people, the rest bots: `allies` is two people against two bots, `teams` each person with a bot against the other, `three` and `free` two people and bots each alone. Three or four people need the engine to let a match start with seats empty or to choose its seats per match; that is the engine's to build, not this game's.
  - Several sides: `Terrain::alliances` and `foes` replace "the other side" everywhere a side picks a foe (targets, orders, the cursor, stances, blasts, claims: allies on a claim together take it for the first of them and do not flip each other's). A side whose fort falls while the match goes on is out (`World::rout`): its squads scatter, its training stops, its claims are no one's, its buildings ruins. The match ends when one alliance alone stands, or when no person has a fort (`World::decided`); `World.winner` is the alliance, and `Screen::Won` is blue's alliance winning. A person put out while the other plays on sees a banner and watches. The computer goes for the foe whose standing fort is nearest its own (`ai::target`), weighing its attack against that side's army, and meets any foe.
  - Art: green (the cactus ramp and the light sage) and yellow (the gold ramp) from `team_colors.py`; the flag's frames 3 and 4. `cargo sim assets` no longer fits one picture (see AGENTS.md).
  - Tests: `tests/modes.rs`. Self-play in each new mode to its end: `cargo test --release --test modes -- --ignored --nocapture`. Not balanced: Three Forks' west fort, blue's, is farther from the other two than they are from each other, behind the east ridge, and the computer of each goes for the other first. The owner has not played any of it. Merged into `main` with `ai-levels`: the levels' musters, clearing and countering go for the nearest foe (`ai::target`) and weigh any foe (`ai::foes`).

- The open items (session 16, 2026-11-30, at the owner's word, "fix all" of the long-standing problems and the small fixes):
  - Stacking: a move order goes to `control::free_spread`'s spots, those no other squad of the side stands on, holds as its post or walks to (`control::TAKEN`, 12), and recruits rally the same way; and squads of a side with no orders standing within `squads::APART` (12) of each other step apart at 12 pixels a second, their posts with them, still firing (`squads::make_room`).
  - Hold answers fire: a holding squad shot at from beyond its range by a squad within `squads.leash` plus its range of its post walks in until it can fire, stands, and walks back to its post once the attacker is gone. This changes M7's hold, which never moved. A squad of no range does not.
  - Recruits train: the button pays and queues (`Event::Enlisted`); each door (the gate, a hotel) trains its first, `economy.train_steps` (180) for each 100 of the kind's cost, and holds `economy::QUEUE` (5). A saloon trains in `buildings.saloon_train` (0.5) of the time. The button shows how many of its kind train and a bar for the first. A hotel lost hands its queue to the gate. The route waits 900 steps for its riflemen and wins at frame 12265.
  - Feedback: a building burnt plays `collapse` for both seats and pings red on its side's minimap (`combat::ping_losses`); an upgrade bought plays `till`, come `delivered`, for its side's seat; a shop shows a mark on its roof an upgrade, gold once come, an outline while it comes.
  - Men come back by a hotel of their side as by the fort, out of its door. The middle claim has a lot on each side's half where its west fence was, each side's its own (`buildings::lot_of` takes the side; `lots`). The barrels by the side claims, hidden behind the upgrades, and the middle claim's, behind red's new lot, stand east of the claims now; `tests/upgrades.rs` checks no cover is behind a claim's lot. The drag box has no see-through fill, and it and the selection marks are the palette's gold_light; the under-fire ping is gold.
  - Self-play, seeds 1 to 60: blue 42, red 18, the median match 11778 frames (session 13 had blue 139, red 101 over 240 seeds). With `economy.train_steps=1` it is blue 33, red 26, so the training is most of the new lean to blue; why is not found yet (both minds recruit on the same thought, and the doors train alike). The owner has not played any of it.

- Multiplayer (session 14, 2026-11-29, at the owner's word, "multiplayer was added to the clanker engine, can you implement it"): two players over the engine's lockstep (A97), seat 0 blue and seat 1 red, each with its own camera, selection, groups, panel, tooltips and sounds. Red's computer plays red until seat 1 gives any input, then gives it over for good. See "Multiplayer as built" at the end, which says how to play a match. Played by two windows on this machine through a local server, untouched by a person: no desync; the owner has not played a match.
  - A database of its own (session 17, 2026-11-30, from the engine's A119): `Game::SERVER` names Maincloud and the database `clanker-rts`. Published to Maincloud on 2026-11-30 at the owner's word (`cargo ship module`), and `main` pushed.
  - The cursor at the live mouse (session 18, 2026-12-01, from the engine's A122, pinned at d52941e): the owner played a match over Maincloud and found the cursor trailing the hand, since it was drawn from the pointer in the state, which in a match comes the input delay late. `Game::draw_cursor` now draws it (`hud::draw_cursor`) at the mouse as it is, after `draw_seat`; which cursor, attack or throw, is still read from the state. Orders, boxes and edge scrolling still wait on the delay, as lockstep must. `tests/seats.rs` checks each seat's frame draws no cursor and `draw_cursor` draws it at the live pixel. Not yet tried by the owner in a match.
  - Matches in the shipped game (session 17, from the engine's A120, pinned at 8cce094): the player and the web page open on the engine's match screen, `Play alone`, `Host a match`, `Join match N`, with `play`'s `net` feature on every target in `tools/Cargo.toml`. Tried with two desktop players on a local server (`CLANKER_SERVER=http://127.0.0.1:3000`): host and join work, both stop on the title (red's reads "You ride for red, against blue"), and one click in red's window started the match in both, each at its own fort. At faf383a the click that joined carried into the game and skipped the title; the engine's 8cce094 holds back a button down when the match screen goes until it is let go.

- **M9, claim upgrades**, is done (see "M9 as built" at the end): every milestone the owner has asked for is built. Next is what the owner finds when they play, and the open items of M9.
- Shop upgrades (session 12, 2026-11-29, at the owner's word, "upgrades to each shop we unlock"): see "Shop upgrades as built" at the end. Two a building by the fort, bought with the shop selected (a click on it), coming in 10 s, lost when the shop burns. The owner has not played them; the costs and numbers are first guesses.
- Tooltips (session 11, 2026-11-29, at the owner's word): the panel button under the pointer shows a box over the view above it, `src/tooltips.rs`: the building, upgrade, kind of squad or order, its cost (red when short), what it does with the tuning's numbers, and a status line, green when it can be had, gold while it goes up, red with why not (money short by how much, the buildings it needs, the seconds left to hold the claim, the upgrade already on the lot). Only in play, not while a box is dragged; no hover delay. The 8x8 font is the engine's only one, so a line is at most about 35 characters. `tests/tooltips.rs`.
- The middle claim's tailings (session 13, 2026-11-29): red's edge in self-play was the middle claim. It is its own twin, but only its mine, at its back, was solid, so red came at it round a building and blue over open ground. A heap of tailings in front of it (`terrain::TAILINGS`, `Claim::middle`, `tailings` in `claims.sprites`, from `make_buildings.py`) stands on the twins of the mine's cells (`make_map.py`), and `tests/economy.rs` checks the cells by it are point-symmetric. Self-play over seeds 1 to 60 went from blue 21, red 39 to blue 30, red 30, the median match 14156 frames. Making the other claims' cells twins as well gave no more (21 to 19 over 40 seeds), so they still stand at the back of each claim.
- Self-play's think order (session 13, 2026-11-29): with the shop upgrades and the tailings in, self-play leant to blue, 42 to 18 over seeds 1 to 60. Blue's mind thought half way between red's, so it recruited and set out first, and whichever side thought first won about two in three (red first: 26 to 34). Both minds now think on the same step, red first on one thought and blue on the next (`ai::step`); red's rally spots by its gate and its men's places in a squad are blue's twins (`Team::sign`, `control::spread`, `squads::slot`). Tests in `tests/ai.rs`. Self-play: seeds 1 to 240, blue 139, red 101 (59%, about 2.7 standard deviations from even); the matches are chaotic, so 60 seeds are not enough to judge, and flipping which mind goes first in the step changes the winner of 34 seeds in 60 but not the total. What is left is the map and the paths: the side claims' buildings are not twins, and `Terrain::path` breaks its ties one way, so a path and its twin can differ by a few pixels (blue's gate to its near gold 192, red's to its twin 199). A raider a few pixels ahead makes the other side pull its middle squad home to defend. With every claim's cells twins and each path found on the query or its twin, whichever is first, and mirrored back, self-play was blue 121, red 119 over 240 seeds; either alone did not do it (138 to 102 and 145 to 95). That needs the side claims' buildings mirrored, which changes the art, and the owner chose to leave them as they are (2026-11-29): the lean is to blue, the player, in a match against the computer. Do not mirror them or change the paths for it unless the owner asks.
- M6 to M8 are done (see their "as built"). The owner has not played or listened to M6, M7, M8 or M9 yet.
- M1 to M5 are done: see "M1 as built" to "M5 as built" below for what each left and how it is checked.
- Known wrong or thin: see "Open" at the end of each "as built".
- Shadows by ramp (2026-11-29, at the owner's word, from the engine's A100, which this game asked for): every shadow, the men's, the wagons', the forts', the buildings', the upgrades' and the claims', is drawn with `Blend::Darker`, which darkens what is under it one step of its ramp, so a man on grass casts darker grass and one on a trail a darker trail, not the sand's `o` everywhere. The buildings' shadows are one sprite for both teams in `shadows.sprites`, from `make_buildings.py`; the `_shadow_red` copies are gone. The forts', buildings' and claims' shadows are drawn together after the cover, the men's together before the men, so shadows that overlap darken once. `tests/art.rs` checks it. The owner has not looked at it in the window.
- The art rework of 2026-11-29 (branch `art-ground`, made after M8 and merged into `main` after M9, the upgrades given shadows as the fort's buildings have) moved the ground to the engine's A98 `ground` lines and gave the fort, the claims and M8's buildings palette shadows: see "Decided in the art rework" below.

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

Decided in session 8, the owner leaving the art to the agent and asking for stances, "stay put" the default, and buildings:

- A stance rules a squad only when its orders are done; orders always win. Hold is the default. Fight chases whoever last shot or threw at it (`Squad.attacker`, kept `squads.alarm` steps), or else the nearest enemy within `stances::SIGHT` of its range, while that enemy is within `squads.leash` plus its range of the squad's post, then walks back to the post. Retreat walks to `stances::home`, out of its gate, when shot at, and holds there, where men come back.
- The panel's third order button, under Stop and Throw, turns the selected squads' stance Hold, Fight, Flee (Retreat) and back, and shows the first one's. The three buttons are 11 pixels tall, 12 apart. No key does it: the game reads only Shift, Ctrl and the digits.
- The alert is `Event::UnderFire` when a squad not alarmed is shot or thrown at, at most every `squads.alert_every` steps a side, with a ping on the minimap for `combat::PING_FOR` steps and, for blue, the `ricochet` sound.
- The computer: defenders and attackers fight, the rest hold, a squad worth less than `ai.flee_below` of its cost retreats; a squad of men short of them by its fort is given no claim until it is whole (`ai::mending`).
- Trees, saguaros and the claims' buildings are solid cells of the map (`building`, two rows of cells behind each claim's 2x2, as wide as its walls). The fort stays 6x6; M8's buildings make the base bigger.

Decided in session 9, the owner saying "start m8":

- Each fort has four lots of 3x3 cells, one a kind of building, fixed: blue's gunsmith and livery north of the fort, its powder house and saloon south, out of the way of the gate; red's are their twins. A lot is a solid cell of the map (`lot`) whatever stands on it, so nothing that builds or burns changes the map or a path.
- A building goes up over `buildings.build_steps`, from `start_hp` to `hp`, can be fired at and blown while it does, stands, and at no hit points burns to a ruin, which can be built again. Small arms do `forts.small_arms` of their damage to it and a blast `tnt.fort` times a man's, as to a fort.
- Unlocks: pistoleros from the fort, riflemen the gunsmith, dynamiters the powder house, the gun wagon the livery, the Gatling the livery and the gunsmith; a kind locked shows the building it lacks on its button (GUN, TNT, LIV, L+G). The saloon: recruits at `saloon_cost` of their cost, men back by the fort in `saloon_mend` of the steps. A powder house that burns blows as `powder_sticks` sticks of `powder_damage` about its lot.
- A left click on blue's fort or one of its lots, on no squad, selects the fort: the panel shows the four build buttons where the selection goes, each with its cost, how far up it is, or OK. Any other selection puts the fort away. A right click on an enemy building up orders `Order::Raze`.
- An idle squad fires at an enemy squad in range, else the enemy fort, else the nearest enemy building up. The computer's plan (`ai.plan`) holds buildings as well as kinds; a kind it lacks a building for has it build that first and wait. Its attackers burn the enemy buildings within `ai.engage` that no enemy squad stands by, then go on to the fort.
- The sound `hammer` is a building begun or up, for blue.

Decided in the art rework, 2026-11-29, after the owner judged the tiles poor (the grid on every edge, grit, too many colors off the palette), with the engine's A98 ground:

- Sand, trails, grass and the mesas are `ground` lines of `world.map` (`make_map.py`'s `SAND`, `TRAIL`, `GRASS`, `ROCK`), drawn pixel by pixel with edges that wander off the grid; no autotiles. Sand is `J O` in long streaks, trails darker `h J` ruts, grass `J O a` in short streaks, the mesas' top `R r Q` in noise with a rim, the `cliff` face of `ground.sprites` along their southern edge and a shadow of 5 to the bottom right. Rock's edge is `edge 3 12`, so a drawn mesa is never more than 3 pixels (4 at a corner) off its solid cells: `tests/art.rs`.
- Trees stand on a patch of grass of their own (`ground tree`, the grass's look); saguaros only on bare sand, so neither makes a hole in the grass.
- Scatter is placed at points (`spacing`, `clump`, `near rock`), not by cell, each sprite's `origin` at its foot; the flowers are on the grass only.
- Nothing is multiplied: the code's noise layers and half-cell rock shadows are gone, and the panel and the neutral claim ring are palette keys (`H`, `T`); the buildings' and men's shadows were `o` until the engine's `Blend::Darker` replaced them on 2026-11-29 (see the status). A building's shadow is its silhouette, drawn `terrain::SHADOW_AT` to the bottom right after any flip, so red's falls the same way as blue's; an empty lot casts none. A match's frame is all palette (`tests/art.rs`); the UI's accents (selection yellow, ping orange) and the effects of a fight are not.

Decided in session 10, the owner saying "Start M9":

- Each claim but the middle has a lot of 3x3 solid cells (`lot`, the spawn `upgrade`) beside its ring, level with it, on the side of its half's fort: blue's west of its claims, red's the twins, east. The game gives each lot to the claim nearest it, as a `Building` with `claim` set, kept in `Terrain.buildings` with the fort's. The middle claim has none: a lot on one side of it would be in that side's way. The lots' place was chosen by self-play: lots west of every claim, or blue's and red's in front of and behind theirs, gave red more of the 60 seeds.
- A claim's holder can build one upgrade on its lot once it has held the claim `buildings.hold_steps` (`Claim.held`, from the step it took it): `buildings::Kind::Mill`, `Stockade` or `Hotel`. It goes up, has hit points and burns as a fort's building does, with the same `build_steps` and `hp`, and burns at once when the claim is taken; a ruin can be built on again, any of the three. The kinds of the fort are `Kind::FORT`, the claim's `Kind::CLAIM`.
- The stamp mill: the claim pays `mill_pay` times its pay. The stockade: while it stands the claim is not taken, the other side's count standing still; and a shot at a man of its side in the ring from outside the ring is cut by `stockade_cover`, the best of that and the cover on the line; its stakes are drawn round the ring and are not solid. The hotel: with its claim selected, the recruit buttons recruit out of its door, on the side facing the claim, as at the gate; men do not come back there.
- A left click on a claim blue holds, on no squad, in its ring, on its building or its lot, selects the claim (`Control.claim`): the panel shows the three upgrade buttons where the selection goes, each with its cost, the seconds left to hold the claim, how far up it is, OK, or a dash while another stands, and what the claim brings in a minute. A claim lost is put away. The fort, a claim and squads are never selected together.
- The computer's plan holds the upgrades as steps (`mill`, `stockade`, `hotel`): a mill on the claim held long enough that pays most, nearest its fort; a stockade or a hotel on the one nearest the enemy's fort; with none ready, the step is skipped. Its recruits come out of its hotel nearest the enemy's fort, but with an enemy within `guard_fort` of its own.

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

### M7, stances and solid ground

- Each squad has a stance, what it does on its own when its orders are done: **hold** (the default: it fires at what is in range and never moves on its own), **fight** (shot at or neared, it goes for the enemy, up to a leash from the spot it held, then back to that spot; a gun wagon backs off as it fires) and **retreat** (shot at, it walks back to its fort, where it gets men back). Three panel buttons set it for the selected squads, and a selected squad shows its stance.
- A squad shot at tells the player: the `under_fire` event, a ping on the minimap where it is, and a sound, not more often than every few seconds a side.
- The computer sets stances by job: claim holders hold, defenders and attackers fight, a squad that has lost most of its worth retreats.
- The claim buildings and the trees are solid, so squads walk round them. The far horse shows beside the near one, the fort's ruin has rubble, beams and smoke, and blue dynamiters read against the trail. The fort stays 6x6: the buildings of M8 make the fort bigger.
- Check: a test a stance, of the leash and the return, of the alert and its pause, of the computer's stances, of paths round a claim building and a tree; the route still wins; the `look` line of the dynamiters on the trail.

### M8, buildings at the fort — done

- Each fort has a few lots beside it. Clicking your fort shows on the panel what can be built there, each with its cost; a building goes up over a few seconds, has hit points, is solid, and burns. Pistoleros come from the fort; the gunsmith unlocks riflemen, the powder house dynamiters (and blasts when it burns), the livery the gun wagon, the livery and the gunsmith together the Gatling; the saloon makes recruits cheaper or quicker and men come back quicker by the fort.
- The computer builds by its plan. The balance tests and self-play take in what each building is worth.
- Check: a test a building, of an unlock, of a building's fall; the route rewritten for the unlocks.

### M9, claim upgrades — done

- A claim its holder has held for a while can take one upgrade: the stamp mill (it pays more), the stockade (cover round the ring, and it must burn before the claim can be taken) or the hotel (the holder recruits there as at its gate). An upgrade burns when the claim is lost.
- The computer upgrades its claims; self-play and the balance tests measure it.
- Check: a test an upgrade, of the stockade holding off a capture, of recruiting at a hotel, of an upgrade lost with its claim.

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

- A squad fired on from beyond its own range does not answer or close in; only an attack order makes it walk to a target. M5 may want a "return fire" rule for both sides. (Fixed in session 16: a holding squad steps up to answer, see the status.)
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

- Squads still stack when ordered to one spot at different times; the route's five squads crowd the east wall of red's fort, against the map's edge. (Fixed in session 16: orders go to free spots and idle squads step apart.)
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
- Squads still stack when ordered to one spot at different times. (Fixed in session 16: see the status.)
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
- A squad fired on from beyond its range still does not answer (M1's open list), so a Gatling, now out-ranged by riflemen, stands under their fire unless ordered. (Fixed in session 16: holding, it steps up to answer.)

## M7 as built

Session 8, 2026-11-28. `cargo test` (86 tests, and the three ignored) and `cargo lint` pass; `cargo sim check` over `match` 1800 frames, `match` with `ai.blue` 3600, `wagons` 900 and the route, and `cargo sim fuzz` of 20 runs over `match` and 30 over `wagons` pass.

- `src/stances.rs`: `Stance`, `idle` (a squad's step with no orders), `home`, `SIGHT`, `HOME`. `Squad` keeps `stance`, `post`, `alarm`, `attacker` and `falling_back`. `combat::alarm` marks a squad shot at, hit or missed, and `tnt::step` returns the squads of the other side each blast reached and who threw. `tests/stances.rs` has a test a stance, the leash and the return, the gun wagon keeping off, a stick's alarm, the alert's pause, the ping and the sound, and the button; `tests/ai.rs` the computer's stances and its mending.
- The selected squad's line on the panel says "giving chase", "to its post", "keeping off", "falling back" or "on guard" as the stance has it. The title lists the STANCE button.
- `scripts/make_sounds.py` writes `ricochet.wav`, a far crack and the whine of a ball, -30 dB; the other sounds are byte for byte as they were.
- `scripts/make_map.py`: the `building` kind and the trees solid; the trails go round the buildings. Two tests moved their squads off a tree. The route had to run on: it wins at frame 6004 (5893 before), the paths round the trees being longer; its file now holds the new tuning fields.
- Art: the far horse a hand higher, its back, neck and head over the near one's; the ruin of the fort has mounds of logs at the corners with posts standing, beams across the yard, ash, burnt barrels, the barracks' roof fallen in, in the team's color, and smoke from five spots, three puffs each, slower and higher; blue dynamiters wear a dark felt hat and dark blue trousers, and on the trail their contrast went from 1.06 to 1.43 (riflemen 1.79).
- Self-play over seeds 1 to 20: blue 9, red 11, the median match 13424 frames (17169 in M6): the computer's squads fight back now. The step costs 0.03 to 0.05 ms on the mean, 5 to 6 ms at worst.

Open:

- The owner has not played or heard any of it, M6's or M7's.
- A fighting squad fires only at what is in its range, the nearest, not always its attacker. A retreating squad does not fire as it goes, and stays by the fort until given an order.
- The computer's dynamiters still blast its own men, and its plan was not retuned.
- The ruin's smoke was seen only behind the loss banner; the claims' buildings were not looked at with squads walking round them.

## M8 as built

Session 9, 2026-11-29. `cargo test` (96 tests, and the three ignored) and `cargo lint` pass; `cargo sim check` over `match` 1800 frames, `match` with `ai.blue` 3600, `wagons` 900, `base` 1200 and the route, and `cargo sim fuzz` of 20 runs over `match` and `base` and 30 over `wagons` pass.

- `src/buildings.rs`: `Kind` (gunsmith, powder house, livery, saloon), `Stage` (lot, rising, standing, ruin), `Building`, kept in `Terrain.buildings` and made from the map's spawns; `needs`, `unlocked`, `can_build`, `build`, `raise` (at once, for the starts and tests), `recruit_cost`, `mend_every`, `step` (going up, and burning, the powder house's sticks lit where it stood), `draw` (in `Terrain::draw`, the forts and buildings drawn from the back), `[buildings]` in the tuning. `Order::Raze` and `Target::Building` in `squads`; `combat` and `tnt` hurt buildings; `control` selects the fort (`Control.fort`, `base_at`, `building_at`) and draws its mark; `hud` the build buttons (`Action::Build`) and the locked recruit buttons; `ai::Step`, a recruit or a build.
- `tests/buildings.rs` has the lots, a building begun from the panel and up, each kind's unlock, a building shot to a ruin and built again, the raze order, the powder house blowing, the saloon, and the engine's checks through a build; `tests/ai.rs` the plan's builds, a build for a locked kind, and an attacker burning a building. The `base` start shows a building at each stage by blue's fort, and red's all standing.
- `scripts/make_map.py` writes the lots (`lot` cells, a spawn of each kind on its top-left); a saguaro and a tree by the fort moved. `scripts/make_buildings.py` draws the buildings into `forts.sprites`, 40x48, 32 wide over their lot: the gunsmith a shop with a rifle on its sign, the team's awning and a boardwalk; the powder house of stone under tin, a red board, TNT crates and the team's pennant; the livery a barn under the team's roof with its hay door and braced doors; the saloon two floors behind a gilt sign, the team's balcony, lit windows and swinging doors; each with its frame of timbers going up, its ruin (the powder house's a hole and flung stones, the livery's roof fallen in, the saloon's sign down) and its pegged lot. Their icons, a rifle, a keg, a horseshoe and a mug, are in `ui.sprites`. `scripts/make_sounds.py` writes `hammer.wav`, three knocks on a nail, -29 dB; the other sounds are byte for byte as they were.
- The route was rewritten for the unlocks: from the title it builds a gunsmith, sends the three squads to the near gold claim, recruits four squads of riflemen with the pay and goes round red's fort to its east side with all seven; it wins at frame 10704.
- Self-play over seeds 1 to 20: blue 10, red 10, the median match 14649 frames (13424 in M7); each side builds all four, and when its attackers burn the other's, it builds again, $675 to $1675 a match on buildings. The duels are as they were: a building is not in them. The step costs 0.02 to 0.03 ms on the mean, 4 to 6 ms at worst.

Open:

- The owner has not played or heard any of it, M6's, M7's or M8's; the costs and `build_steps` are first guesses, checked only by self-play.
- Red's buildings are blue's flipped, so their signs read backward; the signs carry no letters, only dots.
- A building lost has no sound but the powder house's blasts, and no alert or ping. (Fixed in session 16: `collapse`, heard by both seats, and a red ping on its side's minimap.)
- The computer always builds the four in its plan's order and never chooses; its attackers burn buildings only within `engage`, and it does not defend them but as it defends its fort.
- Recruiting is still at once, so the saloon makes recruits cheaper, not quicker. (Fixed in session 16: recruits train, and the saloon halves it.)

## M9 as built

Session 10, 2026-11-29. `cargo test` (104 tests, and the three ignored) and `cargo lint` pass; `cargo sim check` over `match` 1800 frames, `match` with `ai.blue` 3600, `upgrades` 1200, `base` 1200 and the route, and `cargo sim fuzz` of 20 runs over `match` and `upgrades` pass.

- `src/buildings.rs`: the claims' upgrades, `Kind::Mill`, `Stockade` and `Hotel` (`Kind::CLAIM`, `on_claim`), `Building.claim`, `lot_of`, `upgraded`, `hold_left`, `can_upgrade`, `upgrade`, `raise_upgrade`, `burn_upgrade`, `claim_pay`, `guarded`, `stockade_cut`, `hotel`, `hotel_door`; their numbers in `[buildings]`. `Claim.held` in `terrain`, which makes the claims' lots from the spawns. `economy`: the held count, a stockade's claim not taken, the upgrade burnt with its claim, the mill's pay in `income`, `recruit_at` a hotel, the stockade's stakes. `combat` cuts shots by `stockade_cut`. `control`: `Control.claim`, `claim_at`, `prune_claim`, `draw_claim_mark`. `hud`: `Action::Upgrade` and its buttons. `ai`: `upgrade_spot`, the upgrades of the plan, recruiting at a hotel. The `upgrades` start: blue's near gold claim with a mill, its water tower with a stockade, its depot with a hotel, red's near gold with a hotel half up.
- `tests/upgrades.rs` has the lots, an upgrade from the panel and the mill's pay, the stockade holding off a capture until it burns, its cut, recruiting at a hotel, an upgrade burnt with its claim and the claim put away, the computer's upgrades and its recruits at its hotel, and the engine's checks through an upgrade. The plan test of `tests/ai.rs` skips the upgrades early in a match. `tests/balance.rs` counts each side's upgrades, and `BALANCE_SEEDS=N` plays N seeds.
- `scripts/make_map.py` writes the claims' lots; `scripts/make_buildings.py` draws `mill_blue` (a board shed under the team's roof, its stamps under a lean-to, an iron stack and a cart of ore), `stockade_blue` (a blockhouse of logs, its upper floor jutting, loopholes, the team's roof and pennant) and `hotel_blue` (three floors of clapboard, shutters of the team's color, a sign board, a porch roof), each with the fort's buildings' frames going up, burnt and empty. `ui.sprites` has their icons, gold bars, stakes and a bed. The route needed its tuning's new numbers and a longer wait at the end; it wins at frame 10705.
- Self-play: seeds 1 to 20, blue 3, red 17, the median match 14575 frames (14649 in M8); seeds 1 to 60, blue 21, red 39. M8 over seeds 1 to 60 was blue 28, red 30. On M9's map with no upgrades (`buildings.hold_steps` out of reach) it is blue 26, red 32; with the upgrades, each of the three alone, a longer hold, a weaker mill, a dearer or weaker stockade, the order of the two minds' thoughts swapped, red still wins about two in three. The early game is nearly the same in every seed, so the seeds are not independent: red is a few hundred frames ahead to its first stockade in every one looked at, and the upgrades, which pay a side for holding its claims, make that lead last.

Open:

- The computer's red edge with upgrades in self-play, above: found and mended in session 13, the middle claim's tailings (see the status). The side claims' buildings are still not twins, which self-play does not feel.
- The owner has not played or heard any of M6 to M9; the costs, `hold_steps` and `mill_pay` are first guesses.
- A barrel by each claim's lot stands behind the upgrade's sprite, hidden, and still gives cover. (Fixed in session 16: the barrels moved east of each claim.)
- Men do not come back by a hotel, only by the fort. (Fixed in session 16: they do.)
- The middle claim cannot be upgraded. (Fixed in session 16: it has a lot on each side's half.)

## Shop upgrades as built

Session 12, 2026-11-29, at the owner's word. `cargo test` (123 tests, and the three ignored) and `cargo lint` pass; `cargo sim check` over `shops` 1200 frames and `match` with `ai.blue` 3600, and `cargo sim fuzz` of 20 runs over `shops` pass.

Decided:

- Each building by the fort sells two upgrades: the gunsmith repeaters (riflemen reload in 0.75 the time) and Colts (pistoleros' damage x1.3); the powder house big charges (dynamiters' sticks x1.35) and a long throw (dynamiters' range x1.25); the livery iron plate (wagons take 0.7 of small arms) and fresh horses (wagons x1.25 speed); the saloon a doctor (men back by the fort in half the saloon's time) and faro tables (the fort pays $15 more). The numbers are `[improvements]`; the code calls them improvements, the panel upgrades, to keep them apart from the claims' upgrades.
- A click on a shop standing by blue's fort, its lot or 16 pixels over it, selects the shop (`Control.shop`); the panel shows its two buttons where the build buttons go, and its name. A shop going up, a lot or a ruin still selects the fort. The fort's build button of a standing shop says so in its tooltip.
- One bought comes over `order_steps` (600, 10 s), both of a shop at once if bought; it is kept on its shop (`Building.bought`) and lost when the shop burns, so burning the enemy's shops undoes them. A shop built again sells them again.
- What they do to squads is `improvements::arms`, a side's `SquadsTuning`, made each step for both sides and passed to `squads::step` (speed, range for the leash) and used by `combat::step` (range, reload, damage, small arms). Men's hit points are untouched, so no invariant moves.
- The computer buys them by `ai.plan`: a step `Step::Improve` is skipped while its shop does not stand and once bought. The plan has all eight, each after the shop's kind.
- Events `bought` and `improved`, no sound yet. The goal `improved` is blue's repeaters come.
- Art: `icon_repeaters` (a lever rifle and rounds), `icon_colts`, `icon_big_charges` (a bundle of TNT), `icon_long_throw` (a stick at the end of a dotted arc), `icon_iron_plate`, `icon_fresh_horses` (a horse's head), `icon_doctor` (a bag with a cross), `icon_faro` (a card and gold) in `ui.sprites`, hand-written.
- `tests/improvements.rs`: the panel and a purchase, each upgrade's numbers and that red's are untouched, repeaters firing more, big charges and a long throw, fresh horses and iron plate, a shop burnt losing them, the computer's purchases and skips, the tooltip, and the engine's checks through a purchase. The route's tuning got the `improvements` table; it still wins.
- Self-play: seeds 1 to 20, blue 7, red 13, the median match 11507 frames (14575 in M9); seeds 1 to 60, blue 20, red 40 (21 to 39 in M9). `tests/balance.rs` counts the shop upgrades bought (`shop` blue/red): 1 to 8 a side a match.

Open:

- The owner has not played them; the costs and the multipliers are first guesses, and the duels of `tests/balance.rs` have no upgrades in them.
- No sound when one is bought or comes, and no mark on the shop's sprite that it has them. (Fixed in session 16: `till` and `delivered`, and a mark on the roof an upgrade.)
- The computer buys every upgrade in its plan's order and never chooses by what the enemy fields.

## Multiplayer as built

Session 14, 2026-11-29, at the owner's word, from the engine's A97 (lockstep through SpacetimeDB). `cargo test` (133 tests, and the three ignored) and `cargo lint` pass; `cargo sim check` over `match` 1800 frames and over a match of two tracks, and `cargo sim fuzz` of 40 runs over `match`, which presses buttons for both seats, pass.

To play a match, on one machine or two (the guide's "Multiplayer" has the rest):

1. `spacetime start --listen-addr 127.0.0.1:3000`, in a terminal of its own; for another machine, an address it can reach.
2. Once, and after the engine's module changes: `cargo ship module --server http://127.0.0.1:3000`, which publishes the engine's lockstep module as the database `clanker-rts` (`Game::SERVER`).
3. Blue: `cargo play --connect http://127.0.0.1:3000`, which prints the match's number. Red: `cargo play --connect http://127.0.0.1:3000 --join N --out out/live2`. Both must run the same build: the match carries the maker's seed and tuning.

On Maincloud, once the owner has run `cargo ship module` there (it wants `spacetime login`, and puts a public database `clanker-rts` on their account): `cargo play --connect`, with no address, and `cargo play --connect --join N`. Publish it again with the build the players get whenever the engine's module changes; `cargo ship module` refuses a module that would break clients already out unless given `--break-clients`.

Decided:

- `Game::PLAYERS` is 2 and `step_players` is the step; `step` is seat 0's input with seat 1 holding nothing, so every test, script and route of one player runs as it did. A script gives seat 1 a track after `|`: `cargo sim run --set start=match --input "wait:60 | @240,120:5 mouse_left@330,110:2" --seat 1 --shot end` draws it as red sees it.
- `World.controls`, a `Control` a seat by `Team::index`, holds what was the player's alone: the camera, the pointer, the selection, the groups, the box, the marker, the throw aimed, the fort, claim or shop selected, and now the previous input (`Control.prev`, which was `World.prev_input`), the side (`Control.team`) and whether the seat has given any input (`Control.played`). `control.rs`, `hud.rs` and `tooltips.rs` take the seat, and say blue for seat 0 and red for seat 1. `draw_seat` draws the world through the seat's camera with its marks and its panel; `draw` is seat 0's.
- In play, each seat's hand moves its camera, selects and orders, seat 0 then seat 1, and then each seat's panel button is done, seat 0 then seat 1, each panel's buttons as they stood before either moved. Either seat starts the title, pauses, resumes and leaves the end.
- Red's computer gives way: the first step seat 1's input is anything but `Input::NONE` (a button, a key, the pointer over its window), `ai.sides[red].on` goes off and its duties are dropped, for good; it carries across a new match from the end. An invariant holds it. Blue's computer, in self-play, is untouched by seat 0: it plays beside the player as it always has. The title says who rides for red: a second player, the computer, or no one; red's seat reads "You ride for red, against blue".
- Red's camera starts at the twin of blue's view, at its own fort in a match. The end says each seat's own win or loss: "THE BLUE FORT BURNS" for red.
- Red's panel shows red recruits: `Kind::icon` takes the team; the wagons' panel icons are `icon_gunner_blue` and `icon_gatling_blue` in `ui.sprites`, and `scripts/team_colors.py` writes their red twins in `ui_red.sprites`.
- The engine's trig (rule 9): every `sin`, `cos`, `sin_cos` and `atan2` of the game is `engine::trig`'s or `Vec2::angle`/`from_angle`, and `clippy.toml` has the engine's `disallowed-methods`, so `cargo lint` refuses the platform's. It changed a throw's scatter and a wagon's heading in the last bits; the route still wins and the tests hold.
- Each seat hears its own sounds (session 15, 2026-11-30, from the engine's A106, `Game::sound_seat`): both hear the guns, the blasts and a claim taken; a side's men under fire, its hammers and its recruits only its seat; a fort's fall is the loss for its side's seat and the win for the other's. `sound` is seat 0's, as before. The window of a match plays its own seat's, and `sim run --seat 1 --events all` writes red's. The engine is pinned at b96b68b, past A106; CI finds it once the engine's commit is pushed.
- `tools/Cargo.toml` turns on `play`'s `net` feature, off in the browser build, where the SDK would need its `browser` feature; the engine is pinned at c616277, past A97.
- `tests/seats.rs`: red's computer until seat 1's input and none after; a match with seat 1 empty the same as one of one player; each seat selecting and ordering only its side's squads, both on one step; seat 1 recruiting for red from its panel; each seat's camera, money and end; either seat pausing; and the engine's determinism and restore checks over a match of two tracks.
- Played on this machine on 2026-11-29: a local server, `clanker-lockstep` published, two `play` windows in match 4, seats 0 and 1, about 45 s on the title with no input and no desync; seat 1's session file replays under `sim run --from` with its hashes matching. Again on 2026-11-30 in the game's own database: `cargo ship module --server http://127.0.0.1:3000` made `clanker-rts`, and two windows joined match 1 as seats 0 and 1.
- A database of its own (engine's A119, session 17): `const SERVER` in `impl Game` is Maincloud and `clanker-rts`, so the game's module is published, changed and emptied apart from every other game's. `tests/rts.rs` checks the name is one SpacetimeDB takes. The engine is pinned at 015556d.

Open:

- No person has played a match of two: the two windows above stood on the title. The owner should play one, on one machine first.
- There is no fog: each side sees all of the other's, as against the computer.
- A seat that drops stalls the match (the engine's A97 leaves it so); the game has no way to hand a dropped side back to its computer, and no chat or ready check on the title: either seat's click starts the match.
- The shipped game (engine's A120): the player and the web page have the engine's match screen, and the game writes no code for it. To try the desktop build before Maincloud has the module, set `CLANKER_SERVER=http://127.0.0.1:3000` and run `cargo run -p tools --bin player` twice; the web page always uses `Game::SERVER`. A match hosted there has an input delay of 8 frames (133 ms), where `cargo play --connect` has 4; nobody has measured Maincloud. A player who leaves a begun match stalls it for the other, anyone with the game can join a listed match, and two builds that differ are told so by a hash: testers need the same release.
- A press and release inside one display frame is not seen, on the match screen or in the game: the window samples what is down once a frame. An automated check holds a button at least a frame (0.2 s works).
- `clanker-rts` is on Maincloud (published 2026-11-30 at the owner's word, dashboard https://spacetimedb.com/clanker-rts), and `main` is pushed. Nobody has played a match through Maincloud yet, nor the web page. A release (`git tag vN`, `git push origin vN`) needs the engine's pinned commit pushed to its repository first: on 2026-11-30 the engine was 9 commits ahead of its origin, 8cce094 among them.
- A frame where a box was dragged and squads move has one color off the palette (`look` of `sim run`), on either seat; the commit before this change has it too. (Fixed in session 16: the box and the selection marks are the palette's gold_light, the box with no fill.)

### Rollback as built

Session 22, 2026-12-02, from the engine's A128. The owner decided on 2026-12-02 that matches are only for playing with friends. `Game::NETCODE = Netcode::Rollback`, `play = { features = ["direct"] }` in `tools/Cargo.toml`, `net` a dev-dependency, the engine pinned at 3768640 (A135), then 443605b (A134, A137, A138, A139 and A114: a seat away, a pause, a rejoin, the Esc menu, release notes, F7 to F9 for the volume). A window steps each frame at once with its own input and a guess of the other's, and steps again, up to 12 frames, from a guess that proves wrong. The web page has no match screen and plays alone. `cargo play --connect` still plays a match in lockstep through the server, to try one.

- **Tests.** `tests/rollback.rs`: two clients over the engine's link in memory, 2 to 6 frames late and a tenth of the packets lost, the mouse moving every frame so every guess is wrong, end on the world `sim` gives; and a link that dies.
- **A link that dies, a pause, a rejoin** (the engine's A134, A137 and A138, pinned at 443605b in session 22). After 12 frames unheard the window stands (`Waiting for player 2` after a second); after `SILENT_POLLS`, five seconds, or at once for a link that closes, the seat is gone: those left agree on the frame, the seat holds `Input::AWAY` from it on, and the match pauses by itself, the engine's menu titled `Player 2 left the match`. `Resume` goes on without them: their squads stand on their stances, and red's computer does not come back (`give_way` is for good; an away seat is no person, so `Input::AWAY` never makes it give way). The player who left may choose `Rejoin match N` on their front while the match is still on: it pauses, the lowest seat still in sends the state at the still frame over iroh, and they play on from it. Esc pauses the match for both (`Paused by player N`), `Resume` or Esc again goes on, `Exit` leaves. The game is told nothing of a pause; no step is made while it stands. `tests/rollback.rs` checks red falling silent; `tests/seats.rs` that an away seat is no person.
- **Paths.** The first measure found late rollback frames of 19 to 32 ms with green and yellow thinking: `Terrain::path` built the engine's distance field over the whole map for every path, 0.8 ms, and a side's thought re-paths a score of squads on one step. `Terrain::way` now gives the same cells as that field's walk by an A* search from the goal with the Chebyshev distance as its guess, run until every cell on any shortest way is settled, which holds every cell the walk asks about. A path across the map is 0.3 to 0.4 ms of search and about as much again of smoothing its corners. `tests/squads.rs` checks it cell for cell against the field on every map; `cargo sim check` gives the same hashes as before (`match` 1800 frames fb43e4d13731329b; `teams` with every side the computer 9000 frames b9707251b0e14dfa), and self-play the same matches.
- **The cost.** `a_late_rollback_frame_costs_less_than_half_a_display_frame` (ignored; release, `cargo test --release --test rollback -- --ignored --nocapture`, 70 s) plays each mode by the Desperado to its end and every third frame times a rollback frame: the state of 8 frames back copied and 9 steps, each from a copy, as `RollbackLink` does; a slow one is timed five times and the fastest kept, since the machine was busy. "People" turns blue's and red's computers off in what is timed, as in a match of two people. It fails over 8 ms. Median / worst, ms, 2026-12-02:

  | | people | every side the computer | before the paths, people |
  |---|---|---|---|
  | Duel, seeds 1 and 2 | 0.16 / 0.95, 0.17 / 1.72 | 0.16 / 1.99, 0.17 / 1.85 | 0.16 / 6.6, 0.17 / 5.7 |
  | Three Forks, seed 4 | 0.19 / 2.06 | 0.19 / 2.64 | 0.19 / 7.6 |
  | Allies, seed 2 | 0.34 / 2.75 | 0.35 / 7.78 | 0.43 / 18.9 |
  | Free for all, seed 1 | 0.26 / 5.42 | 0.26 / 6.49 | 0.28 / 27.1 |
  | Teams, seed 3 | 0.31 / 4.97 | 0.33 / 7.93 | 0.37 / 31.9 |

  The hash of a settled state, once a second, is 0.1 to 0.2 ms, under 1 at worst. The worst frames are still a side's thought, every `think_every` steps, every side on the same step: 20 to 25 paths. The engine's guide asks a step under a millisecond, which a thought is not.

Open:

- **Played over iroh on this machine** (2026-12-02, `cargo run --release -p tools --example match-check`, on a local SpacetimeDB with `cargo ship module --server http://127.0.0.1:3000`): two shipped players through the front, signed in by the engine's test issuer. The host hosted match 6 and the guest joined; the two connected over iroh straight, no relay; the host started the title; both boxed their squads and ordered them while their mice moved every frame. 3600 frames in 65 s, both at hash 356db233f27fa80b; F3's numbers: about one frame stepped again a display frame, deepest 2, waited 0, drift 0. Esc on the host paused both at frame 3600 and the guest's Resume went on; the guest's window closed at 3662 and the host paused by itself at 3661 (`Player 2 left the match`); a new window of the guest's chose `Rejoin match 6`, came back at 3661 on the host's state, and the two played to frame 3961 at hash 833af9e3e1a81000. Each player's match log is in `out/match-check`. A run of 600 frames passed the same way. The match was light, three squads a side for a minute, and both players ran in one process on a busy machine: the heavy cost is `tests/rollback.rs`'s.
- **The web page** (2026-12-02, `cargo ship web` and `cargo ship serve`): it opens on the game's title, with no match screen, `Host` or `Join`; Enter starts a match alone that plays, and Esc opens the engine's menu, `Paused`, `Resume`, `Sound 100%`, with no `Save` and no `Exit`. A key must be held more than a display frame to be seen.
- Nobody has played a match over iroh on two machines, nor a person on this one. The owner should play one with a friend: `cargo ship`, then each runs the player.
- `clanker-rts` on Maincloud needs `cargo ship module` again with the build that plays by rollback (it shows the players each other's addresses), and a release; both are the owner's.
- A sound of a guessed frame that proves wrong has played. The win and the loss show from the frame the fort falls, which a wrong guess could show for a frame; it has not been seen.
- Cheaper still, if a thought must be under a millisecond: smoothing a path's corners checks the straight line to each cell in turn, and spreading the sides' thoughts over different steps would cut the worst, though session 13 found the order of thoughts changes who wins in self-play.

## The computer's levels as built

Session 19, 2026-12-01, at the owner's word. `cargo test` (159 tests, and the five ignored) and `cargo lint` pass; `cargo sim check` over `match` 1800 frames, `match` with the Desperado against the Greenhorn 3600 and the route, and `cargo sim fuzz` of 20 runs over `match` against the Desperado pass.

- Three levels, `ai::Level`: easy, the Greenhorn; normal, the Gunhand; hard, the Desperado. Each is a table of `[ai]`, `ai::LevelTuning`: its plan, `pace`, `cap`, `counter`, `outweigh`, `clear`, `attack_ratio`, `attack_at`, `retreat`, `muster`, `wave`. What every level shares stays in `[ai]`. `ai.level` is red's when a match is made and `ai.blue_level` blue's in self-play; a side keeps its own in `ai::Side.level`.
- The title has a row "Red is a" with a button a level, for seat 0 while the computer rides for red (`hud::level_buttons`). A click on one chooses it (`Event::LevelChosen`, the `till` sound) and does not ride; any other click, or Enter, rides. The next title after a match keeps the choice. Seat 1's title has no row, and none is shown once a second player has red.
- How a match between two computers is decided, from `match_log` of `tests/balance.rs`: by the squads lost over the claims in the first minute and a half. The side ahead then attacks and wins; `retreat`, `attack_ratio` and a later `attack_at` change almost nothing. So the levels differ in the opening and in how squads are sent to claims:
  - `clear`: an enemy squad by a claim of its half of the map that it does not hold is a threat, met with attack orders by squads that outweigh it, and no squad is walked alone into a claim an enemy stands by (a move order does not stop to fire). This alone beat the computer of session 18 182 to 18.
  - The opening: three pistoleros before the gunsmith beat the old plan 118 to 82, and riflemen first lost 43 to 157: pistoleros are fast, and the first on a claim holds it.
  - `outweigh` 1.3 with `clear` won 134 to 66 over 1.0; alone, without `clear`, it lost.
  - `counter`: on a step of its plan that recruits, the Desperado takes, of the kinds it has the buildings for, the one that does best against the enemy's squads by `ai::EDGE`, the duel table's margins, when that is `COUNTER_BY` better than the plan's. 113 to 87 alone, 157 to 43 with `outweigh`.
  - `muster` and `wave`: the Desperado's attack gathers by the claim it holds nearest the enemy's fort (`ai::muster_point`), within `muster` pixels or for `ai.muster_steps` at most, then sets out together; squads raised since follow together once worth `wave`. Self-play shows no gain or loss from it (96 to 104): the other computer does not punish squads that arrive one at a time, and a person does, which is why it is on. It answers M5's open "its attackers trickle in".
  - The Greenhorn does not clear, pays for a step of its plan no sooner than `pace` (600 steps) after the last, recruits no more while its army is worth `cap` (1200), and has a short plan with no shop upgrades. It is the computer of session 18 slowed.
- As tuned, each pair over seeds 1 to 100, each seed twice, a side each (`levels_table`): the Desperado against the Gunhand 195 to 5, the Gunhand against the Greenhorn 190 to 10, the Desperado against the Greenhorn 200 to 0. Every level still burns a blue that stands still.
- `tests/levels.rs` has the title's choice and its keeping, who may choose, the Greenhorn's pace and cap, clearing and outweighing, the counter, the muster, its waves and its end, a level beating the one below from either side, and the engine's checks over a match of two levels. `tests/balance.rs` got `levels_table` and `match_log`.

Tried and dropped: keeping its dynamiters from an enemy squad its own men are by changed no match of 200, so M5's "its dynamiters blast its own men" does not come from the orders it gives; attacking sooner (1.2 times, 500) lost 47 to 153.

Open:

- No level has been played by a person. Self-play ranks the levels against each other, not against a player: the Desperado plays by the rules, with no more money or sight than a player has, and may still be easy for one who defends and counter-attacks. If it is, the next steps are a share more pay for it, or squads that fall back to their own before a fight they would lose.
- The level cannot be changed in a match, and the panel does not show it.
- Blue's lean in self-play is less with sides that clear: the Gunhand against itself is 112 to 88 for blue over seeds 1 to 100, the Desperado 110 to 90 (the computer of session 18, 56 to 24 over 40).
- A match of two players has no computer, so no level.

## Field works as built

Session 20, 2026-12-01, by `docs/field-works.md`, in four commits: the framework and the barricade, the charge, the tower and the supply wagon, the computer. `cargo test` and `cargo lint` pass. Also passing (session 20, after the limit): `cargo test --release --test modes -- --ignored`, self-play in each mode, 12 matches all decided; `cargo sim check` 1800 frames over `works` and `match`, and 9000 over `match` with `ai.blue=true`, in which both sides build a tower and it fires. The owner has not played any of it.

Decided where the doc left it open:

- `Action::Site { work, x, y, queue }` is what the hand returns for the click that places a work; `act` pays for it (`works::place`). A placing click is used up even when the work does not fit.
- The orders column is four rows 9 high, 10 apart, from row 231: STOP, THROW, the stance, WORKS. It reads at `--scale 3`.
- The title's "Shift+right" line became WORKS; "Right click" says Shift queues.
- A charge blast's chain: `works::chain` reads this step's `Event::Blast`s after `combat::step`; a charge reached is lit with the same fuse.
- Tower fire is in `combat.rs` (`tower_fire`), not `works::fire`: it uses combat's `Shot`, tracers and alarm. `Event::TowerShot` plays the rifle; `TowerDry` pings the minimap. Its hit chance is `works.tower_hit_near`/`far`.
- `buildings::most_hp` and `draw` take the whole `Tuning` (the tower's hit points are `works.tower_hp`); `buildings::by_fort` is a lot by a fort, not a claim's nor a tower.
- The supply wagon's leg is in its order, `Order::Supply { building, home }`; `works::haul` loads and gives on multiples of the clock and turns it about. It stands within `works::HAUL_NEAR` (16) of the tower or fort.
- The computer: builders keep their job (`Job::Build`) and are not pulled to defend, or the site is left and paid back; two squads build its tower; a tower goes behind the held claim nearest the foe that has no foe within twice `guard_claim`; one supply wagon a tower; barricades while it has more than `works_above` (120). It plants no charges.
- `works.tower_steps` is 600, not the doc's 900: with 900, a Gunhand with works beat the Greenhorn 178 to 19, worse than with works off (190 to 10); with 600, 196 to 3.

`levels_table`, 100 seeds each twice: before, 195-5, 190-10, 200-0; after, Desperado-Gunhand 195-5, Gunhand-Greenhorn 196-3 (1 no winner), Desperado-Greenhorn 195-4 (1 no winner).

Open:

- Seed 1, Gunhand against Greenhorn, runs past 30000 frames: the Greenhorn sits on $4000 behind its `cap` while the Gunhand's attacks stall. `tests/levels.rs` now uses seed 2 for "beats from either side"; find why.
- Barricades are rare from the computer: its money seldom stays over `works_above`.
- The computer plants no charges, and does not avoid a foe's (it cannot see them).
- No person has played the works; the numbers are first guesses but `tower_steps`.
