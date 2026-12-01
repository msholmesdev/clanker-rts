//! Field works: what squads build where they stand, not on a lot. A side pays
//! for a work and marks its site (`place`); the squads chosen walk to it with
//! `Order::Build` and build it while they stand by it, one step of its work
//! a squad a step (`step`); done, it is made. A site no squad holds an order
//! for any more is taken away and its cost paid back.
//!
//! - The barricade: a row of `barricade_pieces` pieces of cover across the
//!   line from its builders to its site, in `Terrain.cover` with the map's
//!   fences and barrels, cutting shots at anyone behind it and broken by
//!   blasts. A broken piece of a barricade is taken away.
//! - The buried powder charge, dug by dynamiters with the powder house
//!   standing, at most `charges_most` a side: hidden from the side's foes, it
//!   is lit when a foe's man or wagon comes within `charge_trigger` of it, or
//!   a blast reaches it, and blows `charge_fuse` steps on, hurting all in its
//!   radius as any stick does.
//! - The lookout tower, with the gunsmith standing, no nearer `tower_apart` to
//!   another of its alliance: a `buildings::Building` of `Kind::Tower` once
//!   made, which fires at its foes' squads while it has shots (`combat`), and
//!   is fired at, blown and burnt as any building is. It stands on posts over
//!   open ground.
//! - The supply wagon (`Kind::Supply`) hauls shots to a tower of its alliance
//!   on one order (`Order::Supply`): with a load it drives there and gives a
//!   shot each `supply_give` steps to the towers within `supply_reach`; empty,
//!   it drives home and loads a shot each `supply_load` steps for
//!   `round_cost`, and sets out once full, or once the money runs short.
//!
//! Nothing a player places is solid: paths are found once an order and walked
//! with no collision, so a solid work would strand squads.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings::{self, Building, NO_SQUAD, Stage};
use crate::squads::{Kind, Order, Squad, Team};
use crate::terrain::{Cover, CoverKind, Terrain};
use crate::tnt::{self, Stick};
use crate::{Event, World};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksTuning {
    /// Pixels from its site a squad standing builds it.
    pub reach: f32,
    /// Pixels at least between a site or a work and another's site.
    pub apart: f32,
    /// What a barricade costs, its steps of work and its pieces.
    pub barricade: u32,
    pub barricade_steps: u32,
    pub barricade_pieces: u32,
    /// What a buried charge costs and its steps of work; the damage at the
    /// middle of its blast, the pixels from it a foe lights it, the steps from
    /// then to its blast, and the most a side has, buried and being dug.
    pub charge: u32,
    pub charge_steps: u32,
    pub charge_damage: f32,
    pub charge_trigger: f32,
    pub charge_fuse: u32,
    pub charges_most: u32,
    /// What a lookout tower costs, its steps of work and its hit points; how
    /// far it fires, the damage of a shot, the steps between its shots, the
    /// shots it holds, the chance a shot hits next to it and at its range's
    /// edge, and the pixels at least between two of an alliance.
    pub tower: u32,
    pub tower_steps: u32,
    pub tower_hp: f32,
    pub tower_range: f32,
    pub tower_damage: f32,
    pub tower_reload: u32,
    pub tower_shots: u32,
    pub tower_hit_near: f32,
    pub tower_hit_far: f32,
    pub tower_apart: f32,
    /// The shots a supply wagon carries; the steps between shots given to a
    /// tower within `supply_reach` of it, and loaded at its fort, each for
    /// `round_cost` dollars.
    pub supply_most: u32,
    pub supply_give: u32,
    pub supply_reach: f32,
    pub supply_load: u32,
    pub round_cost: u32,
}

impl WorksTuning {
    pub fn cost(&self, work: Work) -> u32 {
        match work {
            Work::Barricade => self.barricade,
            Work::Charge => self.charge,
            Work::Tower => self.tower,
        }
    }

