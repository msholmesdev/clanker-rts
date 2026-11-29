//! The buildings at the forts: each fort has a lot for each kind of building,
//! beside it, and a side builds there for the building's cost. A building goes
//! up over `build_steps`, its hit points rising with it, stands, and burns when
//! they are gone, leaving a ruin that can be built again. Lots, buildings and
//! ruins are solid cells of the map.
//!
//! Pistoleros come from the fort. The gunsmith unlocks riflemen, the powder
//! house dynamiters, the livery the gun wagon, the livery and the gunsmith
//! together the Gatling. The saloon makes recruits cheaper and men come back
//! quicker by the fort. A powder house that burns blows, a string of sticks
//! about its lot.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::squads::{self, Team};
use crate::terrain::{self, CELL, Terrain};
use crate::tnt::{self, Tnt};
use crate::{Event, World};

/// The side of a lot, in pixels: its 3x3 cells.
pub const LOT: f32 = 3.0 * CELL;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingsTuning {
    /// Steps a building takes to go up.
    pub build_steps: u32,
    /// Hit points of a standing building; one going up starts at `start_hp`
    /// of them and gains the rest as it goes up.
    pub hp: f32,
    pub start_hp: f32,
    /// What each costs.
    pub gunsmith: u32,
    pub powder_house: u32,
    pub livery: u32,
    pub saloon: u32,
    /// With a saloon standing, a recruit costs this share of its cost, and a
    /// man back by the fort takes this share of `forts.mend_every`.
    pub saloon_cost: f32,
    pub saloon_mend: f32,
    /// A powder house that burns blows as this many sticks, each of this
    /// damage at its middle, a few steps apart.
    pub powder_sticks: u32,
    pub powder_damage: f32,
}

impl BuildingsTuning {
    pub fn cost(&self, kind: Kind) -> u32 {
        match kind {
            Kind::Gunsmith => self.gunsmith,
            Kind::PowderHouse => self.powder_house,
            Kind::Livery => self.livery,
            Kind::Saloon => self.saloon,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Riflemen; with the livery, the Gatling.
    Gunsmith,
    /// Dynamiters. It blows when it burns.
    PowderHouse,
    /// The gun wagon; with the gunsmith, the Gatling.
    Livery,
    /// Recruits cheaper, men back quicker.
    Saloon,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Gunsmith, Kind::PowderHouse, Kind::Livery, Kind::Saloon];

    /// Its name on the panel and in the map's spawns.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Gunsmith => "gunsmith",
            Kind::PowderHouse => "powder house",
            Kind::Livery => "livery",
            Kind::Saloon => "saloon",
        }
    }

    /// The kind whose spawn on the map is `name`.
    pub fn from_spawn(name: &str) -> Option<Kind> {
        match name {
            "gunsmith" => Some(Kind::Gunsmith),
            "powder_house" => Some(Kind::PowderHouse),
            "livery" => Some(Kind::Livery),
            "saloon" => Some(Kind::Saloon),
            _ => None,
        }
    }

    /// Three letters for a locked recruit button.
    pub fn short(self) -> &'static str {
        match self {
            Kind::Gunsmith => "GUN",
            Kind::PowderHouse => "TNT",
            Kind::Livery => "LIV",
            Kind::Saloon => "BAR",
        }
    }

    pub fn sprite(self, team: Team) -> &'static str {
        match (self, team) {
            (Kind::Gunsmith, Team::Blue) => "gunsmith_blue",
            (Kind::Gunsmith, Team::Red) => "gunsmith_red",
            (Kind::PowderHouse, Team::Blue) => "powder_house_blue",
            (Kind::PowderHouse, Team::Red) => "powder_house_red",
            (Kind::Livery, Team::Blue) => "livery_blue",
            (Kind::Livery, Team::Red) => "livery_red",
            (Kind::Saloon, Team::Blue) => "saloon_blue",
            (Kind::Saloon, Team::Red) => "saloon_red",
        }
    }

    /// Its shadow, under it, standing, going up or in ruins.
    pub fn shadow(self, team: Team) -> &'static str {
        match (self, team) {
            (Kind::Gunsmith, Team::Blue) => "gunsmith_shadow_blue",
            (Kind::Gunsmith, Team::Red) => "gunsmith_shadow_red",
            (Kind::PowderHouse, Team::Blue) => "powder_house_shadow_blue",
            (Kind::PowderHouse, Team::Red) => "powder_house_shadow_red",
            (Kind::Livery, Team::Blue) => "livery_shadow_blue",
            (Kind::Livery, Team::Red) => "livery_shadow_red",
            (Kind::Saloon, Team::Blue) => "saloon_shadow_blue",
            (Kind::Saloon, Team::Red) => "saloon_shadow_red",
        }
    }

    /// Its picture on the panel's build button.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Gunsmith => "icon_gunsmith",
            Kind::PowderHouse => "icon_powder_house",
            Kind::Livery => "icon_livery",
            Kind::Saloon => "icon_saloon",
        }
    }
}

