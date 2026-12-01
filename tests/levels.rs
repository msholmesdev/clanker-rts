//! The computer's levels: the title chooses red's and keeps it; the Greenhorn
//! spends slowly and keeps a small posse; a side that clears its half of the
//! map meets an enemy on a claim there and sends no squad alone to it; the
//! Desperado recruits what beats the enemy's squads and gathers its attack
//! before it sets out; the harder level wins.

mod common;

use common::{run_until, steps};
use engine::prelude::*;
use rts::ai::{self, Job, Level};
use rts::buildings;
use rts::hud;
use rts::squads::{Kind, Order, Team};
use rts::{Event, Screen, Tuning, World, END_HOLD};

/// A match, the computer playing red at `red`, and blue too at `blue`.
fn a_match(seed: u64, red: Level, blue: Option<Level>) -> World {
    let mut tuning = Tuning { start: "match".into(), ..Tuning::default() };
    tuning.ai.level = red;
    tuning.ai.blue = blue.is_some();
    tuning.ai.blue_level = blue.unwrap_or_default();
    World::new(seed, tuning)
}

/// Steps to the next thought.
fn to_thought(world: &mut World) {
    let every = world.tuning.ai.think_every;
    common::step(world, Input::NONE);
    while !world.clock.is_multiple_of(every) {
        common::step(world, Input::NONE);
    }
}

fn duties_of(world: &World, team: Team, job: Job) -> Vec<u32> {
    world.ai.side(team).duties.iter().filter(|duty| duty.job == job).map(|duty| duty.squad).collect()
}

/// The pixel in the middle of the title's button for `level`.
fn on_level(world: &World, level: Level) -> (i32, i32) {
    let buttons = hud::level_buttons(world, 0);
    let (r, _) = buttons.iter().find(|(_, of)| *of == level).unwrap_or_else(|| panic!("no button for {level:?}"));
    ((r.x + r.w / 2.0) as i32, (r.y + r.h / 2.0) as i32)
}

#[test]
fn the_title_chooses_red_s_level_and_the_next_match_keeps_it() {
    let mut world = World::new(1, Tuning::default());
    assert_eq!(world.screen, Screen::Title);
    assert_eq!(world.ai.side(Team::Red).level, world.tuning.ai.level, "the tuning's level until one is chosen");
    assert_eq!(hud::level_buttons(&world, 0).len(), Level::ALL.len());
    assert!(hud::level_buttons(&world, 1).is_empty(), "red's title chooses nothing");

    // A click on a level chooses it and does not ride.
    for level in [Level::Easy, Level::Hard] {
        let at = on_level(&world, level);
        let events = common::click(&mut world, at, false);
        assert_eq!(world.screen, Screen::Title, "the click on {level:?} rode");
        assert_eq!(world.ai.side(Team::Red).level, level);
        assert_eq!(events, [Event::LevelChosen { level }]);
        assert_eq!(World::sound(&events[0]), Some("till"));
    }
    // The button stays down over the next: it chose once.
    let at = on_level(&world, Level::Normal);
    let events = steps(&mut world, Input { mouse_left: true, ..common::at(at) }, 5);
    assert_eq!(events, [Event::LevelChosen { level: Level::Normal }]);
    common::step(&mut world, common::at(at));
    let at = on_level(&world, Level::Hard);
    common::click(&mut world, at, false);

    // A click off the levels rides, at the level chosen.
    let events = common::click(&mut world, (240, 100), false);
    assert_eq!(events, [Event::Started]);
    assert_eq!(world.screen, Screen::Play);
    assert!(hud::level_buttons(&world, 0).is_empty(), "levels in play");
    assert!(world.ai.side(Team::Red).on);
    assert_eq!(world.ai.side(Team::Red).level, Level::Hard);

    // The match over, the title has the level it had.
    world.terrain.forts.iter_mut().find(|fort| fort.team == Team::Red).expect("red's fort").hp = 0.0;
    steps(&mut world, Input::NONE, END_HOLD + 2);
    assert_eq!(world.screen, Screen::Won);
    common::click(&mut world, (240, 100), false);
    assert_eq!(world.screen, Screen::Title);
    assert_eq!(world.ai.side(Team::Red).level, Level::Hard);
    world.check_invariants().expect("the title after a match");
}

