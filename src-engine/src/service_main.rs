use gyroflip::calibration::CalibrationStatus;
use gyroflip::config::{load_config, save_config, AppConfig};
use gyroflip::engine::EngineHandle;
use gyroflip::hidhide;
use gyroflip::service_ipc::{ServiceRequest, ServiceResponse, SERVICE_ADDR};
use once_cell::sync::OnceCell;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_SUCCESS, NO_ERROR};
use windows::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
    SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP,
    SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STATUS_HANDLE,
    SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS,
};

static STOP_SIGNAL: AtomicBool = AtomicBool::new(false);
static STATUS_HANDLE: OnceCell<usize> = OnceCell::new();

fn set_svc_status(state: u32, accept_controls: bool) {
    if let Some(&raw) = STATUS_HANDLE.get() {
        let handle = SERVICE_STATUS_HANDLE(raw as *mut _);
        let status = SERVICE_STATUS {
            dwServiceType: SERVICE_WIN32_OWN_PROCESS,
            dwCurrentState: windows::Win32::System::Services::SERVICE_STATUS_CURRENT_STATE(state),
            dwControlsAccepted: if accept_controls {
                SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
            } else {
                0
            },
            dwWin32ExitCode: NO_ERROR.0,
            dwServiceSpecificExitCode: 0,
            dwCheckPoint: 0,
            dwWaitHint: 2000,
        };
        unsafe {
            let _ = SetServiceStatus(handle, &status);
        }
    }
}

unsafe extern "system" fn service_ctrl_handler(
    ctrl: u32,
    _event_type: u32,
    _event_data: *mut std::ffi::c_void,
    _context: *mut std::ffi::c_void,
) -> u32 {
    match ctrl {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            set_svc_status(SERVICE_STOP_PENDING.0, false);
            STOP_SIGNAL.store(true, Ordering::SeqCst);
            NO_ERROR.0
        }
        _ => ERROR_SUCCESS.0,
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
            let _ = std::process::Command::new("sc.exe")
                .args(["config", "GyroFlipService", "start=", "disabled"])
                .creation_flags(0x0800_0000)
                .status();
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

fn run_service_body() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        hidhide::restore_cloak_failsafe();
        default_hook(info);
    }));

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

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut windows::core::PWSTR) {
    let svc_name: Vec<u16> = "GyroFlipService\0".encode_utf16().collect();
    if let Ok(handle) = RegisterServiceCtrlHandlerExW(
        PCWSTR(svc_name.as_ptr()),
        Some(service_ctrl_handler),
        None,
    ) {
        let _ = STATUS_HANDLE.set(handle.0 as usize);
    }

    set_svc_status(SERVICE_START_PENDING.0, false);
    set_svc_status(SERVICE_RUNNING.0, true);

    run_service_body();

    set_svc_status(SERVICE_STOPPED.0, false);
}

fn main() {
    if std::env::args().any(|a| a == "--console") {
        run_service_body();
        return;
    }

    let svc_name: Vec<u16> = "GyroFlipService\0".encode_utf16().collect();
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: windows::core::PWSTR(svc_name.as_ptr() as *mut u16),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW::default(),
    ];

    unsafe {
        let _ = StartServiceCtrlDispatcherW(table.as_ptr());
    }
}
