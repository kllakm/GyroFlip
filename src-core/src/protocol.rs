//! Wire framing for the Vader 5 Pro vendor HID interface (usage page `0xFFA0`).
//!
//! Legacy (7.1.x.x) request frame (32 bytes):
//!   `[0] 0x5A  [1] 0xA5  [2] command  [3] length = 2 + payload.len()`
//!   `[4..] payload  [2 + length] checksum = sum(bytes[2..2 + length]) & 0xFF`
//!
//! GPA6 (7.2.x.x) request frame (32 bytes):
//!   `[0] 0x5A  [1] 0xA5  [2] command  [3] length = 2 + payload.len()`
//!   `[4..] payload  [31] checksum = sum(bytes[2..31]) & 0xFF`
//!
//! Reply frame (32 bytes):
//!   `[0] 0x5A  [1] 0xA5  [2] command  [3] total_packets  [4] packet_index`
//!   `[5..31] payload  [31] sum(bytes[2..31]) & 0xFF`

use crate::error::{Result, VaderError};
use serde::{Deserialize, Serialize};
use std::fmt;

pub const FRAME_SIZE: usize = 32;
pub const MAGIC: [u8; 2] = [0x5A, 0xA5];
/// `0xA7` is `ReadLighting` on Legacy 7.1 and `PROFILE_SAVE` on GPA6 7.2.
pub const CMD_GPA6_SAVE_SLOT: u8 = 0xA7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProtocolDialect {
    Legacy,
    Gpa6,
}

impl ProtocolDialect {
    pub fn label(self) -> &'static str {
        match self {
            Self::Legacy => "Legacy (layout 3.2)",
            Self::Gpa6 => "GPA6 (XMUL v10)",
        }
    }
}

/// Commands that exist in the vendor SDK and must never be sent by OpenStation.
/// - `0x1F`: reboots into the firmware bootloader
/// - `0xAF`: resets all four profiles despite taking a slot argument
/// - `0xFD`: wipes the whole device
/// - `0xFE`: rewrites device identity
pub const FORBIDDEN_COMMANDS: [u8; 4] = [0x1F, 0xAF, 0xFD, 0xFE];

pub fn is_forbidden(cmd: u8) -> bool {
    FORBIDDEN_COMMANDS.contains(&cmd)
}

pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

/// CRC-16/CCITT-FALSE (poly `0x1021`, init `0xFFFF`, matching `crc_hqx` and `vader5fw`).
pub fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// IEEE CRC-32 (poly `0xEDB88320`, init `0xFFFFFFFF`, final XOR `0xFFFFFFFF`, matching `zlib.crc32`).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

pub fn is_frame(data: &[u8]) -> bool {
    data.len() >= 5 && data[0] == MAGIC[0] && data[1] == MAGIC[1]
}

/// Builds a padded 32-byte legacy request frame (short checksum right after payload).
pub fn build_request(cmd: u8, payload: &[u8]) -> [u8; FRAME_SIZE] {
    assert!(
        payload.len() + 5 <= FRAME_SIZE,
        "payload of {} bytes overflows a 32-byte frame",
        payload.len()
    );
    let mut frame = [0u8; FRAME_SIZE];
    frame[0] = MAGIC[0];
    frame[1] = MAGIC[1];
    frame[2] = cmd;
    frame[3] = (2 + payload.len()) as u8;
    frame[4..4 + payload.len()].copy_from_slice(payload);
    let end = 2 + frame[3] as usize;
    frame[end] = checksum(&frame[2..end]);
    frame
}

/// Builds a padded 32-byte GPA6 request frame (additive checksum always at byte 31).
pub fn build_gpa6_request(cmd: u8, payload: &[u8]) -> [u8; FRAME_SIZE] {
    assert!(
        payload.len() <= 27,
        "GPA6 payload of {} bytes exceeds 27 bytes",
        payload.len()
    );
    let mut frame = [0u8; FRAME_SIZE];
    frame[0] = MAGIC[0];
    frame[1] = MAGIC[1];
    frame[2] = cmd;
    frame[3] = (2 + payload.len()) as u8;
    frame[4..4 + payload.len()].copy_from_slice(payload);
    frame[31] = checksum(&frame[2..31]);
    frame
}

