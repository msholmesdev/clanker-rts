//! A player's hand: the pointer, what is selected, the groups, the box being
//! dragged, and the orders the mouse gives. There is a `Control` a seat, seat 0
//! blue's and seat 1 red's, each with its own camera and its own previous
//! input; a seat selects and orders only its side's squads, and attacks the
//! other's. What follows is said for blue; red's is the same, the sides the
//! other way.
//!
//! Left click or drag a box to select, Shift to add. Right-click to move, or on
//! an enemy squad or the enemy's fort to attack, Shift to queue: dynamiters
//! attack by throwing. Ctrl and a digit keep the selection as a group, the
//! digit alone selects it again, Shift and the digit add it. The minimap moves
//! the view with the left button and orders a move with the right.
//!
//! A click on blue's fort or one of its lots selects the fort, and the panel
//! shows what can be built there; a click on a shop of blue's standing there
//! selects the shop, and the panel shows the upgrades it sells; a click on a claim blue holds, in its ring,
//! on its building or its lot, selects the claim, and the panel shows its
//! upgrades. With a claim selected whose hotel stands, recruits come out of
//! the hotel.
//!
//! The panel's Throw button aims a throw: the next left click in the view sends
//! the selected dynamiters to throw at that spot, Shift to queue, and a right
//! click puts the throw away.
//!
//! The WORKS button turns the recruit row to the works' page, and a work's
//! button there places it as a throw is aimed: the next left click in the view
//! is its site, which the selected squads that build it go to build, Shift to
//! queue. A right click on a site of the side sends the selected squads to
//! build it.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings::{self, Stage};
use crate::hud::{Action, Button};
use crate::squads::{Kind, Order, Squad, Team};
use crate::stances::Stance;
use crate::economy;
use crate::terrain::{Claim, Terrain};
use crate::tnt;
use crate::view::{self, ViewTuning};
use crate::works::{self, Work, Works};
use crate::Event;

/// A drag shorter than this on both axes is a click.
const CLICK: f32 = 3.0;
/// Pixels between the spots squads ordered together are sent to.
const SPREAD: f32 = 20.0;
/// Steps the spot of an order shows.
const MARKER_FOR: u32 = 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub pos: Vec2,
    pub attack: bool,
    pub until: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Control {
    /// The side this seat plays.
    pub team: Team,
    /// The input of the last step, for `newly_pressed`.
    pub prev: Input,
    /// Whether this seat has given any input: a button, a key or the pointer
    /// over the window. Red's computer gives way to a person in seat 1 then.
    pub played: bool,
    /// The world point at the view's top-left.
    pub camera: Vec2,
    /// The pointer of the last step, for drawing it.
    pub pointer: Option<(i32, i32)>,
    /// Ids of the side's squads, in the order they were selected.
    pub selected: Vec<u32>,
    /// Ten groups, by digit.
    pub groups: Vec<Vec<u32>>,
    /// Where a left drag in the view began, in the world.
    pub drag: Option<Vec2>,
    /// Whether the left button went down on the minimap and is held.
    pub minimap_held: bool,
    pub marker: Option<Marker>,
    /// Whether a throw is being aimed: the next left click in the view is it.
    pub aiming: bool,
    /// Whether the side's fort is selected, and no squad.
    #[serde(default)]
    pub fort: bool,
    /// The claim of the side's selected, and no squad, by id.
    #[serde(default)]
    pub claim: Option<u32>,
    /// The shop of the side's selected, standing by its fort, and no squad.
    #[serde(default)]
    pub shop: Option<buildings::Kind>,
    /// Whether the panel's recruit row shows the works' page.
    #[serde(default)]
    pub works_page: bool,
    /// The work being placed: the next left click in the view is its site.
    #[serde(default)]
    pub placing: Option<Work>,
}

impl Control {
    pub fn new(team: Team, camera: Vec2) -> Control {
        Control {
            team,
            prev: Input::NONE,
            played: false,
            camera: view::clamp_camera(camera),
            pointer: None,
            selected: Vec::new(),
            groups: vec![Vec::new(); 10],
            drag: None,
            minimap_held: false,
            marker: None,
            aiming: false,
            fort: false,
            claim: None,
            shop: None,
            works_page: false,
            placing: None,
        }
    }

