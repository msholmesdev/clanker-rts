//! The computer opponent: it recruits by its plan, takes the claims it does
//! not hold, defends its fort and its claims, attacks with a group when it is
//! strong enough, and wins against a blue that stands still; two computers end
//! a match with a winner.

mod common;

use common::{run_until, steps};
use engine::prelude::*;
use rts::ai::{self, Job, Step};
use rts::buildings;
use rts::squads::{Kind, Order, Team};
use rts::stances::{self, Stance};
use rts::{Event, Screen, Tuning, World};

/// A match, the computer playing red, and blue too when `self_play`.
fn a_match(seed: u64, self_play: bool) -> World {
    let mut tuning = Tuning { start: "match".into(), ..Tuning::default() };
    tuning.ai.blue = self_play;
    World::new(seed, tuning)
}

/// Steps to red's next thought.
fn to_red_thought(world: &mut World) {
    let every = world.tuning.ai.think_every;
    common::step(world, Input::NONE);
    while !world.clock.is_multiple_of(every) {
        common::step(world, Input::NONE);
    }
}

fn duties_of(world: &World, team: Team, job: Job) -> Vec<u32> {
    world.ai.side(team).duties.iter().filter(|duty| duty.job == job).map(|duty| duty.squad).collect()
}

#[test]
fn red_takes_claims_and_burns_a_blue_that_stands_still() {
    let mut world = a_match(1, false);
    assert!(world.ai.side(Team::Red).on && !world.ai.side(Team::Blue).on);
    let mut taken = 0;
    let mut frames = 0;
    while world.screen == Screen::Play && frames < 20_000 {
        let events = common::step(&mut world, Input::NONE);
        taken += events.iter().filter(|event| matches!(event, Event::ClaimTaken { team: Team::Red, .. })).count();
        frames += 1;
        if let Err(problem) = world.check_invariants() {
            panic!("frame {frames}: {problem}");
        }
    }
    assert_eq!(world.screen, Screen::Lost, "after {frames} frames");
    assert!(taken >= 3, "red took {taken} claims");
    assert!(world.squads_of(Team::Blue).all(|squad| squad.orders.is_empty()), "blue was given orders");
}

#[test]
fn red_burns_a_tower_of_blue_s_by_a_claim_it_holds_dynamiters_first() {
    let mut world = a_match(1, false);
    world.squads.retain(|squad| squad.team == Team::Red);
    let claim = world.terrain.claims.iter().find(|c| c.pos == rts::view::mirror(rts::scenarios::NEAR_GOLD)).expect("red's gold").clone();
    if let Some(c) = world.terrain.claims.iter_mut().find(|c| c.id == claim.id) {
        c.owner = Some(Team::Red);
    }
    let tnt = world.spawn(Team::Red, Kind::Dynamiter, claim.pos + vec2(-10.0, 30.0));
    let at = world.terrain.nearest_open(claim.pos + vec2(-80.0, 0.0));
    let id = world.ids.next_id();
    world.terrain.buildings.push(buildings::Building {
        id,
        team: Team::Blue,
        kind: buildings::Kind::Tower,
        pos: at,
        hp: world.tuning.works.tower_hp,
        stage: buildings::Stage::Standing,
        claim: None,
        bought: Vec::new(),
        ammo: 0,
        reload: 0,
    });
    to_red_thought(&mut world);
    let burners = duties_of(&world, Team::Red, Job::Burn { building: id });
    assert!(burners.contains(&tnt), "the dynamiters first: {burners:?}");
    assert_eq!(world.squad(tnt).map(|s| s.orders.clone()), Some(vec![Order::Raze { building: id }]));
    let n = run_until(&mut world, 3000, |w| !w.terrain.buildings.iter().any(|b| b.id == id));
    assert!(n < 3000, "the tower stands after {n} steps");
}

#[test]
fn two_computers_end_a_match_with_a_winner() {
    for seed in [1, 2] {
        let mut world = a_match(seed, true);
        let n = run_until(&mut world, 30_000, |w| matches!(w.screen, Screen::Won | Screen::Lost));
        assert!(n < 30_000, "seed {seed}: no winner in {n} frames");
        assert!(world.economy.money(Team::Blue) < 2000 && world.economy.money(Team::Red) < 2000, "both spent");
    }
}

