//! `LGHT v2` lighting codec for official Vader 5 Pro `7.2.x.x` (`GPA6`, RAM ID 4).
//!
//! Ported from `AltMugen/Vader5-Control/gui/lighting.py` (`_decode_lght` / `_encode_lght`).

use crate::error::{Result, VaderError};
use crate::lighting::{LedColor, LightingEffect};
use crate::protocol::crc16_ccitt;

pub const LGHT_MAGIC: &[u8; 4] = b"LGHT";
pub const LGHT_MODE_OFF: u8 = 0;
pub const LGHT_MODE_SOLID: u8 = 1;
pub const LGHT_MODE_BREATHING: u8 = 2;
pub const LGHT_MODE_GRADIENT: u8 = 3;
pub const LGHT_MODE_FLOW: u8 = 4;
pub const LGHT_MODE_DEFAULT: u8 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LghtV2Config {
    pub mode: u8,
    pub brightness: u8,
    pub speed: u8,
    pub colors: Vec<LedColor>,
    pub vibration: bool,
}

impl Default for LghtV2Config {
    fn default() -> Self {
        Self {
            mode: LGHT_MODE_FLOW,
            brightness: 60,
            speed: 50,
            colors: vec![LedColor::new(0x1E, 0x90, 0xFF)],
            vibration: false,
        }
    }
}

fn sum16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |acc, &b| acc.wrapping_add(b as u16))
}

impl LghtV2Config {
    /// Decodes an `LGHT v2` block with or without its 4-byte `[len_le16, crc16_le16]` envelope.
    pub fn parse_enveloped(raw: &[u8]) -> Result<Self> {
        let body = if raw.len() >= 4 && &raw[0..4] == LGHT_MAGIC {
            raw
        } else {
            if raw.len() < 8 || &raw[4..8] != LGHT_MAGIC {
                return Err(VaderError::InvalidArgument("Missing LGHT v2 magic".into()));
            }
            let len = u16::from_le_bytes([raw[0], raw[1]]) as usize;
            let crc = u16::from_le_bytes([raw[2], raw[3]]);
            if len != raw.len() {
                return Err(VaderError::InvalidArgument(format!(
                    "LGHT v2 length mismatch: header={len}, actual={}",
                    raw.len()
                )));
            }
            if crc16_ccitt(&raw[4..]) != crc {
                return Err(VaderError::InvalidArgument("LGHT v2 outer CRC16 mismatch".into()));
            }
            &raw[4..]
        };

        if body.len() < 14 {
            return Err(VaderError::InvalidArgument("LGHT v2 body too short".into()));
        }
        let version = u16::from_le_bytes([body[4], body[5]]);
        let payload_len = u32::from_le_bytes([body[6], body[7], body[8], body[9]]) as usize;
        let header_sum = u16::from_le_bytes([body[10], body[11]]);
        if version != 2 {
            return Err(VaderError::InvalidArgument(format!(
                "Unsupported LGHT version {version}"
            )));
        }
        if header_sum != sum16(&body[0..10]) || body.len() != payload_len + 14 {
            return Err(VaderError::InvalidArgument("LGHT v2 header checksum/length invalid".into()));
        }
        let payload = &body[12..body.len() - 2];
        let payload_sum = u16::from_le_bytes([body[body.len() - 2], body[body.len() - 1]]);
        if payload_sum != sum16(payload) {
            return Err(VaderError::InvalidArgument("LGHT v2 payload checksum mismatch".into()));
        }
        if payload.is_empty() {
            return Err(VaderError::InvalidArgument("LGHT v2 empty payload".into()));
        }

        let mode = payload[0];
        let mut brightness = 50u8;
        let mut speed = 50u8;
        let mut colors = Vec::new();
        let end = match mode {
            LGHT_MODE_OFF => 1,
            LGHT_MODE_SOLID if payload.len() >= 5 => {
                colors.push(LedColor::new(payload[1], payload[2], payload[3]));
                brightness = payload[4];
                5
            }
            LGHT_MODE_BREATHING | LGHT_MODE_GRADIENT if payload.len() >= 4 => {
                let count = payload[3] as usize;
                let e = 4 + 3 * count;
                if !(1..=8).contains(&count) || payload.len() < e {
                    return Err(VaderError::InvalidArgument("LGHT v2 invalid color count".into()));
                }
                brightness = payload[1];
                speed = payload[2];
                for i in 0..count {
                    colors.push(LedColor::new(
                        payload[4 + 3 * i],
                        payload[5 + 3 * i],
                        payload[6 + 3 * i],
                    ));
                }
                e
            }
            LGHT_MODE_FLOW | LGHT_MODE_DEFAULT if payload.len() >= 3 => {
                brightness = payload[1];
                speed = payload[2];
                3
            }
            _ => {
                return Err(VaderError::InvalidArgument(format!(
                    "LGHT v2 invalid mode/length: mode={mode}, len={}",
                    payload.len()
                )));
            }
        };

        if brightness > 100 || speed > 100 {
            return Err(VaderError::InvalidArgument("LGHT v2 brightness/speed > 100".into()));
        }

        let vibration = if payload.len() == end + 1 {
            if payload[end] > 1 {
                return Err(VaderError::InvalidArgument("LGHT v2 invalid vibration flag".into()));
            }
            payload[end] != 0
        } else if payload.len() == end {
            false
        } else {
            return Err(VaderError::InvalidArgument("LGHT v2 trailing bytes".into()));
        };

        Ok(Self {
            mode,
            brightness,
            speed,
            colors,
            vibration,
        })
    }

