use crate::backends::attack_shark::{
    default_button_bindings, MouseButtonBinding, MouseDpiConfig, MouseLightingConfig,
};
use crate::backends::gamepad::GamepadConfig;
use crate::backends::motospeed::MotospeedConfig;
use crate::game_profiles::{sanitize_game_profile_rule, GameProfileRule};
use crate::traits::{Language, RgbColor, RgbEffect, RgbSpeed, Theme};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const SAVE_DEBOUNCE: Duration = Duration::from_millis(500);
const MAX_HOTKEY_CHARS: usize = 48;
const MAX_IMPORT_JSON_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct HotkeyBindings {
    pub brightness_up: String,
    pub brightness_down: String,
    pub toggle_backlight: String,
    pub toggle_overlay: String,
    pub toggle_mic_mute: String,
    pub cycle_audio_output: String,
}

impl Default for HotkeyBindings {
    fn default() -> Self {
        Self {
            brightness_up: "Ctrl+Alt+Up".into(),
            brightness_down: "Ctrl+Alt+Down".into(),
            toggle_backlight: "Ctrl+Alt+L".into(),
            toggle_overlay: "Ctrl+Alt+B".into(),
            toggle_mic_mute: "Ctrl+Alt+M".into(),
            cycle_audio_output: "Ctrl+Alt+A".into(),
        }
    }
}

