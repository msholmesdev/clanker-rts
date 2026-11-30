//! Held ground: claims taken by a side alone on them and not while contested,
//! the pay they bring, recruiting from the panel, and men back by the fort.

mod common;

use common::{click, ids, run_until, steps};
use engine::prelude::*;
use rts::economy::{inside, man_cost};
use rts::hud::{self, Action};
use rts::squads::{Kind, Order, Team};
use rts::terrain::ClaimKind;
use rts::{Event, Tuning, World};

/// A world at `start` with its tuning changed by `tune`.
fn tuned(start: &str, tune: impl FnOnce(&mut Tuning)) -> World {
    let mut tuning = Tuning { start: start.into(), ..Tuning::default() };
    tune(&mut tuning);
    World::new(1, tuning)
}

/// The id of blue's water tower, the claim of the `claim` start.
fn water_tower(world: &World) -> u32 {
    let tower = vec2(59.0 * 8.0, 29.0 * 8.0);
    match world.terrain.claims.iter().find(|claim| claim.pos.distance(tower) < 1.0) {
        Some(claim) => claim.id,
        None => panic!("no claim at {tower:?}"),
    }
}

fn claim(world: &World, id: u32) -> &rts::terrain::Claim {
    world.terrain.claims.iter().find(|claim| claim.id == id).expect("the claim")
}

#[test]
fn a_squad_alone_on_a_claim_takes_it_after_the_take_steps() {
    let mut world = tuned("claim", |t| t.economy.take_steps = 120);
    let tower = water_tower(&world);
    let at = claim(&world, tower).pos;
    let blue = ids(&world, Team::Blue)[0];
    world.squads[0].order(Order::Move { to: at }, false);
    let radius = world.tuning.economy.claim_radius;
    let arrived = run_until(&mut world, 600, |w| inside(claim(w, tower), w.squad(blue).unwrap().pos, radius));
    assert!(arrived < 600, "the squad never reached the claim");
    let c = claim(&world, tower);
    assert_eq!((c.owner, c.taker, c.progress), (None, Some(Team::Blue), 1));

    let mut events = Vec::new();
    let mut taken_after = None;
    for n in 1..=200 {
        events.extend(common::step(&mut world, Input::NONE));
        if claim(&world, tower).owner.is_some() {
            taken_after = Some(n);
            break;
        }
        // The step it came onto the claim was the first of taking.
        let c = claim(&world, tower);
        assert_eq!((c.taker, c.progress), (Some(Team::Blue), n + 1), "step {} of taking", n + 1);
    }
    assert_eq!(taken_after, Some(119), "taken on the take steps' last step");
    assert_eq!(claim(&world, tower).owner, Some(Team::Blue));
    assert!(events.contains(&Event::ClaimTaken { claim: tower, team: Team::Blue }), "{events:?}");
    assert_eq!(World::sound(&Event::ClaimTaken { claim: tower, team: Team::Blue }), Some("claim"));
}

#[test]
fn a_claim_with_both_sides_on_it_is_not_taken_until_one_leaves() {
    // No one fires: the test is of standing, not of fighting.
    let mut world = tuned("claim", |t| {
        t.economy.take_steps = 120;
        t.squads.pistolero.range = 0.1;
    });
    let tower = water_tower(&world);
    let at = claim(&world, tower).pos;
    let red = world.spawn(Team::Red, Kind::Pistolero, at + vec2(4.0, 0.0));
    let blue = ids(&world, Team::Blue)[0];
    world.squads[0].order(Order::Move { to: at - vec2(4.0, 0.0) }, false);
    let radius = world.tuning.economy.claim_radius;
    run_until(&mut world, 600, |w| inside(claim(w, tower), w.squad(blue).unwrap().pos, radius));
    let c = claim(&world, tower);
    assert_eq!(c.taker, Some(Team::Red), "red stood on it alone first");
    let held = c.progress;
    assert!(held > 0 && held < 120, "{held}");

    steps(&mut world, Input::NONE, 300);
    let c = claim(&world, tower);
    assert_eq!((c.owner, c.taker, c.progress), (None, Some(Team::Red), held), "contested, nothing moves");

    // Red leaves: blue takes it from nothing.
    world.squads.retain(|squad| squad.id != red);
    common::step(&mut world, Input::NONE);
    let c = claim(&world, tower);
    assert_eq!((c.taker, c.progress), (Some(Team::Blue), 1));
    let n = run_until(&mut world, 300, |w| claim(w, tower).owner.is_some());
    assert_eq!(claim(&world, tower).owner, Some(Team::Blue), "after {n} steps");
}