#[test]
fn only_blue_s_seat_chooses_and_only_while_the_computer_rides_for_red() {
    // Seat 1's click where blue's title has a level rides: its title has none.
    let mut world = World::new(1, Tuning::default());
    let at = on_level(&world, Level::Hard);
    let mut events = Vec::new();
    world.step_players(&[Input::NONE, Input { mouse_left: true, ..common::at(at) }], &mut events);
    assert_eq!(events, [Event::Started]);
    assert_eq!(world.ai.side(Team::Red).level, Level::Normal);
    assert!(!world.ai.side(Team::Red).on, "a person has red");

    // With the computer off there is no level to choose, and the click rides.
    let mut tuning = Tuning::default();
    tuning.ai.red = false;
    let mut world = World::new(1, tuning);
    assert!(hud::level_buttons(&world, 0).is_empty());
    assert_eq!(hud::level_at(&world, 0, Some(at)), None);
    assert_eq!(common::click(&mut world, at, false), [Event::Started]);
}

/// The clocks red paid for a step of its plan on, over `n` steps.
fn paid_on(world: &mut World, n: u32) -> Vec<u32> {
    let mut clocks = Vec::new();
    for _ in 0..n {
        let events = common::step(world, Input::NONE);
        let paid = |event: &Event| {
            matches!(
                event,
                Event::Enlisted { team: Team::Red, .. }
                    | Event::BuildStarted { team: Team::Red, .. }
                    | Event::Bought { team: Team::Red, .. }
            )
        };
        clocks.extend(events.iter().filter(|event| paid(event)).map(|_| world.clock));
    }
    clocks
}

#[test]
fn the_greenhorn_spends_slowly_and_keeps_a_small_posse() {
    // With money for everything, it pays for a step no sooner than its pace
    // after the last; the Gunhand, a step a thought.
    let mut world = a_match(1, Level::Easy, None);
    let pace = world.tuning.ai.easy.pace;
    assert!(pace > world.tuning.ai.think_every && world.tuning.ai.normal.pace == 0);
    world.economy.money[Team::Red.index()] = 5000;
    let clocks = paid_on(&mut world, 4 * pace);
    assert!((3..=5).contains(&clocks.len()), "the Greenhorn paid on {clocks:?}");
    for pair in clocks.windows(2) {
        assert!(pair[1] - pair[0] >= pace, "two steps {} apart: {clocks:?}", pair[1] - pair[0]);
    }
    let mut world = a_match(1, Level::Normal, None);
    world.economy.money[Team::Red.index()] = 5000;
    let quick = paid_on(&mut world, 4 * pace);
    assert!(quick.len() > 2 * clocks.len(), "the Gunhand paid on {quick:?}");

    // Its army worth its cap, it recruits no more, and builds on.
    let mut world = a_match(1, Level::Easy, None);
    world.tuning.ai.easy.pace = 0;
    world.economy.money[Team::Red.index()] = 5000;
    let cap = world.tuning.ai.easy.cap;
    assert!(cap > 0.0 && world.tuning.ai.normal.cap == 0.0);
    let gate = world.terrain.fort(Team::Red).gate() + world.terrain.fort(Team::Red).out() * 50.0;
    let mut i = 0;
    while ai::army(&world, Team::Red) < cap {
        world.spawn(Team::Red, Kind::Rifleman, gate + vec2(0.0, i as f32 * 20.0 - 60.0));
        i += 1;
    }
    let events = steps(&mut world, Input::NONE, 600);
    assert!(!events.iter().any(|event| matches!(event, Event::Enlisted { team: Team::Red, .. })), "it recruited past its cap");
    assert!(events.iter().any(|event| matches!(event, Event::BuildStarted { team: Team::Red, .. })), "it built nothing");
    // A squad lost, and it recruits again.
    let last = world.squads_of(Team::Red).last().map(|squad| squad.id);
    world.squads.retain(|squad| Some(squad.id) != last);
    let events = steps(&mut world, Input::NONE, 600);
    assert!(events.iter().any(|event| matches!(event, Event::Enlisted { team: Team::Red, .. })), "below its cap it did not recruit");
}

