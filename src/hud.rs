//! The panel at the bottom, the minimap, the money and the recruit buttons, the
//! title, pause, win and loss screens, and the pointer. Drawn last, with the
//! camera at 0,0, every command tagged `hud`.
//!
//! Each seat has its own panel, for its side: what follows says blue for seat
//! 0, and seat 1's is red's. The recruit buttons are always on the panel: a
//! side has one fort, so there is nothing to select first. With the fort
//! selected, the build buttons take the place of what is selected, with a
//! claim of blue's, its upgrades, and with a shop of blue's, the upgrades it
//! sells. The WORKS button turns the recruit row to the works' page and back.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::ai::Level;
use crate::buildings::{self, Stage};
use crate::control;
use crate::economy;
use crate::improvements::{self, Improvement};
use crate::modes::Mode;
use crate::squads::{Kind, Order, Squad, Target, Team};
use crate::stances::Stance;
use crate::view::{self, MINIMAP, MINIMAP_SCALE, SCREEN_H, SCREEN_W, VIEW_H};
use crate::works::{self, Work};
use crate::{Screen, World};

const INK: Color = Color::hex(0x1a1c2c);
/// The panel: the palette's `H`, leather_dark.
const PANEL: Color = Color::hex(0x3a2218);
const PANEL_EDGE: Color = Color::hex(0x7a4c2c);
const TEXT: Color = Color::hex(0xf4f0e4);
const DIM: Color = Color::hex(0xb07a48);
const GOLD: Color = Color::hex(0xf2c23e);

/// What a panel button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The selected squads drop their orders.
    Stop,
    /// A squad of the kind comes out of blue's fort, for its cost.
    Recruit { kind: Kind },
    /// Aims a throw of the selected dynamiters, or puts it away: the next left
    /// click in the view is the spot.
    Throw,
    /// Turns the selected squads to the next stance.
    Stance,
    /// Blue starts the building on its lot, for its cost.
    Build { building: buildings::Kind },
    /// Blue starts the upgrade on the selected claim's lot, for its cost.
    Upgrade { kind: buildings::Kind },
    /// Blue buys the upgrade at the selected shop, for its cost.
    Improve { improvement: Improvement },
    /// Turns the recruit row to the works' page, or back.
    Works,
    /// Places a work, or puts it away: the next left click in the view is its
    /// site.
    Place { work: Work },
    /// Not a button: the left click that placed a work, at a world pixel, Shift
    /// held or not. The hand returns it for the world to pay for.
    Site { work: Work, x: i32, y: i32, queue: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub rect: Rect,
    pub label: String,
    /// A sprite over the label, for a button two lines tall.
    pub icon: Option<&'static str>,
    pub action: Action,
    pub enabled: bool,
}

impl Button {
    pub fn contains(&self, pointer: (i32, i32)) -> bool {
        self.rect.contains(vec2(pointer.0 as f32 + 0.5, pointer.1 as f32 + 0.5))
    }
}

/// Where the money is written on the panel.
const MONEY_X: f32 = 218.0;
/// The left of the recruit buttons, their width and the step from one to the
/// next, and the left and width of Stop, Throw and the stance, stacked
/// `ORDERS_STEP` apart, each `ORDERS_H` tall.
const RECRUIT_X: f32 = 262.0;
const RECRUIT_W: f32 = 30.0;
const RECRUIT_STEP: f32 = 32.0;
const ORDERS_X: f32 = 424.0;
const ORDERS_W: f32 = 52.0;
const ORDERS_STEP: f32 = 10.0;
const ORDERS_H: f32 = 9.0;
/// The top of the orders column, under the panel's edge: its four rows, a
/// pixel apart, end on the panel's last row. Capitals of the 8x8 font leave
/// its bottom row empty, so a label one under a button's top clears its edge.
const ORDERS_Y: f32 = VIEW_H + 1.0;
/// The left of the build buttons, where the selection is shown, and the step
/// from one to the next; they are as wide as the recruit buttons.
const BUILD_X: f32 = 76.0;
const BUILD_STEP: f32 = 32.0;