/// Checks GPA6 reply checksum in either compact (`end`) or padded (`31`) form.
pub fn gpa6_checksum_ok(body: &[u8; FRAME_SIZE], end: usize) -> Option<usize> {
    if body[0..2] != MAGIC || end < 4 || end >= FRAME_SIZE {
        return None;
    }
    let candidates: &[usize] = if end == 31 { &[31] } else { &[end, 31] };
    for &check in candidates {
        if check < end || check >= FRAME_SIZE {
            continue;
        }
        if body[end..check].iter().any(|&b| b != 0)
            || body[check + 1..FRAME_SIZE].iter().any(|&b| b != 0)
        {
            continue;
        }
        if checksum(&body[2..check]) == body[check] {
            return Some(check);
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gpa6ReplyLen {
    Fixed(usize),
    V21ReadPage,
}

/// Parses and validates a 32-byte GPA6 reply frame, returning its payload bytes.
pub fn parse_gpa6_reply(
    body: &[u8; FRAME_SIZE],
    expected_cmd: u8,
    len: Gpa6ReplyLen,
    v21: bool,
) -> Result<Vec<u8>> {
    if body[0..2] != MAGIC || body[2] != expected_cmd {
        return Err(VaderError::InvalidArgument(format!(
            "Unexpected GPA6 header for command 0x{expected_cmd:02X}"
        )));
    }
    let start = if !v21 {
        if body[3] == 0 {
            if gpa6_checksum_ok(body, 6).is_none() {
                return Err(VaderError::InvalidArgument(format!(
                    "Bad GPA6 error checksum for command 0x{expected_cmd:02X}"
                )));
            }
            return Err(VaderError::InvalidArgument(format!(
                "GPA6 command 0x{expected_cmd:02X} error {}",
                body[5]
            )));
        }
        if body[3] != 1 || body[4] != 0 {
            return Err(VaderError::InvalidArgument(format!(
                "Malformed GPA6 status bytes for command 0x{expected_cmd:02X}"
            )));
        }
        5
    } else {
        3
    };

    let count = match len {
        Gpa6ReplyLen::Fixed(n) => n,
        Gpa6ReplyLen::V21ReadPage => {
            if body[3] != 0 {
                return Err(VaderError::InvalidArgument(
                    "GPA6 v21 read page expected op=0".to_string(),
                ));
            }
            let c = body[10] as usize;
            if !(1..=20).contains(&c) {
                return Err(VaderError::InvalidArgument(format!(
                    "GPA6 v21 read page count out of range: {c}"
                )));
            }
            8 + c
        }
    };

    let end = start + count;
    if end >= FRAME_SIZE {
        return Err(VaderError::InvalidArgument(format!(
            "GPA6 reply payload too large ({end} bytes) for command 0x{expected_cmd:02X}"
        )));
    }
    if gpa6_checksum_ok(body, end).is_none() {
        return Err(VaderError::InvalidArgument(format!(
            "Bad GPA6 reply checksum for command 0x{expected_cmd:02X}"
        )));
    }
    Ok(body[start..end].to_vec())
}

pub fn hex_string(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    Heartbeat = 0x01,
    ReadNickname = 0x02,
    HardwareStatus = 0x03,
    ReadUid = 0x04,
    ProtocolVersions = 0x07,
    DataReportStatus = 0x10,
    SetDataReport = 0x11,
    Rumble = 0x12,
    FeatureToggle = 0x13,
    ReportRate = 0x14,
    JoystickPrecision = 0x15,
    JoystickSensitivity = 0x16,
    SleepTime = 0x17,
    WriteNickname = 0x18,
    HapticMode = 0x53,
    Gpa6Options = 0xA0,
    ProfileVersions = 0xA1,
    ActivateProfile = 0xA2,
    ReadMapping = 0xA3,
    WriteMappingStart = 0xA4,
    WriteMappingPack = 0xA5,
    SaveConfig = 0xA6,
    ReadLighting = 0xA7,
    WriteLightingStart = 0xA8,
    WriteLightingPack = 0xA9,
    SaveSwitchConfig = 0xAB,
    ReadMacros = 0xAC,
    WriteMacrosStart = 0xAD,
    WriteMacrosPack = 0xAE,
    InputReport = 0xEF,
    Factory = 0xFA,
}

impl Command {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0x01 => Self::Heartbeat,
            0x02 => Self::ReadNickname,
            0x03 => Self::HardwareStatus,
            0x04 => Self::ReadUid,
            0x07 => Self::ProtocolVersions,
            0x10 => Self::DataReportStatus,
            0x11 => Self::SetDataReport,
            0x12 => Self::Rumble,
            0x13 => Self::FeatureToggle,
            0x14 => Self::ReportRate,
            0x15 => Self::JoystickPrecision,
            0x16 => Self::JoystickSensitivity,
            0x17 => Self::SleepTime,
            0x18 => Self::WriteNickname,
            0x53 => Self::HapticMode,
            0xA0 => Self::Gpa6Options,
            0xA1 => Self::ProfileVersions,
            0xA2 => Self::ActivateProfile,
            0xA3 => Self::ReadMapping,
            0xA4 => Self::WriteMappingStart,
            0xA5 => Self::WriteMappingPack,
            0xA6 => Self::SaveConfig,
            0xA7 => Self::ReadLighting,
            0xA8 => Self::WriteLightingStart,
            0xA9 => Self::WriteLightingPack,
            0xAB => Self::SaveSwitchConfig,
            0xAC => Self::ReadMacros,
            0xAD => Self::WriteMacrosStart,
            0xAE => Self::WriteMacrosPack,
            0xEF => Self::InputReport,
            0xFA => Self::Factory,
            _ => return None,
        })
    }
}

/// A parsed 32-byte reply frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Reply {
    pub raw: [u8; FRAME_SIZE],
}

impl Reply {
    pub fn parse(data: &[u8]) -> Option<Self> {
        if !is_frame(data) {
            return None;
        }
        let mut raw = [0u8; FRAME_SIZE];
        let copy_len = data.len().min(FRAME_SIZE);
        raw[..copy_len].copy_from_slice(&data[..copy_len]);
        Some(Self { raw })
    }

    pub fn from_array(raw: [u8; FRAME_SIZE]) -> Option<Self> {
        Self::parse(&raw)
    }

    pub fn command(&self) -> u8 {
        self.raw[2]
    }

    pub fn total(&self) -> usize {
        self.raw[3] as usize
    }

    pub fn index(&self) -> usize {
        self.raw[4] as usize
    }

    pub fn checksum_ok(&self) -> bool {
        self.raw[31] == checksum(&self.raw[2..31])
    }

    pub fn u16_le(&self, offset: usize) -> u16 {
        u16::from_le_bytes([self.raw[offset], self.raw[offset + 1]])
    }
}

impl fmt::Debug for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "<Reply 0x{:02X} {}/{} {}>",
            self.command(),
            self.index(),
            self.total(),
            hex_string(&self.raw)
        )
    }
}
