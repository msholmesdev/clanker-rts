//! Field works: placed from the works' page or by the computer, paid for,
//! built by squads standing at the site, paid back when left. The barricade's
//! pieces are cover for anyone behind them and blasts break them.

mod common;

use common::{click, click_on, ids, place, press, right_at, run_until, screen, step};
use engine::prelude::*;
use rts::hud::{self, Action};
use rts::squads::{Kind, Order, Team};
use rts::tnt;
use rts::works::{self, Work};
use rts::{Event, World};

/// An open stretch of ground, south-west of the middle.
const OPEN: Vec2 = vec2(568.0, 728.0);

/// A world of the `path` start with its squads gone, blue with money, the
/// camera on the open ground.
fn open_world() -> World {
    let mut world = common::world("path");
    world.squads.clear();
    world.economy.money[Team::Blue.index()] = 1000;
    world.economy.money[Team::Red.index()] = 1000;
    world.controls[0].camera = rts::view::centered_on(OPEN);
    world
}

fn site_of(world: &World, team: Team) -> Option<works::Site> {
    world.works.sites.iter().find(|site| site.team == team).cloned()
}

#[test]
fn the_works_page_places_a_barricade_that_its_squad_builds() {
    let mut world = open_world();
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN);
    click_on(&mut world, rifles, false);
    press(&mut world, Action::Works);
    assert!(world.controls[0].works_page);
    let button = hud::button(&world, 0, Action::Place { work: Work::Barricade });
    assert!(button.enabled, "a squad on foot is selected and blue has the money");
    assert_eq!(button.label, world.tuning.works.barricade.to_string());
    press(&mut world, Action::Place { work: Work::Barricade });
    assert_eq!(world.controls[0].placing, Some(Work::Barricade));
    let money = world.economy.money(Team::Blue);
    let spot = OPEN + vec2(40.0, 0.0);
    let p = screen(&world, spot);
    let events = click(&mut world, p, false);
    assert!(events.iter().any(|e| matches!(e, Event::WorkBegun { work: Work::Barricade, .. })), "{events:?}");
    assert_eq!(world.controls[0].placing, None, "one click places it");
    assert_eq!(world.economy.money(Team::Blue), money - world.tuning.works.barricade);
    let site = site_of(&world, Team::Blue).expect("its site");
    assert!(site.across, "east of the squad, it runs north and south across its line");
    assert_eq!(world.squad(rifles).map(|s| s.orders.clone()), Some(vec![Order::Build { site: site.id }]));

    // The squad walks over and builds: one squad, `barricade_steps` of work.
    let mut done = Vec::new();
    let steps = run_until(&mut world, 1200, |world| world.works.sites.is_empty());
    assert!(steps < 1200, "built in {steps} steps");
    assert!(steps >= world.tuning.works.barricade_steps, "a squad does a step of work a step");
    done.extend(step(&mut world, Input::NONE));
    let pieces: Vec<_> = world.terrain.cover.iter().filter(|cover| cover.kind.barricade()).collect();
    assert_eq!(pieces.len(), world.tuning.works.barricade_pieces as usize);
    for piece in &pieces {
        assert!((piece.pos.x - site.at.x).abs() < 0.5, "a row north and south: {:?}", piece.pos);
    }
    let squad = world.squad(rifles).expect("the riflemen");
    assert!(squad.orders.is_empty(), "the order is done");
    assert!(squad.pos.x < site.at.x, "it stands behind its barricade, on its own side");
}

