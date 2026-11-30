//! Wagons: the gun wagon fires on the move, the Gatling's burst is strong
//! against men, small arms do little to a wagon and TNT much; a wagon turns the
//! way it rolls and to what it fires at, raises dust, leaves a wreck, and is
//! recruited from the panel.

mod common;

use common::{click, run_until, steps};
use engine::prelude::*;
use rts::hud::{self, Action};
use rts::squads::{Kind, Order, Team};
use rts::tnt::{self, Stick};
use rts::wagons;
use rts::{Event, Tuning, World};

/// The open stretch of ground of the `wagons` start.
const OPEN: Vec2 = vec2(568.0, 728.0);

/// The id of the first squad of `team` and `kind`.
fn first(world: &World, team: Team, kind: Kind) -> u32 {
    world.squads_of(team).find(|squad| squad.kind == kind).map(|squad| squad.id).expect("a squad of that kind")
}

/// A world with only the `wagons` start's terrain, and no squads.
fn empty() -> World {
    let mut world = common::world("wagons");
    world.squads.clear();
    world
}

fn shots_by(events: &[Event], id: u32) -> usize {
    events.iter().filter(|event| matches!(event, Event::Shot { squad, .. } if *squad == id)).count()
}

#[test]
fn the_gun_wagon_fires_on_the_move_and_riflemen_do_not() {
    let mut world = common::world("wagons");
    let gatling = first(&world, Team::Blue, Kind::Gatling);
    world.squads.retain(|squad| squad.id != gatling);
    let gunner = first(&world, Team::Blue, Kind::Gunner);
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN + vec2(-50.0, 30.0));
    // Both drive south past the red squads, in range of them all the way.
    for (id, to) in [(gunner, OPEN + vec2(-10.0, 110.0)), (rifles, OPEN + vec2(-30.0, 110.0))] {
        world.squads.iter_mut().find(|squad| squad.id == id).unwrap().order(Order::Move { to }, false);
    }
    let (mut rolling, mut walking) = (0, 0);
    for _ in 0..150 {
        let events = common::step(&mut world, Input::NONE);
        world.check_invariants().unwrap();
        if world.squad(gunner).is_some_and(|squad| squad.moving) {
            rolling += shots_by(&events, gunner);
        }
        if world.squad(rifles).is_some_and(|squad| squad.moving) {
            walking += shots_by(&events, rifles);
        }
    }
    assert!(world.squad(rifles).unwrap().moving, "the riflemen are still walking");
    assert!(rolling >= 3, "the gun wagon fired {rolling} shots while it rolled");
    assert_eq!(walking, 0, "the riflemen fired while they walked");
}

#[test]
fn the_gun_wagon_keeps_away_from_the_squad_it_attacks_and_fires_as_it_goes() {
    let mut world = empty();
    let gunner = world.spawn(Team::Blue, Kind::Gunner, OPEN + vec2(-40.0, 0.0));
    let pistols = world.spawn(Team::Red, Kind::Pistolero, OPEN + vec2(40.0, 0.0));
    world.squads.iter_mut().find(|squad| squad.id == gunner).unwrap().order(Order::Attack { squad: pistols }, false);
    // The pistoleros chase it, the player's order.
    world.squads.iter_mut().find(|squad| squad.id == pistols).unwrap().order(Order::Attack { squad: gunner }, false);
    let range = world.tuning.squads.of(Kind::Gunner).range;
    let reach = world.tuning.squads.of(Kind::Pistolero).range;
    let (mut nearest, mut shots, mut backing) = (f32::INFINITY, 0, 0);
    for n in 0..600 {
        let events = common::step(&mut world, Input::NONE);
        world.check_invariants().unwrap();
        shots += shots_by(&events, gunner);
        let (Some(wagon), Some(foe)) = (world.squad(gunner), world.squad(pistols)) else { break };
        let d = foe.distance_to(wagon.pos);
        // Once it has had time to start off, the pistoleros never reach it.
        if n > 60 {
            nearest = nearest.min(d);
        }
        if wagon.moving && d < range * 0.7 {
            backing += 1;
        }
    }
    assert!(nearest > reach, "the pistoleros came within {nearest:.0} of the wagon, their reach {reach}");
    assert!(backing > 60, "the wagon backed off on {backing} steps");
    assert!(shots >= 10, "the wagon fired {shots} shots");
    assert!(world.squad(gunner).is_some_and(|wagon| wagon.men[0].hp == world.tuning.squads.of(Kind::Gunner).hp));
}

