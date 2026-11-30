//! Dynamiters and TNT: a stick flies on an arc and blows when its fuse is out;
//! the blast hurts every man, fence, barrel and fort in its radius, less the
//! further out; broken cover gives none; throws are ordered from the panel, by a
//! right-click on an enemy, or made by idle dynamiters on their own.

mod common;

use common::{click, click_on, ids, right_click, right_on, run_until, screen, steps};
use engine::prelude::*;
use rts::hud::{self, Action};
use rts::squads::{Kind, Order, Team};
use rts::tnt::{self, Stick};
use rts::{Event, Tuning, World};

/// An open stretch of ground, south-west of the middle.
const OPEN: Vec2 = vec2(568.0, 728.0);

/// A stick of `damage` that blows on the next step at `at`.
fn lit(world: &mut World, at: Vec2, damage: f32) {
    let tick = world.clock;
    world.combat.tnt.sticks.push(Stick {
        team: Team::Blue,
        squad: 0,
        from: at,
        to: at,
        damage,
        thrown: tick,
        lands: tick,
        blows: tick + 1,
        peak: 4.0,
    });
}

fn thrown(events: &[Event], id: u32) -> usize {
    events.iter().filter(|event| **event == Event::Thrown { squad: id }).count()
}

#[test]
fn a_stick_flies_on_an_arc_and_blows_when_its_fuse_is_out() {
    let tuning = Tuning::default().tnt;
    let mut tnt = tnt::Tnt::default();
    tnt::throw(&mut tnt, Team::Blue, 1, OPEN, OPEN + vec2(66.0, 0.0), 3.0, 100, &tuning);
    let stick = tnt.sticks[0].clone();
    assert_eq!(stick.lands, 100 + 36, "66 pixels at 110 a second");
    assert_eq!(stick.blows, 100 + tuning.fuse);
    let mid = (stick.thrown + stick.lands) / 2;
    assert!(stick.height(mid) > 15.0, "the top of the arc is {}", stick.height(mid));
    assert!((stick.ground(mid).x - (OPEN.x + 33.0)).abs() < 1.0);
    assert_eq!(stick.height(stick.lands), 0.0);
    assert_eq!(stick.ground(stick.blows), stick.to);
}

#[test]
fn a_blast_hurts_every_man_in_its_radius_less_further_out_whatever_his_side() {
    let mut world = common::world("path");
    world.squads.clear();
    // Dynamiters, who fire no shots, and throw nothing among their own men or
    // that blows within the step.
    let blue = world.spawn(Team::Blue, Kind::Dynamiter, OPEN);
    let red = world.spawn(Team::Red, Kind::Dynamiter, OPEN + vec2(16.0, 0.0));
    let far = world.spawn(Team::Red, Kind::Dynamiter, OPEN + vec2(60.0, 0.0));
    let before = world.squads.clone();
    lit(&mut world, OPEN + vec2(4.0, 0.0), 3.0);
    let events = common::step(&mut world, Input::NONE);
    assert!(events.contains(&Event::Blast { team: Team::Blue, x: 572, y: 728 }), "{events:?}");
    assert_eq!(World::sound(&Event::Blast { team: Team::Blue, x: 0, y: 0 }), Some("blast"));

    let t = &world.tuning.tnt;
    let at = OPEN + vec2(4.0, 0.0);
    let mut hurt = 0;
    for id in [blue, red, far] {
        let was = before.iter().find(|squad| squad.id == id).unwrap();
        let now = world.squad(id).unwrap();
        for (man, then) in now.men.iter().zip(&was.men) {
            // Squads at rest do not move in a step: each man is where he was.
            let want = then.hp - 3.0 * t.falloff(then.pos.distance(at));
            assert!((man.hp - want).abs() < 1e-4, "squad {id}: {} for {want}", man.hp);
            hurt += usize::from(man.hp < then.hp);
        }
    }
    assert!(hurt >= 7, "both near squads are hurt, {hurt} men");
    assert!(world.squad(far).unwrap().men.iter().all(|man| man.hp == world.tuning.squads.dynamiter.hp), "out of reach");
    assert_eq!(t.falloff(0.0), 1.0);
    assert!((t.falloff(t.radius) - t.edge).abs() < 1e-6);
    assert_eq!(t.falloff(t.radius + 0.1), 0.0);

    // A crater and bursts, for their time.
    assert_eq!(world.combat.tnt.craters.len(), 1);
    assert_eq!(world.combat.tnt.bursts.len(), 3);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("crater").count(), 1);
    assert!(list.tagged("particle").count() > 20);
    world.squads.clear();
    world.combat.tnt.sticks.clear();
    let crater_for = world.tuning.tnt.crater_for;
    run_until(&mut world, crater_for, |_| false);
    assert!(world.combat.tnt.craters.is_empty() && world.combat.tnt.bursts.is_empty());
}

