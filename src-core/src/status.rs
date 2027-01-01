use crate::protocol::{ProtocolDialect, Reply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Protocol format versions returned by GPA6 command `0x07`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolVersions {
    pub global: u16,
    pub mapping: u16,
    pub lighting: u16,
}

impl ProtocolVersions {
    pub fn from_payload(p: &[u8]) -> Option<Self> {
        if p.len() != 6 {
            return None;
        }
        Some(Self {
            global: u16::from_le_bytes([p[0], p[1]]),
            mapping: u16::from_le_bytes([p[2], p[3]]),
            lighting: u16::from_le_bytes([p[4], p[5]]),
        })
    }
}

/// Feature flags exposed to the UI based on the connected firmware dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCapabilities {
    pub dialect: ProtocolDialect,
    pub supports_hw_gyro_invert: bool,
    pub supports_hw_gyro_mouse: bool,
    pub supports_gyro_four_keys: bool,
    pub supports_stick_invert: bool,
    pub supports_trigger_zones: bool,
    pub supports_layers: bool,
}

impl DeviceCapabilities {
    pub fn legacy() -> Self {
        Self {
            dialect: ProtocolDialect::Legacy,
            supports_hw_gyro_invert: false,
            supports_hw_gyro_mouse: false,
            supports_gyro_four_keys: false,
            supports_stick_invert: false,
            supports_trigger_zones: false,
            supports_layers: false,
        }
    }

