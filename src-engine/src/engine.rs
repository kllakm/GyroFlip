use crate::calibration::CalibrationWizard;
use crate::config::{ActivationInput, ActivationMode, AppConfig};
use crate::hid_reader::{normalize_raw_stick_y, HidStream};
use crate::hidhide;
use crate::vigem::VigemFeeder;
use crate::xinput::XInputPoller;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB,
};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EngineTelemetry {
    pub connected_physical: bool,
    pub vigem_connected: bool,
    pub hid_connected: bool,
    pub hidhide_active: bool,
    pub activation_active: bool,
    pub toggle_latched: bool,
    pub combined_rx: i16,
    pub combined_ry: i16,
    pub raw_stick_y: i16,
    pub gyro_y: i32,
    pub output_ry: i16,
    pub buttons_mask: u16,
    pub virtual_slot: Option<u32>,
    pub poll_hz: u32,
    pub status_text: String,
    pub error_text: Option<String>,
}

pub struct EngineHandle {
    pub config: Arc<Mutex<AppConfig>>,
    pub telemetry: Arc<Mutex<EngineTelemetry>>,
    pub calibration: Arc<CalibrationWizard>,
    running: Arc<AtomicBool>,
}

impl EngineHandle {
    pub fn start(initial_config: AppConfig) -> Self {
        let config = Arc::new(Mutex::new(initial_config));
        let telemetry = Arc::new(Mutex::new(EngineTelemetry {
            status_text: "Initializing engine...".to_string(),
            ..Default::default()
        }));
        let calibration = Arc::new(CalibrationWizard::new());
        let running = Arc::new(AtomicBool::new(true));

        let cfg_clone = config.clone();
        let tel_clone = telemetry.clone();
        let run_clone = running.clone();

        std::thread::Builder::new()
            .name("gyroflip-1000hz".to_string())
            .spawn(move || {
                run_engine_loop(cfg_clone, tel_clone, run_clone);
            })
            .expect("Failed to spawn engine thread");

        Self {
            config,
            telemetry,
            calibration,
            running,
        }
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        hidhide::restore_cloak_failsafe();
    }
}

fn is_activation_pressed(gp: &XINPUT_GAMEPAD, input: ActivationInput, threshold: u8) -> bool {
    match input {
        ActivationInput::Always => true,
        ActivationInput::Lt => gp.bLeftTrigger >= threshold,
        ActivationInput::Rt => gp.bRightTrigger >= threshold,
        ActivationInput::Lb => (gp.wButtons.0 & XINPUT_GAMEPAD_LEFT_SHOULDER.0) != 0,
        ActivationInput::Rb => (gp.wButtons.0 & XINPUT_GAMEPAD_RIGHT_SHOULDER.0) != 0,
        ActivationInput::L3 => (gp.wButtons.0 & XINPUT_GAMEPAD_LEFT_THUMB.0) != 0,
        ActivationInput::R3 => (gp.wButtons.0 & XINPUT_GAMEPAD_RIGHT_THUMB.0) != 0,
        // M1/M2 are typically mapped in Space Station or reserved; treat as inactive unless mapped
        ActivationInput::M1 | ActivationInput::M2 => false,
    }
}

struct TimerPeriodGuard;
impl TimerPeriodGuard {
    fn new() -> Self {
        unsafe {
            timeBeginPeriod(1);
        }
        Self
    }
}
impl Drop for TimerPeriodGuard {
    fn drop(&mut self) {
        unsafe {
            timeEndPeriod(1);
        }
    }
}

/// Mouse-like gyro response curve:
/// 1) Zero-deadzone micro-aim: lifts even tiny movements (> 25) past typical game inner
///    stick deadzones (~16%, 5200) so fine adjustments register immediately like a mouse.
/// 2) Steep acceleration above 18% deflection so quick wrist flicks hit max turn speed right away.
fn apply_mouse_like_gyro(val: i32) -> i32 {
    let abs = val.abs() as f64;
    if abs <= 25.0 {
        return 0;
    }
    let sign = if val >= 0 { 1.0 } else { -1.0 };
    let norm = (abs / 32767.0).min(1.0);
    let anti_dz = 5200.0;
    let curved = if norm < 0.18 {
        anti_dz + (32767.0 - anti_dz) * (norm / 0.18).powf(0.75) * 0.42
    } else {
        let fast = ((norm - 0.18) / 0.82).powf(0.85);
        anti_dz + (32767.0 - anti_dz) * (0.42 + 0.58 * (fast * 1.45).min(1.0))
    };
    ((sign * curved).round() as i32).clamp(-32768, 32767)
}

fn restart_cloaked_xinput_nodes(hidden_instances: &[String]) {
    use std::os::windows::process::CommandExt;
    for inst in hidden_instances {
        let upper = inst.to_ascii_uppercase();
        if upper.contains("&MI_00") || upper.contains("&IG_00") {
            let _ = std::process::Command::new("pnputil.exe")
                .args(["/restart-device", inst])
                .creation_flags(0x0800_0000)
                .spawn();
        }
    }
}