#[test]
fn a_fire_is_a_burst_of_shots_gap_steps_apart_then_the_reload() {
    let mut world = empty();
    let gatling = world.spawn(Team::Blue, Kind::Gatling, OPEN);
    world.spawn(Team::Red, Kind::Rifleman, OPEN + vec2(70.0, 0.0));
    let mut ticks = Vec::new();
    for _ in 0..240 {
        let events = common::step(&mut world, Input::NONE);
        if shots_by(&events, gatling) > 0 {
            ticks.push(world.clock);
        }
    }
    let kt = world.tuning.squads.gatling.clone();
    let shots = kt.shots as usize;
    assert!(ticks.len() > shots, "{} shots in 4 s", ticks.len());
    let gaps: Vec<u32> = ticks.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(gaps[..shots - 1], vec![kt.gap; shots - 1], "the burst: {ticks:?}");
    assert!(gaps[shots - 1] >= kt.reload, "the reload after the burst: {ticks:?}");
}

#[test]
fn the_gatling_beats_infantry_faster_than_riflemen_of_its_cost() {
    // The steps blue takes to finish a red rifle squad 80 off, in the range
    // of both, and what is left of blue's hit points as a share.
    let duel = |blue: &[Kind]| {
        let mut world = empty();
        let red = world.spawn(Team::Red, Kind::Rifleman, OPEN + vec2(40.0, 0.0));
        for (i, kind) in blue.iter().enumerate() {
            world.spawn(Team::Blue, *kind, OPEN + vec2(-40.0, i as f32 * 30.0 - 15.0 * (blue.len() - 1) as f32));
        }
        let full: f32 = world.squads_of(Team::Blue).map(|squad| squad.men.len() as f32).sum::<f32>();
        let n = run_until(&mut world, 4000, |w| w.squad(red).is_none());
        let left: f32 = world
            .squads_of(Team::Blue)
            .map(|squad| squad.men.iter().map(|man| man.hp / world.tuning.squads.of(squad.kind).hp).sum::<f32>())
            .sum();
        (n, left / full)
    };
    let (gatling, kept) = duel(&[Kind::Gatling]);
    let (rifles, _) = duel(&[Kind::Rifleman, Kind::Rifleman]);
    assert!(gatling < 4000, "the Gatling did not finish the riflemen");
    assert!(gatling < rifles, "the Gatling took {gatling} steps, two squads of riflemen {rifles}");
    assert!(kept > 0.8, "the Gatling kept {kept} of its hit points");
}