    /// The world point under the pointer, if it is over the view.
    pub fn pointer_world(&self) -> Option<Vec2> {
        let pointer = self.pointer?;
        view::in_view(pointer).then(|| view::to_world(self.camera, pointer))
    }
}

/// The topmost squad of `team` with a man under `p`.
pub fn squad_at(squads: &[Squad], p: Vec2, team: Team) -> Option<u32> {
    squads.iter().rev().find(|squad| squad.team == team && squad.hit_by(p)).map(|squad| squad.id)
}

/// The team whose standing fort is under `p`, if it is `team`'s.
pub fn fort_at(terrain: &Terrain, p: Vec2, team: Team) -> Option<Team> {
    terrain.forts.iter().find(|fort| fort.team == team && fort.hp > 0.0 && fort.rect().contains(p)).map(|fort| fort.team)
}

/// Whether `p` is on `team`'s standing fort or one of its lots.
pub fn base_at(terrain: &Terrain, p: Vec2, team: Team) -> bool {
    fort_at(terrain, p, team).is_some()
        || terrain.buildings.iter().any(|b| buildings::by_fort(b) && b.team == team && b.rect().contains(p))
}

/// The kind of `team`'s shop standing by its fort under `p`: on its lot or
/// the building over it.
pub fn shop_at(terrain: &Terrain, p: Vec2, team: Team) -> Option<buildings::Kind> {
    terrain
        .buildings
        .iter()
        .filter(|b| buildings::by_fort(b) && b.team == team && b.stage == Stage::Standing)
        .find(|b| {
            let r = b.rect();
            Rect::new(r.x, r.y - 16.0, r.w, r.h + 16.0).contains(p)
        })
        .map(|b| b.kind)
}

/// The claim `team` holds under `p`: in its ring, on its building or on its
/// lot.
pub fn claim_at(terrain: &Terrain, p: Vec2, team: Team, radius: f32) -> Option<u32> {
    let on = |claim: &&Claim| {
        // Its building stands at the back of its ring, up to 40 over it.
        let building = Rect::new(claim.pos.x - 16.0, claim.pos.y - 40.0, 32.0, 32.0);
        economy::inside(claim, p, radius)
            || building.contains(p)
            || terrain.buildings.iter().any(|b| b.claim == Some(claim.id) && b.rect().contains(p))
    };
    terrain.claims.iter().filter(|claim| claim.owner == Some(team)).find(on).map(|claim| claim.id)
}

/// The tower standing of `team` or an ally under `p`: on its posts or its
/// platform over them.
pub fn tower_at(terrain: &Terrain, p: Vec2, team: Team) -> Option<u32> {
    terrain
        .buildings
        .iter()
        .filter(|b| b.kind.field() && b.stage == Stage::Standing && !terrain.foes(b.team, team))
        .find(|b| {
            let r = b.rect();
            Rect::new(r.x - 6.0, r.y - 34.0, r.w + 12.0, r.h + 34.0).contains(p)
        })
        .map(|b| b.id)
}

/// The building of a foe of `team` up under `p`, standing or going up.
pub fn building_at(terrain: &Terrain, p: Vec2, team: Team) -> Option<u32> {
    terrain.buildings.iter().find(|b| terrain.foes(b.team, team) && b.up() && b.rect().contains(p)).map(|b| b.id)
}

/// The topmost squad of a foe of `team` under `p`.
pub fn foe_squad_at(squads: &[Squad], terrain: &Terrain, p: Vec2, team: Team) -> Option<u32> {
    squads.iter().rev().find(|squad| terrain.foes(squad.team, team) && squad.hit_by(p)).map(|squad| squad.id)
}

/// The foe of `team` whose standing fort is under `p`.
pub fn foe_fort_at(terrain: &Terrain, p: Vec2, team: Team) -> Option<Team> {
    terrain.foe_forts(team).find(|fort| fort.rect().contains(p)).map(|fort| fort.team)
}

/// The spots `n` squads of `team` ordered to `p` together go to: `p`, then
/// the places round it, nearest first, red's the twins of blue's.
pub fn spread(p: Vec2, n: usize, team: Team, terrain: &Terrain) -> Vec<Vec2> {
    const AROUND: [(f32, f32); 9] =
        [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)];
    (0..n)
        .map(|i| {
            let (x, y) = AROUND[i % AROUND.len()];
            let ring = (i / AROUND.len() + 1) as f32;
            terrain.nearest_open(p + vec2(x, y) * SPREAD * ring * team.sign())
        })
        .collect()
}

