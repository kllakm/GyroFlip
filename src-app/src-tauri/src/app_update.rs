use serde::{Deserialize, Serialize};
use serde_json::Value;

const REPO_HOST: &str = "api.github.com";
const REPO_RELEASE_API_PATH: &str = "/repos/kllakm/OpenStation-for-Vader-5-Pro/releases/latest";
const ALLOWED_URL_PREFIX: &str = "https://github.com/kllakm/OpenStation-for-Vader-5-Pro";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateDto {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub release_notes: String,
}

fn parse_semver(s: &str) -> (u64, u64, u64) {
    let clean = s.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split(['.', '-', '+']);
    let major = parts.next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub fn is_allowed_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed == ALLOWED_URL_PREFIX
        || trimmed.starts_with(&format!("{ALLOWED_URL_PREFIX}/"))
}

pub fn check_latest_release() -> Result<AppUpdateDto, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let raw = winhttp_get_json(REPO_HOST, REPO_RELEASE_API_PATH)?;
    let parsed: Value = serde_json::from_slice(&raw)
        .map_err(|e| format!("Invalid GitHub release JSON: {e}"))?;

    let tag = parsed
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "GitHub release response missing tag_name.".to_string())?;
    let latest = tag.trim().trim_start_matches('v').trim_start_matches('V').to_string();
    let release_url = parsed
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|u| is_allowed_external_url(u))
        .unwrap_or("https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases")
        .to_string();
    let release_notes = parsed
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let download_url = parsed
        .get("assets")
        .and_then(|v| v.as_array())
        .and_then(|assets| select_download_url(assets));

    Ok(AppUpdateDto {
        update_available: is_newer_version(&latest, &current),
        current_version: current,
        latest_version: latest,
        release_url,
        download_url,
        release_notes,
    })
}

fn select_download_url(assets: &[serde_json::Value]) -> Option<String> {
    // Prefer any Setup .exe (including versioned names like OpenStation-Setup-v0.1.5.exe),
    // otherwise fall back to any .exe asset.
    for a in assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = a
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".exe") && lower.contains("setup") && is_allowed_external_url(url) {
            return Some(url.to_string());
        }
    }
    for a in assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = a
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if name.to_ascii_lowercase().ends_with(".exe") && is_allowed_external_url(url) {
            return Some(url.to_string());
        }
    }
    None
}

#[cfg(windows)]
pub fn open_external_url(url: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let trimmed = url.trim();
    if !is_allowed_external_url(trimmed) {
        return Err("Refusing to open untrusted URL.".to_string());
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let w_open = wide("open");
    let w_url = wide(trimmed);
    let rc = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(w_open.as_ptr()),
            PCWSTR(w_url.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if rc.0 as isize <= 32 {
        return Err(format!("Failed to open URL (code {}).", rc.0 as isize));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn open_external_url(_url: &str) -> Result<(), String> {
    Err("Opening URLs is only supported on Windows.".to_string())
}

#[cfg(windows)]
fn winhttp_get_json(host: &str, path: &str) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let agent = wide(&format!("OpenStation/{}", env!("CARGO_PKG_VERSION")));
    let w_host = wide(host);
    let w_verb = wide("GET");
    let w_path = wide(path);
    let w_headers = wide("Accept: application/vnd.github+json\r\n");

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
        let _ = WinHttpSetTimeouts(session, 5000, 5000, 7000, 8000);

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
            None,
            0,
            0,
            0,
        )
        .is_ok()
            && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();

        if !ok {
            let _ = WinHttpCloseHandle(request);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("Could not reach GitHub releases.".to_string());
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
            return Err(format!("GitHub API returned HTTP {status}."));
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
                || read == 0
            {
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
fn winhttp_get_json(_host: &str, _path: &str) -> Result<Vec<u8>, String> {
    Err("Update check is only supported on Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_compare_and_url_allowlist() {
        assert!(is_newer_version("v0.2.0", "0.1.0"));
        assert!(is_newer_version("0.1.1", "0.1.0"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.0.9", "0.1.0"));
        assert!(is_allowed_external_url(
            "https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases/tag/v0.1.0"
        ));
        assert!(!is_allowed_external_url("https://evil.example/OpenStation-Setup.exe"));
    }

    #[test]
    fn select_download_url_prefers_versioned_setup_exe() {
        let standalone = serde_json::json!({
            "name": "OpenStation-v0.1.5.exe",
            "browser_download_url": "https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases/download/v0.1.5/OpenStation-v0.1.5.exe"
        });
        let setup = serde_json::json!({
            "name": "OpenStation-Setup-v0.1.5.exe",
            "browser_download_url": "https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases/download/v0.1.5/OpenStation-Setup-v0.1.5.exe"
        });

        let expected = Some(
            "https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases/download/v0.1.5/OpenStation-Setup-v0.1.5.exe"
                .to_string(),
        );
        assert_eq!(select_download_url(&[standalone.clone(), setup.clone()]), expected);
        assert_eq!(select_download_url(&[setup, standalone.clone()]), expected);
        assert_eq!(
            select_download_url(&[standalone]),
            Some(
                "https://github.com/kllakm/OpenStation-for-Vader-5-Pro/releases/download/v0.1.5/OpenStation-v0.1.5.exe"
                    .to_string()
            )
        );
    }
}
