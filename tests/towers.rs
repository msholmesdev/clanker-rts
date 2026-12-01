//! Lookout towers and the supply wagon: a tower built in the field stands on
//! posts over open ground, fires at its foes' squads while it has shots and
//! falls silent when it has none; a supply wagon hauls shots to it from the
//! fort, loading for money, and takes no claim.

mod common;

use common::{click_on, place, right_at, run_until, step, steps};
use engine::prelude::*;
use rts::buildings::{self, Building, Stage};
use rts::squads::{Kind, Order, Team};
use rts::works::Work;
use rts::{Event, World};

/// An open stretch of ground, south-west of the middle.
const OPEN: Vec2 = vec2(568.0, 728.0);

fn open_world() -> World {
    let mut world = common::world("path");
    world.squads.clear();
    world.economy.money[Team::Blue.index()] = 1000;
    world.controls[0].camera = rts::view::centered_on(OPEN);
    world
}

/// A tower of `team`'s standing at `at` with `ammo` shots; its id.
fn tower(world: &mut World, team: Team, at: Vec2, ammo: u32) -> u32 {
    let id = world.ids.next_id();
    let hp = world.tuning.works.tower_hp;
    world.terrain.buildings.push(Building {
        id,
        team,
        kind: buildings::Kind::Tower,
        pos: at,
        hp,
        stage: Stage::Standing,
        claim: None,
        bought: Vec::new(),
        ammo,
        reload: 0,
    });
    id
}

fn of(world: &World, id: u32) -> Option<&Building> {
    world.terrain.buildings.iter().find(|b| b.id == id)
}

#[test]
fn squads_build_a_tower_with_the_gunsmith_on_open_ground_men_walk_under() {
    let mut world = open_world();
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN);
    assert!(!place(&mut world, Team::Blue, Work::Tower, OPEN + vec2(40.0, 0.0), &[rifles]), "no gunsmith");
    let bt = world.tuning.buildings.clone();
    buildings::raise(&mut world.terrain, Team::Blue, buildings::Kind::Gunsmith, &bt);
    let money = world.economy.money(Team::Blue);
    assert!(place(&mut world, Team::Blue, Work::Tower, OPEN + vec2(40.0, 0.0), &[rifles]));
    assert_eq!(world.economy.money(Team::Blue), money - world.tuning.works.tower);
    let steps = run_until(&mut world, 2400, |world| world.works.sites.is_empty());
    assert!(steps < 2400 && steps >= world.tuning.works.tower_steps, "{steps}");
    let tower = world.terrain.buildings.iter().find(|b| b.kind == buildings::Kind::Tower).expect("the tower").clone();
    assert_eq!(tower.stage, Stage::Standing);
    assert_eq!(tower.ammo, world.tuning.works.tower_shots);
    assert_eq!(tower.hp, world.tuning.works.tower_hp);
    assert!(world.terrain.open(tower.pos), "it stands on posts: its ground stays open");
    // Not one of the fort's buildings, nor a shop.
    assert!(buildings::of(&world.terrain, Team::Blue, buildings::Kind::Tower).is_none());
    assert!(rts::control::shop_at(&world.terrain, tower.pos, Team::Blue).is_none());
    assert!(!rts::control::base_at(&world.terrain, tower.pos, Team::Blue));
    // Men walk straight through under it.
    if let Some(squad) = world.squads.iter_mut().find(|s| s.id == rifles) {
        squad.order(Order::Move { to: tower.pos + vec2(40.0, 0.0) }, false);
    }
    let n = run_until(&mut world, 600, |world| world.squad(rifles).is_some_and(|s| s.pos.x > tower.pos.x + 39.0));
    assert!(n < 600);
    // No second tower of the alliance within `tower_apart`.
    let near = tower.pos + vec2(world.tuning.works.tower_apart - 20.0, 0.0);
    assert!(!place(&mut world, Team::Blue, Work::Tower, near, &[rifles]));
}