#[test]
fn small_arms_do_a_wagon_little_and_tnt_much() {
    // A wagon's share of a shot.
    let tuning = Tuning::default();
    assert!(tuning.squads.gunner.small_arms < 0.5 && tuning.squads.gatling.small_arms < 0.5);
    assert_eq!(tuning.squads.rifleman.small_arms, 1.0);

    // A blast 10 off the middle of a wagon takes `wagon` times a man's share,
    // from the wagon's edge.
    let mut world = empty();
    let id = world.spawn(Team::Blue, Kind::Gatling, OPEN);
    let man = world.spawn(Team::Blue, Kind::Pistolero, OPEN + vec2(0.0, 60.0));
    let at = OPEN + vec2(10.0, 0.0);
    let man_at = world.squad(man).unwrap().men[0].pos + vec2(10.0, 0.0);
    let mut events = Vec::new();
    let tt = world.tuning.tnt.clone();
    tnt::blast(&mut world.squads, &mut world.terrain, &tt, at, 3.0, &mut events);
    tnt::blast(&mut world.squads, &mut world.terrain, &tt, man_at, 3.0, &mut events);
    let wagon_lost = world.tuning.squads.gatling.hp - world.squad(id).unwrap().men[0].hp;
    let man_lost = world.tuning.squads.pistolero.hp - world.squad(man).unwrap().men[0].hp;
    let reach = Kind::Gatling.reach();
    assert!((wagon_lost - 3.0 * tt.wagon * tt.falloff(10.0 - reach)).abs() < 1e-3, "{wagon_lost}");
    assert!((man_lost - 3.0 * tt.falloff(10.0)).abs() < 1e-3, "{man_lost}");

    // A squad of dynamiters wrecks a wagon that does not fire back more than
    // three times as fast as a squad of riflemen.
    let wreck = |kind: Kind| {
        let mut world = empty();
        world.tuning.squads.gatling.range = 0.0;
        let wagon = world.spawn(Team::Red, Kind::Gatling, OPEN + vec2(60.0, 0.0));
        world.spawn(Team::Blue, kind, OPEN);
        run_until(&mut world, 12000, |w| w.squad(wagon).is_none())
    };
    let (rifles, tnt) = (wreck(Kind::Rifleman), wreck(Kind::Dynamiter));
    assert!(tnt * 3 < rifles, "TNT wrecked it in {tnt} steps, rifles in {rifles}");
}

#[test]
fn a_wagon_turns_the_way_it_rolls_and_raises_dust() {
    let mut world = common::world("wagons");
    let id = first(&world, Team::Blue, Kind::Gatling);
    let turn = world.tuning.squads.wagon_turn / 60.0;
    let to = world.squad(id).unwrap().pos + vec2(0.0, 100.0);
    world.squads.iter_mut().find(|squad| squad.id == id).unwrap().order(Order::Move { to }, false);
    let heading = |world: &World| world.squad(id).unwrap().men[0].heading;
    assert_eq!(heading(&world), 0.0);
    let mut before = heading(&world);
    for _ in 0..90 {
        common::step(&mut world, Input::NONE);
        let now = heading(&world);
        assert!((now - before).abs() <= turn + 1e-4, "it turned {} in a step", now - before);
        before = now;
    }
    assert!((heading(&world) - std::f32::consts::FRAC_PI_2).abs() < 0.05, "it heads {}", heading(&world));
    assert!(!world.wagons.dust.is_empty(), "no dust behind a rolling wagon");

    let mut list = DrawList::new();
    world.draw(&mut list);
    let drawn: Vec<(&str, u32, bool)> = list
        .commands()
        .iter()
        .filter(|command| command.tag.as_ref().is_some_and(|tag| tag.kind == "blue" && tag.id == id))
        .filter_map(|command| match &command.op {
            Op::Sprite { name, frame, flip_x, .. } => Some((*name, *frame, *flip_x)),
            _ => None,
        })
        .collect();
    assert_eq!(drawn.len(), 1, "{drawn:?}");
    let (name, frame, flip) = drawn[0];
    assert_eq!(name, "gatling_blue");
    assert!((1..=3).contains(&frame), "the wheels turn: frame {frame}");
    assert_eq!(flip, wagons::faces_left(heading(&world)));
    assert!(!wagons::faces_left(0.0) && wagons::faces_left(3.0) && wagons::faces_left(-2.0));

    let n = run_until(&mut world, 600, |w| w.squad(id).is_some_and(|squad| squad.orders.is_empty()) && w.wagons.dust.is_empty());
    assert!(n < 600, "the dust settled after it stopped");
}

#[test]
fn a_standing_wagon_turns_to_what_it_fires_at() {
    let mut world = empty();
    let id = world.spawn(Team::Blue, Kind::Gatling, OPEN);
    world.spawn(Team::Red, Kind::Pistolero, OPEN + vec2(0.0, -80.0));
    steps(&mut world, Input::NONE, 60);
    let heading = world.squad(id).unwrap().men[0].heading;
    assert!((heading + std::f32::consts::FRAC_PI_2).abs() < 0.1, "it heads {heading}, not north");
}

