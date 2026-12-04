//! The kinds of match, by the tuning's `mode`: which map, which side has
//! which of its forts, and who is allied with whom. Seat 0 plays blue, 1 red, 2
//! green and 3 yellow in every mode; a side no person plays is the
//! computer's, and a seat whose side is not in the mode watches.
//!
//! A map's forts are its spawns `fort_1` to `fort_4`, numbered by place, not
//! by side: Twin Mesas' west and east; Three Forks' west, north-east and
//! south-east; Four Corners' north-west, north-east, south-west and
//! south-east. A mode gives each a side (`slots`).

use serde::{Deserialize, Serialize};

use crate::kinds::{TEAMS, Team};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Twin Mesas: blue against red.
    #[default]
    Duel,
    /// Three Forks: blue, red and green, each alone.
    Three,
    /// Four Corners: blue and green, in the west, against red and yellow.
    Teams,
    /// Four Corners: blue and red, in the west, against green and yellow.
    Allies,
    /// Four Corners: all four, each alone.
    Free,
}

impl Mode {
    pub const ALL: [Mode; 5] = [Mode::Duel, Mode::Three, Mode::Teams, Mode::Allies, Mode::Free];

    /// The name of its map in `world.map`.
    pub fn map(self) -> &'static str {
        match self {
            Mode::Duel => "world",
            Mode::Three => "forks",
            Mode::Teams | Mode::Allies | Mode::Free => "corners",
        }
    }

    /// Its map's sprite on the minimap, in `minimap.sprites`.
    pub fn minimap(self) -> &'static str {
        match self {
            Mode::Duel => "minimap",
            Mode::Three => "minimap_forks",
            Mode::Teams | Mode::Allies | Mode::Free => "minimap_corners",
        }
    }

    /// The side of each of its map's forts, `fort_1` first.
    pub fn slots(self) -> &'static [Team] {
        match self {
            Mode::Duel => &[Team::Blue, Team::Red],
            Mode::Three => &[Team::Blue, Team::Red, Team::Green],
            Mode::Teams | Mode::Free => &[Team::Blue, Team::Red, Team::Green, Team::Yellow],
            Mode::Allies => &[Team::Blue, Team::Green, Team::Red, Team::Yellow],
        }
    }

    /// The sides in the match, by `Team::index`.
    pub fn teams(self) -> Vec<Team> {
        Team::ALL.into_iter().filter(|team| self.slots().contains(team)).collect()
    }

    /// Each side's alliance, by `Team::index`: sides of the same number fight
    /// together. A side not in the match has one of its own.
    pub fn alliances(self) -> [u8; TEAMS] {
        match self {
            Mode::Duel | Mode::Three | Mode::Free => [0, 1, 2, 3],
            Mode::Teams => [0, 1, 0, 1],
            Mode::Allies => [0, 0, 1, 1],
        }
    }

    /// Its button on the title.
    pub fn label(self) -> &'static str {
        match self {
            Mode::Duel => "1 V 1",
            Mode::Three => "1V1V1",
            Mode::Teams => "2 V 2",
            Mode::Allies => "2V2 CO-OP",
            Mode::Free => "4 ALONE",
        }
    }

    /// The line under the buttons: the map and who fights whom.
    pub fn about(self) -> &'static str {
        match self {
            Mode::Duel => "Twin Mesas: blue against red",
            Mode::Three => "Three Forks: blue, red and green, each alone",
            Mode::Teams => "Four Corners: blue and green against red and yellow",
            Mode::Allies => "Four Corners: blue and red against green and yellow",
            Mode::Free => "Four Corners: four forts, each alone",
        }
    }

    /// The text that names it in the tuning, `mode = "teams"`.
    pub fn key(self) -> &'static str {
        match self {
            Mode::Duel => "duel",
            Mode::Three => "three",
            Mode::Teams => "teams",
            Mode::Allies => "allies",
            Mode::Free => "free",
        }
    }
}
