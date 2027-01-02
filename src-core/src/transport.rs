use crate::error::{Result, VaderError};
use crate::factory::FactoryData;
use crate::protocol::{
    checksum, hex_string, is_forbidden, is_frame, Command, FRAME_SIZE, MAGIC,
};
use crate::status::ProfileVersions;
use parking_lot::{Condvar, Mutex};
use std::collections::VecDeque;
use std::ffi::OsString;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetPreparsedData,
    HidD_GetProductString, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_IO_PENDING, ERROR_NO_MORE_ITEMS, GENERIC_READ,
    GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

pub struct VaderUsb;

impl VaderUsb {
    pub const VENDOR_ID: u16 = 0x37D7;
    pub const VADER5_PRODUCT_ID: u16 = 0x2401;
    pub const CONTROL_USAGE_PAGE: u16 = 0xFFA0;
    pub const WIRED_MARKER_USAGE_PAGE: u16 = 0xFFEF;
    pub const DONGLE_MARKER_USAGE_PAGE: u16 = 0xFFEE;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionKind {
    Cable,
    Dongle,
    Unknown,
}

impl ConnectionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cable => "USB cable",
            Self::Dongle => "2.4 GHz receiver",
            Self::Unknown => "USB",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidInterfaceInfo {
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_report_len: usize,
    pub output_report_len: usize,
    pub product: String,
    pub container_key: String,
}

pub type InputReportHandler = Arc<dyn Fn([u8; FRAME_SIZE]) + Send + Sync>;

pub trait VaderTransport: Send + Sync {
    fn info(&self) -> &HidInterfaceInfo;
    fn write(&self, frame: &[u8; FRAME_SIZE]) -> Result<()>;
    /// Strictly gated bootloader-switch entry (`0x1F` with chip module `0 | 1 | 2 | 6` only).
    fn write_bootloader_switch(&self, frame: &[u8; FRAME_SIZE]) -> Result<()> {
        Err(VaderError::ForbiddenCommand(frame[2]))
    }
    fn drain(&self);
    fn next_frame(&self, timeout: Duration) -> Option<[u8; FRAME_SIZE]>;
    fn is_removed(&self) -> bool;
    fn set_input_handler(&self, handler: Option<InputReportHandler>);
    /// Returns and clears the most recent unsolicited `0xA1` active profile slot (if any).
    fn take_unsolicited_slot(&self) -> Option<usize> {
        None
    }
    fn close(&self);
}

fn trace_enabled() -> bool {
    std::env::var_os("OPENSTATION_TRACE").is_some()
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Extracts a coarse parent/container key from a Windows HID device interface path so
/// sibling interfaces of the same physical composite device can be correlated.
fn extract_container_key(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    if let Some(idx) = lower.find("&mi_") {
        return lower[..idx].to_string();
    }
    if let Some(idx) = lower.find('#') {
        if let Some(idx2) = lower[idx + 1..].find('#') {
            return lower[..idx + 1 + idx2].to_string();
        }
    }
    lower
}

pub struct WindowsHidDiscovery;

impl WindowsHidDiscovery {
    pub fn flydigi_interfaces() -> Vec<HidInterfaceInfo> {
        let mut list = Vec::new();
        unsafe {
            let hid_guid = HidD_GetHidGuid();
            let Ok(dev_info) = SetupDiGetClassDevsW(
                Some(&hid_guid),
                PCWSTR::null(),
                None,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            ) else {
                return list;
            };

            let mut index = 0u32;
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
                let path_slice = std::slice::from_raw_parts(path_ptr, len);
                let path = OsString::from_wide(path_slice).to_string_lossy().into_owned();

                if let Some(info) = probe_interface(&path) {
                    if info.vendor_id == VaderUsb::VENDOR_ID {
                        list.push(info);
                    }
                }
            }
            let _ = SetupDiDestroyDeviceInfoList(dev_info);
        }
        list.sort_by(|a, b| {
            (a.product_id, a.usage_page, &a.path).cmp(&(b.product_id, b.usage_page, &b.path))
        });
        list
    }

    /// Configuration interfaces of attached Flydigi controllers (dock excluded).
    pub fn controllers() -> Vec<HidInterfaceInfo> {
        Self::flydigi_interfaces()
            .into_iter()
            .filter(|i| {
                i.usage_page == VaderUsb::CONTROL_USAGE_PAGE
                    && (i.product_id >> 12) == 2
            })
            .collect()
    }

    pub fn connection_kind(control: &HidInterfaceInfo, all: &[HidInterfaceInfo]) -> ConnectionKind {
        let siblings: Vec<&HidInterfaceInfo> = all
            .iter()
            .filter(|i| i.product_id == control.product_id && i.container_key == control.container_key)
            .collect();
        let pool: Vec<&HidInterfaceInfo> = if siblings.len() > 1 {
            siblings
        } else {
            all.iter().filter(|i| i.product_id == control.product_id).collect()
        };
        if pool
            .iter()
            .any(|i| i.usage_page == VaderUsb::WIRED_MARKER_USAGE_PAGE)
        {
            ConnectionKind::Cable
        } else if pool
            .iter()
            .any(|i| i.usage_page == VaderUsb::DONGLE_MARKER_USAGE_PAGE)
        {
            ConnectionKind::Dongle
        } else {
            ConnectionKind::Unknown
        }
    }
}

fn probe_interface(path: &str) -> Option<HidInterfaceInfo> {
    unsafe {
        let wide = to_wide_null(path);
        // Query access (0) works even when an interface is opened exclusively elsewhere.
        let handle = CreateFileW(
            PCWSTR(wide.as_ptr()),
            0,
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
        let mut caps: HIDP_CAPS = zeroed();
        let ok_caps = if ok_attr && HidD_GetPreparsedData(handle, &mut preparsed).as_bool() {
            let status = HidP_GetCaps(preparsed, &mut caps);
            let _ = HidD_FreePreparsedData(preparsed);
            status.is_ok()
        } else {
            false
        };

        let mut product = String::new();
        if ok_attr {
            let mut str_buf = [0u16; 128];
            if HidD_GetProductString(
                handle,
                str_buf.as_mut_ptr() as *mut _,
                (str_buf.len() * 2) as u32,
            )
            .as_bool()
            {
                let nul = str_buf.iter().position(|&c| c == 0).unwrap_or(str_buf.len());
                product = String::from_utf16_lossy(&str_buf[..nul]);
            }
        }

        let _ = CloseHandle(handle);

        if ok_attr && ok_caps {
            Some(HidInterfaceInfo {
                path: path.to_string(),
                vendor_id: attrs.VendorID,
                product_id: attrs.ProductID,
                usage_page: caps.UsagePage,
                usage: caps.Usage,
                input_report_len: caps.InputReportByteLength as usize,
                output_report_len: caps.OutputReportByteLength as usize,
                product,
                container_key: extract_container_key(path),
            })
        } else {
            None
        }
    }
}

/// Extract a 32-byte `5A A5 ...` frame from a Windows HID input buffer.
/// Unnumbered Windows HID reports prepend a `0x00` report ID byte (33 bytes total).
pub fn extract_rx_frame(buf: &[u8]) -> Option<[u8; FRAME_SIZE]> {
    if buf.len() >= FRAME_SIZE + 1 && buf[0] == 0x00 && is_frame(&buf[1..]) {
        let mut out = [0u8; FRAME_SIZE];
        out.copy_from_slice(&buf[1..1 + FRAME_SIZE]);
        Some(out)
    } else if buf.len() >= FRAME_SIZE && is_frame(buf) {
        let mut out = [0u8; FRAME_SIZE];
        out.copy_from_slice(&buf[..FRAME_SIZE]);
        Some(out)
    } else if is_frame(buf) {
        let mut out = [0u8; FRAME_SIZE];
        let copy_len = buf.len().min(FRAME_SIZE);
        out[..copy_len].copy_from_slice(&buf[..copy_len]);
        Some(out)
    } else {
        None
    }
}

/// Format a 32-byte frame into a Windows HID output buffer matching `output_report_len`.
/// When `output_report_len >= 33` (unnumbered report with leading `0x00` ID byte), `buf[0] = 0x00`
/// and `buf[1..33] = frame`.
pub fn format_tx_buffer(frame: &[u8; FRAME_SIZE], output_report_len: usize) -> Vec<u8> {
    let target_len = output_report_len.max(FRAME_SIZE);
    let mut buf = vec![0u8; target_len];
    if target_len > FRAME_SIZE {
        buf[0] = 0x00;
        buf[1..1 + FRAME_SIZE].copy_from_slice(frame);
    } else {
        buf[..FRAME_SIZE].copy_from_slice(frame);
    }
    buf
}

#[derive(Default)]
struct QueueState {
    pending: VecDeque<[u8; FRAME_SIZE]>,
    removed: bool,
}

struct HandleWrapper(HANDLE);
unsafe impl Send for HandleWrapper {}
unsafe impl Sync for HandleWrapper {}

pub struct WindowsHidConnection {
    info: HidInterfaceInfo,
    handle: HandleWrapper,
    queue: Arc<(Mutex<QueueState>, Condvar)>,
    input_handler: Arc<Mutex<Option<InputReportHandler>>>,
    last_slot: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
    reader_thread: Mutex<Option<JoinHandle<()>>>,
}

impl WindowsHidConnection {
    pub fn open(info: HidInterfaceInfo) -> Result<Self> {
        let wide = to_wide_null(&info.path);
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )
            .map_err(|e| VaderError::OpenFailed(e.to_string()))?
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(VaderError::OpenFailed("INVALID_HANDLE_VALUE".to_string()));
        }

        let queue = Arc::new((Mutex::new(QueueState::default()), Condvar::new()));
        let input_handler: Arc<Mutex<Option<InputReportHandler>>> = Arc::new(Mutex::new(None));
        let last_slot = Arc::new(AtomicU8::new(0xFF));
        let stop = Arc::new(AtomicBool::new(false));
        let raw_handle = handle.0 as usize;
        let read_len = info.input_report_len.max(FRAME_SIZE + 1);

        let q_clone = queue.clone();
        let h_clone = input_handler.clone();
        let slot_clone = last_slot.clone();
        let s_clone = stop.clone();

        let thread = thread::Builder::new()
            .name("openstation-hid-rx".to_string())
            .spawn(move || {
                reader_loop(raw_handle, read_len, q_clone, h_clone, slot_clone, s_clone);
            })
            .map_err(|e| {
                unsafe {
                    let _ = CloseHandle(handle);
                }
                VaderError::OpenFailed(format!("failed to spawn HID reader thread: {e}"))
            })?;

        Ok(Self {
            info,
            handle: HandleWrapper(handle),
            queue,
            input_handler,
            last_slot,
            stop,
            reader_thread: Mutex::new(Some(thread)),
        })
    }
}

