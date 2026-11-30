//! Drawing the figures: each man and wagon over its shadow, lowest on the
//! screen last, the marks under the selected and the bars over a squad that
//! has lost some. Where they are and what they do is `squads`'.

use engine::prelude::*;

use crate::squads::{Man, Squad, SquadsTuning, Team};
use crate::wagons;

/// The color of a figure's shadow, which `Blend::Darker` ignores: it darkens
/// the ground under it one step of its ramp, sand, grass or rock, as the mesas'
/// shadows do, so the frame keeps to the palette.
const SHADOW: Color = Color::hex(0x1a1c2c);

/// A wagon's shadow, under its wheels and horses: rows of one pixel, each its
/// left from the wagon's `pos`, its row, its width.
const WAGON_SHADOW: [(f32, f32, f32); 4] =
    [(-14.0, -1.0, 30.0), (-17.0, 0.0, 36.0), (-16.0, 1.0, 34.0), (-12.0, 2.0, 26.0)];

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

const SELECTED: Color = Color::hex(0xfff0a0);

/// The men and wagons, lowest on the screen last, with marks under the
/// selected ones and a bar of the men left, or the wagon's hit points, over a
/// squad that has lost some or is selected.
pub fn draw(d: &mut DrawList, squads: &[Squad], selected: &[u32], tuning: &SquadsTuning) {
    // The shadows first, under every figure, a little to the bottom right as
    // the mesas' are, in one run of `Blend::Darker`, so two that overlap darken
    // the ground once.
    for squad in squads {
        for man in &squad.men {
            let (x, y) = (man.pos.x.floor(), man.pos.y.floor());
            let rows: &[(f32, f32, f32)] =
                if squad.kind.wagon() { &WAGON_SHADOW } else { &[(-3.0, -1.0, 8.0), (-2.0, 1.0, 6.0)] };
            for &(dx, dy, w) in rows {
                let h = if squad.kind.wagon() { 1.0 } else { 2.0 - dy.max(0.0) };
                d.rect(Rect::new(x + dx, y + dy, w, h), SHADOW).blend(Blend::Darker).tag("shadow", squad.id);
            }
        }
    }
    for squad in squads {
        if selected.contains(&squad.id) {
            if squad.kind.wagon() {
                wagons::draw_selected(d, squad);
                continue;
            }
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
        if squad.kind.wagon() {
            wagons::draw(d, squad, man);
            continue;
        }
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
        let kt = tuning.of(squad.kind);
        let full = kt.men as usize;
        if squad.kind.wagon() {
            if selected.contains(&squad.id) || squad.men[0].hp < kt.hp {
                wagons::draw_bar(d, squad, kt.hp);
            }
            continue;
        }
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
            debug.line(from, *p, Color::hex(0xfff0a0));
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
