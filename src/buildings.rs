//! The buildings at the forts: each fort has a lot for each kind of building,
//! beside it, and a side builds there for the building's cost. A building goes
//! up over `build_steps`, its hit points rising with it, stands, and burns when
//! they are gone, leaving a ruin that can be built again. Lots, buildings and
//! ruins are solid cells of the map.
//!
//! Pistoleros come from the fort. The gunsmith unlocks riflemen, the powder
//! house dynamiters, the livery the gun wagon, the livery and the gunsmith
//! together the Gatling. The saloon makes recruits cheaper and quicker to
//! train, and men come back quicker by the fort. A powder house that burns blows, a string of sticks
//! about its lot.
//!
//! Each claim has a lot too, beside its building, for one upgrade, which its
//! holder can build once it has held the claim `hold_steps`: the stamp mill
//! pays more, the stockade gives cover to the holder's men in the ring and
//! keeps the claim from being taken while it stands, and the hotel is a place
//! to recruit, as at the fort's gate. An upgrade burns when its claim is lost.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::economy;
use crate::squads::{self, Team};
use crate::terrain::{self, CELL, Claim, Terrain};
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
    /// With a saloon standing, a recruit trains in this share of the time.
    pub saloon_train: f32,
    /// A powder house that burns blows as this many sticks, each of this
    /// damage at its middle, a few steps apart.
    pub powder_sticks: u32,
    pub powder_damage: f32,
    /// Steps a side holds a claim before it can upgrade it.
    pub hold_steps: u32,
    /// What each upgrade of a claim costs.
    pub mill: u32,
    pub stockade: u32,
    pub hotel: u32,
    /// A claim with a stamp mill standing pays this many times its pay.
    pub mill_pay: f32,
    /// The share of a shot's damage a stockade standing cuts, at a man of its
    /// side in the claim's ring from a shooter outside it.
    pub stockade_cover: f32,
}

impl BuildingsTuning {
    pub fn cost(&self, kind: Kind) -> u32 {
        match kind {
            Kind::Gunsmith => self.gunsmith,
            Kind::PowderHouse => self.powder_house,
            Kind::Livery => self.livery,
            Kind::Saloon => self.saloon,
            Kind::Mill => self.mill,
            Kind::Stockade => self.stockade,
            Kind::Hotel => self.hotel,
            // A work of the field: its cost is `works.tower`.
            Kind::Tower => 0,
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
    /// Recruits cheaper and trained quicker, men back quicker.
    Saloon,
    /// On a claim: it pays more.
    Mill,
    /// On a claim: cover for its men in the ring, and the claim not taken
    /// while it stands.
    Stockade,
    /// On a claim: recruits come out of it.
    Hotel,
    /// In the field, on no lot: the lookout tower a side's squads build
    /// (`works`), firing at its foes while it has shots. It stands on posts:
    /// its ground stays open.
    Tower,
}

impl Kind {
    /// The fort's buildings, a lot each.
    pub const FORT: [Kind; 4] = [Kind::Gunsmith, Kind::PowderHouse, Kind::Livery, Kind::Saloon];
    /// A claim's upgrades, one of which goes on its lot.
    pub const CLAIM: [Kind; 3] = [Kind::Mill, Kind::Stockade, Kind::Hotel];

    /// Whether it goes on a claim's lot, not the fort's.
    pub fn on_claim(self) -> bool {
        Kind::CLAIM.contains(&self)
    }

    /// Whether it stands in the field, on no lot, its ground open: the tower.
    /// It is not one of the fort's, nor a shop, and its ruin goes.
    pub fn field(self) -> bool {
        self == Kind::Tower
    }

    /// Its name on the panel and in the map's spawns.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Gunsmith => "gunsmith",
            Kind::PowderHouse => "powder house",
            Kind::Livery => "livery",
            Kind::Saloon => "saloon",
            Kind::Mill => "stamp mill",
            Kind::Stockade => "stockade",
            Kind::Hotel => "hotel",
            Kind::Tower => "lookout tower",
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
            Kind::Mill => "MIL",
            Kind::Stockade => "STK",
            Kind::Hotel => "HTL",
            Kind::Tower => "TWR",
        }
    }

