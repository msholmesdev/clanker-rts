//! Claim upgrades: each claim has a lot beside it; its holder, once it has
//! held it `hold_steps`, can build one upgrade there from the panel: the stamp
//! mill pays more, the stockade cuts shots at its men in the ring and keeps
//! the claim from being taken until it burns, the hotel recruits. An upgrade
//! burns when its claim is lost. The computer builds them by its plan.

mod common;

use common::{click, run_until, screen, steps};
use engine::prelude::*;
use rts::ai::{self, Step};
use rts::buildings::{self, Building, Kind, Stage};
use rts::hud::{self, Action, Button};
use rts::scenarios::{DEPOT, NEAR_GOLD, WATER, claim_near};
use rts::squads::{self, Team};
use rts::{Event, Tuning, World, economy};

fn press(world: &mut World, button: &Button) -> Vec<Event> {
    let c = button.rect.center();
    click(world, (c.x as i32, c.y as i32), false)
}

/// Blue's lot of the claim.
fn lot(world: &World, claim: u32) -> Building {
    buildings::lot_of(&world.terrain, claim, Team::Blue).expect("every claim has a lot").clone()
}

fn is_upgrade(button: &Button) -> bool {
    matches!(button.action, Action::Upgrade { .. })
}

/// Blue's squads gone, and red pistoleros standing on the claim at `at`.
fn red_on(world: &mut World, at: Vec2) -> u32 {
    world.squads.retain(|squad| squad.team == Team::Red && squad.pos.distance(at) > 200.0);
    world.spawn(Team::Red, squads::Kind::Pistolero, at + vec2(0.0, 6.0))
}

#[test]
fn every_claim_has_a_lot_of_its_own_beside_it_on_solid_ground_and_the_middle_one_a_side() {
    let world = common::world("match");
    let middle = claim_near(&world, vec2(800.0, 480.0));
    let mut lots = Vec::new();
    for claim in &world.terrain.claims {
        for team in [Team::Blue, Team::Red] {
            let lot = buildings::lot_of(&world.terrain, claim.id, team).expect("every claim has a lot").clone();
            assert_eq!(lot.stage, Stage::Lot);
            assert!(lot.pos.distance(claim.pos) < 48.0, "claim {}'s lot is {} off", claim.id, lot.pos.distance(claim.pos));
            assert!(!world.terrain.open(lot.pos) && !world.terrain.open(lot.rect().pos() + vec2(1.0, 1.0)));
            // Clear of the ring, where men stand to take it.
            assert!(!economy::inside(claim, lot.nearest(claim.pos), world.tuning.economy.claim_radius - 4.0));
            if !lots.contains(&lot.id) {
                lots.push(lot.id);
            }
            // Red's are the twins of blue's; of the middle claim's, each side's on its half.
            let twin = claim_near(&world, rts::view::mirror(claim.pos));
            let twin = buildings::lot_of(&world.terrain, twin, team.other()).unwrap();
            assert!(twin.pos.distance(rts::view::mirror(lot.pos)) < 0.5);
            if claim.id == middle {
                assert_eq!(lot.team, team);
                assert_eq!(lot.pos.x < claim.pos.x, team == Team::Blue, "{team:?}'s lot of the middle claim");
            }
        }
    }
    assert_eq!(lots.len(), 8);
    assert_eq!(buildings::lots(&world.terrain, middle).count(), 2);
    // None of them is a fort's: the fort's buttons and `of` never see them.
    assert!(Kind::FORT.iter().all(|kind| buildings::of(&world.terrain, Team::Blue, *kind).unwrap().claim.is_none()));
}

