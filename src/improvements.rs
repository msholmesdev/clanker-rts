//! The shops' upgrades: each building by a fort sells two, bought with the
//! shop selected, for their cost. One comes over `order_steps`, then the
//! side has it for as long as its shop stands; a shop that burns loses its
//! upgrades, and built again sells them again.
//!
//! The gunsmith sells repeaters (riflemen reload quicker) and Colts
//! (pistoleros hit harder), the powder house big charges (a stick does more)
//! and a long throw (dynamiters throw farther), the livery iron plate (wagons
//! take less from small arms) and fresh horses (wagons roll faster), the
//! saloon a doctor (men back by the fort quicker still) and faro tables (the
//! fort pays more). What they do to a kind of squad is in `arms`, a side's
//! tuning of its squads.

use serde::{Deserialize, Serialize};

use crate::buildings::{self, Kind as Shop, Stage};
use crate::squads::{Kind, SquadsTuning, Team};
use crate::terrain::Terrain;
use crate::{Event, Tuning, World};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImprovementsTuning {
    /// Steps an upgrade takes to come once bought.
    pub order_steps: u32,
    /// What each costs, and what it does.
    pub repeaters: u32,
    /// Riflemen reload in this share of the time.
    pub repeaters_reload: f32,
    pub colts: u32,
    /// Pistoleros' damage times this.
    pub colts_damage: f32,
    pub big_charges: u32,
    /// Dynamiters' sticks' damage times this.
    pub big_charges_damage: f32,
    pub long_throw: u32,
    /// Dynamiters' range times this.
    pub long_throw_range: f32,
    pub iron_plate: u32,
    /// Wagons' `small_arms` times this.
    pub iron_plate_share: f32,
    pub fresh_horses: u32,
    /// Wagons' speed times this.
    pub fresh_horses_speed: f32,
    pub doctor: u32,
    /// Men back by the fort in this share of the time, after the saloon's.
    pub doctor_mend: f32,
    pub faro: u32,
    /// The fort pays this much more each pay.
    pub faro_pay: u32,
}

