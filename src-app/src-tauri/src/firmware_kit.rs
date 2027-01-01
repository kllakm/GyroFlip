use crate::firmware_check;
use openstation_core::backup::DeviceBackup;
use openstation_core::device::VaderDevice;
use openstation_core::firmware_updater::{
    can_rollback_main, can_rollback_si, check_console_output, discover_f5_usb_devices,
    plan_controller_upgrade, plan_receiver_upgrade, sha256_file, FirmwarePhaseKind,
    FirmwarePhasePlan, UsbInventory, DONGLE_0485_SHA256, DONGLE_0485_URL,
    FIRMWARE_CONSOLE_SHA256, HIDAPI_DLL_SHA256, INNOEXTRACT_SHA256, INNOEXTRACT_URL,
    INNOEXTRACT_VERSION, JL_DLL_SHA256, MAIN_7154_FALLBACK_URL, MAIN_7154_SHA256, MAIN_7228_SHA256,
    MAIN_7228_URL, RECOVERY_HINT_TEXT, RF_1048_SHA256, RF_1048_URL, SI_3518_SHA256,
    SI_3605_SHA256, SPACE_STATION_MIRROR_URL, SPACE_STATION_SHA256, SPACE_STATION_URL,
    SPACE_STATION_VERSION,
};
use openstation_core::mh_flasher;
use openstation_core::status::DeviceInfo;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KitVerificationDto {
    pub kit_dir: String,
    pub ready: bool,
    pub rollback_ready: bool,
    pub missing: Vec<String>,
    pub verified_count: usize,
    pub total_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirmwareWizardStatusDto {
    pub connected: bool,
    pub is_cable: bool,
    pub is_receiver: bool,
    pub is_admin: bool,
    pub info: Option<DeviceInfo>,
    pub usb: UsbInventory,
    pub kit: KitVerificationDto,
    pub controller_plan: Vec<FirmwarePhasePlan>,
    pub controller_plan_error: Option<String>,
    pub receiver_plan: Vec<FirmwarePhasePlan>,
    pub receiver_plan_error: Option<String>,
    pub can_rollback_main: bool,
    pub rollback_main_reason: Option<String>,
    pub can_rollback_si: bool,
    pub rollback_si_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirmwareProgressDto {
    pub busy: bool,
    pub operation: String,
    pub stage: String,
    pub percent: f32,
    pub current_phase: Option<String>,
    pub message: String,
    pub log_lines: Vec<String>,
    pub error: Option<String>,
    pub wrote_to_flash: bool,
    pub recovery_hint: Option<String>,
    pub done: bool,
}

impl Default for FirmwareProgressDto {
    fn default() -> Self {
        Self {
            busy: false,
            operation: String::new(),
            stage: "idle".to_string(),
            percent: 0.0,
            current_phase: None,
            message: String::new(),
            log_lines: Vec::new(),
            error: None,
            wrote_to_flash: false,
            recovery_hint: None,
            done: false,
        }
    }
}

pub fn kit_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("OpenStation")
        .join("firmware-kit")
}

fn cache_dir() -> PathBuf {
    kit_dir().join("_cache")
}

const REQUIRED_KIT_FILES: &[(&str, &str)] = &[
    ("FirmwareConsole.exe", FIRMWARE_CONSOLE_SHA256),
    ("jl_firmware_upgrade_x64.dll", JL_DLL_SHA256),
    ("hidapi.dll", HIDAPI_DLL_SHA256),
    ("bin/controller/f5/5.0/si_chip_V3605.ufw", SI_3605_SHA256),
    ("bin/controller/f5/4.0/si_chip_V3518.ufw", SI_3518_SHA256),
    ("bin/controller/f5/5.0/rf_chip_V1048.bin", RF_1048_SHA256),
    ("bin/controller/f5/5.0/main_chip_V7228.bin", MAIN_7228_SHA256),
    ("bin/controller/f5/5.0/dongle_chip_V0485.bin", DONGLE_0485_SHA256),
];

const ROLLBACK_MAIN_REL: &str = "bin/controller/f5/4.0/main_chip_V7154.bin";

pub fn verify_kit_files() -> KitVerificationDto {
    let root = kit_dir();
    let mut missing = Vec::new();
    let mut verified = 0usize;

    for &(rel, sha) in REQUIRED_KIT_FILES {
        let p = root.join(rel);
        match sha256_file(&p) {
            Ok(actual) if actual.eq_ignore_ascii_case(sha) => verified += 1,
            _ => missing.push(rel.to_string()),
        }
    }

    let mhtool = root.join("tool").join("mhtool");
    let mhtool_ok = mhtool.is_dir()
        && fs::read_dir(&mhtool)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false);
    if mhtool_ok {
        verified += 1;
    } else {
        missing.push("tool/mhtool/".to_string());
    }

    let rb_main = root.join(ROLLBACK_MAIN_REL);
    let rollback_ready = sha256_file(&rb_main)
        .map(|actual| actual.eq_ignore_ascii_case(MAIN_7154_SHA256))
        .unwrap_or(false);

    let total = REQUIRED_KIT_FILES.len() + 1;
    KitVerificationDto {
        kit_dir: root.to_string_lossy().into_owned(),
        ready: missing.is_empty(),
        rollback_ready,
        missing,
        verified_count: verified,
        total_count: total,
    }
}

