//! Official 4-chip firmware transition planner, SHA-256 verifier, and
//! CRC-32/MPEG-2 helper for Vader 5 Pro (`DeviceType 130`).
//!
//! Pinned hashes & transition order match:
//! - `AltMugen/Vader5-Control/factory/vader5_factory_updater/constants.py`
//! - `AltMugen/Vader5-Control/factory/vader5_factory_updater/planner.py`
//! - `AltMugen/Vader5-Control/factory/vader5_factory_updater/rollback.py`
//! - `savely-krasovsky/flydigi-vader-5-pro-fw/docs/flashing.md`

use crate::error::{Result, VaderError};
use crate::status::DeviceInfo;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const VADER5_DEVICE_TYPE: u8 = 130;

pub const VID_FLYDIGI: u16 = 0x37D7;
pub const PID_VADER5: u16 = 0x2401;
pub const VID_SWITCH: u16 = 0x057E;
pub const PID_SWITCH: u16 = 0x2009;
pub const VID_BR23: u16 = 0x4C4A;
pub const PID_BR23: u16 = 0x2342;
pub const VID_MH_DFU: u16 = 0x0483;
pub const PID_MH_DFU: u16 = 0x5720;

pub const MAIN_LEGACY: u16 = 0x7154; // 7.1.5.4
pub const MAIN_TARGET: u16 = 0x7228; // 7.2.2.8
pub const SI_LEGACY: [u16; 2] = [0x3517, 0x3518];
pub const SI_TARGET: u16 = 0x3605; // 3.6.0.5
pub const RF_TARGET: u16 = 0x1048; // 1.0.4.8
pub const DONGLE_TARGET: u16 = 0x0485; // 0.4.8.5
pub const FEATURE_GPA6_VADER: u8 = 0x27;

pub const SPACE_STATION_VERSION: &str = "4.2.2.3";
pub const SPACE_STATION_URL: &str = "https://tencent-android.cdn.flydigi.com/PC/SpaceStation4.0/Flydigi%20Space%20Station_setup_4.2.2.3.exe";
pub const SPACE_STATION_MIRROR_URL: &str = "https://andriod-1300023079.cos.ap-shanghai.myqcloud.com/PC/SpaceStation4.0/Flydigi%20Space%20Station_setup_4.2.2.3.exe";
pub const SPACE_STATION_SHA256: &str =
    "cee0ffe9ae6101256003995b424acf51b9518aa90736258872a0d710f0172e9f";

pub const INNOEXTRACT_VERSION: &str = "1.13.0";
pub const INNOEXTRACT_URL: &str =
    "https://github.com/crazy-max/innoextract/releases/download/v1.13.0/innoextract-windows-amd64.exe";
pub const INNOEXTRACT_SHA256: &str =
    "5700fb1e82e6812bb341b964470537161e07a127d29eecfe176f5198cf215a59";

pub const FIRMWARE_CONSOLE_SHA256: &str =
    "76ececaa988c5493d38d045e366e7d327112c9f29d8be717a6b2be1ead70c971";
pub const JL_DLL_SHA256: &str =
    "b29e78f9f9445251f5a59fd873fc00a5f058e73920575706080ece313553bdb1";
pub const HIDAPI_DLL_SHA256: &str =
    "d4c05ba2138cb5259a7f796464b5eaa63b9f8f67bb5cb003f96989244ee01583";
pub const SI_3605_SHA256: &str =
    "4634d9594dbea7ed1bd981a791489e8c4352279842f86e84f60c336662eccb53";
pub const SI_3518_SHA256: &str =
    "b9463b4cd73bd364144fb98997816bb52f134b8da03df2115d47f106de910005";

pub const MAIN_7228_URL: &str =
    "https://api-web.cdn.flydigi.com/devicefirmwares/2026/12/02/OTA_F5_MH2113_Refactor_V7228_1130.bin";
pub const MAIN_7228_SIZE: u64 = 218_504;
pub const MAIN_7228_SHA256: &str =
    "16f5c6e953fa14758bc337e9f61c5ecad75dd7a01918b7a72a66763d82a542db";

pub const RF_1048_URL: &str =
    "https://api-web.cdn.flydigi.com/devicefirmwares/2026/12/02/OTA_F5_8208_V1048_1130.bin";
pub const RF_1048_SIZE: u64 = 27_380;
pub const RF_1048_SHA256: &str =
    "b8dae900e58b69fc6b0329bba89041042520d7aaf27860d44ca42e08a14d3eec";

