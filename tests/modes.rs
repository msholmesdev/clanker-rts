//! The kinds of match (`src/modes.rs`): each mode's map and sides, allies
//! sharing claims, a side put out when its fort falls, the end of a match of
//! several sides, the computer going for the nearest foe, and the title's
//! buttons that choose a mode.

mod common;

use common::{at, step, steps};
use engine::prelude::*;
use rts::ai;
use rts::modes::Mode;
use rts::squads::{Kind, Team};
use rts::{Screen, Tuning, World};

/// A match of `mode` past the title, the computer off unless `ai` says.
fn world(mode: Mode, ai: bool) -> World {
    let mut tuning = Tuning { start: "match".into(), mode, ..Tuning::default() };
    tuning.ai.red = ai;
    tuning.ai.blue = false;
    World::new(1, tuning)
}

fn fell(world: &mut World, team: Team) {
    for fort in world.terrain.forts.iter_mut().filter(|fort| fort.team == team) {
        fort.hp = 0.0;
    }
}

#[test]
fn every_mode_has_its_sides_forts_and_ways_on_its_map() {
    for mode in Mode::ALL {
        let world = world(mode, true);
        let teams = world.terrain.teams();
        assert_eq!(teams, mode.teams(), "{mode:?}");
        assert_eq!(world.terrain.forts.len(), teams.len(), "{mode:?}: a fort a side");
        for &team in &teams {
            assert_eq!(world.squads_of(team).count(), 3, "{mode:?}: {team:?}'s first squads");
            assert_eq!(world.ai.side(team).on, team != Team::Blue, "{mode:?}: {team:?}'s computer");
            let lots = world.terrain.buildings.iter().filter(|b| b.claim.is_none() && b.team == team).count();
            assert_eq!(lots, 4, "{mode:?}: {team:?}'s lots by its fort");
            let fort = world.terrain.fort(team);
            assert!(world.terrain.open(fort.gate()), "{mode:?}: {team:?}'s gate is open");
            // Its gate faces the middle.
            assert!((fort.gate().x - fort.pos.x) * (800.0 - fort.pos.x) > 0.0, "{mode:?}: {team:?}'s gate");
            for claim in &world.terrain.claims {
                assert!(!world.terrain.path(fort.gate(), claim.pos).is_empty(), "{mode:?}: {team:?} to claim {}", claim.id);
            }
            for other in &world.terrain.forts {
                assert!(!world.terrain.path(fort.gate(), other.gate()).is_empty(), "{mode:?}: {team:?} to {:?}", other.team);
            }
        }
        for claim in &world.terrain.claims {
            assert_eq!(rts::buildings::lots(&world.terrain, claim.id).count().min(1), 1, "{mode:?}: claim {} has a lot", claim.id);
        }
        // The seats: blue and red, red's camera on its own fort.
        assert_eq!(world.controls[0].team, Team::Blue);
        assert_eq!(world.controls[1].team, Team::Red);
        let red = world.terrain.fort(Team::Red).pos;
        let view = Rect::new(world.controls[1].camera.x, world.controls[1].camera.y, 480.0, 230.0);
        assert!(view.contains(red), "{mode:?}: red's view {view:?} is not on its fort at {red:?}");
        world.check_invariants().unwrap();
    }
}

#[test]
fn the_alliances_are_the_modes() {
    let foes = |mode: Mode, a: Team, b: Team| world(mode, false).terrain.foes(a, b);
    assert!(foes(Mode::Duel, Team::Blue, Team::Red));
    assert!(foes(Mode::Three, Team::Red, Team::Green));
    assert!(!foes(Mode::Teams, Team::Blue, Team::Green));
    assert!(foes(Mode::Teams, Team::Blue, Team::Red));
    assert!(!foes(Mode::Allies, Team::Blue, Team::Red));
    assert!(foes(Mode::Allies, Team::Red, Team::Yellow));
    assert!(foes(Mode::Free, Team::Green, Team::Yellow));
}