/// The buttons on the panel of `seat` now, for its side: a recruit button a kind, each with its cost,
/// in dollars though too narrow for the sign, and greyed when blue is short of
/// it; a kind locked shows the building it lacks (`buildings::Kind::short`),
/// greyed. Then Stop, Throw and the stance, greyed with no squad or no
/// dynamiters selected; the stance's label is the first selected squad's
/// stance. With the fort selected, a build button a building, with its cost,
/// how far it is up while it goes up, or OK once it stands. With a claim of
/// blue's selected, an upgrade button an upgrade, the same, but the seconds
/// left to hold the claim before it can take one, and a dash for those not on
/// its lot while another is. With a shop of blue's selected, a button an
/// upgrade it sells, with its cost, how far it has come, or OK once it has.
/// On the works' page, the recruit row is a button a work, each with its cost,
/// greyed when it cannot be placed now.
pub fn buttons(world: &World, seat: usize) -> Vec<Button> {
    if !world.seated(seat) {
        // A seat whose side is not in the match watches.
        return Vec::new();
    }
    let team = Team::of_seat(seat);
    let money = world.economy.money(team);
    let control = &world.controls[seat];
    let recruit = |kind: Kind| {
        let cost = buildings::recruit_cost(world, team, kind);
        let missing = buildings::missing(&world.terrain, team, kind);
        let label = match missing.as_slice() {
            [] => cost.to_string(),
            [one] => one.short().to_string(),
            _ => "L+G".to_string(),
        };
        (label, Some(kind.icon(team)), Action::Recruit { kind }, missing.is_empty() && money >= cost)
    };
    let row: Vec<(String, Option<&'static str>, Action, bool)> = if control.works_page {
        let mut row: Vec<_> = Work::ALL
            .iter()
            .map(|&work| {
                let cost = world.tuning.works.cost(work);
                let enabled = works::can_place(world, team, work, &control.selected).is_ok();
                let lacks = work.needs().filter(|need| !buildings::standing(&world.terrain, team, *need));
                let label = lacks.map_or_else(|| cost.to_string(), |need| need.short().to_string());
                (label, Some(work.icon()), Action::Place { work }, enabled)
            })
            .collect();
        row.push(recruit(Kind::Supply));
        row
    } else {
        Kind::ARMED.iter().map(|&kind| recruit(kind)).collect()
    };
    let mut list: Vec<Button> = row
        .into_iter()
        .enumerate()
        .map(|(i, (label, icon, action, enabled))| Button {
            rect: Rect::new(RECRUIT_X + i as f32 * RECRUIT_STEP, VIEW_H + 4.0, RECRUIT_W, 32.0),
            label,
            icon,
            action,
            enabled,
        })
        .collect();
    if world.controls[seat].fort {
        let bt = &world.tuning.buildings;
        for (i, &kind) in buildings::Kind::FORT.iter().enumerate() {
            let Some(building) = buildings::of(&world.terrain, team, kind) else { continue };
            let label = match building.stage {
                Stage::Lot | Stage::Ruin => bt.cost(kind).to_string(),
                Stage::Rising { left } => format!("{}%", 100 - left * 100 / bt.build_steps.max(1)),
                Stage::Standing => "OK".to_string(),
            };
            list.push(Button {
                rect: Rect::new(BUILD_X + i as f32 * BUILD_STEP, VIEW_H + 4.0, RECRUIT_W, 32.0),
                label,
                icon: Some(kind.icon()),
                action: Action::Build { building: kind },
                enabled: buildings::can_build(world, team, kind),
            });
        }
    }
    if let Some(claim) = world.controls[seat].claim
        && let Some(lot) = buildings::lot_of(&world.terrain, claim, team)
    {
        let bt = &world.tuning.buildings;
        let left = buildings::hold_left(&world.terrain, team, claim, bt).unwrap_or(0);
        for (i, &kind) in buildings::Kind::CLAIM.iter().enumerate() {
            let label = match lot.stage {
                Stage::Lot | Stage::Ruin if left > 0 => format!("{}s", left.div_ceil(60)),
                Stage::Lot | Stage::Ruin => bt.cost(kind).to_string(),
                _ if lot.kind != kind => "-".to_string(),
                Stage::Rising { left } => format!("{}%", 100 - left * 100 / bt.build_steps.max(1)),
                Stage::Standing => "OK".to_string(),
            };
            list.push(Button {
                rect: Rect::new(BUILD_X + i as f32 * BUILD_STEP, VIEW_H + 4.0, RECRUIT_W, 32.0),
                label,
                icon: Some(kind.icon()),
                action: Action::Upgrade { kind },
                enabled: buildings::can_upgrade(world, team, claim, kind),
            });
        }
    }
    if let Some(shop) = world.controls[seat].shop {
        let it = &world.tuning.improvements;
        for (i, improvement) in Improvement::sold_by(shop).into_iter().enumerate() {
            let label = match improvements::left(&world.terrain, team, improvement) {
                None => it.cost(improvement).to_string(),
                Some(0) => "OK".to_string(),
                Some(left) => format!("{}%", 100 - left * 100 / it.order_steps.max(1)),
            };
            list.push(Button {
                rect: Rect::new(BUILD_X + i as f32 * BUILD_STEP, VIEW_H + 4.0, RECRUIT_W, 32.0),
                label,
                icon: Some(improvement.icon()),
                action: Action::Improve { improvement },
                enabled: improvements::can_buy(world, team, improvement),
            });
        }
    }
    let stance = control::stance(&world.controls[seat], &world.squads);
    let orders = [
        ("STOP", Action::Stop, !world.controls[seat].selected.is_empty()),
        ("THROW", Action::Throw, control::can_throw(&world.controls[seat], &world.squads)),
        (stance.map_or("STANCE", Stance::label), Action::Stance, stance.is_some()),
        ("WORKS", Action::Works, true),
    ];
    for (i, (label, action, enabled)) in orders.into_iter().enumerate() {
        list.push(Button {
            rect: Rect::new(ORDERS_X, ORDERS_Y + i as f32 * ORDERS_STEP, ORDERS_W, ORDERS_H),
            label: label.into(),
            icon: None,
            action,
            enabled,
        });
    }
    list
}