/// The buildings a side needs standing to recruit a kind of squad.
pub fn needs(kind: squads::Kind) -> &'static [Kind] {
    match kind {
        squads::Kind::Pistolero => &[],
        squads::Kind::Rifleman => &[Kind::Gunsmith],
        squads::Kind::Dynamiter => &[Kind::PowderHouse],
        squads::Kind::Gunner => &[Kind::Livery],
        squads::Kind::Gatling => &[Kind::Livery, Kind::Gunsmith],
    }
}

/// Where a lot is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum Stage {
    /// Nothing built: pegs and a line.
    Lot,
    /// Going up, `left` steps to go.
    Rising { left: u32 },
    Standing,
    /// Burnt: it can be built again.
    Ruin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    pub id: u32,
    pub team: Team,
    pub kind: Kind,
    /// The middle of its lot.
    pub pos: Vec2,
    pub hp: f32,
    pub stage: Stage,
}

impl Building {
    /// Its walls, the lot.
    pub fn rect(&self) -> Rect {
        Rect::centered(self.pos, LOT, LOT)
    }

    pub fn nearest(&self, p: Vec2) -> Vec2 {
        let r = self.rect();
        vec2(p.x.clamp(r.x, r.right()), p.y.clamp(r.y, r.bottom()))
    }

    pub fn distance_to(&self, p: Vec2) -> f32 {
        self.nearest(p).distance(p)
    }

    /// Whether it stands or is going up: what can be fired at and burnt.
    pub fn up(&self) -> bool {
        matches!(self.stage, Stage::Rising { .. } | Stage::Standing)
    }

    /// `damage` off its hit points, held at 0, if it is up. It burns in
    /// `step`.
    pub fn hurt(&mut self, damage: f32) {
        if self.up() {
            self.hp = (self.hp - damage).max(0.0);
        }
    }

    /// Where a squad from `p` goes to burn it: a little out from its wall
    /// nearest `p`.
    pub fn approach(&self, p: Vec2) -> Vec2 {
        let wall = self.nearest(p);
        let out = (wall - self.pos).normalized();
        wall + out * 10.0
    }
}

/// `team`'s building of `kind`.
pub fn of(terrain: &Terrain, team: Team, kind: Kind) -> Option<&Building> {
    terrain.buildings.iter().find(|building| building.team == team && building.kind == kind)
}

/// Whether `team` has a `kind` standing.
pub fn standing(terrain: &Terrain, team: Team, kind: Kind) -> bool {
    of(terrain, team, kind).is_some_and(|building| building.stage == Stage::Standing)
}

/// The buildings `team` lacks to recruit `kind`.
pub fn missing(terrain: &Terrain, team: Team, kind: squads::Kind) -> Vec<Kind> {
    needs(kind).iter().copied().filter(|need| !standing(terrain, team, *need)).collect()
}

/// Whether `team` can recruit `kind`, money aside.
pub fn unlocked(terrain: &Terrain, team: Team, kind: squads::Kind) -> bool {
    missing(terrain, team, kind).is_empty()
}