#[test]
fn each_side_upgrades_the_middle_claim_on_its_own_lot_and_loses_it_with_the_claim() {
    let mut world = common::world("match");
    let bt = world.tuning.buildings.clone();
    let middle = claim_near(&world, vec2(800.0, 480.0));
    world.squads.clear();
    world.ai.sides.iter_mut().for_each(|side| side.on = false);
    world.economy.money = [1000, 1000, 0, 0];
    let claim = world.terrain.claims.iter_mut().find(|c| c.id == middle).unwrap();
    claim.owner = Some(Team::Blue);
    claim.held = bt.hold_steps;
    let mut events = Vec::new();
    assert!(buildings::upgrade(&mut world, Team::Blue, middle, Kind::Hotel, &mut events));
    let blue = buildings::lot_of(&world.terrain, middle, Team::Blue).unwrap().clone();
    assert!(blue.up() && blue.pos.x < 800.0, "blue's hotel goes up on its own half");
    assert!(!buildings::upgrade(&mut world, Team::Red, middle, Kind::Mill, &mut events), "red does not hold it");
    // Red takes it: blue's hotel burns, and red builds on its own lot.
    world.spawn(Team::Red, squads::Kind::Pistolero, vec2(800.0, 480.0));
    let take = world.tuning.economy.take_steps;
    steps(&mut world, Input::NONE, take + 2);
    assert_eq!(world.terrain.claims.iter().find(|c| c.id == middle).unwrap().owner, Some(Team::Red));
    assert_eq!(lot(&world, middle).stage, Stage::Ruin);
    world.terrain.claims.iter_mut().find(|c| c.id == middle).unwrap().held = bt.hold_steps;
    assert!(buildings::upgrade(&mut world, Team::Red, middle, Kind::Mill, &mut events));
    let red = buildings::lot_of(&world.terrain, middle, Team::Red).unwrap();
    assert!(red.up() && red.pos.x > 800.0 && red.team == Team::Red);
    world.check_invariants().unwrap();
}

#[test]
fn a_claim_held_long_enough_is_upgraded_from_the_panel_and_a_mill_pays_more() {
    let mut world = common::world("claim");
    let bt = world.tuning.buildings.clone();
    let id = claim_near(&world, WATER);
    world.squads.clear();
    world.economy.money[Team::Blue.index()] = 1000;
    {
        let claim = world.terrain.claims.iter_mut().find(|c| c.id == id).unwrap();
        claim.owner = Some(Team::Blue);
    }
    // A click in its ring selects it, and its upgrades show, waiting.
    let p = screen(&world, WATER + vec2(-12.0, 4.0));
    click(&mut world, p, false);
    assert_eq!(world.controls[0].claim, Some(id));
    assert!(!world.controls[0].fort && world.controls[0].selected.is_empty());
    let ups: Vec<Button> = hud::buttons(&world, 0).into_iter().filter(is_upgrade).collect();
    assert_eq!(ups.len(), 3);
    assert!(ups.iter().all(|b| !b.enabled && b.label.ends_with('s')), "{ups:?}");
    // Held long enough, they can be built.
    let held = world.terrain.claims.iter().find(|c| c.id == id).unwrap().held;
    world.terrain.claims.iter_mut().find(|c| c.id == id).unwrap().held = bt.hold_steps;
    assert!(held < 10, "it was held {held} steps");
    let button = hud::button(&world, 0, Action::Upgrade { kind: Kind::Mill });
    assert!(button.enabled && button.label == bt.mill.to_string(), "{button:?}");
    let before = economy::income(&world.terrain, &world.tuning, Team::Blue);
    let money = world.economy.money(Team::Blue);
    let events = press(&mut world, &button);
    assert!(events.iter().any(|e| matches!(e, Event::BuildStarted { team: Team::Blue, kind: Kind::Mill, .. })));
    assert_eq!(world.economy.money(Team::Blue), money - bt.mill);
    // One upgrade at a time: the others wait on it.
    let stockade = hud::button(&world, 0, Action::Upgrade { kind: Kind::Stockade });
    assert!(!stockade.enabled && stockade.label == "-", "{stockade:?}");
    let n = run_until(&mut world, bt.build_steps + 5, |w| buildings::upgraded(&w.terrain, id, Kind::Mill));
    assert!(n <= bt.build_steps + 1, "up in {n} steps");
    assert_eq!(hud::button(&world, 0, Action::Upgrade { kind: Kind::Mill }).label, "OK");
    let water = world.tuning.economy.water;
    let after = economy::income(&world.terrain, &world.tuning, Team::Blue);
    assert_eq!(after - before, (water as f32 * bt.mill_pay).round() as u32 - water);
}