/// The button for `action` on the panel of `seat` now.
pub fn button(world: &World, seat: usize, action: Action) -> Button {
    match buttons(world, seat).into_iter().find(|button| button.action == action) {
        Some(button) => button,
        None => panic!("no button does {action:?}"),
    }
}

/// Everything over the world as `seat` sees it: its panel and, on its screens,
/// the title or the pause. Its cursor is `draw_cursor`'s, at the live mouse.
pub fn draw(d: &mut DrawList, world: &World, seat: usize) {
    let team = Team::of_seat(seat);
    match world.screen {
        Screen::Title => {
            draw_title(d, world, seat);
        }
        Screen::Play | Screen::Paused => {
            draw_panel(d, world, seat);
            if world.controls[seat].aiming {
                d.rect(Rect::new(0.0, 0.0, SCREEN_W, 13.0), Color::rgba(26, 28, 44, 170)).tag("hud", 0);
                centered(d, 3.0, "Left-click the spot to throw at; right-click: cancel", GOLD);
            }
            if let Some(work) = world.controls[seat].placing {
                d.rect(Rect::new(0.0, 0.0, SCREEN_W, 13.0), Color::rgba(26, 28, 44, 170)).tag("hud", 0);
                centered(d, 3.0, &format!("Left-click: build the {} there; right: cancel", work.name()), GOLD);
            }
            if world.screen == Screen::Paused {
                d.rect(Rect::new(0.0, 0.0, SCREEN_W, VIEW_H), Color::rgba(26, 28, 44, 140)).tag("hud", 0);
                centered(d, VIEW_H / 2.0 - 8.0, "PAUSED", GOLD);
                centered(d, VIEW_H / 2.0 + 6.0, "Enter to ride on", TEXT);
            }
            if !world.seated(seat) {
                d.rect(Rect::new(0.0, 14.0, SCREEN_W, 30.0), Color::rgba(26, 28, 44, 190)).tag("hud", 0);
                centered(d, 18.0, &format!("{} HAS NO FORT HERE", team.name().to_uppercase()), GOLD);
                centered(d, 30.0, "You watch this match.", TEXT);
            } else if !world.terrain.stands(team) {
                // Out while the match goes on: the others fight it out.
                d.rect(Rect::new(0.0, 14.0, SCREEN_W, 30.0), Color::rgba(26, 28, 44, 190)).tag("hud", 0);
                centered(d, 18.0, "YOUR FORT HAS FALLEN", Color::hex(0xec6a5e));
                centered(d, 30.0, "The fight goes on without you.", TEXT);
            }
            crate::tooltips::draw(d, world, seat);
        }
        Screen::Won | Screen::Lost => {
            draw_panel(d, world, seat);
            if world.seated(seat) {
                let won = world.winner == Some(world.terrain.alliance(team));
                draw_end(d, world, won, team);
            } else {
                draw_watched_end(d, world);
            }
        }
    }
}