#[test]
fn red_recruits_and_builds_by_its_plan_and_saves_for_the_next() {
    let mut world = a_match(1, false);
    let plan = world.tuning.ai.normal.plan.clone();
    assert!(plan.iter().any(|step| matches!(step, Step::Build(_))), "the plan builds");
    let mut done = Vec::new();
    for _ in 0..12_000 {
        for event in common::step(&mut world, Input::NONE) {
            match event {
                Event::Recruited { team: Team::Red, kind, .. } => done.push(Step::Recruit(kind)),
                Event::BuildStarted { team: Team::Red, kind, .. } => done.push(Step::Build(kind)),
                _ => {}
            }
        }
        if done.len() >= 6 {
            break;
        }
    }
    // An upgrade with no claim held long enough is skipped, as it is this early,
    // and so are a tower with no claim held and a supply wagon with no tower.
    let skipped = |step: &Step| {
        matches!(step, Step::Build(kind) if kind.on_claim() || kind.field()) || *step == Step::Recruit(Kind::Supply)
    };
    let early: Vec<Step> = plan.iter().copied().filter(|step| !skipped(step)).take(6).collect();
    assert_eq!(done, early, "red's steps");

    // Short of the next step's cost, it waits for it rather than take another.
    let mut world = a_match(1, false);
    let Step::Recruit(next) = plan[world.ai.side(Team::Red).next] else { panic!("the plan starts with a recruit") };
    world.economy.money[Team::Red.index()] = world.tuning.squads.of(next).cost - 1;
    world.economy.money[Team::Blue.index()] = 0;
    let events = steps(&mut world, Input::NONE, 31);
    assert!(!events.iter().any(|event| matches!(event, Event::Recruited { team: Team::Red, .. })), "{events:?}");
    assert_eq!(world.ai.side(Team::Red).next, 0);
}

#[test]
fn red_builds_what_a_kind_of_its_plan_needs_then_recruits_it() {
    let mut world = a_match(1, false);
    world.tuning.ai.normal.plan = vec![Step::Recruit(Kind::Gatling)];
    world.economy.money[Team::Red.index()] = 2000;
    let mut built = Vec::new();
    let mut recruited = None;
    for _ in 0..3000 {
        for event in common::step(&mut world, Input::NONE) {
            match event {
                Event::BuildStarted { team: Team::Red, kind, .. } => built.push(kind),
                Event::Recruited { team: Team::Red, kind, .. } => recruited = recruited.or(Some(kind)),
                _ => {}
            }
        }
        if recruited.is_some() {
            break;
        }
    }
    built.sort();
    assert_eq!(built, [buildings::Kind::Gunsmith, buildings::Kind::Livery]);
    assert_eq!(recruited, Some(Kind::Gatling));
}

#[test]
fn red_sends_its_squads_to_the_claims_it_does_not_hold() {
    let mut world = a_match(1, false);
    to_red_thought(&mut world);
    let claims: Vec<Job> =
        world.ai.side(Team::Red).duties.iter().map(|duty| duty.job).filter(|job| matches!(job, Job::Claim { .. })).collect();
    // Its three squads and the one it recruited on its first thought.
    let squads = world.squads_of(Team::Red).count();
    assert_eq!(claims.len(), squads, "each of red's squads to a claim: {claims:?}");
    let mut ids: Vec<u32> = claims.iter().map(|job| if let Job::Claim { claim } = job { *claim } else { 0 }).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), squads, "a claim each: {claims:?}");
    for squad in world.squads_of(Team::Red) {
        assert!(matches!(squad.orders.first(), Some(Order::Move { .. })), "squad {} has {:?}", squad.id, squad.orders);
    }
}

