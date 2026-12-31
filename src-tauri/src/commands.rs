use crate::backends::asus_tuf::AsusTufController;
use crate::backends::attack_shark::{
    quantize_dpi, AttackSharkController, MouseBatteryInfo, MouseButtonBinding, MouseDpiConfig,
    MouseLightingConfig, MouseStatus,
};
use crate::backends::audio::{
    active_headset_name, cycle_default_audio_output as audio_cycle_default_output,
    is_default_mic_muted, list_audio_app_sessions as audio_list_app_sessions,
    set_audio_app_mute as audio_set_app_mute, set_audio_app_volume as audio_set_app_volume,
    set_default_audio_output as audio_set_default_output, toggle_default_mic_mute, AudioAppSession,
    AudioController, AudioDeviceInfo, AudioPeakMeter,
};
use crate::backends::battery::{
    read_headset_battery, send_windows_notification, HeadsetBatteryInfo,
};
use crate::backends::bloody::{BloodyController, BloodyStatus};
use crate::backends::game_mode::{
    get_game_mode_status as gm_get_status, set_power_plan as gm_set_power_plan,
    set_sticky_filter_hotkeys_disabled as gm_set_sticky_filter_hotkeys_disabled, GameModeStatus,
};
use crate::backends::gamepad::{
    apply_gyro_to_stick, compute_gyro_mouse_delta, enumerate_gamepads, process_gamepad_state,
    read_gamepad_raw, send_gyro_mouse_delta, set_xinput_rumble, GamepadConfig, GamepadDeviceInfo,
    GamepadGyro, GamepadLivePacket, GamepadTouchpad, GyroSensor,
};
use crate::backends::input_tester::{InputTesterRuntime, MouseTesterSnapshot};
use crate::backends::monitor::{
    list_monitors as mon_list_monitors, set_monitor_brightness as mon_set_brightness,
    set_monitor_contrast as mon_set_contrast, MonitorInfo,
};
use crate::backends::motospeed::{
    mode_to_byte as motospeed_mode_to_byte, MotospeedConfig, MotospeedController, MotospeedStatus,
};
use crate::backends::openrgb::{OpenRgbClient, OpenRgbStatus};
use crate::backends::screen_sync::ScreenSyncSampler;
use crate::backends::system::{
    battery_percent_to_color, check_github_updates, detect_motherboard, detect_system_model,
    download_and_install_update_verified, get_laptop_battery_status, is_autostart_enabled,
    open_url_in_browser, open_vigem_releases_url, set_autostart_enabled, update_is_installable,
    DeviceModelInfo, MotherboardInfo, UpdateCheckResult, APP_VERSION,
};
use crate::backends::vigem::{is_vigem_installed, ViGEmTargetKind, VirtualGamepad};
use crate::backends::win_mouse::{self, ConnectedPeripheral, WindowsMouseSettings};
use crate::config::{
    export_config_json as cfg_export_json, import_config_json as cfg_import_json,
    sanitize_hotkey_bindings, AppConfig, ColorPreset, ConfigSaver, HotkeyBindings, KeyboardConfig,
    TufPowerFlags,
};
use crate::drivers::mouse_settings::{self, ConfigurableMouseDevice};
use crate::drivers::{DriverRegistry, NativeRgbDevice, NativeRgbRequest};
use crate::game_profiles::{
    list_running_apps as gp_list_running_apps, sanitize_game_profile_rule, ActiveGameProfileEvent,
    ForegroundWatcher, GameProfileRule, RunningAppInfo,
};
use crate::taskbar_widget::{TaskbarWidgetHandle, TelemetryOverlayHandle};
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
                let mut screen_sync = ScreenSyncSampler::new();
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
                            screen_sync.reset();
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

                    if snap.effect != RgbEffect::ScreenSync {
                        screen_sync.reset();
                    }

                    let (raw_color, batt_pct, batt_plugged) =
                        if snap.effect == RgbEffect::ScreenSync {
                            let sampled = screen_sync
                                .sample()
                                .map(|(c_left, c_right)| RgbColor::lerp(c_left, c_right, 0.5))
                                .unwrap_or(RgbColor::new(0, 0, 0));
                            (sampled, 100, true)
                        } else {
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

                            let c = compute_dual_color_for_effect(
                                snap.effect,
                                phase,
                                snap.color1,
                                snap.color2,
                                batt_pct,
                                batt_plugged,
                                audio_peak,
                            );
                            (c, batt_pct, batt_plugged)
                        };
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
                        RgbEffect::ScreenSync => 65,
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
    pub action: String,
    pub shortcut: String,
    pub registered: bool,
    pub error: Option<String>,
}

const GAMEPAD_RESCAN_INTERVAL: Duration = Duration::from_secs(1);
const GAMEPAD_EMIT_INTERVAL: Duration = Duration::from_millis(16);
const GAMEPAD_FAST_POLL: Duration = Duration::from_millis(4);
const GAMEPAD_STREAM_POLL: Duration = Duration::from_millis(16);

#[derive(Debug, Clone, Serialize)]
pub struct GamepadStatusResponse {
    pub devices: Vec<GamepadDeviceInfo>,
    pub config: GamepadConfig,
    pub vigem_installed: bool,
    pub emulation_active: bool,
    pub emulation_target: String,
    pub emulation_error: Option<String>,
}

/// Normalizes an emulation target string into `"off"`, `"x360"`, or `"ds4"`.
pub fn normalize_emulation_target(raw: &str) -> Result<&'static str, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "off" | "none" => Ok("off"),
        "x360" | "xbox360" | "xinput" => Ok("x360"),
        "ds4" | "dualshock4" => Ok("ds4"),
        other => Err(format!("Unsupported emulation target: {other}")),
    }
}

