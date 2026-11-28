//! Squads: paths round rock, formations, and walking without stopping to fight.

mod common;

use common::{ids, run_until};
use engine::prelude::*;
use rts::squads::{Order, Team, slot};

#[test]
fn a_squad_walks_round_a_wall_of_rock_through_its_gap() {
    let mut world = common::world("path");
    let id = ids(&world, Team::Blue)[0];
    // East of the ridge at cols 92 and 93, rows 16 to 50; the squad is west
    // of it and north of its pass at rows 27 and 28.
    let to = vec2(98.0 * 8.0, 30.0 * 8.0);
    let path = world.terrain.path(world.squad(id).unwrap().pos, to);
    assert!(path.len() >= 2, "a straight line is blocked, so the path turns: {path:?}");
    world.squads[0].order(Order::Move { to }, false);
    let mut through_gap = false;
    let steps = run_until(&mut world, 1800, |w| w.squads[0].orders.is_empty());
    assert!(steps < 1800, "the squad did not arrive");
    assert!(world.squads[0].pos.distance(to) < 1.0);
    // Its path went through the gap: replay and watch it cross col 92.
    let mut world = common::world("path");
    world.squads[0].order(Order::Move { to }, false);
    for _ in 0..steps {
        common::step(&mut world, Input::NONE);
        let p = world.squads[0].pos;
        if (92.0 * 8.0..94.0 * 8.0).contains(&p.x) {
            through_gap |= (27.0 * 8.0..29.0 * 8.0).contains(&p.y);
            assert!((27.0 * 8.0..29.0 * 8.0).contains(&p.y), "it crossed the wall at y {}", p.y);
        }
    }
    assert!(through_gap);
}

#[test]
fn an_order_into_rock_goes_to_the_nearest_open_ground() {
    let mut world = common::world("path");
    let rock = vec2(92.5 * 8.0, 24.0 * 8.0);
    assert!(!world.terrain.open(rock));
    world.squads[0].order(Order::Move { to: rock }, false);
    run_until(&mut world, 1200, |w| w.squads[0].orders.is_empty());
    let pos = world.squads[0].pos;
    assert!(world.terrain.open(pos) && pos.distance(rock) < 12.0, "it stopped at {pos:?}");
}

#[test]
fn men_stand_in_their_places_once_the_squad_stops() {
    let mut world = common::world("crowd");
    world.squads[0].order(Order::Move { to: vec2(700.0, 560.0) }, false);
    run_until(&mut world, 900, |w| w.squads[0].orders.is_empty());
    common::steps(&mut world, Input::NONE, 60);
    let squad = &world.squads[0];
    let n = squad.men.len();
    for (i, man) in squad.men.iter().enumerate() {
        let place = squad.pos + slot(i, n, world.tuning.squads.spacing);
        assert!(man.pos.distance(place) < 0.5, "man {i} at {:?}, his place {place:?}", man.pos);
        assert_eq!(man.walk, 0, "man {i} still walks");
    }
}

#[test]
fn pistoleros_outrun_riflemen() {
    let mut world = common::world("crowd");
    let start: Vec<Vec2> = world.squads.iter().map(|squad| squad.pos).collect();
    for squad in &mut world.squads {
        let to = squad.pos + vec2(0.0, -150.0);
        squad.order(Order::Move { to }, false);
    }
    common::steps(&mut world, Input::NONE, 120);
    let pistolero = world.squads[0].pos.distance(start[0]);
    let rifleman = world.squads[1].pos.distance(start[1]);
    assert!(pistolero > rifleman * 1.5, "pistoleros {pistolero} against riflemen {rifleman}");
}

#[test]
fn men_keep_their_walk_while_the_squad_walks() {
    // Riflemen walk under the 0.4 pixels a step that counts as arrived, so a
    // man who caught up with his place once stood a step and began his walk
    // again, flickering between the stand and the first stride.
    let mut world = common::world("crowd");
    for squad in &mut world.squads {
        let to = squad.pos + vec2(0.0, -150.0);
        squad.order(Order::Move { to }, false);
    }
    common::steps(&mut world, Input::NONE, 60);
    for n in 0..120 {
        common::step(&mut world, Input::NONE);
        for squad in world.squads.iter().filter(|squad| squad.moving) {
            for (i, man) in squad.men.iter().enumerate() {
                let frame = rts::figures::frame(man);
                assert!(
                    (1..=3).contains(&frame),
                    "step {n}: man {i} of a walking {:?} squad has frame {frame}",
                    squad.kind
                );
            }
        }
    }
}

#[test]
fn every_man_and_wagon_casts_a_shadow_under_his_sprite() {
    use rts::squads::Kind;
    let mut world = common::world("wagons");
    world.spawn(Team::Blue, Kind::Dynamiter, vec2(500.0, 700.0));
    let mut list = DrawList::new();
    world.draw(&mut list);
    let commands = list.commands();
    for squad in &world.squads {
        let tag = |c: &Command, kind: &str| c.tag.is_some_and(|t| t.kind == kind && t.id == squad.id);
        let shadows: Vec<usize> = (0..commands.len()).filter(|i| tag(&commands[*i], "shadow")).collect();
        assert!(!shadows.is_empty(), "squad {} casts no shadow", squad.id);
        assert!(shadows.iter().all(|i| commands[*i].blend == Blend::Multiply), "squad {}'s shadow covers", squad.id);
        let team = rts::figures::team_tag(squad.team);
        let first_sprite = (0..commands.len()).find(|i| tag(&commands[*i], team)).expect("the squad is drawn");
        assert!(shadows.iter().all(|i| *i < first_sprite), "squad {}'s shadow is over its men", squad.id);
    }
}
