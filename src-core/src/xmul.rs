//! XMUL v5..=v10 profile codec for official Vader 5 Pro `7.2.x.x` (`GPA6`) firmware.
//!
//! Layout derived from `savely-krasovsky/flydigi-vader-5-pro-fw`:
//! - `main/mapping/format.h`
//! - `main/mapping/curve_profile.c`
//! - `main/mapping/validate.c`
//! - `main/mapping/pad_keys.h`
//! - `main/profile/defaults.c`

use crate::error::{Result, VaderError};
use crate::keys::ControllerKey;
use crate::macros::{Macro, MacroEvent, MacroPlayback, MacroStep};
use crate::profile::{
    ButtonAction, ButtonBinding, GripMotor, GripVibration, GyroActivation, GyroCurveSettings,
    GyroGateKey, GyroSettings, GyroTarget, ShiftMode, Side, StickCurve, StickSettings, TriggerGear,
    TriggerTravel, TriggerVibration, TurboConfig, TurboMode,
};
use crate::protocol::crc16_ccitt;
use crate::stick_curve::CurvePoint;

pub const XMUL_CAPACITY: usize = 4096;
pub const XMUL_ENVELOPE: usize = 4;
pub const XMUL_MAGIC: &[u8; 4] = b"XMUL";
pub const XMUL_FIRST_VERSION: u8 = 5;
pub const XMUL_CURVES_VERSION: u8 = 6;
pub const XMUL_ZONES_VERSION: u8 = 7;
pub const XMUL_WIDE_ACTIONS_VERSION: u8 = 8;
pub const XMUL_LAST_VERSION: u8 = 10;

pub const XMUL_MAX_LAYERS: usize = 4;
pub const XMUL_MAX_ACTIVATORS: usize = 32;
pub const XMUL_MAX_BINDINGS: usize = 5;
pub const XMUL_MAX_MACROS: usize = 16;
pub const XMUL_MAX_STEPS: usize = 32;
pub const XMUL_MAX_TRIGGER_ZONES: usize = 4;
pub const XMUL_STICK_ZONES: usize = 8;
pub const XMUL_KEY_COUNT: u8 = 24;
pub const XMUL_GAMEPAD_KEYS: u8 = 14;

// Action types (`action.h`)
pub const ACTION_BUTTON: u8 = 0;
pub const ACTION_KEY: u8 = 1;
pub const ACTION_MOUSE: u8 = 2;
pub const ACTION_MEDIA: u8 = 3;
pub const ACTION_TURBO: u8 = 10;
pub const ACTION_SHIFT: u8 = 20;
pub const ACTION_LAYER: u8 = 21;
pub const ACTION_MACRO: u8 = 30;
pub const ACTION_MOVE: u8 = 40;
pub const ACTION_SCROLL: u8 = 41;
pub const ACTION_LEFT_STICK: u8 = 42;
pub const ACTION_RIGHT_STICK: u8 = 43;
pub const ACTION_LEFT_TRIGGER: u8 = 44;
pub const ACTION_RIGHT_TRIGGER: u8 = 45;
pub const ACTION_MOTION: u8 = 46;
/// Synthetic repeating-macro ID base used to represent trigger remap + turbo in XMUL v10.
pub const TRIGGER_TURBO_MACRO_BASE: u8 = 128;

// Binding events (`layer.h`)
pub const ON_HOLD: u8 = 0;
pub const ON_TAP: u8 = 1;
pub const ON_LONG_PRESS: u8 = 2;
pub const ON_DOUBLE_PRESS: u8 = 3;
pub const ON_PRESS: u8 = 4;
pub const ON_RELEASE: u8 = 5;
pub const ON_TOGGLE: u8 = 6;

// Curve & motion record tags (`format.h`)
pub const CURVE_LEFT_STICK: u8 = 1;
pub const CURVE_RIGHT_STICK: u8 = 2;
pub const CURVE_LT: u8 = 3;
pub const CURVE_RT: u8 = 4;
pub const CURVE_MOTION: u8 = 5;
pub const CURVE_LOCAL_LEFT: u8 = 6;
pub const CURVE_LOCAL_RIGHT: u8 = 7;
pub const CURVE_GRIP_LEFT: u8 = 8;
pub const CURVE_GRIP_RIGHT: u8 = 9;
pub const TAG_TILT_TO_STICK: u8 = 33;
pub const TAG_STICK_TO_MOUSE: u8 = 34;
pub const TAG_LAYER_MASK: u8 = 35;
pub const TAG_PROFILE_NAME: u8 = 0x20;
pub const TAG_END_MAPPING: u8 = 255;

const FLAG_INVERT_X: u8 = 1;
const FLAG_INVERT_Y: u8 = 2;
const FLAG_CLAMP: u8 = 4;
const GRIP_ENABLED: u8 = 1;

/// Exact 182-byte factory wrapped mapping record from `vader5fw/main/profile/defaults.c`.
/// Envelope: `length = 182`, `crc16_ccitt(payload) = 0x2510`.
const DEFAULT_FACTORY_BYTES: [u8; 182] = [
    // Envelope
    182, 0, 0x10, 0x25,
    // Global header (24 bytes): magic, v8, slot_count=1, options, hold=300, double=400, policy, reserved
    b'X', b'M', b'U', b'L', 8, 0, 0, 0, 1, 0, 0, 0, 0x2C, 0x01, 0x90, 0x01, 0, 0, 0, 0, 0, 0, 0, 0,
    // Slot header (4 bytes): layer_count=1
    1, 0, 0, 0,
    // Layer 0 (8 bytes header + 4 bytes disabled zones)
    0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0,
    // Curve records
    1, 12, 13, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0,
    2, 12, 13, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0,
    3, 11, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0,
    4, 11, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0,
    5, 24, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 255, 0, 255, 0, 255, 1, 2, 32,
    6, 12, 0, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0,
    7, 12, 0, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0,
    8, 12, 1, 0, 76, 255, 153, 2, 55, 98, 132, 126, 0, 0,
    9, 12, 1, 0, 97, 255, 194, 2, 85, 142, 175, 172, 0, 0,
    255, 0,
];

/// Converts an OpenStation `ControllerKey` to an XMUL `pad_keys.h` ID (`0..=23`).
pub fn key_to_xmul(key: ControllerKey) -> Option<u8> {
    Some(match key {
        ControllerKey::A => 0,
        ControllerKey::B => 1,
        ControllerKey::X => 2,
        ControllerKey::Y => 3,
        ControllerKey::Lb => 4,
        ControllerKey::Rb => 5,
        ControllerKey::Select => 6,
        ControllerKey::Start => 7,
        ControllerKey::L3 => 8,
        ControllerKey::R3 => 9,
        ControllerKey::Up => 10,
        ControllerKey::Down => 11,
        ControllerKey::Left => 12,
        ControllerKey::Right => 13,
        ControllerKey::C => 14,
        ControllerKey::Z => 15,
        ControllerKey::M1 => 16,
        ControllerKey::M2 => 17,
        ControllerKey::M3 => 18,
        ControllerKey::M4 => 19,
        ControllerKey::Lm => 20,
        ControllerKey::Rm => 21,
        ControllerKey::Lt => 22,
        ControllerKey::Rt => 23,
        _ => return None,
    })
}