pub const DONGLE_0485_URL: &str =
    "https://api-web.cdn.flydigi.com/devicefirmwares/2026/12/02/OTA_F5_Dongle_V0485_1130.bin";
pub const DONGLE_0485_SIZE: u64 = 27_028;
pub const DONGLE_0485_SHA256: &str =
    "3116de578957f4745b794a75a412ab9ef6d098e3da4d639889bedc4e9edd2519";

pub const MAIN_7154_SHA256: &str =
    "3b81a4ad188da14afd97384dae24f5bbd1e1434468a850ec5555eaf1fa3c637d";
pub const MAIN_7154_FALLBACK_URL: &str =
    "https://github.com/AltMugen/flydigi-vader-5-pro-stock-firmware/releases/download/stock-7.1.5.4/Main-7.1.5.4.bin";

pub const RECOVERY_HINT_TEXT: &str = "Nothing was written to flash. Unplug USB-C, hold Start for 8 seconds until the LED stops flashing and turns off, wait 20 seconds, then power back on, plug directly into a motherboard USB port, and click Re-scan & Resume.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FirmwarePhaseKind {
    Si,
    Rf,
    Main,
    Receiver,
    RollbackMain,
    RollbackSi,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirmwarePhasePlan {
    pub kind: FirmwarePhaseKind,
    pub label: String,
    pub chip_module: u8,
    pub chip_type: u8,
    pub asset_rel_path: String,
    pub expected_sha256: String,
    pub target_version: String,
    pub skipped: bool,
    pub reason: String,
}

fn bcd_string(v: u16) -> String {
    format!(
        "{}.{}.{}.{}",
        (v >> 12) & 0xF,
        (v >> 8) & 0xF,
        (v >> 4) & 0xF,
        v & 0xF
    )
}

/// Fail-closed controller upgrade planner (`SI -> RF -> Main`, wired USB-C only).
/// Automatically marks chips already at target version as `skipped: true`.
pub fn plan_controller_upgrade(info: &DeviceInfo) -> Result<Vec<FirmwarePhasePlan>> {
    if info.device_type != VADER5_DEVICE_TYPE {
        return Err(VaderError::InvalidArgument(format!(
            "Expected Vader 5 Pro (DeviceType 130), got {}.",
            info.device_type
        )));
    }
    if !info.is_cable() {
        return Err(VaderError::InvalidArgument(
            "Controller update requires a direct wired USB-C cable connection with the 2.4 GHz receiver unplugged."
                .into(),
        ));
    }
    let main = info.firmware_raw;
    let si = info.si_raw();
    let rf = info.rf_raw();

    if main != MAIN_LEGACY && main != MAIN_TARGET {
        return Err(VaderError::InvalidArgument(format!(
            "Unsupported Main firmware {}. Expected 7.1.5.4 or 7.2.2.8.",
            info.firmware.as_deref().unwrap_or("unknown")
        )));
    }

    if main == MAIN_TARGET {
        if si != SI_TARGET {
            return Err(VaderError::InvalidArgument(format!(
                "Main 7.2.2.8 with SI {} is refused.",
                info.si_firmware.as_deref().unwrap_or("unknown")
            )));
        }
        if rf != RF_TARGET {
            return Err(VaderError::InvalidArgument(format!(
                "Main 7.2.2.8 with RF {} is not a supported state.",
                info.rf_firmware.as_deref().unwrap_or("unknown")
            )));
        }
        return Ok(vec![
            si_phase(true, "Already at 3.6.0.5"),
            rf_phase(true, "Already at 1.0.4.8"),
            main_phase(true, "Already at 7.2.2.8"),
        ]);
    }

    // Legacy Main 7.1.5.4
    if !SI_LEGACY.contains(&si) && si != SI_TARGET {
        return Err(VaderError::InvalidArgument(format!(
            "Unsupported SI firmware {}. Expected 3.5.1.7, 3.5.1.8, or 3.6.0.5.",
            info.si_firmware.as_deref().unwrap_or("unknown")
        )));
    }
    if !DeviceInfo::is_valid_bcd(rf) {
        return Err(VaderError::InvalidArgument(format!(
            "Invalid RF firmware version {}.",
            info.rf_firmware.as_deref().unwrap_or("unknown")
        )));
    }
    if rf > RF_TARGET {
        return Err(VaderError::InvalidArgument(format!(
            "RF {} is newer than target 1.0.4.8; refusing to downgrade.",
            bcd_string(rf)
        )));
    }

    let si_skip = si == SI_TARGET;
    let rf_skip = rf == RF_TARGET;
    Ok(vec![
        si_phase(
            si_skip,
            if si_skip {
                "Already at 3.6.0.5"
            } else {
                "Upgrade SI / Jieli BR23 to 3.6.0.5"
            },
        ),
        rf_phase(
            rf_skip,
            if rf_skip {
                "Already at 1.0.4.8"
            } else {
                "Upgrade Controller RF to 1.0.4.8"
            },
        ),
        main_phase(false, "Upgrade Main MCU to 7.2.2.8 (unlocks HW gyro invert)"),
    ])
}

