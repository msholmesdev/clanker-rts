//! Claim Jumpers: a real-time strategy game in the Old West. The player, blue,
//! against a computer opponent, red; squads of a few men; claims that pay the
//! side that holds them; a fort a side. docs/plan.md has the milestones and
//! AGENTS.md the map of the modules.
//!
//! `World` is the whole state, grouped by system, and its `step` and `draw`
//! call each system in a fixed order.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

pub mod ai;
pub mod buildings;
pub mod combat;
pub mod control;
pub mod economy;
pub mod figures;
pub mod hud;
pub mod improvements;
pub mod kinds;
pub mod scenarios;
pub mod squads;
pub mod stances;
pub mod terrain;
pub mod tnt;
pub mod tooltips;
pub mod view;
pub mod wagons;

use ai::{Ai, AiTuning};
use buildings::BuildingsTuning;
use combat::Combat;
use control::Control;
use economy::{Economy, EconomyTuning, FortsTuning};
use hud::Action;
use improvements::ImprovementsTuning;
use squads::{Kind, Order, Squad, SquadsTuning, Team};
use terrain::{CoverTuning, Terrain};
use tnt::TntTuning;
use view::ViewTuning;
use wagons::Wagons;

/// The numbers a person tunes while watching, a table a system.
/// `tuning.toml` is the only place the values live.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// `title`, or a start of `scenarios`, which skips the title.
    pub start: String,
    pub view: ViewTuning,
    pub squads: SquadsTuning,
    pub cover: CoverTuning,
    pub economy: EconomyTuning,
    pub forts: FortsTuning,
    pub buildings: BuildingsTuning,
    pub improvements: ImprovementsTuning,
    pub tnt: TntTuning,
    pub ai: AiTuning,
}

impl Default for Tuning {
    /// The embedded `tuning.toml`. Panics if that file is not a complete tuning,
    /// which any test that makes a world would catch.
    fn default() -> Self {
        match parse_tuning(include_str!("../tuning.toml")) {
            Ok(tuning) => tuning,
            Err(error) => panic!("tuning.toml: {error}"),
        }
    }
}

/// A fact the game emits during a step.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// The title screen was left for play.
    Started,
    Paused,
    Resumed,
    /// The selected squads were given an order by the right button.
    Ordered { squads: u32, attack: bool },
    /// A man of the squad fired.
    Shot { squad: u32, kind: Kind },
    /// A dynamiter of the squad threw a stick.
    Thrown { squad: u32 },
    /// A stick thrown by the team blew, at x, y.
    Blast { team: Team, x: i32, y: i32 },
    /// A blast broke the fence or barrel: it gives no cover now.
    CoverBroken { cover: u32 },
    /// A man of the squad fell.
    ManDown { squad: u32 },
    /// A squad not under fire before was shot or thrown at, at x, y; a side
    /// hears it no more often than `squads.alert_every`.
    UnderFire { squad: u32, team: Team, x: i32, y: i32 },
    /// The squad's last man fell.
    SquadLost { squad: u32, team: Team },
    /// A side stood on a claim alone long enough to take it.
    ClaimTaken { claim: u32, team: Team },
    /// A side was paid for its claims and its fort.
    Paid { team: Team, amount: u32 },
    /// A squad came out of its side's fort.
    Recruited { squad: u32, team: Team, kind: Kind },
    /// A man came out of the fort to a squad standing by it.
    Reinforced { squad: u32, team: Team },
    /// A side began a building on its lot.
    BuildStarted { building: u32, team: Team, kind: buildings::Kind },
    /// It is up.
    Built { building: u32, team: Team, kind: buildings::Kind },
    /// It burnt, up or going up, and the upgrades it had with it.
    BuildingLost { building: u32, team: Team, kind: buildings::Kind },
    /// A side bought an upgrade at its shop.
    Bought { team: Team, improvement: improvements::Improvement },
    /// It came: the side has it.
    Improved { team: Team, improvement: improvements::Improvement },
    /// The side's fort fell: the match is over.
    FortDestroyed { team: Team },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    Title,
    Play,
    Paused,
    /// Red's fort fell.
    Won,
    /// Blue's fort fell.
    Lost,
}

