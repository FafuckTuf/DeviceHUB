use crate::backends::asus_tuf::AsusTufController;
use crate::backends::attack_shark::{
    quantize_dpi, AttackSharkController, MouseBatteryInfo, MouseButtonBinding, MouseDpiConfig,
    MouseLightingConfig, MouseStatus,
};
use crate::backends::audio::{
    active_headset_name, AudioController, AudioDeviceInfo, AudioPeakMeter,
};
use crate::backends::battery::{
    read_headset_battery, send_windows_notification, HeadsetBatteryInfo,
};
use crate::backends::bloody::{BloodyController, BloodyStatus};
use crate::backends::motospeed::{
    mode_to_byte as motospeed_mode_to_byte, MotospeedConfig, MotospeedController, MotospeedStatus,
};
use crate::backends::openrgb::{OpenRgbClient, OpenRgbStatus};
use crate::backends::system::{
    battery_percent_to_color, check_github_updates, detect_system_model,
    download_and_install_update_verified, get_laptop_battery_status, is_autostart_enabled,
    open_url_in_browser, set_autostart_enabled, update_is_installable, DeviceModelInfo,
    UpdateCheckResult, APP_VERSION,
};
use crate::backends::win_mouse::{self, ConnectedPeripheral, WindowsMouseSettings};
use crate::config::{AppConfig, ColorPreset, ConfigSaver, KeyboardConfig, TufPowerFlags};
use crate::drivers::{DriverRegistry, NativeRgbDevice, NativeRgbRequest};
use crate::traits::{Language, PollingRate, RgbColor, RgbController, RgbEffect, RgbSpeed, Theme};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

const MAX_PRESETS: usize = 24;
const MAX_PRESET_NAME_LEN: usize = 20;

/// Non-panicking mutex lock helper (recovers inner data rather than aborting under `panic = "abort"`).
pub fn lock_unpoisoned<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Converts smooth 0..=100% brightness into (hardware_level 0..=3, color_scale 0.0..=1.0).
pub fn compute_hybrid_brightness(percent: u8) -> (u8, f32) {
    let p = percent.min(100);
    if p == 0 {
        (0, 0.0)
    } else if p <= 33 {
        let scale = (p as f32 / 33.0).clamp(0.12, 1.0);
        (1, scale)
    } else if p <= 66 {
        let scale = (p as f32 / 66.0).clamp(0.50, 1.0);
        (2, scale)
    } else {
        let scale = (p as f32 / 100.0).clamp(0.66, 1.0);
        (3, scale)
    }
}

fn compute_dual_color_for_effect(
    effect: RgbEffect,
    phase: f32,
    primary: RgbColor,
    secondary: RgbColor,
    battery_pct: u8,
    battery_plugged: bool,
    audio_peak: f32,
) -> RgbColor {
    let phase = phase.rem_euclid(1.0);
    match effect {
        RgbEffect::DualFade => {
            let t = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
            RgbColor::lerp(primary, secondary, t)
        }
        RgbEffect::DualPulse => {
            if phase < 0.5 {
                let p = phase * 2.0;
                let intensity = (p * std::f32::consts::PI).sin().max(0.08);
                primary.scale(intensity)
            } else {
                let p = (phase - 0.5) * 2.0;
                let intensity = (p * std::f32::consts::PI).sin().max(0.08);
                secondary.scale(intensity)
            }
        }
        RgbEffect::AudioReactive => {
            // Live WASAPI system audio peak (0.0..1.0): blends primary (quiet) -> secondary (beat)
            let boosted = (audio_peak.clamp(0.0, 1.0) * 1.65).clamp(0.0, 1.0);
            let mixed = RgbColor::lerp(primary, secondary, boosted);
            mixed.scale(0.22 + 0.78 * boosted)
        }
        RgbEffect::BatteryLevel => {
            let pct = battery_pct.min(100);
            let base = battery_percent_to_color(pct);
            if pct <= 20 && !battery_plugged {
                // Urgent pulse when laptop battery is critically low
                let pulse = 0.25 + 0.75 * (0.5 - 0.5 * (phase * std::f32::consts::TAU).cos());
                base.scale(pulse)
            } else if battery_plugged && pct < 100 {
                // Gentle breathing glow while charging
                let pulse = 0.65 + 0.35 * (0.5 - 0.5 * (phase * std::f32::consts::TAU).cos());
                base.scale(pulse)
            } else {
                base
            }
        }
        _ => primary,
    }
}

/// Pure color computation for software dual-color keyboard effects.
/// Accepts kebab-case (`"dual-fade"`, `"dual-pulse"`, `"audio-reactive"`, `"battery-level"`)
/// and PascalCase aliases (`"DualFade"`, `"DualSplit"`, `"AudioPulse"`, `"Battery"`).
pub fn compute_dual_color(
    mode: &str,
    phase: f32,
    primary: RgbColor,
    secondary: RgbColor,
    battery_pct: u8,
    audio_peak: f32,
) -> RgbColor {
    let effect = match mode {
        "dual-fade" | "DualFade" => RgbEffect::DualFade,
        "dual-pulse" | "DualPulse" | "DualSplit" => RgbEffect::DualPulse,
        "audio-reactive" | "AudioReactive" | "AudioPulse" => RgbEffect::AudioReactive,
        "battery-level" | "BatteryLevel" | "Battery" => RgbEffect::BatteryLevel,
        _ => RgbEffect::Static,
    };
    compute_dual_color_for_effect(
        effect,
        phase,
        primary,
        secondary,
        battery_pct,
        false,
        audio_peak,
    )
}

#[derive(Debug, Clone)]
struct DualAnimState {
    active: bool,
    effect: RgbEffect,
    color1: RgbColor,
    color2: RgbColor,
    speed: RgbSpeed,
    brightness_pct: u8,
}

impl Default for DualAnimState {
    fn default() -> Self {
        Self {
            active: false,
            effect: RgbEffect::Static,
            color1: RgbColor::default(),
            color2: RgbColor::new(0, 229, 255),
            speed: RgbSpeed::Normal,
            brightness_pct: 100,
        }
    }
}

/// Zero-idle-CPU background animator for Dual-Color software effects on 1-zone ASUS TUF keyboards.
/// Uses a generation counter and `io_gate` so `stop()` guarantees no stale frame can arrive after
/// it returns.
#[derive(Clone)]
pub struct DualEffectEngine {
    shared: Arc<(Mutex<DualAnimState>, Condvar)>,
    generation: Arc<AtomicU64>,
    io_gate: Arc<Mutex<()>>,
}