#[test]
fn a_claim_no_one_stands_on_loses_its_progress_and_a_held_one_flips_when_taken() {
    let mut world = tuned("claim", |t| t.economy.take_steps = 120);
    let tower = water_tower(&world);
    let at = claim(&world, tower).pos;
    let blue = ids(&world, Team::Blue)[0];
    let red = world.spawn(Team::Red, Kind::Pistolero, at);
    world.squads.retain(|squad| squad.id != blue);
    steps(&mut world, Input::NONE, 50);
    assert_eq!(claim(&world, tower).progress, 50);
    let squad = world.squads.iter_mut().find(|squad| squad.id == red).unwrap();
    squad.order(Order::Move { to: at + vec2(80.0, 0.0) }, false);
    run_until(&mut world, 400, |w| w.terrain.claims.iter().all(|c| c.progress == 0));
    let c = claim(&world, tower);
    assert_eq!((c.owner, c.taker, c.progress), (None, None, 0), "it falls back a step a step");

    // Held by blue, red stands on it and takes it.
    world.terrain.claims.iter_mut().find(|c| c.id == tower).unwrap().owner = Some(Team::Blue);
    let squad = world.squads.iter_mut().find(|squad| squad.id == red).unwrap();
    squad.order(Order::Move { to: at }, false);
    run_until(&mut world, 800, |w| claim(w, tower).owner == Some(Team::Red));
    assert_eq!(claim(&world, tower).owner, Some(Team::Red));
}

#[test]
fn each_pay_brings_a_side_its_claims_and_its_fort() {
    let mut world = tuned("match", |t| {
        t.economy.pay_every = 100;
        t.economy.gold = 30;
        t.economy.water = 15;
        t.economy.depot = 20;
        t.economy.fort = 10;
        // The computer would spend red's pay.
        t.ai.red = false;
    });
    let blue_claims = [ClaimKind::Gold, ClaimKind::Water];
    for kind in blue_claims {
        let claim = world.terrain.claims.iter_mut().find(|c| c.kind == kind && c.owner.is_none()).unwrap();
        claim.owner = Some(Team::Blue);
    }
    let depot = world.terrain.claims.iter_mut().find(|c| c.kind == ClaimKind::Depot).unwrap();
    depot.owner = Some(Team::Red);
    let start = world.economy.money;
    // Move the squads off: the pay is the claims alone, no men back.
    let events = steps(&mut world, Input::NONE, 100);
    assert_eq!(world.economy.money(Team::Blue), start[0] + 30 + 15 + 10);
    assert_eq!(world.economy.money(Team::Red), start[1] + 20 + 10);
    assert!(events.contains(&Event::Paid { team: Team::Blue, amount: 55 }), "{events:?}");
    steps(&mut world, Input::NONE, 99);
    assert_eq!(world.economy.money(Team::Blue), start[0] + 55, "no pay between pays");
    common::step(&mut world, Input::NONE);
    assert_eq!(world.economy.money(Team::Blue), start[0] + 110);
}

