//! The shops' upgrades: a click on a shop standing by blue's fort selects it,
//! and the panel sells its two upgrades; one bought comes after `order_steps`
//! and changes its side's squads (or its fort's pay, or men back) for as long
//! as the shop stands. A shop that burns loses them. The computer buys them by
//! its plan.

mod common;

use common::{click, screen, steps};
use engine::prelude::*;
use rts::ai::Step;
use rts::buildings::{self, Kind, Stage};
use rts::hud::{self, Action, Button};
use rts::improvements::{self, Improvement};
use rts::squads::{self, Order, Team};
use rts::{Event, Tuning, World, economy, tooltips};

fn press(world: &mut World, button: &Button) -> Vec<Event> {
    let c = button.rect.center();
    click(world, (c.x as i32, c.y as i32), false)
}

fn shop(world: &World, team: Team, kind: Kind) -> buildings::Building {
    buildings::of(&world.terrain, team, kind).expect("every fort has a lot of each kind").clone()
}

fn improve_buttons(world: &World) -> Vec<Button> {
    hud::buttons(world, 0).into_iter().filter(|b| matches!(b.action, Action::Improve { .. })).collect()
}

#[test]
fn a_click_on_a_standing_shop_sells_its_upgrades_and_one_bought_comes_in_its_time() {
    // The base start: blue's gunsmith stands, its powder house is half up.
    let mut world = common::world("base");
    let it = world.tuning.improvements.clone();
    world.economy.money[Team::Blue.index()] = 1000;
    assert!(improve_buttons(&world).is_empty(), "nothing selected, no upgrades");
    // A click on the powder house going up selects the fort, as before.
    let rising = shop(&world, Team::Blue, Kind::PowderHouse);
    let p = screen(&world, rising.pos);
    click(&mut world, p, false);
    assert!(world.controls[0].fort && world.controls[0].shop.is_none());
    assert!(improve_buttons(&world).is_empty());
    // A click on the gunsmith, here over its roof, selects it.
    let gunsmith = shop(&world, Team::Blue, Kind::Gunsmith);
    let p = screen(&world, gunsmith.pos + vec2(0.0, -20.0));
    click(&mut world, p, false);
    assert_eq!(world.controls[0].shop, Some(Kind::Gunsmith));
    assert!(!world.controls[0].fort && world.controls[0].claim.is_none() && world.controls[0].selected.is_empty());
    let buttons = improve_buttons(&world);
    let sold: Vec<Action> = buttons.iter().map(|b| b.action).collect();
    assert_eq!(
        sold,
        [Improvement::Repeaters, Improvement::Colts].map(|improvement| Action::Improve { improvement })
    );
    assert!(buttons.iter().all(|b| b.enabled), "{buttons:?}");
    assert_eq!(buttons[0].label, it.repeaters.to_string());
    // Bought: the money goes, and it is on its way.
    let events = press(&mut world, &buttons[0]);
    assert!(events.contains(&Event::Bought { team: Team::Blue, improvement: Improvement::Repeaters }));
    assert_eq!(world.economy.money(Team::Blue), 1000 - it.repeaters);
    assert!(!improvements::has(&world.terrain, Team::Blue, Improvement::Repeaters));
    let button = hud::button(&world, 0, Action::Improve { improvement: Improvement::Repeaters });
    assert!(!button.enabled && button.label.ends_with('%'), "{button:?}");
    // It comes after its steps, once.
    let events = steps(&mut world, Input::NONE, it.order_steps);
    let came = events.iter().filter(|e| matches!(e, Event::Improved { team: Team::Blue, improvement: Improvement::Repeaters }));
    assert_eq!(came.count(), 1);
    assert!(improvements::has(&world.terrain, Team::Blue, Improvement::Repeaters));
    let button = hud::button(&world, 0, Action::Improve { improvement: Improvement::Repeaters });
    assert_eq!((button.label.as_str(), button.enabled), ("OK", false));
    // Short of money, the other cannot be bought.
    world.economy.money[Team::Blue.index()] = it.colts - 1;
    assert!(!hud::button(&world, 0, Action::Improve { improvement: Improvement::Colts }).enabled);
    assert!(!improvements::buy(&mut world, Team::Blue, Improvement::Colts, &mut Vec::new()));
    // Not at a shop that does not stand: the livery is a ruin.
    world.economy.money[Team::Blue.index()] = 1000;
    assert!(!improvements::buy(&mut world, Team::Blue, Improvement::IronPlate, &mut Vec::new()));
    world.check_invariants().unwrap();
}