impl DualEffectEngine {
    pub fn start() -> Self {
        let shared = Arc::new((Mutex::new(DualAnimState::default()), Condvar::new()));
        let generation = Arc::new(AtomicU64::new(0));
        let io_gate = Arc::new(Mutex::new(()));

        let worker = Arc::clone(&shared);
        let worker_gen = Arc::clone(&generation);
        let worker_gate = Arc::clone(&io_gate);

        if let Err(e) = thread::Builder::new()
            .name("dual-effect-engine".into())
            .spawn(move || {
                let tuf = AsusTufController::new();
                let start = Instant::now();
                let mut last_sent: Option<RgbColor> = None;
                let mut last_gen: Option<u64> = None;
                let mut audio_meter: Option<AudioPeakMeter> = None;
                let mut last_warn_at: Option<Instant> = None;

                loop {
                    let (lock, cvar) = &*worker;
                    let (snap, my_gen) = {
                        let mut guard = lock_unpoisoned(lock);
                        while !guard.active {
                            last_sent = None;
                            last_gen = None;
                            // Drop cached COM meter while idle so zero audio resources are held.
                            audio_meter = None;
                            guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                        }
                        (guard.clone(), worker_gen.load(Ordering::Acquire))
                    };

                    if last_gen != Some(my_gen) {
                        last_sent = None;
                        last_gen = Some(my_gen);
                    }

                    let (hw_level, scale) = compute_hybrid_brightness(snap.brightness_pct);
                    if hw_level == 0 {
                        let (lock, cvar) = &*worker;
                        let guard = lock_unpoisoned(lock);
                        if guard.active && worker_gen.load(Ordering::Acquire) == my_gen {
                            let _ = cvar.wait_timeout(guard, Duration::from_millis(120));
                        }
                        continue;
                    }

                    let elapsed = start.elapsed().as_secs_f32();
                    let period = snap.speed.cycle_seconds().max(0.5);
                    let phase = (elapsed % period) / period;

                    let (audio_peak, batt_pct, batt_plugged) = match snap.effect {
                        RgbEffect::AudioReactive => {
                            let peak = audio_meter
                                .get_or_insert_with(AudioPeakMeter::new)
                                .sample_peak();
                            (peak, 100, true)
                        }
                        RgbEffect::BatteryLevel => {
                            let (pct, plugged) = get_laptop_battery_status();
                            (0.0, pct, plugged)
                        }
                        _ => (0.0, 100, true),
                    };

                    let raw_color = compute_dual_color_for_effect(
                        snap.effect,
                        phase,
                        snap.color1,
                        snap.color2,
                        batt_pct,
                        batt_plugged,
                        audio_peak,
                    );
                    let next_color = raw_color.scale(scale);

                    if worker_gen.load(Ordering::Acquire) == my_gen && last_sent != Some(next_color)
                    {
                        let _gate = lock_unpoisoned(&worker_gate);
                        if worker_gen.load(Ordering::Acquire) == my_gen
                            && last_sent != Some(next_color)
                        {
                            if let Err(e) =
                                tuf.set_rgb(RgbEffect::Static, next_color, RgbSpeed::Normal)
                            {
                                let should_warn = last_warn_at
                                    .map(|prev| prev.elapsed() >= Duration::from_secs(5))
                                    .unwrap_or(true);
                                if should_warn {
                                    log::warn!("DualEffectEngine set_rgb failed: {e}");
                                    last_warn_at = Some(Instant::now());
                                }
                            } else {
                                last_sent = Some(next_color);
                            }
                        }
                    }

                    let sleep_ms = match snap.effect {
                        RgbEffect::AudioReactive => 42,
                        RgbEffect::BatteryLevel => {
                            let pulsing = batt_pct <= 20 || (batt_plugged && batt_pct < 100);
                            if pulsing {
                                150
                            } else {
                                1500
                            }
                        }
                        _ => 70,
                    };
                    let (lock, cvar) = &*worker;
                    let guard = lock_unpoisoned(lock);
                    if guard.active && worker_gen.load(Ordering::Acquire) == my_gen {
                        let _ = cvar.wait_timeout(guard, Duration::from_millis(sleep_ms));
                    }
                }
            })
        {
            log::error!("Failed to spawn dual-effect-engine thread: {e}");
        }

        Self {
            shared,
            generation,
            io_gate,
        }
    }

