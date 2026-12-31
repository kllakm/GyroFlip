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
        r"C:\Program Files\Nefarius Software Solutions e.U.\HidHide\x64\HidHideCLI.exe",
        r"C:\Program Files\Nefarius Software Solutions e.U.\HidHideCLI\HidHideCLI.exe",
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

pub fn locate_space_station_dir(configured_path: &str) -> Option<PathBuf> {
    if !configured_path.is_empty() {
        let p = PathBuf::from(configured_path);
        if p.is_file() {
            return p.parent().map(PathBuf::from);
        }
        if p.is_dir() {
            return Some(p);
        }
    }
    let candidates = [
        r"C:\Program Files (x86)\Flydigi Space Station",
        r"C:\Program Files\Flydigi Space Station",
        r"C:\Program Files (x86)\Flydigi\Space Station",
        r"C:\Program Files\Flydigi\Space Station",
    ];
    for p in candidates {
        let pb = PathBuf::from(p);
        if pb.is_dir() {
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

fn collect_instance_paths_from_json(val: &serde_json::Value, parent_friendly: &str, out: &mut Vec<(String, String)>) {
    match val {
        serde_json::Value::Array(arr) => {
            for item in arr {
                collect_instance_paths_from_json(item, parent_friendly, out);
            }
        }
        serde_json::Value::Object(map) => {
            let friendly = map
                .get("friendlyName")
                .or_else(|| map.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or(parent_friendly);

            for key in [
                "deviceInstancePath",
                "baseContainerDeviceInstancePath",
                "instanceId",
                "deviceId",
            ] {
                if let Some(inst) = map.get(key).and_then(|v| v.as_str()) {
                    let trimmed = inst.trim();
                    if !trimmed.is_empty() {
                        out.push((trimmed.to_string(), friendly.to_string()));
                    }
                }
            }

            for (_, v) in map {
                if v.is_array() || v.is_object() {
                    collect_instance_paths_from_json(v, friendly, out);
                }
            }
        }
        serde_json::Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.contains('\\') && (trimmed.to_ascii_uppercase().starts_with("HID\\") || trimmed.to_ascii_uppercase().starts_with("USB\\")) {
                out.push((trimmed.to_string(), parent_friendly.to_string()));
            }
        }
        _ => {}
    }
}

fn whitelist_dir_exes(cli: &Path, dir: &Path, depth: u8) {
    if depth > 2 {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if ext.eq_ignore_ascii_case("exe") {
                        if let Some(s) = p.to_str() {
                            let _ = run_cli(cli, &["--app-reg", s]);
                        }
                    }
                }
            } else if p.is_dir() {
                whitelist_dir_exes(cli, &p, depth + 1);
            }
        }
    }
}