#[cfg(windows)]
pub fn is_elevated() -> bool {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut _ as *mut c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

pub fn build_wizard_status(info: Option<&DeviceInfo>) -> FirmwareWizardStatusDto {
    let usb = discover_f5_usb_devices();
    let kit = verify_kit_files();
    let is_admin = is_elevated();
    let Some(di) = info else {
        return FirmwareWizardStatusDto {
            connected: false,
            is_cable: false,
            is_receiver: false,
            is_admin,
            info: None,
            usb,
            kit,
            controller_plan: Vec::new(),
            controller_plan_error: Some("Connect your Vader 5 Pro to inspect firmware.".into()),
            receiver_plan: Vec::new(),
            receiver_plan_error: None,
            can_rollback_main: false,
            rollback_main_reason: Some("Controller not connected.".into()),
            can_rollback_si: false,
            rollback_si_reason: Some("Controller not connected.".into()),
        };
    };

    let (controller_plan, controller_plan_error) = match plan_controller_upgrade(di) {
        Ok(p) => (p, None),
        Err(e) => (Vec::new(), Some(e.to_string())),
    };
    let (receiver_plan, receiver_plan_error) = match plan_receiver_upgrade(di) {
        Ok(p) => (p, None),
        Err(e) => (Vec::new(), Some(e.to_string())),
    };
    let rb_main = can_rollback_main(di);
    let rb_si = can_rollback_si(di);

    FirmwareWizardStatusDto {
        connected: true,
        is_cable: di.is_cable(),
        is_receiver: di.is_receiver(),
        is_admin,
        info: Some(di.clone()),
        usb,
        kit,
        controller_plan,
        controller_plan_error,
        receiver_plan,
        receiver_plan_error,
        can_rollback_main: rb_main.is_ok(),
        rollback_main_reason: rb_main.err().map(|e| e.to_string()),
        can_rollback_si: rb_si.is_ok(),
        rollback_si_reason: rb_si.err().map(|e| e.to_string()),
    }
}

fn push_log(progress: &Arc<Mutex<FirmwareProgressDto>>, line: impl Into<String>) {
    let mut p = progress.lock();
    p.log_lines.push(line.into());
    if p.log_lines.len() > 200 {
        let excess = p.log_lines.len() - 200;
        p.log_lines.drain(0..excess);
    }
}

fn set_status(
    progress: &Arc<Mutex<FirmwareProgressDto>>,
    stage: &str,
    percent: f32,
    message: impl Into<String>,
) {
    let mut p = progress.lock();
    p.stage = stage.to_string();
    p.percent = percent.clamp(0.0, 100.0);
    p.message = message.into();
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let dest_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else {
            fs::copy(entry.path(), &dest_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn verify_or_download(
    url: &str,
    fallback_url: Option<&str>,
    dest: &Path,
    expected_sha: &str,
    label: &str,
    progress: &Arc<Mutex<FirmwareProgressDto>>,
    base_pct: f32,
    span_pct: f32,
) -> Result<(), String> {
    if sha256_file(dest)
        .map(|h| h.eq_ignore_ascii_case(expected_sha))
        .unwrap_or(false)
    {
        push_log(progress, format!("Verified cached {label}."));
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    push_log(progress, format!("Downloading {label}..."));
    let first = winhttp_download_to_file(url, dest, expected_sha, label, progress, base_pct, span_pct);
    match first {
        Ok(()) => {
            push_log(progress, format!("Verified SHA-256 for {label}."));
            Ok(())
        }
        Err(e1) => {
            if let Some(fb) = fallback_url {
                push_log(progress, format!("Primary failed ({e1}); trying Flydigi mirror..."));
                winhttp_download_to_file(fb, dest, expected_sha, label, progress, base_pct, span_pct)?;
                push_log(progress, format!("Verified SHA-256 for {label} (mirror)."));
                Ok(())
            } else {
                Err(e1)
            }
        }
    }
}

pub fn prepare_kit_blocking(
    progress: Arc<Mutex<FirmwareProgressDto>>,
    local_installer: Option<String>,
) {
    let run_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
        let root = kit_dir();
        let cache = cache_dir();
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        fs::create_dir_all(&cache).map_err(|e| e.to_string())?;

        // 1. Check if Space Station 4.2.2.3 extraction is needed
        set_status(&progress, "verifying", 5.0, "Checking FirmwareConsole & DLLs...");
        let need_ss = [
            ("FirmwareConsole.exe", FIRMWARE_CONSOLE_SHA256),
            ("jl_firmware_upgrade_x64.dll", JL_DLL_SHA256),
            ("hidapi.dll", HIDAPI_DLL_SHA256),
            ("bin/controller/f5/5.0/si_chip_V3605.ufw", SI_3605_SHA256),
            ("bin/controller/f5/4.0/si_chip_V3518.ufw", SI_3518_SHA256),
        ]
        .iter()
        .any(|&(rel, sha)| {
            !sha256_file(&root.join(rel))
                .map(|h| h.eq_ignore_ascii_case(sha))
                .unwrap_or(false)
        }) || !root.join("tool").join("mhtool").is_dir();

        if need_ss {
            set_status(&progress, "downloading", 4.0, "Downloading innoextract v1.13.0...");
            let inno_path = cache.join(format!("innoextract-{INNOEXTRACT_VERSION}-windows-amd64.exe"));
            verify_or_download(
                INNOEXTRACT_URL,
                None,
                &inno_path,
                INNOEXTRACT_SHA256,
                "innoextract.exe",
                &progress,
                4.0,
                8.0,
            )?;

            let mut downloaded_installer = false;
            let installer_path = if let Some(ref custom) = local_installer {
                let trimmed = custom.trim().trim_matches('"');
                if !trimmed.is_empty() {
                    let p = PathBuf::from(trimmed);
                    set_status(&progress, "verifying", 14.0, "Verifying local Space Station 4.2.2.3 installer...");
                    let actual = sha256_file(&p).map_err(|e| format!("Could not read installer: {e}"))?;
                    if !actual.eq_ignore_ascii_case(SPACE_STATION_SHA256) {
                        return Err(format!(
                            "Installer SHA-256 mismatch (expected official Space Station {SPACE_STATION_VERSION})."
                        ));
                    }
                    p
                } else {
                    downloaded_installer = true;
                    let p = cache.join(format!("SpaceStation_setup_{SPACE_STATION_VERSION}.exe"));
                    verify_or_download(
                        SPACE_STATION_URL,
                        Some(SPACE_STATION_MIRROR_URL),
                        &p,
                        SPACE_STATION_SHA256,
                        "Space Station 4.2.2.3 installer",
                        &progress,
                        14.0,
                        48.0,
                    )?;
                    p
                }
            } else {
                downloaded_installer = true;
                let p = cache.join(format!("SpaceStation_setup_{SPACE_STATION_VERSION}.exe"));
                verify_or_download(
                    SPACE_STATION_URL,
                    Some(SPACE_STATION_MIRROR_URL),
                    &p,
                    SPACE_STATION_SHA256,
                    "Space Station 4.2.2.3 installer",
                    &progress,
                    14.0,
                    48.0,
                )?;
                p
            };

            set_status(&progress, "extracting", 64.0, "Extracting firmware helper files (never installed)...");
            let extract_dir = cache.join("ss-extract-tmp");
            if extract_dir.exists() {
                let _ = fs::remove_dir_all(&extract_dir);
            }
            fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;

            let out = Command::new(&inno_path)
                .args([
                    "--extract",
                    "--output-dir",
                    &extract_dir.to_string_lossy(),
                    &installer_path.to_string_lossy(),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Failed to run innoextract.exe: {e}"))?;

            if !out.status.success() {
                let _ = fs::remove_dir_all(&extract_dir);
                return Err(format!(
                    "innoextract failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }

            let fw_src = extract_dir.join("app").join("firmware");
            if !fw_src.is_dir() {
                let _ = fs::remove_dir_all(&extract_dir);
                return Err("Extracted installer did not contain app/firmware.".into());
            }

            for (src_rel, dst_rel, expected) in [
                ("FirmwareConsole.exe", "FirmwareConsole.exe", FIRMWARE_CONSOLE_SHA256),
                ("jl_firmware_upgrade_x64.dll", "jl_firmware_upgrade_x64.dll", JL_DLL_SHA256),
                ("hidapi.dll", "hidapi.dll", HIDAPI_DLL_SHA256),
                (
                    "bin/controller/f5/5.0/si_chip_V3605.ufw",
                    "bin/controller/f5/5.0/si_chip_V3605.ufw",
                    SI_3605_SHA256,
                ),
                (
                    "bin/controller/f5/4.0/si_chip_V3518.ufw",
                    "bin/controller/f5/4.0/si_chip_V3518.ufw",
                    SI_3518_SHA256,
                ),
            ] {
                let s = fw_src.join(src_rel);
                let actual = sha256_file(&s).map_err(|e| format!("Missing {src_rel}: {e}"))?;
                if !actual.eq_ignore_ascii_case(expected) {
                    let _ = fs::remove_dir_all(&extract_dir);
                    return Err(format!("Extracted file SHA-256 mismatch: {src_rel}"));
                }
                let d = root.join(dst_rel);
                if let Some(parent) = d.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fs::copy(&s, &d).map_err(|e| e.to_string())?;
                push_log(&progress, format!("Extracted & verified {dst_rel}."));
            }

            let mh_src = fw_src.join("tool").join("mhtool");
            if mh_src.is_dir() {
                copy_dir_recursive(&mh_src, &root.join("tool").join("mhtool"))?;
                push_log(&progress, "Extracted tool/mhtool helper directory.");
            }

            let _ = fs::remove_dir_all(&extract_dir);
            if downloaded_installer {
                let _ = fs::remove_file(&installer_path);
                push_log(&progress, "Removed temporary Space Station installer.");
            }
        }

        // 2. Download & verify official CDN firmware images
        set_status(&progress, "verifying", 40.0, "Verifying RF, Main & Receiver images...");
        verify_or_download(
            RF_1048_URL,
            None,
            &root.join("bin/controller/f5/5.0/rf_chip_V1048.bin"),
            RF_1048_SHA256,
            "RF 1.0.4.8",
            &progress,
            45.0,
            10.0,
        )?;
        verify_or_download(
            MAIN_7228_URL,
            None,
            &root.join("bin/controller/f5/5.0/main_chip_V7228.bin"),
            MAIN_7228_SHA256,
            "Main 7.2.2.8",
            &progress,
            55.0,
            12.0,
        )?;
        verify_or_download(
            DONGLE_0485_URL,
            None,
            &root.join("bin/controller/f5/5.0/dongle_chip_V0485.bin"),
            DONGLE_0485_SHA256,
            "Receiver 0.4.8.5",
            &progress,
            67.0,
            10.0,
        )?;

        // 3. Optional Main 7.1.5.4 rollback image from api.flydigi.com (with SHA-256-pinned stock fallback)
        set_status(&progress, "verifying", 80.0, "Checking Main 7.1.5.4 rollback image...");
        let rb_dest = root.join(ROLLBACK_MAIN_REL);
        if !sha256_file(&rb_dest)
            .map(|h| h.eq_ignore_ascii_case(MAIN_7154_SHA256))
            .unwrap_or(false)
        {
            let fetched_primary = match firmware_check::query_rollback_main_url() {
                Ok(url) => verify_or_download(
                    &url,
                    Some(MAIN_7154_FALLBACK_URL),
                    &rb_dest,
                    MAIN_7154_SHA256,
                    "Main 7.1.5.4 (rollback)",
                    &progress,
                    82.0,
                    12.0,
                )
                .is_ok(),
                Err(e) => {
                    push_log(
                        &progress,
                        format!("Note: Flydigi rollback query unavailable ({e}); trying SHA-256-pinned stock archive..."),
                    );
                    false
                }
            };
            if !fetched_primary {
                if let Err(e) = verify_or_download(
                    MAIN_7154_FALLBACK_URL,
                    None,
                    &rb_dest,
                    MAIN_7154_SHA256,
                    "Main 7.1.5.4 (rollback)",
                    &progress,
                    82.0,
                    12.0,
                ) {
                    push_log(&progress, format!("Note: rollback Main 7.1.5.4 skipped ({e})."));
                }
            }
        }

        set_status(&progress, "verifying", 95.0, "Finalizing verification...");
        let check = verify_kit_files();
        if !check.ready {
            return Err(format!("Kit incomplete: {}", check.missing.join(", ")));
        }
        set_status(&progress, "done", 100.0, "Official firmware kit verified and ready.");
        Ok(())
    }));

    let res = match run_result {
        Ok(inner) => inner,
        Err(payload) => Err(format!(
            "Internal error during kit verification: {}",
            panic_message(payload)
        )),
    };

    let mut p = progress.lock();
    p.busy = false;
    match res {
        Ok(()) => {
            p.done = true;
            p.error = None;
        }
        Err(e) => {
            p.stage = "error".to_string();
            p.error = Some(e.clone());
            p.message = e;
        }
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unexpected panic".to_string()
    }
}

fn parse_progress_percent(line: &str) -> Option<f32> {
    let lower = line.to_ascii_lowercase();
    let idx = lower.find("progress:")?;
    let rest = line[idx + "progress:".len()..].trim_start();
    let num_end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    if num_end == 0 {
        return None;
    }
    let val = rest[..num_end].parse::<f32>().ok()?;
    if (0.0..=100.0).contains(&val) {
        Some(val)
    } else {
        None
    }
}

fn wait_for_controller_predicate<F>(timeout: Duration, pred: F) -> Result<DeviceInfo, String>
where
    F: Fn(&DeviceInfo) -> bool,
{
    let deadline = Instant::now() + timeout;
    let mut last_err = String::new();
    while Instant::now() < deadline {
        match VaderDevice::open_info_only() {
            Ok(dev) => {
                if let Some(info) = dev.info.clone() {
                    dev.close();
                    if pred(&info) {
                        return Ok(info);
                    }
                    last_err = format!(
                        "Device returned Main {} / SI {} / RF {} / Dongle {}",
                        info.firmware.as_deref().unwrap_or("?"),
                        info.si_firmware.as_deref().unwrap_or("?"),
                        info.rf_firmware.as_deref().unwrap_or("?"),
                        info.receiver_firmware.as_deref().unwrap_or("?")
                    );
                } else {
                    dev.close();
                }
            }
            Err(e) => last_err = e.to_string(),
        }
        thread::sleep(Duration::from_millis(600));
    }
    Err(format!("Controller did not reconnect as expected ({last_err})."))
}

fn wait_for_usb_condition<F>(timeout: Duration, pred: F, label: &str) -> Result<(), String>
where
    F: Fn(&UsbInventory) -> bool,
{
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let inv = discover_f5_usb_devices();
        if pred(&inv) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(400));
    }
    Err(format!("Timed out waiting for {label}."))
}

fn run_firmware_console(
    phase: &FirmwarePhasePlan,
    progress: &Arc<Mutex<FirmwareProgressDto>>,
    base_pct: f32,
    span_pct: f32,
) -> Result<(), String> {
    let root = kit_dir();
    let exe = root.join("FirmwareConsole.exe");
    let asset = root.join(&phase.asset_rel_path);
    let actual = sha256_file(&asset).map_err(|e| format!("Missing asset: {e}"))?;
    if !actual.eq_ignore_ascii_case(&phase.expected_sha256) {
        return Err(format!("Asset SHA-256 mismatch before flash: {}", phase.asset_rel_path));
    }
    push_log(progress, format!("Running FirmwareConsole.exe for {}...", phase.label));

    let mut child = Command::new(&exe)
        .current_dir(&root)
        .args([
            "--device_id",
            "f5",
            "--chip_module",
            &phase.chip_module.to_string(),
            "--chip_type",
            &phase.chip_type.to_string(),
            "--url",
            &asset.to_string_lossy(),
            "--vendor_id",
            "37d7",
            "--product_id",
            "2401",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to start FirmwareConsole.exe: {e}"))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let p_out = progress.clone();
    let phase_label = phase.label.clone();

    let out_thread = thread::spawn(move || -> String {
        let mut buf = String::new();
        if let Some(pipe) = stdout_pipe {
            let reader = BufReader::new(pipe);
            for line_res in reader.lines() {
                if let Ok(line) = line_res {
                    let t = line.trim();
                    if !t.is_empty() {
                        push_log(&p_out, t.to_string());
                        if let Some(pct) = parse_progress_percent(t) {
                            let mapped = base_pct + span_pct * (0.3 + (pct / 100.0) * 0.55);
                            set_status(
                                &p_out,
                                "upgrading",
                                mapped,
                                format!("Flashing {phase_label}... ({}%)", pct.round()),
                            );
                        }
                        buf.push_str(t);
                        buf.push('\n');
                    }
                }
            }
        }
        buf
    });

    let p_err = progress.clone();
    let err_thread = thread::spawn(move || -> String {
        let mut buf = String::new();
        if let Some(mut pipe) = stderr_pipe {
            let _ = pipe.read_to_string(&mut buf);
            let trimmed = buf.trim();
            if !trimmed.is_empty() {
                push_log(&p_err, format!("stderr: {trimmed}"));
            }
        }
        buf
    });

    let timeout = Duration::from_secs(240);
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_thread.join();
                    let _ = err_thread.join();
                    return Err("FirmwareConsole.exe timed out after 240s.".into());
                }
                thread::sleep(Duration::from_millis(200));
            }
            Err(e) => {
                let _ = out_thread.join();
                let _ = err_thread.join();
                return Err(format!("Failed while waiting for FirmwareConsole.exe: {e}"));
            }
        }
    };

    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    let code = status.code().unwrap_or(-1);
    check_console_output(code, &stdout, &stderr).map_err(|e| e.to_string())
}

pub fn execute_operation_blocking(
    operation: String,
    progress: Arc<Mutex<FirmwareProgressDto>>,
    pre_backup_info: Option<(DeviceInfo, Option<String>, Vec<openstation_core::backup::ProfileSnapshot>)>,
    disconnect_cb: impl FnOnce(),
) {
    let mut wrote_to_flash = false;
    let run_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
        set_status(&progress, "preflight", 2.0, "Verifying kit checksums...");
        let kit = verify_kit_files();
        if !kit.ready && operation != "rollback_main" {
            return Err("Official firmware kit is incomplete. Run Step 1 first.".into());
        }
        if operation == "rollback_main" && !kit.rollback_ready {
            return Err("Main 7.1.5.4 rollback image is not downloaded/verified yet. Run Step 1 first.".into());
        }

        // 1. Pre-flash profile backup
        set_status(&progress, "preflight", 4.0, "Saving profile backup...");
        if let Some((di, uid, snaps)) = pre_backup_info {
            if !snaps.is_empty() {
                let backup = DeviceBackup::from_snapshots(&di, uid, &snaps);
                if let Ok(path) = backup.save_default("pre-fw-backup") {
                    push_log(
                        &progress,
                        format!(
                            "Saved pre-flash backup ({}).",
                            path.file_name().unwrap_or_default().to_string_lossy()
                        ),
                    );
                }
            }
        }

        // 2. USB isolation check
        set_status(&progress, "preflight", 6.0, "Checking connected USB devices...");
        let inv = discover_f5_usb_devices();
        if inv.br23_present || inv.mh_dfu_present {
            return Err("A bootloader device (BR23 or MH DFU) is already attached. Unplug USB-C, power cycle the controller, and retry.".into());
        }
        if inv.vader_count != 1 {
            return Err(format!(
                "Expected exactly 1 Vader 5 Pro USB device, found {}. Unplug the 2.4 GHz receiver when updating via USB-C.",
                inv.vader_count
            ));
        }

        // 3. Release OpenStation's HID handle cleanly
        set_status(&progress, "releasing", 8.0, "Releasing controller handle...");
        disconnect_cb();
        thread::sleep(Duration::from_millis(500));

        // 4. Open fresh handle & build verified plan
        set_status(&progress, "preflight", 12.0, "Reading live firmware state...");
        let live = VaderDevice::open_info_only().map_err(|e| e.to_string())?;
        let live_info = live
            .info
            .clone()
            .ok_or_else(|| "Could not read controller firmware state.".to_string())?;
        let phases: Vec<FirmwarePhasePlan> = match operation.as_str() {
            "controller" => plan_controller_upgrade(&live_info).map_err(|e| e.to_string())?,
            "receiver" => plan_receiver_upgrade(&live_info).map_err(|e| e.to_string())?,
            "rollback_main" => {
                can_rollback_main(&live_info).map_err(|e| e.to_string())?;
                vec![FirmwarePhasePlan {
                    kind: FirmwarePhaseKind::RollbackMain,
                    label: "Main MCU Rollback to 7.1.5.4".to_string(),
                    chip_module: 0,
                    chip_type: 5,
                    asset_rel_path: ROLLBACK_MAIN_REL.to_string(),
                    expected_sha256: MAIN_7154_SHA256.to_string(),
                    target_version: "7.1.5.4".to_string(),
                    skipped: false,
                    reason: "Megahunt spare-slot flash with full read-back verification".into(),
                }]
            }
            "rollback_si" => {
                can_rollback_si(&live_info).map_err(|e| e.to_string())?;
                vec![FirmwarePhasePlan {
                    kind: FirmwarePhaseKind::RollbackSi,
                    label: "SI / Jieli BR23 Rollback to 3.5.1.8".to_string(),
                    chip_module: 2,
                    chip_type: 9,
                    asset_rel_path: "bin/controller/f5/4.0/si_chip_V3518.ufw".to_string(),
                    expected_sha256: SI_3518_SHA256.to_string(),
                    target_version: "3.5.1.8".to_string(),
                    skipped: false,
                    reason: "Restore official stock SI 3.5.1.8".into(),
                }]
            }
            other => return Err(format!("Unknown firmware operation: {other}")),
        };
        live.close();

        let active_phases: Vec<FirmwarePhasePlan> =
            phases.into_iter().filter(|p| !p.skipped).collect();
        if active_phases.is_empty() {
            set_status(&progress, "done", 100.0, "All target chips are already up to date.");
            return Ok(());
        }

        // Gate SI/BR23 operations on Windows Administrator privileges before touching USB.
        let needs_admin = active_phases
            .iter()
            .any(|p| matches!(p.kind, FirmwarePhaseKind::Si | FirmwarePhaseKind::RollbackSi));
        if needs_admin && !is_elevated() {
            return Err("Administrator privileges are required for the SI (BR23) update. Click 'Restart as Administrator' and try again.".into());
        }

        let total_steps = active_phases.len() as f32;
        for (idx, phase) in active_phases.iter().enumerate() {
            let base_pct = (idx as f32 / total_steps) * 85.0 + 12.0;
            let span_pct = 85.0 / total_steps;
            {
                let mut p = progress.lock();
                p.current_phase = Some(phase.label.clone());
            }

            set_status(
                &progress,
                "switching_usb",
                base_pct,
                format!("Switching {} into update mode...", phase.label),
            );
            push_log(&progress, format!("--- Phase {}: {} ---", idx + 1, phase.label));

            // Re-open fresh handle and send strictly gated 0x1F switch
            let dev = VaderDevice::open_info_only().map_err(|e| e.to_string())?;
            dev.send_bootloader_switch(phase.chip_module)
                .map_err(|e| e.to_string())?;
            dev.close();
            thread::sleep(Duration::from_secs(5));

            if matches!(phase.kind, FirmwarePhaseKind::Si | FirmwarePhaseKind::RollbackSi) {
                set_status(
                    &progress,
                    "awaiting_bootloader",
                    base_pct + span_pct * 0.15,
                    "Waiting for BR23 bootloader (4C4A:2342)...",
                );
                wait_for_usb_condition(
                    Duration::from_secs(45),
                    |inv| inv.br23_present,
                    "BR23 bootloader (4C4A:2342)",
                )?;
                set_status(
                    &progress,
                    "upgrading",
                    base_pct + span_pct * 0.3,
                    format!("Flashing {} via official FirmwareConsole.exe...", phase.label),
                );
                wrote_to_flash = true;
                run_firmware_console(phase, &progress, base_pct, span_pct)?;
            } else if phase.kind == FirmwarePhaseKind::RollbackMain {
                set_status(
                    &progress,
                    "awaiting_bootloader",
                    base_pct + span_pct * 0.15,
                    "Waiting for Megahunt DFU bootloader (0483:5720)...",
                );
                wait_for_usb_condition(
                    Duration::from_secs(30),
                    |inv| inv.mh_dfu_present,
                    "Megahunt DFU (0483:5720)",
                )?;
                let image = fs::read(kit_dir().join(&phase.asset_rel_path))
                    .map_err(|e| format!("Could not read Main 7.1.5.4 image: {e}"))?;
                wrote_to_flash = true;
                mh_flasher::flash_spare_slot_verified(&image, MAIN_7154_SHA256, false, |frac, msg| {
                    set_status(&progress, "upgrading", base_pct + span_pct * (0.15 + frac * 0.7), msg);
                })
                .map_err(|e| e.to_string())?;
            } else {
                set_status(
                    &progress,
                    "upgrading",
                    base_pct + span_pct * 0.3,
                    format!("Flashing {} via official FirmwareConsole.exe...", phase.label),
                );
                wrote_to_flash = true;
                run_firmware_console(phase, &progress, base_pct, span_pct)?;
            }

            set_status(
                &progress,
                "awaiting_reconnect",
                base_pct + span_pct * 0.85,
                format!("Waiting for controller to reboot after {}...", phase.label),
            );
            let new_info = wait_for_controller_predicate(Duration::from_secs(45), |info| {
                openstation_core::firmware_updater::verify_after_phase(phase.kind, info).is_ok()
            })?;
            push_log(
                &progress,
                format!(
                    "Verified {} (Main {} / SI {} / RF {} / Dongle {}).",
                    phase.label,
                    new_info.firmware.as_deref().unwrap_or("?"),
                    new_info.si_firmware.as_deref().unwrap_or("?"),
                    new_info.rf_firmware.as_deref().unwrap_or("?"),
                    new_info.receiver_firmware.as_deref().unwrap_or("?"),
                ),
            );
        }

        set_status(&progress, "done", 100.0, "Firmware update completed and verified!");
        Ok(())
    }));

    let res = match run_result {
        Ok(inner) => inner,
        Err(payload) => Err(format!(
            "Internal error during firmware operation: {}",
            panic_message(payload)
        )),
    };

    let mut p = progress.lock();
    p.busy = false;
    p.wrote_to_flash = wrote_to_flash;
    match res {
        Ok(()) => {
            p.done = true;
            p.error = None;
            p.recovery_hint = None;
        }
        Err(e) => {
            p.stage = "error".to_string();
            p.error = Some(e.clone());
            p.message = e;
            p.recovery_hint = Some(if wrote_to_flash {
                "If the controller does not respond after reboot: unplug USB-C, hold Start for 8 seconds until the LED stops flashing and turns off, wait 20 seconds, reconnect directly to a motherboard USB port, and click Re-scan & Resume. Do not retry blindly if a partial write occurred.".to_string()
            } else {
                RECOVERY_HINT_TEXT.to_string()
            });
        }
    }
}