    pub fn gpa6_xmul_v10() -> Self {
        Self {
            dialect: ProtocolDialect::Gpa6,
            supports_hw_gyro_invert: true,
            supports_hw_gyro_mouse: true,
            supports_gyro_four_keys: true,
            supports_stick_invert: true,
            supports_trigger_zones: true,
            supports_layers: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatteryState {
    Discharging = 0,
    Charging = 1,
    Full = 2,
    Unknown = 0xF,
}

impl BatteryState {
    pub fn from_raw(v: u8) -> Self {
        match v {
            0 => Self::Discharging,
            1 => Self::Charging,
            2 => Self::Full,
            _ => Self::Unknown,
        }
    }
}

/// Identity, battery, and firmware versions from the heartbeat (`0x01`) reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_type: u8,
    pub connect_byte: u8,
    /// Legacy: 0..=5 (20% per step). GPA6: 0..=10 (10% per step).
    pub battery_level: u8,
    pub battery_state: BatteryState,
    pub firmware: Option<String>,
    pub receiver_firmware: Option<String>,
    pub si_firmware: Option<String>,
    pub trigger_firmware: Option<String>,
    pub screen_firmware: Option<String>,
    pub adc_firmware: Option<String>,
    pub rf_firmware: Option<String>,
    #[serde(default)]
    pub gpa6: bool,
    #[serde(default)]
    pub firmware_raw: u16,
    #[serde(default)]
    pub features: u8,
    #[serde(default)]
    pub protocol_versions: Option<ProtocolVersions>,
    pub raw: Vec<u8>,
}

impl DeviceInfo {
    pub fn vader5_model_name(device_type: u8) -> Option<&'static str> {
        match device_type {
            130 => Some("Vader 5 Pro"),
            144 => Some("Vader 5 Pro Dragon Ball"),
            145 => Some("Vader 5 Pro Honkai Impact 3rd"),
            _ => None,
        }
    }

    pub fn is_vader5(&self) -> bool {
        Self::vader5_model_name(self.device_type).is_some()
    }

    pub fn model_name(&self) -> String {
        match Self::vader5_model_name(self.device_type) {
            Some(name) => name.to_string(),
            None => format!("Flydigi device (type {})", self.device_type),
        }
    }

    pub fn battery_percent(&self) -> u8 {
        let step = if self.gpa6 { 10 } else { 20 };
        (self.battery_level.saturating_mul(step)).min(100)
    }

    pub fn battery_description(&self) -> String {
        match self.battery_state {
            BatteryState::Full => "Charged".to_string(),
            BatteryState::Charging => format!("{} %, charging", self.battery_percent()),
            BatteryState::Discharging => format!("{} %", self.battery_percent()),
            BatteryState::Unknown => "Unknown".to_string(),
        }
    }

    pub fn firmware_numbers(&self) -> Vec<u32> {
        self.firmware
            .as_deref()
            .unwrap_or("")
            .split('.')
            .filter_map(|p| p.parse::<u32>().ok())
            .collect()
    }

    pub fn parse_bcd_version(v: Option<&str>) -> u16 {
        let Some(s) = v else { return 0 };
        let parts: Vec<u16> = s
            .split('.')
            .filter_map(|p| p.parse::<u16>().ok())
            .collect();
        if parts.len() != 4 || parts.iter().any(|&d| d > 9) {
            return 0;
        }
        (parts[0] << 12) | (parts[1] << 8) | (parts[2] << 4) | parts[3]
    }

    pub fn is_valid_bcd(v: u16) -> bool {
        v != 0
            && (v & 0xF) <= 9
            && ((v >> 4) & 0xF) <= 9
            && ((v >> 8) & 0xF) <= 9
            && ((v >> 12) & 0xF) <= 9
    }

    pub fn is_cable(&self) -> bool {
        self.connect_byte == if self.gpa6 { 0 } else { 1 }
    }

    pub fn is_receiver(&self) -> bool {
        if self.gpa6 {
            self.connect_byte == 1
                || (self.connect_byte == 2 && self.receiver_firmware.is_some())
        } else {
            self.connect_byte == 2
        }
    }

    pub fn si_raw(&self) -> u16 {
        Self::parse_bcd_version(self.si_firmware.as_deref())
    }

    pub fn rf_raw(&self) -> u16 {
        Self::parse_bcd_version(self.rf_firmware.as_deref())
    }

    pub fn dongle_raw(&self) -> u16 {
        Self::parse_bcd_version(self.receiver_firmware.as_deref())
    }

    pub fn from_reply(reply: &Reply) -> Self {
        let r = &reply.raw;
        let battery = r[11];
        let firmware_raw = u16::from_be_bytes([r[15], r[16]]);
        let gpa6 = firmware_raw >= 0x7200;
        let (battery_state, battery_level, features) = if gpa6 {
            let state = if (battery & 0x20) != 0 {
                BatteryState::Charging
            } else {
                BatteryState::Discharging
            };
            (state, battery & 0x1F, r[29])
        } else {
            (BatteryState::from_raw(battery >> 4), battery & 0x0F, 0)
        };
        let version = |i: usize| -> Option<String> {
            let hi = r[i];
            let lo = r[i + 1];
            if hi == 0 && lo == 0 {
                None
            } else {
                Some(format!("{}.{}.{}.{}", hi >> 4, hi & 0xF, lo >> 4, lo & 0xF))
            }
        };
        Self {
            device_type: r[5],
            connect_byte: r[6],
            battery_state,
            battery_level,
            firmware: version(15),
            receiver_firmware: version(17),
            si_firmware: version(19),
            trigger_firmware: version(21),
            screen_firmware: version(23),
            adc_firmware: version(25),
            rf_firmware: version(27),
            gpa6,
            firmware_raw,
            features,
            protocol_versions: None,
            raw: r.to_vec(),
        }
    }
}

/// On-device feature toggles reported by command `0x03`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DeviceFeature {
    FastProfileSwap = 1,
    XboxHomeButton = 2,
    MotionDebounce = 3,
    Turbo = 4,
    JoystickDebounce = 5,
    JoystickAutoCalibration = 6,
    JoystickRebound = 7,
    ScreenStatusBar = 8,
    ScreenOff = 9,
    Audio = 10,
}