    /// Steps of work it takes one squad.
    pub fn steps(&self, work: Work) -> u32 {
        match work {
            Work::Barricade => self.barricade_steps,
            Work::Charge => self.charge_steps,
            Work::Tower => self.tower_steps,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    /// A row of cover.
    Barricade,
    /// Powder buried, hidden from the foe, lit by him.
    Charge,
    /// A lookout tower with a rifle, fed by supply wagons.
    Tower,
}

impl Work {
    pub const ALL: [Work; 3] = [Work::Barricade, Work::Charge, Work::Tower];

    pub fn name(self) -> &'static str {
        match self {
            Work::Barricade => "barricade",
            Work::Charge => "charge",
            Work::Tower => "tower",
        }
    }

    /// Its picture on the works' page of the panel.
    pub fn icon(self) -> &'static str {
        match self {
            Work::Barricade => "icon_barricade",
            Work::Charge => "icon_charge",
            Work::Tower => "icon_tower",
        }
    }

    /// Whether a squad of `kind` builds it: any squad on foot, a charge
    /// dynamiters.
    pub fn built_by(self, kind: Kind) -> bool {
        match self {
            Work::Charge => kind.throws(),
            _ => !kind.wagon(),
        }
    }

    /// The building a side needs standing to place it.
    pub fn needs(self) -> Option<buildings::Kind> {
        match self {
            Work::Barricade => None,
            Work::Charge => Some(buildings::Kind::PowderHouse),
            Work::Tower => Some(buildings::Kind::Gunsmith),
        }
    }
}

/// A work paid for and being built.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub id: u32,
    pub team: Team,
    pub work: Work,
    /// Its middle.
    pub at: Vec2,
    /// A barricade's way: true when its pieces run north and south, across a
    /// line from the east or west; false when they run east and west.
    pub across: bool,
    /// Steps of work to go.
    pub left: u32,
}

/// A charge buried, waiting for a foe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Charge {
    pub id: u32,
    pub team: Team,
    pub pos: Vec2,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Works {
    /// In the order they were placed.
    pub sites: Vec<Site>,
    /// The charges buried, in the order they were made.
    #[serde(default)]
    pub charges: Vec<Charge>,
}

impl Works {
    /// `team`'s charges, buried and being dug.
    pub fn charges_of(&self, team: Team) -> usize {
        let dug = self.sites.iter().filter(|site| site.team == team && site.work == Work::Charge).count();
        dug + self.charges.iter().filter(|charge| charge.team == team).count()
    }
}

/// Pixels from a barricade's line to where its builders stand: the front men
/// of a formation are within `cover.reach` of it.
pub const STAND: f32 = 9.0;
/// Pixels between a barricade's pieces, a piece's length.
pub const PIECE: f32 = 8.0;
/// Pixels from a tower's posts, or a fort's walls, a supply wagon stands to
/// give or load.
pub const HAUL_NEAR: f32 = 16.0;

/// The middles of a barricade's pieces about `at`, and their kind.
pub fn pieces(at: Vec2, across: bool, n: u32) -> Vec<(Vec2, CoverKind)> {
    let (way, kind) = if across { (vec2(0.0, 1.0), CoverKind::BarricadeV) } else { (vec2(1.0, 0.0), CoverKind::BarricadeH) };
    (0..n).map(|i| (at + way * ((i as f32 - (n as f32 - 1.0) / 2.0) * PIECE), kind)).collect()
}

/// A barricade's way for builders coming from `from`: across the line from
/// them, by the greater of its two axes.
pub fn across_from(from: Vec2, at: Vec2) -> bool {
    let d = at - from;
    d.x.abs() >= d.y.abs()
}

/// Where a squad at `from` stands to build `site`: behind a barricade on its
/// own side of it, beside any other work.
pub fn stand(site: &Site, from: Vec2, terrain: &Terrain) -> Vec2 {
    let spot = match site.work {
        Work::Barricade => {
            let normal = if site.across { vec2(1.0, 0.0) } else { vec2(0.0, 1.0) };
            let side = if (from - site.at).dot(normal) < 0.0 { -1.0 } else { 1.0 };
            site.at + normal * side * STAND
        }
        // Beside it, the way it came.
        Work::Charge => site.at + (from - site.at).normalized() * 6.0,
        Work::Tower => site.at + (from - site.at).normalized() * 12.0,
    };
    terrain.nearest_open(spot)
}