#[test]
fn red_meets_a_squad_at_its_fort_and_on_its_claims() {
    // At the fort.
    let mut world = a_match(1, false);
    let fort = world.terrain.fort(Team::Red);
    let at = fort.gate() + fort.out() * 70.0;
    let foe = world.spawn(Team::Blue, Kind::Rifleman, at);
    to_red_thought(&mut world);
    let defenders = duties_of(&world, Team::Red, Job::Defend { enemy: foe });
    assert!(!defenders.is_empty(), "no one met the riflemen at the fort");
    for id in &defenders {
        assert_eq!(world.squad(*id).unwrap().orders.first(), Some(&Order::Attack { squad: foe }));
    }
    let worth: f32 = defenders.iter().map(|id| ai::worth(&world, world.squad(*id).unwrap())).sum();
    assert!(worth >= ai::worth(&world, world.squad(foe).unwrap()), "the defenders are worth {worth}");

    // On a claim red holds, far from its fort.
    let mut world = a_match(1, false);
    let blue_fort = world.terrain.fort(Team::Blue).pos;
    let claim = world
        .terrain
        .claims
        .iter_mut()
        .min_by(|a, b| a.pos.distance(blue_fort).total_cmp(&b.pos.distance(blue_fort)))
        .unwrap();
    claim.owner = Some(Team::Red);
    let at = claim.pos;
    let foe = world.spawn(Team::Blue, Kind::Pistolero, at);
    to_red_thought(&mut world);
    assert!(!duties_of(&world, Team::Red, Job::Defend { enemy: foe }).is_empty(), "no one came for the claim");

    // A squad far from both is no threat.
    let mut world = a_match(1, false);
    world.spawn(Team::Blue, Kind::Pistolero, vec2(800.0, 120.0));
    to_red_thought(&mut world);
    assert!(world.ai.side(Team::Red).duties.iter().all(|duty| !matches!(duty.job, Job::Defend { .. })));
}

#[test]
fn red_attacks_with_a_group_when_strong_enough_and_not_before() {
    let mut world = a_match(1, false);
    to_red_thought(&mut world);
    assert!(duties_of(&world, Team::Red, Job::Attack).is_empty(), "red attacked with three squads against three");

    let mut world = a_match(1, false);
    let gate = world.terrain.fort(Team::Red).gate() + world.terrain.fort(Team::Red).out() * 50.0;
    for i in 0..4 {
        world.spawn(Team::Red, Kind::Rifleman, gate + vec2(0.0, i as f32 * 20.0 - 30.0));
    }
    to_red_thought(&mut world);
    let attackers = duties_of(&world, Team::Red, Job::Attack);
    assert_eq!(attackers.len(), world.squads_of(Team::Red).count(), "the whole group attacks");
    for id in &attackers {
        let squad = world.squad(*id).unwrap();
        assert_eq!(squad.orders.first(), Some(&Order::Siege { fort: Team::Blue }), "squad {id}");
    }
    // Once on its way it keeps attacking, and turns on blue squads it meets.
    let n = run_until(&mut world, 6000, |w| {
        w.squads_of(Team::Red).any(|squad| matches!(squad.orders.first(), Some(Order::Attack { .. })))
    });
    assert!(n < 6000, "the attackers met no blue squad");
}

#[test]
fn the_computer_stays_out_of_the_other_starts() {
    let mut world = common::world("skirmish");
    steps(&mut world, Input::NONE, 300);
    assert!(!world.ai.side(Team::Red).on);
    assert!(world.squads.iter().all(|squad| squad.orders.is_empty()));
}