fn reader_loop(
    raw_handle: usize,
    read_len: usize,
    queue: Arc<(Mutex<QueueState>, Condvar)>,
    input_handler: Arc<Mutex<Option<InputReportHandler>>>,
    last_slot: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
) {
    let handle = HANDLE(raw_handle as *mut _);
    let event = match unsafe { CreateEventW(None, true, false, PCWSTR::null()) } {
        Ok(e) => e,
        Err(_) => {
            let (lock, cv) = &*queue;
            lock.lock().removed = true;
            cv.notify_all();
            return;
        }
    };

    let mut buf = vec![0u8; read_len];
    let trace = trace_enabled();

    while !stop.load(Ordering::Relaxed) {
        unsafe {
            let _ = ResetEvent(event);
            let mut ov: OVERLAPPED = zeroed();
            ov.hEvent = event;
            let mut read_bytes = 0u32;
            let res = ReadFile(handle, Some(&mut buf), Some(&mut read_bytes), Some(&mut ov));
            let transferred = if res.is_ok() {
                read_bytes as usize
            } else {
                let err = GetLastError();
                if err != ERROR_IO_PENDING {
                    let (lock, cv) = &*queue;
                    lock.lock().removed = true;
                    cv.notify_all();
                    break;
                }
                let mut completed = 0usize;
                loop {
                    if stop.load(Ordering::Relaxed) {
                        let _ = CancelIo(handle);
                        break;
                    }
                    let wait = WaitForSingleObject(event, 50);
                    if wait == WAIT_OBJECT_0 {
                        let mut xfer = 0u32;
                        if GetOverlappedResult(handle, &ov, &mut xfer, false).is_ok() {
                            completed = xfer as usize;
                        } else {
                            let (lock, cv) = &*queue;
                            lock.lock().removed = true;
                            cv.notify_all();
                            let _ = CloseHandle(event);
                            return;
                        }
                        break;
                    }
                }
                completed
            };

            if stop.load(Ordering::Relaxed) {
                break;
            }
            if transferred == 0 {
                continue;
            }

            if let Some(frame) = extract_rx_frame(&buf[..transferred]) {
                if frame[2] == Command::InputReport.as_u8() {
                    if let Some(handler) = input_handler.lock().clone() {
                        handler(frame);
                    }
                } else {
                    if frame[2] == Command::ProfileVersions.as_u8()
                        && frame[3] == 1
                        && frame[4] == 0
                        && frame[5] < 4
                    {
                        last_slot.store(frame[5], Ordering::Release);
                    }
                    if trace {
                        eprintln!("  <- {}", hex_string(&frame));
                    }
                    let (lock, cv) = &*queue;
                    let mut st = lock.lock();
                    st.pending.push_back(frame);
                    while st.pending.len() > 512 {
                        st.pending.pop_front();
                    }
                    cv.notify_all();
                }
            }
        }
    }

    unsafe {
        let _ = CloseHandle(event);
    }
}