#[test]
fn a_tower_fires_at_a_foe_in_range_runs_dry_and_falls_silent() {
    let mut world = open_world();
    let id = tower(&mut world, Team::Blue, OPEN, 3);
    let range = world.tuning.works.tower_range;
    let red = world.spawn(Team::Red, Kind::Gatling, OPEN + vec2(range + 30.0, 0.0));
    let events = steps(&mut world, Input::NONE, 120);
    assert!(!events.iter().any(|e| matches!(e, Event::TowerShot { .. })), "out of range");
    world.squads.iter_mut().for_each(|s| {
        s.pos = OPEN + vec2(range - 20.0, 0.0);
        s.post = Some(s.pos);
    });
    world.squads.iter_mut().for_each(|s| s.men.iter_mut().for_each(|m| m.pos = OPEN + vec2(range - 20.0, 0.0)));
    let mut events = Vec::new();
    let mut pinged = false;
    for _ in 0..400 {
        let now = step(&mut world, Input::NONE);
        if now.iter().any(|e| matches!(e, Event::TowerDry { .. })) {
            pinged = world.combat.pings.iter().any(|ping| ping.team == Team::Blue);
            let alarmed = world.squad(red).is_some_and(|s| s.alarm > 0);
            assert!(alarmed, "the Gatling knows it is shot at");
        }
        events.extend(now);
    }
    let shots = events.iter().filter(|e| matches!(e, Event::TowerShot { building, .. } if *building == id)).count();
    assert_eq!(shots, 3, "its three shots and no more");
    assert!(events.iter().any(|e| matches!(e, Event::TowerDry { building, team: Team::Blue } if *building == id)));
    assert_eq!(of(&world, id).map(|b| b.ammo), Some(0));
    assert!(pinged, "its side is told on its minimap");
}

#[test]
fn a_tower_is_a_building_its_foes_fire_at_and_its_ruin_goes() {
    let mut world = open_world();
    let id = tower(&mut world, Team::Red, OPEN, 0);
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN + vec2(-90.0, 0.0));
    // An idle squad in range fires at it, a foe's building up.
    let n = run_until(&mut world, 300, |world| {
        world.squad(rifles).is_some_and(|s| s.target == Some(rts::squads::Target::Building { id }))
    });
    assert!(n < 300);
    if let Some(tower) = world.terrain.buildings.iter_mut().find(|b| b.id == id) {
        tower.hp = 0.1;
    }
    let mut events = Vec::new();
    for _ in 0..600 {
        events.extend(step(&mut world, Input::NONE));
        if of(&world, id).is_none() {
            break;
        }
    }
    assert!(events.iter().any(|e| matches!(e, Event::BuildingLost { building, .. } if *building == id)));
    assert!(of(&world, id).is_none(), "a tower's ruin goes: it had no lot");
}

