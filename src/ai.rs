//! The computer opponent: red, and blue too for self-play (`ai.blue`). Every
//! `think_every` steps a side thinks:
//!
//! 1. It takes the next step of its plan, `ai.plan`, a kind to recruit or a
//!    building to build, when it has the money, and saves for it when it has
//!    not. A kind it lacks a building for has it build that first; a building
//!    up already is skipped. An upgrade goes on a claim it has held long
//!    enough with its lot free, a mill where it pays most, a stockade or a
//!    hotel nearest the enemy's fort; with none, the step is skipped. A shop's
//!    upgrade is bought once its shop stands, skipped before. Recruits
//!    come out of its hotel nearest the enemy's fort, but with an enemy by its
//!    own.
//! 2. It defends: an enemy squad near its fort, or on or by a claim it holds,
//!    is met by its nearest squads not attacking until they outweigh it.
//! 3. It attacks with a group: when its squads not defending outweigh the
//!    enemy's army `attack_ratio` times, and are worth `attack_at`, they all go
//!    for the enemy fort, turning on enemy squads they meet on the way, and
//!    burning the enemy's buildings they come within `engage` of. When
//!    the attackers fall below `retreat` of the enemy, the attack is over.
//! 4. Every other squad goes to the nearest claim the side does not hold,
//!    but a squad short of men by its fort, which stays until it is whole.
//! 5. Stances by job: defenders and attackers fight, the rest hold, and a
//!    squad worth less than `flee_below` of its cost retreats when shot at.
//!
//! In a match of more than two sides, its enemy is the foe whose standing
//! fort is nearest its own (`target`): it weighs its attack against that
//! side's army and besieges that fort, but defends against, turns on and
//! burns the buildings of any foe.
//!
//! It gives its squads the orders a player gives (move, attack, siege) and
//! recruits as a player does. It sees no more than a player would use: where
//! the squads are, which is on the minimap, their men and the claims' holders.
//! What each squad was set to do is kept in `Ai`, so a squad keeps its path
//! and its job between thoughts.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings::{self, Stage};
use crate::economy;
use crate::improvements::{self, Improvement};
use crate::kinds::TEAMS;
use crate::squads::{Kind, Order, Squad, Team};
use crate::stances::Stance;
use crate::{Event, World};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiTuning {
    /// Whether the computer plays red in a match, and blue too, for self-play.
    pub red: bool,
    pub blue: bool,
    /// Steps between a side's thoughts.
    pub think_every: u32,
    /// The kinds a side recruits and the buildings it builds, in order, then
    /// again from the first.
    pub plan: Vec<Step>,
    /// Pixels from its fort that an enemy squad is a threat, and from a claim
    /// it holds.
    pub guard_fort: f32,
    pub guard_claim: f32,
    /// An attack starts when the squads free for it are worth this many times
    /// the enemy's army, and at least `attack_at`; it ends when the attackers
    /// are worth less than `retreat` times it.
    pub attack_ratio: f32,
    pub attack_at: f32,
    pub retreat: f32,
    /// Pixels within which an attacker turns on an enemy squad, or else
    /// burns an enemy building.
    pub engage: f32,
    /// A squad worth less than this share of its cost, not attacking or
    /// defending, retreats when shot at.
    pub flee_below: f32,
}

/// A step of the computer's plan: written in `tuning.toml` as the kind's, the
/// building's or the shop's upgrade's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Step {
    Recruit(Kind),
    Build(buildings::Kind),
    Improve(Improvement),
}

