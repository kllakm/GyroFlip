pub mod calibration;
pub mod config;
pub mod engine;
pub mod hid_reader;
pub mod hidhide;
pub mod service_ipc;
pub mod vigem;
pub mod xinput;

use crate::calibration::CalibrationStatus;
use crate::config::{
    is_start_with_windows_enabled, load_config, save_config, set_start_with_windows,
    ActivationInput, ActivationMode, AppConfig,
};
use crate::engine::{EngineHandle, EngineTelemetry};
use crate::service_ipc::{is_service_reachable, send_request, ServiceRequest, ServiceResponse};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WindowEvent,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostQuitMessage,
    RegisterClassW, TranslateMessage, CS_HREDRAW, CS_VREDRAW, MSG, SW_HIDE, WM_ENDSESSION,
    WM_HOTKEY, WM_QUERYENDSESSION, WNDCLASSW, WS_OVERLAPPED,
};

const HOTKEY_TOGGLE_ID: i32 = 1;

struct TrayMenuHandles {
    enabled: CheckMenuItem<tauri::Wry>,
    always: CheckMenuItem<tauri::Wry>,
    hold: CheckMenuItem<tauri::Wry>,
    toggle: CheckMenuItem<tauri::Wry>,
    autostart: CheckMenuItem<tauri::Wry>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceStatusInfo {
    pub installed: bool,
    pub running: bool,
    pub disabled: bool,
}

fn service_exe_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let svc = exe.parent()?.join("GyroFlipService.exe");
    if svc.exists() {
        Some(svc)
    } else {
        None
    }
}

fn query_service_status_sync() -> ServiceStatusInfo {
    let installed = service_exe_path().is_some();
    if !installed {
        return ServiceStatusInfo {
            installed: false,
            running: false,
            disabled: false,
        };
    }

    let cfg = load_config();
    let running = is_service_reachable();

    ServiceStatusInfo {
        installed,
        running,
        disabled: cfg.service_disabled,
    }
}

fn launch_elevated_detached(exe: &str) -> Result<(), String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = format!("{exe}\0").encode_utf16().collect();
    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_HIDE,
        )
    };
    if res.0 as isize > 32 {
        Ok(())
    } else {
        Err("Administrator permission cancelled or failed".to_string())
    }
}

fn run_elevated_cmd(exe: &str, args: &str) -> Result<(), String> {
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = format!("{exe}\0").encode_utf16().collect();
    let params: Vec<u16> = format!("{args}\0").encode_utf16().collect();
    let mut exit_code: u32 = 1;
    unsafe {
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(params.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut sei)
            .map_err(|e| format!("Administrator permission cancelled or failed: {e}"))?;
        if !sei.hProcess.is_invalid() {
            WaitForSingleObject(sei.hProcess, INFINITE);
            let _ = windows::Win32::System::Threading::GetExitCodeProcess(
                sei.hProcess,
                &mut exit_code,
            );
            let _ = windows::Win32::Foundation::CloseHandle(sei.hProcess);
        }
    }
    if exit_code == 0 {
        Ok(())
    } else {
        Err(format!("Command exited with code {exit_code}"))
    }
}

struct AppState {
    engine: Option<Arc<EngineHandle>>,
    minimize_to_tray: AtomicBool,
    service_installed: AtomicBool,
    tray: parking_lot::Mutex<Option<TrayMenuHandles>>,
}

fn sync_tray_menu(state: &AppState, cfg: &AppConfig) {
    if let Some(tray) = state.tray.lock().as_ref() {
        let is_always = cfg.activation_input == ActivationInput::Always;
        let _ = tray.enabled.set_checked(cfg.enabled);
        let _ = tray.always.set_checked(is_always);
        let _ = tray.hold.set_enabled(!is_always);
        let _ = tray.toggle.set_enabled(!is_always);
        let _ = tray.hold.set_checked(!is_always && cfg.activation_mode == ActivationMode::Hold);
        let _ = tray.toggle.set_checked(!is_always && cfg.activation_mode == ActivationMode::Toggle);
        let _ = tray.autostart.set_checked(cfg.start_with_windows);
    }
}

