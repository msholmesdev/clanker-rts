//! The computer opponent: red, and blue too for self-play (`ai.blue`), each at
//! a level (`Level`: easy, normal, hard), red's chosen on the title. A level is
//! a table of `[ai]`, `LevelTuning`: its plan and how it attacks. Every
//! `think_every` steps a side thinks:
//!
//! 1. It takes the next step of its plan, a kind to recruit or a building to
//!    build, when it has the money, and saves for it when it has not, no
//!    sooner than `pace` steps after the last it paid for. A kind it lacks a
//!    building for has it build that first; a building up already is skipped.
//!    An upgrade goes on a claim it has held long enough with its lot free, a
//!    mill where it pays most, a stockade or a hotel nearest the enemy's fort;
//!    with none, the step is skipped. A shop's upgrade is bought once its shop
//!    stands, skipped before. Recruits come out of its hotel nearest the
//!    enemy's fort, but with an enemy by its own. A level with `cap` recruits
//!    no more while its army is worth that, and one with `counter` recruits,
//!    of the kinds it has the buildings for, the one that does best against
//!    the enemy's army (`counter`, `EDGE`).
//! 2. It defends: an enemy squad near its fort, or on or by a claim it holds,
//!    is met by its nearest squads not attacking until they outweigh it
//!    `outweigh` times. A level that clears (`clear`) meets an enemy squad by
//!    any claim of its half of the map so, and sends no squad alone to a
//!    claim an enemy stands by.
//! 3. It attacks with a group: when its squads not defending outweigh the
//!    enemy's army `attack_ratio` times, and are worth `attack_at`, they all go
//!    for the enemy fort, turning on enemy squads they meet on the way, and
//!    burning the enemy's buildings they come within `engage` of. A level with
//!    `muster` has them gather first (`Job::Muster`) by the claim it holds
//!    nearest the enemy's fort, and set out together. With an attack on, the
//!    squads raised since follow each as it comes, or, with `wave`, together
//!    once they are worth that. When the attackers fall below `retreat` of the
//!    enemy, the attack is over.
//! 4. Every other squad goes to the nearest claim the side does not hold,
//!    but a squad short of men by its fort, which stays until it is whole.
//! 5. Stances by job: defenders, attackers and those gathering fight, the rest
//!    hold, and a squad worth less than `flee_below` of its cost retreats when
//!    shot at.
//!
//! The field works (`works`): every level burns a foe's tower within
//! `guard_fort` of its fort or within the tower's range of a claim it holds or
//! sends a squad to, as it meets a threat (`Job::Burn`), dynamiters first. A
//! level with `works` has a squad standing on a claim it holds, with no foe by,
//! build a barricade on the claim's side toward the foe it goes for, while it
//! has `works_above`; its plan's `tower` step builds a tower behind the claim it
//! holds nearest that foe's fort, by its nearest free squad on foot, and its
//! `supply` step recruits a supply wagon once it has a tower, which it sends
//! to its tower of fewest shots. Its builders' job is `Job::Build`. Supply
//! wagons have no other job: they are worth nothing. It plants no charges.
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
use crate::control;
use crate::economy;
use crate::improvements::{self, Improvement};
use crate::kinds::TEAMS;
use crate::squads::{Kind, Order, Squad, Team};
use crate::stances::{self, Stance};
use crate::works::{self, Work};
use crate::{Event, World};

