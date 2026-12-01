//! The starts that tests and `sim` begin from, by the tuning's `start`: `title`
//! and `match` are a whole match, the computer playing red (and blue) as
//! `[ai]` says; the rest a few squads on a part of the map, no computer.
//!
//! `cargo sim run --set start=skirmish --frames 600 --shot end`.

use engine::prelude::*;

use crate::buildings::{self, Stage};
use crate::improvements::{self, Improvement};
use crate::squads::{Kind, Team};
use crate::view::{self, mirror};
use crate::{World, terrain, works};

/// Every start `build` knows.
pub const NAMES: [&str; 13] = [
    "match", "skirmish", "cover", "path", "crowd", "claim", "siege", "dynamite", "wagons", "base", "upgrades", "shops",
    "works",
];

/// The id of the claim nearest `p`.
pub fn claim_near(world: &World, p: Vec2) -> u32 {
    let nearest = world.terrain.claims.iter().min_by(|a, b| a.pos.distance(p).total_cmp(&b.pos.distance(p)));
    match nearest {
        Some(claim) => claim.id,
        None => panic!("the map has no claims"),
    }
}

/// The middles of blue's near gold claim, its water tower and its depot, by
/// the cells of their 2x2 in `scripts/make_map.py`.
pub const NEAR_GOLD: Vec2 = vec2(29.0 * 8.0, 59.0 * 8.0);
pub const WATER: Vec2 = vec2(59.0 * 8.0, 29.0 * 8.0);
pub const DEPOT: Vec2 = vec2(81.0 * 8.0, 103.0 * 8.0);