/// Whether `team` can start a `kind` now: its fort stands, its lot is empty
/// or a ruin, and it has the money.
pub fn can_build(world: &World, team: Team, kind: Kind) -> bool {
    let free = of(&world.terrain, team, kind).is_some_and(|building| matches!(building.stage, Stage::Lot | Stage::Ruin));
    free && world.terrain.fort(team).hp > 0.0 && world.economy.money(team) >= world.tuning.buildings.cost(kind)
}

/// `team` starts its `kind` going up, for its cost, if it can. Whether it did.
pub fn build(world: &mut World, team: Team, kind: Kind, events: &mut Vec<Event>) -> bool {
    if !can_build(world, team, kind) {
        return false;
    }
    let bt = &world.tuning.buildings;
    world.economy.money[team.index()] -= bt.cost(kind);
    let (steps, hp) = (bt.build_steps.max(1), bt.start_hp.min(bt.hp));
    if let Some(building) = world.terrain.buildings.iter_mut().find(|b| b.team == team && b.kind == kind) {
        building.stage = Stage::Rising { left: steps };
        building.hp = hp;
        events.push(Event::BuildStarted { building: building.id, team, kind });
    }
    true
}

/// `team`'s `kind` standing at once, at no cost: for the starts and tests.
pub fn raise(terrain: &mut Terrain, team: Team, kind: Kind, tuning: &BuildingsTuning) {
    if let Some(building) = terrain.buildings.iter_mut().find(|b| b.team == team && b.kind == kind) {
        building.stage = Stage::Standing;
        building.hp = tuning.hp;
    }
}

/// What a recruit of `kind` costs `team`: less with a saloon.
pub fn recruit_cost(world: &World, team: Team, kind: squads::Kind) -> u32 {
    let cost = world.tuning.squads.of(kind).cost;
    if standing(&world.terrain, team, Kind::Saloon) {
        (cost as f32 * world.tuning.buildings.saloon_cost).round() as u32
    } else {
        cost
    }
}

/// The steps between men back by `team`'s fort: fewer with a saloon.
pub fn mend_every(terrain: &Terrain, team: Team, every: u32, tuning: &BuildingsTuning) -> u32 {
    if standing(terrain, team, Kind::Saloon) {
        ((every as f32 * tuning.saloon_mend).round() as u32).max(1)
    } else {
        every
    }
}

/// Spots about a lot that its powder blows at, from its middle, one a stick.
const POWDER: [(f32, f32); 6] = [(0.0, 0.0), (-8.0, -6.0), (8.0, 5.0), (7.0, -8.0), (-7.0, 7.0), (0.0, -12.0)];
/// The thrower of a powder house's sticks: no squad.
pub const NO_SQUAD: u32 = u32::MAX;
/// Steps between a powder house's sticks blowing.
const POWDER_GAP: u32 = 4;

/// A step of the buildings: those with no hit points left burn, a powder
/// house blowing, then those going up rise.
pub fn step(terrain: &mut Terrain, tnt: &mut Tnt, tuning: &crate::Tuning, clock: u32, events: &mut Vec<Event>) {
    let bt = &tuning.buildings;
    for building in terrain.buildings.iter_mut() {
        if building.up() && building.hp <= 0.0 {
            building.stage = Stage::Ruin;
            building.hp = 0.0;
            events.push(Event::BuildingLost { building: building.id, team: building.team, kind: building.kind });
            if building.kind == Kind::PowderHouse {
                for i in 0..bt.powder_sticks {
                    let (x, y) = POWDER[i as usize % POWDER.len()];
                    let at = building.pos + vec2(x, y);
                    // Lit where it lies, each a little after the one before.
                    let blows = clock + 1 + i * POWDER_GAP;
                    tnt.sticks.push(tnt::Stick {
                        team: building.team,
                        squad: NO_SQUAD,
                        from: at,
                        to: at,
                        damage: bt.powder_damage,
                        thrown: clock,
                        lands: clock,
                        blows,
                        peak: 0.0,
                    });
                }
            }
        }
        if let Stage::Rising { left } = building.stage {
            let left = left.saturating_sub(1);
            building.hp = (building.hp + bt.hp / bt.build_steps.max(1) as f32).min(bt.hp);
            if left == 0 {
                building.stage = Stage::Standing;
                events.push(Event::Built { building: building.id, team: building.team, kind: building.kind });
            } else {
                building.stage = Stage::Rising { left };
            }
        }
    }
}