#[test]
fn each_upgrade_changes_its_sides_squads_and_not_the_others() {
    let mut world = common::world("shops");
    let it = world.tuning.improvements.clone();
    let base = world.tuning.squads.clone();
    world.terrain.buildings.iter_mut().for_each(|b| b.bought.clear());
    assert_eq!(improvements::arms(&world.terrain, &world.tuning, Team::Blue), base);
    for improvement in Improvement::ALL {
        improvements::grant(&mut world.terrain, Team::Blue, improvement);
    }
    let blue = improvements::arms(&world.terrain, &world.tuning, Team::Blue);
    assert_eq!(improvements::arms(&world.terrain, &world.tuning, Team::Red), base, "red has none");
    assert_eq!(blue.rifleman.reload, (base.rifleman.reload as f32 * it.repeaters_reload).round() as u32);
    assert!(blue.rifleman.reload < base.rifleman.reload);
    assert_eq!(blue.pistolero.damage, base.pistolero.damage * it.colts_damage);
    assert_eq!(blue.dynamiter.damage, base.dynamiter.damage * it.big_charges_damage);
    assert_eq!(blue.dynamiter.range, base.dynamiter.range * it.long_throw_range);
    for kind in [squads::Kind::Gunner, squads::Kind::Gatling] {
        assert_eq!(blue.of(kind).small_arms, base.of(kind).small_arms * it.iron_plate_share);
        assert_eq!(blue.of(kind).speed, base.of(kind).speed * it.fresh_horses_speed);
    }
    // What no upgrade touches is as it was.
    assert_eq!(blue.gatling.damage, base.gatling.damage);
    assert_eq!(blue.rifleman.range, base.rifleman.range);
    assert_eq!(blue.pistolero.hp, base.pistolero.hp);
    // The saloon's: men back quicker by the fort, and the fort pays more.
    let mend = buildings::mend_every(&world.terrain, Team::Blue, &world.tuning);
    let red_mend = buildings::mend_every(&world.terrain, Team::Red, &world.tuning);
    assert_eq!(red_mend, (world.tuning.forts.mend_every as f32 * world.tuning.buildings.saloon_mend).round() as u32);
    world.terrain.buildings.iter_mut().filter(|b| b.team == Team::Red).for_each(|b| b.bought.clear());
    let plain = buildings::mend_every(&world.terrain, Team::Red, &world.tuning);
    assert!(mend < plain, "{mend} with a doctor, {plain} without");
    let paid = economy::income(&world.terrain, &world.tuning, Team::Blue);
    assert_eq!(paid, economy::income(&world.terrain, &world.tuning, Team::Red) + it.faro_pay);
}

#[test]
fn repeaters_have_riflemen_fire_more_often() {
    let shots = |repeaters: bool| {
        let mut world = common::world("skirmish");
        buildings::raise(&mut world.terrain, Team::Blue, Kind::Gunsmith, &world.tuning.buildings.clone());
        if repeaters {
            improvements::grant(&mut world.terrain, Team::Blue, Improvement::Repeaters);
        }
        let events = steps(&mut world, Input::NONE, 400);
        let rifles: Vec<u32> = world.squads_of(Team::Blue).filter(|s| s.kind == squads::Kind::Rifleman).map(|s| s.id).collect();
        events.iter().filter(|e| matches!(e, Event::Shot { squad, .. } if rifles.contains(squad))).count()
    };
    let (without, with) = (shots(false), shots(true));
    assert!(with as f32 >= without as f32 * 1.2, "{with} shots with repeaters, {without} without");
}

