use crate::error::{Result, VaderError};
use crate::lght_v2::LghtV2Config;
use crate::lighting::LightingConfig;
use crate::macros::MacroStore;
use crate::profile::MappingProfile;
use crate::status::DeviceInfo;
use crate::xmul::XmulDocument;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>> {
    let mut val = [0xFFu8; 256];
    for (i, &c) in B64_TABLE.iter().enumerate() {
        val[c as usize] = i as u8;
    }
    let filtered: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if filtered.is_empty() {
        return Ok(Vec::new());
    }
    if filtered.len() % 4 != 0 {
        return Err(VaderError::InvalidArgument("Invalid base64 length.".to_string()));
    }
    let mut out = Vec::with_capacity(filtered.len() / 4 * 3);
    for chunk in filtered.chunks(4) {
        let a = val[chunk[0] as usize];
        let b = val[chunk[1] as usize];
        if a == 0xFF || b == 0xFF {
            return Err(VaderError::InvalidArgument("Invalid base64 character.".to_string()));
        }
        let c = if chunk[2] == b'=' { 0 } else { val[chunk[2] as usize] };
        let d = if chunk[3] == b'=' { 0 } else { val[chunk[3] as usize] };
        if (chunk[2] != b'=' && c == 0xFF) || (chunk[3] != b'=' && d == 0xFF) {
            return Err(VaderError::InvalidArgument("Invalid base64 character.".to_string()));
        }
        let n = ((a as u32) << 18) | ((b as u32) << 12) | ((c as u32) << 6) | (d as u32);
        out.push(((n >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSnapshot {
    pub index: usize,
    pub mapping: MappingProfile,
    pub lighting: LightingConfig,
    pub macro_bytes: Vec<u8>,
    pub xmul: Option<XmulDocument>,
    pub lght_v2: Option<LghtV2Config>,
}

impl ProfileSnapshot {
    pub fn is_gpa6(&self) -> bool {
        self.xmul.is_some()
    }

    pub fn macros(&self) -> MacroStore {
        if let Some(ref doc) = self.xmul {
            let mut store = MacroStore::from_bytes(Vec::new());
            store.macros = doc.macros();
            store
        } else {
            MacroStore::from_bytes(self.macro_bytes.clone())
        }
    }
}

/// Complete backup of all four on-board profiles, JSON-compatible with OpenVader.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceBackup {
    pub format: u32,
    pub created: String,
    pub app: String,
    pub model: String,
    #[serde(rename = "deviceType")]
    pub device_type: u8,
    pub firmware: Option<String>,
    pub uid: Option<String>,
    pub profiles: Vec<BackupProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupProfile {
    pub index: usize,
    pub name: String,
    /// Base64-encoded 840-byte mapping blob (matches Swift JSONEncoder default).
    pub mapping: String,
    pub lighting: Option<String>,
    pub macros: Option<String>,
}

impl BackupProfile {
    pub fn is_xmul(&self) -> bool {
        base64_decode(&self.mapping)
            .map(|raw| raw.len() >= 8 && &raw[4..8] == b"XMUL")
            .unwrap_or(false)
    }

    pub fn xmul_document(&self) -> Result<Option<XmulDocument>> {
        let raw = base64_decode(&self.mapping)?;
        if raw.len() >= 8 && &raw[4..8] == b"XMUL" {
            Ok(Some(XmulDocument::parse_enveloped(&raw)?))
        } else {
            Ok(None)
        }
    }

    pub fn lght_v2_config(&self) -> Result<Option<LghtV2Config>> {
        let Some(ref s) = self.lighting else {
            return Ok(None);
        };
        let raw = base64_decode(s)?;
        let is_lght = (raw.len() >= 4 && &raw[0..4] == b"LGHT")
            || (raw.len() >= 8 && &raw[4..8] == b"LGHT");
        if is_lght {
            Ok(Some(LghtV2Config::parse_enveloped(&raw)?))
        } else {
            Ok(None)
        }
    }

    pub fn mapping_profile(&self) -> Result<Option<MappingProfile>> {
        let raw = base64_decode(&self.mapping)?;
        if raw.len() >= 8 && &raw[4..8] == b"XMUL" {
            return Ok(None);
        }
        if raw.len() >= MappingProfile::SIZE {
            Ok(Some(MappingProfile::new(raw)))
        } else {
            Ok(None)
        }
    }

    pub fn lighting_config(&self) -> Result<Option<LightingConfig>> {
        let Some(ref s) = self.lighting else {
            return Ok(None);
        };
        let raw = base64_decode(s)?;
        if (raw.len() >= 4 && &raw[0..4] == b"LGHT")
            || (raw.len() >= 8 && &raw[4..8] == b"LGHT")
        {
            return Ok(None);
        }
        let cfg = LightingConfig::new(raw);
        Ok(if cfg.is_valid() { Some(cfg) } else { None })
    }

    pub fn macro_bytes(&self) -> Result<Option<Vec<u8>>> {
        match &self.macros {
            Some(s) => Ok(Some(base64_decode(s)?)),
            None => Ok(None),
        }
    }
}

fn unix_timestamp_string() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

impl DeviceBackup {
    pub fn from_snapshots(info: &DeviceInfo, uid: Option<String>, snapshots: &[ProfileSnapshot]) -> Self {
        Self {
            format: 1,
            created: unix_timestamp_string(),
            app: "OpenStation 0.1.5".to_string(),
            model: info.model_name(),
            device_type: info.device_type,
            firmware: info.firmware.clone(),
            uid,
            profiles: snapshots
                .iter()
                .map(|s| {
                    if let Some(ref doc) = s.xmul {
                        let mapping = doc
                            .encode_enveloped()
                            .map(|b| base64_encode(&b))
                            .unwrap_or_default();
                        let lighting = s
                            .lght_v2
                            .as_ref()
                            .and_then(|l| l.encode_enveloped().ok())
                            .map(|b| base64_encode(&b));
                        BackupProfile {
                            index: s.index,
                            name: doc
                                .profile_name()
                                .filter(|n| !n.trim().is_empty())
                                .unwrap_or_else(|| format!("Profile {}", s.index + 1)),
                            mapping,
                            lighting,
                            macros: None,
                        }
                    } else {
                        BackupProfile {
                            index: s.index,
                            name: s.mapping.name(),
                            mapping: base64_encode(&s.mapping.bytes),
                            lighting: Some(base64_encode(&s.lighting.bytes)),
                            macros: Some(base64_encode(&s.macro_bytes)),
                        }
                    }
                })
                .collect(),
        }
    }

    pub fn default_directory() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("OpenStation")
            .join("Backups")
    }

    pub fn encode_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| VaderError::Io(e.to_string()))
    }

    pub fn decode_json(s: &str) -> Result<Self> {
        serde_json::from_str(s).map_err(|e| VaderError::InvalidArgument(format!("Invalid backup JSON: {e}")))
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.encode_json()?)?;
        Ok(())
    }

    pub fn save_default(&self, label: &str) -> Result<PathBuf> {
        let dir = Self::default_directory();
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{label}-{}.json", self.created));
        self.save_to(&path)?;
        Ok(path)
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)?;
        Self::decode_json(&text)
    }

    pub fn profiles_equal(&self, other: &DeviceBackup) -> bool {
        if self.profiles.len() != other.profiles.len() {
            return false;
        }
        self.profiles.iter().zip(other.profiles.iter()).all(|(a, b)| {
            a.index == b.index
                && a.mapping == b.mapping
                && a.lighting == b.lighting
                && a.macros == b.macros
        })
    }

    pub fn is_auto_filename(name: &str) -> bool {
        name.starts_with("auto-") && name.ends_with(".json")
    }

    pub fn list_auto_backups_in(dir: &Path) -> Vec<(PathBuf, DeviceBackup)> {
        if !dir.exists() {
            return Vec::new();
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !Self::is_auto_filename(name) {
                continue;
            }
            if let Ok(b) = Self::load_from(&path) {
                out.push((path, b));
            }
        }
        out.sort_by(|(pa, ba), (pb, bb)| {
            let ca = ba.created.parse::<u64>().unwrap_or(0);
            let cb = bb.created.parse::<u64>().unwrap_or(0);
            cb.cmp(&ca).then_with(|| pb.cmp(pa))
        });
        out
    }

    pub fn latest_auto_backup() -> Option<(PathBuf, DeviceBackup)> {
        Self::list_auto_backups_in(&Self::default_directory())
            .into_iter()
            .next()
    }

    pub fn prune_auto_backups_in(dir: &Path, max_keep: usize) -> usize {
        let items = Self::list_auto_backups_in(dir);
        let mut removed = 0usize;
        for (path, _) in items.into_iter().skip(max_keep) {
            if fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
        removed
    }

    pub fn prune_auto_backups(max_keep: usize) -> usize {
        Self::prune_auto_backups_in(&Self::default_directory(), max_keep)
    }

    pub fn cleanup_duplicate_auto_backups_in(dir: &Path, max_keep: usize) -> usize {
        let items = Self::list_auto_backups_in(dir);
        let mut kept: Vec<DeviceBackup> = Vec::new();
        let mut removed = 0usize;
        for (path, backup) in items {
            let is_dup = kept.iter().any(|k| k.profiles_equal(&backup));
            if is_dup || kept.len() >= max_keep {
                if fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            } else {
                kept.push(backup);
            }
        }
        removed
    }

    pub fn cleanup_duplicate_auto_backups(max_keep: usize) -> usize {
        Self::cleanup_duplicate_auto_backups_in(&Self::default_directory(), max_keep)
    }
}

/// One profile saved to the library (`.ovprofile` JSON format compatible with OpenVader).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileFile {
    pub format: u32,
    pub kind: String,
    pub id: String,
    pub name: String,
    pub saved: String,
    #[serde(rename = "deviceType")]
    pub device_type: u8,
    pub mapping: String,
    pub lighting: Option<String>,
    pub macros: Option<String>,
}