/// Trims hotkey strings, keeps empty/whitespace-only entries disabled (`""`),
/// and restores defaults for overly long entries (`> 48` chars).
pub fn sanitize_hotkey_bindings(mut b: HotkeyBindings) -> HotkeyBindings {
    fn clean(raw: String, fallback: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        if trimmed.chars().count() > MAX_HOTKEY_CHARS {
            fallback.to_string()
        } else {
            trimmed.to_string()
        }
    }

    let defaults = HotkeyBindings::default();
    b.brightness_up = clean(b.brightness_up, &defaults.brightness_up);
    b.brightness_down = clean(b.brightness_down, &defaults.brightness_down);
    b.toggle_backlight = clean(b.toggle_backlight, &defaults.toggle_backlight);
    b.toggle_overlay = clean(b.toggle_overlay, &defaults.toggle_overlay);
    b.toggle_mic_mute = clean(b.toggle_mic_mute, &defaults.toggle_mic_mute);
    b.cycle_audio_output = clean(b.cycle_audio_output, &defaults.cycle_audio_output);
    b
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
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
#[serde(default)]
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
#[serde(default)]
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
#[serde(default)]
pub struct ColorPreset {
    pub name: String,
    pub color: RgbColor,
    #[serde(default = "default_secondary_color")]
    pub color2: RgbColor,
    pub effect: RgbEffect,
}

impl Default for ColorPreset {
    fn default() -> Self {
        Self {
            name: "Custom".into(),
            color: RgbColor::new(255, 100, 0),
            color2: default_secondary_color(),
            effect: RgbEffect::Static,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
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
    #[serde(default = "default_true")]
    pub taskbar_strip_enabled: bool,
    #[serde(default = "default_true")]
    pub taskbar_strip_show_bt_extras: bool,
    #[serde(default = "default_true")]
    pub taskbar_strip_show_laptop: bool,
    #[serde(default = "default_strip_bg")]
    pub taskbar_strip_bg: String, // "dark", "transparent", "light", "accent", "auto"
    #[serde(default)]
    pub taskbar_strip_pos: Option<(i32, i32)>,
    #[serde(default = "default_true")]
    pub check_updates_on_startup: bool,
    #[serde(default = "default_lang")]
    pub language: String, // "uk", "ru", "en"
    #[serde(default = "default_theme")]
    pub theme: String, // "fusion", "cyber", "crimson", "violet"
    #[serde(default)]
    pub mouse: SavedMouseConfig,
    #[serde(default)]
    pub motospeed: MotospeedConfig,
    #[serde(default)]
    pub gamepad: GamepadConfig,
    #[serde(default = "default_last_nonzero_brightness")]
    pub last_nonzero_brightness: u8,
    #[serde(default)]
    pub preferred_headset_id: Option<String>,
    #[serde(default)]
    pub game_profiles: Vec<GameProfileRule>,
    #[serde(default)]
    pub battery_charge_limit: Option<u8>,
    #[serde(default)]
    pub taskbar_strip_show_cpu_ram: bool,
    #[serde(default)]
    pub taskbar_strip_show_gpu_temp: bool,
    #[serde(default = "default_true")]
    pub taskbar_strip_show_mic_mute: bool,
    #[serde(default)]
    pub telemetry_overlay_enabled: bool,
    #[serde(default)]
    pub telemetry_overlay_pos: Option<(i32, i32)>,
    #[serde(default = "default_strip_bg")]
    pub telemetry_overlay_bg: String,
    #[serde(default)]
    pub hotkey_bindings: HotkeyBindings,
}

fn default_true() -> bool {
    true
}

fn default_low_battery_threshold() -> u8 {
    20
}

fn default_last_nonzero_brightness() -> u8 {
    100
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

fn default_strip_bg() -> String {
    "dark".into()
}

fn migrate_v1_brightness(brightness: u8) -> u8 {
    if brightness <= 3 && brightness > 0 {
        match brightness {
            1 => 33,
            2 => 66,
            _ => 100,
        }
    } else {
        brightness
    }
}

fn backup_corrupt_config(path: &Path) {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("config.json");
    let mut backup_path = path.with_file_name(format!("{file_name}.bad-{ts}"));
    let mut suffix = 1u32;
    while backup_path.exists() {
        backup_path = path.with_file_name(format!("{file_name}.bad-{ts}-{suffix}"));
        suffix += 1;
    }
    if let Err(e) = fs::rename(path, &backup_path) {
        log::error!(
            "Failed to preserve corrupt config {} as {}: {e}",
            path.display(),
            backup_path.display()
        );
    } else {
        log::error!(
            "Preserved corrupt config {} as {}",
            path.display(),
            backup_path.display()
        );
    }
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
            taskbar_strip_enabled: true,
            taskbar_strip_show_bt_extras: true,
            taskbar_strip_show_laptop: true,
            taskbar_strip_bg: "dark".into(),
            taskbar_strip_pos: None,
            check_updates_on_startup: true,
            language: "uk".into(),
            theme: "fusion".into(),
            mouse: SavedMouseConfig::default(),
            motospeed: MotospeedConfig::default(),
            gamepad: GamepadConfig::default(),
            last_nonzero_brightness: 100,
            preferred_headset_id: None,
            game_profiles: Vec::new(),
            battery_charge_limit: None,
            taskbar_strip_show_cpu_ram: false,
            taskbar_strip_show_gpu_temp: false,
            taskbar_strip_show_mic_mute: true,
            telemetry_overlay_enabled: false,
            telemetry_overlay_pos: None,
            telemetry_overlay_bg: "dark".into(),
            hotkey_bindings: HotkeyBindings::default(),
        }
    }
}

fn normalize_loaded_config(mut cfg: AppConfig) -> AppConfig {
    // Only migrate legacy 0..=3 brightness values when upgrading from v1 config
    if cfg.config_version < 2 {
        cfg.keyboard.brightness = migrate_v1_brightness(cfg.keyboard.brightness);
        for p in &mut cfg.profiles {
            p.brightness = migrate_v1_brightness(p.brightness);
        }
        cfg.config_version = 2;
    }
    cfg.keyboard.brightness = cfg.keyboard.brightness.min(100);
    cfg.last_nonzero_brightness = cfg.last_nonzero_brightness.min(100);
    cfg.headset_low_battery_threshold = cfg.headset_low_battery_threshold.min(100);
    cfg.battery_charge_limit = cfg.battery_charge_limit.map(|v| v.clamp(40, 100));
    let defaults = default_profiles();
    if cfg.profiles.len() < defaults.len() {
        let have = cfg.profiles.len();
        cfg.profiles.extend(defaults.into_iter().skip(have));
    }
    for p in &mut cfg.profiles {
        p.brightness = p.brightness.min(100);
    }
    if cfg.active_profile >= cfg.profiles.len() {
        cfg.active_profile = 0;
    }
    cfg.language = Language::from_str_lossy(&cfg.language).as_str().to_string();
    cfg.theme = Theme::from_str_lossy(&cfg.theme).as_str().to_string();
    cfg.hotkey_bindings = sanitize_hotkey_bindings(cfg.hotkey_bindings);
    cfg.game_profiles = cfg
        .game_profiles
        .into_iter()
        .filter_map(|r| sanitize_game_profile_rule(r).ok())
        .collect();
    // Migrate legacy Attack Shark DPI Cycle binding from wrong slot 4 to hardware slot 6
    let has_slot_6 = cfg.mouse.buttons.iter().any(|b| b.slot == 6);
    if !has_slot_6 {
        for b in &mut cfg.mouse.buttons {
            if b.slot == 4 && b.label.eq_ignore_ascii_case("DPI Cycle") {
                b.slot = 6;
            }
        }
    }
    cfg
}

/// Serializes an [`AppConfig`] to pretty-printed JSON for backup/export.
pub fn export_config_json(cfg: &AppConfig) -> Result<String, String> {
    serde_json::to_string_pretty(cfg).map_err(|e| format!("Failed to serialize config: {e}"))
}

/// Validates and parses an imported JSON config string (max 512 KiB), applying
/// the same migrations and normalization rules as [`AppConfig::load_from`].
pub fn import_config_json(raw: &str) -> Result<AppConfig, String> {
    if raw.len() > MAX_IMPORT_JSON_BYTES {
        return Err(format!(
            "Config JSON exceeds maximum allowed size of {} KiB",
            MAX_IMPORT_JSON_BYTES / 1024
        ));
    }
    let cfg =
        serde_json::from_str::<AppConfig>(raw).map_err(|e| format!("Invalid config JSON: {e}"))?;
    Ok(normalize_loaded_config(cfg))
}

fn migrate_legacy_config(legacy_path: &Path, new_path: &Path) {
    if new_path.exists() || !legacy_path.exists() {
        return;
    }
    if let Some(parent) = new_path.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            log::warn!(
                "Failed to create config directory {} for migration: {e}",
                parent.display()
            );
            return;
        }
    }
    match fs::copy(legacy_path, new_path) {
        Ok(_) => {
            log::info!("Migrated config from ASUSlightHub to DeviceHUB");
        }
        Err(e) => {
            log::warn!(
                "Failed to migrate config from {} to {}: {e}",
                legacy_path.display(),
                new_path.display()
            );
        }
    }
}

