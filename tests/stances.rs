//! Stances: what a squad does on its own when its orders are done. Hold stands
//! and fires at what is in range; fight goes for whoever shot at it, up to a
//! leash from its post, and comes back; retreat walks back to its fort when
//! shot at. A squad newly shot at tells its side, not too often.

mod common;

use engine::prelude::*;
use rts::hud::{self, Action};
use rts::squads::{Kind, Order, Team};
use rts::stances::{self, Stance};
use rts::{Event, World};

/// Open sand in the middle of the skirmish, with room all round.
const OPEN: Vec2 = vec2(568.0, 728.0);

/// The skirmish with no squads but blue `a` at OPEN in `stance` and red `b`
/// `off` to the east; their ids.
fn duel(a: Kind, stance: Stance, b: Kind, off: f32) -> (World, u32, u32) {
    let mut world = common::world("skirmish");
    world.squads.clear();
    let blue = world.spawn(Team::Blue, a, OPEN);
    let red = world.spawn(Team::Red, b, OPEN + vec2(off, 0.0));
    world.squads.iter_mut().find(|squad| squad.id == blue).unwrap().stance = stance;
    (world, blue, red)
}

#[test]
fn a_holding_squad_shot_from_beyond_its_range_steps_up_to_answer_then_goes_back() {
    // Riflemen out-range pistoleros: 110 against 50.
    let (mut world, blue, red) = duel(Kind::Pistolero, Stance::Hold, Kind::Rifleman, 100.0);
    let leash = world.tuning.squads.leash + world.tuning.squads.pistolero.range;
    let mut events = Vec::new();
    let mut fired = false;
    for _ in 0..900 {
        let step = common::step(&mut world, Input::NONE);
        fired |= step.iter().any(|event| matches!(event, Event::Shot { squad, .. } if *squad == blue));
        events.extend(step);
        let Some(squad) = world.squad(blue) else { break };
        assert!(squad.pos.distance(OPEN) <= leash, "past its leash at {:?}", squad.pos);
        assert!(squad.alarm == 0 || squad.attacker == Some(red) || world.squad(red).is_none());
        if fired {
            break;
        }
    }
    assert!(fired, "the pistoleros never answered");
    let alerts: Vec<&Event> =
        events.iter().filter(|event| matches!(event, Event::UnderFire { team: Team::Blue, .. })).collect();
    assert!(
        matches!(alerts.as_slice(), [Event::UnderFire { squad, .. }] if *squad == blue),
        "one alert while the fire goes on: {alerts:?}"
    );
    // The riflemen gone, it walks back to the spot it held.
    world.squads.retain(|squad| squad.id != red);
    common::steps(&mut world, Input::NONE, 600);
    let squad = world.squad(blue).unwrap();
    assert!(squad.pos.distance(OPEN) < 2.0, "back at {:?}, not {OPEN:?}", squad.pos);
    assert!(squad.orders.is_empty());
}

#[test]
fn a_holding_squad_lets_a_shooter_past_its_leash_be() {
    // Far off, out of its leash, it stands and knows who.
    let mut world = duel(Kind::Pistolero, Stance::Hold, Kind::Rifleman, 100.0).0;
    world.tuning.squads.leash = 10.0;
    let blue = common::ids(&world, Team::Blue)[0];
    let events = common::steps(&mut world, Input::NONE, 200);
    let squad = world.squad(blue).unwrap();
    assert!(squad.pos.distance(OPEN) < 0.5, "it moved to {:?}", squad.pos);
    assert!(events.iter().any(|e| matches!(e, Event::UnderFire { squad, .. } if *squad == blue)));
}

#[test]
fn a_fighting_squad_goes_for_whoever_shoots_it_and_fires() {
    let (mut world, blue, red) = duel(Kind::Pistolero, Stance::Fight, Kind::Rifleman, 100.0);
    let leash = world.tuning.squads.leash + world.tuning.squads.pistolero.range;
    let mut fired = false;
    for _ in 0..900 {
        let events = common::step(&mut world, Input::NONE);
        fired |= events.iter().any(|event| matches!(event, Event::Shot { squad, .. } if *squad == blue));
        let Some(squad) = world.squad(blue) else { break };
        assert!(squad.pos.distance(OPEN) <= leash, "past its leash at {:?}", squad.pos);
        if fired {
            break;
        }
    }
    assert!(fired, "the pistoleros never fired back");
    let squad = world.squad(blue).unwrap();
    let foe = world.squad(red).unwrap();
    assert!(foe.distance_to(squad.pos) <= world.tuning.squads.pistolero.range, "it closed in");
    assert_eq!(squad.post, Some(OPEN), "it keeps its post");
}

