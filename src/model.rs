//! Contrat de données partagé avec l'interface. Ne pas changer les noms JSON.
use serde::{Deserialize, Serialize};
use std::fmt;
pub const SIZE: usize = 8;
pub const MAX_TURNS: u32 = 80;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Team {
    Blue,
    Red,
}
impl Team {
    pub fn index(self) -> usize {
        match self {
            Self::Blue => 0,
            Self::Red => 1,
        }
    }
    pub fn other(self) -> Self {
        match self {
            Self::Blue => Self::Red,
            Self::Red => Self::Blue,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Blue => "Bleus",
            Self::Red => "Rouges",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum People {
    Romans,
    Carthaginians,
    Persians,
    Numidians,
    Greeks,
    Egyptians,
    Sumerians,
    Germans,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Soldier,
    Archer,
    Cavalry,
}
impl Kind {
    pub const ALL: &'static [Self] = &[Self::Soldier, Self::Archer, Self::Cavalry];
    pub fn label(self) -> &'static str {
        match self {
            Self::Soldier => "Soldat",
            Self::Archer => "Archer",
            Self::Cavalry => "Cavalier",
        }
    }
    pub fn base(self) -> Stats {
        match self {
            Self::Soldier => Stats {
                movement: 1,
                attack: 2,
                hp: 3,
                range: 1,
            },
            Self::Archer => Stats {
                movement: 1,
                attack: 1,
                hp: 1,
                range: 3,
            },
            Self::Cavalry => Stats {
                movement: 2,
                attack: 3,
                hp: 2,
                range: 1,
            },
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub movement: u8,
    pub attack: u8,
    pub hp: u8,
    pub range: u8,
}
impl People {
    pub fn stats(self, kind: Kind) -> Stats {
        let mut stats = kind.base();
        match (self, kind) {
            (Self::Romans, Kind::Soldier)
            | (Self::Carthaginians, Kind::Cavalry)
            | (Self::Sumerians, Kind::Soldier) => stats.hp += 1,
            (Self::Persians, Kind::Archer) => stats.range += 1,
            (Self::Numidians, Kind::Cavalry) | (Self::Germans, Kind::Soldier) => {
                stats.movement += 1
            }
            (Self::Greeks, Kind::Soldier) | (Self::Egyptians, Kind::Archer) => stats.attack += 1,
            _ => {}
        }
        stats
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Pos {
    pub x: u8,
    pub y: u8,
}
impl Pos {
    pub const fn new(x: u8, y: u8) -> Self {
        Self { x, y }
    }
    pub fn valid(self) -> bool {
        (self.x as usize) < SIZE && (self.y as usize) < SIZE
    }
    pub fn distance(self, other: Self) -> u16 {
        u16::from(self.x.abs_diff(other.x).max(self.y.abs_diff(other.y)))
    }
    pub fn neighbors(self) -> impl Iterator<Item = Self> {
        let x = self.x as i16;
        let y = self.y as i16;
        [
            (x - 1, y),
            (x + 1, y),
            (x, y - 1),
            (x, y + 1),
            (x - 1, y - 1),
            (x + 1, y - 1),
            (x - 1, y + 1),
            (x + 1, y + 1),
        ]
        .into_iter()
        .filter(|&(a, b)| a >= 0 && b >= 0 && a < SIZE as i16 && b < SIZE as i16)
        .map(|(a, b)| Self::new(a as u8, b as u8))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    Grass,
    Rock,
    Forest,
}
impl Tile {
    pub fn passable(self) -> bool {
        self == Self::Grass
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub id: u8,
    pub team: Team,
    pub kind: Kind,
    pub pos: Pos,
    pub stats: Stats,
    pub hp: u8,
    pub special_used: bool,
    pub shield: bool,
}
impl Unit {
    pub fn alive(&self) -> bool {
        self.hp > 0
    }
}
/// Effet après le déplacement facultatif. Wait termine un déplacement seul.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Effect {
    Wait,
    Attack { target: u8 },
    Guard,
    Volley { target: u8 },
    Charge { target: u8 },
}
impl Effect {
    pub fn target(self) -> Option<u8> {
        match self {
            Self::Attack { target } | Self::Volley { target } | Self::Charge { target } => {
                Some(target)
            }
            _ => None,
        }
    }
}
/// Une action représente un tour complet, et non une étape de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Action {
    Activate {
        unit: u8,
        to: Option<Pos>,
        effect: Effect,
    },
    Pass,
}
impl Action {
    pub fn unit(self) -> Option<u8> {
        match self {
            Self::Activate { unit, .. } => Some(unit),
            Self::Pass => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Playing,
    Won(Team),
    Draw,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    Recruit,
    Scout,
    Veteran,
    Commander,
    Tactician,
    Strategist,
}
impl Difficulty {
    pub fn depth(self) -> u8 {
        match self {
            Self::Recruit => 1,
            Self::Scout => 2,
            Self::Veteran => 3,
            Self::Commander => 4,
            Self::Tactician => 5,
            Self::Strategist => 6,
        }
    }
}
/// Chaque camp possède son contrôleur, indépendant du peuple.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Controller {
    Human,
    Ai {
        difficulty: Difficulty,
        parallel: bool,
    },
}
impl Controller {
    pub fn is_ai(self) -> bool {
        matches!(self, Self::Ai { .. })
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub seed: u32,
    pub peoples: [People; 2],
    pub controllers: [Controller; 2],
    pub tiles: [[Tile; SIZE]; SIZE],
    pub units: Vec<Unit>,
    pub turn: Team,
    pub last: [Option<u8>; 2],
    pub ply: u32,
    pub outcome: Outcome,
    pub log: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameError {
    Finished,
    IllegalAction,
}
impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Finished => "La partie est terminée.",
            Self::IllegalAction => "Action interdite.",
        })
    }
}
impl std::error::Error for GameError {}