/// Why a side cannot place a work now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// No squad that builds it is selected.
    Builders,
    /// Short of this much money.
    Money(u32),
    /// Its fort has fallen.
    Fallen,
    /// It needs this building standing.
    Needs(buildings::Kind),
    /// The side has as many as it may.
    Most,
}

/// Whether `team` can place `work` with the squads `chosen`, wherever: the
/// money, a builder among them, its fort standing.
pub fn can_place(world: &World, team: Team, work: Work, chosen: &[u32]) -> Result<(), Blocked> {
    let cost = world.tuning.works.cost(work);
    let money = world.economy.money(team);
    let lacks = work.needs().filter(|need| !buildings::standing(&world.terrain, team, *need));
    if !world.terrain.stands(team) {
        Err(Blocked::Fallen)
    } else if let Some(need) = lacks {
        Err(Blocked::Needs(need))
    } else if work == Work::Charge && world.works.charges_of(team) >= world.tuning.works.charges_most as usize {
        Err(Blocked::Most)
    } else if builders(&world.squads, team, work, chosen).next().is_none() {
        Err(Blocked::Builders)
    } else if money < cost {
        Err(Blocked::Money(cost - money))
    } else {
        Ok(())
    }
}

/// The squads of `chosen` that are `team`'s and build `work`.
pub fn builders<'a>(squads: &'a [Squad], team: Team, work: Work, chosen: &'a [u32]) -> impl Iterator<Item = &'a Squad> {
    squads.iter().filter(move |squad| squad.team == team && chosen.contains(&squad.id) && work.built_by(squad.kind))
}

/// Whether `team`'s `work` fits at `at`, laid `across`: on open ground, every
/// piece of it, no nearer than `works.apart` to another site, barricade or
/// charge, and a tower no nearer `tower_apart` to another of its alliance's.
pub fn fits(world: &World, team: Team, work: Work, at: Vec2, across: bool) -> bool {
    let wt = &world.tuning.works;
    let terrain = &world.terrain;
    let spots: Vec<Vec2> = match work {
        Work::Barricade => pieces(at, across, wt.barricade_pieces).into_iter().map(|(p, _)| p).collect(),
        Work::Charge => vec![at],
        Work::Tower => {
            let r = Rect::centered(at, buildings::TOWER_FOOT, buildings::TOWER_FOOT);
            vec![at, r.pos(), vec2(r.right(), r.y), vec2(r.x, r.bottom()), vec2(r.right(), r.bottom())]
        }
    };
    if work == Work::Tower {
        let ours = |other: Team| !terrain.foes(other, team);
        let near = |p: Vec2| p.distance(at) < wt.tower_apart;
        let towers = terrain.buildings.iter().filter(|b| b.kind.field() && b.up() && ours(b.team)).any(|b| near(b.pos));
        let sites = world.works.sites.iter().filter(|s| s.work == Work::Tower && ours(s.team)).any(|s| near(s.at));
        if towers || sites {
            return false;
        }
    }
    let open = spots.iter().all(|p| world.terrain.open(*p));
    let clear = spots.iter().all(|p| {
        world.works.sites.iter().all(|site| site.at.distance(*p) >= wt.apart)
            && world.works.charges.iter().all(|charge| charge.pos.distance(*p) >= wt.apart)
            && world.terrain.cover.iter().filter(|c| c.kind.barricade()).all(|c| c.pos.distance(*p) >= PIECE)
    });
    open && clear
}

/// The way a work placed at `at` by the squads `chosen` lies: across the line
/// from the first of them.
pub fn way(world: &World, team: Team, work: Work, at: Vec2, chosen: &[u32]) -> bool {
    builders(&world.squads, team, work, chosen).next().is_none_or(|squad| across_from(squad.pos, at))
}

