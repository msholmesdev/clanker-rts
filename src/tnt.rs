//! TNT: the sticks dynamiters throw, flying on an arc and then lying lit until
//! the fuse is out; the blast, which hurts every man, fence, barrel and fort in
//! its radius, and every wagon, whatever side it is on, less the further from the middle; the
//! crater it leaves for a while, and its bursts of fire, smoke and dirt.
//!
//! Which squad throws at what is `combat`'s. A blast is not a shot: cover does
//! not cut it, and it breaks the fences and barrels it reaches.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::squads::{Squad, Team};
use crate::terrain::Terrain;
use crate::view::{WORLD_H, WORLD_W};
use crate::Event;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TntTuning {
    /// Pixels a second a stick flies.
    pub speed: f32,
    /// The top of the arc over the ground, as a share of the throw's length.
    pub arc: f32,
    /// Steps from the throw to the blast, at least the flight.
    pub fuse: u32,
    /// Pixels from the middle a blast reaches.
    pub radius: f32,
    /// The share of the damage left at the edge of the radius.
    pub edge: f32,
    /// How far off the spot a stick that misses lands, at most, in pixels.
    pub scatter: f32,
    /// What a blast does to a fence or a barrel, to a fort and to a wagon, as
    /// many times its damage to a man.
    pub cover: f32,
    pub fort: f32,
    pub wagon: f32,
    /// Steps a crater stays.
    pub crater_for: u32,
}

impl TntTuning {
    /// The share of a blast's damage at `d` pixels from its middle: all of it at
    /// the middle, `edge` of it at the radius, none past it.
    pub fn falloff(&self, d: f32) -> f32 {
        if d > self.radius {
            0.0
        } else {
            1.0 - (1.0 - self.edge) * d / self.radius.max(1.0)
        }
    }
}

/// A stick of TNT thrown and not yet blown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stick {
    pub team: Team,
    /// The squad that threw it.
    pub squad: u32,
    pub from: Vec2,
    /// Where it lands and blows.
    pub to: Vec2,
    /// Damage at the middle of its blast.
    pub damage: f32,
    /// The ticks it was thrown, lands and blows on.
    pub thrown: u32,
    pub lands: u32,
    pub blows: u32,
    /// The top of its arc over the ground, in pixels.
    pub peak: f32,
}

impl Stick {
    /// Its share of the flight done at `tick`, 0 to 1.
    fn flown(&self, tick: u32) -> f32 {
        let flight = self.lands.saturating_sub(self.thrown).max(1);
        (tick.saturating_sub(self.thrown) as f32 / flight as f32).min(1.0)
    }

    /// The point of the ground under it.
    pub fn ground(&self, tick: u32) -> Vec2 {
        self.from + (self.to - self.from) * self.flown(tick)
    }

    /// Its height over the ground: an arc from the hand to the landing.
    pub fn height(&self, tick: u32) -> f32 {
        let s = self.flown(tick);
        4.0 * self.peak * s * (1.0 - s)
    }
}

/// Where a stick blew, scorched for a while.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crater {
    pub pos: Vec2,
    /// The tick of the blast, and the tick the crater is gone.
    pub start: u32,
    pub until: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tnt {
    /// In the order they were thrown.
    pub sticks: Vec<Stick>,
    pub craters: Vec<Crater>,
    /// Fire, smoke and dirt of the blasts, for show.
    pub bursts: Vec<Burst>,
}

/// A stick thrown by a man of `squad` at `from`, landing on `to`.
#[allow(clippy::too_many_arguments)]
pub fn throw(tnt: &mut Tnt, team: Team, squad: u32, from: Vec2, to: Vec2, damage: f32, tick: u32, tuning: &TntTuning) {
    let to = vec2(to.x.clamp(1.0, WORLD_W - 1.0), to.y.clamp(1.0, WORLD_H - 1.0));
    let length = from.distance(to);
    let flight = ((length / tuning.speed.max(1.0)) * 60.0).ceil().max(1.0) as u32;
    tnt.sticks.push(Stick {
        team,
        squad,
        from,
        to,
        damage,
        thrown: tick,
        lands: tick + flight,
        blows: tick + flight.max(tuning.fuse),
        peak: (length * tuning.arc).max(4.0),
    });
}

/// The sticks whose fuse is out blow, and what is past its time goes. The
/// squads of the other side a blast reached, and who threw at them.
pub fn step(
    tnt: &mut Tnt,
    squads: &mut [Squad],
    terrain: &mut Terrain,
    tuning: &TntTuning,
    rng: &mut Rng,
    tick: u32,
    events: &mut Vec<Event>,
) -> Vec<(u32, u32)> {
    let mut reached = Vec::new();
    tnt.craters.retain(|crater| crater.until > tick);
    tnt.bursts.retain(|burst| !burst.finished(tick));
    let (blowing, left): (Vec<Stick>, Vec<Stick>) = tnt.sticks.drain(..).partition(|stick| stick.blows <= tick);
    tnt.sticks = left;
    for stick in blowing {
        for squad in squads.iter().filter(|squad| terrain.foes(squad.team, stick.team)) {
            if squad.distance_to(stick.to) - squad.kind.reach() <= tuning.radius {
                reached.push((squad.id, stick.squad));
            }
        }
        blast(squads, terrain, tuning, stick.to, stick.damage, events);
        events.push(Event::Blast { team: stick.team, x: stick.to.x.round() as i32, y: stick.to.y.round() as i32 });
        tnt.craters.push(Crater { pos: stick.to, start: tick, until: tick + tuning.crater_for });
        for emitter in [FIRE, SMOKE, DIRT] {
            tnt.bursts.push(Burst::new(emitter, stick.to, tick, rng.u32()));
        }
    }
    reached
}