#[test]
fn allies_take_a_claim_together_and_foes_contest_it() {
    let mut world = world(Mode::Teams, false);
    world.squads.clear();
    let claim = world.terrain.claims[0].clone();
    world.spawn(Team::Blue, Kind::Rifleman, claim.pos);
    world.spawn(Team::Green, Kind::Rifleman, claim.pos);
    let take = world.tuning.economy.take_steps;
    steps(&mut world, Input::NONE, take + 2);
    let owner = world.terrain.claims[0].owner;
    assert_eq!(owner, Some(Team::Blue), "blue and green, allies, take it, blue first");
    // Green alone on blue's claim keeps it blue's.
    world.squads.retain(|squad| squad.team != Team::Blue);
    steps(&mut world, Input::NONE, take + 2);
    assert_eq!(world.terrain.claims[0].owner, Some(Team::Blue));
    // Red with green: foes, nothing moves.
    world.spawn(Team::Red, Kind::Rifleman, claim.pos);
    let progress = world.terrain.claims[0].progress;
    steps(&mut world, Input::NONE, 10);
    assert_eq!(world.terrain.claims[0].progress, progress, "contested");
    assert_eq!(world.terrain.claims[0].owner, Some(Team::Blue));
}

#[test]
fn a_side_whose_fort_falls_is_out_and_the_match_goes_on() {
    let mut world = world(Mode::Free, true);
    let claim = world.terrain.claims[0].id;
    world.terrain.claims[0].owner = Some(Team::Green);
    fell(&mut world, Team::Green);
    step(&mut world, Input::NONE);
    assert_eq!(world.screen, Screen::Play, "three sides stand");
    assert_eq!(world.squads_of(Team::Green).count(), 0, "green's men scatter");
    assert!(world.terrain.claims.iter().all(|c| c.id != claim || c.owner.is_none()), "its claim is no one's");
    assert!(!world.ai.side(Team::Green).on);
    world.check_invariants().unwrap();

    fell(&mut world, Team::Red);
    step(&mut world, Input::NONE);
    assert_eq!(world.screen, Screen::Play);
    fell(&mut world, Team::Yellow);
    step(&mut world, Input::NONE);
    assert_eq!(world.screen, Screen::Won, "blue alone stands");
    assert_eq!(world.winner, Some(world.terrain.alliance(Team::Blue)));
    world.check_invariants().unwrap();
}

#[test]
fn blues_fort_falling_ends_a_match_of_one_person() {
    let mut world = world(Mode::Three, true);
    fell(&mut world, Team::Blue);
    step(&mut world, Input::NONE);
    assert_eq!(world.screen, Screen::Lost);
    assert_eq!(world.winner, None, "red and green fight on");
    world.check_invariants().unwrap();
}

#[test]
fn a_person_in_seat_1_watches_on_once_blue_is_out() {
    let mut world = world(Mode::Free, true);
    let mut events = Vec::new();
    let poke = Input { pointer: Some((240, 100)), ..Input::NONE };
    world.step_players(&[Input::NONE, poke], &mut events);
    assert!(world.controls[1].played);
    fell(&mut world, Team::Blue);
    world.step_players(&[Input::NONE, Input::NONE], &mut events);
    assert_eq!(world.screen, Screen::Play, "red's person still has a fort");
    assert_eq!(world.squads_of(Team::Blue).count(), 0);
    fell(&mut world, Team::Red);
    world.step_players(&[Input::NONE, Input::NONE], &mut events);
    assert_eq!(world.screen, Screen::Lost, "no person has a fort");
}

#[test]
fn allies_win_together() {
    let mut world = world(Mode::Allies, true);
    fell(&mut world, Team::Blue);
    fell(&mut world, Team::Green);
    fell(&mut world, Team::Yellow);
    step(&mut world, Input::NONE);
    assert_eq!(world.screen, Screen::Won, "red, blue's ally, stands: blue's side won");
    assert_eq!(world.winner, Some(world.terrain.alliance(Team::Red)));
    world.check_invariants().unwrap();
}

#[test]
fn the_computer_goes_for_the_nearest_foe_fort() {
    let world = world(Mode::Three, true);
    assert_eq!(ai::target(&world, Team::Red), Some(Team::Green));
    assert_eq!(ai::target(&world, Team::Green), Some(Team::Red));
    let world_teams = self::world(Mode::Teams, true);
    assert_eq!(ai::target(&world_teams, Team::Blue), Some(Team::Red), "across the top, not the corner");
    assert_eq!(ai::target(&world_teams, Team::Green), Some(Team::Yellow));
    let mut world = self::world(Mode::Free, true);
    fell(&mut world, Team::Red);
    assert_eq!(ai::target(&world, Team::Blue), Some(Team::Green), "a fallen fort is no target");
}

