use crate::error::{Result, VaderError};
use crate::factory::FactoryData;
use crate::keys::ControllerKey;
use serde::{Deserialize, Serialize};

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MacroPlayback {
    Once = 1,
    WhileHeld = 2,
    Toggle = 3,
}

impl MacroPlayback {
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            2 => Self::WhileHeld,
            3 => Self::Toggle,
            _ => Self::Once,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MacroEvent {
    Release = 0,
    Press = 1,
}

impl MacroEvent {
    pub fn from_raw(raw: u8) -> Self {
        if raw == 1 {
            Self::Press
        } else {
            Self::Release
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroStep {
    pub key: ControllerKey,
    pub event: MacroEvent,
    /// Milliseconds before the next step.
    pub delay: u16,
}

impl MacroStep {
    pub fn new(key: ControllerKey, event: MacroEvent, delay: u16) -> Self {
        Self { key, event, delay }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub trigger: ControllerKey,
    pub playback: MacroPlayback,
    pub repeat_interval: u16,
    pub name: String,
    pub steps: Vec<MacroStep>,
}

impl Macro {
    pub fn duration_ms(&self) -> u32 {
        self.steps.iter().map(|s| s.delay as u32).sum()
    }

    pub fn tap(keys: &[ControllerKey], hold: u16, gap: u16) -> Vec<MacroStep> {
        let mut out = Vec::with_capacity(keys.len() * 2);
        for &k in keys {
            out.push(MacroStep::new(k, MacroEvent::Press, hold));
            out.push(MacroStep::new(k, MacroEvent::Release, gap));
        }
        out
    }
}

/// On-board macro store (`0xAC` / `0xAD` / `0xAE`, 1660 bytes).
#[derive(Debug, Clone)]
pub struct MacroStore {
    pub macros: Vec<Macro>,
    pub size: usize,
    pub version: u16,
    base: Vec<u8>,
}

impl PartialEq for MacroStore {
    fn eq(&self, other: &Self) -> bool {
        self.macros == other.macros && self.size == other.size && self.version == other.version
    }
}

impl Eq for MacroStore {}

impl MacroStore {
    pub const MAX_MACROS: usize = 10;
    pub const MAX_STEPS: usize = 256;
    pub const DEFAULT_SIZE: usize = 1660;
    const DATA_START: usize = 24;
    const RECORD_HEADER: usize = 32;
    const NAME_OFFSET: usize = 12;
    const NAME_LENGTH: usize = 20;

    pub fn empty() -> Self {
        let base = FactoryData::macro_bytes();
        Self {
            macros: Vec::new(),
            size: base.len(),
            version: 0x0100,
            base,
        }
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        let size = bytes.len();
        let mut version = if bytes.len() >= 2 {
            u16::from_le_bytes([bytes[0], bytes[1]])
        } else {
            0x0100
        };
        if version == 0xFFFF {
            version = 0x0100;
        }
        let macros = Self::parse(&bytes);
        Self {
            macros,
            size,
            version,
            base: bytes,
        }
    }

    pub fn macro_for(&self, key: ControllerKey) -> Option<&Macro> {
        self.macros.iter().find(|m| m.trigger == key)
    }

    fn parse(blob: &[u8]) -> Vec<Macro> {
        if blob.len() < Self::DATA_START {
            return Vec::new();
        }
        let u16_at = |o: usize| u16::from_le_bytes([blob[o], blob[o + 1]]) as usize;
        let count = u16_at(2);
        if count == 0 || count == 0xFFFF {
            return Vec::new();
        }
        let mut out = Vec::new();
        for i in 0..count.min(Self::MAX_MACROS) {
            let offset = u16_at(4 + 2 * i);
            if offset == 0xFFFF {
                continue;
            }
            let base = Self::DATA_START + offset * 4;
            if base + Self::RECORD_HEADER > blob.len() {
                continue;
            }
            let Some(key) = ControllerKey::from_raw(blob[base]) else {
                continue;
            };
            let mut steps = u16_at(base + 1);
            if steps == 0 || steps == 0xFFFF {
                continue;
            }
            steps = steps.min((blob.len() - base - Self::RECORD_HEADER) / 4);
            let playback = MacroPlayback::from_raw(blob[base + 3]);
            let interval = u16_at(base + 4);
            let name_slice = &blob[base + Self::NAME_OFFSET..base + Self::NAME_OFFSET + Self::NAME_LENGTH];
            let name_end = name_slice
                .iter()
                .position(|&b| b == 0 || b == 0xFF)
                .unwrap_or(name_slice.len());
            let name = String::from_utf8_lossy(&name_slice[..name_end]).into_owned();

            let mut parsed: Vec<MacroStep> = Vec::new();
            let mut previous: u32 = 0;
            for k in 0..steps {
                let s = base + Self::RECORD_HEADER + k * 4;
                if blob[s + 2] == 0xFF {
                    break;
                }
                let cumulative = u16_at(s) as u32;
                if let Some(prev_step) = parsed.last_mut() {
                    prev_step.delay = cumulative.saturating_sub(previous).min(u16::MAX as u32) as u16;
                }
                previous = cumulative;
                parsed.push(MacroStep::new(
                    ControllerKey::from_raw(blob[s + 2]).unwrap_or(ControllerKey::A),
                    MacroEvent::from_raw(blob[s + 3]),
                    0,
                ));
            }
            if !parsed.is_empty() {
                out.push(Macro {
                    trigger: key,
                    playback,
                    repeat_interval: if interval == 0xFFFF { 0 } else { interval as u16 },
                    name,
                    steps: parsed,
                });
            }
        }
        out
    }

    pub fn encoded(&self) -> Result<Vec<u8>> {
        if self.macros.len() > Self::MAX_MACROS {
            return Err(VaderError::InvalidArgument(format!(
                "A profile holds at most {} macros.",
                Self::MAX_MACROS
            )));
        }
        let mut blob = if self.base.len() == self.size {
            self.base.clone()
        } else {
            vec![0xFFu8; self.size]
        };
        let tail = self.size.saturating_sub(4).max(Self::DATA_START);
        for b in &mut blob[Self::DATA_START..tail] {
            *b = 0xFF;
        }
        let put16 = |buf: &mut [u8], o: usize, v: u16| {
            let le = v.to_le_bytes();
            buf[o] = le[0];
            buf[o + 1] = le[1];
        };
        put16(&mut blob, 0, self.version);
        put16(&mut blob, 2, self.macros.len() as u16);
        for i in 0..Self::MAX_MACROS {
            put16(&mut blob, 4 + 2 * i, 0);
        }
        let mut running = 0usize;
        for (i, m) in self.macros.iter().enumerate() {
            if m.steps.len() > Self::MAX_STEPS {
                return Err(VaderError::InvalidArgument(format!(
                    "A macro holds at most {} steps.",
                    Self::MAX_STEPS
                )));
            }
            put16(&mut blob, 4 + 2 * i, running as u16);
            let base = Self::DATA_START + running * 4;
            if base + Self::RECORD_HEADER + m.steps.len() * 4 > tail {
                return Err(VaderError::InvalidArgument(
                    "These macros do not fit in the controller's macro memory.".to_string(),
                ));
            }
            blob[base] = m.trigger.as_u8();
            put16(&mut blob, base + 1, m.steps.len() as u16);
            blob[base + 3] = m.playback as u8;
            put16(&mut blob, base + 4, m.repeat_interval.min(0xFFFE));
            let mut name = [0u8; Self::NAME_LENGTH];
            let nb = m.name.as_bytes();
            let copy_len = nb.len().min(Self::NAME_LENGTH);
            name[..copy_len].copy_from_slice(&nb[..copy_len]);
            blob[base + Self::NAME_OFFSET..base + Self::NAME_OFFSET + Self::NAME_LENGTH]
                .copy_from_slice(&name);
            let mut cumulative: u32 = 0;
            for (k, step) in m.steps.iter().enumerate() {
                let s = base + Self::RECORD_HEADER + k * 4;
                put16(&mut blob, s, cumulative.min(0xFFFF) as u16);
                blob[s + 2] = step.key.as_u8();
                blob[s + 3] = step.event as u8;
                cumulative = cumulative.saturating_add(step.delay as u32);
            }
            running += m.steps.len() + Self::RECORD_HEADER / 4;
        }
        Ok(blob)
    }
}
