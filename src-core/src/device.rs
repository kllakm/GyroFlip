use crate::backup::{DeviceBackup, ProfileSnapshot};
use crate::error::{Result, VaderError};
use crate::factory::FactoryData;
use crate::lght_v2::LghtV2Config;
use crate::lighting::LightingConfig;
use crate::macros::MacroStore;
use crate::profile::{MappingProfile, Side, SwitchFaceButtons};
use crate::protocol::{
    build_gpa6_request, build_request, checksum, crc32_ieee, parse_gpa6_reply, Command,
    Gpa6ReplyLen, ProtocolDialect, Reply, CMD_GPA6_SAVE_SLOT, FRAME_SIZE, MAGIC,
};
use crate::status::{
    DataReportStatus, DeviceCapabilities, DeviceFeature, DeviceInfo, Gpa6SettingsBlock,
    HardwareStatus, ProfileVersions, ProtocolVersions as Gpa6ProtocolVersions, TriggerHapticModes,
};
use crate::transport::{
    ConnectionKind, InputReportHandler, VaderTransport, WindowsHidConnection, WindowsHidDiscovery,
};
use crate::xmul::XmulDocument;
use parking_lot::Mutex;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const GPA6_RAM_SETTINGS: u8 = 1;
pub const GPA6_RAM_LIGHTING: u8 = 4;
pub const GPA6_RAM_MAPPING: u8 = 5;
pub const GPA6_RAM_HAPTICS: u8 = 6;

const GPA6_OPTION_NAME: u8 = 0x01;
const GPA6_OPTION_QUICK_SWITCH: u8 = 0x14;
const GPA6_OPTION_LOCAL_MAPPING: u8 = 0x17;
const GPA6_OPTION_AUTO_CENTER: u8 = 0x19;
const GPA6_OPTION_SLEEP_MINUTES: u8 = 0x20;
const GPA6_OPTION_STICK_BITS: u8 = 0x22;
const GPA6_OPTION_THIRD_PARTY: u8 = 0x25;
const GPA6_OPTION_XINPUT_HOME: u8 = 0x26;

pub struct VaderDevice {
    pub transport: Arc<dyn VaderTransport>,
    pub connection_kind: ConnectionKind,
    pub info: Option<DeviceInfo>,
    pub dialect: ProtocolDialect,
    pub protocol_versions: Option<Gpa6ProtocolVersions>,
    last_gpa6_request: Mutex<Option<(u8, Vec<u8>)>>,
    cached_hapt: Mutex<Option<[u8; 32]>>,
}

impl VaderDevice {
    pub const PACKET_PAYLOAD: usize = 20;

    pub fn new(transport: Arc<dyn VaderTransport>, connection_kind: ConnectionKind) -> Self {
        Self {
            transport,
            connection_kind,
            info: None,
            dialect: ProtocolDialect::Legacy,
            protocol_versions: None,
            last_gpa6_request: Mutex::new(None),
            cached_hapt: Mutex::new(None),
        }
    }

    pub fn capabilities(&self) -> DeviceCapabilities {
        if self.dialect == ProtocolDialect::Gpa6 {
            DeviceCapabilities::gpa6_xmul_v10()
        } else {
            DeviceCapabilities::legacy()
        }
    }

    pub fn open_first() -> Result<Self> {
        let all = WindowsHidDiscovery::flydigi_interfaces();
        let ctrl = all
            .iter()
            .find(|i| {
                i.usage_page == crate::transport::VaderUsb::CONTROL_USAGE_PAGE
                    && (i.product_id >> 12) == 2
            })
            .cloned()
            .ok_or(VaderError::NotFound)?;
        let kind = WindowsHidDiscovery::connection_kind(&ctrl, &all);
        let conn = WindowsHidConnection::open(ctrl)?;
        let mut dev = Self::new(Arc::new(conn), kind);
        let _ = dev.handshake()?;
        Ok(dev)
    }

    /// Lightweight probe that opens the `0xFFA0` control interface and reads only `0x01`
    /// identity/version info, skipping profile/nickname/UID queries.
    pub fn open_info_only() -> Result<Self> {
        let all = WindowsHidDiscovery::flydigi_interfaces();
        let ctrl = all
            .iter()
            .find(|i| {
                i.usage_page == crate::transport::VaderUsb::CONTROL_USAGE_PAGE
                    && (i.product_id >> 12) == 2
            })
            .cloned()
            .ok_or(VaderError::NotFound)?;
        let kind = WindowsHidDiscovery::connection_kind(&ctrl, &all);
        let conn = WindowsHidConnection::open(ctrl)?;
        let mut dev = Self::new(Arc::new(conn), kind);
        let _ = dev.read_info()?;
        Ok(dev)
    }

    pub fn close(&self) {
        self.transport.close();
    }

    pub fn set_input_handler(&self, handler: Option<InputReportHandler>) {
        self.transport.set_input_handler(handler);
    }

    // ---- Transport helpers ----

    pub fn send(
        &self,
        cmd: Command,
        payload: &[u8],
        timeout: Duration,
        retries: usize,
    ) -> Result<Reply> {
        let frame = build_request(cmd.as_u8(), payload);
        self.send_frame(&frame, cmd.as_u8(), timeout, retries)
    }