    /// Stops any active software effect and waits for any in-flight hardware write to finish.
    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::Release);
        {
            let (lock, cvar) = &*self.shared;
            let mut guard = lock_unpoisoned(lock);
            guard.active = false;
            cvar.notify_all();
        }
        // Acquiring io_gate guarantees any in-flight worker `set_rgb` completes before `stop()` returns.
        let _gate = lock_unpoisoned(&self.io_gate);
    }

    pub fn run_dual(
        &self,
        effect: RgbEffect,
        color1: RgbColor,
        color2: RgbColor,
        speed: RgbSpeed,
        brightness_pct: u8,
    ) {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock_unpoisoned(lock);
        self.generation.fetch_add(1, Ordering::Release);
        guard.active = true;
        guard.effect = effect;
        guard.color1 = color1;
        guard.color2 = color2;
        guard.speed = speed;
        guard.brightness_pct = brightness_pct.min(100);
        cvar.notify_all();
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct HotkeyStatus {
    pub shortcut: String,
    pub registered: bool,
    pub error: Option<String>,
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub config_saver: ConfigSaver,
    pub dual_engine: DualEffectEngine,
    /// Serializes keyboard hardware writes + `DualEffectEngine` transitions across commands/hotkeys.
    /// Never hold `config` while acquiring this lock.
    pub keyboard_apply_lock: Arc<Mutex<()>>,
    /// Single combined battery state prevents ABBA deadlocks and torn snapshots.
    pub battery_summary: Arc<Mutex<BatterySummary>>,
    pub last_update_check: Mutex<Option<UpdateCheckResult>>,
    pub hotkey_status: Mutex<Vec<HotkeyStatus>>,
}

impl AppState {
    pub fn schedule_save(&self, cfg: AppConfig) {
        self.config_saver.schedule(cfg);
    }

    pub fn flush_config(&self) {
        self.config_saver.flush();
    }

    pub fn shutdown_config(&self) {
        self.config_saver.shutdown();
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct BatterySummary {
    pub headset: HeadsetBatteryInfo,
    pub mouse: MouseBatteryInfo,
}

#[derive(Debug, Serialize)]
pub struct HardwareOverview {
    pub app_version: String,
    pub system_model: DeviceModelInfo,
    pub autostart_enabled: bool,
    pub tuf_connected: bool,
    pub mouse_connected: bool,
    pub bloody_connected: bool,
    pub motospeed_connected: bool,
    pub motospeed_model: String,
    pub headset_name: Option<String>,
    pub headset_battery: HeadsetBatteryInfo,
    pub mouse_battery: MouseBatteryInfo,
    pub hotkey_status: Vec<HotkeyStatus>,
    pub preferred_headset_id: Option<String>,
    pub config: AppConfig,
}

#[derive(Debug, Clone, Serialize)]
pub struct DevicePresence {
    pub tuf_connected: bool,
    pub mouse_connected: bool,
    pub bloody_connected: bool,
    pub motospeed_connected: bool,
    pub motospeed_model: String,
    pub headset_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MouseStatusResponse {
    #[serde(flatten)]
    pub status: MouseStatus,
    #[serde(default)]
    pub from_cache: bool,
}

#[derive(Debug, Serialize)]
pub struct SyncResult {
    pub tuf_ok: bool,
    pub mouse_ok: bool,
    pub openrgb_count: usize,
    pub details: Vec<String>,
}

pub fn apply_keyboard_config(
    dual_engine: &DualEffectEngine,
    kb: &KeyboardConfig,
) -> Result<(), String> {
    let tuf = AsusTufController::new();
    if !tuf.is_connected() {
        // Gracefully no-op on non-ASUS PCs so profiles/color wheel still work for SYNC ALL & OpenRGB
        dual_engine.stop();
        return Ok(());
    }
    let (hw_level, scale) = compute_hybrid_brightness(kb.brightness);
    tuf.set_brightness(hw_level)?;
    if hw_level == 0 {
        dual_engine.stop();
        return Ok(());
    }
    if kb.effect.is_software_dual() {
        dual_engine.run_dual(kb.effect, kb.color, kb.color2, kb.speed, kb.brightness);
        Ok(())
    } else {
        dual_engine.stop();
        let scaled = kb.color.scale(scale);
        tuf.set_rgb(kb.effect, scaled, kb.speed)
    }
}

/// Applies a keyboard configuration while serialized under `state.keyboard_apply_lock`.
/// Callers must NOT hold `state.config` when invoking this function.
pub fn apply_keyboard_config_serialized(
    state: &AppState,
    kb: &KeyboardConfig,
) -> Result<(), String> {
    let _kb_guard = lock_unpoisoned(&state.keyboard_apply_lock);
    apply_keyboard_config(&state.dual_engine, kb)
}

fn prepare_keyboard_brightness(state: &AppState, pct: u8) -> (u8, KeyboardConfig, AppConfig) {
    let clamped = pct.min(100);
    let mut cfg = lock_unpoisoned(&state.config);
    cfg.keyboard.brightness = clamped;
    let idx = cfg.active_profile;
    if idx < cfg.profiles.len() {
        cfg.profiles[idx].brightness = clamped;
    }
    if clamped > 0 {
        cfg.last_nonzero_brightness = clamped;
    }
    (clamped, cfg.keyboard.clone(), cfg.clone())
}

/// Shared keyboard brightness setter used by hotkeys, tray menu, and IPC command.
pub fn set_keyboard_brightness_shared(state: &AppState, pct: u8) -> Result<u8, String> {
    let (clamped, kb, cfg_snapshot) = prepare_keyboard_brightness(state, pct);
    state.schedule_save(cfg_snapshot);
    apply_keyboard_config_serialized(state, &kb)?;
    Ok(clamped)
}

/// Shared keyboard backlight toggle (restores `last_nonzero_brightness` clamped to `10..=100`).
pub fn toggle_keyboard_backlight_shared(state: &AppState) -> Result<u8, String> {
    let (cur, last_nonzero) = {
        let cfg = lock_unpoisoned(&state.config);
        (cfg.keyboard.brightness, cfg.last_nonzero_brightness)
    };
    let target = if cur > 0 {
        0
    } else {
        last_nonzero.clamp(10, 100)
    };
    set_keyboard_brightness_shared(state, target)
}

/// Shared keyboard brightness stepper (`delta` added and clamped to `0..=100`).
pub fn step_keyboard_brightness_shared(state: &AppState, delta: i16) -> Result<u8, String> {
    let cur = lock_unpoisoned(&state.config).keyboard.brightness;
    let next = (cur as i16 + delta).clamp(0, 100) as u8;
    set_keyboard_brightness_shared(state, next)
}

fn validate_and_quantize_dpi(mut config: MouseDpiConfig) -> Result<MouseDpiConfig, String> {
    if config.stages.is_empty() || config.stages.len() > 8 {
        return Err("Mouse DPI config must contain between 1 and 8 stages".into());
    }
    for st in &mut config.stages {
        if st.dpi < 50 || st.dpi > 26000 {
            return Err(format!(
                "Invalid DPI {} for stage {} (must be 50..=26000)",
                st.dpi, st.stage
            ));
        }
        st.dpi = quantize_dpi(st.dpi);
    }
    config.profile = config.profile.clamp(1, 5);
    config.lift_off_distance = config.lift_off_distance.min(2);
    if (config.current_stage as usize) >= config.stages.len() {
        config.current_stage = (config.stages.len() - 1) as u8;
    }
    Ok(config)
}

fn validate_preset(
    mut preset: ColorPreset,
    existing: &[ColorPreset],
) -> Result<ColorPreset, String> {
    let name = preset.name.trim();
    if name.is_empty() {
        return Err("Preset name cannot be empty".into());
    }
    if name.chars().count() > MAX_PRESET_NAME_LEN {
        return Err(format!(
            "Preset name is too long (max {MAX_PRESET_NAME_LEN} characters)"
        ));
    }
    let already_exists = existing.iter().any(|p| p.name == name);
    if !already_exists && existing.len() >= MAX_PRESETS {
        return Err(format!("Maximum number of presets ({MAX_PRESETS}) reached"));
    }
    preset.name = name.to_string();
    Ok(preset)
}

fn localized_low_battery_test_copy(language: &str, threshold: u8) -> (&'static str, String) {
    match Language::from_str_lossy(language) {
        Language::En => (
            "DeviceHUB — Low Headset Battery",
            format!("Test notification: headset battery is below {threshold}%. Please charge it!"),
        ),
        Language::Ru => (
            "DeviceHUB — Низкий заряд гарнитуры",
            format!("Тестовое уведомление: заряд гарнитуры ниже {threshold}%. Подключите зарядку!"),
        ),
        Language::Uk => (
            "DeviceHUB — Низький заряд гарнітури",
            format!("Тестове сповіщення: заряд гарнітури нижче {threshold}%. Підключіть зарядку!"),
        ),
    }
}

/// Non-blocking async overview (runs hardware checks off the UI thread so UI never freezes).
#[tauri::command]
pub async fn get_overview(state: State<'_, AppState>) -> Result<HardwareOverview, String> {
    let cfg = lock_unpoisoned(&state.config).clone();
    let batt = lock_unpoisoned(&state.battery_summary).clone();
    let hotkey_status = lock_unpoisoned(&state.hotkey_status).clone();
    let preferred_headset_id = cfg.preferred_headset_id.clone();
    let pref_for_thread = preferred_headset_id.clone();

    let (
        tuf_connected,
        bloody_connected,
        motospeed_info,
        headset_name,
        autostart_enabled,
        system_model,
    ) = tauri::async_runtime::spawn_blocking(move || {
        let tuf = AsusTufController::new().is_connected();
        let bloody = BloodyController::new().is_connected();
        let motospeed = MotospeedController::new().detected_device_info();
        let hs = active_headset_name(pref_for_thread.as_deref());
        let auto = is_autostart_enabled();
        let model = detect_system_model();
        (tuf, bloody, motospeed, hs, auto, model)
    })
    .await
    .map_err(|e| e.to_string())?;

    let (motospeed_connected, motospeed_model) = match motospeed_info {
        Some((model, _)) => (true, model),
        None => (false, String::new()),
    };
    let mouse_connected = batt.mouse.connected;
    Ok(HardwareOverview {
        app_version: APP_VERSION.into(),
        system_model,
        autostart_enabled,
        tuf_connected,
        mouse_connected,
        bloody_connected,
        motospeed_connected,
        motospeed_model,
        headset_name,
        headset_battery: batt.headset,
        mouse_battery: batt.mouse,
        hotkey_status,
        preferred_headset_id,
        config: cfg,
    })
}

/// Lightweight presence check (no registry queries, no `IAudioEndpointVolume` activation).
#[tauri::command]
pub async fn get_presence(state: State<'_, AppState>) -> Result<DevicePresence, String> {
    let preferred = lock_unpoisoned(&state.config).preferred_headset_id.clone();
    let cached_mouse_connected = lock_unpoisoned(&state.battery_summary).mouse.connected;
    tauri::async_runtime::spawn_blocking(move || {
        let (motospeed_connected, motospeed_model) =
            match MotospeedController::new().detected_device_info() {
                Some((model, _)) => (true, model),
                None => (false, String::new()),
            };
        let mouse_connected = if cached_mouse_connected {
            true
        } else {
            AttackSharkController::new().is_connected()
        };
        DevicePresence {
            tuf_connected: AsusTufController::new().is_connected(),
            mouse_connected,
            bloody_connected: BloodyController::new().is_connected(),
            motospeed_connected,
            motospeed_model,
            headset_name: active_headset_name(preferred.as_deref()),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Opens the application logs folder in Windows Explorer.
#[tauri::command]
pub async fn open_logs_folder() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = crate::logging::logs_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed to create logs directory {}: {e}", dir.display()))?;
        #[cfg(windows)]
        {
            std::process::Command::new(crate::backends::system::windows_explorer_path())
                .arg(&dir)
                .spawn()
                .map_err(|e| format!("Failed to open logs folder: {e}"))?;
        }
        #[cfg(not(windows))]
        {
            let _ = dir;
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_tuf_rgb(
    state: State<'_, AppState>,
    color: RgbColor,
    color2: Option<RgbColor>,
    effect: RgbEffect,
    speed: RgbSpeed,
) -> Result<(), String> {
    let (kb, cfg_snapshot) = {
        let mut cfg = lock_unpoisoned(&state.config);
        let c2 = color2.unwrap_or(cfg.keyboard.color2);
        cfg.keyboard.color = color;
        cfg.keyboard.color2 = c2;
        cfg.keyboard.effect = effect;
        cfg.keyboard.speed = speed;
        let idx = cfg.active_profile;
        if idx < cfg.profiles.len() {
            cfg.profiles[idx] = cfg.keyboard.clone();
        }
        (cfg.keyboard.clone(), cfg.clone())
    };
    state.schedule_save(cfg_snapshot);

    let engine = state.dual_engine.clone();
    let kb_lock = Arc::clone(&state.keyboard_apply_lock);
    tauri::async_runtime::spawn_blocking(move || {
        let _kb_guard = lock_unpoisoned(&kb_lock);
        apply_keyboard_config(&engine, &kb)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_tuf_brightness(state: State<'_, AppState>, level: u8) -> Result<u8, String> {
    let (clamped, kb, cfg_snapshot) = prepare_keyboard_brightness(&state, level);
    state.schedule_save(cfg_snapshot);

    let engine = state.dual_engine.clone();
    let kb_lock = Arc::clone(&state.keyboard_apply_lock);
    tauri::async_runtime::spawn_blocking(move || {
        let _kb_guard = lock_unpoisoned(&kb_lock);
        apply_keyboard_config(&engine, &kb)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(clamped)
}

#[tauri::command]
pub async fn set_tuf_power_flags(
    state: State<'_, AppState>,
    flags: TufPowerFlags,
) -> Result<(), String> {
    let flags_hw = flags.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let tuf = AsusTufController::new();
        if tuf.is_connected() {
            tuf.set_power_flags(&flags_hw)?;
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.keyboard.power = flags;
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(())
}

#[tauri::command]
pub async fn select_profile(
    state: State<'_, AppState>,
    index: usize,
) -> Result<KeyboardConfig, String> {
    let kb = {
        let cfg = lock_unpoisoned(&state.config);
        if index >= cfg.profiles.len() {
            return Err("Invalid profile index".into());
        }
        cfg.profiles[index].clone()
    };

    let kb_hw = kb.clone();
    let engine = state.dual_engine.clone();
    let kb_lock = Arc::clone(&state.keyboard_apply_lock);
    tauri::async_runtime::spawn_blocking(move || {
        let _kb_guard = lock_unpoisoned(&kb_lock);
        apply_keyboard_config(&engine, &kb_hw)
    })
    .await
    .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        if index < cfg.profiles.len() {
            cfg.active_profile = index;
            cfg.keyboard = kb.clone();
        }
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(kb)
}

#[tauri::command]
pub async fn save_preset(
    state: State<'_, AppState>,
    preset: ColorPreset,
) -> Result<Vec<ColorPreset>, String> {
    let (presets, cfg_snapshot) = {
        let mut cfg = lock_unpoisoned(&state.config);
        let validated = validate_preset(preset, &cfg.presets)?;
        if let Some(existing) = cfg.presets.iter_mut().find(|p| p.name == validated.name) {
            *existing = validated;
        } else {
            cfg.presets.push(validated);
        }
        (cfg.presets.clone(), cfg.clone())
    };
    state.schedule_save(cfg_snapshot);
    Ok(presets)
}

#[tauri::command]
pub async fn delete_preset(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<ColorPreset>, String> {
    let (presets, cfg_snapshot) = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.presets.retain(|p| p.name != name);
        (cfg.presets.clone(), cfg.clone())
    };
    state.schedule_save(cfg_snapshot);
    Ok(presets)
}

#[tauri::command]
pub async fn get_mouse_status(
    state: State<'_, AppState>,
    refresh: Option<bool>,
) -> Result<MouseStatusResponse, String> {
    let cached_batt = lock_unpoisoned(&state.battery_summary).mouse.clone();
    let saved = lock_unpoisoned(&state.config).mouse.clone();
    let do_refresh = refresh.unwrap_or(false);

    if do_refresh {
        let live_opt = tauri::async_runtime::spawn_blocking(move || {
            let ctrl = AttackSharkController::new();
            if !ctrl.is_connected() {
                return None;
            }
            let st = ctrl.read_status();
            if st.connected {
                Some(st)
            } else {
                None
            }
        })
        .await
        .map_err(|e| e.to_string())?;

        if let Some(mut live) = live_opt {
            if live.battery_percent.is_none() {
                live.battery_percent = cached_batt.percent;
                live.battery_state = cached_batt.state;
            } else {
                let mut bg = lock_unpoisoned(&state.battery_summary);
                bg.mouse.connected = true;
                bg.mouse.percent = live.battery_percent;
                bg.mouse.state = live.battery_state.clone();
            }
            let cfg_snapshot = {
                let mut cfg = lock_unpoisoned(&state.config);
                cfg.mouse.polling_rate_hz = live.polling_rate_hz;
                cfg.mouse.dpi = live.dpi.clone();
                cfg.mouse.lighting = live.lighting.clone();
                cfg.clone()
            };
            state.schedule_save(cfg_snapshot);
            return Ok(MouseStatusResponse {
                status: live,
                from_cache: false,
            });
        }

        log::warn!(
            "Mouse live refresh failed or device disconnected; falling back to saved config"
        );
    }

    let (connected, conn_mode, model) = tauri::async_runtime::spawn_blocking(move || {
        let ctrl = AttackSharkController::new();
        let conn = ctrl.is_connected();
        let model = ctrl.device_name();
        let mode = if conn {
            "2.4GHz / USB".to_string()
        } else {
            "Disconnected".to_string()
        };
        (conn, mode, model)
    })
    .await
    .map_err(|e| e.to_string())?;

    Ok(MouseStatusResponse {
        status: MouseStatus {
            connected,
            model,
            connection_mode: conn_mode,
            polling_rate_hz: saved.polling_rate_hz,
            battery_percent: cached_batt.percent,
            battery_state: cached_batt.state,
            dpi: saved.dpi,
            lighting: saved.lighting,
        },
        from_cache: true,
    })
}

#[tauri::command]
pub async fn apply_mouse_dpi(
    state: State<'_, AppState>,
    config: MouseDpiConfig,
) -> Result<MouseDpiConfig, String> {
    let applied = validate_and_quantize_dpi(config)?;
    let hw_cfg = applied.clone();
    tauri::async_runtime::spawn_blocking(move || AttackSharkController::new().apply_dpi(&hw_cfg))
        .await
        .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.mouse.dpi = applied.clone();
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(applied)
}

/// Resolves the effective hardware lighting command for an Attack Shark mouse.
/// When the user selects `"battery"` sync mode, maps the live mouse battery percentage
/// (falling back to the system battery percentage when unavailable) to the color gradient
/// and uses `"breathing"` at critical charge (`<= 20%`).
pub fn resolve_mouse_hardware_lighting(
    cfg: &MouseLightingConfig,
    mouse_battery_pct: Option<u8>,
    system_battery_pct: u8,
) -> MouseLightingConfig {
    if cfg.mode.eq_ignore_ascii_case("battery") {
        let pct = mouse_battery_pct.unwrap_or(system_battery_pct).min(100);
        let mut resolved = cfg.clone();
        resolved.color = battery_percent_to_color(pct);
        resolved.mode = if pct <= 20 { "breathing" } else { "steady" }.to_string();
        resolved
    } else {
        cfg.clone()
    }
}

/// Updates the Attack Shark mouse LED color/mode when battery sync mode is active.
pub fn sync_mouse_battery_led_if_enabled(state: &AppState, mouse_pct: u8) {
    let lighting = {
        let cfg = lock_unpoisoned(&state.config);
        if !cfg.mouse.lighting.mode.eq_ignore_ascii_case("battery") {
            return;
        }
        cfg.mouse.lighting.clone()
    };
    let hw_cfg = resolve_mouse_hardware_lighting(&lighting, Some(mouse_pct), mouse_pct);
    if let Err(e) = AttackSharkController::new().apply_lighting(&hw_cfg) {
        log::debug!("Failed to sync Attack Shark battery LED ({mouse_pct}%): {e}");
    }
}

#[tauri::command]
pub async fn apply_mouse_lighting(
    state: State<'_, AppState>,
    config: MouseLightingConfig,
) -> Result<(), String> {
    let mouse_battery_pct = lock_unpoisoned(&state.battery_summary).mouse.percent;
    let hw_input = config.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let system_pct =
            if hw_input.mode.eq_ignore_ascii_case("battery") && mouse_battery_pct.is_none() {
                get_laptop_battery_status().0
            } else {
                0
            };
        let hw_cfg = resolve_mouse_hardware_lighting(&hw_input, mouse_battery_pct, system_pct);
        AttackSharkController::new().apply_lighting(&hw_cfg)
    })
    .await
    .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.mouse.lighting = config;
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(())
}

#[tauri::command]
pub async fn apply_mouse_polling(
    state: State<'_, AppState>,
    profile: u8,
    hz: u16,
) -> Result<(), String> {
    let rate = PollingRate::try_from(hz)?;
    let validated_hz = rate.as_hz();

    tauri::async_runtime::spawn_blocking(move || {
        AttackSharkController::new().apply_polling_rate(profile, validated_hz)
    })
    .await
    .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.mouse.polling_rate_hz = validated_hz;
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(())
}

#[tauri::command]
pub async fn get_mouse_buttons(
    state: State<'_, AppState>,
    profile: u8,
    refresh: Option<bool>,
) -> Result<Vec<MouseButtonBinding>, String> {
    if refresh.unwrap_or(false) {
        let live_opt = tauri::async_runtime::spawn_blocking(move || {
            let ctrl = AttackSharkController::new();
            if !ctrl.is_connected() {
                return None;
            }
            Some(ctrl.read_buttons(profile))
        })
        .await
        .map_err(|e| e.to_string())?;

        if let Some(buttons) = live_opt {
            let cfg_snapshot = {
                let mut cfg = lock_unpoisoned(&state.config);
                cfg.mouse.buttons = buttons.clone();
                cfg.clone()
            };
            state.schedule_save(cfg_snapshot);
            return Ok(buttons);
        }

        log::warn!("Mouse button live refresh skipped (disconnected); using saved bindings");
    }

    Ok(lock_unpoisoned(&state.config).mouse.buttons.clone())
}

#[tauri::command]
pub async fn apply_mouse_buttons(
    state: State<'_, AppState>,
    profile: u8,
    bindings: Vec<MouseButtonBinding>,
) -> Result<(), String> {
    let hw_bindings = bindings.clone();
    tauri::async_runtime::spawn_blocking(move || {
        AttackSharkController::new().apply_buttons(profile, &hw_bindings)
    })
    .await
    .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.mouse.buttons = bindings;
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(())
}

#[tauri::command]
pub async fn get_bloody_status() -> Result<BloodyStatus, String> {
    tauri::async_runtime::spawn_blocking(move || BloodyController::new().read_status())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_bloody_brightness(level: u8) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || BloodyController::new().set_brightness(level))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_motospeed_status(state: State<'_, AppState>) -> Result<MotospeedStatus, String> {
    let config = lock_unpoisoned(&state.config).motospeed.clone();
    let info = tauri::async_runtime::spawn_blocking(move || {
        MotospeedController::new().detected_device_info()
    })
    .await
    .map_err(|e| e.to_string())?;

    let (connected, model_name, vid_pid) = match info {
        Some((name, id)) => (true, name, id),
        None => (false, String::new(), String::new()),
    };

    Ok(MotospeedStatus {
        connected,
        model_name,
        vid_pid,
        config,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn apply_motospeed_rgb(
    state: State<'_, AppState>,
    mode: String,
    r: u8,
    g: u8,
    b: u8,
    brightness: u8,
    speed: u8,
    direction: u8,
    random_color: bool,
) -> Result<MotospeedConfig, String> {
    motospeed_mode_to_byte(&mode)?;
    let applied = MotospeedConfig {
        mode,
        color: RgbColor::new(r, g, b),
        brightness: brightness.min(4),
        speed: speed.min(5),
        direction: direction.min(1),
        random_color,
    };

    let hw_cfg = applied.clone();
    tauri::async_runtime::spawn_blocking(move || {
        MotospeedController::new().apply_lighting(&hw_cfg)
    })
    .await
    .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.motospeed = applied.clone();
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(applied)
}

#[tauri::command]
pub async fn set_autostart(enabled: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || set_autostart_enabled(enabled))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn check_updates(state: State<'_, AppState>) -> Result<UpdateCheckResult, String> {
    let res = tauri::async_runtime::spawn_blocking(check_github_updates)
        .await
        .map_err(|e| e.to_string())?;
    *lock_unpoisoned(&state.last_update_check) = Some(res.clone());
    Ok(res)
}

#[tauri::command]
pub async fn install_ota_update(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let last_check = lock_unpoisoned(&state.last_update_check)
        .clone()
        .ok_or_else(|| "Please check for updates before installing an OTA update".to_string())?;

    let (download_url, sha256_url) = update_is_installable(&last_check)?;
    let download_url = download_url.to_string();
    let sha256_url = sha256_url.to_string();

    // Flush config and logs BEFORE spawning the replacement `--after-ota` process.
    state.flush_config();
    crate::logging::flush_logs();

    tauri::async_runtime::spawn_blocking(move || {
        download_and_install_update_verified(&download_url, Some(&sha256_url))
    })
    .await
    .map_err(|e| e.to_string())??;

    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn open_release_url(url: String) -> Result<(), String> {
    open_url_in_browser(&url)
}

#[tauri::command]
pub async fn list_audio_devices() -> Result<Vec<AudioDeviceInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || AudioController::new().list_devices())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_audio_volume(device_id: String, volume_percent: u8) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        AudioController::new().set_volume(&device_id, volume_percent)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_audio_mute(device_id: String, muted: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || AudioController::new().set_mute(&device_id, muted))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn scan_openrgb(
    state: State<'_, AppState>,
    host: String,
    port: u16,
) -> Result<OpenRgbStatus, String> {
    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.openrgb_host = host.clone();
        cfg.openrgb_port = port;
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    tauri::async_runtime::spawn_blocking(move || OpenRgbClient::scan(&host, port))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_openrgb_color(
    host: String,
    port: u16,
    device_index: u32,
    led_count: u32,
    color: RgbColor,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        OpenRgbClient::set_device_color(&host, port, device_index, led_count, color)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_openrgb_split_color(
    host: String,
    port: u16,
    device_index: u32,
    led_count: u32,
    color1: RgbColor,
    color2: RgbColor,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        OpenRgbClient::set_device_split_color(&host, port, device_index, led_count, color1, color2)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sync_all_rgb(
    state: State<'_, AppState>,
    color: RgbColor,
    color2: Option<RgbColor>,
    effect: RgbEffect,
) -> Result<SyncResult, String> {
    let (kb, host, port, saved_mouse_lighting, saved_motospeed, cfg_snapshot) = {
        let mut cfg = lock_unpoisoned(&state.config);
        let c2 = color2.unwrap_or(cfg.keyboard.color2);
        cfg.keyboard.color = color;
        cfg.keyboard.color2 = c2;
        cfg.keyboard.effect = effect;
        let idx = cfg.active_profile;
        if idx < cfg.profiles.len() {
            cfg.profiles[idx] = cfg.keyboard.clone();
        }
        (
            cfg.keyboard.clone(),
            cfg.openrgb_host.clone(),
            cfg.openrgb_port,
            cfg.mouse.lighting.clone(),
            cfg.motospeed.clone(),
            cfg.clone(),
        )
    };
    state.schedule_save(cfg_snapshot);

    let engine = state.dual_engine.clone();
    let kb_lock = Arc::clone(&state.keyboard_apply_lock);
    let (tuf_res, mouse_ok, updated_mouse_lighting, updated_motospeed, openrgb_count, mut details) =
        tauri::async_runtime::spawn_blocking(move || {
            let tuf_res = {
                let _kb_guard = lock_unpoisoned(&kb_lock);
                apply_keyboard_config(&engine, &kb)
            };

            let mut details = Vec::new();
            let mouse = AttackSharkController::new();
            let (batt_pct, batt_plugged) = get_laptop_battery_status();
            let batt_color = battery_percent_to_color(batt_pct);

            let (mouse_ok, updated_mouse_lighting) = if mouse.is_connected() {
                let mouse_label = mouse.device_name();
                let mode = match effect {
                    RgbEffect::Breathing | RgbEffect::DualPulse | RgbEffect::AudioReactive => {
                        "breathing"
                    }
                    RgbEffect::BatteryLevel => {
                        if batt_pct <= 20 || (batt_plugged && batt_pct < 100) {
                            "breathing"
                        } else {
                            "steady"
                        }
                    }
                    RgbEffect::ColorCycle | RgbEffect::DualFade => "neon",
                    RgbEffect::Strobe => "rainbow",
                    RgbEffect::Static => "steady",
                };
                let mouse_color = if effect == RgbEffect::BatteryLevel {
                    batt_color
                } else if effect.is_software_dual() {
                    kb.color2
                } else {
                    color
                };
                // Preserve profile, speed, brightness, sleep timers, and debounce settings.
                let mut mcfg = saved_mouse_lighting;
                mcfg.mode = mode.into();
                mcfg.color = mouse_color;
                match mouse.apply_lighting(&mcfg) {
                    Ok(()) => {
                        details.push(format!("{mouse_label}: synced"));
                        (true, Some(mcfg))
                    }
                    Err(e) => {
                        log::warn!("SYNC ALL failed for {mouse_label}: {e}");
                        details.push(format!("{mouse_label}: {e}"));
                        (false, None)
                    }
                }
            } else {
                (false, None)
            };

            let motospeed = MotospeedController::new();
            let updated_motospeed = if let Some((ms_label, _)) = motospeed.detected_device_info() {
                let ms_mode = match effect {
                    RgbEffect::Breathing | RgbEffect::DualPulse | RgbEffect::AudioReactive => {
                        "breathing"
                    }
                    RgbEffect::BatteryLevel => {
                        if batt_pct <= 20 || (batt_plugged && batt_pct < 100) {
                            "breathing"
                        } else {
                            "static"
                        }
                    }
                    RgbEffect::ColorCycle | RgbEffect::DualFade | RgbEffect::Strobe => "spectrum",
                    RgbEffect::Static => "static",
                };
                let ms_color = if effect == RgbEffect::BatteryLevel {
                    batt_color
                } else {
                    color
                };
                let mut mscfg = saved_motospeed;
                mscfg.mode = ms_mode.into();
                mscfg.color = ms_color;
                match motospeed.apply_lighting(&mscfg) {
                    Ok(()) => {
                        details.push(format!("{ms_label}: synced"));
                        Some(mscfg)
                    }
                    Err(e) => {
                        log::warn!("SYNC ALL failed for {ms_label}: {e}");
                        details.push(format!("{ms_label}: {e}"));
                        None
                    }
                }
            } else {
                None
            };

            let native_mode = match effect {
                RgbEffect::Breathing => "breathing",
                RgbEffect::ColorCycle => "cycle",
                _ => "static",
            };
            let native_color = if effect == RgbEffect::BatteryLevel {
                batt_color
            } else {
                color
            };
            details.extend(DriverRegistry::new().sync_all(native_color, native_mode));

            let openrgb_count = if effect == RgbEffect::BatteryLevel {
                match OpenRgbClient::sync_all_color(&host, port, batt_color) {
                    Ok(n) => {
                        if n > 0 {
                            details.push(format!(
                                "OpenRGB: battery-synced {n} device(s) ({batt_pct}%)"
                            ));
                        }
                        n
                    }
                    Err(e) => {
                        log::debug!("OpenRGB battery sync skipped: {e}");
                        0
                    }
                }
            } else if effect.is_software_dual() {
                let status = OpenRgbClient::scan(&host, port);
                if status.connected {
                    let mut n = 0;
                    for dev in &status.devices {
                        match OpenRgbClient::set_device_split_color_with_zones(
                            &host,
                            port,
                            dev.index,
                            dev.led_count,
                            &dev.zone_led_counts,
                            color,
                            kb.color2,
                        ) {
                            Ok(()) => n += 1,
                            Err(e) => log::warn!(
                                "OpenRGB split sync failed for device #{}: {e}",
                                dev.index
                            ),
                        }
                    }
                    if n > 0 {
                        details.push(format!("OpenRGB: split-synced {n} device(s)"));
                    }
                    n
                } else {
                    0
                }
            } else {
                match OpenRgbClient::sync_all_color(&host, port, color) {
                    Ok(n) => {
                        if n > 0 {
                            details.push(format!("OpenRGB: synced {n} device(s)"));
                        }
                        n
                    }
                    Err(e) => {
                        log::debug!("OpenRGB sync skipped: {e}");
                        0
                    }
                }
            };

            (
                tuf_res,
                mouse_ok,
                updated_mouse_lighting,
                updated_motospeed,
                openrgb_count,
                details,
            )
        })
        .await
        .map_err(|e| e.to_string())?;

    if updated_mouse_lighting.is_some() || updated_motospeed.is_some() {
        let cfg_snapshot = {
            let mut cfg = lock_unpoisoned(&state.config);
            if let Some(mcfg) = updated_mouse_lighting {
                cfg.mouse.lighting = mcfg;
            }
            if let Some(mscfg) = updated_motospeed {
                cfg.motospeed = mscfg;
            }
            cfg.clone()
        };
        state.schedule_save(cfg_snapshot);
    }

    let tuf_ok = match tuf_res {
        Ok(()) => {
            details.insert(0, "ASUS TUF: synced".into());
            true
        }
        Err(e) => {
            log::warn!("SYNC ALL failed for ASUS TUF: {e}");
            details.insert(0, format!("ASUS TUF: {e}"));
            false
        }
    };

    Ok(SyncResult {
        tuf_ok,
        mouse_ok,
        openrgb_count,
        details,
    })
}

#[tauri::command]
pub async fn get_headset_battery(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HeadsetBatteryInfo, String> {
    let preferred = lock_unpoisoned(&state.config).preferred_headset_id.clone();
    let fresh = tauri::async_runtime::spawn_blocking(move || {
        let active_headset = active_headset_name(preferred.as_deref());
        read_headset_battery(active_headset.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?;

    let summary = {
        let mut bg = lock_unpoisoned(&state.battery_summary);
        bg.headset = fresh.clone();
        bg.clone()
    };
    crate::update_tray_displays(&app, &summary.headset, &summary.mouse);
    if let Err(e) = app.emit("battery-summary-changed", &summary) {
        log::debug!("Failed to emit battery-summary-changed (headset refresh): {e}");
    }
    Ok(fresh)
}

#[tauri::command]
pub fn get_battery_summary(state: State<AppState>) -> BatterySummary {
    lock_unpoisoned(&state.battery_summary).clone()
}

#[tauri::command]
pub fn set_taskbar_widget_visible(
    app: AppHandle,
    state: State<AppState>,
    visible: bool,
) -> Result<(), String> {
    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.show_taskbar_widget = visible;
        cfg.clone()
    };
    let batt = lock_unpoisoned(&state.battery_summary).clone();
    state.schedule_save(cfg_snapshot);
    crate::update_tray_displays(&app, &batt.headset, &batt.mouse);
    Ok(())
}

#[tauri::command]
pub fn show_main_app(app: AppHandle) {
    crate::show_main_window(&app);
}

#[tauri::command]
pub async fn test_low_battery_notification(state: State<'_, AppState>) -> Result<(), String> {
    let (language, threshold) = {
        let cfg = lock_unpoisoned(&state.config);
        (cfg.language.clone(), cfg.headset_low_battery_threshold)
    };
    tauri::async_runtime::spawn_blocking(move || {
        let (title, body) = localized_low_battery_test_copy(&language, threshold);
        send_windows_notification(title, &body)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn update_app_preferences(
    app: AppHandle,
    state: State<'_, AppState>,
    minimize_to_tray: bool,
    restore_on_startup: bool,
    hide_disconnected: bool,
    headset_low_battery_notify: bool,
    headset_low_battery_threshold: u8,
    show_taskbar_widget: Option<bool>,
    taskbar_strip_enabled: Option<bool>,
    taskbar_strip_show_bt_extras: Option<bool>,
    taskbar_strip_show_laptop: Option<bool>,
    taskbar_strip_bg: Option<String>,
    reset_taskbar_strip_pos: Option<bool>,
    language: Option<String>,
    theme: Option<String>,
    preferred_headset_id: Option<String>,
    check_updates_on_startup: Option<bool>,
) -> Result<(), String> {
    let (cfg_snapshot, language_changed) = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.minimize_to_tray = minimize_to_tray;
        cfg.restore_on_startup = restore_on_startup;
        cfg.hide_disconnected = hide_disconnected;
        cfg.headset_low_battery_notify = headset_low_battery_notify;
        cfg.headset_low_battery_threshold = headset_low_battery_threshold.clamp(5, 50);
        if let Some(v) = show_taskbar_widget {
            cfg.show_taskbar_widget = v;
        }
        if let Some(v) = taskbar_strip_enabled {
            cfg.taskbar_strip_enabled = v;
        }
        if let Some(v) = taskbar_strip_show_bt_extras {
            cfg.taskbar_strip_show_bt_extras = v;
        }
        if let Some(v) = taskbar_strip_show_laptop {
            cfg.taskbar_strip_show_laptop = v;
        }
        if let Some(bg) = taskbar_strip_bg {
            cfg.taskbar_strip_bg = crate::taskbar_widget::StripBackground::from_str_lossy(&bg)
                .as_str()
                .to_string();
        }
        if reset_taskbar_strip_pos == Some(true) {
            cfg.taskbar_strip_pos = None;
        }
        let mut lang_changed = false;
        if let Some(lang) = language {
            let norm = Language::from_str_lossy(&lang).as_str().to_string();
            if cfg.language != norm {
                cfg.language = norm;
                lang_changed = true;
            }
        }
        if let Some(th) = theme {
            cfg.theme = Theme::from_str_lossy(&th).as_str().to_string();
        }
        if let Some(pref) = preferred_headset_id {
            let trimmed = pref.trim();
            cfg.preferred_headset_id = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        if let Some(v) = check_updates_on_startup {
            cfg.check_updates_on_startup = v;
        }
        (cfg.clone(), lang_changed)
    };
    let batt = lock_unpoisoned(&state.battery_summary).clone();
    state.schedule_save(cfg_snapshot);
    crate::update_tray_displays(&app, &batt.headset, &batt.mouse);
    crate::sync_taskbar_strip(&app);
    if language_changed {
        if let Err(e) = app.emit("preferences-updated", ()) {
            log::warn!("Failed to emit preferences-updated event: {e}");
        }
    }
    Ok(())
}

/// Reads native Windows pointer, acceleration, wheel scroll, and double-click settings
/// for any connected mouse.
#[tauri::command]
pub async fn get_windows_mouse_settings() -> Result<WindowsMouseSettings, String> {
    tauri::async_runtime::spawn_blocking(win_mouse::read_windows_mouse_settings)
        .await
        .map_err(|e| e.to_string())?
}

/// Applies native Windows pointer, acceleration, wheel scroll, and double-click settings
/// immediately and returns the verified state read back from Win32.
#[tauri::command]
pub async fn apply_windows_mouse_settings(
    pointer_speed: u8,
    enhance_pointer_precision: bool,
    wheel_scroll_lines: u32,
    double_click_ms: u32,
) -> Result<WindowsMouseSettings, String> {
    tauri::async_runtime::spawn_blocking(move || {
        win_mouse::apply_windows_mouse_settings(
            pointer_speed,
            enhance_pointer_precision,
            wheel_scroll_lines,
            double_click_ms,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Scans connected peripherals supported by the modular native RGB driver registry.
#[tauri::command]
pub async fn scan_native_rgb_devices() -> Result<Vec<NativeRgbDevice>, String> {
    tauri::async_runtime::spawn_blocking(|| DriverRegistry::new().scan_all())
        .await
        .map_err(|e| e.to_string())
}

/// Applies RGB lighting to a single device via the modular native RGB driver registry.
#[tauri::command]
pub async fn apply_native_rgb(
    device_id: String,
    mode: String,
    r: u8,
    g: u8,
    b: u8,
    brightness: u8,
    speed: u8,
) -> Result<(), String> {
    let req = NativeRgbRequest {
        mode,
        color: RgbColor::new(r, g, b),
        brightness: brightness.min(100),
        speed: speed.clamp(1, 5),
    };
    tauri::async_runtime::spawn_blocking(move || DriverRegistry::new().apply(&device_id, &req))
        .await
        .map_err(|e| e.to_string())?
}

/// Scans connected ACPI and USB HID peripherals with support tier metadata.
#[tauri::command]
pub async fn scan_connected_peripherals() -> Result<Vec<ConnectedPeripheral>, String> {
    tauri::async_runtime::spawn_blocking(win_mouse::scan_connected_peripherals)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hybrid_brightness_boundaries() {
        assert_eq!(compute_hybrid_brightness(0), (0, 0.0));
        let (hw15, sc15) = compute_hybrid_brightness(15);
        assert_eq!(hw15, 1);
        assert!(sc15 > 0.4 && sc15 < 0.5);
        let (hw50, sc50) = compute_hybrid_brightness(50);
        assert_eq!(hw50, 2);
        assert!(sc50 > 0.7 && sc50 < 0.8);
        assert_eq!(compute_hybrid_brightness(100), (3, 1.0));
    }

    #[test]
    fn compute_dual_color_dual_fade_phases() {
        let p = RgbColor::new(255, 0, 0);
        let s = RgbColor::new(0, 0, 255);

        assert_eq!(compute_dual_color("DualFade", 0.0, p, s, 100, 0.0), p);
        assert_eq!(compute_dual_color("dual-fade", 0.5, p, s, 100, 0.0), s);
        assert_eq!(compute_dual_color("DualFade", 1.0, p, s, 100, 0.0), p);

        let q1 = compute_dual_color("DualFade", 0.25, p, s, 100, 0.0);
        let q3 = compute_dual_color("DualFade", 0.75, p, s, 100, 0.0);
        assert_eq!(q1, q3);
        assert!(q1.r >= 127 && q1.r <= 128);
        assert!(q1.b >= 127 && q1.b <= 128);
        assert_eq!(q1.g, 0);
    }

    #[test]
    fn compute_dual_color_dual_pulse_and_split_phases() {
        let p = RgbColor::new(200, 0, 0);
        let s = RgbColor::new(0, 0, 200);

        // Phase 0.0 -> floor 0.08 * primary
        let c0 = compute_dual_color("DualPulse", 0.0, p, s, 100, 0.0);
        assert_eq!(c0, p.scale(0.08));

        // Phase 0.25 -> peak primary
        let c25 = compute_dual_color("DualSplit", 0.25, p, s, 100, 0.0);
        assert_eq!(c25, p);

        // Phase 0.5 -> floor 0.08 * secondary
        let c50 = compute_dual_color("dual-pulse", 0.5, p, s, 100, 0.0);
        assert_eq!(c50, s.scale(0.08));

        // Phase 0.75 -> peak secondary
        let c75 = compute_dual_color("DualPulse", 0.75, p, s, 100, 0.0);
        assert_eq!(c75, s);

        // Phase 1.0 wraps to 0.0
        assert_eq!(compute_dual_color("DualPulse", 1.0, p, s, 100, 0.0), c0);
    }

    #[test]
    fn compute_dual_color_audio_peak_clamping() {
        let p = RgbColor::new(100, 0, 255);
        let s = RgbColor::new(0, 255, 100);

        let silent = compute_dual_color("AudioPulse", 0.0, p, s, 100, 0.0);
        let neg = compute_dual_color("audio-reactive", 0.0, p, s, 100, -5.0);
        assert_eq!(silent, neg);
        assert_eq!(silent, p.scale(0.22));

        let loud = compute_dual_color("AudioPulse", 0.0, p, s, 100, 1.0);
        let over = compute_dual_color("AudioPulse", 0.0, p, s, 100, 99.0);
        assert_eq!(loud, over);
        assert_eq!(loud, s);

        let mid = compute_dual_color("AudioPulse", 0.0, p, s, 100, 0.3);
        assert!(mid.g > silent.g && mid.g < loud.g);
    }

    #[test]
    fn compute_dual_color_battery_levels_and_charging() {
        let p = RgbColor::new(1, 2, 3);
        let s = RgbColor::new(4, 5, 6);

        // Low battery discharging pulses between 0.25 and 1.0 of critical red
        let low_min = compute_dual_color("Battery", 0.0, p, s, 15, 0.0);
        let low_max = compute_dual_color("Battery", 0.5, p, s, 15, 0.0);
        let red = battery_percent_to_color(15);
        assert_eq!(low_min, red.scale(0.25));
        assert_eq!(low_max, red);

        // Full battery stays steady green
        let full = compute_dual_color("battery-level", 0.0, p, s, 100, 0.0);
        assert_eq!(full, battery_percent_to_color(100));
        assert_eq!(
            compute_dual_color("battery-level", 0.5, p, s, 100, 0.0),
            full
        );

        // Charging below 100% gently pulses between 0.65 and 1.0
        let chg_min =
            compute_dual_color_for_effect(RgbEffect::BatteryLevel, 0.0, p, s, 60, true, 0.0);
        let chg_max =
            compute_dual_color_for_effect(RgbEffect::BatteryLevel, 0.5, p, s, 60, true, 0.0);
        let base60 = battery_percent_to_color(60);
        assert_eq!(chg_min, base60.scale(0.65));
        assert_eq!(chg_max, base60);
    }

    #[test]
    fn validate_and_quantize_dpi_rules() {
        let mut cfg = MouseDpiConfig::default();
        cfg.stages[0].dpi = 825; // quantizes to 800 on PAW3311 table
        cfg.stages[1].dpi = 10050; // quantizes to 10000
        cfg.current_stage = 99;
        cfg.profile = 9;
        cfg.lift_off_distance = 5;

        let out = validate_and_quantize_dpi(cfg).expect("valid config");
        assert_eq!(out.stages[0].dpi, 800);
        assert_eq!(out.stages[1].dpi, 10000);
        assert_eq!(out.current_stage, 5);
        assert_eq!(out.profile, 5);
        assert_eq!(out.lift_off_distance, 2);

        let mut empty = MouseDpiConfig::default();
        empty.stages.clear();
        assert!(validate_and_quantize_dpi(empty).is_err());

        let mut too_low = MouseDpiConfig::default();
        too_low.stages[0].dpi = 10;
        assert!(validate_and_quantize_dpi(too_low).is_err());

        let mut too_high = MouseDpiConfig::default();
        too_high.stages[0].dpi = 30000;
        assert!(validate_and_quantize_dpi(too_high).is_err());
    }

    #[test]
    fn validate_preset_enforces_name_and_count_limits() {
        let existing = vec![ColorPreset::default()];
        let blank = ColorPreset {
            name: "   ".into(),
            ..Default::default()
        };
        assert!(validate_preset(blank, &existing).is_err());

        let too_long = ColorPreset {
            name: "a".repeat(MAX_PRESET_NAME_LEN + 1),
            ..Default::default()
        };
        assert!(validate_preset(too_long, &existing).is_err());

        let trimmed = ColorPreset {
            name: "  Cyber  ".into(),
            ..Default::default()
        };
        assert_eq!(validate_preset(trimmed, &existing).unwrap().name, "Cyber");

        let full: Vec<ColorPreset> = (0..MAX_PRESETS)
            .map(|i| ColorPreset {
                name: format!("P{i}"),
                ..Default::default()
            })
            .collect();
        let new_item = ColorPreset {
            name: "Overflow".into(),
            ..Default::default()
        };
        assert!(validate_preset(new_item, &full).is_err());
        let overwrite = ColorPreset {
            name: "P0".into(),
            ..Default::default()
        };
        assert!(validate_preset(overwrite, &full).is_ok());
    }

    #[test]
    fn resolve_mouse_hardware_lighting_maps_battery_mode_to_color_and_breathing() {
        let base = MouseLightingConfig {
            mode: "battery".into(),
            color: RgbColor::new(10, 20, 30),
            ..Default::default()
        };

        let full = resolve_mouse_hardware_lighting(&base, Some(100), 10);
        assert_eq!(full.mode, "steady");
        assert_eq!(full.color, battery_percent_to_color(100));

        let mid = resolve_mouse_hardware_lighting(&base, Some(65), 10);
        assert_eq!(mid.mode, "steady");
        assert_eq!(mid.color, battery_percent_to_color(65));

        let low = resolve_mouse_hardware_lighting(&base, Some(15), 90);
        assert_eq!(low.mode, "breathing");
        assert_eq!(low.color, battery_percent_to_color(15));

        let fallback_low = resolve_mouse_hardware_lighting(&base, None, 12);
        assert_eq!(fallback_low.mode, "breathing");
        assert_eq!(fallback_low.color, battery_percent_to_color(12));

        let fallback_high = resolve_mouse_hardware_lighting(&base, None, 80);
        assert_eq!(fallback_high.mode, "steady");
        assert_eq!(fallback_high.color, battery_percent_to_color(80));

        let clamped = resolve_mouse_hardware_lighting(&base, Some(150), 10);
        assert_eq!(clamped.mode, "steady");
        assert_eq!(clamped.color, battery_percent_to_color(100));

        let non_battery = MouseLightingConfig {
            mode: "rainbow".into(),
            color: RgbColor::new(11, 22, 33),
            ..Default::default()
        };
        let passthrough = resolve_mouse_hardware_lighting(&non_battery, Some(10), 10);
        assert_eq!(passthrough.mode, "rainbow");
        assert_eq!(passthrough.color, RgbColor::new(11, 22, 33));
    }
}
