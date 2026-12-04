//! Four seats (the engine's A128, rollback): seat 0 plays blue, 1 red, 2
//! green and 3 yellow, each with its own camera, selection, panel and previous
//! input. A side's computer plays it until its seat gives any input, and then
//! gives it over; a seat whose side is not in the mode watches. Each seat
//! hears its own side's news, and its own win or loss.

mod common;

use engine::prelude::*;
use rts::hud::{self, Action};
use rts::squads::{Kind, Order, Team};
use rts::view::{self, SCREEN_W, VIEW_H};
use rts::modes::Mode;
use rts::{Event, Screen, Tuning, World};

/// A step with each seat's input.
fn step2(world: &mut World, blue: Input, red: Input) -> Vec<Event> {
    let mut events = Vec::new();
    world.step_players(&[blue, red], &mut events);
    if let Err(problem) = world.check_invariants() {
        panic!("{problem}");
    }
    events
}

/// One seat's input, the others holding nothing.
fn as_seat(world: &mut World, seat: usize, input: Input) -> Vec<Event> {
    let mut inputs = [Input::NONE; 4];
    inputs[seat] = input;
    let mut events = Vec::new();
    world.step_players(&inputs, &mut events);
    if let Err(problem) = world.check_invariants() {
        panic!("{problem}");
    }
    events
}

/// A left or right click by `seat` at a pixel: down a step, up a step.
fn click_as(world: &mut World, seat: usize, pointer: (i32, i32), right: bool) -> Vec<Event> {
    let down = Input { mouse_left: !right, mouse_right: right, ..common::at(pointer) };
    let mut events = as_seat(world, seat, down);
    events.extend(as_seat(world, seat, common::at(pointer)));
    events
}

/// The pixel of `seat`'s view over a world point.
fn pixel(world: &World, seat: usize, p: Vec2) -> (i32, i32) {
    let s = p - world.controls[seat].camera;
    (s.x.floor() as i32, s.y.floor() as i32)
}

/// The pixel of `seat`'s view over a squad's first man's body.
fn on_squad(world: &World, seat: usize, id: u32) -> (i32, i32) {
    let squad = world.squad(id).expect("the squad is alive");
    pixel(world, seat, squad.men[0].pos + vec2(0.0, -5.0))
}