/// Names joined for a line: "red", "red and yellow", "red, green and yellow".
fn names(teams: &[Team]) -> String {
    let names: Vec<&str> = teams.iter().map(|team| team.name()).collect();
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// The win or the loss of `team`, over the world as it was when the match
/// ended: in a duel, the other side's fort burnt, or its own.
fn draw_end(d: &mut DrawList, world: &World, won: bool, team: Team) {
    let terrain = &world.terrain;
    let teams = terrain.teams();
    let foes: Vec<Team> = teams.iter().copied().filter(|other| terrain.foes(*other, team)).collect();
    let allies: Vec<Team> =
        teams.iter().copied().filter(|other| *other != team && !terrain.foes(*other, team)).collect();
    let winners: Vec<Team> =
        teams.iter().copied().filter(|other| world.winner == Some(terrain.alliance(*other))).collect();
    d.rect(Rect::new(0.0, 0.0, SCREEN_W, VIEW_H), Color::rgba(26, 28, 44, 150)).tag("hud", 0);
    let band = if won {
        [Color::hex(0x4a2c1c), Color::hex(0xa26a16), Color::hex(0x4a2c1c)]
    } else {
        [PANEL, Color::hex(0x5c1822), PANEL]
    };
    d.gradient(Rect::new(0.0, 70.0, SCREEN_W, 56.0), &band).tag("hud", 0);
    let (title, line) = if won {
        let title = match foes.as_slice() {
            [foe] => format!("THE {} FORT BURNS", foe.name().to_uppercase()),
            _ => "EVERY ENEMY FORT BURNS".to_string(),
        };
        let line = if allies.is_empty() {
            "The territory is yours.".to_string()
        } else {
            format!("The territory is yours and {}'s.", names(&allies))
        };
        (title, line)
    } else {
        let line = match winners.as_slice() {
            [] => "The fight goes on without you.".to_string(),
            [one] => format!("{} holds the territory.", capital(one.name())),
            many => format!("{} hold the territory.", capital(&names(many))),
        };
        ("YOUR FORT HAS FALLEN".to_string(), line)
    };
    centered(d, 82.0, &title, if won { Color::hex(0xfff0a0) } else { Color::hex(0xec6a5e) });
    centered(d, 102.0, &line, TEXT);
    centered(d, 150.0, "Click or press Enter for the title", DIM);
}

/// The end as a seat that watched sees it: who holds the territory.
fn draw_watched_end(d: &mut DrawList, world: &World) {
    let terrain = &world.terrain;
    let winners: Vec<Team> =
        terrain.teams().into_iter().filter(|team| world.winner == Some(terrain.alliance(*team))).collect();
    d.rect(Rect::new(0.0, 0.0, SCREEN_W, VIEW_H), Color::rgba(26, 28, 44, 150)).tag("hud", 0);
    d.gradient(Rect::new(0.0, 70.0, SCREEN_W, 56.0), &[PANEL, Color::hex(0x4a2c1c), PANEL]).tag("hud", 0);
    let line = match winners.as_slice() {
        [] => "No one holds the territory.".to_string(),
        [one] => format!("{} holds the territory.", capital(one.name())),
        many => format!("{} hold the territory.", capital(&names(many))),
    };
    centered(d, 82.0, "THE MATCH IS OVER", GOLD);
    centered(d, 102.0, &line, TEXT);
    centered(d, 150.0, "Click or press Enter for the title", DIM);
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| first.to_ascii_uppercase().to_string() + chars.as_str())
}

fn centered(d: &mut DrawList, y: f32, text: &str, color: Color) {
    let x = ((SCREEN_W - text.len() as f32 * 8.0) / 2.0).floor();
    d.text(vec2(x, y), text, color).tag("hud", 0);
}

/// Every control, as the title lists it: what to press, then what it does.
/// Each fits the title's two columns, `CONTROL_W` and the rest of the box.
pub const CONTROLS: [(&str, &str); 10] = [
    ("Left click, drag", "select squads; Shift adds"),
    ("Right click", "go; on a foe: attack; Shift queues"),
    ("WORKS, click", "squads build barricades and more"),
    ("Panel buttons", "recruit; click fort, shop or claim"),
    ("THROW, click", "dynamiters blast the spot"),
    ("STANCE", "idle squads hold, fight or flee"),
    ("Minimap", "click: look; right click: send"),
    ("Ctrl+digit", "keep a group; digit: select it"),
    ("Arrows, WASD", "look about, or point at an edge"),
    ("Enter", "pause"),
];

/// The left of the title's box of controls, the width of its first column,
/// and the step from one line to the next.
const CONTROLS_X: f32 = 24.0;
const CONTROL_W: f32 = 144.0;
const CONTROLS_STEP: f32 = 10.0;

/// The title's buttons of the kinds of match, one a `Mode`, in a row under
/// its name.
const MODE_Y: f32 = 62.0;
const MODE_W: f32 = 84.0;
const MODE_H: f32 = 13.0;
const MODE_GAP: f32 = 6.0;

/// Each mode's button on the title.
pub fn mode_buttons() -> impl Iterator<Item = (Mode, Rect)> {
    let n = Mode::ALL.len() as f32;
    let left = ((SCREEN_W - n * MODE_W - (n - 1.0) * MODE_GAP) / 2.0).floor();
    Mode::ALL
        .into_iter()
        .enumerate()
        .map(move |(i, mode)| (mode, Rect::new(left + i as f32 * (MODE_W + MODE_GAP), MODE_Y, MODE_W, MODE_H)))
}

/// The mode whose title button is under a canvas pixel.
pub fn mode_at(pointer: (i32, i32)) -> Option<Mode> {
    let p = vec2(pointer.0 as f32 + 0.5, pointer.1 as f32 + 0.5);
    mode_buttons().find(|(_, r)| r.contains(p)).map(|(mode, _)| mode)
}

