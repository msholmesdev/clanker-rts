//! Squads: paths round rock, formations, and walking without stopping to fight.

mod common;

use common::{ids, run_until};
use engine::prelude::*;
use rts::modes::Mode;
use rts::squads::{APART, Kind, Order, Team, slot};
use rts::{Tuning, World};

/// The cells of the walk down the engine's distance field from `goal`, from
/// `start` left out: what `Terrain::way` gives without the field.
fn field_walk(map: &Map, start: Cell, goal: Cell) -> Option<Vec<Cell>> {
    let field = map.distance_field(&[goal], &map.open_kinds(), Neighbors::Eight);
    field.distance(start)?;
    let mut cells = Vec::new();
    let mut cell = start;
    while let Some(next) = field.step_from(cell) {
        cells.push(next);
        cell = next;
    }
    Some(cells)
}

#[test]
fn a_way_is_the_walk_down_the_engines_distance_field_cell_for_cell() {
    let mut rng = Rng::new(7);
    for mode in Mode::ALL {
        let world = World::new(1, Tuning { start: "match".into(), mode, ..Tuning::default() });
        let map = &world.terrain.map;
        let (width, height) = (map.width(), map.height());
        let mut found = 0;
        for _ in 0..150 {
            let mut cell = || Cell::new(rng.range_i32(0, width as i32) as u32, rng.range_i32(0, height as i32) as u32);
            let (start, goal) = (cell(), cell());
            let want = field_walk(map, start, goal);
            found += usize::from(want.is_some());
            assert_eq!(world.terrain.way(start, goal), want, "{mode:?} from {start:?} to {goal:?}");
        }
        // Solid cells, the start or the goal, and cells off the way are in it too.
        assert!(found > 50, "{mode:?}: only {found} ways");
        for (start, goal) in [(Cell::new(10, 10), Cell::new(10, 10)), (Cell::new(0, 0), Cell::new(width - 1, height - 1))] {
            assert_eq!(world.terrain.way(start, goal), field_walk(map, start, goal), "{mode:?}");
        }
    }
}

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
    world.squads[0].order(Order::Move { to: vec2(568.0, 728.0) }, false);
    run_until(&mut world, 900, |w| w.squads[0].orders.is_empty());
    common::steps(&mut world, Input::NONE, 60);
    let squad = &world.squads[0];
    let n = squad.men.len();
    for (i, man) in squad.men.iter().enumerate() {
        let place = squad.pos + slot(i, n, world.tuning.squads.spacing, squad.team);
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
        // A shadow darkens the ground one step of its ramp, as the mesas' shadow
        // darkens the sand, not multiplied into colors off the palette.
        assert!(
            shadows.iter().all(|i| commands[*i].blend == Blend::Darker && matches!(commands[*i].op, Op::Rect { .. })),
            "squad {}'s shadow is not a ramp step",
            squad.id
        );
        let team = rts::figures::team_tag(squad.team);
        let first_sprite = (0..commands.len()).find(|i| tag(&commands[*i], team)).expect("the squad is drawn");
        assert!(shadows.iter().all(|i| *i < first_sprite), "squad {}'s shadow is over its men", squad.id);
    }
}

/// Walks a fresh pistolero squad from `from` to `to` in the skirmish, under the
/// per-step checks: the waypoints it took, and whether it got there.
fn walk(from: Vec2, to: Vec2) -> (Vec<Vec2>, bool) {
    let mut world = common::world("skirmish");
    world.squads.clear();
    let from = world.terrain.nearest_open(from);
    let to = world.terrain.nearest_open(to);
    let id = world.spawn(Team::Blue, rts::squads::Kind::Pistolero, from);
    let path = world.terrain.path(from, to);
    world.squads[0].order(Order::Move { to }, false);
    run_until(&mut world, 1200, |w| w.squads[0].orders.is_empty());
    (path, world.squad(id).unwrap().pos.distance(to) < 1.0)
}

#[test]
fn squads_walk_round_the_claims_buildings_not_through_them() {
    let world = common::world("skirmish");
    for claim in &world.terrain.claims {
        assert!(world.terrain.open(claim.pos), "the middle of claim {} is open", claim.id);
        assert!(!world.terrain.open(claim.pos + vec2(0.0, -12.0)), "the building of claim {} is solid", claim.id);
    }
    let claim = world.terrain.claims.iter().find(|claim| claim.pos.x < 400.0).unwrap();
    let (path, there) = walk(claim.pos + vec2(0.0, -40.0), claim.pos + vec2(0.0, 30.0));
    assert!(there && path.len() >= 2, "round the building: {path:?}");
}