impl DeviceFeature {
    pub const ALL: &'static [DeviceFeature] = &[
        Self::FastProfileSwap,
        Self::XboxHomeButton,
        Self::MotionDebounce,
        Self::Turbo,
        Self::JoystickDebounce,
        Self::JoystickAutoCalibration,
        Self::JoystickRebound,
        Self::ScreenStatusBar,
        Self::ScreenOff,
        Self::Audio,
    ];

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::FastProfileSwap => "Quick profile switching",
            Self::XboxHomeButton => "Xbox Home button",
            Self::MotionDebounce => "Gyro debounce",
            Self::Turbo => "Turbo button",
            Self::JoystickDebounce => "Stick debounce",
            Self::JoystickAutoCalibration => "Stick auto-calibration",
            Self::JoystickRebound => "Stick snap-back filter",
            Self::ScreenStatusBar => "Screen status bar always on",
            Self::ScreenOff => "Screen off",
            Self::Audio => "Audio",
        }
    }

    pub fn cli_name(self) -> &'static str {
        match self {
            Self::FastProfileSwap => "quick-switch",
            Self::XboxHomeButton => "xbox-home",
            Self::MotionDebounce => "gyro-debounce",
            Self::Turbo => "turbo",
            Self::JoystickDebounce => "stick-debounce",
            Self::JoystickAutoCalibration => "stick-autocal",
            Self::JoystickRebound => "stick-rebound",
            Self::ScreenStatusBar => "screen-statusbar",
            Self::ScreenOff => "screen-off",
            Self::Audio => "audio",
        }
    }

    pub fn requires(self) -> Option<DeviceFeature> {
        if self == Self::JoystickAutoCalibration {
            Some(Self::JoystickDebounce)
        } else {
            None
        }
    }

    fn bytes(self) -> (usize, usize, u8) {
        let index = (self as u8) - 1;
        if index < 8 {
            (5, 6, index)
        } else {
            (7, 8, index - 8)
        }
    }
}

/// Settings block from the hardware status (`0x03`) reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareStatus {
    pub supported: BTreeSet<DeviceFeature>,
    pub enabled: BTreeSet<DeviceFeature>,
    /// 0 means never.
    pub sleep_minutes: u8,
    /// 0 means not adjustable on this device.
    pub report_rate: u8,
    pub joystick_precision: u8,
    pub joystick_sensitivity: u8,
    pub raw: Vec<u8>,
}

impl HardwareStatus {
    pub const SLEEP_CHOICES: &'static [(u8, &'static str)] = &[
        (1, "1 minute"),
        (5, "5 minutes"),
        (15, "15 minutes"),
        (60, "1 hour"),
        (180, "3 hours"),
        (0, "Never"),
    ];

    /// Wire code and bit depth.
    pub const PRECISION_CHOICES: &'static [(u8, &'static str)] = &[
        (1, "8 bit"),
        (4, "9 bit"),
        (2, "10 bit"),
        (5, "11 bit"),
        (3, "12 bit"),
    ];

    /// Larger wire value is slower.
    pub const SENSITIVITY_CHOICES: &'static [(u8, &'static str)] =
        &[(14, "Fast"), (17, "Medium"), (19, "Slow")];

    pub fn precision_adjustable(&self) -> bool {
        self.joystick_precision != 0
    }

    pub fn sensitivity_adjustable(&self) -> bool {
        self.joystick_sensitivity != 0
    }

    pub fn from_reply(reply: &Reply) -> Self {
        let r = &reply.raw;
        let mut supported = BTreeSet::new();
        let mut enabled = BTreeSet::new();
        for &f in DeviceFeature::ALL {
            let (s, e, bit) = f.bytes();
            if (r[s] >> bit) & 1 == 1 {
                supported.insert(f);
            }
            if (r[e] >> bit) & 1 == 1 {
                enabled.insert(f);
            }
        }
        Self {
            supported,
            enabled,
            sleep_minutes: r[9],
            report_rate: r[10],
            joystick_precision: r[11],
            joystick_sensitivity: r[12],
            raw: r.to_vec(),
        }
    }
}