impl WindowsHidConnection {
    fn write_raw_frame(&self, frame: &[u8; FRAME_SIZE]) -> Result<()> {
        if self.is_removed() {
            return Err(VaderError::Disconnected);
        }
        if trace_enabled() {
            eprintln!("  -> {}", hex_string(frame));
        }

        let tx = format_tx_buffer(frame, self.info.output_report_len);
        unsafe {
            let event = CreateEventW(None, true, false, PCWSTR::null())
                .map_err(|e| VaderError::WriteFailed(e.to_string()))?;
            let mut ov: OVERLAPPED = zeroed();
            ov.hEvent = event;
            let mut written = 0u32;
            let res = WriteFile(self.handle.0, Some(&tx), Some(&mut written), Some(&mut ov));
            let result = if res.is_ok() {
                Ok(())
            } else {
                let err = GetLastError();
                if err != ERROR_IO_PENDING {
                    Err(VaderError::WriteFailed(format!("WriteFile error {err:?}")))
                } else {
                    let wait = WaitForSingleObject(event, 500);
                    if wait == WAIT_OBJECT_0 {
                        let mut xfer = 0u32;
                        GetOverlappedResult(self.handle.0, &ov, &mut xfer, false)
                            .map_err(|e| VaderError::WriteFailed(e.to_string()))
                    } else {
                        let _ = CancelIo(self.handle.0);
                        Err(VaderError::WriteFailed("write timed out".to_string()))
                    }
                }
            };
            let _ = CloseHandle(event);
            result
        }
    }
}

impl VaderTransport for WindowsHidConnection {
    fn info(&self) -> &HidInterfaceInfo {
        &self.info
    }

    fn write(&self, frame: &[u8; FRAME_SIZE]) -> Result<()> {
        if is_forbidden(frame[2]) {
            return Err(VaderError::ForbiddenCommand(frame[2]));
        }
        self.write_raw_frame(frame)
    }

    fn write_bootloader_switch(&self, frame: &[u8; FRAME_SIZE]) -> Result<()> {
        if frame[0..2] != MAGIC || frame[2] != 0x1F || !matches!(frame[4], 0 | 1 | 2 | 6) {
            return Err(VaderError::ForbiddenCommand(frame[2]));
        }
        self.write_raw_frame(frame)
    }

    fn drain(&self) {
        let (lock, _) = &*self.queue;
        lock.lock().pending.clear();
    }

