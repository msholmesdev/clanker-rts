//! The player's hand: selecting by click, box, Shift and groups; orders by the
//! right button, queued with Shift; the camera; the minimap; the Stop button.

mod common;

use common::{at, click, click_on, drag, ids, right_at, right_click, right_on, screen, step, steps};
use engine::prelude::*;
use rts::Event;
use rts::squads::{Order, Team};
use rts::view::{MINIMAP, MINIMAP_SCALE, SCREEN_W, VIEW_H};

#[test]
fn a_click_on_a_squad_selects_it_and_a_click_on_nothing_clears() {
    let mut world = common::world("crowd");
    let blue = ids(&world, Team::Blue);
    click_on(&mut world, blue[2], false);
    assert_eq!(world.controls[0].selected, [blue[2]]);
    click_on(&mut world, blue[4], false);
    assert_eq!(world.controls[0].selected, [blue[4]], "a click without Shift replaces");
    click(&mut world, (20, 20), false);
    assert!(world.controls[0].selected.is_empty(), "a click on bare ground clears");
}

#[test]
fn shift_click_adds_a_squad_and_takes_a_selected_one_out() {
    let mut world = common::world("crowd");
    let blue = ids(&world, Team::Blue);
    click_on(&mut world, blue[0], false);
    click_on(&mut world, blue[1], true);
    click_on(&mut world, blue[3], true);
    assert_eq!(world.controls[0].selected, [blue[0], blue[1], blue[3]]);
    click_on(&mut world, blue[1], true);
    assert_eq!(world.controls[0].selected, [blue[0], blue[3]]);
}

#[test]
fn a_box_selects_the_blue_squads_in_it_and_never_red_ones() {
    let mut world = common::world("skirmish");
    drag(&mut world, (2, 2), (470, 225), false);
    assert_eq!(world.controls[0].selected, ids(&world, Team::Blue));

    let mut world = common::world("crowd");
    let blue = ids(&world, Team::Blue);
    // The top row of three only.
    let top = world.squad(blue[0]).unwrap().pos;
    let from = screen(&world, top + vec2(-20.0, -20.0));
    let to = screen(&world, top + vec2(100.0, 8.0));
    drag(&mut world, from, to, false);
    assert_eq!(world.controls[0].selected, blue[..3]);
    // Shift adds the bottom row.
    let bottom = world.squad(blue[3]).unwrap().pos;
    let from = screen(&world, bottom + vec2(-20.0, -20.0));
    let to = screen(&world, bottom + vec2(100.0, 8.0));
    drag(&mut world, from, to, true);
    assert_eq!(world.controls[0].selected, blue);
}

#[test]
fn ctrl_and_a_digit_keep_a_group_the_digit_selects_it_and_shift_adds_it() {
    let mut world = common::world("crowd");
    let blue = ids(&world, Team::Blue);
    let rest = at((200, 100));
    click_on(&mut world, blue[0], false);
    click_on(&mut world, blue[1], true);
    step(&mut world, Input { ctrl: true, digit_1: true, ..rest });
    step(&mut world, rest);
    click_on(&mut world, blue[5], false);
    step(&mut world, Input { ctrl: true, digit_2: true, ..rest });
    step(&mut world, rest);
    assert_eq!(world.controls[0].groups[1], [blue[0], blue[1]]);
    assert_eq!(world.controls[0].groups[2], [blue[5]]);

    step(&mut world, Input { digit_1: true, ..rest });
    step(&mut world, rest);
    assert_eq!(world.controls[0].selected, [blue[0], blue[1]]);
    step(&mut world, Input { shift: true, digit_2: true, ..rest });
    step(&mut world, rest);
    assert_eq!(world.controls[0].selected, [blue[0], blue[1], blue[5]]);
}

#[test]
fn a_right_click_sends_the_selected_squads_to_spots_round_it() {
    let mut world = common::world("crowd");
    drag(&mut world, (2, 2), (470, 225), false);
    let target = vec2(1000.0, 560.0);
    let events = right_at(&mut world, target, false);
    assert!(events.contains(&Event::Ordered { squads: 6, attack: false }), "{events:?}");
    let spots: Vec<Vec2> = world
        .squads
        .iter()
        .map(|squad| match squad.orders.first() {
            Some(Order::Move { to }) => *to,
            other => panic!("squad {} has {other:?}", squad.id),
        })
        .collect();
    for (i, a) in spots.iter().enumerate() {
        assert!(a.distance(target) < 40.0, "spot {a:?} is far from {target:?}");
        for b in &spots[i + 1..] {
            assert!(a.distance(*b) >= 19.0, "spots {a:?} and {b:?} are on top of each other");
        }
    }
    common::run_until(&mut world, 1200, |w| w.squads.iter().all(|squad| squad.orders.is_empty()));
    for (squad, spot) in world.squads.iter().zip(&spots) {
        assert!(squad.pos.distance(*spot) < 1.0, "squad {} stopped at {:?}, not {spot:?}", squad.id, squad.pos);
    }
}