#[test]
fn the_computer_plays_a_match_of_four_without_breaking_a_rule() {
    let mut world = world(Mode::Free, true);
    world.tuning.ai.blue = true;
    world.ai.sides[Team::Blue.index()].on = true;
    for _ in 0..1200 {
        step(&mut world, Input::NONE);
        if let Err(error) = world.check_invariants() {
            panic!("frame {}: {error}", world.tick);
        }
    }
    for team in Team::ALL {
        assert!(world.squads_of(team).count() >= 3, "{team:?} recruits");
    }
    assert!(world.terrain.claims.iter().any(|c| c.owner.is_some_and(|team| team != Team::Blue)), "the computer takes claims");
}

#[test]
fn the_titles_buttons_choose_the_mode() {
    let mut world = World::new(1, Tuning::default());
    assert_eq!(world.screen, Screen::Title);
    assert_eq!(world.tuning.mode, Mode::Duel);
    for (mode, rect) in rts::hud::mode_buttons() {
        let p = ((rect.x + 4.0) as i32, (rect.y + 4.0) as i32);
        step(&mut world, Input { mouse_left: true, ..at(p) });
        step(&mut world, at(p));
        assert_eq!(world.screen, Screen::Title, "{mode:?}: a mode's button does not start");
        assert_eq!(world.tuning.mode, mode);
        assert_eq!(world.terrain.teams(), mode.teams());
        world.check_invariants().unwrap();
    }
    step(&mut world, Input { mouse_left: true, ..at((240, 150)) });
    assert_eq!(world.screen, Screen::Play, "a click off the buttons rides");
    assert_eq!(world.tuning.mode, Mode::Free);
}

/// Self-play in each mode of more than two sides to its end, seeds 1 to
/// `BALANCE_SEEDS` (3): who won, how long it took. `cargo test --release
/// --test modes -- --ignored --nocapture`.
#[test]
#[ignore]
fn self_play_in_every_mode() {
    let seeds: u64 = std::env::var("BALANCE_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    for mode in [Mode::Three, Mode::Teams, Mode::Allies, Mode::Free] {
        for seed in 1..=seeds {
            let mut tuning = Tuning { start: "match".into(), mode, ..Tuning::default() };
            tuning.ai.blue = true;
            let mut world = World::new(seed, tuning);
            let mut frames = 0;
            let mut out = Vec::new();
            while world.screen == Screen::Play && frames < 60 * 60 * 20 {
                step(&mut world, Input::NONE);
                frames += 1;
                for team in world.terrain.teams() {
                    if !world.terrain.stands(team) && !out.contains(&team) {
                        out.push(team);
                    }
                }
            }
            println!("{mode:?} seed {seed}: {:?} after {frames} frames, winner {:?}, out in order {out:?}", world.screen, world.winner);
        }
    }
}

/// Seat 0's choice of the computer's level, on the title, is every computer
/// side's, and stays through a change of mode.
#[test]
fn the_level_chosen_is_every_computer_sides_and_kept_across_modes() {
    use rts::ai::Level;
    let mut world = World::new(1, Tuning::default());
    let press = |world: &mut World, (x, y): (i32, i32)| {
        step(world, Input { mouse_left: true, ..at((x, y)) });
        step(world, at((x, y)));
    };
    let mode = |mode: Mode| {
        let (_, r) = rts::hud::mode_buttons().find(|(m, _)| *m == mode).unwrap();
        ((r.x + 4.0) as i32, (r.y + 4.0) as i32)
    };
    let level = |world: &World, level: Level| {
        let (r, _) = rts::hud::level_buttons(world, 0).into_iter().find(|(_, l)| *l == level).unwrap();
        ((r.x + 4.0) as i32, (r.y + 4.0) as i32)
    };
    let hard = level(&world, Level::Hard);
    press(&mut world, hard);
    assert_eq!(world.screen, Screen::Title);
    press(&mut world, mode(Mode::Free));
    for team in [Team::Red, Team::Green, Team::Yellow] {
        assert_eq!(world.ai.side(team).level, Level::Hard, "{team:?}");
        assert!(world.ai.side(team).on);
    }
    // In co-op with red a person's, green and yellow are still the computer's
    // and the choice still shows.
    let mut events = Vec::new();
    world.step_players(&[Input::NONE, at((240, 150))], &mut events);
    press(&mut world, mode(Mode::Allies));
    assert!(!world.ai.side(Team::Red).on);
    assert_eq!(world.ai.side(Team::Green).level, Level::Hard);
    let easy = level(&world, Level::Easy);
    press(&mut world, easy);
    assert_eq!(world.ai.side(Team::Yellow).level, Level::Easy);
    assert_eq!(world.screen, Screen::Title);
}