    fn next_frame(&self, timeout: Duration) -> Option<[u8; FRAME_SIZE]> {
        let deadline = Instant::now() + timeout;
        let (lock, cv) = &*self.queue;
        let mut st = lock.lock();
        while st.pending.is_empty() {
            if st.removed {
                return None;
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            cv.wait_for(&mut st, deadline - now);
        }
        st.pending.pop_front()
    }

    fn is_removed(&self) -> bool {
        self.queue.0.lock().removed
    }

    fn set_input_handler(&self, handler: Option<InputReportHandler>) {
        *self.input_handler.lock() = handler;
    }

    fn take_unsolicited_slot(&self) -> Option<usize> {
        let v = self.last_slot.swap(0xFF, Ordering::AcqRel);
        (v < 4).then_some(v as usize)
    }

    fn close(&self) {
        self.stop.store(true, Ordering::SeqCst);
        unsafe {
            let _ = CancelIo(self.handle.0);
        }
        let (_, cv) = &*self.queue;
        cv.notify_all();
        if let Some(handle) = self.reader_thread.lock().take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WindowsHidConnection {
    fn drop(&mut self) {
        self.close();
        unsafe {
            if self.handle.0 != INVALID_HANDLE_VALUE {
                let _ = CloseHandle(self.handle.0);
                self.handle.0 = INVALID_HANDLE_VALUE;
            }
        }
    }
}

// ============================================================================
// VirtualVader — In-memory protocol emulator for unit & integration tests
// ============================================================================

struct VirtualTransfer {
    target_cmd: u8,
    profile: usize,
    expected_packets: usize,
    packet_size: usize,
    buf: Vec<u8>,
}

struct VirtualState {
    active_profile: usize,
    data_versions: [u16; 4],
    mappings: [Vec<u8>; 4],
    lightings: [Vec<u8>; 4],
    macros: [Vec<u8>; 4],
    nickname: Vec<u8>,
    sleep_minutes: u8,
    report_rate: u8,
    joystick_precision: u8,
    joystick_sensitivity: u8,
    features_enabled: u16,
    data_reports: [bool; 5],
    transfer: Option<VirtualTransfer>,
    pending: VecDeque<[u8; FRAME_SIZE]>,
    removed: bool,
    switch_copies: [Option<Vec<u8>>; 4],
}

pub struct VirtualVader {
    info: HidInterfaceInfo,
    state: Mutex<VirtualState>,
    cv: Condvar,
    input_handler: Mutex<Option<InputReportHandler>>,
}

impl VirtualVader {
    pub fn new() -> Self {
        let mappings = [
            FactoryData::mapping(0).bytes,
            FactoryData::mapping(1).bytes,
            FactoryData::mapping(2).bytes,
            FactoryData::mapping(3).bytes,
        ];
        let light = FactoryData::lighting().bytes;
        let mac = FactoryData::macro_bytes();
        Self {
            info: HidInterfaceInfo {
                path: r"\\?\hid#virtual_vader5pro".to_string(),
                vendor_id: VaderUsb::VENDOR_ID,
                product_id: VaderUsb::VADER5_PRODUCT_ID,
                usage_page: VaderUsb::CONTROL_USAGE_PAGE,
                usage: 1,
                input_report_len: 33,
                output_report_len: 33,
                product: "Virtual Vader 5 Pro".to_string(),
                container_key: "virtual_vader5pro".to_string(),
            },
            state: Mutex::new(VirtualState {
                active_profile: 0,
                data_versions: [ProfileVersions::UNWRITTEN; 4],
                mappings,
                lightings: [light.clone(), light.clone(), light.clone(), light],
                macros: [mac.clone(), mac.clone(), mac.clone(), mac],
                nickname: b"Vader 5 Test".to_vec(),
                sleep_minutes: 15,
                report_rate: 1,
                joystick_precision: 3,
                joystick_sensitivity: 17,
                features_enabled: 0b0111_1111,
                data_reports: [true, false, false, false, false],
                transfer: None,
                pending: VecDeque::new(),
                removed: false,
                switch_copies: [None, None, None, None],
            }),
            cv: Condvar::new(),
            input_handler: Mutex::new(None),
        }
    }

    pub fn inject_input_report(&self, frame: [u8; FRAME_SIZE]) {
        if let Some(h) = self.input_handler.lock().clone() {
            h(frame);
        }
    }

    fn make_reply(cmd: u8, total: u8, index: u8, payload: &[u8]) -> [u8; FRAME_SIZE] {
        let mut r = [0u8; FRAME_SIZE];
        r[0] = MAGIC[0];
        r[1] = MAGIC[1];
        r[2] = cmd;
        r[3] = total;
        r[4] = index;
        let copy_len = payload.len().min(26);
        r[5..5 + copy_len].copy_from_slice(&payload[..copy_len]);
        r[31] = checksum(&r[2..31]);
        r
    }

    fn push_blob_replies(st: &mut VirtualState, cmd: u8, data: &[u8], pkt_size: usize) {
        let chunks: Vec<&[u8]> = data.chunks(pkt_size).collect();
        let total = chunks.len() as u8;
        for (i, chunk) in chunks.iter().enumerate() {
            let mut payload = vec![0u8; 1 + chunk.len()];
            payload[0] = 0; // byte 5 is reserved, chunk starts at byte 6
            payload[1..].copy_from_slice(chunk);
            st.pending.push_back(Self::make_reply(cmd, total, i as u8, &payload));
        }
    }

    pub fn switch_copy(&self, profile: usize) -> Option<Vec<u8>> {
        self.state.lock().switch_copies[profile].clone()
    }
}

impl Default for VirtualVader {
    fn default() -> Self {
        Self::new()
    }
}

impl VaderTransport for VirtualVader {
    fn info(&self) -> &HidInterfaceInfo {
        &self.info
    }

    fn write(&self, frame: &[u8; FRAME_SIZE]) -> Result<()> {
        if is_forbidden(frame[2]) {
            return Err(VaderError::ForbiddenCommand(frame[2]));
        }
        let mut st = self.state.lock();
        if st.removed {
            return Err(VaderError::Disconnected);
        }
        let cmd = frame[2];
        match cmd {
            0x01 => {
                // Legacy heartbeat: Vader 5 Pro (130), battery charging 80% (0x14), fw 7.1.5.4
                let mut payload = [0u8; 26];
                payload[0] = 130; // byte 5: device type
                payload[1] = 1; // byte 6: connect byte
                payload[6] = 0x14; // byte 11: charging, level 4 (80%)
                payload[10] = 0x71; // byte 15..16: fw 7.1.5.4
                payload[11] = 0x54;
                payload[12] = 0x04; // byte 17..18: receiver 0.4.6.7
                payload[13] = 0x67;
                payload[22] = 0x10; // byte 27..28: rf 1.0.2.6
                payload[23] = 0x26;
                st.pending.push_back(Self::make_reply(0x01, 1, 0, &payload));
            }
            0x02 => {
                let name = st.nickname.clone();
                st.pending.push_back(Self::make_reply(0x02, 1, 0, &name));
            }
            0x03 => {
                let mut payload = [0u8; 26];
                payload[0] = 0b0111_1111; // byte 5: supported 1..7
                payload[1] = (st.features_enabled & 0xFF) as u8;
                payload[2] = 0;
                payload[3] = (st.features_enabled >> 8) as u8;
                payload[4] = st.sleep_minutes;
                payload[5] = st.report_rate;
                payload[6] = st.joystick_precision;
                payload[7] = st.joystick_sensitivity;
                st.pending.push_back(Self::make_reply(0x03, 1, 0, &payload));
            }
            0x04 => {
                let uid = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD];
                st.pending.push_back(Self::make_reply(0x04, 1, 0, &uid));
            }
            0x10 => {
                let mut payload = [0u8; 26];
                for i in 0..5 {
                    payload[i] = u8::from(st.data_reports[i]);
                }
                st.pending.push_back(Self::make_reply(0x10, 1, 0, &payload));
            }
            0x11 => {
                for i in 0..5 {
                    let v = frame[4 + i];
                    if v != 0xFF {
                        st.data_reports[i] = v == 1;
                    }
                }
                st.pending.push_back(Self::make_reply(0x11, 1, 0, &[]));
            }
            0x12 => {
                // Rumble has no reply.
            }
            0x13 => {
                let sub = frame[4];
                let on = frame[5] == 1;
                if (1..=10).contains(&sub) {
                    let bit = 1u16 << (sub - 1);
                    if on {
                        st.features_enabled |= bit;
                    } else {
                        st.features_enabled &= !bit;
                    }
                }
                st.pending.push_back(Self::make_reply(0x13, 1, 0, &[]));
            }
            0x15 => {
                st.joystick_precision = frame[4];
                st.pending.push_back(Self::make_reply(0x15, 1, 0, &[]));
            }
            0x16 => {
                st.joystick_sensitivity = frame[4];
                st.pending.push_back(Self::make_reply(0x16, 1, 0, &[]));
            }
            0x17 => {
                st.sleep_minutes = frame[4];
                st.pending.push_back(Self::make_reply(0x17, 1, 0, &[]));
            }
            0x18 => {
                let len = (frame[3] as usize).saturating_sub(2).min(26);
                st.nickname = frame[4..4 + len].to_vec();
                st.pending.push_back(Self::make_reply(0x18, 1, 0, &[]));
            }
            0xA1 => {
                let mut payload = [0u8; 9];
                payload[0] = st.active_profile as u8;
                for i in 0..4 {
                    let le = st.data_versions[i].to_le_bytes();
                    payload[1 + 2 * i] = le[0];
                    payload[2 + 2 * i] = le[1];
                }
                st.pending.push_back(Self::make_reply(0xA1, 1, 0, &payload));
            }
            0xA2 => {
                let p = frame[4] as usize;
                if p < 4 {
                    st.active_profile = p;
                }
                st.pending.push_back(Self::make_reply(0xA2, 1, 0, &[]));
            }
            0xA3 => {
                let p = (frame[4] as usize).min(3);
                st.active_profile = p;
                let data = st.mappings[p].clone();
                Self::push_blob_replies(&mut st, 0xA3, &data, frame[5] as usize);
            }
            0xA7 => {
                let p = (frame[4] as usize).min(3);
                st.active_profile = p;
                let data = st.lightings[p].clone();
                Self::push_blob_replies(&mut st, 0xA7, &data, frame[5] as usize);
            }
            0xAC => {
                let p = (frame[4] as usize).min(3);
                st.active_profile = p;
                let data = st.macros[p].clone();
                Self::push_blob_replies(&mut st, 0xAC, &data, frame[5] as usize);
            }
            0xA4 | 0xA8 | 0xAD => {
                let p = (frame[4] as usize).min(3);
                let expected = frame[6] as usize;
                let pkt_size = frame[7] as usize;
                st.transfer = Some(VirtualTransfer {
                    target_cmd: cmd,
                    profile: p,
                    expected_packets: expected,
                    packet_size: pkt_size,
                    buf: Vec::with_capacity(expected * pkt_size),
                });
                st.pending.push_back(Self::make_reply(cmd, 1, 0, &[]));
            }
            0xA5 | 0xA9 | 0xAE => {
                if let Some(ref mut xfer) = st.transfer {
                    let slice = &frame[5..5 + xfer.packet_size.min(20)];
                    xfer.buf.extend_from_slice(slice);
                    let idx = frame[4] as usize;
                    if idx + 1 >= xfer.expected_packets {
                        let done = st.transfer.take().unwrap();
                        match done.target_cmd {
                            0xA4 => {
                                let len = st.mappings[done.profile].len();
                                let mut d = done.buf;
                                d.resize(len, 0xFF);
                                st.mappings[done.profile] = d;
                            }
                            0xA8 => {
                                let len = st.lightings[done.profile].len();
                                let mut d = done.buf;
                                d.resize(len, 0);
                                st.lightings[done.profile] = d;
                            }
                            0xAD => {
                                let len = st.macros[done.profile].len();
                                let mut d = done.buf;
                                d.resize(len, 0xFF);
                                st.macros[done.profile] = d;
                            }
                            _ => {}
                        }
                    }
                }
                st.pending.push_back(Self::make_reply(cmd, 1, 0, &[]));
            }
            0xA6 => {
                let tag = u16::from_le_bytes([frame[4], frame[5]]);
                let p = st.active_profile;
                st.data_versions[p] = tag;
                st.pending.push_back(Self::make_reply(0xA6, 1, 0, &[]));
            }
            0xAB => {
                let slot = frame[6] as usize;
                if (4..8).contains(&slot) {
                    let p = slot - 4;
                    st.switch_copies[p] = Some(st.mappings[p].clone());
                }
                st.pending.push_back(Self::make_reply(0xAB, 1, 0, &[]));
            }
            _ => {
                st.pending.push_back(Self::make_reply(cmd, 1, 0, &[]));
            }
        }
        self.cv.notify_all();
        Ok(())
    }

    fn drain(&self) {
        self.state.lock().pending.clear();
    }

    fn next_frame(&self, timeout: Duration) -> Option<[u8; FRAME_SIZE]> {
        let deadline = Instant::now() + timeout;
        let mut st = self.state.lock();
        while st.pending.is_empty() {
            if st.removed {
                return None;
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            self.cv.wait_for(&mut st, deadline - now);
        }
        st.pending.pop_front()
    }

    fn is_removed(&self) -> bool {
        self.state.lock().removed
    }

    fn set_input_handler(&self, handler: Option<InputReportHandler>) {
        *self.input_handler.lock() = handler;
    }

    fn close(&self) {
        self.state.lock().removed = true;
        self.cv.notify_all();
    }
}

// ============================================================================
// VirtualVaderGpa6 — In-memory GPA6 / XMUL v10 (7.2.2.8) protocol emulator
// ============================================================================

struct Gpa6State {
    active_slot: usize,
    mappings: [Vec<u8>; 4],
    lightings: [Vec<u8>; 4],
    settings: Vec<u8>,
    haptics: Vec<u8>,
    last_ro_frame: Option<[u8; FRAME_SIZE]>,
    upload_ram: Option<(u8, u16, u32, Vec<u8>)>,
    pending: VecDeque<[u8; FRAME_SIZE]>,
    removed: bool,
}

pub struct VirtualVaderGpa6 {
    info: HidInterfaceInfo,
    state: Mutex<Gpa6State>,
    cv: Condvar,
    input_handler: Mutex<Option<InputReportHandler>>,
}

impl VirtualVaderGpa6 {
    pub fn new() -> Self {
        let default_map = crate::xmul::XmulDocument::default_factory_bytes().to_vec();
        let default_lght = crate::lght_v2::LghtV2Config::default()
            .encode_enveloped()
            .unwrap();
        let mut settings = vec![0u8; 82];
        settings[0] = 0; // mode
        settings[1] = 0; // slot
        settings[2 + 3] = 15; // sleep_minutes
        settings[2 + 4] = 1; // quick_switch
        let name = b"Vader 5 GPA6";
        settings[2 + 7..2 + 7 + name.len()].copy_from_slice(name);
        settings[2 + 39] = 1; // auto_center
        settings[2 + 40] = 1; // local_mapping
        settings[2 + 41..2 + 43].copy_from_slice(&1000u16.to_le_bytes());
        settings[2 + 43] = 10; // stick_bits
        settings[2 + 52] = 1; // xinput_home

        let mut haptics = vec![0u8; 64];
        haptics[0] = 2;
        haptics[23] = 1; // left grip GRIP_WAVE
        haptics[25] = 1; // right grip GRIP_WAVE
        haptics[32] = 2;

        Self {
            info: HidInterfaceInfo {
                path: r"\\?\hid#virtual_vader5pro_gpa6".to_string(),
                vendor_id: VaderUsb::VENDOR_ID,
                product_id: VaderUsb::VADER5_PRODUCT_ID,
                usage_page: VaderUsb::CONTROL_USAGE_PAGE,
                usage: 1,
                input_report_len: 33,
                output_report_len: 33,
                product: "Virtual Vader 5 Pro (7.2.2.8)".to_string(),
                container_key: "virtual_vader5pro_gpa6".to_string(),
            },
            state: Mutex::new(Gpa6State {
                active_slot: 0,
                mappings: [
                    default_map.clone(),
                    default_map.clone(),
                    default_map.clone(),
                    default_map,
                ],
                lightings: [
                    default_lght.clone(),
                    default_lght.clone(),
                    default_lght.clone(),
                    default_lght,
                ],
                settings,
                haptics,
                last_ro_frame: None,
                upload_ram: None,
                pending: VecDeque::new(),
                removed: false,
            }),
            cv: Condvar::new(),
            input_handler: Mutex::new(None),
        }
    }

    fn reply_normal(cmd: u8, payload: &[u8]) -> [u8; FRAME_SIZE] {
        let mut r = [0u8; FRAME_SIZE];
        r[0] = MAGIC[0];
        r[1] = MAGIC[1];
        r[2] = cmd;
        r[3] = 1;
        r[4] = 0;
        r[5..5 + payload.len().min(26)].copy_from_slice(&payload[..payload.len().min(26)]);
        r[31] = checksum(&r[2..31]);
        r
    }

    fn reply_v21(cmd: u8, payload: &[u8]) -> [u8; FRAME_SIZE] {
        let mut r = [0u8; FRAME_SIZE];
        r[0] = MAGIC[0];
        r[1] = MAGIC[1];
        r[2] = cmd;
        r[3..3 + payload.len().min(28)].copy_from_slice(&payload[..payload.len().min(28)]);
        r[31] = checksum(&r[2..31]);
        r
    }

    fn state_payload(st: &Gpa6State) -> [u8; 11] {
        let mut p = [0u8; 11];
        p[0] = st.active_slot as u8;
        for i in 0..4 {
            let crc = crate::protocol::crc16_ccitt(&st.mappings[i][4..]);
            p[1 + 2 * i..3 + 2 * i].copy_from_slice(&crc.to_le_bytes());
        }
        let mut g = Vec::with_capacity(84);
        g.extend_from_slice(b"XMUL");
        g.extend_from_slice(&st.settings[2..82]);
        let gcrc = crate::protocol::crc16_ccitt(&g);
        p[9..11].copy_from_slice(&gcrc.to_le_bytes());
        p
    }
}

impl Default for VirtualVaderGpa6 {
    fn default() -> Self {
        Self::new()
    }
}

impl VaderTransport for VirtualVaderGpa6 {
    fn info(&self) -> &HidInterfaceInfo {
        &self.info
    }

    fn write(&self, frame: &[u8; FRAME_SIZE]) -> Result<()> {
        if is_forbidden(frame[2]) {
            return Err(VaderError::ForbiddenCommand(frame[2]));
        }
        // Real 7.2.2.8 silently rejects frames whose checksum is not at byte 31.
        if frame[0..2] != MAGIC || frame[31] != checksum(&frame[2..31]) {
            return Ok(());
        }
        let mut st = self.state.lock();
        if st.removed {
            return Err(VaderError::Disconnected);
        }
        let cmd = frame[2];
        let is_ro = matches!(cmd, 0x01 | 0x03 | 0x04 | 0x07 | 0x10 | 0xA1 | 0xA3);
        if is_ro {
            if st.last_ro_frame == Some(*frame) {
                // Simulate 7.2.2.8 duplicate-read suppression.
                return Ok(());
            }
            st.last_ro_frame = Some(*frame);
        } else {
            st.last_ro_frame = None;
        }

        match cmd {
            0x01 => {
                let mut p = [0u8; 25];
                p[0] = 130; // Vader 5 Pro
                p[1] = 1; // USB receiver
                p[6] = 0x08; // 80% discharging
                p[10] = 0x72;
                p[11] = 0x28; // fw 7.2.2.8
                p[12] = 0x04;
                p[13] = 0x85; // dongle 0.4.8.5
                p[14] = 0x36;
                p[15] = 0x05; // SI 3.6.0.5
                p[22] = 0x10;
                p[23] = 0x48; // RF 1.0.4.8
                p[24] = 0x27; // features mask
                st.pending.push_back(Self::reply_normal(0x01, &p));
            }
            0x04 => {
                let uid = [
                    0x14, 0x20, 0xAA, 0xBB, 0xCC, 0xDD, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
                ];
                st.pending.push_back(Self::reply_normal(0x04, &uid));
            }
            0x07 => {
                let mut p = [0u8; 6];
                p[0..2].copy_from_slice(&22u16.to_le_bytes());
                p[2..4].copy_from_slice(&110u16.to_le_bytes());
                p[4..6].copy_from_slice(&10u16.to_le_bytes());
                st.pending.push_back(Self::reply_normal(0x07, &p));
            }
            0x10 => {
                st.pending
                    .push_back(Self::reply_normal(0x10, &[0, 0, 0, 0, 1]));
            }
            0x11 | 0x12 => {
                // GPA6 set_dinput and rumble are fire-and-forget (no reply).
            }
            0x53 => {
                let area = frame[4];
                let channel = frame[5];
                let mode = frame[6];
                let param_len = (frame[3] as usize).saturating_sub(5).min(10);
                let params = &frame[7..7 + param_len];
                if area == 0 {
                    let write_trigger = |hap: &mut Vec<u8>, off: usize| {
                        hap[off] = mode;
                        hap[off + 1..off + 11].fill(0);
                        hap[off + 1..off + 1 + param_len].copy_from_slice(params);
                    };
                    match channel {
                        0 => write_trigger(&mut st.haptics, 1),
                        1 => write_trigger(&mut st.haptics, 12),
                        2 => {
                            write_trigger(&mut st.haptics, 1);
                            write_trigger(&mut st.haptics, 12);
                        }
                        0x10 => st.haptics[23] = mode,
                        0x11 => st.haptics[25] = mode,
                        0x12 => {
                            st.haptics[23] = mode;
                            st.haptics[25] = mode;
                        }
                        _ => {}
                    }
                }
                st.pending.push_back(Self::reply_normal(0x53, &[]));
            }
            0xFA => {
                let op = frame[4];
                match op {
                    0 => st.pending.push_back(Self::reply_normal(0xFA, &[0, 0])),
                    1 => st.pending.push_back(Self::reply_normal(0xFA, &[1, 0])),
                    7 => {
                        // FACTORY_MOTORS is fire-and-forget (no reply).
                    }
                    _ => {}
                }
            }
            0xA0 => {
                let key = frame[4];
                let len = (frame[3] as usize).saturating_sub(3);
                let val = &frame[5..5 + len.min(26)];
                match key {
                    0x01 => {
                        st.settings[2 + 7..2 + 39].fill(0);
                        let n = val.len().min(32);
                        st.settings[2 + 7..2 + 7 + n].copy_from_slice(&val[..n]);
                    }
                    0x14 if !val.is_empty() => st.settings[2 + 4] = u8::from(val[0] != 0),
                    0x17 if !val.is_empty() => st.settings[2 + 40] = u8::from(val[0] != 0),
                    0x19 if !val.is_empty() => st.settings[2 + 39] = u8::from(val[0] != 0),
                    0x20 if !val.is_empty() => st.settings[2 + 3] = val[0],
                    0x22 if !val.is_empty() => st.settings[2 + 43] = val[0],
                    0x25 if !val.is_empty() => st.settings[2 + 47] = u8::from(val[0] != 0),
                    0x26 if !val.is_empty() => st.settings[2 + 52] = u8::from(val[0] != 0),
                    _ => {}
                }
                st.pending.push_back(Self::reply_normal(0xA0, &[0, key]));
            }
            0xA1 => {
                let p = Self::state_payload(&st);
                st.pending.push_back(Self::reply_normal(0xA1, &p));
            }
            0xA2 => {
                let slot = frame[4] as usize;
                if slot < 4 {
                    st.active_slot = slot;
                    st.settings[1] = slot as u8;
                }
                let p = Self::state_payload(&st);
                st.pending.push_back(Self::reply_normal(0xA2, &p));
            }
            0xA3 => {
                let op = frame[4];
                let ram_id = frame[5];
                let slot = st.active_slot;
                let data = match ram_id {
                    1 => &st.settings,
                    4 => &st.lightings[slot],
                    5 => &st.mappings[slot],
                    6 => &st.haptics,
                    _ => return Ok(()),
                };
                if op == 1 {
                    let mut p = [0u8; 10];
                    p[0] = 1;
                    p[1] = 0;
                    p[2] = ram_id;
                    p[3] = slot as u8;
                    p[4..6].copy_from_slice(&(data.len() as u16).to_le_bytes());
                    p[6..10].copy_from_slice(&crate::protocol::crc32_ieee(data).to_le_bytes());
                    st.pending.push_back(Self::reply_v21(0xA3, &p));
                } else if op == 0 {
                    let index = frame[6] as usize;
                    let req_count = frame[7].min(16) as usize;
                    let offset = index * req_count;
                    if offset < data.len() {
                        let count = (data.len() - offset).min(req_count);
                        let mut p = vec![0u8; 8 + count];
                        p[0] = 0;
                        p[1] = 0;
                        p[2] = ram_id;
                        p[3] = slot as u8;
                        p[4..6].copy_from_slice(&(data.len() as u16).to_le_bytes());
                        p[6] = index as u8;
                        p[7] = count as u8;
                        p[8..8 + count].copy_from_slice(&data[offset..offset + count]);
                        st.pending.push_back(Self::reply_v21(0xA3, &p));
                    }
                }
            }
            0xA4 => {
                let op = frame[4];
                let slot = st.active_slot;
                match op {
                    0 => {
                        let ram_id = frame[5];
                        let total = u16::from_le_bytes([frame[6], frame[7]]);
                        let crc = u32::from_le_bytes([frame[8], frame[9], frame[10], frame[11]]);
                        st.upload_ram = Some((ram_id, total, crc, vec![0u8; total as usize]));
                        let mut p = [0u8; 10];
                        p[0] = 0;
                        p[1] = 0;
                        p[2] = ram_id;
                        p[3] = slot as u8;
                        p[4..6].copy_from_slice(&total.to_le_bytes());
                        p[6..10].copy_from_slice(&crc.to_le_bytes());
                        st.pending.push_back(Self::reply_v21(0xA4, &p));
                    }
                    1 => {
                        if let Some((ram_id, _total, _crc, ref mut buf)) = st.upload_ram {
                            let off = u16::from_le_bytes([frame[5], frame[6]]) as usize;
                            let count = frame[7] as usize;
                            let end = (off + count).min(buf.len());
                            buf[off..end].copy_from_slice(&frame[8..8 + (end - off)]);
                            let mut p = [0u8; 10];
                            p[0] = 1;
                            p[1] = 0;
                            p[2] = ram_id;
                            p[3] = slot as u8;
                            p[4..6].copy_from_slice(&(end as u16).to_le_bytes());
                            st.pending.push_back(Self::reply_v21(0xA4, &p));
                        }
                    }
                    2 => {
                        if let Some((ram_id, total, crc, buf)) = st.upload_ram.take() {
                            let actual_crc = crate::protocol::crc32_ieee(&buf);
                            let ok = actual_crc == crc && buf.len() == total as usize;
                            if ok {
                                match ram_id {
                                    4 => st.lightings[slot] = buf,
                                    5 => st.mappings[slot] = buf,
                                    _ => {}
                                }
                            }
                            let mut p = [0u8; 10];
                            p[0] = 2;
                            p[1] = if ok { 0 } else { 4 };
                            p[2] = ram_id;
                            p[3] = slot as u8;
                            p[4..6].copy_from_slice(&total.to_le_bytes());
                            p[6..10].copy_from_slice(&actual_crc.to_le_bytes());
                            st.pending.push_back(Self::reply_v21(0xA4, &p));
                        }
                    }
                    3 => {
                        st.upload_ram = None;
                        let mut p = [0u8; 10];
                        p[0] = 3;
                        st.pending.push_back(Self::reply_v21(0xA4, &p));
                    }
                    _ => {}
                }
            }
            0xA7 => {
                st.pending.push_back(Self::reply_normal(0xA7, &[]));
            }
            _ => {}
        }
        self.cv.notify_all();
        Ok(())
    }

    fn drain(&self) {
        self.state.lock().pending.clear();
    }

    fn next_frame(&self, timeout: Duration) -> Option<[u8; FRAME_SIZE]> {
        let deadline = Instant::now() + timeout;
        let mut st = self.state.lock();
        while st.pending.is_empty() {
            if st.removed {
                return None;
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            self.cv.wait_for(&mut st, deadline - now);
        }
        st.pending.pop_front()
    }

    fn is_removed(&self) -> bool {
        self.state.lock().removed
    }

    fn set_input_handler(&self, handler: Option<InputReportHandler>) {
        *self.input_handler.lock() = handler;
    }

    fn close(&self) {
        self.state.lock().removed = true;
        self.cv.notify_all();
    }
}