    pub fn send_frame(
        &self,
        frame: &[u8; FRAME_SIZE],
        expecting: u8,
        timeout: Duration,
        retries: usize,
    ) -> Result<Reply> {
        for _ in 0..retries.max(1) {
            self.transport.drain();
            self.transport.write(frame)?;
            let deadline = Instant::now() + timeout;
            while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
                if remaining.is_zero() {
                    break;
                }
                let Some(raw) = self.transport.next_frame(remaining) else {
                    break;
                };
                if let Some(reply) = Reply::from_array(raw) {
                    if reply.command() == expecting {
                        return Ok(reply);
                    }
                }
            }
            if self.transport.is_removed() {
                return Err(VaderError::Disconnected);
            }
        }
        Err(VaderError::NoReply(expecting))
    }

    pub fn post(&self, cmd: Command, payload: &[u8]) -> Result<()> {
        let frame = if self.dialect == ProtocolDialect::Gpa6 {
            build_gpa6_request(cmd.as_u8(), payload)
        } else {
            build_request(cmd.as_u8(), payload)
        };
        self.transport.write(&frame)
    }

    /// Sends the strictly gated official SwitchUsb (`0x1F`) request for firmware updates.
    /// Only chip modules `0` (Main), `1` (RF), `2` (SI/BR23), and `6` (Dongle) are permitted.
    pub fn send_bootloader_switch(&self, chip_module: u8) -> Result<()> {
        if !matches!(chip_module, 0 | 1 | 2 | 6) {
            return Err(VaderError::ForbiddenCommand(0x1F));
        }
        // Receiver (module 6) always uses legacy SwitchUsb framing, matching the
        // official factory updater proven on 7.2.2.8 + legacy dongle.
        let frame = if chip_module == 6 || self.dialect != ProtocolDialect::Gpa6 {
            build_request(0x1F, &[chip_module])
        } else {
            build_gpa6_request(0x1F, &[chip_module])
        };
        self.transport.write_bootloader_switch(&frame)
    }

    // ---- GPA6 (7.2.x.x) transport helpers ----

    fn send_gpa6_once(
        &self,
        cmd: u8,
        payload: &[u8],
        len: Gpa6ReplyLen,
        timeout: Duration,
        v21: bool,
    ) -> Result<Vec<u8>> {
        let frame = build_gpa6_request(cmd, payload);
        *self.last_gpa6_request.lock() = Some((cmd, payload.to_vec()));
        self.transport.drain();
        self.transport.write(&frame)?;
        let deadline = Instant::now() + timeout;
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            if remaining.is_zero() {
                break;
            }
            let Some(raw) = self.transport.next_frame(remaining) else {
                break;
            };
            if raw[0] == MAGIC[0] && raw[1] == MAGIC[1] && raw[2] == cmd {
                return parse_gpa6_reply(&raw, cmd, len, v21);
            }
        }
        if self.transport.is_removed() {
            return Err(VaderError::Disconnected);
        }
        Err(VaderError::NoReply(cmd))
    }

    fn gpa6_read_barrier(&self, cmd: u8, timeout: Duration) -> Result<()> {
        let (other, size) = if cmd == Command::ProtocolVersions.as_u8() {
            (Command::Heartbeat.as_u8(), 25)
        } else {
            (Command::ProtocolVersions.as_u8(), 6)
        };
        let _ = self.send_gpa6_once(other, &[], Gpa6ReplyLen::Fixed(size), timeout, false)?;
        Ok(())
    }

    /// Sends a GPA6 request with duplicate-suppression barrier for read-only commands.
    /// Never retries write commands blindly.
    pub fn send_gpa6_payload(
        &self,
        cmd: u8,
        payload: &[u8],
        len: Gpa6ReplyLen,
        timeout: Duration,
        v21: bool,
    ) -> Result<Vec<u8>> {
        let read_only = matches!(cmd, 0x01 | 0x03 | 0x04 | 0x07 | 0x10 | 0xA1 | 0xA3);
        let repeated = self
            .last_gpa6_request
            .lock()
            .as_ref()
            .is_some_and(|(lc, lp)| *lc == cmd && lp.as_slice() == payload);
        if read_only && repeated {
            self.gpa6_read_barrier(cmd, timeout)?;
        }
        match self.send_gpa6_once(cmd, payload, len, timeout, v21) {
            Ok(p) => Ok(p),
            Err(VaderError::NoReply(_)) if read_only && !repeated => {
                self.gpa6_read_barrier(cmd, timeout)?;
                self.send_gpa6_once(cmd, payload, len, timeout, v21)
            }
            Err(e) => Err(e),
        }
    }

    pub fn query_protocol_versions(&mut self) -> Result<Gpa6ProtocolVersions> {
        let p = self.send_gpa6_payload(
            Command::ProtocolVersions.as_u8(),
            &[],
            Gpa6ReplyLen::Fixed(6),
            Duration::from_millis(800),
            false,
        )?;
        let pv = Gpa6ProtocolVersions::from_payload(&p)
            .ok_or_else(|| VaderError::InvalidArgument("Invalid GPA6 protocol versions".into()))?;
        self.protocol_versions = Some(pv);
        Ok(pv)
    }

    pub fn gpa6_ram_info(&self, ram_id: u8) -> Result<(usize, u16, u32)> {
        let p = self.send_gpa6_payload(
            Command::ReadMapping.as_u8(),
            &[1, ram_id],
            Gpa6ReplyLen::Fixed(10),
            Duration::from_millis(1200),
            true,
        )?;
        if p.len() != 10 || p[0] != 1 || p[1] != 0 || p[2] != ram_id {
            return Err(VaderError::InvalidArgument(format!(
                "Invalid GPA6 RAM digest response for RAM {ram_id}"
            )));
        }
        let slot = p[3] as usize;
        if slot >= ProfileVersions::COUNT {
            return Err(VaderError::InvalidArgument(format!(
                "Invalid GPA6 RAM slot {slot}"
            )));
        }
        let total = u16::from_le_bytes([p[4], p[5]]);
        let crc = u32::from_le_bytes([p[6], p[7], p[8], p[9]]);
        if !(1..=4096).contains(&total) {
            return Err(VaderError::InvalidArgument(format!(
                "GPA6 RAM {ram_id} size out of range: {total}"
            )));
        }
        Ok((slot, total, crc))
    }

    pub fn read_ram_gpa6(
        &self,
        ram_id: u8,
        expected_slot: Option<usize>,
    ) -> Result<(usize, (usize, u16, u32), Vec<u8>)> {
        let (slot, total, crc) = self.gpa6_ram_info(ram_id)?;
        if let Some(exp) = expected_slot {
            if slot != exp {
                return Err(VaderError::VerificationFailed(format!(
                    "GPA6 slot mismatch: expected {}, got {}",
                    exp + 1,
                    slot + 1
                )));
            }
        }
        let fp = (slot, total, crc);
        let mut data = Vec::with_capacity(total as usize);
        let pages = (total as usize + 15) / 16;
        for index in 0..pages {
            let count = (total as usize - data.len()).min(16);
            let p = self.send_gpa6_payload(
                Command::ReadMapping.as_u8(),
                &[0, ram_id, index as u8, 16],
                Gpa6ReplyLen::V21ReadPage,
                Duration::from_millis(1200),
                true,
            )?;
            if p.len() < 8 + count
                || p[0] != 0
                || p[1] != 0
                || p[2] != ram_id
                || p[3] as usize != slot
                || u16::from_le_bytes([p[4], p[5]]) != total
                || p[6] as usize != index
            {
                return Err(VaderError::InvalidArgument(format!(
                    "Malformed GPA6 RAM {ram_id} page {index}"
                )));
            }
            data.extend_from_slice(&p[8..8 + count]);
        }
        if data.len() != total as usize || crc32_ieee(&data) != crc {
            return Err(VaderError::VerificationFailed(format!(
                "GPA6 RAM {ram_id} CRC32 mismatch"
            )));
        }
        if self.gpa6_ram_info(ram_id)? != fp {
            return Err(VaderError::VerificationFailed(format!(
                "GPA6 RAM {ram_id} changed during read"
            )));
        }
        Ok((slot, fp, data))
    }

    pub fn write_ram_gpa6(
        &self,
        ram_id: u8,
        data: &[u8],
        expected_slot: usize,
        expected_before: Option<(usize, u16, u32)>,
    ) -> Result<u32> {
        if data.is_empty() || data.len() > 4096 {
            return Err(VaderError::InvalidArgument(format!(
                "GPA6 RAM {ram_id} write size out of range: {}",
                data.len()
            )));
        }
        let current = self.gpa6_ram_info(ram_id)?;
        if let Some(exp) = expected_before {
            if current != exp {
                return Err(VaderError::VerificationFailed(format!(
                    "GPA6 RAM {ram_id} changed before write"
                )));
            }
        } else if current.0 != expected_slot {
            return Err(VaderError::VerificationFailed(format!(
                "GPA6 slot mismatch before write"
            )));
        }
        let total = data.len() as u16;
        let crc = crc32_ieee(data);
        let exchange = |payload: &[u8]| -> Result<(u16, u32)> {
            let ack = self.send_gpa6_payload(
                Command::WriteMappingStart.as_u8(),
                payload,
                Gpa6ReplyLen::Fixed(10),
                Duration::from_millis(1500),
                true,
            )?;
            if ack.len() != 10
                || ack[0] != payload[0]
                || ack[1] != 0
                || ack[2] != ram_id
                || ack[3] as usize != expected_slot
            {
                return Err(VaderError::VerificationFailed(format!(
                    "GPA6 A4 op {} rejected for RAM {ram_id}",
                    payload[0]
                )));
            }
            let sz = u16::from_le_bytes([ack[4], ack[5]]);
            let sum = u32::from_le_bytes([ack[6], ack[7], ack[8], ack[9]]);
            Ok((sz, sum))
        };

        let mut begin = Vec::with_capacity(8);
        begin.push(0);
        begin.push(ram_id);
        begin.extend_from_slice(&total.to_le_bytes());
        begin.extend_from_slice(&crc.to_le_bytes());
        if exchange(&begin)? != (total, crc) {
            let _ = self.send_gpa6_payload(
                Command::WriteMappingStart.as_u8(),
                &[3],
                Gpa6ReplyLen::Fixed(10),
                Duration::from_millis(1000),
                true,
            );
            return Err(VaderError::VerificationFailed(format!(
                "GPA6 A4 begin mismatch for RAM {ram_id}"
            )));
        }

        let mut offset = 0usize;
        while offset < data.len() {
            let end = (offset + 16).min(data.len());
            let chunk = &data[offset..end];
            let mut pkt = Vec::with_capacity(4 + chunk.len());
            pkt.push(1);
            pkt.extend_from_slice(&(offset as u16).to_le_bytes());
            pkt.push(chunk.len() as u8);
            pkt.extend_from_slice(chunk);
            let res = exchange(&pkt);
            if !matches!(res, Ok((sz, _)) if sz as usize == end) {
                let _ = self.send_gpa6_payload(
                    Command::WriteMappingStart.as_u8(),
                    &[3],
                    Gpa6ReplyLen::Fixed(10),
                    Duration::from_millis(1000),
                    true,
                );
                return Err(res
                    .err()
                    .unwrap_or_else(|| VaderError::VerificationFailed("GPA6 chunk length mismatch".into())));
            }
            offset = end;
        }

        let mut commit = Vec::with_capacity(7);
        commit.push(2);
        commit.extend_from_slice(&total.to_le_bytes());
        commit.extend_from_slice(&crc.to_le_bytes());
        if exchange(&commit)? != (total, crc) {
            return Err(VaderError::VerificationFailed(format!(
                "GPA6 A4 commit mismatch for RAM {ram_id}"
            )));
        }
        Ok(crc)
    }

    pub fn save_slot_gpa6(&self, slot: usize) -> Result<()> {
        Self::check_profile(slot)?;
        let _ = self.send_gpa6_payload(
            CMD_GPA6_SAVE_SLOT,
            &[1, slot as u8],
            Gpa6ReplyLen::Fixed(0),
            Duration::from_secs(10),
            false,
        )?;
        Ok(())
    }

    pub fn set_option_gpa6(&self, key: u8, value: &[u8]) -> Result<()> {
        let mut payload = Vec::with_capacity(1 + value.len());
        payload.push(key);
        payload.extend_from_slice(value);
        let ack = self.send_gpa6_payload(
            Command::Gpa6Options.as_u8(),
            &payload,
            Gpa6ReplyLen::Fixed(2),
            Duration::from_millis(1000),
            false,
        )?;
        if ack.len() < 2 || ack[0] != 0 || ack[1] != key {
            return Err(VaderError::VerificationFailed(format!(
                "GPA6 option 0x{key:02X} rejected"
            )));
        }
        Ok(())
    }

    fn read_gpa6_settings(&self) -> Result<Gpa6SettingsBlock> {
        let (_, _, raw) = self.read_ram_gpa6(GPA6_RAM_SETTINGS, None)?;
        Gpa6SettingsBlock::from_bytes(&raw)
            .ok_or_else(|| VaderError::InvalidArgument("Invalid GPA6 settings block".into()))
    }

    // ---- Identity & hardware status ----

    pub fn handshake(&mut self) -> Result<DeviceInfo> {
        let info = self.read_info()?;
        if self.dialect == ProtocolDialect::Gpa6 {
            let _ = self.profile_versions();
            let _ = self.read_nickname();
            let _ = self.read_uid();
        } else {
            let _ = self.send(Command::ProfileVersions, &[], Duration::from_millis(600), 2);
            let _ = self.send(Command::ReadNickname, &[], Duration::from_millis(600), 2);
            let _ = self.send(Command::ReadUid, &[], Duration::from_millis(600), 2);
        }
        Ok(info)
    }

    /// Accepts a GPA6 `0x01` heartbeat whose byte-31 checksum was invalidated ONLY
    /// because a pre-`0.4.8.5` 2.4 GHz dongle patched bytes 17..19 without recomputing
    /// the GPA6 checksum. Never relaxes checks on cable, `>= 0.4.8.5` dongles, or other commands.
    fn parse_legacy_dongle_gpa6_heartbeat(&self, raw: &[u8; FRAME_SIZE]) -> Option<DeviceInfo> {
        if self.connection_kind != ConnectionKind::Dongle {
            return None;
        }
        if raw[0..2] != MAGIC || raw[2] != Command::Heartbeat.as_u8() || raw[3] != 1 || raw[4] != 0
        {
            return None;
        }
        let reply = Reply::from_array(*raw)?;
        let mut info = DeviceInfo::from_reply(&reply);
        if !info.is_vader5() || !info.gpa6 || !DeviceInfo::is_valid_bcd(info.firmware_raw) {
            return None;
        }
        let dongle = info.dongle_raw();
        if !DeviceInfo::is_valid_bcd(dongle) || dongle >= 0x0485 {
            return None;
        }
        let si = info.si_raw();
        let rf = info.rf_raw();
        if (si != 0 && !DeviceInfo::is_valid_bcd(si)) || (rf != 0 && !DeviceInfo::is_valid_bcd(rf)) {
            return None;
        }
        // Physical USB descriptor (`0xFFEE`) already proved this is the 2.4 GHz dongle.
        info.connect_byte = 1;
        Some(info)
    }

    pub fn read_info(&mut self) -> Result<DeviceInfo> {
        let mut legacy_dongle_fallback: Option<DeviceInfo> = None;

        // 1. Try Legacy 7.1 heartbeat first (short timeout).
        if let Ok(reply) = self.send(Command::Heartbeat, &[], Duration::from_millis(500), 2) {
            let info = DeviceInfo::from_reply(&reply);
            if !info.gpa6 && info.firmware_raw > 0 {
                self.dialect = ProtocolDialect::Legacy;
                self.protocol_versions = None;
                self.info = Some(info.clone());
                return Ok(info);
            }
            if info.gpa6 {
                // Accept a valid GPA6 reply immediately WITHOUT sending a second 0x01
                // (7.2.2.8 drops consecutive duplicate commands).
                if let Ok(payload) = parse_gpa6_reply(
                    &reply.raw,
                    Command::Heartbeat.as_u8(),
                    Gpa6ReplyLen::Fixed(25),
                    false,
                ) {
                    let mut raw = [0u8; FRAME_SIZE];
                    raw[0] = MAGIC[0];
                    raw[1] = MAGIC[1];
                    raw[2] = Command::Heartbeat.as_u8();
                    raw[3] = 1;
                    raw[4] = 0;
                    raw[5..30].copy_from_slice(&payload);
                    raw[31] = checksum(&raw[2..31]);
                    if let Some(norm) = Reply::from_array(raw) {
                        let mut final_info = DeviceInfo::from_reply(&norm);
                        *self.last_gpa6_request.lock() =
                            Some((Command::Heartbeat.as_u8(), Vec::new()));
                        self.dialect = ProtocolDialect::Gpa6;
                        final_info.protocol_versions = self.query_protocol_versions().ok();
                        self.info = Some(final_info.clone());
                        return Ok(final_info);
                    }
                }
                if let Some(mut fallback) = self.parse_legacy_dongle_gpa6_heartbeat(&reply.raw) {
                    *self.last_gpa6_request.lock() =
                        Some((Command::Heartbeat.as_u8(), Vec::new()));
                    self.dialect = ProtocolDialect::Gpa6;
                    fallback.protocol_versions = self.query_protocol_versions().ok();
                    self.info = Some(fallback.clone());
                    return Ok(fallback);
                }
            }
            if let Some(fallback) = self.parse_legacy_dongle_gpa6_heartbeat(&reply.raw) {
                legacy_dongle_fallback = Some(fallback);
            }
        }

        // 2. Try GPA6 7.2 heartbeat (25-byte payload, checksum at byte 31).
        let frame = build_gpa6_request(Command::Heartbeat.as_u8(), &[]);
        *self.last_gpa6_request.lock() = Some((Command::Heartbeat.as_u8(), Vec::new()));
        self.transport.drain();
        self.transport.write(&frame)?;
        let deadline = Instant::now() + Duration::from_millis(900);
        let mut gpa6_raw: Option<[u8; FRAME_SIZE]> = None;
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            if remaining.is_zero() {
                break;
            }
            let Some(raw) = self.transport.next_frame(remaining) else {
                break;
            };
            if raw[0] == MAGIC[0] && raw[1] == MAGIC[1] && raw[2] == Command::Heartbeat.as_u8() {
                gpa6_raw = Some(raw);
                break;
            }
        }

        let info = if let Some(raw_rx) = gpa6_raw {
            match parse_gpa6_reply(
                &raw_rx,
                Command::Heartbeat.as_u8(),
                Gpa6ReplyLen::Fixed(25),
                false,
            ) {
                Ok(payload) => {
                    let mut raw = [0u8; FRAME_SIZE];
                    raw[0] = MAGIC[0];
                    raw[1] = MAGIC[1];
                    raw[2] = Command::Heartbeat.as_u8();
                    raw[3] = 1;
                    raw[4] = 0;
                    raw[5..30].copy_from_slice(&payload);
                    raw[31] = checksum(&raw[2..31]);
                    let reply = Reply::from_array(raw).ok_or(VaderError::NoReply(0x01))?;
                    DeviceInfo::from_reply(&reply)
                }
                Err(e) => {
                    let is_checksum_err =
                        e.to_string().to_ascii_lowercase().contains("checksum");
                    if is_checksum_err {
                        if let Some(fb) = self
                            .parse_legacy_dongle_gpa6_heartbeat(&raw_rx)
                            .or(legacy_dongle_fallback)
                        {
                            fb
                        } else {
                            return Err(e);
                        }
                    } else {
                        return Err(e);
                    }
                }
            }
        } else if let Some(fb) = legacy_dongle_fallback {
            fb
        } else if self.transport.is_removed() {
            return Err(VaderError::Disconnected);
        } else {
            return Err(VaderError::NoReply(Command::Heartbeat.as_u8()));
        };

        self.dialect = if info.gpa6 {
            ProtocolDialect::Gpa6
        } else {
            ProtocolDialect::Legacy
        };
        let mut final_info = info;
        if self.dialect == ProtocolDialect::Gpa6 {
            final_info.protocol_versions = self.query_protocol_versions().ok();
        }
        self.info = Some(final_info.clone());
        Ok(final_info)
    }

    pub fn read_uid(&self) -> Result<String> {
        if self.dialect == ProtocolDialect::Gpa6 {
            let p = self.send_gpa6_payload(
                Command::ReadUid.as_u8(),
                &[],
                Gpa6ReplyLen::Fixed(13),
                Duration::from_millis(800),
                false,
            )?;
            return Ok(p.iter().map(|b| format!("{b:02x}")).collect::<String>());
        }
        let reply = self.send(Command::ReadUid, &[], Duration::from_millis(600), 3)?;
        Ok(reply.raw[5..18]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>())
    }

    pub fn hardware_status(&self) -> Result<HardwareStatus> {
        if self.dialect == ProtocolDialect::Gpa6 {
            return Ok(self.read_gpa6_settings()?.to_hardware_status());
        }
        let reply = self.send(Command::HardwareStatus, &[], Duration::from_millis(800), 4)?;
        Ok(HardwareStatus::from_reply(&reply))
    }

    pub fn set_feature(&self, feature: DeviceFeature, enabled: bool) -> Result<()> {
        if self.dialect == ProtocolDialect::Gpa6 {
            let key = match feature {
                DeviceFeature::FastProfileSwap => GPA6_OPTION_QUICK_SWITCH,
                DeviceFeature::XboxHomeButton => GPA6_OPTION_XINPUT_HOME,
                DeviceFeature::Turbo => GPA6_OPTION_LOCAL_MAPPING,
                DeviceFeature::JoystickAutoCalibration => GPA6_OPTION_AUTO_CENTER,
                _ => {
                    return Err(VaderError::InvalidArgument(format!(
                        "{} is not exposed on GPA6 firmware",
                        feature.title()
                    )));
                }
            };
            return self.set_option_gpa6(key, &[u8::from(enabled)]);
        }
        let _ = self.send(
            Command::FeatureToggle,
            &[feature.as_u8(), u8::from(enabled)],
            Duration::from_millis(600),
            3,
        )?;
        Ok(())
    }

    pub fn set_sleep_time(&self, minutes: u8) -> Result<()> {
        if self.dialect == ProtocolDialect::Gpa6 {
            return self.set_option_gpa6(GPA6_OPTION_SLEEP_MINUTES, &[minutes]);
        }
        let _ = self.send(
            Command::SleepTime,
            &[minutes],
            Duration::from_millis(600),
            3,
        )?;
        Ok(())
    }

    pub fn set_joystick_precision(&self, code: u8) -> Result<()> {
        if !HardwareStatus::PRECISION_CHOICES
            .iter()
            .any(|&(c, _)| c == code)
        {
            return Err(VaderError::InvalidArgument(format!(
                "Unsupported stick precision {code}."
            )));
        }
        if self.dialect == ProtocolDialect::Gpa6 {
            let bits = Gpa6SettingsBlock::bits_from_precision_code(code).ok_or_else(|| {
                VaderError::InvalidArgument(format!("Unsupported stick precision {code}."))
            })?;
            return self.set_option_gpa6(GPA6_OPTION_STICK_BITS, &[bits]);
        }
        let _ = self.send(
            Command::JoystickPrecision,
            &[code],
            Duration::from_millis(600),
            3,
        )?;
        Ok(())
    }

    pub fn set_joystick_sensitivity(&self, value: u8) -> Result<()> {
        if self.dialect == ProtocolDialect::Gpa6 {
            return Err(VaderError::InvalidArgument(
                "Center sensitivity is not configurable via GPA6 options.".to_string(),
            ));
        }
        if !(14..=20).contains(&value) {
            return Err(VaderError::InvalidArgument(
                "Sensitivity must be 14..=20.".to_string(),
            ));
        }
        let _ = self.send(
            Command::JoystickSensitivity,
            &[value],
            Duration::from_millis(600),
            3,
        )?;
        Ok(())
    }

    pub fn read_nickname(&self) -> Result<Option<String>> {
        if self.dialect == ProtocolDialect::Gpa6 {
            return Ok(self.read_gpa6_settings()?.nickname());
        }
        let reply = self.send(Command::ReadNickname, &[], Duration::from_millis(600), 3)?;
        let end = reply.raw[5..31]
            .iter()
            .position(|&b| b == 0 || b == 0xFF)
            .unwrap_or(26);
        let bytes = &reply.raw[5..5 + end];
        if bytes.is_empty() {
            return Ok(None);
        }
        match std::str::from_utf8(bytes) {
            Ok(s) if !s.chars().any(|c| c.is_control()) => Ok(Some(s.to_string())),
            _ => Ok(None),
        }
    }

    /// Names the controller (1..=26 UTF-8 bytes).
    /// Legacy deliberately omits the checksum byte because 7.1.x stores one byte past the name.
    pub fn write_nickname(&self, name: &str) -> Result<()> {
        let mut s = name.to_string();
        while s.len() > 26 {
            s.pop();
        }
        let bytes = s.as_bytes();
        if bytes.is_empty() {
            return Err(VaderError::InvalidArgument(
                "The name cannot be empty.".to_string(),
            ));
        }
        if self.dialect == ProtocolDialect::Gpa6 {
            self.set_option_gpa6(GPA6_OPTION_NAME, bytes)?;
            let read_back = self.read_nickname()?;
            if read_back.as_deref() != Some(s.as_str()) {
                return Err(VaderError::VerificationFailed(
                    "the controller did not keep the new name".to_string(),
                ));
            }
            return Ok(());
        }
        let mut frame = [0u8; FRAME_SIZE];
        frame[0] = MAGIC[0];
        frame[1] = MAGIC[1];
        frame[2] = Command::WriteNickname.as_u8();
        frame[3] = (2 + bytes.len()) as u8;
        frame[4..4 + bytes.len()].copy_from_slice(bytes);
        let _ = self.send_frame(
            &frame,
            Command::WriteNickname.as_u8(),
            Duration::from_millis(600),
            1,
        );
        let read_back = self.read_nickname()?;
        if read_back.as_deref() != Some(s.as_str()) {
            return Err(VaderError::VerificationFailed(
                "the controller did not keep the new name".to_string(),
            ));
        }
        Ok(())
    }

    pub fn data_report_status(&self) -> Result<DataReportStatus> {
        if self.dialect == ProtocolDialect::Gpa6 {
            let p = self.send_gpa6_payload(
                Command::DataReportStatus.as_u8(),
                &[],
                Gpa6ReplyLen::Fixed(5),
                Duration::from_millis(800),
                false,
            )?;
            return DataReportStatus::from_gpa6_reply(&p).ok_or_else(|| {
                VaderError::InvalidArgument("Invalid GPA6 access status reply".into())
            });
        }
        let reply = self.send(Command::DataReportStatus, &[], Duration::from_millis(600), 5)?;
        Ok(DataReportStatus::from_reply(&reply))
    }

    pub fn set_data_report(
        &self,
        controller: Option<bool>,
        raw_stream: Option<bool>,
        keyboard: Option<bool>,
        mouse: Option<bool>,
        third_party: Option<bool>,
    ) -> Result<()> {
        if self.dialect == ProtocolDialect::Gpa6 {
            if let Some(raw) = raw_stream {
                // GPA6 set_dinput requires >= 2 payload bytes, reads data[1], and sends no reply.
                self.post(Command::SetDataReport, &[0x00, u8::from(raw)])?;
            }
            if let Some(tp) = third_party {
                self.set_option_gpa6(GPA6_OPTION_THIRD_PARTY, &[u8::from(tp)])?;
            }
            return Ok(());
        }
        let flag = |v: Option<bool>| v.map(u8::from).unwrap_or(0xFF);
        let _ = self.send(
            Command::SetDataReport,
            &[
                flag(controller),
                flag(raw_stream),
                flag(keyboard),
                flag(mouse),
                flag(third_party),
            ],
            Duration::from_millis(600),
            3,
        )?;
        Ok(())
    }

    pub fn set_input_stream(&self, enabled: bool) -> Result<()> {
        self.set_data_report(None, Some(enabled), None, None, None)
    }

    pub fn rumble(
        &self,
        grip_left: u8,
        grip_right: u8,
        trigger_left: u8,
        trigger_right: u8,
    ) -> Result<()> {
        self.post(Command::Rumble, &[grip_left, grip_right, trigger_left, trigger_right])
    }

    pub fn read_trigger_haptics(&self) -> Result<TriggerHapticModes> {
        if self.dialect != ProtocolDialect::Gpa6 {
            return Ok(TriggerHapticModes::default());
        }
        let (_, _, raw) = self.read_ram_gpa6(GPA6_RAM_HAPTICS, None)?;
        if raw.len() >= 32 && raw[0] == 2 {
            let mut snap = [0u8; 32];
            snap.copy_from_slice(&raw[0..32]);
            *self.cached_hapt.lock() = Some(snap);
        }
        TriggerHapticModes::from_hapt_ram(&raw)
            .ok_or_else(|| VaderError::InvalidArgument("Invalid GPA6 HAPT RAM block".into()))
    }

    pub fn set_trigger_haptic_mode(
        &self,
        side: Side,
        wave_enabled: bool,
    ) -> Result<TriggerHapticModes> {
        if self.dialect != ProtocolDialect::Gpa6 {
            return Err(VaderError::InvalidArgument(
                "Trigger haptic mode (0x53) is only supported on GPA6 (7.2.x) firmware."
                    .to_string(),
            ));
        }
        let channel = match side {
            Side::Left => 0u8,
            Side::Right => 1u8,
        };
        let payload: &[u8] = if wave_enabled {
            // threshold=0 lets Follow Rumble (Wave) vibrate triggers even when not pulled.
            &[0, channel, 2, 0, 64, 0]
        } else {
            &[0, channel, 0]
        };
        let _ = self.send_gpa6_payload(
            Command::HapticMode.as_u8(),
            payload,
            Gpa6ReplyLen::Fixed(0),
            Duration::from_millis(900),
            false,
        )?;
        self.read_trigger_haptics()
    }

    /// Fast fire-and-forget `0x53` write so motor tests never block on 600 ms reply waits.
    fn post_haptic_mode_gpa6(&self, payload: &[u8]) {
        let _ = self.post(Command::HapticMode, payload);
        std::thread::sleep(Duration::from_millis(12));
    }

    fn restore_trigger_haptic_gpa6(&self, channel: u8, slice_11: &[u8]) {
        if slice_11.len() < 11 {
            self.post_haptic_mode_gpa6(&[0, channel, 0]);
            return;
        }
        match slice_11[0] {
            0 => self.post_haptic_mode_gpa6(&[0, channel, 0]),
            1 => {
                let mut payload = [0u8; 13];
                payload[0] = 0;
                payload[1] = channel;
                payload[2] = 1;
                payload[3..13].copy_from_slice(&slice_11[1..11]);
                self.post_haptic_mode_gpa6(&payload);
            }
            2 => self.post_haptic_mode_gpa6(&[
                0,
                channel,
                2,
                slice_11[1],
                slice_11[2],
                slice_11[3],
            ]),
            _ => self.post_haptic_mode_gpa6(&[0, channel, 0]),
        }
    }

    fn restore_grip_haptic_gpa6(&self, channel: u8, mode: u8) {
        if mode == 0 {
            self.post_haptic_mode_gpa6(&[0, channel, 0]);
        } else {
            // Pass level=0 so haptics_reload's notify_play(0, 0, 50) is silent while restoring GRIP_WAVE.
            self.post_haptic_mode_gpa6(&[0, channel, 1, 0]);
        }
    }

    /// Pulses grip and/or trigger motors independently for `duration_ms`.
    /// On GPA6 (7.2.x), `Command::Rumble` (0x12) ignores trigger bytes and only follows grip levels
    /// on channels enabled via `0x53` (`HapticMode`). Uses cached `HAPT` + fast fire-and-forget
    /// `0x53` routing (never entering factory mode `0xFA`) for instant, isolated testing.
    pub fn test_motors(
        &self,
        grip_left: u8,
        grip_right: u8,
        trigger_left: u8,
        trigger_right: u8,
        duration_ms: u32,
    ) -> Result<()> {
        let dur = duration_ms.clamp(80, 1200);
        if self.dialect != ProtocolDialect::Gpa6 {
            self.rumble(grip_left, grip_right, trigger_left, trigger_right)?;
            std::thread::sleep(Duration::from_millis(dur as u64));
            let _ = self.rumble(0, 0, 0, 0);
            return Ok(());
        }

        let saved_hapt = {
            let cached = *self.cached_hapt.lock();
            if cached.is_some() {
                cached
            } else {
                let fetched = self
                    .read_ram_gpa6(GPA6_RAM_HAPTICS, None)
                    .ok()
                    .map(|(_, _, r)| r)
                    .filter(|r| r.len() >= 32 && r[0] == 2)
                    .map(|r| {
                        let mut snap = [0u8; 32];
                        snap.copy_from_slice(&r[0..32]);
                        snap
                    });
                if fetched.is_some() {
                    *self.cached_hapt.lock() = fetched;
                }
                fetched
            }
        };

        let mut orig_lt = [0u8; 11];
        let mut orig_rt = [0u8; 11];
        let mut orig_lg_mode = 1u8;
        let mut orig_rg_mode = 1u8;
        if let Some(ref raw) = saved_hapt {
            orig_lt.copy_from_slice(&raw[1..12]);
            orig_rt.copy_from_slice(&raw[12..23]);
            orig_lg_mode = raw[23];
            orig_rg_mode = raw[25];
        }

        let want_lg = grip_left > 0;
        let want_rg = grip_right > 0;
        let want_lt = trigger_left > 0;
        let want_rt = trigger_right > 0;

        let need_hapt_override = want_lt
            || want_rt
            || orig_lt[0] != 0
            || orig_rt[0] != 0
            || (want_lg && orig_lg_mode == 0)
            || (want_rg && orig_rg_mode == 0);

        if need_hapt_override {
            // Configure grips (0x10 = left, 0x11 = right, 0x12 = both)
            if !want_lg && !want_rg {
                self.post_haptic_mode_gpa6(&[0, 0x12, 0]);
            } else if want_lg && want_rg {
                self.post_haptic_mode_gpa6(&[0, 0x12, 1, 0]);
            } else {
                if want_lg {
                    self.post_haptic_mode_gpa6(&[0, 0x10, 1, 0]);
                } else {
                    self.post_haptic_mode_gpa6(&[0, 0x10, 0]);
                }
                if want_rg {
                    self.post_haptic_mode_gpa6(&[0, 0x11, 1, 0]);
                } else {
                    self.post_haptic_mode_gpa6(&[0, 0x11, 0]);
                }
            }

            // Configure triggers (0 = left, 1 = right; threshold=0 vibrates even unpressed)
            if want_lt {
                self.post_haptic_mode_gpa6(&[0, 0, 2, 0, 64, 0]);
            } else {
                self.post_haptic_mode_gpa6(&[0, 0, 0]);
            }
            if want_rt {
                self.post_haptic_mode_gpa6(&[0, 1, 2, 0, 64, 0]);
            } else {
                self.post_haptic_mode_gpa6(&[0, 1, 0]);
            }

            std::thread::sleep(Duration::from_millis(15));
        }

        let drive_l = grip_left.max(trigger_left);
        let drive_r = grip_right.max(trigger_right);

        let start = Instant::now();
        let target = Duration::from_millis(dur as u64);
        let mut loop_res: Result<()> = Ok(());
        while start.elapsed() < target {
            if let Err(e) = self.rumble(drive_l, drive_r, 0, 0) {
                loop_res = Err(e);
                break;
            }
            std::thread::sleep(Duration::from_millis(70));
        }

        let _ = self.rumble(0, 0, 0, 0);

        if need_hapt_override {
            std::thread::sleep(Duration::from_millis(20));
            self.restore_trigger_haptic_gpa6(0, &orig_lt);
            self.restore_trigger_haptic_gpa6(1, &orig_rt);
            self.restore_grip_haptic_gpa6(0x10, orig_lg_mode);
            self.restore_grip_haptic_gpa6(0x11, orig_rg_mode);
            std::thread::sleep(Duration::from_millis(15));
            self.transport.drain();
        }

        loop_res
    }

    // ---- Profiles ----

    pub fn profile_versions(&self) -> Result<ProfileVersions> {
        if self.dialect == ProtocolDialect::Gpa6 {
            let p = self.send_gpa6_payload(
                Command::ProfileVersions.as_u8(),
                &[],
                Gpa6ReplyLen::Fixed(11),
                Duration::from_millis(900),
                false,
            )?;
            return ProfileVersions::from_gpa6_payload(&p)
                .ok_or_else(|| VaderError::InvalidArgument("Invalid GPA6 0xA1 payload".into()));
        }
        let reply = self.send(Command::ProfileVersions, &[], Duration::from_millis(800), 4)?;
        Ok(ProfileVersions::from_reply(&reply))
    }

    pub fn activate(&self, profile: usize) -> Result<()> {
        Self::check_profile(profile)?;
        if self.dialect == ProtocolDialect::Gpa6 {
            for attempt in 0..3 {
                let _ = self.send_gpa6_payload(
                    Command::ActivateProfile.as_u8(),
                    &[profile as u8],
                    Gpa6ReplyLen::Fixed(11),
                    Duration::from_millis(900),
                    false,
                )?;
                thread::sleep(Duration::from_millis(80 + 80 * attempt));
                if self.profile_versions()?.active == profile {
                    *self.cached_hapt.lock() = None;
                    return Ok(());
                }
            }
            return Err(VaderError::VerificationFailed(format!(
                "profile {} did not become active",
                profile + 1
            )));
        }
        for attempt in 0..3 {
            let _ = self.send(
                Command::ActivateProfile,
                &[profile as u8],
                Duration::from_millis(600),
                3,
            )?;
            thread::sleep(Duration::from_millis(150 + 100 * attempt));
            if self.profile_versions()?.active == profile {
                return Ok(());
            }
        }
        Err(VaderError::VerificationFailed(format!(
            "profile {} did not become active",
            profile + 1
        )))
    }

    pub fn read_blob(&self, cmd: Command, profile: usize) -> Result<Vec<u8>> {
        let first = self.send(
            cmd,
            &[profile as u8, Self::PACKET_PAYLOAD as u8],
            Duration::from_millis(1500),
            3,
        )?;
        let total = first.total();
        if total == 0 {
            return Ok(Vec::new());
        }
        let mut chunks: Vec<Option<[u8; Self::PACKET_PAYLOAD]>> = vec![None; total];
        let absorb = |r: &Reply, chunks: &mut [Option<[u8; Self::PACKET_PAYLOAD]>]| {
            let idx = r.index();
            if idx < total {
                let mut pkt = [0u8; Self::PACKET_PAYLOAD];
                pkt.copy_from_slice(&r.raw[6..6 + Self::PACKET_PAYLOAD]);
                chunks[idx] = Some(pkt);
            }
        };
        absorb(&first, &mut chunks);
        while chunks.iter().any(|c| c.is_none()) {
            let Some(raw) = self.transport.next_frame(Duration::from_millis(1500)) else {
                if self.transport.is_removed() {
                    return Err(VaderError::Disconnected);
                }
                let received = chunks.iter().filter(|c| c.is_some()).count();
                return Err(VaderError::TransferStalled {
                    command: cmd.as_u8(),
                    received,
                    expected: total,
                });
            };
            if let Some(r) = Reply::from_array(raw) {
                if r.command() == cmd.as_u8() {
                    absorb(&r, &mut chunks);
                }
            }
        }
        let mut out = Vec::with_capacity(total * Self::PACKET_PAYLOAD);
        for c in chunks.into_iter().flatten() {
            out.extend_from_slice(&c);
        }
        Ok(out)
    }

    pub fn write_blob(
        &self,
        start: Command,
        pack: Command,
        profile: usize,
        bytes: &[u8],
        mut progress: Option<&mut dyn FnMut(f64)>,
    ) -> Result<()> {
        let mut chunks: Vec<Vec<u8>> = bytes
            .chunks(Self::PACKET_PAYLOAD)
            .map(|c| c.to_vec())
            .collect();
        if chunks.is_empty() || chunks.len() >= 256 {
            return Err(VaderError::InvalidArgument("bad blob size".to_string()));
        }
        if start != Command::WriteLightingStart {
            if let Some(last) = chunks.last_mut() {
                if last.len() < Self::PACKET_PAYLOAD {
                    last.resize(Self::PACKET_PAYLOAD, 0xFF);
                }
            }
        }
        let _ = self.send(
            start,
            &[
                profile as u8,
                0,
                chunks.len() as u8,
                Self::PACKET_PAYLOAD as u8,
            ],
            Duration::from_millis(1000),
            3,
        )?;
        let count = chunks.len();
        for (i, chunk) in chunks.iter().enumerate() {
            let mut payload = Vec::with_capacity(1 + chunk.len());
            payload.push(i as u8);
            payload.extend_from_slice(chunk);
            let _ = self.send(pack, &payload, Duration::from_millis(1000), 3)?;
            if let Some(ref mut cb) = progress {
                cb((i + 1) as f64 / count as f64);
            }
        }
        Ok(())
    }

    pub fn save(&self, data_version: u16) -> Result<()> {
        let le = data_version.to_le_bytes();
        let _ = self.send(Command::SaveConfig, &le, Duration::from_secs(10), 2)?;
        Ok(())
    }

    /// Reads one profile (side effect: the controller makes it active).
    pub fn read_profile(&self, profile: usize) -> Result<MappingProfile> {
        Self::check_profile(profile)?;
        Ok(MappingProfile::new(
            self.read_blob(Command::ReadMapping, profile)?,
        ))
    }

    pub fn read_lighting(&self, profile: usize) -> Result<LightingConfig> {
        Self::check_profile(profile)?;
        Ok(LightingConfig::new(
            self.read_blob(Command::ReadLighting, profile)?,
        ))
    }

    pub fn read_macros(&self, profile: usize) -> Result<MacroStore> {
        Self::check_profile(profile)?;
        Ok(MacroStore::from_bytes(
            self.read_blob(Command::ReadMacros, profile)?,
        ))
    }

    pub fn read_snapshot(&self, profile: usize) -> Result<ProfileSnapshot> {
        Self::check_profile(profile)?;
        if self.dialect == ProtocolDialect::Gpa6 {
            if self.profile_versions()?.active != profile {
                self.activate(profile)?;
            }
            let (_, _, xmul_raw) = self.read_ram_gpa6(GPA6_RAM_MAPPING, Some(profile))?;
            let xmul = XmulDocument::parse_enveloped(&xmul_raw)?;
            let lght_v2 = self
                .read_ram_gpa6(GPA6_RAM_LIGHTING, Some(profile))
                .ok()
                .and_then(|(_, _, raw)| LghtV2Config::parse_enveloped(&raw).ok())
                .unwrap_or_default();
            return Ok(ProfileSnapshot {
                index: profile,
                mapping: FactoryData::mapping(profile),
                lighting: FactoryData::lighting(),
                macro_bytes: Vec::new(),
                xmul: Some(xmul),
                lght_v2: Some(lght_v2),
            });
        }
        let mapping = self.read_profile(profile)?;
        let lighting = self.read_lighting(profile)?;
        let macro_bytes = self.read_blob(Command::ReadMacros, profile)?;
        Ok(ProfileSnapshot {
            index: profile,
            mapping,
            lighting,
            macro_bytes,
            xmul: None,
            lght_v2: None,
        })
    }

    /// Writes `XMUL v10` (`RAM 5`) and/or `LGHT v2` (`RAM 4`) on GPA6 firmware,
    /// saves the slot (`0xA7`), and verifies exact byte-for-byte read-back.
    pub fn commit_gpa6(
        &self,
        profile: usize,
        xmul: Option<&XmulDocument>,
        lght: Option<&LghtV2Config>,
    ) -> Result<ProfileSnapshot> {
        Self::check_profile(profile)?;
        if self.profile_versions()?.active != profile {
            self.activate(profile)?;
        }
        let xmul_bytes = match xmul {
            Some(doc) => Some(doc.encode_enveloped()?),
            None => None,
        };
        let lght_bytes = match lght {
            Some(cfg) => Some(cfg.encode_enveloped()?),
            None => None,
        };
        if let Some(ref xb) = xmul_bytes {
            self.write_ram_gpa6(GPA6_RAM_MAPPING, xb, profile, None)?;
        }
        if let Some(ref lb) = lght_bytes {
            self.write_ram_gpa6(GPA6_RAM_LIGHTING, lb, profile, None)?;
        }
        self.save_slot_gpa6(profile)?;
        let after = self.read_snapshot(profile)?;
        if let Some(ref xb) = xmul_bytes {
            let rb = after
                .xmul
                .as_ref()
                .ok_or_else(|| VaderError::VerificationFailed("Missing XMUL read-back".into()))?
                .encode_enveloped()?;
            if rb != *xb {
                return Err(VaderError::VerificationFailed(format!(
                    "GPA6 profile {} XMUL ({})",
                    profile + 1,
                    diff_summary(xb, &rb)
                )));
            }
        }
        if let Some(ref lb) = lght_bytes {
            let rb = after
                .lght_v2
                .as_ref()
                .ok_or_else(|| VaderError::VerificationFailed("Missing LGHT v2 read-back".into()))?
                .encode_enveloped()?;
            if rb != *lb {
                return Err(VaderError::VerificationFailed(format!(
                    "GPA6 profile {} LGHT v2 ({})",
                    profile + 1,
                    diff_summary(lb, &rb)
                )));
            }
        }
        Ok(after)
    }

    pub fn read_all_snapshots(&self) -> Result<Vec<ProfileSnapshot>> {
        let before = self.profile_versions()?.active;
        let mut out = Vec::with_capacity(ProfileVersions::COUNT);
        for i in 0..ProfileVersions::COUNT {
            out.push(self.read_snapshot(i)?);
        }
        if self.profile_versions().map(|v| v.active).ok() != Some(before) {
            let _ = self.activate(before);
        }
        Ok(out)
    }

    /// Writes changed stores for one profile, saves to flash (`0xA6`), and verifies by reading back.
    pub fn commit(
        &self,
        profile: usize,
        mapping: Option<MappingProfile>,
        lighting: Option<&LightingConfig>,
        macros: Option<&MacroStore>,
        raw_macros: Option<&[u8]>,
        forced_tag: Option<u16>,
    ) -> Result<ProfileSnapshot> {
        Self::check_profile(profile)?;
        if let Some(ref m) = mapping {
            if !m.is_layout_supported() {
                return Err(VaderError::UnsupportedLayout(format!(
                    "This profile uses mapping layout {}. OpenStation only writes layout 3.2.",
                    m.layout_description()
                )));
            }
        }
        if self.profile_versions()?.active != profile {
            self.activate(profile)?;
        }
        let versions = self.profile_versions()?;
        let mut tag = versions.data_versions[profile];
        let mut mapping_to_write = mapping;
        if let Some(ft) = forced_tag {
            tag = ft;
        } else if mapping_to_write.is_some() || tag == ProfileVersions::UNWRITTEN {
            tag = Self::fresh_tag(tag);
        }
        if let Some(ref mut m) = mapping_to_write {
            m.set_data_version(tag);
        }
        let encoded_macros: Option<Vec<u8>> = match raw_macros {
            Some(b) => Some(b.to_vec()),
            None => match macros {
                Some(ms) => Some(ms.encoded()?),
                None => None,
            },
        };

        if let Some(ref m) = mapping_to_write {
            self.write_blob(
                Command::WriteMappingStart,
                Command::WriteMappingPack,
                profile,
                &m.bytes,
                None,
            )?;
        }
        if let Some(ref mb) = encoded_macros {
            self.write_blob(
                Command::WriteMacrosStart,
                Command::WriteMacrosPack,
                profile,
                mb,
                None,
            )?;
        }
        if let Some(l) = lighting {
            self.write_blob(
                Command::WriteLightingStart,
                Command::WriteLightingPack,
                profile,
                &l.bytes,
                None,
            )?;
        }
        self.save(tag)?;
        thread::sleep(Duration::from_millis(200));
        if encoded_macros.is_some() {
            let _ = self.send(
                Command::ActivateProfile,
                &[profile as u8],
                Duration::from_millis(600),
                2,
            );
            thread::sleep(Duration::from_millis(150));
        }

        let after = self.read_snapshot(profile)?;
        if let Some(ref m) = mapping_to_write {
            if after.mapping.bytes != m.bytes {
                return Err(VaderError::VerificationFailed(format!(
                    "profile {} mapping ({})",
                    profile + 1,
                    diff_summary(&m.bytes, &after.mapping.bytes)
                )));
            }
        }
        if let Some(l) = lighting {
            if after.lighting.bytes.len() < l.bytes.len()
                || after.lighting.bytes[..l.bytes.len()] != l.bytes[..]
            {
                return Err(VaderError::VerificationFailed(format!(
                    "profile {} lighting ({})",
                    profile + 1,
                    diff_summary(&l.bytes, &after.lighting.bytes)
                )));
            }
        }
        if let Some(ref mb) = encoded_macros {
            if after.macro_bytes != *mb {
                return Err(VaderError::VerificationFailed(format!(
                    "profile {} macros ({})",
                    profile + 1,
                    diff_summary(mb, &after.macro_bytes)
                )));
            }
        }
        Ok(after)
    }

    /// Copies a profile into its Nintendo Switch bank using the vendor's irregular `0xAB` frame.
    pub fn save_to_switch_mode(&self, profile: usize, face_buttons: SwitchFaceButtons) -> Result<()> {
        Self::check_profile(profile)?;
        let current = self.read_profile(profile)?;
        let normalized = current.normalized_for_switch(face_buttons);
        if normalized != current {
            self.write_blob(
                Command::WriteMappingStart,
                Command::WriteMappingPack,
                profile,
                &normalized.bytes,
                None,
            )?;
        }
        let tag = Self::fresh_tag(current.data_version());
        let le = tag.to_le_bytes();
        // Exact vendor frame: length says 4 and checksum skips the destination slot at byte 6.
        let mut frame = [0u8; FRAME_SIZE];
        frame[0] = MAGIC[0];
        frame[1] = MAGIC[1];
        frame[2] = Command::SaveSwitchConfig.as_u8();
        frame[3] = 0x04;
        frame[4] = le[0];
        frame[5] = le[1];
        frame[6] = (4 + profile) as u8;
        frame[7] = checksum(&frame[2..6]);
        let _ = self.send_frame(
            &frame,
            Command::SaveSwitchConfig.as_u8(),
            Duration::from_secs(10),
            2,
        )?;
        if normalized != current {
            self.write_blob(
                Command::WriteMappingStart,
                Command::WriteMappingPack,
                profile,
                &current.bytes,
                None,
            )?;
        }
        Ok(())
    }

    pub fn reset_to_factory(&self, profile: usize) -> Result<ProfileSnapshot> {
        if self.dialect == ProtocolDialect::Gpa6 {
            let doc = XmulDocument::default_v10();
            let lght = LghtV2Config::default();
            return self.commit_gpa6(profile, Some(&doc), Some(&lght));
        }
        let m = FactoryData::mapping(profile);
        let l = FactoryData::lighting();
        let mb = FactoryData::macro_bytes();
        self.commit(
            profile,
            Some(m),
            Some(&l),
            None,
            Some(&mb),
            Some(ProfileVersions::UNWRITTEN),
        )
    }

    pub fn backup(&mut self) -> Result<DeviceBackup> {
        let info = match self.info.clone() {
            Some(i) => i,
            None => self.read_info()?,
        };
        let snapshots = self.read_all_snapshots()?;
        let uid = self.read_uid().ok();
        Ok(DeviceBackup::from_snapshots(&info, uid, &snapshots))
    }

    pub fn restore(&self, backup: &DeviceBackup, only: Option<&BTreeSet<usize>>) -> Result<()> {
        let before = self.profile_versions()?.active;
        for p in &backup.profiles {
            if let Some(set) = only {
                if !set.contains(&p.index) {
                    continue;
                }
            }
            if self.dialect == ProtocolDialect::Gpa6 {
                let xmul = p.xmul_document()?;
                let lght = p.lght_v2_config()?;
                if xmul.is_some() || lght.is_some() {
                    self.commit_gpa6(p.index, xmul.as_ref(), lght.as_ref())?;
                }
                continue;
            }
            let Some(mapping) = p.mapping_profile()? else {
                continue;
            };
            let tag = mapping.data_version();
            let lighting = p.lighting_config()?;
            let macros = p.macro_bytes()?;
            self.commit(
                p.index,
                Some(mapping),
                lighting.as_ref(),
                None,
                macros.as_deref(),
                Some(tag),
            )?;
        }
        let _ = self.activate(before);
        Ok(())
    }

    fn check_profile(profile: usize) -> Result<()> {
        if profile >= ProfileVersions::COUNT {
            return Err(VaderError::InvalidArgument(
                "Profile must be 1..=4.".to_string(),
            ));
        }
        Ok(())
    }

    fn fresh_tag(excluding: u16) -> u16 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let extra = Instant::now().elapsed().subsec_nanos();
        let mut tag = ((nanos ^ extra) & 0xFFFF) as u16;
        if tag == 0xFFFF {
            tag = 0x1234;
        }
        if tag == excluding {
            tag = tag.wrapping_add(1);
            if tag == 0xFFFF {
                tag = 1;
            }
        }
        tag
    }
}

fn diff_summary(a: &[u8], b: &[u8]) -> String {
    let n = a.len().min(b.len());
    let diffs: Vec<String> = (0..n)
        .filter(|&i| a[i] != b[i])
        .take(8)
        .map(|i| i.to_string())
        .collect();
    let total = (0..n).filter(|&i| a[i] != b[i]).count();
    let size_note = if a.len() == b.len() {
        String::new()
    } else {
        format!(", size {} vs {}", a.len(), b.len())
    };
    format!("{total} bytes differ at {}{size_note}", diffs.join(","))
}