/// Who receives the controller's data streams (`0x10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataReportStatus {
    pub controller_data: bool,
    pub raw_input_stream: bool,
    pub keyboard_data: bool,
    pub mouse_data: bool,
    pub third_party_control: bool,
    pub controlled_by: String,
}

impl DataReportStatus {
    pub fn from_reply(reply: &Reply) -> Self {
        let r = &reply.raw;
        let name_end = r[10..30]
            .iter()
            .position(|&b| b == 0 || b == 0xFF)
            .unwrap_or(20);
        Self {
            controller_data: r[5] == 1,
            raw_input_stream: r[6] == 1,
            keyboard_data: r[7] == 1,
            mouse_data: r[8] == 1,
            third_party_control: r[9] == 1,
            controlled_by: String::from_utf8_lossy(&r[10..10 + name_end]).into_owned(),
        }
    }

    /// Parses the 5-byte GPA6 `0x10` payload: `[claimed, 0, 0, 0, allowed]`.
    pub fn from_gpa6_reply(payload: &[u8]) -> Option<Self> {
        if payload.len() != 5 {
            return None;
        }
        let claimed = payload[0];
        let allowed = payload[4];
        if claimed > 1 || allowed > 1 || payload[1..4] != [0, 0, 0] {
            return None;
        }
        Some(Self {
            controller_data: true,
            raw_input_stream: false,
            keyboard_data: false,
            mouse_data: false,
            third_party_control: allowed != 0,
            controlled_by: if claimed != 0 {
                "External App".to_string()
            } else {
                String::new()
            },
        })
    }
}

/// Parsed GPA6 `RAM 1` (`CURRENT_SETTINGS`, 82 bytes: `mode`, `slot`, 80-byte `GlobalConfig`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpa6SettingsBlock {
    pub mode: u8,
    pub slot: u8,
    pub sleep_minutes: u8,
    pub quick_switch: bool,
    pub name: String,
    pub auto_center: bool,
    pub local_mapping: bool,
    pub report_hz: u16,
    pub stick_bits: u8,
    pub third_party: bool,
    pub xinput_home: bool,
    pub raw: Vec<u8>,
}

impl Gpa6SettingsBlock {
    pub const SIZE: usize = 82;

    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < Self::SIZE {
            return None;
        }
        let mode = data[0];
        let slot = data[1];
        let cfg = &data[2..82];
        let sleep_minutes = cfg[3];
        let quick_switch = cfg[4] != 0;
        let name_end = cfg[7..39]
            .iter()
            .position(|&b| b == 0 || b == 0xFF)
            .unwrap_or(32);
        let name = String::from_utf8_lossy(&cfg[7..7 + name_end]).into_owned();
        let auto_center = cfg[39] != 0;
        let local_mapping = cfg[40] != 0;
        let report_hz = u16::from_le_bytes([cfg[41], cfg[42]]);
        let stick_bits = cfg[43];
        let third_party = cfg[47] != 0;
        let xinput_home = cfg[52] != 0;
        Some(Self {
            mode,
            slot,
            sleep_minutes,
            quick_switch,
            name,
            auto_center,
            local_mapping,
            report_hz,
            stick_bits,
            third_party,
            xinput_home,
            raw: data[..Self::SIZE].to_vec(),
        })
    }

    pub fn nickname(&self) -> Option<String> {
        if self.name.is_empty() || self.name.chars().any(|c| c.is_control()) {
            None
        } else {
            Some(self.name.clone())
        }
    }

    pub fn precision_code_from_bits(bits: u8) -> u8 {
        match bits {
            8 => 1,
            9 => 4,
            10 => 2,
            11 => 5,
            12 => 3,
            _ => 0,
        }
    }

    pub fn bits_from_precision_code(code: u8) -> Option<u8> {
        match code {
            1 => Some(8),
            4 => Some(9),
            2 => Some(10),
            5 => Some(11),
            3 => Some(12),
            _ => None,
        }
    }

    pub fn to_hardware_status(&self) -> HardwareStatus {
        let mut supported = BTreeSet::new();
        let mut enabled = BTreeSet::new();
        for f in [
            DeviceFeature::FastProfileSwap,
            DeviceFeature::XboxHomeButton,
            DeviceFeature::Turbo,
            DeviceFeature::JoystickAutoCalibration,
        ] {
            supported.insert(f);
        }
        if self.quick_switch {
            enabled.insert(DeviceFeature::FastProfileSwap);
        }
        if self.xinput_home {
            enabled.insert(DeviceFeature::XboxHomeButton);
        }
        if self.local_mapping {
            enabled.insert(DeviceFeature::Turbo);
        }
        if self.auto_center {
            enabled.insert(DeviceFeature::JoystickAutoCalibration);
        }
        let report_rate = match self.report_hz {
            1000 => 1,
            500 => 2,
            250 => 3,
            _ => 0,
        };
        HardwareStatus {
            supported,
            enabled,
            sleep_minutes: self.sleep_minutes,
            report_rate,
            joystick_precision: Self::precision_code_from_bits(self.stick_bits),
            joystick_sensitivity: 0,
            raw: self.raw.clone(),
        }
    }
}

