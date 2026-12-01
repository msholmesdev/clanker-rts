//! Buildings at the forts: a click on the fort shows the build buttons, a
//! building goes up for its cost over `build_steps`, unlocks kinds of squad,
//! burns when shot or blown to nothing, a powder house blowing as it does, and
//! can be built again; the saloon makes recruits cheaper and men quicker.

mod common;

use common::{click, drag, run_until, screen, steps};
use engine::prelude::*;
use rts::buildings::{self, Kind, Stage};
use rts::hud::{self, Action, Button};
use rts::squads::{self, Order, Target, Team};
use rts::{Event, Tuning, World, economy, view};

fn press(world: &mut World, button: &Button) -> Vec<Event> {
    let c = button.rect.center();
    click(world, (c.x as i32, c.y as i32), false)
}

fn building(world: &World, team: Team, kind: Kind) -> buildings::Building {
    buildings::of(&world.terrain, team, kind).expect("every fort has a lot of each kind").clone()
}

fn is_build(button: &Button) -> bool {
    matches!(button.action, Action::Build { .. })
}

#[test]
fn every_fort_has_a_lot_of_each_kind_on_solid_ground_by_it() {
    let world = common::world("match");
    for team in [Team::Blue, Team::Red] {
        let fort = world.terrain.fort(team);
        for kind in Kind::FORT {
            let lot = building(&world, team, kind);
            assert_eq!(lot.stage, Stage::Lot);
            assert!(fort.distance_to(lot.pos) < 80.0, "{team:?}'s {} is {} off", kind.name(), fort.distance_to(lot.pos));
            assert!(!world.terrain.open(lot.pos) && !world.terrain.open(lot.rect().pos() + vec2(1.0, 1.0)));
            // Red's lots are blue's turned about the middle of the map.
            if team == Team::Red {
                assert!(building(&world, Team::Blue, kind).pos.distance(view::mirror(lot.pos)) < 0.5);
            }
        }
    }
    // Squads walk round them: from north of blue's north lots to south of them.
    let gunsmith = building(&world, Team::Blue, Kind::Gunsmith).pos;
    let path = world.terrain.path(gunsmith + vec2(0.0, -30.0), gunsmith + vec2(0.0, 30.0));
    assert!(path.len() >= 2, "round the lot: {path:?}");
}

#[test]
fn a_click_on_the_fort_shows_the_build_buttons_and_a_building_goes_up_for_its_cost() {
    let mut world = common::world("match");
    let bt = world.tuning.buildings.clone();
    assert!(!hud::buttons(&world, 0).iter().any(is_build), "no build buttons with nothing selected");
    // A click on one of its lots selects the fort.
    let lot = building(&world, Team::Blue, Kind::Saloon).pos;
    let p = screen(&world, lot);
    click(&mut world, p, false);
    assert!(world.controls[0].fort && world.controls[0].selected.is_empty());
    let builds: Vec<Button> = hud::buttons(&world, 0).into_iter().filter(is_build).collect();
    assert_eq!(builds.len(), 4);
    for pair in builds.windows(2) {
        assert!(pair[0].rect.right() < pair[1].rect.x, "{builds:?}");
    }
    let money = world.economy.money(Team::Blue);
    let button = hud::button(&world, 0, Action::Build { building: Kind::Gunsmith });
    assert!(button.enabled && button.label == bt.gunsmith.to_string(), "{button:?}");
    let events = press(&mut world, &button);
    assert!(
        events.iter().any(|e| matches!(e, Event::BuildStarted { team: Team::Blue, kind: Kind::Gunsmith, .. })),
        "{events:?}"
    );
    assert_eq!(world.economy.money(Team::Blue), money - bt.gunsmith);
    assert_eq!(World::sound(&Event::Built { building: 0, team: Team::Blue, kind: Kind::Gunsmith }), Some("hammer"));
    let rising = building(&world, Team::Blue, Kind::Gunsmith);
    assert!(matches!(rising.stage, Stage::Rising { .. }) && rising.hp < bt.hp / 5.0, "{rising:?}");
    let button = hud::button(&world, 0, Action::Build { building: Kind::Gunsmith });
    assert!(!button.enabled && button.label.ends_with('%'), "{button:?}");
    // Riflemen wait for it.
    assert_eq!(hud::button(&world, 0, Action::Recruit { kind: squads::Kind::Rifleman }).label, "GUN");

    let n = run_until(&mut world, bt.build_steps + 10, |w| buildings::standing(&w.terrain, Team::Blue, Kind::Gunsmith));
    assert!(n + 2 >= bt.build_steps && n <= bt.build_steps, "up in {n} steps");
    assert_eq!(building(&world, Team::Blue, Kind::Gunsmith).hp, bt.hp);
    assert_eq!(hud::button(&world, 0, Action::Build { building: Kind::Gunsmith }).label, "OK");
    let rifle = hud::button(&world, 0, Action::Recruit { kind: squads::Kind::Rifleman });
    assert_eq!(rifle.label, world.tuning.squads.rifleman.cost.to_string());

    // A box dragged elsewhere puts the fort away, and its buttons.
    drag(&mut world, (300, 40), (340, 80), false);
    assert!(!world.controls[0].fort);
    assert!(!hud::buttons(&world, 0).iter().any(is_build));
}

