use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tauri::{image::Image, Manager, State};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\GyroFlip";

#[cfg(has_payload)]
const PAYLOAD_APP: &[u8] = include_bytes!("../payload/GyroFlip.exe");
#[cfg(not(has_payload))]
const PAYLOAD_APP: &[u8] = &[];

#[cfg(has_payload)]
const PAYLOAD_SERVICE: &[u8] = include_bytes!("../payload/GyroFlipService.exe");
#[cfg(not(has_payload))]
const PAYLOAD_SERVICE: &[u8] = &[];

#[cfg(has_payload)]
const PAYLOAD_VIGEM: &[u8] = include_bytes!("../payload/ViGEmBusSetup_x64.msi");
#[cfg(not(has_payload))]
const PAYLOAD_VIGEM: &[u8] = &[];

#[cfg(has_payload)]
const PAYLOAD_HIDHIDE: &[u8] = include_bytes!("../payload/HidHide_x64.exe");
#[cfg(not(has_payload))]
const PAYLOAD_HIDHIDE: &[u8] = &[];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstalledDriversRecord {
    pub vigem_installed_by_gyroflip: bool,
    pub hidhide_installed_by_gyroflip: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupCheckInfo {
    pub is_uninstall_mode: bool,
    pub install_dir: String,
    pub vigem_detected: bool,
    pub hidhide_detected: bool,
    pub installed_drivers: InstalledDriversRecord,
    pub has_embedded_payload: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupProgress {
    pub step: String, // "check" | "drivers" | "install" | "done" | "error"
    pub progress: f32,
    pub message: String,
    pub finished: bool,
    pub error: Option<String>,
}

struct SetupState {
    progress: Arc<Mutex<SetupProgress>>,
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn default_install_dir() -> PathBuf {
    let pf = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    pf.join("GyroFlip")
}

fn is_uninstall_mode() -> bool {
    if std::env::args().any(|a| a.eq_ignore_ascii_case("--uninstall")) {
        return true;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(name) = exe.file_name().and_then(|n| n.to_str()) {
            return name.to_ascii_lowercase().contains("uninstall");
        }
    }
    false
}

fn detect_vigem() -> bool {
    vigem_client::Client::connect().is_ok()
}

fn locate_hidhide_cli() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files\Nefarius Software Solutions\HidHide\x64\HidHideCLI.exe",
        r"C:\Program Files\Nefarius Software Solutions\HidHide\HidHideCLI.exe",
        r"C:\Program Files (x86)\Nefarius Software Solutions\HidHide\x64\HidHideCLI.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn read_installed_drivers_record(install_dir: &Path) -> InstalledDriversRecord {
    let p = install_dir.join("installed_drivers.json");
    if let Ok(bytes) = fs::read(p) {
        if let Ok(rec) = serde_json::from_slice::<InstalledDriversRecord>(&bytes) {
            return rec;
        }
    }
    InstalledDriversRecord::default()
}

#[tauri::command]
fn get_setup_info() -> SetupCheckInfo {
    let install_dir = default_install_dir();
    let rec = read_installed_drivers_record(&install_dir);
    SetupCheckInfo {
        is_uninstall_mode: is_uninstall_mode(),
        install_dir: install_dir.to_string_lossy().into_owned(),
        vigem_detected: detect_vigem(),
        hidhide_detected: locate_hidhide_cli().is_some(),
        installed_drivers: rec,
        has_embedded_payload: !PAYLOAD_APP.is_empty(),
    }
}

#[tauri::command]
fn get_progress(state: State<'_, SetupState>) -> SetupProgress {
    state.progress.lock().clone()
}

fn set_reg_sz(hkey: HKEY, name: &str, value: &str) {
    unsafe {
        let wname = to_wide_null(name);
        let wval = to_wide_null(value);
        let bytes = std::slice::from_raw_parts(wval.as_ptr() as *const u8, wval.len() * 2);
        let _ = RegSetValueExW(hkey, PCWSTR(wname.as_ptr()), 0, REG_SZ, Some(bytes));
    }
}

fn set_reg_dword(hkey: HKEY, name: &str, value: u32) {
    unsafe {
        let wname = to_wide_null(name);
        let bytes = value.to_le_bytes();
        let _ = RegSetValueExW(hkey, PCWSTR(wname.as_ptr()), 0, REG_DWORD, Some(&bytes));
    }
}

fn register_uninstall_entry(install_dir: &Path) {
    unsafe {
        let subkey = to_wide_null(UNINSTALL_KEY);
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_ok()
        {
            let uninst = install_dir.join("GyroFlip-Uninstall.exe");
            let app_exe = install_dir.join("GyroFlip.exe");
            set_reg_sz(hkey, "DisplayName", "GyroFlip");
            set_reg_sz(hkey, "DisplayVersion", "0.1.0");
            set_reg_sz(hkey, "Publisher", "GyroFlip");
            set_reg_sz(hkey, "InstallLocation", &install_dir.to_string_lossy());
            set_reg_sz(hkey, "DisplayIcon", &app_exe.to_string_lossy());
            set_reg_sz(
                hkey,
                "UninstallString",
                &format!("\"{}\" --uninstall", uninst.display()),
            );
            set_reg_dword(hkey, "NoModify", 1);
            set_reg_dword(hkey, "NoRepair", 1);
            let _ = RegCloseKey(hkey);
        }
    }
}

fn set_autostart(app_exe: &Path, enable: bool) {
    // Clean up legacy HKCU Run value
    unsafe {
        let subkey = to_wide_null(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let val_name = to_wide_null("GyroFlip");
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_WRITE, &mut hkey).is_ok()
        {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
    if enable {
        let tr = format!("\"{}\" --minimized", app_exe.display());
        let _ = Command::new("schtasks.exe")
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
            .output();
    } else {
        let _ = Command::new("schtasks.exe")
            .args(["/Delete", "/TN", "GyroFlip", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

fn create_start_menu_shortcut(app_exe: &Path) {
    let programs = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join(r"Microsoft\Windows\Start Menu\Programs");
    let lnk = programs.join("GyroFlip.lnk");
    let ps_cmd = format!(
        "$s=(New-Object -COM WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        lnk.display(),
        app_exe.display(),
        app_exe.parent().unwrap_or(Path::new(".")).display()
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

fn remove_hidhide_desktop_shortcuts() {
    let dirs = [
        std::env::var_os("PUBLIC").map(|p| PathBuf::from(p).join("Desktop")),
        std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop")),
    ];
    for dir in dirs.into_iter().flatten() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if name.to_ascii_lowercase().contains("hidhide")
                        && name.to_ascii_lowercase().ends_with(".lnk")
                    {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }
    }
}

#[tauri::command]
fn start_install(
    state: State<'_, SetupState>,
    launch_after: bool,
    start_with_windows: bool,
) {
    let progress = state.progress.clone();
    std::thread::spawn(move || {
        let update = |step: &str, pct: f32, msg: &str| {
            let mut p = progress.lock();
            p.step = step.to_string();
            p.progress = pct;
            p.message = msg.to_string();
        };

        let fail = |msg: String| {
            let mut p = progress.lock();
            p.step = "error".to_string();
            p.finished = true;
            p.error = Some(msg.clone());
            p.message = msg;
        };

        if PAYLOAD_APP.is_empty() {
            fail("Installer payload not embedded. Build with build.ps1 first.".to_string());
            return;
        }

        let install_dir = default_install_dir();
        let temp_dir = std::env::temp_dir().join("GyroFlipSetup");
        let _ = fs::create_dir_all(&temp_dir);

        // Step 1: Prerequisite Drivers
        update("drivers", 0.15, "Checking driver prerequisites...");
        let mut record = InstalledDriversRecord::default();

        if !detect_vigem() {
            update("drivers", 0.25, "Installing ViGEmBus driver silently...");
            let is_exe = PAYLOAD_VIGEM.starts_with(b"MZ");
            let status = if is_exe {
                let exe_path = temp_dir.join("ViGEmBusSetup_x64.exe");
                if let Err(e) = fs::write(&exe_path, PAYLOAD_VIGEM) {
                    fail(format!("Failed to extract ViGEmBus installer: {e}"));
                    return;
                }
                let s = Command::new(&exe_path)
                    .args(["/exenoui", "/qn", "/norestart"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
                match s {
                    Ok(res) if res.success() || res.code() == Some(3010) => Ok(res),
                    _ => {
                        // Fallback to interactive/repair UI if silent install was suspended (1604) or blocked
                        update("drivers", 0.30, "Continuing ViGEmBus setup in interactive mode...");
                        Command::new(&exe_path).status()
                    }
                }
            } else {
                let msi_path = temp_dir.join("ViGEmBusSetup_x64.msi");
                if let Err(e) = fs::write(&msi_path, PAYLOAD_VIGEM) {
                    fail(format!("Failed to extract ViGEmBus installer: {e}"));
                    return;
                }
                let s = Command::new("msiexec.exe")
                    .args(["/i", &msi_path.to_string_lossy(), "/qn", "/norestart"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
                match s {
                    Ok(res) if res.success() || res.code() == Some(3010) => Ok(res),
                    _ => {
                        update("drivers", 0.30, "Continuing ViGEmBus setup in interactive mode...");
                        Command::new("msiexec.exe")
                            .args(["/i", &msi_path.to_string_lossy()])
                            .status()
                    }
                }
            };
            match status {
                Ok(s) if s.success() || s.code() == Some(3010) => {
                    record.vigem_installed_by_gyroflip = true;
                }
                Ok(s) => {
                    fail(format!("ViGEmBus installer exited with code {:?}", s.code()));
                    return;
                }
                Err(e) => {
                    fail(format!("Failed to launch ViGEmBus installer: {e}"));
                    return;
                }
            }
        }

        if locate_hidhide_cli().is_none() {
            update("drivers", 0.45, "Installing HidHide driver silently...");
            let hh_path = temp_dir.join("HidHide_x64.exe");
            if let Err(e) = fs::write(&hh_path, PAYLOAD_HIDHIDE) {
                fail(format!("Failed to extract HidHide installer: {e}"));
                return;
            }
            let status = Command::new(&hh_path)
                .args(["/exenoui", "/qn", "/norestart"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            match status {
                Ok(s) if s.success() || s.code() == Some(3010) => {
                    record.hidhide_installed_by_gyroflip = true;
                    remove_hidhide_desktop_shortcuts();
                }
                Ok(s) => {
                    fail(format!("HidHide installer exited with code {:?}", s.code()));
                    return;
                }
                Err(e) => {
                    fail(format!("Failed to launch HidHide installer: {e}"));
                    return;
                }
            }
        }

        // Step 2: Install Application & Background Service Files
        update("install", 0.65, "Stopping any running GyroFlip instance...");
        let _ = Command::new("schtasks.exe")
            .args(["/End", "/TN", "GyroFlipBackground"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("schtasks.exe")
            .args(["/Delete", "/TN", "GyroFlipBackground", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("sc.exe")
            .args(["stop", "GyroFlipService"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("sc.exe")
            .args(["delete", "GyroFlipService"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/IM", "GyroFlipService.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/IM", "GyroFlip.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        std::thread::sleep(std::time::Duration::from_millis(500));

        update("install", 0.75, "Copying GyroFlip files & background engine...");
        if let Err(e) = fs::create_dir_all(&install_dir) {
            fail(format!("Failed to create {}: {e}", install_dir.display()));
            return;
        }

        let app_exe = install_dir.join("GyroFlip.exe");
        if let Err(e) = fs::write(&app_exe, PAYLOAD_APP) {
            fail(format!("Failed to write GyroFlip.exe: {e}"));
            return;
        }

        let svc_exe = install_dir.join("GyroFlipService.exe");
        if let Err(e) = fs::write(&svc_exe, PAYLOAD_SERVICE) {
            fail(format!("Failed to write GyroFlipService.exe: {e}"));
            return;
        }

        update("install", 0.82, "Registering & starting GyroFlip background engine...");
        let tr_arg = format!("\"{}\"", svc_exe.display());
        let _ = Command::new("schtasks.exe")
            .args([
                "/Create",
                "/TN",
                "GyroFlipBackground",
                "/TR",
                &tr_arg,
                "/SC",
                "ONLOGON",
                "/RL",
                "HIGHEST",
                "/IT",
                "/F",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        // Spawn directly in the current interactive desktop session (never Session 0)
        if let Err(e) = Command::new(&svc_exe)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            fail(format!("Failed to launch GyroFlipService.exe: {e}"));
            return;
        }

        if record.vigem_installed_by_gyroflip || record.hidhide_installed_by_gyroflip {
            let now_s = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let uptime_s =
                unsafe { windows::Win32::System::SystemInformation::GetTickCount64() / 1000 };
            let boot_epoch_s = now_s.saturating_sub(uptime_s);
            let _ = fs::write(
                install_dir.join("install_boot_marker.txt"),
                boot_epoch_s.to_string(),
            );
        }

        if let Ok(self_exe) = std::env::current_exe() {
            let uninst_exe = install_dir.join("GyroFlip-Uninstall.exe");
            let _ = fs::copy(self_exe, uninst_exe);
        }

        if let Ok(rec_json) = serde_json::to_string_pretty(&record) {
            let _ = fs::write(install_dir.join("installed_drivers.json"), rec_json);
        }

        update("install", 0.88, "Registering Windows uninstall metadata & shortcuts...");
        register_uninstall_entry(&install_dir);
        create_start_menu_shortcut(&app_exe);
        set_autostart(&app_exe, start_with_windows);

        let _ = fs::remove_dir_all(&temp_dir);

        let mut p = progress.lock();
        p.step = "done".to_string();
        p.progress = 1.0;
        p.finished = true;
        p.message = "GyroFlip installed successfully.".to_string();
    });
}

fn find_uninstall_string(display_name_substr: &str) -> Option<String> {
    unsafe {
        let base = to_wide_null(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall");
        let mut h_base = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(base.as_ptr()), 0, KEY_READ, &mut h_base)
            .is_err()
        {
            return None;
        }

        let mut idx = 0u32;
        let mut name_buf = [0u16; 256];
        let mut found: Option<String> = None;

        loop {
            let mut name_len = name_buf.len() as u32;
            if RegEnumKeyExW(
                h_base,
                idx,
                windows::core::PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            idx += 1;

            let mut h_sub = HKEY::default();
            if RegOpenKeyExW(
                h_base,
                PCWSTR(name_buf.as_ptr()),
                0,
                KEY_READ,
                &mut h_sub,
            )
            .is_ok()
            {
                let disp = read_reg_sz(h_sub, "DisplayName").unwrap_or_default();
                if disp.to_ascii_lowercase().contains(&display_name_substr.to_ascii_lowercase()) {
                    if let Some(uninst) = read_reg_sz(h_sub, "UninstallString") {
                        found = Some(uninst);
                        let _ = RegCloseKey(h_sub);
                        break;
                    }
                }
                let _ = RegCloseKey(h_sub);
            }
        }

        let _ = RegCloseKey(h_base);
        found
    }
}

fn read_reg_sz(hkey: HKEY, name: &str) -> Option<String> {
    unsafe {
        let wname = to_wide_null(name);
        let mut buf = [0u16; 512];
        let mut byte_len = (buf.len() * 2) as u32;
        if RegQueryValueExW(
            hkey,
            PCWSTR(wname.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut byte_len),
        )
        .is_ok()
        {
            let char_len = (byte_len as usize) / 2;
            let s = String::from_utf16_lossy(&buf[..char_len]);
            Some(s.trim_end_matches('\0').to_string())
        } else {
            None
        }
    }
}

fn run_silent_uninstall_cmd(uninstall_str: &str) {
    let lower = uninstall_str.to_ascii_lowercase();
    if lower.contains("msiexec") {
        // Extract {GUID} if present and run msiexec /x {GUID} /qn /norestart
        if let (Some(start), Some(end)) = (uninstall_str.find('{'), uninstall_str.find('}')) {
            let guid = &uninstall_str[start..=end];
            let _ = Command::new("msiexec.exe")
                .args(["/x", guid, "/qn", "/norestart"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
    } else {
        let exe = uninstall_str.trim().trim_matches('"');
        let _ = Command::new(exe)
            .args(["/S", "/v/qn"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

#[tauri::command]
fn start_uninstall(state: State<'_, SetupState>) {
    let progress = state.progress.clone();
    std::thread::spawn(move || {
        let update = |step: &str, pct: f32, msg: &str| {
            let mut p = progress.lock();
            p.step = step.to_string();
            p.progress = pct;
            p.message = msg.to_string();
        };

        let install_dir = default_install_dir();
        let rec = read_installed_drivers_record(&install_dir);

        // 1. Gracefully terminate GyroFlip & Background Service
        update("install", 0.2, "Stopping GyroFlip service...");
        let _ = Command::new("schtasks.exe")
            .args(["/End", "/TN", "GyroFlipBackground"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("schtasks.exe")
            .args(["/Delete", "/TN", "GyroFlipBackground", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("sc.exe")
            .args(["stop", "GyroFlipService"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("sc.exe")
            .args(["delete", "GyroFlipService"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("taskkill.exe")
            .args(["/IM", "GyroFlip.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/IM", "GyroFlip.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/IM", "GyroFlipService.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();

        // 2. Restore HidHide cloak and clear device/app rules
        update("drivers", 0.4, "Restoring physical Vader 5 Pro via HidHide...");
        if let Some(cli) = locate_hidhide_cli() {
            let _ = Command::new(&cli)
                .args(["--cloak-off"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            if let Ok(out) = Command::new(&cli)
                .args(["--dev-list"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Some(rest) = line.trim().strip_prefix("--dev-hide ") {
                        let inst = rest.trim().trim_matches('"');
                        if !inst.is_empty() {
                            let _ = Command::new(&cli)
                                .args(["--dev-unhide", inst])
                                .creation_flags(CREATE_NO_WINDOW)
                                .status();
                        }
                    }
                }
            }
            let app_exe = install_dir.join("GyroFlip.exe");
            let svc_exe = install_dir.join("GyroFlipService.exe");
            let _ = Command::new(&cli)
                .args(["--app-unreg", &app_exe.to_string_lossy()])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            let _ = Command::new(&cli)
                .args(["--app-unreg", &svc_exe.to_string_lossy()])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }

        // 3. Uninstall drivers ONLY if GyroFlip installed them
        if rec.hidhide_installed_by_gyroflip {
            update("drivers", 0.55, "Uninstalling HidHide (installed by GyroFlip)...");
            if let Some(cmd) = find_uninstall_string("HidHide") {
                run_silent_uninstall_cmd(&cmd);
            }
        }
        if rec.vigem_installed_by_gyroflip {
            update("drivers", 0.70, "Uninstalling ViGEmBus (installed by GyroFlip)...");
            if let Some(cmd) = find_uninstall_string("ViGEm Bus") {
                run_silent_uninstall_cmd(&cmd);
            }
        }

        // 4. Clean registry, shortcuts, %APPDATA%\GyroFlip, and install_dir
        update("install", 0.85, "Removing registry keys, shortcuts, and app data...");
        set_autostart(&install_dir.join("GyroFlip.exe"), false);
        unsafe {
            let subkey = to_wide_null(UNINSTALL_KEY);
            let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(subkey.as_ptr()));
        }

        let programs = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
            .join(r"Microsoft\Windows\Start Menu\Programs\GyroFlip.lnk");
        let _ = fs::remove_file(programs);

        if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
            let _ = fs::remove_dir_all(appdata.join("GyroFlip"));
        }
        if let Some(pd) = std::env::var_os("ProgramData").map(PathBuf::from) {
            let _ = fs::remove_dir_all(pd.join("GyroFlip"));
        }

        let _ = fs::remove_file(install_dir.join("GyroFlip.exe"));
        let _ = fs::remove_file(install_dir.join("GyroFlipService.exe"));
        let _ = fs::remove_file(install_dir.join("install_boot_marker.txt"));
        let _ = fs::remove_file(install_dir.join("installed_drivers.json"));

        // Schedule self-deletion of install_dir after uninstaller exits
        let cleanup_cmd = format!(
            "timeout /t 2 /nobreak >nul & rmdir /s /q \"{}\"",
            install_dir.display()
        );
        let _ = Command::new("cmd.exe")
            .args(["/C", &cleanup_cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();

        let mut p = progress.lock();
        p.step = "done".to_string();
        p.progress = 1.0;
        p.finished = true;
        p.message = "GyroFlip has been completely uninstalled.".to_string();
    });
}

fn ensure_elevated() -> bool {
    unsafe {
        if IsUserAnAdmin().as_bool() {
            return true;
        }
        if let Ok(exe) = std::env::current_exe() {
            let w_verb = to_wide_null("runas");
            let w_file = to_wide_null(&exe.to_string_lossy());
            let args: String = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
            let w_args = to_wide_null(&args);
            let res = ShellExecuteW(
                None,
                PCWSTR(w_verb.as_ptr()),
                PCWSTR(w_file.as_ptr()),
                if args.is_empty() {
                    PCWSTR::null()
                } else {
                    PCWSTR(w_args.as_ptr())
                },
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
            if res.0 as isize > 32 {
                return false;
            }
        }
        true
    }
}

#[tauri::command]
fn launch_installed_app() {
    let app_exe = default_install_dir().join("GyroFlip.exe");
    if app_exe.exists() {
        let _ = Command::new(app_exe).spawn();
    }
}

#[tauri::command]
fn reboot_now() {
    let _ = Command::new("shutdown.exe")
        .args(["/r", "/t", "2"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn run() {
    if !ensure_elevated() {
        return;
    }

    let progress = Arc::new(Mutex::new(SetupProgress {
        step: "check".to_string(),
        progress: 0.0,
        message: "Ready".to_string(),
        finished: false,
        error: None,
    }));

    tauri::Builder::default()
        .manage(SetupState { progress })
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                if let Ok(icon) = Image::from_bytes(include_bytes!("../icons/icon.png")) {
                    let _ = win.set_icon(icon);
                }
                if let Ok(hwnd) = win.hwnd() {
                    unsafe {
                        let dark: i32 = 1;
                        let _ = DwmSetWindowAttribute(
                            windows::Win32::Foundation::HWND(hwnd.0),
                            DWMWA_USE_IMMERSIVE_DARK_MODE,
                            &dark as *const i32 as *const _,
                            std::mem::size_of::<i32>() as u32,
                        );
                        // DWMWA_COLOR_NONE (0xFFFFFFFE) removes the 1px white DWM border on Windows 11
                        let no_border: u32 = 0xFFFF_FFFE;
                        let _ = DwmSetWindowAttribute(
                            windows::Win32::Foundation::HWND(hwnd.0),
                            DWMWA_BORDER_COLOR,
                            &no_border as *const u32 as *const _,
                            std::mem::size_of::<u32>() as u32,
                        );
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_setup_info,
            get_progress,
            start_install,
            start_uninstall,
            launch_installed_app,
            reboot_now,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GyroFlip Setup");
}
