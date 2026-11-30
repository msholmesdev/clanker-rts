//! Tooltips: the panel button under the pointer shows what it builds or
//! recruits, its cost and why it cannot be had now, in a box over the view
//! above the button, gone when the pointer leaves it.

mod common;

use common::{at, click, screen, step};
use engine::prelude::*;
use rts::buildings::{self, Kind};
use rts::hud::{self, Action};
use rts::scenarios::{WATER, claim_near};
use rts::squads::{self, Team};
use rts::tooltips::{self, Tone, Tooltip};
use rts::view::{SCREEN_W, VIEW_H};
use rts::{Screen, World};

/// The pointer over the middle of `button` a step, and the tooltip then.
fn hover(world: &mut World, action: Action) -> Tooltip {
    let c = hud::button(world, 0, action).rect.center();
    step(world, at((c.x as i32, c.y as i32)));
    tooltips::tooltip(world, 0).expect("a tooltip over a button")
}

fn select_fort(world: &mut World) {
    let lot = buildings::of(&world.terrain, Team::Blue, Kind::Saloon).unwrap().pos;
    let p = screen(world, lot);
    click(world, p, false);
    assert!(world.controls[0].fort);
}

fn tooltip_commands(world: &World) -> usize {
    let mut list = DrawList::new();
    hud::draw(&mut list, world, 0);
    list.tagged("tooltip").count()
}

#[test]
fn a_build_button_hovered_says_what_it_unlocks_its_cost_and_the_money_short() {
    let mut world = common::world("match");
    select_fort(&mut world);
    let bt = world.tuning.buildings.clone();
    world.economy.money[Team::Blue.index()] = 1000;
    let tip = hover(&mut world, Action::Build { building: Kind::Gunsmith });
    assert_eq!(tip.title, "Gunsmith");
    assert_eq!(tip.cost, Some(bt.gunsmith));
    assert!(tip.lines.iter().any(|l| l.contains("riflemen")), "{tip:?}");
    assert_eq!(tip.status.as_ref().unwrap().1, Tone::Ready);
    assert!(tooltip_commands(&world) > 0);

    world.economy.money[Team::Blue.index()] = bt.livery - 30;
    let tip = hover(&mut world, Action::Build { building: Kind::Livery });
    assert_eq!(tip.status, Some(("Need $30 more".into(), Tone::Blocked)), "{tip:?}");

    // The saloon's numbers are the tuning's.
    let tip = hover(&mut world, Action::Build { building: Kind::Saloon });
    let cheaper = ((1.0 - bt.saloon_cost) * 100.0).round();
    assert!(tip.lines[0].contains(&format!("{cheaper}%")), "{tip:?}");

    // Every line fits the canvas, and the box sits over the view, on it.
    for kind in Kind::FORT {
        let tip = hover(&mut world, Action::Build { building: kind });
        let frame = tip.frame();
        assert!(frame.x >= 0.0 && frame.right() <= SCREEN_W && frame.y >= 0.0 && frame.bottom() <= VIEW_H, "{frame:?}");
    }
}

#[test]
fn a_rising_building_says_how_far_up_it_is() {
    let mut world = common::world("match");
    select_fort(&mut world);
    world.economy.money[Team::Blue.index()] = 1000;
    let button = hud::button(&world, 0, Action::Build { building: Kind::PowderHouse });
    let c = button.rect.center();
    click(&mut world, (c.x as i32, c.y as i32), false);
    let tip = hover(&mut world, Action::Build { building: Kind::PowderHouse });
    let (line, tone) = tip.status.unwrap();
    assert_eq!(tone, Tone::Busy);
    assert!(line.starts_with("Going up"), "{line}");
}

#[test]
fn an_upgrade_button_hovered_says_how_long_to_hold_the_claim() {
    let mut world = common::world("claim");
    let id = claim_near(&world, WATER);
    world.squads.clear();
    world.economy.money[Team::Blue.index()] = 1000;
    world.terrain.claims.iter_mut().find(|c| c.id == id).unwrap().owner = Some(Team::Blue);
    let p = screen(&world, WATER + vec2(-12.0, 4.0));
    click(&mut world, p, false);
    assert_eq!(world.controls[0].claim, Some(id));
    let tip = hover(&mut world, Action::Upgrade { kind: Kind::Stockade });
    assert_eq!(tip.title, "Stockade");
    let (line, tone) = tip.status.unwrap();
    assert!(line.starts_with("Hold the claim") && tone == Tone::Blocked, "{line}");
    world.terrain.claims.iter_mut().find(|c| c.id == id).unwrap().held = world.tuning.buildings.hold_steps;
    let tip = hover(&mut world, Action::Upgrade { kind: Kind::Mill });
    assert_eq!(tip.status.unwrap().1, Tone::Ready);
    assert!(tip.lines.iter().any(|l| l.contains(&format!("x{}", world.tuning.buildings.mill_pay))), "{:?}", tip.lines);
}

#[test]
fn a_locked_recruit_button_names_the_building_it_needs() {
    let mut world = common::world("match");
    let tip = hover(&mut world, Action::Recruit { kind: squads::Kind::Gatling });
    assert_eq!(tip.status.unwrap(), ("Needs the livery and gunsmith".into(), Tone::Blocked));
    let tip = hover(&mut world, Action::Recruit { kind: squads::Kind::Pistolero });
    assert_eq!(tip.cost, Some(world.tuning.squads.pistolero.cost));
}

#[test]
fn no_tooltip_off_the_buttons_or_off_the_match() {
    let mut world = common::world("match");
    step(&mut world, at((240, 100)));
    assert!(tooltips::tooltip(&world, 0).is_none());
    assert_eq!(tooltip_commands(&world), 0);
    hover(&mut world, Action::Recruit { kind: squads::Kind::Pistolero });
    world.screen = Screen::Paused;
    assert!(tooltips::tooltip(&world, 0).is_none());
}

#[test]
fn a_tooltip_draws_only_the_palette_s_colors() {
    use engine::assets::Assets;
    use engine::{Overlay, render};
    let mut world = common::world("match");
    world.economy.money[Team::Blue.index()] = 1000;
    select_fort(&mut world);
    // Ready in green, then short of money in red.
    for money in [1000, 0] {
        world.economy.money[Team::Blue.index()] = money;
        hover(&mut world, Action::Build { building: Kind::Saloon });
        let assets = Assets::of::<World>().unwrap_or_else(|errors| panic!("assets: {errors}"));
        let palette: Vec<Color> = assets.palette().swatches().iter().map(|s| s.color).collect();
        let frame = render(&world, Overlay::Off);
        let tip = tooltips::tooltip(&world, 0).unwrap().frame();
        for y in tip.y as u32..tip.bottom() as u32 {
            for x in tip.x as u32..tip.right() as u32 {
                let c = frame.pixel(x, y);
                assert!(palette.contains(&c), "{c:?} at {x},{y} is off the palette");
            }
        }
    }
}
