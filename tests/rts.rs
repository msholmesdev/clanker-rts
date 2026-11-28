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
    let camera = world.control.camera;
    common::steps(&mut world, Input { right: true, ..Input::NONE }, 20);
    assert_eq!(world.control.camera, camera);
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
fn shots_play_their_kind_s_sound() {
    use rts::squads::Kind;
    assert_eq!(World::sound(&Event::Shot { squad: 0, kind: Kind::Pistolero }), Some("pistol"));
    assert_eq!(World::sound(&Event::Shot { squad: 0, kind: Kind::Rifleman }), Some("rifle"));
}
