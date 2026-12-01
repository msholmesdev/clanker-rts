//! What the tests share: a world at a start, and steps with the mouse.
#![allow(dead_code)]

use engine::prelude::*;
use rts::{Event, Tuning, World};

/// A world at the start `name` of `src/scenarios.rs`, past the title.
pub fn world(name: &str) -> World {
    World::new(1, Tuning { start: name.into(), ..Tuning::default() })
}

pub fn step(world: &mut World, input: Input) -> Vec<Event> {
    let mut events = Vec::new();
    world.step(&input, &mut events);
    events
}

pub fn steps(world: &mut World, input: Input, n: u32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..n {
        world.step(&input, &mut events);
    }
    events
}

/// Steps with no input until every recruit blue paid for is out, at most a
/// minute; the events.
pub fn trained(world: &mut World) -> Vec<Event> {
    let blue = |world: &World| world.economy.training.iter().any(|t| t.team == rts::squads::Team::Blue);
    let mut events = Vec::new();
    for _ in 0..3600 {
        if !blue(world) {
            break;
        }
        world.step(&Input::NONE, &mut events);
    }
    assert!(!blue(world), "recruits still training after a minute");
    events
}

/// The canvas pixel over a world point, with the camera as it is.
pub fn screen(world: &World, p: Vec2) -> (i32, i32) {
    let s = p - world.controls[0].camera;
    (s.x.floor() as i32, s.y.floor() as i32)
}

/// The pointer at a pixel, nothing held.
pub fn at(pointer: (i32, i32)) -> Input {
    Input { pointer: Some(pointer), ..Input::NONE }
}

/// A left click at a pixel: down a step, up a step. With `shift` held.
pub fn click(world: &mut World, pointer: (i32, i32), shift: bool) -> Vec<Event> {
    let mut events = step(world, Input { mouse_left: true, shift, ..at(pointer) });
    events.extend(step(world, Input { shift, ..at(pointer) }));
    events
}

/// A right click at a pixel, with `shift` held.
pub fn right_click(world: &mut World, pointer: (i32, i32), shift: bool) -> Vec<Event> {
    let mut events = step(world, Input { mouse_right: true, shift, ..at(pointer) });
    events.extend(step(world, Input { shift, ..at(pointer) }));
    events
}

/// A left drag from one pixel to another over a few steps.
pub fn drag(world: &mut World, from: (i32, i32), to: (i32, i32), shift: bool) {
    step(world, Input { mouse_left: true, shift, ..at(from) });
    step(world, Input { mouse_left: true, shift, ..at(((from.0 + to.0) / 2, (from.1 + to.1) / 2)) });
    step(world, Input { mouse_left: true, shift, ..at(to) });
    step(world, Input { shift, ..at(to) });
}

/// The pixel over the middle of a squad's first man's body.
pub fn on_squad(world: &World, id: u32) -> (i32, i32) {
    let squad = world.squad(id).expect("the squad is alive");
    screen(world, squad.men[0].pos + vec2(0.0, -5.0))
}

/// Ids of a team's squads.
pub fn ids(world: &World, team: rts::squads::Team) -> Vec<u32> {
    world.squads_of(team).map(|squad| squad.id).collect()
}

/// Runs until `done` or `limit` steps with no input; the steps taken.
pub fn run_until(world: &mut World, limit: u32, done: impl Fn(&World) -> bool) -> u32 {
    for n in 0..limit {
        if done(world) {
            return n;
        }
        step(world, Input::NONE);
        if let Err(problem) = world.check_invariants() {
            panic!("step {n}: {problem}");
        }
    }
    limit
}

/// A left click on a squad's first man.
pub fn click_on(world: &mut World, id: u32, shift: bool) -> Vec<Event> {
    let p = on_squad(world, id);
    click(world, p, shift)
}

/// A right click on a squad's first man.
pub fn right_on(world: &mut World, id: u32, shift: bool) -> Vec<Event> {
    let p = on_squad(world, id);
    right_click(world, p, shift)
}

/// The squads `chosen` of `team` paid to build `work` at `at`, as a click on
/// the works' page and then the spot would: whether it was placed.
pub fn place(world: &mut World, team: rts::squads::Team, work: rts::works::Work, at: Vec2, chosen: &[u32]) -> bool {
    rts::works::place(world, team, work, at, chosen, false, &mut Vec::new())
}

/// A left click on the middle of the panel button of seat 0 that does
/// `action`.
pub fn press(world: &mut World, action: rts::hud::Action) -> Vec<Event> {
    let r = rts::hud::button(world, 0, action).rect;
    click(world, (r.center().x as i32, r.center().y as i32), false)
}

/// A right click on a world point in the view.
pub fn right_at(world: &mut World, p: Vec2, shift: bool) -> Vec<Event> {
    let s = screen(world, p);
    right_click(world, s, shift)
}
