//! Held ground: claims taken by standing on them, the pay they bring, each
//! side's money, recruiting at the fort, and men back for a squad that stands
//! by its own fort. The claims themselves are in `terrain`; their state of
//! taking is on them, and their drawing is here.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings;
use crate::control::spread;
use crate::squads::{Kind, Man, Order, Squad, SquadsTuning, Team};
use crate::terrain::{Claim, ClaimKind, Terrain};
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

/// What `team` is paid each pay: its claims and its fort.
pub fn income(terrain: &Terrain, tuning: &EconomyTuning, team: Team) -> u32 {
    let claims: u32 =
        terrain.claims.iter().filter(|claim| claim.owner == Some(team)).map(|claim| tuning.pay(claim.kind)).sum();
    claims + tuning.fort
}

/// What a man back costs a squad of `kind`.
pub fn man_cost(tuning: &SquadsTuning, share: f32, kind: Kind) -> u32 {
    (tuning.of(kind).cost as f32 * share).round() as u32
}

/// The claims taken, the pay, and the men back by the forts.
pub fn step(
    economy: &mut Economy,
    squads: &mut [Squad],
    terrain: &mut Terrain,
    tuning: &Tuning,
    tick: u32,
    events: &mut Vec<Event>,
) {
    let et = &tuning.economy;
    for claim in &mut terrain.claims {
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
                } else if claim.taker == Some(team) {
                    claim.progress += 1;
                    if claim.progress >= et.take_steps {
                        claim.owner = Some(team);
                        claim.taker = None;
                        claim.progress = 0;
                        events.push(Event::ClaimTaken { claim: claim.id, team });
                    }
                } else {
                    claim.taker = Some(team);
                    claim.progress = 1;
                }
            }
        }
    }

    if et.pay_every > 0 && tick.is_multiple_of(et.pay_every) {
        for team in [Team::Blue, Team::Red] {
            let amount = income(terrain, et, team);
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
        let every = buildings::mend_every(terrain, squad.team, ft.mend_every, &tuning.buildings);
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

/// A squad of `kind` recruited by `team`, if it has the buildings the kind
/// needs and the money, less with a saloon: it comes out of the fort's gate and
/// walks a little way out to a free spot. Its id.
pub fn recruit(world: &mut World, team: Team, kind: Kind, events: &mut Vec<Event>) -> Option<u32> {
    let cost = buildings::recruit_cost(world, team, kind);
    let fort = world.terrain.fort(team);
    let locked = !buildings::unlocked(&world.terrain, team, kind);
    if fort.hp <= 0.0 || locked || world.economy.money(team) < cost {
        return None;
    }
    let gate = fort.gate();
    let out = fort.out();
    let spots = spread(gate + out * 36.0, 9, &world.terrain);
    let spacing = world.tuning.squads.spacing;
    // The first spot no squad of its side stands on or is walking to.
    let taken = |p: Vec2| {
        world.squads_of(team).any(|squad| {
            squad.pos.distance(p) < 12.0
                || squad.orders.iter().any(|order| matches!(order, Order::Move { to } if to.distance(p) < 12.0))
        })
    };
    let rally = spots.iter().copied().find(|p| !taken(*p)).unwrap_or(spots[0]);
    world.economy.money[team.index()] -= cost;
    // The men stand in a column in the gate, a little out so none is in the walls.
    let start = gate + out * (spacing + 1.0);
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

/// The claims: a ring in the holder's color, turning slowly so it reads as a
/// place and not a rock; while a side takes it, the ring fills in that side's
/// color from the top, and stands still. Then the claim, over its shadow, and
/// its flag.
pub fn draw_claims(d: &mut DrawList, terrain: &Terrain, tuning: &EconomyTuning, tick: u32) {
    for claim in &terrain.claims {
        d.sprite(claim.kind.shadow(), claim.pos + crate::terrain::SHADOW_AT).tag("shadow", claim.id);
        let base = claim.owner.map_or(NEUTRAL, Team::color);
        let radius = tuning.claim_radius;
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
        d.sprite(claim.kind.sprite(), claim.pos).tag("claim", claim.id);
        let frame = match claim.owner {
            None => 0,
            Some(Team::Blue) => 1,
            Some(Team::Red) => 2,
        };
        d.sprite("flag", claim.pos + claim.kind.flag()).frame(frame).tag("claim", claim.id);
    }
}
