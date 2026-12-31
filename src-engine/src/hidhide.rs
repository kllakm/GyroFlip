use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static HIDHIDE_STATE: Lazy<Mutex<HidHideState>> = Lazy::new(|| Mutex::new(HidHideState::default()));

#[derive(Default)]
struct HidHideState {
    cli_path: Option<PathBuf>,
    hidden_instances: Vec<String>,
    cloaked: bool,
}

pub fn locate_hidhide_cli() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files\Nefarius Software Solutions\HidHide\x64\HidHideCLI.exe",
        r"C:\Program Files\Nefarius Software Solutions\HidHide\HidHideCLI.exe",
        r"C:\Program Files\Nefarius Software Solutions e.U\HidHide\x64\HidHideCLI.exe",
        r"C:\Program Files\Nefarius Software Solutions e.U\HidHideCLI\HidHideCLI.exe",
        r"C:\Program Files (x86)\Nefarius Software Solutions\HidHide\x64\HidHideCLI.exe",
    ];
    for p in candidates {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(';') {
            let pb = Path::new(dir).join("HidHideCLI.exe");
            if pb.exists() {
                return Some(pb);
            }
        }
    }
    None
}

pub fn locate_space_station_exe(configured_path: &str) -> Option<PathBuf> {
    if !configured_path.is_empty() {
        let p = PathBuf::from(configured_path);
        if p.exists() {
            return Some(p);
        }
    }
    let candidates = [
        r"C:\Program Files (x86)\Flydigi Space Station\Flydigi Space Station.exe",
        r"C:\Program Files\Flydigi Space Station\Flydigi Space Station.exe",
        r"C:\Program Files (x86)\Flydigi\Space Station\Flydigi Space Station.exe",
        r"C:\Program Files\Flydigi\Space Station\Flydigi Space Station.exe",
    ];
    for p in candidates {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    None
}

fn run_cli(cli: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cli)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to run HidHideCLI: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!("HidHideCLI {:?} failed: {stderr}", args))
    }
}

/// Enable HidHide cloaking: whitelist GyroFlip + Flydigi Space Station, hide physical XInput device(s), turn cloak on.
pub fn engage_cloak(space_station_hint: &str) -> Result<Vec<String>, String> {
    let Some(cli) = locate_hidhide_cli() else {
        return Err("HidHideCLI.exe not found".to_string());
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(s) = exe.to_str() {
            let _ = run_cli(&cli, &["--app-reg", s]);
        }
    }
    if let Some(ss) = locate_space_station_exe(space_station_hint) {
        if let Some(s) = ss.to_str() {
            let _ = run_cli(&cli, &["--app-reg", s]);
        }
    }

    // List gaming devices; try --dev-gaming first, then --dev-list.
    // HidHideCLI v1.5+ outputs JSON, older versions output plain lines.
    let dev_list = run_cli(&cli, &["--dev-gaming"])
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| run_cli(&cli, &["--dev-list"]).ok())
        .unwrap_or_default();
    let mut to_hide = Vec::new();

    if let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(&dev_list) {
        for item in items {
            let inst = item
                .get("deviceInstancePath")
                .or_else(|| item.get("instanceId"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if inst.is_empty() {
                continue;
            }
            let friendly = item
                .get("friendlyName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_uppercase();
            let is_gaming = item
                .get("gamingDevice")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let upper = inst.to_ascii_uppercase();
            let is_vigem = upper.contains("VID_045E&PID_028E")
                || upper.contains("VIGEM")
                || friendly.contains("VIGEM")
                || friendly.contains("XBOX 360 CONTROLLER FOR WINDOWS");
            let is_target = is_gaming
                || upper.contains("IG_")
                || upper.contains("VID_04B4")
                || upper.contains("VID_37D7")
                || upper.contains("VID_2F24")
                || upper.contains("XUSB")
                || friendly.contains("FLYDIGI")
                || friendly.contains("VADER");

            if !is_vigem && is_target {
                if run_cli(&cli, &["--dev-hide", inst]).is_ok() {
                    to_hide.push(inst.to_string());
                }
            }
        }
    } else {
        for line in dev_list.lines() {
            let trimmed = line.trim().trim_matches('"');
            if trimmed.is_empty() || trimmed.starts_with('{') || trimmed.starts_with('[') {
                continue;
            }
            let upper = trimmed.to_ascii_uppercase();
            let is_vigem = upper.contains("VID_045E&PID_028E") || upper.contains("VIGEM");
            let is_xinput_or_gamepad = upper.contains("IG_")
                || upper.contains("VID_04B4")
                || upper.contains("VID_37D7")
                || upper.contains("VID_2F24");
            if !is_vigem && is_xinput_or_gamepad {
                if run_cli(&cli, &["--dev-hide", trimmed]).is_ok() {
                    to_hide.push(trimmed.to_string());
                }
            }
        }
    }

    if !to_hide.is_empty() {
        run_cli(&cli, &["--cloak-on"])?;
    }

    let mut st = HIDHIDE_STATE.lock();
    st.cli_path = Some(cli);
    st.hidden_instances = to_hide.clone();
    st.cloaked = !to_hide.is_empty();
    Ok(to_hide)
}

/// Failsafe restore: turn cloak off and unhide all devices we hid. Safe to call multiple times or from panic/ctrl-c.
pub fn restore_cloak_failsafe() {
    let mut st = HIDHIDE_STATE.lock();
    let cli = st.cli_path.clone().or_else(locate_hidhide_cli);
    if let Some(cli_path) = cli {
        let _ = run_cli(&cli_path, &["--cloak-off"]);
        for inst in st.hidden_instances.drain(..) {
            let _ = run_cli(&cli_path, &["--dev-unhide", &inst]);
        }
    }
    st.cloaked = false;
}