#[test]
fn a_fighting_squad_lets_a_foe_go_past_its_leash_and_walks_back_to_its_post() {
    let (mut world, blue, red) = duel(Kind::Pistolero, Stance::Fight, Kind::Rifleman, 100.0);
    // Shot at, it chases.
    let n = common::run_until(&mut world, 600, |w| w.squad(blue).is_some_and(|squad| squad.pos.distance(OPEN) > 10.0));
    assert!(n < 600, "it never set out");
    // The riflemen walk off east, far past its leash.
    let away = world.terrain.nearest_open(OPEN + vec2(420.0, 0.0));
    world.squads.iter_mut().find(|squad| squad.id == red).unwrap().order(Order::Move { to: away }, false);
    let leash = world.tuning.squads.leash + world.tuning.squads.pistolero.range;
    let mut back = false;
    for _ in 0..3000 {
        common::step(&mut world, Input::NONE);
        let squad = world.squad(blue).expect("the pistoleros stand");
        assert!(squad.pos.distance(OPEN) <= leash, "past its leash at {:?}", squad.pos);
        let gone = world.squad(red).is_some_and(|foe| foe.pos.distance(away) < 1.0);
        if gone && squad.pos.distance(OPEN) < 2.0 && !squad.moving {
            back = true;
            break;
        }
    }
    assert!(back, "not back at its post: {:?}", world.squad(blue).map(|squad| squad.pos));
    assert!(world.squad(red).is_some(), "the riflemen got away");
}

#[test]
fn a_retreating_squad_shot_at_walks_back_to_its_fort_and_stays() {
    let (mut world, blue, _) = duel(Kind::Pistolero, Stance::Retreat, Kind::Rifleman, 100.0);
    let n = common::run_until(&mut world, 120, |w| w.squad(blue).is_some_and(|squad| squad.falling_back));
    assert!(n < 120, "it did not fall back when shot at");
    let fort = world.terrain.fort(Team::Blue).clone();
    let n = common::run_until(&mut world, 4000, |w| w.squad(blue).is_none_or(|squad| !squad.falling_back));
    let squad = world.squad(blue).expect("it got away");
    assert!(n < 4000 && fort.distance_to(squad.pos) <= stances::HOME, "it stopped at {:?}", squad.pos);
    assert_eq!(squad.post, Some(squad.pos), "it holds by the fort");
    assert!(squad.orders.is_empty());
    let at = squad.pos;
    common::steps(&mut world, Input::NONE, 300);
    assert!(world.squad(blue).unwrap().pos.distance(at) < 0.5, "it stays by the fort");
}

#[test]
fn a_gun_wagon_that_fights_keeps_off_the_pistoleros_that_shoot_it() {
    let (mut world, blue, red) = duel(Kind::Gunner, Stance::Fight, Kind::Pistolero, 40.0);
    let pistol = world.tuning.squads.pistolero.range;
    common::steps(&mut world, Input::NONE, 240);
    let wagon = world.squad(blue).expect("the wagon stands");
    let foe = world.squad(red).expect("the pistoleros stand");
    assert!(foe.distance_to(wagon.pos) > pistol, "it is {} off", foe.distance_to(wagon.pos));
}