#[test]
fn a_stockade_holds_off_a_capture_until_it_burns() {
    let mut world = common::world("upgrades");
    let et = world.tuning.economy.clone();
    let id = claim_near(&world, WATER);
    assert!(buildings::upgraded(&world.terrain, id, Kind::Stockade));
    red_on(&mut world, WATER);
    // The red pistoleros fire at the stockade, as the nearest building: hold
    // their fire to see it alone hold the claim.
    let stockade = lot(&world, id);
    for _ in 0..et.take_steps * 2 {
        common::step(&mut world, Input::NONE);
        world.terrain.buildings.iter_mut().find(|b| b.id == stockade.id).unwrap().hp = stockade.hp;
    }
    let claim = world.terrain.claims.iter().find(|c| c.id == id).unwrap();
    assert_eq!(claim.owner, Some(Team::Blue), "taken through the stockade");
    assert_eq!(claim.progress, 0);
    // Left to fire, they burn it, then take the claim.
    let n = run_until(&mut world, 12_000, |w| w.terrain.claims.iter().any(|c| c.id == id && c.owner == Some(Team::Red)));
    assert!(n < 12_000, "never taken");
    assert_eq!(lot(&world, id).stage, Stage::Ruin);
}

#[test]
fn a_stockade_cuts_shots_at_its_side_in_the_ring_from_outside_it() {
    let world = common::world("upgrades");
    let bt = &world.tuning.buildings;
    let radius = world.tuning.economy.claim_radius;
    let id = claim_near(&world, WATER);
    let claim = world.terrain.claims.iter().find(|c| c.id == id).unwrap().pos;
    let cut = |team, target: Vec2, shooter: Vec2| {
        buildings::stockade_cut(&world.terrain, team, target, shooter, radius, bt)
    };
    let outside = claim + vec2(80.0, 10.0);
    assert_eq!(cut(Team::Blue, claim, outside), bt.stockade_cover);
    assert_eq!(cut(Team::Blue, claim, claim + vec2(8.0, 0.0)), 0.0, "from inside the ring");
    assert_eq!(cut(Team::Red, claim, outside), 0.0, "not red's");
    assert_eq!(cut(Team::Blue, outside, claim), 0.0, "outside the ring");
    // The mill's claim has none.
    assert_eq!(cut(Team::Blue, NEAR_GOLD, NEAR_GOLD + vec2(80.0, 0.0)), 0.0);
}

#[test]
fn with_its_claim_selected_a_hotel_recruits_out_of_its_door() {
    let mut world = common::world("upgrades");
    let id = claim_near(&world, DEPOT);
    let hotel = lot(&world, id);
    world.controls[0].camera = rts::view::centered_on(DEPOT);
    let p = screen(&world, DEPOT + vec2(-12.0, 4.0));
    click(&mut world, p, false);
    assert_eq!(world.controls[0].claim, Some(id));
    let button = hud::button(&world, 0, Action::Recruit { kind: squads::Kind::Pistolero });
    let mut events = press(&mut world, &button);
    events.extend(common::trained(&mut world));
    let recruit = events.iter().find_map(|e| match e {
        Event::Recruited { squad, team: Team::Blue, .. } => Some(*squad),
        _ => None,
    });
    let squad = world.squad(recruit.expect("recruited")).unwrap();
    assert!(squad.pos.distance(hotel.pos) < 40.0, "out at {:?}, the hotel at {:?}", squad.pos, hotel.pos);
    // With nothing selected, at the gate.
    world.controls[0].claim = None;
    world.economy.money[Team::Blue.index()] = 500;
    let mut events = Vec::new();
    assert!(economy::recruit(&mut world, Team::Blue, squads::Kind::Pistolero, &mut events));
    let gate = common::trained(&mut world)
        .iter()
        .find_map(|e| match e {
            Event::Recruited { squad, team: Team::Blue, .. } => Some(*squad),
            _ => None,
        })
        .expect("out of the gate");
    assert!(world.squad(gate).unwrap().pos.distance(world.terrain.fort(Team::Blue).gate()) < 20.0);
}

