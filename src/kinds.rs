//! The sides and the kinds of squad: what each kind is, its sprites and its
//! numbers in `[squads]`. A wagon is a squad of one: its one `Man` is the wagon,
//! with the wagon's hit points, and `wagons` turns and draws it.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

/// The sides a match can have: blue and red, the seats', and green and
/// yellow, which only the computer plays. Which fort each has, and who is
/// allied with whom, is the match's `Mode`.
pub const TEAMS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Team {
    /// Seat 0, the player.
    Blue,
    /// Seat 1: the computer, until a person in seat 1 gives input.
    Red,
    /// Seats 2 and 3, in a match of three or four: the computer, until a
    /// person in its seat gives input.
    Green,
    Yellow,
}

impl Team {
    pub const ALL: [Team; TEAMS] = [Team::Blue, Team::Red, Team::Green, Team::Yellow];

    /// The other seat's side, blue's red and red's blue; green's yellow and
    /// yellow's green. Only a duel's enemy: in a match of more, ask the
    /// terrain's `foes`.
    pub fn other(self) -> Team {
        match self {
            Team::Blue => Team::Red,
            Team::Red => Team::Blue,
            Team::Green => Team::Yellow,
            Team::Yellow => Team::Green,
        }
    }

    /// 1 for blue and green and -1 for red and yellow: an offset of blue's is
    /// red's negated, as the duel's map's twins are, so neither side's
    /// formations or rally spots lean toward the enemy more than the other's.
    pub fn sign(self) -> f32 {
        match self {
            Team::Blue | Team::Green => 1.0,
            Team::Red | Team::Yellow => -1.0,
        }
    }

    /// 0 for blue, 1 red, 2 green and 3 yellow: the index of its side in a
    /// list of `TEAMS`, and its player's seat.
    pub fn index(self) -> usize {
        match self {
            Team::Blue => 0,
            Team::Red => 1,
            Team::Green => 2,
            Team::Yellow => 3,
        }
    }

    /// "blue", "red", "green" or "yellow".
    pub fn name(self) -> &'static str {
        match self {
            Team::Blue => "blue",
            Team::Red => "red",
            Team::Green => "green",
            Team::Yellow => "yellow",
        }
    }

    /// The side the player in `seat` plays, in every mode: 0 blue, 1 red,
    /// 2 green and 3 yellow. A seat whose side has no fort in the mode, green
    /// and yellow in a duel, watches.
    pub fn of_seat(seat: usize) -> Team {
        Team::ALL[seat.min(TEAMS - 1)]
    }

    /// The team's color on the minimap, the rings and the bars.
    pub fn color(self) -> Color {
        match self {
            Team::Blue => Color::hex(0x78a4ec),
            Team::Red => Color::hex(0xec6a5e),
            Team::Green => Color::hex(0x98a466),
            Team::Yellow => Color::hex(0xf2c23e),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Fast, strong up close.
    Pistolero,
    /// Slow, strong at range.
    Rifleman,
    /// Throws TNT at a spot: no gun, a blast that hurts all in its radius.
    Dynamiter,
    /// A wagon of riflemen, fast, firing while it rolls.
    Gunner,
    /// A wagon with a Gatling gun, slow and tough, its burst strong against men.
    Gatling,
    /// A wagon of rounds for the lookout towers (`works`): no gun.
    Supply,
}

impl Kind {
    pub const ALL: [Kind; 6] =
        [Kind::Pistolero, Kind::Rifleman, Kind::Dynamiter, Kind::Gunner, Kind::Gatling, Kind::Supply];
    /// The kinds that fight: the recruit row, the computer's counters and the
    /// duels of `tests/balance.rs`.
    pub const ARMED: [Kind; 5] = [Kind::Pistolero, Kind::Rifleman, Kind::Dynamiter, Kind::Gunner, Kind::Gatling];

    /// Its name on the panel.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pistolero => "Pistoleros",
            Kind::Rifleman => "Riflemen",
            Kind::Dynamiter => "Dynamiters",
            Kind::Gunner => "Gun wagon",
            Kind::Gatling => "Gatling",
            Kind::Supply => "Supply wagon",
        }
    }

    pub fn sprite(self, team: Team) -> &'static str {
        const NAMES: [[&str; TEAMS]; 6] = [
            ["pistolero_blue", "pistolero_red", "pistolero_green", "pistolero_yellow"],
            ["rifleman_blue", "rifleman_red", "rifleman_green", "rifleman_yellow"],
            ["dynamiter_blue", "dynamiter_red", "dynamiter_green", "dynamiter_yellow"],
            ["gunner_blue", "gunner_red", "gunner_green", "gunner_yellow"],
            ["gatling_blue", "gatling_red", "gatling_green", "gatling_yellow"],
            ["supply_blue", "supply_red", "supply_green", "supply_yellow"],
        ];
        NAMES[self as usize][team.index()]
    }

    /// Its picture on the panel, in the team's colors, its origin at the
    /// bottom middle: a man, or a small wagon side on.
    pub fn icon(self, team: Team) -> &'static str {
        const GUNNER: [&str; TEAMS] = ["icon_gunner_blue", "icon_gunner_red", "icon_gunner_green", "icon_gunner_yellow"];
        const GATLING: [&str; TEAMS] =
            ["icon_gatling_blue", "icon_gatling_red", "icon_gatling_green", "icon_gatling_yellow"];
        const SUPPLY: [&str; TEAMS] = ["icon_supply_blue", "icon_supply_red", "icon_supply_green", "icon_supply_yellow"];
        match self {
            Kind::Gunner => GUNNER[team.index()],
            Kind::Gatling => GATLING[team.index()],
            Kind::Supply => SUPPLY[team.index()],
            kind => kind.sprite(team),
        }
    }

    /// Whether it fights: every kind but the supply wagon. One that does not
    /// takes no claim, is worth nothing to the computer, and fires at nothing.
    pub fn armed(self) -> bool {
        self != Kind::Supply
    }

    /// Whether its men throw TNT rather than fire.
    pub fn throws(self) -> bool {
        self == Kind::Dynamiter
    }

    /// Whether it is a wagon, a squad of one.
    pub fn wagon(self) -> bool {
        matches!(self, Kind::Gunner | Kind::Gatling | Kind::Supply)
    }

    /// Whether it fires while it walks or rolls: only the gun wagon does.
    pub fn fires_moving(self) -> bool {
        self == Kind::Gunner
    }

    /// The box a man of it fills about his `pos`: a man's feet to his hat, a
    /// wagon's bed and team, whichever way it turns.
    pub fn body(self) -> Rect {
        if self.wagon() {
            Rect::new(-18.0, -15.0, 36.0, 22.0)
        } else {
            Rect::new(-4.0, -11.0, 8.0, 12.0)
        }
    }

    /// Pixels from its `pos` to its edge, which a blast reaches sooner.
    pub fn reach(self) -> f32 {
        if self.wagon() { 6.0 } else { 0.0 }
    }
}

