//! Squads: their kinds and men, their orders, how they walk, and how they are
//! drawn. A squad's `pos` is its middle, which walks the path; each man walks to
//! his place in the squad's formation about it. Firing is in `combat`.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::terrain::Terrain;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Team {
    /// The player, on the left of the map.
    Blue,
    /// The computer, on the right.
    Red,
}

impl Team {
    pub fn other(self) -> Team {
        match self {
            Team::Blue => Team::Red,
            Team::Red => Team::Blue,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Team::Blue => 0,
            Team::Red => 1,
        }
    }

    /// The team's color on the minimap, the rings and the bars.
    pub fn color(self) -> Color {
        match self {
            Team::Blue => Color::hex(0x78a4ec),
            Team::Red => Color::hex(0xec6a5e),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Fast, strong up close.
    Pistolero,
    /// Slow, strong at range.
    Rifleman,
    /// Throws TNT at a spot: no gun, a blast that hurts all in its radius.
    Dynamiter,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Pistolero, Kind::Rifleman, Kind::Dynamiter];

    /// Its name on the panel, plural.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pistolero => "Pistoleros",
            Kind::Rifleman => "Riflemen",
            Kind::Dynamiter => "Dynamiters",
        }
    }

    pub fn sprite(self, team: Team) -> &'static str {
        match (self, team) {
            (Kind::Pistolero, Team::Blue) => "pistolero_blue",
            (Kind::Pistolero, Team::Red) => "pistolero_red",
            (Kind::Rifleman, Team::Blue) => "rifleman_blue",
            (Kind::Rifleman, Team::Red) => "rifleman_red",
            (Kind::Dynamiter, Team::Blue) => "dynamiter_blue",
            (Kind::Dynamiter, Team::Red) => "dynamiter_red",
        }
    }

    /// Whether its men throw TNT rather than fire.
    pub fn throws(self) -> bool {
        self == Kind::Dynamiter
    }
}

/// The numbers of one kind of squad.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindTuning {
    /// Men in a full squad.
    pub men: u32,
    /// Hit points of each man.
    pub hp: f32,
    /// Pixels a second.
    pub speed: f32,
    /// How far a man shoots, in pixels.
    pub range: f32,
    /// Damage of a shot that hits a man in the open; a dynamiter's is his
    /// stick's at the middle of its blast.
    pub damage: f32,
    /// Steps between a man's shots, and up to a quarter more at random.
    pub reload: u32,
    /// The chance a shot hits a man next to the shooter, falling to `hit_far`
    /// at the edge of the range. A dynamiter's is the chance his stick lands on
    /// the spot, not up to `tnt.scatter` off it.
    pub hit_near: f32,
    pub hit_far: f32,
    /// Money to recruit a squad (M2).
    pub cost: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SquadsTuning {
    /// Pixels between the men of a formation.
    pub spacing: f32,
    pub pistolero: KindTuning,
    pub rifleman: KindTuning,
    pub dynamiter: KindTuning,
}

impl SquadsTuning {
    pub fn of(&self, kind: Kind) -> &KindTuning {
        match kind {
            Kind::Pistolero => &self.pistolero,
            Kind::Rifleman => &self.rifleman,
            Kind::Dynamiter => &self.dynamiter,
        }
    }
}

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
    /// Dynamiters only: walk into range of the spot and throw at it, `left`
    /// sticks more, one a man when it was given.
    Throw { at: Vec2, left: u32 },
}

/// What a squad fires at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Target {
    Squad { id: u32 },
    Fort { team: Team },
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
}