#[test]
fn a_wagon_that_falls_leaves_a_wreck() {
    let mut world = empty();
    let id = world.spawn(Team::Blue, Kind::Gunner, OPEN);
    world.squads.iter_mut().find(|squad| squad.id == id).unwrap().men[0].heading = 1.0;
    let at = OPEN;
    let tick = world.clock;
    world.combat.tnt.sticks.push(Stick {
        team: Team::Red,
        squad: 0,
        from: at,
        to: at,
        damage: 100.0,
        thrown: tick,
        lands: tick,
        blows: tick + 1,
        peak: 4.0,
    });
    let events = common::step(&mut world, Input::NONE);
    world.check_invariants().unwrap();
    assert!(world.squad(id).is_none());
    assert!(events.contains(&Event::SquadLost { squad: id, team: Team::Blue }), "{events:?}");
    let wreck = world.combat.fallen.iter().find(|fallen| fallen.kind == Kind::Gunner).expect("a wreck");
    assert_eq!(wreck.heading, 1.0);
    let mut list = DrawList::new();
    world.draw(&mut list);
    let wrecks = list
        .commands()
        .iter()
        .filter(|command| command.tag.as_ref().is_some_and(|tag| tag.kind == "fallen"))
        .filter(|command| matches!(&command.op, Op::Sprite { name: "gunner_blue", frame: 5, flip_x: false, angle, .. } if *angle == 0.0))
        .count();
    assert_eq!(wrecks, 1);
}

#[test]
fn wagons_are_recruited_from_the_panel_and_shown_by_their_hit_points() {
    let mut world = common::world("match");
    let money = world.economy.money(Team::Blue);
    let locked = |world: &rts::World, kind| hud::button(world, 0, Action::Recruit { kind }).label;
    assert_eq!((locked(&world, Kind::Gunner), locked(&world, Kind::Gatling)), ("LIV".into(), "L+G".into()));
    let bt = world.tuning.buildings.clone();
    for kind in [rts::buildings::Kind::Livery, rts::buildings::Kind::Gunsmith] {
        rts::buildings::raise(&mut world.terrain, Team::Blue, kind, &bt);
    }
    let gunner = hud::button(&world, 0, Action::Recruit { kind: Kind::Gunner });
    let gatling = hud::button(&world, 0, Action::Recruit { kind: Kind::Gatling });
    assert_eq!((gunner.label.as_str(), gatling.label.as_str()), ("200", "260"));
    assert_eq!(gunner.enabled, money >= 200);
    assert_eq!(gatling.enabled, money >= 260);
    world.economy.money[0] = 500;
    let button = hud::button(&world, 0, Action::Recruit { kind: Kind::Gunner });
    let c = button.rect.center();
    let mut events = click(&mut world, (c.x as i32, c.y as i32), false);
    assert_eq!(world.economy.money(Team::Blue), 300);
    events.extend(common::trained(&mut world));
    let Some(Event::Recruited { squad: id, kind: Kind::Gunner, .. }) =
        events.iter().find(|event| matches!(event, Event::Recruited { team: Team::Blue, .. }))
    else {
        panic!("no gun wagon recruited: {events:?}")
    };
    let id = *id;
    let squad = world.squad(id).unwrap();
    let hp = world.tuning.squads.gunner.hp;
    assert_eq!((squad.men.len(), squad.men[0].hp), (1, hp));
    let n = run_until(&mut world, 300, |w| w.squad(id).is_some_and(|squad| squad.orders.is_empty()));
    assert!(n < 300, "the wagon rolled out of the gate");

    world.controls[0].selected = vec![id];
    let mut list = DrawList::new();
    world.draw(&mut list);
    let texts: Vec<&str> = list
        .commands()
        .iter()
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"Gun wagon") && texts.contains(&format!("{hp}/{hp} hp").as_str()), "{texts:?}");
}

#[test]
fn wagons_pass_the_determinism_restore_and_per_step_checks() {
    let tuning = Tuning { start: "wagons".into(), ..Tuning::default() };
    let script = Script::parse_inline("wait:600").expect("a valid script");
    let run = Run::<World>::new(5, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}