impl AppConfig {
    pub fn language_enum(&self) -> Language {
        Language::from_str_lossy(&self.language)
    }

    pub fn theme_enum(&self) -> Theme {
        Theme::from_str_lossy(&self.theme)
    }

    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
        let dir = base.join("DeviceHUB");
        if let Err(e) = fs::create_dir_all(&dir) {
            log::warn!("Failed to create config directory {}: {e}", dir.display());
        }
        let path = dir.join("config.json");
        let legacy_path = base.join("ASUSlightHub").join("config.json");
        migrate_legacy_config(&legacy_path, &path);
        path
    }

    pub fn load() -> Self {
        Self::load_from(&Self::config_path())
    }

    pub fn load_from(path: &Path) -> Self {
        let raw = match fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => {
                log::error!("Failed to read config {}: {e}", path.display());
                return Self::default();
            }
        };

        match serde_json::from_str::<Self>(&raw) {
            Ok(cfg) => normalize_loaded_config(cfg),
            Err(e) => {
                log::error!("Failed to parse config {}: {e}", path.display());
                backup_corrupt_config(path);
                Self::default()
            }
        }
    }

    /// Atomic save via unique temporary file + sync + rename so crashes never corrupt `config.json`.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create config directory: {e}"))?;
            }
        }

        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("config");
        let tmp = path.with_file_name(format!("{stem}.{pid}.{seq}.tmp"));

        let write_result = (|| -> std::io::Result<()> {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(json.as_bytes())?;
            file.flush()?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(e) = write_result {
            if let Err(rm_err) = fs::remove_file(&tmp) {
                if rm_err.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("Failed to remove temp config {}: {rm_err}", tmp.display());
                }
            }
            return Err(format!("Failed to write temp config: {e}"));
        }

        if let Err(rename_err) = fs::rename(&tmp, path) {
            // Fallback on Windows if target exists and rename fails on some filesystems
            log::warn!(
                "Atomic rename {} -> {} failed ({rename_err}); falling back to copy",
                tmp.display(),
                path.display()
            );
            let copy_res = fs::copy(&tmp, path);
            if let Err(rm_err) = fs::remove_file(&tmp) {
                log::warn!("Failed to remove temp config {}: {rm_err}", tmp.display());
            }
            copy_res
                .map_err(|e| format!("Failed to save config (rename: {rename_err}, copy: {e})"))?;
        }
        Ok(())
    }
}

