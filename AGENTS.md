# RTS

Claim Jumpers, a real-time strategy game in the Old West, on Clanker Engine, a 2D engine in Rust made for AI agents: everything is code or plain data, and every frame can be run, read, drawn and checked headless. It is built over several sessions, by the milestones in `docs/plan.md`.

## Tools

- Clanker Engine, at `../clanker-engine`, used by path. Its guide, `../clanker-engine/docs/guide.md`, is how to make a game with it: read it first. The reference docs it links, and the source of its crates, are there too. Nothing else in that repository is about making a game.
- `cargo sim`, `cargo play` and `cargo ship`, the engine's tools for this game, in `tools/`.
- `Cargo.toml` pins the engine's commit in `[workspace.metadata.engine] rev`, and `.github/workflows/ship.yml` builds the game on GitHub for Windows, Linux and the browser from it.
- Rust 1.99.0, pinned by `rust-toolchain.toml`.
- No other crates in the game: a test fails if `[dependencies]` holds anything but `engine` and `serde`.

## The project

- The canvas is 480×270 (`Game::CANVAS_SIZE`): the view of the world is the top 230 rows, the panel the bottom 40. The world is 1600×960, the map's 200×120 cells of 8. Screenshots are ×1 unless `--scale` says otherwise; use `--scale 2` or `3` to see the pixels.
- The origin is top-left, +x is right, +y is down. Units are pixels and seconds.
- The game steps at a fixed 60 Hz. Frame 0 is the state after `new`, frame N the state after N steps.
- `tuning.toml` holds the tuning, a table a system: `start`, `[view]`, `[squads]` with a table a kind (a wagon's `men` is 1, the wagon), `[cover]`, `[economy]`, `[forts]`, `[buildings]`, `[improvements]` (the shops' upgrades), `[tnt]`, `[ai]` (the computer: whether it plays red, and blue for self-play, `cargo sim run --set start=match --set ai.blue=true`; its recruiting plan and thresholds). `start = "title"` is the game; any other name is a start of `src/scenarios.rs`, past the title: `cargo sim run --set start=skirmish`.
- The game reads the mouse (`Game::POINTER`) and Shift, Ctrl and the digits (`Game::KEYS`). Scripts write them as `mouse_left@120,40`, `shift+mouse_right@120,40` and `ctrl+3`; the pointer is in canvas pixels, and a world point is the seat's camera plus it. `start` is Enter in the window.
- Two players (`Game::PLAYERS`, the engine's lockstep, A97): seat 0 plays blue, seat 1 red, each with its own `Control` in `World.controls`. Red's computer plays red until seat 1 gives any input. A script gives seat 1 a track after `|`, `--input "wait:60 | @240,120:5 mouse_left@330,110:2"`, and `--seat 1` draws a shot as red sees it. `docs/plan.md`, "Multiplayer as built", says how to play a match over a local SpacetimeDB server.
- `assets/`: `palette.txt` (full: the engine allows 32 colors, so a new material reuses a key), the sprite files (`terrain.sprites`: the rail, the plants and stones the map scatters, fences and barrels; `tnt.sprites`: the stick and the crater; the panel's wagon, building and upgrade icons in `ui.sprites`, red's wagon icons in `ui_red.sprites`), `world.map`, and the sounds, `sounds/*.wav`, each named by its file. Scripts write most of them; edit the script, then run it from the repository:
  - `python scripts/make_map.py`: `world.map` (rock, sand, grass patches, the trails from each fort's gate to the claims, trees and saguaros, the claims' buildings' solid cells and the middle claim's tailings', their twins, the forts' lots and the claims'; the `ground` lines that draw sand, trail, grass and rock pixel by pixel, its `SAND`, `TRAIL`, `GRASS`, `ROCK`; the `scatter` lines, `SCATTER`) and `minimap.sprites`.
  - `python scripts/make_ground.py`: `ground.sprites`, `cliff`, the mesas' cliff face, which rock's `ground` line draws along its southern edge.
  - `python scripts/make_buildings.py`: `forts.sprites` (blue: the fort, the buildings on its lots and the claims' upgrades) and `claims.sprites` (the claims' buildings and the middle claim's tailings), and `shadows.sprites`, each building's shadow, its silhouette, one for both teams, which the game draws moved to the bottom right (`terrain::SHADOW_AT`) with the engine's `Blend::Darker`.
  - `python scripts/make_wagons.py`: `wagons.sprites` (blue), the wagons and horses side on.
  - `python scripts/team_colors.py`: `units_red.sprites`, `wagons_red.sprites` and `forts_red.sprites` from the blue files, and `ui_red.sprites` from the sprites of `ui.sprites` named `_blue`. Run it after either of the two before, or an edit of those icons.
  - `python scripts/make_sounds.py`: the WAV files, synthesized and scaled to the energy each is given.
- `docs/plan.md` holds the milestones and, at its top, the status: where the last session stopped, and the decisions already made.
- The modules of `src/`, one line each:
  - `lib.rs`: `World`, `Tuning`, `Event`, `Screen` and the `impl Game`; `World.controls`, a seat's each, and red's computer giving way to seat 1 (`give_way`); `step_players` runs each seat's control, the panel buttons pressed, the computer, squads, combat, buildings, the shops' upgrades coming, wagons, economy in that order, then the win or the loss; the screens' flow; `draw_seat`, the world through a seat's camera with its panel; the invariants (each seat's in `check_control`), each seat's sounds (`sound_seat`: a side's own news its seat's alone, the win and the loss by seat) and the goals.
  - `view.rs`: the screen's layout, the camera, the minimap's scale, `mirror` for red's twin of a point.
  - `terrain.rs`: the map, cover (fences, barrels), claims (`Claim::middle`, its own twin), forts and the forts' and claims' lots made from its spawns; a fort's walls, gate and hit points; `path`, `open`, `slide`, `cover`; drawing the map (its `ground` lines, faces and shadows, its tiles and scatter, all by `d.tiles`) every fort's, building's and claim's shadow (`SHADOW_AT`) in one run of `Blend::Darker`, then the forts, broken by their damage, and their buildings, from the back; fire and smoke.
  - `buildings.rs`: the buildings on the forts' lots (`Kind`: gunsmith, powder house, livery, saloon; `Stage`: lot, rising, standing, ruin), what each kind of squad needs (`needs`, `unlocked`), building one (`build`, `raise`), the saloon's cheaper recruits and quicker men, going up and burning, the powder house blowing; the claims' upgrades on their lots (mill, stockade, hotel: `upgrade`, `hold_left`, `claim_pay`, `guarded`, `stockade_cut`, `hotel`), burnt with their claim; drawing one.
  - `improvements.rs`: the shops' upgrades (`Improvement`), two a building by the fort: the gunsmith's repeaters and Colts, the powder house's big charges and long throw, the livery's iron plate and fresh horses, the saloon's doctor and faro tables; kept on their shop (`Building.bought`, lost when it burns); `buy`, `grant`, `step` (an upgrade coming over `order_steps`), `arms` (a side's `SquadsTuning` with its upgrades, which squads and combat use), `fort_pay`, `mend_share`.
  - `kinds.rs`: `Team` (`sign`, 1 for blue and -1 for red, for offsets that are twins; `index`, its seat, and `of_seat`), `Kind` (pistolero, rifleman, dynamiter, gunner, gatling) and what each is (sprite, icon, wagon or not, fires on the move, body box), `KindTuning`, `SquadsTuning`. `squads` re-exports them.
  - `squads.rs`: `Squad`, `Man`, `Order` (move, attack, siege, raze, throw), `Target` (squad, fort, building, spot); the formation, walking the orders or the stance, a gun wagon backing off (`KITE`), a squad's alarm. A wagon is a squad of one man, the wagon.
  - `stances.rs`: `Stance` (hold, fight, retreat), what a squad with no orders does (`idle`): the fight's leash and its post, the retreat to `home` by the fort.
  - `figures.rs`: drawing the men and wagons over their shadows, which darken the ground a step of its ramp, lowest last, the selection marks and the bars; a man's `frame`, `team_tag`.
  - `wagons.rs`: a wagon's turning (`turn`), the dust behind its wheels (`Wagons`, in `World.wagons`), drawing it side on, flipped to face left when it heads left (`faces_left`), its wreck, its selection and bar.
  - `combat.rs`: choosing a target, a squad, a fort, a building or a spot; shots in bursts of `shots`, damage after cover and a kind's `small_arms`, the gun wagon firing on the move, a standing wagon turning to its target, dynamiters' throws, a fort's fall, the fallen and wrecks, tracers; a squad shot at is alarmed, and its side told (`UnderFire`, a ping). Its state holds `tnt`'s.
  - `tnt.rs`: sticks on their arc and fuse, the blast on men, wagons, cover and forts by distance, craters, bursts; drawing them and a blast's reach.
  - `control.rs`: a seat's input (`Control`: its side, camera, previous input, whether it has played): selection, box, groups, the fort selected by a click on it or its lots, a shop of its side's standing by a click on it, a claim of its side's by a click on it, right-click orders (on a squad, the enemy fort or a building of its, or ground), aiming a throw, the minimap; returns the panel button pressed.
  - `economy.rs`: `Economy`, the money; claims taken and contested (not while a stockade stands), held, their upgrades burnt when taken, the pay (more with a mill), recruiting at the gate or a hotel (a kind locked without its buildings), men back by the fort; drawing the claims, the middle claim's tailings and a stockade's stakes.
  - `hud.rs`: a seat's panel, for its side, its buttons (`Action`: recruit, stop, throw, stance, build, upgrade, improve; the build buttons with the fort selected, the upgrade buttons with a claim, the shop's upgrades with a shop), the money, the minimap and its pings, the title with every control (`CONTROLS`) and who rides for red (`red_rider`), pause, each seat's win and loss screens, the pointer.
  - `tooltips.rs`: the tooltip of the panel button under a seat's pointer: what it builds or recruits and does, from the tuning, its cost, and why it cannot be had now (money short, a building missing, the claim not held long enough), in a box over the view above the button.
  - `ai.rs`: the computer opponent, a side's mind (`Ai`, `Side`, a `Duty` a squad: claim, defend, attack; `Step` of its plan): it recruits, builds, upgrades its claims and buys its shops' upgrades by `ai.plan`, recruiting at its hotel, defends its fort and held claims, attacks with a group when strong enough, burning buildings on its way, sends the rest to the claims, lets a squad short of men mend by its fort, sets stances by job; both sides every `think_every` steps, on the same step, each first in turn, by the orders a player gives.
  - `scenarios.rs`: the starts by name; `match` (and the title) turns the computer on as `[ai]` says, the others leave it off; `base` shows the buildings at each stage, `upgrades` a claim with each upgrade, `shops` every shop standing, blue's upgrades coming and red's all bought.
- `tests/`: a file a system, `control.rs`, `squads.rs`, `combat.rs`, `economy.rs`, `forts.rs`, `tnt.rs`, `wagons.rs`, `ai.rs`, `stances.rs`, `buildings.rs`, `upgrades.rs`, `improvements.rs` (the shops' upgrades), `tooltips.rs`, `seats.rs` (the two players: each seat's hand, panel, view, sounds and end, red's computer giving way, two tracks under the engine's checks), `art.rs` (a match's frame keeps to the palette; the drawn mesas agree with the solid rock; the shadows fall to the bottom right, in one run, and darken any ground one step), and `rts.rs` for the whole game (assets, starts, screens, the engine's checks). `routes.rs` replays `scripts/routes/`, where `route_won.json` goes from the title to the win. `balance.rs` holds the duels of each kind against each other and self-play over seeds, with what each side built and lost: `cargo test --release --test balance -- --ignored --nocapture` prints the tables, `BALANCE_SET="key=value ..."` tries numbers and `BALANCE_SEEDS=N` plays N seeds. `tests/common/mod.rs` has the helpers: a world at a start, clicks and drags at pixels, `run_until`. `dependencies.rs` checks the dependencies.

## Working rules

- Change only this folder. The engine is read-only.
- This game is built over several sessions. Read this file and the status in `docs/plan.md` before any code. Before the session ends, bring the status and the list of modules above up to date, and commit.
- Check the engine's API against its guide and source, not memory.
- Write tests with the code. A feature without a headless test is not finished.
- Keep tool output short by default, because it lands in an agent's context. Write full dumps to files.
- `cargo test` and `cargo lint` both pass when the work is done.

## Environment

- Windows 11. The default shell is PowerShell.
- The folder is a git repository on branch `main`.

## Commands

- `cargo test`: every test of the game, about 10 s.
- `cargo lint`: clippy on the game and its tools with warnings as errors. It enforces the bans that keep game code deterministic.
- `cargo sim run --set start=skirmish --input "mouse_left@150,90:2 @330,170:3 wait:200" --shot end --scale 2`: a start, a box drag and a screenshot. The panel shows what is selected.
- `cargo sim run --input "right:40 right+a:20"`: run a script headless. It prints the frames and the hash, and writes the state, the events and the replay in `out/sim`. `--get PATH` prints one field of the end state, `--events all` the events.
- `cargo sim run --input "right:40" --shot end`: the same with a ×2 PNG of the end frame in `out/sim`. `--sheet every:10` puts up to 16 frames on one sheet, and `--pick X,Y` names every draw command that wrote that pixel.
- `cargo play`: the window, to play. R resets, F12 bookmarks the frame on screen, Esc quits. It applies edits to `tuning.toml` and the asset files as they are saved. An agent that opens it gives it `--out out/test/NAME`. `--seat 1` plays red; `--connect http://127.0.0.1:3000` makes a match on a SpacetimeDB server and `--join N` joins it (the `net` feature, on in `tools/Cargo.toml`).
- `cargo ship`: the game for people without Rust, in `out/ship`: a zip for this machine and a zip of the web page for itch.io. `cargo ship serve` plays the web page on localhost, and `cargo ship pin` pins the engine's commit for CI. The guide's "Shipping" has the rest.
- `cargo sim check --set start=match --frames 1800`: the determinism, restore and per-step checks, about 3.7 ms a step for the serialized map.
- `cargo sim assets` draws every sprite and map on one sheet, `cargo sim sound NAME` writes a sound as a WAV and a picture, `cargo sim check` and `cargo sim fuzz` check runs, and `cargo sim search` finds input that reaches a goal. `cargo sim run --help` lists every flag, and the guide has the rest.
