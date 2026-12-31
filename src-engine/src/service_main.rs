#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gyroflip::calibration::CalibrationStatus;
use gyroflip::config::{load_config, save_config, AppConfig};
use gyroflip::engine::EngineHandle;
use gyroflip::hidhide;
use gyroflip::service_ipc::{ServiceRequest, ServiceResponse, SERVICE_ADDR};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostQuitMessage,
    RegisterClassW, TranslateMessage, CS_HREDRAW, CS_VREDRAW, MSG, WM_ENDSESSION,
    WM_QUERYENDSESSION, WNDCLASSW, WS_OVERLAPPED,
};

static STOP_SIGNAL: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn console_ctrl_handler(_ctrl_type: u32) -> windows::Win32::Foundation::BOOL {
    STOP_SIGNAL.store(true, Ordering::SeqCst);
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
            STOP_SIGNAL.store(true, Ordering::SeqCst);
            hidhide::restore_cloak_failsafe();
            LRESULT(1)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn spawn_session_end_listener() {
    std::thread::spawn(move || unsafe {
        let class_name: Vec<u16> = "GyroFlipServiceHiddenClass\0".encode_utf16().collect();
        let hinstance = GetModuleHandleW(PCWSTR::null()).unwrap_or_default();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(hidden_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let _hwnd = CreateWindowExW(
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
        );

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        PostQuitMessage(0);
    });
}

fn ensure_single_service_instance() -> bool {
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = "Local\\GyroFlipBackgroundServiceMutex\0"
        .encode_utf16()
        .collect();
    unsafe {
        let _mutex = CreateMutexW(None, false, PCWSTR(name.as_ptr()));
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn handle_client(mut stream: TcpStream, engine: &Arc<EngineHandle>) {
    let Ok(cloned) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(cloned);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
        return;
    }

    let resp = match serde_json::from_str::<ServiceRequest>(&line) {
        Ok(ServiceRequest::Ping) => ServiceResponse::Ok,
        Ok(ServiceRequest::GetConfig) => ServiceResponse::Config(engine.config.lock().clone()),
        Ok(ServiceRequest::UpdateConfig(cfg)) => match save_config(&cfg) {
            Ok(()) => {
                *engine.config.lock() = cfg.clone();
                ServiceResponse::Config(cfg)
            }
            Err(e) => ServiceResponse::Err(e),
        },
        Ok(ServiceRequest::ResetDefaults) => {
            let current = engine.config.lock().clone();
            let mut def = AppConfig::default();
            def.calibration = current.calibration;
            def.onboarding_completed = current.onboarding_completed;
            match save_config(&def) {
                Ok(()) => {
                    *engine.config.lock() = def.clone();
                    ServiceResponse::Config(def)
                }
                Err(e) => ServiceResponse::Err(e),
            }
        }
        Ok(ServiceRequest::ToggleEnabled) => {
            let mut cfg = engine.config.lock();
            cfg.enabled = !cfg.enabled;
            let enabled = cfg.enabled;
            let _ = save_config(&cfg);
            ServiceResponse::Bool(enabled)
        }
        Ok(ServiceRequest::SetActivationInput(input)) => {
            let mut cfg = engine.config.lock();
            cfg.activation_input = input;
            let _ = save_config(&cfg);
            ServiceResponse::Config(cfg.clone())
        }
        Ok(ServiceRequest::SetActivationMode(mode)) => {
            let mut cfg = engine.config.lock();
            cfg.activation_mode = mode;
            let _ = save_config(&cfg);
            ServiceResponse::Config(cfg.clone())
        }
        Ok(ServiceRequest::GetTelemetry) => {
            ServiceResponse::Telemetry(engine.telemetry.lock().clone())
        }
        Ok(ServiceRequest::StartCalCenter) => {
            engine.calibration.start_center_capture();
            ServiceResponse::Ok
        }
        Ok(ServiceRequest::StartCalUp) => {
            let cfg_arc = engine.config.clone();
            engine.calibration.start_up_capture(move |cal| {
                let mut cfg = cfg_arc.lock();
                cfg.calibration = cal;
                let _ = save_config(&cfg);
            });
            ServiceResponse::Ok
        }
        Ok(ServiceRequest::GetCalStatus) => {
            ServiceResponse::CalStatus(engine.calibration.status.lock().clone())
        }
        Ok(ServiceRequest::ResetCal) => {
            *engine.calibration.status.lock() = CalibrationStatus::default();
            ServiceResponse::Ok
        }
        Ok(ServiceRequest::GetHidHideDiag) => ServiceResponse::Text(hidhide::get_diagnostics()),
        Ok(ServiceRequest::DisableService) => {
            STOP_SIGNAL.store(true, Ordering::SeqCst);
            ServiceResponse::Ok
        }
        Err(e) => ServiceResponse::Err(format!("Invalid request: {e}")),
    };

    if let Ok(mut out) = serde_json::to_string(&resp) {
        out.push('\n');
        let _ = stream.write_all(out.as_bytes());
    }
}

fn main() {
    if !ensure_single_service_instance() {
        return;
    }

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        hidhide::restore_cloak_failsafe();
        default_hook(info);
    }));

    unsafe {
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
    }
    spawn_session_end_listener();

    let cfg = load_config();
    let engine = Arc::new(EngineHandle::start(cfg));

    if let Ok(listener) = TcpListener::bind(SERVICE_ADDR) {
        let _ = listener.set_nonblocking(true);
        while !STOP_SIGNAL.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let eng = engine.clone();
                    std::thread::spawn(move || handle_client(stream, &eng));
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
    }

    engine.stop();
}