/// Steps the win or the loss shows before a click leaves it, so a click meant
/// for the battle does not.
pub const END_HOLD: u32 = 60;

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// Steps since frame 0.
    pub tick: u32,
    /// Steps of play: it stands still behind the title, the pause and the end,
    /// so what combat times by it, such as a fuse, waits too.
    pub clock: u32,
    pub screen: Screen,
    /// The tick the screen last changed on.
    pub screen_since: u32,
    pub ids: Ids,
    pub terrain: Terrain,
    /// Both sides' squads, in the order they were raised.
    pub squads: Vec<Squad>,
    pub combat: Combat,
    pub wagons: Wagons,
    pub economy: Economy,
    /// The computer's mind, a side.
    pub ai: Ai,
    pub control: Control,
    /// The input of the last step, for `newly_pressed`.
    pub prev_input: Input,
}

impl World {
    pub fn squad(&self, id: u32) -> Option<&Squad> {
        self.squads.iter().find(|squad| squad.id == id)
    }

    pub fn squads_of(&self, team: Team) -> impl Iterator<Item = &Squad> {
        self.squads.iter().filter(move |squad| squad.team == team)
    }

    fn show(&mut self, screen: Screen) {
        self.screen = screen;
        self.screen_since = self.tick;
    }

    /// Back to the title, with a new match behind it, the tuning kept.
    fn back_to_title(&mut self) {
        let mut tuning = self.tuning.clone();
        let start = std::mem::replace(&mut tuning.start, "title".into());
        let seed = u64::from(self.rng.u32());
        *self = World::new(seed, tuning);
        self.tuning.start = start;
    }

    /// What a panel button does.
    fn act(&mut self, action: Action, events: &mut Vec<Event>) {
        match action {
            Action::Stop => control::stop(&mut self.control, &mut self.squads),
            Action::Throw => self.control.aiming = !self.control.aiming,
            Action::Stance => control::turn_stance(&self.control, &mut self.squads),
            Action::Recruit { kind } => {
                economy::recruit_at(self, Team::Blue, kind, self.control.claim, events);
            }
            Action::Build { building } => {
                buildings::build(self, Team::Blue, building, events);
            }
            Action::Upgrade { kind } => {
                if let Some(claim) = self.control.claim {
                    buildings::upgrade(self, Team::Blue, claim, kind, events);
                }
            }
            Action::Improve { improvement } => {
                improvements::buy(self, Team::Blue, improvement, events);
            }
        }
    }

    /// A full squad standing about `pos`; its id.
    pub fn spawn(&mut self, team: Team, kind: Kind, pos: Vec2) -> u32 {
        let id = self.ids.next_id();
        self.squads.push(Squad::new(id, team, kind, pos, &self.tuning.squads));
        id
    }
}

impl Game for World {
    const NAME: &'static str = "rts";
    /// The window's, the page's and the macOS app's name.
    const TITLE: &'static str = "Claim Jumpers";

