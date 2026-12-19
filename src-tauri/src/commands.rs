use crate::backends::asus_tuf::AsusTufController;
use crate::backends::attack_shark::{
    AttackSharkController, MouseBatteryInfo, MouseButtonBinding, MouseDpiConfig,
    MouseLightingConfig, MouseStatus,
};
use crate::backends::audio::{AudioController, AudioDeviceInfo};
use crate::backends::battery::{
    read_headset_battery, send_windows_notification, HeadsetBatteryInfo,
};
use crate::backends::bloody::{BloodyController, BloodyStatus};
use crate::backends::openrgb::{OpenRgbClient, OpenRgbStatus};
use crate::backends::system::{
    battery_percent_to_color, check_github_updates, detect_system_model,
    download_and_schedule_ota, get_laptop_battery_status, is_autostart_enabled,
    open_url_in_browser, set_autostart_enabled, DeviceModelInfo, UpdateCheckResult, APP_VERSION,
};
use crate::config::{AppConfig, ColorPreset, KeyboardConfig, TufPowerFlags};
use crate::traits::{RgbColor, RgbController, RgbEffect, RgbSpeed};
use serde::Serialize;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};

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
pub struct DualEffectEngine {
    shared: Arc<(Mutex<DualAnimState>, Condvar)>,
}

impl DualEffectEngine {
    pub fn start() -> Self {
        let shared = Arc::new((Mutex::new(DualAnimState::default()), Condvar::new()));
        let worker = Arc::clone(&shared);

        thread::spawn(move || {
            let tuf = AsusTufController::new();
            let start = Instant::now();
            let mut last_sent: Option<RgbColor> = None;

            loop {
                let (lock, cvar) = &*worker;
                let snap = {
                    let mut guard = lock_unpoisoned(lock);
                    while !guard.active {
                        last_sent = None;
                        guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
                    }
                    guard.clone()
                };

                let (hw_level, scale) = compute_hybrid_brightness(snap.brightness_pct);
                if hw_level == 0 {
                    thread::sleep(Duration::from_millis(120));
                    continue;
                }

                let elapsed = start.elapsed().as_secs_f32();
                let period = snap.speed.cycle_seconds().max(0.5);
                let phase = (elapsed % period) / period;

                let raw_color = match snap.effect {
                    RgbEffect::DualFade => {
                        let t = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
                        RgbColor::lerp(snap.color1, snap.color2, t)
                    }
                    RgbEffect::DualPulse => {
                        if phase < 0.5 {
                            let p = phase * 2.0;
                            let intensity = (p * std::f32::consts::PI).sin().max(0.08);
                            snap.color1.scale(intensity)
                        } else {
                            let p = (phase - 0.5) * 2.0;
                            let intensity = (p * std::f32::consts::PI).sin().max(0.08);
                            snap.color2.scale(intensity)
                        }
                    }
                    RgbEffect::AudioReactive => {
                        // Live WASAPI system audio peak (0.0..1.0): blends Color 1 (quiet) -> Color 2 (beat)
                        let peak = AudioController::get_default_output_peak();
                        let boosted = (peak * 1.65).clamp(0.0, 1.0);
                        let mixed = RgbColor::lerp(snap.color1, snap.color2, boosted);
                        mixed.scale(0.22 + 0.78 * boosted)
                    }
                    RgbEffect::BatteryLevel => {
                        let (pct, plugged) = get_laptop_battery_status();
                        let base = battery_percent_to_color(pct);
                        if pct <= 20 && !plugged {
                            // Urgent pulse when laptop battery is critically low
                            let pulse = 0.25 + 0.75 * (0.5 - 0.5 * (phase * std::f32::consts::TAU).cos());
                            base.scale(pulse)
                        } else if plugged && pct < 100 {
                            // Gentle breathing glow while charging
                            let pulse = 0.65 + 0.35 * (0.5 - 0.5 * (phase * std::f32::consts::TAU).cos());
                            base.scale(pulse)
                        } else {
                            base
                        }
                    }
                    _ => snap.color1,
                };

                let next_color = raw_color.scale(scale);
                if last_sent != Some(next_color) {
                    let _ = tuf.set_rgb(RgbEffect::Static, next_color, RgbSpeed::Normal);
                    last_sent = Some(next_color);
                }

                let sleep_ms = match snap.effect {
                    RgbEffect::AudioReactive => 42,
                    RgbEffect::BatteryLevel => 150,
                    _ => 70,
                };
                thread::sleep(Duration::from_millis(sleep_ms));
            }
        });

        Self { shared }
    }