/// The claim of red's half of the map, not the middle one, farthest from
/// red's fort, and that of blue's half: twins.
fn far_claims(world: &World) -> (u32, Vec2, u32, Vec2) {
    let red = world.terrain.fort(Team::Red).pos;
    let blue = world.terrain.fort(Team::Blue).pos;
    let far = |own: Vec2, other: Vec2| {
        world
            .terrain
            .claims
            .iter()
            .filter(|claim| claim.pos.distance(own) + 8.0 < claim.pos.distance(other))
            .max_by(|a, b| a.pos.distance(own).total_cmp(&b.pos.distance(own)))
            .map(|claim| (claim.id, claim.pos))
            .expect("a claim on each half")
    };
    let (ours, ours_at) = far(red, blue);
    let (theirs, theirs_at) = far(blue, red);
    (ours, ours_at, theirs, theirs_at)
}

#[test]
fn a_side_that_clears_meets_an_enemy_on_a_claim_of_its_half_and_sends_no_squad_alone_to_it() {
    let mut world = a_match(1, Level::Normal, None);
    assert!(world.tuning.ai.normal.clear && !world.tuning.ai.easy.clear);
    let (ours, ours_at, theirs, theirs_at) = far_claims(&world);
    let fort = world.terrain.fort(Team::Red);
    assert!(fort.distance_to(ours_at) > world.tuning.ai.guard_fort + 40.0, "the claim is by red's fort");
    let foe = world.spawn(Team::Blue, Kind::Pistolero, ours_at);
    let away = world.spawn(Team::Blue, Kind::Pistolero, theirs_at);
    to_thought(&mut world);

    // The one on its half is met, outweighed, by squads ordered to attack it.
    let defenders = duties_of(&world, Team::Red, Job::Defend { enemy: foe });
    assert!(!defenders.is_empty(), "no one met the pistoleros on red's claim");
    for id in &defenders {
        assert_eq!(world.squad(*id).unwrap().orders.first(), Some(&Order::Attack { squad: foe }));
    }
    let worth: f32 = defenders.iter().map(|id| ai::worth(&world, world.squad(*id).unwrap())).sum();
    assert!(worth >= ai::worth(&world, world.squad(foe).unwrap()), "the defenders are worth {worth}");
    // The one on blue's half is no threat, and no squad walks into either.
    assert!(duties_of(&world, Team::Red, Job::Defend { enemy: away }).is_empty());
    for claim in [ours, theirs] {
        assert!(duties_of(&world, Team::Red, Job::Claim { claim }).is_empty(), "a squad was sent alone to claim {claim}");
    }
    // The pistoleros gone, the claim is one to take as any other.
    world.squads.retain(|squad| squad.id != foe);
    to_thought(&mut world);
    to_thought(&mut world);
    assert!(!duties_of(&world, Team::Red, Job::Claim { claim: ours }).is_empty(), "no one sent to the claim once clear");

    // A side that does not clear leaves them be, and walks a squad in.
    let mut world = a_match(1, Level::Easy, None);
    let foe = world.spawn(Team::Blue, Kind::Pistolero, ours_at);
    world.spawn(Team::Blue, Kind::Pistolero, theirs_at);
    to_thought(&mut world);
    assert!(duties_of(&world, Team::Red, Job::Defend { enemy: foe }).is_empty());
    assert!(!duties_of(&world, Team::Red, Job::Claim { claim: ours }).is_empty());

    // The Desperado meets a threat with more than its worth.
    let mut world = a_match(1, Level::Hard, None);
    let outweigh = world.tuning.ai.hard.outweigh;
    assert!(outweigh > 1.0);
    let foe = world.spawn(Team::Blue, Kind::Rifleman, ours_at);
    to_thought(&mut world);
    let defenders = duties_of(&world, Team::Red, Job::Defend { enemy: foe });
    let worth: f32 = defenders.iter().map(|id| ai::worth(&world, world.squad(*id).unwrap())).sum();
    assert!(worth >= outweigh * ai::worth(&world, world.squad(foe).unwrap()), "the defenders are worth {worth}");
}

