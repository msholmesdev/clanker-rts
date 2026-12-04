//! Claim Jumpers: a real-time strategy game in the Old West. The player, blue,
//! against a computer opponent or a second player, red; squads of a few men;
//! claims that pay the side that holds them; a fort a side. docs/plan.md has
//! the milestones and AGENTS.md the map of the modules.
//!
//! `World` is the whole state, grouped by system, and its `step_players` and
//! `draw_seat` call each system in a fixed order.
//!
//! Two seats (A97's lockstep): seat 0 plays blue and seat 1 red, each with its
//! own `Control`, its camera, selection and previous input. Red's computer
//! plays red until seat 1 gives any input, and then gives it over for good.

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
pub mod modes;
pub mod scenarios;
pub mod squads;
pub mod stances;
pub mod terrain;
pub mod tnt;
pub mod tooltips;
pub mod view;
pub mod wagons;
pub mod works;

use ai::{Ai, AiTuning};
use buildings::BuildingsTuning;
use combat::Combat;
use control::Control;
use economy::{Economy, EconomyTuning, FortsTuning};
use hud::Action;
use improvements::ImprovementsTuning;
use modes::Mode;
use squads::{Kind, Order, Squad, SquadsTuning, Team};
use terrain::{CoverTuning, Terrain};
use tnt::TntTuning;
use view::ViewTuning;
use wagons::Wagons;
use works::{Works, WorksTuning};

/// The numbers a person tunes while watching, a table a system.
/// `tuning.toml` is the only place the values live.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// `title`, or a start of `scenarios`, which skips the title.
    pub start: String,
    /// The kind of match: its map, its sides and who is allied with whom. The
    /// title's buttons change it.
    #[serde(default)]
    pub mode: Mode,
    pub view: ViewTuning,
    pub squads: SquadsTuning,
    pub cover: CoverTuning,
    pub economy: EconomyTuning,
    pub forts: FortsTuning,
    pub buildings: BuildingsTuning,
    pub improvements: ImprovementsTuning,
    pub tnt: TntTuning,
    pub works: WorksTuning,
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
    /// Seat 0 chose how well the computer plays red, on the title.
    LevelChosen { level: ai::Level },
    Paused,
    Resumed,
    /// The selected squads were given an order by the right button.
    Ordered { squads: u32, attack: bool },
    /// A man of the squad fired, from x, y.
    Shot { squad: u32, kind: Kind, x: i32, y: i32 },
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
    /// A side paid for a squad: it trains at the gate or a hotel.
    Enlisted { team: Team, kind: Kind },
    /// A squad came out of its side's fort or hotel.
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
    /// A side paid for a work and marked its site.
    WorkBegun { site: u32, team: Team, work: works::Work },
    /// It was built.
    WorkDone { site: u32, team: Team, work: works::Work },
    /// No squad builds it any more: taken away, its cost paid back.
    WorkLeft { site: u32, team: Team, work: works::Work },
    /// A buried charge of the side was lit, by a foe over it or a blast.
    ChargeSprung { charge: u32, team: Team },
    /// A tower of the side fired a shot, from x, y.
    TowerShot { building: u32, team: Team, x: i32, y: i32 },
    /// It fired its last: it is silent until a supply wagon brings more.
    TowerDry { building: u32, team: Team },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    Title,
    Play,
    Paused,
    /// The match is over, and blue's alliance won it: in a duel, red's fort
    /// fell.
    Won,
    /// The match is over, and blue's alliance did not win it.
    Lost,
}

/// Steps the win or the loss shows before a click leaves it, so a click meant
/// for the battle does not.
pub const END_HOLD: u32 = 60;

/// The players: seat 0 blue, 1 red, 2 green and 3 yellow (`Team::of_seat`).
pub const SEATS: usize = 4;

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
    /// Each seat's hand, by seat: blue's, red's, green's, then yellow's.
    pub controls: [Control; SEATS],
    /// The works being built in the field.
    #[serde(default)]
    pub works: Works,
    /// The alliance that won (`Terrain::alliances`), once the match is over
    /// and one alone is left; `None` while it goes on, or when it ended with
    /// every person's fort fallen and the computer's sides still fighting.
    #[serde(default)]
    pub winner: Option<u8>,
}

