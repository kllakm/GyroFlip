use openstation_core::input::InputState;
use openstation_core::keys::ControllerKey;
use openstation_core::profile::{GyroActivation, GyroSettings, GyroTarget, MappingProfile, Side};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::mem::size_of;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScrollDir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum HostAction {
    Key { vk: u16, label: String },
    MouseButton { button: MouseBtn },
    Scroll { direction: ScrollDir },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum HostStickMode {
    Off,
    Mouse {
        speed: f64,
        #[serde(rename = "deadZone")]
        dead_zone: f64,
    },
    Wasd {
        #[serde(rename = "deadZone")]
        dead_zone: f64,
    },
    Arrows {
        #[serde(rename = "deadZone")]
        dead_zone: f64,
    },
    Scroll {
        speed: f64,
        #[serde(rename = "deadZone")]
        dead_zone: f64,
    },
}

impl Default for HostStickMode {
    fn default() -> Self {
        Self::Off
    }
}

impl HostStickMode {
    pub fn is_active(&self) -> bool {
        !matches!(self, Self::Off)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GyroTurnAxis {
    Yaw,
    Roll,
    Both,
}

impl Default for GyroTurnAxis {
    fn default() -> Self {
        Self::Both
    }
}

fn default_enable_key() -> Option<ControllerKey> {
    Some(ControllerKey::Lt)
}

fn default_hold() -> GyroActivation {
    GyroActivation::Hold
}

fn default_sens() -> f64 {
    40.0
}

fn default_tighten() -> f64 {
    3.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostGyroMouse {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub configured: bool,
    #[serde(default = "default_enable_key", rename = "enableKey")]
    pub enable_key: Option<ControllerKey>,
    #[serde(default, rename = "secondKey")]
    pub second_key: Option<ControllerKey>,
    #[serde(default = "default_hold")]
    pub activation: GyroActivation,
    #[serde(default = "default_sens", rename = "sensitivityX")]
    pub sensitivity_x: f64,
    #[serde(default = "default_sens", rename = "sensitivityY")]
    pub sensitivity_y: f64,
    #[serde(default = "default_tighten", rename = "deadZone")]
    pub dead_zone: f64,
    #[serde(default, rename = "turnAxis")]
    pub turn_axis: GyroTurnAxis,
    #[serde(default, rename = "invertX")]
    pub invert_x: bool,
    #[serde(default, rename = "invertY")]
    pub invert_y: bool,
}

impl Default for HostGyroMouse {
    fn default() -> Self {
        Self {
            enabled: false,
            configured: false,
            enable_key: default_enable_key(),
            second_key: None,
            activation: GyroActivation::Hold,
            sensitivity_x: default_sens(),
            sensitivity_y: default_sens(),
            dead_zone: default_tighten(),
            turn_axis: GyroTurnAxis::Both,
            invert_x: false,
            invert_y: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ProfileHostMappings {
    #[serde(default, rename = "profileName")]
    pub profile_name: Option<String>,
    #[serde(default)]
    pub buttons: BTreeMap<ControllerKey, HostAction>,
    #[serde(default, rename = "leftStick")]
    pub left_stick: HostStickMode,
    #[serde(default, rename = "rightStick")]
    pub right_stick: HostStickMode,
    #[serde(default, rename = "gyroMouse")]
    pub gyro_mouse: HostGyroMouse,
}

impl ProfileHostMappings {
    pub fn is_active(&self) -> bool {
        !self.buttons.is_empty()
            || self.left_stick.is_active()
            || self.right_stick.is_active()
            || self.gyro_mouse.enabled
    }

    pub fn is_empty(&self) -> bool {
        !self.is_active()
    }

    pub fn stick(&self, side: Side) -> &HostStickMode {
        match side {
            Side::Left => &self.left_stick,
            Side::Right => &self.right_stick,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HostMappingStore {
    #[serde(default)]
    pub controllers: BTreeMap<String, [ProfileHostMappings; 4]>,
}

impl HostMappingStore {
    pub fn file_path() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("OpenStation")
            .join("host_mappings.json")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize host mappings: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, &json).map_err(|e| format!("Failed to write host mappings: {e}"))?;
        fs::rename(&tmp, &path).or_else(|_| fs::write(&path, &json)).map_err(|e| {
            format!("Failed to finalize host mappings: {e}")
        })?;
        Ok(())
    }

    pub fn get(&self, uid: &str, profile: usize) -> ProfileHostMappings {
        self.controllers
            .get(uid)
            .and_then(|arr| arr.get(profile))
            .cloned()
            .unwrap_or_default()
    }

    pub fn set(&mut self, uid: &str, profile: usize, mappings: ProfileHostMappings) {
        if profile >= 4 {
            return;
        }
        let entry = self
            .controllers
            .entry(uid.to_string())
            .or_insert_with(|| [
                ProfileHostMappings::default(),
                ProfileHostMappings::default(),
                ProfileHostMappings::default(),
                ProfileHostMappings::default(),
            ]);
        entry[profile] = mappings;
    }

    pub fn clear_slot(&mut self, uid: &str, profile: usize) {
        self.set(uid, profile, ProfileHostMappings::default());
    }
}

/// Applies host-controlled stick silencing on the onboard mapping blob so games stop seeing
/// a stick when the PC is translating it to mouse/WASD/arrows/scroll.
pub fn apply_stick_host_markers(mapping: &mut MappingProfile, host: &ProfileHostMappings) {
    for side in [Side::Left, Side::Right] {
        let controlled = host.stick(side).is_active();
        let core = 109 + 7 * side.as_usize();
        let extra = 790 + 12 * side.as_usize();
        if controlled {
            mapping.bytes[core + 1] = openstation_core::profile::StickSettings::NOT_A_STICK;
            for i in 0..9 {
                mapping.bytes[extra + 1 + i] = 50;
            }
        } else if mapping.bytes[core + 1] == openstation_core::profile::StickSettings::NOT_A_STICK {
            let mut s = mapping.stick(side);
            s.is_stick = true;
            s.dead_zone = 5;
            mapping.set_stick(side, &s);
        }
    }
}

/// Jibb Smart tightening: smoothly attenuates slow angular velocities below `threshold` deg/s
/// to suppress hand tremor while keeping deliberate micro-aim responsive.
pub fn tighten(rate: f64, threshold: f64) -> f64 {
    if rate.abs() < threshold {
        rate * rate.abs() / threshold
    } else {
        rate
    }
}

/// Computes normalized stick direction & magnitude after applying a radial deadzone (0..100%).
pub fn apply_radial_deadzone(x: f64, y: f64, dead_zone_pct: f64) -> (f64, f64, f64) {
    let dz = (dead_zone_pct / 100.0).clamp(0.0, 0.95);
    let mag = (x * x + y * y).sqrt().min(1.0);
    if mag <= dz || mag <= 1e-6 {
        return (0.0, 0.0, 0.0);
    }
    let amount = (mag - dz) / (1.0 - dz).max(0.01);
    (x / mag, y / mag, amount)
}

#[derive(Debug, Clone)]
pub struct ActiveHostProfile {
    pub mappings: ProfileHostMappings,
    pub gyro_settings: GyroSettings,
    pub hw_gyro_mouse: bool,
}

impl ActiveHostProfile {
    pub fn needs_stream(&self) -> bool {
        self.mappings.is_active()
            || (!self.hw_gyro_mouse && self.gyro_settings.target == GyroTarget::Mouse)
    }
}

/// Translates live Vader 5 Pro `0xEF` reports into Windows keyboard, mouse, and scroll input
/// via Win32 `SendInput`.
pub struct HostEngine {
    active: Option<ActiveHostProfile>,
    held_buttons: BTreeSet<ControllerKey>,
    held_vks: BTreeSet<u16>,
    held_stick_vks: [BTreeSet<u16>; 2],
    held_mouse_btns: BTreeSet<MouseBtn>,
    scroll_next: BTreeMap<ControllerKey, Instant>,
    gyro_toggled: bool,
    gyro_key_was_down: bool,
    gyro_bias: [f64; 3],
    gyro_still_secs: f64,
    pointer_rem: [f64; 2],
    scroll_rem: [f64; 2],
    last_time: Option<Instant>,
}

impl Default for HostEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl HostEngine {
    pub fn new() -> Self {
        Self {
            active: None,
            held_buttons: BTreeSet::new(),
            held_vks: BTreeSet::new(),
            held_stick_vks: [BTreeSet::new(), BTreeSet::new()],
            held_mouse_btns: BTreeSet::new(),
            scroll_next: BTreeMap::new(),
            gyro_toggled: false,
            gyro_key_was_down: false,
            gyro_bias: [0.0; 3],
            gyro_still_secs: 0.0,
            pointer_rem: [0.0; 2],
            scroll_rem: [0.0; 2],
            last_time: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.needs_stream())
    }

    pub fn set_active(&mut self, profile: Option<ActiveHostProfile>) {
        self.release_all();
        self.active = profile.filter(|p| p.needs_stream());
        self.gyro_toggled = false;
        self.gyro_key_was_down = false;
        self.pointer_rem = [0.0; 2];
        self.scroll_rem = [0.0; 2];
        self.last_time = None;
    }

    pub fn release_all(&mut self) {
        let vks: Vec<u16> = self.held_vks.iter().copied().collect();
        for vk in vks {
            send_key(vk, false);
        }
        self.held_vks.clear();

        for side in 0..2 {
            let svks: Vec<u16> = self.held_stick_vks[side].iter().copied().collect();
            for vk in svks {
                send_key(vk, false);
            }
            self.held_stick_vks[side].clear();
        }

        let btns: Vec<MouseBtn> = self.held_mouse_btns.iter().copied().collect();
        for b in btns {
            send_mouse_button(b, false);
        }
        self.held_mouse_btns.clear();
        self.held_buttons.clear();
        self.scroll_next.clear();
    }

    pub fn process(&mut self, s: &InputState) {
        let Some(active) = self.active.clone() else {
            return;
        };
        let now = Instant::now();
        let dt = self
            .last_time
            .map(|prev| now.duration_since(prev).as_secs_f64().clamp(0.0, 0.05))
            .unwrap_or(0.0);
        self.last_time = Some(now);

        let mut ptr_dx = 0.0;
        let mut ptr_dy = 0.0;
        let mut scr_dx = 0.0;
        let mut scr_dy = 0.0;

        // 1. Buttons -> Keyboard / Mouse / Scroll
        for (&key, action) in &active.mappings.buttons {
            let down = is_key_down(key, s);
            let was = self.held_buttons.contains(&key);
            if down && !was {
                self.held_buttons.insert(key);
                match action {
                    HostAction::Key { vk, .. } => {
                        if self.held_vks.insert(*vk) {
                            send_key(*vk, true);
                        }
                    }
                    HostAction::MouseButton { button } => {
                        if self.held_mouse_btns.insert(*button) {
                            send_mouse_button(*button, true);
                        }
                    }
                    HostAction::Scroll { direction } => {
                        send_scroll_notch(*direction);
                        self.scroll_next
                            .insert(key, now + std::time::Duration::from_millis(260));
                    }
                }
            } else if !down && was {
                self.held_buttons.remove(&key);
                match action {
                    HostAction::Key { vk, .. } => {
                        self.held_vks.remove(vk);
                        send_key(*vk, false);
                    }
                    HostAction::MouseButton { button } => {
                        self.held_mouse_btns.remove(button);
                        send_mouse_button(*button, false);
                    }
                    HostAction::Scroll { .. } => {
                        self.scroll_next.remove(&key);
                    }
                }
            } else if down {
                if let HostAction::Scroll { direction } = action {
                    if let Some(&next_t) = self.scroll_next.get(&key) {
                        if now >= next_t {
                            send_scroll_notch(*direction);
                            self.scroll_next
                                .insert(key, now + std::time::Duration::from_millis(40));
                        }
                    }
                }
            }
        }

        // 2. Sticks -> Mouse / WASD / Arrows / Scroll
        for (idx, side) in [Side::Left, Side::Right].into_iter().enumerate() {
            let mode = active.mappings.stick(side);
            let raw = if side == Side::Left {
                s.left_stick
            } else {
                s.right_stick
            };
            match mode {
                HostStickMode::Off => {
                    if !self.held_stick_vks[idx].is_empty() {
                        let prev: Vec<u16> = self.held_stick_vks[idx].iter().copied().collect();
                        for vk in prev {
                            send_key(vk, false);
                        }
                        self.held_stick_vks[idx].clear();
                    }
                }
                HostStickMode::Mouse { speed, dead_zone } => {
                    let (dx, dy, amount) = apply_radial_deadzone(raw[0], raw[1], *dead_zone);
                    let pps = (speed.clamp(1.0, 100.0) / 100.0) * 2600.0 * amount * amount;
                    ptr_dx += dx * pps * dt;
                    ptr_dy += -dy * pps * dt;
                }
                HostStickMode::Scroll { speed, dead_zone } => {
                    let (dx, dy, amount) = apply_radial_deadzone(raw[0], raw[1], *dead_zone);
                    let pps = (speed.clamp(1.0, 100.0) / 100.0) * 1600.0 * amount * amount;
                    scr_dx += dx * pps * dt;
                    scr_dy += dy * pps * dt;
                }
                HostStickMode::Wasd { dead_zone } | HostStickMode::Arrows { dead_zone } => {
                    let (vk_up, vk_down, vk_left, vk_right) =
                        if matches!(mode, HostStickMode::Wasd { .. }) {
                            (0x57u16, 0x53u16, 0x41u16, 0x44u16) // W, S, A, D
                        } else {
                            (0x26u16, 0x28u16, 0x25u16, 0x27u16) // Up, Down, Left, Right
                        };
                    let (dx, dy, amount) = apply_radial_deadzone(raw[0], raw[1], *dead_zone);
                    let mut want = BTreeSet::new();
                    if amount > 0.0 {
                        let t = 0.38;
                        if dy > t {
                            want.insert(vk_up);
                        }
                        if dy < -t {
                            want.insert(vk_down);
                        }
                        if dx < -t {
                            want.insert(vk_left);
                        }
                        if dx > t {
                            want.insert(vk_right);
                        }
                    }
                    let had = &self.held_stick_vks[idx];
                    for &vk in had.difference(&want) {
                        send_key(vk, false);
                    }
                    for &vk in want.difference(had) {
                        send_key(vk, true);
                    }
                    self.held_stick_vks[idx] = want;
                }
            }
        }

        // 3. Gyro -> Mouse (bias auto-learning + Jibb Smart tightening)
        self.learn_gyro_bias(s.gyro, dt);
        let gyro_active = !active.hw_gyro_mouse
            && (active.mappings.gyro_mouse.enabled
                || active.gyro_settings.target == GyroTarget::Mouse);
        if gyro_active {
            let hm = &active.mappings.gyro_mouse;
            let on = match hm.enable_key {
                None => true,
                Some(primary) => {
                    let p_down = is_key_down(primary, s);
                    let s_down = hm.second_key.is_some_and(|k| is_key_down(k, s));
                    let result = if hm.activation == GyroActivation::Hold {
                        p_down || s_down
                    } else {
                        if p_down && !self.gyro_key_was_down {
                            self.gyro_toggled = !self.gyro_toggled;
                        }
                        self.gyro_toggled
                    };
                    self.gyro_key_was_down = p_down;
                    result
                }
            };
            if on {
                let rx = s.gyro[0] - self.gyro_bias[0];
                let ry = s.gyro[1] - self.gyro_bias[1];
                let rz = s.gyro[2] - self.gyro_bias[2];

                let yaw = if hm.turn_axis == GyroTurnAxis::Roll {
                    0.0
                } else {
                    -rz
                };
                let roll = if hm.turn_axis == GyroTurnAxis::Yaw {
                    0.0
                } else {
                    ry
                };

                let threshold = hm.dead_zone.clamp(0.0, 20.0);
                let raw_right = yaw + roll;
                let raw_up = -rx;
                let right = if threshold > 0.0 {
                    tighten(raw_right, threshold)
                } else {
                    raw_right
                };
                let up = if threshold > 0.0 {
                    tighten(raw_up, threshold)
                } else {
                    raw_up
                };

                let px_per_deg_x = (hm.sensitivity_x.clamp(1.0, 100.0) / 100.0) * 30.0;
                let px_per_deg_y = (hm.sensitivity_y.clamp(1.0, 100.0) / 100.0) * 30.0;
                let out_x = if hm.invert_x { -right } else { right };
                let out_y = if hm.invert_y { -up } else { up };
                ptr_dx += out_x * px_per_deg_x * dt;
                ptr_dy += out_y * px_per_deg_y * dt;
            }
        }

        // Flush fractional pointer accumulation
        self.pointer_rem[0] += ptr_dx;
        self.pointer_rem[1] += ptr_dy;
        let mdx = self.pointer_rem[0].trunc() as i32;
        let mdy = self.pointer_rem[1].trunc() as i32;
        if mdx != 0 || mdy != 0 {
            self.pointer_rem[0] -= mdx as f64;
            self.pointer_rem[1] -= mdy as f64;
            send_mouse_move(mdx, mdy);
        }

        // Flush fractional scroll accumulation (120 units = 1 wheel notch)
        self.scroll_rem[0] += scr_dx;
        self.scroll_rem[1] += scr_dy;
        let sdx = self.scroll_rem[0].trunc() as i32;
        let sdy = self.scroll_rem[1].trunc() as i32;
        if sdx != 0 || sdy != 0 {
            self.scroll_rem[0] -= sdx as f64;
            self.scroll_rem[1] -= sdy as f64;
            send_scroll_delta(sdx, sdy);
        }
    }

    fn learn_gyro_bias(&mut self, rate: [f64; 3], dt: f64) {
        let dx = rate[0] - self.gyro_bias[0];
        let dy = rate[1] - self.gyro_bias[1];
        let dz = rate[2] - self.gyro_bias[2];
        let max_d = dx.abs().max(dy.abs()).max(dz.abs());
        if max_d < 2.5 {
            self.gyro_still_secs += dt;
        } else {
            self.gyro_still_secs = 0.0;
        }
        if self.gyro_still_secs > 0.5 {
            let alpha = (dt * 2.0).min(1.0);
            self.gyro_bias[0] += dx * alpha;
            self.gyro_bias[1] += dy * alpha;
            self.gyro_bias[2] += dz * alpha;
        }
    }
}

fn is_key_down(key: ControllerKey, s: &InputState) -> bool {
    match key {
        ControllerKey::Lt => s.left_trigger > 0.3 || s.buttons.contains(&ControllerKey::Lt),
        ControllerKey::Rt => s.right_trigger > 0.3 || s.buttons.contains(&ControllerKey::Rt),
        other => s.buttons.contains(&other),
    }
}

fn is_extended_vk(vk: u16) -> bool {
    matches!(
        vk,
        0x21..=0x28 // PageUp, PageDown, End, Home, Left, Up, Right, Down
            | 0x2D  // Insert
            | 0x2E  // Delete
            | 0x5B  // LWin
            | 0x5C  // RWin
            | 0x6F  // Divide
            | 0xA3  // RCtrl
            | 0xA5  // RAlt
    )
}

#[cfg(windows)]
fn send_key(vk: u16, down: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VIRTUAL_KEY,
    };

    unsafe {
        let scan = MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16;
        let mut flags = windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0);
        if is_extended_vk(vk) {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
fn send_key(_vk: u16, _down: bool) {}

#[cfg(windows)]
fn send_mouse_button(button: MouseBtn, down: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    };

    let (flags, data) = match (button, down) {
        (MouseBtn::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0u32),
        (MouseBtn::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
        (MouseBtn::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
        (MouseBtn::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
        (MouseBtn::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
        (MouseBtn::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
        (MouseBtn::Back, true) => (MOUSEEVENTF_XDOWN, 0x0001),
        (MouseBtn::Back, false) => (MOUSEEVENTF_XUP, 0x0001),
        (MouseBtn::Forward, true) => (MOUSEEVENTF_XDOWN, 0x0002),
        (MouseBtn::Forward, false) => (MOUSEEVENTF_XUP, 0x0002),
    };
    unsafe {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: data,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
fn send_mouse_button(_button: MouseBtn, _down: bool) {}

#[cfg(windows)]
fn send_mouse_move(dx: i32, dy: i32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT,
    };

    unsafe {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
fn send_mouse_move(_dx: i32, _dy: i32) {}

#[cfg(windows)]
fn send_scroll_notch(dir: ScrollDir) {
    let (dx, dy) = match dir {
        ScrollDir::Up => (0, 120),
        ScrollDir::Down => (0, -120),
        ScrollDir::Left => (-120, 0),
        ScrollDir::Right => (120, 0),
    };
    send_scroll_delta(dx, dy);
}

#[cfg(not(windows))]
fn send_scroll_notch(_dir: ScrollDir) {}

#[cfg(windows)]
fn send_scroll_delta(dx: i32, dy: i32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_WHEEL, MOUSEINPUT,
    };

    let mut inputs = Vec::with_capacity(2);
    if dy != 0 {
        inputs.push(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: dy as u32,
                    dwFlags: MOUSEEVENTF_WHEEL,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    if dx != 0 {
        inputs.push(INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: dx as u32,
                    dwFlags: MOUSEEVENTF_HWHEEL,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    if !inputs.is_empty() {
        unsafe {
            SendInput(&inputs, size_of::<INPUT>() as i32);
        }
    }
}

#[cfg(not(windows))]
fn send_scroll_delta(_dx: i32, _dy: i32) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_mapping_store_round_trip() {
        let mut store = HostMappingStore::default();
        let mut profile = ProfileHostMappings::default();
        profile.buttons.insert(
            ControllerKey::M1,
            HostAction::Key {
                vk: 0x20,
                label: "Space".to_string(),
            },
        );
        profile.left_stick = HostStickMode::Wasd { dead_zone: 15.0 };
        profile.gyro_mouse = HostGyroMouse {
            enabled: true,
            configured: true,
            enable_key: Some(ControllerKey::Lt),
            second_key: Some(ControllerKey::Lm),
            activation: GyroActivation::Hold,
            sensitivity_x: 55.0,
            sensitivity_y: 42.0,
            dead_zone: 2.5,
            turn_axis: GyroTurnAxis::Yaw,
            invert_x: false,
            invert_y: true,
        };
        store.set("uid-123", 1, profile.clone());
        let json = serde_json::to_string(&store).unwrap();
        let parsed: HostMappingStore = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.get("uid-123", 1), profile);
        assert!(!parsed.get("uid-123", 0).is_active());
    }

    #[test]
    fn tightening_and_deadzone_math() {
        assert!((tighten(0.0, 3.0) - 0.0).abs() < 1e-9);
        assert!((tighten(1.5, 3.0) - 0.75).abs() < 1e-9);
        assert!((tighten(-1.5, 3.0) - (-0.75)).abs() < 1e-9);
        assert!((tighten(5.0, 3.0) - 5.0).abs() < 1e-9);

        let (_, _, amt0) = apply_radial_deadzone(0.05, 0.05, 10.0);
        assert_eq!(amt0, 0.0);
        let (dx, dy, amt1) = apply_radial_deadzone(0.55, 0.0, 10.0);
        assert!((dx - 1.0).abs() < 1e-6);
        assert!(dy.abs() < 1e-6);
        assert!((amt1 - 0.5).abs() < 1e-6);
    }
}