/// Closer than this, two squads' spots are one.
pub const TAKEN: f32 = 12.0;

/// Whether a squad of `team`, but those in `but`, stands within `TAKEN` of `p`,
/// holds its post there or is walking there.
pub fn taken(squads: &[Squad], team: Team, p: Vec2, but: &[u32]) -> bool {
    squads.iter().filter(|squad| squad.team == team && !but.contains(&squad.id)).any(|squad| {
        squad.pos.distance(p) < TAKEN
            || squad.post.is_some_and(|post| post.distance(p) < TAKEN)
            || squad.orders.iter().any(|order| matches!(order, Order::Move { to } if to.distance(p) < TAKEN))
    })
}

/// `n` spots about `p` for squads of `team`, `spread`'s in their order, but
/// those another squad of its side (not of `but`) stands on, holds or is
/// walking to: so squads sent to one spot at different times do not stand on
/// each other. When too few are free, the nearest taken ones make up the rest.
pub fn free_spread(p: Vec2, n: usize, team: Team, terrain: &Terrain, squads: &[Squad], but: &[u32]) -> Vec<Vec2> {
    let spots = spread(p, n + 2 * 9, team, terrain);
    let mut free: Vec<Vec2> = spots.iter().copied().filter(|spot| !taken(squads, team, *spot, but)).take(n).collect();
    let short = n - free.len();
    free.extend(spots.iter().copied().take(short));
    free
}

/// A seat's input of a step made into selection, orders and the camera. A
/// panel button pressed is returned, for the world to do: `buttons` are the
/// seat's panel's, `radius` a claim's ring's. The input is pressed against
/// the control's previous one, which the world sets after the step.
#[allow(clippy::too_many_arguments)]
pub fn step(
    control: &mut Control,
    squads: &mut [Squad],
    terrain: &Terrain,
    works: &Works,
    buttons: &[Button],
    input: &Input,
    tick: u32,
    tuning: &ViewTuning,
    radius: f32,
    events: &mut Vec<Event>,
) -> Option<Action> {
    let mut action = None;
    let prev = control.prev;
    let pressed = input.newly_pressed(&prev);
    control.pointer = input.pointer;
    control.camera = view::step_camera(control.camera, input, tuning);
    if control.marker.as_ref().is_some_and(|marker| marker.until <= tick) {
        control.marker = None;
    }
    let pointer = input.pointer;
    let world = control.pointer_world();

    // The left button: a box or a click in the view, the minimap, a button.
    if pressed.mouse_left
        && let Some(p) = pointer
    {
        if let Some(at) = world
            && control.aiming
        {
            control.aiming = false;
            throw(control, squads, at, input.shift, tick, events);
        } else if let Some(at) = world
            && let Some(work) = control.placing.take()
        {
            // The world places it, with the money.
            let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
            action = Some(Action::Site { work, x, y, queue: input.shift });
            control.marker = Some(Marker { pos: at, attack: false, until: tick + MARKER_FOR });
        } else if let Some(at) = world {
            control.drag = Some(at);
        } else if let Some(at) = view::minimap_to_world(p) {
            control.minimap_held = true;
            control.camera = view::centered_on(at);
        } else if let Some(button) = buttons.iter().find(|b| b.enabled && b.contains(p)) {
            action = Some(button.action);
        }
    } else if input.mouse_left
        && control.minimap_held
        && let Some(at) = pointer.and_then(view::minimap_to_world)
    {
        control.camera = view::centered_on(at);
    }
    if !input.mouse_left && prev.mouse_left {
        control.minimap_held = false;
        if let Some(start) = control.drag.take() {
            // A pointer that left the view ends the box at the view's edge.
            let end = match pointer {
                Some(p) => view::to_world(control.camera, (p.0, p.1.min(view::VIEW_H as i32 - 1))),
                None => start,
            };
            select(control, squads, terrain, start, end, input.shift, radius);
        }
    }

    // The right button: an order, in the view or on the minimap, or the throw
    // being aimed put away.
    if pressed.mouse_right && (control.aiming || control.placing.is_some()) {
        control.aiming = false;
        control.placing = None;
    } else if pressed.mouse_right
        && let Some(p) = pointer
    {
        let at = world.or_else(|| view::minimap_to_world(p));
        if let Some(at) = at {
            order(control, squads, terrain, works, at, input.shift, tick, events);
        }
    }

    // The digits: Ctrl keeps a group, Shift adds one, alone selects one.
    let digits = pressed.digits();
    for (n, _) in digits.iter().enumerate().filter(|(_, down)| **down) {
        if input.ctrl {
            control.groups[n] = control.selected.clone();
        } else if input.shift {
            for id in control.groups[n].clone() {
                if !control.selected.contains(&id) {
                    control.selected.push(id);
                }
            }
        } else {
            control.selected = control.groups[n].clone();
        }
        if !input.ctrl {
            control.fort = false;
            control.claim = None;
            control.shop = None;
        }
    }
    prune(control, squads);
    prune_claim(control, terrain);
    action
}