/// How well the computer plays: red's is chosen on the title.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Easy, Level::Normal, Level::Hard];

    /// What the title calls the rider of this level.
    pub fn name(self) -> &'static str {
        match self {
            Level::Easy => "Greenhorn",
            Level::Normal => "Gunhand",
            Level::Hard => "Desperado",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiTuning {
    /// Whether the computer plays red in a match, and blue too, for self-play.
    pub red: bool,
    pub blue: bool,
    /// Red's level when a match is made, which the title's choice changes, and
    /// blue's, for self-play.
    pub level: Level,
    pub blue_level: Level,
    /// Steps between a side's thoughts.
    pub think_every: u32,
    /// Pixels from its fort that an enemy squad is a threat, and from a claim
    /// it holds.
    pub guard_fort: f32,
    pub guard_claim: f32,
    /// Pixels within which an attacker turns on an enemy squad, or else
    /// burns an enemy building.
    pub engage: f32,
    /// A squad worth less than this share of its cost, not attacking or
    /// defending, retreats when shot at.
    pub flee_below: f32,
    /// Steps at most a muster waits for its squads before it sets out.
    pub muster_steps: u32,
    /// A level each.
    pub easy: LevelTuning,
    pub normal: LevelTuning,
    pub hard: LevelTuning,
}

impl AiTuning {
    pub fn of(&self, level: Level) -> &LevelTuning {
        match level {
            Level::Easy => &self.easy,
            Level::Normal => &self.normal,
            Level::Hard => &self.hard,
        }
    }
}

/// What a level of the computer does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelTuning {
    /// The kinds a side recruits and the buildings it builds, in order, then
    /// again from the first.
    pub plan: Vec<Step>,
    /// Steps at least from a step of the plan it paid for to the next.
    pub pace: u32,
    /// It recruits no more while its army is worth this; 0 for no such end.
    pub cap: f32,
    /// Whether it recruits by what the enemy fields (`counter`).
    pub counter: bool,
    /// A threat is met by squads worth this many times it.
    pub outweigh: f32,
    /// Whether it clears the claims of its half of the map: an enemy squad by
    /// one it does not hold is a threat too, and no squad is sent alone to
    /// take a claim an enemy squad stands by.
    pub clear: bool,
    /// An attack starts when the squads free for it are worth this many times
    /// the enemy's army, and at least `attack_at`; it ends when the attackers
    /// are worth less than `retreat` times it.
    pub attack_ratio: f32,
    pub attack_at: f32,
    pub retreat: f32,
    /// Pixels within which the squads of an attack gather before they set
    /// out; 0 and they set out as they are.
    pub muster: f32,
    /// With an attack on, the squads raised since follow it together once
    /// they are worth this; 0 and each follows as it comes.
    pub wave: f32,
    /// Whether it builds field works: barricades on the claims it holds, while
    /// it has more than `works_above`, and the towers and supply wagons of its
    /// plan.
    pub works: bool,
    pub works_above: u32,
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
    /// Gather at the side's muster, then attack with the others there.
    Muster,
    /// Go for the enemy fort with the group.
    Attack,
    /// Burn that foe's tower, a threat to the fort or a claim.
    Burn { building: u32 },
    /// Build that site of the side's.
    Build { site: u32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Duty {
    pub squad: u32,
    pub job: Job,
}

/// Where the squads of an attack gather, and the clock it was called on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Muster {
    pub at: Vec2,
    pub since: u32,
}

/// One side's mind.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Side {
    /// Whether the computer plays this side.
    pub on: bool,
    /// How well.
    pub level: Level,
    /// The index in the plan of the next kind to recruit.
    pub next: usize,
    /// The clock before which it takes no step of its plan (`pace`).
    pub ready: u32,
    /// Each squad's job; a squad with none is free.
    pub duties: Vec<Duty>,
    /// Where its squads of `Job::Muster` gather.
    pub muster: Option<Muster>,
}