/// A building's frame: 0 standing, 1 going up, 2 the ruin, 3 the lot.
pub fn frame(building: &Building) -> u32 {
    match building.stage {
        Stage::Standing => 0,
        Stage::Rising { .. } => 1,
        Stage::Ruin => 2,
        Stage::Lot => 3,
    }
}

/// The hit points a building would have unhurt: all of them standing, and
/// going up, those it has gained by now.
pub fn most_hp(building: &Building, tuning: &BuildingsTuning) -> f32 {
    match building.stage {
        Stage::Rising { left } => {
            let done = tuning.build_steps.saturating_sub(left) as f32 / tuning.build_steps.max(1) as f32;
            (tuning.start_hp + tuning.hp * done).min(tuning.hp)
        }
        _ => tuning.hp,
    }
}

/// Where a building burns, from its middle, blue's way round.
const FIRES: [(f32, f32); 2] = [(-7.0, -14.0), (8.0, -6.0)];

/// A building on its lot, its shadow, its fires as it is hurt and its smoke as
/// a ruin; and over it, the work done while it goes up and its hit points once
/// hurt.
pub fn draw(d: &mut DrawList, building: &Building, tick: u32, tuning: &BuildingsTuning) {
    let flip = building.team == Team::Red;
    let id = building.id;
    let side = if flip { -1.0 } else { 1.0 };
    if building.stage != Stage::Lot {
        // Its silhouette, to the bottom right, in a color of the palette.
        d.sprite(building.kind.shadow(building.team), building.pos + terrain::SHADOW_AT)
            .frame(frame(building))
            .flip_x(flip)
            .tag("shadow", id);
    }
    d.sprite(building.kind.sprite(building.team), building.pos).frame(frame(building)).flip_x(flip).tag("building", id);
    let top = most_hp(building, tuning);
    let fires = match building.stage {
        Stage::Standing | Stage::Rising { .. } if building.hp < top / 3.0 => 2,
        Stage::Standing | Stage::Rising { .. } if building.hp < top * 2.0 / 3.0 => 1,
        Stage::Ruin => 2,
        _ => 0,
    };
    for (i, (x, y)) in FIRES.iter().take(fires).enumerate() {
        let at = building.pos + vec2(x * side, *y);
        if building.stage != Stage::Ruin {
            terrain::draw_flame(d, at, tick, i, id);
        }
        terrain::draw_smoke(d, at, tick, i, building.stage == Stage::Ruin, id);
    }
    // Over its roof, the sprite standing 34 over the lot's middle, or over its
    // frame of timbers.
    let rising = matches!(building.stage, Stage::Rising { .. });
    let top = (building.pos.y - if rising { 22.0 } else { 38.0 }).floor();
    let x = (building.pos.x - 12.0).floor();
    let bar = |d: &mut DrawList, y: f32, share: f32, color: Color| {
        d.rect(Rect::new(x - 1.0, y - 1.0, 26.0, 4.0), Color::hex(0x1a1c2c)).tag("building_bar", id);
        d.rect(Rect::new(x, y, (24.0 * share).ceil().max(1.0), 2.0), color).tag("building_bar", id);
    };
    if let Stage::Rising { left } = building.stage {
        let done = 1.0 - left as f32 / tuning.build_steps.max(1) as f32;
        bar(d, top - 4.0, done, Color::hex(0xf2c23e));
    }
    if building.up() && building.hp < tuning.hp && building.stage == Stage::Standing {
        bar(d, top, building.hp / tuning.hp, building.team.color());
    }
}