#[tauri::command]
async fn get_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    if let Some(ref eng) = state.engine {
        let mut cfg = eng.config.lock().clone();
        cfg.start_with_windows = is_start_with_windows_enabled();
        state.minimize_to_tray.store(cfg.minimize_to_tray, Ordering::Relaxed);
        return Ok(cfg);
    }

    let mut cfg = tauri::async_runtime::spawn_blocking(|| match send_request(&ServiceRequest::GetConfig) {
        Ok(ServiceResponse::Config(c)) => c,
        _ => load_config(),
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?;

    cfg.start_with_windows = is_start_with_windows_enabled();
    state.minimize_to_tray.store(cfg.minimize_to_tray, Ordering::Relaxed);
    Ok(cfg)
}

#[tauri::command]
async fn update_config(state: State<'_, AppState>, new_config: AppConfig) -> Result<AppConfig, String> {
    if new_config.start_with_windows != is_start_with_windows_enabled() {
        set_start_with_windows(new_config.start_with_windows)?;
    }
    state
        .minimize_to_tray
        .store(new_config.minimize_to_tray, Ordering::Relaxed);

    if let Some(ref eng) = state.engine {
        save_config(&new_config)?;
        *eng.config.lock() = new_config.clone();
        sync_tray_menu(&state, &new_config);
        return Ok(new_config);
    }

    let cfg_clone = new_config.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        match send_request(&ServiceRequest::UpdateConfig(cfg_clone.clone())) {
            Ok(ServiceResponse::Config(c)) => Ok(c),
            Ok(ServiceResponse::Err(e)) => Err(e),
            _ => {
                save_config(&cfg_clone)?;
                Ok(cfg_clone)
            }
        }
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))??;

    sync_tray_menu(&state, &res);
    Ok(res)
}

#[tauri::command]
async fn reset_defaults(state: State<'_, AppState>) -> Result<AppConfig, String> {
    if let Some(ref eng) = state.engine {
        let current = eng.config.lock().clone();
        let mut def = AppConfig::default();
        def.calibration = current.calibration;
        def.onboarding_completed = current.onboarding_completed;
        def.start_with_windows = is_start_with_windows_enabled();
        save_config(&def)?;
        *eng.config.lock() = def.clone();
        state.minimize_to_tray.store(def.minimize_to_tray, Ordering::Relaxed);
        sync_tray_menu(&state, &def);
        return Ok(def);
    }

    let mut def = tauri::async_runtime::spawn_blocking(|| {
        match send_request(&ServiceRequest::ResetDefaults) {
            Ok(ServiceResponse::Config(c)) => Ok(c),
            Ok(ServiceResponse::Err(e)) => Err(e),
            Err(e) => Err(e),
            _ => Err("Unexpected response from service".to_string()),
        }
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))??;

    def.start_with_windows = is_start_with_windows_enabled();
    state.minimize_to_tray.store(def.minimize_to_tray, Ordering::Relaxed);
    sync_tray_menu(&state, &def);
    Ok(def)
}

