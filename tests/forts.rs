//! Forts: attacked by a right-click, fired on by squads in range, broken as they
//! lose hit points, and the fall of one ends the match in a win or a loss that
//! a click leaves for the title.

mod common;

use common::{click, ids, right_at, run_until, steps};
use engine::prelude::*;
use rts::squads::{Kind, Order, Target, Team};
use rts::terrain::fort_frame;
use rts::{END_HOLD, Event, Screen, Tuning, World};

fn fort_hp(world: &World, team: Team) -> f32 {
    world.terrain.fort(team).hp
}

fn set_fort_hp(world: &mut World, team: Team, hp: f32) {
    world.terrain.forts.iter_mut().find(|fort| fort.team == team).unwrap().hp = hp;
}

#[test]
fn a_right_click_on_the_enemy_fort_orders_a_siege() {
    let mut world = common::world("siege");
    let blue = ids(&world, Team::Blue);
    world.controls[0].selected = blue.clone();
    let fort = world.terrain.fort(Team::Red).pos;
    let events = right_at(&mut world, fort + vec2(0.0, 10.0), false);
    assert!(events.contains(&Event::Ordered { squads: 2, attack: true }), "{events:?}");
    for id in blue {
        assert_eq!(world.squad(id).unwrap().orders, [Order::Siege { fort: Team::Red }]);
    }
}

#[test]
fn a_besieging_squad_walks_into_range_of_the_fort_and_fires_on_it() {
    let mut world = common::world("siege");
    let blue = ids(&world, Team::Blue)[0];
    let fort = world.terrain.fort(Team::Red).clone();
    // From 160 north of the fort, out of range.
    let start = fort.pos + vec2(10.0, -160.0);
    let squad = world.squads.iter_mut().find(|squad| squad.id == blue).unwrap();
    for man in &mut squad.men {
        man.pos += start - squad.pos;
    }
    squad.pos = start;
    squad.order(Order::Siege { fort: Team::Red }, false);
    let range = world.tuning.squads.rifleman.range;
    let n = run_until(&mut world, 900, |w| w.squad(blue).unwrap().target == Some(Target::Fort { team: Team::Red }));
    assert!(n < 900, "never fired on the fort");
    let squad = world.squad(blue).unwrap();
    let d = fort.distance_to(squad.pos);
    assert!(d <= range && d > range * 0.5, "stood {d} from the walls");
    let hp = fort_hp(&world, Team::Red);
    steps(&mut world, Input::NONE, 300);
    assert!(fort_hp(&world, Team::Red) < hp, "the walls took no damage");
}

#[test]
fn an_idle_squad_fires_on_the_enemy_fort_in_range_but_not_on_its_own() {
    let mut world = common::world("siege");
    let full = fort_hp(&world, Team::Red);
    let mut events = steps(&mut world, Input::NONE, 300);
    assert!(fort_hp(&world, Team::Red) < full);
    assert!(events.iter().any(|event| matches!(event, Event::Shot { .. })));

    // Blue squads beside blue's own fort hold their fire.
    let mut world = common::world("match");
    world.squads.retain(|squad| squad.team == Team::Blue);
    events = steps(&mut world, Input::NONE, 300);
    assert!(!events.iter().any(|event| matches!(event, Event::Shot { .. })));
    assert_eq!(fort_hp(&world, Team::Blue), full);
}

#[test]
fn a_fort_is_drawn_more_broken_as_it_loses_hit_points() {
    assert_eq!(fort_frame(600.0, 600.0), 0);
    assert_eq!(fort_frame(401.0, 600.0), 0);
    assert_eq!(fort_frame(399.0, 600.0), 1);
    assert_eq!(fort_frame(150.0, 600.0), 2);
    assert_eq!(fort_frame(0.0, 600.0), 3);
    let mut world = common::world("siege");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("fire").count(), 0, "a whole fort does not burn");
    assert_eq!(list.tagged("fort_bar").count(), 0, "nor show its hit points");
    set_fort_hp(&mut world, Team::Red, 100.0);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("fire").count() > 0);
    assert!(list.tagged("fort_bar").count() > 0);
}

#[test]
fn red_s_fort_falling_is_the_win_and_a_click_after_a_moment_is_the_title() {
    let mut world = common::world("siege");
    set_fort_hp(&mut world, Team::Red, 6.0);
    let mut events = Vec::new();
    for _ in 0..1200 {
        events.extend(common::step(&mut world, Input::NONE));
        world.check_invariants().unwrap();
        if world.screen != Screen::Play {
            break;
        }
    }
    assert_eq!(world.screen, Screen::Won);
    assert_eq!(fort_hp(&world, Team::Red), 0.0);
    assert_eq!(events.iter().filter(|event| **event == Event::FortDestroyed { team: Team::Red }).count(), 1);
    assert_eq!(World::sound(&Event::FortDestroyed { team: Team::Red }), Some("win"));

    // The world stands still behind the screen.
    let squads = world.squads.clone();
    steps(&mut world, Input::NONE, 30);
    assert_eq!(world.squads, squads);
    // A click too soon is ignored, one after the hold is the title.
    click(&mut world, (200, 100), false);
    assert_eq!(world.screen, Screen::Won);
    steps(&mut world, Input::NONE, END_HOLD);
    click(&mut world, (200, 100), false);
    assert_eq!(world.screen, Screen::Title);
    assert_eq!(fort_hp(&world, Team::Red), world.tuning.forts.hp, "a new match");
    assert_eq!(world.tuning.start, "siege", "the tuning is kept");
    world.check_invariants().unwrap();
}

#[test]
fn blue_s_fort_falling_is_the_loss() {
    let mut world = common::world("match");
    let gate = world.terrain.fort(Team::Blue).gate();
    world.spawn(Team::Red, Kind::Rifleman, gate + vec2(20.0, -50.0));
    world.squads.retain(|squad| squad.team == Team::Red);
    world.controls[0].selected.clear();
    set_fort_hp(&mut world, Team::Blue, 4.0);
    let n = run_until(&mut world, 1200, |w| w.screen != Screen::Play);
    assert!(n < 1200);
    assert_eq!(world.screen, Screen::Lost);
    assert_eq!(World::sound(&Event::FortDestroyed { team: Team::Blue }), Some("loss"));
    steps(&mut world, Input::NONE, END_HOLD);
    common::step(&mut world, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Title);
}

#[test]
fn a_siege_passes_the_determinism_restore_and_per_step_checks() {
    let mut tuning = Tuning { start: "siege".into(), ..Tuning::default() };
    tuning.forts.hp = 30.0;
    let script = Script::parse_inline("wait:500 mouse_left@200,100 wait:100 start wait:20").expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}
