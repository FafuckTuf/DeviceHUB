use serde::{Deserialize, Serialize};

/// Standard 24-bit RGB color shared across all hardware backends.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn lerp(a: RgbColor, b: RgbColor, t: f32) -> RgbColor {
        let t = t.clamp(0.0, 1.0);
        let mix = |x: u8, y: u8| -> u8 {
            ((x as f32) + ((y as f32) - (x as f32)) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        RgbColor::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b))
    }

    pub fn scale(self, factor: f32) -> RgbColor {
        let f = factor.clamp(0.0, 1.0);
        RgbColor::new(
            ((self.r as f32) * f).round() as u8,
            ((self.g as f32) * f).round() as u8,
            ((self.b as f32) * f).round() as u8,
        )
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

impl Default for RgbColor {
    fn default() -> Self {
        Self::new(255, 100, 0)
    }
}

/// Hardware & software lighting effect modes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RgbEffect {
    Static,
    Breathing,
    ColorCycle,
    Strobe,
    DualFade,
    DualPulse,
    AudioReactive,
    BatteryLevel,
}

impl RgbEffect {
    pub fn is_software_dual(self) -> bool {
        matches!(
            self,
            RgbEffect::DualFade
                | RgbEffect::DualPulse
                | RgbEffect::AudioReactive
                | RgbEffect::BatteryLevel
        )
    }

    /// Maps to ASUS TUF AuraMode byte.
    pub fn as_tuf_byte(self) -> u8 {
        match self {
            RgbEffect::Static
            | RgbEffect::DualFade
            | RgbEffect::DualPulse
            | RgbEffect::AudioReactive
            | RgbEffect::BatteryLevel => 0,
            RgbEffect::Breathing => 1,
            RgbEffect::ColorCycle => 2,
            RgbEffect::Strobe => 10,
        }
    }
}

/// Animation speed levels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RgbSpeed {
    Slow,
    Normal,
    Fast,
}

impl RgbSpeed {
    /// Maps to ASUS TUF speed byte (`0xE1` slow, `0xEB` normal, `0xF5` fast).
    pub fn as_tuf_byte(self) -> u8 {
        match self {
            RgbSpeed::Slow => 0xE1,
            RgbSpeed::Normal => 0xEB,
            RgbSpeed::Fast => 0xF5,
        }
    }

    /// Cycle period in seconds for software dual-color animations.
    pub fn cycle_seconds(self) -> f32 {
        match self {
            RgbSpeed::Slow => 7.0,
            RgbSpeed::Normal => 4.0,
            RgbSpeed::Fast => 1.8,
        }
    }
}

/// Extensible trait for adding new RGB devices (keyboards, mice, headsets, strips).
pub trait RgbController: Send + Sync {
    fn device_name(&self) -> String;
    fn is_connected(&self) -> bool;
    fn apply_static_color(&self, color: RgbColor) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hex_roundtrip() {
        let c = RgbColor::from_hex("#FF6400").unwrap();
        assert_eq!(c, RgbColor::new(255, 100, 0));
        assert_eq!(c.to_hex(), "#FF6400");
        assert!(RgbColor::from_hex("bad").is_none());
    }

    #[test]
    fn rgb_lerp_and_scale() {
        let mid = RgbColor::lerp(RgbColor::new(0, 0, 0), RgbColor::new(200, 100, 50), 0.5);
        assert_eq!(mid, RgbColor::new(100, 50, 25));
        assert_eq!(
            RgbColor::new(200, 100, 50).scale(0.5),
            RgbColor::new(100, 50, 25)
        );
    }
}