#[tauri::command]
async fn get_telemetry(state: State<'_, AppState>) -> Result<EngineTelemetry, String> {
    if let Some(ref eng) = state.engine {
        return Ok(eng.telemetry.lock().clone());
    }

    tauri::async_runtime::spawn_blocking(|| match send_request(&ServiceRequest::GetTelemetry) {
        Ok(ServiceResponse::Telemetry(t)) => Ok(t),
        _ => Ok(EngineTelemetry {
            status_text: "Background service stopped".to_string(),
            ..Default::default()
        }),
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
async fn start_calibration_center(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(ref eng) = state.engine {
        eng.calibration.start_center_capture();
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(|| {
        let _ = send_request(&ServiceRequest::StartCalCenter);
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
async fn start_calibration_up(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(ref eng) = state.engine {
        let cfg_arc = eng.config.clone();
        eng.calibration.start_up_capture(move |cal| {
            let mut cfg = cfg_arc.lock();
            cfg.calibration = cal;
            let _ = save_config(&cfg);
        });
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(|| {
        let _ = send_request(&ServiceRequest::StartCalUp);
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
async fn get_calibration_status(state: State<'_, AppState>) -> Result<CalibrationStatus, String> {
    if let Some(ref eng) = state.engine {
        return Ok(eng.calibration.status.lock().clone());
    }
    tauri::async_runtime::spawn_blocking(|| match send_request(&ServiceRequest::GetCalStatus) {
        Ok(ServiceResponse::CalStatus(s)) => s,
        _ => CalibrationStatus::default(),
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
async fn reset_calibration(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(ref eng) = state.engine {
        *eng.calibration.status.lock() = CalibrationStatus::default();
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(|| {
        let _ = send_request(&ServiceRequest::ResetCal);
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
async fn toggle_enabled(state: State<'_, AppState>) -> Result<bool, String> {
    if let Some(ref eng) = state.engine {
        let cfg = {
            let mut cfg = eng.config.lock();
            cfg.enabled = !cfg.enabled;
            save_config(&cfg)?;
            cfg.clone()
        };
        sync_tray_menu(&state, &cfg);
        return Ok(cfg.enabled);
    }

    let enabled = tauri::async_runtime::spawn_blocking(|| {
        match send_request(&ServiceRequest::ToggleEnabled) {
            Ok(ServiceResponse::Bool(b)) => Ok(b),
            Ok(ServiceResponse::Err(e)) => Err(e),
            Err(e) => Err(e),
            _ => Err("Unexpected response from service".to_string()),
        }
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))??;

    if let Some(tray) = state.tray.lock().as_ref() {
        let _ = tray.enabled.set_checked(enabled);
    }
    Ok(enabled)
}

#[tauri::command]
async fn set_activation_input(state: State<'_, AppState>, input: ActivationInput) -> Result<AppConfig, String> {
    if let Some(ref eng) = state.engine {
        let cfg = {
            let mut cfg = eng.config.lock();
            cfg.activation_input = input;
            save_config(&cfg)?;
            cfg.clone()
        };
        sync_tray_menu(&state, &cfg);
        return Ok(cfg);
    }

    let cfg = tauri::async_runtime::spawn_blocking(move || {
        match send_request(&ServiceRequest::SetActivationInput(input)) {
            Ok(ServiceResponse::Config(c)) => Ok(c),
            Ok(ServiceResponse::Err(e)) => Err(e),
            Err(e) => Err(e),
            _ => Err("Unexpected response from service".to_string()),
        }
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))??;
    sync_tray_menu(&state, &cfg);
    Ok(cfg)
}

#[tauri::command]
async fn set_activation_mode(state: State<'_, AppState>, mode: ActivationMode) -> Result<AppConfig, String> {
    if let Some(ref eng) = state.engine {
        let cfg = {
            let mut cfg = eng.config.lock();
            cfg.activation_mode = mode;
            save_config(&cfg)?;
            cfg.clone()
        };
        sync_tray_menu(&state, &cfg);
        return Ok(cfg);
    }

    let cfg = tauri::async_runtime::spawn_blocking(move || {
        match send_request(&ServiceRequest::SetActivationMode(mode)) {
            Ok(ServiceResponse::Config(c)) => Ok(c),
            Ok(ServiceResponse::Err(e)) => Err(e),
            Err(e) => Err(e),
            _ => Err("Unexpected response from service".to_string()),
        }
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))??;
    sync_tray_menu(&state, &cfg);
    Ok(cfg)
}

#[tauri::command]
async fn get_service_status() -> Result<ServiceStatusInfo, String> {
    tauri::async_runtime::spawn_blocking(query_service_status_sync)
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
async fn set_background_service_enabled(enabled: bool) -> Result<ServiceStatusInfo, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<ServiceStatusInfo, String> {
        let mut cfg = load_config();
        cfg.service_disabled = !enabled;
        save_config(&cfg)?;

        if enabled {
            if let Some(svc) = service_exe_path() {
                let svc_str = svc.to_string_lossy().to_string();
                launch_elevated_detached(&svc_str)?;
                for _ in 0..20 {
                    if is_service_reachable() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(150));
                }
            }
            let _ = Command::new("schtasks.exe")
                .args(["/Change", "/TN", "GyroFlipBackground", "/ENABLE"])
                .creation_flags(0x0800_0000)
                .status();
        } else {
            let _ = send_request(&ServiceRequest::DisableService);
            let _ = run_elevated_cmd(
                "cmd.exe",
                "/C schtasks.exe /Change /TN GyroFlipBackground /DISABLE & taskkill.exe /F /IM GyroFlipService.exe",
            );
            hidhide::restore_cloak_failsafe();
        }
        Ok(query_service_status_sync())
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
fn check_hidhide_status() -> bool {
    hidhide::locate_hidhide_cli().is_some()
}

#[tauri::command]
async fn get_hidhide_diagnostics(state: State<'_, AppState>) -> Result<String, String> {
    if state.engine.is_some() {
        return Ok(hidhide::get_diagnostics());
    }
    tauri::async_runtime::spawn_blocking(|| match send_request(&ServiceRequest::GetHidHideDiag) {
        Ok(ServiceResponse::Text(s)) => s,
        _ => hidhide::get_diagnostics(),
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
fn check_reboot_pending() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    let marker = dir.join("install_boot_marker.txt");
    let Ok(content) = std::fs::read_to_string(&marker) else {
        return false;
    };
    let Ok(recorded_boot_epoch_s) = content.trim().parse::<u64>() else {
        return false;
    };
    let now_s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let uptime_s = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() / 1000 };
    let current_boot_epoch_s = now_s.saturating_sub(uptime_s);
    // If current boot time matches the boot time when drivers were installed (within 15s), PC hasn't rebooted yet.
    if current_boot_epoch_s.abs_diff(recorded_boot_epoch_s) <= 15 {
        true
    } else {
        let _ = std::fs::remove_file(&marker);
        false
    }
}

fn remove_hidhide_desktop_shortcuts() {
    let dirs = [
        std::env::var_os("PUBLIC").map(|p| std::path::PathBuf::from(p).join("Desktop")),
        std::env::var_os("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Desktop")),
    ];
    for dir in dirs.into_iter().flatten() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if name.to_ascii_lowercase().contains("hidhide") && name.to_ascii_lowercase().ends_with(".lnk") {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
    }
}

#[tauri::command]
async fn install_hidhide(state: State<'_, AppState>) -> Result<bool, String> {
    if hidhide::locate_hidhide_cli().is_some() {
        return Ok(true);
    }

    let (hint, auto_cloak) = {
        if let Some(ref eng) = state.engine {
            let c = eng.config.lock();
            (c.space_station_path.clone(), c.auto_hidhide)
        } else {
            let c = load_config();
            (c.space_station_path, c.auto_hidhide)
        }
    };

    tauri::async_runtime::spawn_blocking(move || -> Result<bool, String> {
        let temp_exe = std::env::temp_dir().join("GyroFlip_HidHide_x64.exe");
        let ps_dl = format!(
            "$rel = Invoke-RestMethod 'https://api.github.com/repos/nefarius/HidHide/releases/latest'; \
             $asset = $rel.assets | Where-Object {{ $_.name -match 'x64\\.exe$' }} | Select-Object -First 1; \
             if (-not $asset) {{ throw 'HidHide x64 asset not found' }}; \
             Invoke-WebRequest -Uri $asset.browser_download_url -OutFile '{}' -UseBasicParsing",
            temp_exe.display()
        );

        let dl_out = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_dl])
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| format!("Failed to start PowerShell download: {e}"))?;

        if !dl_out.status.success() || !temp_exe.exists() {
            let err = String::from_utf8_lossy(&dl_out.stderr);
            return Err(format!("Failed to download HidHide: {err}"));
        }

        // Launch elevated silent installer (/exenoui /qn /norestart) and wait for completion
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let file: Vec<u16> = format!("{}\0", temp_exe.display()).encode_utf16().collect();
        let params: Vec<u16> = "/exenoui /qn /norestart\0".encode_utf16().collect();

        let mut exit_code: u32 = 1;
        unsafe {
            let mut sei = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS,
                lpVerb: PCWSTR(verb.as_ptr()),
                lpFile: PCWSTR(file.as_ptr()),
                lpParameters: PCWSTR(params.as_ptr()),
                nShow: SW_HIDE.0,
                ..Default::default()
            };
            ShellExecuteExW(&mut sei)
                .map_err(|e| format!("Elevation/launch cancelled or failed: {e}"))?;
            if !sei.hProcess.is_invalid() {
                WaitForSingleObject(sei.hProcess, INFINITE);
                let _ = windows::Win32::System::Threading::GetExitCodeProcess(
                    sei.hProcess,
                    &mut exit_code,
                );
                let _ = windows::Win32::Foundation::CloseHandle(sei.hProcess);
            }
        }

        // If silent install failed (e.g. 1604 suspended), retry with visible UI so user can repair/complete
        if exit_code != 0 && exit_code != 3010 && hidhide::locate_hidhide_cli().is_none() {
            unsafe {
                let mut sei = SHELLEXECUTEINFOW {
                    cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                    fMask: SEE_MASK_NOCLOSEPROCESS,
                    lpVerb: PCWSTR(verb.as_ptr()),
                    lpFile: PCWSTR(file.as_ptr()),
                    lpParameters: PCWSTR::null(),
                    nShow: windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL.0,
                    ..Default::default()
                };
                if ShellExecuteExW(&mut sei).is_ok() && !sei.hProcess.is_invalid() {
                    WaitForSingleObject(sei.hProcess, INFINITE);
                    let _ = windows::Win32::Foundation::CloseHandle(sei.hProcess);
                }
            }
        }

        let _ = std::fs::remove_file(&temp_exe);
        remove_hidhide_desktop_shortcuts();
        let installed = hidhide::locate_hidhide_cli().is_some();
        if installed && auto_cloak {
            let _ = hidhide::engage_cloak(&hint);
        }
        Ok(installed)
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
async fn install_vigem() -> Result<bool, String> {
    if crate::vigem::VigemFeeder::connect().is_ok() {
        return Ok(true);
    }

    tauri::async_runtime::spawn_blocking(move || -> Result<bool, String> {
        let temp_exe = std::env::temp_dir().join("GyroFlip_ViGEmBus_Setup.exe");
        let ps_dl = format!(
            "$rel = Invoke-RestMethod 'https://api.github.com/repos/nefarius/ViGEmBus/releases/latest'; \
             $asset = $rel.assets | Where-Object {{ $_.name -match '\\.(exe|msi)$' }} | Select-Object -First 1; \
             if (-not $asset) {{ throw 'ViGEmBus release asset not found' }}; \
             Invoke-WebRequest -Uri $asset.browser_download_url -OutFile '{}' -UseBasicParsing",
            temp_exe.display()
        );

        let dl_out = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_dl])
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| format!("Failed to start PowerShell download: {e}"))?;

        if !dl_out.status.success() || !temp_exe.exists() {
            let err = String::from_utf8_lossy(&dl_out.stderr);
            return Err(format!("Failed to download ViGEmBus: {err}"));
        }

        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let file: Vec<u16> = format!("{}\0", temp_exe.display()).encode_utf16().collect();
        let params: Vec<u16> = "/exenoui /qn /norestart\0".encode_utf16().collect();

        let mut exit_code: u32 = 1;
        unsafe {
            let mut sei = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS,
                lpVerb: PCWSTR(verb.as_ptr()),
                lpFile: PCWSTR(file.as_ptr()),
                lpParameters: PCWSTR(params.as_ptr()),
                nShow: SW_HIDE.0,
                ..Default::default()
            };
            ShellExecuteExW(&mut sei)
                .map_err(|e| format!("Elevation/launch cancelled or failed: {e}"))?;
            if !sei.hProcess.is_invalid() {
                WaitForSingleObject(sei.hProcess, INFINITE);
                let _ = windows::Win32::System::Threading::GetExitCodeProcess(
                    sei.hProcess,
                    &mut exit_code,
                );
                let _ = windows::Win32::Foundation::CloseHandle(sei.hProcess);
            }
        }

        // If silent install failed (e.g. 1604 suspended), retry with visible UI so user can repair/complete
        if exit_code != 0 && exit_code != 3010 && crate::vigem::VigemFeeder::connect().is_err() {
            unsafe {
                let mut sei = SHELLEXECUTEINFOW {
                    cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                    fMask: SEE_MASK_NOCLOSEPROCESS,
                    lpVerb: PCWSTR(verb.as_ptr()),
                    lpFile: PCWSTR(file.as_ptr()),
                    lpParameters: PCWSTR::null(),
                    nShow: windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL.0,
                    ..Default::default()
                };
                if ShellExecuteExW(&mut sei).is_ok() && !sei.hProcess.is_invalid() {
                    WaitForSingleObject(sei.hProcess, INFINITE);
                    let _ = windows::Win32::Foundation::CloseHandle(sei.hProcess);
                }
            }
        }

        let _ = std::fs::remove_file(&temp_exe);
        Ok(crate::vigem::VigemFeeder::connect().is_ok())
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))?
}

unsafe extern "system" fn console_ctrl_handler(_ctrl_type: u32) -> windows::Win32::Foundation::BOOL {
    hidhide::restore_cloak_failsafe();
    windows::Win32::Foundation::FALSE
}

unsafe extern "system" fn hidden_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_QUERYENDSESSION | WM_ENDSESSION => {
            hidhide::restore_cloak_failsafe();
            LRESULT(1)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn spawn_hotkey_and_session_listener(app: AppHandle, engine: Option<Arc<EngineHandle>>) {
    std::thread::spawn(move || unsafe {
        let class_name: Vec<u16> = "GyroFlipHiddenMsgClass\0".encode_utf16().collect();
        let hinstance = GetModuleHandleW(PCWSTR::null()).unwrap_or_default();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(hidden_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            None,
        )
        .unwrap_or_default();

        // Register global hotkey Ctrl+Alt+G (0x47)
        let _ = RegisterHotKey(hwnd, HOTKEY_TOGGLE_ID, MOD_CONTROL | MOD_ALT, 0x47);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_HOTKEY && msg.wParam.0 as i32 == HOTKEY_TOGGLE_ID {
                let enabled = if let Some(ref eng) = engine {
                    let mut cfg = eng.config.lock();
                    cfg.enabled = !cfg.enabled;
                    let _ = save_config(&cfg);
                    cfg.enabled
                } else if let Ok(ServiceResponse::Bool(b)) =
                    send_request(&ServiceRequest::ToggleEnabled)
                {
                    b
                } else {
                    continue;
                };
                if let Some(tray) = app.state::<AppState>().tray.lock().as_ref() {
                    let _ = tray.enabled.set_checked(enabled);
                }
                let _ = app.emit("gyroflip://toggled", enabled);
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_ID);
        PostQuitMessage(0);
    });
}

fn build_tray_icon() -> Image<'static> {
    Image::from_bytes(include_bytes!("../icons/tray.png"))
        .expect("Failed to decode embedded tray.png")
}

pub fn run() {
    let svc_status = query_service_status_sync();
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let mut cfg = load_config();
    cfg.start_with_windows = is_start_with_windows_enabled();

    let engine: Option<Arc<EngineHandle>> = if svc_status.installed {
        None
    } else {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            hidhide::restore_cloak_failsafe();
            default_hook(info);
        }));

        unsafe {
            let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
        }
        Some(Arc::new(EngineHandle::start(cfg.clone())))
    };

    let engine_for_tray = engine.clone();
    let engine_for_hotkey = engine.clone();
    let engine_for_exit = engine.clone();

    tauri::Builder::default()
        .manage(AppState {
            engine: engine.clone(),
            minimize_to_tray: AtomicBool::new(cfg.minimize_to_tray),
            service_installed: AtomicBool::new(svc_status.installed),
            tray: parking_lot::Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            update_config,
            reset_defaults,
            get_telemetry,
            start_calibration_center,
            start_calibration_up,
            get_calibration_status,
            reset_calibration,
            toggle_enabled,
            set_activation_input,
            set_activation_mode,
            check_hidhide_status,
            get_hidhide_diagnostics,
            check_reboot_pending,
            install_hidhide,
            install_vigem,
            get_service_status,
            set_background_service_enabled,
        ])
        .setup(move |app| {
            if let Some(win) = app.get_webview_window("main") {
                if let Ok(icon) = Image::from_bytes(include_bytes!("../icons/icon.png")) {
                    let _ = win.set_icon(icon);
                }
            }
            let handle = app.handle().clone();
            spawn_hotkey_and_session_listener(handle.clone(), engine_for_hotkey);

            if start_minimized {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            let open_item = MenuItem::with_id(app, "open", "Open GyroFlip", true, None::<&str>)?;
            let enabled_item = CheckMenuItem::with_id(
                app,
                "enabled",
                "Enabled (Ctrl+Alt+G)",
                true,
                cfg.enabled,
                None::<&str>,
            )?;
            let always_item = CheckMenuItem::with_id(
                app,
                "mode_always",
                "Always Active (No Trigger)",
                true,
                cfg.activation_input == ActivationInput::Always,
                None::<&str>,
            )?;
            let not_always = cfg.activation_input != ActivationInput::Always;
            let hold_item = CheckMenuItem::with_id(
                app,
                "mode_hold",
                "Mode: Hold",
                not_always,
                not_always && cfg.activation_mode == ActivationMode::Hold,
                None::<&str>,
            )?;
            let toggle_item = CheckMenuItem::with_id(
                app,
                "mode_toggle",
                "Mode: Toggle",
                not_always,
                not_always && cfg.activation_mode == ActivationMode::Toggle,
                None::<&str>,
            )?;
            let calibrate_item =
                MenuItem::with_id(app, "calibrate", "Calibrate Raw Stick", true, None::<&str>)?;
            let autostart_item = CheckMenuItem::with_id(
                app,
                "autostart",
                "Start with Windows",
                true,
                cfg.start_with_windows,
                None::<&str>,
            )?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let exit_item = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &open_item,
                    &sep1,
                    &enabled_item,
                    &always_item,
                    &hold_item,
                    &toggle_item,
                    &calibrate_item,
                    &autostart_item,
                    &sep2,
                    &exit_item,
                ],
            )?;

            let enabled_ref = enabled_item.clone();
            let always_ref = always_item.clone();
            let hold_ref = hold_item.clone();
            let toggle_ref = toggle_item.clone();
            let autostart_ref = autostart_item.clone();

            *app.state::<AppState>().tray.lock() = Some(TrayMenuHandles {
                enabled: enabled_item.clone(),
                always: always_item.clone(),
                hold: hold_item.clone(),
                toggle: toggle_item.clone(),
                autostart: autostart_item.clone(),
            });

            TrayIconBuilder::new()
                .icon(build_tray_icon())
                .tooltip("GyroFlip • Vader 5 Pro")
                .menu(&menu)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                })
                .on_menu_event(move |app, event| {
                    let id = event.id().as_ref();
                    match id {
                        "open" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                        "enabled" => {
                            let next_enabled = if let Some(ref eng) = engine_for_tray {
                                let mut c = eng.config.lock();
                                c.enabled = !c.enabled;
                                let _ = save_config(&c);
                                Some(c.enabled)
                            } else if let Ok(ServiceResponse::Bool(b)) =
                                send_request(&ServiceRequest::ToggleEnabled)
                            {
                                Some(b)
                            } else {
                                None
                            };
                            if let Some(enabled) = next_enabled {
                                let _ = enabled_ref.set_checked(enabled);
                                let _ = app.emit("gyroflip://toggled", enabled);
                            }
                        }
                        "mode_always" => {
                            let next_cfg = if let Some(ref eng) = engine_for_tray {
                                let mut c = eng.config.lock();
                                let next_always = c.activation_input != ActivationInput::Always;
                                c.activation_input = if next_always {
                                    ActivationInput::Always
                                } else {
                                    ActivationInput::Lt
                                };
                                let _ = save_config(&c);
                                Some(c.clone())
                            } else {
                                let cur = match send_request(&ServiceRequest::GetConfig) {
                                    Ok(ServiceResponse::Config(c)) => c,
                                    _ => load_config(),
                                };
                                let next_always = cur.activation_input != ActivationInput::Always;
                                let next_in = if next_always {
                                    ActivationInput::Always
                                } else {
                                    ActivationInput::Lt
                                };
                                match send_request(&ServiceRequest::SetActivationInput(next_in)) {
                                    Ok(ServiceResponse::Config(c)) => Some(c),
                                    _ => None,
                                }
                            };
                            if let Some(c) = next_cfg {
                                let next_always = c.activation_input == ActivationInput::Always;
                                let _ = always_ref.set_checked(next_always);
                                let _ = hold_ref.set_enabled(!next_always);
                                let _ = toggle_ref.set_enabled(!next_always);
                                let _ = hold_ref.set_checked(!next_always && c.activation_mode == ActivationMode::Hold);
                                let _ = toggle_ref.set_checked(!next_always && c.activation_mode == ActivationMode::Toggle);
                                let _ = app.emit("gyroflip://config_changed", c);
                            }
                        }
                        "mode_hold" => {
                            let next_cfg = if let Some(ref eng) = engine_for_tray {
                                let mut c = eng.config.lock();
                                c.activation_mode = ActivationMode::Hold;
                                let _ = save_config(&c);
                                Some(c.clone())
                            } else {
                                match send_request(&ServiceRequest::SetActivationMode(ActivationMode::Hold)) {
                                    Ok(ServiceResponse::Config(c)) => Some(c),
                                    _ => None,
                                }
                            };
                            if let Some(c) = next_cfg {
                                let _ = hold_ref.set_checked(true);
                                let _ = toggle_ref.set_checked(false);
                                let _ = app.emit("gyroflip://config_changed", c);
                            }
                        }
                        "mode_toggle" => {
                            let next_cfg = if let Some(ref eng) = engine_for_tray {
                                let mut c = eng.config.lock();
                                c.activation_mode = ActivationMode::Toggle;
                                let _ = save_config(&c);
                                Some(c.clone())
                            } else {
                                match send_request(&ServiceRequest::SetActivationMode(ActivationMode::Toggle)) {
                                    Ok(ServiceResponse::Config(c)) => Some(c),
                                    _ => None,
                                }
                            };
                            if let Some(c) = next_cfg {
                                let _ = hold_ref.set_checked(false);
                                let _ = toggle_ref.set_checked(true);
                                let _ = app.emit("gyroflip://config_changed", c);
                            }
                        }
                        "calibrate" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                            let _ = app.emit("gyroflip://open_calibration", ());
                        }
                        "autostart" => {
                            let next = !is_start_with_windows_enabled();
                            if set_start_with_windows(next).is_ok() {
                                if let Some(ref eng) = engine_for_tray {
                                    let mut c = eng.config.lock();
                                    c.start_with_windows = next;
                                    let _ = save_config(&c);
                                }
                                let _ = autostart_ref.set_checked(next);
                            }
                        }
                        "exit" => {
                            if let Some(ref eng) = engine_for_tray {
                                eng.stop();
                            }
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let should_minimize = state.minimize_to_tray.load(Ordering::Relaxed)
                    || !state.service_installed.load(Ordering::Relaxed);
                if should_minimize {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building GyroFlip")
        .run(move |_app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(ref eng) = engine_for_exit {
                    eng.stop();
                }
            }
        });
}