#[test]
fn a_blast_by_a_fort_hurts_it_by_the_tnt_share_and_can_fell_it() {
    let mut world = common::world("path");
    world.squads.clear();
    let fort = world.terrain.fort(Team::Red).clone();
    let wall = fort.pos + vec2(0.0, 24.0);
    lit(&mut world, wall + vec2(0.0, 5.0), 3.0);
    common::step(&mut world, Input::NONE);
    let t = &world.tuning.tnt;
    let lost = fort.hp - world.terrain.fort(Team::Red).hp;
    assert!((lost - 3.0 * t.fort * t.falloff(5.0)).abs() < 1e-3, "lost {lost}");
    assert_eq!(world.terrain.fort(Team::Blue).hp, world.tuning.forts.hp, "the other fort is far");

    world.terrain.forts.iter_mut().find(|fort| fort.team == Team::Red).unwrap().hp = 1.0;
    lit(&mut world, wall, 3.0);
    let events = common::step(&mut world, Input::NONE);
    assert!(events.contains(&Event::FortDestroyed { team: Team::Red }));
    assert_eq!(world.screen, rts::Screen::Won);
}

#[test]
fn a_blast_breaks_the_fences_in_its_radius_and_they_give_no_cover_after() {
    let mut world = common::world("cover");
    let red = world.squads_of(Team::Red).next().unwrap().pos;
    let blue_men: Vec<Vec2> = world.squads_of(Team::Blue).next().unwrap().men.iter().map(|man| man.pos).collect();
    let tuning = world.tuning.cover.clone();
    for man in &blue_men {
        assert_eq!(world.terrain.cover(*man, red, &tuning), tuning.fence);
    }
    let fence = vec2(47.0 * 8.0, 64.0 * 8.0 + 4.0);
    let standing = |world: &World| world.terrain.cover.iter().filter(|cover| !cover.broken()).count();
    let before = standing(&world);
    let mut events = Vec::new();
    // Two sticks: a fence holds against one.
    let damage = world.tuning.squads.dynamiter.damage;
    for _ in 0..2 {
        lit(&mut world, fence, damage);
        events.extend(common::step(&mut world, Input::NONE));
    }
    let broken: Vec<u32> = events
        .iter()
        .filter_map(|event| match event {
            Event::CoverBroken { cover } => Some(*cover),
            _ => None,
        })
        .collect();
    assert!(broken.len() >= 4, "{broken:?}");
    assert_eq!(standing(&world), before - broken.len(), "the rest stand");
    for id in &broken {
        let cover = world.terrain.cover.iter().find(|cover| cover.id == *id).unwrap();
        assert!(cover.broken() && cover.hp == 0.0 && cover.distance_to(fence) <= world.tuning.tnt.radius);
    }
    for man in &blue_men {
        assert_eq!(world.terrain.cover(*man, red, &tuning), 0.0, "the man at {man:?} still has cover");
    }
    let mut list = DrawList::new();
    world.draw(&mut list);
    let frames: Vec<u32> = list
        .commands()
        .iter()
        .filter(|command| command.tag.as_ref().is_some_and(|tag| tag.kind == "cover" && broken.contains(&tag.id)))
        .filter_map(|command| match &command.op {
            Op::Sprite { frame, .. } => Some(*frame),
            _ => None,
        })
        .collect();
    assert_eq!(frames, vec![1; broken.len()], "broken cover is drawn broken");
}

#[test]
fn the_throw_button_then_a_left_click_sends_dynamiters_to_throw_there() {
    let mut world = common::world("dynamite");
    world.squads.retain(|squad| squad.team == Team::Blue);
    let id = ids(&world, Team::Blue)[0];
    assert!(!hud::button(&world, 0, Action::Throw).enabled, "greyed with nothing selected");
    click_on(&mut world, id, false);
    let button = hud::button(&world, 0, Action::Throw);
    assert!(button.enabled, "{button:?}");
    let press = (button.rect.x as i32 + 8, button.rect.y as i32 + 6);

    // A right click puts the throw away and orders nothing.
    click(&mut world, press, false);
    assert!(world.controls[0].aiming);
    let events = right_click(&mut world, (100, 100), false);
    assert!(!world.controls[0].aiming && events.is_empty(), "{events:?}");
    assert!(world.squad(id).unwrap().orders.is_empty());

    click(&mut world, press, false);
    assert!(world.controls[0].aiming);
    let mut list = DrawList::new();
    world.draw(&mut list);
    let hud_text: Vec<String> = list
        .commands()
        .iter()
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(hud_text.iter().any(|text| text.contains("spot to throw")), "{hud_text:?}");

    // The spot, 120 west of the squad: out of range, so it walks first.
    let spot = world.squad(id).unwrap().pos + vec2(-120.0, 10.0);
    let p = screen(&world, spot);
    let events = click(&mut world, p, false);
    assert!(!world.controls[0].aiming);
    assert!(events.contains(&Event::Ordered { squads: 1, attack: true }), "{events:?}");
    let spot = world.controls[0].marker.as_ref().unwrap().pos;
    assert_eq!(world.squad(id).unwrap().orders, [Order::Throw { at: spot, left: 4 }]);

    let mut events = Vec::new();
    let mut landed = Vec::new();
    for _ in 0..900 {
        landed.extend(world.combat.tnt.sticks.iter().map(|stick| stick.to));
        events.extend(common::step(&mut world, Input::NONE));
        world.check_invariants().unwrap();
    }
    assert_eq!(thrown(&events, id), 4, "a stick a man");
    let squad = world.squad(id).unwrap();
    assert!(squad.orders.is_empty(), "the order is done: {:?}", squad.orders);
    let range = world.tuning.squads.dynamiter.range;
    assert!(squad.pos.distance(spot) <= range && squad.pos.distance(spot) > range * 0.5, "{:?}", squad.pos);
    let blasts: Vec<Vec2> = events
        .iter()
        .filter_map(|event| match event {
            Event::Blast { x, y, .. } => Some(vec2(*x as f32, *y as f32)),
            _ => None,
        })
        .collect();
    assert_eq!(blasts.len(), 4);
    for at in blasts {
        assert!(at.distance(spot) <= world.tuning.tnt.scatter + 1.0, "a blast at {at:?} for {spot:?}");
    }
}