/// Separate dongle-mode receiver upgrade planner (`0.4.8.5`).
pub fn plan_receiver_upgrade(info: &DeviceInfo) -> Result<Vec<FirmwarePhasePlan>> {
    if info.device_type != VADER5_DEVICE_TYPE {
        return Err(VaderError::InvalidArgument(format!(
            "Expected Vader 5 Pro (DeviceType 130), got {}.",
            info.device_type
        )));
    }
    if !info.is_receiver() {
        return Err(VaderError::InvalidArgument(
            "Receiver update requires the 2.4 GHz USB receiver connected (unplug USB-C first)."
                .into(),
        ));
    }
    if info.firmware_raw != MAIN_LEGACY && info.firmware_raw != MAIN_TARGET {
        return Err(VaderError::InvalidArgument(format!(
            "Unsupported Main firmware {}.",
            info.firmware.as_deref().unwrap_or("unknown")
        )));
    }
    let dongle = info.dongle_raw();
    if !DeviceInfo::is_valid_bcd(dongle) {
        return Err(VaderError::InvalidArgument(format!(
            "Receiver version unavailable or invalid ({}).",
            info.receiver_firmware.as_deref().unwrap_or("none")
        )));
    }
    if dongle > DONGLE_TARGET {
        return Err(VaderError::InvalidArgument(format!(
            "Receiver {} is newer than target 0.4.8.5; refusing to downgrade.",
            bcd_string(dongle)
        )));
    }
    let skip = dongle == DONGLE_TARGET;
    Ok(vec![FirmwarePhasePlan {
        kind: FirmwarePhaseKind::Receiver,
        label: "USB Receiver 0.4.8.5".to_string(),
        chip_module: 6,
        chip_type: 2,
        asset_rel_path: "bin/controller/f5/5.0/dongle_chip_V0485.bin".to_string(),
        expected_sha256: DONGLE_0485_SHA256.to_string(),
        target_version: "0.4.8.5".to_string(),
        skipped: skip,
        reason: if skip {
            "Already at 0.4.8.5".to_string()
        } else {
            "Upgrade USB dongle to 0.4.8.5".to_string()
        },
    }])
}

pub fn can_rollback_main(info: &DeviceInfo) -> Result<()> {
    if info.device_type != VADER5_DEVICE_TYPE
        || !info.is_cable()
        || !info.gpa6
        || info.firmware_raw != MAIN_TARGET
        || info.si_raw() != SI_TARGET
        || info.rf_raw() != RF_TARGET
    {
        return Err(VaderError::InvalidArgument(
            "Main rollback requires wired USB-C Vader 5 Pro on Main 7.2.2.8 + SI 3.6.0.5 + RF 1.0.4.8."
                .into(),
        ));
    }
    Ok(())
}

pub fn can_rollback_si(info: &DeviceInfo) -> Result<()> {
    if info.device_type != VADER5_DEVICE_TYPE
        || !info.is_cable()
        || info.gpa6
        || info.firmware_raw != MAIN_LEGACY
        || info.si_raw() != SI_TARGET
        || info.rf_raw() != RF_TARGET
    {
        return Err(VaderError::InvalidArgument(
            "SI rollback requires wired USB-C Vader 5 Pro already rolled back to Main 7.1.5.4 + SI 3.6.0.5 + RF 1.0.4.8."
                .into(),
        ));
    }
    Ok(())
}