    /// Every file in `assets/`, by its path from that folder.
    const ASSETS: &'static [AssetFile<'static>] = &[
        AssetFile { name: "palette.txt", bytes: include_bytes!("../assets/palette.txt") },
        AssetFile { name: "units.sprites", bytes: include_bytes!("../assets/units.sprites") },
        AssetFile { name: "units_red.sprites", bytes: include_bytes!("../assets/units_red.sprites") },
        AssetFile { name: "wagons.sprites", bytes: include_bytes!("../assets/wagons.sprites") },
        AssetFile { name: "wagons_red.sprites", bytes: include_bytes!("../assets/wagons_red.sprites") },
        AssetFile { name: "forts.sprites", bytes: include_bytes!("../assets/forts.sprites") },
        AssetFile { name: "forts_red.sprites", bytes: include_bytes!("../assets/forts_red.sprites") },
        AssetFile { name: "claims.sprites", bytes: include_bytes!("../assets/claims.sprites") },
        AssetFile { name: "shadows.sprites", bytes: include_bytes!("../assets/shadows.sprites") },
        AssetFile { name: "terrain.sprites", bytes: include_bytes!("../assets/terrain.sprites") },
        AssetFile { name: "ground.sprites", bytes: include_bytes!("../assets/ground.sprites") },
        AssetFile { name: "ui.sprites", bytes: include_bytes!("../assets/ui.sprites") },
        AssetFile { name: "tnt.sprites", bytes: include_bytes!("../assets/tnt.sprites") },
        AssetFile { name: "minimap.sprites", bytes: include_bytes!("../assets/minimap.sprites") },
        AssetFile { name: "world.map", bytes: include_bytes!("../assets/world.map") },
        AssetFile { name: "sounds/pistol.wav", bytes: include_bytes!("../assets/sounds/pistol.wav") },
        AssetFile { name: "sounds/rifle.wav", bytes: include_bytes!("../assets/sounds/rifle.wav") },
        AssetFile { name: "sounds/gunner.wav", bytes: include_bytes!("../assets/sounds/gunner.wav") },
        AssetFile { name: "sounds/gatling.wav", bytes: include_bytes!("../assets/sounds/gatling.wav") },
        AssetFile { name: "sounds/blast.wav", bytes: include_bytes!("../assets/sounds/blast.wav") },
        AssetFile { name: "sounds/ricochet.wav", bytes: include_bytes!("../assets/sounds/ricochet.wav") },
        AssetFile { name: "sounds/claim.wav", bytes: include_bytes!("../assets/sounds/claim.wav") },
        AssetFile { name: "sounds/recruit.wav", bytes: include_bytes!("../assets/sounds/recruit.wav") },
        AssetFile { name: "sounds/win.wav", bytes: include_bytes!("../assets/sounds/win.wav") },
        AssetFile { name: "sounds/loss.wav", bytes: include_bytes!("../assets/sounds/loss.wav") },
        AssetFile { name: "sounds/hammer.wav", bytes: include_bytes!("../assets/sounds/hammer.wav") },
    ];
    const CANVAS_SIZE: (u32, u32) = (480, 270);
    const POINTER: bool = true;
    const KEYS: bool = true;

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let mut ids = Ids::new();
        let terrain = Terrain::new(Map::load::<World>("world"), &mut ids, &tuning.cover, tuning.forts.hp);
        let start = tuning.start.clone();
        let economy = Economy::new(&tuning.economy);
        let mut world = World {
            rng: Rng::new(seed),
            tuning,
            tick: 0,
            clock: 0,
            screen: Screen::Title,
            screen_since: 0,
            ids,
            terrain,
            squads: Vec::new(),
            combat: Combat::default(),
            wagons: Wagons::default(),
            economy,
            ai: Ai::default(),
            control: Control::new(Vec2::ZERO),
            prev_input: Input::NONE,
        };
        match start.as_str() {
            "title" => scenarios::build(&mut world, "match"),
            name => {
                scenarios::build(&mut world, name);
                world.screen = Screen::Play;
            }
        }
        world
    }

    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        self.tick += 1;
        let pressed = input.newly_pressed(&self.prev_input);
        match self.screen {
            Screen::Title => {
                self.control.pointer = input.pointer;
                if pressed.start || pressed.mouse_left {
                    self.show(Screen::Play);
                    events.push(Event::Started);
                }
            }
            Screen::Paused => {
                self.control.pointer = input.pointer;
                if pressed.start {
                    self.show(Screen::Play);
                    events.push(Event::Resumed);
                }
            }
            Screen::Won | Screen::Lost => {
                self.control.pointer = input.pointer;
                if self.tick >= self.screen_since + END_HOLD && (pressed.start || pressed.mouse_left) {
                    self.back_to_title();
                }
            }
            Screen::Play if pressed.start => {
                self.control.pointer = input.pointer;
                self.show(Screen::Paused);
                events.push(Event::Paused);
            }
            Screen::Play => {
                self.clock += 1;
                let buttons = hud::buttons(self);
                let action = control::step(
                    &mut self.control,
                    &mut self.squads,
                    &self.terrain,
                    &buttons,
                    input,
                    &self.prev_input,
                    self.tick,
                    &self.tuning.view,
                    self.tuning.economy.claim_radius,
                    events,
                );
                if let Some(action) = action {
                    self.act(action, events);
                }
                ai::step(self, events);
                let arms = improvements::both_arms(&self.terrain, &self.tuning);
                squads::step(&mut self.squads, &self.terrain, &arms);
                combat::step(
                    &mut self.squads,
                    &mut self.terrain,
                    &self.tuning,
                    &mut self.rng,
                    self.clock,
                    &mut self.combat,
                    events,
                );
                buildings::step(&mut self.terrain, &mut self.combat.tnt, &self.tuning, self.clock, events);
                improvements::step(&mut self.terrain, events);
                wagons::step(&mut self.wagons, &self.squads, self.clock);
                economy::step(&mut self.economy, &mut self.squads, &mut self.terrain, &self.tuning, self.tick, events);
                control::prune(&mut self.control, &self.squads);
                control::prune_claim(&mut self.control, &self.terrain);
                control::prune_shop(&mut self.control, &self.terrain);
                ai::prune(&mut self.ai, &self.squads);
                if let Some(fort) = self.terrain.forts.iter().find(|fort| fort.hp <= 0.0) {
                    let screen = if fort.team == Team::Red { Screen::Won } else { Screen::Lost };
                    self.show(screen);
                }
            }
        }
        self.prev_input = *input;
    }

    fn draw(&self, d: &mut DrawList) {
        d.clear(Color::hex(0x1a1c2c));
        d.camera(self.control.camera);
        self.terrain.draw(d, self.tick, self.tuning.forts.hp, &self.tuning.buildings);
        economy::draw_claims(d, &self.terrain, &self.tuning, self.tick);
        tnt::draw_craters(d, &self.combat.tnt, self.clock);
        combat::draw_fallen(d, &self.combat);
        wagons::draw_dust(d, &self.wagons, self.clock);
        control::draw_fort_mark(d, &self.control, &self.terrain);
        control::draw_claim_mark(d, &self.control, &self.terrain, self.tuning.economy.claim_radius);
        figures::draw(d, &self.squads, &self.control.selected, &self.tuning.squads);
        combat::draw_tracers(d, &self.combat);
        tnt::draw(d, &self.combat.tnt, self.clock);
        control::draw_world(d, &self.control, self.tick, self.tuning.tnt.radius);
        d.camera(Vec2::ZERO);
        hud::draw(d, self);
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    fn check_invariants(&self) -> Result<(), String> {
        let camera = self.control.camera;
        if view::clamp_camera(camera) != camera {
            return Err(format!("the camera is at {camera:?}, off the world"));
        }
        for pair in self.squads.windows(2) {
            if pair[0].id >= pair[1].id {
                return Err(format!("squad {} comes after squad {}: the list is out of order", pair[1].id, pair[0].id));
            }
        }
        for squad in &self.squads {
            let kt = self.tuning.squads.of(squad.kind);
            if squad.men.is_empty() {
                return Err(format!("squad {} has no men but is still in the list", squad.id));
            }
            if squad.men.len() > kt.men as usize {
                return Err(format!("squad {} has {} men, more than a full {}", squad.id, squad.men.len(), kt.men));
            }
            if !self.terrain.open(squad.pos) {
                return Err(format!("squad {} stands at {:?}, in rock or off the map", squad.id, squad.pos));
            }
            if squad.kind.wagon() && squad.men.len() != 1 {
                return Err(format!("wagon squad {} has {} men, not the one wagon", squad.id, squad.men.len()));
            }
            for (i, man) in squad.men.iter().enumerate() {
                if !(-std::f32::consts::PI..=std::f32::consts::PI).contains(&man.heading) {
                    return Err(format!("man {i} of squad {} heads {}, out of [-pi, pi]", squad.id, man.heading));
                }
                if man.burst >= kt.shots.max(1) {
                    return Err(format!("man {i} of squad {} has {} shots left of a fire of {}", squad.id, man.burst, kt.shots));
                }
                if man.hp <= 0.0 || man.hp > kt.hp {
                    return Err(format!("man {i} of squad {} has {} hit points, out of (0, {}]", squad.id, man.hp, kt.hp));
                }
                if !self.terrain.open(man.pos) {
                    return Err(format!("man {i} of squad {} stands at {:?}, in rock or off the map", squad.id, man.pos));
                }
            }
        }
        for cover in &self.terrain.cover {
            let full = match cover.kind {
                terrain::CoverKind::Barrel => self.tuning.cover.barrel_hp,
                _ => self.tuning.cover.fence_hp,
            };
            if !(0.0..=full).contains(&cover.hp) {
                return Err(format!("cover {} has {} hit points, out of [0, {full}]", cover.id, cover.hp));
            }
        }
        // Timed by the clock of play.
        let tnt = &self.combat.tnt;
        let now = self.clock;
        if let Some(stick) = tnt.sticks.iter().find(|stick| stick.blows <= now || stick.lands > stick.blows) {
            return Err(format!(
                "a stick of squad {} lands on {} and blows on {}, at clock {now}",
                stick.squad, stick.lands, stick.blows
            ));
        }
        if tnt.bursts.iter().chain(&self.wagons.dust).any(|burst| burst.finished(now)) {
            return Err("a finished burst is still in the state".into());
        }
        if let Some(crater) = tnt.craters.iter().find(|crater| crater.until <= now) {
            return Err(format!("the crater at {:?} was gone on clock {}, still there on {now}", crater.pos, crater.until));
        }
        for squad in self.squads.iter().filter(|squad| !squad.kind.throws()) {
            if squad.orders.iter().any(|order| matches!(order, Order::Throw { .. })) {
                return Err(format!("squad {} of {:?} has a throw order", squad.id, squad.kind));
            }
        }
        if self.control.aiming
            && !self.control.selected.iter().any(|id| self.squad(*id).is_some_and(|squad| squad.kind.throws()))
        {
            return Err("a throw is being aimed with no dynamiters selected".into());
        }
        for team in [Team::Blue, Team::Red] {
            let side = self.ai.side(team);
            for (i, duty) in side.duties.iter().enumerate() {
                if !self.squads_of(team).any(|squad| squad.id == duty.squad) {
                    return Err(format!("{team:?}'s computer has a duty for squad {}, no squad of its", duty.squad));
                }
                if side.duties[..i].iter().any(|other| other.squad == duty.squad) {
                    return Err(format!("{team:?}'s computer has two duties for squad {}", duty.squad));
                }
            }
            if !side.duties.is_empty() && !side.on {
                return Err(format!("{team:?}'s computer is off but has duties"));
            }
        }
        for claim in &self.terrain.claims {
            if claim.progress > self.tuning.economy.take_steps {
                return Err(format!(
                    "claim {} has {} steps toward taking, more than the {} that take it",
                    claim.id, claim.progress, self.tuning.economy.take_steps
                ));
            }
            if claim.progress > 0 && (claim.taker.is_none() || claim.taker == claim.owner) {
                return Err(format!(
                    "claim {} is {} steps taken by {:?} while held by {:?}",
                    claim.id, claim.progress, claim.taker, claim.owner
                ));
            }
        }
        for fort in &self.terrain.forts {
            if !(0.0..=self.tuning.forts.hp).contains(&fort.hp) {
                return Err(format!("{:?}'s fort has {} hit points, out of [0, {}]", fort.team, fort.hp, self.tuning.forts.hp));
            }
        }
        let bt = &self.tuning.buildings;
        for building in &self.terrain.buildings {
            let ok = match building.stage {
                buildings::Stage::Lot | buildings::Stage::Ruin => building.hp == 0.0,
                buildings::Stage::Rising { left } => left > 0 && left <= bt.build_steps && building.hp <= bt.hp,
                buildings::Stage::Standing => (0.0..=bt.hp).contains(&building.hp),
            };
            if !ok {
                return Err(format!(
                    "{:?}'s {} is {:?} with {} hit points, of {}",
                    building.team,
                    building.kind.name(),
                    building.stage,
                    building.hp,
                    bt.hp
                ));
            }
            if self.terrain.open(building.pos) {
                return Err(format!("{:?}'s {} stands on open ground", building.team, building.kind.name()));
            }
            let on_claim = building.kind.on_claim();
            if building.claim.is_some() != on_claim {
                return Err(format!("{:?}'s {} is on the wrong lot", building.team, building.kind.name()));
            }
            if let Some(id) = building.claim
                && building.up()
                && !self.terrain.claims.iter().any(|claim| claim.id == id && claim.owner == Some(building.team))
            {
                return Err(format!("{:?}'s {} is up on claim {id}, which it does not hold", building.team, building.kind.name()));
            }
        }
        let chosen = [
            self.control.fort,
            self.control.claim.is_some(),
            self.control.shop.is_some(),
            !self.control.selected.is_empty(),
        ];
        if chosen.iter().filter(|chosen| **chosen).count() > 1 {
            return Err(format!("more than one of the fort, a claim, a shop and squads are selected: {chosen:?}"));
        }
        if let Some(kind) = self.control.shop
            && !buildings::standing(&self.terrain, Team::Blue, kind)
        {
            return Err(format!("blue's {} is selected but does not stand", kind.name()));
        }
        let it = &self.tuning.improvements;
        for building in &self.terrain.buildings {
            if !building.bought.is_empty() && (building.claim.is_some() || building.stage != buildings::Stage::Standing) {
                return Err(format!("{:?}'s {} has upgrades but is no shop standing", building.team, building.kind.name()));
            }
            for (i, bought) in building.bought.iter().enumerate() {
                if bought.improvement.shop() != building.kind || bought.left > it.order_steps.max(1) {
                    return Err(format!("{:?}'s {} has {bought:?}", building.team, building.kind.name()));
                }
                if building.bought[..i].iter().any(|other| other.improvement == bought.improvement) {
                    return Err(format!("{:?}'s {} has {:?} twice", building.team, building.kind.name(), bought.improvement));
                }
            }
        }
        if let Some(id) = self.control.claim
            && !self.terrain.claims.iter().any(|claim| claim.id == id && claim.owner == Some(Team::Blue))
        {
            return Err(format!("claim {id} is selected but blue does not hold it"));
        }
        let fallen = self.terrain.forts.iter().find(|fort| fort.hp <= 0.0).map(|fort| fort.team);
        let over = match self.screen {
            Screen::Won => Some(Team::Red),
            Screen::Lost => Some(Team::Blue),
            _ => None,
        };
        if fallen != over {
            return Err(format!("the fort fallen is {fallen:?} but the screen is {:?}", self.screen));
        }
        for id in &self.control.selected {
            if !self.squads_of(Team::Blue).any(|squad| squad.id == *id) {
                return Err(format!("squad {id} is selected but is no blue squad"));
            }
        }
        Ok(())
    }

    fn sound(event: &Event) -> Option<&'static str> {
        match event {
            Event::Shot { kind: Kind::Pistolero, .. } => Some("pistol"),
            Event::Shot { kind: Kind::Rifleman, .. } => Some("rifle"),
            Event::Shot { kind: Kind::Gunner, .. } => Some("gunner"),
            Event::Shot { kind: Kind::Gatling, .. } => Some("gatling"),
            Event::Blast { .. } => Some("blast"),
            Event::UnderFire { team: Team::Blue, .. } => Some("ricochet"),
            Event::ClaimTaken { .. } => Some("claim"),
            Event::BuildStarted { team: Team::Blue, .. } | Event::Built { team: Team::Blue, .. } => Some("hammer"),
            // Red's recruits are out of the player's sight.
            Event::Recruited { team: Team::Blue, .. } => Some("recruit"),
            Event::FortDestroyed { team: Team::Red } => Some("win"),
            Event::FortDestroyed { team: Team::Blue } => Some("loss"),
            _ => None,
        }
    }

    fn goals(&self, goals: &mut Goals) {
        goals.reach("claim_taken", self.terrain.claims.iter().any(|claim| claim.owner == Some(Team::Blue)));
        goals.reach("recruited", self.squads_of(Team::Blue).count() > 3);
        goals.reach("built", self.terrain.buildings.iter().any(|b| b.claim.is_none() && b.team == Team::Blue && b.up()));
        goals.reach("upgraded", self.terrain.buildings.iter().any(|b| b.claim.is_some() && b.team == Team::Blue && b.up()));
        goals.reach("improved", improvements::has(&self.terrain, Team::Blue, improvements::Improvement::Repeaters));
        goals.reach("won", self.screen == Screen::Won);
    }
}
