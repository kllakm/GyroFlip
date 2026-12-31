use crate::config::{HidCalibration, RawSampleFormat};
use std::ffi::OsString;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetPreparsedData,
    HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, ERROR_NO_MORE_ITEMS, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE,
    WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};

#[derive(Debug, Clone)]
pub struct HidDeviceInfo {
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_report_len: usize,
}

pub struct HidStream {
    pub info: HidDeviceInfo,
    pub disconnected: bool,
    handle: HANDLE,
    event: HANDLE,
    overlapped: OVERLAPPED,
    pending: bool,
    buf: Vec<u8>,
}

unsafe impl Send for HidStream {}

impl Drop for HidStream {
    fn drop(&mut self) {
        unsafe {
            if self.pending {
                let _ = CancelIo(self.handle);
            }
            if !self.event.is_invalid() {
                let _ = CloseHandle(self.event);
            }
            if self.handle != INVALID_HANDLE_VALUE {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn enumerate_hid_candidates() -> Vec<HidDeviceInfo> {
    let mut list = Vec::new();
    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let dev_info = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        let Ok(dev_info) = dev_info else {
            return list;
        };

        let mut index = 0u32;
        loop {
            let mut iface_data: SP_DEVICE_INTERFACE_DATA = zeroed();
            iface_data.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(dev_info, None, &hid_guid, index, &mut iface_data)
                .is_err()
            {
                let err = windows::Win32::Foundation::GetLastError();
                if err == ERROR_NO_MORE_ITEMS {
                    break;
                }
                index += 1;
                continue;
            }
            index += 1;

            let mut required_size = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                None,
                0,
                Some(&mut required_size),
                None,
            );
            if required_size == 0 {
                continue;
            }

            let mut detail_buf = vec![0u8; required_size as usize];
            let detail_ptr = detail_buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail_ptr).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;

            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                Some(detail_ptr),
                required_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = (*detail_ptr).DevicePath.as_ptr();
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 {
                len += 1;
            }
            let path = OsString::from_wide(std::slice::from_raw_parts(path_ptr, len))
                .to_string_lossy()
                .into_owned();

            if let Some(info) = probe_hid_device(&path) {
                // Skip mice, keyboards, ViGEmBus, and XInput (&IG_) interfaces (which contain merged stick+gyro)
                let is_mouse_or_kb = info.usage_page == 0x01 && (info.usage == 0x02 || info.usage == 0x06);
                let is_vigem = info.vendor_id == 0x045E && info.product_id == 0x028E;
                let is_xinput_ig = info.path.to_ascii_uppercase().contains("&IG_");
                if !is_mouse_or_kb && !is_vigem && !is_xinput_ig && info.input_report_len >= 2 {
                    list.push(info);
                }
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }
    list
}

fn probe_hid_device(path: &str) -> Option<HidDeviceInfo> {
    unsafe {
        let wide = to_wide_null(path);
        let handle = CreateFileW(
            PCWSTR(wide.as_ptr()),
            0, // Query metadata only
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            Default::default(),
            None,
        )
        .ok()?;

        if handle == INVALID_HANDLE_VALUE {
            return None;
        }

        let mut attrs: HIDD_ATTRIBUTES = zeroed();
        attrs.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
        let ok_attr = HidD_GetAttributes(handle, &mut attrs).as_bool();

        let mut preparsed = PHIDP_PREPARSED_DATA::default();
        let ok_pp = HidD_GetPreparsedData(handle, &mut preparsed).as_bool();
        let mut caps: HIDP_CAPS = zeroed();
        let ok_caps = if ok_pp {
            let status = HidP_GetCaps(preparsed, &mut caps);
            let _ = HidD_FreePreparsedData(preparsed);
            status.0 >= 0
        } else {
            false
        };

        let _ = CloseHandle(handle);

        if ok_attr && ok_caps {
            Some(HidDeviceInfo {
                path: path.to_string(),
                vendor_id: attrs.VendorID,
                product_id: attrs.ProductID,
                usage_page: caps.UsagePage,
                usage: caps.Usage,
                input_report_len: caps.InputReportByteLength as usize,
            })
        } else {
            None
        }
    }
}

impl HidStream {
    pub fn open(info: HidDeviceInfo) -> Result<Self, String> {
        unsafe {
            let wide = to_wide_null(&info.path);
            let handle = CreateFileW(
                PCWSTR(wide.as_ptr()),
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )
            .map_err(|e| format!("CreateFileW failed for {}: {e}", info.path))?;

            if handle == INVALID_HANDLE_VALUE {
                return Err(format!("Invalid handle for {}", info.path));
            }

            let event = CreateEventW(None, true, false, PCWSTR::null())
                .map_err(|e| format!("CreateEventW failed: {e}"))?;

            let mut overlapped: OVERLAPPED = zeroed();
            overlapped.hEvent = event;

            let buf_len = info.input_report_len.max(64);
            Ok(Self {
                info,
                disconnected: false,
                handle,
                event,
                overlapped,
                pending: false,
                buf: vec![0u8; buf_len],
            })
        }
    }

    pub fn open_for_calibration(cal: &HidCalibration) -> Option<Self> {
        let candidates = enumerate_hid_candidates();
        if let Some(exact) = candidates.iter().find(|d| d.path.eq_ignore_ascii_case(&cal.device_path)) {
            if let Ok(stream) = Self::open(exact.clone()) {
                return Some(stream);
            }
        }
        if let Some(matched) = candidates.iter().find(|d| {
            d.vendor_id == cal.vendor_id
                && d.product_id == cal.product_id
                && d.usage_page == cal.usage_page
                && d.usage == cal.usage
        }) {
            if let Ok(stream) = Self::open(matched.clone()) {
                return Some(stream);
            }
        }
        None
    }

    /// Non-blocking poll that drains any queued HID reports and returns the latest one.
    pub fn poll_latest(&mut self) -> Option<Vec<u8>> {
        let mut latest: Option<Vec<u8>> = None;
        unsafe {
            for _ in 0..8 {
                if !self.pending {
                    let _ = ResetEvent(self.event);
                    self.overlapped = zeroed();
                    self.overlapped.hEvent = self.event;
                    let mut read_bytes = 0u32;
                    let res = ReadFile(
                        self.handle,
                        Some(&mut self.buf),
                        Some(&mut read_bytes),
                        Some(&mut self.overlapped),
                    );
                    if res.is_ok() {
                        if read_bytes > 0 {
                            latest = Some(self.buf[..read_bytes as usize].to_vec());
                            continue;
                        }
                        break;
                    } else {
                        let err = windows::Win32::Foundation::GetLastError();
                        if err == ERROR_IO_PENDING {
                            self.pending = true;
                        } else {
                            self.disconnected = true;
                            break;
                        }
                    }
                }

                if self.pending {
                    let wait = WaitForSingleObject(self.event, 0);
                    if wait == WAIT_OBJECT_0 {
                        let mut transferred = 0u32;
                        let ok = GetOverlappedResult(
                            self.handle,
                            &self.overlapped,
                            &mut transferred,
                            false,
                        );
                        self.pending = false;
                        if ok.is_ok() && transferred > 0 {
                            latest = Some(self.buf[..transferred as usize].to_vec());
                            continue;
                        }
                    }
                    break;
                }
            }
        }
        latest
    }
}

pub fn decode_sample(report: &[u8], offset: usize, fmt: RawSampleFormat) -> Option<i32> {
    match fmt {
        RawSampleFormat::U8 => report.get(offset).map(|&b| b as i32),
        RawSampleFormat::I8 => report.get(offset).map(|&b| (b as i8) as i32),
        RawSampleFormat::U16Le => {
            if offset + 1 < report.len() {
                Some(u16::from_le_bytes([report[offset], report[offset + 1]]) as i32)
            } else {
                None
            }
        }
        RawSampleFormat::I16Le => {
            if offset + 1 < report.len() {
                Some(i16::from_le_bytes([report[offset], report[offset + 1]]) as i32)
            } else {
                None
            }
        }
        RawSampleFormat::U16Be => {
            if offset + 1 < report.len() {
                Some(u16::from_be_bytes([report[offset], report[offset + 1]]) as i32)
            } else {
                None
            }
        }
        RawSampleFormat::I16Be => {
            if offset + 1 < report.len() {
                Some(i16::from_be_bytes([report[offset], report[offset + 1]]) as i32)
            } else {
                None
            }
        }
    }
}

/// Normalize raw HID stick Y sample into XInput convention: -32768 (down) .. +32767 (up).
pub fn normalize_raw_stick_y(report: &[u8], cal: &HidCalibration) -> Option<i16> {
    if !cal.calibrated || report.is_empty() {
        return None;
    }
    if report[0] != cal.report_id {
        return None;
    }
    let raw = decode_sample(report, cal.byte_offset, cal.format)?;
    let delta = if cal.invert_raw_sign {
        cal.center_raw - raw
    } else {
        raw - cal.center_raw
    };
    let span = (cal.up_raw - cal.center_raw).abs().max(1) as f64;
    let scaled = ((delta as f64) / span * 32767.0).round() as i32;
    Some(scaled.clamp(-32768, 32767) as i16)
}