#[test]
fn a_barricade_cuts_shots_at_its_builders_front_men_and_a_blast_breaks_it() {
    let mut world = open_world();
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN);
    assert!(place(&mut world, Team::Blue, Work::Barricade, OPEN + vec2(40.0, 0.0), &[rifles]));
    run_until(&mut world, 1200, |world| world.works.sites.is_empty());
    common::steps(&mut world, Input::NONE, 60);
    let squad = world.squad(rifles).expect("the riflemen").clone();
    let line = OPEN.x + 40.0;
    // A shooter far to the east, level with the squad.
    let shooter = vec2(line + 100.0, squad.pos.y);
    let front = squad.men.iter().map(|man| man.pos.x).fold(f32::MIN, f32::max);
    let cover = &world.tuning.cover.clone();
    for man in squad.men.iter().filter(|man| man.pos.x > front - 1.0) {
        let cut = world.terrain.cover(man.pos, shooter, cover);
        assert_eq!(cut, cover.barricade, "the front man at {:?} is behind it", man.pos);
    }
    // From the west, the barricade is in front of no one.
    let behind = vec2(OPEN.x - 100.0, squad.pos.y);
    for man in &squad.men {
        assert_eq!(world.terrain.cover(man.pos, behind, cover), 0.0);
    }
    // Red standing east of it gets its cover too.
    let red = world.spawn(Team::Red, Kind::Rifleman, vec2(line + 9.0, squad.pos.y));
    let red_man = world.squad(red).expect("red").men.iter().map(|man| man.pos).fold(vec2(f32::MAX, 0.0), |a, b| if b.x < a.x { b } else { a });
    assert!(world.terrain.cover(red_man, vec2(line - 100.0, red_man.y), cover) > 0.0, "either side");
    world.squads.retain(|squad| squad.team == Team::Blue);

    // A stick on its middle breaks the pieces it reaches, and they are taken
    // away.
    let mut events = Vec::new();
    tnt::blast(&mut world.squads, &mut world.terrain, &world.tuning.tnt, vec2(line, squad.pos.y), 20.0, &mut events);
    let broken = events.iter().filter(|e| matches!(e, Event::CoverBroken { .. })).count();
    assert!(broken >= 2, "{events:?}");
    step(&mut world, Input::NONE);
    let left = world.terrain.cover.iter().filter(|cover| cover.kind.barricade()).count();
    assert_eq!(left, world.tuning.works.barricade_pieces as usize - broken, "broken pieces go");
    assert!(world.terrain.cover.iter().all(|cover| !cover.kind.barricade() || !cover.broken()));
}

#[test]
fn a_site_left_by_every_builder_goes_and_is_paid_back() {
    let mut world = open_world();
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN);
    let money = world.economy.money(Team::Blue);
    assert!(place(&mut world, Team::Blue, Work::Barricade, OPEN + vec2(30.0, 0.0), &[rifles]));
    common::steps(&mut world, Input::NONE, 120);
    assert!(site_of(&world, Team::Blue).is_some_and(|site| site.left < world.tuning.works.barricade_steps));
    click_on(&mut world, rifles, false);
    let events = press(&mut world, Action::Stop);
    let events: Vec<Event> = events.into_iter().chain(step(&mut world, Input::NONE)).collect();
    assert!(events.iter().any(|e| matches!(e, Event::WorkLeft { team: Team::Blue, .. })), "{events:?}");
    assert!(world.works.sites.is_empty());
    assert_eq!(world.economy.money(Team::Blue), money, "its cost back");
}

#[test]
fn a_right_click_on_a_site_sends_squads_to_build_it_and_two_build_faster() {
    let mut world = open_world();
    let a = world.spawn(Team::Blue, Kind::Pistolero, OPEN);
    let b = world.spawn(Team::Blue, Kind::Rifleman, OPEN + vec2(0.0, 30.0));
    assert!(place(&mut world, Team::Blue, Work::Barricade, OPEN + vec2(40.0, 10.0), &[a]));
    let site = site_of(&world, Team::Blue).expect("the site");
    click_on(&mut world, b, false);
    right_at(&mut world, site.at, false);
    assert_eq!(world.squad(b).map(|s| s.orders.clone()), Some(vec![Order::Build { site: site.id }]));
    let steps = run_until(&mut world, 1200, |world| world.works.sites.is_empty());
    assert!(steps < world.tuning.works.barricade_steps, "two squads: {steps} steps");
}

#[test]
fn builders_put_down_their_guns() {
    let mut world = open_world();
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN);
    world.spawn(Team::Red, Kind::Pistolero, OPEN + vec2(70.0, 0.0));
    assert!(place(&mut world, Team::Blue, Work::Barricade, OPEN + vec2(-30.0, 0.0), &[rifles]));
    let mut fired = false;
    for _ in 0..120 {
        let events = step(&mut world, Input::NONE);
        fired |= events.iter().any(|e| matches!(e, Event::Shot { squad, .. } if *squad == rifles));
    }
    assert!(!fired, "the builders fired");
    world.works.sites.clear();
    if let Some(squad) = world.squads.iter_mut().find(|s| s.id == rifles) {
        squad.stop();
    }
    let mut fired = false;
    for _ in 0..120 {
        let events = step(&mut world, Input::NONE);
        fired |= events.iter().any(|e| matches!(e, Event::Shot { squad, .. } if *squad == rifles));
    }
    assert!(fired, "with the work done they fire again");
}