    pub fn stop(&self) {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock_unpoisoned(lock);
        guard.active = false;
        cvar.notify_all();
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
        guard.active = true;
        guard.effect = effect;
        guard.color1 = color1;
        guard.color2 = color2;
        guard.speed = speed;
        guard.brightness_pct = brightness_pct.min(100);
        cvar.notify_all();
    }
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub dual_engine: DualEffectEngine,
    /// Single combined battery state prevents ABBA deadlocks and torn snapshots.
    pub battery: Arc<Mutex<BatterySummary>>,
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
    pub headset_name: Option<String>,
    pub headset_battery: HeadsetBatteryInfo,
    pub mouse_battery: MouseBatteryInfo,
    pub config: AppConfig,
}

#[derive(Debug, Serialize)]
pub struct SyncResult {
    pub tuf_ok: bool,
    pub mouse_ok: bool,
    pub openrgb_count: usize,
    pub details: Vec<String>,
}

pub fn apply_keyboard_config(engine: &DualEffectEngine, kb: &KeyboardConfig) -> Result<(), String> {
    let tuf = AsusTufController::new();
    if !tuf.is_connected() {
        // Gracefully no-op on non-ASUS PCs so profiles/color wheel still work for SYNC ALL & OpenRGB
        engine.stop();
        return Ok(());
    }
    let (hw_level, scale) = compute_hybrid_brightness(kb.brightness);
    tuf.set_brightness(hw_level)?;
    if hw_level == 0 {
        engine.stop();
        return Ok(());
    }
    if kb.effect.is_software_dual() {
        engine.run_dual(kb.effect, kb.color, kb.color2, kb.speed, kb.brightness);
        Ok(())
    } else {
        engine.stop();
        let scaled = kb.color.scale(scale);
        tuf.set_rgb(kb.effect, scaled, kb.speed)
    }
}

/// Non-blocking async overview (runs hardware checks off the UI thread so UI never freezes).
#[tauri::command]
pub async fn get_overview(state: State<'_, AppState>) -> Result<HardwareOverview, String> {
    let cfg = lock_unpoisoned(&state.config).clone();
    let batt = lock_unpoisoned(&state.battery).clone();

    let (tuf_connected, bloody_connected, headset_name, autostart_enabled, system_model) =
        tauri::async_runtime::spawn_blocking(move || {
            let tuf = AsusTufController::new().is_connected();
            let bloody = BloodyController::new().is_connected();
            let hs = AudioController::new().list_devices().ok().and_then(|list| {
                list.into_iter()
                    .find(|d| d.kind == "output" && d.is_headset_match)
                    .map(|d| d.name)
            });
            let auto = is_autostart_enabled();
            let model = detect_system_model();
            (tuf, bloody, hs, auto, model)
        })
        .await
        .map_err(|e| e.to_string())?;

    let mouse_connected = batt.mouse.connected;
    Ok(HardwareOverview {
        app_version: APP_VERSION.into(),
        system_model,
        autostart_enabled,
        tuf_connected,
        mouse_connected,
        bloody_connected,
        headset_name,
        headset_battery: batt.headset,
        mouse_battery: batt.mouse,
        config: cfg,
    })
}