#[test]
fn big_charges_are_thrown_and_a_long_throw_reaches_farther() {
    let mut world = common::world("dynamite");
    let it = world.tuning.improvements.clone();
    buildings::raise(&mut world.terrain, Team::Blue, Kind::PowderHouse, &world.tuning.buildings.clone());
    improvements::grant(&mut world.terrain, Team::Blue, Improvement::BigCharges);
    let n = common::run_until(&mut world, 900, |w| w.combat.tnt.sticks.iter().any(|s| s.team == Team::Blue));
    assert!(n < 900, "no stick thrown");
    let stick = world.combat.tnt.sticks.iter().find(|s| s.team == Team::Blue).unwrap();
    assert_eq!(stick.damage, world.tuning.squads.dynamiter.damage * it.big_charges_damage);
    // The long throw: idle where it stands, a little out of its range of a
    // red squad, it throws with the upgrade and not without.
    let reach = |long: bool| {
        let mut world = common::world("dynamite");
        buildings::raise(&mut world.terrain, Team::Blue, Kind::PowderHouse, &world.tuning.buildings.clone());
        if long {
            improvements::grant(&mut world.terrain, Team::Blue, Improvement::LongThrow);
        }
        let range = world.tuning.squads.dynamiter.range;
        let blue = common::ids(&world, Team::Blue)[0];
        let red = world.squads_of(Team::Red).next().unwrap().pos;
        let at = world.terrain.nearest_open(red + vec2(0.0, -range * 1.12));
        world.squads.retain(|s| s.team == Team::Red || s.id == blue);
        let squad = world.squads.iter_mut().find(|s| s.id == blue).unwrap();
        squad.pos = at;
        squad.men.iter_mut().for_each(|man| man.pos = at);
        squad.orders.clear();
        // Red holds its fire, so blue, holding, does not step up to answer it.
        world.squads.iter_mut().filter(|s| s.team == Team::Red).flat_map(|s| s.men.iter_mut()).for_each(|man| man.reload = 10_000);
        let events = steps(&mut world, Input::NONE, 60);
        events.iter().any(|e| matches!(e, Event::Thrown { squad } if *squad == blue))
    };
    assert!(!reach(false), "out of range without it");
    assert!(reach(true), "in range with it");
}

#[test]
fn iron_plate_cuts_shots_at_wagons_and_fresh_horses_roll_them_faster() {
    let rolled = |horses: bool| {
        let mut world = common::world("wagons");
        world.squads.retain(|s| s.team == Team::Blue);
        buildings::raise(&mut world.terrain, Team::Blue, Kind::Livery, &world.tuning.buildings.clone());
        if horses {
            improvements::grant(&mut world.terrain, Team::Blue, Improvement::FreshHorses);
        }
        let wagon = world.squads_of(Team::Blue).find(|s| s.kind == squads::Kind::Gunner).unwrap();
        let (id, from) = (wagon.id, wagon.pos);
        let to = world.terrain.nearest_open(from + vec2(0.0, 150.0));
        world.squads.iter_mut().find(|s| s.id == id).unwrap().order(Order::Move { to }, false);
        steps(&mut world, Input::NONE, 60);
        world.squad(id).unwrap().pos.distance(from)
    };
    let (slow, fast) = (rolled(false), rolled(true));
    assert!(fast > slow * 1.15, "{fast} with fresh horses, {slow} without");
    // Red riflemen shoot at blue's gun wagon: it loses less with iron plate.
    let lost = |plate: bool| {
        let mut world = common::world("wagons");
        buildings::raise(&mut world.terrain, Team::Blue, Kind::Livery, &world.tuning.buildings.clone());
        if plate {
            improvements::grant(&mut world.terrain, Team::Blue, Improvement::IronPlate);
        }
        let wagon = world.squads_of(Team::Blue).find(|s| s.kind == squads::Kind::Gunner).unwrap();
        let (id, at) = (wagon.id, wagon.pos);
        world.squads.retain(|s| s.id == id);
        world.spawn(Team::Red, squads::Kind::Rifleman, world.terrain.nearest_open(at + vec2(70.0, 0.0)));
        let wagons = [id];
        let hp = |w: &World| -> f32 { wagons.iter().filter_map(|id| w.squad(*id)).map(|s| s.men[0].hp).sum() };
        let before = hp(&world);
        steps(&mut world, Input::NONE, 240);
        before - hp(&world)
    };
    let (bare, plated) = (lost(false), lost(true));
    assert!(bare > 0.0, "the wagons were never hit");
    assert!(plated < bare * 0.9, "{plated} lost with iron plate, {bare} without");
}

