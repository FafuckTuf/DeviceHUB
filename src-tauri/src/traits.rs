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
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        let r = u8::from_str_radix(s.get(0..2)?, 16).ok()?;
        let g = u8::from_str_radix(s.get(2..4)?, 16).ok()?;
        let b = u8::from_str_radix(s.get(4..6)?, 16).ok()?;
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
    ScreenSync,
}

impl RgbEffect {
    pub fn is_software_dual(self) -> bool {
        matches!(
            self,
            RgbEffect::DualFade
                | RgbEffect::DualPulse
                | RgbEffect::AudioReactive
                | RgbEffect::BatteryLevel
                | RgbEffect::ScreenSync
        )
    }

    /// Maps to ASUS TUF AuraMode byte.
    pub fn as_tuf_byte(self) -> u8 {
        match self {
            RgbEffect::Static
            | RgbEffect::DualFade
            | RgbEffect::DualPulse
            | RgbEffect::AudioReactive
            | RgbEffect::BatteryLevel
            | RgbEffect::ScreenSync => 0,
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

/// Supported UI languages (serialized as `"uk"`, `"ru"`, `"en"`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Uk,
    Ru,
    En,
}

impl Language {
    pub fn from_str_lossy(s: &str) -> Self {
        let t = s.trim();
        if t.eq_ignore_ascii_case("ru") {
            Self::Ru
        } else if t.eq_ignore_ascii_case("en") {
            Self::En
        } else {
            Self::Uk
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Uk => "uk",
            Self::Ru => "ru",
            Self::En => "en",
        }
    }
}

/// Supported UI visual themes (serialized as `"fusion"`, `"cyber"`, `"crimson"`, `"violet"`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Fusion,
    Cyber,
    Crimson,
    Violet,
}

impl Theme {
    pub fn from_str_lossy(s: &str) -> Self {
        let t = s.trim();
        if t.eq_ignore_ascii_case("cyber") {
            Self::Cyber
        } else if t.eq_ignore_ascii_case("crimson") {
            Self::Crimson
        } else if t.eq_ignore_ascii_case("violet") {
            Self::Violet
        } else {
            Self::Fusion
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fusion => "fusion",
            Self::Cyber => "cyber",
            Self::Crimson => "crimson",
            Self::Violet => "violet",
        }
    }
}

/// Valid USB mouse polling rates in Hz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u16)]
pub enum PollingRate {
    Hz125 = 125,
    Hz250 = 250,
    Hz500 = 500,
    Hz1000 = 1000,
}

impl PollingRate {
    pub const fn as_hz(self) -> u16 {
        self as u16
    }

    pub const fn as_report_byte(self) -> u8 {
        match self {
            Self::Hz125 => 8,
            Self::Hz250 => 4,
            Self::Hz500 => 2,
            Self::Hz1000 => 1,
        }
    }
}

impl TryFrom<u16> for PollingRate {
    type Error = String;

    fn try_from(hz: u16) -> Result<Self, Self::Error> {
        match hz {
            125 => Ok(Self::Hz125),
            250 => Ok(Self::Hz250),
            500 => Ok(Self::Hz500),
            1000 => Ok(Self::Hz1000),
            other => Err(format!(
                "Unsupported polling rate {other} Hz (expected 125, 250, 500, or 1000)"
            )),
        }
    }
}

/// Device category rendered by the tray battery badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrayDeviceKind {
    Mouse,
    Headset,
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
    fn rgb_hex_rejects_non_ascii_utf8_without_panicking() {
        assert_eq!("при".len(), 6);
        assert_eq!("é1234".len(), 6);
        assert!(RgbColor::from_hex("при").is_none());
        assert!(RgbColor::from_hex("#при").is_none());
        assert!(RgbColor::from_hex("é1234").is_none());
        assert!(RgbColor::from_hex("#é1234").is_none());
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

    #[test]
    fn language_parsing_and_serde() {
        assert_eq!(Language::default(), Language::Uk);
        assert_eq!(Language::from_str_lossy("  EN "), Language::En);
        assert_eq!(Language::from_str_lossy("Ru"), Language::Ru);
        assert_eq!(Language::from_str_lossy("uk"), Language::Uk);
        assert_eq!(Language::from_str_lossy("de"), Language::Uk);
        assert_eq!(Language::En.as_str(), "en");
        assert_eq!(serde_json::to_string(&Language::Ru).unwrap(), "\"ru\"");
        assert_eq!(
            serde_json::from_str::<Language>("\"uk\"").unwrap(),
            Language::Uk
        );
    }

    #[test]
    fn theme_parsing_and_serde() {
        assert_eq!(Theme::default(), Theme::Fusion);
        assert_eq!(Theme::from_str_lossy("  CYBER "), Theme::Cyber);
        assert_eq!(Theme::from_str_lossy("Crimson"), Theme::Crimson);
        assert_eq!(Theme::from_str_lossy("violet"), Theme::Violet);
        assert_eq!(Theme::from_str_lossy("unknown"), Theme::Fusion);
        assert_eq!(Theme::Cyber.as_str(), "cyber");
        assert_eq!(serde_json::to_string(&Theme::Violet).unwrap(), "\"violet\"");
        assert_eq!(
            serde_json::from_str::<Theme>("\"fusion\"").unwrap(),
            Theme::Fusion
        );
    }

    #[test]
    fn screen_sync_effect_serde_and_flags() {
        assert!(RgbEffect::ScreenSync.is_software_dual());
        assert_eq!(RgbEffect::ScreenSync.as_tuf_byte(), 0);
        assert_eq!(
            serde_json::to_string(&RgbEffect::ScreenSync).unwrap(),
            "\"screen-sync\""
        );
        assert_eq!(
            serde_json::from_str::<RgbEffect>("\"screen-sync\"").unwrap(),
            RgbEffect::ScreenSync
        );
    }

    #[test]
    fn polling_rate_try_from_and_bytes() {
        assert_eq!(PollingRate::try_from(125).unwrap(), PollingRate::Hz125);
        assert_eq!(PollingRate::try_from(250).unwrap(), PollingRate::Hz250);
        assert_eq!(PollingRate::try_from(500).unwrap(), PollingRate::Hz500);
        assert_eq!(PollingRate::try_from(1000).unwrap(), PollingRate::Hz1000);
        assert!(PollingRate::try_from(333).is_err());

        assert_eq!(PollingRate::Hz125.as_hz(), 125);
        assert_eq!(PollingRate::Hz125.as_report_byte(), 8);
        assert_eq!(PollingRate::Hz250.as_hz(), 250);
        assert_eq!(PollingRate::Hz250.as_report_byte(), 4);
        assert_eq!(PollingRate::Hz500.as_hz(), 500);
        assert_eq!(PollingRate::Hz500.as_report_byte(), 2);
        assert_eq!(PollingRate::Hz1000.as_hz(), 1000);
        assert_eq!(PollingRate::Hz1000.as_report_byte(), 1);
    }
}