#[test]
fn a_supply_wagon_fills_its_tower_goes_home_empty_loads_for_money_and_returns() {
    let mut world = open_world();
    let bt = world.tuning.buildings.clone();
    buildings::raise(&mut world.terrain, Team::Blue, buildings::Kind::Livery, &bt);
    let wt = world.tuning.works.clone();
    let gate = world.terrain.fort(Team::Blue).gate();
    let at = world.terrain.nearest_open(gate + vec2(120.0, 0.0));
    let id = tower(&mut world, Team::Blue, at, wt.tower_shots - 5);
    let wagon = world.spawn(Team::Blue, Kind::Supply, gate + vec2(20.0, 0.0));
    assert_eq!(world.squad(wagon).map(|s| s.load), Some(wt.supply_most), "it comes out loaded");
    // The wagon carries 6: it gives 5 and goes home with 1 left over.
    if let Some(squad) = world.squads.iter_mut().find(|s| s.id == wagon) {
        squad.load = 6;
    }
    world.controls[0].camera = rts::view::centered_on(at);
    click_on(&mut world, wagon, false);
    right_at(&mut world, at + vec2(0.0, -10.0), false);
    assert_eq!(world.squad(wagon).map(|s| s.orders.clone()), Some(vec![Order::Supply { building: id, home: false }]));
    let n = run_until(&mut world, 1200, |world| of(world, id).is_some_and(|t| t.ammo == wt.tower_shots));
    assert!(n < 1200, "the tower is full after {n} steps");
    assert_eq!(world.squad(wagon).map(|s| s.load), Some(1));
    // Shots spent, it gives the last and goes home.
    if let Some(tower) = world.terrain.buildings.iter_mut().find(|b| b.id == id) {
        tower.ammo = 0;
    }
    let n = run_until(&mut world, 600, |world| {
        world.squad(wagon).is_some_and(|s| s.orders.first() == Some(&Order::Supply { building: id, home: true }))
    });
    assert!(n < 600);
    assert_eq!(of(&world, id).map(|t| t.ammo), Some(1));
    // Home, it loads a shot each `supply_load` steps for `round_cost`, and
    // with the money short of a full load sets out with what it has.
    world.economy.money[Team::Blue.index()] = 30 * wt.round_cost;
    world.tuning.economy.fort = 0;
    let n = run_until(&mut world, 2400, |world| {
        world.squad(wagon).is_some_and(|s| s.orders.first() == Some(&Order::Supply { building: id, home: false }))
    });
    assert!(n < 2400);
    assert_eq!(world.squad(wagon).map(|s| s.load), Some(30), "30 shots for the money there was");
    assert!(world.economy.money(Team::Blue) < wt.round_cost);
    let n = run_until(&mut world, 1200, |world| of(world, id).is_some_and(|t| t.ammo > 1));
    assert!(n < 1200, "it brings them back");
}

#[test]
fn a_supply_wagon_takes_no_claim_and_fires_at_nothing() {
    let mut world = common::world("claim");
    let tower_at = vec2(59.0 * 8.0, 29.0 * 8.0);
    world.squads.clear();
    let wagon = world.spawn(Team::Blue, Kind::Supply, tower_at);
    world.spawn(Team::Red, Kind::Pistolero, tower_at + vec2(40.0, 0.0));
    let mut events = Vec::new();
    for _ in 0..(world.tuning.economy.take_steps + 60) {
        events.extend(step(&mut world, Input::NONE));
    }
    assert!(!events.iter().any(|e| matches!(e, Event::ClaimTaken { team: Team::Blue, .. })));
    assert!(world.terrain.claims.iter().all(|claim| claim.taker != Some(Team::Blue)));
    assert!(!events.iter().any(|e| matches!(e, Event::Shot { squad, .. } if *squad == wagon)));
    assert_eq!(rts::ai::worth(&world, world.squad(wagon).expect("the wagon")), 0.0, "worth nothing to the computer");
}

#[test]
fn the_works_page_has_the_tower_and_the_supply_wagon() {
    let mut world = common::world("works");
    let rifles = common::ids(&world, Team::Blue)[1];
    click_on(&mut world, rifles, false);
    common::press(&mut world, rts::hud::Action::Works);
    let buttons = rts::hud::buttons(&world, 0);
    let actions: Vec<_> = buttons.iter().map(|b| b.action).collect();
    for work in Work::ALL {
        assert!(actions.contains(&rts::hud::Action::Place { work }), "{work:?}");
    }
    let supply = rts::hud::button(&world, 0, rts::hud::Action::Recruit { kind: Kind::Supply });
    assert!(supply.enabled, "the livery stands and blue has the money");
    let tip = rts::tooltips::of(&world, 0, &supply).text().join("\n");
    assert!(tip.contains("Supply wagon") && tip.contains("tower"), "{tip}");
    let tip = rts::tooltips::of(&world, 0, &rts::hud::button(&world, 0, rts::hud::Action::Place { work: Work::Tower }));
    assert!(tip.text().join("\n").contains("range"), "{:?}", tip.text());
    // The recruit row has the five that fight.
    common::press(&mut world, rts::hud::Action::Works);
    let recruits = rts::hud::buttons(&world, 0).iter().filter(|b| matches!(b.action, rts::hud::Action::Recruit { .. })).count();
    assert_eq!(recruits, Kind::ARMED.len());
}