/// Active profile and each profile's revision tag (`0xA1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileVersions {
    pub active: usize,
    pub switch_mode_active: bool,
    pub data_versions: [u16; 4],
    #[serde(default)]
    pub gpa6: bool,
}

impl ProfileVersions {
    pub const COUNT: usize = 4;
    pub const UNWRITTEN: u16 = 0xFFFF;

    pub fn from_reply(reply: &Reply) -> Self {
        let raw = reply.raw[5] as usize;
        let switch_mode_active = (4..=7).contains(&raw);
        let active = if switch_mode_active {
            raw - 4
        } else if raw <= 3 {
            raw
        } else {
            0
        };
        let data_versions = [
            reply.u16_le(6),
            reply.u16_le(8),
            reply.u16_le(10),
            reply.u16_le(12),
        ];
        Self {
            active,
            switch_mode_active,
            data_versions,
            gpa6: false,
        }
    }

    /// Parses the 11-byte GPA6 `0xA1`/`0xA2` payload: `slot`, four `u16_le` slot CRCs, global CRC.
    pub fn from_gpa6_payload(payload: &[u8]) -> Option<Self> {
        if payload.len() != 11 {
            return None;
        }
        let active = payload[0] as usize;
        if active >= Self::COUNT {
            return None;
        }
        let data_versions = [
            u16::from_le_bytes([payload[1], payload[2]]),
            u16::from_le_bytes([payload[3], payload[4]]),
            u16::from_le_bytes([payload[5], payload[6]]),
            u16::from_le_bytes([payload[7], payload[8]]),
        ];
        Some(Self {
            active,
            switch_mode_active: false,
            data_versions,
            gpa6: true,
        })
    }

    pub fn is_factory_default(&self, profile: usize) -> bool {
        if profile >= Self::COUNT {
            return false;
        }
        if self.gpa6 {
            self.data_versions[profile] == 0
        } else {
            self.data_versions[profile] == Self::UNWRITTEN
        }
    }
}

/// Trigger haptic motor modes read from GPA6 `RAM 6` (`HAPT`, 64 bytes).
/// Mode values: `0 = Off`, `1 = Program`, `2 = Wave (Follow Rumble)`, `3 = Stream`, `4 = Effect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriggerHapticModes {
    pub left_mode: u8,
    pub right_mode: u8,
    pub available: bool,
}

impl TriggerHapticModes {
    pub fn from_hapt_ram(raw: &[u8]) -> Option<Self> {
        if raw.len() != 64 || raw[0] != 2 || raw[32] != 2 {
            return None;
        }
        Some(Self {
            left_mode: raw[1],
            right_mode: raw[12],
            available: true,
        })
    }
}
