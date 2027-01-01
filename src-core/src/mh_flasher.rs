//! Native Windows Megahunt `0483:5720` (`MH Offline Downloader`) spare-slot flasher
//! used for verified Main `7.2.2.8 -> 7.1.5.4` rollback.
//!
//! Protocol from `savely-krasovsky/flydigi-vader-5-pro-fw/docs/protocol.md`:
//! - 63-byte HID feature reports (report ID + 62 payload bytes).
//! - Report 1: Set/Get offset (`u32_le`), Get also returns busy flag at byte 5.
//! - Report 4: Erase `size` bytes (`u32_le`) from current offset.
//! - Report 2: Write/Read up to 60 bytes per call.
//! - Report 3: Write/Get activation record `[0xA5A5A5A5, crc32_mpeg2, image_len]`.
//! - Report 5: Restart controller.
//!
//! The active slot is never disturbed until 100% of the written spare slot reads back
//! byte-for-byte identical to the SHA-256-verified image.

use crate::error::{Result, VaderError};
use crate::firmware_updater::{crc32_mpeg2, sha256_hex, PID_MH_DFU, VID_MH_DFU};
use std::ffi::OsString;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::thread;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid, HidD_SetFeature, HIDD_ATTRIBUTES,
};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_NO_MORE_ITEMS, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

const REPORT_LEN: usize = 63;
const CHUNK_LEN: usize = 60;
const ACTIVATION_MAGIC: u32 = 0xA5A5_A5A5;

fn find_mh_dfu_path() -> Option<String> {
    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let dev_info = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;
        let mut index = 0u32;
        let mut found = None;
        loop {
            let mut iface_data: SP_DEVICE_INTERFACE_DATA = zeroed();
            iface_data.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(dev_info, None, &hid_guid, index, &mut iface_data)
                .is_err()
            {
                if GetLastError() == ERROR_NO_MORE_ITEMS {
                    break;
                }
                index += 1;
                continue;
            }
            index += 1;

            let mut required = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                None,
                0,
                Some(&mut required),
                None,
            );
            if required == 0 {
                continue;
            }
            let mut buf = vec![0u8; required as usize];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                Some(detail),
                required,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }
            let p = (*detail).DevicePath.as_ptr();
            let mut len = 0usize;
            while *p.add(len) != 0 {
                len += 1;
            }
            let path = OsString::from_wide(std::slice::from_raw_parts(p, len))
                .to_string_lossy()
                .into_owned();
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            if let Ok(h) = CreateFileW(
                PCWSTR(wide.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                Default::default(),
                None,
            ) {
                if h != INVALID_HANDLE_VALUE {
                    let mut attrs: HIDD_ATTRIBUTES = zeroed();
                    attrs.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
                    let ok = HidD_GetAttributes(h, &mut attrs).as_bool()
                        && attrs.VendorID == VID_MH_DFU
                        && attrs.ProductID == PID_MH_DFU;
                    let _ = CloseHandle(h);
                    if ok {
                        found = Some(path);
                        break;
                    }
                }
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(dev_info);
        found
    }
}

fn set_feature(handle: HANDLE, report: &[u8; REPORT_LEN]) -> Result<()> {
    unsafe {
        if HidD_SetFeature(
            handle,
            report.as_ptr() as *const _,
            REPORT_LEN as u32,
        )
        .as_bool()
        {
            Ok(())
        } else {
            Err(VaderError::WriteFailed(format!(
                "HidD_SetFeature(report {}) failed: {:?}",
                report[0],
                GetLastError()
            )))
        }
    }
}

fn get_feature(handle: HANDLE, report_id: u8) -> Result<[u8; REPORT_LEN]> {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = report_id;
    unsafe {
        if HidD_GetFeature(handle, buf.as_mut_ptr() as *mut _, REPORT_LEN as u32).as_bool() {
            Ok(buf)
        } else {
            Err(VaderError::WriteFailed(format!(
                "HidD_GetFeature(report {report_id}) failed: {:?}",
                GetLastError()
            )))
        }
    }
}

fn set_offset(handle: HANDLE, offset: u32) -> Result<()> {
    let mut r = [0u8; REPORT_LEN];
    r[0] = 1;
    r[1..5].copy_from_slice(&offset.to_le_bytes());
    set_feature(handle, &r)
}