/// Every text `seat` sees.
fn texts(world: &World, seat: u32) -> Vec<String> {
    let mut list = DrawList::new();
    world.draw_seat(seat, &mut list);
    list.commands()
        .iter()
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn red_s_computer_plays_until_seat_one_gives_input_then_gives_it_over() {
    let mut world = World::new(1, Tuning::default());
    assert_eq!(World::PLAYERS, 4);
    assert!(world.tuning.ai.red, "the tuning has the computer play red");
    for _ in 0..30 {
        step2(&mut world, Input::NONE, Input::NONE);
    }
    assert!(world.ai.side(Team::Red).on);
    assert_eq!(hud::red_rider(&world), "the computer");
    // Blue's title offers the computer's levels; red's does not.
    for level in rts::ai::Level::ALL {
        assert!(texts(&world, 0).iter().any(|t| t == level.name()), "no {level:?} on blue's title");
        assert!(!texts(&world, 1).iter().any(|t| t == level.name()), "{level:?} on red's title");
    }

    // A seat the engine says no one plays (`Input::AWAY`, A134) is no person.
    for _ in 0..30 {
        step2(&mut world, Input::NONE, Input::AWAY);
    }
    assert!(!world.controls[1].played);
    assert!(world.ai.side(Team::Red).on);

    // Seat 1's pointer over its window is enough.
    as_seat(&mut world, 1, common::at((100, 100)));
    assert!(world.controls[1].played);
    assert!(!world.ai.side(Team::Red).on);
    assert_eq!(hud::red_rider(&world), "a second player");
    assert!(texts(&world, 1).iter().any(|t| t == "You ride for red, against blue"));
    assert!(texts(&world, 0).iter().any(|t| t == "You ride for blue. Red: a second player"));
    assert!(hud::level_buttons(&world, 0).is_empty(), "levels for a second player");

    // It stays a person's through the match.
    as_seat(&mut world, 0, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Play);
    for _ in 0..600 {
        step2(&mut world, Input::NONE, Input::NONE);
    }
    assert!(!world.ai.side(Team::Red).on);
    assert!(world.ai.side(Team::Red).duties.is_empty());
    assert!(world.squads_of(Team::Red).all(|squad| squad.orders.is_empty()), "no one ordered red");
}

#[test]
fn with_seat_one_still_red_plays_as_it_did_for_one_player() {
    let mut alone = World::new(1, Tuning { start: "match".into(), ..Tuning::default() });
    let mut two = alone.clone();
    for _ in 0..900 {
        common::step(&mut alone, Input::NONE);
        step2(&mut two, Input::NONE, Input::NONE);
    }
    assert_eq!(alone, two);
    assert!(alone.squads_of(Team::Red).any(|squad| !squad.orders.is_empty() || squad.moving));
}

#[test]
fn each_seat_selects_and_orders_only_its_side_s_squads() {
    let mut world = common::world("skirmish");
    world.controls[1].camera = world.controls[0].camera;
    let blue = common::ids(&world, Team::Blue)[0];
    let red = common::ids(&world, Team::Red)[0];

    // Seat 1 clicks a blue squad: nothing.
    let p = on_squad(&world, 1, blue);
    click_as(&mut world, 1, p, false);
    assert!(world.controls[1].selected.is_empty());

    // Both click their own on the same steps.
    let (pb, pr) = (on_squad(&world, 0, blue), on_squad(&world, 1, red));
    step2(
        &mut world,
        Input { mouse_left: true, ..common::at(pb) },
        Input { mouse_left: true, ..common::at(pr) },
    );
    step2(&mut world, common::at(pb), common::at(pr));
    assert_eq!(world.controls[0].selected, [blue]);
    assert_eq!(world.controls[1].selected, [red]);

    // Seat 1 sends red's squad to ground, then at blue's squad.
    let ground = world.squad(red).unwrap().pos + vec2(40.0, 30.0);
    let p = pixel(&world, 1, ground);
    let events = click_as(&mut world, 1, p, true);
    assert!(events.contains(&Event::Ordered { squads: 1, attack: false }), "{events:?}");
    assert!(matches!(world.squad(red).unwrap().orders.first(), Some(Order::Move { .. })));
    assert!(world.squad(blue).unwrap().orders.is_empty(), "blue's squad is seat 0's");
    let p = on_squad(&world, 1, blue);
    click_as(&mut world, 1, p, true);
    assert_eq!(world.squad(red).unwrap().orders.first(), Some(&Order::Attack { squad: blue }));
}

#[test]
fn seat_one_recruits_for_red_from_its_own_panel() {
    let mut world = common::world("match");
    world.economy.money = [1000, 1000, 0, 0];
    let cost = rts::buildings::recruit_cost(&world, Team::Red, Kind::Pistolero);
    let button = hud::button(&world, 1, Action::Recruit { kind: Kind::Pistolero });
    assert!(button.enabled);
    let c = button.rect.center();
    let mut events = click_as(&mut world, 1, (c.x as i32, c.y as i32), false);
    assert!(events.iter().any(|e| matches!(e, Event::Enlisted { team: Team::Red, kind: Kind::Pistolero })));
    assert!(world.economy.training.iter().all(|t| t.team == Team::Red));
    let train = rts::buildings::train_steps(&world, Team::Red, Kind::Pistolero);
    events.extend(common::steps(&mut world, Input::NONE, train));
    assert!(
        events.iter().any(|e| matches!(e, Event::Recruited { team: Team::Red, kind: Kind::Pistolero, .. })),
        "{events:?}"
    );
    assert_eq!(world.economy.money(Team::Red), 1000 - cost);
    assert_eq!(world.economy.money(Team::Blue), 1000, "blue paid nothing");
}

#[test]
fn each_seat_sees_its_own_fort_money_and_end() {
    let mut world = common::world("match");
    let in_view = |world: &World, seat: usize, p: Vec2| {
        let c = world.controls[seat].camera;
        Rect::new(c.x, c.y, SCREEN_W, VIEW_H).contains(p)
    };
    let (blue_fort, red_fort) = (world.terrain.fort(Team::Blue).pos, world.terrain.fort(Team::Red).pos);
    assert!(in_view(&world, 0, blue_fort) && !in_view(&world, 0, red_fort));
    assert!(in_view(&world, 1, red_fort) && !in_view(&world, 1, blue_fort));
    assert_eq!(world.controls[1].camera, view::centered_on(view::mirror(world.controls[0].camera + vec2(240.0, 115.0))));

    world.economy.money = [555, 777, 0, 0];
    let (blue, red) = (texts(&world, 0), texts(&world, 1));
    assert!(blue.iter().any(|t| t == "$555") && !blue.iter().any(|t| t == "$777"));
    assert!(red.iter().any(|t| t == "$777") && !red.iter().any(|t| t == "$555"));

    // Seat 1 looks about with its own keys.
    let camera = world.controls[0].camera;
    for _ in 0..20 {
        as_seat(&mut world, 1, Input { up: true, ..Input::NONE });
    }
    assert_eq!(world.controls[0].camera, camera);
    assert!(world.controls[1].camera.y < view::centered_on(view::mirror(camera + vec2(240.0, 115.0))).y);

    // Red's fort falls: a win for blue's seat, the loss for red's.
    if let Some(fort) = world.terrain.forts.iter_mut().find(|fort| fort.team == Team::Red) {
        fort.hp = 0.0;
    }
    step2(&mut world, Input::NONE, Input::NONE);
    assert_eq!(world.screen, Screen::Won);
    assert!(texts(&world, 0).iter().any(|t| t == "THE RED FORT BURNS"));
    let red = texts(&world, 1);
    assert!(red.iter().any(|t| t == "YOUR FORT HAS FALLEN"), "{red:?}");
    assert!(red.iter().any(|t| t == "Blue holds the territory."));
}

#[test]
fn either_seat_pauses_and_resumes() {
    let mut world = common::world("match");
    as_seat(&mut world, 1, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Paused);
    step2(&mut world, Input::NONE, Input::NONE);
    as_seat(&mut world, 0, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Play);
}

#[test]
fn a_charge_is_drawn_for_its_own_side_and_never_for_its_foe() {
    let mut world = common::world("skirmish");
    let at = world.squads[0].pos + vec2(0.0, 30.0);
    let id = world.ids.next_id();
    world.works.charges.push(rts::works::Charge { id, team: Team::Blue, pos: at });
    for seat in 0..2usize {
        world.controls[seat].camera = view::centered_on(at);
    }
    let charges = |seat: u32| {
        let mut list = DrawList::new();
        world.draw_seat(seat, &mut list);
        list.commands().iter().filter(|c| c.tag.as_ref().is_some_and(|t| t.kind == "charge")).count()
    };
    assert_eq!(charges(0), 1, "blue sees its own charge");
    assert_eq!(charges(1), 0, "red sees no charge of blue's, though it is in the state");
}

/// The cursors a list draws, by sprite and pixel.
fn cursors(list: &DrawList) -> Vec<(&'static str, Vec2)> {
    list.commands()
        .iter()
        .filter_map(|c| match c.op {
            Op::Sprite { name, pos, .. } if name.starts_with("cursor") => Some((name, pos)),
            _ => None,
        })
        .collect()
}

#[test]
fn each_seat_s_cursor_is_drawn_at_the_live_mouse_not_where_the_state_has_it() {
    let mut world = common::world("skirmish");
    let blue = common::ids(&world, Team::Blue)[0];
    common::click_on(&mut world, blue, false);
    // The state's pointer is at (5, 5); the mouse has moved on, as in a match
    // whose input delay has not yet brought it in.
    step2(&mut world, common::at((5, 5)), common::at((5, 5)));
    for seat in 0..2u32 {
        let mut list = DrawList::new();
        world.draw_seat(seat, &mut list);
        assert!(cursors(&list).is_empty(), "seat {seat}'s frame draws a cursor from the state");

        let mut list = DrawList::new();
        world.draw_cursor(seat, Some((200, 100)), &mut list);
        assert_eq!(cursors(&list), vec![("cursor", vec2(200.0, 100.0))], "seat {seat}");

        let mut list = DrawList::new();
        world.draw_cursor(seat, None, &mut list);
        assert!(cursors(&list).is_empty(), "seat {seat} draws a cursor off the window");
    }

    // Blue has a squad selected: the live mouse over a red one is an attack.
    let red = world.squads.iter().find(|s| s.team == Team::Red).expect("skirmish has red").id;
    let over = common::on_squad(&world, red);
    assert!(view::in_view(over), "skirmish's red squad is in blue's view at {over:?}");
    let mut list = DrawList::new();
    world.draw_cursor(0, Some(over), &mut list);
    assert_eq!(cursors(&list)[0].0, "cursor_attack", "over a foe at {over:?}");
}

/// A world of `mode` on the title, from the tuning's defaults.
fn of_mode(mode: Mode) -> World {
    World::new(1, Tuning { mode, ..Tuning::default() })
}

#[test]
fn seats_two_and_three_ride_for_green_and_yellow_once_they_give_input() {
    let mut world = of_mode(Mode::Teams);
    for seat in 0..4 {
        assert_eq!(world.controls[seat].team, Team::of_seat(seat));
        assert!(world.seated(seat));
    }
    assert_eq!(Team::of_seat(2), Team::Green);
    assert_eq!(Team::of_seat(3), Team::Yellow);
    // Each seat looks at its own fort.
    for seat in 0..4 {
        let fort = world.terrain.fort(Team::of_seat(seat)).pos;
        let middle = world.controls[seat].camera + vec2(SCREEN_W / 2.0, VIEW_H / 2.0);
        assert!(middle.distance(fort) < 260.0, "seat {seat} looks at {middle:?}, its fort at {fort:?}");
    }
    assert!(world.ai.side(Team::Green).on && world.ai.side(Team::Yellow).on);
    for _ in 0..10 {
        as_seat(&mut world, 3, Input::AWAY);
    }
    assert!(world.ai.side(Team::Yellow).on, "a seat away is no person");

    as_seat(&mut world, 2, common::at((100, 100)));
    assert!(world.controls[2].played);
    assert!(!world.ai.side(Team::Green).on, "green's computer gave way to seat 2");
    assert!(world.ai.side(Team::Yellow).on);
    assert!(texts(&world, 2).iter().any(|t| t == "You ride for green, with blue, against red and yellow"));
    as_seat(&mut world, 3, common::at((100, 100)));
    assert!(!world.ai.side(Team::Yellow).on, "yellow's computer gave way to seat 3");

    // Seat 2's panel recruits for green.
    as_seat(&mut world, 2, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Play);
    world.economy.money = [0, 0, 1000, 0];
    let button = hud::button(&world, 2, Action::Recruit { kind: Kind::Pistolero });
    assert!(button.enabled);
    let c = button.rect.center();
    let events = click_as(&mut world, 2, (c.x as i32, c.y as i32), false);
    assert!(events.iter().any(|e| matches!(e, Event::Enlisted { team: Team::Green, kind: Kind::Pistolero })));
    assert!(world.economy.money(Team::Green) < 1000);
}

#[test]
fn a_seat_whose_side_has_no_fort_in_the_mode_watches() {
    let mut world = of_mode(Mode::Duel);
    assert!(!world.seated(2) && !world.seated(3));
    as_seat(&mut world, 2, common::at((100, 100)));
    assert!(texts(&world, 2).iter().any(|t| t == "No green fort here: you watch, or pick a bigger match"));
    // A watcher may still choose a bigger match on the title.
    let (_, r) = hud::mode_buttons().find(|(mode, _)| *mode == Mode::Three).expect("the button");
    let c = r.center();
    click_as(&mut world, 2, (c.x as i32, c.y as i32), false);
    assert_eq!(world.tuning.mode, Mode::Three);
    assert!(world.seated(2) && !world.seated(3));
    assert!(!world.ai.side(Team::Green).on, "seat 2 kept its side through the new match");

    // In play a watcher has no buttons, says so, and orders nothing.
    as_seat(&mut world, 3, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Play);
    assert!(hud::buttons(&world, 3).is_empty());
    assert!(texts(&world, 3).iter().any(|t| t == "YELLOW HAS NO FORT HERE"));
    let before = world.squads.clone();
    click_as(&mut world, 3, (240, 120), false);
    click_as(&mut world, 3, (300, 150), true);
    assert!(world.controls[3].selected.is_empty());
    assert_eq!(world.squads.len(), before.len());

    // The end, as a watcher sees it.
    for fort in &mut world.terrain.forts {
        if fort.team != Team::Blue {
            fort.hp = 0.0;
        }
    }
    as_seat(&mut world, 0, Input::NONE);
    assert_eq!(world.screen, Screen::Won);
    let seen = texts(&world, 3);
    assert!(seen.iter().any(|t| t == "THE MATCH IS OVER"), "{seen:?}");
    assert!(seen.iter().any(|t| t == "Blue holds the territory."), "{seen:?}");
}

#[test]
fn a_match_of_four_tracks_passes_the_determinism_restore_and_per_step_checks() {
    let tuning = Tuning { start: "match".into(), mode: Mode::Teams, ..Tuning::default() };
    let script = Script::parse_inline(
        "@200,100:20 mouse_left@120,60:3 wait:100          | @240,120:10 mouse_left@300,90:3 wait:100          | @220,110:10 mouse_left@200,80:3 @300,100:3 mouse_right@300,150:2 wait:100          | away:30 @240,120:10 mouse_left@330,180:3 mouse_right@100,120:2 wait:100",
    )
    .expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}

#[test]
fn a_match_of_two_tracks_passes_the_determinism_restore_and_per_step_checks() {
    let tuning = Tuning { start: "match".into(), ..Tuning::default() };
    let script = Script::parse_inline(
        "@200,100:20 mouse_left@120,60:3 @300,100:3 mouse_right@300,150:2 wait:200 \
         | @240,120:10 mouse_left@300,90:3 @200,40:3 mouse_right@100,120:2 wait:200",
    )
    .expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}

#[test]
fn each_seat_hears_the_battle_and_only_its_own_side_s_news() {
    let blue = Team::Blue;
    let red = Team::Red;
    let hear = |event: Event| [World::sound_seat(&event, 0), World::sound_seat(&event, 1)];
    // Both hear the guns, the blasts and a claim taken.
    assert_eq!(hear(Event::Shot { squad: 1, kind: Kind::Rifleman, x: 0, y: 0 }), [Some("rifle"); 2]);
    assert_eq!(hear(Event::Blast { team: red, x: 0, y: 0 }), [Some("blast"); 2]);
    assert_eq!(hear(Event::ClaimTaken { claim: 1, team: red }), [Some("claim"); 2]);
    // A side's own news, its seat alone.
    assert_eq!(hear(Event::UnderFire { squad: 1, team: red, x: 0, y: 0 }), [None, Some("ricochet")]);
    assert_eq!(hear(Event::UnderFire { squad: 1, team: blue, x: 0, y: 0 }), [Some("ricochet"), None]);
    assert_eq!(hear(Event::Recruited { squad: 1, team: red, kind: Kind::Pistolero }), [None, Some("recruit")]);
    let building = rts::buildings::Kind::Gunsmith;
    assert_eq!(hear(Event::Built { building: 1, team: red, kind: building }), [None, Some("hammer")]);
    assert_eq!(hear(Event::BuildStarted { building: 1, team: blue, kind: building }), [Some("hammer"), None]);
    // The win for one seat is the loss for the other.
    assert_eq!(hear(Event::FortDestroyed { team: red }), [Some("win"), Some("loss")]);
    assert_eq!(hear(Event::FortDestroyed { team: blue }), [Some("loss"), Some("win")]);
    // Seat 0's are the game's sounds of one player.
    for event in [Event::FortDestroyed { team: red }, Event::UnderFire { squad: 1, team: red, x: 0, y: 0 }] {
        assert_eq!(World::sound(&event), World::sound_seat(&event, 0));
    }
}

/// The engine's A113: a seat hears the guns and the blasts from the middle
/// of its view, quieter the farther they are and to their side, and the
/// news wherever it looks.
#[test]
fn each_seat_hears_the_guns_from_its_own_view() {
    use engine::sound::{Heard, heard_by};
    let world = common::world("match");
    let ear = |seat: usize| world.controls[seat].camera + vec2(SCREEN_W / 2.0, VIEW_H / 2.0);
    assert_eq!(World::ear(&world, 0), Some((ear(0).x, ear(0).y)));
    assert_eq!(World::HEARING, 720.0);
    let shot = |p: Vec2| Event::Shot { squad: 1, kind: Kind::Rifleman, x: p.x as i32, y: p.y as i32 };

    // In the middle of blue's view: as loud as it is, in both ears.
    let middle = vec2(ear(0).x.round(), ear(0).y.round());
    let here = shot(middle);
    let heard = heard_by(&world, &here, 0);
    assert!(heard.level > 0.999 && heard.pan.abs() < 0.01, "{heard:?}");
    // At the right edge of the view: a quarter quieter, half to the right.
    let edge = heard_by(&world, &shot(middle + vec2(240.0, 0.0)), 0);
    assert!((edge.level - 20.0 / 27.0).abs() < 1e-3 && (edge.pan - 0.5).abs() < 1e-3, "{edge:?}");
    // By blue's fort, red at its own across the map hears nothing of it.
    assert!(ear(0).distance(ear(1)) > World::HEARING, "{:?} {:?}", ear(0), ear(1));
    assert_eq!(heard_by(&world, &here, 1).level, 0.0);
    // A tower and a blast are placed too; the news is not.
    let red = Team::Red;
    let tower = Event::TowerShot { building: 1, team: red, x: 0, y: 0 };
    assert_eq!(World::sound_at(&tower), Some((0.0, 0.0)));
    assert_eq!(World::sound_at(&Event::Blast { team: red, x: 5, y: 6 }), Some((5.0, 6.0)));
    for news in [
        Event::ClaimTaken { claim: 1, team: red },
        Event::UnderFire { squad: 1, team: red, x: 0, y: 0 },
        Event::FortDestroyed { team: red },
    ] {
        assert_eq!(World::sound_at(&news), None, "{news:?}");
        assert_eq!(heard_by(&world, &news, 1), Heard::MIDDLE);
    }
}
