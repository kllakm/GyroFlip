use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LedColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl LedColor {
    pub const BLACK: Self = Self::new(0, 0, 0);

    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let val = u32::from_str_radix(s, 16).ok()?;
        Some(Self::new(
            ((val >> 16) & 0xFF) as u8,
            ((val >> 8) & 0xFF) as u8,
            (val & 0xFF) as u8,
        ))
    }

    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn scaled(self, k: f64) -> Self {
        Self::new(
            (self.red as f64 * k) as u8,
            (self.green as f64 * k) as u8,
            (self.blue as f64 * k) as u8,
        )
    }

    pub fn is_black(self) -> bool {
        self.red == 0 && self.green == 0 && self.blue == 0
    }

    pub fn hue(self) -> Option<f64> {
        let r = self.red as f64;
        let g = self.green as f64;
        let b = self.blue as f64;
        let hi = r.max(g).max(b);
        let lo = r.min(g).min(b);
        if hi <= lo {
            return None;
        }
        let d = hi - lo;
        let h = if (hi - r).abs() < f64::EPSILON {
            (g - b) / d
        } else if (hi - g).abs() < f64::EPSILON {
            2.0 + (b - r) / d
        } else {
            4.0 + (r - g) / d
        };
        Some((h / 6.0 + 1.0).rem_euclid(1.0))
    }

    pub fn hsv(h: f64, s: f64, v: f64) -> Self {
        let h6 = (h - h.floor()) * 6.0;
        let i = (h6 as i32).rem_euclid(6);
        let f = h6 - h6.floor();
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let (r, g, b) = match i {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Self::new((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LightingEffect {
    Steady,
    Breathing,
    Strobe,
    Gradient,
    RainbowFade,
    Flow,
    Comet,
    Scanner,
    Fire,
    Off,
    Factory,
}

impl LightingEffect {
    pub const EDITABLE: &'static [LightingEffect] = &[
        Self::Steady,
        Self::Breathing,
        Self::Strobe,
        Self::Gradient,
        Self::RainbowFade,
        Self::Flow,
        Self::Comet,
        Self::Scanner,
        Self::Fire,
        Self::Off,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Steady => "Steady",
            Self::Breathing => "Breathing",
            Self::Strobe => "Strobe",
            Self::Gradient => "Color cycle",
            Self::RainbowFade => "Rainbow fade",
            Self::Flow => "Rainbow flow",
            Self::Comet => "Comet",
            Self::Scanner => "Scanner",
            Self::Fire => "Fire",
            Self::Off => "Off",
            Self::Factory => "Factory animation",
        }
    }

    pub fn led_type(self) -> u8 {
        match self {
            Self::Flow | Self::Comet | Self::Scanner | Self::Fire => 1,
            Self::Breathing | Self::Strobe => 2,
            Self::Gradient | Self::RainbowFade => 3,
            Self::Steady => 5,
            Self::Off => 6,
            Self::Factory => 7,
        }
    }

    pub fn has_direction(self) -> bool {
        matches!(self, Self::Flow | Self::Comet)
    }

    pub fn can_skip_frames(self) -> bool {
        matches!(self, Self::Flow | Self::RainbowFade | Self::Comet | Self::Scanner)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlowDirection {
    Left,
    Right,
}

pub struct LightingSpeed;

impl LightingSpeed {
    pub const FRAME_TIMES: [u8; 10] = [50, 36, 26, 18, 13, 9, 6, 4, 2, 1];
    pub const MAX_STRIDE: usize = 3;

    pub fn setting(level: usize) -> (u8, usize) {
        let l = level.max(1);
        if l <= Self::FRAME_TIMES.len() {
            (Self::FRAME_TIMES[l - 1], 1)
        } else {
            (1, (l - Self::FRAME_TIMES.len() + 1).min(Self::MAX_STRIDE))
        }
    }

    pub fn level(frame_time: u8, stride: usize) -> usize {
        if stride > 1 {
            return Self::FRAME_TIMES.len() + stride.min(Self::MAX_STRIDE) - 1;
        }
        let t = (frame_time.max(1) as f64).ln();
        let mut best_idx = 0;
        let mut best_dist = f64::MAX;
        for (i, &ft) in Self::FRAME_TIMES.iter().enumerate() {
            let dist = ((ft as f64).ln() - t).abs();
            if dist < best_dist {
                best_dist = dist;
                best_idx = i;
            }
        }
        best_idx + 1
    }
}

/// Per-profile lighting blob (`0xA7` / `0xA8`, typically 320 bytes: 20-byte header + 10×10×3 RGB).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingConfig {
    pub bytes: Vec<u8>,
}

impl LightingConfig {
    pub const HEADER_SIZE: usize = 20;

    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    pub fn is_valid(&self) -> bool {
        self.bytes.len() > Self::HEADER_SIZE
            && self.bytes[0] == 0
            && (self.bytes[1] == 2 || self.bytes[1] == 3)
            && self.led_count() > 0
    }

    pub fn version(&self) -> u8 {
        self.bytes.get(1).copied().unwrap_or(0)
    }

    pub fn led_count(&self) -> usize {
        self.bytes.get(7).copied().unwrap_or(0) as usize
    }

    pub fn frame_count(&self) -> usize {
        let leds = self.led_count();
        if leds == 0 || self.bytes.len() <= Self::HEADER_SIZE {
            0
        } else {
            (self.bytes.len() - Self::HEADER_SIZE) / (leds * 3)
        }
    }

    pub fn brightness(&self) -> u8 {
        self.bytes.get(6).copied().unwrap_or(0).min(100)
    }

    pub fn set_brightness(&mut self, value: u8) {
        if self.bytes.len() > 6 {
            self.bytes[6] = value.min(100);
        }
    }

    pub fn cycle_time(&self) -> u8 {
        self.bytes.get(5).copied().unwrap_or(1)
    }

    pub fn set_cycle_time(&mut self, value: u8) {
        if self.bytes.len() > 5 {
            self.bytes[5] = value.max(1);
        }
    }

    pub fn grip_sync(&self) -> bool {
        self.bytes.get(9).copied().unwrap_or(0) == 1
    }

    pub fn set_grip_sync(&mut self, enabled: bool) {
        if self.bytes.len() > 9 {
            self.bytes[9] = u8::from(enabled);
        }
    }

    pub fn loop_start(&self) -> usize {
        self.bytes.get(3).copied().unwrap_or(0) as usize
    }

    pub fn loop_end(&self) -> usize {
        self.bytes.get(4).copied().unwrap_or(0) as usize
    }

    pub fn color(&self, frame: usize, led: usize) -> LedColor {
        let o = Self::HEADER_SIZE + (frame * self.led_count() + led) * 3;
        if o + 2 >= self.bytes.len() {
            return LedColor::BLACK;
        }
        LedColor::new(self.bytes[o], self.bytes[o + 1], self.bytes[o + 2])
    }

    pub fn set_color(&mut self, c: LedColor, frame: usize, led: usize) {
        let o = Self::HEADER_SIZE + (frame * self.led_count() + led) * 3;
        if o + 2 >= self.bytes.len() {
            return;
        }
        self.bytes[o] = c.red;
        self.bytes[o + 1] = c.green;
        self.bytes[o + 2] = c.blue;
    }

    pub fn fill(&mut self, frame: usize, c: LedColor) {
        let leds = self.led_count();
        for led in 0..leds {
            self.set_color(c, frame, led);
        }
    }

    pub fn palette_guess(&self) -> Vec<LedColor> {
        let mut out = Vec::new();
        for frame in 0..self.frame_count() {
            let c = self.color(frame, 0);
            if !c.is_black() && !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    fn head_color(&self) -> LedColor {
        let mut best = LedColor::BLACK;
        let mut best_sum = 0u32;
        for led in 0..self.led_count() {
            let c = self.color(0, led);
            let sum = c.red as u32 + c.green as u32 + c.blue as u32;
            if sum > best_sum {
                best_sum = sum;
                best = c;
            }
        }
        best
    }

    fn strobe_colors(&self) -> Vec<LedColor> {
        vec![self.color(0, 0), self.color(self.frame_count() / 2, 0)]
    }

    fn reproduces(
        &self,
        effect: LightingEffect,
        colors: &[LedColor],
        direction: FlowDirection,
        stride: usize,
    ) -> bool {
        let mut copy = self.clone();
        copy.apply(effect, colors, direction, stride);
        copy.bytes[2..5] == self.bytes[2..5]
            && copy.bytes[Self::HEADER_SIZE..] == self.bytes[Self::HEADER_SIZE..]
    }

    fn motion(&self, effect: LightingEffect) -> Option<(FlowDirection, usize)> {
        if effect == LightingEffect::Flow {
            let frames = self.frame_count();
            if frames <= 1 {
                return None;
            }
            let h0 = self.color(0, 0).hue()?;
            let h1 = self.color(1, 0).hue()?;
            let step = (h1 - h0 + 1.0).rem_euclid(1.0);
            if step <= 0.01 || step >= 0.99 {
                return None;
            }
            let stride = ((step.min(1.0 - step) * frames as f64).round() as usize).max(1);
            let dir = if step < 0.5 {
                FlowDirection::Left
            } else {
                FlowDirection::Right
            };
            return Some((dir, stride));
        }
        let dirs: &[FlowDirection] = if effect == LightingEffect::Comet {
            &[FlowDirection::Left, FlowDirection::Right]
        } else {
            &[FlowDirection::Left]
        };
        let head = [self.head_color()];
        for stride in 1..=LightingSpeed::MAX_STRIDE {
            for &d in dirs {
                if self.reproduces(effect, &head, d, stride) {
                    return Some((d, stride));
                }
            }
        }
        None
    }

    pub fn effect(&self) -> Option<LightingEffect> {
        if !self.is_valid() {
            return None;
        }
        match self.bytes[8] {
            5 => Some(LightingEffect::Steady),
            6 => Some(LightingEffect::Off),
            7 => Some(LightingEffect::Factory),
            2 => {
                if self.reproduces(
                    LightingEffect::Strobe,
                    &self.strobe_colors(),
                    FlowDirection::Left,
                    1,
                ) {
                    Some(LightingEffect::Strobe)
                } else {
                    Some(LightingEffect::Breathing)
                }
            }
            3 => {
                if self.motion(LightingEffect::RainbowFade).is_some() {
                    Some(LightingEffect::RainbowFade)
                } else {
                    Some(LightingEffect::Gradient)
                }
            }
            1 => {
                if self.reproduces(LightingEffect::Fire, &[], FlowDirection::Left, 1) {
                    Some(LightingEffect::Fire)
                } else if self.motion(LightingEffect::Scanner).is_some() {
                    Some(LightingEffect::Scanner)
                } else if self.motion(LightingEffect::Comet).is_some() {
                    Some(LightingEffect::Comet)
                } else {
                    Some(LightingEffect::Flow)
                }
            }
            _ => None,
        }
    }

    pub fn apply(
        &mut self,
        effect: LightingEffect,
        colors: &[LedColor],
        direction: FlowDirection,
        stride: usize,
    ) {
        if !self.is_valid() || effect == LightingEffect::Factory {
            return;
        }
        let frames = self.frame_count();
        let leds = self.led_count();
        for f in 0..frames {
            self.fill(f, LedColor::BLACK);
        }
        self.bytes[2] = 0; // keep clickFeedback off (it latches the frame on Vader 5 Pro)
        self.bytes[3] = 0;
        self.bytes[8] = effect.led_type();

        let mut palette = if colors.is_empty() {
            vec![LedColor::new(0, 120, 255)]
        } else {
            colors.to_vec()
        };
        let last_frame = frames.saturating_sub(1) as u8;
        let k = if effect.can_skip_frames() {
            stride.clamp(1, LightingSpeed::MAX_STRIDE) as f64
        } else {
            1.0
        };

        match effect {
            LightingEffect::Steady => {
                self.fill(0, palette[0]);
                self.bytes[4] = 0;
            }
            LightingEffect::Off => {
                self.bytes[4] = 0;
            }
            LightingEffect::Breathing => {
                let limit = (frames / 2).max(1);
                palette.truncate(limit);
                for (i, &c) in palette.iter().enumerate() {
                    self.fill(i * 2, c);
                }
                self.bytes[4] = (palette.len() * 2 - 1) as u8;
            }
            LightingEffect::Gradient => {
                if palette.len() < 2 {
                    let first = palette[0];
                    palette.push(first);
                }
                palette.truncate(frames);
                for (i, &c) in palette.iter().enumerate() {
                    self.fill(i, c);
                }
                self.bytes[4] = (palette.len() - 1) as u8;
            }
            LightingEffect::Flow => {
                let step = if direction == FlowDirection::Left { k } else { -k };
                for f in 0..frames {
                    for led in 0..leds {
                        let hue = led as f64 / leds as f64 + step * f as f64 / frames as f64;
                        self.set_color(LedColor::hsv(hue, 1.0, 1.0), f, led);
                    }
                }
                self.bytes[4] = last_frame;
            }
            LightingEffect::Strobe => {
                let a = palette[0];
                let b = palette.get(1).copied().unwrap_or(a);
                let half = frames / 2;
                for (f, c) in [(0, a), (2, a), (half, b), (half + 2, b)] {
                    if f < frames {
                        self.fill(f, c);
                    }
                }
                self.bytes[4] = last_frame;
            }
            LightingEffect::RainbowFade => {
                for f in 0..frames {
                    self.fill(f, LedColor::hsv(k * f as f64 / frames as f64, 1.0, 1.0));
                }
                self.bytes[4] = last_frame;
            }
            LightingEffect::Comet => {
                for f in 0..frames {
                    let h = ((k * f as f64 * leds as f64 / frames as f64).round() as usize) % leds;
                    for (idx, level) in [1.0, 0.35, 0.12].iter().enumerate() {
                        let led = if direction == FlowDirection::Left {
                            (leds - 1 - h + idx) % leds
                        } else {
                            (h + leds - idx) % leds
                        };
                        self.set_color(palette[0].scaled(*level), f, led);
                    }
                }
                self.bytes[4] = last_frame;
            }
            LightingEffect::Scanner => {
                if leds <= 1 {
                    return;
                }
                let trip = (2 * (leds - 1)) as f64;
                for f in 0..frames {
                    let p = (k * f as f64 * trip / frames as f64).rem_euclid(trip);
                    let pos = (if p <= (leds - 1) as f64 { p } else { trip - p }).round() as i32;
                    for (d, level) in [(0i32, 1.0), (-1, 0.25), (1, 0.25)] {
                        let target = pos + d;
                        if target >= 0 && (target as usize) < leds {
                            self.set_color(palette[0].scaled(level), f, target as usize);
                        }
                    }
                }
                self.bytes[4] = last_frame;
            }
            LightingEffect::Fire => {
                let mut seed: u32 = 0x5EED;
                let mut next_rand = || -> f64 {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    ((seed >> 8) as f64) / ((1u32 << 24) as f64)
                };
                for f in 0..frames {
                    for led in 0..leds {
                        let h = 0.01 + 0.09 * next_rand();
                        let v = 0.35 + 0.65 * next_rand();
                        self.set_color(LedColor::hsv(h, 1.0, v), f, led);
                    }
                }
                self.bytes[4] = last_frame;
            }
            LightingEffect::Factory => {}
        }
    }
}
