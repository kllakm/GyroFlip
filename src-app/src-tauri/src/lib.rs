pub mod app_update;
pub mod firmware_check;
pub mod firmware_kit;
pub mod host_engine;

use app_update::AppUpdateDto;

use firmware_check::FirmwareCheckDto;
use firmware_kit::{FirmwareProgressDto, FirmwareWizardStatusDto};
use host_engine::{
    apply_stick_host_markers, ActiveHostProfile, HostEngine, HostMappingStore, ProfileHostMappings,
};
use openstation_core::backup::{DeviceBackup, ProfileFile, ProfileLibraryBundle, ProfileSnapshot};
use openstation_core::device::VaderDevice;
use openstation_core::factory::FactoryData;
use openstation_core::input::InputState;
use openstation_core::keys::ControllerKey;
use openstation_core::lght_v2::LghtV2Config;
use openstation_core::lighting::{
    FlowDirection, LedColor, LightingConfig, LightingEffect, LightingSpeed,
};
use openstation_core::macros::{Macro, MacroStore};
use openstation_core::profile::{
    ButtonAction, ButtonBinding, GripVibration, GyroSettings, GyroTarget, MappingProfile, Side,
    StickSettings, SwitchFaceButtons, TriggerTravel, TriggerVibration,
};
use openstation_core::status::{
    DataReportStatus, DeviceCapabilities, DeviceFeature, DeviceInfo, HardwareStatus,
    ProfileVersions, TriggerHapticModes,
};
use openstation_core::transport::ConnectionKind;
use openstation_core::xmul::XmulDocument;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static SINGLE_INSTANCE_MUTEX: AtomicIsize = AtomicIsize::new(0);

/// Acquires the single-instance mutex; returns `false` if another instance is already running.
pub fn init_single_instance() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    let name: Vec<u16> = "Local\\OpenStationSingleInstanceMutex\0"
        .encode_utf16()
        .collect();
    unsafe {
        let Ok(handle) = CreateMutexW(None, false, PCWSTR(name.as_ptr())) else {
            return true;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            let title: Vec<u16> = "OpenStation\0".encode_utf16().collect();
            if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                if !hwnd.0.is_null() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            return false;
        }
        SINGLE_INSTANCE_MUTEX.store(handle.0 as isize, Ordering::SeqCst);
    }
    true
}

/// Releases the single-instance mutex so an elevated relaunch can take ownership cleanly.
pub fn release_single_instance() {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    let raw = SINGLE_INSTANCE_MUTEX.swap(0, Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = CloseHandle(HANDLE(raw as *mut std::ffi::c_void));
        }
    }
}
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