impl World {
    /// Seat `seat`'s hand keeps to its side and to the world.
    fn check_control(&self, seat: usize, control: &Control) -> Result<(), String> {
        let team = Team::of_seat(seat);
        let name = team.name();
        if control.team != team {
            return Err(format!("seat {seat}'s hand plays {:?}, not {team:?}", control.team));
        }
        let camera = control.camera;
        if view::clamp_camera(camera) != camera {
            return Err(format!("seat {seat}'s camera is at {camera:?}, off the world"));
        }
        if control.aiming && !control.selected.iter().any(|id| self.squad(*id).is_some_and(|squad| squad.kind.throws())) {
            return Err(format!("seat {seat} aims a throw with no dynamiters selected"));
        }
        if let Some(work) = control.placing {
            if control.aiming {
                return Err(format!("seat {seat} aims a throw and places a {} at once", work.name()));
            }
            if works::builders(&self.squads, team, work, &control.selected).next().is_none() {
                return Err(format!("seat {seat} places a {} with none selected to build it", work.name()));
            }
        }
        let chosen = [control.fort, control.claim.is_some(), control.shop.is_some(), !control.selected.is_empty()];
        if chosen.iter().filter(|chosen| **chosen).count() > 1 {
            return Err(format!(
                "seat {seat} has more than one of the fort, a claim, a shop and squads selected: {chosen:?}"
            ));
        }
        if let Some(kind) = control.shop
            && !buildings::standing(&self.terrain, team, kind)
        {
            return Err(format!("{name}'s {} is selected but does not stand", kind.name()));
        }
        if let Some(id) = control.claim
            && !self.terrain.claims.iter().any(|claim| claim.id == id && claim.owner == Some(team))
        {
            return Err(format!("claim {id} is selected by seat {seat} but {name} does not hold it"));
        }
        for id in control.selected.iter().chain(control.groups.iter().flatten()) {
            if !self.squads_of(team).any(|squad| squad.id == *id) {
                return Err(format!("squad {id} is selected or grouped by seat {seat} but is no {name} squad"));
            }
        }
        Ok(())
    }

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

    /// Back to the title, with a new match behind it, the tuning kept, who
    /// has played each seat, and the computer's level as the title last chose
    /// it.
    fn back_to_title(&mut self) {
        self.rebuild(self.tuning.clone());
    }

    /// On the title, a new match of `mode` behind it.
    fn choose_mode(&mut self, mode: Mode) {
        let mut tuning = self.tuning.clone();
        tuning.mode = mode;
        self.rebuild(tuning);
    }

    /// A new match of `tuning` behind the title, from a seed of this one's,
    /// with who has played each seat and the computer's level kept.
    fn rebuild(&mut self, mut tuning: Tuning) {
        let start = std::mem::replace(&mut tuning.start, "title".into());
        let seed = u64::from(self.rng.u32());
        let played = self.controls.each_ref().map(|control| control.played);
        let level = self.ai.side(Team::Red).level;
        *self = World::new(seed, tuning);
        self.tuning.start = start;
        self.set_level(level);
        for (control, played) in self.controls.iter_mut().zip(played) {
            control.played = played;
        }
        self.give_way();
    }

    /// The level of every side but blue's, red's and in a match of more,
    /// green's and yellow's: the title chooses one for all of the computer's
    /// foes and friends alike. Blue's is `ai.blue_level`, for self-play.
    fn set_level(&mut self, level: ai::Level) {
        for team in [Team::Red, Team::Green, Team::Yellow] {
            self.ai.sides[team.index()].level = level;
        }
    }

    /// The computer of red, green or yellow stops, and forgets its duties,
    /// once a person plays its seat. Blue's, in self-play, plays on beside
    /// seat 0, as it always has.
    fn give_way(&mut self) {
        for seat in 1..SEATS {
            let side = Team::of_seat(seat).index();
            if self.controls[seat].played && self.ai.sides[side].on {
                self.ai.sides[side].stand_down();
            }
        }
    }