#[test]
fn shift_queues_orders_and_a_plain_right_click_replaces_them() {
    let mut world = common::world("crowd");
    let blue = ids(&world, Team::Blue);
    let start = world.squad(blue[0]).unwrap().pos;
    click_on(&mut world, blue[0], false);
    let first = start + vec2(0.0, -60.0);
    let second = start + vec2(60.0, -60.0);
    right_at(&mut world, first, false);
    right_at(&mut world, second, true);
    assert_eq!(world.squad(blue[0]).unwrap().orders.len(), 2);
    // It passes the first spot before it reaches the second.
    let mut passed_first = false;
    for _ in 0..900 {
        step(&mut world, Input::NONE);
        let squad = world.squad(blue[0]).unwrap();
        passed_first |= squad.pos.distance(first) < 1.0;
        if squad.orders.is_empty() {
            break;
        }
    }
    assert!(passed_first);
    assert!(world.squad(blue[0]).unwrap().pos.distance(second) < 1.0);

    right_at(&mut world, first, true);
    right_at(&mut world, second, true);
    let back = start;
    right_at(&mut world, back, false);
    match world.squad(blue[0]).unwrap().orders.as_slice() {
        [Order::Move { to }] => assert!(to.distance(back) < 1.0, "{to:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_right_click_on_an_enemy_squad_orders_an_attack_on_it() {
    let mut world = common::world("skirmish");
    let blue = ids(&world, Team::Blue);
    let red = ids(&world, Team::Red);
    click_on(&mut world, blue[0], false);
    let events = right_on(&mut world, red[1], false);
    assert!(events.contains(&Event::Ordered { squads: 1, attack: true }), "{events:?}");
    assert_eq!(world.squad(blue[0]).unwrap().orders, [Order::Attack { squad: red[1] }]);
}

#[test]
fn the_keys_and_the_pointer_at_an_edge_move_the_camera_within_the_world() {
    let mut world = common::world("skirmish");
    let camera = world.controls[0].camera;
    steps(&mut world, Input { right: true, ..Input::NONE }, 30);
    assert!((world.controls[0].camera.x - camera.x - 150.0).abs() < 1.0, "{:?}", world.controls[0].camera);
    steps(&mut world, at((200, 0)), 30);
    assert!(world.controls[0].camera.y < camera.y - 100.0, "the top edge moves it up");
    steps(&mut world, Input { left: true, up: true, ..Input::NONE }, 600);
    assert_eq!(world.controls[0].camera, Vec2::ZERO, "it stops at the world's corner");
    steps(&mut world, at((200, 100)), 10);
    assert_eq!(world.controls[0].camera, Vec2::ZERO, "a pointer in the middle leaves it");
}

#[test]
fn the_minimap_moves_the_view_on_the_left_and_orders_a_move_on_the_right() {
    let mut world = common::world("crowd");
    let p = (MINIMAP.x as i32 + 30, MINIMAP.y as i32 + 10);
    click(&mut world, p, false);
    let looked_at = world.controls[0].camera + vec2(SCREEN_W / 2.0, VIEW_H / 2.0);
    let expected = (vec2(p.0 as f32 + 0.5, p.1 as f32 + 0.5) - MINIMAP.pos()) * MINIMAP_SCALE;
    assert!(looked_at.distance(expected) < 1.0, "{looked_at:?} against {expected:?}");

    let blue = ids(&world, Team::Blue);
    world.controls[0].selected = vec![blue[0]];
    right_click(&mut world, (MINIMAP.x as i32 + 20, MINIMAP.y as i32 + 20), false);
    match world.squad(blue[0]).unwrap().orders.first() {
        Some(Order::Move { to }) => assert!(to.distance(vec2(512.5, 512.5)) < 30.0, "{to:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_stop_button_drops_the_selected_squads_orders() {
    let mut world = common::world("crowd");
    let blue = ids(&world, Team::Blue);
    click_on(&mut world, blue[0], false);
    right_click(&mut world, (40, 40), false);
    assert!(!world.squad(blue[0]).unwrap().orders.is_empty());
    let button = rts::hud::button(&world, 0, rts::hud::Action::Stop).rect;
    click(&mut world, (button.x as i32 + 4, button.y as i32 + 4), false);
    assert!(world.squad(blue[0]).unwrap().orders.is_empty());
}
