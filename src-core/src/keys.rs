use serde::{Deserialize, Serialize};

/// Flydigi `ControllerKey` IDs used across key tables, remap targets, macros, and gyro enable keys.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ControllerKey {
    Up = 0,
    Right = 1,
    Down = 2,
    Left = 3,
    A = 4,
    B = 5,
    Select = 6,
    X = 7,
    Y = 8,
    Start = 9,
    Lb = 10,
    Rb = 11,
    Lt = 12,
    Rt = 13,
    L3 = 14,
    R3 = 15,
    C = 16,
    Z = 17,
    M1 = 18,
    M2 = 19,
    M3 = 20,
    M4 = 21,
    Lm = 22,
    Rm = 23,
    Fn = 24,
    Turbo = 25,
    Home = 27,
}

impl ControllerKey {
    pub const ALL: &'static [ControllerKey] = &[
        Self::Up,
        Self::Right,
        Self::Down,
        Self::Left,
        Self::A,
        Self::B,
        Self::Select,
        Self::X,
        Self::Y,
        Self::Start,
        Self::Lb,
        Self::Rb,
        Self::Lt,
        Self::Rt,
        Self::L3,
        Self::R3,
        Self::C,
        Self::Z,
        Self::M1,
        Self::M2,
        Self::M3,
        Self::M4,
        Self::Lm,
        Self::Rm,
        Self::Fn,
        Self::Turbo,
        Self::Home,
    ];

    pub const REMAPPABLE: &'static [ControllerKey] = &[
        Self::M1,
        Self::M2,
        Self::M3,
        Self::M4,
        Self::Lm,
        Self::Rm,
        Self::C,
        Self::Z,
        Self::A,
        Self::B,
        Self::X,
        Self::Y,
        Self::Lb,
        Self::Rb,
        Self::Lt,
        Self::Rt,
        Self::L3,
        Self::R3,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Select,
        Self::Start,
    ];

    pub const TARGETS: &'static [ControllerKey] = &[
        Self::A,
        Self::B,
        Self::X,
        Self::Y,
        Self::Lb,
        Self::Rb,
        Self::Lt,
        Self::Rt,
        Self::L3,
        Self::R3,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Select,
        Self::Start,
    ];

    pub const GYRO_ENABLE_KEYS: &'static [ControllerKey] = &[
        Self::Lt,
        Self::Rt,
        Self::Lb,
        Self::Rb,
        Self::Lm,
        Self::Rm,
        Self::M1,
        Self::M2,
        Self::M3,
        Self::M4,
        Self::C,
        Self::Z,
        Self::L3,
        Self::R3,
        Self::A,
        Self::B,
        Self::X,
        Self::Y,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
    ];

    pub const EXTRA_BUTTONS: &'static [ControllerKey] = &[
        Self::M1,
        Self::M2,
        Self::M3,
        Self::M4,
        Self::Lm,
        Self::Rm,
        Self::C,
        Self::Z,
    ];

    pub fn from_raw(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::Up,
            1 => Self::Right,
            2 => Self::Down,
            3 => Self::Left,
            4 => Self::A,
            5 => Self::B,
            6 => Self::Select,
            7 => Self::X,
            8 => Self::Y,
            9 => Self::Start,
            10 => Self::Lb,
            11 => Self::Rb,
            12 => Self::Lt,
            13 => Self::Rt,
            14 => Self::L3,
            15 => Self::R3,
            16 => Self::C,
            17 => Self::Z,
            18 => Self::M1,
            19 => Self::M2,
            20 => Self::M3,
            21 => Self::M4,
            22 => Self::Lm,
            23 => Self::Rm,
            24 => Self::Fn,
            25 => Self::Turbo,
            27 => Self::Home,
            _ => return None,
        })
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "D-pad Up",
            Self::Right => "D-pad Right",
            Self::Down => "D-pad Down",
            Self::Left => "D-pad Left",
            Self::A => "A",
            Self::B => "B",
            Self::Select => "View",
            Self::X => "X",
            Self::Y => "Y",
            Self::Start => "Menu",
            Self::Lb => "LB",
            Self::Rb => "RB",
            Self::Lt => "LT",
            Self::Rt => "RT",
            Self::L3 => "Left stick click",
            Self::R3 => "Right stick click",
            Self::C => "C",
            Self::Z => "Z",
            Self::M1 => "M1",
            Self::M2 => "M2",
            Self::M3 => "M3",
            Self::M4 => "M4",
            Self::Lm => "LM",
            Self::Rm => "RM",
            Self::Fn => "Fn",
            Self::Turbo => "Turbo",
            Self::Home => "Home",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Up => "↑",
            Self::Right => "→",
            Self::Down => "↓",
            Self::Left => "←",
            Self::Select => "View",
            Self::Start => "Menu",
            Self::L3 => "L3",
            Self::R3 => "R3",
            other => other.name(),
        }
    }

    pub fn cli_name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Right => "right",
            Self::Down => "down",
            Self::Left => "left",
            Self::A => "a",
            Self::B => "b",
            Self::Select => "view",
            Self::X => "x",
            Self::Y => "y",
            Self::Start => "menu",
            Self::Lb => "lb",
            Self::Rb => "rb",
            Self::Lt => "lt",
            Self::Rt => "rt",
            Self::L3 => "l3",
            Self::R3 => "r3",
            Self::C => "c",
            Self::Z => "z",
            Self::M1 => "m1",
            Self::M2 => "m2",
            Self::M3 => "m3",
            Self::M4 => "m4",
            Self::Lm => "lm",
            Self::Rm => "rm",
            Self::Fn => "fn",
            Self::Turbo => "turbo",
            Self::Home => "home",
        }
    }

    pub fn parse_cli(s: &str) -> Option<Self> {
        let lower = s.trim().to_ascii_lowercase();
        if lower == "select" {
            return Some(Self::Select);
        }
        if lower == "start" {
            return Some(Self::Start);
        }
        Self::ALL
            .iter()
            .copied()
            .find(|&k| k.cli_name() == lower || k.name().to_ascii_lowercase() == lower)
    }

    pub fn is_extra(self) -> bool {
        Self::EXTRA_BUTTONS.contains(&self)
    }
}

/// Sentinel bytes stored in the mapping key table.
pub struct KeySentinel;

impl KeySentinel {
    pub const MACRO: u8 = 0x20;
    pub const KEYBOARD_MOUSE: u8 = 0xFE;
    pub const IDENTITY: u8 = 0xFF;
}