    /// Whether `seat`'s side is in the match, with a fort: a seat whose side
    /// is not, green or yellow in a duel, watches.
    pub fn seated(&self, seat: usize) -> bool {
        self.terrain.teams().contains(&Team::of_seat(seat))
    }

    /// Whether a person plays `seat`: seat 0 always, the others once they
    /// have given input.
    pub fn person(&self, seat: usize) -> bool {
        seat == 0 || self.controls[seat].played
    }

    /// The end, if the match is over: `Some(winner)` once one alliance alone
    /// has a fort standing, the winner that alliance, or once no person has a
    /// fort standing, the winner `None` while the computer's sides fight on.
    pub fn decided(&self) -> Option<Option<u8>> {
        let terrain = &self.terrain;
        let mut standing: Vec<u8> =
            terrain.teams().into_iter().filter(|team| terrain.stands(*team)).map(|team| terrain.alliance(team)).collect();
        standing.sort_unstable();
        standing.dedup();
        if standing.len() <= 1 {
            return Some(standing.first().copied());
        }
        let anyone = (0..SEATS).any(|seat| self.person(seat) && terrain.stands(Team::of_seat(seat)));
        if anyone { None } else { Some(None) }
    }

    /// The sides whose fort has fallen while the match goes on are out: their
    /// squads scatter, their training stops, their claims are no one's, their
    /// buildings are ruins and their computer stops.
    fn rout(&mut self) {
        let out: Vec<Team> = self.terrain.teams().into_iter().filter(|team| !self.terrain.stands(*team)).collect();
        for team in out {
            self.squads.retain(|squad| squad.team != team);
            self.economy.training.retain(|training| training.team != team);
            works::rout(&mut self.works, team);
            for claim in &mut self.terrain.claims {
                if claim.owner == Some(team) {
                    claim.owner = None;
                    claim.held = 0;
                }
                if claim.taker == Some(team) {
                    claim.taker = None;
                    claim.progress = 0;
                }
            }
            for building in self.terrain.buildings.iter_mut().filter(|b| b.team == team && b.stage != buildings::Stage::Lot) {
                building.stage = buildings::Stage::Ruin;
                building.hp = 0.0;
                building.bought.clear();
            }
            self.ai.sides[team.index()].stand_down();
        }
    }

    /// What a panel button of `seat`'s does, for its side.
    fn act(&mut self, seat: usize, action: Action, events: &mut Vec<Event>) {
        let team = Team::of_seat(seat);
        match action {
            Action::Stop => control::stop(&mut self.controls[seat], &mut self.squads),
            Action::Throw => {
                let control = &mut self.controls[seat];
                control.aiming = !control.aiming;
                control.placing = None;
            }
            Action::Works => {
                let control = &mut self.controls[seat];
                control.works_page = !control.works_page;
                control.placing = None;
            }
            Action::Place { work } => {
                let control = &mut self.controls[seat];
                control.placing = if control.placing == Some(work) { None } else { Some(work) };
                control.aiming = false;
            }
            Action::Site { work, x, y, queue } => {
                let chosen = self.controls[seat].selected.clone();
                works::place(self, team, work, vec2(x as f32, y as f32), &chosen, queue, events);
            }
            Action::Stance => control::turn_stance(&self.controls[seat], &mut self.squads),
            Action::Recruit { kind } => {
                economy::recruit_at(self, team, kind, self.controls[seat].claim, events);
            }
            Action::Build { building } => {
                buildings::build(self, team, building, events);
            }
            Action::Upgrade { kind } => {
                if let Some(claim) = self.controls[seat].claim {
                    buildings::upgrade(self, team, claim, kind, events);
                }
            }
            Action::Improve { improvement } => {
                improvements::buy(self, team, improvement, events);
            }
        }
    }