/// Converts an XMUL `pad_keys.h` ID (`0..=23`) to an OpenStation `ControllerKey`.
pub fn xmul_to_key(id: u8) -> Option<ControllerKey> {
    Some(match id {
        0 => ControllerKey::A,
        1 => ControllerKey::B,
        2 => ControllerKey::X,
        3 => ControllerKey::Y,
        4 => ControllerKey::Lb,
        5 => ControllerKey::Rb,
        6 => ControllerKey::Select,
        7 => ControllerKey::Start,
        8 => ControllerKey::L3,
        9 => ControllerKey::R3,
        10 => ControllerKey::Up,
        11 => ControllerKey::Down,
        12 => ControllerKey::Left,
        13 => ControllerKey::Right,
        14 => ControllerKey::C,
        15 => ControllerKey::Z,
        16 => ControllerKey::M1,
        17 => ControllerKey::M2,
        18 => ControllerKey::M3,
        19 => ControllerKey::M4,
        20 => ControllerKey::Lm,
        21 => ControllerKey::Rm,
        22 => ControllerKey::Lt,
        23 => ControllerKey::Rt,
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmulCurve8 {
    pub start: (u8, u8),
    pub end: (u8, u8),
    pub count: u8,
    pub points: [(u8, u8); 2],
    pub pad: [u8; 2],
}

impl XmulCurve8 {
    pub fn linear(start_x: u8) -> Self {
        Self {
            start: (start_x, 0),
            end: (255, 255),
            count: 0,
            points: [(0, 0), (0, 0)],
            pad: [0, 0],
        }
    }

    pub fn from_bytes(b: &[u8]) -> Result<Self> {
        if b.len() < 11 {
            return Err(VaderError::InvalidArgument("XMUL curve too short".into()));
        }
        Ok(Self {
            start: (b[0], b[1]),
            end: (b[2], b[3]),
            count: b[4],
            points: [(b[5], b[6]), (b[7], b[8])],
            pad: [b[9], b[10]],
        })
    }

    pub fn to_bytes(&self) -> [u8; 11] {
        [
            self.start.0,
            self.start.1,
            self.end.0,
            self.end.1,
            self.count,
            self.points[0].0,
            self.points[0].1,
            self.points[1].0,
            self.points[1].1,
            self.pad[0],
            self.pad[1],
        ]
    }

    pub fn validate(&self) -> bool {
        if self.count > 2 || self.start.0 >= self.end.0 {
            return false;
        }
        let mut prev = self.start.0;
        for i in 0..self.count as usize {
            let x = self.points[i].0;
            if x < prev || x > self.end.0 {
                return false;
            }
            prev = x;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmulAction {
    pub kind: u8,
    pub b1: u8,
    pub b2: u8,
    pub b3: u8,
}

impl XmulAction {
    pub fn read(bytes: &[u8], width: usize) -> Self {
        Self {
            kind: bytes[0],
            b1: bytes[1],
            b2: bytes[2],
            b3: if width >= 4 { bytes[3] } else { 0 },
        }
    }

    pub fn write(&self, out: &mut Vec<u8>, width: usize) {
        out.push(self.kind);
        out.push(self.b1);
        out.push(self.b2);
        if width >= 4 {
            out.push(self.b3);
        }
    }

    fn validate(&self, used_macros: &mut [u8; 32], layers: u8, zone: bool) -> bool {
        match self.kind {
            ACTION_BUTTON => self.b1 < XMUL_GAMEPAD_KEYS,
            ACTION_KEY => self.b1 != 0xFF || self.b2 != 0,
            ACTION_MOUSE => self.b1 < 8,
            ACTION_TURBO => {
                if self.b1 >= XMUL_GAMEPAD_KEYS {
                    return false;
                }
                let interval = u16::from_le_bytes([self.b2, self.b3]);
                interval > 0 && interval <= u16::MAX / 10
            }
            ACTION_SHIFT | ACTION_LAYER => !zone && self.b1 < layers,
            ACTION_MACRO => {
                used_macros[(self.b1 >> 3) as usize] |= 1u8 << (self.b1 & 7);
                true
            }
            ACTION_MEDIA
            | ACTION_MOVE
            | ACTION_SCROLL
            | ACTION_LEFT_STICK
            | ACTION_RIGHT_STICK
            | ACTION_LEFT_TRIGGER
            | ACTION_RIGHT_TRIGGER
            | ACTION_MOTION => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmulActivator {
    pub source: u8,
    pub reserved: [u8; 2],
    pub bindings: Vec<(u8, XmulAction)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmulMacro {
    pub id: u8,
    pub mode: u8,
    pub interval: u16,
    pub flags: u8,
    pub steps: Vec<(u8, XmulAction, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmulTriggerZones {
    pub enabled: bool,
    pub zones: Vec<(u8, u8, XmulAction)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmulStickZones {
    pub enabled: bool,
    pub mode: u8,
    pub count: u8,
    pub zones: Vec<(u8, u8, u8, XmulAction)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmulLayer {
    pub id: u8,
    pub mode: u8,
    pub reserved: [u8; 2],
    pub activators: Vec<XmulActivator>,
    pub macros: Vec<XmulMacro>,
    pub trigger_zones: [XmulTriggerZones; 2],
    pub stick_zones: [XmulStickZones; 2],
}

impl XmulLayer {
    pub fn empty(id: u8) -> Self {
        Self {
            id,
            mode: 0,
            reserved: [0, 0],
            activators: Vec::new(),
            macros: Vec::new(),
            trigger_zones: [XmulTriggerZones::default(), XmulTriggerZones::default()],
            stick_zones: [XmulStickZones::default(), XmulStickZones::default()],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmulStickRecord {
    pub curve: XmulCurve8,
    pub invert_x: bool,
    pub invert_y: bool,
    pub clamp: bool,
}

impl Default for XmulStickRecord {
    fn default() -> Self {
        Self {
            curve: XmulCurve8::linear(13),
            invert_x: false,
            invert_y: false,
            clamp: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmulGyroRecord {
    pub curve: XmulCurve8,
    pub invert_x: bool,
    pub invert_y: bool,
    pub target: u8,
    pub keys: [(u8, u8); 4],
    pub axis_x: u8,
    pub axis_y: u8,
    pub margin: u8,
}

impl Default for XmulGyroRecord {
    fn default() -> Self {
        Self {
            curve: XmulCurve8::linear(0),
            invert_x: false,
            invert_y: false,
            target: 0,
            keys: [(0, 4), (0, 0xFF), (0, 0xFF), (0, 0xFF)],
            axis_x: 1,
            axis_y: 2,
            margin: 32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmulFeedbackRecord {
    pub flags: u8,
    pub curve: XmulCurve8,
}

impl Default for XmulFeedbackRecord {
    fn default() -> Self {
        Self {
            flags: 0,
            curve: XmulCurve8::linear(0),
        }
    }
}

/// Lossless representation of an enveloped Vader 5 Pro `7.2.x` (`XMUL v5..=v10`) mapping blob.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmulDocument {
    pub version: u8,
    pub options: [u8; 3],
    pub hold_ms: u16,
    pub double_ms: u16,
    pub policy: [u8; 4],
    pub reserved: [u8; 4],
    pub slot_reserved: [u8; 3],
    pub layers: Vec<XmulLayer>,
    pub left_stick: XmulStickRecord,
    pub right_stick: XmulStickRecord,
    pub lt: XmulCurve8,
    pub rt: XmulCurve8,
    pub gyro: XmulGyroRecord,
    pub local_left: XmulFeedbackRecord,
    pub local_right: XmulFeedbackRecord,
    pub grip_left: XmulFeedbackRecord,
    pub grip_right: XmulFeedbackRecord,
    /// Preserves `TILT_TO_STICK`, `STICK_TO_MOUSE`, `LAYER_MASK`, and unknown trailing records verbatim.
    pub extra_records: Vec<(u8, Vec<u8>)>,
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.pos.saturating_add(n) > self.data.len() {
            return Err(VaderError::InvalidArgument("Truncated XMUL blob".into()));
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn take_u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn take_u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
}

impl XmulDocument {
    /// Exact 182-byte factory mapping blob from `vader5fw/main/profile/defaults.c`.
    pub fn default_factory_bytes() -> &'static [u8] {
        &DEFAULT_FACTORY_BYTES
    }

    /// Creates a clean `XMUL v10` document initialized from the factory defaults.
    pub fn default_v10() -> Self {
        let mut doc = Self::parse_enveloped(&DEFAULT_FACTORY_BYTES)
            .expect("built-in factory XMUL must parse");
        doc.version = XMUL_LAST_VERSION;
        doc
    }

    /// Parses and validates an enveloped XMUL blob (`[len_le16, crc16_le16, payload...]`).
    pub fn parse_enveloped(raw: &[u8]) -> Result<Self> {
        if raw.len() < XMUL_ENVELOPE + 28 || raw.len() > XMUL_CAPACITY {
            return Err(VaderError::InvalidArgument(format!(
                "XMUL blob length out of bounds: {}",
                raw.len()
            )));
        }
        let declared_len = u16::from_le_bytes([raw[0], raw[1]]) as usize;
        let declared_crc = u16::from_le_bytes([raw[2], raw[3]]);
        if declared_len != raw.len() {
            return Err(VaderError::InvalidArgument(format!(
                "XMUL length mismatch: header={declared_len}, actual={}",
                raw.len()
            )));
        }
        let payload = &raw[XMUL_ENVELOPE..];
        let actual_crc = crc16_ccitt(payload);
        if actual_crc != declared_crc {
            return Err(VaderError::InvalidArgument(format!(
                "XMUL CRC16 mismatch: expected=0x{declared_crc:04X}, actual=0x{actual_crc:04X}"
            )));
        }
        Self::parse_payload(payload)
    }

    /// Parses an unwrapped XMUL payload starting with `"XMUL"`.
    pub fn parse_payload(payload: &[u8]) -> Result<Self> {
        if payload.len() < 28 || &payload[0..4] != XMUL_MAGIC {
            return Err(VaderError::InvalidArgument("Missing XMUL magic header".into()));
        }
        let version = payload[4];
        if !(XMUL_FIRST_VERSION..=XMUL_LAST_VERSION).contains(&version) {
            return Err(VaderError::UnsupportedLayout(format!("XMUL v{version}")));
        }
        let strict = version >= XMUL_LAST_VERSION;
        if strict && (payload[5] != 0 || payload[6] != 0 || payload[7] != 0) {
            return Err(VaderError::InvalidArgument(
                "XMUL v10 requires zero version_high bytes".into(),
            ));
        }
        let slot_count = payload[8];
        if slot_count != 1 {
            return Err(VaderError::InvalidArgument(format!(
                "Unsupported XMUL slot_count={slot_count}"
            )));
        }
        let options = [payload[9], payload[10], payload[11]];
        let hold_ms = u16::from_le_bytes([payload[12], payload[13]]);
        let double_ms = u16::from_le_bytes([payload[14], payload[15]]);
        let policy = [payload[16], payload[17], payload[18], payload[19]];
        let reserved = [payload[20], payload[21], payload[22], payload[23]];
        let layer_count = payload[24] as usize;
        let slot_reserved = [payload[25], payload[26], payload[27]];
        if strict && (layer_count == 0 || layer_count > XMUL_MAX_LAYERS) {
            return Err(VaderError::InvalidArgument(format!(
                "Invalid XMUL v10 layer count: {layer_count}"
            )));
        }
        if layer_count > XMUL_MAX_LAYERS {
            return Err(VaderError::InvalidArgument(format!(
                "Too many XMUL layers: {layer_count}"
            )));
        }

        let action_width = if version >= XMUL_WIDE_ACTIONS_VERSION {
            4
        } else {
            3
        };
        let has_zones = version >= XMUL_ZONES_VERSION;

        let mut c = Cursor::new(&payload[28..]);
        let mut layers = Vec::with_capacity(layer_count);
        for layer_idx in 0..layer_count {
            let id = c.take_u8()?;
            let mode = c.take_u8()?;
            let act_count = c.take_u16()? as usize;
            let mac_count = c.take_u16()? as usize;
            let lres = c.take(2)?;
            if strict && id != layer_idx as u8 {
                return Err(VaderError::InvalidArgument(format!(
                    "XMUL v10 layer id mismatch: expected {layer_idx}, got {id}"
                )));
            }
            if act_count > XMUL_MAX_ACTIVATORS || mac_count > XMUL_MAX_MACROS {
                return Err(VaderError::InvalidArgument(
                    "XMUL layer activator/macro count out of range".into(),
                ));
            }
            let mut activators = Vec::with_capacity(act_count);
            for _ in 0..act_count {
                let source = c.take_u8()?;
                let bcount = c.take_u8()? as usize;
                let ares = c.take(2)?;
                if bcount > XMUL_MAX_BINDINGS {
                    return Err(VaderError::InvalidArgument(
                        "XMUL activator binding count > 5".into(),
                    ));
                }
                let mut bindings = Vec::with_capacity(bcount);
                for _ in 0..bcount {
                    let when = c.take_u8()?;
                    let ab = c.take(action_width)?;
                    bindings.push((when, XmulAction::read(ab, action_width)));
                }
                activators.push(XmulActivator {
                    source,
                    reserved: [ares[0], ares[1]],
                    bindings,
                });
            }
            let mut macros = Vec::with_capacity(mac_count);
            for _ in 0..mac_count {
                let mid = c.take_u8()?;
                let mmode = c.take_u8()?;
                let interval = c.take_u16()?;
                let step_count = c.take_u8()? as usize;
                let flags = c.take_u8()?;
                if step_count > XMUL_MAX_STEPS {
                    return Err(VaderError::InvalidArgument("XMUL macro step count > 32".into()));
                }
                let mut steps = Vec::with_capacity(step_count);
                for _ in 0..step_count {
                    let ev = c.take_u8()?;
                    let ab = c.take(action_width)?;
                    let time = c.take_u16()?;
                    steps.push((ev, XmulAction::read(ab, action_width), time));
                }
                macros.push(XmulMacro {
                    id: mid,
                    mode: mmode,
                    interval,
                    flags,
                    steps,
                });
            }
            let mut trigger_zones = [XmulTriggerZones::default(), XmulTriggerZones::default()];
            let mut stick_zones = [XmulStickZones::default(), XmulStickZones::default()];
            if has_zones {
                for tz in &mut trigger_zones {
                    let enabled = c.take_u8()?;
                    if strict && enabled > 1 {
                        return Err(VaderError::InvalidArgument(
                            "Invalid trigger zone enabled flag".into(),
                        ));
                    }
                    if enabled != 0 {
                        let count = c.take_u8()? as usize;
                        if strict && (count == 0 || count > XMUL_MAX_TRIGGER_ZONES) {
                            return Err(VaderError::InvalidArgument(
                                "Invalid trigger zone count".into(),
                            ));
                        }
                        let mut zones = Vec::with_capacity(count);
                        if (1..=XMUL_MAX_TRIGGER_ZONES).contains(&count) {
                            for _ in 0..count {
                                let lo = c.take_u8()?;
                                let hi = c.take_u8()?;
                                let ab = c.take(action_width)?;
                                zones.push((lo, hi, XmulAction::read(ab, action_width)));
                            }
                        }
                        tz.enabled = true;
                        tz.zones = zones;
                    }
                }
                for sz in &mut stick_zones {
                    let enabled = c.take_u8()?;
                    if strict && enabled > 1 {
                        return Err(VaderError::InvalidArgument(
                            "Invalid stick zone enabled flag".into(),
                        ));
                    }
                    if enabled != 0 {
                        let smode = c.take_u8()?;
                        let count = c.take_u8()?;
                        if strict && (smode > 2 || count == 0 || count as usize > XMUL_STICK_ZONES) {
                            return Err(VaderError::InvalidArgument(
                                "Invalid stick zone mode/count".into(),
                            ));
                        }
                        let mut zones = Vec::with_capacity(XMUL_STICK_ZONES);
                        for _ in 0..XMUL_STICK_ZONES {
                            let lo = c.take_u8()?;
                            let hi = c.take_u8()?;
                            let sector = c.take_u8()?;
                            let ab = c.take(action_width)?;
                            zones.push((lo, hi, sector, XmulAction::read(ab, action_width)));
                        }
                        sz.enabled = true;
                        sz.mode = smode;
                        sz.count = count;
                        sz.zones = zones;
                    }
                }
            }
            layers.push(XmulLayer {
                id,
                mode,
                reserved: [lres[0], lres[1]],
                activators,
                macros,
                trigger_zones,
                stick_zones,
            });
        }

        if strict && c.pos >= c.data.len() {
            return Err(VaderError::InvalidArgument(
                "XMUL v10 missing trailing record list".into(),
            ));
        }

        let mut doc = Self {
            version,
            options,
            hold_ms,
            double_ms,
            policy,
            reserved,
            slot_reserved,
            layers,
            left_stick: XmulStickRecord::default(),
            right_stick: XmulStickRecord::default(),
            lt: XmulCurve8::linear(0),
            rt: XmulCurve8::linear(0),
            gyro: XmulGyroRecord::default(),
            local_left: XmulFeedbackRecord::default(),
            local_right: XmulFeedbackRecord::default(),
            grip_left: XmulFeedbackRecord::default(),
            grip_right: XmulFeedbackRecord::default(),
            extra_records: Vec::new(),
        };

        // Parse trailing curve and motion records
        let mut saw_end = false;
        while c.pos + 2 <= c.data.len() {
            let tag = c.take_u8()?;
            let length = c.take_u8()? as usize;
            if tag == TAG_END_MAPPING {
                if strict && (length != 0 || c.pos != c.data.len()) {
                    return Err(VaderError::InvalidArgument(
                        "Malformed XMUL END_MAPPING record".into(),
                    ));
                }
                saw_end = true;
                break;
            }
            let body = c.take(length)?;
            match tag {
                CURVE_LEFT_STICK if length == 12 => {
                    doc.left_stick = parse_stick_record(body)?;
                }
                CURVE_RIGHT_STICK if length == 12 => {
                    doc.right_stick = parse_stick_record(body)?;
                }
                CURVE_LT if length == 11 => {
                    doc.lt = XmulCurve8::from_bytes(body)?;
                }
                CURVE_RT if length == 11 => {
                    doc.rt = XmulCurve8::from_bytes(body)?;
                }
                CURVE_MOTION if matches!(length, 15 | 21 | 23 | 24) => {
                    doc.gyro = parse_gyro_record(body)?;
                }
                CURVE_LOCAL_LEFT if length == 12 => {
                    doc.local_left = parse_feedback_record(body)?;
                }
                CURVE_LOCAL_RIGHT if length == 12 => {
                    doc.local_right = parse_feedback_record(body)?;
                }
                CURVE_GRIP_LEFT if length == 12 => {
                    doc.grip_left = parse_feedback_record(body)?;
                }
                CURVE_GRIP_RIGHT if length == 12 => {
                    doc.grip_right = parse_feedback_record(body)?;
                }
                _ => {
                    doc.extra_records.push((tag, body.to_vec()));
                }
            }
        }
        if strict && !saw_end {
            return Err(VaderError::InvalidArgument(
                "XMUL v10 missing END_MAPPING terminator".into(),
            ));
        }

        if strict {
            doc.validate_strict()?;
        }
        Ok(doc)
    }

    /// Strict validation mirroring `vader5fw/main/mapping/validate.c`.
    pub fn validate_strict(&self) -> Result<()> {
        if self.layers.is_empty() || self.layers.len() > XMUL_MAX_LAYERS {
            return Err(VaderError::InvalidArgument("Invalid layer count".into()));
        }
        let n_layers = self.layers.len() as u8;
        for (idx, layer) in self.layers.iter().enumerate() {
            if layer.id != idx as u8 {
                return Err(VaderError::InvalidArgument("Layer id out of order".into()));
            }
            if layer.activators.len() > XMUL_MAX_ACTIVATORS
                || layer.macros.len() > XMUL_MAX_MACROS
            {
                return Err(VaderError::InvalidArgument(
                    "Layer activator/macro limit exceeded".into(),
                ));
            }
            let mut defined = [0u8; 32];
            let mut used = [0u8; 32];
            for act in &layer.activators {
                if act.source >= XMUL_KEY_COUNT
                    || act.bindings.is_empty()
                    || act.bindings.len() > XMUL_MAX_BINDINGS
                {
                    return Err(VaderError::InvalidArgument("Invalid activator".into()));
                }
                for &(when, ref action) in &act.bindings {
                    if when > ON_TOGGLE || !action.validate(&mut used, n_layers, false) {
                        return Err(VaderError::InvalidArgument(
                            "Invalid activator binding action".into(),
                        ));
                    }
                }
            }
            for mac in &layer.macros {
                let bit = 1u8 << (mac.id & 7);
                if (defined[(mac.id >> 3) as usize] & bit) != 0
                    || mac.mode > 3
                    || mac.steps.len() > XMUL_MAX_STEPS
                {
                    return Err(VaderError::InvalidArgument("Invalid macro header".into()));
                }
                defined[(mac.id >> 3) as usize] |= bit;
                let mut prev_t = 0u16;
                for &(ev, ref action, t) in &mac.steps {
                    if ev > 1
                        || t < prev_t
                        || !action.validate(&mut used, n_layers, false)
                        || matches!(
                            action.kind,
                            ACTION_MACRO | ACTION_TURBO | ACTION_SHIFT | ACTION_LAYER
                        )
                    {
                        return Err(VaderError::InvalidArgument("Invalid macro step".into()));
                    }
                    prev_t = t;
                }
            }
            for tz in &layer.trigger_zones {
                if tz.enabled {
                    if tz.zones.is_empty() || tz.zones.len() > XMUL_MAX_TRIGGER_ZONES {
                        return Err(VaderError::InvalidArgument(
                            "Invalid trigger zone count".into(),
                        ));
                    }
                    for &(lo, hi, ref action) in &tz.zones {
                        if lo >= hi || !action.validate(&mut used, n_layers, true) {
                            return Err(VaderError::InvalidArgument(
                                "Invalid trigger zone bounds/action".into(),
                            ));
                        }
                    }
                }
            }
            for sz in &layer.stick_zones {
                if sz.enabled {
                    if sz.mode > 2
                        || sz.count == 0
                        || sz.count as usize > XMUL_STICK_ZONES
                        || sz.zones.len() != XMUL_STICK_ZONES
                    {
                        return Err(VaderError::InvalidArgument("Invalid stick zone section".into()));
                    }
                    for &(lo, hi, sector, ref action) in &sz.zones[..sz.count as usize] {
                        if lo >= hi
                            || sector as usize >= XMUL_STICK_ZONES
                            || !action.validate(&mut used, n_layers, true)
                        {
                            return Err(VaderError::InvalidArgument(
                                "Invalid stick zone bounds/action".into(),
                            ));
                        }
                    }
                }
            }
            for i in 0..32 {
                if (used[i] & !defined[i]) != 0 {
                    let mut names: Vec<&'static str> = Vec::new();
                    for act in &layer.activators {
                        let missing = act.bindings.iter().any(|(_, a)| {
                            a.kind == ACTION_MACRO
                                && (defined[(a.b1 >> 3) as usize] & (1u8 << (a.b1 & 7))) == 0
                        });
                        if missing {
                            if let Some(k) = xmul_to_key(act.source) {
                                let name = k.name();
                                if !names.contains(&name) {
                                    names.push(name);
                                }
                            }
                        }
                    }
                    if !names.is_empty() {
                        return Err(VaderError::InvalidArgument(format!(
                            "Button(s) {} are set to Macro but have no macro defined. Create a macro for them in the Macros tab or reset those buttons to Standard/Remap.",
                            names.join(", ")
                        )));
                    }
                    return Err(VaderError::InvalidArgument(
                        "Undefined macro reference in layer".into(),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Serializes this document back into a 4-byte enveloped XMUL blob and verifies it.
    pub fn encode_enveloped(&self) -> Result<Vec<u8>> {
        let has_motion = self
            .extra_records
            .iter()
            .any(|(t, _)| matches!(*t, TAG_TILT_TO_STICK | TAG_STICK_TO_MOUSE | TAG_LAYER_MASK));
        let version = if has_motion {
            XMUL_LAST_VERSION
        } else {
            self.version.clamp(XMUL_WIDE_ACTIONS_VERSION, XMUL_LAST_VERSION)
        };
        let action_width = 4usize;

        let mut payload = Vec::with_capacity(256);
        payload.extend_from_slice(XMUL_MAGIC);
        payload.push(version);
        payload.extend_from_slice(&[0, 0, 0]);
        payload.push(1); // slot_count
        payload.extend_from_slice(&self.options);
        payload.extend_from_slice(&self.hold_ms.to_le_bytes());
        payload.extend_from_slice(&self.double_ms.to_le_bytes());
        payload.extend_from_slice(&self.policy);
        payload.extend_from_slice(&self.reserved);
        payload.push(self.layers.len() as u8);
        payload.extend_from_slice(&self.slot_reserved);

        for layer in &self.layers {
            payload.push(layer.id);
            payload.push(layer.mode);
            payload.extend_from_slice(&(layer.activators.len() as u16).to_le_bytes());
            payload.extend_from_slice(&(layer.macros.len() as u16).to_le_bytes());
            payload.extend_from_slice(&layer.reserved);
            for act in &layer.activators {
                payload.push(act.source);
                payload.push(act.bindings.len() as u8);
                payload.extend_from_slice(&act.reserved);
                for &(when, ref action) in &act.bindings {
                    payload.push(when);
                    action.write(&mut payload, action_width);
                }
            }
            for mac in &layer.macros {
                payload.push(mac.id);
                payload.push(mac.mode);
                payload.extend_from_slice(&mac.interval.to_le_bytes());
                payload.push(mac.steps.len() as u8);
                payload.push(mac.flags);
                for &(ev, ref action, t) in &mac.steps {
                    payload.push(ev);
                    action.write(&mut payload, action_width);
                    payload.extend_from_slice(&t.to_le_bytes());
                }
            }
            for tz in &layer.trigger_zones {
                if !tz.enabled {
                    payload.push(0);
                } else {
                    payload.push(1);
                    payload.push(tz.zones.len() as u8);
                    for &(lo, hi, ref action) in &tz.zones {
                        payload.push(lo);
                        payload.push(hi);
                        action.write(&mut payload, action_width);
                    }
                }
            }
            for sz in &layer.stick_zones {
                if !sz.enabled {
                    payload.push(0);
                } else {
                    payload.push(1);
                    payload.push(sz.mode);
                    payload.push(sz.count);
                    for i in 0..XMUL_STICK_ZONES {
                        let (lo, hi, sector, action) = sz.zones.get(i).copied().unwrap_or((
                            0,
                            0,
                            0,
                            XmulAction {
                                kind: 0,
                                b1: 0,
                                b2: 0,
                                b3: 0,
                            },
                        ));
                        payload.push(lo);
                        payload.push(hi);
                        payload.push(sector);
                        action.write(&mut payload, action_width);
                    }
                }
            }
        }

        // Write curve records
        write_stick_record(&mut payload, CURVE_LEFT_STICK, &self.left_stick);
        write_stick_record(&mut payload, CURVE_RIGHT_STICK, &self.right_stick);
        write_trigger_record(&mut payload, CURVE_LT, &self.lt);
        write_trigger_record(&mut payload, CURVE_RT, &self.rt);
        write_gyro_record(&mut payload, &self.gyro);
        write_feedback_record(&mut payload, CURVE_LOCAL_LEFT, &self.local_left);
        write_feedback_record(&mut payload, CURVE_LOCAL_RIGHT, &self.local_right);
        write_feedback_record(&mut payload, CURVE_GRIP_LEFT, &self.grip_left);
        write_feedback_record(&mut payload, CURVE_GRIP_RIGHT, &self.grip_right);

        // Preserve any extra / motion records verbatim
        for (tag, body) in &self.extra_records {
            if body.len() > 255 {
                return Err(VaderError::InvalidArgument(
                    "XMUL extra record exceeds 255 bytes".into(),
                ));
            }
            payload.push(*tag);
            payload.push(body.len() as u8);
            payload.extend_from_slice(body);
        }

        // Terminator
        payload.push(TAG_END_MAPPING);
        payload.push(0);

        let total = XMUL_ENVELOPE + payload.len();
        if total > XMUL_CAPACITY {
            return Err(VaderError::InvalidArgument(format!(
                "XMUL blob exceeds {XMUL_CAPACITY} bytes ({total})"
            )));
        }
        let crc = crc16_ccitt(&payload);
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&(total as u16).to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&payload);

        // Self-validate before returning
        Self::parse_enveloped(&out)?;
        Ok(out)
    }

    // ---- High-level OpenStation accessors & mutators ----

    pub fn binding(&self, key: ControllerKey) -> ButtonBinding {
        self.binding_on_layer(0, key)
    }

    pub fn binding_on_layer(&self, layer_idx: usize, key: ControllerKey) -> ButtonBinding {
        let Some(src) = key_to_xmul(key) else {
            return ButtonBinding::default();
        };
        let Some(layer) = self.layers.get(layer_idx) else {
            return ButtonBinding::default();
        };
        let Some(act) = layer.activators.iter().find(|a| a.source == src) else {
            return ButtonBinding::default();
        };
        if let Some(&(when, ref a)) = act.bindings.first() {
            match a.kind {
                ACTION_BUTTON => {
                    let action = xmul_to_key(a.b1)
                        .map(|t| {
                            if t == key {
                                ButtonAction::Standard
                            } else {
                                ButtonAction::Remap(t)
                            }
                        })
                        .unwrap_or(ButtonAction::Unknown(a.b1));
                    ButtonBinding {
                        action,
                        turbo: None,
                    }
                }
                ACTION_TURBO => {
                    let interval = u16::from_le_bytes([a.b2, a.b3]).max(1);
                    let freq = (100u16 / interval).clamp(1, 20) as u8;
                    let mode = if when == ON_TOGGLE {
                        TurboMode::Toggle
                    } else {
                        TurboMode::WhileHeld
                    };
                    let action = xmul_to_key(a.b1)
                        .map(|t| {
                            if t == key {
                                ButtonAction::Standard
                            } else {
                                ButtonAction::Remap(t)
                            }
                        })
                        .unwrap_or(ButtonAction::Unknown(a.b1));
                    ButtonBinding {
                        action,
                        turbo: Some(TurboConfig { frequency: freq, mode }),
                    }
                }
                ACTION_LEFT_TRIGGER => ButtonBinding {
                    action: ButtonAction::Remap(ControllerKey::Lt),
                    turbo: None,
                },
                ACTION_RIGHT_TRIGGER => ButtonBinding {
                    action: ButtonAction::Remap(ControllerKey::Rt),
                    turbo: None,
                },
                ACTION_MACRO => {
                    if let Some(mac) = layer.macros.iter().find(|m| m.id == a.b1) {
                        if let Some(t) = is_synth_or_ss5_trigger_turbo(src, mac) {
                            let period_ms = mac.steps[1].2.saturating_add(mac.interval).max(50);
                            let frequency = (1000u16 / period_ms).clamp(1, 20) as u8;
                            let mode = if when == ON_TOGGLE {
                                TurboMode::Toggle
                            } else {
                                TurboMode::WhileHeld
                            };
                            return ButtonBinding {
                                action: if t == key {
                                    ButtonAction::Standard
                                } else {
                                    ButtonAction::Remap(t)
                                },
                                turbo: Some(TurboConfig { frequency, mode }),
                            };
                        }
                    }
                    ButtonBinding {
                        action: ButtonAction::Macro,
                        turbo: None,
                    }
                }
                ACTION_SHIFT => ButtonBinding {
                    action: ButtonAction::ShiftLayer {
                        layer: a.b1,
                        mode: ShiftMode::Hold,
                    },
                    turbo: None,
                },
                ACTION_LAYER => ButtonBinding {
                    action: ButtonAction::ShiftLayer {
                        layer: a.b1,
                        mode: ShiftMode::Toggle,
                    },
                    turbo: None,
                },
                ACTION_KEY | ACTION_MOUSE | ACTION_MOVE | ACTION_SCROLL => ButtonBinding {
                    action: ButtonAction::KeyboardMouse,
                    turbo: None,
                },
                other => ButtonBinding {
                    action: ButtonAction::Unknown(other),
                    turbo: None,
                },
            }
        } else {
            ButtonBinding::default()
        }
    }

    pub fn clear_layer(&mut self, layer_idx: usize) {
        if layer_idx > 0 {
            if let Some(layer) = self.layers.get_mut(layer_idx) {
                layer.activators.clear();
                layer.macros.clear();
            }
        }
    }

    /// Removes trailing empty shift layers that are neither referenced by Base triggers
    /// nor populated with activators/macros/zones.
    pub fn trim_unused_layers(&mut self) {
        let mut max_needed: usize = 0;
        if let Some(base) = self.layers.first() {
            for act in &base.activators {
                for &(_, ref action) in &act.bindings {
                    if matches!(action.kind, ACTION_SHIFT | ACTION_LAYER) {
                        let t = action.b1 as usize;
                        if t < XMUL_MAX_LAYERS {
                            max_needed = max_needed.max(t);
                        }
                    }
                }
            }
        }
        for (idx, layer) in self.layers.iter().enumerate() {
            let populated = !layer.activators.is_empty()
                || !layer.macros.is_empty()
                || layer.trigger_zones.iter().any(|z| z.enabled)
                || layer.stick_zones.iter().any(|z| z.enabled);
            if populated && idx < XMUL_MAX_LAYERS {
                max_needed = max_needed.max(idx);
            }
        }
        let target_len = (max_needed + 1).clamp(1, XMUL_MAX_LAYERS);
        if self.layers.len() > target_len {
            self.layers.truncate(target_len);
        }
        for (i, layer) in self.layers.iter_mut().enumerate() {
            layer.id = i as u8;
        }
    }

    pub fn set_binding(&mut self, key: ControllerKey, binding: &ButtonBinding) {
        self.set_binding_on_layer(0, key, binding);
    }

    pub fn set_binding_on_layer(
        &mut self,
        layer_idx: usize,
        key: ControllerKey,
        binding: &ButtonBinding,
    ) {
        if layer_idx >= XMUL_MAX_LAYERS {
            return;
        }
        let Some(src) = key_to_xmul(key) else {
            return;
        };
        while self.layers.len() <= layer_idx {
            let next_id = self.layers.len() as u8;
            self.layers.push(XmulLayer::empty(next_id));
        }
        // If assigning a shift-layer trigger on Base, ensure the target layer exists first
        // so strict XMUL validation (`target < layers`) always passes.
        if layer_idx == 0 {
            if let ButtonAction::ShiftLayer { layer: target, .. } = binding.action {
                let t = target as usize;
                if (1..XMUL_MAX_LAYERS).contains(&t) {
                    while self.layers.len() <= t {
                        let next_id = self.layers.len() as u8;
                        self.layers.push(XmulLayer::empty(next_id));
                    }
                }
            }
        }
        let layer = &mut self.layers[layer_idx];
        let old_macro_ids: Vec<u8> = layer
            .activators
            .iter()
            .filter(|a| a.source == src)
            .flat_map(|a| a.bindings.iter())
            .filter(|(_, act)| act.kind == ACTION_MACRO)
            .map(|(_, act)| act.b1)
            .collect();
        layer.activators.retain(|a| a.source != src);
        layer.macros.retain(|m| {
            if m.id == TRIGGER_TURBO_MACRO_BASE + src {
                return false;
            }
            if old_macro_ids.contains(&m.id) && is_trigger_turbo_macro(m).is_some() {
                let still_used = layer.activators.iter().any(|a| {
                    a.bindings
                        .iter()
                        .any(|(_, act)| act.kind == ACTION_MACRO && act.b1 == m.id)
                });
                return still_used;
            }
            true
        });

        if binding.is_default() {
            return;
        }
        let (when, action) = match binding.turbo {
            Some(turbo) if turbo.frequency > 0 => {
                let target_key = match binding.action {
                    ButtonAction::Remap(t) => t,
                    _ => key,
                };
                if target_key == ControllerKey::Lt || target_key == ControllerKey::Rt {
                    let action_kind = if target_key == ControllerKey::Lt {
                        ACTION_LEFT_TRIGGER
                    } else {
                        ACTION_RIGHT_TRIGGER
                    };
                    let macro_id = TRIGGER_TURBO_MACRO_BASE + src;
                    let half_ms = (500u16 / (turbo.frequency as u16).max(1)).max(20);
                    if layer.macros.len() < XMUL_MAX_MACROS {
                        layer.macros.push(XmulMacro {
                            id: macro_id,
                            mode: 1, // MACRO_REPEAT (stops immediately on release/untoggle)
                            interval: half_ms,
                            flags: 0,
                            steps: vec![
                                (
                                    0,
                                    XmulAction {
                                        kind: action_kind,
                                        b1: 255,
                                        b2: 0,
                                        b3: 0,
                                    },
                                    0,
                                ),
                                (
                                    1,
                                    XmulAction {
                                        kind: action_kind,
                                        b1: 0,
                                        b2: 0,
                                        b3: 0,
                                    },
                                    half_ms,
                                ),
                            ],
                        });
                        let ev = if turbo.mode == TurboMode::Toggle {
                            ON_TOGGLE
                        } else {
                            ON_HOLD
                        };
                        (
                            ev,
                            XmulAction {
                                kind: ACTION_MACRO,
                                b1: macro_id,
                                b2: 0,
                                b3: 0,
                            },
                        )
                    } else {
                        return;
                    }
                } else {
                    let Some(code) = key_to_xmul(target_key).filter(|&c| c < XMUL_GAMEPAD_KEYS)
                    else {
                        return;
                    };
                    let interval = (100u16 / (turbo.frequency as u16).max(1)).max(1);
                    let [lo, hi] = interval.to_le_bytes();
                    let ev = if turbo.mode == TurboMode::Toggle {
                        ON_TOGGLE
                    } else {
                        ON_HOLD
                    };
                    (
                        ev,
                        XmulAction {
                            kind: ACTION_TURBO,
                            b1: code,
                            b2: lo,
                            b3: hi,
                        },
                    )
                }
            }
            _ => match binding.action {
                ButtonAction::Standard => return,
                ButtonAction::Remap(t) => {
                    if t == ControllerKey::Lt {
                        (
                            ON_HOLD,
                            XmulAction {
                                kind: ACTION_LEFT_TRIGGER,
                                b1: 255,
                                b2: 0,
                                b3: 0,
                            },
                        )
                    } else if t == ControllerKey::Rt {
                        (
                            ON_HOLD,
                            XmulAction {
                                kind: ACTION_RIGHT_TRIGGER,
                                b1: 255,
                                b2: 0,
                                b3: 0,
                            },
                        )
                    } else {
                        let Some(code) = key_to_xmul(t).filter(|&c| c < XMUL_GAMEPAD_KEYS) else {
                            return;
                        };
                        (
                            ON_HOLD,
                            XmulAction {
                                kind: ACTION_BUTTON,
                                b1: code,
                                b2: 0,
                                b3: 0,
                            },
                        )
                    }
                }
                ButtonAction::Macro => {
                    // Do not insert an empty dummy macro; set_macros() provides the real macro
                    // and validate_strict() reports the exact button name if none exists.
                    let id = layer
                        .macros
                        .iter()
                        .find(|m| m.id == src)
                        .map(|m| m.id)
                        .unwrap_or(src);
                    (
                        ON_PRESS,
                        XmulAction {
                            kind: ACTION_MACRO,
                            b1: id,
                            b2: 0,
                            b3: 0,
                        },
                    )
                }
                ButtonAction::ShiftLayer { layer: target, mode } => {
                    if layer_idx != 0 || target == 0 || (target as usize) >= XMUL_MAX_LAYERS {
                        return;
                    }
                    match mode {
                        ShiftMode::Hold => (
                            ON_HOLD,
                            XmulAction {
                                kind: ACTION_SHIFT,
                                b1: target,
                                b2: 0,
                                b3: 0,
                            },
                        ),
                        ShiftMode::Toggle => (
                            ON_PRESS,
                            XmulAction {
                                kind: ACTION_LAYER,
                                b1: target,
                                b2: 0,
                                b3: 0,
                            },
                        ),
                    }
                }
                ButtonAction::KeyboardMouse | ButtonAction::Unknown(_) => return,
            },
        };
        if layer.activators.len() < XMUL_MAX_ACTIVATORS {
            layer.activators.push(XmulActivator {
                source: src,
                reserved: [0, 0],
                bindings: vec![(when, action)],
            });
        }
    }

    pub fn stick(&self, side: Side) -> StickSettings {
        let rec = match side {
            Side::Left => &self.left_stick,
            Side::Right => &self.right_stick,
        };
        let dz = ((rec.curve.start.0 as u16 * 100) / 255).min(100) as u8;
        let outer = (((255 - rec.curve.end.0) as u16 * 100) / 255).min(100) as u8;
        let (p1, p2) = if rec.curve.count >= 2 {
            (
                CurvePoint::new(rec.curve.points[0].0 / 2, rec.curve.points[0].1 / 2),
                CurvePoint::new(rec.curve.points[1].0 / 2, rec.curve.points[1].1 / 2),
            )
        } else if rec.curve.count == 1 {
            (
                CurvePoint::new(rec.curve.points[0].0 / 2, rec.curve.points[0].1 / 2),
                CurvePoint::new(127, 127),
            )
        } else {
            (CurvePoint::new(63, 63), CurvePoint::new(127, 127))
        };
        let curve = if rec.curve.count == 0 {
            StickCurve::Standard
        } else {
            StickCurve::Custom
        };
        StickSettings {
            curve,
            dead_zone: dz,
            outer_dead_zone: outer,
            point1: p1,
            point2: p2,
            circular: rec.clamp,
            is_stick: true,
            bank: vec![50, 62, 75, 87, 100, 112, 125, 137, 150],
            invert_x: rec.invert_x,
            invert_y: rec.invert_y,
        }
    }

    pub fn set_stick(&mut self, side: Side, s: &StickSettings) {
        let n = s.normalized();
        let start_x = ((n.dead_zone as u16 * 255) / 100).min(250) as u8;
        let end_x = (((100 - n.outer_dead_zone) as u16 * 255) / 100)
            .max(start_x as u16 + 1)
            .min(255) as u8;
        let curve = if n.curve == StickCurve::Standard {
            XmulCurve8 {
                start: (start_x, 0),
                end: (end_x, 255),
                count: 0,
                points: [(0, 0), (0, 0)],
                pad: [0, 0],
            }
        } else {
            let p1x = (n.point1.x.saturating_mul(2)).clamp(start_x, end_x);
            let p1y = n.point1.y.saturating_mul(2).min(255);
            let p2x = (n.point2.x.saturating_mul(2)).clamp(p1x, end_x);
            let p2y = n.point2.y.saturating_mul(2).min(255);
            XmulCurve8 {
                start: (start_x, 0),
                end: (end_x, 255),
                count: 2,
                points: [(p1x, p1y), (p2x, p2y)],
                pad: [0, 0],
            }
        };
        let rec = XmulStickRecord {
            curve,
            invert_x: n.invert_x,
            invert_y: n.invert_y,
            clamp: n.circular,
        };
        match side {
            Side::Left => self.left_stick = rec,
            Side::Right => self.right_stick = rec,
        }
    }

    pub fn trigger(&self, side: Side) -> TriggerTravel {
        let c = match side {
            Side::Left => &self.lt,
            Side::Right => &self.rt,
        };
        TriggerTravel::new(c.start.0, c.end.0)
    }

    pub fn set_trigger(&mut self, side: Side, t: TriggerTravel) {
        let lo = t.start.min(t.end).min(254);
        let hi = t.start.max(t.end).max(lo.saturating_add(1));
        let c = XmulCurve8 {
            start: (lo, 0),
            end: (hi, 255),
            count: 0,
            points: [(0, 0), (0, 0)],
            pad: [0, 0],
        };
        match side {
            Side::Left => self.lt = c,
            Side::Right => self.rt = c,
        }
    }

    pub fn gyro(&self) -> GyroSettings {
        let r = &self.gyro;
        let target = GyroTarget::from_raw(r.target);
        let decode_gate = |(mode, key): (u8, u8)| -> Option<GyroGateKey> {
            let ck = xmul_to_key(key)?;
            let act = if mode == 1 {
                GyroActivation::Toggle
            } else {
                GyroActivation::Hold
            };
            Some(GyroGateKey {
                key: ck,
                activation: act,
            })
        };
        let g0 = decode_gate(r.keys[0]);
        let g1 = decode_gate(r.keys[1]);
        let mut extra_keys = Vec::new();
        for &slot in &r.keys[2..4] {
            if let Some(gk) = decode_gate(slot) {
                extra_keys.push(gk);
            }
        }
        let sens = ((r.curve.end.1 as u16 * 100) / 255).min(100) as u8;
        let curve = GyroCurveSettings {
            start_x: r.curve.start.0,
            end_x: r.curve.end.0,
            end_y: r.curve.end.1,
            count: r.curve.count.min(2),
            p1: [r.curve.points[0].0, r.curve.points[0].1],
            p2: [r.curve.points[1].0, r.curve.points[1].1],
        };
        GyroSettings {
            target,
            enable_key: g0.map(|g| g.key),
            activation: g0.map(|g| g.activation).unwrap_or(GyroActivation::Hold),
            dead_zone: r.curve.start.0.min(100),
            sensitivity_x: sens,
            sensitivity_y: sens,
            second_key: g1.map(|g| g.key),
            invert_x: r.invert_x,
            invert_y: r.invert_y,
            extra_keys,
            mouse_margin: r.margin,
            curve: Some(curve),
        }
    }

    pub fn set_gyro(&mut self, g: &GyroSettings) {
        let mut keys = [(0u8, 0xFFu8); 4];
        if let Some(k0) = g.enable_key.and_then(key_to_xmul) {
            let m0 = u8::from(g.activation == GyroActivation::Toggle);
            keys[0] = (m0, k0);
        }
        if let Some(k1) = g.second_key.and_then(key_to_xmul) {
            keys[1] = (0, k1);
        }
        for (idx, extra) in g.extra_keys.iter().take(2).enumerate() {
            if let Some(k) = key_to_xmul(extra.key) {
                let m = u8::from(extra.activation == GyroActivation::Toggle);
                keys[2 + idx] = (m, k);
            }
        }
        let curve = if let Some(gc) = g.curve {
            let start_x = gc.start_x.min(254);
            let end_x = gc.end_x.max(start_x.saturating_add(1));
            let end_y = gc.end_y.max(1);
            let count = gc.count.min(2);
            let p1x = gc.p1[0].clamp(start_x, end_x);
            let p1y = gc.p1[1];
            let p2x = gc.p2[0].clamp(p1x, end_x);
            let p2y = gc.p2[1];
            let points = if count == 0 {
                [(0, 0), (0, 0)]
            } else if count == 1 {
                [(p1x, p1y), (0, 0)]
            } else {
                [(p1x, p1y), (p2x, p2y)]
            };
            XmulCurve8 {
                start: (start_x, 0),
                end: (end_x, end_y),
                count,
                points,
                pad: [0, 0],
            }
        } else {
            let sens_avg = ((g.sensitivity_x as u16 + g.sensitivity_y as u16) / 2).min(100);
            let end_y = ((sens_avg * 255) / 100).max(1).min(255) as u8;
            let start_x = g.dead_zone.min(100);
            let end_x = if self.gyro.curve.end.0 > start_x {
                self.gyro.curve.end.0
            } else {
                255
            };
            let mut c = XmulCurve8 {
                start: (start_x, 0),
                end: (end_x, end_y),
                count: self.gyro.curve.count,
                points: self.gyro.curve.points,
                pad: self.gyro.curve.pad,
            };
            if !c.validate() {
                c.count = 0;
                c.points = [(0, 0), (0, 0)];
                c.pad = [0, 0];
            }
            c
        };
        self.gyro = XmulGyroRecord {
            curve,
            invert_x: g.invert_x,
            invert_y: g.invert_y,
            target: g.target as u8,
            keys,
            axis_x: if self.gyro.axis_x <= 3 {
                self.gyro.axis_x
            } else {
                1
            },
            axis_y: if self.gyro.axis_y <= 3 {
                self.gyro.axis_y
            } else {
                2
            },
            margin: g.mouse_margin,
        };
    }

    pub fn grip_vibration(&self) -> GripVibration {
        let motor = |rec: &XmulFeedbackRecord| GripMotor {
            enabled: (rec.flags & GRIP_ENABLED) != 0,
            minimum: rec.curve.start.1,
            maximum: rec.curve.end.1,
            scale: 255,
        };
        let left = motor(&self.grip_left);
        let right = motor(&self.grip_right);
        GripVibration {
            enabled: left.enabled || right.enabled,
            left,
            right,
        }
    }

    pub fn set_grip_vibration(&mut self, v: GripVibration) {
        let write_motor = |rec: &mut XmulFeedbackRecord, m: GripMotor| {
            rec.flags = if v.enabled && m.enabled {
                GRIP_ENABLED
            } else {
                0
            };
            rec.curve.start = (0, m.minimum.min(m.maximum));
            rec.curve.end = (255, m.minimum.max(m.maximum));
        };
        write_motor(&mut self.grip_left, v.left);
        write_motor(&mut self.grip_right, v.right);
    }

    pub fn trigger_vibration(&self) -> TriggerVibration {
        let gear = |rec: &XmulFeedbackRecord| TriggerGear {
            minimum: rec.curve.start.1,
            maximum: rec.curve.end.1,
            filter: 0,
            scale: 255,
        };
        TriggerVibration {
            enabled: self.local_left.flags != 0 || self.local_right.flags != 0,
            left: gear(&self.local_left),
            right: gear(&self.local_right),
        }
    }

    pub fn set_trigger_vibration(&mut self, v: TriggerVibration) {
        let write_gear = |rec: &mut XmulFeedbackRecord, g: TriggerGear| {
            rec.flags = u8::from(v.enabled);
            rec.curve.start = (0, g.minimum.min(g.maximum));
            rec.curve.end = (255, g.minimum.max(g.maximum));
        };
        write_gear(&mut self.local_left, v.left);
        write_gear(&mut self.local_right, v.right);
    }

    pub fn profile_name(&self) -> Option<String> {
        let (_, body) = self
            .extra_records
            .iter()
            .find(|(t, _)| *t == TAG_PROFILE_NAME)?;
        if body.len() < 2 {
            return None;
        }
        let len = body[0] as usize;
        let end = (1 + len).min(body.len());
        let raw = &body[1..end];
        let nul = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let s = std::str::from_utf8(&raw[..nul]).ok()?.trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    }

    pub fn set_profile_name(&mut self, name: &str) {
        self.extra_records.retain(|(t, _)| *t != TAG_PROFILE_NAME);
        let mut s = name.trim().to_string();
        if s.is_empty() {
            return;
        }
        while s.len() > 32 {
            s.pop();
        }
        let bytes = s.as_bytes();
        let mut body = Vec::with_capacity(2 + bytes.len());
        body.push(bytes.len() as u8);
        body.extend_from_slice(bytes);
        body.push(0);
        self.extra_records.push((TAG_PROFILE_NAME, body));
    }

    pub fn macros(&self) -> Vec<Macro> {
        let Some(layer) = self.layers.first() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for mac in &layer.macros {
            if mac.steps.is_empty() {
                continue;
            }
            let ref_info = layer.activators.iter().find_map(|a| {
                a.bindings.iter().find_map(|(when, act)| {
                    if act.kind == ACTION_MACRO && act.b1 == mac.id {
                        Some((a.source, *when))
                    } else {
                        None
                    }
                })
            });
            let Some((ref_src, ref_when)) = ref_info else {
                continue;
            };
            if is_synth_or_ss5_trigger_turbo(ref_src, mac).is_some() {
                continue;
            }
            let trigger = xmul_to_key(ref_src)
                .or_else(|| xmul_to_key(mac.id))
                .unwrap_or(ControllerKey::M1);
            let playback = if ref_when == ON_TOGGLE {
                MacroPlayback::Toggle
            } else if ref_when == ON_HOLD || mac.mode == 1 {
                MacroPlayback::WhileHeld
            } else {
                MacroPlayback::Once
            };
            let mut steps = Vec::with_capacity(mac.steps.len());
            for (idx, &(ev, ref act, t)) in mac.steps.iter().enumerate() {
                let Some(key) = (match act.kind {
                    ACTION_BUTTON => xmul_to_key(act.b1),
                    ACTION_LEFT_TRIGGER => Some(ControllerKey::Lt),
                    ACTION_RIGHT_TRIGGER => Some(ControllerKey::Rt),
                    _ => None,
                }) else {
                    continue;
                };
                let next_t = mac.steps.get(idx + 1).map(|s| s.2).unwrap_or(t);
                steps.push(MacroStep {
                    key,
                    event: if ev == 1 {
                        MacroEvent::Release
                    } else {
                        MacroEvent::Press
                    },
                    delay: next_t.saturating_sub(t),
                });
            }
            if steps.is_empty() {
                continue;
            }
            out.push(Macro {
                trigger,
                playback,
                repeat_interval: mac.interval,
                name: format!("Macro {}", mac.id + 1),
                steps,
            });
        }
        out
    }

    pub fn set_macros(&mut self, macros: &[Macro]) {
        if self.layers.is_empty() {
            self.layers.push(XmulLayer::empty(0));
        }
        let layer = &mut self.layers[0];
        let activators_snapshot = layer.activators.clone();
        layer.macros.retain(|m| {
            m.id >= TRIGGER_TURBO_MACRO_BASE
                || (is_trigger_turbo_macro(m).is_some()
                    && activators_snapshot.iter().any(|a| {
                        a.source != m.id
                            && a.bindings
                                .iter()
                                .any(|(_, act)| act.kind == ACTION_MACRO && act.b1 == m.id)
                    }))
        });
        let budget = XMUL_MAX_MACROS.saturating_sub(layer.macros.len());
        for mac in macros.iter().take(budget) {
            if mac.steps.is_empty() {
                continue;
            }
            let Some(id) = key_to_xmul(mac.trigger) else {
                continue;
            };
            // Never overwrite a non-macro or synthetic/SS5 trigger-turbo binding set by set_binding().
            let existing_is_non_user_macro = layer.activators.iter().any(|a| {
                a.source == id
                    && a.bindings.iter().any(|(_, act)| {
                        if act.kind != ACTION_MACRO {
                            return true;
                        }
                        layer
                            .macros
                            .iter()
                            .any(|m| m.id == act.b1 && is_synth_or_ss5_trigger_turbo(id, m).is_some())
                    })
            });
            if existing_is_non_user_macro {
                continue;
            }
            let mut elapsed = 0u16;
            let mut steps = Vec::with_capacity(mac.steps.len().min(XMUL_MAX_STEPS));
            let mut last_step_delay = 0u16;
            for st in mac.steps.iter().take(XMUL_MAX_STEPS) {
                let release = st.event == MacroEvent::Release;
                let action = match st.key {
                    ControllerKey::Lt => XmulAction {
                        kind: ACTION_LEFT_TRIGGER,
                        b1: if release { 0 } else { 255 },
                        b2: 0,
                        b3: 0,
                    },
                    ControllerKey::Rt => XmulAction {
                        kind: ACTION_RIGHT_TRIGGER,
                        b1: if release { 0 } else { 255 },
                        b2: 0,
                        b3: 0,
                    },
                    other => {
                        let Some(code) = key_to_xmul(other).filter(|&c| c < XMUL_GAMEPAD_KEYS)
                        else {
                            continue;
                        };
                        XmulAction {
                            kind: ACTION_BUTTON,
                            b1: code,
                            b2: 0,
                            b3: 0,
                        }
                    }
                };
                steps.push((u8::from(release), action, elapsed));
                last_step_delay = st.delay;
                elapsed = elapsed.saturating_add(st.delay);
            }
            if steps.is_empty() {
                continue;
            }
            let (when, mode, interval) = match mac.playback {
                MacroPlayback::Once => (ON_PRESS, 0u8, mac.repeat_interval),
                MacroPlayback::WhileHeld => (
                    ON_HOLD,
                    1u8,
                    if mac.repeat_interval > 0 {
                        mac.repeat_interval
                    } else {
                        last_step_delay.max(20)
                    },
                ),
                MacroPlayback::Toggle => (
                    ON_TOGGLE,
                    1u8,
                    if mac.repeat_interval > 0 {
                        mac.repeat_interval
                    } else {
                        last_step_delay.max(20)
                    },
                ),
            };
            layer.macros.push(XmulMacro {
                id,
                mode,
                interval,
                flags: 0,
                steps,
            });
            layer.activators.retain(|a| a.source != id);
            if layer.activators.len() < XMUL_MAX_ACTIVATORS {
                layer.activators.push(XmulActivator {
                    source: id,
                    reserved: [0, 0],
                    bindings: vec![(
                        when,
                        XmulAction {
                            kind: ACTION_MACRO,
                            b1: id,
                            b2: 0,
                            b3: 0,
                        },
                    )],
                });
            }
        }
    }
}

fn is_trigger_turbo_macro(mac: &XmulMacro) -> Option<ControllerKey> {
    if mac.mode != 1 || mac.steps.len() != 2 {
        return None;
    }
    let (ev0, a0, _) = &mac.steps[0];
    let (ev1, a1, _) = &mac.steps[1];
    if *ev0 != 0 || *ev1 != 1 || a0.kind != a1.kind {
        return None;
    }
    match a0.kind {
        ACTION_LEFT_TRIGGER => Some(ControllerKey::Lt),
        ACTION_RIGHT_TRIGGER => Some(ControllerKey::Rt),
        _ => None,
    }
}

fn is_synth_or_ss5_trigger_turbo(src: u8, mac: &XmulMacro) -> Option<ControllerKey> {
    let key = is_trigger_turbo_macro(mac)?;
    if mac.id >= TRIGGER_TURBO_MACRO_BASE || mac.id != src {
        Some(key)
    } else {
        None
    }
}

fn parse_stick_record(body: &[u8]) -> Result<XmulStickRecord> {
    let curve = XmulCurve8::from_bytes(&body[0..11])?;
    let flags = body[11];
    Ok(XmulStickRecord {
        curve,
        invert_x: (flags & FLAG_INVERT_X) != 0,
        invert_y: (flags & FLAG_INVERT_Y) != 0,
        clamp: (flags & FLAG_CLAMP) != 0,
    })
}

fn parse_gyro_record(body: &[u8]) -> Result<XmulGyroRecord> {
    let curve = XmulCurve8::from_bytes(&body[0..11])?;
    let flags = body[11];
    let target = if body[12] <= 3 { body[12] } else { 0 };
    let mut keys = [(0u8, 0xFFu8); 4];
    let gates = if body.len() >= 21 { 4 } else { 1 };
    for i in 0..gates {
        keys[i] = (body[13 + 2 * i], body[14 + 2 * i]);
    }
    let axis_x = if body.len() >= 23 && body[21] <= 3 {
        body[21]
    } else {
        1
    };
    let axis_y = if body.len() >= 23 && body[22] <= 3 {
        body[22]
    } else {
        2
    };
    let margin = if body.len() >= 24 { body[23] } else { 32 };
    Ok(XmulGyroRecord {
        curve,
        invert_x: (flags & FLAG_INVERT_X) != 0,
        invert_y: (flags & FLAG_INVERT_Y) != 0,
        target,
        keys,
        axis_x,
        axis_y,
        margin,
    })
}

fn parse_feedback_record(body: &[u8]) -> Result<XmulFeedbackRecord> {
    let flags = body[0];
    let curve = XmulCurve8::from_bytes(&body[1..12])?;
    Ok(XmulFeedbackRecord { flags, curve })
}

fn write_stick_record(out: &mut Vec<u8>, tag: u8, rec: &XmulStickRecord) {
    out.push(tag);
    out.push(12);
    out.extend_from_slice(&rec.curve.to_bytes());
    let mut flags = 0u8;
    if rec.invert_x {
        flags |= FLAG_INVERT_X;
    }
    if rec.invert_y {
        flags |= FLAG_INVERT_Y;
    }
    if rec.clamp {
        flags |= FLAG_CLAMP;
    }
    out.push(flags);
}

fn write_trigger_record(out: &mut Vec<u8>, tag: u8, curve: &XmulCurve8) {
    out.push(tag);
    out.push(11);
    out.extend_from_slice(&curve.to_bytes());
}

fn write_gyro_record(out: &mut Vec<u8>, rec: &XmulGyroRecord) {
    out.push(CURVE_MOTION);
    out.push(24);
    out.extend_from_slice(&rec.curve.to_bytes());
    let mut flags = 0u8;
    if rec.invert_x {
        flags |= FLAG_INVERT_X;
    }
    if rec.invert_y {
        flags |= FLAG_INVERT_Y;
    }
    out.push(flags);
    out.push(rec.target);
    for &(mode, key) in &rec.keys {
        out.push(mode);
        out.push(key);
    }
    out.push(rec.axis_x);
    out.push(rec.axis_y);
    out.push(rec.margin);
}

fn write_feedback_record(out: &mut Vec<u8>, tag: u8, rec: &XmulFeedbackRecord) {
    out.push(tag);
    out.push(12);
    out.push(rec.flags);
    out.extend_from_slice(&rec.curve.to_bytes());
}
