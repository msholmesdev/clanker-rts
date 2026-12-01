//! Squads: their men, their orders and how they walk; `figures` draws them. A
//! squad's `pos` is its middle, which walks the path; each man walks to his
//! place in the squad's formation about it. A wagon is a squad of one man, the
//! wagon. The kinds are `kinds`'; firing is `combat`'s; a wagon's turning and
//! its picture are `wagons`'. What a squad does with no orders is its stance's,
//! `stances`'.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

pub use crate::kinds::{Kind, KindTuning, SquadsTuning, Team};
use crate::buildings::Stage;
use crate::stances::{self, Idle, Seen, Stance};
use crate::terrain::Terrain;
use crate::wagons;
use crate::works::{self, Works};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Man {
    /// Between his feet.
    pub pos: Vec2,
    pub hp: f32,
    /// Steps until he can fire again.
    pub reload: u32,
    /// Steps he has walked without stopping, for the walk's frames.
    pub walk: u32,
    pub facing_left: bool,
    /// Steps left of his firing pose.
    pub aim: u32,
    /// Shots left of the fire in hand, `gap` steps apart; 0 between fires.
    pub burst: u32,
    /// The way he faces, in radians, 0 right, between -π and π: a wagon turns
    /// to it, a man only looks left or right.
    pub heading: f32,
}