#[test]
fn each_kind_needs_its_buildings_the_gatling_both() {
    let mut world = common::world("match");
    world.economy.money = [5000, 0, 0, 0];
    let mut events = Vec::new();
    let mut recruits = |world: &mut World, kind| economy::recruit(world, Team::Blue, kind, &mut events);
    for kind in [squads::Kind::Rifleman, squads::Kind::Dynamiter, squads::Kind::Gunner, squads::Kind::Gatling] {
        assert!(!recruits(&mut world, kind), "{kind:?} with no buildings");
        assert!(!hud::button(&world, 0, Action::Recruit { kind }).enabled);
    }
    assert!(recruits(&mut world, squads::Kind::Pistolero), "pistoleros come from the fort");
    let bt = world.tuning.buildings.clone();
    buildings::raise(&mut world.terrain, Team::Blue, Kind::Gunsmith, &bt);
    assert!(recruits(&mut world, squads::Kind::Rifleman));
    assert_eq!(hud::button(&world, 0, Action::Recruit { kind: squads::Kind::Gatling }).label, "LIV");
    assert!(!recruits(&mut world, squads::Kind::Gatling), "the Gatling needs the livery too");
    buildings::raise(&mut world.terrain, Team::Blue, Kind::Livery, &bt);
    assert!(recruits(&mut world, squads::Kind::Gunner) && recruits(&mut world, squads::Kind::Gatling));
    assert!(!recruits(&mut world, squads::Kind::Dynamiter));
    buildings::raise(&mut world.terrain, Team::Blue, Kind::PowderHouse, &bt);
    assert!(recruits(&mut world, squads::Kind::Dynamiter));
    // Red's buildings are red's alone.
    assert!(!buildings::unlocked(&world.terrain, Team::Red, squads::Kind::Rifleman));
}