#[tauri::command]
pub fn set_tuf_rgb(
    state: State<AppState>,
    color: RgbColor,
    color2: Option<RgbColor>,
    effect: RgbEffect,
    speed: RgbSpeed,
) -> Result<(), String> {
    let kb = {
        let mut cfg = state.config.lock().unwrap();
        let c2 = color2.unwrap_or(cfg.keyboard.color2);
        cfg.keyboard.color = color;
        cfg.keyboard.color2 = c2;
        cfg.keyboard.effect = effect;
        cfg.keyboard.speed = speed;
        let idx = cfg.active_profile;
        if idx < cfg.profiles.len() {
            cfg.profiles[idx] = cfg.keyboard.clone();
        }
        let _ = cfg.save();
        cfg.keyboard.clone()
    };

    apply_keyboard_config(&state.dual_engine, &kb)
}

#[tauri::command]
pub fn set_tuf_brightness(state: State<AppState>, level: u8) -> Result<(), String> {
    let kb = {
        let mut cfg = state.config.lock().unwrap();
        cfg.keyboard.brightness = level.min(100);
        let idx = cfg.active_profile;
        if idx < cfg.profiles.len() {
            cfg.profiles[idx].brightness = cfg.keyboard.brightness;
        }
        let _ = cfg.save();
        cfg.keyboard.clone()
    };

    apply_keyboard_config(&state.dual_engine, &kb)
}

#[tauri::command]
pub fn set_tuf_power_flags(state: State<AppState>, flags: TufPowerFlags) -> Result<(), String> {
    let tuf = AsusTufController::new();
    if tuf.is_connected() {
        tuf.set_power_flags(&flags)?;
    }
    let mut cfg = state.config.lock().unwrap();
    cfg.keyboard.power = flags;
    let _ = cfg.save();
    Ok(())
}

#[tauri::command]
pub fn select_profile(state: State<AppState>, index: usize) -> Result<KeyboardConfig, String> {
    let kb = {
        let mut cfg = state.config.lock().unwrap();
        if index >= cfg.profiles.len() {
            return Err("Invalid profile index".into());
        }
        cfg.active_profile = index;
        cfg.keyboard = cfg.profiles[index].clone();
        let _ = cfg.save();
        cfg.keyboard.clone()
    };
    apply_keyboard_config(&state.dual_engine, &kb)?;
    Ok(kb)
}

#[tauri::command]
pub fn save_preset(state: State<AppState>, preset: ColorPreset) -> Result<Vec<ColorPreset>, String> {
    let mut cfg = state.config.lock().unwrap();
    if let Some(existing) = cfg.presets.iter_mut().find(|p| p.name == preset.name) {
        *existing = preset;
    } else {
        cfg.presets.push(preset);
    }
    cfg.save()?;
    Ok(cfg.presets.clone())
}

#[tauri::command]
pub fn delete_preset(state: State<AppState>, name: String) -> Result<Vec<ColorPreset>, String> {
    let mut cfg = state.config.lock().unwrap();
    cfg.presets.retain(|p| p.name != name);
    cfg.save()?;
    Ok(cfg.presets.clone())
}

#[tauri::command]
pub async fn get_mouse_status(state: State<'_, AppState>) -> Result<MouseStatus, String> {
    let cached_batt = lock_unpoisoned(&state.battery).mouse.clone();
    let saved = lock_unpoisoned(&state.config).mouse.clone();

    let (connected, conn_mode) = tauri::async_runtime::spawn_blocking(move || {
        let ctrl = AttackSharkController::new();
        let conn = ctrl.is_connected();
        (conn, if conn { "2.4GHz / USB".to_string() } else { "Disconnected".to_string() })
    })
    .await
    .map_err(|e| e.to_string())?;

    Ok(MouseStatus {
        connected,
        model: "Attack Shark".into(),
        connection_mode: conn_mode,
        polling_rate_hz: saved.polling_rate_hz,
        battery_percent: cached_batt.percent,
        battery_state: cached_batt.state,
        dpi: saved.dpi,
        lighting: saved.lighting,
    })
}