/// Enable HidHide cloaking: whitelist GyroFlip + all Flydigi Space Station EXEs/services,
/// hide physical controller instances, and turn cloak on.
pub fn engage_cloak(space_station_hint: &str) -> Result<Vec<String>, String> {
    let Some(cli) = locate_hidhide_cli() else {
        return Err("HidHideCLI.exe not found".to_string());
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(s) = exe.to_str() {
            let _ = run_cli(&cli, &["--app-reg", s]);
        }
    }
    if let Some(ss_dir) = locate_space_station_dir(space_station_hint) {
        whitelist_dir_exes(&cli, &ss_dir, 0);
    }

    // Also whitelist any running Flydigi service/process outside the default install folder
    if let Ok(out) = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Get-Process | Where-Object { $_.Path -and $_.Path -match 'flydigi|spacestation' } | Select-Object -ExpandProperty Path -Unique",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let p = line.trim();
            if !p.is_empty() {
                let _ = run_cli(&cli, &["--app-reg", p]);
            }
        }
    }

    // HidHideCLI v1.5+ --dev-gaming outputs JSON (often with nested `devices` arrays).
    let dev_json = run_cli(&cli, &["--dev-gaming"])
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| run_cli(&cli, &["--dev-list"]).ok())
        .unwrap_or_default();

    let mut candidates: Vec<(String, String)> = Vec::new();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&dev_json) {
        collect_instance_paths_from_json(&val, "", &mut candidates);
    } else {
        for line in dev_json.lines() {
            let trimmed = line.trim().trim_matches('"');
            if !trimmed.is_empty() && !trimmed.starts_with('{') && !trimmed.starts_with('[') {
                candidates.push((trimmed.to_string(), String::new()));
            }
        }
    }

    let mut vid_pids: Vec<String> = Vec::new();
    for (inst, _) in &candidates {
        let upper = inst.to_ascii_uppercase();
        if upper.contains("VIGEM") || upper.contains("ROOT\\") || upper.contains("VID_045E&PID_028E") {
            continue;
        }
        if let Some(pos) = upper.find("VID_") {
            let slice = &upper[pos..];
            if slice.len() >= 17 && slice[8..].starts_with("&PID_") {
                let vp = slice[..17].to_string();
                if !vid_pids.contains(&vp) {
                    vid_pids.push(vp);
                }
            }
        }
    }

    // Also query PnP devices for USB\...&MI_00 (XnaComposite) and &IG_00 nodes that --dev-gaming omits.
    for vp in &vid_pids {
        let cmd = format!(
            "Get-PnpDevice -PresentOnly | Where-Object {{ $_.InstanceId -match '{}' -and $_.InstanceId -match '(MI_00|IG_)' }} | Select-Object -ExpandProperty InstanceId",
            vp
        );
        if let Ok(out) = Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    candidates.push((trimmed.to_string(), String::new()));
                }
            }
        }
    }

    // Clean up any leftover root-USB hide rules from older builds
    if let Ok(existing) = run_cli(&cli, &["--dev-list"]) {
        for line in existing.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("--dev-hide ") {
                let inst = rest.trim().trim_matches('"');
                let upper = inst.to_ascii_uppercase();
                let keep = upper.starts_with("HID\\") || upper.contains("&IG_") || upper.contains("&MI_00");
                if !keep {
                    let _ = run_cli(&cli, &["--dev-unhide", inst]);
                }
            }
        }
    }

    let mut to_hide = Vec::new();
    for (inst, _friendly) in candidates {
        let upper_inst = inst.to_ascii_uppercase();

        // Hide all physical HID\... nodes (including IG_00, MI_01, MI_03 so Steam Input doesn't show
        // "Begin Setup" entries) plus USB\...&MI_00 / &IG_ nodes, while keeping root USB\... unhidden.
        // Whitelisted apps (GyroFlip.exe & Space Station/Service) still have full access.
        let is_vigem_bus = upper_inst.contains("VIGEM")
            || upper_inst.contains("ROOT\\")
            || upper_inst.contains("VID_045E&PID_028E");
        let is_target_node =
            upper_inst.starts_with("HID\\") || upper_inst.contains("&IG_") || upper_inst.contains("&MI_00");

        if !is_vigem_bus && is_target_node && !to_hide.contains(&inst) {
            if run_cli(&cli, &["--dev-hide", &inst]).is_ok() {
                to_hide.push(inst);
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

pub fn get_diagnostics() -> String {
    let Some(cli) = locate_hidhide_cli() else {
        return "HidHideCLI.exe not found in any standard Program Files path or PATH.".to_string();
    };
    let cloak = run_cli(&cli, &["--cloak-state"]).unwrap_or_else(|e| e);
    let dev_list = run_cli(&cli, &["--dev-list"]).unwrap_or_else(|e| e);
    let dev_gaming = run_cli(&cli, &["--dev-gaming"]).unwrap_or_else(|e| e);
    let app_list = run_cli(&cli, &["--app-list"]).unwrap_or_else(|e| e);
    let st = HIDHIDE_STATE.lock();
    format!(
        "CLI: {}\nCloaked(internal): {}\nHidden by GyroFlip: {:?}\n\n--cloak-state:\n{}\n--dev-list:\n{}\n--app-list:\n{}\n--dev-gaming:\n{}",
        cli.display(),
        st.cloaked,
        st.hidden_instances,
        cloak.trim(),
        dev_list.trim(),
        app_list.trim(),
        dev_gaming.trim()
    )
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