#[test]
fn a_shop_that_burns_loses_its_upgrades_and_built_again_sells_them_again() {
    let mut world = common::world("shops");
    let base = world.tuning.squads.clone();
    let it = world.tuning.improvements.clone();
    steps(&mut world, Input::NONE, it.order_steps);
    assert!(improvements::has(&world.terrain, Team::Blue, Improvement::Repeaters));
    let gunsmith = shop(&world, Team::Blue, Kind::Gunsmith);
    let p = screen(&world, gunsmith.pos);
    click(&mut world, p, false);
    assert_eq!(world.controls[0].shop, Some(Kind::Gunsmith));
    world.terrain.buildings.iter_mut().find(|b| b.id == gunsmith.id).unwrap().hp = 0.0;
    let events = common::step(&mut world, Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::BuildingLost { team: Team::Blue, kind: Kind::Gunsmith, .. })));
    assert!(shop(&world, Team::Blue, Kind::Gunsmith).bought.is_empty());
    assert!(!improvements::has(&world.terrain, Team::Blue, Improvement::Repeaters));
    assert_eq!(improvements::arms(&world.terrain, &world.tuning, Team::Blue).rifleman, base.rifleman);
    assert_eq!(world.controls[0].shop, None, "a ruin is not selected");
    // The other shops keep theirs.
    assert!(improvements::left(&world.terrain, Team::Blue, Improvement::BigCharges).is_some());
    world.check_invariants().unwrap();
    // Built again, it sells them again.
    let mut events = Vec::new();
    assert!(buildings::build(&mut world, Team::Blue, Kind::Gunsmith, &mut events));
    let build = world.tuning.buildings.build_steps;
    steps(&mut world, Input::NONE, build);
    assert_eq!(shop(&world, Team::Blue, Kind::Gunsmith).stage, Stage::Standing);
    assert_eq!(improvements::left(&world.terrain, Team::Blue, Improvement::Repeaters), None);
    assert!(improvements::can_buy(&world, Team::Blue, Improvement::Repeaters));
}

#[test]
fn red_buys_its_upgrades_by_its_plan_once_the_shop_stands() {
    let mut world = common::world("base");
    world.squads.clear();
    let plan = world.tuning.ai.normal.plan.clone();
    for improvement in Improvement::ALL {
        assert!(plan.contains(&Step::Improve(improvement)), "the plan never buys {improvement:?}");
    }
    let at = plan.iter().position(|step| *step == Step::Improve(Improvement::Repeaters)).unwrap();
    world.ai.sides[Team::Red.index()].on = true;
    world.ai.sides[Team::Red.index()].next = at;
    world.economy.money[Team::Red.index()] = 1000;
    let events = steps(&mut world, Input::NONE, 31);
    assert!(events.contains(&Event::Bought { team: Team::Red, improvement: Improvement::Repeaters }));
    assert_eq!(world.ai.side(Team::Red).next, (at + 1) % plan.len());
    // With its shop down, the step is skipped and nothing is bought.
    let lot = world.terrain.buildings.iter_mut().find(|b| b.claim.is_none() && b.team == Team::Red && b.kind == Kind::Livery);
    let lot = lot.unwrap();
    lot.stage = Stage::Lot;
    lot.hp = 0.0;
    let at = plan.iter().position(|step| *step == Step::Improve(Improvement::IronPlate)).unwrap();
    world.ai.sides[Team::Red.index()].next = at;
    let money = world.economy.money(Team::Red);
    let events = steps(&mut world, Input::NONE, 30);
    assert!(!events.iter().any(|e| matches!(e, Event::Bought { team: Team::Red, .. })));
    assert_eq!(world.ai.side(Team::Red).next, (at + 1) % plan.len());
    assert!(world.economy.money(Team::Red) >= money);
}

