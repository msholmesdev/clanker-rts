//! The tooltip of the panel button under the pointer: what it builds or
//! recruits, what that does, its cost, and why it cannot be had now, in a box
//! over the bottom of the view above the button. Every number in it comes from
//! the tuning, so it says what the game does.

use engine::prelude::*;

use crate::buildings::{self, Kind, Stage};
use crate::economy;
use crate::hud::{self, Action, Button};
use crate::improvements::{self, Improvement};
use crate::squads::{self, Team};
use crate::view::{SCREEN_W, VIEW_H};
use crate::works::{self, Blocked, Work};
use crate::{Screen, World};

// Colors of the palette, none see-through, so the box keeps to it: ink,
// wood, white, gold, sage_light and red_light.
const INK: Color = Color::hex(0x1a1c2c);
const EDGE: Color = Color::hex(0x7a4c2c);
const TEXT: Color = Color::hex(0xf4f0e4);
const GOLD: Color = Color::hex(0xf2c23e);
const GOOD: Color = Color::hex(0x98a466);
const BAD: Color = Color::hex(0xec6a5e);

/// The step from one line to the next, and the padding inside the box.
const LINE: f32 = 10.0;
const PAD: f32 = 4.0;

/// Whether the status line says it can be had, it is on its way, or what
/// stands in the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ready,
    Busy,
    Blocked,
}