fn wait_not_busy(handle: HANDLE, timeout: Duration) -> Result<()> {
    let deadline = Instant::now() + timeout;
    loop {
        let r = get_feature(handle, 1)?;
        if r[5] == 0 {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(VaderError::WriteFailed(
                "Megahunt flash busy timeout.".into(),
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// Flashes a SHA-256-verified Main image to the `0483:5720` spare slot, reads back
/// every byte for verification, writes the activation record only on 100% match,
/// and restarts the controller.
pub fn flash_spare_slot_verified<F>(
    image: &[u8],
    expected_sha256: &str,
    dry_run: bool,
    mut on_progress: F,
) -> Result<()>
where
    F: FnMut(f32, &str),
{
    if image.is_empty() || image.len() > 512 * 1024 {
        return Err(VaderError::InvalidArgument(format!(
            "Invalid Main firmware size: {} bytes.",
            image.len()
        )));
    }
    let actual_sha = sha256_hex(image);
    if !actual_sha.eq_ignore_ascii_case(expected_sha256) {
        return Err(VaderError::VerificationFailed(format!(
            "Main image SHA-256 mismatch: {actual_sha}"
        )));
    }
    if dry_run {
        on_progress(1.0, "Dry run passed (SHA-256 and image bounds verified).");
        return Ok(());
    }

    on_progress(0.05, "Opening Megahunt 0483:5720 DFU bootloader...");
    let path = find_mh_dfu_path()
        .ok_or_else(|| VaderError::NotFound)?;
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            Default::default(),
            None,
        )
        .map_err(|e| VaderError::OpenFailed(e.to_string()))?
    };

    let res = (|| -> Result<()> {
        // Ensure even length padded with 0xFF
        let mut padded = image.to_vec();
        if padded.len() % 2 == 1 {
            padded.push(0xFF);
        }

        // 1. Erase spare slot
        on_progress(0.10, "Erasing spare flash slot...");
        set_offset(handle, 0)?;
        let mut erase = [0u8; REPORT_LEN];
        erase[0] = 4;
        erase[1..5].copy_from_slice(&(padded.len() as u32).to_le_bytes());
        set_feature(handle, &erase)?;
        wait_not_busy(handle, Duration::from_secs(10))?;

        // 2. Write image in 60-byte chunks
        set_offset(handle, 0)?;
        let mut off = 0usize;
        while off < padded.len() {
            let end = (off + CHUNK_LEN).min(padded.len());
            let chunk = &padded[off..end];
            let mut pkt = [0u8; REPORT_LEN];
            pkt[0] = 2;
            pkt[1..3].copy_from_slice(&(chunk.len() as u16).to_le_bytes());
            pkt[3..3 + chunk.len()].copy_from_slice(chunk);
            set_feature(handle, &pkt)?;
            wait_not_busy(handle, Duration::from_secs(5))?;
            off = end;
            let frac = off as f32 / padded.len() as f32;
            on_progress(0.10 + frac * 0.45, "Writing spare flash slot...");
        }

        // 3. Full byte-for-byte read-back verification before activation
        on_progress(0.55, "Verifying spare flash slot byte-for-byte...");
        set_offset(handle, 0)?;
        let mut verify_off = 0usize;
        while verify_off < image.len() {
            let resp = get_feature(handle, 2)?;
            let count = (image.len() - verify_off).min(CHUNK_LEN);
            let read_slice = &resp[3..3 + count];
            let expected_slice = &image[verify_off..verify_off + count];
            if read_slice != expected_slice {
                return Err(VaderError::VerificationFailed(format!(
                    "Spare slot read-back mismatch at offset 0x{verify_off:05X}; active slot left untouched."
                )));
            }
            verify_off += count;
            let frac = verify_off as f32 / image.len() as f32;
            on_progress(0.55 + frac * 0.35, "Verifying spare flash slot byte-for-byte...");
        }

        // 4. Write & verify activation record
        on_progress(0.92, "Activating verified rollback slot...");
        let crc = crc32_mpeg2(image);
        let len = image.len() as u32;
        let mut act = [0u8; REPORT_LEN];
        act[0] = 3;
        act[1..5].copy_from_slice(&ACTIVATION_MAGIC.to_le_bytes());
        act[5..9].copy_from_slice(&crc.to_le_bytes());
        act[9..13].copy_from_slice(&len.to_le_bytes());
        set_feature(handle, &act)?;
        wait_not_busy(handle, Duration::from_secs(5))?;

        let check = get_feature(handle, 3)?;
        if check[1..13] != act[1..13] {
            return Err(VaderError::VerificationFailed(
                "Activation record read-back mismatch.".into(),
            ));
        }

        // 5. Restart controller
        on_progress(0.98, "Restarting controller into Main 7.1.5.4...");
        let mut restart = [0u8; REPORT_LEN];
        restart[0] = 5;
        let _ = set_feature(handle, &restart);
        Ok(())
    })();

    unsafe {
        let _ = CloseHandle(handle);
    }
    res
}