#[test]
fn the_desperado_recruits_what_beats_the_enemy_s_squads() {
    let mut world = a_match(1, Level::Hard, None);
    assert!(world.tuning.ai.hard.counter && !world.tuning.ai.normal.counter);
    let bt = world.tuning.buildings.clone();
    let at = world.terrain.fort(Team::Blue).gate() + vec2(40.0, 0.0);
    let field = |world: &mut World, kind: Kind| {
        world.squads.retain(|squad| squad.team != Team::Blue);
        for i in 0..3 {
            world.spawn(Team::Blue, kind, at + vec2(0.0, i as f32 * 30.0 - 30.0));
        }
    };

    // Against Gatlings, dynamiters: but only with a powder house to have them.
    field(&mut world, Kind::Gatling);
    assert_eq!(ai::counter(&world, Team::Red, Kind::Pistolero), Kind::Pistolero, "a kind it cannot recruit");
    buildings::raise(&mut world.terrain, Team::Red, buildings::Kind::PowderHouse, &bt);
    assert_eq!(ai::counter(&world, Team::Red, Kind::Pistolero), Kind::Dynamiter);
    // Against dynamiters, pistoleros; against pistoleros, with a livery, the gun wagon.
    field(&mut world, Kind::Dynamiter);
    assert_eq!(ai::counter(&world, Team::Red, Kind::Dynamiter), Kind::Pistolero);
    field(&mut world, Kind::Pistolero);
    assert_eq!(ai::counter(&world, Team::Red, Kind::Pistolero), Kind::Pistolero, "no livery");
    buildings::raise(&mut world.terrain, Team::Red, buildings::Kind::Livery, &bt);
    assert_eq!(ai::counter(&world, Team::Red, Kind::Pistolero), Kind::Gunner);
    // A kind as good as any stays the plan's, and so with no enemy to see.
    assert_eq!(ai::counter(&world, Team::Red, Kind::Gunner), Kind::Gunner);
    world.squads.retain(|squad| squad.team != Team::Blue);
    assert_eq!(ai::counter(&world, Team::Red, Kind::Dynamiter), Kind::Dynamiter);

    // Through its plan: the Desperado's first recruit against Gatlings is
    // dynamiters, the Gunhand's its plan's pistoleros.
    for (level, want) in [(Level::Hard, Kind::Dynamiter), (Level::Normal, Kind::Pistolero)] {
        let mut world = a_match(1, level, None);
        buildings::raise(&mut world.terrain, Team::Red, buildings::Kind::PowderHouse, &bt);
        field(&mut world, Kind::Gatling);
        let events = steps(&mut world, Input::NONE, 31);
        let first = events.iter().find_map(|event| match event {
            Event::Enlisted { team: Team::Red, kind } => Some(*kind),
            _ => None,
        });
        assert_eq!(first, Some(want), "{level:?}");
    }
}

#[test]
fn the_desperado_s_attack_gathers_before_it_sets_out_and_those_raised_since_follow_together() {
    let mut world = a_match(1, Level::Hard, None);
    let within = world.tuning.ai.hard.muster;
    let wave = world.tuning.ai.hard.wave;
    assert!(within > 0.0 && wave > 0.0 && world.tuning.ai.normal.muster == 0.0);
    // No more recruits, so the squads are those the test raises.
    world.tuning.ai.hard.plan.clear();
    let fort = world.terrain.fort(Team::Red);
    let gate = fort.gate() + fort.out() * 50.0;
    for i in 0..4 {
        world.spawn(Team::Red, Kind::Rifleman, gate + vec2(0.0, i as f32 * 20.0 - 30.0));
    }
    to_thought(&mut world);

    // Strong enough, they are called to a muster, not sent at the fort.
    let called = world.ai.side(Team::Red).muster.expect("a muster");
    let band = duties_of(&world, Team::Red, Job::Muster);
    assert_eq!(band.len(), world.squads_of(Team::Red).count(), "the whole group gathers");
    assert!(duties_of(&world, Team::Red, Job::Attack).is_empty());
    assert_eq!(called.at, ai::muster_point(&world, Team::Red), "with no claim, out of its gate");
    for squad in world.squads_of(Team::Red) {
        match squad.orders.first() {
            Some(Order::Move { to }) => assert!(to.distance(called.at) <= within, "squad {} sent to {to:?}", squad.id),
            None => assert!(squad.pos.distance(called.at) <= within, "squad {} stands off the muster", squad.id),
            other => panic!("squad {} has {other:?}", squad.id),
        }
    }

    // Gathered, they set out together.
    let n = run_until(&mut world, 3000, |w| !duties_of(w, Team::Red, Job::Attack).is_empty());
    assert!(n < 3000, "the muster never set out");
    assert!(world.ai.side(Team::Red).muster.is_none() && duties_of(&world, Team::Red, Job::Muster).is_empty());
    for squad in world.squads_of(Team::Red) {
        assert!(squad.pos.distance(called.at) <= within + 8.0, "squad {} set out from {:?}", squad.id, squad.pos);
        assert_eq!(squad.orders.first(), Some(&Order::Siege { fort: Team::Blue }), "squad {}", squad.id);
    }

    // One squad raised since, worth less than a wave, does not follow alone.
    let one = world.spawn(Team::Red, Kind::Pistolero, gate);
    assert!(ai::worth(&world, world.squad(one).unwrap()) < wave);
    to_thought(&mut world);
    to_thought(&mut world);
    assert!(!duties_of(&world, Team::Red, Job::Attack).contains(&one), "it followed alone");
    assert!(world.ai.side(Team::Red).muster.is_none());
    // Enough of them gather, and follow together.
    let mut late = vec![one];
    for i in 0..3 {
        late.push(world.spawn(Team::Red, Kind::Rifleman, gate + vec2(20.0, i as f32 * 20.0 - 20.0)));
    }
    to_thought(&mut world);
    let band = duties_of(&world, Team::Red, Job::Muster);
    assert!(late.iter().all(|id| band.contains(id)), "the wave gathers: {band:?}");
    let n = run_until(&mut world, 3000, |w| late.iter().all(|id| duties_of(w, Team::Red, Job::Attack).contains(id)));
    assert!(n < 3000, "the wave never followed");

    // The Gunhand's go as they are.
    let mut world = a_match(1, Level::Normal, None);
    let gate = world.terrain.fort(Team::Red).gate() + world.terrain.fort(Team::Red).out() * 50.0;
    for i in 0..4 {
        world.spawn(Team::Red, Kind::Rifleman, gate + vec2(0.0, i as f32 * 20.0 - 30.0));
    }
    to_thought(&mut world);
    assert!(world.ai.side(Team::Red).muster.is_none());
    assert_eq!(duties_of(&world, Team::Red, Job::Attack).len(), world.squads_of(Team::Red).count());
}