impl Tone {
    fn color(self) -> Color {
        match self {
            Tone::Ready => GOOD,
            Tone::Busy => GOLD,
            Tone::Blocked => BAD,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tooltip {
    /// The button it is for.
    pub rect: Rect,
    pub title: String,
    /// What it costs, on the title's line.
    pub cost: Option<u32>,
    /// What it does.
    pub lines: Vec<String>,
    /// Whether it can be had now, and if not, why.
    pub status: Option<(String, Tone)>,
}

impl Tooltip {
    /// Every line as drawn, the title's with its cost.
    pub fn text(&self) -> Vec<String> {
        let mut text = vec![match self.cost {
            Some(cost) => format!("{}  ${cost}", self.title),
            None => self.title.clone(),
        }];
        text.extend(self.lines.iter().cloned());
        text.extend(self.status.iter().map(|(line, _)| line.clone()));
        text
    }

    /// The box, above the button, inside the canvas.
    pub fn frame(&self) -> Rect {
        let columns = self.text().iter().map(String::len).max().unwrap_or(0);
        let w = columns as f32 * 8.0 + 2.0 * PAD;
        let h = self.text().len() as f32 * LINE - 2.0 + 2.0 * PAD;
        let x = (self.rect.x + self.rect.w / 2.0 - w / 2.0).floor().clamp(1.0, SCREEN_W - 1.0 - w);
        Rect::new(x, VIEW_H - 2.0 - h, w, h)
    }
}

/// The tooltip of the button of `seat`'s panel under its pointer, while the
/// match is played and no box is being dragged.
pub fn tooltip(world: &World, seat: usize) -> Option<Tooltip> {
    let control = &world.controls[seat];
    if world.screen != Screen::Play || control.drag.is_some() {
        return None;
    }
    let pointer = control.pointer?;
    let button = hud::buttons(world, seat).into_iter().find(|button| button.contains(pointer))?;
    Some(of(world, seat, &button))
}

/// The tooltip of `button`, of `seat`'s panel.
pub fn of(world: &World, seat: usize, button: &Button) -> Tooltip {
    let (title, cost, lines, status) = match button.action {
        Action::Recruit { kind } => recruit(world, seat, kind),
        Action::Build { building } => build(world, seat, building),
        Action::Upgrade { kind } => upgrade(world, seat, kind),
        Action::Improve { improvement } => improve(world, seat, improvement),
        Action::Stop => order("Stop", "Drop every order; stay put.", button.enabled),
        Action::Throw => order("Throw TNT", "Then left-click the spot.", button.enabled),
        Action::Stance => order("Stance", "Hold: stay. Fight: chase. Flee.", button.enabled),
        Action::Works => {
            let lines = vec!["Squads build in the field:".to_string(), "barricades and more.".to_string()];
            ("Works".to_string(), None, lines, None)
        }
        Action::Place { work } => place(world, seat, work),
        Action::Site { .. } => (String::new(), None, Vec::new(), None),
    };
    Tooltip { rect: button.rect, title, cost, lines, status }
}

type Parts = (String, Option<u32>, Vec<String>, Option<(String, Tone)>);

fn order(title: &str, line: &str, enabled: bool) -> Parts {
    let status = (!enabled).then(|| {
        let need = if title == "Throw TNT" { "Select dynamiters" } else { "Select a squad" };
        (need.to_string(), Tone::Blocked)
    });
    (title.to_string(), None, vec![line.to_string()], status)
}

/// What a kind of squad is, in a line.
fn blurb(kind: squads::Kind) -> &'static str {
    match kind {
        squads::Kind::Pistolero => "Quick; fights up close.",
        squads::Kind::Rifleman => "Slow; shoots from far off.",
        squads::Kind::Dynamiter => "Throws TNT; breaks forts.",
        squads::Kind::Gunner => "Wagon; fires on the move.",
        squads::Kind::Gatling => "Wagon; slow, mows men down.",
        squads::Kind::Supply => "Wagon; hauls shots to towers:",
    }
}

fn recruit(world: &World, seat: usize, kind: squads::Kind) -> Parts {
    let team = Team::of_seat(seat);
    let kt = world.tuning.squads.of(kind);
    let cost = buildings::recruit_cost(world, team, kind);
    let body = if kind.wagon() { format!("{} hp", kt.hp) } else { format!("{} men, {} hp each", kt.men, kt.hp) };
    let lines = if kind.armed() {
        vec![blurb(kind).to_string(), format!("{body}, range {}", kt.range)]
    } else {
        let wt = &world.tuning.works;
        vec![
            blurb(kind).to_string(),
            "right-click your tower.".to_string(),
            format!("{body}; {} shots, ${} each.", wt.supply_most, wt.round_cost),
        ]
    };
    let missing = buildings::missing(&world.terrain, team, kind);
    let money = world.economy.money(team);
    let status = if !missing.is_empty() {
        let names: Vec<&str> = missing.iter().map(|kind| kind.name()).collect();
        Some((format!("Needs the {}", names.join(" and ")), Tone::Blocked))
    } else if money < cost {
        Some((format!("Need ${} more", cost - money), Tone::Blocked))
    } else {
        let hotel = world.controls[seat].claim.filter(|claim| buildings::hotel(&world.terrain, team, *claim).is_some());
        let door = if hotel.is_some() { "hotel" } else { "gate" };
        if economy::queued(&world.economy, team, hotel) >= economy::QUEUE {
            Some((format!("The {door} has {} waiting", economy::QUEUE), Tone::Blocked))
        } else {
            let seconds = buildings::train_steps(world, team, kind).div_ceil(60);
            Some((format!("Click: trains {seconds} s at the {door}"), Tone::Ready))
        }
    };
    (kind.name().to_string(), Some(cost), lines, status)
}

/// What a building or an upgrade does, a line or two, from the tuning.
fn does(world: &World, kind: Kind) -> Vec<String> {
    let bt = &world.tuning.buildings;
    let lines: &[&str] = match kind {
        Kind::Gunsmith => &["Unlocks riflemen.", "With the livery: the Gatling."],
        Kind::PowderHouse => &["Unlocks dynamiters.", "Blows up if it burns."],
        Kind::Livery => &["Unlocks the gun wagon.", "With the gunsmith: the Gatling."],
        Kind::Saloon => {
            let cheaper = ((1.0 - bt.saloon_cost) * 100.0).round();
            let mend = (bt.saloon_mend * 100.0).round();
            let train = (bt.saloon_train * 100.0).round();
            return vec![
                format!("Recruits cost {cheaper}% less"),
                format!("and train in {train}% the time."),
                format!("Men come back in {mend}% the time."),
            ];
        }
        Kind::Mill => return vec![format!("The claim pays x{} as much.", bt.mill_pay)],
        Kind::Stockade => {
            let cut = (bt.stockade_cover * 100.0).round();
            return vec![format!("Shots at your men here: -{cut}%."), "The claim can't be taken.".to_string()];
        }
        Kind::Hotel => &["Recruit here, as at the gate:", "select the claim, then recruit.", "Men come back by it, too."],
        Kind::Tower => &["A lookout's rifle on posts."],
    };
    lines.iter().map(|line| line.to_string()).collect()
}

/// The status of a lot that is free, by the money.
fn affordable(world: &World, seat: usize, kind: Kind, verb: &str) -> (String, Tone) {
    let team = Team::of_seat(seat);
    let cost = world.tuning.buildings.cost(kind);
    let money = world.economy.money(team);
    if world.terrain.fort(team).hp <= 0.0 {
        ("The fort has fallen".to_string(), Tone::Blocked)
    } else if money < cost {
        (format!("Need ${} more", cost - money), Tone::Blocked)
    } else {
        let seconds = world.tuning.buildings.build_steps.div_ceil(60);
        (format!("Click: {verb}, {seconds} s to go up"), Tone::Ready)
    }
}

fn rising(world: &World, left: u32) -> (String, Tone) {
    let bt = &world.tuning.buildings;
    let done = 100 - left * 100 / bt.build_steps.max(1);
    (format!("Going up: {done}%, {} s left", left.div_ceil(60)), Tone::Busy)
}

fn build(world: &World, seat: usize, kind: Kind) -> Parts {
    let team = Team::of_seat(seat);
    let cost = world.tuning.buildings.cost(kind);
    let status = buildings::of(&world.terrain, team, kind).map(|building| match building.stage {
        Stage::Lot => affordable(world, seat, kind, "build"),
        Stage::Ruin => affordable(world, seat, kind, "build again"),
        Stage::Rising { left } => rising(world, left),
        Stage::Standing => ("Standing: click it for upgrades".to_string(), Tone::Ready),
    });
    (capital(kind.name()), Some(cost), does(world, kind), status)
}

fn upgrade(world: &World, seat: usize, kind: Kind) -> Parts {
    let team = Team::of_seat(seat);
    let bt = &world.tuning.buildings;
    let cost = bt.cost(kind);
    let mut lines = does(world, kind);
    lines.push("One a claim; burns if it's lost.".to_string());
    let status = world.controls[seat].claim.and_then(|claim| {
        let lot = buildings::lot_of(&world.terrain, claim, team)?;
        let left = buildings::hold_left(&world.terrain, team, claim, bt).unwrap_or(0);
        Some(match lot.stage {
            Stage::Lot | Stage::Ruin if left > 0 => (format!("Hold the claim {} s more", left.div_ceil(60)), Tone::Blocked),
            Stage::Lot | Stage::Ruin => affordable(world, seat, kind, "build"),
            _ if lot.kind != kind => (format!("The claim has a {}", lot.kind.name()), Tone::Blocked),
            Stage::Rising { left } => rising(world, left),
            Stage::Standing => ("Standing".to_string(), Tone::Ready),
        })
    });
    (capital(kind.name()), Some(cost), lines, status)
}

fn improve(world: &World, seat: usize, improvement: Improvement) -> Parts {
    let team = Team::of_seat(seat);
    let it = &world.tuning.improvements;
    let cost = it.cost(improvement);
    let mut lines = improvement.does(it);
    lines.push(format!("Lost if the {} burns.", improvement.shop().name()));
    let money = world.economy.money(team);
    let status = match improvements::left(&world.terrain, team, improvement) {
        Some(0) => ("Bought".to_string(), Tone::Ready),
        Some(left) => {
            let done = 100 - left * 100 / it.order_steps.max(1);
            (format!("On its way: {done}%, {} s left", left.div_ceil(60)), Tone::Busy)
        }
        None if world.terrain.fort(team).hp <= 0.0 => ("The fort has fallen".to_string(), Tone::Blocked),
        None if money < cost => (format!("Need ${} more", cost - money), Tone::Blocked),
        None => (format!("Click: buy, {} s to come", it.order_steps.div_ceil(60)), Tone::Ready),
    };
    (capital(improvement.name()), Some(cost), lines, Some(status))
}

/// What a work does, a line or two, from the tuning.
fn work_does(world: &World, work: Work) -> Vec<String> {
    let wt = &world.tuning.works;
    let ct = &world.tuning.cover;
    match work {
        Work::Barricade => vec![
            format!("{} pieces of cover: -{}%", wt.barricade_pieces, (ct.barricade * 100.0).round()),
            "to shots at men behind it.".to_string(),
            "Any squad on foot builds it.".to_string(),
        ],
        Work::Charge => vec![
            "Buried TNT, hidden from the foe:".to_string(),
            format!("blows when he comes within {}.", wt.charge_trigger),
            format!("Dynamiters dig it; {} at most.", wt.charges_most),
        ],
        Work::Tower => vec![
            format!("A rifle on posts: range {},", wt.tower_range),
            format!("{} shots, then silent until a", wt.tower_shots),
            "supply wagon brings more.".to_string(),
        ],
    }
}

fn place(world: &World, seat: usize, work: Work) -> Parts {
    let team = Team::of_seat(seat);
    let cost = world.tuning.works.cost(work);
    let selected = &world.controls[seat].selected;
    let status = match works::can_place(world, team, work, selected) {
        Err(Blocked::Fallen) => ("The fort has fallen".to_string(), Tone::Blocked),
        Err(Blocked::Builders) if work == Work::Charge => ("Select dynamiters".to_string(), Tone::Blocked),
        Err(Blocked::Builders) => ("Select a squad on foot".to_string(), Tone::Blocked),
        Err(Blocked::Needs(need)) => (format!("Needs the {}", need.name()), Tone::Blocked),
        Err(Blocked::Most) => (format!("{} buried already", world.tuning.works.charges_most), Tone::Blocked),
        Err(Blocked::Money(short)) => (format!("Need ${short} more"), Tone::Blocked),
        Ok(()) => {
            let seconds = world.tuning.works.steps(work).div_ceil(60);
            (format!("Click, then the spot: {seconds} s"), Tone::Ready)
        }
    };
    (capital(work.name()), Some(cost), work_does(world, work), Some(status))
}

fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| first.to_ascii_uppercase().to_string() + chars.as_str())
}

