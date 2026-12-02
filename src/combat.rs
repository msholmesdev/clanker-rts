//! Combat: which squad each squad fires or throws at, each man's shots and a
//! wagon's bursts, the damage after cover and a wagon's planks, the dynamiters'
//! throws, men who fall and squads that are lost. The sticks and their blasts are `tnt`'s, kept in `Combat::tnt`.
//! Tracers and the fallen are kept for a moment, for show.

use std::f32::consts::PI;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings;
use crate::improvements;
use crate::squads::{Kind, Order, Squad, SquadsTuning, Target, Team};
use crate::terrain::Terrain;
use crate::tnt::{self, Tnt};
use crate::wagons;
use crate::{Event, Tuning};

/// Steps a fallen man stays on the ground.
const FALLEN_FOR: u32 = 600;
/// Steps a tracer shows.
const TRACER_FOR: u32 = 4;
/// Steps an under-fire ping shows on the minimap.
pub const PING_FOR: u32 = 150;
/// Steps of a dynamiter's throwing pose; no other man of his squad throws
/// while one is in it, so the sticks go one after another.
pub const THROW_POSE: u32 = 24;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tracer {
    pub from: Vec2,
    pub to: Vec2,
    /// The clock it is gone at.
    pub until: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fallen {
    pub pos: Vec2,
    pub team: Team,
    pub kind: Kind,
    pub facing_left: bool,
    /// A wreck's heading.
    pub heading: f32,
    pub until: u32,
}

/// Where a squad came under fire, or a building of the side burnt, for the
/// minimap.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ping {
    pub pos: Vec2,
    pub team: Team,
    pub start: u32,
    pub until: u32,
    /// A building burnt, not men under fire.
    #[serde(default)]
    pub lost: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Combat {
    pub tracers: Vec<Tracer>,
    pub fallen: Vec<Fallen>,
    pub tnt: Tnt,
    /// By team, the clock before which no new under-fire alert is given.
    #[serde(default)]
    pub next_alert: [u32; crate::kinds::TEAMS],
    #[serde(default)]
    pub pings: Vec<Ping>,
}

/// One shot, worked out before any damage is dealt, so the order of the list
/// does not decide who fires first.
enum Shot {
    Man { squad: u32, man: usize, damage: f32 },
    Fort { team: Team, damage: f32 },
    Building { id: u32, damage: f32 },
}

/// What `squad` fires or throws at: its order's squad, fort, building or spot
/// when that is in range, or else the nearest enemy squad in range, or else the
/// enemy's fort in range, or else the nearest of the enemy's buildings up. None while it walks, but for the gun wagon, which fires on
/// the move. Of its own choosing, it skips a spot
/// with a man of its side within `safe` of it: a dynamiter's blast radius,
/// 0 for a gun.
pub fn choose_target(squad: &Squad, squads: &[Squad], terrain: &Terrain, range: f32, safe: f32) -> Option<Target> {
    let forts = &terrain.forts;
    if squad.moving && !squad.kind.fires_moving() || squad.men.is_empty() {
        return None;
    }
    // Builders put their guns down, and a supply wagon has none.
    if matches!(squad.orders.first(), Some(Order::Build { .. })) || !squad.kind.armed() {
        return None;
    }
    // A man of its side or an ally's by the spot.
    let ours = |p: Vec2| {
        squads.iter().filter(|other| !terrain.foes(other.team, squad.team)).any(|other| other.distance_to(p) < safe)
    };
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
        Some(Order::Raze { building: id }) => {
            if let Some(building) = terrain.buildings.iter().find(|b| b.id == *id && b.up())
                && building.distance_to(squad.pos) <= range
            {
                return Some(Target::Building { id: *id });
            }
        }
        Some(Order::Throw { at, .. }) if squad.pos.distance(*at) <= range => {
            return Some(Target::Spot { pos: *at });
        }
        _ => {}
    }
    let nearest = squads
        .iter()
        .filter(|other| terrain.foes(other.team, squad.team) && !ours(other.pos))
        .map(|other| (other.distance_to(squad.pos), other.id))
        .filter(|(d, _)| *d <= range)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id)| Target::Squad { id });
    nearest
        .or_else(|| {
            terrain
                .foe_forts(squad.team)
                .filter(|fort| fort.distance_to(squad.pos) <= range && !ours(fort.nearest(squad.pos)))
                .map(|fort| (fort.distance_to(squad.pos), fort.team))
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
                .map(|(_, team)| Target::Fort { team })
        })
        .or_else(|| {
            terrain
                .buildings
                .iter()
                .filter(|b| terrain.foes(b.team, squad.team) && b.up() && !ours(b.nearest(squad.pos)))
                .map(|b| (b.distance_to(squad.pos), b.id))
                .filter(|(d, _)| *d <= range)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
                .map(|(_, id)| Target::Building { id })
        })
}