pub fn verify_after_phase(kind: FirmwarePhaseKind, info: &DeviceInfo) -> Result<()> {
    if info.device_type != VADER5_DEVICE_TYPE {
        return Err(VaderError::VerificationFailed(
            "Controller returned unexpected device type.".into(),
        ));
    }
    match kind {
        FirmwarePhaseKind::Si => {
            if !info.is_cable() || info.firmware_raw != MAIN_LEGACY || info.si_raw() != SI_TARGET {
                return Err(VaderError::VerificationFailed(format!(
                    "After SI phase expected wired Main 7.1.5.4 + SI 3.6.0.5, got Main {} / SI {}.",
                    info.firmware.as_deref().unwrap_or("?"),
                    info.si_firmware.as_deref().unwrap_or("?")
                )));
            }
        }
        FirmwarePhaseKind::Rf => {
            if !info.is_cable()
                || info.firmware_raw != MAIN_LEGACY
                || info.si_raw() != SI_TARGET
                || info.rf_raw() != RF_TARGET
            {
                return Err(VaderError::VerificationFailed(format!(
                    "After RF phase expected wired Main 7.1.5.4 + SI 3.6.0.5 + RF 1.0.4.8, got {} / {} / {}.",
                    info.firmware.as_deref().unwrap_or("?"),
                    info.si_firmware.as_deref().unwrap_or("?"),
                    info.rf_firmware.as_deref().unwrap_or("?")
                )));
            }
        }
        FirmwarePhaseKind::Main => {
            if !info.is_cable()
                || !info.gpa6
                || info.firmware_raw != MAIN_TARGET
                || info.si_raw() != SI_TARGET
                || info.rf_raw() != RF_TARGET
                || info.features != FEATURE_GPA6_VADER
            {
                return Err(VaderError::VerificationFailed(format!(
                    "After Main phase expected GPA6 Main 7.2.2.8 (features 0x27) + SI 3.6.0.5 + RF 1.0.4.8, got {} (0x{:02X}) / {} / {}.",
                    info.firmware.as_deref().unwrap_or("?"),
                    info.features,
                    info.si_firmware.as_deref().unwrap_or("?"),
                    info.rf_firmware.as_deref().unwrap_or("?")
                )));
            }
        }
        FirmwarePhaseKind::Receiver => {
            if !info.is_receiver() || info.dongle_raw() != DONGLE_TARGET {
                return Err(VaderError::VerificationFailed(format!(
                    "After receiver phase expected dongle 0.4.8.5, got {}.",
                    info.receiver_firmware.as_deref().unwrap_or("?")
                )));
            }
        }
        FirmwarePhaseKind::RollbackMain => {
            if !info.is_cable()
                || info.gpa6
                || info.firmware_raw != MAIN_LEGACY
                || info.si_raw() != SI_TARGET
                || info.rf_raw() != RF_TARGET
            {
                return Err(VaderError::VerificationFailed(format!(
                    "Main rollback verification failed: got {} / {} / {}.",
                    info.firmware.as_deref().unwrap_or("?"),
                    info.si_firmware.as_deref().unwrap_or("?"),
                    info.rf_firmware.as_deref().unwrap_or("?")
                )));
            }
        }
        FirmwarePhaseKind::RollbackSi => {
            if !info.is_cable()
                || info.gpa6
                || info.firmware_raw != MAIN_LEGACY
                || info.si_raw() != 0x3518
                || info.rf_raw() != RF_TARGET
            {
                return Err(VaderError::VerificationFailed(format!(
                    "SI rollback verification failed: got {} / {} / {}.",
                    info.firmware.as_deref().unwrap_or("?"),
                    info.si_firmware.as_deref().unwrap_or("?"),
                    info.rf_firmware.as_deref().unwrap_or("?")
                )));
            }
        }
    }
    Ok(())
}

/// Strict `FirmwareConsole.exe` result check matching Flydigi's official Electron wrapper.
pub fn check_console_output(exit_code: i32, stdout: &str, stderr: &str) -> Result<()> {
    let lower_out = stdout.to_ascii_lowercase();
    let lower_err = stderr.to_ascii_lowercase();
    let has_success = lower_out.contains("success");
    let has_fail = lower_out.contains("fail") || lower_err.contains("fail");
    if exit_code != 0 || !has_success || has_fail || !stderr.trim().is_empty() {
        return Err(VaderError::VerificationFailed(format!(
            "FirmwareConsole failed (exit {exit_code}): {} {}",
            stdout.trim(),
            stderr.trim()
        )));
    }
    Ok(())
}

