//! Wagons: the gun wagon and the Gatling, each a squad of one man, the wagon.
//! How a wagon turns to the way it rolls or to what it fires at, the dust its
//! wheels throw up, and its picture: the wagon and its horses seen from the
//! side, as the men are, facing right, and flipped to face left when it heads
//! left (`faces_left`). The heading turns smoothly in the state; the picture
//! shows which way it faces. Their kinds and numbers are `kinds`', their
//! walking `squads`', their firing `combat`'s.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::figures::{self, team_tag};
use crate::squads::{Man, Squad};

/// Steps between the bursts of dust behind a rolling wagon.
const DUST_EVERY: u32 = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wagons {
    /// The dust behind the wheels, for show, timed by the clock of play.
    pub dust: Vec<Burst>,
}

/// `from` turned toward `to` by at most `step` radians, the short way round,
/// kept between -π and π.
pub fn turn(from: f32, to: f32, step: f32) -> f32 {
    let mut diff = (to - from) % TAU;
    if diff > PI {
        diff -= TAU;
    } else if diff < -PI {
        diff += TAU;
    }
    let mut out = from + diff.clamp(-step, step);
    if out > PI {
        out -= TAU;
    } else if out <= -PI {
        out += TAU;
    }
    out
}

/// Whether a wagon heading `heading` is drawn facing left: when it heads more
/// left than right.
pub fn faces_left(heading: f32) -> bool {
    heading.abs() > FRAC_PI_2
}

/// The dust that has settled goes, and rolling wagons raise more behind them.
pub fn step(wagons: &mut Wagons, squads: &[Squad], clock: u32) {
    wagons.dust.retain(|burst| !burst.finished(clock));
    if !clock.is_multiple_of(DUST_EVERY) {
        return;
    }
    for squad in squads.iter().filter(|squad| squad.kind.wagon() && squad.moving) {
        for man in &squad.men {
            // From under the back wheels.
            let back = vec2(if faces_left(man.heading) { 16.0 } else { -16.0 }, 4.0);
            wagons.dust.push(Burst::new(DUST, man.pos + back, clock, squad.id));
        }
    }
}

/// Dust off the wheels: a few slow puffs that rise a little and fade.
const DUST: Emitter = Emitter {
    count: 5,
    life: 32,
    speed: 12.0,
    angle: -FRAC_PI_2,
    spread: PI,
    gravity: -8.0,
    size: 2.0,
    color: Color::rgba(216, 176, 96, 170),
    fade: true,
};

/// One wagon: its frame as a man's, 0 still, 1 to 3 rolling, 4 firing, facing
/// the way it heads.
pub fn draw(d: &mut DrawList, squad: &Squad, man: &Man) {
    d.sprite(squad.kind.sprite(squad.team), man.pos)
        .frame(figures::frame(man))
        .flip_x(faces_left(man.heading))
        .tag(team_tag(squad.team), squad.id);
}

/// A wreck left where a wagon fell, facing as it was.
pub fn draw_wreck(d: &mut DrawList, sprite: &'static str, pos: Vec2, heading: f32) {
    d.sprite(sprite, pos).frame(5).flip_x(faces_left(heading)).tag("fallen", 0);
}

/// The dust, over the ground and under nothing else that matters.
pub fn draw_dust(d: &mut DrawList, wagons: &Wagons, clock: u32) {
    for burst in &wagons.dust {
        burst.draw(d, clock);
    }
}

const SELECTED: Color = Color::hex(0xfff0a0);

/// Corners round a selected wagon.
pub fn draw_selected(d: &mut DrawList, squad: &Squad) {
    let Some(man) = squad.men.first() else { return };
    let body = squad.kind.body();
    let (x0, y0) = ((man.pos.x + body.x).floor(), (man.pos.y + body.y).floor());
    let (x1, y1) = (x0 + body.w - 1.0, y0 + body.h - 1.0);
    for (x, y, dx, dy) in [(x0, y0, 1.0, 1.0), (x1, y0, -1.0, 1.0), (x0, y1, 1.0, -1.0), (x1, y1, -1.0, -1.0)] {
        d.rect(Rect::new(x.min(x + dx * 2.0), y, 3.0, 1.0), SELECTED).tag("selected", squad.id);
        d.rect(Rect::new(x, y.min(y + dy * 2.0), 1.0, 3.0), SELECTED).tag("selected", squad.id);
    }
}

/// The wagon's hit points, a bar over it.
pub fn draw_bar(d: &mut DrawList, squad: &Squad, full: f32) {
    let Some(man) = squad.men.first() else { return };
    let body = squad.kind.body();
    let x = (man.pos.x - 8.0).floor();
    let y = (man.pos.y + body.y).floor() - 3.0;
    let w = (16.0 * man.hp / full.max(1.0)).ceil().clamp(1.0, 16.0);
    d.rect(Rect::new(x - 1.0, y - 1.0, 18.0, 3.0), Color::hex(0x1a1c2c)).tag("bar", squad.id);
    d.rect(Rect::new(x, y, w, 1.0), squad.team.color()).tag("bar", squad.id);
}