/// The squads selected by a click at `start` or a box from `start` to `end`;
/// a click on no squad but a shop of the side's standing selects the shop, on
/// its fort or a lot of its the fort, and on a claim of its, the claim.
fn select(control: &mut Control, squads: &[Squad], terrain: &Terrain, start: Vec2, end: Vec2, add: bool, radius: f32) {
    let team = control.team;
    let click = (end.x - start.x).abs() < CLICK && (end.y - start.y).abs() < CLICK;
    let nobody = squad_at(squads, end, team).is_none();
    if click && nobody && let Some(shop) = shop_at(terrain, end, team) {
        control.selected.clear();
        control.fort = false;
        control.claim = None;
        control.shop = Some(shop);
        return;
    }
    if click && nobody && base_at(terrain, end, team) {
        control.selected.clear();
        control.fort = true;
        control.claim = None;
        control.shop = None;
        return;
    }
    if click && nobody && let Some(claim) = claim_at(terrain, end, team, radius) {
        control.selected.clear();
        control.fort = false;
        control.claim = Some(claim);
        control.shop = None;
        return;
    }
    control.fort = false;
    control.claim = None;
    control.shop = None;
    let picked: Vec<u32> = if click {
        squad_at(squads, end, team).into_iter().collect()
    } else {
        let rect = Rect::new(
            start.x.min(end.x),
            start.y.min(end.y),
            (end.x - start.x).abs(),
            (end.y - start.y).abs(),
        );
        squads
            .iter()
            .filter(|squad| squad.team == team && squad.men.iter().any(|man| rect.contains(man.pos)))
            .map(|squad| squad.id)
            .collect()
    };
    if !add {
        control.selected = picked;
    } else if picked.len() == 1 && control.selected.contains(&picked[0]) {
        // Shift and a click on a selected squad takes it out.
        control.selected.retain(|id| *id != picked[0]);
    } else {
        for id in picked {
            if !control.selected.contains(&id) {
                control.selected.push(id);
            }
        }
    }
}

/// The site of `team`'s under `p`: within a few pixels of its pegs' line.
pub fn site_at(works: &Works, p: Vec2, team: Team) -> Option<u32> {
    works.sites.iter().find(|site| site.team == team && site.at.distance(p) <= SITE_PICK).map(|site| site.id)
}

/// Pixels from a site's middle a right click finds it.
const SITE_PICK: f32 = 12.0;