fn si_phase(skipped: bool, reason: &str) -> FirmwarePhasePlan {
    FirmwarePhasePlan {
        kind: FirmwarePhaseKind::Si,
        label: "SI / Jieli BR23 3.6.0.5".to_string(),
        chip_module: 2,
        chip_type: 9,
        asset_rel_path: "bin/controller/f5/5.0/si_chip_V3605.ufw".to_string(),
        expected_sha256: SI_3605_SHA256.to_string(),
        target_version: "3.6.0.5".to_string(),
        skipped,
        reason: reason.to_string(),
    }
}

fn rf_phase(skipped: bool, reason: &str) -> FirmwarePhasePlan {
    FirmwarePhasePlan {
        kind: FirmwarePhaseKind::Rf,
        label: "Controller RF 1.0.4.8".to_string(),
        chip_module: 1,
        chip_type: 2,
        asset_rel_path: "bin/controller/f5/5.0/rf_chip_V1048.bin".to_string(),
        expected_sha256: RF_1048_SHA256.to_string(),
        target_version: "1.0.4.8".to_string(),
        skipped,
        reason: reason.to_string(),
    }
}

fn main_phase(skipped: bool, reason: &str) -> FirmwarePhasePlan {
    FirmwarePhasePlan {
        kind: FirmwarePhaseKind::Main,
        label: "Main MCU 7.2.2.8".to_string(),
        chip_module: 0,
        chip_type: 5,
        asset_rel_path: "bin/controller/f5/5.0/main_chip_V7228.bin".to_string(),
        expected_sha256: MAIN_7228_SHA256.to_string(),
        target_version: "7.2.2.8".to_string(),
        skipped,
        reason: reason.to_string(),
    }
}

// ============================================================================
// CRC-32/MPEG-2 (Megahunt 0483:5720 activation record)
// ============================================================================

/// CRC-32/MPEG-2 (poly `0x04C11DB7`, init `0xFFFFFFFF`, MSB-first, no final XOR).
pub fn crc32_mpeg2(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ 0x04C1_1DB7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

// ============================================================================
// Pure-Rust FIPS 180-4 SHA-256 (zero external crate dependencies)
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[4 * i],
                block[4 * i + 1],
                block[4 * i + 2],
                block[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                Self::compress(&mut self.h, &self.buf);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let block: &[u8; 64] = data[..64].try_into().unwrap();
            Self::compress(&mut self.h, block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            Self::compress(&mut self.h, &self.buf);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        Self::compress(&mut self.h, &self.buf);

        let mut out = [0u8; 32];
        for (i, word) in self.h.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut s = Sha256::new();
    s.update(data);
    s.finalize()
}

pub fn sha256_hex(data: &[u8]) -> String {
    sha256_bytes(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

// ============================================================================
// Native Win32 USB PnP Enumeration (zero PowerShell / child-process overhead)
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbInventory {
    pub vader_count: usize,
    pub br23_present: bool,
    pub switch_present: bool,
    pub mh_dfu_present: bool,
}

#[cfg(windows)]
pub fn discover_f5_usb_devices() -> UsbInventory {
    use std::ffi::OsString;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStringExt;
    use windows::core::PCWSTR;
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
        SetupDiGetDeviceInstanceIdW, DIGCF_ALLCLASSES, DIGCF_PRESENT, SP_DEVINFO_DATA,
    };

    let mut inv = UsbInventory::default();
    unsafe {
        let Ok(dev_info) =
            SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
        else {
            return inv;
        };

        let mut index = 0u32;
        let mut buf = [0u16; 512];
        loop {
            let mut info_data: SP_DEVINFO_DATA = zeroed();
            info_data.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(dev_info, index, &mut info_data).is_err() {
                break;
            }
            index += 1;

            let mut required = 0u32;
            if SetupDiGetDeviceInstanceIdW(
                dev_info,
                &info_data,
                Some(&mut buf),
                Some(&mut required),
            )
            .is_err()
            {
                continue;
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let id = OsString::from_wide(&buf[..len])
                .to_string_lossy()
                .to_ascii_uppercase();

            if id.starts_with("USB\\VID_37D7&PID_2401\\") && !id.contains("&MI_") {
                inv.vader_count += 1;
            } else if id.contains("VID_4C4A&PID_2342") {
                inv.br23_present = true;
            } else if id.contains("VID_057E&PID_2009") {
                inv.switch_present = true;
            } else if id.contains("VID_0483&PID_5720") {
                inv.mh_dfu_present = true;
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }
    inv
}

#[cfg(not(windows))]
pub fn discover_f5_usb_devices() -> UsbInventory {
    UsbInventory::default()
}