#[test]
fn placing_needs_a_builder_the_money_and_open_ground() {
    let mut world = open_world();
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN);
    let wagon = world.spawn(Team::Blue, Kind::Gunner, OPEN + vec2(0.0, 40.0));
    assert!(!place(&mut world, Team::Blue, Work::Barricade, OPEN + vec2(30.0, 0.0), &[wagon]), "a wagon builds nothing");
    let rock = vec2(92.0 * 8.0 + 4.0, 30.0 * 8.0 + 4.0);
    assert!(!world.terrain.open(rock));
    assert!(!place(&mut world, Team::Blue, Work::Barricade, rock, &[rifles]), "not on rock");
    world.economy.money[Team::Blue.index()] = world.tuning.works.barricade - 1;
    assert!(!place(&mut world, Team::Blue, Work::Barricade, OPEN + vec2(30.0, 0.0), &[rifles]));
    world.economy.money[Team::Blue.index()] = 1000;
    assert!(place(&mut world, Team::Blue, Work::Barricade, OPEN + vec2(30.0, 0.0), &[rifles]));
    assert!(!place(&mut world, Team::Blue, Work::Barricade, OPEN + vec2(32.0, 2.0), &[rifles]), "not on another site");

    // The panel: greyed with no builder selected, and the tooltip says why.
    click_on(&mut world, wagon, false);
    press(&mut world, Action::Works);
    let button = hud::button(&world, 0, Action::Place { work: Work::Barricade });
    assert!(!button.enabled);
    let tip = rts::tooltips::of(&world, 0, &button).text().join("\n");
    assert!(tip.contains("Select a squad on foot"), "{tip}");
    // WORKS again turns the row back to the recruits.
    press(&mut world, Action::Works);
    assert!(!world.controls[0].works_page);
    assert!(hud::buttons(&world, 0).iter().any(|b| b.action == Action::Recruit { kind: Kind::Pistolero }));
}

#[test]
fn placing_is_put_away_by_a_right_click_stop_or_losing_the_builders() {
    let mut world = open_world();
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN);
    click_on(&mut world, rifles, false);
    press(&mut world, Action::Works);
    press(&mut world, Action::Place { work: Work::Barricade });
    assert!(world.controls[0].placing.is_some());
    let p = screen(&world, OPEN + vec2(50.0, 0.0));
    common::right_click(&mut world, p, false);
    assert_eq!(world.controls[0].placing, None);
    assert!(world.squad(rifles).is_some_and(|s| s.orders.is_empty()), "the right click that put it away ordered nothing");
    press(&mut world, Action::Place { work: Work::Barricade });
    press(&mut world, Action::Stop);
    assert_eq!(world.controls[0].placing, None);
    press(&mut world, Action::Place { work: Work::Barricade });
    let p = screen(&world, OPEN + vec2(0.0, 80.0));
    click(&mut world, p, false);
    assert!(world.works.sites.len() == 1, "the click placed it");
    press(&mut world, Action::Place { work: Work::Barricade });
    // A click on nothing selects nothing: the builder is gone from the hand.
    world.controls[0].selected.clear();
    step(&mut world, Input::NONE);
    assert_eq!(world.controls[0].placing, None);
    let _ = ids(&world, Team::Blue);
}

/// A charge of `team`'s buried at `at`.
fn bury(world: &mut World, team: Team, at: Vec2) -> u32 {
    let id = world.ids.next_id();
    world.works.charges.push(works::Charge { id, team, pos: at });
    id
}

fn sprung(events: &[Event], id: u32) -> bool {
    events.iter().any(|e| matches!(e, Event::ChargeSprung { charge, .. } if *charge == id))
}