/// Normalizes and clamps all tunable [`GamepadConfig`] fields to safe ranges.
pub fn sanitize_gamepad_config(mut cfg: GamepadConfig) -> GamepadConfig {
    let clamp_f32 = |v: f32, min: f32, max: f32, fallback: f32| -> f32 {
        if v.is_finite() {
            v.clamp(min, max)
        } else {
            fallback
        }
    };

    cfg.inner_deadzone_l = cfg.inner_deadzone_l.min(40);
    cfg.inner_deadzone_r = cfg.inner_deadzone_r.min(40);
    cfg.outer_deadzone_l = cfg.outer_deadzone_l.clamp(60, 100);
    cfg.outer_deadzone_r = cfg.outer_deadzone_r.clamp(60, 100);
    cfg.anti_deadzone_l = cfg.anti_deadzone_l.min(25);
    cfg.anti_deadzone_r = cfg.anti_deadzone_r.min(25);

    cfg.curve_l = match cfg.curve_l.trim().to_ascii_lowercase().as_str() {
        "precision" => "precision".into(),
        "aggressive" => "aggressive".into(),
        "custom" => "custom".into(),
        _ => "linear".into(),
    };
    cfg.curve_r = match cfg.curve_r.trim().to_ascii_lowercase().as_str() {
        "precision" => "precision".into(),
        "aggressive" => "aggressive".into(),
        "custom" => "custom".into(),
        _ => "linear".into(),
    };
    cfg.curve_gamma_l = clamp_f32(cfg.curve_gamma_l, 0.4, 3.0, 1.0);
    cfg.curve_gamma_r = clamp_f32(cfg.curve_gamma_r, 0.4, 3.0, 1.0);

    cfg.trigger_deadzone = cfg.trigger_deadzone.min(40);
    cfg.trigger_hair = cfg.trigger_hair.clamp(40, 100);
    cfg.rumble_scale = cfg.rumble_scale.min(100);

    cfg.dinput_preset = match cfg.dinput_preset.trim().to_ascii_lowercase().as_str() {
        "ps_dinput" => "ps_dinput".into(),
        "playstation" => "playstation".into(),
        "swapped_zr" => "swapped_zr".into(),
        "swapped_z" => "swapped_z".into(),
        _ => "generic".into(),
    };

    cfg.emulation_target = normalize_emulation_target(&cfg.emulation_target)
        .unwrap_or("off")
        .to_string();
    cfg.selected_source_id = cfg
        .selected_source_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    cfg.gyro_mode = match cfg.gyro_mode.trim().to_ascii_lowercase().as_str() {
        "mouse" => "mouse".into(),
        _ => "right_stick".into(),
    };
    cfg.gyro_activation = match cfg.gyro_activation.trim().to_ascii_lowercase().as_str() {
        "always" => "always".into(),
        "lb" => "lb".into(),
        "rb" => "rb".into(),
        _ => "lt".into(),
    };
    cfg.gyro_sensitivity = clamp_f32(cfg.gyro_sensitivity, 0.2, 5.0, 1.5);
    cfg.gyro_deadzone = clamp_f32(cfg.gyro_deadzone, 0.0, 15.0, 1.5);
    cfg.gyro_smoothing = cfg.gyro_smoothing.min(80);
    cfg.gyro_yaw_axis = match cfg.gyro_yaw_axis.trim().to_ascii_lowercase().as_str() {
        "roll" => "roll".into(),
        _ => "yaw".into(),
    };

    cfg
}

fn smooth_gyro(
    prev: &mut Option<GamepadGyro>,
    current: GamepadGyro,
    smoothing_pct: u8,
) -> GamepadGyro {
    if !current.available {
        *prev = None;
        return current;
    }
    let alpha = (1.0 - (f32::from(smoothing_pct.min(80)) / 100.0)).clamp(0.2, 1.0);
    let smoothed = match *prev {
        Some(p) => GamepadGyro {
            available: true,
            pitch: p.pitch + (current.pitch - p.pitch) * alpha,
            yaw: p.yaw + (current.yaw - p.yaw) * alpha,
            roll: p.roll + (current.roll - p.roll) * alpha,
            accel_x: p.accel_x + (current.accel_x - p.accel_x) * alpha,
            accel_y: p.accel_y + (current.accel_y - p.accel_y) * alpha,
            accel_z: p.accel_z + (current.accel_z - p.accel_z) * alpha,
        },
        None => current,
    };
    *prev = Some(smoothed);
    smoothed
}

fn select_active_gamepad(
    devices: &[GamepadDeviceInfo],
    selected_id: Option<&str>,
) -> Option<GamepadDeviceInfo> {
    if let Some(id) = selected_id {
        if let Some(found) = devices.iter().find(|d| d.id == id) {
            return Some(found.clone());
        }
    }
    devices.first().cloned()
}

struct GamepadRuntimeInner {
    config: GamepadConfig,
    stream_enabled: bool,
    emulation_active: bool,
    emulation_target: String,
    emulation_error: Option<String>,
    virtual_xinput_slot: Option<u32>,
    emulation_gen: u64,
    calibrate_req_seq: u64,
    calibrate_done_seq: u64,
    app_handle: Option<AppHandle>,
    shutdown: bool,
}

impl GamepadRuntimeInner {
    fn needs_worker(&self) -> bool {
        let gyro_mouse_active = self.config.gyro_enabled && self.config.gyro_mode == "mouse";
        self.stream_enabled
            || self.emulation_active
            || gyro_mouse_active
            || self.calibrate_req_seq != self.calibrate_done_seq
    }
}

/// Zero-idle-CPU background runtime for gamepad polling, gyro processing, ViGEm emulation,
/// and live UI streaming.
///
/// Lock order: never acquire `virtual_pad` while holding `shared.0`.
pub struct GamepadRuntime {
    shared: Arc<(Mutex<GamepadRuntimeInner>, Condvar)>,
    virtual_pad: Arc<Mutex<Option<VirtualGamepad>>>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
    rumble_gen: Arc<AtomicU64>,
}