enum SaverMsg {
    Schedule(Box<AppConfig>),
    Flush(mpsc::Sender<()>),
    Shutdown(mpsc::Sender<()>),
}

fn persist_cfg(path: &Path, cfg: AppConfig) {
    if let Err(e) = cfg.save_to(path) {
        log::error!("Background config save to {} failed: {e}", path.display());
    }
}

fn saver_loop(path: PathBuf, rx: mpsc::Receiver<SaverMsg>) {
    let mut pending: Option<AppConfig> = None;

    loop {
        if pending.is_none() {
            match rx.recv() {
                Ok(SaverMsg::Schedule(cfg)) => {
                    pending = Some(*cfg);
                }
                Ok(SaverMsg::Flush(ack)) => {
                    let _ = ack.send(());
                }
                Ok(SaverMsg::Shutdown(ack)) => {
                    let _ = ack.send(());
                    break;
                }
                Err(_) => break,
            }
        } else {
            match rx.recv_timeout(SAVE_DEBOUNCE) {
                Ok(SaverMsg::Schedule(cfg)) => {
                    pending = Some(*cfg);
                }
                Ok(SaverMsg::Flush(ack)) => {
                    if let Some(cfg) = pending.take() {
                        persist_cfg(&path, cfg);
                    }
                    let _ = ack.send(());
                }
                Ok(SaverMsg::Shutdown(ack)) => {
                    if let Some(cfg) = pending.take() {
                        persist_cfg(&path, cfg);
                    }
                    let _ = ack.send(());
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(cfg) = pending.take() {
                        persist_cfg(&path, cfg);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if let Some(cfg) = pending.take() {
                        persist_cfg(&path, cfg);
                    }
                    break;
                }
            }
        }
    }
}

/// Coalescing background writer that debounces rapid config updates onto a single thread.
pub struct ConfigSaver {
    path: PathBuf,
    tx: Mutex<mpsc::Sender<SaverMsg>>,
    handle: Mutex<Option<thread::JoinHandle<()>>>,
}

impl ConfigSaver {
    pub fn start() -> Self {
        Self::start_with_path(AppConfig::config_path())
    }

    pub fn start_with_path(path: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let thread_path = path.clone();
        let handle = match thread::Builder::new()
            .name("config-saver".into())
            .spawn(move || saver_loop(thread_path, rx))
        {
            Ok(h) => Some(h),
            Err(e) => {
                log::error!("Failed to spawn config-saver thread: {e}");
                None
            }
        };
        Self {
            path,
            tx: Mutex::new(tx),
            handle: Mutex::new(handle),
        }
    }

    pub fn schedule(&self, cfg: AppConfig) {
        let send_err = {
            let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner());
            tx.send(SaverMsg::Schedule(Box::new(cfg))).err()
        };
        if let Some(mpsc::SendError(SaverMsg::Schedule(fallback_cfg))) = send_err {
            log::warn!(
                "ConfigSaver channel closed; falling back to synchronous save to {}",
                self.path.display()
            );
            if let Err(e) = fallback_cfg.save_to(&self.path) {
                log::error!(
                    "Synchronous fallback config save to {} failed: {e}",
                    self.path.display()
                );
            }
        }
    }

    pub fn flush(&self) {
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = {
            let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner());
            tx.send(SaverMsg::Flush(ack_tx)).is_ok()
        };
        if sent {
            if let Err(e) = ack_rx.recv() {
                log::warn!("ConfigSaver flush interrupted before ack: {e}");
            }
        }
    }

    pub fn shutdown(&self) {
        let (ack_tx, ack_rx) = mpsc::channel();
        let sent = {
            let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner());
            tx.send(SaverMsg::Shutdown(ack_tx)).is_ok()
        };
        if sent {
            if let Err(e) = ack_rx.recv() {
                log::warn!("ConfigSaver shutdown interrupted before ack: {e}");
            }
        }
        let handle = self.handle.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(h) = handle {
            if let Err(e) = h.join() {
                log::error!("ConfigSaver thread panicked on shutdown: {e:?}");
            }
        }
    }
}