impl ImprovementsTuning {
    pub fn cost(&self, improvement: Improvement) -> u32 {
        match improvement {
            Improvement::Repeaters => self.repeaters,
            Improvement::Colts => self.colts,
            Improvement::BigCharges => self.big_charges,
            Improvement::LongThrow => self.long_throw,
            Improvement::IronPlate => self.iron_plate,
            Improvement::FreshHorses => self.fresh_horses,
            Improvement::Doctor => self.doctor,
            Improvement::Faro => self.faro,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Improvement {
    Repeaters,
    Colts,
    BigCharges,
    LongThrow,
    IronPlate,
    FreshHorses,
    Doctor,
    Faro,
}

impl Improvement {
    pub const ALL: [Improvement; 8] = [
        Improvement::Repeaters,
        Improvement::Colts,
        Improvement::BigCharges,
        Improvement::LongThrow,
        Improvement::IronPlate,
        Improvement::FreshHorses,
        Improvement::Doctor,
        Improvement::Faro,
    ];

    /// The two a shop sells, in the panel's order.
    pub fn sold_by(shop: Shop) -> [Improvement; 2] {
        match shop {
            Shop::Gunsmith => [Improvement::Repeaters, Improvement::Colts],
            Shop::PowderHouse => [Improvement::BigCharges, Improvement::LongThrow],
            Shop::Livery => [Improvement::IronPlate, Improvement::FreshHorses],
            _ => [Improvement::Doctor, Improvement::Faro],
        }
    }

    /// The shop that sells it.
    pub fn shop(self) -> Shop {
        match self {
            Improvement::Repeaters | Improvement::Colts => Shop::Gunsmith,
            Improvement::BigCharges | Improvement::LongThrow => Shop::PowderHouse,
            Improvement::IronPlate | Improvement::FreshHorses => Shop::Livery,
            Improvement::Doctor | Improvement::Faro => Shop::Saloon,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Improvement::Repeaters => "repeaters",
            Improvement::Colts => "Colts",
            Improvement::BigCharges => "big charges",
            Improvement::LongThrow => "long throw",
            Improvement::IronPlate => "iron plate",
            Improvement::FreshHorses => "fresh horses",
            Improvement::Doctor => "doctor",
            Improvement::Faro => "faro tables",
        }
    }

    /// Its picture on the panel's button.
    pub fn icon(self) -> &'static str {
        match self {
            Improvement::Repeaters => "icon_repeaters",
            Improvement::Colts => "icon_colts",
            Improvement::BigCharges => "icon_big_charges",
            Improvement::LongThrow => "icon_long_throw",
            Improvement::IronPlate => "icon_iron_plate",
            Improvement::FreshHorses => "icon_fresh_horses",
            Improvement::Doctor => "icon_doctor",
            Improvement::Faro => "icon_faro",
        }
    }

    /// What it does, a line or two, from the tuning.
    pub fn does(self, tuning: &ImprovementsTuning) -> Vec<String> {
        let percent = |share: f32| ((share - 1.0).abs() * 100.0).round();
        match self {
            Improvement::Repeaters => {
                vec![format!("Riflemen reload {}% quicker.", percent(tuning.repeaters_reload))]
            }
            Improvement::Colts => vec![format!("Pistoleros hit {}% harder.", percent(tuning.colts_damage))],
            Improvement::BigCharges => {
                vec![format!("Dynamiters' TNT: +{}% damage.", percent(tuning.big_charges_damage))]
            }
            Improvement::LongThrow => {
                vec![format!("Dynamiters throw {}% farther.", percent(tuning.long_throw_range))]
            }
            Improvement::IronPlate => {
                vec![format!("Wagons take {}% less from guns.", percent(tuning.iron_plate_share))]
            }
            Improvement::FreshHorses => {
                vec![format!("Wagons roll {}% faster.", percent(tuning.fresh_horses_speed))]
            }
            Improvement::Doctor => {
                vec![format!("Men come back {}% quicker", percent(tuning.doctor_mend)), "by the fort.".to_string()]
            }
            Improvement::Faro => vec![format!("The fort pays ${} more a pay.", tuning.faro_pay)],
        }
    }
}

/// An upgrade a shop has, or is waiting on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bought {
    pub improvement: Improvement,
    /// Steps till it comes: 0 once it has.
    pub left: u32,
}

/// Where `team` stands with `improvement`: none if not bought, else the steps
/// till it comes, 0 once it has.
pub fn left(terrain: &Terrain, team: Team, improvement: Improvement) -> Option<u32> {
    let shop = buildings::of(terrain, team, improvement.shop())?;
    shop.bought.iter().find(|b| b.improvement == improvement).map(|b| b.left)
}

/// Whether `team` has `improvement`: its shop stands and it has come.
pub fn has(terrain: &Terrain, team: Team, improvement: Improvement) -> bool {
    left(terrain, team, improvement) == Some(0)
}

/// Whether `team` can buy `improvement` now: its fort and its shop stand, it
/// has not bought it, and it has the money.
pub fn can_buy(world: &World, team: Team, improvement: Improvement) -> bool {
    buildings::standing(&world.terrain, team, improvement.shop())
        && left(&world.terrain, team, improvement).is_none()
        && world.terrain.fort(team).hp > 0.0
        && world.economy.money(team) >= world.tuning.improvements.cost(improvement)
}

/// `team` buys `improvement`, for its cost, if it can. Whether it did.
pub fn buy(world: &mut World, team: Team, improvement: Improvement, events: &mut Vec<Event>) -> bool {
    if !can_buy(world, team, improvement) {
        return false;
    }
    let it = &world.tuning.improvements;
    let (cost, steps) = (it.cost(improvement), it.order_steps.max(1));
    let shop = improvement.shop();
    let Some(building) = world.terrain.buildings.iter_mut().find(|b| b.claim.is_none() && b.team == team && b.kind == shop)
    else {
        return false;
    };
    building.bought.push(Bought { improvement, left: steps });
    world.economy.money[team.index()] -= cost;
    events.push(Event::Bought { team, improvement });
    true
}

/// `team` has `improvement` at once, at no cost, if its shop stands: for the
/// starts and tests.
pub fn grant(terrain: &mut Terrain, team: Team, improvement: Improvement) {
    let shop = improvement.shop();
    if let Some(building) = terrain
        .buildings
        .iter_mut()
        .find(|b| b.claim.is_none() && b.team == team && b.kind == shop && b.stage == Stage::Standing)
    {
        building.bought.retain(|b| b.improvement != improvement);
        building.bought.push(Bought { improvement, left: 0 });
    }
}

/// A step of the upgrades on their way: one step nearer, each that comes told.
/// A shop not standing has none: it lost them when it burnt.
pub fn step(terrain: &mut Terrain, events: &mut Vec<Event>) {
    for building in terrain.buildings.iter_mut().filter(|b| b.claim.is_none()) {
        if building.stage != Stage::Standing {
            building.bought.clear();
            continue;
        }
        for bought in building.bought.iter_mut().filter(|b| b.left > 0) {
            bought.left -= 1;
            if bought.left == 0 {
                events.push(Event::Improved { team: building.team, improvement: bought.improvement });
            }
        }
    }
}

/// `team`'s tuning of its squads, with the upgrades it has.
pub fn arms(terrain: &Terrain, tuning: &Tuning, team: Team) -> SquadsTuning {
    let it = &tuning.improvements;
    let mut arms = tuning.squads.clone();
    let has = |improvement| has(terrain, team, improvement);
    if has(Improvement::Repeaters) {
        let reload = &mut arms.rifleman.reload;
        *reload = ((*reload as f32 * it.repeaters_reload).round() as u32).max(1);
    }
    if has(Improvement::Colts) {
        arms.pistolero.damage *= it.colts_damage;
    }
    if has(Improvement::BigCharges) {
        arms.dynamiter.damage *= it.big_charges_damage;
    }
    if has(Improvement::LongThrow) {
        arms.dynamiter.range *= it.long_throw_range;
    }
    for kind in Kind::ALL.into_iter().filter(|kind| kind.wagon()) {
        let kt = arms.of_mut(kind);
        if has(Improvement::IronPlate) {
            kt.small_arms *= it.iron_plate_share;
        }
        if has(Improvement::FreshHorses) {
            kt.speed *= it.fresh_horses_speed;
        }
    }
    arms
}

/// Both sides' `arms`, by `Team::index`.
pub fn both_arms(terrain: &Terrain, tuning: &Tuning) -> [SquadsTuning; 2] {
    [arms(terrain, tuning, Team::Blue), arms(terrain, tuning, Team::Red)]
}

/// What `team`'s fort pays each pay, more with faro tables.
pub fn fort_pay(terrain: &Terrain, tuning: &Tuning, team: Team) -> u32 {
    let extra = if has(terrain, team, Improvement::Faro) { tuning.improvements.faro_pay } else { 0 };
    tuning.economy.fort + extra
}

/// The share of the time men take to come back by `team`'s fort for its
/// doctor: 1 without one.
pub fn mend_share(terrain: &Terrain, tuning: &Tuning, team: Team) -> f32 {
    if has(terrain, team, Improvement::Doctor) { tuning.improvements.doctor_mend } else { 1.0 }
}