#[test]
fn a_side_is_told_of_fire_at_most_every_alert_every_steps_with_a_ping_and_a_sound() {
    // Riflemen against riflemen, in range: none walks.
    let (mut world, a, _) = duel(Kind::Rifleman, Stance::Hold, Kind::Rifleman, 100.0);
    let every = world.tuning.squads.alert_every;
    let b_at = world.terrain.nearest_open(OPEN + vec2(0.0, -140.0));
    let b = world.spawn(Team::Blue, Kind::Rifleman, b_at);
    let mut alerts = Vec::new();
    for _ in 0..(every + 200) {
        if world.clock == 100 {
            world.spawn(Team::Red, Kind::Rifleman, b_at + vec2(100.0, 0.0));
        }
        for event in common::step(&mut world, Input::NONE) {
            // Red's own alerts, as it is answered, are red's to hear.
            if let Event::UnderFire { squad, team: Team::Blue, .. } = event {
                alerts.push((world.clock, squad, Team::Blue));
            }
        }
    }
    assert!(world.squad(b).is_some_and(|squad| squad.alarm > 0), "b came under fire");
    assert_eq!(alerts.first().map(|(_, squad, _)| *squad), Some(a), "{alerts:?}");
    for pair in alerts.windows(2) {
        assert!(pair[1].0 - pair[0].0 >= every, "alerts too close: {alerts:?}");
    }
    assert!(alerts.iter().all(|(_, _, team)| *team == Team::Blue));

    let mut world = duel(Kind::Rifleman, Stance::Hold, Kind::Rifleman, 100.0).0;
    common::run_until(&mut world, 300, |w| !w.combat.pings.is_empty());
    let ping = world.combat.pings.iter().find(|ping| ping.team == Team::Blue).expect("blue's ping");
    assert!(ping.team == Team::Blue && ping.pos.distance(OPEN) < 1.0, "{ping:?}");
    assert_eq!(World::sound(&Event::UnderFire { squad: 0, team: Team::Blue, x: 0, y: 0 }), Some("ricochet"));
    assert_eq!(World::sound(&Event::UnderFire { squad: 0, team: Team::Red, x: 0, y: 0 }), None);
}

#[test]
fn a_thrown_stick_alarms_the_squad_it_lands_by() {
    let (mut world, blue, red) = duel(Kind::Pistolero, Stance::Hold, Kind::Dynamiter, 70.0);
    let n = common::run_until(&mut world, 600, |w| w.squad(blue).is_none_or(|squad| squad.alarm > 0));
    assert!(n < 600);
    assert_eq!(world.squad(blue).map(|squad| squad.attacker), Some(Some(red)));
}

#[test]
fn the_stance_button_turns_the_selected_squads_and_shows_the_first_ones() {
    let mut world = common::world("skirmish");
    assert_eq!(hud::button(&world, 0, Action::Stance).label, "STANCE");
    assert!(!hud::button(&world, 0, Action::Stance).enabled);
    let ids = common::ids(&world, Team::Blue);
    common::click_on(&mut world, ids[0], false);
    common::click_on(&mut world, ids[1], true);
    for (want, label) in [(Stance::Fight, "FIGHT"), (Stance::Retreat, "FLEE"), (Stance::Hold, "HOLD")] {
        let r = hud::button(&world, 0, Action::Stance).rect;
        common::click(&mut world, ((r.x + r.w / 2.0) as i32, (r.y + r.h / 2.0) as i32), false);
        for id in &ids[..2] {
            assert_eq!(world.squad(*id).unwrap().stance, want);
        }
        assert_eq!(hud::button(&world, 0, Action::Stance).label, label);
    }
    assert!(world.squads_of(Team::Blue).skip(2).all(|squad| squad.stance == Stance::Hold), "only the selected");
}

#[test]
fn the_orders_buttons_stack_on_the_panel_without_touching() {
    let world = common::world("skirmish");
    let rects: Vec<Rect> =
        [Action::Stop, Action::Throw, Action::Stance, Action::Works].iter().map(|a| hud::button(&world, 0, *a).rect).collect();
    for pair in rects.windows(2) {
        assert!(pair[0].bottom() < pair[1].y, "{rects:?}");
    }
    assert!(rects[3].bottom() <= 270.0 && rects[0].y > 230.0, "{rects:?}");
    for action in [Action::Stop, Action::Throw, Action::Stance, Action::Works] {
        let b = hud::button(&world, 0, action);
        for label in ["STANCE", "FIGHT", "FLEE", "HOLD", b.label.as_str()] {
            assert!(label.len() as f32 * 8.0 <= b.rect.w, "{label} is wider than its button");
        }
    }
}