impl Drop for ConfigSaver {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!("devicehub_cfg_test_{label}_{pid}_{seq}"));
            fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }

        fn join(&self, name: &str) -> PathBuf {
            self.path.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn config_saver_is_send_sync() {
        assert_send_sync::<ConfigSaver>();
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = TempDir::new("roundtrip");
        let path = dir.join("config.json");

        let mut cfg = AppConfig::default();
        cfg.keyboard.color = RgbColor::new(12, 34, 56);
        cfg.keyboard.color2 = RgbColor::new(78, 90, 123);
        cfg.keyboard.brightness = 55;
        cfg.keyboard.effect = RgbEffect::DualFade;
        cfg.keyboard.speed = RgbSpeed::Fast;
        cfg.last_nonzero_brightness = 55;
        cfg.preferred_headset_id = Some("usb-headset-01".into());
        cfg.check_updates_on_startup = false;
        cfg.language = "en".into();
        cfg.theme = "cyber".into();
        cfg.openrgb_port = 7000;
        cfg.active_profile = 2;
        cfg.mouse.polling_rate_hz = 500;

        cfg.save_to(&path).expect("save_to should succeed");
        let loaded = AppConfig::load_from(&path);

        assert_eq!(loaded.config_version, 2);
        assert_eq!(loaded.keyboard.color, RgbColor::new(12, 34, 56));
        assert_eq!(loaded.keyboard.color2, RgbColor::new(78, 90, 123));
        assert_eq!(loaded.keyboard.brightness, 55);
        assert_eq!(loaded.keyboard.effect, RgbEffect::DualFade);
        assert_eq!(loaded.keyboard.speed, RgbSpeed::Fast);
        assert_eq!(loaded.last_nonzero_brightness, 55);
        assert_eq!(
            loaded.preferred_headset_id.as_deref(),
            Some("usb-headset-01")
        );
        assert!(!loaded.check_updates_on_startup);
        assert_eq!(loaded.language, "en");
        assert_eq!(loaded.theme, "cyber");
        assert_eq!(loaded.openrgb_port, 7000);
        assert_eq!(loaded.active_profile, 2);
        assert_eq!(loaded.mouse.polling_rate_hz, 500);

        // Overwrite existing file and ensure no leftover temp files remain
        let mut updated = loaded;
        updated.keyboard.brightness = 80;
        updated
            .save_to(&path)
            .expect("overwrite save_to should succeed");
        assert_eq!(AppConfig::load_from(&path).keyboard.brightness, 80);

        let leftovers: Vec<_> = fs::read_dir(&dir.path)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "expected no leftover .tmp files");
    }

    #[test]
    fn missing_file_returns_default() {
        let dir = TempDir::new("missing");
        let path = dir.join("config.json");

        let cfg = AppConfig::load_from(&path);
        assert_eq!(cfg.config_version, 2);
        assert_eq!(cfg.last_nonzero_brightness, 100);
        assert_eq!(cfg.preferred_headset_id, None);
        assert!(cfg.check_updates_on_startup);
        assert!(!path.exists());
    }

    #[test]
    fn corrupt_json_is_preserved_as_bad_backup() {
        let dir = TempDir::new("corrupt");
        let path = dir.join("config.json");
        let corrupt = "{ not valid json !!!";
        fs::write(&path, corrupt).expect("write corrupt config");

        let cfg = AppConfig::load_from(&path);
        assert_eq!(cfg.config_version, 2);
        assert_eq!(cfg.keyboard.brightness, 100);
        assert_eq!(cfg.last_nonzero_brightness, 100);
        assert_eq!(cfg.preferred_headset_id, None);
        assert!(!path.exists(), "corrupt file should have been moved away");

        let backups: Vec<_> = fs::read_dir(&dir.path)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("config.json.bad-")
            })
            .collect();
        assert_eq!(backups.len(), 1, "expected exactly one .bad-* backup");
        let saved_corrupt = fs::read_to_string(backups[0].path()).expect("read backup");
        assert_eq!(saved_corrupt, corrupt);
    }

    #[test]
    fn migrates_v1_and_missing_version_to_v2() {
        let dir = TempDir::new("migrate");

        // Explicit v1 config
        let v1_path = dir.join("v1.json");
        let v1_json = r#"{
            "config_version": 1,
            "keyboard": { "brightness": 2 },
            "profiles": [
                { "brightness": 1 },
                { "brightness": 2 },
                { "brightness": 3 }
            ]
        }"#;
        fs::write(&v1_path, v1_json).unwrap();
        let migrated = AppConfig::load_from(&v1_path);
        assert_eq!(migrated.config_version, 2);
        assert_eq!(migrated.keyboard.brightness, 66);
        assert_eq!(migrated.profiles[0].brightness, 33);
        assert_eq!(migrated.profiles[1].brightness, 66);
        assert_eq!(migrated.profiles[2].brightness, 100);

        // Missing config_version defaults to 1 and migrates to 2
        let legacy_path = dir.join("legacy.json");
        let legacy_json = r#"{
            "keyboard": { "brightness": 1 }
        }"#;
        fs::write(&legacy_path, legacy_json).unwrap();
        let legacy = AppConfig::load_from(&legacy_path);
        assert_eq!(legacy.config_version, 2);
        assert_eq!(legacy.keyboard.brightness, 33);

        // Explicit v2 config must NOT re-migrate small brightness values
        let v2_path = dir.join("v2.json");
        let v2_json = r#"{
            "config_version": 2,
            "keyboard": { "brightness": 2 }
        }"#;
        fs::write(&v2_path, v2_json).unwrap();
        let v2 = AppConfig::load_from(&v2_path);
        assert_eq!(v2.config_version, 2);
        assert_eq!(v2.keyboard.brightness, 2);
    }

    #[test]
    fn backwards_compat_minimal_old_json_preserves_user_fields() {
        let dir = TempDir::new("compat");
        let path = dir.join("config.json");
        let minimal = r#"{
            "keyboard": {
                "color": { "r": 10, "g": 20, "b": 30 },
                "brightness": 77
            },
            "openrgb_port": 9999
        }"#;
        fs::write(&path, minimal).unwrap();

        let cfg = AppConfig::load_from(&path);
        assert_eq!(cfg.config_version, 2);
        assert_eq!(cfg.keyboard.color, RgbColor::new(10, 20, 30));
        assert_eq!(cfg.keyboard.brightness, 77);
        assert_eq!(cfg.openrgb_port, 9999);
        assert_eq!(cfg.openrgb_host, "127.0.0.1");
        assert_eq!(cfg.last_nonzero_brightness, 100);
        assert_eq!(cfg.preferred_headset_id, None);
        assert!(cfg.show_taskbar_widget);
        assert!(cfg.check_updates_on_startup);
        assert_eq!(cfg.language, "uk");
        assert_eq!(cfg.theme, "fusion");
        assert_eq!(cfg.profiles.len(), 3);
    }

    #[test]
    fn config_saver_coalesces_and_flushes_and_shuts_down() {
        let dir = TempDir::new("saver");
        let path = dir.join("config.json");
        let saver = ConfigSaver::start_with_path(path.clone());

        for b in [10u8, 20, 30, 40, 42] {
            let mut cfg = AppConfig::default();
            cfg.keyboard.brightness = b;
            cfg.language = if b == 42 { "en".into() } else { "uk".into() };
            cfg.preferred_headset_id = Some(format!("hs-{b}"));
            saver.schedule(cfg);
        }

        saver.flush();
        let saved = AppConfig::load_from(&path);
        assert_eq!(saved.keyboard.brightness, 42);
        assert_eq!(saved.language, "en");
        assert_eq!(saved.preferred_headset_id.as_deref(), Some("hs-42"));

        // Verify debounce writes automatically after quiet period without flush()
        let mut debounced = saved;
        debounced.keyboard.brightness = 64;
        saver.schedule(debounced);

        let mut observed = 0u8;
        for _ in 0..40 {
            thread::sleep(Duration::from_millis(50));
            if AppConfig::load_from(&path).keyboard.brightness == 64 {
                observed = 64;
                break;
            }
        }
        assert_eq!(observed, 64, "expected debounce timer to persist update");

        // Verify shutdown flushes pending update immediately
        let mut final_cfg = AppConfig::default();
        final_cfg.keyboard.brightness = 91;
        saver.schedule(final_cfg);
        saver.shutdown();

        let after_shutdown = AppConfig::load_from(&path);
        assert_eq!(after_shutdown.keyboard.brightness, 91);
    }

    #[test]
    fn migrates_legacy_config_only_when_target_missing() {
        let dir = TempDir::new("legacy_migration");
        let legacy = dir.join("ASUSlightHub").join("config.json");
        let target = dir.join("DeviceHUB").join("config.json");

        fs::create_dir_all(legacy.parent().unwrap()).expect("create legacy dir");
        fs::write(&legacy, r#"{"openrgb_port":7777}"#).expect("write legacy config");

        migrate_legacy_config(&legacy, &target);
        assert!(target.exists(), "expected migrated target config");
        assert_eq!(AppConfig::load_from(&target).openrgb_port, 7777);

        // Existing target must not be overwritten by legacy file
        fs::write(&legacy, r#"{"openrgb_port":8888}"#).expect("update legacy config");
        migrate_legacy_config(&legacy, &target);
        assert_eq!(AppConfig::load_from(&target).openrgb_port, 7777);
    }

    #[test]
    fn preserves_partial_profiles_and_clamps_active_profile() {
        let dir = TempDir::new("partial_profiles");
        let path = dir.join("config.json");
        let json = r#"{
            "config_version": 2,
            "active_profile": 5,
            "profiles": [
                {
                    "color": { "r": 11, "g": 22, "b": 33 },
                    "brightness": 44
                }
            ]
        }"#;
        fs::write(&path, json).unwrap();

        let cfg = AppConfig::load_from(&path);
        assert_eq!(cfg.profiles.len(), 3);
        assert_eq!(cfg.profiles[0].color, RgbColor::new(11, 22, 33));
        assert_eq!(cfg.profiles[0].brightness, 44);
        assert_eq!(cfg.active_profile, 0);
    }

    #[test]
    fn normalizes_language_and_theme_on_load() {
        let dir = TempDir::new("normalize_enums");
        let path = dir.join("config.json");
        let json = r#"{
            "config_version": 2,
            "language": "  EN ",
            "theme": " CYBER "
        }"#;
        fs::write(&path, json).unwrap();

        let cfg = AppConfig::load_from(&path);
        assert_eq!(cfg.language, "en");
        assert_eq!(cfg.language_enum(), Language::En);
        assert_eq!(cfg.theme, "cyber");
        assert_eq!(cfg.theme_enum(), Theme::Cyber);

        let fallback_path = dir.join("fallback.json");
        fs::write(
            &fallback_path,
            r#"{ "config_version": 2, "language": "xx", "theme": "nope" }"#,
        )
        .unwrap();
        let fallback = AppConfig::load_from(&fallback_path);
        assert_eq!(fallback.language, "uk");
        assert_eq!(fallback.language_enum(), Language::Uk);
        assert_eq!(fallback.theme, "fusion");
        assert_eq!(fallback.theme_enum(), Theme::Fusion);
    }

    #[test]
    fn v010_config_loads_with_v1_defaults() {
        let dir = TempDir::new("v010_defaults");
        let path = dir.join("config.json");
        let v010_json = r#"{
            "config_version": 2,
            "keyboard": {
                "color": { "r": 255, "g": 100, "b": 0 },
                "brightness": 85
            },
            "openrgb_host": "127.0.0.1",
            "openrgb_port": 6742,
            "minimize_to_tray": true,
            "restore_on_startup": true,
            "language": "en",
            "theme": "fusion"
        }"#;
        fs::write(&path, v010_json).unwrap();

        let cfg = AppConfig::load_from(&path);
        assert!(!cfg.taskbar_strip_show_cpu_ram);
        assert!(!cfg.taskbar_strip_show_gpu_temp);
        assert!(cfg.taskbar_strip_show_mic_mute);
        assert!(!cfg.telemetry_overlay_enabled);
        assert_eq!(cfg.telemetry_overlay_pos, None);
        assert_eq!(cfg.telemetry_overlay_bg, "dark");
        assert_eq!(cfg.hotkey_bindings, HotkeyBindings::default());
        assert!(cfg.game_profiles.is_empty());
        assert_eq!(cfg.battery_charge_limit, None);
    }

    #[test]
    fn export_import_roundtrip_normalizes_and_rejects_invalid_or_oversized() {
        let mut cfg = AppConfig {
            language: "EN".into(),
            theme: "VIOLET".into(),
            battery_charge_limit: Some(20),
            taskbar_strip_show_cpu_ram: true,
            taskbar_strip_show_gpu_temp: true,
            taskbar_strip_show_mic_mute: false,
            ..Default::default()
        };
        cfg.keyboard.brightness = 150;
        cfg.hotkey_bindings.toggle_mic_mute = "  Ctrl+Shift+M  ".into();
        cfg.hotkey_bindings.cycle_audio_output = "   ".into();
        cfg.game_profiles.push(GameProfileRule {
            id: String::new(),
            name: "  CS2  ".into(),
            exe_name: "C:\\Games\\CS2.EXE".into(),
            enabled: true,
            keyboard_profile: Some(5),
            monitor_brightness: Some(120),
            power_plan: Some("high_performance".into()),
            gamepad_emulation: Some("x360".into()),
            audio_output_id: None,
        });

        let json = export_config_json(&cfg).expect("export should succeed");
        let imported = import_config_json(&json).expect("import should succeed");

        assert_eq!(imported.language, "en");
        assert_eq!(imported.theme, "violet");
        assert_eq!(imported.keyboard.brightness, 100);
        assert_eq!(imported.battery_charge_limit, Some(40));
        assert!(imported.taskbar_strip_show_cpu_ram);
        assert!(imported.taskbar_strip_show_gpu_temp);
        assert!(!imported.taskbar_strip_show_mic_mute);
        assert_eq!(imported.hotkey_bindings.toggle_mic_mute, "Ctrl+Shift+M");
        assert_eq!(imported.hotkey_bindings.cycle_audio_output, "");
        assert_eq!(imported.game_profiles.len(), 1);
        assert_eq!(imported.game_profiles[0].name, "CS2");
        assert_eq!(imported.game_profiles[0].exe_name, "cs2.exe");
        assert_eq!(imported.game_profiles[0].keyboard_profile, Some(2));
        assert_eq!(imported.game_profiles[0].monitor_brightness, Some(100));

        assert!(import_config_json("{ invalid").is_err());

        let oversized = " ".repeat(MAX_IMPORT_JSON_BYTES + 1);
        assert!(import_config_json(&oversized).is_err());
    }

    #[test]
    fn sanitize_hotkey_bindings_trims_allows_empty_and_guards_length() {
        let raw = HotkeyBindings {
            brightness_up: "  Ctrl+Alt+PageUp  ".into(),
            brightness_down: "   ".into(),
            toggle_backlight: "".into(),
            toggle_overlay: "X".repeat(MAX_HOTKEY_CHARS + 1),
            toggle_mic_mute: "Ctrl+Alt+M".into(),
            cycle_audio_output: "Ctrl+Shift+A".into(),
        };
        let clean = sanitize_hotkey_bindings(raw);
        assert_eq!(clean.brightness_up, "Ctrl+Alt+PageUp");
        assert_eq!(clean.brightness_down, "");
        assert_eq!(clean.toggle_backlight, "");
        assert_eq!(
            clean.toggle_overlay,
            HotkeyBindings::default().toggle_overlay
        );
        assert_eq!(clean.toggle_mic_mute, "Ctrl+Alt+M");
        assert_eq!(clean.cycle_audio_output, "Ctrl+Shift+A");
    }
}