impl ProfileFile {
    pub fn from_snapshot(id: String, device_type: u8, snap: &ProfileSnapshot) -> Self {
        if let Some(ref doc) = snap.xmul {
            Self {
                format: 2,
                kind: "openvader-profile".to_string(),
                id,
                name: doc
                    .profile_name()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| format!("Profile {}", snap.index + 1)),
                saved: unix_timestamp_string(),
                device_type,
                mapping: doc
                    .encode_enveloped()
                    .map(|b| base64_encode(&b))
                    .unwrap_or_default(),
                lighting: snap
                    .lght_v2
                    .as_ref()
                    .and_then(|l| l.encode_enveloped().ok())
                    .map(|b| base64_encode(&b)),
                macros: None,
            }
        } else {
            Self {
                format: 1,
                kind: "openvader-profile".to_string(),
                id,
                name: snap.mapping.name(),
                saved: unix_timestamp_string(),
                device_type,
                mapping: base64_encode(&snap.mapping.bytes),
                lighting: Some(base64_encode(&snap.lighting.bytes)),
                macros: Some(base64_encode(&snap.macro_bytes)),
            }
        }
    }

    pub fn library_directory() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("OpenStation")
            .join("Profiles")
    }

    pub fn decode_json(s: &str) -> Result<Self> {
        let file: Self = serde_json::from_str(s)
            .map_err(|e| VaderError::InvalidArgument(format!("Invalid profile JSON: {e}")))?;
        if file.kind != "openvader-profile" {
            return Err(VaderError::InvalidArgument(
                "This is not an OpenVader / OpenStation profile.".to_string(),
            ));
        }
        Ok(file)
    }

    pub fn is_xmul(&self) -> bool {
        base64_decode(&self.mapping)
            .map(|raw| raw.len() >= 8 && &raw[4..8] == b"XMUL")
            .unwrap_or(false)
    }

    pub fn payload_equal(&self, other: &ProfileFile) -> bool {
        self.mapping == other.mapping
            && self.lighting == other.lighting
            && self.macros == other.macros
    }
}

/// Self-contained bundle of all local library profiles for PC-to-PC migration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileLibraryBundle {
    pub format: u32,
    pub kind: String,
    pub exported: String,
    pub app: String,
    pub profiles: Vec<ProfileFile>,
}

impl ProfileLibraryBundle {
    pub fn new(profiles: Vec<ProfileFile>) -> Self {
        Self {
            format: 1,
            kind: "openstation-profile-library".to_string(),
            exported: unix_timestamp_string(),
            app: "OpenStation 0.1.5".to_string(),
            profiles,
        }
    }

    pub fn encode_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| VaderError::Io(e.to_string()))
    }

    pub fn decode_json(s: &str) -> Result<Self> {
        let b: Self = serde_json::from_str(s).map_err(|e| {
            VaderError::InvalidArgument(format!("Invalid library bundle JSON: {e}"))
        })?;
        if b.kind != "openstation-profile-library" {
            return Err(VaderError::InvalidArgument(
                "Not an OpenStation profile library bundle.".to_string(),
            ));
        }
        Ok(b)
    }
}