/// The selected squads ordered to `at`: an attack on the enemy squad there, or
/// on the enemy's fort or one of its buildings, or for those that build it, to
/// build a site of the side's there, or a move, spread round it.
#[allow(clippy::too_many_arguments)]
fn order(
    control: &mut Control,
    squads: &mut [Squad],
    terrain: &Terrain,
    works: &Works,
    at: Vec2,
    queue: bool,
    tick: u32,
    events: &mut Vec<Event>,
) {
    let chosen: Vec<usize> =
        control.selected.iter().filter_map(|id| squads.iter().position(|squad| squad.id == *id)).collect();
    if chosen.is_empty() {
        return;
    }
    let enemy = foe_squad_at(squads, terrain, at, control.team);
    let fort = foe_fort_at(terrain, at, control.team);
    let building = building_at(terrain, at, control.team);
    let attack = enemy.is_some() || fort.is_some() || building.is_some();
    // A site of the side's, built by those that build it, or a tower of its
    // alliance, which its supply wagons haul to; the rest move.
    let site = if attack { None } else { site_at(works, at, control.team) };
    let tower = if attack || site.is_some() { None } else { tower_at(terrain, at, control.team) };
    let mut chosen = chosen;
    if let Some(tower) = tower {
        let (haul, rest): (Vec<usize>, Vec<usize>) = chosen.iter().partition(|&&i| squads[i].kind == Kind::Supply);
        for &i in &haul {
            let home = squads[i].load == 0;
            squads[i].order(Order::Supply { building: tower, home }, queue);
        }
        if !haul.is_empty() {
            chosen = rest;
            if chosen.is_empty() {
                control.marker = Some(Marker { pos: at, attack: false, until: tick + MARKER_FOR });
                events.push(Event::Ordered { squads: haul.len() as u32, attack: false });
                return;
            }
        }
    }
    if let Some(site) = site.and_then(|id| works.sites.iter().find(|s| s.id == id)) {
        let (build, rest): (Vec<usize>, Vec<usize>) = chosen.iter().partition(|&&i| site.work.built_by(squads[i].kind));
        for &i in &build {
            squads[i].order(Order::Build { site: site.id }, queue);
        }
        chosen = rest;
        if chosen.is_empty() {
            control.marker = Some(Marker { pos: site.at, attack: false, until: tick + MARKER_FOR });
            events.push(Event::Ordered { squads: build.len() as u32, attack: false });
            return;
        }
    }
    match (enemy, fort, building) {
        (Some(target), _, _) => {
            for &i in &chosen {
                squads[i].order(Order::Attack { squad: target }, queue);
            }
        }
        (None, Some(team), _) => {
            for &i in &chosen {
                squads[i].order(Order::Siege { fort: team }, queue);
            }
        }
        (None, None, Some(id)) => {
            for &i in &chosen {
                squads[i].order(Order::Raze { building: id }, queue);
            }
        }
        (None, None, None) => {
            let ids: Vec<u32> = chosen.iter().map(|&i| squads[i].id).collect();
            let spots = free_spread(at, chosen.len(), control.team, terrain, squads, &ids);
            for (&i, to) in chosen.iter().zip(spots) {
                squads[i].order(Order::Move { to }, queue);
            }
        }
    }
    control.marker = Some(Marker { pos: at, attack, until: tick + MARKER_FOR });
    events.push(Event::Ordered { squads: chosen.len() as u32, attack });
}

/// The selected dynamiters sent to throw at `at`, each man once.
fn throw(control: &mut Control, squads: &mut [Squad], at: Vec2, queue: bool, tick: u32, events: &mut Vec<Event>) {
    let mut n = 0;
    for squad in squads.iter_mut().filter(|squad| squad.kind.throws() && control.selected.contains(&squad.id)) {
        let left = squad.men.len() as u32;
        squad.order(Order::Throw { at, left }, queue);
        n += 1;
    }
    if n > 0 {
        control.marker = Some(Marker { pos: at, attack: true, until: tick + MARKER_FOR });
        events.push(Event::Ordered { squads: n, attack: true });
    }
}

/// Whether a dynamiter squad is selected, so a throw can be aimed.
pub fn can_throw(control: &Control, squads: &[Squad]) -> bool {
    squads.iter().any(|squad| squad.kind.throws() && control.selected.contains(&squad.id))
}

/// The Stop button: the selected squads drop their orders, and a throw being
/// aimed is put away.
pub fn stop(control: &mut Control, squads: &mut [Squad]) {
    control.aiming = false;
    control.placing = None;
    for squad in squads.iter_mut().filter(|squad| control.selected.contains(&squad.id)) {
        squad.stop();
    }
}

/// The stance of the selected squads, the first one's: none with none selected.
pub fn stance(control: &Control, squads: &[Squad]) -> Option<Stance> {
    control.selected.iter().find_map(|id| squads.iter().find(|squad| squad.id == *id)).map(|squad| squad.stance)
}

/// Turns the selected squads to the stance after the first one's.
pub fn turn_stance(control: &Control, squads: &mut [Squad]) {
    let Some(next) = stance(control, squads).map(Stance::next) else { return };
    for squad in squads.iter_mut().filter(|squad| control.selected.contains(&squad.id)) {
        squad.stance = next;
        squad.falling_back = false;
    }
}

/// Drops the shop selected when it no longer stands.
pub fn prune_shop(control: &mut Control, terrain: &Terrain) {
    if let Some(kind) = control.shop
        && !buildings::standing(terrain, control.team, kind)
    {
        control.shop = None;
    }
}