impl GamepadRuntime {
    pub fn start(initial_cfg: GamepadConfig) -> Arc<Self> {
        let sanitized = sanitize_gamepad_config(initial_cfg);
        let shared = Arc::new((
            Mutex::new(GamepadRuntimeInner {
                config: sanitized,
                stream_enabled: false,
                emulation_active: false,
                emulation_target: "off".into(),
                emulation_error: None,
                virtual_xinput_slot: None,
                emulation_gen: 0,
                calibrate_req_seq: 0,
                calibrate_done_seq: 0,
                app_handle: None,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let virtual_pad: Arc<Mutex<Option<VirtualGamepad>>> = Arc::new(Mutex::new(None));
        let rumble_gen = Arc::new(AtomicU64::new(0));

        let worker_shared = Arc::clone(&shared);
        let worker_pad = Arc::clone(&virtual_pad);
        let handle = match thread::Builder::new()
            .name("gamepad-runtime".into())
            .spawn(move || gamepad_worker_loop(worker_shared, worker_pad))
        {
            Ok(h) => Some(h),
            Err(e) => {
                log::error!("Failed to spawn gamepad-runtime thread: {e}");
                None
            }
        };

        Arc::new(Self {
            shared,
            virtual_pad,
            worker: Mutex::new(handle),
            rumble_gen,
        })
    }

    pub fn attach_app_handle(&self, app: AppHandle) {
        let (lock, _) = &*self.shared;
        let mut inner = lock_unpoisoned(lock);
        inner.app_handle = Some(app);
    }

    pub fn set_stream_enabled(&self, enabled: bool) {
        let (lock, cvar) = &*self.shared;
        let mut inner = lock_unpoisoned(lock);
        if inner.stream_enabled != enabled {
            inner.stream_enabled = enabled;
            cvar.notify_all();
        }
    }

    pub fn update_config(&self, cfg: GamepadConfig) -> GamepadConfig {
        let sanitized = sanitize_gamepad_config(cfg);
        let (lock, cvar) = &*self.shared;
        let mut inner = lock_unpoisoned(lock);
        inner.config = sanitized.clone();
        cvar.notify_all();
        sanitized
    }

    pub fn calibrate_gyro(&self) -> Result<(), String> {
        let target_seq = {
            let (lock, cvar) = &*self.shared;
            let mut inner = lock_unpoisoned(lock);
            if inner.shutdown {
                return Err("Gamepad runtime is shutting down".into());
            }
            inner.calibrate_req_seq = inner.calibrate_req_seq.wrapping_add(1);
            let seq = inner.calibrate_req_seq;
            cvar.notify_all();
            seq
        };

        let deadline = Instant::now() + Duration::from_secs(2);
        let (lock, cvar) = &*self.shared;
        let mut inner = lock_unpoisoned(lock);
        while inner.calibrate_done_seq < target_seq && !inner.shutdown {
            let now = Instant::now();
            if now >= deadline {
                return Ok(());
            }
            let (guard, timeout) = cvar
                .wait_timeout(inner, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            inner = guard;
            if timeout.timed_out() {
                break;
            }
        }
        Ok(())
    }

    pub fn set_emulation(
        &self,
        target: &str,
        source_id: Option<String>,
    ) -> Result<(String, bool, Option<String>), String> {
        let normalized = normalize_emulation_target(target)?;
        let cleaned_source = source_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        // Disconnect any currently active virtual target before connecting a new one.
        let _ = lock_unpoisoned(&self.virtual_pad).take();

        if normalized == "off" {
            let (lock, cvar) = &*self.shared;
            let mut inner = lock_unpoisoned(lock);
            inner.emulation_gen = inner.emulation_gen.wrapping_add(1);
            inner.emulation_active = false;
            inner.emulation_target = "off".into();
            inner.emulation_error = None;
            inner.virtual_xinput_slot = None;
            inner.config.emulation_target = "off".into();
            if cleaned_source.is_some() {
                inner.config.selected_source_id = cleaned_source;
            }
            cvar.notify_all();
            return Ok(("off".into(), false, None));
        }

        // Invalidate any in-flight worker tick referencing the previous virtual pad before
        // connecting the new target.
        {
            let (lock, cvar) = &*self.shared;
            let mut inner = lock_unpoisoned(lock);
            inner.emulation_gen = inner.emulation_gen.wrapping_add(1);
            inner.emulation_active = false;
            inner.emulation_target = "off".into();
            inner.emulation_error = None;
            inner.virtual_xinput_slot = None;
            cvar.notify_all();
        }

        let kind = match normalized {
            "x360" => ViGEmTargetKind::Xbox360,
            "ds4" => ViGEmTargetKind::DualShock4,
            _ => unreachable!("normalized target must be off, x360, or ds4"),
        };

        match VirtualGamepad::connect(kind) {
            Ok(pad) => {
                let xinput_slot = pad.xinput_user_index();
                // Lock order: `virtual_pad` before `shared.0`.
                let mut pad_guard = lock_unpoisoned(&self.virtual_pad);
                *pad_guard = Some(pad);

                let (lock, cvar) = &*self.shared;
                let mut inner = lock_unpoisoned(lock);
                inner.emulation_gen = inner.emulation_gen.wrapping_add(1);
                inner.emulation_active = true;
                inner.emulation_target = normalized.into();
                inner.emulation_error = None;
                inner.virtual_xinput_slot = xinput_slot;
                inner.config.emulation_target = normalized.into();
                if cleaned_source.is_some() {
                    inner.config.selected_source_id = cleaned_source;
                }
                cvar.notify_all();
                Ok((normalized.into(), true, None))
            }
            Err(err) => {
                let (lock, cvar) = &*self.shared;
                let mut inner = lock_unpoisoned(lock);
                inner.emulation_gen = inner.emulation_gen.wrapping_add(1);
                inner.emulation_active = false;
                inner.emulation_target = "off".into();
                inner.emulation_error = Some(err.clone());
                inner.virtual_xinput_slot = None;
                inner.config.emulation_target = "off".into();
                if cleaned_source.is_some() {
                    inner.config.selected_source_id = cleaned_source;
                }
                cvar.notify_all();
                Ok(("off".into(), false, Some(err)))
            }
        }
    }

    pub fn excluded_virtual_slot(&self) -> Option<u32> {
        let (lock, _) = &*self.shared;
        lock_unpoisoned(lock).virtual_xinput_slot
    }

    pub fn build_status(&self) -> GamepadStatusResponse {
        let (cfg, emu_active, emu_target, emu_error, excluded_slot) = {
            let (lock, _) = &*self.shared;
            let inner = lock_unpoisoned(lock);
            (
                inner.config.clone(),
                inner.emulation_active,
                inner.emulation_target.clone(),
                inner.emulation_error.clone(),
                inner.virtual_xinput_slot,
            )
        };
        let devices = enumerate_gamepads(excluded_slot);
        let vigem_installed = is_vigem_installed();
        GamepadStatusResponse {
            devices,
            config: cfg,
            vigem_installed,
            emulation_active: emu_active,
            emulation_target: emu_target,
            emulation_error: emu_error,
        }
    }

    pub fn trigger_rumble(&self, left: u8, right: u8, duration_ms: u16) -> Result<(), String> {
        let (selected_id, excluded_slot, rumble_scale) = {
            let (lock, _) = &*self.shared;
            let inner = lock_unpoisoned(lock);
            (
                inner.config.selected_source_id.clone(),
                inner.virtual_xinput_slot,
                inner.config.rumble_scale.min(100),
            )
        };

        let devices = enumerate_gamepads(excluded_slot);
        let dev = select_active_gamepad(&devices, selected_id.as_deref())
            .ok_or_else(|| "No gamepad connected".to_string())?;
        if dev.backend != "xinput" {
            return Err("Rumble is only supported for XInput controllers".into());
        }

        let scale = f32::from(rumble_scale) / 100.0;
        let scaled_l = (f32::from(left) * scale).round().clamp(0.0, 255.0) as u8;
        let scaled_r = (f32::from(right) * scale).round().clamp(0.0, 255.0) as u8;

        let gen = self
            .rumble_gen
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        set_xinput_rumble(dev.slot, scaled_l, scaled_r)?;

        if scaled_l > 0 || scaled_r > 0 {
            let dur = Duration::from_millis(u64::from(duration_ms.clamp(50, 2000)));
            let slot = dev.slot;
            let gen_ref = Arc::clone(&self.rumble_gen);
            if let Err(e) = thread::Builder::new()
                .name("gamepad-rumble-stop".into())
                .spawn(move || {
                    thread::sleep(dur);
                    if gen_ref.load(Ordering::Acquire) == gen {
                        let _ = set_xinput_rumble(slot, 0, 0);
                    }
                })
            {
                log::warn!("Failed to spawn gamepad-rumble-stop thread: {e}");
                let _ = set_xinput_rumble(slot, 0, 0);
            }
        }

        Ok(())
    }

    pub fn shutdown(&self) {
        {
            let (lock, cvar) = &*self.shared;
            let mut inner = lock_unpoisoned(lock);
            inner.shutdown = true;
            inner.stream_enabled = false;
            inner.emulation_gen = inner.emulation_gen.wrapping_add(1);
            inner.emulation_active = false;
            inner.emulation_target = "off".into();
            inner.virtual_xinput_slot = None;
            cvar.notify_all();
        }
        let handle = lock_unpoisoned(&self.worker).take();
        if let Some(h) = handle {
            if let Err(e) = h.join() {
                log::error!("Gamepad runtime thread panicked on shutdown: {e:?}");
            }
        }
        // Drop VirtualGamepad after worker exits so ViGEm target is cleanly unplugged.
        let _ = lock_unpoisoned(&self.virtual_pad).take();
    }
}

fn gamepad_worker_loop(
    shared: Arc<(Mutex<GamepadRuntimeInner>, Condvar)>,
    virtual_pad: Arc<Mutex<Option<VirtualGamepad>>>,
) {
    let mut gyro_sensor = GyroSensor::new();
    let mut smoothed_gyro: Option<GamepadGyro> = None;
    let mut cached_devices: Vec<GamepadDeviceInfo> = Vec::new();
    let mut last_scan: Option<Instant> = None;
    let mut last_emit: Option<Instant> = None;
    let mut last_excluded_slot: Option<u32> = None;
    let mut force_rescan = true;
    let mut vigem_installed_cached = false;
    let mut last_vigem_check: Option<Instant> = None;

    loop {
        let (
            cfg,
            stream_enabled,
            emulation_active,
            emulation_target,
            excluded_slot,
            emu_gen,
            cal_seq,
            app_handle,
        ) = {
            let (lock, cvar) = &*shared;
            let mut inner = lock_unpoisoned(lock);
            while !inner.shutdown && !inner.needs_worker() {
                smoothed_gyro = None;
                last_emit = None;
                last_scan = None;
                force_rescan = true;
                inner = cvar.wait(inner).unwrap_or_else(|e| e.into_inner());
            }
            if inner.shutdown {
                break;
            }
            (
                inner.config.clone(),
                inner.stream_enabled,
                inner.emulation_active,
                inner.emulation_target.clone(),
                inner.virtual_xinput_slot,
                inner.emulation_gen,
                if inner.calibrate_req_seq != inner.calibrate_done_seq {
                    Some(inner.calibrate_req_seq)
                } else {
                    None
                },
                inner.app_handle.clone(),
            )
        };

        let tick_start = Instant::now();

        if let Some(seq) = cal_seq {
            gyro_sensor.calibrate();
            smoothed_gyro = None;
            let (lock, cvar) = &*shared;
            let mut inner = lock_unpoisoned(lock);
            inner.calibrate_done_seq = seq;
            cvar.notify_all();
        }

        if excluded_slot != last_excluded_slot {
            last_excluded_slot = excluded_slot;
            force_rescan = true;
        }

        let need_scan = force_rescan
            || last_scan
                .map(|t| t.elapsed() >= GAMEPAD_RESCAN_INTERVAL)
                .unwrap_or(true);
        if need_scan {
            cached_devices = enumerate_gamepads(excluded_slot);
            last_scan = Some(Instant::now());
            force_rescan = false;
        }

        if last_vigem_check
            .map(|t| t.elapsed() >= Duration::from_secs(2))
            .unwrap_or(true)
        {
            vigem_installed_cached = is_vigem_installed();
            last_vigem_check = Some(Instant::now());
        }

        let active_dev = select_active_gamepad(&cached_devices, cfg.selected_source_id.as_deref());
        let raw_opt = active_dev
            .as_ref()
            .and_then(|dev| read_gamepad_raw(dev, &cfg.dinput_preset));
        if active_dev.is_some() && raw_opt.is_none() {
            force_rescan = true;
        }

        let connected = raw_opt.is_some();
        let mut raw = raw_opt.unwrap_or_default();
        let mut processed = process_gamepad_state(&raw, &cfg);

        let need_hid_sensor =
            stream_enabled || cfg.gyro_enabled || (emulation_active && emulation_target == "ds4");
        let (gyro_output, mut touchpad) = if need_hid_sensor {
            let (raw_gyro, tp) = gyro_sensor.read_all();
            let smoothed = if stream_enabled || cfg.gyro_enabled {
                let s = smooth_gyro(&mut smoothed_gyro, raw_gyro, cfg.gyro_smoothing);
                if cfg.gyro_enabled && connected {
                    if cfg.gyro_mode == "mouse" {
                        let (dx, dy) = compute_gyro_mouse_delta(
                            &s,
                            &processed.buttons,
                            processed.axes.lt,
                            &cfg,
                        );
                        send_gyro_mouse_delta(dx, dy);
                    } else {
                        let (rx, ry) = apply_gyro_to_stick(
                            processed.axes.rx,
                            processed.axes.ry,
                            &s,
                            &processed.buttons,
                            processed.axes.lt,
                            &cfg,
                        );
                        processed.axes.rx = rx;
                        processed.axes.ry = ry;
                    }
                }
                s
            } else {
                smoothed_gyro = None;
                GamepadGyro::default()
            };
            (smoothed, tp)
        } else {
            smoothed_gyro = None;
            (GamepadGyro::default(), GamepadTouchpad::default())
        };

        if touchpad.clicked {
            raw.buttons.touchpad_click = true;
            processed.buttons.touchpad_click = true;
        } else if processed.buttons.touchpad_click {
            touchpad.clicked = true;
        }

        if emulation_active && connected {
            // Lock order: acquire `virtual_pad` before `shared.0`.
            let mut pad_guard = lock_unpoisoned(&virtual_pad);
            let is_current_gen = {
                let (lock, _) = &*shared;
                lock_unpoisoned(lock).emulation_gen == emu_gen
            };
            if is_current_gen {
                if let Some(pad) = pad_guard.as_ref() {
                    if let Err(err) = pad.submit_state(&processed) {
                        log::warn!("ViGEm report submit failed; disabling emulation: {err}");
                        let (lock, _) = &*shared;
                        let mut inner = lock_unpoisoned(lock);
                        if inner.emulation_gen == emu_gen {
                            *pad_guard = None;
                            inner.emulation_active = false;
                            inner.emulation_target = "off".into();
                            inner.emulation_error = Some(err);
                            inner.virtual_xinput_slot = None;
                        }
                    }
                }
            }
        }

        if stream_enabled
            && last_emit
                .map(|t| t.elapsed() >= GAMEPAD_EMIT_INTERVAL)
                .unwrap_or(true)
        {
            if let Some(app) = app_handle.as_ref() {
                let packet = GamepadLivePacket {
                    connected,
                    device: if connected { active_dev } else { None },
                    raw,
                    processed,
                    emulation_active,
                    emulation_target,
                    vigem_installed: vigem_installed_cached,
                    gyro: gyro_output,
                    touchpad,
                };
                if let Err(e) = app.emit("gamepad-state", &packet) {
                    log::debug!("Failed to emit gamepad-state: {e}");
                }
            }
            last_emit = Some(Instant::now());
        }

        let gyro_mouse_active = cfg.gyro_enabled && cfg.gyro_mode == "mouse";
        let poll_interval = if emulation_active || gyro_mouse_active {
            GAMEPAD_FAST_POLL
        } else {
            GAMEPAD_STREAM_POLL
        };
        let elapsed = tick_start.elapsed();
        if let Some(remaining) = poll_interval.checked_sub(elapsed) {
            let (lock, cvar) = &*shared;
            let inner = lock_unpoisoned(lock);
            if !inner.shutdown && inner.needs_worker() {
                let _ = cvar.wait_timeout(inner, remaining);
            }
        }
    }
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub config_saver: ConfigSaver,
    pub dual_engine: DualEffectEngine,
    pub gamepad_runtime: Arc<GamepadRuntime>,
    pub input_tester: Arc<InputTesterRuntime>,
    pub taskbar_widget: Mutex<Option<Arc<TaskbarWidgetHandle>>>,
    pub telemetry_overlay: Mutex<Option<Arc<TelemetryOverlayHandle>>>,
    pub active_game_profile: Arc<Mutex<ActiveGameProfileEvent>>,
    pub game_watcher: Mutex<Option<ForegroundWatcher>>,
    pub telemetry_notify: Arc<(Mutex<u64>, Condvar)>,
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

fn current_platform() -> &'static str {
    #[cfg(windows)]
    {
        "windows"
    }
    #[cfg(target_os = "linux")]
    {
        "linux"
    }
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        "other"
    }
}

#[derive(Debug, Serialize)]
pub struct HardwareOverview {
    pub app_version: String,
    pub platform: String,
    pub system_model: DeviceModelInfo,
    pub motherboard: MotherboardInfo,
    pub autostart_enabled: bool,
    pub tuf_connected: bool,
    pub mouse_connected: bool,
    pub bloody_connected: bool,
    pub motospeed_connected: bool,
    pub motospeed_model: String,
    pub gamepad_connected: bool,
    pub gamepad_count: usize,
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
    pub gamepad_connected: bool,
    pub gamepad_count: usize,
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
    let excluded_slot = state.gamepad_runtime.excluded_virtual_slot();

    let (
        tuf_connected,
        bloody_connected,
        motospeed_info,
        headset_name,
        autostart_enabled,
        system_model,
        motherboard,
        gamepad_count,
    ) = tauri::async_runtime::spawn_blocking(move || {
        let tuf = AsusTufController::new().is_connected();
        let bloody = BloodyController::new().is_connected();
        let motospeed = MotospeedController::new().detected_device_info();
        let hs = active_headset_name(pref_for_thread.as_deref());
        let auto = is_autostart_enabled();
        let model = detect_system_model();
        let motherboard = detect_motherboard();
        let gamepad_count = enumerate_gamepads(excluded_slot).len();
        (
            tuf,
            bloody,
            motospeed,
            hs,
            auto,
            model,
            motherboard,
            gamepad_count,
        )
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
        platform: current_platform().into(),
        system_model,
        motherboard,
        autostart_enabled,
        tuf_connected,
        mouse_connected,
        bloody_connected,
        motospeed_connected,
        motospeed_model,
        gamepad_connected: gamepad_count > 0,
        gamepad_count,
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
    let excluded_slot = state.gamepad_runtime.excluded_virtual_slot();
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
        let gamepad_count = enumerate_gamepads(excluded_slot).len();
        DevicePresence {
            tuf_connected: AsusTufController::new().is_connected(),
            mouse_connected,
            bloody_connected: BloodyController::new().is_connected(),
            motospeed_connected,
            motospeed_model,
            gamepad_connected: gamepad_count > 0,
            gamepad_count,
            headset_name: active_headset_name(preferred.as_deref()),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Opens the application logs folder in the system file manager.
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
        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("xdg-open")
                .arg(&dir)
                .spawn()
                .map_err(|e| format!("Failed to open logs folder: {e}"))?;
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(&dir)
                .spawn()
                .map_err(|e| format!("Failed to open logs folder: {e}"))?;
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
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
        let fallback_batt = cached_batt.clone();
        let fallback_saved = saved.clone();
        let live_opt = tauri::async_runtime::spawn_blocking(move || {
            let ctrl = AttackSharkController::new();
            if !ctrl.is_connected() {
                return None;
            }
            let fallback = MouseStatus {
                connected: true,
                model: ctrl.device_name(),
                connection_mode: "2.4GHz / USB".to_string(),
                polling_rate_hz: fallback_saved.polling_rate_hz,
                battery_percent: fallback_batt.percent,
                battery_state: fallback_batt.state,
                dpi: fallback_saved.dpi,
                lighting: fallback_saved.lighting,
            };
            let partial = ctrl.read_status_partial();
            if !partial.connected {
                return None;
            }
            let (live, any_live_read_ok) =
                AttackSharkController::merge_status_with_fallback(&partial, &fallback);
            Some((partial, live, any_live_read_ok))
        })
        .await
        .map_err(|e| e.to_string())?;

        if let Some((partial, mut live, any_live_read_ok)) = live_opt {
            if live.battery_percent.is_none() {
                live.battery_percent = cached_batt.percent;
                live.battery_state = cached_batt.state;
            } else {
                let mut bg = lock_unpoisoned(&state.battery_summary);
                bg.mouse.connected = true;
                bg.mouse.percent = live.battery_percent;
                bg.mouse.state = live.battery_state.clone();
            }
            if any_live_read_ok {
                let cfg_snapshot = {
                    let mut cfg = lock_unpoisoned(&state.config);
                    if let Some(hz) = partial.polling_rate_hz {
                        cfg.mouse.polling_rate_hz = hz;
                    }
                    if let Some(dpi) = partial.dpi {
                        cfg.mouse.dpi = dpi;
                    }
                    if let Some(lighting) = partial.lighting {
                        cfg.mouse.lighting = lighting;
                    }
                    cfg.clone()
                };
                state.schedule_save(cfg_snapshot);
            }
            return Ok(MouseStatusResponse {
                status: live,
                from_cache: !any_live_read_ok,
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
pub async fn apply_bloody_dpi(
    stages: Vec<u16>,
    active_stage: u8,
    polling_rate_hz: Option<u16>,
) -> Result<BloodyStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        BloodyController::new().apply_dpi(&stages, active_stage, polling_rate_hz)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn apply_bloody_polling(hz: u16) -> Result<BloodyStatus, String> {
    tauri::async_runtime::spawn_blocking(move || BloodyController::new().apply_polling_rate(hz))
        .await
        .map_err(|e| e.to_string())?
}

/// Scans all connected mice supported by native vendor DPI/polling protocols.
#[tauri::command]
pub async fn list_configurable_mice() -> Result<Vec<ConfigurableMouseDevice>, String> {
    tauri::async_runtime::spawn_blocking(mouse_settings::list_configurable_mice)
        .await
        .map_err(|e| e.to_string())
}

/// Applies DPI (or DPI stages) to a native configurable mouse by `device_id`.
#[tauri::command]
pub async fn apply_native_mouse_dpi(
    device_id: String,
    dpi: u16,
    stages: Option<Vec<u16>>,
    active_stage: Option<u8>,
) -> Result<ConfigurableMouseDevice, String> {
    tauri::async_runtime::spawn_blocking(move || {
        mouse_settings::apply_native_mouse_dpi(&device_id, dpi, stages, active_stage)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Applies polling rate (`hz`) to a native configurable mouse by `device_id`.
#[tauri::command]
pub async fn apply_native_mouse_polling(
    device_id: String,
    hz: u16,
) -> Result<ConfigurableMouseDevice, String> {
    tauri::async_runtime::spawn_blocking(move || {
        mouse_settings::apply_native_mouse_polling(&device_id, hz)
    })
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
                    RgbEffect::Static | RgbEffect::ScreenSync => "steady",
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
                    RgbEffect::Static | RgbEffect::ScreenSync => "static",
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
    taskbar_strip_show_mic_mute: Option<bool>,
    telemetry_overlay_enabled: Option<bool>,
    taskbar_strip_show_cpu_ram: Option<bool>,
    taskbar_strip_show_gpu_temp: Option<bool>,
    telemetry_overlay_bg: Option<String>,
    reset_telemetry_pos: Option<bool>,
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
        if let Some(v) = taskbar_strip_show_mic_mute {
            cfg.taskbar_strip_show_mic_mute = v;
        }
        if let Some(v) = telemetry_overlay_enabled {
            cfg.telemetry_overlay_enabled = v;
        }
        if let Some(v) = taskbar_strip_show_cpu_ram {
            cfg.taskbar_strip_show_cpu_ram = v;
        }
        if let Some(v) = taskbar_strip_show_gpu_temp {
            cfg.taskbar_strip_show_gpu_temp = v;
        }
        if let Some(bg) = telemetry_overlay_bg {
            cfg.telemetry_overlay_bg = crate::taskbar_widget::StripBackground::from_str_lossy(&bg)
                .as_str()
                .to_string();
        }
        if reset_telemetry_pos == Some(true) {
            cfg.telemetry_overlay_pos = None;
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
    crate::sync_telemetry_overlay(&app, None);
    crate::wake_telemetry_worker(&app);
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

/// Returns connected gamepads, tuning config, ViGEmBus availability, and emulation status.
#[tauri::command]
pub async fn get_gamepad_status(
    state: State<'_, AppState>,
) -> Result<GamepadStatusResponse, String> {
    let runtime = Arc::clone(&state.gamepad_runtime);
    tauri::async_runtime::spawn_blocking(move || runtime.build_status())
        .await
        .map_err(|e| e.to_string())
}

/// Enables or pauses the ~60 Hz live `"gamepad-state"` event stream (0% CPU when disabled).
#[tauri::command]
pub fn set_gamepad_stream_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    state.gamepad_runtime.attach_app_handle(app);
    state.gamepad_runtime.set_stream_enabled(enabled);
    Ok(())
}

/// Validates, applies immediately to the runtime, and persists [`GamepadConfig`].
#[tauri::command]
pub async fn apply_gamepad_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: GamepadConfig,
) -> Result<GamepadConfig, String> {
    state.gamepad_runtime.attach_app_handle(app);
    let applied = state.gamepad_runtime.update_config(config);
    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.gamepad = applied.clone();
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(applied)
}

/// Connects or disconnects a virtual Xbox 360 / DualShock 4 controller via ViGEmBus.
#[tauri::command]
pub async fn set_gamepad_emulation(
    app: AppHandle,
    state: State<'_, AppState>,
    target: String,
    source_id: Option<String>,
) -> Result<GamepadStatusResponse, String> {
    state.gamepad_runtime.attach_app_handle(app);
    let runtime = Arc::clone(&state.gamepad_runtime);
    let target_arg = target.clone();
    let source_arg = source_id.clone();

    let (norm_target, _active, _err) = tauri::async_runtime::spawn_blocking(move || {
        runtime.set_emulation(&target_arg, source_arg)
    })
    .await
    .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.gamepad.emulation_target = norm_target;
        if let Some(src) = source_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            cfg.gamepad.selected_source_id = Some(src);
        }
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);

    let runtime = Arc::clone(&state.gamepad_runtime);
    tauri::async_runtime::spawn_blocking(move || runtime.build_status())
        .await
        .map_err(|e| e.to_string())
}

/// Fires a timed XInput rumble test pulse scaled by `cfg.rumble_scale`.
#[tauri::command]
pub async fn trigger_gamepad_rumble(
    state: State<'_, AppState>,
    left: u8,
    right: u8,
    duration_ms: u16,
) -> Result<(), String> {
    let runtime = Arc::clone(&state.gamepad_runtime);
    tauri::async_runtime::spawn_blocking(move || runtime.trigger_rumble(left, right, duration_ms))
        .await
        .map_err(|e| e.to_string())?
}

/// Samples the resting IMU bias of a connected DS4, DualSense, or Switch Pro controller.
#[tauri::command]
pub async fn calibrate_gamepad_gyro(state: State<'_, AppState>) -> Result<(), String> {
    let runtime = Arc::clone(&state.gamepad_runtime);
    tauri::async_runtime::spawn_blocking(move || runtime.calibrate_gyro())
        .await
        .map_err(|e| e.to_string())?
}

/// Opens the official Nefarius ViGEmBus releases page in the user's default browser.
#[tauri::command]
pub fn open_vigem_download_url() -> Result<(), String> {
    open_vigem_releases_url()
}

// ---------------------------------------------------------------------------
// Per-App Audio, Default Output Quick Switch & Microphone Mute
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn list_audio_app_sessions() -> Result<Vec<AudioAppSession>, String> {
    tauri::async_runtime::spawn_blocking(audio_list_app_sessions)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_audio_app_volume(pid: u32, volume: u8) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || audio_set_app_volume(pid, volume))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_audio_app_mute(pid: u32, muted: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || audio_set_app_mute(pid, muted))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_default_audio_output(device_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || audio_set_default_output(&device_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cycle_default_audio_output() -> Result<AudioDeviceInfo, String> {
    tauri::async_runtime::spawn_blocking(audio_cycle_default_output)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_mic_mute_status() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(is_default_mic_muted)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn toggle_mic_mute(app: AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    let muted = tauri::async_runtime::spawn_blocking(toggle_default_mic_mute)
        .await
        .map_err(|e| e.to_string())??;

    if let Some(widget) = lock_unpoisoned(&state.taskbar_widget).clone() {
        widget.set_mic_muted(muted);
    }
    if let Err(e) = app.emit("mic-mute-changed", muted) {
        log::debug!("Failed to emit mic-mute-changed: {e}");
    }
    Ok(muted)
}

// ---------------------------------------------------------------------------
// External Monitors (DDC/CI)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    tauri::async_runtime::spawn_blocking(mon_list_monitors)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_monitor_brightness(monitor_id: String, brightness: u8) -> Result<u8, String> {
    tauri::async_runtime::spawn_blocking(move || mon_set_brightness(&monitor_id, brightness))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_monitor_contrast(monitor_id: String, contrast: u8) -> Result<u8, String> {
    tauri::async_runtime::spawn_blocking(move || mon_set_contrast(&monitor_id, contrast))
        .await
        .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Raw Input Mouse Polling Rate & Double-Click Tester
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn set_input_tester_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let app_clone = app.clone();
    state.input_tester.set_enabled(enabled, move |snap| {
        if let Err(e) = app_clone.emit("input-tester-tick", &snap) {
            log::debug!("Failed to emit input-tester-tick: {e}");
        }
    });
    Ok(())
}

#[tauri::command]
pub fn reset_input_tester(state: State<'_, AppState>) -> Result<MouseTesterSnapshot, String> {
    state.input_tester.reset();
    Ok(state.input_tester.snapshot())
}

#[tauri::command]
pub fn set_input_tester_threshold(
    state: State<'_, AppState>,
    threshold_ms: u32,
) -> Result<MouseTesterSnapshot, String> {
    state.input_tester.set_threshold_ms(threshold_ms);
    Ok(state.input_tester.snapshot())
}

// ---------------------------------------------------------------------------
// ASUS Laptop Battery Charge Limit
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn set_asus_charge_limit(state: State<'_, AppState>, limit: u8) -> Result<u8, String> {
    let clamped = tauri::async_runtime::spawn_blocking(move || {
        AsusTufController::new().set_battery_charge_limit(limit)
    })
    .await
    .map_err(|e| e.to_string())??;

    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.battery_charge_limit = Some(clamped);
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);
    Ok(clamped)
}

// ---------------------------------------------------------------------------
// Game Mode (Power Plan + Sticky/Filter Keys)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_game_mode_status() -> Result<GameModeStatus, String> {
    tauri::async_runtime::spawn_blocking(gm_get_status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_power_plan(plan: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || gm_set_power_plan(&plan))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_sticky_filter_hotkeys_disabled(disabled: bool) -> Result<GameModeStatus, String> {
    tauri::async_runtime::spawn_blocking(move || gm_set_sticky_filter_hotkeys_disabled(disabled))
        .await
        .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Per-Game Auto-Profiles
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn list_running_apps() -> Result<Vec<RunningAppInfo>, String> {
    tauri::async_runtime::spawn_blocking(gp_list_running_apps)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_game_profile(
    state: State<'_, AppState>,
    rule: GameProfileRule,
) -> Result<Vec<GameProfileRule>, String> {
    let clean = sanitize_game_profile_rule(rule)?;
    let (profiles, cfg_snapshot) = {
        let mut cfg = lock_unpoisoned(&state.config);
        if let Some(existing) = cfg.game_profiles.iter_mut().find(|r| r.id == clean.id) {
            *existing = clean;
        } else {
            cfg.game_profiles.push(clean);
        }
        (cfg.game_profiles.clone(), cfg.clone())
    };
    state.schedule_save(cfg_snapshot);
    Ok(profiles)
}

#[tauri::command]
pub async fn delete_game_profile(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<GameProfileRule>, String> {
    let (profiles, cfg_snapshot) = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.game_profiles.retain(|r| r.id != id);
        (cfg.game_profiles.clone(), cfg.clone())
    };
    state.schedule_save(cfg_snapshot);
    Ok(profiles)
}

#[tauri::command]
pub fn get_active_game_profile(
    state: State<'_, AppState>,
) -> Result<ActiveGameProfileEvent, String> {
    Ok(lock_unpoisoned(&state.active_game_profile).clone())
}

// ---------------------------------------------------------------------------
// Live Configurable Global Hotkeys
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn update_hotkey_bindings(
    app: AppHandle,
    state: State<'_, AppState>,
    bindings: HotkeyBindings,
) -> Result<Vec<HotkeyStatus>, String> {
    let clean = sanitize_hotkey_bindings(bindings);
    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.hotkey_bindings = clean.clone();
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);

    let statuses = crate::register_all_hotkeys(&app, &clean);
    *lock_unpoisoned(&state.hotkey_status) = statuses.clone();
    Ok(statuses)
}

#[tauri::command]
pub fn reset_hotkey_bindings(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(HotkeyBindings, Vec<HotkeyStatus>), String> {
    let defaults = HotkeyBindings::default();
    let cfg_snapshot = {
        let mut cfg = lock_unpoisoned(&state.config);
        cfg.hotkey_bindings = defaults.clone();
        cfg.clone()
    };
    state.schedule_save(cfg_snapshot);

    let statuses = crate::register_all_hotkeys(&app, &defaults);
    *lock_unpoisoned(&state.hotkey_status) = statuses.clone();
    Ok((defaults, statuses))
}

// ---------------------------------------------------------------------------
// Config Export / Import
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn export_config_json(state: State<'_, AppState>) -> Result<String, String> {
    let cfg = lock_unpoisoned(&state.config).clone();
    cfg_export_json(&cfg)
}

#[tauri::command]
pub async fn import_config_json(
    app: AppHandle,
    state: State<'_, AppState>,
    json: String,
) -> Result<AppConfig, String> {
    let mut imported = cfg_import_json(&json)?;
    let applied_gamepad = state
        .gamepad_runtime
        .update_config(imported.gamepad.clone());
    imported.gamepad = applied_gamepad;
    {
        let mut cfg = lock_unpoisoned(&state.config);
        *cfg = imported.clone();
    }
    state.schedule_save(imported.clone());

    let statuses = crate::register_all_hotkeys(&app, &imported.hotkey_bindings);
    *lock_unpoisoned(&state.hotkey_status) = statuses;

    let batt = lock_unpoisoned(&state.battery_summary).clone();
    crate::update_tray_displays(&app, &batt.headset, &batt.mouse);
    crate::sync_taskbar_strip(&app);
    crate::sync_telemetry_overlay(&app, None);
    crate::wake_telemetry_worker(&app);

    let kb = imported.keyboard.clone();
    let engine = state.dual_engine.clone();
    let kb_lock = Arc::clone(&state.keyboard_apply_lock);
    let _ = tauri::async_runtime::spawn_blocking(move || {
        if AsusTufController::new().is_connected() {
            let _kb_guard = lock_unpoisoned(&kb_lock);
            if let Err(e) = apply_keyboard_config(&engine, &kb) {
                log::warn!("Failed to apply keyboard config after import: {e}");
            }
        }
    })
    .await;

    if let Err(e) = app.emit("preferences-updated", ()) {
        log::debug!("Failed to emit preferences-updated after import: {e}");
    }
    Ok(imported)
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

    #[test]
    fn normalize_emulation_target_accepts_aliases_and_rejects_unknown() {
        assert_eq!(normalize_emulation_target("off").unwrap(), "off");
        assert_eq!(normalize_emulation_target("NONE").unwrap(), "off");
        assert_eq!(normalize_emulation_target("x360").unwrap(), "x360");
        assert_eq!(normalize_emulation_target("xbox360").unwrap(), "x360");
        assert_eq!(normalize_emulation_target("XInput").unwrap(), "x360");
        assert_eq!(normalize_emulation_target("ds4").unwrap(), "ds4");
        assert_eq!(normalize_emulation_target("DualShock4").unwrap(), "ds4");
        assert!(normalize_emulation_target("switch").is_err());
    }

    #[test]
    fn sanitize_gamepad_config_clamps_bounds_and_preserves_ui_presets() {
        let raw = GamepadConfig {
            inner_deadzone_l: 99,
            outer_deadzone_l: 10,
            anti_deadzone_l: 80,
            curve_l: "invalid".into(),
            curve_gamma_l: f32::NAN,
            curve_gamma_r: 9.0,
            trigger_deadzone: 90,
            trigger_hair: 10,
            rumble_scale: 250,
            dinput_preset: "playstation".into(),
            emulation_target: "xbox360".into(),
            selected_source_id: Some("   ".into()),
            gyro_mode: "invalid".into(),
            gyro_activation: "invalid".into(),
            gyro_sensitivity: 10.0,
            gyro_deadzone: -5.0,
            gyro_smoothing: 99,
            gyro_yaw_axis: "roll".into(),
            ..Default::default()
        };
        let clean = sanitize_gamepad_config(raw);
        assert_eq!(clean.inner_deadzone_l, 40);
        assert_eq!(clean.outer_deadzone_l, 60);
        assert_eq!(clean.anti_deadzone_l, 25);
        assert_eq!(clean.curve_l, "linear");
        assert_eq!(clean.curve_gamma_l, 1.0);
        assert_eq!(clean.curve_gamma_r, 3.0);
        assert_eq!(clean.trigger_deadzone, 40);
        assert_eq!(clean.trigger_hair, 40);
        assert_eq!(clean.rumble_scale, 100);
        assert_eq!(clean.dinput_preset, "playstation");
        assert_eq!(clean.emulation_target, "x360");
        assert_eq!(clean.selected_source_id, None);
        assert_eq!(clean.gyro_mode, "right_stick");
        assert_eq!(clean.gyro_activation, "lt");
        assert_eq!(clean.gyro_sensitivity, 5.0);
        assert_eq!(clean.gyro_deadzone, 0.0);
        assert_eq!(clean.gyro_smoothing, 80);
        assert_eq!(clean.gyro_yaw_axis, "roll");
    }

    #[test]
    fn smooth_gyro_applies_ema_and_resets_when_unavailable() {
        let mut prev = None;
        let s1 = GamepadGyro {
            available: true,
            pitch: 10.0,
            yaw: 20.0,
            roll: 30.0,
            accel_x: 0.0,
            accel_y: 0.0,
            accel_z: 1.0,
        };
        let out1 = smooth_gyro(&mut prev, s1, 50);
        assert_eq!(out1, s1);

        let s2 = GamepadGyro {
            available: true,
            pitch: 30.0,
            yaw: 40.0,
            roll: 30.0,
            accel_x: 0.0,
            accel_y: 0.0,
            accel_z: 1.0,
        };
        // smoothing=50 -> alpha=0.5
        let out2 = smooth_gyro(&mut prev, s2, 50);
        assert!((out2.pitch - 20.0).abs() < 1e-4);
        assert!((out2.yaw - 30.0).abs() < 1e-4);

        // Unavailable sample clears EMA state
        let out3 = smooth_gyro(&mut prev, GamepadGyro::default(), 50);
        assert!(!out3.available);
        assert!(prev.is_none());
    }
}