    pub fn sprite(self, team: Team) -> &'static str {
        let names: [&'static str; crate::kinds::TEAMS] = match self {
            Kind::Gunsmith => ["gunsmith_blue", "gunsmith_red", "gunsmith_green", "gunsmith_yellow"],
            Kind::PowderHouse => ["powder_house_blue", "powder_house_red", "powder_house_green", "powder_house_yellow"],
            Kind::Livery => ["livery_blue", "livery_red", "livery_green", "livery_yellow"],
            Kind::Saloon => ["saloon_blue", "saloon_red", "saloon_green", "saloon_yellow"],
            Kind::Mill => ["mill_blue", "mill_red", "mill_green", "mill_yellow"],
            Kind::Stockade => ["stockade_blue", "stockade_red", "stockade_green", "stockade_yellow"],
            Kind::Hotel => ["hotel_blue", "hotel_red", "hotel_green", "hotel_yellow"],
            Kind::Tower => ["tower_blue", "tower_red", "tower_green", "tower_yellow"],
        };
        names[team.index()]
    }

    /// Its shadow, standing, going up or in ruins, one for both teams: a
    /// silhouette drawn with `Blend::Darker`, so its keys do not matter.
    pub fn shadow(self) -> &'static str {
        match self {
            Kind::Gunsmith => "gunsmith_shadow",
            Kind::PowderHouse => "powder_house_shadow",
            Kind::Livery => "livery_shadow",
            Kind::Saloon => "saloon_shadow",
            Kind::Mill => "mill_shadow",
            Kind::Stockade => "stockade_shadow",
            Kind::Hotel => "hotel_shadow",
            Kind::Tower => "tower_shadow",
        }
    }

    /// Its picture on the panel's build button.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Gunsmith => "icon_gunsmith",
            Kind::PowderHouse => "icon_powder_house",
            Kind::Livery => "icon_livery",
            Kind::Saloon => "icon_saloon",
            Kind::Mill => "icon_mill",
            Kind::Stockade => "icon_stockade",
            Kind::Hotel => "icon_hotel",
            Kind::Tower => "icon_tower",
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
        squads::Kind::Supply => &[Kind::Livery],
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
    /// Its side; on a claim's lot, of the side that built it last.
    pub team: Team,
    /// Its kind; on a claim's lot, of the upgrade built there last, a mill
    /// before any.
    pub kind: Kind,
    /// The middle of its lot.
    pub pos: Vec2,
    pub hp: f32,
    pub stage: Stage,
    /// The claim whose lot it is, or none for a lot by a fort.
    #[serde(default)]
    pub claim: Option<u32>,
    /// The upgrades bought at it, a shop by a fort; lost when it burns.
    #[serde(default)]
    pub bought: Vec<crate::improvements::Bought>,
    /// A tower's shots left, and the steps until it can fire again.
    #[serde(default)]
    pub ammo: u32,
    #[serde(default)]
    pub reload: u32,
}

/// The side of a tower's footprint, its posts, in pixels.
pub const TOWER_FOOT: f32 = 12.0;

