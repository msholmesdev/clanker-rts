//! The panel at the bottom, the minimap, the title and pause screens, and the
//! pointer. Drawn last, with the camera at 0,0, every command tagged `hud`.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::control::{self, Control};
use crate::squads::{Squad, Team};
use crate::view::{self, MINIMAP, MINIMAP_SCALE, SCREEN_H, SCREEN_W, VIEW_H};
use crate::{Screen, World};

const INK: Color = Color::hex(0x1a1c2c);
const PANEL: Color = Color::hex(0x2e1c14);
const PANEL_EDGE: Color = Color::hex(0x7a4c2c);
const TEXT: Color = Color::hex(0xf4f0e4);
const DIM: Color = Color::hex(0xb07a48);
const GOLD: Color = Color::hex(0xf2c23e);

/// What a panel button does. M2 adds recruiting, M3 the throw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The selected squads drop their orders.
    Stop,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub rect: Rect,
    pub label: &'static str,
    pub action: Action,
    pub enabled: bool,
}

impl Button {
    pub fn contains(&self, pointer: (i32, i32)) -> bool {
        self.rect.contains(vec2(pointer.0 as f32 + 0.5, pointer.1 as f32 + 0.5))
    }
}

/// The buttons on the panel now.
pub fn buttons(control: &Control, _squads: &[Squad]) -> Vec<Button> {
    vec![Button {
        rect: Rect::new(SCREEN_W - 52.0, VIEW_H + 4.0, 48.0, 14.0),
        label: "STOP",
        action: Action::Stop,
        enabled: !control.selected.is_empty(),
    }]
}

/// Everything over the world: the panel and, on its screens, the title or the
/// pause, then the pointer.
pub fn draw(d: &mut DrawList, world: &World) {
    match world.screen {
        Screen::Title => {
            draw_title(d);
            draw_pointer(d, world);
        }
        Screen::Play | Screen::Paused => {
            draw_panel(d, world);
            if world.screen == Screen::Paused {
                d.rect(Rect::new(0.0, 0.0, SCREEN_W, VIEW_H), Color::rgba(26, 28, 44, 140)).tag("hud", 0);
                centered(d, VIEW_H / 2.0 - 8.0, "PAUSED", GOLD);
                centered(d, VIEW_H / 2.0 + 6.0, "Enter to ride on", TEXT);
            }
            draw_pointer(d, world);
        }
    }
}

fn centered(d: &mut DrawList, y: f32, text: &str, color: Color) {
    let x = ((SCREEN_W - text.len() as f32 * 8.0) / 2.0).floor();
    d.text(vec2(x, y), text, color).tag("hud", 0);
}

fn draw_title(d: &mut DrawList) {
    d.rect(Rect::new(0.0, 0.0, SCREEN_W, SCREEN_H), Color::rgba(26, 28, 44, 170)).tag("hud", 0);
    d.rect(Rect::new(40.0, 120.0, SCREEN_W - 80.0, 100.0), Color::rgba(26, 28, 44, 220)).tag("hud", 0);
    d.rect_outline(Rect::new(40.0, 120.0, SCREEN_W - 80.0, 100.0), PANEL_EDGE).tag("hud", 0);
    d.rect(Rect::new(0.0, VIEW_H, SCREEN_W, SCREEN_H - VIEW_H), PANEL).tag("hud", 0);
    d.gradient(
        Rect::new(0.0, 60.0, SCREEN_W, 48.0),
        &[Color::hex(0x2e1c14), Color::hex(0x4a2c1c), Color::hex(0x2e1c14)],
    )
    .tag("hud", 0);
    centered(d, 70.0, "C L A I M   J U M P E R S", GOLD);
    centered(d, 88.0, "Hold the claims. Burn their fort.", TEXT);
    let lines = [
        "Left click or drag: select     Shift: add",
        "Right click: move, attack      Shift: queue",
        "Ctrl+digit: keep group   digit: select it",
        "Arrows, WASD or the edge: look    Enter: pause",
    ];
    for (i, line) in lines.iter().enumerate() {
        centered(d, 130.0 + i as f32 * 12.0, line, DIM);
    }
    centered(d, 200.0, "Click or press Enter to ride", TEXT);
}

fn draw_panel(d: &mut DrawList, world: &World) {
    d.rect(Rect::new(0.0, VIEW_H, SCREEN_W, SCREEN_H - VIEW_H), PANEL).tag("hud", 0);
    d.rect(Rect::new(0.0, VIEW_H, SCREEN_W, 1.0), PANEL_EDGE).tag("hud", 0);
    draw_minimap(d, world);
    draw_selection(d, world);
    for button in buttons(&world.control, &world.squads) {
        let r = button.rect;
        let (face, label) = if button.enabled { (Color::hex(0x7a4c2c), TEXT) } else { (Color::hex(0x4a2c1c), DIM) };
        d.rect(r, face).tag("hud", 0);
        d.rect_outline(r, INK).tag("hud", 0);
        let x = (r.x + (r.w - button.label.len() as f32 * 8.0) / 2.0).floor();
        d.text(vec2(x, r.y + 3.0), button.label, label).tag("hud", 0);
    }
}

