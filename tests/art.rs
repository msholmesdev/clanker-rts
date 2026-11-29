//! The look: a frame keeps to the palette, and the ground drawn from the map's
//! `ground` lines agrees with the cells the game walks on.

mod common;

use engine::assets::{Assets, ground_patch};
use engine::prelude::*;
use engine::{Overlay, render};
use rts::World;

fn assets() -> &'static Assets {
    Assets::of::<World>().unwrap_or_else(|errors| panic!("assets: {errors}"))
}

/// Every pixel of the canvas a start draws after `frames` steps that is not a
/// color of palette.txt, with one place it is.
fn off_palette(start: &str, frames: u32) -> Vec<(Color, (u32, u32))> {
    let mut world = common::world(start);
    common::steps(&mut world, Input::NONE, frames);
    let palette: Vec<Color> = assets().palette().swatches().iter().map(|s| s.color).collect();
    let frame = render(&world, Overlay::Off);
    let mut off: Vec<(Color, (u32, u32))> = Vec::new();
    for y in 0..frame.height() {
        for x in 0..frame.width() {
            let c = frame.pixel(x, y);
            if !palette.contains(&c) && !off.iter().any(|(o, _)| *o == c) {
                off.push((c, (x, y)));
            }
        }
    }
    off
}

#[test]
fn a_match_draws_only_the_palette_s_colors() {
    // The ground, its shadows, the buildings' and the men's shadows and the
    // panel are all keys of the palette: nothing is multiplied or see-through
    // before a shot is fired.
    let off = off_palette("match", 25);
    assert!(off.is_empty(), "{} colors off the palette, such as {:?}", off.len(), &off[..off.len().min(4)]);
}

#[test]
fn the_mesas_are_drawn_where_the_rock_is() {
    // The rock's edge wanders off the grid by up to EDGE pixels (its `ground`
    // line's `edge`), no more: a man on open ground never stands deep in a
    // drawn mesa, and a rock cell never shows as open ground. At a corner, where
    // two edges blend, it reaches a pixel more.
    const EDGE: i64 = 3 + 1;
    let world = common::world("match");
    let map = &world.terrain.map;
    let (w, h) = (i64::from(map.width()) * 8, i64::from(map.height()) * 8);
    let pixels = ground_patch(assets(), map, (0, 0), (w, h)).expect("the map has ground");
    let rock = map.kinds().iter().position(|k| k.name == "rock").expect("a rock kind");
    let is_rock = |x: i64, y: i64| {
        let (c, r) = ((x / 8).clamp(0, w / 8 - 1), (y / 8).clamp(0, h / 8 - 1));
        map.kind(Cell { col: c as u32, row: r as u32 }) == Some("rock")
    };
    // Whether every cell within `d` pixels of (x, y), each way, is rock, or none is.
    let all = |x: i64, y: i64, d: i64, want: bool| {
        [(-d, -d), (d, -d), (-d, d), (d, d), (0, 0)].iter().all(|(dx, dy)| is_rock(x + dx, y + dy) == want)
    };
    let (mut out, mut eaten) = (0, 0);
    for y in 0..h {
        for x in 0..w {
            let drawn = pixels[(y * w + x) as usize].kind == rock;
            if drawn && all(x, y, EDGE, false) {
                out += 1;
            }
            if !drawn && all(x, y, EDGE, true) {
                eaten += 1;
            }
        }
    }
    assert_eq!((out, eaten), (0, 0), "rock drawn on open ground, open ground drawn on rock");
}

#[test]
fn every_building_casts_its_shadow_to_the_bottom_right_red_s_as_blue_s() {
    // A shadow is its building's silhouette moved SHADOW_AT after the flip, so
    // red's flipped buildings and fort cast theirs the way the mesas' fall, to
    // the bottom right, not mirrored to the left. An empty lot casts none.
    use rts::buildings::Stage;
    use rts::squads::Team;
    use rts::terrain::SHADOW_AT;
    let world = common::world("base");
    let mut list = DrawList::new();
    world.draw(&mut list);
    let commands = list.commands();
    let sprite_at = |name: &str| {
        commands.iter().position(|c| matches!(c.op, Op::Sprite { name: n, .. } if n == name))
    };
    let mut cast = 0;
    for building in &world.terrain.buildings {
        let at = building.pos + SHADOW_AT;
        let shadow = commands.iter().position(|c| {
            c.tag.is_some_and(|t| t.kind == "shadow" && t.id == building.id)
                && matches!(c.op, Op::Sprite { name, pos, flip_x, .. }
                    if name == building.kind.shadow(building.team) && pos == at && flip_x == (building.team == Team::Red))
        });
        if building.stage == Stage::Lot {
            assert!(shadow.is_none(), "an empty lot casts a shadow");
            continue;
        }
        let shadow = shadow.unwrap_or_else(|| panic!("{:?} {:?} casts no shadow at {at:?}", building.team, building.kind));
        let drawn = commands
            .iter()
            .position(|c| c.tag.is_some_and(|t| t.kind == "building" && t.id == building.id))
            .expect("the building is drawn");
        assert!(shadow < drawn, "a shadow is over its building");
        assert_eq!(commands[shadow].blend, Blend::Normal);
        cast += 1;
    }
    assert!(cast >= 6, "{cast} buildings cast a shadow");
    for (fort, shadow) in [(Team::Blue, "fort_shadow_blue"), (Team::Red, "fort_shadow_red")] {
        let i = sprite_at(shadow).expect("the fort's shadow is drawn");
        assert!(
            matches!(commands[i].op, Op::Sprite { pos, .. } if pos == world.terrain.fort(fort).pos + SHADOW_AT),
            "{fort:?}'s fort's shadow"
        );
    }
}