impl Squad {
    /// A full squad standing in formation about `pos`.
    pub fn new(id: u32, team: Team, kind: Kind, pos: Vec2, tuning: &SquadsTuning) -> Squad {
        let kt = tuning.of(kind);
        let n = kt.men as usize;
        let men = (0..n)
            .map(|i| Man {
                pos: pos + slot(i, n, tuning.spacing),
                hp: kt.hp,
                reload: 0,
                walk: 0,
                facing_left: team == Team::Red,
                aim: 0,
            })
            .collect();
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

    /// The box round its men's feet and bodies.
    pub fn bounds(&self) -> Rect {
        let mut lo = self.pos;
        let mut hi = self.pos;
        for man in &self.men {
            lo = vec2(lo.x.min(man.pos.x), lo.y.min(man.pos.y));
            hi = vec2(hi.x.max(man.pos.x), hi.y.max(man.pos.y));
        }
        Rect::new(lo.x - 4.0, lo.y - 11.0, hi.x - lo.x + 8.0, hi.y - lo.y + 12.0)
    }

    /// Whether a world point is on one of its men.
    pub fn hit_by(&self, p: Vec2) -> bool {
        self.men.iter().any(|man| Rect::new(man.pos.x - 4.0, man.pos.y - 11.0, 8.0, 12.0).contains(p))
    }

    /// The distance from `p` to its nearest man.
    pub fn distance_to(&self, p: Vec2) -> f32 {
        self.men.iter().map(|man| man.pos.distance(p)).fold(f32::INFINITY, f32::min)
    }
}

/// Where man `i` of `n` stands from the squad's middle: rows of three, every
/// other row set half a place across.
pub fn slot(i: usize, n: usize, spacing: f32) -> Vec2 {
    let per_row = if n <= 4 { 2 } else { 3 };
    let rows = n.div_ceil(per_row);
    let row = i / per_row;
    let in_row = if row + 1 == rows { n - row * per_row } else { per_row };
    let col = i % per_row;
    let x = (col as f32 - (in_row as f32 - 1.0) / 2.0) * spacing + if row % 2 == 1 { spacing / 4.0 } else { 0.0 };
    let y = (row as f32 - (rows as f32 - 1.0) / 2.0) * spacing * 0.8;
    vec2(x, y)
}

/// Each squad's step: drop finished orders, walk the order in hand, and bring
/// the men to their places.
pub fn step(squads: &mut [Squad], terrain: &Terrain, tuning: &SquadsTuning) {
    let others: Vec<(u32, Vec2)> = squads.iter().map(|squad| (squad.id, squad.pos)).collect();
    let near: Vec<(u32, Vec<Vec2>)> =
        squads.iter().map(|squad| (squad.id, squad.men.iter().map(|man| man.pos).collect())).collect();
    for squad in squads.iter_mut() {
        let kt = tuning.of(squad.kind);
        squad.moving = false;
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
                    let Some((_, at)) = others.iter().find(|(other, _)| *other == id) else {
                        squad.orders.remove(0);
                        squad.path.clear();
                        squad.path_goal = None;
                        continue;
                    };
                    let men = near.iter().find(|(other, _)| *other == id).map(|(_, men)| men);
                    let closest = men
                        .map(|men| men.iter().map(|m| m.distance(squad.pos)).fold(f32::INFINITY, f32::min))
                        .unwrap_or(f32::INFINITY);
                    if closest <= kt.range * 0.85 {
                        squad.path.clear();
                        squad.path_goal = None;
                        break None;
                    }
                    break Some(*at);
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
            }
        };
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
            let place = squad.pos + slot(i, n, tuning.spacing);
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
            } else {
                man.walk = 0;
            }
        }
    }
}

/// The frame of a man: 0 stand, 1 to 3 walk, 4 fire.
pub fn frame(man: &Man) -> u32 {
    if man.aim > 0 {
        4
    } else if man.walk > 0 {
        [1, 2, 3, 2][(man.walk / 6) as usize % 4]
    } else {
        0
    }
}

const SELECTED: Color = Color::hex(0xe8f070);

/// The men, lowest on the screen last, with marks under the selected ones and
/// a bar of the men left over a squad that has lost some or is selected.
pub fn draw(d: &mut DrawList, squads: &[Squad], selected: &[u32], tuning: &SquadsTuning) {
    for squad in squads {
        if selected.contains(&squad.id) {
            for man in &squad.men {
                d.rect(Rect::new(man.pos.x.floor() - 3.0, man.pos.y.floor(), 7.0, 1.0), SELECTED)
                    .tag("selected", squad.id);
            }
        }
    }
    let mut order: Vec<(f32, usize, usize)> = Vec::new();
    for (si, squad) in squads.iter().enumerate() {
        for (mi, man) in squad.men.iter().enumerate() {
            order.push((man.pos.y, si, mi));
        }
    }
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    for (_, si, mi) in order {
        let squad = &squads[si];
        let man = &squad.men[mi];
        d.sprite(squad.kind.sprite(squad.team), man.pos)
            .frame(frame(man))
            .flip_x(man.facing_left)
            .tag(team_tag(squad.team), squad.id);
        if man.aim > 9 && !squad.kind.throws() {
            // The muzzle flash, at the gun's end.
            let x = if man.facing_left { man.pos.x - 6.0 } else { man.pos.x + 5.0 };
            d.rect(Rect::new(x.floor(), man.pos.y.floor() - 6.0, 2.0, 1.0), Color::hex(0xffa040));
        }
    }
    for squad in squads {
        let full = tuning.of(squad.kind).men as usize;
        if selected.contains(&squad.id) || squad.men.len() < full {
            let b = squad.bounds();
            let w = (full * 2) as f32;
            let x = (b.center().x - w / 2.0).floor();
            let y = b.y.floor() - 3.0;
            d.rect(Rect::new(x - 1.0, y - 1.0, w + 1.0, 3.0), Color::hex(0x1a1c2c)).tag("bar", squad.id);
            d.rect(Rect::new(x, y, (squad.men.len() * 2) as f32 - 1.0, 1.0), squad.team.color())
                .tag("bar", squad.id);
        }
    }
    let mut debug = d.debug();
    for squad in squads {
        let mut from = squad.pos;
        for p in &squad.path {
            debug.line(from, *p, Color::hex(0xe8f070));
            from = *p;
        }
    }
}

/// The tag of a team's men, so `--pick` and the look line name them.
pub fn team_tag(team: Team) -> &'static str {
    match team {
        Team::Blue => "blue",
        Team::Red => "red",
    }
}