#[test]
fn the_recruit_button_buys_a_squad_that_walks_out_of_the_gate_and_greys_when_short() {
    let mut world = tuned("match", |t| {
        t.economy.start_money = 220;
        t.economy.pay_every = 100_000;
        t.squads.pistolero.cost = 100;
        t.squads.rifleman.cost = 120;
    });
    let before = ids(&world, Team::Blue);
    let pistol = hud::button(&world, 0, Action::Recruit { kind: Kind::Pistolero });
    assert!(pistol.enabled && pistol.label == "100", "{pistol:?}");
    let p = (pistol.rect.x as i32 + 8, pistol.rect.y as i32 + 8);
    let mut events = click(&mut world, p, false);
    assert_eq!(world.economy.money(Team::Blue), 120);
    // Paid for, it trains at the gate first, its button showing it.
    assert!(events.contains(&Event::Enlisted { team: Team::Blue, kind: Kind::Pistolero }));
    assert_eq!(ids(&world, Team::Blue), before, "not out yet");
    let train = rts::buildings::train_steps(&world, Team::Blue, Kind::Pistolero);
    assert_eq!(train, world.tuning.economy.train_steps);
    assert_eq!(world.economy.training.len(), 1);
    let left = world.economy.training[0].left;
    assert!(left < train && left + 3 > train, "{left} of {train} steps left after the click");
    events.extend(steps(&mut world, Input::NONE, left - 1));
    assert_eq!(ids(&world, Team::Blue), before, "not out a step early");
    events.extend(common::trained(&mut world));
    let new: Vec<u32> = ids(&world, Team::Blue).into_iter().filter(|id| !before.contains(id)).collect();
    assert_eq!(new.len(), 1, "one squad recruited");
    let recruit = world.squad(new[0]).unwrap();
    assert_eq!((recruit.team, recruit.kind, recruit.men.len()), (Team::Blue, Kind::Pistolero, 5));
    assert!(events.contains(&Event::Recruited { squad: new[0], team: Team::Blue, kind: Kind::Pistolero }));
    assert_eq!(
        World::sound(&Event::Recruited { squad: 0, team: Team::Blue, kind: Kind::Pistolero }),
        Some("recruit")
    );
    let fort = world.terrain.fort(Team::Blue).clone();
    let out_at_first = recruit.pos.x - fort.pos.x;
    assert!(fort.distance_to(recruit.pos) < 30.0, "it starts at the gate, {:?}", recruit.pos);
    run_until(&mut world, 200, |_| false);
    let recruit = world.squad(new[0]).unwrap();
    assert!(recruit.orders.is_empty(), "it reached its spot");
    assert!(recruit.pos.x - fort.pos.x > out_at_first + 20.0, "it walked out, to {:?}", recruit.pos);

    // 120 left: the riflemen at 120 still, once there is a gunsmith, the
    // pistoleros too, then neither.
    let rifle = hud::button(&world, 0, Action::Recruit { kind: Kind::Rifleman });
    assert!(!rifle.enabled && rifle.label == "GUN", "{rifle:?}");
    let bt = world.tuning.buildings.clone();
    rts::buildings::raise(&mut world.terrain, Team::Blue, rts::buildings::Kind::Gunsmith, &bt);
    let rifle = hud::button(&world, 0, Action::Recruit { kind: Kind::Rifleman });
    assert!(rifle.enabled);
    click(&mut world, (rifle.rect.x as i32 + 8, rifle.rect.y as i32 + 8), false);
    assert_eq!(world.economy.money(Team::Blue), 0);
    assert!(!hud::button(&world, 0, Action::Recruit { kind: Kind::Pistolero }).enabled, "greyed when short");
    let count = world.squads_of(Team::Blue).count();
    let events = click(&mut world, p, false);
    assert_eq!(world.squads_of(Team::Blue).count(), count, "a grey button does nothing");
    assert!(!events.iter().any(|event| matches!(event, Event::Recruited { .. })));
    // Two recruits stand apart.
    run_until(&mut world, 600, |_| false);
    let all: Vec<Vec2> = world.squads_of(Team::Blue).map(|squad| squad.pos).collect();
    let last = &all[all.len() - 2..];
    assert!(last[0].distance(last[1]) > 12.0, "{last:?}");
}

