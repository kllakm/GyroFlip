#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(has_webview2_dll)]
const WEBVIEW2_LOADER: &[u8] = include_bytes!("../WebView2Loader.dll");

#[cfg(has_webview2_dll)]
fn preload_webview2_loader() {
    use std::fs;
    use std::path::PathBuf;
    use windows::core::PCWSTR;
    use windows::Win32::System::LibraryLoader::LoadLibraryW;

    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("GyroFlip");
    let _ = fs::create_dir_all(&dir);
    let dll_path = dir.join("WebView2Loader.dll");
    if !dll_path.exists() {
        let _ = fs::write(&dll_path, WEBVIEW2_LOADER);
    }
    let wide: Vec<u16> = dll_path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let _ = LoadLibraryW(PCWSTR(wide.as_ptr()));
    }
}

fn ensure_single_instance() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    let name: Vec<u16> = "Local\\GyroFlipSingleInstanceMutex\0".encode_utf16().collect();
    unsafe {
        let _mutex = CreateMutexW(None, false, PCWSTR(name.as_ptr()));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let title: Vec<u16> = "GyroFlip\0".encode_utf16().collect();
            if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                if !hwnd.0.is_null() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            return false;
        }
    }
    true
}

fn background_service_exe_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let svc = exe.parent()?.join("GyroFlipService.exe");
    if svc.exists() {
        Some(svc)
    } else {
        None
    }
}

fn launch_background_service_elevated(svc: &std::path::Path) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let w_verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let w_file: Vec<u16> = format!("{}\0", svc.display()).encode_utf16().collect();
    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(w_verb.as_ptr()),
            PCWSTR(w_file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_HIDE,
        )
    };
    if res.0 as isize > 32 {
        for _ in 0..20 {
            if gyroflip::service_ipc::is_service_reachable() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }
    false
}

fn ensure_elevated() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    unsafe {
        if IsUserAnAdmin().as_bool() {
            return true;
        }
        if let Ok(exe) = std::env::current_exe() {
            let w_verb: Vec<u16> = "runas\0".encode_utf16().collect();
            let w_file: Vec<u16> = format!("{}\0", exe.display()).encode_utf16().collect();
            let args: String = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
            let w_args: Vec<u16> = format!("{args}\0").encode_utf16().collect();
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

fn main() {
    let cfg = gyroflip::config::load_config();
    if let Some(svc_exe) = background_service_exe_path() {
        if !cfg.service_disabled && !gyroflip::service_ipc::is_service_reachable() {
            let _ = launch_background_service_elevated(&svc_exe);
        }
    } else if !gyroflip::service_ipc::is_service_reachable() {
        if !ensure_elevated() {
            return;
        }
    }
    if !ensure_single_instance() {
        return;
    }

    #[cfg(has_webview2_dll)]
    preload_webview2_loader();

    gyroflip::run();
}