#[test]
fn trees_and_saguaros_are_solid_and_squads_walk_round_them() {
    let world = common::world("skirmish");
    let map = &world.terrain.map;
    let plants: Vec<Vec2> = map
        .cells_in(Rect::new(0.0, 0.0, 1600.0, 960.0))
        .into_iter()
        .filter(|(_, kind)| matches!(*kind, "tree" | "saguaro"))
        .map(|(cell, _)| map.cell_rect(cell).center())
        .collect();
    assert!(plants.len() > 10, "{} plants", plants.len());
    assert!(plants.iter().all(|p| !world.terrain.open(*p)));
    // One with open ground either side of it.
    let plant = *plants
        .iter()
        .find(|p| (-3..=3).all(|i| i == 0 || world.terrain.open(**p + vec2(i as f32 * 8.0, 0.0))))
        .expect("a plant in the open");
    let (path, there) = walk(plant + vec2(-24.0, 0.0), plant + vec2(24.0, 0.0));
    assert!(there && path.len() >= 2, "round the plant: {path:?}");
}

/// Open ground in the skirmish, as `stances.rs`'s duels use.
const OPEN: Vec2 = vec2(568.0, 728.0);

#[test]
fn squads_sent_to_one_spot_at_different_times_stand_apart() {
    let mut world = common::world("skirmish");
    world.squads.clear();
    let a = world.spawn(Team::Blue, Kind::Pistolero, OPEN + vec2(-80.0, -30.0));
    let b = world.spawn(Team::Blue, Kind::Pistolero, OPEN + vec2(-80.0, 30.0));
    world.controls[0].selected = vec![a];
    common::right_at(&mut world, OPEN, false);
    run_until(&mut world, 600, |w| w.squad(a).unwrap().orders.is_empty());
    assert!(world.squad(a).unwrap().pos.distance(OPEN) < 1.0);
    // The second is sent to a free spot by it, not on the first.
    world.controls[0].selected = vec![b];
    common::right_at(&mut world, OPEN, false);
    let Order::Move { to } = world.squad(b).unwrap().orders[0] else { panic!("a move") };
    assert!(to.distance(world.squad(a).unwrap().pos) >= rts::control::TAKEN, "sent to {to:?}");
    assert!(to.distance(OPEN) < 30.0, "but by it: {to:?}");
    run_until(&mut world, 600, |w| w.squad(b).unwrap().orders.is_empty());
    let (pa, pb) = (world.squad(a).unwrap().pos, world.squad(b).unwrap().pos);
    assert!(pa.distance(pb) >= rts::control::TAKEN, "{pa:?} and {pb:?}");
}

#[test]
fn squads_of_a_side_standing_on_one_spot_step_apart_and_hold_there() {
    let mut world = common::world("skirmish");
    world.squads.clear();
    let ids: Vec<u32> = (0..3).map(|i| world.spawn(Team::Blue, Kind::Pistolero, OPEN + vec2(i as f32, 0.0))).collect();
    // A red squad on the spot does not push them, nor they it.
    world.tuning.squads.pistolero.range = 0.0;
    let red = world.spawn(Team::Red, Kind::Pistolero, OPEN + vec2(0.0, 1.0));
    run_until(&mut world, 240, |_| false);
    for (i, a) in ids.iter().enumerate() {
        let pa = world.squad(*a).unwrap().pos;
        assert!(pa.distance(OPEN) < 3.0 * APART, "{a} wandered to {pa:?}");
        for b in &ids[i + 1..] {
            let pb = world.squad(*b).unwrap().pos;
            assert!(pa.distance(pb) >= APART - 0.5, "{a} at {pa:?} and {b} at {pb:?}");
        }
    }
    assert!(world.squad(red).unwrap().pos.distance(OPEN + vec2(0.0, 1.0)) < 0.01);
    // Apart, they stay: their posts moved with them.
    let before: Vec<Vec2> = ids.iter().map(|id| world.squad(*id).unwrap().pos).collect();
    run_until(&mut world, 120, |_| false);
    let after: Vec<Vec2> = ids.iter().map(|id| world.squad(*id).unwrap().pos).collect();
    assert_eq!(before, after);
}
