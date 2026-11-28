//! Stances: what a squad does on its own once its orders are done. A squad
//! with orders follows them whatever its stance. Without, it holds (fires at
//! what is in range and never moves), fights (goes for whoever shot at it, or
//! an enemy that comes near, up to `leash` from its post, then walks back) or
//! retreats (shot at, it walks back to its fort, where it gets its men back).

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::squads::{KITE, Squad, SquadsTuning, Team};
use crate::terrain::{Fort, Terrain};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    /// Fires at what is in range and never moves on its own.
    #[default]
    Hold,
    /// Shot at, or an enemy near, it goes for the enemy, up to `leash` from
    /// the spot it held, then back to it.
    Fight,
    /// Shot at, it walks back to its fort.
    Retreat,
}

impl Stance {
    pub const ALL: [Stance; 3] = [Stance::Hold, Stance::Fight, Stance::Retreat];

    /// The one after it, as the panel's button turns them.
    pub fn next(self) -> Stance {
        match self {
            Stance::Hold => Stance::Fight,
            Stance::Fight => Stance::Retreat,
            Stance::Retreat => Stance::Hold,
        }
    }

    /// Its name on the panel's button.
    pub fn label(self) -> &'static str {
        match self {
            Stance::Hold => "HOLD",
            Stance::Fight => "FIGHT",
            Stance::Retreat => "FLEE",
        }
    }
}

/// A fighting squad looks for an enemy within this share of its range, past
/// what it fires at standing.
pub const SIGHT: f32 = 1.25;

/// A retreating squad is home within this of its fort's walls: inside the
/// reach where men come back (`forts.reach`, 48).
pub const HOME: f32 = 36.0;

/// A squad as the others see it: its id, side, middle and men.
pub struct Seen {
    pub id: u32,
    pub team: Team,
    pub pos: Vec2,
    pub men: Vec<Vec2>,
}

impl Seen {
    pub fn of(squad: &Squad) -> Seen {
        Seen { id: squad.id, team: squad.team, pos: squad.pos, men: squad.men.iter().map(|man| man.pos).collect() }
    }

    /// Its man nearest `p`, and how far.
    fn nearest(&self, p: Vec2) -> (Vec2, f32) {
        self.men
            .iter()
            .map(|man| (*man, man.distance(p)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((self.pos, self.pos.distance(p)))
    }
}

/// What an idle squad does this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Idle {
    Stand,
    /// Walks its path to the point.
    Walk(Vec2),
    /// A wagon that fires on the move backs away from the enemy man there.
    Kite(Vec2),
}

/// The step of a squad with no orders, by its stance. `seen` is every squad.
pub fn idle(squad: &mut Squad, seen: &[Seen], terrain: &Terrain, tuning: &SquadsTuning) -> Idle {
    let post = *squad.post.get_or_insert(squad.pos);
    match squad.stance {
        Stance::Hold => Idle::Stand,
        Stance::Retreat => {
            let Some(fort) = terrain.forts.iter().find(|fort| fort.team == squad.team && fort.hp > 0.0) else {
                squad.falling_back = false;
                return Idle::Stand;
            };
            if squad.alarm > 0 && !squad.falling_back && fort.distance_to(squad.pos) > HOME {
                squad.falling_back = true;
                squad.path.clear();
                squad.path_goal = None;
            }
            if squad.falling_back { walk_to(squad, home(fort, terrain), true) } else { Idle::Stand }
        }
        Stance::Fight => {
            let kt = tuning.of(squad.kind);
            let enemy = |other: &&Seen| other.team != squad.team && !other.men.is_empty();
            let attacker = squad.attacker.and_then(|id| seen.iter().filter(enemy).find(|other| other.id == id));
            let near = || {
                seen.iter()
                    .filter(enemy)
                    .map(|other| (other.nearest(squad.pos).1, other))
                    .filter(|(d, _)| *d <= kt.range * SIGHT)
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id)))
                    .map(|(_, other)| other)
            };
            if let Some(foe) = attacker.or_else(near) {
                if foe.nearest(post).1 <= tuning.leash + kt.range {
                    let (man, closest) = foe.nearest(squad.pos);
                    if squad.kind.fires_moving() && closest < kt.range * KITE {
                        squad.path.clear();
                        squad.path_goal = None;
                        return Idle::Kite(man);
                    }
                    if closest <= kt.range * 0.85 {
                        squad.path.clear();
                        squad.path_goal = None;
                        return Idle::Stand;
                    }
                    return walk_to(squad, foe.pos, false);
                }
                // Past the leash: it lets the foe go.
                squad.attacker = None;
                squad.alarm = 0;
            }
            walk_to(squad, post, true)
        }
    }
}

/// Where a retreating squad stands by its fort: out of the gate, on open ground.
pub fn home(fort: &Fort, terrain: &Terrain) -> Vec2 {
    terrain.nearest_open(fort.gate() + fort.out() * 16.0)
}

/// Walks to `to` unless there; at the end of its path it stands, and when
/// `stay`, holds there as its post and stops falling back.
fn walk_to(squad: &mut Squad, to: Vec2, stay: bool) -> Idle {
    let arrived = squad.pos.distance(to) < 1.0
        || squad.path.is_empty() && squad.path_goal.is_some_and(|goal| goal.distance(to) <= 12.0);
    if !arrived {
        return Idle::Walk(to);
    }
    if stay {
        squad.path_goal = None;
        squad.post = Some(squad.pos);
        squad.falling_back = false;
    }
    Idle::Stand
}