/// The spot a man at `from` throws at for `target`, and a wagon turns to: a
/// squad's middle, a point just inside the fort's or the building's wall that
/// faces him, or the spot ordered.
fn throw_spot(target: Target, from: Vec2, squads: &[Squad], terrain: &Terrain) -> Option<Vec2> {
    match target {
        Target::Squad { id } => squads.iter().find(|squad| squad.id == id).map(|squad| squad.pos),
        Target::Fort { team } => terrain.forts.iter().find(|fort| fort.team == team).map(|fort| {
            let wall = fort.nearest(from);
            wall + (fort.pos - wall).normalized() * 4.0
        }),
        Target::Building { id } => terrain.buildings.iter().find(|b| b.id == id).map(|b| {
            let wall = b.nearest(from);
            wall + (b.pos - wall).normalized() * 4.0
        }),
        Target::Spot { pos } => Some(pos),
    }
}

/// A dynamiter squad's step at its target: the first man ready and in range
/// throws, unless another is still in his throwing pose.
#[allow(clippy::too_many_arguments)]
fn throw(
    squads: &mut [Squad],
    si: usize,
    target: Target,
    terrain: &Terrain,
    tuning: &Tuning,
    arms: &SquadsTuning,
    rng: &mut Rng,
    tick: u32,
    tnt: &mut Tnt,
    events: &mut Vec<Event>,
) {
    let kt = arms.of(squads[si].kind).clone();
    if squads[si].men.iter().any(|man| man.aim > 0) {
        return;
    }
    for mi in 0..squads[si].men.len() {
        if squads[si].men[mi].reload > 0 {
            continue;
        }
        let from = squads[si].men[mi].pos;
        let Some(spot) = throw_spot(target, from, squads, terrain) else { return };
        let distance = from.distance(spot);
        if distance > kt.range {
            squads[si].men[mi].reload = 6;
            continue;
        }
        let chance = kt.hit_near + (kt.hit_far - kt.hit_near) * (distance / kt.range);
        let to = if rng.f32() < chance {
            spot
        } else {
            let angle = rng.range_f32(-PI, PI);
            spot + Vec2::from_angle(angle) * tuning.tnt.scatter * rng.range_f32(0.4, 1.0)
        };
        let squad = &mut squads[si];
        tnt::throw(tnt, squad.team, squad.id, from + vec2(0.0, -8.0), to, kt.damage, tick, &tuning.tnt);
        let man = &mut squad.men[mi];
        man.reload = kt.reload + rng.range_i32(0, (kt.reload / 4 + 1) as i32) as u32;
        man.aim = THROW_POSE;
        man.facing_left = spot.x < from.x;
        if let (Target::Spot { .. }, Some(Order::Throw { left, .. })) = (target, squad.orders.first_mut()) {
            *left = left.saturating_sub(1);
        }
        events.push(Event::Thrown { squad: squad.id });
        return;
    }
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
    // Each side's squads as its shops' upgrades make them.
    let arms = improvements::all_arms(terrain, tuning);
    combat.tracers.retain(|tracer| tracer.until > tick);
    combat.fallen.retain(|fallen| fallen.until > tick);
    combat.pings.retain(|ping| ping.until > tick);
    for squad in squads.iter_mut() {
        for man in &mut squad.men {
            man.reload = man.reload.saturating_sub(1);
            man.aim = man.aim.saturating_sub(1);
        }
    }
    let targets: Vec<Option<Target>> = squads
        .iter()
        .map(|squad| {
            let safe = if squad.kind.throws() { tuning.tnt.radius + 4.0 } else { 0.0 };
            choose_target(squad, squads, terrain, arms[squad.team.index()].of(squad.kind).range, safe)
        })
        .collect();
    let mut shots = Vec::new();
    // Each squad shot at, hit or missed, and the squad that fired.
    let mut fired_at = Vec::new();
    for (si, target) in targets.iter().enumerate() {
        squads[si].target = *target;
        let Some(target) = *target else { continue };
        // A standing wagon turns to what it fires at.
        if squads[si].kind.wagon()
            && !squads[si].moving
            && let Some(at) = throw_spot(target, squads[si].pos, squads, terrain)
        {
            let turn = tuning.squads.wagon_turn * DT;
            for man in &mut squads[si].men {
                let way = at - man.pos;
                if way.length() > 1.0 {
                    man.heading = wagons::turn(man.heading, way.angle(), turn);
                }
            }
        }
        if squads[si].kind.throws() {
            let arms = &arms[squads[si].team.index()];
            throw(squads, si, target, terrain, tuning, arms, rng, tick, &mut combat.tnt, events);
            continue;
        }
        let kind = squads[si].kind;
        let kt = arms[squads[si].team.index()].of(kind).clone();
        // Where on him a shot leaves from: a man's gun, a wagon's bed.
        let muzzle = if kind.wagon() { vec2(0.0, -3.0) } else { vec2(0.0, -6.0) };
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
                    let (team, radius) = (squads[ti].team, tuning.economy.claim_radius);
                    let stockade = buildings::stockade_cut(terrain, team, to, from, radius, &tuning.buildings);
                    let cut = terrain.cover(to, from, &tuning.cover).max(stockade);
                    let share = arms[squads[ti].team.index()].of(squads[ti].kind).small_arms;
                    (to, Shot::Man { squad: id, man: j, damage: kt.damage * (1.0 - cut) * share })
                }
                Target::Fort { team } => {
                    let Some(fort) = terrain.forts.iter().find(|fort| fort.team == team) else { break };
                    // A spot of the wall that faces him.
                    let wall = fort.nearest(from);
                    let to = wall + vec2(rng.range_f32(-6.0, 6.0), rng.range_f32(-6.0, 6.0));
                    let to = fort.nearest(to);
                    (to, Shot::Fort { team, damage: kt.damage * tuning.forts.small_arms })
                }
                Target::Building { id } => {
                    let Some(building) = terrain.buildings.iter().find(|b| b.id == id) else { break };
                    let wall = building.nearest(from);
                    let to = building.nearest(wall + vec2(rng.range_f32(-5.0, 5.0), rng.range_f32(-5.0, 5.0)));
                    (to, Shot::Building { id, damage: kt.damage * tuning.forts.small_arms })
                }
                // A gun's orders name no spot.
                Target::Spot { .. } => break,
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
            if let Target::Squad { id } = target {
                fired_at.push((id, squads[si].id));
            }
            let man = &mut squads[si].men[mi];
            // A fire is `shots` shots, `gap` steps apart, then the reload.
            if man.burst == 0 {
                man.burst = kt.shots.max(1);
            }
            man.burst -= 1;
            man.reload = if man.burst > 0 {
                kt.gap.max(1)
            } else {
                kt.reload + rng.range_i32(0, (kt.reload / 4 + 1) as i32) as u32
            };
            man.aim = 12;
            man.facing_left = to.x < from.x;
            combat.tracers.push(Tracer {
                from: from + muzzle,
                to: aim_at + vec2(0.0, -5.0),
                until: tick + TRACER_FOR,
            });
            let (x, y) = (from.x.round() as i32, from.y.round() as i32);
            events.push(Event::Shot { squad: squads[si].id, kind: squads[si].kind, x, y });
        }
    }
    tower_fire(squads, terrain, tuning, &arms, rng, tick, combat, &mut shots, &mut fired_at, events);
    for shot in shots {
        match shot {
            Shot::Man { squad, man, damage } => {
                if let Some(squad) = squads.iter_mut().find(|other| other.id == squad) {
                    squad.men[man].hp -= damage;
                }
            }
            Shot::Fort { team, damage } => {
                if let Some(fort) = terrain.forts.iter_mut().find(|fort| fort.team == team)
                    && fort.hurt(damage)
                {
                    events.push(Event::FortDestroyed { team });
                }
            }
            Shot::Building { id, damage } => {
                if let Some(building) = terrain.buildings.iter_mut().find(|b| b.id == id) {
                    building.hurt(damage);
                }
            }
        }
    }
    fired_at.extend(tnt::step(&mut combat.tnt, squads, terrain, &tuning.tnt, rng, tick, events));
    for (id, by) in fired_at {
        alarm(squads, combat, id, by, tuning, tick, events);
    }
    for squad in squads.iter_mut() {
        let before = squad.men.len();
        for man in squad.men.iter().filter(|man| man.hp <= 0.0) {
            combat.fallen.push(Fallen {
                pos: man.pos,
                team: squad.team,
                kind: squad.kind,
                facing_left: man.facing_left,
                heading: man.heading,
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

/// Where a tower's shot leaves from: its lookout's rifle over the rail.
const TOWER_MUZZLE: Vec2 = vec2(9.0, -30.0);

/// The towers fire: each standing with shots, its reload done, at a random man
/// of the nearest foe squad within `works.tower_range`, cut by his cover and
/// his kind's `small_arms` as a man's shot is. Squads only. Its last shot pings
/// its side's minimap.
#[allow(clippy::too_many_arguments)]
fn tower_fire(
    squads: &[Squad],
    terrain: &mut Terrain,
    tuning: &Tuning,
    arms: &[SquadsTuning; crate::kinds::TEAMS],
    rng: &mut Rng,
    tick: u32,
    combat: &mut Combat,
    shots: &mut Vec<Shot>,
    fired_at: &mut Vec<(u32, u32)>,
    events: &mut Vec<Event>,
) {
    let wt = &tuning.works;
    for bi in 0..terrain.buildings.len() {
        let tower = &terrain.buildings[bi];
        if !tower.kind.field() || tower.stage != buildings::Stage::Standing || tower.ammo == 0 {
            continue;
        }
        if tower.reload > 0 {
            terrain.buildings[bi].reload -= 1;
            continue;
        }
        let (pos, team, id) = (tower.pos, tower.team, tower.id);
        let nearest = squads
            .iter()
            .filter(|squad| terrain.foes(squad.team, team) && !squad.men.is_empty())
            .map(|squad| (squad.distance_to(pos), squad.id))
            .filter(|(d, _)| *d <= wt.tower_range)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((_, target)) = nearest else { continue };
        let Some(ti) = squads.iter().position(|squad| squad.id == target) else { continue };
        let foe = &squads[ti];
        let j = rng.index(foe.men.len());
        let to = foe.men[j].pos;
        let radius = tuning.economy.claim_radius;
        let stockade = buildings::stockade_cut(terrain, foe.team, to, pos, radius, &tuning.buildings);
        let cut = terrain.cover(to, pos, &tuning.cover).max(stockade);
        let share = arms[foe.team.index()].of(foe.kind).small_arms;
        let reach = (pos.distance(to) / wt.tower_range.max(1.0)).min(1.0);
        let hit = rng.f32() < wt.tower_hit_near + (wt.tower_hit_far - wt.tower_hit_near) * reach;
        if hit {
            shots.push(Shot::Man { squad: target, man: j, damage: wt.tower_damage * (1.0 - cut) * share });
        }
        fired_at.push((target, buildings::NO_SQUAD));
        let aim = if hit { to } else { to + vec2(rng.range_f32(-6.0, 6.0), rng.range_f32(-4.0, 4.0)) };
        combat.tracers.push(Tracer { from: pos + TOWER_MUZZLE, to: aim + vec2(0.0, -5.0), until: tick + TRACER_FOR });
        let reload = wt.tower_reload + rng.range_i32(0, (wt.tower_reload / 4 + 1) as i32) as u32;
        let tower = &mut terrain.buildings[bi];
        tower.ammo -= 1;
        tower.reload = reload;
        events.push(Event::TowerShot { building: id, team, x: pos.x.round() as i32, y: pos.y.round() as i32 });
        if tower.ammo == 0 {
            events.push(Event::TowerDry { building: id, team });
            combat.pings.push(Ping { pos, team, start: tick, until: tick + PING_FOR, lost: false });
        }
    }
}

/// Squad `id` was fired or thrown at by squad `by`: it is alarmed, knows who,
/// and if it was not before and its side has not been told lately, the side
/// is told, with a ping on the minimap.
fn alarm(squads: &mut [Squad], combat: &mut Combat, id: u32, by: u32, tuning: &Tuning, tick: u32, events: &mut Vec<Event>) {
    let Some(squad) = squads.iter_mut().find(|squad| squad.id == id) else { return };
    let fresh = squad.alarm == 0;
    squad.alarm = tuning.squads.alarm;
    squad.attacker = Some(by);
    let i = squad.team.index();
    if fresh && tick >= combat.next_alert[i] {
        combat.next_alert[i] = tick + tuning.squads.alert_every;
        combat.pings.push(Ping { pos: squad.pos, team: squad.team, start: tick, until: tick + PING_FOR, lost: false });
        let (x, y) = (squad.pos.x.round() as i32, squad.pos.y.round() as i32);
        events.push(Event::UnderFire { squad: id, team: squad.team, x, y });
    }
}

/// A ping on the minimap of its side for each building lost in `events`, on
/// its lot, every one of them: a side loses few.
pub fn ping_losses(combat: &mut Combat, terrain: &Terrain, events: &[Event], tick: u32) {
    for event in events {
        if let Event::BuildingLost { building, team, .. } = event
            && let Some(b) = terrain.buildings.iter().find(|b| b.id == *building)
        {
            combat.pings.push(Ping { pos: b.pos, team: *team, start: tick, until: tick + PING_FOR, lost: true });
        }
    }
}

/// The fallen and the wrecks, under the living.
pub fn draw_fallen(d: &mut DrawList, combat: &Combat) {
    for fallen in &combat.fallen {
        if fallen.kind.wagon() {
            wagons::draw_wreck(d, fallen.kind.sprite(fallen.team), fallen.pos, fallen.heading);
            continue;
        }
        d.sprite(fallen.kind.sprite(fallen.team), fallen.pos).frame(5).flip_x(fallen.facing_left).tag("fallen", 0);
    }
}

/// The tracers, over the living.
pub fn draw_tracers(d: &mut DrawList, combat: &Combat) {
    for tracer in &combat.tracers {
        d.line(tracer.from, tracer.to, Color::rgba(255, 236, 170, 200)).tag("tracer", 0);
    }
}