/// The title, with the computer's level for seat 0 while it rides for a side,
/// or who rides with and against the seat (`riders_line`).
fn draw_title(d: &mut DrawList, world: &World, seat: usize) {
    let tick = world.tick;
    d.rect(Rect::new(0.0, 0.0, SCREEN_W, SCREEN_H), Color::rgba(26, 28, 44, 170)).tag("hud", 0);
    d.rect(Rect::new(0.0, VIEW_H, SCREEN_W, SCREEN_H - VIEW_H), PANEL).tag("hud", 0);
    d.rect(Rect::new(0.0, VIEW_H, SCREEN_W, 1.0), PANEL_EDGE).tag("hud", 0);
    d.gradient(
        Rect::new(0.0, 12.0, SCREEN_W, 46.0),
        &[PANEL, Color::hex(0x4a2c1c), PANEL],
    )
    .tag("hud", 0);
    centered(d, 22.0, "C L A I M   J U M P E R S", GOLD);
    centered(d, 40.0, "Hold the claims. Burn their fort.", TEXT);

    // The kinds of match, the one chosen lit, and what it is.
    let mode = world.tuning.mode;
    for (each, r) in mode_buttons() {
        let (face, label) = if each == mode { (Color::hex(0xa26a16), Color::hex(0xfff0a0)) } else { (Color::hex(0x4a2c1c), TEXT) };
        d.rect(r, face).tag("mode", each as u32);
        d.rect_outline(r, PANEL_EDGE).tag("mode", each as u32);
        let x = (r.x + (r.w - each.label().len() as f32 * 8.0) / 2.0).floor();
        d.text(vec2(x, r.y + 3.0), each.label(), label).tag("mode", each as u32);
    }
    centered(d, MODE_Y + MODE_H + 4.0, mode.about(), TEXT);

    let rows = CONTROLS.len() as f32;
    let tall = rows * CONTROLS_STEP + 34.0;
    let r = Rect::new(CONTROLS_X - 10.0, 92.0, SCREEN_W - 2.0 * (CONTROLS_X - 10.0), tall);
    d.rect(r, Color::rgba(26, 28, 44, 220)).tag("hud", 0);
    d.rect_outline(r, PANEL_EDGE).tag("hud", 0);
    for (i, (control, action)) in CONTROLS.iter().enumerate() {
        let y = r.y + 8.0 + i as f32 * CONTROLS_STEP;
        d.text(vec2(CONTROLS_X, y), *control, GOLD).tag("hud", 0);
        d.text(vec2(CONTROLS_X + CONTROL_W, y), *action, TEXT).tag("hud", 0);
    }
    let y = r.y + 12.0 + rows * CONTROLS_STEP;
    d.rect(Rect::new(r.x + 6.0, y - 4.0, r.w - 12.0, 1.0), PANEL_EDGE).tag("hud", 0);
    centered(d, y + 2.0, "Stand on a claim to take it. Claims pay.", DIM);
    // The prompt blinks, a second on and a third of one off.
    let levels = level_buttons(world, seat);
    let prompt = if levels.is_empty() { VIEW_H + 10.0 } else { VIEW_H + 6.0 };
    if tick % 80 < 60 {
        centered(d, prompt, "Click or press Enter to ride", TEXT);
    }
    if levels.is_empty() {
        centered(d, VIEW_H + 24.0, &riders_line(world, seat), DIM);
        return;
    }
    // The computer's level, the one chosen lit, the one under the pointer
    // edged.
    d.text(vec2(LEVELS_X, LEVELS_Y + 3.0), levels_label(world), DIM).tag("hud", 0);
    let chosen = world.ai.side(Team::Red).level;
    let over = level_at(world, seat, world.controls[seat].pointer);
    for (r, level) in levels {
        let (face, label) = if level == chosen {
            (Color::hex(0xa26a16), Color::hex(0xfff0a0))
        } else {
            (Color::hex(0x4a2c1c), TEXT)
        };
        d.rect(r, face).tag("hud", 0);
        d.rect_outline(r, if over == Some(level) { GOLD } else { INK }).tag("hud", 0);
        let name = level.name();
        d.text(vec2((r.x + (r.w - name.len() as f32 * 8.0) / 2.0).floor(), r.y + 3.0), name, label).tag("hud", 0);
    }
}

/// The label of the title's choice of the computer's level: red's in a duel,
/// or with red a person's, every other side the computer plays. Each is
/// `LEVELS_LABEL_W` characters, so the buttons stand in the same place.
fn levels_label(world: &World) -> &'static str {
    let others = world.terrain.teams().into_iter().any(|team| team != Team::Blue && team != Team::Red);
    if others { "Bots are" } else { "Red is a" }
}

/// The title's choice of the computer's level: its label's width in
/// characters, the left and top of the row, and a button's width and the
/// step to the next.
const LEVELS_LABEL_W: f32 = 8.0;
const LEVELS_X: f32 = 59.0;
const LEVELS_Y: f32 = VIEW_H + 20.0;
const LEVEL_W: f32 = 92.0;
const LEVEL_STEP: f32 = 98.0;

/// The buttons of the title that choose how well the computer plays, for
/// seat 0, blue's, while the computer rides for a side but blue's: none for
/// seat 1, or with the computer off on every other side.
pub fn level_buttons(world: &World, seat: usize) -> Vec<(Rect, Level)> {
    let computer = [Team::Red, Team::Green, Team::Yellow].into_iter().any(|team| world.ai.side(team).on);
    if seat != 0 || world.screen != Screen::Title || !computer {
        return Vec::new();
    }
    let x = LEVELS_X + LEVELS_LABEL_W * 8.0 + 8.0;
    Level::ALL
        .iter()
        .enumerate()
        .map(|(i, level)| (Rect::new(x + i as f32 * LEVEL_STEP, LEVELS_Y, LEVEL_W, 14.0), *level))
        .collect()
}

