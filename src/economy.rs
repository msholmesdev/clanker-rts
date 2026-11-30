//! Held ground: claims taken by standing on them, the pay they bring, each
//! side's money, recruiting at the fort or a hotel, and men back for a squad
//! that stands by its own fort. A claim's stockade keeps it from being taken,
//! and its upgrade burns when it is. The claims themselves are in `terrain`; their state of
//! taking is on them, and their drawing is here.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings::{self, Building, Stage};
use crate::control::spread;
use crate::squads::{Kind, Man, Order, Squad, SquadsTuning, Team};
use crate::terrain::{self, Claim, ClaimKind, Terrain};
use crate::{Event, Tuning, World};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EconomyTuning {
    /// Money each side starts with.
    pub start_money: u32,
    /// Steps between pays.
    pub pay_every: u32,
    /// Each pay: what each kind of claim brings its holder, and the fort alone.
    pub gold: u32,
    pub water: u32,
    pub depot: u32,
    pub fort: u32,
    /// Across a claim's ring, in pixels; the ring is three quarters as tall.
    pub claim_radius: f32,
    /// Steps a side stands on a claim alone to take it.
    pub take_steps: u32,
}

impl EconomyTuning {
    pub fn pay(&self, kind: ClaimKind) -> u32 {
        match kind {
            ClaimKind::Gold => self.gold,
            ClaimKind::Water => self.water,
            ClaimKind::Depot => self.depot,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FortsTuning {
    /// Hit points of a fort.
    pub hp: f32,
    /// The share of a small-arms hit's damage a fort's logs take.
    pub small_arms: f32,
    /// How far from its walls a squad stands to get men back, in pixels.
    pub reach: f32,
    /// Steps between men back.
    pub mend_every: u32,
    /// A man back costs this share of his squad's cost.
    pub man_share: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Economy {
    /// Each side's money, by `Team::index`.
    pub money: [u32; 2],
}

impl Economy {
    pub fn new(tuning: &EconomyTuning) -> Economy {
        Economy { money: [tuning.start_money; 2] }
    }

    pub fn money(&self, team: Team) -> u32 {
        self.money[team.index()]
    }
}

/// Whether `p` is inside a claim's ring.
pub fn inside(claim: &Claim, p: Vec2, radius: f32) -> bool {
    let d = p - claim.pos;
    let (x, y) = (d.x / radius, d.y / (radius * 0.75));
    x * x + y * y <= 1.0
}

/// What `team` is paid each pay: its claims, more with a mill, and its fort.
pub fn income(terrain: &Terrain, tuning: &Tuning, team: Team) -> u32 {
    let et = &tuning.economy;
    let claims: u32 = terrain
        .claims
        .iter()
        .filter(|claim| claim.owner == Some(team))
        .map(|claim| buildings::claim_pay(terrain, claim, et.pay(claim.kind), &tuning.buildings))
        .sum();
    claims + crate::improvements::fort_pay(terrain, tuning, team)
}

/// What a man back costs a squad of `kind`.
pub fn man_cost(tuning: &SquadsTuning, share: f32, kind: Kind) -> u32 {
    (tuning.of(kind).cost as f32 * share).round() as u32
}

/// The claims taken, their upgrades burnt with them, the pay, and the men back
/// by the forts.
pub fn step(
    economy: &mut Economy,
    squads: &mut [Squad],
    terrain: &mut Terrain,
    tuning: &Tuning,
    tick: u32,
    events: &mut Vec<Event>,
) {
    let et = &tuning.economy;
    // A claim whose stockade stands is not taken.
    let guarded: Vec<u32> =
        terrain.claims.iter().filter(|claim| buildings::guarded(terrain, claim)).map(|claim| claim.id).collect();
    let mut lost = Vec::new();
    for claim in &mut terrain.claims {
        if claim.owner.is_some() {
            claim.held = claim.held.saturating_add(1);
        }
        let here = |team: Team| squads.iter().any(|squad| squad.team == team && inside(claim, squad.pos, et.claim_radius));
        match (here(Team::Blue), here(Team::Red)) {
            // Both: contested, nothing moves.
            (true, true) => {}
            (false, false) => {
                claim.progress = claim.progress.saturating_sub(1);
                if claim.progress == 0 {
                    claim.taker = None;
                }
            }
            (blue, _) => {
                let team = if blue { Team::Blue } else { Team::Red };
                if claim.owner == Some(team) {
                    claim.taker = None;
                    claim.progress = 0;
                } else if guarded.contains(&claim.id) {
                    // Held off by the stockade: nothing moves.
                } else if claim.taker == Some(team) {
                    claim.progress += 1;
                    if claim.progress >= et.take_steps {
                        claim.owner = Some(team);
                        claim.taker = None;
                        claim.progress = 0;
                        claim.held = 0;
                        events.push(Event::ClaimTaken { claim: claim.id, team });
                        lost.push(claim.id);
                    }
                } else {
                    claim.taker = Some(team);
                    claim.progress = 1;
                }
            }
        }
    }

    for claim in lost {
        buildings::burn_upgrade(&mut terrain.buildings, claim, events);
    }

    if et.pay_every > 0 && tick.is_multiple_of(et.pay_every) {
        for team in [Team::Blue, Team::Red] {
            let amount = income(terrain, tuning, team);
            economy.money[team.index()] += amount;
            events.push(Event::Paid { team, amount });
        }
    }

    let ft = &tuning.forts;
    for squad in squads.iter_mut() {
        let full = tuning.squads.of(squad.kind).men as usize;
        let fort = terrain.fort(squad.team);
        if squad.men.len() >= full || fort.hp <= 0.0 || fort.distance_to(squad.pos) > ft.reach {
            squad.mend = 0;
            continue;
        }
        let every = buildings::mend_every(terrain, squad.team, tuning);
        squad.mend = (squad.mend + 1).min(every);
        let cost = man_cost(&tuning.squads, ft.man_share, squad.kind);
        let money = &mut economy.money[squad.team.index()];
        if squad.mend >= every && *money >= cost {
            *money -= cost;
            squad.mend = 0;
            // He comes out of the gate and walks to his place.
            let kt = tuning.squads.of(squad.kind);
            squad.men.push(Man::new(fort.gate(), kt.hp, squad.team));
            events.push(Event::Reinforced { squad: squad.id, team: squad.team });
        }
    }
}

/// A squad of `kind` recruited by `team` at its fort's gate, if it has the
/// buildings the kind needs and the money, less with a saloon. Its id.
pub fn recruit(world: &mut World, team: Team, kind: Kind, events: &mut Vec<Event>) -> Option<u32> {
    recruit_at(world, team, kind, None, events)
}

/// A squad of `kind` recruited by `team`, as `recruit`, but out of the hotel
/// of its on the claim `hotel` when that stands: it comes out of the gate or
/// the hotel's door and walks a little way out to a free spot. Its id.
pub fn recruit_at(world: &mut World, team: Team, kind: Kind, hotel: Option<u32>, events: &mut Vec<Event>) -> Option<u32> {
    let cost = buildings::recruit_cost(world, team, kind);
    let fort = world.terrain.fort(team);
    let locked = !buildings::unlocked(&world.terrain, team, kind);
    if fort.hp <= 0.0 || locked || world.economy.money(team) < cost {
        return None;
    }
    let spacing = world.tuning.squads.spacing;
    let door = hotel.and_then(|claim| buildings::hotel(&world.terrain, team, claim));
    // Where the men stand first, a little out so none is in the walls, and the way out.
    let (start, out) = match door {
        Some(hotel) => buildings::hotel_door(&world.terrain, hotel, spacing),
        None => (fort.gate() + fort.out() * (spacing + 1.0), fort.out()),
    };
    // The free spots 36 out of the gate, or the door.
    let spots = spread(start + out * (35.0 - spacing), 9, team, &world.terrain);
    // The first spot no squad of its side stands on or is walking to.
    let taken = |p: Vec2| {
        world.squads_of(team).any(|squad| {
            squad.pos.distance(p) < 12.0
                || squad.orders.iter().any(|order| matches!(order, Order::Move { to } if to.distance(p) < 12.0))
        })
    };
    let rally = spots.iter().copied().find(|p| !taken(*p)).unwrap_or(spots[0]);
    world.economy.money[team.index()] -= cost;
    let id = world.spawn(team, kind, start);
    if let Some(squad) = world.squads.iter_mut().find(|squad| squad.id == id) {
        squad.order(Order::Move { to: rally }, false);
    }
    events.push(Event::Recruited { squad: id, team, kind });
    Some(id)
}

/// The unit circle in 16 steps, for the ring round a claim.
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

/// The ring of a claim nobody holds: the palette's `T`, a pale sand, opaque so the
/// frame keeps to the palette.
const NEUTRAL: Color = Color::hex(0xf0c094);

/// The stakes of a stockade round a claim's ring, a little outside it: all
/// of them standing, as many as are up going up, stumps for its ruin. None at
/// the back, where the claim's building is, or at the front, its way in.
fn draw_stakes(d: &mut DrawList, claim: &Claim, lot: &Building, radius: f32, build_steps: u32) {
    const N: u32 = 28;
    let (count, tall) = match lot.stage {
        Stage::Standing => (N, 6.0),
        Stage::Rising { left } => ((N * build_steps.saturating_sub(left)) / build_steps.max(1), 6.0),
        Stage::Ruin => (N, 2.0),
        Stage::Lot => return,
    };
    let r = radius + 4.0;
    for k in (0..N).take(count as usize) {
        let a = k as f32 * std::f32::consts::TAU / N as f32;
        let (x, y) = (a.cos(), a.sin());
        if (y < -0.5 && x.abs() < 0.6) || (y > 0.9) {
            continue;
        }
        let p = claim.pos + vec2(x * r, y * r * 0.75);
        let (px, py) = (p.x.floor(), p.y.floor());
        let ruin = lot.stage == Stage::Ruin;
        d.rect(Rect::new(px, py - tall, 2.0, tall), Color::hex(if ruin { 0x3a2218 } else { 0x7a4c2c }))
            .tag("stake", claim.id);
        d.rect(Rect::new(px + 1.0, py - tall, 1.0, tall), Color::hex(0x4a2c1c)).tag("stake", claim.id);
        if !ruin {
            d.rect(Rect::new(px, py - tall - 1.0, 1.0, 1.0), Color::hex(0xb07a48)).tag("stake", claim.id);
        }
    }
}

/// The claims: a ring in the holder's color, turning slowly so it reads as a
/// place and not a rock; while a side takes it, the ring fills in that side's
/// color from the top, and stands still. Then a stockade's stakes, the claim
/// and its flag. Its shadow is drawn with the forts' (`terrain::Terrain::draw`).
pub fn draw_claims(d: &mut DrawList, terrain: &Terrain, tuning: &Tuning, tick: u32) {
    let build_steps = tuning.buildings.build_steps;
    let tuning = &tuning.economy;
    for claim in &terrain.claims {
        let base = claim.owner.map_or(NEUTRAL, Team::color);
        let radius = tuning.claim_radius;
        // The middle claim's tailings, low in front of it, under its ring.
        if claim.middle() {
            d.sprite(terrain::TAILINGS, claim.pos).tag("claim", claim.id);
        }
        match claim.taker {
            Some(team) if claim.progress > 0 => {
                let filled = (claim.progress as usize * RING.len()).div_ceil(tuning.take_steps.max(1) as usize);
                for k in 0..RING.len() {
                    // From the top, clockwise.
                    let (x, y) = RING[(k + 12) % RING.len()];
                    let color = if k < filled { team.color() } else { base };
                    let p = claim.pos + vec2(x * radius, y * radius * 0.75);
                    d.rect(Rect::new(p.x.floor(), p.y.floor(), 2.0, 1.0), color).tag("ring", claim.id);
                }
            }
            _ => {
                let turn = (tick / 20) as usize % 2;
                for (i, (x, y)) in RING.iter().enumerate() {
                    if i % 2 == turn {
                        let p = claim.pos + vec2(x * radius, y * radius * 0.75);
                        d.rect(Rect::new(p.x.floor(), p.y.floor(), 2.0, 1.0), base).tag("ring", claim.id);
                    }
                }
            }
        }
        if let Some(lot) = buildings::lot_of(terrain, claim.id).filter(|lot| lot.kind == buildings::Kind::Stockade) {
            draw_stakes(d, claim, lot, tuning.claim_radius, build_steps);
        }
        d.sprite(claim.kind.sprite(), claim.pos).tag("claim", claim.id);
        let frame = match claim.owner {
            None => 0,
            Some(Team::Blue) => 1,
            Some(Team::Red) => 2,
        };
        d.sprite("flag", claim.pos + claim.kind.flag()).frame(frame).tag("claim", claim.id);
    }
}