impl Man {
    /// A man of `team` at full `hp`, facing the enemy's side.
    pub fn new(pos: Vec2, hp: f32, team: Team) -> Man {
        Man {
            pos,
            hp,
            reload: 0,
            walk: 0,
            facing_left: team.sign() < 0.0,
            aim: 0,
            burst: 0,
            heading: if team.sign() < 0.0 { std::f32::consts::PI } else { 0.0 },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "order", rename_all = "snake_case")]
pub enum Order {
    /// Walk there, not stopping to fight.
    Move { to: Vec2 },
    /// Walk into range of that squad and fire at it until it is gone.
    Attack { squad: u32 },
    /// Walk into range of that team's fort and fire at it until it falls.
    Siege { fort: Team },
    /// Walk into range of that building and fire at it until it burns.
    Raze { building: u32 },
    /// Dynamiters only: walk into range of the spot and throw at it, `left`
    /// sticks more, one a man when it was given.
    Throw { at: Vec2, left: u32 },
    /// Walk to the work's site, a barricade's on the squad's side of it, and
    /// build it, not firing, until it is made (`works`).
    Build { site: u32 },
    /// A supply wagon only: haul shots to that tower of its alliance while it
    /// stands, to its fort to load when `home`, back to the tower when not.
    /// `works::step` gives and loads, and turns it about.
    Supply { building: u32, home: bool },
}

/// What a squad fires at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Target {
    Squad { id: u32 },
    Fort { team: Team },
    Building { id: u32 },
    /// A spot of ground a throw order named.
    Spot { pos: Vec2 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Squad {
    pub id: u32,
    pub team: Team,
    pub kind: Kind,
    /// The squad's middle, which walks its path.
    pub pos: Vec2,
    pub men: Vec<Man>,
    /// The first is the order in hand; Shift adds to the end.
    pub orders: Vec<Order>,
    /// The waypoints of the order in hand, and the point they lead to.
    pub path: Vec<Vec2>,
    pub path_goal: Option<Vec2>,
    /// What it fires at, chosen each step by `combat`.
    pub target: Option<Target>,
    /// Whether it walked this step. Infantry fire only while they stand.
    pub moving: bool,
    /// Steps it has stood short of men by its fort, toward the next man back.
    pub mend: u32,
    /// What it does when its orders are done.
    #[serde(default)]
    pub stance: Stance,
    /// Where it stood when its orders ran out, which a fighting squad comes
    /// back to; none while it has orders.
    #[serde(default)]
    pub post: Option<Vec2>,
    /// Steps left of its alarm since it was last shot or thrown at, and by whom.
    #[serde(default)]
    pub alarm: u32,
    #[serde(default)]
    pub attacker: Option<u32>,
    /// A retreating squad on its way back to its fort.
    #[serde(default)]
    pub falling_back: bool,
    /// The shots a supply wagon carries for the towers; 0 for any other.
    #[serde(default)]
    pub load: u32,
}

impl Squad {
    /// A full squad standing in formation about `pos`.
    pub fn new(id: u32, team: Team, kind: Kind, pos: Vec2, tuning: &SquadsTuning) -> Squad {
        let kt = tuning.of(kind);
        let n = kt.men as usize;
        let men = (0..n).map(|i| Man::new(pos + slot(i, n, tuning.spacing, team), kt.hp, team)).collect();
        Squad {
            id,
            team,
            kind,
            pos,
            men,
            orders: Vec::new(),
            path: Vec::new(),
            path_goal: None,
            target: None,
            moving: false,
            mend: 0,
            stance: Stance::Hold,
            post: None,
            alarm: 0,
            attacker: None,
            falling_back: false,
            load: 0,
        }
    }

    /// Replaces the orders with one, or with Shift adds it to the end.
    pub fn order(&mut self, order: Order, queue: bool) {
        if !queue {
            self.orders.clear();
            self.path.clear();
            self.path_goal = None;
        }
        self.orders.push(order);
    }

    pub fn stop(&mut self) {
        self.orders.clear();
        self.path.clear();
        self.path_goal = None;
    }

    /// The box round its men's feet and bodies, or its wagon.
    pub fn bounds(&self) -> Rect {
        let mut lo = self.pos;
        let mut hi = self.pos;
        for man in &self.men {
            lo = vec2(lo.x.min(man.pos.x), lo.y.min(man.pos.y));
            hi = vec2(hi.x.max(man.pos.x), hi.y.max(man.pos.y));
        }
        let body = self.kind.body();
        Rect::new(lo.x + body.x, lo.y + body.y, hi.x - lo.x + body.w, hi.y - lo.y + body.h)
    }

    /// Whether a world point is on one of its men.
    pub fn hit_by(&self, p: Vec2) -> bool {
        let body = self.kind.body();
        self.men.iter().any(|man| Rect::new(man.pos.x + body.x, man.pos.y + body.y, body.w, body.h).contains(p))
    }

    /// The distance from `p` to its nearest man.
    pub fn distance_to(&self, p: Vec2) -> f32 {
        self.men.iter().map(|man| man.pos.distance(p)).fold(f32::INFINITY, f32::min)
    }
}

/// Where man `i` of `n` of `team` stands from the squad's middle: rows of
/// three, every other row set half a place across; red's the twin of blue's.
pub fn slot(i: usize, n: usize, spacing: f32, team: Team) -> Vec2 {
    let per_row = if n <= 4 { 2 } else { 3 };
    let rows = n.div_ceil(per_row);
    let row = i / per_row;
    let in_row = if row + 1 == rows { n - row * per_row } else { per_row };
    let col = i % per_row;
    let x = (col as f32 - (in_row as f32 - 1.0) / 2.0) * spacing + if row % 2 == 1 { spacing / 4.0 } else { 0.0 };
    let y = (row as f32 - (rows as f32 - 1.0) / 2.0) * spacing * 0.8;
    vec2(x, y) * team.sign()
}

/// Each squad's step: drop finished orders, walk the order in hand, and bring
/// the men to their places, a wagon turning the way it rolls.
pub fn step(squads: &mut [Squad], terrain: &Terrain, works: &Works, arms: &[SquadsTuning; crate::kinds::TEAMS]) {
    let seen: Vec<Seen> = squads.iter().map(Seen::of).collect();
    for squad in squads.iter_mut() {
        let tuning = &arms[squad.team.index()];
        let kt = tuning.of(squad.kind);
        squad.moving = false;
        squad.alarm = squad.alarm.saturating_sub(1);
        if squad.alarm == 0 {
            squad.attacker = None;
        }
        if !squad.orders.is_empty() {
            squad.post = None;
            squad.falling_back = false;
        }
        // The enemy man a wagon that fires on the move backs away from.
        let mut kite = None;
        // The order in hand, dropping those that are done.
        let dest = loop {
            match squad.orders.first() {
                None => break None,
                Some(Order::Move { to }) => {
                    let to = *to;
                    if squad.pos.distance(to) < 0.5 || squad.path_goal.is_some() && squad.path.is_empty() {
                        squad.orders.remove(0);
                        squad.path_goal = None;
                        continue;
                    }
                    break Some(to);
                }
                Some(Order::Attack { squad: id }) => {
                    let id = *id;
                    let Some(foe) = seen.iter().find(|other| other.id == id) else {
                        squad.orders.remove(0);
                        squad.path.clear();
                        squad.path_goal = None;
                        continue;
                    };
                    let at = foe.pos;
                    let nearest =
                        foe.men.iter().copied().min_by(|a, b| a.distance(squad.pos).total_cmp(&b.distance(squad.pos)));
                    let closest = nearest.map_or(f32::INFINITY, |m| m.distance(squad.pos));
                    if squad.kind.fires_moving() && closest < kt.range * KITE {
                        kite = nearest;
                        squad.path.clear();
                        squad.path_goal = None;
                        break None;
                    }
                    if closest <= kt.range * 0.85 {
                        squad.path.clear();
                        squad.path_goal = None;
                        break None;
                    }
                    break Some(at);
                }
                Some(Order::Siege { fort: team }) => {
                    let team = *team;
                    let Some(fort) = terrain.forts.iter().find(|fort| fort.team == team && fort.hp > 0.0) else {
                        squad.orders.remove(0);
                        squad.path.clear();
                        squad.path_goal = None;
                        continue;
                    };
                    if fort.distance_to(squad.pos) <= kt.range * 0.85 {
                        squad.path.clear();
                        squad.path_goal = None;
                        break None;
                    }
                    // The wall nearest the squad when the order began, kept while
                    // the path to it lasts.
                    break Some(squad.path_goal.unwrap_or_else(|| fort.approach(squad.pos)));
                }
                Some(Order::Raze { building: id }) => {
                    let id = *id;
                    let Some(building) = terrain.buildings.iter().find(|b| b.id == id && b.up()) else {
                        squad.orders.remove(0);
                        squad.path.clear();
                        squad.path_goal = None;
                        continue;
                    };
                    if building.distance_to(squad.pos) <= kt.range * 0.85 {
                        squad.path.clear();
                        squad.path_goal = None;
                        break None;
                    }
                    break Some(squad.path_goal.unwrap_or_else(|| building.approach(squad.pos)));
                }
                Some(Order::Throw { at, left }) => {
                    let at = *at;
                    if *left == 0 {
                        squad.orders.remove(0);
                        squad.path.clear();
                        squad.path_goal = None;
                        continue;
                    }
                    if squad.pos.distance(at) <= kt.range * 0.85 {
                        squad.path.clear();
                        squad.path_goal = None;
                        break None;
                    }
                    break Some(at);
                }
                Some(Order::Build { site: id }) => {
                    let id = *id;
                    let Some(site) = works.sites.iter().find(|site| site.id == id) else {
                        squad.orders.remove(0);
                        squad.path.clear();
                        squad.path_goal = None;
                        continue;
                    };
                    let to = works::stand(site, squad.pos, terrain);
                    // There, or at the end of a path that led as near as it could.
                    let there = squad.pos.distance(to) < 0.5
                        || squad.path.is_empty() && squad.path_goal.is_some_and(|goal| goal.distance(to) <= 12.0);
                    if there {
                        break None;
                    }
                    break Some(to);
                }
                Some(Order::Supply { building: id, home }) => {
                    let (id, home) = (*id, *home);
                    let tower = terrain.buildings.iter().find(|b| {
                        b.id == id && b.kind.field() && b.stage == Stage::Standing && !terrain.foes(b.team, squad.team)
                    });
                    let fort = terrain.forts.iter().find(|fort| fort.team == squad.team && fort.hp > 0.0);
                    let (Some(tower), Some(fort)) = (tower, fort) else {
                        squad.orders.remove(0);
                        squad.path.clear();
                        squad.path_goal = None;
                        continue;
                    };
                    let (near, way) = if home {
                        (fort.distance_to(squad.pos), fort.approach(squad.pos))
                    } else {
                        (tower.distance_to(squad.pos), tower.approach(squad.pos))
                    };
                    if near <= works::HAUL_NEAR {
                        squad.path.clear();
                        squad.path_goal = None;
                        break None;
                    }
                    break Some(squad.path_goal.unwrap_or(way));
                }
            }
        };
        let dest = if squad.orders.is_empty() {
            match stances::idle(squad, &seen, terrain, tuning) {
                Idle::Stand => None,
                Idle::Walk(to) => Some(to),
                Idle::Kite(from) => {
                    kite = Some(from);
                    None
                }
            }
        } else {
            dest
        };
        if let Some(from) = kite {
            squad.moving = back_off(&mut squad.pos, from, kt.speed * DT, terrain);
        } else if dest.is_none() && squad.orders.is_empty() {
            // Not walking: it still fires as it steps aside.
            make_room(squad, &seen, terrain);
        }
        if let Some(dest) = dest {
            let stale =
                squad.path.is_empty() || squad.path_goal.is_none_or(|goal| goal.distance(dest) > 12.0);
            if stale {
                squad.path = terrain.path(squad.pos, dest);
                squad.path_goal = Some(dest);
                if squad.path.is_empty() {
                    // Nowhere to go: the order is dropped next step.
                    continue;
                }
            }
            let mut budget = kt.speed * DT;
            while budget > 0.0 && !squad.path.is_empty() {
                let way = squad.path[0] - squad.pos;
                let length = way.length();
                if length <= budget {
                    squad.pos = squad.path.remove(0);
                    budget -= length;
                } else {
                    squad.pos += way * (budget / length);
                    budget = 0.0;
                }
            }
            squad.moving = true;
        }
        // The men walk to their places, a little faster than the squad.
        let n = squad.men.len();
        let pace = kt.speed * 1.4 * DT;
        for (i, man) in squad.men.iter_mut().enumerate() {
            let place = squad.pos + slot(i, n, tuning.spacing, squad.team);
            let to = if terrain.open(place) { place } else { squad.pos };
            let way = to - man.pos;
            let length = way.length();
            // While the squad walks, a man keeps up with his place however
            // close he is: a squad slower than 0.4 pixels a step would
            // otherwise have him stand every other step, his walk reset.
            if length > 0.4 || squad.moving && length > 0.0 {
                let delta = if length <= pace { way } else { way * (pace / length) };
                let before = man.pos;
                terrain.slide(&mut man.pos, delta);
                man.walk += 1;
                if (man.pos.x - before.x).abs() > pace * 0.25 {
                    man.facing_left = man.pos.x < before.x;
                }
                let moved = man.pos - before;
                if squad.kind.wagon() && moved.length() > pace * 0.25 {
                    man.heading = wagons::turn(man.heading, moved.angle(), tuning.wagon_turn * DT);
                }
            } else {
                man.walk = 0;
            }
        }
    }
}

/// Closer than this, two squads of a side standing with no orders step apart.
pub const APART: f32 = 12.0;
/// Pixels a second a squad steps aside to make room.
const ROOM_SPEED: f32 = 12.0;

/// A squad with no orders standing within `APART` of another of its side that
/// has none either steps away from it, its post with it: squads sent to one
/// spot, or come to it on their own, do not stand on each other. Of two on the
/// very same spot, the later raised steps aside.
fn make_room(squad: &mut Squad, seen: &[Seen], terrain: &Terrain) {
    let mut away = Vec2::ZERO;
    for other in seen.iter().filter(|o| o.id != squad.id && o.team == squad.team && !o.busy) {
        let d = squad.pos - other.pos;
        let length = d.length();
        if length >= APART {
            continue;
        }
        let push = if length > 0.01 {
            d / length
        } else if squad.id > other.id {
            vec2(squad.team.sign(), 0.0)
        } else {
            continue;
        };
        away += push * (APART - length) / APART;
    }
    let way = away.normalized();
    if way == Vec2::ZERO {
        return;
    }
    let step = ROOM_SPEED * DT;
    // Straight away, or aslant when rock is there.
    for turn in [0.0f32, 0.8, -0.8, 1.6, -1.6] {
        let (sin, cos) = trig::sin_cos(turn);
        let dir = vec2(way.x * cos - way.y * sin, way.x * sin + way.y * cos);
        let to = squad.pos + dir * step;
        if terrain.open(to) && terrain.open(squad.pos + dir * 6.0) {
            squad.pos = to;
            if squad.post.is_some() {
                squad.post = Some(to);
            }
            return;
        }
    }
}

/// The share of its range within which a wagon that fires on the move, on an
/// attack order, backs away from the squad it attacks: out of a pistol's reach
/// and most of a stick's, while it keeps firing.
pub const KITE: f32 = 0.7;

/// Moves `pos` up to `step` away from `from`, or aslant when rock or the edge
/// is behind it; whether it moved.
fn back_off(pos: &mut Vec2, from: Vec2, step: f32, terrain: &Terrain) -> bool {
    let away = (*pos - from).normalized();
    if away == Vec2::ZERO {
        return false;
    }
    // Straight away, then a little and a lot to either side.
    for turn in [0.0f32, 0.6, -0.6, 1.2, -1.2, 1.6, -1.6] {
        let (sin, cos) = trig::sin_cos(turn);
        let way = vec2(away.x * cos - away.y * sin, away.x * sin + away.y * cos);
        // Room for the wagon a little way on, not only the next step.
        if terrain.open(*pos + way * 14.0) && terrain.open(*pos + way * step) {
            *pos += way * step;
            return true;
        }
    }
    false
}