fn detect_virtual_slot(xinput: &XInputPoller, slots_before: &[bool; 4]) -> Option<u32> {
    for _ in 0..16 {
        std::thread::sleep(Duration::from_millis(50));
        let slots_after = xinput.connected_slots();
        for i in 0..4 {
            if !slots_before[i] && slots_after[i] {
                return Some(i as u32);
            }
        }
    }
    None
}

fn run_engine_loop(
    config: Arc<Mutex<AppConfig>>,
    telemetry: Arc<Mutex<EngineTelemetry>>,
    running: Arc<AtomicBool>,
) {
    let _timer_guard = TimerPeriodGuard::new();

    let xinput = match XInputPoller::new() {
        Ok(x) => x,
        Err(e) => {
            let mut t = telemetry.lock();
            t.error_text = Some(e.clone());
            t.status_text = format!("XInput Error: {e}");
            return;
        }
    };

    // Engage HidHide cloak BEFORE plugging in ViGEmBus so only physical controllers are hidden.
    let mut hidhide_active = false;
    let mut hidden_list: Vec<String> = Vec::new();
    let mut prev_connected = false;
    if config.lock().auto_hidhide {
        let hint = config.lock().space_station_path.clone();
        if let Ok(hidden) = hidhide::engage_cloak(&hint) {
            hidhide_active = !hidden.is_empty();
            hidden_list = hidden;
        }
    }

    // Snapshot connected XInput slots BEFORE plugging in ViGEmBus so we can identify the virtual slot.
    let slots_before = xinput.connected_slots();
    let mut vigem = match VigemFeeder::connect() {
        Ok(v) => Some(v),
        Err(e) => {
            let mut t = telemetry.lock();
            t.error_text = Some(e.clone());
            t.status_text = "ViGEmBus unavailable".to_string();
            None
        }
    };

    let mut virtual_slot: Option<u32> = if vigem.is_some() {
        detect_virtual_slot(&xinput, &slots_before)
    } else {
        None
    };

    // If the physical controller already held Slot 0 before HidHide cloaked it,
    // atomically restart the cloaked XInput node (never disables) and immediately reconnect
    // ViGEmBus during the teardown window so ViGEmBus claims Slot 0 (Player 1).
    if hidhide_active && virtual_slot.is_some_and(|s| s != 0) && !hidden_list.is_empty() {
        for _ in 0..2 {
            drop(vigem.take());
            restart_cloaked_xinput_nodes(&hidden_list);
            std::thread::sleep(Duration::from_millis(120));
            let slots_retry = xinput.connected_slots();
            if let Ok(v) = VigemFeeder::connect() {
                vigem = Some(v);
                virtual_slot = detect_virtual_slot(&xinput, &slots_retry);
            }
            if virtual_slot == Some(0) {
                break;
            }
            std::thread::sleep(Duration::from_millis(350));
        }
    }

    let mut hid_stream: Option<HidStream> = None;
    let mut last_hid_attempt = Instant::now() - Duration::from_secs(10);
    let mut last_vigem_attempt = Instant::now();
    let mut last_raw_stick_y: i16 = 0;

    let mut toggle_latched = false;
    let mut prev_pressed = false;

    let mut loop_count = 0u32;
    let mut hz_timer = Instant::now();

    while running.load(Ordering::Relaxed) {
        let tick_start = Instant::now();
        let cfg = config.lock().clone();

        // Retry ViGEmBus connection if unavailable (e.g. just installed)
        if vigem.is_none() && last_vigem_attempt.elapsed() > Duration::from_secs(3) {
            last_vigem_attempt = Instant::now();
            if let Ok(v) = VigemFeeder::connect() {
                let slots_now = xinput.connected_slots();
                for i in 0..4 {
                    if !slots_before[i] && slots_now[i] {
                        virtual_slot = Some(i as u32);
                        break;
                    }
                }
                vigem = Some(v);
                telemetry.lock().error_text = None;
            }
        }

        // Reconnect HID stream if calibrated and not currently open
        if cfg.calibration.calibrated && hid_stream.is_none() && last_hid_attempt.elapsed() > Duration::from_secs(2) {
            last_hid_attempt = Instant::now();
            hid_stream = HidStream::open_for_calibration(&cfg.calibration);
            last_raw_stick_y = 0;
        } else if !cfg.calibration.calibrated {
            hid_stream = None;
            last_raw_stick_y = 0;
        }

        // Poll vendor HID for raw right thumbstick Y
        let mut hid_connected = false;
        let mut drop_hid = false;
        if let Some(stream) = hid_stream.as_mut() {
            hid_connected = true;
            if let Some(report) = stream.poll_latest() {
                if let Some(norm) = normalize_raw_stick_y(&report, &cfg.calibration) {
                    last_raw_stick_y = norm;
                }
            }
            if stream.disconnected {
                drop_hid = true;
            }
        }
        if drop_hid {
            hid_stream = None;
            hid_connected = false;
        }

        // Poll physical XInput slot (auto-excluding ViGEm virtual slot)
        let phys_slot = xinput.find_physical_slot(virtual_slot);
        let mut connected_physical = false;
        let mut combined_rx: i16 = 0;
        let mut combined_ry: i16 = 0;
        let mut output_ry: i16 = 0;
        let mut gyro_y: i32 = 0;
        let mut buttons_mask: u16 = 0;
        let mut activation_active = false;

        if let Some(slot) = phys_slot {
            if let Some(gp) = xinput.read_slot(slot) {
                connected_physical = true;
                if !prev_connected && cfg.auto_hidhide && !hidhide_active {
                    if let Ok(hidden) = hidhide::engage_cloak(&cfg.space_station_path) {
                        hidhide_active = !hidden.is_empty();
                    }
                }
                buttons_mask = gp.wButtons.0;
                combined_rx = gp.sThumbRX;
                combined_ry = gp.sThumbRY;

                let pressed = is_activation_pressed(&gp, cfg.activation_input, cfg.trigger_threshold);
                match cfg.activation_mode {
                    ActivationMode::Hold => {
                        activation_active = pressed;
                    }
                    ActivationMode::Toggle => {
                        if pressed && !prev_pressed {
                            toggle_latched = !toggle_latched;
                        }
                        activation_active = toggle_latched;
                    }
                }
                prev_pressed = pressed;

                let comb_i32 = combined_ry as i32;
                let raw_i32 = last_raw_stick_y as i32;
                let raw_gyro = comb_i32 - raw_i32;
                gyro_y = if raw_gyro.abs() < 25 { 0 } else { raw_gyro };

                let effective_gyro_y = if cfg.enabled && cfg.mouse_like_gyro && activation_active {
                    apply_mouse_like_gyro(gyro_y)
                } else {
                    gyro_y
                };

                let output_rx: i16 = if cfg.enabled && cfg.mouse_like_gyro && activation_active {
                    apply_mouse_like_gyro(combined_rx as i32) as i16
                } else {
                    combined_rx
                };

                if cfg.enabled && activation_active && cfg.calibration.calibrated {
                    output_ry = (raw_i32 - effective_gyro_y).clamp(-32768, 32767) as i16;
                } else {
                    output_ry = combined_ry;
                }

                if let Some(v) = vigem.as_mut() {
                    let _ = v.update(&gp, output_rx, output_ry);
                }
            }
        } else {
            prev_pressed = false;
        }
        prev_connected = connected_physical;

        loop_count += 1;
        if hz_timer.elapsed() >= Duration::from_secs(1) {
            let current_hz = loop_count;
            loop_count = 0;
            hz_timer = Instant::now();

            let status_text = if !connected_physical {
                "Waiting for Vader 5 Pro".to_string()
            } else if !cfg.enabled {
                "Vader 5 Pro • Bypassed".to_string()
            } else if !cfg.calibration.calibrated {
                "Vader 5 Pro • Needs Calibration".to_string()
            } else if activation_active {
                "Vader 5 Pro • Active (Inverting Gyro)".to_string()
            } else {
                "Vader 5 Pro • Armed (Standby)".to_string()
            };

            let mut t = telemetry.lock();
            t.connected_physical = connected_physical;
            t.vigem_connected = vigem.is_some();
            t.hid_connected = hid_connected;
            t.hidhide_active = hidhide_active;
            t.activation_active = activation_active;
            t.toggle_latched = toggle_latched;
            t.combined_rx = combined_rx;
            t.combined_ry = combined_ry;
            t.raw_stick_y = last_raw_stick_y;
            t.gyro_y = gyro_y;
            t.output_ry = output_ry;
            t.buttons_mask = buttons_mask;
            t.virtual_slot = virtual_slot;
            t.poll_hz = current_hz;
            t.status_text = status_text;
        } else if loop_count % 16 == 0 {
            // ~60 Hz live axis monitor update
            let mut t = telemetry.lock();
            t.connected_physical = connected_physical;
            t.hid_connected = hid_connected;
            t.activation_active = activation_active;
            t.toggle_latched = toggle_latched;
            t.combined_rx = combined_rx;
            t.combined_ry = combined_ry;
            t.raw_stick_y = last_raw_stick_y;
            t.gyro_y = gyro_y;
            t.output_ry = output_ry;
            t.buttons_mask = buttons_mask;
            t.virtual_slot = virtual_slot;
        }

        // Maintain ~1000 Hz pacing
        let elapsed = tick_start.elapsed();
        if elapsed < Duration::from_micros(900) {
            std::thread::sleep(Duration::from_micros(900) - elapsed);
        }
    }

    if let Some(mut v) = vigem {
        v.reset_neutral();
    }
}