/// Sets up the start `name` on a world that has its terrain and nothing else.
pub fn build(world: &mut World, name: &str) {
    match name {
        "match" => {
            // Each side: two squads of pistoleros and one of riflemen, outside
            // its fort's gate, the twins of blue's about the forts (in a duel
            // red's are blue's turned about the map's middle).
            let blue = world.terrain.fort(Team::Blue).clone();
            let gate = blue.pos + vec2(48.0, 0.0);
            let teams = world.terrain.teams();
            for (kind, at) in [
                (Kind::Pistolero, vec2(8.0, -30.0)),
                (Kind::Pistolero, vec2(8.0, 30.0)),
                (Kind::Rifleman, vec2(20.0, 0.0)),
            ] {
                for &team in &teams {
                    let fort = world.terrain.fort(team).clone();
                    world.spawn(team, kind, fort.pos + terrain::twin_offset(&blue, &fort, gate + at - blue.pos));
                }
            }
            world.controls[0].camera = view::centered_on(gate + vec2(120.0, -20.0));
            // The computer plays every side but blue's as `ai.red` says, at
            // `ai.level`, and blue's as `ai.blue` does, at `ai.blue_level`.
            let at = &world.tuning.ai;
            for team in Team::ALL {
                let (on, level) = if team == Team::Blue { (at.blue, at.blue_level) } else { (at.red, at.level) };
                let side = &mut world.ai.sides[team.index()];
                side.on = on && teams.contains(&team);
                side.level = level;
            }
        }
        "skirmish" => {
            // Two squads a side in the open south-west of the middle: the
            // riflemen 100 apart, in each other's range, the pistoleros 70
            // apart, out of theirs.
            let at = vec2(568.0, 728.0);
            world.spawn(Team::Blue, Kind::Pistolero, at + vec2(-35.0, -16.0));
            world.spawn(Team::Blue, Kind::Rifleman, at + vec2(-50.0, 16.0));
            world.spawn(Team::Red, Kind::Pistolero, at + vec2(35.0, -16.0));
            world.spawn(Team::Red, Kind::Rifleman, at + vec2(50.0, 16.0));
            world.controls[0].camera = view::centered_on(at);
        }
        "cover" => {
            // Riflemen behind the fence at cells 44 to 49 of row 64 against
            // riflemen in the open to the north, and the same in the open to
            // the east, out of each other's way.
            let fence = vec2(47.0 * 8.0, 64.0 * 8.0 + 4.0);
            world.spawn(Team::Blue, Kind::Rifleman, fence + vec2(0.0, 9.0));
            world.spawn(Team::Red, Kind::Rifleman, fence + vec2(0.0, -80.0));
            world.controls[0].camera = view::centered_on(fence);
        }
        "path" => {
            // One squad west of the ridge at cols 92 and 93, rows 16 to 50,
            // with passes at rows 27-28 and 44-45.
            world.spawn(Team::Blue, Kind::Pistolero, vec2(85.0 * 8.0, 24.0 * 8.0));
            world.controls[0].camera = view::centered_on(vec2(92.0 * 8.0, 26.0 * 8.0));
        }
        "crowd" => {
            // Six blue squads near the middle, for selection and groups.
            let at = vec2(880.0, 640.0);
            for i in 0..6 {
                let kind = if i % 2 == 0 { Kind::Pistolero } else { Kind::Rifleman };
                world.spawn(Team::Blue, kind, at + vec2((i % 3) as f32 * 40.0 - 40.0, (i / 3) as f32 * 40.0 - 20.0));
            }
            world.controls[0].camera = view::centered_on(at);
        }
        "claim" => {
            // Blue pistoleros south-west of blue's water tower, cells 58-59 of
            // rows 28-29, which no one holds, clear of its lot to the west.
            let tower = vec2(59.0 * 8.0, 29.0 * 8.0);
            world.spawn(Team::Blue, Kind::Pistolero, tower + vec2(-50.0, 30.0));
            world.controls[0].camera = view::centered_on(tower);
        }
        "siege" => {
            // Blue riflemen and pistoleros by the east wall of red's fort, out of
            // reach of red's three squads 30 out from its gate, on the west.
            let fort = world.terrain.fort(Team::Red).pos;
            world.spawn(Team::Blue, Kind::Rifleman, fort + vec2(58.0, -14.0));
            world.spawn(Team::Blue, Kind::Pistolero, fort + vec2(54.0, 16.0));
            let gate = world.terrain.fort(Team::Blue).pos + vec2(48.0, 0.0);
            for (kind, at) in [
                (Kind::Pistolero, vec2(8.0, -30.0)),
                (Kind::Pistolero, vec2(8.0, 30.0)),
                (Kind::Rifleman, vec2(20.0, 0.0)),
            ] {
                world.spawn(Team::Red, kind, mirror(gate + at + vec2(30.0, 0.0)));
            }
            world.controls[0].camera = view::centered_on(fort);
        }
        "dynamite" => {
            // Red riflemen behind the fence at cells 44 to 49 of row 64, and
            // blue dynamiters 62 to the north, in throwing range.
            let fence = vec2(47.0 * 8.0, 64.0 * 8.0 + 4.0);
            world.spawn(Team::Red, Kind::Rifleman, fence + vec2(0.0, 9.0));
            world.spawn(Team::Blue, Kind::Dynamiter, fence + vec2(0.0, -62.0));
            world.controls[0].camera = view::centered_on(fence + vec2(0.0, -20.0));
        }
        "wagons" => {
            // In the open of the skirmish: a blue gun wagon and Gatling to the
            // west, two squads of red riflemen and one of pistoleros to the east,
            // 110 to 150 off, the Gatling out of range.
            let at = vec2(568.0, 728.0);
            world.spawn(Team::Blue, Kind::Gunner, at + vec2(-60.0, -20.0));
            world.spawn(Team::Blue, Kind::Gatling, at + vec2(-80.0, 24.0));
            world.spawn(Team::Red, Kind::Rifleman, at + vec2(50.0, -24.0));
            world.spawn(Team::Red, Kind::Rifleman, at + vec2(60.0, 20.0));
            world.spawn(Team::Red, Kind::Pistolero, at + vec2(40.0, 0.0));
            world.controls[0].camera = view::centered_on(at);
        }
        "base" => {
            // Blue's fort and lots with a building at each stage: the gunsmith
            // standing, the powder house half up, the livery a ruin, the saloon
            // a lot; blue pistoleros out of the gate, and red riflemen 150 east
            // of them, out of range. Red's buildings all stand.
            let bt = world.tuning.buildings.clone();
            buildings::raise(&mut world.terrain, Team::Blue, buildings::Kind::Gunsmith, &bt);
            for building in world.terrain.buildings.iter_mut().filter(|b| b.claim.is_none() && b.team == Team::Blue) {
                match building.kind {
                    buildings::Kind::PowderHouse => {
                        building.stage = Stage::Rising { left: bt.build_steps / 2 };
                        building.hp = bt.hp / 2.0;
                    }
                    buildings::Kind::Livery => building.stage = Stage::Ruin,
                    _ => {}
                }
            }
            for kind in buildings::Kind::FORT {
                buildings::raise(&mut world.terrain, Team::Red, kind, &bt);
            }
            let gate = world.terrain.fort(Team::Blue).gate();
            world.spawn(Team::Blue, Kind::Pistolero, gate + vec2(30.0, 0.0));
            world.spawn(Team::Red, Kind::Rifleman, gate + vec2(180.0, 0.0));
            world.controls[0].camera = view::centered_on(world.terrain.fort(Team::Blue).pos + vec2(60.0, 0.0));
        }
        "upgrades" => {
            // Blue has held its near gold claim, water tower and depot long
            // enough to upgrade them, and has: a stamp mill on the gold, a
            // stockade on the water and a hotel on the depot; blue pistoleros
            // on the gold claim. Red holds its own near gold, its hotel half
            // up. Red's riflemen stand by its fort.
            let bt = world.tuning.buildings.clone();
            let held = bt.hold_steps;
            for (at, kind) in [
                (NEAR_GOLD, buildings::Kind::Mill),
                (WATER, buildings::Kind::Stockade),
                (DEPOT, buildings::Kind::Hotel),
            ] {
                let id = claim_near(world, at);
                if let Some(claim) = world.terrain.claims.iter_mut().find(|c| c.id == id) {
                    claim.owner = Some(Team::Blue);
                    claim.held = held;
                }
                buildings::raise_upgrade(&mut world.terrain, id, Team::Blue, kind, &bt);
            }
            let red = claim_near(world, mirror(NEAR_GOLD));
            if let Some(claim) = world.terrain.claims.iter_mut().find(|c| c.id == red) {
                claim.owner = Some(Team::Red);
                claim.held = held;
            }
            buildings::raise_upgrade(&mut world.terrain, red, Team::Red, buildings::Kind::Hotel, &bt);
            let lot = buildings::lot_of(&world.terrain, red, Team::Red).map(|b| b.id);
            if let Some(lot) = world.terrain.buildings.iter_mut().find(|b| Some(b.id) == lot) {
                lot.stage = Stage::Rising { left: bt.build_steps / 2 };
                lot.hp = bt.hp / 2.0;
            }
            world.spawn(Team::Blue, Kind::Pistolero, NEAR_GOLD + vec2(0.0, 6.0));
            world.spawn(Team::Red, Kind::Rifleman, world.terrain.fort(Team::Red).gate() + vec2(-30.0, 0.0));
            world.controls[0].camera = view::centered_on(NEAR_GOLD + vec2(-10.0, -20.0));
        }
        "shops" => {
            // Every shop of each side stands. Blue has its repeaters and its
            // big charges on their way, half come, and $1000; red has every
            // upgrade. Blue riflemen out of the gate; red's by its fort.
            let bt = world.tuning.buildings.clone();
            for team in [Team::Blue, Team::Red] {
                for kind in buildings::Kind::FORT {
                    buildings::raise(&mut world.terrain, team, kind, &bt);
                }
            }
            for improvement in Improvement::ALL {
                improvements::grant(&mut world.terrain, Team::Red, improvement);
            }
            world.economy.money[Team::Blue.index()] = 1000;
            for improvement in [Improvement::Repeaters, Improvement::BigCharges] {
                improvements::buy(world, Team::Blue, improvement, &mut Vec::new());
                let half = world.tuning.improvements.order_steps / 2;
                for shop in world.terrain.buildings.iter_mut().filter(|b| b.claim.is_none() && b.team == Team::Blue) {
                    for bought in shop.bought.iter_mut().filter(|b| b.improvement == improvement) {
                        bought.left = half.max(1);
                    }
                }
            }
            let gate = world.terrain.fort(Team::Blue).gate();
            world.spawn(Team::Blue, Kind::Rifleman, gate + vec2(30.0, 0.0));
            world.spawn(Team::Red, Kind::Rifleman, world.terrain.fort(Team::Red).gate() + vec2(-30.0, 0.0));
            world.controls[0].camera = view::centered_on(world.terrain.fort(Team::Blue).pos + vec2(60.0, 0.0));
        }
        "works" => {
            // The field works, in the open of the skirmish: blue's shops stand
            // and it has $1000; its pistoleros, riflemen and dynamiters stand
            // west of the middle, a barricade built in front of the riflemen,
            // another's site half done, a charge buried east of them and a
            // tower behind them, half its shots gone, a supply wagon on its
            // way to it from the fort. Red's riflemen stand 170 east, out of
            // range.
            let bt = world.tuning.buildings.clone();
            for kind in buildings::Kind::FORT {
                buildings::raise(&mut world.terrain, Team::Blue, kind, &bt);
            }
            world.economy.money[Team::Blue.index()] = 1000;
            let at = vec2(568.0, 728.0);
            world.spawn(Team::Blue, Kind::Pistolero, at + vec2(-40.0, -30.0));
            world.spawn(Team::Blue, Kind::Rifleman, at + vec2(-50.0, 10.0));
            world.spawn(Team::Blue, Kind::Dynamiter, at + vec2(-70.0, 40.0));
            let wt = world.tuning.works.clone();
            let pieces = works::pieces(at + vec2(-41.0, 10.0), true, wt.barricade_pieces);
            for (pos, kind) in pieces {
                let id = world.ids.next_id();
                world.terrain.cover.push(terrain::Cover { id, kind, pos, hp: world.tuning.cover.barricade_hp });
            }
            let id = world.ids.next_id();
            let site = works::Site {
                id,
                team: Team::Blue,
                work: works::Work::Barricade,
                at: at + vec2(-31.0, -30.0),
                across: true,
                left: wt.barricade_steps / 2,
            };
            world.works.sites.push(site);
            if let Some(squad) = world.squads.iter_mut().find(|squad| squad.kind == Kind::Pistolero) {
                squad.order(crate::squads::Order::Build { site: id }, false);
            }
            // A charge buried between them, which red does not see.
            let id = world.ids.next_id();
            world.works.charges.push(works::Charge { id, team: Team::Blue, pos: at + vec2(30.0, 10.0) });
            // A tower north-west of them with half its shots, and a supply
            // wagon by blue's fort sent to it.
            let id = world.ids.next_id();
            world.terrain.buildings.push(buildings::Building {
                id,
                team: Team::Blue,
                kind: buildings::Kind::Tower,
                pos: at + vec2(-90.0, -20.0),
                hp: wt.tower_hp,
                stage: Stage::Standing,
                claim: None,
                bought: Vec::new(),
                ammo: wt.tower_shots / 2,
                reload: 0,
            });
            let gate = world.terrain.fort(Team::Blue).gate();
            let wagon = world.spawn(Team::Blue, Kind::Supply, gate + vec2(30.0, 0.0));
            if let Some(squad) = world.squads.iter_mut().find(|squad| squad.id == wagon) {
                squad.order(crate::squads::Order::Supply { building: id, home: false }, false);
            }
            world.spawn(Team::Red, Kind::Rifleman, at + vec2(120.0, 10.0));
            world.controls[0].camera = view::centered_on(at + vec2(20.0, 0.0));
        }
        other => panic!("no start `{other}`: the starts are title, {}", NAMES.join(", ")),
    }
}