/// The level whose button of the title is under `pointer`, for `seat`.
pub fn level_at(world: &World, seat: usize, pointer: Option<(i32, i32)>) -> Option<Level> {
    let (x, y) = pointer?;
    let p = vec2(x as f32, y as f32);
    level_buttons(world, seat).into_iter().find(|(r, _)| r.contains(p)).map(|(_, level)| level)
}

/// Who plays red: a second player, the computer, or no one.
pub fn red_rider(world: &World) -> &'static str {
    if world.controls[Team::Red.index()].played {
        "a second player"
    } else if world.ai.side(Team::Red).on {
        "the computer"
    } else {
        "no one"
    }
}

/// The title's line under the prompt for a seat with no level to choose:
/// in a duel, blue's says who rides for red; else a seat's side, its allies
/// and its foes, or that it watches when its side is not in the mode.
fn riders_line(world: &World, seat: usize) -> String {
    let team = Team::of_seat(seat);
    let terrain = &world.terrain;
    if !world.seated(seat) {
        return format!("No {} fort here: you watch, or pick a bigger match", team.name());
    }
    if seat == 0 && terrain.teams().len() == 2 {
        return format!("You ride for blue. Red: {}", red_rider(world));
    }
    let others: Vec<Team> = terrain.teams().into_iter().filter(|other| *other != team).collect();
    let foes: Vec<Team> = others.iter().copied().filter(|other| terrain.foes(*other, team)).collect();
    let allies: Vec<Team> = others.iter().copied().filter(|other| !terrain.foes(*other, team)).collect();
    if allies.is_empty() {
        format!("You ride for {}, against {}", team.name(), names(&foes))
    } else {
        format!("You ride for {}, with {}, against {}", team.name(), names(&allies), names(&foes))
    }
}

fn draw_panel(d: &mut DrawList, world: &World, seat: usize) {
    d.rect(Rect::new(0.0, VIEW_H, SCREEN_W, SCREEN_H - VIEW_H), PANEL).tag("hud", 0);
    d.rect(Rect::new(0.0, VIEW_H, SCREEN_W, 1.0), PANEL_EDGE).tag("hud", 0);
    draw_minimap(d, world, seat);
    if !world.seated(seat) {
        // A seat that watches has nothing to select, spend or press.
        return;
    }
    draw_selection(d, world, seat);
    draw_money(d, world, seat);
    for button in buttons(world, seat) {
        let r = button.rect;
        let control = &world.controls[seat];
        let held = match button.action {
            Action::Throw => control.aiming,
            Action::Works => control.works_page,
            Action::Place { work } => control.placing == Some(work),
            _ => false,
        };
        let (face, label) = match (button.enabled, held) {
            (true, true) => (Color::hex(0xa26a16), Color::hex(0xfff0a0)),
            (true, false) => (Color::hex(0x7a4c2c), TEXT),
            (false, _) => (Color::hex(0x4a2c1c), DIM),
        };
        d.rect(r, face).tag("hud", 0);
        d.rect_outline(r, INK).tag("hud", 0);
        if let Action::Recruit { kind } = button.action {
            draw_training(d, world, seat, kind, r);
        }
        let x = (r.x + (r.w - button.label.len() as f32 * 8.0) / 2.0).floor();
        match button.icon {
            Some(icon) => {
                d.sprite(icon, vec2((r.x + r.w / 2.0).floor(), r.y + 15.0)).tag("hud", 0);
                d.text(vec2(x, r.y + 21.0), button.label.as_str(), label).tag("hud", 0);
            }
            None => {
                d.text(vec2(x, r.y + 1.0), button.label.as_str(), label).tag("hud", 0);
            }
        }
    }
}

/// Over a recruit button, the squads of its kind training for the seat's
/// side: how many, in its top right corner, and how far the first along is,
/// a bar along its top.
fn draw_training(d: &mut DrawList, world: &World, seat: usize, kind: Kind, r: Rect) {
    let team = Team::of_seat(seat);
    let training = &world.economy.training;
    let mine = || training.iter().enumerate().filter(|(_, t)| t.team == team && t.kind == kind);
    let count = mine().count();
    if count == 0 {
        return;
    }
    // The first of the kind at the head of its door, training now.
    let head = mine().find(|(i, t)| !training[..*i].iter().any(|o| o.team == team && o.hotel == t.hotel));
    if let Some((_, t)) = head {
        let done = 1.0 - t.left as f32 / t.steps.max(1) as f32;
        d.rect(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, 2.0), INK).tag("hud", 0);
        d.rect(Rect::new(r.x + 1.0, r.y + 1.0, ((r.w - 2.0) * done).ceil().max(1.0), 2.0), GOLD).tag("hud", 0);
    }
    let count = count.to_string();
    let x = r.right() - 1.0 - count.len() as f32 * 8.0;
    d.rect(Rect::new(x - 1.0, r.y + 3.0, count.len() as f32 * 8.0 + 1.0, 9.0), INK).tag("hud", 0);
    d.text(vec2(x, r.y + 4.0), count, GOLD).tag("hud", 0);
}