#[tauri::command]
pub async fn apply_mouse_dpi(
    state: State<'_, AppState>,
    config: MouseDpiConfig,
) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.mouse.dpi = config.clone();
        let _ = cfg.save();
    }
    tauri::async_runtime::spawn_blocking(move || AttackSharkController::new().apply_dpi(&config))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn apply_mouse_lighting(
    state: State<'_, AppState>,
    config: MouseLightingConfig,
) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.mouse.lighting = config.clone();
        let _ = cfg.save();
    }
    tauri::async_runtime::spawn_blocking(move || {
        AttackSharkController::new().apply_lighting(&config)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn apply_mouse_polling(
    state: State<'_, AppState>,
    profile: u8,
    hz: u16,
) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.mouse.polling_rate_hz = hz;
        let _ = cfg.save();
    }
    tauri::async_runtime::spawn_blocking(move || {
        AttackSharkController::new().apply_polling_rate(profile, hz)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_mouse_buttons(
    state: State<'_, AppState>,
    _profile: u8,
) -> Result<Vec<MouseButtonBinding>, String> {
    Ok(state.config.lock().unwrap().mouse.buttons.clone())
}

#[tauri::command]
pub async fn apply_mouse_buttons(
    state: State<'_, AppState>,
    profile: u8,
    bindings: Vec<MouseButtonBinding>,
) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.mouse.buttons = bindings.clone();
        let _ = cfg.save();
    }
    tauri::async_runtime::spawn_blocking(move || {
        AttackSharkController::new().apply_buttons(profile, &bindings)
    })
    .await
    .map_err(|e| e.to_string())?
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
pub async fn set_autostart(enabled: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || set_autostart_enabled(enabled))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn check_updates() -> Result<UpdateCheckResult, String> {
    tauri::async_runtime::spawn_blocking(check_github_updates)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_ota_update(app: AppHandle, download_url: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || download_and_schedule_ota(&download_url))
        .await
        .map_err(|e| e.to_string())??;
    // Exit cleanly so the detached OTA swapper replaces the exe and relaunches automatically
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
    tauri::async_runtime::spawn_blocking(move || {
        AudioController::new().set_mute(&device_id, muted)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn scan_openrgb(
    state: State<'_, AppState>,
    host: String,
    port: u16,
) -> Result<OpenRgbStatus, String> {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.openrgb_host = host.clone();
        cfg.openrgb_port = port;
        let _ = cfg.save();
    }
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
    let (kb, host, port) = {
        let mut cfg = state.config.lock().unwrap();
        let c2 = color2.unwrap_or(cfg.keyboard.color2);
        cfg.keyboard.color = color;
        cfg.keyboard.color2 = c2;
        cfg.keyboard.effect = effect;
        let _ = cfg.save();
        (cfg.keyboard.clone(), cfg.openrgb_host.clone(), cfg.openrgb_port)
    };

    let tuf_res = apply_keyboard_config(&state.dual_engine, &kb);

    let (mouse_ok, openrgb_count, mut details) =
        tauri::async_runtime::spawn_blocking(move || {
            let mut details = Vec::new();
            let mouse = AttackSharkController::new();
            let (batt_pct, batt_plugged) = get_laptop_battery_status();
            let batt_color = battery_percent_to_color(batt_pct);

            let mouse_ok = if mouse.is_connected() {
                let mode = match effect {
                    RgbEffect::Breathing | RgbEffect::DualPulse | RgbEffect::AudioReactive => "breathing",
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
                let mcfg = MouseLightingConfig {
                    mode: mode.into(),
                    color: mouse_color,
                    ..Default::default()
                };
                match mouse.apply_lighting(&mcfg) {
                    Ok(()) => {
                        details.push("Attack Shark X11: synced".into());
                        true
                    }
                    Err(e) => {
                        details.push(format!("Attack Shark X11: {e}"));
                        false
                    }
                }
            } else {
                false
            };

            let openrgb_count = if effect == RgbEffect::BatteryLevel {
                match OpenRgbClient::sync_all_color(&host, port, batt_color) {
                    Ok(n) => {
                        if n > 0 {
                            details.push(format!("OpenRGB: battery-synced {n} device(s) ({batt_pct}%)"));
                        }
                        n
                    }
                    Err(_) => 0,
                }
            } else if effect.is_software_dual() {
                let status = OpenRgbClient::scan(&host, port);
                if status.connected {
                    let mut n = 0;
                    for dev in &status.devices {
                        if OpenRgbClient::set_device_split_color(
                            &host,
                            port,
                            dev.index,
                            dev.led_count,
                            color,
                            kb.color2,
                        )
                        .is_ok()
                        {
                            n += 1;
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
                    Err(_) => 0,
                }
            };

            (mouse_ok, openrgb_count, details)
        })
        .await
        .map_err(|e| e.to_string())?;

    let tuf_ok = match tuf_res {
        Ok(()) => {
            details.insert(0, "ASUS TUF: synced".into());
            true
        }
        Err(e) => {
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
pub async fn get_headset_battery(state: State<'_, AppState>) -> Result<HeadsetBatteryInfo, String> {
    let fresh = tauri::async_runtime::spawn_blocking(move || {
        let active_headset = AudioController::new().list_devices().ok().and_then(|list| {
            list.into_iter()
                .find(|d| d.kind == "output" && d.is_headset_match)
                .map(|d| d.name)
        });
        read_headset_battery(active_headset.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?;

    lock_unpoisoned(&state.battery).headset = fresh.clone();
    Ok(fresh)
}

#[tauri::command]
pub fn get_battery_summary(state: State<AppState>) -> BatterySummary {
    lock_unpoisoned(&state.battery).clone()
}

#[tauri::command]
pub fn set_taskbar_widget_visible(
    app: AppHandle,
    state: State<AppState>,
    visible: bool,
) -> Result<(), String> {
    let (cfg_snapshot, batt) = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.show_taskbar_widget = visible;
        (cfg.clone(), lock_unpoisoned(&state.battery).clone())
    };
    let _ = cfg_snapshot.save();
    crate::update_tray_displays(&app, &batt.headset, &batt.mouse);
    Ok(())
}

#[tauri::command]
pub fn show_main_app(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[tauri::command]
pub fn test_low_battery_notification(state: State<AppState>) -> Result<(), String> {
    let threshold = state.config.lock().unwrap().headset_low_battery_threshold;
    send_windows_notification(
        "ASUSlightHub — Низький заряд гарнітури",
        &format!("Тестове сповіщення: заряд гарнітури нижче {threshold}%. Підключіть зарядку!"),
    )
}

#[tauri::command]
pub fn update_app_preferences(
    app: AppHandle,
    state: State<AppState>,
    minimize_to_tray: bool,
    restore_on_startup: bool,
    hide_disconnected: bool,
    headset_low_battery_notify: bool,
    headset_low_battery_threshold: u8,
    show_taskbar_widget: Option<bool>,
    language: Option<String>,
    theme: Option<String>,
) -> Result<(), String> {
    let (cfg_snapshot, batt) = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.minimize_to_tray = minimize_to_tray;
        cfg.restore_on_startup = restore_on_startup;
        cfg.hide_disconnected = hide_disconnected;
        cfg.headset_low_battery_notify = headset_low_battery_notify;
        cfg.headset_low_battery_threshold = headset_low_battery_threshold.clamp(5, 50);
        if let Some(v) = show_taskbar_widget {
            cfg.show_taskbar_widget = v;
        }
        if let Some(lang) = language {
            cfg.language = lang;
        }
        if let Some(th) = theme {
            cfg.theme = th;
        }
        (cfg.clone(), lock_unpoisoned(&state.battery).clone())
    };
    cfg_snapshot.save()?;
    crate::update_tray_displays(&app, &batt.headset, &batt.mouse);
    Ok(())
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
}