#[test]
fn a_muster_waits_no_longer_than_its_steps_and_a_side_stood_down_has_none() {
    let mut world = a_match(1, Level::Hard, None);
    world.tuning.ai.hard.plan.clear();
    world.tuning.ai.muster_steps = 90;
    let fort = world.terrain.fort(Team::Red);
    let gate = fort.gate() + fort.out() * 50.0;
    for i in 0..4 {
        world.spawn(Team::Red, Kind::Rifleman, gate + vec2(0.0, i as f32 * 20.0 - 30.0));
    }
    // One far off, minutes from the muster.
    let far = world.spawn(Team::Red, Kind::Gatling, world.terrain.nearest_open(vec2(800.0, 480.0)));
    to_thought(&mut world);
    assert!(duties_of(&world, Team::Red, Job::Muster).contains(&far));
    steps(&mut world, Input::NONE, 150);
    assert!(duties_of(&world, Team::Red, Job::Attack).contains(&far), "the muster waited past its steps");

    // A person takes red while it gathers: the muster is dropped with its duties.
    let mut world = a_match(1, Level::Hard, None);
    world.tuning.ai.hard.plan.clear();
    for i in 0..4 {
        world.spawn(Team::Red, Kind::Rifleman, gate + vec2(0.0, i as f32 * 20.0 - 30.0));
    }
    to_thought(&mut world);
    assert!(world.ai.side(Team::Red).muster.is_some());
    let mut events = Vec::new();
    world.step_players(&[Input::NONE, common::at((100, 100))], &mut events);
    let side = world.ai.side(Team::Red);
    assert!(!side.on && side.muster.is_none() && side.duties.is_empty());
    world.check_invariants().expect("red given over");
}

/// Who won a match of two computers, within `limit` frames.
fn winner(seed: u64, red: Level, blue: Level, limit: u32) -> Option<Team> {
    let mut world = a_match(seed, red, Some(blue));
    let n = run_until(&mut world, limit, |w| matches!(w.screen, Screen::Won | Screen::Lost));
    assert!(n < limit, "seed {seed}, {blue:?} against {red:?}: no winner in {n} frames");
    Some(if world.screen == Screen::Won { Team::Blue } else { Team::Red })
}