// ---------- DTOs ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightingDto {
    pub valid: bool,
    pub effect: LightingEffect,
    pub brightness: u8,
    #[serde(rename = "speedLevel")]
    pub speed_level: usize,
    pub direction: FlowDirection,
    pub colors: Vec<String>,
    #[serde(rename = "gripSync")]
    pub grip_sync: bool,
    #[serde(rename = "ledCount")]
    pub led_count: usize,
    #[serde(rename = "previewFrames")]
    pub preview_frames: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDto {
    pub index: usize,
    pub name: String,
    pub layout: String,
    #[serde(rename = "layoutSupported")]
    pub layout_supported: bool,
    #[serde(rename = "dataVersion")]
    pub data_version: u16,
    #[serde(rename = "isFactoryDefault")]
    pub is_factory_default: bool,
    pub bindings: BTreeMap<ControllerKey, ButtonBinding>,
    #[serde(default, rename = "shiftLayers")]
    pub shift_layers: Vec<BTreeMap<ControllerKey, ButtonBinding>>,
    #[serde(rename = "leftStick")]
    pub left_stick: StickSettings,
    #[serde(rename = "rightStick")]
    pub right_stick: StickSettings,
    #[serde(rename = "leftTrigger")]
    pub left_trigger: TriggerTravel,
    #[serde(rename = "rightTrigger")]
    pub right_trigger: TriggerTravel,
    pub gyro: GyroSettings,
    #[serde(rename = "gripVibration")]
    pub grip_vibration: GripVibration,
    #[serde(rename = "triggerVibration")]
    pub trigger_vibration: TriggerVibration,
    pub lighting: LightingDto,
    pub macros: Vec<Macro>,
    #[serde(rename = "hostMappings")]
    pub host_mappings: ProfileHostMappings,
    #[serde(rename = "customFirmwareActive")]
    pub custom_firmware_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStateDto {
    pub connected: bool,
    #[serde(rename = "connectionKind")]
    pub connection_kind: Option<String>,
    pub info: Option<DeviceInfo>,
    pub uid: Option<String>,
    pub nickname: Option<String>,
    pub hardware: Option<HardwareStatus>,
    #[serde(rename = "dataReport")]
    pub data_report: Option<DataReportStatus>,
    #[serde(rename = "triggerHaptics")]
    pub trigger_haptics: Option<TriggerHapticModes>,
    #[serde(rename = "activeProfile")]
    pub active_profile: usize,
    #[serde(rename = "switchModeActive")]
    pub switch_mode_active: bool,
    pub profiles: Vec<ProfileDto>,
    #[serde(rename = "hostEngineActive")]
    pub host_engine_active: bool,
    #[serde(rename = "customFirmwareDetected")]
    pub custom_firmware_detected: bool,
    pub capabilities: DeviceCapabilities,
    #[serde(rename = "lastAutoBackup")]
    pub last_auto_backup: Option<String>,
    #[serde(rename = "error")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XInputStateDto {
    pub slot: u8,
    pub buttons: Vec<ControllerKey>,
    pub left_stick: [f64; 2],
    pub right_stick: [f64; 2],
    pub left_trigger: f64,
    pub right_trigger: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveInputDto {
    pub active: bool,
    pub hz: u32,
    #[serde(rename = "xinputHz")]
    pub xinput_hz: u32,
    pub state: InputState,
    #[serde(rename = "mappedOutput")]
    pub mapped_output: Option<XInputStateDto>,
}

#[cfg(windows)]
fn read_xinput_raw() -> Option<(u8, u32, XInputStateDto)> {
    use std::sync::OnceLock;
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputGamepad {
        w_buttons: u16,
        b_left_trigger: u8,
        b_right_trigger: u8,
        s_thumb_lx: i16,
        s_thumb_ly: i16,
        s_thumb_rx: i16,
        s_thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct XInputStateRaw {
        dw_packet_number: u32,
        gamepad: XInputGamepad,
    }

    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputStateRaw) -> u32;

    static XINPUT_GET_STATE: OnceLock<Option<XInputGetStateFn>> = OnceLock::new();
    let get_state = (*XINPUT_GET_STATE.get_or_init(|| unsafe {
        let dll14: Vec<u16> = "xinput1_4.dll\0".encode_utf16().collect();
        let dll910: Vec<u16> = "xinput9_1_0.dll\0".encode_utf16().collect();
        let hmod = LoadLibraryW(PCWSTR(dll14.as_ptr()))
            .or_else(|_| LoadLibraryW(PCWSTR(dll910.as_ptr())))
            .ok()?;
        let proc = GetProcAddress(hmod, PCSTR(100usize as *const u8))
            .or_else(|| GetProcAddress(hmod, PCSTR(b"XInputGetState\0".as_ptr())))?;
        Some(std::mem::transmute::<_, XInputGetStateFn>(proc))
    }))?;

    let norm_axis = |v: i16| -> f64 { (v as f64 / 32767.0).clamp(-1.0, 1.0) };

    for slot in 0..4u32 {
        let mut raw = XInputStateRaw::default();
        let rc = unsafe { get_state(slot, &mut raw) };
        if rc == 0 {
            let bits = raw.gamepad.w_buttons;
            let mut buttons = Vec::new();
            for (mask, key) in [
                (0x0001u16, ControllerKey::Up),
                (0x0002, ControllerKey::Down),
                (0x0004, ControllerKey::Left),
                (0x0008, ControllerKey::Right),
                (0x0010, ControllerKey::Start),
                (0x0020, ControllerKey::Select),
                (0x0040, ControllerKey::L3),
                (0x0080, ControllerKey::R3),
                (0x0100, ControllerKey::Lb),
                (0x0200, ControllerKey::Rb),
                (0x0400, ControllerKey::Home),
                (0x1000, ControllerKey::A),
                (0x2000, ControllerKey::B),
                (0x4000, ControllerKey::X),
                (0x8000, ControllerKey::Y),
            ] {
                if (bits & mask) != 0 {
                    buttons.push(key);
                }
            }
            return Some((
                slot as u8,
                raw.dw_packet_number,
                XInputStateDto {
                    slot: slot as u8,
                    buttons,
                    left_stick: [
                        norm_axis(raw.gamepad.s_thumb_lx),
                        norm_axis(raw.gamepad.s_thumb_ly),
                    ],
                    right_stick: [
                        norm_axis(raw.gamepad.s_thumb_rx),
                        norm_axis(raw.gamepad.s_thumb_ry),
                    ],
                    left_trigger: raw.gamepad.b_left_trigger as f64 / 255.0,
                    right_trigger: raw.gamepad.b_right_trigger as f64 / 255.0,
                },
            ));
        }
    }
    None
}

#[cfg(not(windows))]
fn read_xinput_raw() -> Option<(u8, u32, XInputStateDto)> {
    None
}

fn read_xinput_state() -> Option<XInputStateDto> {
    read_xinput_raw().map(|(_, _, dto)| dto)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfoDto {
    pub filename: String,
    pub created: String,
    pub model: String,
    pub firmware: Option<String>,
    #[serde(rename = "profileNames")]
    pub profile_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryEntryDto {
    pub id: String,
    pub name: String,
    pub saved: String,
    #[serde(rename = "deviceType")]
    pub device_type: u8,
    #[serde(rename = "isXmul")]
    pub is_xmul: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapLibraryResultDto {
    pub device: DeviceStateDto,
    pub library: Vec<LibraryEntryDto>,
    #[serde(rename = "archivedDisplaced")]
    pub archived_displaced: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportBundleResultDto {
    pub imported: usize,
    pub skipped: usize,
    pub library: Vec<LibraryEntryDto>,
}

// ---------- Telemetry & Session ----------

struct LiveTelemetry {
    last_state: InputState,
    window_start: Instant,
    window_count: u32,
    hz: u32,
    last_packet: Option<Instant>,
}

impl Default for LiveTelemetry {
    fn default() -> Self {
        Self {
            last_state: InputState::default(),
            window_start: Instant::now(),
            window_count: 0,
            hz: 0,
            last_packet: None,
        }
    }
}

impl LiveTelemetry {
    fn record(&mut self, state: InputState) {
        let now = Instant::now();
        self.last_state = state;
        self.last_packet = Some(now);
        self.window_count += 1;
        let elapsed = now.duration_since(self.window_start).as_secs_f64();
        if elapsed >= 0.5 {
            self.hz = ((self.window_count as f64) / elapsed).round() as u32;
            self.window_count = 0;
            self.window_start = now;
        }
    }
}

struct TrayMenuRefs {
    profile_items: [CheckMenuItem<tauri::Wry>; 4],
}

struct ControllerSession {
    device: Option<VaderDevice>,
    connection_kind: Option<ConnectionKind>,
    info: Option<DeviceInfo>,
    uid: Option<String>,
    nickname: Option<String>,
    hardware: Option<HardwareStatus>,
    data_report: Option<DataReportStatus>,
    trigger_haptics: Option<TriggerHapticModes>,
    versions: Option<ProfileVersions>,
    snapshots: Vec<ProfileSnapshot>,
    auto_backup_done: bool,
    last_auto_backup: Option<String>,
    host_store: HostMappingStore,
    ui_stream_requested: bool,
    gpa6_raw_opt_in: bool,
    streaming_enabled: bool,
}

impl ControllerSession {
    fn new() -> Self {
        Self {
            device: None,
            connection_kind: None,
            info: None,
            uid: None,
            nickname: None,
            hardware: None,
            data_report: None,
            trigger_haptics: None,
            versions: None,
            snapshots: Vec::new(),
            auto_backup_done: false,
            last_auto_backup: None,
            host_store: HostMappingStore::load(),
            ui_stream_requested: false,
            gpa6_raw_opt_in: false,
            streaming_enabled: false,
        }
    }

    fn clear_device(&mut self) {
        if let Some(ref dev) = self.device {
            if self.streaming_enabled {
                let _ = dev.set_input_stream(false);
            }
            dev.set_input_handler(None);
            dev.close();
        }
        self.device = None;
        self.connection_kind = None;
        self.info = None;
        self.trigger_haptics = None;
        self.streaming_enabled = false;
    }

    fn uid_key(&self) -> String {
        self.uid.clone().unwrap_or_else(|| "default".to_string())
    }

    fn active_index(&self) -> usize {
        self.versions.as_ref().map(|v| v.active).unwrap_or(0)
    }

    fn sync_host_and_stream(&mut self, host_engine: &Arc<Mutex<HostEngine>>) {
        let active = self.active_index();
        let uid = self.uid_key();
        let caps = self
            .device
            .as_ref()
            .map(|d| d.capabilities())
            .unwrap_or_else(DeviceCapabilities::legacy);
        let active_host = if let Some(snap) = self.snapshots.get(active) {
            let mut mappings = self.host_store.get(&uid, active);
            let gyro_settings = snap
                .xmul
                .as_ref()
                .map(|d| d.gyro())
                .unwrap_or_else(|| snap.mapping.gyro());
            // Native hardware gyro-to-mouse sends USB HID mouse reports directly.
            if caps.supports_hw_gyro_mouse && gyro_settings.target == GyroTarget::Mouse {
                mappings.gyro_mouse.enabled = false;
            }
            Some(ActiveHostProfile {
                mappings,
                gyro_settings,
                hw_gyro_mouse: caps.supports_hw_gyro_mouse,
            })
        } else {
            None
        };
        let needs_host = active_host.as_ref().is_some_and(|h| h.needs_stream());
        host_engine.lock().set_active(active_host);

        let should_stream = if self
            .device
            .as_ref()
            .is_some_and(|d| d.dialect == openstation_core::protocol::ProtocolDialect::Gpa6)
        {
            // Never auto-enable 0x11 (dinput=1) on GPA6 7.2.2.8: interleaving 0xEF with 0xEE 10
            // over 2.4 GHz radio triggers phantom Guide / right-click events on stock RF 1.0.4.8.
            self.gpa6_raw_opt_in || needs_host
        } else {
            self.device.is_some() && (self.ui_stream_requested || needs_host)
        };
        if should_stream != self.streaming_enabled {
            if let Some(ref dev) = self.device {
                let _ = dev.set_input_stream(should_stream);
            }
            self.streaming_enabled = should_stream;
        }
    }

    fn to_dto(&self, host_engine: &Arc<Mutex<HostEngine>>, error: Option<String>) -> DeviceStateDto {
        let uid = self.uid_key();
        let versions = self.versions.as_ref();
        let capabilities = self
            .device
            .as_ref()
            .map(|d| d.capabilities())
            .unwrap_or_else(DeviceCapabilities::legacy);
        let profiles: Vec<ProfileDto> = self
            .snapshots
            .iter()
            .map(|snap| {
                let is_default = versions
                    .map(|v| v.is_factory_default(snap.index))
                    .unwrap_or(false);
                let host = self.host_store.get(&uid, snap.index);
                snapshot_to_dto(snap, is_default, host, capabilities.supports_hw_gyro_invert)
            })
            .collect();

        DeviceStateDto {
            connected: self.device.is_some(),
            connection_kind: self.connection_kind.map(|k| k.as_str().to_string()),
            info: self.info.clone(),
            uid: self.uid.clone(),
            nickname: self.nickname.clone(),
            hardware: self.hardware.clone(),
            data_report: self.data_report.clone(),
            trigger_haptics: self.trigger_haptics,
            active_profile: self.active_index(),
            switch_mode_active: versions.map(|v| v.switch_mode_active).unwrap_or(false),
            profiles,
            host_engine_active: host_engine.lock().is_active(),
            custom_firmware_detected: capabilities.supports_hw_gyro_invert,
            capabilities,
            last_auto_backup: self.last_auto_backup.clone(),
            error,
        }
    }
}

pub struct AppState {
    session: Arc<Mutex<ControllerSession>>,
    telemetry: Arc<Mutex<LiveTelemetry>>,
    host_engine: Arc<Mutex<HostEngine>>,
    tray_refs: Arc<Mutex<Option<TrayMenuRefs>>>,
    fw_progress: Arc<Mutex<FirmwareProgressDto>>,
    xinput_polling: Arc<std::sync::atomic::AtomicBool>,
    xinput_hz: Arc<std::sync::atomic::AtomicU32>,
    motor_test_busy: Arc<std::sync::atomic::AtomicBool>,
}

impl AppState {
    fn new() -> Self {
        let xinput_polling = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let xinput_hz = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let poll_flag = xinput_polling.clone();
        let hz_out = xinput_hz.clone();
        std::thread::spawn(move || {
            let mut last_pkt: Option<(u8, u32)> = None;
            let mut timestamps = std::collections::VecDeque::<Instant>::new();
            loop {
                if !poll_flag.load(Ordering::Relaxed) {
                    last_pkt = None;
                    timestamps.clear();
                    hz_out.store(0, Ordering::Relaxed);
                    std::thread::sleep(std::time::Duration::from_millis(60));
                    continue;
                }
                let now = Instant::now();
                if let Some((slot, pkt, _)) = read_xinput_raw() {
                    if last_pkt.is_some_and(|(ls, lp)| ls == slot && lp != pkt) {
                        timestamps.push_back(now);
                    }
                    last_pkt = Some((slot, pkt));
                } else {
                    last_pkt = None;
                }
                while timestamps
                    .front()
                    .is_some_and(|t| now.duration_since(*t) > std::time::Duration::from_secs(1))
                {
                    timestamps.pop_front();
                }
                hz_out.store(timestamps.len() as u32, Ordering::Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        });
        Self {
            session: Arc::new(Mutex::new(ControllerSession::new())),
            telemetry: Arc::new(Mutex::new(LiveTelemetry::default())),
            host_engine: Arc::new(Mutex::new(HostEngine::new())),
            tray_refs: Arc::new(Mutex::new(None)),
            fw_progress: Arc::new(Mutex::new(FirmwareProgressDto::default())),
            xinput_polling,
            xinput_hz,
            motor_test_busy: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    fn update_tray(&self) {
        let (names, active) = {
            let s = self.session.lock();
            let mut names = [
                "Profile 1".to_string(),
                "Profile 2".to_string(),
                "Profile 3".to_string(),
                "Profile 4".to_string(),
            ];
            for snap in &s.snapshots {
                if snap.index < 4 {
                    let n = if let Some(ref xmul) = snap.xmul {
                        xmul.profile_name()
                            .or_else(|| {
                                let uid = s.uid_key();
                                s.host_store.get(&uid, snap.index).profile_name
                            })
                            .unwrap_or_default()
                    } else {
                        snap.mapping.name()
                    };
                    if !n.is_empty() {
                        names[snap.index] = format!("Profile {}: {n}", snap.index + 1);
                    }
                }
            }
            (names, s.active_index())
        };
        if let Some(ref refs) = *self.tray_refs.lock() {
            for (i, item) in refs.profile_items.iter().enumerate() {
                let _ = item.set_text(&names[i]);
                let _ = item.set_checked(i == active);
            }
        }
    }
}

// ---------- Lighting & Profile Conversion Helpers ----------

fn lighting_preview_frames(cfg: &LightingConfig) -> Vec<Vec<String>> {
    let frames = cfg.frame_count();
    let leds = cfg.led_count();
    if frames == 0 || leds == 0 {
        return Vec::new();
    }
    let start = cfg.loop_start().min(frames - 1);
    let end = cfg.loop_end().min(frames - 1).max(start);
    let mut out = Vec::with_capacity(end - start + 1);
    for f in start..=end {
        let mut row = Vec::with_capacity(leds);
        for l in 0..leds {
            row.push(cfg.color(f, l).hex());
        }
        out.push(row);
    }
    out
}

fn lighting_to_dto(cfg: &LightingConfig) -> LightingDto {
    let effect = cfg.effect().unwrap_or(LightingEffect::Steady);
    let palette: Vec<String> = {
        let p = cfg.palette_guess();
        if p.is_empty() {
            vec!["#1E90FF".to_string(), "#FF5A00".to_string()]
        } else {
            p.into_iter().take(4).map(|c| c.hex()).collect()
        }
    };
    let speed_level = LightingSpeed::level(cfg.cycle_time(), 1);
    LightingDto {
        valid: cfg.is_valid(),
        effect,
        brightness: cfg.brightness(),
        speed_level,
        direction: FlowDirection::Left,
        colors: palette,
        grip_sync: cfg.grip_sync(),
        led_count: cfg.led_count(),
        preview_frames: lighting_preview_frames(cfg),
    }
}

fn apply_lighting_dto(base: &LightingConfig, dto: &LightingDto) -> LightingConfig {
    let mut cfg = if base.is_valid() {
        base.clone()
    } else {
        FactoryData::lighting()
    };
    let colors: Vec<LedColor> = dto
        .colors
        .iter()
        .filter_map(|h| LedColor::from_hex(h))
        .collect();
    let (frame_time, stride) = LightingSpeed::setting(dto.speed_level.clamp(1, 12));
    if dto.effect != LightingEffect::Factory {
        cfg.apply(dto.effect, &colors, dto.direction, stride);
    }
    cfg.set_cycle_time(frame_time);
    cfg.set_brightness(dto.brightness.min(100));
    cfg.set_grip_sync(dto.grip_sync);
    cfg
}

fn lght_v2_to_dto(cfg: &LghtV2Config) -> LightingDto {
    let colors: Vec<String> = if cfg.colors.is_empty() {
        vec!["#1E90FF".to_string(), "#FF5A00".to_string()]
    } else {
        cfg.colors.iter().take(4).map(|c| c.hex()).collect()
    };
    LightingDto {
        valid: true,
        effect: cfg.to_effect(),
        brightness: cfg.brightness,
        speed_level: cfg.speed_level(),
        direction: FlowDirection::Left,
        colors,
        grip_sync: cfg.vibration,
        led_count: 10,
        preview_frames: cfg.preview_frames(),
    }
}

fn snapshot_to_dto(
    snap: &ProfileSnapshot,
    is_factory_default: bool,
    host_mappings: ProfileHostMappings,
    custom_firmware_active: bool,
) -> ProfileDto {
    if let Some(ref xmul) = snap.xmul {
        let mut bindings = BTreeMap::new();
        for &key in ControllerKey::REMAPPABLE {
            bindings.insert(key, xmul.binding(key));
        }
        let mut shift_layers = Vec::new();
        for layer_idx in 1..xmul.layers.len() {
            let mut lmap = BTreeMap::new();
            for &key in ControllerKey::REMAPPABLE {
                lmap.insert(key, xmul.binding_on_layer(layer_idx, key));
            }
            shift_layers.push(lmap);
        }
        let lighting = snap
            .lght_v2
            .as_ref()
            .map(lght_v2_to_dto)
            .unwrap_or_else(|| lght_v2_to_dto(&LghtV2Config::default()));
        let name = xmul
            .profile_name()
            .or_else(|| {
                host_mappings
                    .profile_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("Profile {}", snap.index + 1));
        return ProfileDto {
            index: snap.index,
            name,
            layout: format!("XMUL v{}", xmul.version),
            layout_supported: true,
            data_version: 0,
            is_factory_default,
            bindings,
            shift_layers,
            left_stick: xmul.stick(Side::Left),
            right_stick: xmul.stick(Side::Right),
            left_trigger: xmul.trigger(Side::Left),
            right_trigger: xmul.trigger(Side::Right),
            gyro: xmul.gyro(),
            grip_vibration: xmul.grip_vibration(),
            trigger_vibration: xmul.trigger_vibration(),
            lighting,
            macros: xmul.macros(),
            host_mappings,
            custom_firmware_active,
        };
    }
    let mut bindings = BTreeMap::new();
    for &key in ControllerKey::REMAPPABLE {
        bindings.insert(key, snap.mapping.binding(key));
    }
    ProfileDto {
        index: snap.index,
        name: snap.mapping.name(),
        layout: snap.mapping.layout_description(),
        layout_supported: snap.mapping.is_layout_supported(),
        data_version: snap.mapping.data_version(),
        is_factory_default,
        bindings,
        shift_layers: Vec::new(),
        left_stick: snap.mapping.stick(Side::Left),
        right_stick: snap.mapping.stick(Side::Right),
        left_trigger: snap.mapping.trigger(Side::Left),
        right_trigger: snap.mapping.trigger(Side::Right),
        gyro: snap.mapping.gyro(),
        grip_vibration: snap.mapping.grip_vibration(),
        trigger_vibration: snap.mapping.trigger_vibration(),
        lighting: lighting_to_dto(&snap.lighting),
        macros: snap.macros().macros,
        host_mappings,
        custom_firmware_active,
    }
}

fn apply_dto_to_xmul(base: &XmulDocument, dto: &ProfileDto) -> (XmulDocument, LghtV2Config) {
    let mut doc = base.clone();
    // Always write canonical XMUL v10 on 7.2.x so firmware never upgrades v8->v10 during read-back.
    doc.version = openstation_core::xmul::XMUL_LAST_VERSION;
    for (&key, binding) in &dto.bindings {
        doc.set_binding(key, binding);
    }
    let keep_shift = dto.shift_layers.len().min(openstation_core::xmul::XMUL_MAX_LAYERS - 1);
    for lidx in (keep_shift + 1)..doc.layers.len() {
        doc.clear_layer(lidx);
    }
    for (i, layer_map) in dto.shift_layers.iter().enumerate().take(3) {
        let layer_idx = i + 1;
        for (&key, binding) in layer_map {
            doc.set_binding_on_layer(layer_idx, key, binding);
        }
    }
    doc.trim_unused_layers();
    doc.set_stick(Side::Left, &dto.left_stick);
    doc.set_stick(Side::Right, &dto.right_stick);
    doc.set_trigger(Side::Left, dto.left_trigger);
    doc.set_trigger(Side::Right, dto.right_trigger);
    doc.set_gyro(&dto.gyro);
    doc.set_grip_vibration(dto.grip_vibration);
    doc.set_trigger_vibration(dto.trigger_vibration);
    let user_macros: Vec<Macro> = dto
        .macros
        .iter()
        .filter(|m| {
            dto.bindings
                .get(&m.trigger)
                .is_some_and(|b| b.action == ButtonAction::Macro)
        })
        .cloned()
        .collect();
    doc.set_macros(&user_macros);
    doc.set_profile_name(&dto.name);

    let colors: Vec<LedColor> = dto
        .lighting
        .colors
        .iter()
        .filter_map(|h| LedColor::from_hex(h))
        .collect();
    let lght = LghtV2Config::from_effect(
        dto.lighting.effect,
        dto.lighting.brightness,
        dto.lighting.speed_level,
        &colors,
        dto.lighting.grip_sync,
    );
    (doc, lght)
}

fn apply_dto_to_snapshot(
    base: &ProfileSnapshot,
    dto: &ProfileDto,
) -> (MappingProfile, LightingConfig, MacroStore) {
    let mut mapping = base.mapping.clone();
    mapping.set_name(&dto.name);
    for (&key, binding) in &dto.bindings {
        mapping.set_binding(key, binding);
    }
    mapping.set_stick(Side::Left, &dto.left_stick);
    mapping.set_stick(Side::Right, &dto.right_stick);
    apply_stick_host_markers(&mut mapping, &dto.host_mappings);
    mapping.set_trigger(Side::Left, dto.left_trigger);
    mapping.set_trigger(Side::Right, dto.right_trigger);
    mapping.set_gyro(&dto.gyro);
    mapping.set_grip_vibration(dto.grip_vibration);
    mapping.set_trigger_vibration(dto.trigger_vibration);

    let lighting = apply_lighting_dto(&base.lighting, &dto.lighting);

    let mut macros = MacroStore::from_bytes(base.macro_bytes.clone());
    macros.macros = dto.macros.clone();

    (mapping, lighting, macros)
}

fn attach_input_handler(
    dev: &VaderDevice,
    telemetry: Arc<Mutex<LiveTelemetry>>,
    host_engine: Arc<Mutex<HostEngine>>,
) {
    dev.set_input_handler(Some(Arc::new(move |raw| {
        if let Some(state) = InputState::from_report(&raw) {
            host_engine.lock().process(&state);
            telemetry.lock().record(state);
        }
    })));
}

fn safe_filename(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err("Invalid filename.".to_string());
    }
    Ok(trimmed.to_string())
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------- Tauri Commands ----------

#[tauri::command]
async fn connect_device(state: State<'_, AppState>) -> Result<DeviceStateDto, String> {
    // Release any stale device handle first so switching USB-C <-> dongle never collides.
    state.host_engine.lock().set_active(None);
    state.session.lock().clear_device();

    let dev = VaderDevice::open_first().map_err(|e| e.to_string())?;
    let kind = dev.connection_kind;
    let info = dev.info.clone();
    let uid = dev.read_uid().ok();
    let nickname = dev.read_nickname().ok().flatten();
    let hardware = dev.hardware_status().ok();
    let data_report = dev.data_report_status().ok();
    let trigger_haptics = dev.read_trigger_haptics().ok().filter(|h| h.available);
    let versions = dev.profile_versions().ok();
    let snapshots = match dev.read_all_snapshots() {
        Ok(snaps) => snaps,
        Err(e) => {
            dev.close();
            return Err(e.to_string());
        }
    };

    {
        let mut s = state.session.lock();
        if !s.auto_backup_done {
            if let Some(ref di) = info {
                let backup = DeviceBackup::from_snapshots(di, uid.clone(), &snapshots);
                let unchanged = DeviceBackup::latest_auto_backup()
                    .map(|(_, prev)| prev.profiles_equal(&backup))
                    .unwrap_or(false);
                if !unchanged {
                    if let Ok(path) = backup.save_default("auto") {
                        s.last_auto_backup = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned());
                    }
                } else {
                    s.last_auto_backup = None;
                }
                let _ = DeviceBackup::prune_auto_backups(5);
            }
            s.auto_backup_done = true;
        }
        attach_input_handler(&dev, state.telemetry.clone(), state.host_engine.clone());
        if dev.dialect == openstation_core::protocol::ProtocolDialect::Gpa6 {
            // Ensure any stale dinput=1 state from an earlier session is cleared immediately.
            let _ = dev.set_input_stream(false);
        }
        s.device = Some(dev);
        s.connection_kind = Some(kind);
        s.info = info;
        s.uid = uid;
        s.nickname = nickname;
        s.hardware = hardware;
        s.data_report = data_report;
        s.trigger_haptics = trigger_haptics;
        s.versions = versions;
        s.snapshots = snapshots;
        s.gpa6_raw_opt_in = false;
        s.streaming_enabled = false;
        s.sync_host_and_stream(&state.host_engine);
    }
    state.update_tray();
    Ok(state.session.lock().to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn disconnect_device(state: State<'_, AppState>) -> Result<DeviceStateDto, String> {
    state.host_engine.lock().set_active(None);
    let dto = {
        let mut s = state.session.lock();
        s.clear_device();
        s.to_dto(&state.host_engine, None)
    };
    Ok(dto)
}

#[tauri::command]
async fn get_device_state(state: State<'_, AppState>) -> Result<DeviceStateDto, String> {
    Ok(state.session.lock().to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn refresh_profiles(state: State<'_, AppState>) -> Result<DeviceStateDto, String> {
    let dto = {
        let mut s = state.session.lock();
        let dev = s.device.as_mut().ok_or("No controller connected.")?;
        let versions = dev.profile_versions().map_err(|e| e.to_string())?;
        let snapshots = dev.read_all_snapshots().map_err(|e| e.to_string())?;
        let hardware = dev.hardware_status().ok();
        let data_report = dev.data_report_status().ok();
        let trigger_haptics = dev.read_trigger_haptics().ok().filter(|h| h.available);
        let nickname = dev.read_nickname().ok().flatten();
        s.versions = Some(versions);
        s.snapshots = snapshots;
        if hardware.is_some() {
            s.hardware = hardware;
        }
        if data_report.is_some() {
            s.data_report = data_report;
        }
        if trigger_haptics.is_some() {
            s.trigger_haptics = trigger_haptics;
        }
        if nickname.is_some() {
            s.nickname = nickname;
        }
        s.sync_host_and_stream(&state.host_engine);
        s.to_dto(&state.host_engine, None)
    };
    state.update_tray();
    Ok(dto)
}

#[tauri::command]
async fn activate_profile(
    state: State<'_, AppState>,
    index: usize,
) -> Result<DeviceStateDto, String> {
    let dto = {
        let mut s = state.session.lock();
        let (versions, trigger_haptics) = {
            let dev = s.device.as_ref().ok_or("No controller connected.")?;
            dev.activate(index).map_err(|e| e.to_string())?;
            (
                dev.profile_versions().ok(),
                dev.read_trigger_haptics().ok().filter(|h| h.available),
            )
        };
        s.versions = versions;
        if trigger_haptics.is_some() {
            s.trigger_haptics = trigger_haptics;
        }
        s.sync_host_and_stream(&state.host_engine);
        s.to_dto(&state.host_engine, None)
    };
    state.update_tray();
    Ok(dto)
}

#[tauri::command]
async fn commit_profile(
    state: State<'_, AppState>,
    profile: ProfileDto,
) -> Result<DeviceStateDto, String> {
    let dto = {
        let mut s = state.session.lock();
        let idx = profile.index;
        let base = s
            .snapshots
            .get(idx)
            .cloned()
            .ok_or_else(|| format!("Profile {} is not loaded.", idx + 1))?;
        let after = if let Some(ref base_xmul) = base.xmul {
            let (doc, lght) = apply_dto_to_xmul(base_xmul, &profile);
            let dev = s.device.as_ref().ok_or("No controller connected.")?;
            dev.commit_gpa6(idx, Some(&doc), Some(&lght))
                .map_err(|e| e.to_string())?
        } else {
            let (mapping, lighting, macros) = apply_dto_to_snapshot(&base, &profile);
            let dev = s.device.as_ref().ok_or("No controller connected.")?;
            dev.commit(idx, Some(mapping), Some(&lighting), Some(&macros), None, None)
                .map_err(|e| e.to_string())?
        };
        let (versions, trigger_haptics) = {
            let dev = s.device.as_ref().ok_or("No controller connected.")?;
            (
                dev.profile_versions().ok(),
                dev.read_trigger_haptics().ok().filter(|h| h.available),
            )
        };
        s.versions = versions;
        if trigger_haptics.is_some() {
            s.trigger_haptics = trigger_haptics;
        }
        if let Some(slot) = s.snapshots.get_mut(idx) {
            *slot = after;
        }
        let uid = s.uid_key();
        let mut host_to_save = profile.host_mappings;
        host_to_save.profile_name = {
            let trimmed = profile.name.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };
        if profile.gyro.target == GyroTarget::Mouse {
            host_to_save.gyro_mouse.configured = true;
        }
        s.host_store.set(&uid, idx, host_to_save);
        let _ = s.host_store.save();
        s.sync_host_and_stream(&state.host_engine);
        s.to_dto(&state.host_engine, None)
    };
    state.update_tray();
    Ok(dto)
}

#[tauri::command]
async fn copy_profile_slot(
    state: State<'_, AppState>,
    from_index: usize,
    to_index: usize,
) -> Result<DeviceStateDto, String> {
    if from_index >= 4 || to_index >= 4 || from_index == to_index {
        return Err("Invalid source or destination profile slot.".to_string());
    }
    let dto = {
        let mut s = state.session.lock();
        let src = s
            .snapshots
            .get(from_index)
            .cloned()
            .ok_or("Source profile not loaded.")?;
        let dev = s.device.as_ref().ok_or("No controller connected.")?;
        let after = if let Some(ref xmul) = src.xmul {
            dev.commit_gpa6(to_index, Some(xmul), src.lght_v2.as_ref())
                .map_err(|e| e.to_string())?
        } else {
            dev.commit(
                to_index,
                Some(src.mapping.clone()),
                Some(&src.lighting),
                None,
                Some(&src.macro_bytes),
                None,
            )
            .map_err(|e| e.to_string())?
        };
        s.versions = dev.profile_versions().ok();
        if let Some(slot) = s.snapshots.get_mut(to_index) {
            *slot = after;
        }
        let uid = s.uid_key();
        let src_host = s.host_store.get(&uid, from_index);
        s.host_store.set(&uid, to_index, src_host);
        let _ = s.host_store.save();
        s.sync_host_and_stream(&state.host_engine);
        s.to_dto(&state.host_engine, None)
    };
    state.update_tray();
    Ok(dto)
}

#[tauri::command]
async fn reset_profile(
    state: State<'_, AppState>,
    index: usize,
) -> Result<DeviceStateDto, String> {
    let dto = {
        let mut s = state.session.lock();
        let dev = s.device.as_ref().ok_or("No controller connected.")?;
        let after = dev.reset_to_factory(index).map_err(|e| e.to_string())?;
        s.versions = dev.profile_versions().ok();
        if let Some(slot) = s.snapshots.get_mut(index) {
            *slot = after;
        }
        let uid = s.uid_key();
        s.host_store.clear_slot(&uid, index);
        let _ = s.host_store.save();
        s.sync_host_and_stream(&state.host_engine);
        s.to_dto(&state.host_engine, None)
    };
    state.update_tray();
    Ok(dto)
}

#[tauri::command]
async fn copy_to_switch_mode(
    state: State<'_, AppState>,
    index: usize,
    face_buttons: SwitchFaceButtons,
) -> Result<(), String> {
    let s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    dev.save_to_switch_mode(index, face_buttons)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_nickname(
    state: State<'_, AppState>,
    name: String,
) -> Result<DeviceStateDto, String> {
    let mut s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    dev.write_nickname(&name).map_err(|e| e.to_string())?;
    s.nickname = dev.read_nickname().ok().flatten();
    Ok(s.to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn set_sleep_time(
    state: State<'_, AppState>,
    minutes: u8,
) -> Result<DeviceStateDto, String> {
    let mut s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    dev.set_sleep_time(minutes).map_err(|e| e.to_string())?;
    s.hardware = dev.hardware_status().ok();
    Ok(s.to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn set_stick_precision(
    state: State<'_, AppState>,
    code: u8,
) -> Result<DeviceStateDto, String> {
    let mut s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    dev.set_joystick_precision(code).map_err(|e| e.to_string())?;
    s.hardware = dev.hardware_status().ok();
    Ok(s.to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn set_stick_sensitivity(
    state: State<'_, AppState>,
    value: u8,
) -> Result<DeviceStateDto, String> {
    let mut s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    dev.set_joystick_sensitivity(value).map_err(|e| e.to_string())?;
    s.hardware = dev.hardware_status().ok();
    Ok(s.to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn set_feature(
    state: State<'_, AppState>,
    feature: DeviceFeature,
    enabled: bool,
) -> Result<DeviceStateDto, String> {
    let mut s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    dev.set_feature(feature, enabled).map_err(|e| e.to_string())?;
    s.hardware = dev.hardware_status().ok();
    Ok(s.to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn set_third_party(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<DeviceStateDto, String> {
    let mut s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    dev.set_data_report(None, None, None, None, Some(enabled))
        .map_err(|e| e.to_string())?;
    s.data_report = dev.data_report_status().ok();
    Ok(s.to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn set_trigger_haptic_mode(
    state: State<'_, AppState>,
    side: Side,
    enabled: bool,
) -> Result<DeviceStateDto, String> {
    let mut s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    let modes = dev
        .set_trigger_haptic_mode(side, enabled)
        .map_err(|e| e.to_string())?;
    s.trigger_haptics = Some(modes);
    Ok(s.to_dto(&state.host_engine, None))
}

#[tauri::command]
async fn rumble_test(
    state: State<'_, AppState>,
    grip_left: u8,
    grip_right: u8,
    trigger_left: u8,
    trigger_right: u8,
) -> Result<(), String> {
    let s = state.session.lock();
    let dev = s.device.as_ref().ok_or("No controller connected.")?;
    dev.rumble(grip_left, grip_right, trigger_left, trigger_right)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn test_motors(
    state: State<'_, AppState>,
    grip_left: u8,
    grip_right: u8,
    trigger_left: u8,
    trigger_right: u8,
    duration_ms: Option<u32>,
) -> Result<(), String> {
    if state
        .motor_test_busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Ok(());
    }
    let session = state.session.clone();
    let busy_flag = state.motor_test_busy.clone();
    let dur = duration_ms.unwrap_or(350);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let s = session.lock();
        let dev = s.device.as_ref().ok_or("No controller connected.")?;
        dev.test_motors(grip_left, grip_right, trigger_left, trigger_right, dur)
            .map_err(|e| e.to_string())
    })
    .await;
    busy_flag.store(false, Ordering::Release);
    result.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_ui_stream(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    state.xinput_polling.store(enabled, Ordering::Relaxed);
    let mut s = state.session.lock();
    s.ui_stream_requested = enabled;
    s.sync_host_and_stream(&state.host_engine);
    Ok(())
}

#[tauri::command]
async fn set_gpa6_raw_stream(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    let mut s = state.session.lock();
    s.gpa6_raw_opt_in = enabled;
    s.sync_host_and_stream(&state.host_engine);
    Ok(())
}

#[tauri::command]
async fn check_app_update() -> Result<AppUpdateDto, String> {
    tauri::async_runtime::spawn_blocking(app_update::check_latest_release)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    app_update::open_external_url(&url)
}

#[tauri::command]
async fn get_live_input(state: State<'_, AppState>) -> Result<LiveInputDto, String> {
    let t = state.telemetry.lock();
    let active = t
        .last_packet
        .is_some_and(|lp| lp.elapsed().as_millis() < 1200);
    Ok(LiveInputDto {
        active,
        hz: if active { t.hz } else { 0 },
        xinput_hz: state.xinput_hz.load(Ordering::Relaxed),
        state: t.last_state.clone(),
        mapped_output: read_xinput_state(),
    })
}

#[tauri::command]
async fn poll_active_profile(state: State<'_, AppState>) -> Result<Option<usize>, String> {
    if state.fw_progress.lock().busy {
        return Ok(None);
    }
    let switched = {
        let Some(mut s) = state.session.try_lock() else {
            return Ok(None);
        };
        let current = s.active_index();
        let polled = {
            let Some(dev) = s.device.as_ref() else {
                return Ok(None);
            };
            if dev.dialect == openstation_core::protocol::ProtocolDialect::Gpa6 {
                // Zero-traffic passive detection: watch unsolicited 0xA1 notices only.
                match dev.transport.take_unsolicited_slot() {
                    Some(new_idx) if new_idx != current => {
                        let mut v = s.versions.clone().unwrap_or(ProfileVersions {
                            active: new_idx,
                            switch_mode_active: false,
                            data_versions: [0; 4],
                            gpa6: true,
                        });
                        v.active = new_idx;
                        let th = dev.read_trigger_haptics().ok().filter(|h| h.available);
                        Some((v, th))
                    }
                    _ => None,
                }
            } else {
                match dev.profile_versions() {
                    Ok(v) if v.active != current => {
                        let th = dev.read_trigger_haptics().ok().filter(|h| h.available);
                        Some((v, th))
                    }
                    _ => None,
                }
            }
        };
        if let Some((v, th)) = polled {
            let idx = v.active;
            s.versions = Some(v);
            if th.is_some() {
                s.trigger_haptics = th;
            }
            s.sync_host_and_stream(&state.host_engine);
            Some(idx)
        } else {
            None
        }
    };
    if switched.is_some() {
        state.update_tray();
    }
    Ok(switched)
}

#[tauri::command]
async fn preview_lighting(
    effect: LightingEffect,
    colors: Vec<String>,
    direction: FlowDirection,
    speed_level: usize,
    brightness: u8,
) -> Result<Vec<Vec<String>>, String> {
    let mut cfg = FactoryData::lighting();
    let parsed: Vec<LedColor> = colors.iter().filter_map(|h| LedColor::from_hex(h)).collect();
    let (frame_time, stride) = LightingSpeed::setting(speed_level.clamp(1, 12));
    if effect != LightingEffect::Factory {
        cfg.apply(effect, &parsed, direction, stride);
    }
    cfg.set_cycle_time(frame_time);
    cfg.set_brightness(brightness.min(100));
    Ok(lighting_preview_frames(&cfg))
}

#[tauri::command]
async fn create_backup(
    state: State<'_, AppState>,
    label: Option<String>,
) -> Result<BackupInfoDto, String> {
    let mut s = state.session.lock();
    let dev = s.device.as_mut().ok_or("No controller connected.")?;
    let backup = dev.backup().map_err(|e| e.to_string())?;
    let safe_label = label
        .unwrap_or_else(|| "manual".to_string())
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>();
    let prefix = if safe_label.is_empty() {
        "manual"
    } else {
        &safe_label
    };
    let path = backup.save_default(prefix).map_err(|e| e.to_string())?;
    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(BackupInfoDto {
        filename,
        created: backup.created,
        model: backup.model,
        firmware: backup.firmware,
        profile_names: backup.profiles.into_iter().map(|p| p.name).collect(),
    })
}

#[tauri::command]
async fn list_backups() -> Result<Vec<BackupInfoDto>, String> {
    let dir = DeviceBackup::default_directory();
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(b) = DeviceBackup::load_from(&path) {
            let filename = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push(BackupInfoDto {
                filename,
                created: b.created,
                model: b.model,
                firmware: b.firmware,
                profile_names: b.profiles.into_iter().map(|p| p.name).collect(),
            });
        }
    }
    out.sort_by(|a, b| b.created.cmp(&a.created));
    Ok(out)
}

#[tauri::command]
async fn delete_backup(filename: String) -> Result<(), String> {
    let safe = safe_filename(&filename)?;
    let path = DeviceBackup::default_directory().join(safe);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn cleanup_auto_backups() -> Result<usize, String> {
    Ok(DeviceBackup::cleanup_duplicate_auto_backups(5))
}

#[tauri::command]
async fn restore_backup(
    state: State<'_, AppState>,
    filename: String,
    slots: Option<Vec<usize>>,
) -> Result<DeviceStateDto, String> {
    let safe = safe_filename(&filename)?;
    let path = DeviceBackup::default_directory().join(safe);
    let backup = DeviceBackup::load_from(&path).map_err(|e| e.to_string())?;
    let only_set: Option<BTreeSet<usize>> = slots.map(|v| v.into_iter().collect());

    let dto = {
        let mut s = state.session.lock();
        let (versions, snapshots) = {
            let dev = s.device.as_ref().ok_or("No controller connected.")?;
            dev.restore(&backup, only_set.as_ref())
                .map_err(|e| e.to_string())?;
            (
                dev.profile_versions().ok(),
                dev.read_all_snapshots().map_err(|e| e.to_string())?,
            )
        };
        s.versions = versions;
        s.snapshots = snapshots;
        s.sync_host_and_stream(&state.host_engine);
        s.to_dto(&state.host_engine, None)
    };
    state.update_tray();
    Ok(dto)
}

fn library_path(id: &str) -> Result<PathBuf, String> {
    let safe = safe_filename(id)?;
    Ok(ProfileFile::library_directory().join(format!("{safe}.ovprofile")))
}

fn unique_library_id() -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("prof-{}-{n}", unix_secs())
}

fn profile_entry_dto(pf: &ProfileFile) -> LibraryEntryDto {
    LibraryEntryDto {
        id: pf.id.clone(),
        name: pf.name.clone(),
        saved: pf.saved.clone(),
        device_type: pf.device_type,
        is_xmul: pf.is_xmul(),
    }
}

fn read_all_library_files() -> Vec<ProfileFile> {
    let dir = ProfileFile::library_directory();
    if !dir.exists() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("ovprofile") {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(pf) = ProfileFile::decode_json(&text) {
                out.push(pf);
            }
        }
    }
    out.sort_by(|a, b| b.saved.cmp(&a.saved).then_with(|| b.id.cmp(&a.id)));
    out
}

fn list_library_entries() -> Vec<LibraryEntryDto> {
    read_all_library_files()
        .iter()
        .map(profile_entry_dto)
        .collect()
}

fn write_profile_file(pf: &ProfileFile) -> Result<LibraryEntryDto, String> {
    let dir = ProfileFile::library_directory();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = library_path(&pf.id)?;
    let json = serde_json::to_string_pretty(pf).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(profile_entry_dto(pf))
}

fn archive_snapshot_if_unique(
    snap: &ProfileSnapshot,
    device_type: u8,
    fallback_name: Option<&str>,
) -> Result<Option<LibraryEntryDto>, String> {
    let mut pf = ProfileFile::from_snapshot(unique_library_id(), device_type, snap);
    if let Some(fb) = fallback_name.map(str::trim).filter(|s| !s.is_empty()) {
        if pf.name.trim().is_empty() || pf.name == format!("Profile {}", snap.index + 1) {
            pf.name = fb.to_string();
        }
    }
    if read_all_library_files()
        .iter()
        .any(|existing| existing.payload_equal(&pf))
    {
        return Ok(None);
    }
    write_profile_file(&pf).map(Some)
}

#[cfg(windows)]
fn windows_save_file_dialog(
    default_name: &str,
    filter_label: &str,
    ext: &str,
) -> Option<PathBuf> {
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: isize,
        lp_template_name: *const u16,
        pv_reserved: *mut std::ffi::c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    type GetSaveFileNameWFn = unsafe extern "system" fn(*mut OpenFileNameW) -> i32;

    let mut file_buf = vec![0u16; 1024];
    for (i, ch) in default_name.encode_utf16().take(1020).enumerate() {
        file_buf[i] = ch;
    }
    let filter_str = format!("{filter_label} (*.{ext})\0*.{ext}\0All Files (*.*)\0*.*\0\0");
    let filter_w: Vec<u16> = filter_str.encode_utf16().collect();
    let title_w: Vec<u16> = "Export OpenStation Profile(s)\0".encode_utf16().collect();
    let def_ext_w: Vec<u16> = format!("{ext}\0").encode_utf16().collect();

    unsafe {
        let dll_w: Vec<u16> = "comdlg32.dll\0".encode_utf16().collect();
        let hmod = LoadLibraryW(PCWSTR(dll_w.as_ptr())).ok()?;
        let proc = GetProcAddress(hmod, PCSTR(b"GetSaveFileNameW\0".as_ptr()))?;
        let get_save: GetSaveFileNameWFn = std::mem::transmute(proc);

        let mut ofn = OpenFileNameW {
            l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
            hwnd_owner: 0,
            h_instance: 0,
            lpstr_filter: filter_w.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: std::ptr::null(),
            lpstr_title: title_w.as_ptr(),
            flags: 0x0000_0002 | 0x0000_0800 | 0x0000_0008, // OVERWRITEPROMPT | PATHMUSTEXIST | NOCHANGEDIR
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: def_ext_w.as_ptr(),
            l_cust_data: 0,
            lpfn_hook: 0,
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        if get_save(&mut ofn) != 0 {
            let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let path = String::from_utf16_lossy(&file_buf[..end]);
            return Some(PathBuf::from(path));
        }
    }
    None
}

#[cfg(not(windows))]
fn windows_save_file_dialog(
    _default_name: &str,
    _filter_label: &str,
    _ext: &str,
) -> Option<PathBuf> {
    None
}

#[tauri::command]
async fn save_to_library(
    state: State<'_, AppState>,
    index: usize,
    custom_name: Option<String>,
) -> Result<LibraryEntryDto, String> {
    let s = state.session.lock();
    let snap = s
        .snapshots
        .get(index)
        .ok_or("Profile slot is not loaded.")?;
    let device_type = s.info.as_ref().map(|i| i.device_type).unwrap_or(130);
    let mut pf = ProfileFile::from_snapshot(unique_library_id(), device_type, snap);
    if let Some(name) = custom_name {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            pf.name = trimmed.to_string();
        }
    }
    write_profile_file(&pf)
}

#[tauri::command]
async fn save_draft_to_library(
    state: State<'_, AppState>,
    profile: ProfileDto,
    custom_name: Option<String>,
) -> Result<LibraryEntryDto, String> {
    let s = state.session.lock();
    let base = s
        .snapshots
        .get(profile.index)
        .ok_or("Profile slot is not loaded.")?;
    let device_type = s.info.as_ref().map(|i| i.device_type).unwrap_or(130);
    let temp_snap = if let Some(ref base_xmul) = base.xmul {
        let (doc, lght) = apply_dto_to_xmul(base_xmul, &profile);
        ProfileSnapshot {
            index: profile.index,
            mapping: base.mapping.clone(),
            lighting: base.lighting.clone(),
            macro_bytes: Vec::new(),
            xmul: Some(doc),
            lght_v2: Some(lght),
        }
    } else {
        let (mapping, lighting, macros) = apply_dto_to_snapshot(base, &profile);
        ProfileSnapshot {
            index: profile.index,
            mapping,
            lighting,
            macro_bytes: macros.encoded().unwrap_or_else(|_| base.macro_bytes.clone()),
            xmul: None,
            lght_v2: None,
        }
    };
    let mut pf = ProfileFile::from_snapshot(unique_library_id(), device_type, &temp_snap);
    let desired = custom_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| profile.name.trim());
    if !desired.is_empty() {
        pf.name = desired.to_string();
    }
    write_profile_file(&pf)
}

#[tauri::command]
async fn list_library() -> Result<Vec<LibraryEntryDto>, String> {
    Ok(list_library_entries())
}

#[tauri::command]
async fn preview_library_entry(id: String) -> Result<ProfileDto, String> {
    let path = library_path(&id)?;
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let pf = ProfileFile::decode_json(&text).map_err(|e| e.to_string())?;
    let raw_map =
        openstation_core::backup::base64_decode(&pf.mapping).map_err(|e| e.to_string())?;
    let is_xmul = raw_map.len() >= 8 && &raw_map[4..8] == b"XMUL";
    let macro_bytes = pf
        .macros
        .as_deref()
        .and_then(|m| openstation_core::backup::base64_decode(m).ok())
        .unwrap_or_default();

    let snap = if is_xmul {
        let doc = XmulDocument::parse_enveloped(&raw_map).map_err(|e| e.to_string())?;
        let lght = match pf.lighting {
            Some(ref ls) => openstation_core::backup::base64_decode(ls)
                .ok()
                .and_then(|b| LghtV2Config::parse_enveloped(&b).ok())
                .unwrap_or_default(),
            None => LghtV2Config::default(),
        };
        ProfileSnapshot {
            index: 0,
            mapping: FactoryData::mapping(0),
            lighting: FactoryData::lighting(),
            macro_bytes,
            xmul: Some(doc),
            lght_v2: Some(lght),
        }
    } else {
        let mapping = MappingProfile::new(raw_map);
        let lighting = match pf.lighting {
            Some(ref ls) => openstation_core::backup::base64_decode(ls)
                .map(LightingConfig::new)
                .unwrap_or_else(|_| FactoryData::lighting()),
            None => FactoryData::lighting(),
        };
        ProfileSnapshot {
            index: 0,
            mapping,
            lighting,
            macro_bytes,
            xmul: None,
            lght_v2: None,
        }
    };

    let mut dto = snapshot_to_dto(&snap, false, ProfileHostMappings::default(), false);
    if dto.name.trim().is_empty() {
        dto.name = pf.name;
    }
    Ok(dto)
}

#[tauri::command]
async fn rename_library_entry(id: String, name: String) -> Result<LibraryEntryDto, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Profile name cannot be empty.".to_string());
    }
    let path = library_path(&id)?;
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut pf = ProfileFile::decode_json(&text).map_err(|e| e.to_string())?;
    pf.name = trimmed.to_string();
    if pf.is_xmul() {
        if let Ok(raw) = openstation_core::backup::base64_decode(&pf.mapping) {
            if let Ok(mut doc) = XmulDocument::parse_enveloped(&raw) {
                doc.set_profile_name(trimmed);
                if let Ok(encoded) = doc.encode_enveloped() {
                    pf.mapping = openstation_core::backup::base64_encode(&encoded);
                }
            }
        }
    }
    write_profile_file(&pf)
}

#[tauri::command]
async fn duplicate_library_entry(id: String) -> Result<LibraryEntryDto, String> {
    let path = library_path(&id)?;
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut pf = ProfileFile::decode_json(&text).map_err(|e| e.to_string())?;
    pf.id = unique_library_id();
    pf.name = format!("{} (Copy)", pf.name);
    pf.saved = unix_secs().to_string();
    write_profile_file(&pf)
}

#[tauri::command]
async fn swap_library_into_slot(
    state: State<'_, AppState>,
    id: String,
    target_index: usize,
    auto_archive_displaced: Option<bool>,
) -> Result<SwapLibraryResultDto, String> {
    if target_index >= 4 {
        return Err("Invalid target slot.".to_string());
    }
    let path = library_path(&id)?;
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let pf = ProfileFile::decode_json(&text).map_err(|e| e.to_string())?;
    let raw_map =
        openstation_core::backup::base64_decode(&pf.mapping).map_err(|e| e.to_string())?;
    let is_xmul = raw_map.len() >= 8 && &raw_map[4..8] == b"XMUL";

    let (device, archived_displaced) = {
        let mut s = state.session.lock();
        let is_gpa6 = s
            .device
            .as_ref()
            .ok_or("No controller connected.")?
            .dialect
            == openstation_core::protocol::ProtocolDialect::Gpa6;
        if is_xmul != is_gpa6 {
            return Err(if is_xmul {
                "This profile requires 7.2.x (XMUL) firmware, but the connected controller is on 7.1.x.".to_string()
            } else {
                "This profile is for legacy 7.1.x firmware, but the connected controller is on 7.2.x (XMUL).".to_string()
            });
        }
        let mut archived_name = None;
        if auto_archive_displaced.unwrap_or(true) {
            if let Some(old_snap) = s.snapshots.get(target_index) {
                let device_type = s.info.as_ref().map(|i| i.device_type).unwrap_or(130);
                let uid = s.uid_key();
                let fallback = s.host_store.get(&uid, target_index).profile_name;
                if let Ok(Some(entry)) =
                    archive_snapshot_if_unique(old_snap, device_type, fallback.as_deref())
                {
                    archived_name = Some(entry.name);
                }
            }
        }
        let dev = s.device.as_ref().ok_or("No controller connected.")?;
        let after = if is_xmul {
            let mut doc = XmulDocument::parse_enveloped(&raw_map).map_err(|e| e.to_string())?;
            doc.version = openstation_core::xmul::XMUL_LAST_VERSION;
            let lght = match pf.lighting {
                Some(ref ls) => Some(
                    LghtV2Config::parse_enveloped(
                        &openstation_core::backup::base64_decode(ls)
                            .map_err(|e| e.to_string())?,
                    )
                    .map_err(|e| e.to_string())?,
                ),
                None => None,
            };
            dev.commit_gpa6(target_index, Some(&doc), lght.as_ref())
                .map_err(|e| e.to_string())?
        } else {
            let mapping = MappingProfile::new(raw_map);
            let lighting = match pf.lighting {
                Some(ref ls) => Some(LightingConfig::new(
                    openstation_core::backup::base64_decode(ls).map_err(|e| e.to_string())?,
                )),
                None => None,
            };
            let macros = match pf.macros {
                Some(ref ms) => Some(
                    openstation_core::backup::base64_decode(ms).map_err(|e| e.to_string())?,
                ),
                None => None,
            };
            dev.commit(
                target_index,
                Some(mapping),
                lighting.as_ref(),
                None,
                macros.as_deref(),
                None,
            )
            .map_err(|e| e.to_string())?
        };
        let versions = dev.profile_versions().ok();
        let trigger_haptics = dev.read_trigger_haptics().ok().filter(|h| h.available);
        s.versions = versions;
        if trigger_haptics.is_some() {
            s.trigger_haptics = trigger_haptics;
        }
        if let Some(slot) = s.snapshots.get_mut(target_index) {
            *slot = after;
        }
        let uid = s.uid_key();
        let mut hm = s.host_store.get(&uid, target_index);
        hm.profile_name = Some(pf.name.clone());
        s.host_store.set(&uid, target_index, hm);
        let _ = s.host_store.save();
        s.sync_host_and_stream(&state.host_engine);
        (s.to_dto(&state.host_engine, None), archived_name)
    };
    state.update_tray();
    Ok(SwapLibraryResultDto {
        device,
        library: list_library_entries(),
        archived_displaced,
    })
}

#[tauri::command]
async fn swap_onboard_slots(
    state: State<'_, AppState>,
    from_index: usize,
    to_index: usize,
) -> Result<DeviceStateDto, String> {
    if from_index >= 4 || to_index >= 4 {
        return Err("Invalid slot index.".to_string());
    }
    let dto = {
        let mut s = state.session.lock();
        if from_index == to_index {
            return Ok(s.to_dto(&state.host_engine, None));
        }
        let a = s
            .snapshots
            .get(from_index)
            .cloned()
            .ok_or("Source slot not loaded.")?;
        let b = s
            .snapshots
            .get(to_index)
            .cloned()
            .ok_or("Target slot not loaded.")?;
        let dev = s.device.as_ref().ok_or("No controller connected.")?;
        let (new_a, new_b) = if let (Some(ax), Some(bx)) = (&a.xmul, &b.xmul) {
            let na = dev
                .commit_gpa6(to_index, Some(ax), a.lght_v2.as_ref())
                .map_err(|e| e.to_string())?;
            let nb = dev
                .commit_gpa6(from_index, Some(bx), b.lght_v2.as_ref())
                .map_err(|e| e.to_string())?;
            (na, nb)
        } else {
            let na = dev
                .commit(
                    to_index,
                    Some(a.mapping.clone()),
                    Some(&a.lighting),
                    None,
                    Some(&a.macro_bytes),
                    None,
                )
                .map_err(|e| e.to_string())?;
            let nb = dev
                .commit(
                    from_index,
                    Some(b.mapping.clone()),
                    Some(&b.lighting),
                    None,
                    Some(&b.macro_bytes),
                    None,
                )
                .map_err(|e| e.to_string())?;
            (na, nb)
        };
        let versions = dev.profile_versions().ok();
        let trigger_haptics = dev.read_trigger_haptics().ok().filter(|h| h.available);
        s.versions = versions;
        if trigger_haptics.is_some() {
            s.trigger_haptics = trigger_haptics;
        }
        if let Some(slot) = s.snapshots.get_mut(to_index) {
            *slot = new_a;
        }
        if let Some(slot) = s.snapshots.get_mut(from_index) {
            *slot = new_b;
        }
        let uid = s.uid_key();
        let ha = s.host_store.get(&uid, from_index);
        let hb = s.host_store.get(&uid, to_index);
        s.host_store.set(&uid, to_index, ha);
        s.host_store.set(&uid, from_index, hb);
        let _ = s.host_store.save();
        s.sync_host_and_stream(&state.host_engine);
        s.to_dto(&state.host_engine, None)
    };
    state.update_tray();
    Ok(dto)
}

#[tauri::command]
async fn export_library_bundle(profile_id: Option<String>) -> Result<Option<String>, String> {
    let (default_name, filter_label, ext, json) = if let Some(id) = profile_id {
        let path = library_path(&id)?;
        let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let pf = ProfileFile::decode_json(&text).map_err(|e| e.to_string())?;
        let safe_name: String = pf
            .name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let base = if safe_name.is_empty() { "profile".to_string() } else { safe_name };
        let out_json = serde_json::to_string_pretty(&pf).map_err(|e| e.to_string())?;
        (
            format!("{base}.ovprofile"),
            "OpenStation Profile",
            "ovprofile",
            out_json,
        )
    } else {
        let files = read_all_library_files();
        let bundle = ProfileLibraryBundle::new(files);
        let out_json = bundle.encode_json().map_err(|e| e.to_string())?;
        (
            "openstation-profiles.json".to_string(),
            "OpenStation Profile Bundle",
            "json",
            out_json,
        )
    };

    let chosen = tauri::async_runtime::spawn_blocking(move || {
        windows_save_file_dialog(&default_name, filter_label, ext)
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Some(dest) = chosen {
        fs::write(&dest, json).map_err(|e| e.to_string())?;
        Ok(Some(dest.to_string_lossy().into_owned()))
    } else {
        Ok(None)
    }
}

#[tauri::command]
async fn import_library_json(json_text: String) -> Result<ImportBundleResultDto, String> {
    let incoming: Vec<ProfileFile> = if let Ok(bundle) = ProfileLibraryBundle::decode_json(&json_text) {
        bundle.profiles
    } else {
        vec![ProfileFile::decode_json(&json_text).map_err(|e| e.to_string())?]
    };
    let mut existing = read_all_library_files();
    let mut imported = 0usize;
    let mut skipped = 0usize;
    for mut pf in incoming {
        if existing.iter().any(|e| e.payload_equal(&pf)) {
            skipped += 1;
            continue;
        }
        pf.id = unique_library_id();
        pf.saved = unix_secs().to_string();
        let _ = write_profile_file(&pf)?;
        existing.push(pf);
        imported += 1;
    }
    Ok(ImportBundleResultDto {
        imported,
        skipped,
        library: list_library_entries(),
    })
}

#[tauri::command]
async fn apply_from_library(
    state: State<'_, AppState>,
    id: String,
    target_index: usize,
) -> Result<DeviceStateDto, String> {
    let path = library_path(&id)?;
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let pf = ProfileFile::decode_json(&text).map_err(|e| e.to_string())?;
    let raw_map =
        openstation_core::backup::base64_decode(&pf.mapping).map_err(|e| e.to_string())?;
    let is_xmul = raw_map.len() >= 8 && &raw_map[4..8] == b"XMUL";

    let dto = {
        let mut s = state.session.lock();
        let dev = s.device.as_ref().ok_or("No controller connected.")?;
        let after = if is_xmul {
            let doc = XmulDocument::parse_enveloped(&raw_map).map_err(|e| e.to_string())?;
            let lght = match pf.lighting {
                Some(ref ls) => Some(
                    LghtV2Config::parse_enveloped(
                        &openstation_core::backup::base64_decode(ls)
                            .map_err(|e| e.to_string())?,
                    )
                    .map_err(|e| e.to_string())?,
                ),
                None => None,
            };
            dev.commit_gpa6(target_index, Some(&doc), lght.as_ref())
                .map_err(|e| e.to_string())?
        } else {
            let mapping = MappingProfile::new(raw_map);
            let lighting = match pf.lighting {
                Some(ref s) => Some(LightingConfig::new(
                    openstation_core::backup::base64_decode(s).map_err(|e| e.to_string())?,
                )),
                None => None,
            };
            let macros = match pf.macros {
                Some(ref s) => Some(
                    openstation_core::backup::base64_decode(s).map_err(|e| e.to_string())?,
                ),
                None => None,
            };
            dev.commit(
                target_index,
                Some(mapping),
                lighting.as_ref(),
                None,
                macros.as_deref(),
                None,
            )
            .map_err(|e| e.to_string())?
        };
        s.versions = dev.profile_versions().ok();
        if let Some(slot) = s.snapshots.get_mut(target_index) {
            *slot = after;
        }
        s.sync_host_and_stream(&state.host_engine);
        s.to_dto(&state.host_engine, None)
    };
    state.update_tray();
    Ok(dto)
}

#[tauri::command]
async fn delete_from_library(id: String) -> Result<(), String> {
    let path = library_path(&id)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn check_firmware_updates(state: State<'_, AppState>) -> Result<FirmwareCheckDto, String> {
    let info = state
        .session
        .lock()
        .info
        .clone()
        .ok_or("Connect a Vader 5 Pro first to check firmware updates.")?;
    firmware_check::check_updates(&info)
}

#[tauri::command]
async fn inspect_firmware_wizard(
    state: State<'_, AppState>,
) -> Result<FirmwareWizardStatusDto, String> {
    // Always probe live hardware rather than trusting cached info (which can be stale
    // after unplugging USB-C or plugging in the 2.4 GHz dongle).
    let live_info = {
        let mut s = state.session.lock();
        if let Some(dev) = s.device.as_mut() {
            match dev.read_info() {
                Ok(i) => {
                    s.info = Some(i.clone());
                    Some(i)
                }
                Err(_) => {
                    s.clear_device();
                    None
                }
            }
        } else {
            None
        }
    };
    if let Some(info) = live_info {
        return Ok(firmware_kit::build_wizard_status(Some(&info)));
    }
    let probed = match VaderDevice::open_info_only() {
        Ok(dev) => {
            let i = dev.info.clone();
            dev.close();
            i
        }
        Err(_) => None,
    };
    Ok(firmware_kit::build_wizard_status(probed.as_ref()))
}

#[tauri::command]
async fn get_firmware_progress(state: State<'_, AppState>) -> Result<FirmwareProgressDto, String> {
    Ok(state.fw_progress.lock().clone())
}

#[tauri::command]
async fn prepare_firmware_kit(
    state: State<'_, AppState>,
    local_installer: Option<String>,
) -> Result<(), String> {
    {
        let mut p = state.fw_progress.lock();
        if p.busy {
            return Err("A firmware operation is already running.".into());
        }
        *p = FirmwareProgressDto {
            busy: true,
            operation: "prepare_kit".to_string(),
            stage: "starting".to_string(),
            percent: 1.0,
            current_phase: Some("Prepare Official Kit".to_string()),
            message: "Checking cached official files...".to_string(),
            log_lines: Vec::new(),
            error: None,
            wrote_to_flash: false,
            recovery_hint: None,
            done: false,
        };
    }
    let prog = state.fw_progress.clone();
    std::thread::spawn(move || {
        firmware_kit::prepare_kit_blocking(prog, local_installer);
    });
    Ok(())
}

#[tauri::command]
async fn restart_as_administrator(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if state.fw_progress.lock().busy {
        return Err("Wait for the current firmware operation to finish before restarting.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let path: Vec<u16> = exe
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    // Release controller handle and single-instance mutex before spawning elevated copy
    state.host_engine.lock().set_active(None);
    state.session.lock().clear_device();
    release_single_instance();

    #[cfg(windows)]
    let ok = unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let res = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        (res.0 as isize) > 32
    };
    #[cfg(not(windows))]
    let ok = false;

    if !ok {
        let _ = init_single_instance();
        return Err("Administrator restart was cancelled.".into());
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn run_firmware_operation(
    state: State<'_, AppState>,
    operation: String,
) -> Result<(), String> {
    {
        let mut p = state.fw_progress.lock();
        if p.busy {
            return Err("A firmware operation is already running.".into());
        }
        *p = FirmwareProgressDto {
            busy: true,
            operation: operation.clone(),
            stage: "starting".to_string(),
            percent: 1.0,
            current_phase: None,
            message: "Preparing pre-flight safety checks...".to_string(),
            log_lines: Vec::new(),
            error: None,
            wrote_to_flash: false,
            recovery_hint: None,
            done: false,
        };
    }
    let backup_data = {
        let s = state.session.lock();
        s.info
            .clone()
            .map(|di| (di, s.uid.clone(), s.snapshots.clone()))
    };
    let prog = state.fw_progress.clone();
    let session = state.session.clone();
    let host_engine = state.host_engine.clone();
    std::thread::spawn(move || {
        firmware_kit::execute_operation_blocking(operation, prog, backup_data, || {
            host_engine.lock().set_active(None);
            session.lock().clear_device();
        });
    });
    Ok(())
}

// ---------- App & System Tray ----------

fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = w.emit("window-visibility", true);
    }
}

#[tauri::command]
fn toggle_maximize_window(window: tauri::WebviewWindow) -> Result<bool, String> {
    let currently_max = window.is_maximized().unwrap_or(false);
    let res = if currently_max {
        window.unmaximize()
    } else {
        window.maximize()
    };
    // Ensure Windows frameless (WS_POPUP) maximize/restore never leaves the window hidden or unfocused.
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    res.map_err(|e| e.to_string())?;
    Ok(window.is_maximized().unwrap_or(!currently_max))
}

pub fn run() {
    let app_state = AppState::new();
    let session_for_exit = app_state.session.clone();
    let host_for_exit = app_state.host_engine.clone();

    tauri::Builder::default()
        .manage(app_state)
        .setup(|app| {
            let state = app.state::<AppState>();

            let open_item = MenuItem::with_id(app, "open", "Open OpenStation", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let p0 = CheckMenuItem::with_id(app, "p0", "Profile 1", true, true, None::<&str>)?;
            let p1 = CheckMenuItem::with_id(app, "p1", "Profile 2", true, false, None::<&str>)?;
            let p2 = CheckMenuItem::with_id(app, "p2", "Profile 3", true, false, None::<&str>)?;
            let p3 = CheckMenuItem::with_id(app, "p3", "Profile 4", true, false, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Exit", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[&open_item, &sep1, &p0, &p1, &p2, &p3, &sep2, &quit_item],
            )?;
            *state.tray_refs.lock() = Some(TrayMenuRefs {
                profile_items: [p0, p1, p2, p3],
            });

            let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))
                .or_else(|_| tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png")))
                .ok();

            let mut builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("OpenStation for Vader 5 Pro")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "p0" | "p1" | "p2" | "p3" => {
                        let idx = event.id.as_ref()[1..].parse::<usize>().unwrap_or(0);
                        let st = app.state::<AppState>();
                        let session = st.session.clone();
                        let host = st.host_engine.clone();
                        let tray_app = app.clone();
                        std::thread::spawn(move || {
                            {
                                let mut s = session.lock();
                                if let Some(ref dev) = s.device {
                                    if dev.activate(idx).is_ok() {
                                        s.versions = dev.profile_versions().ok();
                                        s.sync_host_and_stream(&host);
                                    }
                                }
                            }
                            tray_app.state::<AppState>().update_tray();
                        });
                    }
                    "quit" => {
                        let st = app.state::<AppState>();
                        st.host_engine.lock().set_active(None);
                        if let Some(ref dev) = st.session.lock().device {
                            let _ = dev.set_input_stream(false);
                            dev.set_input_handler(None);
                            dev.close();
                        }
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(ic) = icon {
                builder = builder.icon(ic);
            }
            let _tray = builder.build(app)?;
            if std::env::args().any(|a| a.eq_ignore_ascii_case("--minimized")) {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
                let st = window.state::<AppState>();
                let mut s = st.session.lock();
                s.ui_stream_requested = false;
                s.gpa6_raw_opt_in = false;
                s.sync_host_and_stream(&st.host_engine);
                let _ = window.emit("window-visibility", false);
            }
        })
        .invoke_handler(tauri::generate_handler![
            connect_device,
            disconnect_device,
            get_device_state,
            refresh_profiles,
            activate_profile,
            commit_profile,
            copy_profile_slot,
            reset_profile,
            copy_to_switch_mode,
            set_nickname,
            set_sleep_time,
            set_stick_precision,
            set_stick_sensitivity,
            set_feature,
            set_third_party,
            set_trigger_haptic_mode,
            rumble_test,
            test_motors,
            set_ui_stream,
            set_gpa6_raw_stream,
            check_app_update,
            open_external_url,
            get_live_input,
            poll_active_profile,
            preview_lighting,
            create_backup,
            list_backups,
            restore_backup,
            delete_backup,
            cleanup_auto_backups,
            save_to_library,
            save_draft_to_library,
            list_library,
            preview_library_entry,
            rename_library_entry,
            duplicate_library_entry,
            swap_library_into_slot,
            swap_onboard_slots,
            apply_from_library,
            delete_from_library,
            export_library_bundle,
            import_library_json,
            check_firmware_updates,
            inspect_firmware_wizard,
            get_firmware_progress,
            prepare_firmware_kit,
            run_firmware_operation,
            restart_as_administrator,
            toggle_maximize_window,
        ])
        .build(tauri::generate_context!())
        .expect("error while building OpenStation")
        .run(move |_app, event| {
            if let tauri::RunEvent::Exit = event {
                host_for_exit.lock().set_active(None);
                let mut s = session_for_exit.lock();
                if let Some(ref dev) = s.device {
                    if s.streaming_enabled {
                        let _ = dev.set_input_stream(false);
                    }
                    dev.set_input_handler(None);
                    dev.close();
                }
                s.device = None;
            }
        });
}