#[test]
fn an_upgrades_tooltip_says_what_it_does_its_cost_and_how_far_it_has_come() {
    let mut world = common::world("shops");
    let it = world.tuning.improvements.clone();
    let gunsmith = shop(&world, Team::Blue, Kind::Gunsmith);
    let p = screen(&world, gunsmith.pos);
    click(&mut world, p, false);
    let tip = |world: &World, improvement| {
        tooltips::of(world, 0, &hud::button(world, 0, Action::Improve { improvement })).text().join("\n")
    };
    let colts = tip(&world, Improvement::Colts);
    assert!(colts.contains(&format!("${}", it.colts)), "{colts}");
    assert!(colts.contains("Pistoleros hit 30% harder."), "{colts}");
    assert!(colts.contains("Lost if the gunsmith burns."), "{colts}");
    assert!(colts.contains("Click: buy"), "{colts}");
    let repeaters = tip(&world, Improvement::Repeaters);
    assert!(repeaters.contains("On its way: 5"), "{repeaters}");
    for improvement in Improvement::ALL {
        let lost = format!("Lost if the {} burns.", improvement.shop().name());
        for line in improvement.does(&it).into_iter().chain([lost]) {
            assert!(line.len() <= 35, "too long for the box: {line}");
        }
    }
    world.economy.money[Team::Blue.index()] = 0;
    assert!(tip(&world, Improvement::Colts).contains(&format!("Need ${} more", it.colts)));
}

#[test]
fn buying_an_upgrade_passes_the_determinism_restore_and_per_step_checks() {
    // In the shops start: a click on the livery, iron plate bought from the
    // panel, and the repeaters coming.
    let world = common::world("shops");
    let livery = screen(&world, shop(&world, Team::Blue, Kind::Livery).pos);
    let tuning = Tuning { start: "shops".into(), ..Tuning::default() };
    let mut probe = world.clone();
    click(&mut probe, livery, false);
    let plate = hud::button(&probe, 0, Action::Improve { improvement: Improvement::IronPlate }).rect.center();
    let script = format!(
        "mouse_left@{},{} wait:2 mouse_left@{},{} wait:{}",
        livery.0,
        livery.1,
        plate.x as i32,
        plate.y as i32,
        world.tuning.improvements.order_steps + 10
    );
    let script = Script::parse_inline(&script).expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
    let mut runner = run.runner();
    runner.run_to(run.end());
    let end = runner.state();
    assert!(improvements::has(&end.terrain, Team::Blue, Improvement::IronPlate));
    assert!(improvements::has(&end.terrain, Team::Blue, Improvement::Repeaters));
    assert_eq!(end.controls[0].shop, Some(Kind::Livery));
}

#[test]
fn an_upgrade_bought_and_come_is_heard_by_its_side_and_marked_on_its_shop() {
    let bought = Event::Bought { team: Team::Blue, improvement: Improvement::Repeaters };
    let come = Event::Improved { team: Team::Blue, improvement: Improvement::Repeaters };
    assert_eq!((World::sound_seat(&bought, 0), World::sound_seat(&bought, 1)), (Some("till"), None));
    assert_eq!((World::sound_seat(&come, 0), World::sound_seat(&come, 1)), (Some("delivered"), None));
    // In the shops start blue's upgrades are coming and red's have come: a
    // mark over each shop an upgrade, an outline while it comes.
    let world = common::world("shops");
    let mut list = DrawList::new();
    world.draw_seat(1, &mut list);
    let marks = |team: Team, list: &DrawList| {
        let shops: Vec<u32> = world.terrain.buildings.iter().filter(|b| b.team == team && !b.bought.is_empty()).map(|b| b.id).collect();
        list.commands().iter().filter(|c| c.tag.is_some_and(|t| t.kind == "bought" && shops.contains(&t.id))).count()
    };
    let red: usize = world.terrain.buildings.iter().filter(|b| b.team == Team::Red).map(|b| b.bought.len()).sum();
    assert!(red > 0);
    // Two commands a mark: its frame, and its fill or outline.
    assert_eq!(marks(Team::Red, &list), red * 2);
}