/// `team` pays for `work` at `at` and the squads of `chosen` that build it are
/// sent to it, Shift (`queue`) after their orders. Whether it was placed.
pub fn place(world: &mut World, team: Team, work: Work, at: Vec2, chosen: &[u32], queue: bool, events: &mut Vec<Event>) -> bool {
    if can_place(world, team, work, chosen).is_err() {
        return false;
    }
    let across = way(world, team, work, at, chosen);
    if !fits(world, team, work, at, across) {
        return false;
    }
    let wt = &world.tuning.works;
    world.economy.money[team.index()] -= wt.cost(work);
    let id = world.ids.next_id();
    let left = wt.steps(work).max(1);
    world.works.sites.push(Site { id, team, work, at, across, left });
    let ids: Vec<u32> = builders(&world.squads, team, work, chosen).map(|squad| squad.id).collect();
    for squad in world.squads.iter_mut().filter(|squad| ids.contains(&squad.id)) {
        squad.order(Order::Build { site: id }, queue);
    }
    events.push(Event::WorkBegun { site: id, team, work });
    true
}

/// Whether `squad` has the order to build `site` in hand.
pub fn building(squad: &Squad, site: u32) -> bool {
    matches!(squad.orders.first(), Some(Order::Build { site: id }) if *id == site)
}

/// A step of the works, after the squads walk: broken barricades go, each
/// squad standing by the site it builds does a step of its work, a work done
/// is made, and a site no squad holds an order for is taken away and paid
/// back.
pub fn step(world: &mut World, events: &mut Vec<Event>) {
    let wt = world.tuning.works.clone();
    world.terrain.cover.retain(|cover| !(cover.kind.barricade() && cover.broken()));
    let mut done = Vec::new();
    for site in &mut world.works.sites {
        let at_work = world
            .squads
            .iter()
            .filter(|squad| building(squad, site.id) && !squad.moving && squad.pos.distance(site.at) <= wt.reach)
            .count() as u32;
        site.left = site.left.saturating_sub(at_work);
        if site.left == 0 {
            done.push(site.clone());
        }
    }
    for site in done {
        world.works.sites.retain(|other| other.id != site.id);
        drop_orders(&mut world.squads, site.id);
        match site.work {
            Work::Barricade => {
                for (pos, kind) in pieces(site.at, site.across, wt.barricade_pieces) {
                    let id = world.ids.next_id();
                    world.terrain.cover.push(Cover { id, kind, pos, hp: world.tuning.cover.barricade_hp });
                }
            }
            Work::Charge => world.works.charges.push(Charge { id: site.id, team: site.team, pos: site.at }),
            Work::Tower => world.terrain.buildings.push(Building {
                id: site.id,
                team: site.team,
                kind: buildings::Kind::Tower,
                pos: site.at,
                hp: wt.tower_hp,
                stage: Stage::Standing,
                claim: None,
                bought: Vec::new(),
                ammo: wt.tower_shots,
                reload: 0,
            }),
        }
        events.push(Event::WorkDone { site: site.id, team: site.team, work: site.work });
    }
    // A charge with a foe's man or wagon over it is lit.
    let terrain = &world.terrain;
    let (sprung, buried): (Vec<Charge>, Vec<Charge>) =
        std::mem::take(&mut world.works.charges).into_iter().partition(|charge| {
            world.squads.iter().filter(|squad| terrain.foes(squad.team, charge.team)).any(|squad| {
                squad.men.iter().any(|man| man.pos.distance(charge.pos) - squad.kind.reach() <= wt.charge_trigger)
            })
        });
    world.works.charges = buried;
    for charge in sprung {
        light(&mut world.combat.tnt, &charge, world.clock, &wt);
        events.push(Event::ChargeSprung { charge: charge.id, team: charge.team });
    }
    let squads = &world.squads;
    let held = |id: u32| squads.iter().any(|squad| squad.orders.contains(&Order::Build { site: id }));
    let (kept, left): (Vec<Site>, Vec<Site>) = std::mem::take(&mut world.works.sites).into_iter().partition(|site| held(site.id));
    world.works.sites = kept;
    for site in left {
        world.economy.money[site.team.index()] += wt.cost(site.work);
        events.push(Event::WorkLeft { site: site.id, team: site.team, work: site.work });
    }
    haul(world, &wt);
}