impl Side {
    /// The side's computer off, with nothing in hand.
    pub fn stand_down(&mut self) {
        self.on = false;
        self.duties.clear();
        self.muster = None;
    }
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

/// What a squad is worth: its cost, by the share of its hit points left. A
/// supply wagon, which does not fight, is worth nothing.
pub fn worth(world: &World, squad: &Squad) -> f32 {
    if !squad.kind.armed() {
        return 0.0;
    }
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
    plan_step(world, team, events);
    let enemy = target(world, team);
    let i = team.index();
    let lt = world.tuning.ai.of(world.ai.sides[i].level);
    let (attack_ratio, attack_at, retreat) = (lt.attack_ratio, lt.attack_at, lt.retreat);
    let (muster_within, wave) = (lt.muster, lt.wave);
    let (outweigh, clear) = (lt.outweigh, lt.clear);

    // Duties of squads gone are gone, and so are those done.
    let mut duties = std::mem::take(&mut world.ai.sides[i].duties);
    duties.retain(|duty| world.squad(duty.squad).is_some());
    let threats = threats(world, team, clear);
    let towers = towers_to_burn(world, team, &duties);
    duties.retain(|duty| match duty.job {
        Job::Claim { claim } => {
            world.terrain.claims.iter().any(|c| c.id == claim && c.owner != Some(team))
                && world.squad(duty.squad).is_some_and(|squad| !mending(world, squad))
        }
        Job::Defend { enemy } => threats.contains(&enemy),
        Job::Burn { building } => towers.contains(&building),
        Job::Build { site } => world.works.sites.iter().any(|s| s.id == site),
        Job::Muster | Job::Attack => true,
    });
    let worth_of = |world: &World, ids: &[u32]| -> f32 {
        ids.iter().filter_map(|id| world.squad(*id)).map(|squad| worth(world, squad)).sum()
    };
    let with = |duties: &[Duty], job: Job| -> Vec<u32> {
        duties.iter().filter(|duty| duty.job == job).map(|duty| duty.squad).collect()
    };

    // The attack is over when the attackers are too few.
    let attackers = worth_of(world, &with(&duties, Job::Attack));
    let enemy_army = enemy.map_or(0.0, |enemy| army(world, enemy));
    if attackers > 0.0 && attackers < enemy_army * retreat {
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
        let mut held = worth_of(world, &with(&duties, Job::Defend { enemy: threat }));
        while held < foe_worth * outweigh {
            // The nearest squad that is not attacking or defending.
            let pick = world
                .squads_of(team)
                .filter(|squad| squad.kind.armed() && spare(&duties, squad.id))
                .map(|squad| (squad.pos.distance(foe_pos), squad.id))
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let Some((_, id)) = pick else { break };
            duties.retain(|duty| duty.squad != id);
            duties.push(Duty { squad: id, job: Job::Defend { enemy: threat } });
            held += world.squad(id).map_or(0.0, |squad| worth(world, squad));
        }
    }

    // Burn each foe's tower that threatens, as a threat is met, its dynamiters
    // first, until its squads are worth the tower's cost.
    let tower_worth = world.tuning.works.tower as f32 * outweigh;
    for tower in towers {
        let Some(at) = world.terrain.buildings.iter().find(|b| b.id == tower).map(|b| b.pos) else { continue };
        let mut held = worth_of(world, &with(&duties, Job::Burn { building: tower }));
        while held < tower_worth {
            let pick = world
                .squads_of(team)
                .filter(|squad| squad.kind.armed() && spare(&duties, squad.id))
                .map(|squad| (!squad.kind.throws(), squad.pos.distance(at), squad.id))
                .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
            let Some((_, _, id)) = pick else { break };
            duties.retain(|duty| duty.squad != id);
            duties.push(Duty { squad: id, job: Job::Burn { building: tower } });
            held += world.squad(id).map_or(0.0, |squad| worth(world, squad));
        }
    }

    // Attack, with every squad not defending, when they are enough: at once,
    // or gathered at a muster first. With an attack on, those raised since
    // follow.
    let attacking = duties.iter().any(|duty| duty.job == Job::Attack);
    let loose: Vec<u32> = world
        .squads_of(team)
        .filter(|squad| squad.kind.armed())
        .filter(|squad| duties.iter().all(|duty| duty.squad != squad.id || matches!(duty.job, Job::Claim { .. })))
        .map(|squad| squad.id)
        .collect();
    let set = |duties: &mut Vec<Duty>, ids: &[u32], job: Job| {
        duties.retain(|duty| !ids.contains(&duty.squad));
        duties.extend(ids.iter().map(|id| Duty { squad: *id, job }));
    };
    let mut band = with(&duties, Job::Muster);
    let mut muster = world.ai.sides[i].muster.filter(|_| !band.is_empty());
    if let Some(called) = muster {
        band.extend(&loose);
        set(&mut duties, &loose, Job::Muster);
        let gathered = band
            .iter()
            .filter_map(|id| world.squad(*id))
            .all(|squad| squad.pos.distance(called.at) <= muster_within);
        let late = world.clock >= called.since.saturating_add(world.tuning.ai.muster_steps);
        if !attacking && worth_of(world, &band) < enemy_army * retreat {
            // The enemy has grown past it: not this time.
            duties.retain(|duty| duty.job != Job::Muster);
            muster = None;
        } else if gathered || late {
            set(&mut duties, &band, Job::Attack);
            muster = None;
        }
    } else {
        // Left of a muster that is no more.
        duties.retain(|duty| duty.job != Job::Muster);
        let pool = worth_of(world, &loose);
        // No foe fort left standing, nothing to attack.
        let enough = enemy.is_some() && if attacking {
            !loose.is_empty() && pool >= wave
        } else {
            pool >= enemy_army * attack_ratio && pool >= attack_at
        };
        if enough && muster_within > 0.0 && loose.len() > 1 {
            set(&mut duties, &loose, Job::Muster);
            muster = Some(Muster { at: muster_point(world, team), since: world.clock });
        } else if enough {
            set(&mut duties, &loose, Job::Attack);
        }
    }

    // A squad standing on a claim it holds, with no foe by, builds it a
    // barricade toward the foe.
    if world.tuning.ai.of(world.ai.sides[i].level).works {
        barricade(world, team, &mut duties, events);
    }

    // The rest go to the claims the side does not hold, the nearest with the
    // fewest of its squads sent there first.
    let idle: Vec<u32> = world
        .squads_of(team)
        .filter(|squad| squad.kind.armed())
        .filter(|squad| duties.iter().all(|duty| duty.squad != squad.id) && !mending(world, squad))
        .map(|squad| squad.id)
        .collect();
    let guard_claim = world.tuning.ai.guard_claim;
    for id in idle {
        let Some(pos) = world.squad(id).map(|squad| squad.pos) else { continue };
        let pick = world
            .terrain
            .claims
            .iter()
            .filter(|claim| claim.owner != Some(team))
            .filter(|claim| !clear || !foes(world, team).any(|foe| foe.pos.distance(claim.pos) <= guard_claim))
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
            Job::Muster => {
                let Some(called) = muster else { continue };
                let there = |p: Vec2| p.distance(called.at) <= muster_within;
                match squad.orders.first() {
                    Some(Order::Move { to }) if there(*to) => continue,
                    None if there(squad.pos) => continue,
                    _ => {}
                }
                let spots = control::free_spread(called.at, 1, team, &world.terrain, &world.squads, &[squad.id]);
                Order::Move { to: spots[0] }
            }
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
            Job::Burn { building } => Order::Raze { building },
            Job::Build { site } => Order::Build { site },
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

    // Its supply wagons haul to its tower of fewest shots.
    haul(world, team);

    // Stances by job.
    let stances: Vec<(u32, Stance)> = world
        .squads_of(team)
        .map(|squad| {
            let job = duties.iter().find(|duty| duty.squad == squad.id).map(|duty| duty.job);
            let cost = world.tuning.squads.of(squad.kind).cost as f32;
            let stance = match job {
                _ if !squad.kind.armed() => Stance::Hold,
                Some(Job::Defend { .. } | Job::Muster | Job::Attack | Job::Burn { .. }) => Stance::Fight,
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
    world.ai.sides[i].muster = muster;
}

/// Whether squad `id` may be taken for a threat or a tower: it is not
/// attacking, defending, burning or building. Builders stay at their work,
/// or the site is left half done and paid back, and others meet the threat.
fn spare(duties: &[Duty], id: u32) -> bool {
    duties.iter().all(|duty| duty.squad != id || matches!(duty.job, Job::Claim { .. } | Job::Muster))
}

/// The foes' towers up that threaten `team`: within `guard_fort` of its fort,
/// or within a tower's range of a claim it holds or has a squad sent to.
fn towers_to_burn(world: &World, team: Team, duties: &[Duty]) -> Vec<u32> {
    let fort = world.terrain.fort(team);
    let range = world.tuning.works.tower_range;
    let claims: Vec<Vec2> = world
        .terrain
        .claims
        .iter()
        .filter(|claim| claim.owner == Some(team) || duties.iter().any(|d| d.job == Job::Claim { claim: claim.id }))
        .map(|claim| claim.pos)
        .collect();
    world
        .terrain
        .buildings
        .iter()
        .filter(|b| b.kind.field() && b.up() && world.terrain.foes(b.team, team))
        .filter(|b| {
            fort.distance_to(b.pos) <= world.tuning.ai.guard_fort || claims.iter().any(|c| c.distance(b.pos) <= range)
        })
        .map(|b| b.id)
        .collect()
}

/// Pixels from a claim's middle, toward the foe, the computer lays a
/// barricade: inside the ring's edge, so its builders stand on the claim.
const BARRICADE_OUT: [f32; 3] = [16.0, 22.0, 10.0];

/// A squad of `team` with no job, on foot and whole, standing in the ring of a
/// claim the side holds with no barricade of its by it and no foe within
/// `guard_claim`, builds one across the way to the foe the side goes for,
/// while the side has more than `works_above`. One a thought.
fn barricade(world: &mut World, team: Team, duties: &mut Vec<Duty>, events: &mut Vec<Event>) {
    let lt = world.tuning.ai.of(world.ai.side(team).level);
    if world.economy.money(team) <= lt.works_above.max(world.tuning.works.barricade) {
        return;
    }
    let radius = world.tuning.economy.claim_radius;
    let guard = world.tuning.ai.guard_claim;
    let own = world.terrain.fort(team).pos;
    let toward = target(world, team).map_or(own, |enemy| world.terrain.fort(enemy).pos);
    let walled = |world: &World, p: Vec2| {
        world.terrain.cover.iter().any(|c| c.kind.barricade() && c.pos.distance(p) <= 2.0 * radius)
            || world.works.sites.iter().any(|s| s.team == team && s.work == Work::Barricade && s.at.distance(p) <= 2.0 * radius)
    };
    let found = world
        .terrain
        .claims
        .iter()
        .filter(|claim| claim.owner == Some(team) && !walled(world, claim.pos))
        .filter(|claim| !foes(world, team).any(|foe| foe.pos.distance(claim.pos) <= guard))
        .find_map(|claim| {
            let squad = world.squads_of(team).find(|squad| {
                squad.kind.armed()
                    && !squad.kind.wagon()
                    && squad.orders.is_empty()
                    && duties.iter().all(|duty| duty.squad != squad.id)
                    && economy::inside(claim, squad.pos, radius)
            })?;
            Some((claim.pos, squad.id))
        });
    let Some((claim, id)) = found else { return };
    let way = (toward - claim).normalized();
    for out in BARRICADE_OUT {
        let at = world.terrain.nearest_open(claim + way * out);
        if works::place(world, team, Work::Barricade, at, &[id], false, events) {
            if let Some(site) = world.works.sites.last().map(|site| site.id) {
                duties.push(Duty { squad: id, job: Job::Build { site } });
            }
            return;
        }
    }
}

/// `team`'s supply wagons with no order to haul are sent to its tower of
/// fewest shots; with none standing they wait.
fn haul(world: &mut World, team: Team) {
    let tower = world
        .terrain
        .buildings
        .iter()
        .filter(|b| b.kind.field() && b.stage == Stage::Standing && b.team == team)
        .min_by_key(|b| (b.ammo, b.id))
        .map(|b| b.id);
    let Some(tower) = tower else { return };
    for squad in world.squads.iter_mut().filter(|squad| squad.team == team && squad.kind == Kind::Supply) {
        if !matches!(squad.orders.first(), Some(Order::Supply { .. })) {
            let home = squad.load == 0;
            squad.order(Order::Supply { building: tower, home }, false);
        }
    }
}

/// Squads the computer sends to build a tower, so it goes up in half the time.
const TOWER_BUILDERS: usize = 2;

/// Where `team` puts a tower: behind the claim it holds nearest the fort of
/// the foe it goes for, with no foe within twice `guard_claim` of it, toward
/// its own fort, where one fits; with its nearest free squads on foot to
/// build it.
fn tower_spot(world: &World, team: Team) -> Option<(Vec2, Vec<u32>)> {
    let own = world.terrain.fort(team).pos;
    let enemy = target(world, team).map_or(own, |enemy| world.terrain.fort(enemy).pos);
    let guard = 2.0 * world.tuning.ai.guard_claim;
    let mut claims: Vec<&crate::terrain::Claim> = world
        .terrain
        .claims
        .iter()
        .filter(|claim| claim.owner == Some(team))
        .filter(|claim| !foes(world, team).any(|foe| foe.pos.distance(claim.pos) <= guard))
        .collect();
    claims.sort_by(|a, b| a.pos.distance(enemy).total_cmp(&b.pos.distance(enemy)).then(a.id.cmp(&b.id)));
    let duties = &world.ai.side(team).duties;
    for claim in claims {
        let back = (own - claim.pos).normalized();
        for out in [TOWER_BACK, TOWER_BACK + 12.0, TOWER_BACK - 12.0] {
            let at = world.terrain.nearest_open(claim.pos + back * out);
            if !works::fits(world, team, Work::Tower, at, false) {
                continue;
            }
            let mut free: Vec<(f32, u32)> = world
                .squads_of(team)
                .filter(|squad| squad.kind.armed() && !squad.kind.wagon() && !mending(world, squad))
                .filter(|squad| duties.iter().all(|duty| duty.squad != squad.id || matches!(duty.job, Job::Claim { .. })))
                .map(|squad| (squad.pos.distance(at), squad.id))
                .collect();
            free.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let builders: Vec<u32> = free.into_iter().take(TOWER_BUILDERS).map(|(_, id)| id).collect();
            return (!builders.is_empty()).then_some((at, builders));
        }
    }
    None
}

/// Pixels from a claim's middle, toward the side's own fort, it puts a tower:
/// the claim well within its range.
pub const TOWER_BACK: f32 = 36.0;

/// Where a side's attack gathers: on its own fort's side of the claim it
/// holds nearest the enemy's fort, or with no claim, out of its gate.
pub fn muster_point(world: &World, team: Team) -> Vec2 {
    let own = world.terrain.fort(team);
    let enemy = target(world, team).map_or(own.pos, |enemy| world.terrain.fort(enemy).pos);
    world
        .terrain
        .claims
        .iter()
        .filter(|claim| claim.owner == Some(team))
        .min_by(|a, b| a.pos.distance(enemy).total_cmp(&b.pos.distance(enemy)).then(a.id.cmp(&b.id)))
        .map_or_else(
            || stances::home(own, &world.terrain),
            |claim| world.terrain.nearest_open(claim.pos + (own.pos - claim.pos).normalized() * MUSTER_BACK),
        )
}

/// Pixels from the claim, toward its own fort, a side's muster gathers.
pub const MUSTER_BACK: f32 = 40.0;

/// Whether a squad of men stands short of them by its standing fort, where
/// they come back: a wagon is never mended.
pub fn mending(world: &World, squad: &Squad) -> bool {
    let fort = world.terrain.fort(squad.team);
    !squad.kind.wagon()
        && (squad.men.len() as u32) < world.tuning.squads.of(squad.kind).men
        && fort.hp > 0.0
        && fort.distance_to(squad.pos) <= world.tuning.forts.reach
}

/// How a kind does against another at the same money, a row against a column
/// in the order of `Kind::ALL`: the margins of `tests/balance.rs`'s duel table
/// (2026-12-01), each pairing's two taken together. What a player learns by
/// playing, the computer is told.
pub const EDGE: [[f32; 5]; 5] = [
    [0.0, 0.28, 0.36, -0.49, -0.42],
    [-0.28, 0.0, 0.26, -0.01, -0.43],
    [-0.36, -0.26, 0.0, -0.27, 0.55],
    [0.49, 0.01, 0.27, 0.0, -0.5],
    [0.42, 0.43, -0.55, 0.5, 0.0],
];

/// A kind must do this much better than the plan's against the enemy's army
/// to be recruited in its stead.
pub const COUNTER_BY: f32 = 0.1;

/// The kind a side that counters recruits when its plan says `plan`: of the
/// kinds it has the buildings for, the one that does best against the enemy's
/// squads, each by its worth (`EDGE`), when that is `COUNTER_BY` better than
/// the plan's; or else the plan's.
pub fn counter(world: &World, team: Team, plan: Kind) -> Kind {
    let foes: Vec<(usize, f32)> =
        foes(world, team).filter(|foe| foe.kind.armed()).map(|foe| (foe.kind as usize, worth(world, foe))).collect();
    let total: f32 = foes.iter().map(|(_, worth)| worth).sum();
    if total <= 0.0 {
        return plan;
    }
    let score = |kind: Kind| foes.iter().map(|(foe, worth)| EDGE[kind as usize][*foe] * worth).sum::<f32>() / total;
    let best = Kind::ARMED
        .into_iter()
        .filter(|kind| buildings::unlocked(&world.terrain, team, *kind))
        .map(|kind| (score(kind), kind))
        .max_by(|a, b| a.0.total_cmp(&b.0).then((b.1 as usize).cmp(&(a.1 as usize))));
    match best {
        Some((most, kind)) if most > score(plan) + COUNTER_BY => kind,
        _ => plan,
    }
}

/// What came of a step of the plan.
enum Took {
    /// Not yet: it saves for it, or waits for a building.
    Waits,
    /// Nothing to do for it now: the next.
    Skipped,
    /// It paid for a building the step needs, and waits for it.
    Began,
    Paid,
}

/// The next step of the plan, when the side has the money for it: a kind
/// recruited, or a building begun. A kind locked has the side build what it
/// lacks first, and wait for it; a building up or going up is skipped.
fn plan_step(world: &mut World, team: Team, events: &mut Vec<Event>) {
    let side = &world.ai.sides[team.index()];
    let lt = world.tuning.ai.of(side.level);
    if lt.plan.is_empty() || world.clock < side.ready {
        return;
    }
    let (step, len) = (lt.plan[side.next % lt.plan.len()], lt.plan.len());
    let (pace, cap, counters) = (lt.pace, lt.cap, lt.counter);
    let free = |world: &World, kind: buildings::Kind| {
        buildings::of(&world.terrain, team, kind).is_some_and(|b| matches!(b.stage, Stage::Lot | Stage::Ruin))
    };
    let paid = |paid: bool| if paid { Took::Paid } else { Took::Waits };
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
    let works_on = lt.works;
    let towers = world.terrain.buildings.iter().filter(|b| b.kind.field() && b.stage == Stage::Standing && b.team == team);
    let wagons = world.squads_of(team).filter(|squad| squad.kind == Kind::Supply).count()
        + world.economy.training.iter().filter(|t| t.team == team && t.kind == Kind::Supply).count();
    // A wagon a tower, no more.
    let has_tower = towers.count() > wagons;
    let took = match step {
        // A tower, with the works on: behind the claim nearest the foe.
        Step::Build(kind) if kind.field() => {
            if !works_on || !buildings::standing(&world.terrain, team, buildings::Kind::Gunsmith) {
                Took::Skipped
            } else if world.economy.money(team) < world.tuning.works.tower {
                Took::Waits
            } else {
                match tower_spot(world, team) {
                    Some((at, ids)) if works::place(world, team, Work::Tower, at, &ids, false, events) => {
                        if let Some(site) = world.works.sites.last().map(|site| site.id) {
                            let side = &mut world.ai.sides[team.index()];
                            side.duties.retain(|duty| !ids.contains(&duty.squad));
                            side.duties.extend(ids.iter().map(|&squad| Duty { squad, job: Job::Build { site } }));
                        }
                        Took::Paid
                    }
                    _ => Took::Skipped,
                }
            }
        }
        // A supply wagon, once it has a tower with none for it.
        Step::Recruit(Kind::Supply) if !works_on || !has_tower => Took::Skipped,
        Step::Build(kind) if kind.on_claim() => match upgrade_spot(world, team, kind) {
            Some(claim) => paid(buildings::upgrade(world, team, claim, kind, events)),
            None => Took::Skipped,
        },
        Step::Build(kind) if !free(world, kind) => Took::Skipped,
        Step::Build(kind) => paid(buildings::build(world, team, kind, events)),
        // Skipped while its shop does not stand, or once bought.
        Step::Improve(improvement) => {
            if !buildings::standing(&world.terrain, team, improvement.shop())
                || improvements::left(&world.terrain, team, improvement).is_some()
            {
                Took::Skipped
            } else {
                paid(improvements::buy(world, team, improvement, events))
            }
        }
        Step::Recruit(kind) if kind.armed() && cap > 0.0 && army(world, team) >= cap => Took::Skipped,
        Step::Recruit(kind) => {
            let missing = buildings::missing(&world.terrain, team, kind);
            if let Some(need) = missing.into_iter().find(|need| free(world, *need)) {
                if buildings::build(world, team, need, events) { Took::Began } else { Took::Waits }
            } else if !buildings::unlocked(&world.terrain, team, kind) {
                Took::Waits
            } else {
                let kind = if counters && kind.armed() { counter(world, team, kind) } else { kind };
                paid(economy::recruit_at(world, team, kind, hotel, events))
            }
        }
    };
    let clock = world.clock;
    let side = &mut world.ai.sides[team.index()];
    if matches!(took, Took::Paid | Took::Began) {
        side.ready = clock + pace;
    }
    if matches!(took, Took::Paid | Took::Skipped) {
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

/// The enemy squads near the side's fort or on or by a claim it holds, and,
/// when it clears its half of the map, by a claim there it does not hold:
/// one no nearer the enemy's fort than its own.
fn threats(world: &World, team: Team, clear: bool) -> Vec<u32> {
    let at = &world.tuning.ai;
    let fort = world.terrain.fort(team);
    // A claim no nearer a standing foe's fort than its own.
    let near = |p: Vec2| world.terrain.foe_forts(team).all(|theirs| p.distance(fort.pos) <= p.distance(theirs.pos) + 1.0);
    let held: Vec<Vec2> = world
        .terrain
        .claims
        .iter()
        .filter(|claim| claim.owner == Some(team) || clear && near(claim.pos))
        .map(|claim| claim.pos)
        .collect();
    foes(world, team)
        .filter(|foe| {
            fort.distance_to(foe.pos) <= at.guard_fort || held.iter().any(|p| p.distance(foe.pos) <= at.guard_claim)
        })
        .map(|foe| foe.id)
        .collect()
}