#[test]
fn a_squad_short_of_men_by_its_fort_gets_them_back_for_a_part_of_its_cost() {
    let mut world = tuned("match", |t| {
        t.economy.start_money = 100;
        t.economy.pay_every = 100_000;
        t.forts.mend_every = 60;
        t.forts.man_share = 0.25;
        t.squads.rifleman.cost = 120;
    });
    let rifle = world.squads_of(Team::Blue).find(|squad| squad.kind == Kind::Rifleman).unwrap().id;
    let squad = world.squads.iter_mut().find(|squad| squad.id == rifle).unwrap();
    squad.men.truncate(2);
    let cost = man_cost(&world.tuning.squads, 0.25, Kind::Rifleman);
    assert_eq!(cost, 30);
    let events = steps(&mut world, Input::NONE, 59);
    assert_eq!(world.squad(rifle).unwrap().men.len(), 2, "not before the mend steps");
    assert!(!events.iter().any(|event| matches!(event, Event::Reinforced { .. })));
    let events = common::step(&mut world, Input::NONE);
    assert_eq!(world.squad(rifle).unwrap().men.len(), 3);
    assert_eq!(world.economy.money(Team::Blue), 70);
    assert!(events.contains(&Event::Reinforced { squad: rifle, team: Team::Blue }));
    steps(&mut world, Input::NONE, 120);
    assert_eq!(world.squad(rifle).unwrap().men.len(), 5, "full");
    assert_eq!(world.economy.money(Team::Blue), 10);
    // The new men walk to their places in the formation.
    run_until(&mut world, 120, |_| false);
    let squad = world.squad(rifle).unwrap();
    for man in &squad.men {
        assert!(man.pos.distance(squad.pos) < 14.0, "a man at {:?}, the squad at {:?}", man.pos, squad.pos);
    }

    // Short of money, no man comes.
    let squad = world.squads.iter_mut().find(|squad| squad.id == rifle).unwrap();
    squad.men.truncate(4);
    steps(&mut world, Input::NONE, 200);
    assert_eq!(world.squad(rifle).unwrap().men.len(), 4, "10 left, a man costs 30");
    world.economy.money[0] = 30;
    common::step(&mut world, Input::NONE);
    assert_eq!(world.squad(rifle).unwrap().men.len(), 5, "he comes as soon as it is paid for");
}

#[test]
fn a_squad_away_from_its_fort_gets_no_men_back() {
    let mut world = tuned("skirmish", |t| {
        t.forts.mend_every = 30;
        t.squads.pistolero.range = 0.1;
        t.squads.rifleman.range = 0.1;
    });
    for squad in &mut world.squads {
        squad.men.truncate(3);
    }
    let money = world.economy.money;
    let events = steps(&mut world, Input::NONE, 200);
    assert!(world.squads.iter().all(|squad| squad.men.len() == 3));
    assert!(!events.iter().any(|event| matches!(event, Event::Reinforced { .. })));
    assert!(world.economy.money.iter().zip(money).all(|(now, then)| *now >= then));
}