#[test]
fn a_building_shot_to_nothing_burns_locks_its_kinds_again_and_can_be_built_again() {
    let mut world = common::world("base");
    world.squads.retain(|squad| squad.team == Team::Red);
    let gunsmith = building(&world, Team::Blue, Kind::Gunsmith);
    assert!(buildings::unlocked(&world.terrain, Team::Blue, squads::Kind::Rifleman));
    // Red riflemen north of it, in range of it and not of the fort.
    let at = world.terrain.nearest_open(gunsmith.pos + vec2(0.0, -75.0));
    let red = world.spawn(Team::Red, squads::Kind::Rifleman, at);
    world.terrain.buildings.iter_mut().find(|b| b.id == gunsmith.id).unwrap().hp = 12.0;
    let mut events = Vec::new();
    let mut fired_at = false;
    for _ in 0..1200 {
        events.extend(common::step(&mut world, Input::NONE));
        world.check_invariants().unwrap();
        fired_at |= world.squad(red).unwrap().target == Some(Target::Building { id: gunsmith.id });
        if building(&world, Team::Blue, Kind::Gunsmith).stage == Stage::Ruin {
            break;
        }
    }
    assert!(fired_at, "the riflemen never fired at it");
    assert_eq!(building(&world, Team::Blue, Kind::Gunsmith).stage, Stage::Ruin);
    assert_eq!(
        events.iter().filter(|e| matches!(e, Event::BuildingLost { team: Team::Blue, kind: Kind::Gunsmith, .. })).count(),
        1
    );
    assert!(!buildings::unlocked(&world.terrain, Team::Blue, squads::Kind::Rifleman), "riflemen locked again");
    assert!(!world.terrain.open(gunsmith.pos), "the ruin is solid");
    // The riflemen stop firing at a ruin.
    common::steps(&mut world, Input::NONE, 120);
    assert_eq!(world.squad(red).unwrap().target, None);
    // It smoulders, and can be built again.
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("smoke").any(|c| c.tag.is_some_and(|t| t.id == gunsmith.id)));
    world.economy.money[0] = 1000;
    assert!(buildings::can_build(&world, Team::Blue, Kind::Gunsmith));
    let mut events = Vec::new();
    assert!(buildings::build(&mut world, Team::Blue, Kind::Gunsmith, &mut events));
}

#[test]
fn a_right_click_on_an_enemy_building_sends_the_selected_to_burn_it() {
    let mut world = common::world("base");
    let saloon = building(&world, Team::Red, Kind::Saloon);
    // Blue riflemen west of red's saloon, out of range of it and of red's fort.
    let at = world.terrain.nearest_open(saloon.pos + vec2(-150.0, 0.0));
    let blue = world.spawn(Team::Blue, squads::Kind::Rifleman, at);
    world.controls[0].selected = vec![blue];
    world.check_invariants().expect("the riflemen stand on open ground");
    world.controls[0].camera = view::centered_on(saloon.pos + vec2(-60.0, 0.0));
    let events = common::right_at(&mut world, saloon.pos, false);
    assert!(events.contains(&Event::Ordered { squads: 1, attack: true }), "{events:?}");
    assert_eq!(world.squad(blue).unwrap().orders, [Order::Raze { building: saloon.id }]);
    let range = world.tuning.squads.rifleman.range;
    let n = run_until(&mut world, 900, |w| w.squad(blue).unwrap().target == Some(Target::Building { id: saloon.id }));
    assert!(n < 900, "it never fired at the saloon");
    let d = saloon.distance_to(world.squad(blue).unwrap().pos);
    assert!(d <= range && d > range * 0.5, "it stood {d} off");
    steps(&mut world, Input::NONE, 300);
    assert!(building(&world, Team::Red, Kind::Saloon).hp < saloon.hp, "the saloon took no damage");
}

#[test]
fn a_powder_house_that_burns_blows_and_hurts_what_is_by_it() {
    let mut world = common::world("base");
    let bt = world.tuning.buildings.clone();
    let powder = building(&world, Team::Red, Kind::PowderHouse);
    let at = world.terrain.nearest_open(powder.pos + vec2(0.0, -20.0));
    let blue = world.spawn(Team::Blue, squads::Kind::Pistolero, at);
    let hp: f32 = world.squad(blue).unwrap().men.iter().map(|man| man.hp).sum();
    world.terrain.buildings.iter_mut().find(|b| b.id == powder.id).unwrap().hp = 0.0;
    let mut events = Vec::new();
    for _ in 0..60 {
        events.extend(common::step(&mut world, Input::NONE));
        world.check_invariants().unwrap();
    }
    assert!(events.iter().any(|e| matches!(e, Event::BuildingLost { team: Team::Red, kind: Kind::PowderHouse, .. })));
    let blasts: Vec<Vec2> = events
        .iter()
        .filter_map(|e| match e {
            Event::Blast { team: Team::Red, x, y } => Some(vec2(*x as f32, *y as f32)),
            _ => None,
        })
        .collect();
    assert_eq!(blasts.len(), bt.powder_sticks as usize);
    assert!(blasts.iter().all(|b| b.distance(powder.pos) < 16.0), "{blasts:?}");
    let left: f32 = world.squad(blue).map_or(0.0, |squad| squad.men.iter().map(|man| man.hp).sum());
    assert!(left < hp, "the pistoleros by it were not hurt");
}

