//! Combat: idle squads fire at the nearest enemy in range, walking ones do not,
//! men fall and squads are lost, and cover cuts the damage a man takes.

mod common;

use common::{ids, run_until, steps};
use engine::prelude::*;
use rts::squads::{Kind, Order, Team};
use rts::{Event, Tuning, World};

/// Hit points lost by a team's men since `full`, the men at their start.
fn hp_lost(world: &World, team: Team, full: f32) -> f32 {
    full - world.squads_of(team).flat_map(|squad| &squad.men).map(|man| man.hp).sum::<f32>()
}

fn full_hp(world: &World, team: Team) -> f32 {
    world.squads_of(team).flat_map(|squad| &squad.men).map(|man| man.hp).sum()
}

#[test]
fn a_skirmish_left_alone_is_fought_until_a_squad_is_lost() {
    let mut world = common::world("skirmish");
    let mut events = Vec::new();
    for _ in 0..3600 {
        events.extend(common::step(&mut world, Input::NONE));
        world.check_invariants().unwrap();
        if events.iter().any(|event| matches!(event, Event::SquadLost { .. })) {
            break;
        }
    }
    let shots = events.iter().filter(|event| matches!(event, Event::Shot { .. })).count();
    let down = events.iter().filter(|event| matches!(event, Event::ManDown { .. })).count();
    assert!(shots > 20, "{shots} shots");
    assert!(down >= 5, "{down} men down");
    assert!(events.iter().any(|event| matches!(event, Event::SquadLost { .. })), "no squad was lost in a minute");
    assert!(!world.combat.fallen.is_empty(), "the fallen lie where they fell");
}

#[test]
fn squads_out_of_range_hold_their_fire() {
    let mut world = common::world("skirmish");
    // Pull the two sides 300 further apart.
    for squad in &mut world.squads {
        let way = if squad.team == Team::Blue { -1.0 } else { 1.0 };
        squad.pos.x += way * 150.0;
        for man in &mut squad.men {
            man.pos.x += way * 150.0;
        }
    }
    let events = steps(&mut world, Input::NONE, 300);
    assert!(!events.iter().any(|event| matches!(event, Event::Shot { .. })), "{events:?}");
}

#[test]
fn a_squad_that_walks_does_not_fire_and_one_that_stands_does() {
    let mut world = common::world("skirmish");
    let blue = ids(&world, Team::Blue);
    // Blue's pistoleros walk past red within range; blue's riflemen stand.
    let pistoleros = world.squads.iter().position(|squad| squad.id == blue[0]).unwrap();
    let start = world.squads[pistoleros].pos;
    world.squads[pistoleros].order(Order::Move { to: start + vec2(0.0, 200.0) }, false);
    world.squads[pistoleros].pos.x += 100.0;
    for man in &mut world.squads[pistoleros].men {
        man.pos.x += 100.0;
    }
    let events = steps(&mut world, Input::NONE, 150);
    let fired = |id: u32| events.iter().any(|event| matches!(event, Event::Shot { squad, .. } if *squad == id));
    assert!(!fired(blue[0]), "the walking squad fired");
    assert!(fired(blue[1]), "the standing riflemen never fired");
}

#[test]
fn pistoleros_beat_riflemen_up_close_and_lose_at_range() {
    for (gap, winner) in [(30.0, Kind::Pistolero), (100.0, Kind::Rifleman)] {
        let mut world = common::world("path");
        world.squads.clear();
        let at = vec2(568.0, 728.0);
        world.spawn(Team::Blue, Kind::Pistolero, at);
        world.spawn(Team::Red, Kind::Rifleman, at + vec2(gap, 0.0));
        run_until(&mut world, 3600, |w| w.squads.len() < 2);
        assert_eq!(world.squads.len(), 1, "gap {gap}: both still stand");
        assert_eq!(world.squads[0].kind, winner, "gap {gap}");
    }
}

#[test]
fn a_man_behind_a_fence_has_the_fence_s_cover_and_one_in_the_open_none() {
    let world = common::world("cover");
    let tuning = &world.tuning.cover;
    let blue = world.squads_of(Team::Blue).next().unwrap();
    let red = world.squads_of(Team::Red).next().unwrap();
    for man in &blue.men {
        let cut = world.terrain.cover(man.pos, red.pos, tuning);
        assert_eq!(cut, tuning.fence, "blue man at {:?}", man.pos);
        let from_behind = world.terrain.cover(man.pos, man.pos + vec2(0.0, 80.0), tuning);
        assert_eq!(from_behind, 0.0, "a fence does not cover from behind");
    }
    for man in &red.men {
        assert_eq!(world.terrain.cover(man.pos, blue.pos, tuning), 0.0, "red man at {:?}", man.pos);
    }
}

#[test]
fn cover_cuts_the_damage_taken_by_its_share() {
    // The same fight with the fence and with fences that give nothing.
    let lost = |fence: f32| {
        let mut tuning = Tuning { start: "cover".into(), ..Tuning::default() };
        tuning.cover.fence = fence;
        let mut world = World::new(5, tuning);
        let blue = full_hp(&world, Team::Blue);
        let red = full_hp(&world, Team::Red);
        steps(&mut world, Input::NONE, 900);
        (hp_lost(&world, Team::Blue, blue), hp_lost(&world, Team::Red, red))
    };
    let (blue_covered, red_against_cover) = lost(0.4);
    let (blue_open, red_against_open) = lost(0.0);
    assert!(blue_covered < blue_open * 0.75, "behind the fence {blue_covered}, in the open {blue_open}");
    assert!(blue_covered < red_against_cover, "blue {blue_covered} against red {red_against_cover}");
    assert!(red_against_open > 0.0);
}