#[test]
fn the_middle_claim_is_as_open_from_the_south_as_from_the_north_and_shows_its_tailings() {
    // The middle claim is its own twin and both sides fight for it. Its mine,
    // at the back, is solid; with nothing in front, red came at it round one
    // building and blue across open ground, and red won two self-play matches
    // in three. The tailings in front are the mine's cells' twins.
    let world = common::world("match");
    let middles: Vec<_> = world.terrain.claims.iter().filter(|claim| claim.middle()).collect();
    assert_eq!(middles.len(), 1, "one middle claim");
    let middle = middles[0];
    assert_eq!(middle.pos, vec2(800.0, 480.0));
    let mut solid = 0;
    for dr in -8..8 {
        for dc in -8..8 {
            let p = middle.pos + vec2((dc as f32 + 0.5) * 8.0, (dr as f32 + 0.5) * 8.0);
            let twin = rts::view::mirror(p);
            assert_eq!(world.terrain.open(p), world.terrain.open(twin), "{p:?} and its twin {twin:?}");
            solid += usize::from(!world.terrain.open(p));
        }
    }
    assert!(solid >= 16, "{solid} solid cells by the middle claim: the mine and the tailings");
    for (below, above) in [(16.0, -16.0), (8.0, -8.0)] {
        assert!(!world.terrain.open(middle.pos + vec2(0.0, below + 4.0)), "the tailings are not solid");
        assert!(!world.terrain.open(middle.pos + vec2(0.0, above - 4.0)), "the mine is not solid");
    }

    let mut list = DrawList::new();
    world.draw(&mut list);
    let commands = list.commands();
    let tagged = |i: &usize, kind: &str| commands[*i].tag.is_some_and(|t| t.kind == kind && t.id == middle.id);
    let heap = (0..commands.len())
        .find(|i| tagged(i, "claim") && matches!(commands[*i].op, Op::Sprite { name: "tailings", pos, .. } if pos == middle.pos))
        .expect("the tailings are drawn on the middle claim");
    let ring = (0..commands.len()).find(|i| tagged(i, "ring")).expect("the ring is drawn");
    assert!(heap < ring, "the ring is under the tailings");
    assert!(
        commands.iter().any(|c| matches!(c.op, Op::Sprite { name: "tailings_shadow", .. }) && c.blend == Blend::Darker),
        "the tailings cast no shadow"
    );
    let others = commands.iter().filter(|c| matches!(c.op, Op::Sprite { name: "tailings", .. })).count();
    assert_eq!(others, 1, "only the middle claim has tailings");
}

#[test]
fn recruits_train_one_at_a_time_a_door_holds_five_and_a_saloon_trains_quicker() {
    let mut world = tuned("match", |t| {
        t.ai.red = false;
        t.economy.pay_every = 100_000;
        t.economy.start_money = 10_000;
    });
    let mut events = Vec::new();
    let train = rts::buildings::train_steps(&world, Team::Blue, Kind::Pistolero);
    for _ in 0..rts::economy::QUEUE {
        assert!(rts::economy::recruit(&mut world, Team::Blue, Kind::Pistolero, &mut events));
    }
    let money = world.economy.money(Team::Blue);
    assert!(!rts::economy::recruit(&mut world, Team::Blue, Kind::Pistolero, &mut events), "the gate is full");
    assert_eq!(world.economy.money(Team::Blue), money, "and nothing paid");
    let before = ids(&world, Team::Blue).len();
    steps(&mut world, Input::NONE, train);
    assert_eq!(ids(&world, Team::Blue).len(), before + 1, "one out, the rest wait");
    assert!(world.economy.training.iter().all(|t| t.left == t.steps), "the next has not begun before its turn");
    steps(&mut world, Input::NONE, train * 4);
    assert_eq!(ids(&world, Team::Blue).len(), before + 5);
    // A rifleman, dearer, trains longer; a saloon halves both.
    let rifle = rts::buildings::train_steps(&world, Team::Blue, Kind::Rifleman);
    assert_eq!(rifle, (train as f32 * 1.2).round() as u32);
    let bt = world.tuning.buildings.clone();
    rts::buildings::raise(&mut world.terrain, Team::Blue, rts::buildings::Kind::Saloon, &bt);
    let quick = rts::buildings::train_steps(&world, Team::Blue, Kind::Pistolero);
    assert_eq!(quick, (train as f32 * bt.saloon_train).round() as u32);
    assert!(quick < train);
}

#[test]
fn the_recruit_button_shows_the_squads_of_its_kind_training() {
    let mut world = tuned("match", |t| {
        t.ai.red = false;
        t.economy.start_money = 10_000;
    });
    let mut events = Vec::new();
    for _ in 0..3 {
        rts::economy::recruit(&mut world, Team::Blue, Kind::Pistolero, &mut events);
    }
    steps(&mut world, Input::NONE, 30);
    let mut list = DrawList::new();
    world.draw(&mut list);
    let texts: Vec<&str> = list
        .commands()
        .iter()
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"3"), "the count over the button: {texts:?}");
}