/// The supply wagons' step: at home, one loads a shot each `supply_load`
/// steps while the side has `round_cost`, and sets out once full or once it
/// has some and the money is short; out, it gives a shot each `supply_give`
/// steps to the tower of its alliance within `supply_reach` with the fewest,
/// and turns home empty.
fn haul(world: &mut World, wt: &WorksTuning) {
    let clock = world.clock;
    let alliances = world.terrain.alliances;
    let reach = world.tuning.forts.reach;
    for si in 0..world.squads.len() {
        let squad = &world.squads[si];
        let Some(Order::Supply { building, home }) = squad.orders.first().cloned() else { continue };
        let (team, pos, mut load) = (squad.team, squad.pos, squad.load);
        let turn = if home {
            let by_fort = world.terrain.forts.iter().any(|f| f.team == team && f.hp > 0.0 && f.distance_to(pos) <= reach);
            let money = &mut world.economy.money[team.index()];
            if by_fort && load < wt.supply_most && *money >= wt.round_cost && clock.is_multiple_of(wt.supply_load.max(1)) {
                *money -= wt.round_cost;
                load += 1;
            }
            load >= wt.supply_most || by_fort && load > 0 && *money < wt.round_cost
        } else {
            if load > 0 && clock.is_multiple_of(wt.supply_give.max(1)) {
                let ours = |b: &Building| alliances[b.team.index()] == alliances[team.index()];
                let tower = world
                    .terrain
                    .buildings
                    .iter_mut()
                    .filter(|b| b.kind.field() && b.stage == Stage::Standing && ours(b) && b.ammo < wt.tower_shots)
                    .filter(|b| b.distance_to(pos) <= wt.supply_reach)
                    .min_by_key(|b| (b.ammo, b.id));
                if let Some(tower) = tower {
                    tower.ammo += 1;
                    load -= 1;
                }
            }
            load == 0
        };
        let squad = &mut world.squads[si];
        squad.load = load;
        if turn {
            squad.orders[0] = Order::Supply { building, home: !home };
            squad.path.clear();
            squad.path_goal = None;
        }
    }
}

/// A charge lit where it lies, blowing `charge_fuse` steps on, as a burning
/// powder house's sticks do.
fn light(tnt: &mut tnt::Tnt, charge: &Charge, clock: u32, wt: &WorksTuning) {
    tnt.sticks.push(Stick {
        team: charge.team,
        squad: NO_SQUAD,
        from: charge.pos,
        to: charge.pos,
        damage: wt.charge_damage,
        thrown: clock,
        lands: clock,
        blows: clock + wt.charge_fuse.max(1),
        peak: 0.0,
    });
}

/// The charges the blasts of this step (`events`) reached are lit.
pub fn chain(world: &mut World, events: &mut Vec<Event>, from: usize) {
    let radius = world.tuning.tnt.radius;
    let blasts: Vec<Vec2> = events[from..]
        .iter()
        .filter_map(|event| match event {
            Event::Blast { x, y, .. } => Some(vec2(*x as f32, *y as f32)),
            _ => None,
        })
        .collect();
    if blasts.is_empty() {
        return;
    }
    let (sprung, buried): (Vec<Charge>, Vec<Charge>) = std::mem::take(&mut world.works.charges)
        .into_iter()
        .partition(|charge| blasts.iter().any(|at| at.distance(charge.pos) <= radius));
    world.works.charges = buried;
    let wt = world.tuning.works.clone();
    for charge in sprung {
        light(&mut world.combat.tnt, &charge, world.clock, &wt);
        events.push(Event::ChargeSprung { charge: charge.id, team: charge.team });
    }
}

/// Every order to build `site` dropped, the path with it when it was the order
/// in hand.
fn drop_orders(squads: &mut [Squad], site: u32) {
    for squad in squads.iter_mut() {
        let first = building(squad, site);
        squad.orders.retain(|order| *order != Order::Build { site });
        if first {
            squad.path.clear();
            squad.path_goal = None;
        }
    }
}

/// The sites and works of a side whose fort fell: gone, with nothing back.
pub fn rout(works: &mut Works, team: Team) {
    works.sites.retain(|site| site.team != team);
    works.charges.retain(|charge| charge.team != team);
}

