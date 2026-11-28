//! Claim Jumpers: a real-time strategy game in the Old West. The player, blue,
//! against a computer opponent, red; squads of a few men; claims that pay the
//! side that holds them; a fort a side. docs/plan.md has the milestones and
//! AGENTS.md the map of the modules.
//!
//! `World` is the whole state, grouped by system, and its `step` and `draw`
//! call each system in a fixed order.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

pub mod combat;
pub mod control;
pub mod hud;
pub mod scenarios;
pub mod squads;
pub mod terrain;
pub mod view;

use combat::Combat;
use control::Control;
use squads::{Kind, Squad, SquadsTuning, Team};
use terrain::{CoverTuning, Terrain};
use view::ViewTuning;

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
    /// A man of the squad fell.
    ManDown { squad: u32 },
    /// The squad's last man fell.
    SquadLost { squad: u32, team: Team },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    Title,
    Play,
    Paused,
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// Steps since frame 0.
    pub tick: u32,
    pub screen: Screen,
    pub ids: Ids,
    pub terrain: Terrain,
    /// Both sides' squads, in the order they were raised.
    pub squads: Vec<Squad>,
    pub combat: Combat,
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

    /// A full squad standing about `pos`; its id.
    pub fn spawn(&mut self, team: Team, kind: Kind, pos: Vec2) -> u32 {
        let id = self.ids.next_id();
        self.squads.push(Squad::new(id, team, kind, pos, &self.tuning.squads));
        id
    }
}

impl Game for World {
    const NAME: &'static str = "rts";

    /// Every file in `assets/`, by its path from that folder.
    const ASSETS: &'static [AssetFile<'static>] = &[
        AssetFile { name: "palette.txt", bytes: include_bytes!("../assets/palette.txt") },
        AssetFile { name: "units.sprites", bytes: include_bytes!("../assets/units.sprites") },
        AssetFile { name: "units_red.sprites", bytes: include_bytes!("../assets/units_red.sprites") },
        AssetFile { name: "forts.sprites", bytes: include_bytes!("../assets/forts.sprites") },
        AssetFile { name: "forts_red.sprites", bytes: include_bytes!("../assets/forts_red.sprites") },
        AssetFile { name: "claims.sprites", bytes: include_bytes!("../assets/claims.sprites") },
        AssetFile { name: "terrain.sprites", bytes: include_bytes!("../assets/terrain.sprites") },
        AssetFile { name: "ui.sprites", bytes: include_bytes!("../assets/ui.sprites") },
        AssetFile { name: "minimap.sprites", bytes: include_bytes!("../assets/minimap.sprites") },
        AssetFile { name: "world.map", bytes: include_bytes!("../assets/world.map") },
        AssetFile { name: "sounds.toml", bytes: include_bytes!("../assets/sounds.toml") },
    ];
    const CANVAS_SIZE: (u32, u32) = (480, 270);
    const POINTER: bool = true;
    const KEYS: bool = true;

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let mut ids = Ids::new();
        let terrain = Terrain::new(Map::load::<World>("world"), &mut ids, &tuning.cover);
        let start = tuning.start.clone();
        let mut world = World {
            rng: Rng::new(seed),
            tuning,
            tick: 0,
            screen: Screen::Title,
            ids,
            terrain,
            squads: Vec::new(),
            combat: Combat::default(),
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
                    self.screen = Screen::Play;
                    events.push(Event::Started);
                }
            }
            Screen::Paused => {
                self.control.pointer = input.pointer;
                if pressed.start {
                    self.screen = Screen::Play;
                    events.push(Event::Resumed);
                }
            }
            Screen::Play if pressed.start => {
                self.control.pointer = input.pointer;
                self.screen = Screen::Paused;
                events.push(Event::Paused);
            }
            Screen::Play => {
                control::step(
                    &mut self.control,
                    &mut self.squads,
                    &self.terrain,
                    input,
                    &self.prev_input,
                    self.tick,
                    &self.tuning.view,
                    events,
                );
                squads::step(&mut self.squads, &self.terrain, &self.tuning.squads);
                combat::step(
                    &mut self.squads,
                    &self.terrain,
                    &self.tuning,
                    &mut self.rng,
                    self.tick,
                    &mut self.combat,
                    events,
                );
                control::prune(&mut self.control, &self.squads);
            }
        }
        self.prev_input = *input;
    }

    fn draw(&self, d: &mut DrawList) {
        d.clear(Color::hex(0x1a1c2c));
        d.camera(self.control.camera);
        self.terrain.draw(d, self.control.camera, self.tick);
        combat::draw_fallen(d, &self.combat);
        squads::draw(d, &self.squads, &self.control.selected, &self.tuning.squads);
        combat::draw_tracers(d, &self.combat);
        control::draw_world(d, &self.control, self.tick);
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
            for (i, man) in squad.men.iter().enumerate() {
                if man.hp <= 0.0 || man.hp > kt.hp {
                    return Err(format!("man {i} of squad {} has {} hit points, out of (0, {}]", squad.id, man.hp, kt.hp));
                }
                if !self.terrain.open(man.pos) {
                    return Err(format!("man {i} of squad {} stands at {:?}, in rock or off the map", squad.id, man.pos));
                }
            }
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
            _ => None,
        }
    }
}