#[test]
fn dynamiters_dig_a_charge_with_the_powder_house_standing() {
    let mut world = open_world();
    let rifles = world.spawn(Team::Blue, Kind::Rifleman, OPEN);
    let tnt = world.spawn(Team::Blue, Kind::Dynamiter, OPEN + vec2(0.0, 30.0));
    assert!(!place(&mut world, Team::Blue, Work::Charge, OPEN + vec2(40.0, 0.0), &[tnt]), "no powder house");
    let bt = world.tuning.buildings.clone();
    rts::buildings::raise(&mut world.terrain, Team::Blue, rts::buildings::Kind::PowderHouse, &bt);
    assert!(!place(&mut world, Team::Blue, Work::Charge, OPEN + vec2(40.0, 0.0), &[rifles]), "riflemen dig none");
    assert!(place(&mut world, Team::Blue, Work::Charge, OPEN + vec2(40.0, 0.0), &[rifles, tnt]));
    assert!(world.squad(rifles).is_some_and(|s| s.orders.is_empty()), "only the dynamiters go");
    let events = common::steps(&mut world, Input::NONE, 900);
    assert!(events.iter().any(|e| matches!(e, Event::WorkDone { work: Work::Charge, .. })));
    assert_eq!(world.works.charges.len(), 1);
    assert_eq!(world.works.charges[0].pos, OPEN + vec2(40.0, 0.0));
    // Our own men walk over it and nothing happens.
    if let Some(squad) = world.squads.iter_mut().find(|s| s.id == rifles) {
        squad.order(Order::Move { to: OPEN + vec2(40.0, 0.0) }, false);
    }
    let events = common::steps(&mut world, Input::NONE, 300);
    assert!(!events.iter().any(|e| matches!(e, Event::ChargeSprung { .. })), "{events:?}");
    assert_eq!(world.works.charges.len(), 1);

    // At most `charges_most`, buried and being dug.
    let most = world.tuning.works.charges_most;
    for i in 1..most {
        bury(&mut world, Team::Blue, OPEN + vec2(-60.0 * i as f32, 60.0));
    }
    assert_eq!(
        works::can_place(&world, Team::Blue, Work::Charge, &[tnt]),
        Err(works::Blocked::Most)
    );
}

#[test]
fn a_charge_blows_under_a_foe_and_hurts_all_in_its_radius() {
    let mut world = open_world();
    let charge = bury(&mut world, Team::Blue, OPEN);
    let red = world.spawn(Team::Red, Kind::Pistolero, OPEN + vec2(60.0, 0.0));
    let blue = world.spawn(Team::Blue, Kind::Rifleman, OPEN + vec2(-14.0, 0.0));
    if let Some(squad) = world.squads.iter_mut().find(|s| s.id == red) {
        squad.order(Order::Move { to: OPEN + vec2(-60.0, 0.0) }, false);
    }
    let mut events = Vec::new();
    let steps = run_until(&mut world, 600, |world| world.works.charges.is_empty());
    assert!(steps < 600);
    events.extend(common::steps(&mut world, Input::NONE, 40));
    assert!(events.iter().any(|e| matches!(e, Event::Blast { team: Team::Blue, .. })), "{events:?}");
    let hurt = |world: &World, id: u32| {
        world.squad(id).is_none_or(|s| s.men.iter().any(|m| m.hp < 10.0) || s.men.len() < 5)
    };
    assert!(hurt(&world, red), "the foe over it");
    assert!(hurt(&world, blue), "and blue's own men by it: a blast hurts all");
    let _ = charge;
}

#[test]
fn an_ally_walks_over_a_charge_and_a_blast_sets_it_off() {
    let tuning = rts::Tuning { start: "path".into(), mode: rts::modes::Mode::Teams, ..rts::Tuning::default() };
    let mut world = World::new(1, tuning);
    world.squads.clear();
    assert!(!world.terrain.foes(Team::Blue, Team::Green));
    let at = world.terrain.nearest_open(world.terrain.fort(Team::Blue).gate() + vec2(60.0, 0.0));
    let charge = bury(&mut world, Team::Blue, at);
    world.spawn(Team::Green, Kind::Pistolero, at);
    let events = common::steps(&mut world, Input::NONE, 60);
    assert!(!sprung(&events, charge), "an ally lights none");
    world.squads.clear();
    // A blast in reach lights it, and it blows `charge_fuse` steps on.
    let mut events = Vec::new();
    let tick = world.clock;
    world.combat.tnt.sticks.push(tnt::Stick {
        team: Team::Red,
        squad: 0,
        from: at + vec2(12.0, 0.0),
        to: at + vec2(12.0, 0.0),
        damage: 3.0,
        thrown: tick,
        lands: tick,
        blows: tick + 1,
        peak: 4.0,
    });
    events.extend(step(&mut world, Input::NONE));
    assert!(sprung(&events, charge), "{events:?}");
    let blasts = |events: &[Event]| events.iter().filter(|e| matches!(e, Event::Blast { team: Team::Blue, .. })).count();
    let fuse = world.tuning.works.charge_fuse;
    let before: Vec<Event> = common::steps(&mut world, Input::NONE, fuse - 1);
    assert_eq!(blasts(&before), 0);
    let after = common::steps(&mut world, Input::NONE, 2);
    assert_eq!(blasts(&after), 1);
}

#[test]
fn the_works_start_holds_and_passes_the_engine_s_checks() {
    let tuning = rts::Tuning { start: "works".into(), ..rts::Tuning::default() };
    let script = Script::parse_inline("@200,100:30 wait:600").expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
}