/// The charges `seat`'s side may see: its own and its allies', never its
/// foes'. Both seats have every charge in the state, as lockstep needs.
pub fn draw_charges(d: &mut DrawList, works: &Works, terrain: &Terrain, team: Team) {
    for charge in works.charges.iter().filter(|charge| !terrain.foes(charge.team, team)) {
        d.sprite("charge", charge.pos).tag("charge", charge.id);
    }
}

const PEG: Color = Color::hex(0xb07a48);
const LINE: Color = Color::hex(0xd8b060);
const INK: Color = Color::hex(0x1a1c2c);
const GOLD: Color = Color::hex(0xf2c23e);

/// The sites, for every seat: pegs and a line where the work will stand, and
/// a bar of the work done over them.
pub fn draw_sites(d: &mut DrawList, works: &Works, tuning: &WorksTuning) {
    for site in &works.sites {
        let id = site.id;
        let (lo, hi) = match site.work {
            Work::Barricade => {
                let half = tuning.barricade_pieces as f32 * PIECE / 2.0;
                let way = if site.across { vec2(0.0, half) } else { vec2(half, 0.0) };
                (site.at - way, site.at + way)
            }
            Work::Charge => (site.at - vec2(3.0, 0.0), site.at + vec2(3.0, 0.0)),
            Work::Tower => (site.at - vec2(6.0, 0.0), site.at + vec2(6.0, 0.0)),
        };
        let (lo, hi) = (vec2(lo.x.floor(), lo.y.floor()), vec2(hi.x.floor(), hi.y.floor()));
        // A dotted line between two pegs.
        let n = (hi - lo).length().max(1.0) as i32;
        for k in (0..=n).step_by(2) {
            let p = lo + (hi - lo) * (k as f32 / n as f32);
            d.rect(Rect::new(p.x.floor(), p.y.floor(), 1.0, 1.0), LINE).tag("site", id);
        }
        for p in [lo, hi] {
            d.rect(Rect::new(p.x, p.y - 3.0, 1.0, 4.0), PEG).tag("site", id);
        }
        let done = 1.0 - site.left as f32 / tuning.steps(site.work).max(1) as f32;
        let (x, y) = ((site.at.x - 8.0).floor(), (lo.y.min(hi.y) - 8.0).floor());
        d.rect(Rect::new(x - 1.0, y - 1.0, 18.0, 3.0), INK).tag("site_bar", id);
        d.rect(Rect::new(x, y, (16.0 * done).ceil().max(1.0), 1.0), GOLD).tag("site_bar", id);
    }
}

/// Where a work being placed would go, at the pointer of `seat`: its pieces
/// or its footprint, gold where it fits and red where it does not.
pub fn draw_placing(d: &mut DrawList, world: &World, seat: usize) {
    let control = &world.controls[seat];
    let (Some(work), Some(at)) = (control.placing, control.pointer_world()) else { return };
    let across = way(world, control.team, work, at, &control.selected);
    let fit = fits(world, control.team, work, at, across);
    let color = if fit { Color::hex(0xfff0a0) } else { Color::hex(0xec6a5e) };
    match work {
        Work::Barricade => {
            for (p, kind) in pieces(at, across, world.tuning.works.barricade_pieces) {
                let (w, h) = kind.size();
                let r = Rect::centered(vec2(p.x.floor(), p.y.floor()), w, h);
                d.rect_outline(r, color).tag("hud", 4);
            }
        }
        // The spot, and the reach of its blast.
        Work::Charge => {
            d.rect(Rect::new(at.x.floor() - 1.0, at.y.floor(), 3.0, 1.0), color).tag("hud", 4);
            tnt::draw_reach(d, at, world.tuning.tnt.radius, world.tick);
        }
        // Its posts, and the reach of its rifle.
        Work::Tower => {
            let r = Rect::centered(vec2(at.x.floor(), at.y.floor()), buildings::TOWER_FOOT, buildings::TOWER_FOOT);
            d.rect_outline(r, color).tag("hud", 4);
            tnt::draw_reach(d, at, world.tuning.works.tower_range, world.tick);
        }
    }
}
