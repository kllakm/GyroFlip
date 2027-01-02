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
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    KEY_READ, KEY_WRITE, REG_DWORD, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE,
};
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\OpenStation";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "OpenStation";

#[cfg(has_payload)]
const PAYLOAD_APP: &[u8] = include_bytes!("../payload/OpenStation.exe");
#[cfg(not(has_payload))]
const PAYLOAD_APP: &[u8] = &[];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupCheckInfo {
    pub is_uninstall_mode: bool,
    pub install_dir: String,
    pub version: String,
    pub has_embedded_payload: bool,
    pub installed_version: Option<String>,
    pub is_existing_install: bool,
    pub autostart_enabled: bool,
    pub desktop_shortcut_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupProgress {
    pub step: String, // "ready" | "install" | "done" | "error"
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
    pf.join("OpenStation")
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

#[tauri::command]
fn get_setup_info() -> SetupCheckInfo {
    let install_dir = default_install_dir();
    let installed_version = read_reg_sz(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, "DisplayVersion");
    let is_existing_install =
        installed_version.is_some() || install_dir.join("OpenStation.exe").exists();
    let autostart_enabled = read_reg_sz(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE).is_some();
    let desktop_shortcut_exists = desktop_shortcut_path().exists();

    SetupCheckInfo {
        is_uninstall_mode: is_uninstall_mode(),
        install_dir: install_dir.to_string_lossy().into_owned(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        has_embedded_payload: !PAYLOAD_APP.is_empty(),
        installed_version,
        is_existing_install,
        autostart_enabled,
        desktop_shortcut_exists,
    }
}

#[tauri::command]
fn get_progress(state: State<'_, SetupState>) -> SetupProgress {
    state.progress.lock().clone()
}

fn read_reg_sz(root: HKEY, subkey: &str, name: &str) -> Option<String> {
    unsafe {
        let wsubkey = to_wide_null(subkey);
        let wname = to_wide_null(name);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(wsubkey.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }

        let mut val_type = REG_VALUE_TYPE::default();
        let mut cb_data: u32 = 0;
        let query_len = RegQueryValueExW(
            hkey,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut cb_data),
        );
        if query_len.is_err() || cb_data == 0 || (val_type != REG_SZ && val_type != REG_EXPAND_SZ) {
            let _ = RegCloseKey(hkey);
            return None;
        }

        let mut buf = vec![0u16; (cb_data as usize + 1) / 2];
        let mut actual_bytes = (buf.len() * 2) as u32;
        let query_data = RegQueryValueExW(
            hkey,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut actual_bytes),
        );
        let _ = RegCloseKey(hkey);
        if query_data.is_err() {
            return None;
        }

        let u16_len = (actual_bytes as usize / 2).min(buf.len());
        let slice = &buf[..u16_len];
        let trimmed_len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        let s = String::from_utf16_lossy(&slice[..trimmed_len])
            .trim()
            .to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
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
            let uninst = install_dir.join("OpenStation-Uninstall.exe");
            let app_exe = install_dir.join("OpenStation.exe");
            set_reg_sz(hkey, "DisplayName", "OpenStation for Vader 5 Pro");
            set_reg_sz(hkey, "DisplayVersion", env!("CARGO_PKG_VERSION"));
            set_reg_sz(hkey, "Publisher", "OpenStation");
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
    unsafe {
        let subkey = to_wide_null(RUN_KEY);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_WRITE, &mut hkey).is_ok()
        {
            if enable {
                let cmd = format!("\"{}\" --minimized", app_exe.display());
                set_reg_sz(hkey, RUN_VALUE, &cmd);
            } else {
                let val_name = to_wide_null(RUN_VALUE);
                let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            }
            let _ = RegCloseKey(hkey);
        }
    }
}

fn create_shortcut(lnk_path: &Path, target: &Path) {
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let ps_cmd = format!(
        "$s=(New-Object -COM WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        lnk_path.display().to_string().replace('\'', "''"),
        target.display().to_string().replace('\'', "''"),
        target.parent().unwrap_or(Path::new(".")).display().to_string().replace('\'', "''")
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

fn start_menu_shortcut_path() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join(r"Microsoft\Windows\Start Menu\Programs\OpenStation.lnk")
}

fn desktop_shortcut_path() -> PathBuf {
    std::env::var_os("PUBLIC")
        .map(|p| PathBuf::from(p).join("Desktop"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public\Desktop"))
        .join("OpenStation.lnk")
}

#[tauri::command]
fn start_install(
    state: State<'_, SetupState>,
    start_with_windows: bool,
    create_desktop_shortcut: bool,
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
        let is_update = install_dir.join("OpenStation.exe").exists()
            || read_reg_sz(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, "DisplayVersion").is_some();
        update("install", 0.25, "Stopping any running OpenStation instance...");
        let _ = Command::new("taskkill.exe")
            .args(["/IM", "OpenStation.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        std::thread::sleep(std::time::Duration::from_millis(350));
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/IM", "OpenStation.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        std::thread::sleep(std::time::Duration::from_millis(250));

        update("install", 0.55, "Installing OpenStation files...");
        if let Err(e) = fs::create_dir_all(&install_dir) {
            fail(format!("Failed to create {}: {e}", install_dir.display()));
            return;
        }

        let app_exe = install_dir.join("OpenStation.exe");
        if let Err(e) = fs::write(&app_exe, PAYLOAD_APP) {
            fail(format!("Failed to write OpenStation.exe: {e}"));
            return;
        }

        if let Ok(self_exe) = std::env::current_exe() {
            let uninst_exe = install_dir.join("OpenStation-Uninstall.exe");
            let _ = fs::copy(self_exe, uninst_exe);
        }

        update("install", 0.82, "Creating shortcuts & Windows registration...");
        register_uninstall_entry(&install_dir);
        create_shortcut(&start_menu_shortcut_path(), &app_exe);
        if create_desktop_shortcut {
            create_shortcut(&desktop_shortcut_path(), &app_exe);
        }
        set_autostart(&app_exe, start_with_windows);

        let mut p = progress.lock();
        p.step = "done".to_string();
        p.progress = 1.0;
        p.finished = true;
        p.message = if is_update {
            "OpenStation updated successfully.".to_string()
        } else {
            "OpenStation installed successfully.".to_string()
        };
    });
}

#[tauri::command]
fn start_uninstall(state: State<'_, SetupState>, remove_user_data: bool) {
    let progress = state.progress.clone();
    std::thread::spawn(move || {
        let update = |step: &str, pct: f32, msg: &str| {
            let mut p = progress.lock();
            p.step = step.to_string();
            p.progress = pct;
            p.message = msg.to_string();
        };

        let install_dir = default_install_dir();

        update("install", 0.25, "Closing OpenStation...");
        let _ = Command::new("taskkill.exe")
            .args(["/IM", "OpenStation.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        std::thread::sleep(std::time::Duration::from_millis(350));
        let _ = Command::new("taskkill.exe")
            .args(["/F", "/IM", "OpenStation.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();

        update("install", 0.65, "Removing shortcuts & Windows entries...");
        set_autostart(&install_dir.join("OpenStation.exe"), false);
        unsafe {
            let subkey = to_wide_null(UNINSTALL_KEY);
            let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(subkey.as_ptr()));
        }
        let _ = fs::remove_file(start_menu_shortcut_path());
        let _ = fs::remove_file(desktop_shortcut_path());

        if remove_user_data {
            if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
                let _ = fs::remove_dir_all(appdata.join("OpenStation"));
            }
        }

        let _ = fs::remove_file(install_dir.join("OpenStation.exe"));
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
        p.message = "OpenStation has been uninstalled.".to_string();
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
    let app_exe = default_install_dir().join("OpenStation.exe");
    if app_exe.exists() {
        let _ = Command::new(app_exe).spawn();
    }
}

pub fn run() {
    if !ensure_elevated() {
        return;
    }

    let progress = Arc::new(Mutex::new(SetupProgress {
        step: "ready".to_string(),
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running OpenStation Setup");
}