/// The side's money, and what its claims and fort bring in a minute.
fn draw_money(d: &mut DrawList, world: &World, seat: usize) {
    let team = Team::of_seat(seat);
    let et = &world.tuning.economy;
    let money = world.economy.money(team);
    d.text(vec2(MONEY_X, VIEW_H + 6.0), format!("${money}"), GOLD).tag("hud", 0);
    let per_minute = economy::income(&world.terrain, &world.tuning, team) * 3600 / et.pay_every.max(1);
    d.text(vec2(MONEY_X, VIEW_H + 18.0), format!("+{per_minute}"), DIM).tag("hud", 0);
    d.text(vec2(MONEY_X, VIEW_H + 28.0), "a min", DIM).tag("hud", 0);
}

fn draw_minimap(d: &mut DrawList, world: &World, seat: usize) {
    let team = Team::of_seat(seat);
    d.rect(Rect::new(MINIMAP.x - 1.0, MINIMAP.y - 1.0, MINIMAP.w + 2.0, MINIMAP.h + 1.0), INK).tag("hud", 0);
    d.sprite(world.tuning.mode.minimap(), MINIMAP.pos()).tag("hud", 0);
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
        let color = if world.controls[seat].selected.contains(&squad.id) { Color::hex(0xfff0a0) } else { squad.team.color() };
        d.rect(Rect::new(p.x.floor(), p.y.floor(), 1.0, 1.0), color).tag("hud", 0);
    }
    // Where the side's squads came under fire, or its buildings burnt: a ring
    // closing in, blinking, gold for men and red for a building, both keys of
    // the palette.
    for ping in world.combat.pings.iter().filter(|ping| ping.team == team) {
        let age = world.clock.saturating_sub(ping.start);
        if age % 20 >= 14 {
            continue;
        }
        let p = view::world_to_minimap(ping.pos);
        let r = (6.0 - (age % 40) as f32 / 10.0).floor();
        let ring = Rect::new(p.x.floor() - r, p.y.floor() - r, 2.0 * r + 1.0, 2.0 * r + 1.0);
        let color = if ping.lost { Color::hex(0xec6a5e) } else { GOLD };
        d.rect_outline(ring, color).tag("ping", 0);
    }
    let c = view::world_to_minimap(world.controls[seat].camera);
    let frame = Rect::new(c.x.floor(), c.y.floor(), (SCREEN_W / MINIMAP_SCALE).round(), (VIEW_H / MINIMAP_SCALE).round());
    d.rect_outline(frame, TEXT).tag("hud", 0);
}