fn draw_minimap(d: &mut DrawList, world: &World) {
    d.rect(Rect::new(MINIMAP.x - 1.0, MINIMAP.y - 1.0, MINIMAP.w + 2.0, MINIMAP.h + 1.0), INK).tag("hud", 0);
    d.sprite("minimap", MINIMAP.pos()).tag("hud", 0);
    for claim in &world.terrain.claims {
        let p = view::world_to_minimap(claim.pos);
        let color = claim.owner.map_or(TEXT, Team::color);
        d.rect(Rect::new(p.x.floor() - 1.0, p.y.floor() - 1.0, 2.0, 2.0), color).tag("hud", 0);
    }
    for fort in &world.terrain.forts {
        let p = view::world_to_minimap(fort.pos);
        d.rect(Rect::new(p.x.floor() - 1.0, p.y.floor() - 1.0, 3.0, 3.0), fort.team.color()).tag("hud", 0);
        d.rect_outline(Rect::new(p.x.floor() - 2.0, p.y.floor() - 2.0, 5.0, 5.0), INK).tag("hud", 0);
    }
    for squad in &world.squads {
        let p = view::world_to_minimap(squad.pos);
        let color = if world.control.selected.contains(&squad.id) { Color::hex(0xe8f070) } else { squad.team.color() };
        d.rect(Rect::new(p.x.floor(), p.y.floor(), 1.0, 1.0), color).tag("hud", 0);
    }
    let c = view::world_to_minimap(world.control.camera);
    let frame = Rect::new(c.x.floor(), c.y.floor(), (SCREEN_W / MINIMAP_SCALE).round(), (VIEW_H / MINIMAP_SCALE).round());
    d.rect_outline(frame, TEXT).tag("hud", 0);
}

fn draw_selection(d: &mut DrawList, world: &World) {
    let x = MINIMAP.right() + 8.0;
    let y = VIEW_H + 4.0;
    let selected: Vec<&Squad> =
        world.control.selected.iter().filter_map(|id| world.squads.iter().find(|squad| squad.id == *id)).collect();
    match selected.as_slice() {
        [] => {
            d.text(vec2(x, y), "Drag a box round your squads.", DIM).tag("hud", 0);
            d.text(vec2(x, y + 12.0), "Right-click to send them.", DIM).tag("hud", 0);
        }
        [squad] => {
            let kt = world.tuning.squads.of(squad.kind);
            d.text(vec2(x, y), squad.kind.name(), TEXT).tag("hud", 0);
            let men = format!("{}/{} men", squad.men.len(), kt.men);
            d.text(vec2(x, y + 11.0), men, DIM).tag("hud", 0);
            let what = match (squad.orders.first(), squad.target) {
                (_, Some(_)) => "firing",
                (Some(crate::squads::Order::Attack { .. }), None) => "closing in",
                (Some(crate::squads::Order::Move { .. }), None) => "riding",
                (None, None) => "holding",
            };
            d.text(vec2(x, y + 22.0), what, DIM).tag("hud", 0);
            for (i, man) in squad.men.iter().enumerate() {
                let bx = x + 110.0 + i as f32 * 10.0;
                d.sprite(squad.kind.sprite(squad.team), vec2(bx + 5.0, y + 16.0)).tag("hud", 0);
                let w = (8.0 * man.hp / kt.hp).ceil().max(1.0);
                d.rect(Rect::new(bx + 1.0, y + 20.0, 8.0, 2.0), INK).tag("hud", 0);
                d.rect(Rect::new(bx + 1.0, y + 20.0, w, 2.0), Color::hex(0x5c9442)).tag("hud", 0);
            }
        }
        many => {
            for (i, squad) in many.iter().take(18).enumerate() {
                let bx = x + (i % 9) as f32 * 30.0;
                let by = y + (i / 9) as f32 * 18.0;
                d.rect(Rect::new(bx, by, 28.0, 16.0), Color::hex(0x4a2c1c)).tag("hud", 0);
                d.sprite(squad.kind.sprite(squad.team), vec2(bx + 7.0, by + 14.0)).tag("hud", 0);
                d.text(vec2(bx + 14.0, by + 4.0), squad.men.len().to_string(), TEXT).tag("hud", 0);
            }
        }
    }
}

fn draw_pointer(d: &mut DrawList, world: &World) {
    let Some((x, y)) = world.control.pointer else { return };
    let p = vec2(x as f32, y as f32);
    let over_enemy = world.screen == Screen::Play
        && !world.control.selected.is_empty()
        && world
            .control
            .pointer_world()
            .and_then(|at| control::squad_at(&world.squads, at, Team::Red))
            .is_some();
    let sprite = if over_enemy { "cursor_attack" } else { "cursor" };
    d.sprite(sprite, p).tag("hud", 9);
}
