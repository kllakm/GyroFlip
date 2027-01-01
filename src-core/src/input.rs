use crate::keys::ControllerKey;
use crate::protocol::{Command, MAGIC};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One live input report (`5A A5 EF`), streamed at ~500 Hz while raw stream is enabled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputState {
    pub buttons: BTreeSet<ControllerKey>,
    /// Normalized `-1.0..=1.0`, `+Y` up.
    pub left_stick: [f64; 2],
    /// Normalized `-1.0..=1.0`, `+Y` up.
    pub right_stick: [f64; 2],
    /// `0.0..=1.0`.
    pub left_trigger: f64,
    /// `0.0..=1.0`.
    pub right_trigger: f64,
    /// Degrees per second.
    pub gyro: [f64; 3],
    /// Acceleration in `g` (`4096 = 1 g`).
    pub accel: [f64; 3],
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            buttons: BTreeSet::new(),
            left_stick: [0.0, 0.0],
            right_stick: [0.0, 0.0],
            left_trigger: 0.0,
            right_trigger: 0.0,
            gyro: [0.0, 0.0, 0.0],
            accel: [0.0, 0.0, 0.0],
        }
    }
}

const BIT_MAP: &[(usize, u8, ControllerKey)] = &[
    (11, 0x01, ControllerKey::Up),
    (11, 0x02, ControllerKey::Right),
    (11, 0x04, ControllerKey::Down),
    (11, 0x08, ControllerKey::Left),
    (11, 0x10, ControllerKey::A),
    (11, 0x20, ControllerKey::B),
    (11, 0x40, ControllerKey::Select),
    (11, 0x80, ControllerKey::X),
    (12, 0x01, ControllerKey::Y),
    (12, 0x02, ControllerKey::Start),
    (12, 0x04, ControllerKey::Lb),
    (12, 0x08, ControllerKey::Rb),
    (12, 0x10, ControllerKey::Lt),
    (12, 0x20, ControllerKey::Rt),
    (12, 0x40, ControllerKey::L3),
    (12, 0x80, ControllerKey::R3),
    (13, 0x01, ControllerKey::C),
    (13, 0x02, ControllerKey::Z),
    (13, 0x04, ControllerKey::M1),
    (13, 0x08, ControllerKey::M2),
    (13, 0x10, ControllerKey::M3),
    (13, 0x20, ControllerKey::M4),
    (13, 0x40, ControllerKey::Lm),
    (13, 0x80, ControllerKey::Rm),
    (14, 0x01, ControllerKey::Fn),
    (14, 0x02, ControllerKey::Turbo),
    (14, 0x08, ControllerKey::Home),
];

impl InputState {
    pub fn from_report(r: &[u8]) -> Option<Self> {
        if r.len() < 29 || r[0] != MAGIC[0] || r[1] != MAGIC[1] || r[2] != Command::InputReport.as_u8() {
            return None;
        }
        let s16 = |o: usize| i16::from_le_bytes([r[o], r[o + 1]]) as f64;
        let dps = 2000.0 / 32768.0;
        let mut buttons = BTreeSet::new();
        for &(offset, mask, key) in BIT_MAP {
            if r[offset] & mask != 0 {
                buttons.insert(key);
            }
        }
        Some(Self {
            buttons,
            left_stick: [s16(3) / 32767.0, s16(5) / 32767.0],
            right_stick: [s16(7) / 32767.0, s16(9) / 32767.0],
            left_trigger: r[15] as f64 / 255.0,
            right_trigger: r[16] as f64 / 255.0,
            gyro: [s16(17) * dps, s16(19) * dps, s16(21) * dps],
            accel: [s16(23) / 4096.0, s16(25) / 4096.0, s16(27) / 4096.0],
        })
    }
}
