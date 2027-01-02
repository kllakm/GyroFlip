use crate::keys::{ControllerKey, KeySentinel};
use crate::stick_curve::{CurvePoint, StickCurveCompiler};
use serde::{Deserialize, Serialize};

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left = 0,
    Right = 1,
}

impl Side {
    pub fn as_usize(self) -> usize {
        self as usize
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SwitchFaceButtons {
    /// Swap A↔B and X↔Y so buttons keep Xbox positions on hosts reading by position.
    Positions,
    /// Keep printed letters (Switch console / SDL 2).
    Letters,
}

impl SwitchFaceButtons {
    pub fn title(self) -> &'static str {
        match self {
            Self::Positions => "Xbox positions",
            Self::Letters => "Printed letters",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShiftMode {
    Hold,
    Toggle,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum ButtonAction {
    Standard,
    Remap(ControllerKey),
    Macro,
    KeyboardMouse,
    ShiftLayer { layer: u8, mode: ShiftMode },
    Unknown(u8),
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TurboMode {
    WhileHeld = 1,
    Toggle = 2,
}

impl TurboMode {
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            2 => Self::Toggle,
            _ => Self::WhileHeld,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::WhileHeld => "While held",
            Self::Toggle => "Toggle on press",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TurboConfig {
    pub frequency: u8,
    pub mode: TurboMode,
}

impl TurboConfig {
    pub fn new(frequency: u8, mode: TurboMode) -> Self {
        Self { frequency, mode }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ButtonBinding {
    pub action: ButtonAction,
    pub turbo: Option<TurboConfig>,
}

impl Default for ButtonBinding {
    fn default() -> Self {
        Self {
            action: ButtonAction::Standard,
            turbo: None,
        }
    }
}

impl ButtonBinding {
    pub fn from_raw(source: ControllerKey, target: u8, mode: u8, frequency: u8) -> Self {
        if target == KeySentinel::MACRO {
            return Self {
                action: ButtonAction::Macro,
                turbo: None,
            };
        }
        let turbo = if frequency > 0 {
            Some(TurboConfig {
                frequency,
                mode: TurboMode::from_raw(mode),
            })
        } else {
            None
        };
        if target == KeySentinel::IDENTITY || target == source.as_u8() {
            Self {
                action: ButtonAction::Standard,
                turbo,
            }
        } else if target == KeySentinel::KEYBOARD_MOUSE {
            Self {
                action: ButtonAction::KeyboardMouse,
                turbo: None,
            }
        } else if let Some(key) = ControllerKey::from_raw(target) {
            Self {
                action: ButtonAction::Remap(key),
                turbo,
            }
        } else {
            Self {
                action: ButtonAction::Unknown(target),
                turbo,
            }
        }
    }

    pub fn encoded(&self, source: ControllerKey) -> (u8, u8, u8) {
        let mut target = match self.action {
            ButtonAction::Standard => KeySentinel::IDENTITY,
            ButtonAction::Remap(key) => key.as_u8(),
            ButtonAction::Macro => return (KeySentinel::MACRO, 0, 0),
            ButtonAction::KeyboardMouse => return (KeySentinel::KEYBOARD_MOUSE, 0, 0),
            ButtonAction::ShiftLayer { .. } => KeySentinel::IDENTITY,
            ButtonAction::Unknown(raw) => raw,
        };
        match self.turbo {
            Some(turbo) if turbo.frequency > 0 => {
                if target == KeySentinel::IDENTITY {
                    target = source.as_u8();
                }
                (target, turbo.mode as u8, turbo.frequency)
            }
            _ => (target, 0, 0),
        }
    }

    pub fn is_default(&self) -> bool {
        self.action == ButtonAction::Standard && self.turbo.is_none()
    }

    pub fn describe(&self, source: ControllerKey) -> String {
        let mut text = match self.action {
            ButtonAction::Standard => source.name().to_string(),
            ButtonAction::Remap(k) => k.name().to_string(),
            ButtonAction::Macro => "Macro".to_string(),
            ButtonAction::KeyboardMouse => "Keyboard/mouse (Windows only)".to_string(),
            ButtonAction::ShiftLayer { layer, mode } => match mode {
                ShiftMode::Hold => format!("Hold Shift {layer}"),
                ShiftMode::Toggle => format!("Toggle Shift {layer}"),
            },
            ButtonAction::Unknown(raw) => format!("Unknown (0x{raw:02X})"),
        };
        if let Some(t) = self.turbo {
            text.push_str(&format!(" · turbo {}/s", t.frequency));
        }
        text
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StickCurve {
    Standard = 0,
    Instant = 1,
    Delay = 2,
    Custom = 3,
}

impl StickCurve {
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0 => Self::Standard,
            1 => Self::Instant,
            2 => Self::Delay,
            _ => Self::Custom,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Standard => "Linear",
            Self::Instant => "Instant",
            Self::Delay => "Delayed",
            Self::Custom => "Custom",
        }
    }

    pub fn points(self) -> Option<(CurvePoint, CurvePoint)> {
        match self {
            Self::Standard => Some((CurvePoint::new(63, 63), CurvePoint::new(127, 127))),
            Self::Instant => Some((CurvePoint::new(64, 96), CurvePoint::new(127, 127))),
            Self::Delay => Some((CurvePoint::new(64, 32), CurvePoint::new(127, 127))),
            Self::Custom => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StickSettings {
    pub curve: StickCurve,
    pub dead_zone: u8,
    pub outer_dead_zone: u8,
    pub point1: CurvePoint,
    pub point2: CurvePoint,
    pub circular: bool,
    pub is_stick: bool,
    pub bank: Vec<u8>,
    #[serde(default)]
    pub invert_x: bool,
    #[serde(default)]
    pub invert_y: bool,
}

impl StickSettings {
    pub const NOT_A_STICK: u8 = 127;

    pub fn apply_preset(&mut self, preset: StickCurve) {
        self.curve = preset;
        if let Some((p1, p2)) = preset.points() {
            self.point1 = p1;
            self.point2 = p2;
        }
    }

    pub fn normalized(&self) -> Self {
        let mut s = self.clone();
        s.dead_zone = s.dead_zone.min(100);
        s.outer_dead_zone = s.outer_dead_zone.min(100 - s.dead_zone);
        s.point1.x = s.point1.x.min(127);
        s.point1.y = s.point1.y.min(127);
        s.point2.x = s.point2.x.min(127);
        s.point2.y = s.point2.y.min(127);
        if s.point1.x > s.point2.x {
            std::mem::swap(&mut s.point1, &mut s.point2);
        }
        s
    }
}

impl Default for StickSettings {
    fn default() -> Self {
        Self {
            curve: StickCurve::Standard,
            dead_zone: 0,
            outer_dead_zone: 0,
            point1: CurvePoint::new(63, 63),
            point2: CurvePoint::new(127, 127),
            circular: false,
            is_stick: true,
            bank: vec![50, 62, 75, 87, 100, 112, 125, 137, 150],
            invert_x: false,
            invert_y: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerTravel {
    pub start: u8,
    pub end: u8,
}

impl TriggerTravel {
    pub const FULL: Self = Self { start: 0, end: 255 };
    pub const HAIR_TRIGGER: Self = Self { start: 0, end: 40 };

    pub fn new(start: u8, end: u8) -> Self {
        Self { start, end }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GyroTarget {
    Off = 0,
    LeftStick = 1,
    RightStick = 2,
    Mouse = 3,
}

impl GyroTarget {
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            1 => Self::LeftStick,
            2 => Self::RightStick,
            3 => Self::Mouse,
            _ => Self::Off,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::LeftStick => "Left stick",
            Self::RightStick => "Right stick",
            Self::Mouse => "Mouse (Windows only)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GyroActivation {
    Hold,
    Toggle,
}

impl GyroActivation {
    pub fn title(self) -> &'static str {
        match self {
            Self::Hold => "While held",
            Self::Toggle => "Toggle on press",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GyroGateKey {
    pub key: ControllerKey,
    pub activation: GyroActivation,
}

fn default_mouse_margin() -> u8 {
    32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GyroCurveSettings {
    pub start_x: u8,
    pub end_x: u8,
    pub end_y: u8,
    pub count: u8,
    pub p1: [u8; 2],
    pub p2: [u8; 2],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GyroSettings {
    pub target: GyroTarget,
    pub enable_key: Option<ControllerKey>,
    pub activation: GyroActivation,
    pub dead_zone: u8,
    pub sensitivity_x: u8,
    pub sensitivity_y: u8,
    pub second_key: Option<ControllerKey>,
    #[serde(default)]
    pub invert_x: bool,
    #[serde(default)]
    pub invert_y: bool,
    #[serde(default)]
    pub extra_keys: Vec<GyroGateKey>,
    #[serde(default = "default_mouse_margin")]
    pub mouse_margin: u8,
    #[serde(default)]
    pub curve: Option<GyroCurveSettings>,
}

impl Default for GyroSettings {
    fn default() -> Self {
        Self {
            target: GyroTarget::Off,
            enable_key: Some(ControllerKey::Lt),
            activation: GyroActivation::Hold,
            dead_zone: 4,
            sensitivity_x: 25,
            sensitivity_y: 25,
            second_key: None,
            invert_x: false,
            invert_y: false,
            extra_keys: Vec::new(),
            mouse_margin: 32,
            curve: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GripMotor {
    pub enabled: bool,
    pub minimum: u8,
    pub maximum: u8,
    pub scale: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GripVibration {
    pub enabled: bool,
    pub left: GripMotor,
    pub right: GripMotor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerGear {
    pub minimum: u8,
    pub maximum: u8,
    pub filter: u8,
    pub scale: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerVibration {
    pub enabled: bool,
    pub left: TriggerGear,
    pub right: TriggerGear,
}

/// One on-board Vader 5 Pro profile (840-byte mapping blob, layout `3.2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingProfile {
    pub bytes: Vec<u8>,
}

impl MappingProfile {
    pub const SIZE: usize = 840;
    pub const SUPPORTED_LAYOUT: u16 = 770; // 0x02, 0x03 => 3.2

    const OFF_KEY_TABLE: usize = 13;
    const OFF_STICK_CORE: usize = 109;
    const OFF_TRIGGER_TRAVEL: usize = 123;
    const OFF_MOTION: usize = 137;
    const OFF_GRIP: usize = 145;
    const OFF_TRIGGER_MOTORS: usize = 154;
    const OFF_DATA_VERSION: usize = 225;
    const OFF_NAME: usize = 770;
    const OFF_STICK_EXTRA: usize = 790;

    pub fn new(mut bytes: Vec<u8>) -> Self {
        if bytes.len() < Self::SIZE {
            bytes.resize(Self::SIZE, 0xFF);
        }
        Self { bytes }
    }

    pub fn layout_version(&self) -> u16 {
        u16::from_le_bytes([self.bytes[0], self.bytes[1]])
    }

    pub fn layout_description(&self) -> String {
        format!("{}.{}", self.bytes[1], self.bytes[0])
    }

    pub fn is_layout_supported(&self) -> bool {
        self.layout_version() == Self::SUPPORTED_LAYOUT
    }

    pub fn data_version(&self) -> u16 {
        u16::from_le_bytes([
            self.bytes[Self::OFF_DATA_VERSION],
            self.bytes[Self::OFF_DATA_VERSION + 1],
        ])
    }

    pub fn set_data_version(&mut self, v: u16) {
        let le = v.to_le_bytes();
        self.bytes[Self::OFF_DATA_VERSION] = le[0];
        self.bytes[Self::OFF_DATA_VERSION + 1] = le[1];
    }

    /// Profile name: up to 10 UTF-16LE code units.
    pub fn name(&self) -> String {
        let mut units = Vec::new();
        for i in 0..10 {
            let o = Self::OFF_NAME + 2 * i;
            let unit = u16::from_le_bytes([self.bytes[o], self.bytes[o + 1]]);
            if unit == 0 || unit == 0xFFFF {
                break;
            }
            units.push(unit);
        }
        String::from_utf16_lossy(&units)
    }

    pub fn set_name(&mut self, name: &str) {
        let mut units: Vec<u16> = name.encode_utf16().take(10).collect();
        if let Some(&last) = units.last() {
            if (0xD800..=0xDBFF).contains(&last) {
                units.pop();
            }
        }
        for i in 0..10 {
            let o = Self::OFF_NAME + 2 * i;
            let spare_untouched = i >= 8 && self.bytes[o] == 0xFF && self.bytes[o + 1] == 0xFF;
            if i >= units.len() && spare_untouched {
                continue;
            }
            let unit = units.get(i).copied().unwrap_or(0);
            let le = unit.to_le_bytes();
            self.bytes[o] = le[0];
            self.bytes[o + 1] = le[1];
        }
    }

    pub fn binding(&self, key: ControllerKey) -> ButtonBinding {
        let base = Self::OFF_KEY_TABLE + (key.as_u8() as usize) * 3;
        ButtonBinding::from_raw(
            key,
            self.bytes[base],
            self.bytes[base + 1],
            self.bytes[base + 2],
        )
    }

    pub fn set_binding(&mut self, key: ControllerKey, binding: &ButtonBinding) {
        let base = Self::OFF_KEY_TABLE + (key.as_u8() as usize) * 3;
        let (b0, b1, b2) = binding.encoded(key);
        self.bytes[base] = b0;
        self.bytes[base + 1] = b1;
        self.bytes[base + 2] = b2;
    }

    pub fn stick(&self, side: Side) -> StickSettings {
        let core = Self::OFF_STICK_CORE + 7 * side.as_usize();
        let extra = Self::OFF_STICK_EXTRA + 12 * side.as_usize();
        let center = self.bytes[core + 1];
        let edge = self.bytes[extra + 11];
        StickSettings {
            curve: StickCurve::from_raw(self.bytes[core]),
            dead_zone: if center <= 100 { center } else { 0 },
            outer_dead_zone: if edge <= 100 { edge } else { 0 },
            point1: CurvePoint::new(self.bytes[core + 2], self.bytes[core + 3]),
            point2: CurvePoint::new(self.bytes[core + 4], self.bytes[core + 5]),
            circular: self.bytes[extra + 10] == 1,
            is_stick: center != StickSettings::NOT_A_STICK,
            bank: self.bytes[extra + 1..extra + 10].to_vec(),
            invert_x: false,
            invert_y: false,
        }
    }

    pub fn set_stick(&mut self, side: Side, settings: &StickSettings) {
        let core = Self::OFF_STICK_CORE + 7 * side.as_usize();
        let extra = Self::OFF_STICK_EXTRA + 12 * side.as_usize();
        let s = settings.normalized();
        let current = self.stick(side);
        self.bytes[core] = s.curve as u8;
        self.bytes[extra] = s.curve as u8;
        self.bytes[core + 1] = s.dead_zone;
        self.bytes[core + 2] = s.point1.x;
        self.bytes[core + 3] = s.point1.y;
        self.bytes[core + 4] = s.point2.x;
        self.bytes[core + 5] = s.point2.y;
        if !current.is_stick
            || current.dead_zone != s.dead_zone
            || current.outer_dead_zone != s.outer_dead_zone
            || current.point1 != s.point1
            || current.point2 != s.point2
        {
            let bank = StickCurveCompiler::bank(s.dead_zone, s.outer_dead_zone, s.point1, s.point2);
            self.bytes[extra + 1..extra + 10].copy_from_slice(&bank);
        }
        self.bytes[extra + 10] = u8::from(s.circular);
        self.bytes[extra + 11] = s.outer_dead_zone;
    }

    pub fn trigger(&self, side: Side) -> TriggerTravel {
        let base = Self::OFF_TRIGGER_TRAVEL + 7 * side.as_usize();
        TriggerTravel::new(self.bytes[base + 1], self.bytes[base + 6])
    }

    pub fn set_trigger(&mut self, side: Side, travel: TriggerTravel) {
        let base = Self::OFF_TRIGGER_TRAVEL + 7 * side.as_usize();
        let lo = travel.start.min(travel.end);
        let hi = travel.start.max(travel.end);
        self.bytes[base + 1] = lo;
        self.bytes[base + 2] = lo;
        self.bytes[base + 3] = lo;
        self.bytes[base + 4] = hi;
        self.bytes[base + 5] = hi;
        self.bytes[base + 6] = hi;
    }

    pub fn gyro(&self) -> GyroSettings {
        let b = Self::OFF_MOTION;
        let target = GyroTarget::from_raw(self.bytes[b]);
        GyroSettings {
            target,
            enable_key: ControllerKey::from_raw(self.bytes[b + 1]),
            activation: if self.bytes[b + 2] == 1 {
                GyroActivation::Hold
            } else {
                GyroActivation::Toggle
            },
            dead_zone: self.bytes[b + 3].min(100),
            sensitivity_x: self.bytes[b + 4].min(100),
            sensitivity_y: self.bytes[b + 5].min(100),
            second_key: if self.bytes[b] == GyroTarget::Off as u8 {
                None
            } else {
                ControllerKey::from_raw(self.bytes[b + 7])
            },
            invert_x: false,
            invert_y: false,
            extra_keys: Vec::new(),
            mouse_margin: 32,
            curve: None,
        }
    }

    pub fn set_gyro(&mut self, gyro: &GyroSettings) {
        let b = Self::OFF_MOTION;
        self.bytes[b] = gyro.target as u8;
        self.bytes[b + 2] = if gyro.activation == GyroActivation::Hold {
            1
        } else {
            0
        };
        if gyro.target == GyroTarget::Mouse {
            // Mirror Space Station's Mouse branch: host process holds keys and deadzone.
            self.bytes[b + 1] = 0xFF;
            self.bytes[b + 3] = 0;
            self.bytes[b + 7] = 0xFF;
        } else {
            self.bytes[b + 1] = gyro.enable_key.map(|k| k.as_u8()).unwrap_or(0xFF);
            self.bytes[b + 3] = gyro.dead_zone.min(100);
            self.bytes[b + 7] = if gyro.activation == GyroActivation::Hold {
                gyro.second_key.map(|k| k.as_u8()).unwrap_or(0xFF)
            } else {
                0xFF
            };
        }
        self.bytes[b + 4] = gyro.sensitivity_x.min(100);
        self.bytes[b + 5] = gyro.sensitivity_y.min(100);
        match gyro.target {
            GyroTarget::LeftStick => self.bytes[b + 6] = 1,
            GyroTarget::RightStick | GyroTarget::Mouse => self.bytes[b + 6] = 0,
            GyroTarget::Off => {}
        }
    }

    pub fn grip_vibration(&self) -> GripVibration {
        let b = Self::OFF_GRIP;
        let motor = |o: usize| GripMotor {
            enabled: self.bytes[o] == 0,
            minimum: self.bytes[o + 1].min(self.bytes[o + 2]),
            maximum: self.bytes[o + 1].max(self.bytes[o + 2]),
            scale: self.bytes[o + 3],
        };
        GripVibration {
            enabled: self.bytes[b] == 0,
            left: motor(b + 1),
            right: motor(b + 5),
        }
    }

    pub fn set_grip_vibration(&mut self, vib: GripVibration) {
        let b = Self::OFF_GRIP;
        self.bytes[b] = if vib.enabled { 0 } else { 0xFF };
        for (o, m) in [(b + 1, vib.left), (b + 5, vib.right)] {
            self.bytes[o] = if m.enabled { 0 } else { 0xFF };
            self.bytes[o + 1] = m.minimum.min(m.maximum);
            self.bytes[o + 2] = m.minimum.max(m.maximum);
            self.bytes[o + 3] = m.scale;
        }
    }

    pub fn trigger_vibration(&self) -> TriggerVibration {
        let b = Self::OFF_TRIGGER_MOTORS;
        let gear = |o: usize| TriggerGear {
            minimum: self.bytes[o + 1].min(self.bytes[o + 2]),
            maximum: self.bytes[o + 1].max(self.bytes[o + 2]),
            filter: self.bytes[o + 3],
            scale: self.bytes[o + 5],
        };
        TriggerVibration {
            enabled: self.bytes[b] == 0,
            left: gear(b + 1),
            right: gear(b + 15),
        }
    }

    pub fn set_trigger_vibration(&mut self, vib: TriggerVibration) {
        let b = Self::OFF_TRIGGER_MOTORS;
        self.bytes[b] = if vib.enabled { 0 } else { 1 };
        for (o, g) in [(b + 1, vib.left), (b + 15, vib.right)] {
            self.bytes[o + 1] = g.minimum.min(g.maximum);
            self.bytes[o + 2] = g.minimum.max(g.maximum);
            self.bytes[o + 3] = g.filter;
            self.bytes[o + 5] = g.scale;
        }
    }

    fn nintendo_position(key: ControllerKey) -> Option<ControllerKey> {
        match key {
            ControllerKey::A => Some(ControllerKey::B),
            ControllerKey::B => Some(ControllerKey::A),
            ControllerKey::X => Some(ControllerKey::Y),
            ControllerKey::Y => Some(ControllerKey::X),
            _ => None,
        }
    }

    /// Prepares a copy for the Nintendo Switch bank (stripping host-only KM bindings,
    /// and swapping A↔B and X↔Y when `face_buttons == SwitchFaceButtons::Positions`).
    pub fn normalized_for_switch(&self, face_buttons: SwitchFaceButtons) -> Self {
        let mut copy = self.clone();
        for &key in ControllerKey::ALL {
            let mut binding = copy.binding(key);
            let target = match binding.action {
                ButtonAction::KeyboardMouse => {
                    binding = ButtonBinding::default();
                    copy.set_binding(key, &binding);
                    key
                }
                ButtonAction::Standard => key,
                ButtonAction::Remap(k) => k,
                ButtonAction::Macro | ButtonAction::ShiftLayer { .. } | ButtonAction::Unknown(_) => continue,
            };
            if face_buttons == SwitchFaceButtons::Positions {
                if let Some(swapped) = Self::nintendo_position(target) {
                    binding.action = if swapped == key {
                        ButtonAction::Standard
                    } else {
                        ButtonAction::Remap(swapped)
                    };
                    copy.set_binding(key, &binding);
                }
            }
        }
        copy
    }
}