    /// Encodes this config into a 4-byte enveloped `LGHT v2` block.
    pub fn encode_enveloped(&self) -> Result<Vec<u8>> {
        if self.mode > LGHT_MODE_DEFAULT {
            return Err(VaderError::InvalidArgument(format!(
                "Invalid LGHT v2 mode {}",
                self.mode
            )));
        }
        let brightness = self.brightness.min(100);
        let speed = self.speed.min(100);
        let mut payload = vec![self.mode];
        match self.mode {
            LGHT_MODE_OFF => {}
            LGHT_MODE_SOLID => {
                let c = self
                    .colors
                    .first()
                    .copied()
                    .unwrap_or_else(|| LedColor::new(0x1E, 0x90, 0xFF));
                payload.extend_from_slice(&[c.red, c.green, c.blue, brightness]);
            }
            LGHT_MODE_BREATHING | LGHT_MODE_GRADIENT => {
                let mut cols = self.colors.clone();
                if cols.is_empty() {
                    cols.push(LedColor::new(0x1E, 0x90, 0xFF));
                }
                if self.mode == LGHT_MODE_GRADIENT && cols.len() < 2 {
                    cols.push(LedColor::new(0xFF, 0x5A, 0x00));
                }
                cols.truncate(8);
                payload.push(brightness);
                payload.push(speed);
                payload.push(cols.len() as u8);
                for c in cols {
                    payload.extend_from_slice(&[c.red, c.green, c.blue]);
                }
            }
            LGHT_MODE_FLOW | LGHT_MODE_DEFAULT => {
                payload.push(brightness);
                payload.push(speed);
            }
            _ => unreachable!(),
        }
        payload.push(u8::from(self.vibration));

        let mut body = Vec::with_capacity(14 + payload.len());
        body.extend_from_slice(LGHT_MAGIC);
        body.extend_from_slice(&2u16.to_le_bytes());
        body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        let hsum = sum16(&body[0..10]);
        body.extend_from_slice(&hsum.to_le_bytes());
        let psum = sum16(&payload);
        body.extend_from_slice(&payload);
        body.extend_from_slice(&psum.to_le_bytes());

        let total = 4 + body.len();
        let crc = crc16_ccitt(&body);
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&(total as u16).to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&body);
        Ok(out)
    }

    pub fn to_effect(&self) -> LightingEffect {
        match self.mode {
            LGHT_MODE_OFF => LightingEffect::Off,
            LGHT_MODE_SOLID => LightingEffect::Steady,
            LGHT_MODE_BREATHING => LightingEffect::Breathing,
            LGHT_MODE_GRADIENT => LightingEffect::Gradient,
            LGHT_MODE_FLOW => LightingEffect::Flow,
            LGHT_MODE_DEFAULT => LightingEffect::Factory,
            _ => LightingEffect::Steady,
        }
    }

    pub fn from_effect(
        effect: LightingEffect,
        brightness: u8,
        speed_level: usize,
        colors: &[LedColor],
        grip_sync: bool,
    ) -> Self {
        let mode = match effect {
            LightingEffect::Off => LGHT_MODE_OFF,
            LightingEffect::Steady => LGHT_MODE_SOLID,
            LightingEffect::Breathing => LGHT_MODE_BREATHING,
            LightingEffect::Gradient | LightingEffect::Strobe | LightingEffect::Fire => {
                LGHT_MODE_GRADIENT
            }
            LightingEffect::Flow
            | LightingEffect::RainbowFade
            | LightingEffect::Comet
            | LightingEffect::Scanner => LGHT_MODE_FLOW,
            LightingEffect::Factory => LGHT_MODE_DEFAULT,
        };
        let speed = (((speed_level.clamp(1, 12) - 1) * 100) / 11) as u8;
        let mut cols = colors.to_vec();
        if cols.is_empty() {
            cols.push(LedColor::new(0x1E, 0x90, 0xFF));
        }
        if mode == LGHT_MODE_GRADIENT && cols.len() < 2 {
            cols.push(LedColor::new(0xFF, 0x5A, 0x00));
        }
        if mode == LGHT_MODE_SOLID {
            cols.truncate(1);
        } else {
            cols.truncate(8);
        }
        Self {
            mode,
            brightness: brightness.min(100),
            speed,
            colors: cols,
            vibration: grip_sync,
        }
    }

    pub fn speed_level(&self) -> usize {
        (((self.speed as usize) * 11) / 100 + 1).clamp(1, 12)
    }

    pub fn preview_frames(&self) -> Vec<Vec<String>> {
        let fallback = LedColor::new(0x1E, 0x90, 0xFF);
        match self.mode {
            LGHT_MODE_OFF => vec![vec!["#000000".to_string(); 10]],
            LGHT_MODE_SOLID => {
                let c = self.colors.first().copied().unwrap_or(fallback).hex();
                vec![vec![c; 10]]
            }
            LGHT_MODE_BREATHING => {
                let palette: Vec<String> = if self.colors.is_empty() {
                    vec![fallback.hex()]
                } else {
                    self.colors.iter().take(4).map(|c| c.hex()).collect()
                };
                let mut out = Vec::with_capacity(palette.len() * 2);
                for c in palette {
                    out.push(vec![c; 10]);
                    out.push(vec!["#000000".to_string(); 10]);
                }
                out
            }
            LGHT_MODE_GRADIENT => {
                if self.colors.is_empty() {
                    vec![vec![fallback.hex(); 10]]
                } else {
                    self.colors.iter().map(|c| vec![c.hex(); 10]).collect()
                }
            }
            _ => {
                let frames = 10usize;
                let leds = 10usize;
                let mut out = Vec::with_capacity(frames);
                for f in 0..frames {
                    let mut row = Vec::with_capacity(leds);
                    for led in 0..leds {
                        let hue = led as f64 / leds as f64 + f as f64 / frames as f64;
                        row.push(LedColor::hsv(hue, 1.0, 1.0).hex());
                    }
                    out.push(row);
                }
                out
            }
        }
    }
}
