use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivationMode {
    Hold,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivationInput {
    Lt,
    Rt,
    Lb,
    Rb,
    L3,
    R3,
    M1,
    M2,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RawSampleFormat {
    U8,
    I8,
    U16Le,
    I16Le,
    U16Be,
    I16Be,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidCalibration {
    pub calibrated: bool,
    pub device_path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub report_id: u8,
    pub byte_offset: usize,
    pub format: RawSampleFormat,
    pub center_raw: i32,
    pub up_raw: i32,
    /// If true, pushing stick UP produces a smaller raw number than center (standard HID Y-axis).
    /// We normalize so rawStickY is +32767 when pushed UP and -32768 when pushed DOWN (XInput convention).
    pub invert_raw_sign: bool,
}

impl Default for HidCalibration {
    fn default() -> Self {
        Self {
            calibrated: false,
            device_path: String::new(),
            vendor_id: 0,
            product_id: 0,
            usage_page: 0,
            usage: 0,
            report_id: 0,
            byte_offset: 0,
            format: RawSampleFormat::I16Le,
            center_raw: 0,
            up_raw: 32767,
            invert_raw_sign: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub enabled: bool,
    pub activation_mode: ActivationMode,
    pub activation_input: ActivationInput,
    pub trigger_threshold: u8,
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub auto_hidhide: bool,
    #[serde(default, alias = "gyro_flick_boost")]
    pub mouse_like_gyro: bool,
    #[serde(default)]
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub service_disabled: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    pub space_station_path: String,
    pub calibration: HidCalibration,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            activation_mode: ActivationMode::Hold,
            activation_input: ActivationInput::Lt,
            trigger_threshold: 30,
            start_with_windows: false,
            start_minimized: false,
            auto_hidhide: true,
            mouse_like_gyro: false,
            minimize_to_tray: false,
            service_disabled: false,
            onboarding_completed: false,
            space_station_path: String::new(),
            calibration: HidCalibration::default(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(pd) = std::env::var_os("ProgramData").map(PathBuf::from) {
        let dir = pd.join("GyroFlip");
        if dir.exists() || fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("GyroFlip")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(bytes) = fs::read(&path) {
        if let Ok(cfg) = serde_json::from_slice::<AppConfig>(&bytes) {
            return cfg;
        }
    }
    let default_cfg = AppConfig::default();
    let _ = save_config(&default_cfg);
    default_cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(config_path(), json).map_err(|e| format!("Failed to write config: {e}"))?;
    Ok(())
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "GyroFlip";

pub fn set_start_with_windows(enable: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    // Clean up any legacy HKCU Run value
    unsafe {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value_name = to_wide_null(RUN_VALUE);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE | KEY_READ,
            &mut hkey,
        )
        .is_ok()
        {
            let _ = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }

    if enable {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
        let tr = format!("\"{}\" --minimized", exe.display());
        let out = std::process::Command::new("schtasks.exe")
            .args([
                "/Create",
                "/TN",
                "GyroFlip",
                "/TR",
                &tr,
                "/SC",
                "ONLOGON",
                "/RL",
                "HIGHEST",
                "/F",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("schtasks failed: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Failed to create autostart task: {err}"));
        }
    } else {
        let _ = std::process::Command::new("schtasks.exe")
            .args(["/Delete", "/TN", "GyroFlip", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    Ok(())
}

pub fn is_start_with_windows_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("schtasks.exe")
        .args(["/Query", "/TN", "GyroFlip"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
