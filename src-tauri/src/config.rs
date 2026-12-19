use crate::backends::attack_shark::{
    default_button_bindings, MouseButtonBinding, MouseDpiConfig, MouseLightingConfig,
};
use crate::traits::{RgbColor, RgbEffect, RgbSpeed};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedMouseConfig {
    pub polling_rate_hz: u16,
    pub dpi: MouseDpiConfig,
    pub lighting: MouseLightingConfig,
    pub buttons: Vec<MouseButtonBinding>,
}

impl Default for SavedMouseConfig {
    fn default() -> Self {
        Self {
            polling_rate_hz: 1000,
            dpi: MouseDpiConfig::default(),
            lighting: MouseLightingConfig::default(),
            buttons: default_button_bindings(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TufPowerFlags {
    pub awake: bool,
    pub boot: bool,
    pub sleep: bool,
    pub shutdown: bool,
}

impl Default for TufPowerFlags {
    fn default() -> Self {
        Self {
            awake: true,
            boot: true,
            sleep: false,
            shutdown: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardConfig {
    pub color: RgbColor,
    #[serde(default = "default_secondary_color")]
    pub color2: RgbColor,
    pub effect: RgbEffect,
    pub speed: RgbSpeed,
    pub brightness: u8, // 0..=100 smooth percentage
    pub power: TufPowerFlags,
}

fn default_secondary_color() -> RgbColor {
    RgbColor::new(0, 229, 255)
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            color: RgbColor::new(255, 100, 0),
            color2: RgbColor::new(0, 229, 255),
            effect: RgbEffect::Static,
            speed: RgbSpeed::Normal,
            brightness: 100,
            power: TufPowerFlags::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorPreset {
    pub name: String,
    pub color: RgbColor,
    #[serde(default = "default_secondary_color")]
    pub color2: RgbColor,
    pub effect: RgbEffect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_config_version")]
    pub config_version: u32,
    pub keyboard: KeyboardConfig,
    #[serde(default = "default_profiles")]
    pub profiles: Vec<KeyboardConfig>,
    #[serde(default)]
    pub active_profile: usize,
    pub presets: Vec<ColorPreset>,
    pub openrgb_host: String,
    pub openrgb_port: u16,
    pub minimize_to_tray: bool,
    pub restore_on_startup: bool,
    #[serde(default = "default_true")]
    pub hide_disconnected: bool,
    #[serde(default = "default_true")]
    pub headset_low_battery_notify: bool,
    #[serde(default = "default_low_battery_threshold")]
    pub headset_low_battery_threshold: u8,
    #[serde(default = "default_true")]
    pub show_taskbar_widget: bool,
    #[serde(default = "default_lang")]
    pub language: String, // "uk", "ru", "en"
    #[serde(default = "default_theme")]
    pub theme: String, // "fusion", "cyber", "crimson", "violet"
    #[serde(default)]
    pub mouse: SavedMouseConfig,
}

fn default_true() -> bool {
    true
}

fn default_low_battery_threshold() -> u8 {
    20
}

fn default_lang() -> String {
    "uk".into()
}

fn default_config_version() -> u32 {
    1
}

fn default_theme() -> String {
    "fusion".into()
}

fn default_profiles() -> Vec<KeyboardConfig> {
    vec![
        KeyboardConfig {
            color: RgbColor::new(255, 100, 0),
            color2: RgbColor::new(0, 229, 255),
            effect: RgbEffect::Static,
            ..Default::default()
        },
        KeyboardConfig {
            color: RgbColor::new(0, 229, 255),
            color2: RgbColor::new(168, 85, 247),
            effect: RgbEffect::DualFade,
            ..Default::default()
        },
        KeyboardConfig {
            color: RgbColor::new(255, 24, 68),
            color2: RgbColor::new(255, 145, 0),
            effect: RgbEffect::Breathing,
            ..Default::default()
        },
    ]
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            config_version: 2,
            keyboard: KeyboardConfig::default(),
            profiles: default_profiles(),
            active_profile: 0,
            presets: vec![
                ColorPreset {
                    name: "AORUS Orange".into(),
                    color: RgbColor::new(255, 100, 0),
                    color2: RgbColor::new(255, 200, 0),
                    effect: RgbEffect::Static,
                },
                ColorPreset {
                    name: "Cyber Dual".into(),
                    color: RgbColor::new(0, 229, 255),
                    color2: RgbColor::new(168, 85, 247),
                    effect: RgbEffect::DualFade,
                },
                ColorPreset {
                    name: "Fire & Ice".into(),
                    color: RgbColor::new(255, 60, 0),
                    color2: RgbColor::new(0, 180, 255),
                    effect: RgbEffect::DualPulse,
                },
                ColorPreset {
                    name: "Crimson".into(),
                    color: RgbColor::new(255, 24, 68),
                    color2: RgbColor::new(140, 0, 255),
                    effect: RgbEffect::Static,
                },
                ColorPreset {
                    name: "Emerald".into(),
                    color: RgbColor::new(16, 255, 132),
                    color2: RgbColor::new(0, 229, 255),
                    effect: RgbEffect::Breathing,
                },
                ColorPreset {
                    name: "Vaporwave".into(),
                    color: RgbColor::new(255, 45, 170),
                    color2: RgbColor::new(0, 229, 255),
                    effect: RgbEffect::DualFade,
                },
                ColorPreset {
                    name: "Audio Club".into(),
                    color: RgbColor::new(100, 0, 255),
                    color2: RgbColor::new(0, 255, 200),
                    effect: RgbEffect::AudioReactive,
                },
                ColorPreset {
                    name: "Sunset".into(),
                    color: RgbColor::new(255, 80, 0),
                    color2: RgbColor::new(255, 0, 120),
                    effect: RgbEffect::DualFade,
                },
                ColorPreset {
                    name: "Arctic".into(),
                    color: RgbColor::new(120, 210, 255),
                    color2: RgbColor::new(255, 255, 255),
                    effect: RgbEffect::DualPulse,
                },
                ColorPreset {
                    name: "Toxic".into(),
                    color: RgbColor::new(140, 255, 0),
                    color2: RgbColor::new(0, 255, 140),
                    effect: RgbEffect::Breathing,
                },
                ColorPreset {
                    name: "Pure White".into(),
                    color: RgbColor::new(255, 255, 255),
                    color2: RgbColor::new(180, 220, 255),
                    effect: RgbEffect::Static,
                },
            ],
            openrgb_host: "127.0.0.1".into(),
            openrgb_port: 6742,
            minimize_to_tray: true,
            restore_on_startup: true,
            hide_disconnected: true,
            headset_low_battery_notify: true,
            headset_low_battery_threshold: 20,
            show_taskbar_widget: true,
            language: "uk".into(),
            theme: "fusion".into(),
            mouse: SavedMouseConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let mut dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        dir.push("ASUSlightHub");
        let _ = fs::create_dir_all(&dir);
        dir.push("config.json");
        dir
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<Self>(&raw) {
                // Only migrate legacy 0..=3 brightness values when upgrading from v1 config
                if cfg.config_version < 2 {
                    if cfg.keyboard.brightness <= 3 && cfg.keyboard.brightness > 0 {
                        cfg.keyboard.brightness = match cfg.keyboard.brightness {
                            1 => 33,
                            2 => 66,
                            _ => 100,
                        };
                    }
                    for p in &mut cfg.profiles {
                        if p.brightness <= 3 && p.brightness > 0 {
                            p.brightness = match p.brightness {
                                1 => 33,
                                2 => 66,
                                _ => 100,
                            };
                        }
                    }
                    cfg.config_version = 2;
                }
                if cfg.profiles.len() < 3 {
                    cfg.profiles = default_profiles();
                }
                return cfg;
            }
        }
        Self::default()
    }

    /// Atomic save via temporary file + rename so crashes never corrupt `config.json`.
    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| format!("Failed to write temp config: {e}"))?;
        if let Err(e) = fs::rename(&tmp, &path) {
            // Fallback on Windows if target exists and rename fails
            let _ = fs::copy(&tmp, &path).map_err(|_| format!("Failed to save config: {e}"))?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }
}