#[test]
fn self_play_passes_the_determinism_restore_and_per_step_checks() {
    let mut tuning = Tuning { start: "match".into(), ..Tuning::default() };
    tuning.ai.blue = true;
    let script = Script::parse_inline("wait:2400").expect("a valid script");
    let run = Run::<World>::new(7, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}

/// The cost of a step: `cargo test --test ai step_cost -- --ignored --nocapture`.
/// It reads the clock only to time the steps, never into the game's state.
#[test]
#[ignore]
#[allow(clippy::disallowed_types)]
fn step_cost() {
    for seed in [1, 2, 3] {
        let mut world = a_match(seed, true);
        let (mut total, mut worst, mut most, mut n) = (0.0f64, 0.0f64, 0, 0);
        while world.screen == Screen::Play && n < 30_000 {
            let start = std::time::Instant::now();
            common::step(&mut world, Input::NONE);
            let took = start.elapsed().as_secs_f64() * 1000.0;
            total += took;
            worst = worst.max(took);
            most = most.max(world.squads.iter().map(|squad| squad.men.len()).sum::<usize>());
            n += 1;
        }
        println!(
            "seed {seed}: {n} steps, mean {:.3} ms, worst {:.3} ms, at most {most} men and wagons",
            total / f64::from(n),
            worst
        );
    }
}

#[test]
fn red_sets_stances_by_job_and_a_squad_short_of_men_mends_by_its_fort() {
    let mut world = a_match(1, false);
    let fort = world.terrain.fort(Team::Red);
    let at = fort.gate() + fort.out() * 70.0;
    let foe = world.spawn(Team::Blue, Kind::Rifleman, at);
    to_red_thought(&mut world);
    let defenders = duties_of(&world, Team::Red, Job::Defend { enemy: foe });
    assert!(!defenders.is_empty());
    for duty in &world.ai.side(Team::Red).duties {
        let want = if matches!(duty.job, Job::Claim { .. }) { Stance::Hold } else { Stance::Fight };
        assert_eq!(world.squad(duty.squad).unwrap().stance, want, "{duty:?}");
    }

    // One man left of five, by the fort: it waits there for men, and runs
    // home if shot at.
    let mut world = a_match(1, false);
    let home = stances::home(world.terrain.fort(Team::Red), &world.terrain);
    let id = world.spawn(Team::Red, Kind::Pistolero, home);
    world.squads.iter_mut().find(|squad| squad.id == id).unwrap().men.truncate(1);
    to_red_thought(&mut world);
    let squad = world.squad(id).unwrap();
    assert_eq!(squad.stance, Stance::Retreat);
    assert!(squad.orders.is_empty(), "sent out: {:?}", squad.orders);
    let n = run_until(&mut world, 3000, |w| w.squad(id).is_some_and(|squad| squad.men.len() == 5));
    assert!(n < 3000, "never whole");
    to_red_thought(&mut world);
    to_red_thought(&mut world);
    assert!(!world.squad(id).unwrap().orders.is_empty(), "whole, it goes out again");
}

#[test]
fn an_attacker_by_an_enemy_building_with_no_squad_near_burns_it() {
    let mut world = common::world("base");
    world.squads.clear();
    let gunsmith = buildings::of(&world.terrain, Team::Blue, buildings::Kind::Gunsmith).unwrap().clone();
    let at = world.terrain.nearest_open(gunsmith.pos + vec2(0.0, -60.0));
    let red = world.spawn(Team::Red, Kind::Rifleman, at);
    let side = &mut world.ai.sides[Team::Red.index()];
    side.on = true;
    side.duties = vec![ai::Duty { squad: red, job: Job::Attack }];
    let mut events = Vec::new();
    ai::think(&mut world, Team::Red, &mut events);
    assert_eq!(world.squad(red).unwrap().orders, [Order::Raze { building: gunsmith.id }]);
    // With the gunsmith burnt, it goes on to the fort.
    world.terrain.buildings.iter_mut().find(|b| b.id == gunsmith.id).unwrap().stage = buildings::Stage::Ruin;
    world.terrain.buildings.iter_mut().find(|b| b.id == gunsmith.id).unwrap().hp = 0.0;
    ai::think(&mut world, Team::Red, &mut events);
    assert_eq!(world.squad(red).unwrap().orders, [Order::Siege { fort: Team::Blue }]);
}

#[test]
fn both_minds_think_on_the_same_step_so_neither_sets_out_first() {
    // When blue thought half way between red's thoughts, it recruited, built
    // and set out first in self-play, and won two matches in three; red did as
    // well when it was first.
    let mut world = a_match(1, true);
    let mut first = [None, None];
    for frame in 0..400u32 {
        for event in common::step(&mut world, Input::NONE) {
            if let Event::Recruited { team, .. } = event {
                first[team.index()].get_or_insert(frame);
            }
        }
    }
    assert!(first[0].is_some(), "blue recruited nothing");
    assert_eq!(first[0], first[1], "blue's first recruit and red's");
    // The twin squads stand as twins when they set out.
    common::steps(&mut world, Input::NONE, 120);
    for blue in world.squads_of(Team::Blue) {
        let twin = rts::view::mirror(blue.pos);
        assert!(
            world.squads_of(Team::Red).any(|red| red.pos.distance(twin) < 8.0),
            "no red squad by the twin of blue's at {:?}",
            blue.pos
        );
    }
}

#[test]
fn red_s_formation_and_rally_spots_are_blue_s_twins() {
    use rts::control::spread;
    use rts::squads::slot;
    let world = a_match(1, false);
    for n in 1..=6 {
        for i in 0..n {
            assert_eq!(slot(i, n, 7.0, Team::Red), -slot(i, n, 7.0, Team::Blue), "man {i} of {n}");
        }
    }
    let gate = world.terrain.fort(Team::Blue).gate() + vec2(36.0, 0.0);
    let blue = spread(gate, 9, Team::Blue, &world.terrain);
    let red = spread(rts::view::mirror(gate), 9, Team::Red, &world.terrain);
    for (b, r) in blue.iter().zip(&red) {
        assert!(world.terrain.open(*b), "{b:?} is not open");
        assert_eq!(*r, rts::view::mirror(*b), "red's spot and the twin of blue's");
    }
}