/// Drops the claim selected when the side no longer holds it.
pub fn prune_claim(control: &mut Control, terrain: &Terrain) {
    if let Some(id) = control.claim
        && !terrain.claims.iter().any(|claim| claim.id == id && claim.owner == Some(control.team))
    {
        control.claim = None;
    }
}

/// Drops squads that are gone from the selection and the groups.
pub fn prune(control: &mut Control, squads: &[Squad]) {
    let team = control.team;
    let alive = |id: &u32| squads.iter().any(|squad| squad.id == *id && squad.team == team);
    control.selected.retain(alive);
    for group in &mut control.groups {
        group.retain(alive);
    }
    if !can_throw(control, squads) {
        control.aiming = false;
    }
    if let Some(work) = control.placing
        && works::builders(squads, team, work, &control.selected).next().is_none()
    {
        control.placing = None;
    }
}

/// The mark round the side's fort and its lots when it is selected, or round
/// the shop selected.
pub fn draw_fort_mark(d: &mut DrawList, control: &Control, terrain: &Terrain) {
    let mark = Color::hex(0xfff0a0);
    if let Some(shop) = control.shop.and_then(|kind| buildings::of(terrain, control.team, kind)) {
        let r = shop.rect();
        d.rect_outline(Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0), mark).tag("shop_mark", shop.id);
    }
    if !control.fort {
        return;
    }
    let fort = terrain.fort(control.team);
    let r = fort.rect();
    d.rect_outline(Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0), mark).tag("fort_mark", 0);
    for building in terrain.buildings.iter().filter(|b| buildings::by_fort(b) && b.team == control.team) {
        let r = building.rect();
        d.rect_outline(Rect::new(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0), Color::hex(0xfff0a0))
            .tag("fort_mark", building.id);
    }
}

/// The mark round the claim selected: its ring drawn whole and its lot outlined.
pub fn draw_claim_mark(d: &mut DrawList, control: &Control, terrain: &Terrain, radius: f32) {
    let Some(claim) = control.claim.and_then(|id| terrain.claims.iter().find(|claim| claim.id == id)) else { return };
    let mark = Color::hex(0xfff0a0);
    for k in 0..32 {
        let a = k as f32 * std::f32::consts::TAU / 32.0;
        let (sin, cos) = trig::sin_cos(a);
        let p = claim.pos + vec2(cos * (radius + 2.0), sin * (radius + 2.0) * 0.75);
        d.rect(Rect::new(p.x.floor(), p.y.floor(), 1.0, 1.0), mark).tag("claim_mark", claim.id);
    }
    if let Some(lot) = buildings::lot_of(terrain, claim.id, control.team) {
        let r = lot.rect();
        d.rect_outline(Rect::new(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0), Color::hex(0xfff0a0))
            .tag("claim_mark", lot.id);
    }
}

/// The box being dragged, the reach of a throw being aimed, and the spot of the
/// last order, in the world.
pub fn draw_world(d: &mut DrawList, control: &Control, tick: u32, blast_radius: f32) {
    if control.aiming
        && let Some(at) = control.pointer_world()
    {
        tnt::draw_reach(d, at, blast_radius, tick);
    }
    if let (Some(start), Some(end)) = (control.drag, control.pointer_world()) {
        let rect = Rect::new(
            start.x.min(end.x).floor(),
            start.y.min(end.y).floor(),
            (end.x - start.x).abs().floor() + 1.0,
            (end.y - start.y).abs().floor() + 1.0,
        );
        // An outline of the palette's gold_light, as the selection marks: a
        // see-through fill would tint the ground off the palette.
        if rect.w >= CLICK || rect.h >= CLICK {
            d.rect_outline(rect, Color::hex(0xfff0a0)).tag("hud", 1);
        }
    }
    if let Some(marker) = &control.marker {
        let left = marker.until.saturating_sub(tick);
        let r = 2.0 + (left / 6) as f32;
        let color = if marker.attack { Color::hex(0xd03828) } else { Color::hex(0xfff0a0) };
        let p = vec2(marker.pos.x.floor(), marker.pos.y.floor());
        d.rect(Rect::new(p.x - r, p.y, 2.0 * r + 1.0, 1.0), color).tag("hud", 2);
        d.rect(Rect::new(p.x, p.y - r * 0.75, 1.0, 1.5 * r + 1.0), color).tag("hud", 2);
    }
}
