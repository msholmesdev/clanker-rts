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
    off_palette_of(&world)
}

/// Every pixel of the canvas `world` draws now that is not a color of
/// palette.txt, with one place it is.
fn off_palette_of(world: &World) -> Vec<(Color, (u32, u32))> {
    let palette: Vec<Color> = assets().palette().swatches().iter().map(|s| s.color).collect();
    let frame = render(world, Overlay::Off);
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
fn a_box_dragged_over_squads_on_the_move_keeps_to_the_palette() {
    // The box, the marks of the selected squads, and their marker on the
    // minimap are the palette's gold_light; the box has no see-through fill.
    let mut world = common::world("match");
    let blue: Vec<u32> = common::ids(&world, rts::squads::Team::Blue);
    world.controls[0].selected = blue.clone();
    common::right_click(&mut world, (300, 60), false);
    common::steps(&mut world, Input::NONE, 20);
    let mut held = common::at((100, 60));
    held.mouse_left = true;
    common::step(&mut world, held);
    held.pointer = Some((380, 200));
    common::steps(&mut world, held, 5);
    assert!(world.controls[0].drag.is_some() && world.squads.iter().any(|squad| squad.moving));
    let off = off_palette_of(&world);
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
    let mut cast = 0;
    for building in &world.terrain.buildings {
        let at = building.pos + SHADOW_AT;
        let shadow = commands.iter().position(|c| {
            c.tag.is_some_and(|t| t.kind == "shadow" && t.id == building.id)
                && matches!(c.op, Op::Sprite { name, pos, flip_x, .. }
                    if name == building.kind.shadow() && pos == at && flip_x == (building.team == Team::Red))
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
        assert_eq!(commands[shadow].blend, Blend::Darker);
        cast += 1;
    }
    assert!(cast >= 6, "{cast} buildings cast a shadow");
    for fort in [Team::Blue, Team::Red] {
        let i = commands
            .iter()
            .position(|c| {
                c.tag.is_some_and(|t| t.kind == "shadow" && t.id == fort.index() as u32)
                    && matches!(c.op, Op::Sprite { name: "fort_shadow", .. })
            })
            .expect("the fort's shadow is drawn");
        assert!(
            matches!(commands[i].op, Op::Sprite { pos, flip_x, .. }
                if pos == world.terrain.fort(fort).pos + SHADOW_AT && flip_x == (fort == Team::Red)),
            "{fort:?}'s fort's shadow"
        );
    }
    // The forts', buildings' and claims' shadows are one run of the engine's
    // rule 25, before any of them, so two that overlap darken the ground once.
    let shadows: Vec<usize> = (0..commands.len())
        .filter(|&i| commands[i].tag.is_some_and(|t| t.kind == "shadow") && matches!(commands[i].op, Op::Sprite { .. }))
        .collect();
    assert!(shadows.len() >= cast + 2 + world.terrain.claims.len(), "{} shadows", shadows.len());
    assert!(shadows.windows(2).all(|w| w[1] == w[0] + 1), "the shadows are not one run: {shadows:?}");
    assert!(shadows.iter().all(|&i| commands[i].blend == Blend::Darker));
    let first_standing = commands
        .iter()
        .position(|c| c.tag.is_some_and(|t| t.kind == "fort" || t.kind == "building" || t.kind == "claim"))
        .expect("the forts are drawn");
    assert!(shadows.last().is_some_and(|&i| i < first_standing), "a shadow is over a building");
}

#[test]
fn a_man_s_shadow_darkens_whatever_ground_he_stands_on_one_step_of_its_ramp() {
    // Not one fixed color: a shadow on grass is grass's darker step, on sand
    // sand's, as the mesas' shadows are.
    use engine::pixel_history_at;
    use rts::squads::{Kind, Team};
    let mut world = common::world("skirmish");
    let camera = world.controls[0].camera;
    for row in 0..4 {
        for col in 0..10 {
            world.spawn(Team::Blue, Kind::Pistolero, camera + vec2(24.0 + 46.0 * col as f32, 30.0 + 50.0 * row as f32));
        }
    }
    let mut list = DrawList::new();
    world.draw(&mut list);
    let palette = assets().palette();
    let darker = |c: Color| match palette.ramp_of(c) {
        Some((ramp, at)) if at > 0 => ramp.colors[at - 1],
        _ => c,
    };
    let shadows: Vec<usize> = (0..list.commands().len())
        .filter(|&i| {
            let c = &list.commands()[i];
            c.tag.is_some_and(|t| t.kind == "shadow") && matches!(c.op, Op::Rect { .. })
        })
        .collect();
    let (mut checked, mut overlapped, mut grounds) = (0, 0, Vec::new());
    for &index in &shadows {
        let Op::Rect { rect, .. } = list.commands()[index].op else { unreachable!() };
        // The rect's top-left pixel on the canvas, the camera snapped first.
        let (x, y) = (rect.x - camera.x.round(), rect.y - camera.y.round());
        if !(0.0..480.0).contains(&x) || !(0.0..230.0).contains(&y) {
            continue;
        }
        let writes = pixel_history_at(&list, assets(), (480, 270), Overlay::Off, x as u32, y as u32);
        let cast: Vec<_> = writes
            .iter()
            .filter(|w| matches!(w.by, engine::Writer::Command(i) if shadows.contains(&i)))
            .collect();
        let (Some(first), Some(last)) = (cast.first(), cast.last()) else { continue };
        // However many men's shadows cover it, the ground is one step darker.
        assert_eq!(last.after, darker(first.before), "the shadow at {x},{y} over {:?}", first.before);
        checked += 1;
        if cast.len() > 1 {
            overlapped += 1;
        }
        if !grounds.contains(&first.before) {
            grounds.push(first.before);
        }
    }
    assert!(checked >= 40, "{checked} shadow pixels checked");
    assert!(overlapped > 0, "no two shadows overlapped");
    assert!(grounds.len() >= 3, "the shadows fell on only {grounds:?}");
}

