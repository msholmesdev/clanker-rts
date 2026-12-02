//! The game as a whole: its assets, its starts, the title and the pause, and a
//! run under the engine's checks.

mod common;

use std::path::Path;

use engine::assets::check_folder;
use engine::prelude::*;
use rts::scenarios::NAMES;
use rts::{Event, Screen, Tuning, World};

#[test]
fn the_assets_folder_is_the_asset_list_and_it_loads() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if let Err(problems) = check_folder(&folder, World::ASSETS) {
        panic!("assets:\n{problems}");
    }
}

#[test]
fn every_start_builds_and_holds_its_invariants() {
    for name in NAMES {
        let world = common::world(name);
        assert_eq!(world.screen, Screen::Play, "start {name}");
        assert!(!world.squads.is_empty(), "start {name} has no squads");
        world.check_invariants().unwrap_or_else(|problem| panic!("start {name}: {problem}"));
    }
}

#[test]
fn the_title_waits_for_a_click_or_start_and_start_pauses_play() {
    let mut world = World::new(1, Tuning::default());
    assert_eq!(world.screen, Screen::Title);
    common::steps(&mut world, Input::NONE, 30);
    assert_eq!(world.screen, Screen::Title);
    let events = common::step(&mut world, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Play);
    assert_eq!(events, [Event::Started]);
    common::step(&mut world, Input::NONE);
    common::step(&mut world, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Paused);
    // Paused, nothing moves: the camera stays under the keys.
    let camera = world.controls[0].camera;
    common::steps(&mut world, Input { right: true, ..Input::NONE }, 20);
    assert_eq!(world.controls[0].camera, camera);
    common::step(&mut world, Input { start: true, ..Input::NONE });
    assert_eq!(world.screen, Screen::Play);

    let mut world = World::new(1, Tuning::default());
    common::click(&mut world, (200, 100), false);
    assert_eq!(world.screen, Screen::Play, "a click leaves the title too");
}

#[test]
fn a_skirmish_passes_the_determinism_restore_and_per_step_checks() {
    let tuning = Tuning { start: "skirmish".into(), ..Tuning::default() };
    let script = Script::parse_inline("@200,100:30 wait:270").expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}

#[test]
fn matches_are_played_in_the_game_s_own_database() {
    let server = World::SERVER.expect("the game names its server");
    assert_eq!(server.database, "clanker-rts");
    assert!(Server::database_name_ok(server.database));
    assert!(server.uri.starts_with("https://"));
}

#[test]
fn shots_play_their_kind_s_sound() {
    use rts::squads::Kind;
    assert_eq!(World::sound(&Event::Shot { squad: 0, kind: Kind::Pistolero, x: 0, y: 0 }), Some("pistol"));
    assert_eq!(World::sound(&Event::Shot { squad: 0, kind: Kind::Rifleman, x: 0, y: 0 }), Some("rifle"));
}

#[test]
fn the_title_lists_every_control_on_the_canvas_and_none_overlaps() {
    use rts::hud::CONTROLS;
    let world = World::new(1, Tuning::default());
    let mut list = DrawList::new();
    world.draw(&mut list);
    // Each text drawn, with its left, top and right.
    let texts: Vec<(&str, f32, f32, f32)> = list
        .commands()
        .iter()
        .filter_map(|command| match &command.op {
            Op::Text { text, pos, .. } => Some((text.as_str(), pos.x, pos.y, pos.x + text.len() as f32 * 8.0)),
            _ => None,
        })
        .collect();
    for (control, action) in CONTROLS {
        let find = |s: &str| texts.iter().find(|t| t.0 == s).unwrap_or_else(|| panic!("no `{s}` on the title"));
        let (c, a) = (find(control), find(action));
        assert_eq!(c.2, a.2, "`{control}` and `{action}` on one line");
        assert!(c.3 + 8.0 <= a.1, "`{control}` runs into `{action}`");
        assert!(a.3 <= 470.0, "`{action}` runs off the box");
    }
    for &(text, left, _, right) in &texts {
        assert!(left >= 0.0 && right <= 480.0, "`{text}` is off the canvas");
    }
    for word in ["Click or press Enter to ride", "Stand on a claim to take it. Claims pay."] {
        assert!(texts.iter().any(|t| t.0 == word), "no `{word}` on the title");
    }
}