impl Building {
    /// Its walls: the lot, or a tower's posts.
    pub fn rect(&self) -> Rect {
        let side = if self.kind.field() { TOWER_FOOT } else { LOT };
        Rect::centered(self.pos, side, side)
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

/// `team`'s building of `kind` by its fort.
pub fn of(terrain: &Terrain, team: Team, kind: Kind) -> Option<&Building> {
    terrain.buildings.iter().find(|b| b.claim.is_none() && !b.kind.field() && b.team == team && b.kind == kind)
}

/// Whether `building` is one of the fort's, on its lot: not on a claim, nor
/// in the field.
pub fn by_fort(building: &Building) -> bool {
    building.claim.is_none() && !building.kind.field()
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
    let Some(id) = of(&world.terrain, team, kind).map(|b| b.id) else { return false };
    begin(world, id, team, kind, events);
    true
}

/// The building `id` begun by `team` as a `kind`, for its cost.
fn begin(world: &mut World, id: u32, team: Team, kind: Kind, events: &mut Vec<Event>) {
    let bt = &world.tuning.buildings;
    world.economy.money[team.index()] -= bt.cost(kind);
    let (steps, hp) = (bt.build_steps.max(1), bt.start_hp.min(bt.hp));
    if let Some(building) = world.terrain.buildings.iter_mut().find(|b| b.id == id) {
        building.team = team;
        building.kind = kind;
        building.stage = Stage::Rising { left: steps };
        building.hp = hp;
        building.bought.clear();
        events.push(Event::BuildStarted { building: id, team, kind });
    }
}

/// `team`'s `kind` standing at once, at no cost: for the starts and tests.
pub fn raise(terrain: &mut Terrain, team: Team, kind: Kind, tuning: &BuildingsTuning) {
    if let Some(building) = terrain.buildings.iter_mut().find(|b| by_fort(b) && b.team == team && b.kind == kind) {
        building.stage = Stage::Standing;
        building.hp = tuning.hp;
    }
}

/// The lot of the claim `claim` that `team` builds on, and what is on it: the
/// claim's one, or of the middle claim's two, the one on `team`'s half.
pub fn lot_of(terrain: &Terrain, claim: u32, team: Team) -> Option<&Building> {
    let shared = lots(terrain, claim).count() == 1;
    lots(terrain, claim).find(|b| shared || b.team == team)
}

/// Every lot of the claim `claim`: one, or the middle claim's two.
pub fn lots(terrain: &Terrain, claim: u32) -> impl Iterator<Item = &Building> {
    terrain.buildings.iter().filter(move |b| b.claim == Some(claim))
}

/// Whether the claim `claim` has an upgrade of `kind` standing. Only its
/// holder's can stand.
pub fn upgraded(terrain: &Terrain, claim: u32, kind: Kind) -> bool {
    lots(terrain, claim).any(|b| b.kind == kind && b.stage == Stage::Standing)
}

/// The steps `team` has still to hold the claim `claim` before it can upgrade
/// it: 0 once it can, none if it does not hold it.
pub fn hold_left(terrain: &Terrain, team: Team, claim: u32, tuning: &BuildingsTuning) -> Option<u32> {
    let claim = terrain.claims.iter().find(|c| c.id == claim && c.owner == Some(team))?;
    Some(tuning.hold_steps.saturating_sub(claim.held))
}

/// Whether `team` can start a `kind` on the claim `claim` now: it holds the
/// claim and has held it long enough, its fort stands, the lot is empty or a
/// ruin, and it has the money.
pub fn can_upgrade(world: &World, team: Team, claim: u32, kind: Kind) -> bool {
    let bt = &world.tuning.buildings;
    let free = lot_of(&world.terrain, claim, team).is_some_and(|b| matches!(b.stage, Stage::Lot | Stage::Ruin));
    kind.on_claim()
        && free
        && hold_left(&world.terrain, team, claim, bt) == Some(0)
        && world.terrain.fort(team).hp > 0.0
        && world.economy.money(team) >= bt.cost(kind)
}

/// `team` starts a `kind` going up on the claim `claim`'s lot, for its cost,
/// if it can. Whether it did.
pub fn upgrade(world: &mut World, team: Team, claim: u32, kind: Kind, events: &mut Vec<Event>) -> bool {
    if !can_upgrade(world, team, claim, kind) {
        return false;
    }
    let Some(id) = lot_of(&world.terrain, claim, team).map(|b| b.id) else { return false };
    begin(world, id, team, kind, events);
    true
}

/// `team`'s `kind` standing on the claim `claim` at once, at no cost: for the
/// starts and tests. The claim is not given to `team`.
pub fn raise_upgrade(terrain: &mut Terrain, claim: u32, team: Team, kind: Kind, tuning: &BuildingsTuning) {
    let Some(id) = lot_of(terrain, claim, team).map(|b| b.id) else { return };
    if let Some(building) = terrain.buildings.iter_mut().find(|b| b.id == id) {
        building.team = team;
        building.kind = kind;
        building.stage = Stage::Standing;
        building.hp = tuning.hp;
    }
}

/// The claim `claim`'s upgrade burnt, if it is up: its claim was lost.
pub fn burn_upgrade(buildings: &mut [Building], claim: u32, events: &mut Vec<Event>) {
    for building in buildings.iter_mut().filter(|b| b.claim == Some(claim) && b.up()) {
        building.stage = Stage::Ruin;
        building.hp = 0.0;
        events.push(Event::BuildingLost { building: building.id, team: building.team, kind: building.kind });
    }
}

/// What a claim pays its holder each pay, `pay` for its kind: more with a mill.
pub fn claim_pay(terrain: &Terrain, claim: &Claim, pay: u32, tuning: &BuildingsTuning) -> u32 {
    if upgraded(terrain, claim.id, Kind::Mill) {
        (pay as f32 * tuning.mill_pay).round() as u32
    } else {
        pay
    }
}

/// Whether a claim's stockade stands, so it cannot be taken.
pub fn guarded(terrain: &Terrain, claim: &Claim) -> bool {
    upgraded(terrain, claim.id, Kind::Stockade)
}

/// The share of a shot's damage cut at a man of `team` at `target`, shot from
/// `shooter`, by a stockade: when he stands in the ring of a claim whose
/// stockade of his side stands, and the shooter outside it.
pub fn stockade_cut(
    terrain: &Terrain,
    team: Team,
    target: Vec2,
    shooter: Vec2,
    radius: f32,
    tuning: &BuildingsTuning,
) -> f32 {
    let behind = terrain.claims.iter().any(|claim| {
        lots(terrain, claim.id).any(|b| b.team == team && b.kind == Kind::Stockade && b.stage == Stage::Standing)
            && economy::inside(claim, target, radius)
            && !economy::inside(claim, shooter, radius)
    });
    if behind { tuning.stockade_cover } else { 0.0 }
}

/// The hotel of `team` standing on the claim `claim`.
pub fn hotel(terrain: &Terrain, team: Team, claim: u32) -> Option<&Building> {
    lot_of(terrain, claim, team).filter(|b| b.team == team && b.kind == Kind::Hotel && b.stage == Stage::Standing)
}

/// Where a recruit from a hotel stands first, and the way he walks out: out of
/// the side of its lot that faces its claim, toward the claim.
pub fn hotel_door(terrain: &Terrain, hotel: &Building, spacing: f32) -> (Vec2, Vec2) {
    let claim = terrain.claims.iter().find(|claim| Some(claim.id) == hotel.claim).map_or(hotel.pos, |c| c.pos);
    let out = if claim.x < hotel.pos.x { vec2(-1.0, 0.0) } else { vec2(1.0, 0.0) };
    (terrain.nearest_open(hotel.pos + out * (LOT / 2.0 + spacing + 1.0)), out)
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

/// The steps a recruit of `kind` of `team` trains: `economy.train_steps` for
/// each 100 of its kind's cost, fewer with a saloon.
pub fn train_steps(world: &World, team: Team, kind: squads::Kind) -> u32 {
    let base = world.tuning.economy.train_steps as f32 * world.tuning.squads.of(kind).cost as f32 / 100.0;
    let saloon = if standing(&world.terrain, team, Kind::Saloon) { world.tuning.buildings.saloon_train } else { 1.0 };
    ((base * saloon).round() as u32).max(1)
}

/// The steps between men back by `team`'s fort: fewer with a saloon, and
/// fewer again with its doctor.
pub fn mend_every(terrain: &Terrain, team: Team, tuning: &crate::Tuning) -> u32 {
    let every = tuning.forts.mend_every as f32;
    let saloon = if standing(terrain, team, Kind::Saloon) { tuning.buildings.saloon_mend } else { 1.0 };
    let doctor = crate::improvements::mend_share(terrain, tuning, team);
    ((every * saloon * doctor).round() as u32).max(1)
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
    // A tower burnt last step is gone: it had no lot.
    terrain.buildings.retain(|b| !(b.kind.field() && b.stage == Stage::Ruin));
    for building in terrain.buildings.iter_mut() {
        if building.up() && building.hp <= 0.0 {
            building.stage = Stage::Ruin;
            building.hp = 0.0;
            building.bought.clear();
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
/// going up, those it has gained by now. A tower's are `works.tower_hp`.
pub fn most_hp(building: &Building, tuning: &crate::Tuning) -> f32 {
    let bt = &tuning.buildings;
    match building.stage {
        _ if building.kind.field() => tuning.works.tower_hp,
        Stage::Rising { left } => {
            let done = bt.build_steps.saturating_sub(left) as f32 / bt.build_steps.max(1) as f32;
            (bt.start_hp + bt.hp * done).min(bt.hp)
        }
        _ => bt.hp,
    }
}

/// Where a building burns, from its middle, blue's way round.
const FIRES: [(f32, f32); 2] = [(-7.0, -14.0), (8.0, -6.0)];

/// Whether a building is drawn mirrored: a fort's buildings are, with red's
/// fort; a claim's upgrades are not.
fn flipped(building: &Building) -> bool {
    building.team == Team::Red && building.claim.is_none()
}

/// A building's shadow, its silhouette to the bottom right after any flip,
/// darkening what is under it one step of its ramp. An empty lot casts none.
/// `terrain::Terrain::draw` draws every shadow in one run before the buildings.
pub fn draw_shadow(d: &mut DrawList, building: &Building) {
    if building.stage != Stage::Lot {
        d.sprite(building.kind.shadow(), building.pos + terrain::SHADOW_AT)
            .frame(frame(building))
            .flip_x(flipped(building))
            .blend(Blend::Darker)
            .tag("shadow", building.id);
    }
}

/// A building on its lot, its fires as it is hurt and its smoke as a ruin; and
/// over it, the work done while it goes up and its hit points once hurt; over
/// a tower, its shots under them. Its shadow is `draw_shadow`'s.
pub fn draw(d: &mut DrawList, building: &Building, tick: u32, full: &crate::Tuning) {
    let tuning = &full.buildings;
    let flip = flipped(building);
    let id = building.id;
    let side = if flip { -1.0 } else { 1.0 };
    d.sprite(building.kind.sprite(building.team), building.pos).frame(frame(building)).flip_x(flip).tag("building", id);
    let top = most_hp(building, full);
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
    let over = if building.kind.field() { 46.0 } else if rising { 22.0 } else { 38.0 };
    let top = (building.pos.y - over).floor();
    let x = (building.pos.x - 12.0).floor();
    let bar = |d: &mut DrawList, y: f32, share: f32, color: Color| {
        d.rect(Rect::new(x - 1.0, y - 1.0, 26.0, 4.0), Color::hex(0x1a1c2c)).tag("building_bar", id);
        d.rect(Rect::new(x, y, (24.0 * share).ceil().max(1.0), 2.0), color).tag("building_bar", id);
    };
    if let Stage::Rising { left } = building.stage {
        let done = 1.0 - left as f32 / tuning.build_steps.max(1) as f32;
        bar(d, top - 4.0, done, Color::hex(0xf2c23e));
    }
    let most = most_hp(building, full);
    let hurt = building.up() && building.hp < most && building.stage == Stage::Standing;
    if hurt {
        bar(d, top, building.hp / most, building.team.color());
    }
    if building.kind.field() && building.stage == Stage::Standing {
        let shots = building.ammo as f32 / full.works.tower_shots.max(1) as f32;
        bar(d, top + 4.0, shots, Color::hex(0xf2c23e));
    }
    // On its roof's peak, or over the bar when it shows.
    draw_bought(d, building, if hurt { top - 6.0 } else { top });
}

/// Over a shop's roof, a mark for each upgrade bought at it, left to right in
/// the order bought: gold once it has come, an outline while it comes.
fn draw_bought(d: &mut DrawList, building: &Building, y: f32) {
    let n = building.bought.len() as f32;
    for (i, bought) in building.bought.iter().enumerate() {
        let x = (building.pos.x - n * 3.0 + i as f32 * 6.0).floor();
        let mark = Rect::new(x, y, 5.0, 5.0);
        d.rect(mark, Color::hex(0x1a1c2c)).tag("bought", building.id);
        let inside = Rect::new(x + 1.0, y + 1.0, 3.0, 3.0);
        if bought.left == 0 {
            d.rect(inside, Color::hex(0xf2c23e)).tag("bought", building.id);
        } else {
            d.rect_outline(inside, Color::hex(0xa26a16)).tag("bought", building.id);
        }
    }
}