    /// A full squad standing about `pos`; its id.
    pub fn spawn(&mut self, team: Team, kind: Kind, pos: Vec2) -> u32 {
        let id = self.ids.next_id();
        let mut squad = Squad::new(id, team, kind, pos, &self.tuning.squads);
        // A supply wagon comes out loaded.
        if kind == Kind::Supply {
            squad.load = self.tuning.works.supply_most;
        }
        self.squads.push(squad);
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
        AssetFile { name: "units_green.sprites", bytes: include_bytes!("../assets/units_green.sprites") },
        AssetFile { name: "units_yellow.sprites", bytes: include_bytes!("../assets/units_yellow.sprites") },
        AssetFile { name: "wagons.sprites", bytes: include_bytes!("../assets/wagons.sprites") },
        AssetFile { name: "wagons_red.sprites", bytes: include_bytes!("../assets/wagons_red.sprites") },
        AssetFile { name: "wagons_green.sprites", bytes: include_bytes!("../assets/wagons_green.sprites") },
        AssetFile { name: "wagons_yellow.sprites", bytes: include_bytes!("../assets/wagons_yellow.sprites") },
        AssetFile { name: "forts.sprites", bytes: include_bytes!("../assets/forts.sprites") },
        AssetFile { name: "forts_red.sprites", bytes: include_bytes!("../assets/forts_red.sprites") },
        AssetFile { name: "forts_green.sprites", bytes: include_bytes!("../assets/forts_green.sprites") },
        AssetFile { name: "forts_yellow.sprites", bytes: include_bytes!("../assets/forts_yellow.sprites") },
        AssetFile { name: "claims.sprites", bytes: include_bytes!("../assets/claims.sprites") },
        AssetFile { name: "shadows.sprites", bytes: include_bytes!("../assets/shadows.sprites") },
        AssetFile { name: "terrain.sprites", bytes: include_bytes!("../assets/terrain.sprites") },
        AssetFile { name: "ground.sprites", bytes: include_bytes!("../assets/ground.sprites") },
        AssetFile { name: "ui.sprites", bytes: include_bytes!("../assets/ui.sprites") },
        AssetFile { name: "ui_red.sprites", bytes: include_bytes!("../assets/ui_red.sprites") },
        AssetFile { name: "ui_green.sprites", bytes: include_bytes!("../assets/ui_green.sprites") },
        AssetFile { name: "ui_yellow.sprites", bytes: include_bytes!("../assets/ui_yellow.sprites") },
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
        AssetFile { name: "sounds/collapse.wav", bytes: include_bytes!("../assets/sounds/collapse.wav") },
        AssetFile { name: "sounds/till.wav", bytes: include_bytes!("../assets/sounds/till.wav") },
        AssetFile { name: "sounds/delivered.wav", bytes: include_bytes!("../assets/sounds/delivered.wav") },
    ];
    const CANVAS_SIZE: (u32, u32) = (480, 270);
    const POINTER: bool = true;
    const KEYS: bool = true;
    /// Blue, red, green and yellow. A seat no person plays holds nothing, or
    /// `away` in a match, and its side's computer plays it. A hosted match
    /// waits on the engine's front until all four seats are taken or the host
    /// chooses `Start with N players` (the engine's A134), so two to four
    /// people play, and the mode is chosen on the title after.
    const PLAYERS: u32 = SEATS as u32;
    /// A match is found in the hub every game shares (the engine's
    /// A140), which lists the matches and shows the two players each other's
    /// addresses, so the game names no server and has no module of its own.
    /// The match itself goes from player to player over iroh, by rollback (the
    /// engine's A128): each window steps at once with its own input and a guess
    /// of the other's, and steps again from a guess that proves wrong. On the
    /// desktop alone; the web page plays alone.
    const NETCODE: Netcode = Netcode::Rollback;

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let mut ids = Ids::new();
        let mode = tuning.mode;
        let terrain = Terrain::new(Map::load::<World>(mode.map()), &mut ids, &tuning.cover, tuning.forts.hp, mode);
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
            controls: Team::ALL.map(|team| Control::new(team, Vec2::ZERO)),
            works: Works::default(),
            winner: None,
        };
        match start.as_str() {
            "title" => scenarios::build(&mut world, "match"),
            name => {
                scenarios::build(&mut world, name);
                world.screen = Screen::Play;
            }
        }
        // Each other side's view is the twin of blue's about their forts: at
        // its own fort in a match, and in a duel red's the point twin of
        // blue's. A seat that watches looks where blue does.
        let middle = world.controls[0].camera + vec2(view::SCREEN_W / 2.0, view::VIEW_H / 2.0);
        let blue = world.terrain.fort(Team::Blue).clone();
        for seat in 1..SEATS {
            let team = Team::of_seat(seat);
            world.controls[seat].camera = match world.terrain.forts.iter().find(|fort| fort.team == team) {
                Some(fort) => view::centered_on(fort.pos + terrain::twin_offset(&blue, fort, middle - blue.pos)),
                None => world.controls[0].camera,
            };
        }
        world
    }

    /// Seat 0 alone, the others holding nothing.
    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        self.step_players(&[*input, Input::NONE, Input::NONE, Input::NONE], events);
    }

    /// Either seat starts, pauses, resumes and leaves the end. In play, every
    /// seat's hand moves its camera, selects and orders, in seat order, then
    /// every seat's panel button is done, in seat order, each seat's buttons
    /// as they were before either moved.
    fn step_players(&mut self, inputs: &[Input], events: &mut Vec<Event>) {
        let mut held = [Input::NONE; SEATS];
        for (slot, input) in held.iter_mut().zip(inputs) {
            *slot = *input;
        }
        self.tick += 1;
        for (control, input) in self.controls.iter_mut().zip(&held) {
            // A seat away (the engine's A134: no one plays it) is no person.
            control.played |= *input != Input::NONE && !input.away;
        }
        self.give_way();
        let pressed: Vec<Input> =
            self.controls.iter().zip(&held).map(|(control, input)| input.newly_pressed(&control.prev)).collect();
        let start = pressed.iter().any(|pressed| pressed.start);
        let click = pressed.iter().any(|pressed| pressed.mouse_left);
        let point = |world: &mut World| {
            for (control, input) in world.controls.iter_mut().zip(&held) {
                control.pointer = input.pointer;
            }
        };
        match self.screen {
            Screen::Title => {
                point(self);
                // Seat 0's click on a level of the title chooses it for the
                // computer's sides; either seat's click on a mode's button
                // chooses the mode; any other click, or `start`, rides.
                let level = if pressed[0].mouse_left { hud::level_at(self, 0, held[0].pointer) } else { None };
                if let Some(level) = level {
                    self.set_level(level);
                    events.push(Event::LevelChosen { level });
                }
                let chosen = held.iter().zip(&pressed).find_map(|(input, pressed)| {
                    if pressed.mouse_left { input.pointer.and_then(hud::mode_at) } else { None }
                });
                let click = pressed.iter().enumerate().any(|(seat, pressed)| pressed.mouse_left && (seat != 0 || level.is_none()));
                if let Some(mode) = chosen {
                    if mode != self.tuning.mode {
                        self.choose_mode(mode);
                    }
                } else if start || click {
                    self.show(Screen::Play);
                    events.push(Event::Started);
                }
            }
            Screen::Paused => {
                point(self);
                if start {
                    self.show(Screen::Play);
                    events.push(Event::Resumed);
                }
            }
            Screen::Won | Screen::Lost => {
                point(self);
                if self.tick >= self.screen_since + END_HOLD && (start || click) {
                    self.back_to_title();
                }
            }
            Screen::Play if start => {
                point(self);
                self.show(Screen::Paused);
                events.push(Event::Paused);
            }
            Screen::Play => {
                self.clock += 1;
                let buttons: Vec<Vec<hud::Button>> = (0..SEATS).map(|seat| hud::buttons(self, seat)).collect();
                let mut actions = Vec::new();
                for (seat, input) in held.iter().enumerate() {
                    let action = control::step(
                        &mut self.controls[seat],
                        &mut self.squads,
                        &self.terrain,
                        &self.works,
                        &buttons[seat],
                        input,
                        self.tick,
                        &self.tuning.view,
                        self.tuning.economy.claim_radius,
                        events,
                    );
                    actions.extend(action.map(|action| (seat, action)));
                }
                for (seat, action) in actions {
                    self.act(seat, action, events);
                }
                ai::step(self, events);
                let news = events.len();
                let arms = improvements::all_arms(&self.terrain, &self.tuning);
                squads::step(&mut self.squads, &self.terrain, &self.works, &arms);
                works::step(self, events);
                combat::step(
                    &mut self.squads,
                    &mut self.terrain,
                    &self.tuning,
                    &mut self.rng,
                    self.clock,
                    &mut self.combat,
                    events,
                );
                works::chain(self, events, news);
                buildings::step(&mut self.terrain, &mut self.combat.tnt, &self.tuning, self.clock, events);
                improvements::step(&mut self.terrain, events);
                wagons::step(&mut self.wagons, &self.squads, self.clock);
                economy::step(&mut self.economy, &mut self.squads, &mut self.terrain, &self.tuning, self.tick, events);
                economy::train(self, events);
                combat::ping_losses(&mut self.combat, &self.terrain, &events[news..], self.clock);
                for control in &mut self.controls {
                    control::prune(control, &self.squads);
                    control::prune_claim(control, &self.terrain);
                    control::prune_shop(control, &self.terrain);
                }
                ai::prune(&mut self.ai, &self.squads);
                match self.decided() {
                    Some(winner) => {
                        self.winner = winner;
                        let won = winner == Some(self.terrain.alliance(Team::Blue));
                        self.show(if won { Screen::Won } else { Screen::Lost });
                    }
                    None => {
                        self.rout();
                        for control in &mut self.controls {
                            control::prune(control, &self.squads);
                            control::prune_claim(control, &self.terrain);
                            control::prune_shop(control, &self.terrain);
                        }
                        ai::prune(&mut self.ai, &self.squads);
                    }
                }
            }
        }
        for (control, input) in self.controls.iter_mut().zip(&held) {
            control.prev = *input;
        }
    }

    /// Seat 0's view, blue's.
    fn draw(&self, d: &mut DrawList) {
        self.draw_seat(0, d);
    }

    /// The world through the seat's camera, its selection and marks, and its
    /// panel, for its side.
    fn draw_seat(&self, seat: u32, d: &mut DrawList) {
        let seat = (seat as usize).min(SEATS - 1);
        let control = &self.controls[seat];
        d.clear(Color::hex(0x1a1c2c));
        d.camera(control.camera);
        self.terrain.draw(d, self.tick, self.tuning.forts.hp, &self.tuning);
        economy::draw_claims(d, &self.terrain, &self.tuning, self.tick);
        works::draw_sites(d, &self.works, &self.tuning.works);
        works::draw_charges(d, &self.works, &self.terrain, control.team);
        tnt::draw_craters(d, &self.combat.tnt, self.clock);
        combat::draw_fallen(d, &self.combat);
        wagons::draw_dust(d, &self.wagons, self.clock);
        control::draw_fort_mark(d, control, &self.terrain);
        control::draw_claim_mark(d, control, &self.terrain, self.tuning.economy.claim_radius);
        figures::draw(d, &self.squads, &control.selected, &self.tuning.squads);
        combat::draw_tracers(d, &self.combat);
        tnt::draw(d, &self.combat.tnt, self.clock);
        control::draw_world(d, control, self.tick, self.tuning.tnt.radius);
        works::draw_placing(d, self, seat);
        d.camera(Vec2::ZERO);
        hud::draw(d, self, seat);
    }

    /// The seat's cursor at the live mouse (the engine's A122), after
    /// `draw_seat`: in a match the state has the pointer only after the input
    /// delay, and a cursor drawn from it trails the hand.
    fn draw_cursor(&self, seat: u32, pointer: Option<(i32, i32)>, d: &mut DrawList) {
        hud::draw_cursor(d, self, (seat as usize).min(SEATS - 1), pointer);
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    fn check_invariants(&self) -> Result<(), String> {
        for (seat, control) in self.controls.iter().enumerate() {
            self.check_control(seat, control)?;
        }
        for seat in 1..SEATS {
            let team = Team::of_seat(seat);
            if self.controls[seat].played && self.ai.sides[team.index()].on {
                return Err(format!("a person plays seat {seat}, and {}'s computer is still on", team.name()));
            }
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
            let full = self.tuning.cover.hp(cover.kind);
            if !(0.0..=full).contains(&cover.hp) {
                return Err(format!("cover {} has {} hit points, out of [0, {full}]", cover.id, cover.hp));
            }
        }
        let wt = &self.tuning.works;
        for site in &self.works.sites {
            if site.left == 0 || site.left > wt.steps(site.work).max(1) {
                return Err(format!("site {} has {} steps of work left, of {}", site.id, site.left, wt.steps(site.work)));
            }
            if !self.terrain.stands(site.team) {
                return Err(format!("site {} is {:?}'s, whose fort has fallen", site.id, site.team));
            }
        }
        for team in Team::ALL {
            let n = self.works.charges_of(team);
            if n > wt.charges_most as usize {
                return Err(format!("{team:?} has {n} charges, more than {}", wt.charges_most));
            }
        }
        if let Some(charge) = self.works.charges.iter().find(|charge| !self.terrain.stands(charge.team)) {
            return Err(format!("charge {} is {:?}'s, whose fort has fallen", charge.id, charge.team));
        }
        for squad in &self.squads {
            for order in &squad.orders {
                if let Order::Build { site } = order
                    && !self.works.sites.iter().any(|s| s.id == *site && s.team == squad.team && s.work.built_by(squad.kind))
                {
                    return Err(format!("squad {} has an order to build site {site}, no site of its side it builds", squad.id));
                }
                if matches!(order, Order::Supply { .. }) && squad.kind != Kind::Supply {
                    return Err(format!("squad {} of {:?} has an order to haul", squad.id, squad.kind));
                }
            }
            if squad.load > wt.supply_most || squad.kind != Kind::Supply && squad.load > 0 {
                return Err(format!("squad {} of {:?} carries {} shots", squad.id, squad.kind, squad.load));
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
        for team in Team::ALL {
            let side = self.ai.side(team);
            for (i, duty) in side.duties.iter().enumerate() {
                if !self.squads_of(team).any(|squad| squad.id == duty.squad) {
                    return Err(format!("{team:?}'s computer has a duty for squad {}, no squad of its", duty.squad));
                }
                if side.duties[..i].iter().any(|other| other.squad == duty.squad) {
                    return Err(format!("{team:?}'s computer has two duties for squad {}", duty.squad));
                }
            }
            if !side.on && (!side.duties.is_empty() || side.muster.is_some()) {
                return Err(format!("{team:?}'s computer is off but has duties or a muster"));
            }
            if let Some(muster) = side.muster
                && !self.terrain.open(muster.at)
            {
                return Err(format!("{team:?}'s computer musters at {:?}, in rock or off the map", muster.at));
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
            let full = if building.kind.field() { self.tuning.works.tower_hp } else { bt.hp };
            let ok = match building.stage {
                buildings::Stage::Lot | buildings::Stage::Ruin => building.hp == 0.0,
                buildings::Stage::Rising { left } => {
                    !building.kind.field() && left > 0 && left <= bt.build_steps && building.hp <= bt.hp
                }
                buildings::Stage::Standing => (0.0..=full).contains(&building.hp),
            };
            if !ok {
                return Err(format!(
                    "{:?}'s {} is {:?} with {} hit points, of {full}",
                    building.team,
                    building.kind.name(),
                    building.stage,
                    building.hp,
                ));
            }
            // A tower stands on posts over open ground; the rest on solid lots.
            if self.terrain.open(building.pos) != building.kind.field() {
                return Err(format!("{:?}'s {} stands on the wrong ground", building.team, building.kind.name()));
            }
            if building.ammo > self.tuning.works.tower_shots || !building.kind.field() && building.ammo + building.reload > 0 {
                return Err(format!("{:?}'s {} has {} shots", building.team, building.kind.name(), building.ammo));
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
        let over = matches!(self.screen, Screen::Won | Screen::Lost);
        let decided = self.decided();
        if over != decided.is_some() {
            return Err(format!("the match is decided as {decided:?} but the screen is {:?}", self.screen));
        }
        if over {
            let won = self.winner == Some(self.terrain.alliance(Team::Blue));
            if decided != Some(self.winner) || won != (self.screen == Screen::Won) {
                return Err(format!("the winner is {:?}, decided {decided:?}, on {:?}", self.winner, self.screen));
            }
        } else if self.winner.is_some() {
            return Err(format!("alliance {:?} won a match that goes on", self.winner));
        } else {
            for team in self.terrain.teams().into_iter().filter(|team| !self.terrain.stands(*team)) {
                if self.squads_of(team).next().is_some() || self.terrain.claims.iter().any(|c| c.owner == Some(team)) {
                    return Err(format!("{team:?} is out, its fort fallen, but has squads or claims"));
                }
            }
        }
        let teams = self.terrain.teams();
        if let Some(squad) = self.squads.iter().find(|squad| !teams.contains(&squad.team)) {
            return Err(format!("squad {} is {:?}'s, a side with no fort in {:?}", squad.id, squad.team, self.tuning.mode));
        }
        Ok(())
    }

    /// Seat 0's sounds, blue's.
    fn sound(event: &Event) -> Option<&'static str> {
        World::sound_seat(event, 0)
    }

    /// Every seat hears the guns, the blasts, a claim taken and a building
    /// burnt. A side's own news is its seat's alone: its men under fire, its
    /// hammers, its recruits, its upgrades bought and come, the other side's
    /// out of its sight. A fort's fall is the loss
    /// for its side's seat and the win for the other's.
    fn sound_seat(event: &Event, seat: u32) -> Option<&'static str> {
        let me = Team::of_seat(seat as usize);
        match event {
            Event::Shot { kind: Kind::Pistolero, .. } => Some("pistol"),
            Event::Shot { kind: Kind::Rifleman, .. } => Some("rifle"),
            Event::Shot { kind: Kind::Gunner, .. } => Some("gunner"),
            Event::Shot { kind: Kind::Gatling, .. } => Some("gatling"),
            Event::TowerShot { .. } => Some("rifle"),
            Event::Blast { .. } => Some("blast"),
            Event::ClaimTaken { .. } => Some("claim"),
            Event::UnderFire { team, .. } if *team == me => Some("ricochet"),
            Event::BuildStarted { team, .. } | Event::Built { team, .. } if *team == me => Some("hammer"),
            Event::Recruited { team, .. } if *team == me => Some("recruit"),
            Event::BuildingLost { .. } => Some("collapse"),
            Event::Bought { team, .. } if *team == me => Some("till"),
            Event::LevelChosen { .. } if seat == 0 => Some("till"),
            Event::Improved { team, .. } if *team == me => Some("delivered"),
            Event::WorkBegun { team, .. } | Event::WorkDone { team, .. } if *team == me => Some("hammer"),
            Event::FortDestroyed { team } if *team == me => Some("loss"),
            Event::FortDestroyed { .. } => Some("win"),
            _ => None,
        }
    }

    /// The guns and the blasts are where they were (the engine's A113): a
    /// seat hears a fight quieter the farther it is from its view, silent
    /// past `HEARING`, and to the side it is on. The news (a claim, a
    /// building lost, men under fire, the hammers, the end) has no place: a
    /// seat hears it wherever it looks.
    fn sound_at(event: &Event) -> Option<(f32, f32)> {
        match *event {
            Event::Shot { x, y, .. } | Event::TowerShot { x, y, .. } | Event::Blast { x, y, .. } => {
                Some((x as f32, y as f32))
            }
            _ => None,
        }
    }

    /// A seat hears from the middle of its view of the world.
    fn ear(&self, seat: u32) -> Option<(f32, f32)> {
        let middle = self.controls.get(seat as usize)?.camera + vec2(view::SCREEN_W / 2.0, view::VIEW_H / 2.0);
        Some((middle.x, middle.y))
    }

    fn goals(&self, goals: &mut Goals) {
        goals.reach("claim_taken", self.terrain.claims.iter().any(|claim| claim.owner == Some(Team::Blue)));
        goals.reach("recruited", self.squads_of(Team::Blue).count() > 3);
        goals.reach("built", self.terrain.buildings.iter().any(|b| buildings::by_fort(b) && b.team == Team::Blue && b.up()));
        goals.reach("upgraded", self.terrain.buildings.iter().any(|b| b.claim.is_some() && b.team == Team::Blue && b.up()));
        goals.reach("improved", improvements::has(&self.terrain, Team::Blue, improvements::Improvement::Repeaters));
        goals.reach("won", self.screen == Screen::Won);
    }
}