/// What a squad of the computer was set to do.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "job", rename_all = "snake_case")]
pub enum Job {
    /// Take that claim, then be free.
    Claim { claim: u32 },
    /// Fight that enemy squad, a threat, until it is gone or no threat.
    Defend { enemy: u32 },
    /// Go for the enemy fort with the group.
    Attack,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Duty {
    pub squad: u32,
    pub job: Job,
}

/// One side's mind.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Side {
    /// Whether the computer plays this side.
    pub on: bool,
    /// The index in the plan of the next kind to recruit.
    pub next: usize,
    /// Each squad's job; a squad with none is free.
    pub duties: Vec<Duty>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ai {
    /// Each side's, by `Team::index`.
    pub sides: [Side; TEAMS],
}

impl Ai {
    pub fn side(&self, team: Team) -> &Side {
        &self.sides[team.index()]
    }
}

/// What a squad is worth: its cost, by the share of its hit points left.
pub fn worth(world: &World, squad: &Squad) -> f32 {
    let kt = world.tuning.squads.of(squad.kind);
    let full = kt.men as f32 * kt.hp;
    let left: f32 = squad.men.iter().map(|man| man.hp).sum();
    kt.cost as f32 * left / full.max(1.0)
}

/// The whole of a side's squads' worth.
pub fn army(world: &World, team: Team) -> f32 {
    world.squads_of(team).map(|squad| worth(world, squad)).sum()
}

/// The foe a side goes for: of those whose fort stands, the one whose fort is
/// nearest its own. In a duel, the other side.
pub fn target(world: &World, team: Team) -> Option<Team> {
    let own = world.terrain.fort(team).pos;
    world
        .terrain
        .foe_forts(team)
        .min_by(|a, b| a.pos.distance(own).total_cmp(&b.pos.distance(own)).then(a.team.cmp(&b.team)))
        .map(|fort| fort.team)
}

/// The squads of `team`'s foes.
pub fn foes(world: &World, team: Team) -> impl Iterator<Item = &Squad> {
    world.squads.iter().filter(move |squad| world.terrain.foes(squad.team, team))
}

/// Each side the computer plays thinks on the multiples of `think_every` of
/// the clock, all on the same step, each first in turn: in a duel red first
/// on one and blue on the next.
/// When blue thought half way between, it recruited, built and set out first
/// in self-play, and won two matches in three; red did as well when it was
/// first.
pub fn step(world: &mut World, events: &mut Vec<Event>) {
    let every = world.tuning.ai.think_every.max(1);
    if !world.clock.is_multiple_of(every) {
        return;
    }
    let mut order = world.terrain.teams();
    order.reverse();
    if !order.is_empty() {
        let turn = (world.clock / every) as usize % order.len();
        order.rotate_left(turn);
    }
    for team in order {
        if world.ai.side(team).on {
            think(world, team, events);
        }
    }
}

/// Drops the duties of squads that fell this step.
pub fn prune(ai: &mut Ai, squads: &[Squad]) {
    for side in &mut ai.sides {
        side.duties.retain(|duty| squads.iter().any(|squad| squad.id == duty.squad));
    }
}

/// One side's thought.
pub fn think(world: &mut World, team: Team, events: &mut Vec<Event>) {
    recruit(world, team, events);
    let enemy = target(world, team);
    let i = team.index();

    // Duties of squads gone are gone, and so are those done.
    let mut duties = std::mem::take(&mut world.ai.sides[i].duties);
    duties.retain(|duty| world.squad(duty.squad).is_some());
    let threats = threats(world, team);
    duties.retain(|duty| match duty.job {
        Job::Claim { claim } => {
            world.terrain.claims.iter().any(|c| c.id == claim && c.owner != Some(team))
                && world.squad(duty.squad).is_some_and(|squad| !mending(world, squad))
        }
        Job::Defend { enemy } => threats.contains(&enemy),
        Job::Attack => true,
    });

    // The attack is over when the attackers are too few.
    let attackers: f32 = duties
        .iter()
        .filter(|duty| duty.job == Job::Attack)
        .filter_map(|duty| world.squad(duty.squad))
        .map(|squad| worth(world, squad))
        .sum();
    let enemy_army = enemy.map_or(0.0, |enemy| army(world, enemy));
    if attackers > 0.0 && attackers < enemy_army * world.tuning.ai.retreat {
        duties.retain(|duty| duty.job != Job::Attack);
    }

    // Defend: each threat, nearest the fort first, is met until outweighed.
    let fort = world.terrain.fort(team).pos;
    let mut threats: Vec<u32> = threats;
    threats.sort_by(|a, b| {
        let d = |id: &u32| world.squad(*id).map_or(f32::INFINITY, |squad| squad.pos.distance(fort));
        d(a).total_cmp(&d(b)).then(a.cmp(b))
    });
    for threat in threats {
        let Some(foe) = world.squad(threat) else { continue };
        let (foe_pos, foe_worth) = (foe.pos, worth(world, foe));
        let mut held: f32 = duties
            .iter()
            .filter(|duty| duty.job == Job::Defend { enemy: threat })
            .filter_map(|duty| world.squad(duty.squad))
            .map(|squad| worth(world, squad))
            .sum();
        while held < foe_worth {
            // The nearest squad that is not attacking or defending.
            let pick = world
                .squads_of(team)
                .filter(|squad| {
                    duties.iter().all(|duty| duty.squad != squad.id || matches!(duty.job, Job::Claim { .. }))
                })
                .map(|squad| (squad.pos.distance(foe_pos), squad.id))
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let Some((_, id)) = pick else { break };
            duties.retain(|duty| duty.squad != id);
            duties.push(Duty { squad: id, job: Job::Defend { enemy: threat } });
            held += world.squad(id).map_or(0.0, |squad| worth(world, squad));
        }
    }

    // Attack, with every squad not defending, when they are enough.
    let attacking = duties.iter().any(|duty| duty.job == Job::Attack);
    let free: Vec<u32> = world
        .squads_of(team)
        .filter(|squad| {
            duties.iter().all(|duty| duty.squad != squad.id || matches!(duty.job, Job::Claim { .. } | Job::Attack))
        })
        .map(|squad| squad.id)
        .collect();
    let free_worth: f32 = free.iter().filter_map(|id| world.squad(*id)).map(|squad| worth(world, squad)).sum();
    let at = &world.tuning.ai;
    let strong = free_worth >= enemy_army * at.attack_ratio && free_worth >= at.attack_at;
    if enemy.is_some() && (attacking || strong) {
        for id in &free {
            duties.retain(|duty| duty.squad != *id);
            duties.push(Duty { squad: *id, job: Job::Attack });
        }
    }

    // The rest go to the claims the side does not hold, the nearest with the
    // fewest of its squads sent there first.
    let idle: Vec<u32> = world
        .squads_of(team)
        .filter(|squad| duties.iter().all(|duty| duty.squad != squad.id) && !mending(world, squad))
        .map(|squad| squad.id)
        .collect();
    for id in idle {
        let Some(pos) = world.squad(id).map(|squad| squad.pos) else { continue };
        let pick = world
            .terrain
            .claims
            .iter()
            .filter(|claim| claim.owner != Some(team))
            .map(|claim| {
                let sent = duties.iter().filter(|duty| duty.job == Job::Claim { claim: claim.id }).count();
                (sent, claim.pos.distance(pos), claim.id)
            })
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        if let Some((_, _, claim)) = pick {
            duties.push(Duty { squad: id, job: Job::Claim { claim } });
        }
    }

    // The orders for the duties, given only when they change, so a squad
    // keeps its path.
    let radius = world.tuning.economy.claim_radius;
    let engage = world.tuning.ai.engage;
    for duty in &duties {
        let Some(squad) = world.squad(duty.squad) else { continue };
        let order = match duty.job {
            Job::Claim { claim } => {
                let Some(claim) = world.terrain.claims.iter().find(|c| c.id == claim) else { continue };
                if economy::inside(claim, squad.pos, radius) && squad.orders.is_empty() {
                    continue;
                }
                Order::Move { to: claim.pos }
            }
            Job::Defend { enemy } => Order::Attack { squad: enemy },
            Job::Attack => {
                let Some(enemy) = enemy else { continue };
                let near = foes(world, team)
                    .map(|other| (other.distance_to(squad.pos), other.id))
                    .filter(|(d, _)| *d <= engage)
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let building = world
                    .terrain
                    .buildings
                    .iter()
                    .filter(|b| world.terrain.foes(b.team, team) && b.up())
                    .map(|b| (b.distance_to(squad.pos), b.id))
                    .filter(|(d, _)| *d <= engage)
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                match (near, building) {
                    (Some((_, id)), _) => Order::Attack { squad: id },
                    (None, Some((_, id))) => Order::Raze { building: id },
                    (None, None) => Order::Siege { fort: enemy },
                }
            }
        };
        let same = match (squad.orders.first(), &order) {
            // A move to the same claim, wherever on it.
            (Some(Order::Move { to }), Order::Move { to: want }) => to.distance(*want) < 1.0,
            (first, _) => first == Some(&order),
        };
        if !same && let Some(squad) = world.squads.iter_mut().find(|squad| squad.id == duty.squad) {
            squad.order(order, false);
        }
    }

    // Stances by job.
    let stances: Vec<(u32, Stance)> = world
        .squads_of(team)
        .map(|squad| {
            let job = duties.iter().find(|duty| duty.squad == squad.id).map(|duty| duty.job);
            let cost = world.tuning.squads.of(squad.kind).cost as f32;
            let stance = match job {
                Some(Job::Defend { .. } | Job::Attack) => Stance::Fight,
                _ if worth(world, squad) < cost * world.tuning.ai.flee_below => Stance::Retreat,
                _ => Stance::Hold,
            };
            (squad.id, stance)
        })
        .collect();
    for (id, stance) in stances {
        if let Some(squad) = world.squads.iter_mut().find(|squad| squad.id == id) {
            squad.stance = stance;
        }
    }
    world.ai.sides[i].duties = duties;
}

/// Whether a squad of men stands short of them by its standing fort, where
/// they come back: a wagon is never mended.
pub fn mending(world: &World, squad: &Squad) -> bool {
    let fort = world.terrain.fort(squad.team);
    !squad.kind.wagon()
        && (squad.men.len() as u32) < world.tuning.squads.of(squad.kind).men
        && fort.hp > 0.0
        && fort.distance_to(squad.pos) <= world.tuning.forts.reach
}

/// The next step of the plan, when the side has the money for it: a kind
/// recruited, or a building begun. A kind locked has the side build what it
/// lacks first, and wait for it; a building up or going up is skipped.
fn recruit(world: &mut World, team: Team, events: &mut Vec<Event>) {
    let plan = &world.tuning.ai.plan;
    if plan.is_empty() {
        return;
    }
    let side = &world.ai.sides[team.index()];
    let free = |world: &World, kind: buildings::Kind| {
        buildings::of(&world.terrain, team, kind).is_some_and(|b| matches!(b.stage, Stage::Lot | Stage::Ruin))
    };
    // Out of the hotel nearest the enemy's fort, but with an enemy by its own.
    let fort = world.terrain.fort(team);
    let pressed = foes(world, team).any(|foe| fort.distance_to(foe.pos) <= world.tuning.ai.guard_fort);
    let enemy_fort = target(world, team).map_or(fort.pos, |enemy| world.terrain.fort(enemy).pos);
    let hotel = world
        .terrain
        .claims
        .iter()
        .filter(|claim| !pressed && buildings::hotel(&world.terrain, team, claim.id).is_some())
        .min_by(|a, b| a.pos.distance(enemy_fort).total_cmp(&b.pos.distance(enemy_fort)).then(a.id.cmp(&b.id)))
        .map(|claim| claim.id);
    let done = match plan[side.next % plan.len()] {
        Step::Build(kind) if kind.on_claim() => match upgrade_spot(world, team, kind) {
            Some(claim) => buildings::upgrade(world, team, claim, kind, events),
            None => true,
        },
        Step::Build(kind) => !free(world, kind) || buildings::build(world, team, kind, events),
        // Skipped while its shop does not stand, or once bought.
        Step::Improve(improvement) => {
            !buildings::standing(&world.terrain, team, improvement.shop())
                || improvements::left(&world.terrain, team, improvement).is_some()
                || improvements::buy(world, team, improvement, events)
        }
        Step::Recruit(kind) => {
            let missing = buildings::missing(&world.terrain, team, kind);
            if let Some(need) = missing.into_iter().find(|need| free(world, *need)) {
                buildings::build(world, team, need, events);
                false
            } else {
                buildings::unlocked(&world.terrain, team, kind)
                    && economy::recruit_at(world, team, kind, hotel, events)
            }
        }
    };
    if done {
        let len = world.tuning.ai.plan.len();
        let side = &mut world.ai.sides[team.index()];
        side.next = (side.next + 1) % len;
    }
}

/// The claim a side puts an upgrade of `kind` on: of those it has held long
/// enough, their lots free, for a mill the one that pays most, nearest its
/// fort; for a stockade or a hotel the one nearest the enemy's fort.
pub fn upgrade_spot(world: &World, team: Team, kind: buildings::Kind) -> Option<u32> {
    let bt = &world.tuning.buildings;
    let own = world.terrain.fort(team).pos;
    let enemy = target(world, team).map_or(own, |enemy| world.terrain.fort(enemy).pos);
    let free = |id: u32| {
        buildings::lot_of(&world.terrain, id, team).is_some_and(|b| matches!(b.stage, Stage::Lot | Stage::Ruin))
            && buildings::hold_left(&world.terrain, team, id, bt) == Some(0)
    };
    let ready = world.terrain.claims.iter().filter(|claim| free(claim.id));
    let pick = if kind == buildings::Kind::Mill {
        ready.min_by(|a, b| {
            let pay = |c: &&crate::terrain::Claim| world.tuning.economy.pay(c.kind);
            pay(b).cmp(&pay(a)).then(a.pos.distance(own).total_cmp(&b.pos.distance(own))).then(a.id.cmp(&b.id))
        })
    } else {
        ready.min_by(|a, b| a.pos.distance(enemy).total_cmp(&b.pos.distance(enemy)).then(a.id.cmp(&b.id)))
    };
    pick.map(|claim| claim.id)
}

/// The enemy squads near the side's fort or on or by a claim it holds.
fn threats(world: &World, team: Team) -> Vec<u32> {
    let at = &world.tuning.ai;
    let fort = world.terrain.fort(team);
    let held: Vec<Vec2> =
        world.terrain.claims.iter().filter(|claim| claim.owner == Some(team)).map(|claim| claim.pos).collect();
    foes(world, team)
        .filter(|foe| {
            fort.distance_to(foe.pos) <= at.guard_fort || held.iter().any(|p| p.distance(foe.pos) <= at.guard_claim)
        })
        .map(|foe| foe.id)
        .collect()
}