#[test]
fn a_saloon_makes_recruits_cheaper_and_men_come_back_quicker() {
    let mut world = common::world("match");
    let bt = world.tuning.buildings.clone();
    let cost = world.tuning.squads.pistolero.cost;
    let mend = world.tuning.forts.mend_every;
    let quick = |world: &mut World| {
        // A man short, by the fort: the steps till he is back.
        let id = common::ids(world, Team::Blue)[0];
        world.squads.iter_mut().find(|squad| squad.id == id).unwrap().men.pop();
        let mut n = 0;
        while n < 1000 && world.squad(id).unwrap().men.len() < 5 {
            common::step(world, Input::NONE);
            n += 1;
        }
        n
    };
    let without = quick(&mut world);
    assert!(without >= mend, "{without}");
    buildings::raise(&mut world.terrain, Team::Blue, Kind::Saloon, &bt);
    let with = quick(&mut world);
    assert!(with <= mend / 2 + 1, "{with} steps with a saloon");
    let cheaper = (cost as f32 * bt.saloon_cost).round() as u32;
    assert_eq!(buildings::recruit_cost(&world, Team::Blue, squads::Kind::Pistolero), cheaper);
    assert_eq!(hud::button(&world, 0, Action::Recruit { kind: squads::Kind::Pistolero }).label, cheaper.to_string());
    let money = world.economy.money(Team::Blue);
    let mut events = Vec::new();
    assert!(economy::recruit(&mut world, Team::Blue, squads::Kind::Pistolero, &mut events));
    assert_eq!(world.economy.money(Team::Blue), money - cheaper);
}

#[test]
fn building_passes_the_determinism_restore_and_per_step_checks() {
    // In the base start, the camera at the left edge: the fort at 88,115 on
    // the screen, the saloon's button the fourth.
    let world = common::world("base");
    let fort = common::screen(&world, world.terrain.fort(Team::Blue).pos);
    let tuning = Tuning { start: "base".into(), ..Tuning::default() };
    let script = format!("mouse_left@{},{} wait:2 mouse_left@187,250 wait:960", fort.0, fort.1);
    let script = Script::parse_inline(&script).expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
    let mut runner = run.runner();
    runner.run_to(run.end());
    assert!(buildings::standing(&runner.state().terrain, Team::Blue, Kind::Saloon), "the saloon went up");
}

#[test]
fn a_building_lost_is_heard_by_both_and_pinged_for_its_side() {
    let mut world = common::world("base");
    let bt = world.tuning.buildings.clone();
    buildings::raise(&mut world.terrain, Team::Blue, Kind::Saloon, &bt);
    let saloon = buildings::of(&world.terrain, Team::Blue, Kind::Saloon).unwrap().clone();
    world.terrain.buildings.iter_mut().find(|b| b.id == saloon.id).unwrap().hp = 0.0;
    let events = common::step(&mut world, Input::NONE);
    let lost = events.iter().find(|e| matches!(e, rts::Event::BuildingLost { .. })).expect("it burnt");
    assert_eq!((World::sound_seat(lost, 0), World::sound_seat(lost, 1)), (Some("collapse"), Some("collapse")));
    let ping = world.combat.pings.iter().find(|p| p.lost).expect("a ping");
    assert!(ping.team == Team::Blue && ping.pos == saloon.pos, "{ping:?}");
}