#[test]
fn the_throw_button_is_grey_with_only_gunmen_selected() {
    let mut world = common::world("crowd");
    world.controls[0].selected = ids(&world, Team::Blue);
    assert!(!hud::button(&world, 0, Action::Throw).enabled);
}

#[test]
fn a_right_click_on_an_enemy_by_dynamiters_throws_at_it() {
    let mut world = common::world("dynamite");
    let id = ids(&world, Team::Blue)[0];
    let red = ids(&world, Team::Red)[0];
    // Out of range first, so only the order brings them in.
    let squad = world.squads.iter_mut().find(|squad| squad.id == id).unwrap();
    let back = vec2(0.0, -60.0);
    squad.pos += back;
    for man in &mut squad.men {
        man.pos += back;
    }
    world.controls[0].selected = vec![id];
    common::steps(&mut world, Input::NONE, 2);
    right_on(&mut world, red, false);
    assert_eq!(world.squad(id).unwrap().orders, [Order::Attack { squad: red }]);
    let n = run_until(&mut world, 600, |w| !w.combat.tnt.sticks.is_empty());
    assert!(n < 600, "no stick thrown");
    let stick = &world.combat.tnt.sticks[0];
    let target = world.squad(red).unwrap().pos;
    assert!(stick.to.distance(target) <= world.tuning.tnt.scatter + 0.5, "{:?} at {target:?}", stick.to);
    assert_eq!(stick.team, Team::Blue);
}

#[test]
fn idle_dynamiters_throw_at_enemies_in_range_but_not_among_their_own_men() {
    let mut world = common::world("dynamite");
    let id = ids(&world, Team::Blue)[0];
    let events = steps(&mut world, Input::NONE, 60);
    assert!(thrown(&events, id) >= 2, "{events:?}");

    // Blue pistoleros beside the red riflemen: no throw there.
    let mut world = common::world("dynamite");
    let red = world.squads_of(Team::Red).next().unwrap().pos;
    world.spawn(Team::Blue, Kind::Pistolero, red + vec2(10.0, -8.0));
    let events = steps(&mut world, Input::NONE, 120);
    assert_eq!(thrown(&events, id), 0, "a throw into its own men");
}

#[test]
fn tnt_breaks_a_fort_faster_than_rifles() {
    let lost = |kind: Kind| {
        let mut world = common::world("siege");
        world.squads.clear();
        let fort = world.terrain.fort(Team::Red).pos;
        world.spawn(Team::Blue, kind, fort + vec2(64.0, 0.0));
        world.controls[0].selected.clear();
        steps(&mut world, Input::NONE, 900);
        world.tuning.forts.hp - world.terrain.fort(Team::Red).hp
    };
    let (rifles, tnt) = (lost(Kind::Rifleman), lost(Kind::Dynamiter));
    assert!(tnt > rifles * 3.0, "in 15 s TNT took {tnt}, rifles {rifles}");
}

#[test]
fn a_fuse_waits_out_the_pause() {
    let mut world = common::world("dynamite");
    let n = run_until(&mut world, 100, |w| !w.combat.tnt.sticks.is_empty());
    assert!(n < 100);
    let start = Input { start: true, ..Input::NONE };
    common::step(&mut world, start);
    assert_eq!(world.screen, rts::Screen::Paused);
    let events = steps(&mut world, Input::NONE, 300);
    assert!(events.is_empty(), "{events:?}");
    common::step(&mut world, start);
    world.check_invariants().unwrap();
    let events = common::step(&mut world, Input::NONE);
    assert!(!events.iter().any(|event| matches!(event, Event::Blast { .. })), "it blew on the resume: {events:?}");
    let n = run_until(&mut world, 200, |w| w.combat.tnt.craters.len() == 1);
    assert!(n > 20 && n < 200, "the first blast came {n} steps after the resume");
}

#[test]
fn a_throw_passes_the_determinism_restore_and_per_step_checks() {
    let tuning = Tuning { start: "dynamite".into(), ..Tuning::default() };
    let script = Script::parse_inline("wait:420").expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}