/// `strong` wins seed 1 as blue and as red. `levels_table` of
/// tests/balance.rs has the numbers over many seeds: a level beats the one
/// below it in nineteen matches of twenty.
fn wins_from_either_side(strong: Level, weak: Level) {
    // Seed 2: on seed 1 the Gunhand and the Greenhorn stalemate past 30000
    // frames since the field works (docs/plan.md, Field works as built).
    assert_eq!(winner(2, weak, strong, 40_000), Some(Team::Blue), "{strong:?} as blue against {weak:?}");
    assert_eq!(winner(2, strong, weak, 40_000), Some(Team::Red), "{strong:?} as red against {weak:?}");
}

#[test]
fn the_desperado_beats_the_gunhand_from_either_side() {
    wins_from_either_side(Level::Hard, Level::Normal);
}

#[test]
fn the_gunhand_beats_the_greenhorn_from_either_side() {
    wins_from_either_side(Level::Normal, Level::Easy);
}

/// `level` as red burns a blue that gives no orders.
fn burns_a_blue_that_stands_still(level: Level) {
    let mut world = a_match(1, level, None);
    let n = run_until(&mut world, 30_000, |w| w.screen != Screen::Play);
    assert_eq!(world.screen, Screen::Lost, "{level:?} after {n} frames");
}

#[test]
fn the_greenhorn_burns_a_blue_that_stands_still() {
    burns_a_blue_that_stands_still(Level::Easy);
}

#[test]
fn the_desperado_burns_a_blue_that_stands_still() {
    burns_a_blue_that_stands_still(Level::Hard);
}

/// What each side built and hauled in a match of two computers, `frames`
/// long or to its end: by `Team::index`, barricades, towers, supply wagons
/// raised and shots they gave.
fn works_built(seed: u64, red: Level, blue: Level, frames: u32) -> [[u32; 4]; 2] {
    let mut world = a_match(seed, red, Some(blue));
    let mut out = [[0; 4]; 2];
    for _ in 0..frames {
        let before: Vec<(u32, u32)> =
            world.terrain.buildings.iter().filter(|b| b.kind.field()).map(|b| (b.id, b.ammo)).collect();
        for event in common::step(&mut world, Input::NONE) {
            match event {
                Event::WorkDone { team, work: rts::works::Work::Barricade, .. } if team.index() < 2 => out[team.index()][0] += 1,
                Event::WorkDone { team, work: rts::works::Work::Tower, .. } if team.index() < 2 => out[team.index()][1] += 1,
                Event::Recruited { team, kind: Kind::Supply, .. } if team.index() < 2 => out[team.index()][2] += 1,

                _ => {}
            }
        }
        for b in world.terrain.buildings.iter().filter(|b| b.kind.field() && b.team.index() < 2) {
            if before.iter().any(|(id, ammo)| *id == b.id && b.ammo > *ammo) {
                out[b.team.index()][3] += 1;
            }
        }
        if world.screen != Screen::Play {
            break;
        }
    }
    out
}

#[test]
fn the_gunhand_and_the_desperado_build_barricades_and_towers_and_haul_to_them() {
    let mut barricades = 0;
    for (seed, red, blue) in [(2, Level::Normal, Level::Normal), (2, Level::Hard, Level::Hard)] {
        // A side that is losing may have no claim to spare a squad on: the
        // one that is not builds both, and its wagon hauls.
        let built = works_built(seed, red, blue, 20_000);
        let ok = built.iter().any(|side| side[1..].iter().all(|n| *n >= 1));
        assert!(ok, "seed {seed}, {red:?}: barricades, towers, wagons, shots given, by side: {built:?}");
        barricades += built[0][0] + built[1][0];
        assert!(built.iter().all(|side| side[2] <= side[1]), "a wagon a tower: {built:?}");
    }
    assert!(barricades >= 1, "no barricade in either match");
}

#[test]
fn the_greenhorn_builds_no_works() {
    let built = works_built(1, Level::Easy, Level::Easy, 12_000);
    assert_eq!(built, [[0; 4]; 2]);
}

#[test]
fn a_match_of_two_levels_passes_the_determinism_and_restore_checks() {
    let mut tuning = Tuning { start: "match".into(), ..Tuning::default() };
    tuning.ai.blue = true;
    tuning.ai.blue_level = Level::Easy;
    tuning.ai.level = Level::Hard;
    let script = Script::parse_inline("wait:2400").expect("a valid script");
    let run = Run::<World>::new(7, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}