#[test]
fn an_upgrade_burns_with_its_claim_lost_and_the_claim_is_put_away() {
    let mut world = common::world("upgrades");
    let id = claim_near(&world, NEAR_GOLD);
    assert!(buildings::upgraded(&world.terrain, id, Kind::Mill));
    let p = screen(&world, NEAR_GOLD + vec2(-15.0, 0.0));
    world.squads.retain(|squad| squad.team == Team::Red);
    click(&mut world, p, false);
    assert_eq!(world.controls[0].claim, Some(id));
    red_on(&mut world, NEAR_GOLD);
    let mut events = Vec::new();
    for _ in 0..world.tuning.economy.take_steps + 5 {
        events.extend(common::step(&mut world, Input::NONE));
        world.check_invariants().unwrap();
    }
    assert!(events.iter().any(|e| matches!(e, Event::ClaimTaken { team: Team::Red, .. })));
    assert!(events.iter().any(|e| matches!(e, Event::BuildingLost { team: Team::Blue, kind: Kind::Mill, .. })));
    assert_eq!(lot(&world, id).stage, Stage::Ruin);
    assert_eq!(world.controls[0].claim, None);
    // Red has it, but must hold it before it builds there.
    assert_eq!(buildings::hold_left(&world.terrain, Team::Red, id, &world.tuning.buildings), Some(world.tuning.buildings.hold_steps - 5));
}

#[test]
fn red_upgrades_its_claims_by_its_plan_and_recruits_at_its_hotel() {
    let mut world = common::world("upgrades");
    let bt = world.tuning.buildings.clone();
    world.squads.clear();
    // Red holds its near gold claim and its water tower, long enough: the
    // mill goes on the gold, which pays more, and the hotel on the water
    // tower, nearer blue's fort.
    let water = claim_near(&world, rts::view::mirror(WATER));
    let near = claim_near(&world, rts::view::mirror(NEAR_GOLD));
    for claim in world.terrain.claims.iter_mut().filter(|c| c.id == water || c.id == near) {
        claim.owner = Some(Team::Red);
        claim.held = bt.hold_steps;
    }
    world.terrain.buildings.iter_mut().find(|b| b.claim == Some(near)).unwrap().stage = Stage::Lot;
    world.terrain.buildings.iter_mut().find(|b| b.claim == Some(near)).unwrap().hp = 0.0;
    assert_eq!(ai::upgrade_spot(&world, Team::Red, Kind::Mill), Some(near));
    assert_eq!(ai::upgrade_spot(&world, Team::Red, Kind::Hotel), Some(water), "nearer blue's fort");
    let plan = world.tuning.ai.normal.plan.clone();
    let mill = plan.iter().position(|step| *step == Step::Build(Kind::Mill)).expect("the plan has a mill");
    world.ai.sides[Team::Red.index()].on = true;
    world.ai.sides[Team::Red.index()].next = mill;
    world.economy.money[Team::Red.index()] = bt.mill;
    let events = steps(&mut world, Input::NONE, 31);
    let built = events.iter().find_map(|e| match e {
        Event::BuildStarted { building, team: Team::Red, kind: Kind::Mill } => Some(*building),
        _ => None,
    });
    assert_eq!(built, Some(lot(&world, near).id));
    // With a hotel standing, its recruits come out of it.
    buildings::raise_upgrade(&mut world.terrain, water, Team::Red, Kind::Hotel, &bt);
    let first = plan.iter().position(|step| *step == Step::Recruit(squads::Kind::Pistolero)).unwrap();
    world.ai.sides[Team::Red.index()].next = first;
    world.economy.money[Team::Red.index()] = 1000;
    let train = buildings::train_steps(&world, Team::Red, squads::Kind::Pistolero);
    let events = steps(&mut world, Input::NONE, 31 + train);
    let recruit = events.iter().find_map(|e| match e {
        Event::Recruited { squad, team: Team::Red, .. } => Some(*squad),
        _ => None,
    });
    let squad = world.squad(recruit.expect("recruited")).unwrap();
    assert!(squad.pos.distance(lot(&world, water).pos) < 60.0, "out at {:?}", squad.pos);
    // An upgrade with no claim ready is skipped.
    world.terrain.claims.iter_mut().for_each(|c| c.held = 0);
    assert_eq!(ai::upgrade_spot(&world, Team::Red, Kind::Stockade), None);
}