/// The numbers of one kind of squad.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindTuning {
    /// Men in a full squad; a wagon's is 1, the wagon.
    pub men: u32,
    /// Hit points of each man, or of the wagon.
    pub hp: f32,
    /// Pixels a second.
    pub speed: f32,
    /// How far a man shoots, in pixels.
    pub range: f32,
    /// Damage of a shot that hits a man in the open; a dynamiter's is his
    /// stick's at the middle of its blast.
    pub damage: f32,
    /// Steps between a man's fires, and up to a quarter more at random.
    pub reload: u32,
    /// Shots in one fire, `gap` steps apart, each rolled and aimed on its own:
    /// 1 for a man, the gun wagon's riflemen, the Gatling's burst.
    pub shots: u32,
    pub gap: u32,
    /// The chance a shot hits a man next to the shooter, falling to `hit_far`
    /// at the edge of the range. A dynamiter's is the chance his stick lands on
    /// the spot, not up to `tnt.scatter` off it.
    pub hit_near: f32,
    pub hit_far: f32,
    /// The share of a shot's damage it takes: 1 for a man, little for a wagon.
    /// A blast's is `tnt.wagon` for a wagon.
    pub small_arms: f32,
    /// Money to recruit a squad.
    pub cost: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SquadsTuning {
    /// Pixels between the men of a formation.
    pub spacing: f32,
    /// Radians a second a wagon turns.
    pub wagon_turn: f32,
    /// Pixels past its range from its post a fighting squad goes after an enemy.
    pub leash: f32,
    /// Steps a squad stays alarmed after a shot or a stick at it.
    pub alarm: u32,
    /// Steps at least between two alerts of a side that a squad is under fire.
    pub alert_every: u32,
    pub pistolero: KindTuning,
    pub rifleman: KindTuning,
    pub dynamiter: KindTuning,
    pub gunner: KindTuning,
    pub gatling: KindTuning,
    pub supply: KindTuning,
}

impl SquadsTuning {
    pub fn of(&self, kind: Kind) -> &KindTuning {
        match kind {
            Kind::Pistolero => &self.pistolero,
            Kind::Rifleman => &self.rifleman,
            Kind::Dynamiter => &self.dynamiter,
            Kind::Gunner => &self.gunner,
            Kind::Gatling => &self.gatling,
            Kind::Supply => &self.supply,
        }
    }

    pub fn of_mut(&mut self, kind: Kind) -> &mut KindTuning {
        match kind {
            Kind::Pistolero => &mut self.pistolero,
            Kind::Rifleman => &mut self.rifleman,
            Kind::Dynamiter => &mut self.dynamiter,
            Kind::Gunner => &mut self.gunner,
            Kind::Gatling => &mut self.gatling,
            Kind::Supply => &mut self.supply,
        }
    }
}