/// A blast at `at` with `damage` at its middle: every man, wagon, fence,
/// barrel, fort and building in the radius loses its share, a wagon `wagon` times a
/// man's, from its nearest edge. Fallen men are `combat`'s to take away.
pub fn blast(squads: &mut [Squad], terrain: &mut Terrain, tuning: &TntTuning, at: Vec2, damage: f32, events: &mut Vec<Event>) {
    for squad in squads.iter_mut() {
        let (times, reach) = if squad.kind.wagon() { (tuning.wagon, squad.kind.reach()) } else { (1.0, 0.0) };
        for man in &mut squad.men {
            let d = (man.pos.distance(at) - reach).max(0.0);
            man.hp -= damage * times * tuning.falloff(d);
        }
    }
    for cover in terrain.cover.iter_mut().filter(|cover| !cover.broken()) {
        let d = cover.distance_to(at);
        let share = tuning.falloff(d);
        if share > 0.0 {
            cover.hp = (cover.hp - damage * tuning.cover * share).max(0.0);
            if cover.broken() {
                events.push(Event::CoverBroken { cover: cover.id });
            }
        }
    }
    for fort in &mut terrain.forts {
        let share = tuning.falloff(fort.distance_to(at));
        if share > 0.0 && fort.hurt(damage * tuning.fort * share) {
            events.push(Event::FortDestroyed { team: fort.team });
        }
    }
    for building in terrain.buildings.iter_mut().filter(|b| b.up()) {
        let share = tuning.falloff(building.distance_to(at));
        if share > 0.0 {
            building.hurt(damage * tuning.fort * share);
        }
    }
}

/// The fire of a blast: quick, every way.
const FIRE: Emitter = Emitter {
    count: 28,
    life: 18,
    speed: 80.0,
    angle: 0.0,
    spread: TAU,
    gravity: 0.0,
    size: 2.0,
    color: Color::hex(0xffa040),
    fade: true,
};

/// Its smoke: slow, rising, lasting.
const SMOKE: Emitter = Emitter {
    count: 16,
    life: 70,
    speed: 22.0,
    angle: -FRAC_PI_2,
    spread: TAU,
    gravity: -16.0,
    size: 3.0,
    color: Color::rgba(74, 64, 72, 200),
    fade: true,
};

/// Dirt and splinters thrown up and falling back.
const DIRT: Emitter = Emitter {
    count: 14,
    life: 34,
    speed: 75.0,
    angle: -FRAC_PI_2,
    spread: PI,
    gravity: 200.0,
    size: 1.0,
    color: Color::hex(0x4a2c1c),
    fade: false,
};

/// The craters, on the ground under everything that stands.
pub fn draw_craters(d: &mut DrawList, tnt: &Tnt, tick: u32) {
    for crater in &tnt.craters {
        let fading = crater.until.saturating_sub(tick) * 3 < crater.until - crater.start;
        d.sprite("crater", crater.pos).frame(u32::from(fading)).tag("crater", 0);
    }
}

/// The sticks in the air and lying lit, then the blasts' flashes and bursts,
/// over the men.
pub fn draw(d: &mut DrawList, tnt: &Tnt, tick: u32) {
    for stick in &tnt.sticks {
        let ground = stick.ground(tick);
        let up = stick.height(tick);
        d.rect(Rect::new(ground.x.floor() - 1.0, ground.y.floor(), 3.0, 1.0), Color::rgba(26, 28, 44, 90))
            .tag("stick", stick.squad);
        let at = ground - vec2(0.0, up + 1.0);
        let turn = if tick < stick.lands {
            (tick.saturating_sub(stick.thrown) as f32 * 0.5) % TAU - PI
        } else {
            0.0
        };
        d.sprite("tnt", at).rotate(turn).tag("stick", stick.squad);
        // The fuse's spark, flickering.
        if (tick / 3).is_multiple_of(2) {
            d.rect(Rect::new(at.x.floor() + 2.0, at.y.floor() - 2.0, 1.0, 1.0), Color::hex(0xfff0a0)).tag("stick", stick.squad);
        }
    }
    for crater in &tnt.craters {
        let age = tick.saturating_sub(crater.start);
        let (r, color) = match age {
            0..=1 => (11.0, Color::rgba(255, 240, 160, 230)),
            2..=3 => (9.0, Color::rgba(255, 160, 64, 200)),
            4..=6 => (6.0, Color::rgba(208, 56, 40, 150)),
            _ => continue,
        };
        d.circle(crater.pos - vec2(0.0, 2.0), r, color).tag("flash", 0);
    }
    for burst in &tnt.bursts {
        burst.draw(d, tick);
    }
}

/// The unit circle in 16 steps.
const RING: [(f32, f32); 16] = [
    (1.0, 0.0),
    (0.924, 0.383),
    (0.707, 0.707),
    (0.383, 0.924),
    (0.0, 1.0),
    (-0.383, 0.924),
    (-0.707, 0.707),
    (-0.924, 0.383),
    (-1.0, 0.0),
    (-0.924, -0.383),
    (-0.707, -0.707),
    (-0.383, -0.924),
    (0.0, -1.0),
    (0.383, -0.924),
    (0.707, -0.707),
    (0.924, -0.383),
];

/// The reach of a blast at `at`, a ring of dots, for aiming a throw.
pub fn draw_reach(d: &mut DrawList, at: Vec2, radius: f32, tick: u32) {
    let turn = (tick / 8) as usize % 2;
    for (i, (x, y)) in RING.iter().enumerate() {
        if i % 2 == turn {
            let p = at + vec2(x * radius, y * radius * 0.75);
            d.rect(Rect::new(p.x.floor(), p.y.floor(), 2.0, 1.0), Color::hex(0xffa040)).tag("hud", 3);
        }
    }
}