#[test]
fn upgrading_passes_the_determinism_restore_and_per_step_checks() {
    // In the upgrades start: a click in the gold claim's ring selects it, a
    // recruit, and red's hotel half up goes up.
    let world = common::world("upgrades");
    let p = screen(&world, NEAR_GOLD + vec2(-15.0, 0.0));
    let recruit = hud::button(&world, 0, Action::Recruit { kind: squads::Kind::Pistolero }).rect.center();
    let tuning = Tuning { start: "upgrades".into(), ..Tuning::default() };
    let script = format!(
        "mouse_left@{},{} wait:2 mouse_left@{},{} wait:600",
        p.0, p.1, recruit.x as i32, recruit.y as i32
    );
    let script = Script::parse_inline(&script).expect("a valid script");
    let run = Run::<World>::new(3, tuning, script);
    check_determinism(&run).expect("the same every time");
    check_restore(&run).expect("the same from a saved state");
    let mut runner = run.runner();
    runner.run_to(run.end());
    let end = runner.state();
    let red = claim_near(end, rts::view::mirror(NEAR_GOLD));
    assert!(buildings::upgraded(&end.terrain, red, Kind::Hotel), "red's hotel went up");
    assert_eq!(end.controls[0].claim, Some(claim_near(end, NEAR_GOLD)));
    assert_eq!(end.squads_of(Team::Blue).count(), 2);
}

#[test]
fn a_hotel_trains_beside_the_gate_hands_its_recruits_to_the_gate_when_lost_and_mends_men() {
    let mut world = common::world("upgrades");
    world.squads.clear();
    world.economy.money[Team::Blue.index()] = 2000;
    let depot = claim_near(&world, DEPOT);
    let hotel = buildings::hotel(&world.terrain, Team::Blue, depot).expect("blue's hotel").clone();
    let mut events = Vec::new();
    let kind = squads::Kind::Pistolero;
    assert!(economy::recruit_at(&mut world, Team::Blue, kind, Some(depot), &mut events));
    assert!(economy::recruit_at(&mut world, Team::Blue, kind, None, &mut events));
    // Two doors, two at once.
    let train = buildings::train_steps(&world, Team::Blue, kind);
    let out = steps(&mut world, Input::NONE, train);
    assert_eq!(out.iter().filter(|e| matches!(e, Event::Recruited { team: Team::Blue, .. })).count(), 2);
    // A man short by the hotel gets him back from its door.
    let id = world.squads_of(Team::Blue).find(|s| s.pos.distance(hotel.pos) < 60.0).expect("out of the hotel").id;
    let squad = world.squads.iter_mut().find(|s| s.id == id).unwrap();
    squad.men.pop();
    squad.orders.clear();
    let mend = buildings::mend_every(&world.terrain, Team::Blue, &world.tuning);
    let events = steps(&mut world, Input::NONE, mend + 1);
    assert!(events.iter().any(|e| matches!(e, Event::Reinforced { squad, .. } if *squad == id)));
    let mut events = Vec::new();
    assert_eq!(world.squad(id).unwrap().men.len(), 5);
    // The hotel burnt, a recruit paid for there comes out of the gate.
    assert!(economy::recruit_at(&mut world, Team::Blue, kind, Some(depot), &mut events));
    world.terrain.buildings.iter_mut().find(|b| b.id == hotel.id).unwrap().hp = 0.0;
    let out = common::trained(&mut world);
    let recruit = out.iter().find_map(|e| match e {
        Event::Recruited { squad, team: Team::Blue, .. } => Some(*squad),
        _ => None,
    });
    let gate = world.terrain.fort(Team::Blue).gate();
    assert!(world.squad(recruit.expect("recruited")).unwrap().pos.distance(gate) < 30.0);
}

#[test]
fn no_cover_stands_behind_a_claim_s_upgrade() {
    // An upgrade's sprite is 40 wide and stands 34 over its lot's middle; a
    // barrel behind it, drawn first, was hidden and still gave cover. A
    // barrel's box reaches 4 about its middle.
    let world = common::world("match");
    for lot in world.terrain.buildings.iter().filter(|b| b.claim.is_some()) {
        let behind = |p: Vec2| (p.x - lot.pos.x).abs() < 24.0 && (-38.0..0.0).contains(&(p.y - lot.pos.y));
        for cover in &world.terrain.cover {
            assert!(!behind(cover.pos), "{:?} at {:?} stands behind the lot at {:?}", cover.kind, cover.pos, lot.pos);
        }
    }
}