/// The tooltip under `seat`'s pointer, if any, over everything but the
/// pointer.
pub fn draw(d: &mut DrawList, world: &World, seat: usize) {
    let team = Team::of_seat(seat);
    let Some(tip) = tooltip(world, seat) else { return };
    let frame = tip.frame();
    d.rect(frame, INK).tag("tooltip", 0);
    d.rect_outline(frame, EDGE).tag("tooltip", 0);
    // A notch down to the button it is for.
    let notch = (tip.rect.x + tip.rect.w / 2.0).floor().clamp(frame.x + 2.0, frame.right() - 3.0);
    d.rect(Rect::new(notch, frame.bottom(), 1.0, VIEW_H + 1.0 - frame.bottom()), EDGE).tag("tooltip", 0);
    let x = frame.x + PAD;
    let mut y = frame.y + PAD;
    d.text(vec2(x, y), tip.title.as_str(), GOLD).tag("tooltip", 0);
    if let Some(cost) = tip.cost {
        let at = x + (tip.title.len() + 2) as f32 * 8.0;
        let short = world.economy.money(team) < cost;
        d.text(vec2(at, y), format!("${cost}"), if short { BAD } else { TEXT }).tag("tooltip", 0);
    }
    for line in &tip.lines {
        y += LINE;
        d.text(vec2(x, y), line.as_str(), TEXT).tag("tooltip", 0);
    }
    if let Some((line, tone)) = &tip.status {
        y += LINE;
        d.text(vec2(x, y), line.as_str(), tone.color()).tag("tooltip", 0);
    }
}