fn draw_selection(d: &mut DrawList, world: &World, seat: usize) {
    let x = MINIMAP.right() + 8.0;
    let y = VIEW_H + 4.0;
    let selected: Vec<&Squad> =
        world.controls[seat].selected.iter().filter_map(|id| world.squads.iter().find(|squad| squad.id == *id)).collect();
    match selected.as_slice() {
        // The build buttons are there.
        [] if world.controls[seat].fort => {}
        // The upgrade buttons, and the shop's name, a word a line.
        [] if world.controls[seat].shop.is_some() => {
            let Some(shop) = world.controls[seat].shop else { return };
            let x = BUILD_X + 2.0 * BUILD_STEP + 2.0;
            for (i, word) in shop.name().split(' ').enumerate() {
                d.text(vec2(x, y + 4.0 + i as f32 * 10.0), word, TEXT).tag("hud", 0);
            }
        }
        // The upgrade buttons, and what the claim brings in a minute.
        [] if world.controls[seat].claim.is_some() => {
            let Some(claim) = world.controls[seat].claim.and_then(|id| world.terrain.claims.iter().find(|c| c.id == id))
            else {
                return;
            };
            let et = &world.tuning.economy;
            let pay = buildings::claim_pay(&world.terrain, claim, et.pay(claim.kind), &world.tuning.buildings);
            let x = BUILD_X + 3.0 * BUILD_STEP + 2.0;
            d.text(vec2(x, y + 14.0), format!("+{}", pay * 3600 / et.pay_every.max(1)), DIM).tag("hud", 0);
            d.text(vec2(x, y + 24.0), "/min", DIM).tag("hud", 0);
        }
        [] => {
            d.text(vec2(x, y), "Drag to select,", DIM).tag("hud", 0);
            d.text(vec2(x, y + 11.0), "right-click: go.", DIM).tag("hud", 0);
            d.text(vec2(x, y + 22.0), "Click fort: build", DIM).tag("hud", 0);
        }
        [squad] => {
            let kt = world.tuning.squads.of(squad.kind);
            d.text(vec2(x, y), squad.kind.name(), TEXT).tag("hud", 0);
            let most = world.tuning.works.supply_most;
            let men = if squad.kind.wagon() {
                format!("{}/{} hp", squad.men[0].hp.ceil(), kt.hp)
            } else {
                format!("{}/{} men", squad.men.len(), kt.men)
            };
            d.text(vec2(x, y + 11.0), men, DIM).tag("hud", 0);
            let throws = squad.kind.throws();
            let what = match (squad.orders.first(), squad.target) {
                (Some(Order::Supply { home: true, .. }), _) => &format!("loading {}/{most}", squad.load),
                (Some(Order::Supply { .. }), _) => &format!("hauling {}/{most}", squad.load),
                (None, _) if squad.kind == Kind::Supply => &format!("{}/{most} shots", squad.load),
                (Some(Order::Build { .. }), _) => "building",
                (_, Some(Target::Fort { .. })) if throws => "blasting fort",
                (_, Some(Target::Fort { .. })) => "firing at fort",
                (_, Some(Target::Building { .. })) => "burning it",
                (_, Some(_)) if throws => "throwing",
                (_, Some(_)) => "firing",
                (Some(Order::Throw { .. }), None) => "to the throw",
                (Some(Order::Attack { .. }), None) => "closing in",
                (Some(Order::Siege { .. }), None) => "to the fort",
                (Some(Order::Raze { .. }), None) => "to burn it",
                (Some(Order::Move { .. }), None) => "riding",
                (None, None) if squad.falling_back => "falling back",
                (None, None) if squad.moving && squad.path_goal.is_none() => "keeping off",
                (None, None) if squad.moving && squad.path_goal == squad.post => "to its post",
                (None, None) if squad.moving => "giving chase",
                (None, None) if squad.mend > 0 => "mustering men",
                (None, None) if taking(world, squad) => "taking claim",
                (None, None) if squad.stance == Stance::Fight => "on guard",
                (None, None) => "holding",
            };
            d.text(vec2(x, y + 22.0), what, DIM).tag("hud", 0);
            // A man a picture with his hit points under it, or the wagon's.
            let (step, bar) = if squad.kind.wagon() { (18.0, 16.0) } else { (9.0, 8.0) };
            for (i, man) in squad.men.iter().enumerate() {
                let bx = x + 92.0 + i as f32 * step;
                d.sprite(squad.kind.icon(squad.team), vec2(bx + bar / 2.0, y + 16.0)).tag("hud", 0);
                let w = (bar * man.hp / kt.hp).ceil().max(1.0);
                d.rect(Rect::new(bx, y + 20.0, bar, 2.0), INK).tag("hud", 0);
                d.rect(Rect::new(bx, y + 20.0, w, 2.0), Color::hex(0x5c9442)).tag("hud", 0);
            }
        }
        many => {
            for (i, squad) in many.iter().take(10).enumerate() {
                let bx = x + (i % 5) as f32 * 27.0;
                let by = y + (i / 5) as f32 * 18.0;
                d.rect(Rect::new(bx, by, 25.0, 16.0), Color::hex(0x4a2c1c)).tag("hud", 0);
                d.sprite(squad.kind.icon(squad.team), vec2(bx + 8.0, by + 14.0)).tag("hud", 0);
                let count = if squad.kind.wagon() { String::new() } else { squad.men.len().to_string() };
                d.text(vec2(bx + 16.0, by + 4.0), count, TEXT).tag("hud", 0);
            }
        }
    }
}

/// Whether `squad` stands on a claim its side is taking.
fn taking(world: &World, squad: &Squad) -> bool {
    let radius = world.tuning.economy.claim_radius;
    world.terrain.claims.iter().any(|claim| {
        claim.taker == Some(squad.team) && claim.progress > 0 && economy::inside(claim, squad.pos, radius)
    })
}

/// `seat`'s cursor at `pointer`, the mouse as it is now (the engine's A122),
/// not as it reached the state: in a match that is the input delay later, and
/// a cursor drawn from the state trails the hand. Which cursor, attack or
/// throw, is read from the state, as late as it is; where is not. On screen
/// pixels, over everything.
pub fn draw_cursor(d: &mut DrawList, world: &World, seat: usize, pointer: Option<(i32, i32)>) {
    let control = &world.controls[seat];
    let team = control.team;
    let Some((x, y)) = pointer else { return };
    let p = vec2(x as f32, y as f32);
    d.camera(Vec2::ZERO);
    let over_enemy = world.screen == Screen::Play
        && !control.selected.is_empty()
        && view::in_view((x, y))
        && {
            let at = view::to_world(control.camera, (x, y));
            control::foe_squad_at(&world.squads, &world.terrain, at, team).is_some()
                || control::foe_fort_at(&world.terrain, at, team).is_some()
        };
    let aiming = world.screen == Screen::Play && control.aiming && view::in_view((x, y));
    let sprite = if aiming {
        "cursor_throw"
    } else if over_enemy {
        "cursor_attack"
    } else {
        "cursor"
    };
    d.sprite(sprite, p).tag("hud", 9);
}
