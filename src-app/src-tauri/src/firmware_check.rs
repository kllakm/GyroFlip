use openstation_core::status::DeviceInfo;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirmwareComponentDto {
    pub chip: String,
    pub label: String,
    pub installed: Option<String>,
    pub latest: String,
    pub notes: String,
    #[serde(rename = "isNewer")]
    pub is_newer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirmwareCheckDto {
    pub desktop: Vec<FirmwareComponentDto>,
    #[serde(rename = "webApp")]
    pub web_app: Vec<FirmwareComponentDto>,
    pub note: String,
}

fn chip_label(key: &str) -> &'static str {
    match key {
        "main_chip" => "Controller",
        "dongle_chip" => "Receiver",
        "si_chip" => "SI chip",
        "rf_chip" => "RF chip",
        "trigger_chip" => "Trigger",
        "screen_chip" => "Screen",
        "adc_chip" => "ADC",
        _ => "Component",
    }
}

fn translate_note(note: &str) -> String {
    match note.trim() {
        "修复部分已知问题" => "Fixes some known issues.".to_string(),
        "优化连接稳定性" => "Improves connection stability.".to_string(),
        other => other.to_string(),
    }
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u32> {
        s.split('.').filter_map(|p| p.parse::<u32>().ok()).collect()
    };
    let pa = parse(a);
    let pb = parse(b);
    let n = pa.len().max(pb.len());
    for i in 0..n {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

pub fn check_updates(info: &DeviceInfo) -> Result<FirmwareCheckDto, String> {
    let desktop = query_line(info, "4.2.2.3")?;
    let web_app = query_line(info, "5.0.0.0").unwrap_or_default();
    let note = "Read-only check against Flydigi's public update service. Use the Firmware Upgrade & Rollback Wizard for SHA-256-verified official transitions between 7.1.5.4 (Space Station 4) and 7.2.2.8 (Space Station 5.0).".to_string();
    Ok(FirmwareCheckDto {
        desktop,
        web_app,
        note,
    })
}

/// Queries Flydigi's public update endpoint for the official Main `7.1.5.4` rollback URL.
pub fn query_rollback_main_url() -> Result<String, String> {
    let body = json!({
        "device_code": "f5",
        "device_id": 130,
        "app_version": "4.2.2.3",
        "main_chip": "7.0.0.0",
        "dongle_chip": "",
        "si_chip": "",
        "rf_chip": "",
        "trigger_chip": "",
    });
    let payload = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
    let raw = winhttp_post_json("api.flydigi.com", "/pc/Update/firmware", &payload)?;
    let parsed: Value = serde_json::from_slice(&raw)
        .map_err(|e| format!("Invalid update response JSON: {e}"))?;
    parsed
        .get("data")
        .and_then(|d| d.get("chip_list"))
        .and_then(|c| c.get("main_chip"))
        .and_then(|m| m.get("url"))
        .and_then(|u| u.as_str())
        .filter(|s| s.starts_with("https://"))
        .map(|s| s.to_string())
        .ok_or_else(|| "Flydigi update service did not return a Main 7.1.5.4 URL.".to_string())
}

fn query_line(info: &DeviceInfo, app_version: &str) -> Result<Vec<FirmwareComponentDto>, String> {
    let mut installed = BTreeMap::new();
    installed.insert("main_chip", info.firmware.clone());
    installed.insert("dongle_chip", info.receiver_firmware.clone());
    installed.insert("si_chip", info.si_firmware.clone());
    installed.insert("rf_chip", info.rf_firmware.clone());
    installed.insert("trigger_chip", info.trigger_firmware.clone());

    let body = json!({
        "device_code": "f5",
        "device_id": info.device_type,
        "app_version": app_version,
        "main_chip": info.firmware.as_deref().unwrap_or(""),
        "dongle_chip": info.receiver_firmware.as_deref().unwrap_or(""),
        "si_chip": info.si_firmware.as_deref().unwrap_or(""),
        "rf_chip": info.rf_firmware.as_deref().unwrap_or(""),
        "trigger_chip": info.trigger_firmware.as_deref().unwrap_or(""),
    });
    let payload = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
    let raw = winhttp_post_json("api.flydigi.com", "/pc/Update/firmware", &payload)?;
    let parsed: Value = serde_json::from_slice(&raw)
        .map_err(|e| format!("Invalid update response JSON: {e}"))?;
    let chips = parsed
        .get("data")
        .and_then(|d| d.get("chip_list"))
        .and_then(|c| c.as_object())
        .ok_or_else(|| "Flydigi update service returned an unexpected format.".to_string())?;

    let mut out = Vec::new();
    for (key, entry) in chips {
        let Some(latest) = entry.get("version").and_then(|v| v.as_str()) else {
            continue;
        };
        let inst = installed.get(key.as_str()).cloned().flatten();
        let is_newer = match inst.as_deref() {
            Some(cur) => compare_versions(latest, cur) == std::cmp::Ordering::Greater,
            None => true,
        };
        let notes = entry
            .get("info")
            .and_then(|v| v.as_str())
            .map(translate_note)
            .unwrap_or_default();
        out.push(FirmwareComponentDto {
            chip: key.clone(),
            label: chip_label(key).to_string(),
            installed: inst,
            latest: latest.to_string(),
            notes,
            is_newer,
        });
    }
    out.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(out)
}

#[cfg(windows)]
fn winhttp_post_json(host: &str, path: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let agent = wide("OpenStation/0.1.0");
    let w_host = wide(host);
    let w_verb = wide("POST");
    let w_path = wide(path);
    let w_headers = wide("Content-Type: application/json\r\n");

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed.".to_string());
        }
        let _ = WinHttpSetTimeouts(session, 8000, 8000, 10000, 12000);

        let connect = WinHttpConnect(session, PCWSTR(w_host.as_ptr()), 443, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed.".to_string());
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
            return Err("WinHttpOpenRequest failed.".to_string());
        }

        let headers_slice = &w_headers[..w_headers.len() - 1];
        let ok = WinHttpSendRequest(
            request,
            Some(headers_slice),
            Some(body.as_ptr() as *const c_void),
            body.len() as u32,
            body.len() as u32,
            0,
        )
        .is_ok()
            && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();

        if !ok {
            let _ = WinHttpCloseHandle(request);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("Could not reach Flydigi update service.".to_string());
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
            return Err(format!("Flydigi update service returned HTTP {status}."));
        }

        let mut out = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(request, &mut avail).is_err() || avail == 0 {
                break;
            }
            let mut buf = vec![0u8; avail as usize];
            let mut read: u32 = 0;
            if WinHttpReadData(
                request,
                buf.as_mut_ptr() as *mut c_void,
                avail,
                &mut read,
            )
            .is_err()
            {
                break;
            }
            if read == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
        }

        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);
        Ok(out)
    }
}

#[cfg(not(windows))]
fn winhttp_post_json(_host: &str, _path: &str, _body: &[u8]) -> Result<Vec<u8>, String> {
    Err("Firmware check is only supported on Windows.".to_string())
}