// ============================================================================
// Streaming WinHTTP HTTPS downloader (follows 302 redirects automatically)
// ============================================================================

fn parse_https_url(url: &str) -> Result<(String, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| format!("Only HTTPS URLs are allowed: {url}"))?;
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    Ok((host.to_string(), path.to_string()))
}

#[cfg(windows)]
fn winhttp_download_to_file(
    url: &str,
    dest: &Path,
    expected_sha: &str,
    label: &str,
    progress: &Arc<Mutex<FirmwareProgressDto>>,
    base_pct: f32,
    span_pct: f32,
) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE,
    };

    let (host, path) = parse_https_url(url)?;
    let part = dest.with_extension("part");
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let agent = wide("OpenStation/0.1.0");
    let w_host = wide(&host);
    let w_verb = wide("GET");
    let w_path = wide(&path);

    let result = (|| -> Result<(), String> {
        unsafe {
            let session = WinHttpOpen(
                PCWSTR(agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            );
            if session.is_null() {
                return Err("WinHttpOpen failed.".into());
            }
            let _ = WinHttpSetTimeouts(session, 15_000, 15_000, 30_000, 120_000);

            let connect = WinHttpConnect(session, PCWSTR(w_host.as_ptr()), 443, 0);
            if connect.is_null() {
                let _ = WinHttpCloseHandle(session);
                return Err("WinHttpConnect failed.".into());
            }

            let request = WinHttpOpenRequest(
                connect,
                PCWSTR(w_verb.as_ptr()),
                PCWSTR(w_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            );
            if request.is_null() {
                let _ = WinHttpCloseHandle(connect);
                let _ = WinHttpCloseHandle(session);
                return Err("WinHttpOpenRequest failed.".into());
            }

            let ok = WinHttpSendRequest(request, None, None, 0, 0, 0).is_ok()
                && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();
            if !ok {
                let _ = WinHttpCloseHandle(request);
                let _ = WinHttpCloseHandle(connect);
                let _ = WinHttpCloseHandle(session);
                return Err(format!("Could not connect to {host}."));
            }

            let mut status: u32 = 0;
            let mut status_len = std::mem::size_of::<u32>() as u32;
            let _ = WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut c_void),
                &mut status_len,
                std::ptr::null_mut(),
            );
            if status != 200 {
                let _ = WinHttpCloseHandle(request);
                let _ = WinHttpCloseHandle(connect);
                let _ = WinHttpCloseHandle(session);
                return Err(format!("HTTP {status} from {host}."));
            }

            let mut content_len: u32 = 0;
            let mut cl_len = std::mem::size_of::<u32>() as u32;
            let has_cl = WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut content_len as *mut u32 as *mut c_void),
                &mut cl_len,
                std::ptr::null_mut(),
            )
            .is_ok()
                && content_len > 0;

            let mut file = File::create(&part).map_err(|e| e.to_string())?;
            let mut downloaded: u64 = 0;
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut buf = vec![0u8; avail.min(65_536) as usize];
                let mut read: u32 = 0;
                if WinHttpReadData(
                    request,
                    buf.as_mut_ptr() as *mut c_void,
                    buf.len() as u32,
                    &mut read,
                )
                .is_err()
                {
                    let _ = WinHttpCloseHandle(request);
                    let _ = WinHttpCloseHandle(connect);
                    let _ = WinHttpCloseHandle(session);
                    return Err("Download interrupted.".into());
                }
                if read == 0 {
                    break;
                }
                file.write_all(&buf[..read as usize]).map_err(|e| e.to_string())?;
                downloaded += read as u64;
                let frac = if has_cl {
                    (downloaded as f32 / content_len as f32).min(1.0)
                } else {
                    0.5
                };
                set_status(
                    progress,
                    "downloading",
                    base_pct + frac * span_pct,
                    format!("Downloading {label} ({:.1} MB)...", downloaded as f64 / 1_048_576.0),
                );
            }
            drop(file);
            let _ = WinHttpCloseHandle(request);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
        }

        let actual = sha256_file(&part).map_err(|e| e.to_string())?;
        if !actual.eq_ignore_ascii_case(expected_sha) {
            return Err(format!("SHA-256 mismatch for {label}: {actual}"));
        }
        if dest.exists() {
            let _ = fs::remove_file(dest);
        }
        fs::rename(&part, dest).map_err(|e| e.to_string())?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}
