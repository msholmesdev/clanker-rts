//! Combat: which squad each squad fires at, each man's shots, the damage after
//! cover, men who fall and squads that are lost. Tracers and the fallen are
//! kept for a moment, for show.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::squads::{Kind, Order, Squad, Target, Team};
use crate::terrain::{Fort, Terrain};
use crate::{Event, Tuning};

/// Steps a fallen man stays on the ground.
const FALLEN_FOR: u32 = 600;
/// Steps a tracer shows.
const TRACER_FOR: u32 = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tracer {
    pub from: Vec2,
    pub to: Vec2,
    /// The tick it is gone at.
    pub until: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fallen {
    pub pos: Vec2,
    pub team: Team,
    pub kind: Kind,
    pub facing_left: bool,
    pub until: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Combat {
    pub tracers: Vec<Tracer>,
    pub fallen: Vec<Fallen>,
}

/// One shot, worked out before any damage is dealt, so the order of the list
/// does not decide who fires first.
enum Shot {
    Man { squad: u32, man: usize, damage: f32 },
    Fort { team: Team, damage: f32 },
}

/// What `squad` fires at: its order's squad or fort when that is in range, or
/// else the nearest enemy squad in range, or else the enemy's fort in range.
/// None while it walks.
pub fn choose_target(squad: &Squad, squads: &[Squad], forts: &[Fort], range: f32) -> Option<Target> {
    if squad.moving || squad.men.is_empty() {
        return None;
    }
    let standing = |team: Team| forts.iter().find(|fort| fort.team == team && fort.hp > 0.0);
    match squad.orders.first() {
        Some(Order::Attack { squad: id }) => {
            if let Some(target) = squads.iter().find(|other| other.id == *id)
                && target.distance_to(squad.pos) <= range
            {
                return Some(Target::Squad { id: *id });
            }
        }
        Some(Order::Siege { fort: team }) => {
            if let Some(fort) = standing(*team)
                && fort.distance_to(squad.pos) <= range
            {
                return Some(Target::Fort { team: *team });
            }
        }
        _ => {}
    }
    let nearest = squads
        .iter()
        .filter(|other| other.team != squad.team)
        .map(|other| (other.distance_to(squad.pos), other.id))
        .filter(|(d, _)| *d <= range)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id)| Target::Squad { id });
    nearest.or_else(|| {
        let enemy = squad.team.other();
        standing(enemy).filter(|fort| fort.distance_to(squad.pos) <= range).map(|_| Target::Fort { team: enemy })
    })
}

pub fn step(
    squads: &mut Vec<Squad>,
    terrain: &mut Terrain,
    tuning: &Tuning,
    rng: &mut Rng,
    tick: u32,
    combat: &mut Combat,
    events: &mut Vec<Event>,
) {
    combat.tracers.retain(|tracer| tracer.until > tick);
    combat.fallen.retain(|fallen| fallen.until > tick);
    for squad in squads.iter_mut() {
        for man in &mut squad.men {
            man.reload = man.reload.saturating_sub(1);
            man.aim = man.aim.saturating_sub(1);
        }
    }
    let targets: Vec<Option<Target>> = squads
        .iter()
        .map(|squad| choose_target(squad, squads, &terrain.forts, tuning.squads.of(squad.kind).range))
        .collect();
    let mut shots = Vec::new();
    for (si, target) in targets.iter().enumerate() {
        squads[si].target = *target;
        let Some(target) = *target else { continue };
        let kt = tuning.squads.of(squads[si].kind).clone();
        for mi in 0..squads[si].men.len() {
            if squads[si].men[mi].reload > 0 {
                continue;
            }
            let from = squads[si].men[mi].pos;
            // The spot aimed at, and the shot if it hits, before the roll.
            let (to, on_hit) = match target {
                Target::Squad { id } => {
                    let Some(ti) = squads.iter().position(|squad| squad.id == id) else { break };
                    let j = rng.index(squads[ti].men.len());
                    let to = squads[ti].men[j].pos;
                    let cut = terrain.cover(to, from, &tuning.cover);
                    (to, Shot::Man { squad: id, man: j, damage: kt.damage * (1.0 - cut) })
                }
                Target::Fort { team } => {
                    let Some(fort) = terrain.forts.iter().find(|fort| fort.team == team) else { break };
                    // A spot of the wall that faces him.
                    let wall = fort.nearest(from);
                    let to = wall + vec2(rng.range_f32(-6.0, 6.0), rng.range_f32(-6.0, 6.0));
                    let to = fort.nearest(to);
                    (to, Shot::Fort { team, damage: kt.damage * tuning.forts.small_arms })
                }
            };
            let distance = from.distance(to);
            if distance > kt.range {
                squads[si].men[mi].reload = 6;
                continue;
            }
            let chance = kt.hit_near + (kt.hit_far - kt.hit_near) * (distance / kt.range);
            let hit = rng.f32() < chance;
            let aim_at = if hit {
                to
            } else {
                to + vec2(rng.range_f32(-6.0, 6.0), rng.range_f32(-4.0, 4.0))
            };
            if hit {
                shots.push(on_hit);
            }
            let man = &mut squads[si].men[mi];
            man.reload = kt.reload + rng.range_i32(0, (kt.reload / 4 + 1) as i32) as u32;
            man.aim = 12;
            man.facing_left = to.x < from.x;
            combat.tracers.push(Tracer {
                from: from + vec2(0.0, -6.0),
                to: aim_at + vec2(0.0, -5.0),
                until: tick + TRACER_FOR,
            });
            events.push(Event::Shot { squad: squads[si].id, kind: squads[si].kind });
        }
    }
    for shot in shots {
        match shot {
            Shot::Man { squad, man, damage } => {
                if let Some(squad) = squads.iter_mut().find(|other| other.id == squad) {
                    squad.men[man].hp -= damage;
                }
            }
            Shot::Fort { team, damage } => {
                if let Some(fort) = terrain.forts.iter_mut().find(|fort| fort.team == team)
                    && fort.hp > 0.0
                {
                    fort.hp = (fort.hp - damage).max(0.0);
                    if fort.hp <= 0.0 {
                        events.push(Event::FortDestroyed { team });
                    }
                }
            }
        }
    }
    for squad in squads.iter_mut() {
        let before = squad.men.len();
        for man in squad.men.iter().filter(|man| man.hp <= 0.0) {
            combat.fallen.push(Fallen {
                pos: man.pos,
                team: squad.team,
                kind: squad.kind,
                facing_left: man.facing_left,
                until: tick + FALLEN_FOR,
            });
        }
        squad.men.retain(|man| man.hp > 0.0);
        for _ in squad.men.len()..before {
            events.push(Event::ManDown { squad: squad.id });
        }
        if squad.men.is_empty() {
            events.push(Event::SquadLost { squad: squad.id, team: squad.team });
        }
    }
    squads.retain(|squad| !squad.men.is_empty());
}

/// The fallen, under the living.
pub fn draw_fallen(d: &mut DrawList, combat: &Combat) {
    for fallen in &combat.fallen {
        d.sprite(fallen.kind.sprite(fallen.team), fallen.pos).frame(5).flip_x(fallen.facing_left).tag("fallen", 0);
    }
}

/// The tracers, over the living.
pub fn draw_tracers(d: &mut DrawList, combat: &Combat) {
    for tracer in &combat.tracers {
        d.line(tracer.from, tracer.to, Color::rgba(255, 236, 170, 200)).tag("tracer", 0);
    }
}
