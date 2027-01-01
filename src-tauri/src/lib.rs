pub mod backends;
pub mod battery_history;
pub mod commands;
pub mod config;
pub mod drivers;
pub mod game_profiles;
pub mod logging;
pub mod taskbar_widget;
pub mod traits;
pub mod tray_badge;

use crate::backends::asus_tuf::AsusTufController;
use crate::backends::attack_shark::{AttackSharkController, MouseBatteryInfo};
use crate::backends::audio::{
    active_headset_name, cycle_default_audio_output, is_default_mic_muted,
    set_default_audio_output, toggle_default_mic_mute,
};
use crate::backends::battery::{
    query_all_bluetooth_battery_devices, query_laptop_battery, read_headset_battery,
    send_windows_notification, BluetoothBatteryDevice, HeadsetBatteryInfo,
};
use crate::backends::game_mode::{get_game_mode_status, set_power_plan};
use crate::backends::input_tester::InputTesterRuntime;
use crate::backends::monitor::set_all_monitors_brightness;
use crate::backends::system::APP_VERSION;
use crate::backends::telemetry::{SystemTelemetry, TelemetryReader};
use crate::battery_history::{BatteryDeviceKind, BatteryHistoryStore, TaskbarBatteryItem};
use crate::commands::{
    apply_keyboard_config, apply_keyboard_config_serialized, lock_unpoisoned, AppState,
    BatterySummary, DualEffectEngine, GamepadRuntime, HotkeyStatus,
};
use crate::config::{AppConfig, ConfigSaver, HotkeyBindings};
use crate::game_profiles::{match_game_profile, ActiveGameProfileEvent, ForegroundWatcher};
use crate::taskbar_widget::{StripBackground, TaskbarWidgetHandle, TelemetryOverlayHandle};
use crate::traits::{Language, RgbController, TrayDeviceKind};
use crate::tray_badge::render_battery_badge;
use std::fmt::Write as _;
use std::str::FromStr;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, RunEvent, WindowEvent, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

const MOUSE_BACKOFF_MIN_SECS: u64 = 4;
const MOUSE_BACKOFF_MAX_SECS: u64 = 15;
const HEADSET_CONNECTED_POLL_SECS: u64 = 30;
const HEADSET_BACKOFF_SECS: [u64; 4] = [25, 60, 180, 300];
const TELEMETRY_POLL_SECS: u64 = 2;

fn hotkey_entries(b: &HotkeyBindings) -> [(&'static str, &str); 6] {
    [
        ("brightness_up", b.brightness_up.as_str()),
        ("brightness_down", b.brightness_down.as_str()),
        ("toggle_backlight", b.toggle_backlight.as_str()),
        ("toggle_overlay", b.toggle_overlay.as_str()),
        ("toggle_mic_mute", b.toggle_mic_mute.as_str()),
        ("cycle_audio_output", b.cycle_audio_output.as_str()),
    ]
}

fn resolve_hotkey_action(bindings: &HotkeyBindings, pressed: &Shortcut) -> Option<&'static str> {
    for (action, raw) in hotkey_entries(bindings) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(parsed) = Shortcut::from_str(trimmed) {
            if &parsed == pressed {
                return Some(action);
            }
        }
    }
    None
}

/// Unregisters all existing global shortcuts and registers the 6 configured bindings.
/// Empty strings (`""`) are treated as intentionally disabled and skipped cleanly.
pub fn register_all_hotkeys(
    app: &tauri::AppHandle,
    bindings: &HotkeyBindings,
) -> Vec<HotkeyStatus> {
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        log::debug!("Failed to unregister existing global hotkeys: {e}");
    }

    let mut statuses = Vec::with_capacity(6);
    for (action, raw) in hotkey_entries(bindings) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            statuses.push(HotkeyStatus {
                action: action.to_string(),
                shortcut: String::new(),
                registered: false,
                error: None,
            });
            continue;
        }
        let parsed = match Shortcut::from_str(trimmed) {
            Ok(s) => s,
            Err(e) => {
                let msg = format!("Invalid shortcut '{trimmed}': {e}");
                log::warn!("Failed to parse global hotkey {action} ({trimmed}): {msg}");
                statuses.push(HotkeyStatus {
                    action: action.to_string(),
                    shortcut: trimmed.to_string(),
                    registered: false,
                    error: Some(msg),
                });
                continue;
            }
        };
        match gs.register(parsed) {
            Ok(()) => {
                statuses.push(HotkeyStatus {
                    action: action.to_string(),
                    shortcut: trimmed.to_string(),
                    registered: true,
                    error: None,
                });
            }
            Err(e) => {
                let msg = e.to_string();
                log::warn!("Failed to register global hotkey {action} ({trimmed}): {msg}");
                statuses.push(HotkeyStatus {
                    action: action.to_string(),
                    shortcut: trimmed.to_string(),
                    registered: false,
                    error: Some(msg),
                });
            }
        }
    }
    statuses
}

fn normalize_lang(lang: &str) -> &'static str {
    Language::from_str_lossy(lang).as_str()
}

fn tr(lang: &str, key: &str) -> &'static str {
    match (Language::from_str_lossy(lang), key) {
        (Language::En, "menu_open") => "Open DeviceHUB",
        (Language::Ru, "menu_open") => "Открыть DeviceHUB",
        (Language::Uk, "menu_open") => "Відкрити DeviceHUB",

        (Language::En, "menu_tray_icons") => "Show battery icons in tray",
        (Language::Ru, "menu_tray_icons") => "Иконки заряда в трее",
        (Language::Uk, "menu_tray_icons") => "Іконки заряду в панелі задач",

        (Language::En, "menu_battery_strip") => "Battery overlay (Ctrl+Alt+B)",
        (Language::Ru, "menu_battery_strip") => "Оверлей заряда (Ctrl+Alt+B)",
        (Language::Uk, "menu_battery_strip") => "Віджет заряду (Ctrl+Alt+B)",

        (Language::En, "menu_bright_100") => "Keyboard: 100%",
        (Language::Ru, "menu_bright_100") => "Клавиатура: 100%",
        (Language::Uk, "menu_bright_100") => "Клавіатура: 100%",

        (Language::En, "menu_bright_66") => "Keyboard: 66%",
        (Language::Ru, "menu_bright_66") => "Клавиатура: 66%",
        (Language::Uk, "menu_bright_66") => "Клавіатура: 66%",

        (Language::En, "menu_bright_33") => "Keyboard: 33%",
        (Language::Ru, "menu_bright_33") => "Клавиатура: 33%",
        (Language::Uk, "menu_bright_33") => "Клавіатура: 33%",

        (Language::En, "menu_bright_0") => "Keyboard: Off (0%)",
        (Language::Ru, "menu_bright_0") => "Клавиатура: Выкл (0%)",
        (Language::Uk, "menu_bright_0") => "Клавіатура: Вимк (0%)",

        (Language::En, "menu_quit") => "Exit",
        (Language::Ru, "menu_quit") => "Выход",
        (Language::Uk, "menu_quit") => "Вихід",

        (Language::En, "tooltip_main") => "DeviceHUB — RGB & Peripheral Control",
        (Language::Ru, "tooltip_main") => "DeviceHUB — RGB и периферия",
        (Language::Uk, "tooltip_main") => "DeviceHUB — RGB та периферія",

        (Language::En, "headset") => "Headset",
        (Language::Ru, "headset") => "Гарнитура",
        (Language::Uk, "headset") => "Гарнітура",

        (Language::En, "mouse") => "Mouse",
        (Language::Ru, "mouse") => "Мышь",
        (Language::Uk, "mouse") => "Мишка",

        (Language::En, "charging") => " (charging)",
        (Language::Ru, "charging") => " (заряжается)",
        (Language::Uk, "charging") => " (заряджається)",

        (Language::En, "charging_bare") => "Charging",
        (Language::Ru, "charging_bare") => "Заряжается",
        (Language::Uk, "charging_bare") => "Заряджається",

        (Language::En, "low_batt_title") => "DeviceHUB — Low Headset Battery",
        (Language::Ru, "low_batt_title") => "DeviceHUB — Низкий заряд гарнитуры",
        (Language::Uk, "low_batt_title") => "DeviceHUB — Низький заряд гарнітури",

        _ => "",
    }
}

fn format_low_battery_body(lang: &str, device_name: &str, pct: u8) -> String {
    match Language::from_str_lossy(lang) {
        Language::En => format!("{device_name}: {pct}% battery remaining!"),
        Language::Ru => format!("{device_name}: осталось {pct}% заряда!"),
        Language::Uk => format!("{device_name}: залишилось {pct}% заряду!"),
    }
}

fn mouse_battery_eq(a: &MouseBatteryInfo, b: &MouseBatteryInfo) -> bool {
    a.connected == b.connected && a.percent == b.percent && a.state == b.state
}

fn headset_battery_eq(a: &HeadsetBatteryInfo, b: &HeadsetBatteryInfo) -> bool {
    a.detected == b.detected
        && a.device_name == b.device_name
        && a.percent == b.percent
        && a.source == b.source
        && a.connection_type == b.connection_type
        && a.is_charging == b.is_charging
}

#[derive(Default)]
struct TrayRenderCache {
    main_tooltip: String,
    headset_state: Option<(bool, Option<u8>, bool)>,
    headset_tooltip: String,
    mouse_state: Option<(bool, Option<u8>, bool)>,
    mouse_tooltip: String,
}

struct TrayMenuHandles {
    open: MenuItem<Wry>,
    battery_strip: CheckMenuItem<Wry>,
    tray_icons: CheckMenuItem<Wry>,
    bright_100: MenuItem<Wry>,
    bright_66: MenuItem<Wry>,
    bright_33: MenuItem<Wry>,
    bright_0: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    last_lang: Mutex<String>,
    last_checked: Mutex<bool>,
    last_strip_checked: Mutex<bool>,
    render_cache: Mutex<TrayRenderCache>,
}

impl TrayMenuHandles {
    fn sync(&self, lang: &str, show_tray_icons: bool, show_strip: bool) {
        let norm = normalize_lang(lang);
        let lang_changed = {
            let mut last = lock_unpoisoned(&self.last_lang);
            if last.as_str() != norm {
                *last = norm.to_string();
                true
            } else {
                false
            }
        };

        if lang_changed {
            if let Err(e) = self.open.set_text(tr(norm, "menu_open")) {
                log::debug!("Failed to update tray menu text (open): {e}");
            }
            if let Err(e) = self.battery_strip.set_text(tr(norm, "menu_battery_strip")) {
                log::debug!("Failed to update tray menu text (battery_strip): {e}");
            }
            if let Err(e) = self.tray_icons.set_text(tr(norm, "menu_tray_icons")) {
                log::debug!("Failed to update tray menu text (tray_icons): {e}");
            }
            if let Err(e) = self.bright_100.set_text(tr(norm, "menu_bright_100")) {
                log::debug!("Failed to update tray menu text (bright_100): {e}");
            }
            if let Err(e) = self.bright_66.set_text(tr(norm, "menu_bright_66")) {
                log::debug!("Failed to update tray menu text (bright_66): {e}");
            }
            if let Err(e) = self.bright_33.set_text(tr(norm, "menu_bright_33")) {
                log::debug!("Failed to update tray menu text (bright_33): {e}");
            }
            if let Err(e) = self.bright_0.set_text(tr(norm, "menu_bright_0")) {
                log::debug!("Failed to update tray menu text (bright_0): {e}");
            }
            if let Err(e) = self.quit.set_text(tr(norm, "menu_quit")) {
                log::debug!("Failed to update tray menu text (quit): {e}");
            }
        }

        let checked_changed = {
            let mut last = lock_unpoisoned(&self.last_checked);
            if *last != show_tray_icons {
                *last = show_tray_icons;
                true
            } else {
                false
            }
        };

        if checked_changed {
            if let Err(e) = self.tray_icons.set_checked(show_tray_icons) {
                log::debug!("Failed to update tray checkbox state: {e}");
            }
        }

        let strip_changed = {
            let mut last = lock_unpoisoned(&self.last_strip_checked);
            if *last != show_strip {
                *last = show_strip;
                true
            } else {
                false
            }
        };

        if strip_changed {
            if let Err(e) = self.battery_strip.set_checked(show_strip) {
                log::debug!("Failed to update battery strip checkbox state: {e}");
            }
        }
    }
}

pub fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if let Err(e) = window.unminimize() {
            log::debug!("window.unminimize failed: {e}");
        }
        if let Err(e) = window.show() {
            log::warn!("window.show failed: {e}");
        }
        if let Err(e) = window.set_focus() {
            log::debug!("window.set_focus failed: {e}");
        }
    }
    if let Err(e) = app.emit("window-visibility-changed", true) {
        log::debug!("Failed to emit window-visibility-changed(true): {e}");
    }
}

fn handle_tray_left_click(tray: &TrayIcon<Wry>, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        show_main_window(tray.app_handle());
    }
}

fn spawn_brightness_action<F>(app: &tauri::AppHandle, label: &'static str, op: F)
where
    F: FnOnce(&AppState) -> Result<u8, String> + Send + 'static,
{
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app_handle.state::<AppState>();
        match op(&state) {
            Ok(pct) => {
                if let Err(e) = app_handle.emit("brightness-changed", pct) {
                    log::debug!("Failed to emit brightness-changed ({label}): {e}");
                }
            }
            Err(e) => {
                log::warn!("Brightness action '{label}' failed: {e}");
            }
        }
    });
}

fn toggle_taskbar_battery_strip(app: &tauri::AppHandle) {
    let (next, cfg_snapshot) = {
        let st = app.state::<AppState>();
        let mut cfg = lock_unpoisoned(&st.config);
        cfg.taskbar_strip_enabled = !cfg.taskbar_strip_enabled;
        (cfg.taskbar_strip_enabled, cfg.clone())
    };
    let batt = lock_unpoisoned(&app.state::<AppState>().battery_summary).clone();
    app.state::<AppState>().schedule_save(cfg_snapshot);
    update_tray_displays(app, &batt.headset, &batt.mouse);
    if let Err(e) = app.emit("taskbar-strip-changed", next) {
        log::debug!("Failed to emit taskbar-strip-changed: {e}");
    }
}

fn toggle_tray_battery_icons(app: &tauri::AppHandle) {
    let (next, cfg_snapshot) = {
        let st = app.state::<AppState>();
        let mut cfg = lock_unpoisoned(&st.config);
        cfg.show_taskbar_widget = !cfg.show_taskbar_widget;
        (cfg.show_taskbar_widget, cfg.clone())
    };
    let batt = {
        let st = app.state::<AppState>();
        let snap = lock_unpoisoned(&st.battery_summary).clone();
        snap
    };
    app.state::<AppState>().schedule_save(cfg_snapshot);
    update_tray_displays(app, &batt.headset, &batt.mouse);
    if let Err(e) = app.emit("widget-visibility-changed", next) {
        log::debug!("Failed to emit widget-visibility-changed: {e}");
    }
}

pub fn update_tray_displays(app: &tauri::AppHandle, h: &HeadsetBatteryInfo, m: &MouseBatteryInfo) {
    let (show_tray_icons, show_strip, lang) = {
        let st = app.state::<AppState>();
        let cfg = lock_unpoisoned(&st.config);
        (
            cfg.show_taskbar_widget,
            cfg.taskbar_strip_enabled,
            cfg.language.clone(),
        )
    };

    let menus = app.try_state::<TrayMenuHandles>();
    if let Some(m_handles) = &menus {
        m_handles.sync(&lang, show_tray_icons, show_strip);
    }

    let headset_label = tr(&lang, "headset");
    let mouse_label = tr(&lang, "mouse");
    let charging_label = tr(&lang, "charging");
    let charging_bare = tr(&lang, "charging_bare");

    let mut main_tip = String::with_capacity(96);
    main_tip.push_str(tr(&lang, "tooltip_main"));
    let mouse_charging = m.state.as_deref() == Some("charging");
    if m.connected {
        if let Some(mp) = m.percent {
            let chg = if mouse_charging { charging_label } else { "" };
            let _ = write!(&mut main_tip, " | {mouse_label}: {mp}%{chg}");
        }
    }
    if let Some(hp) = h.percent {
        let hname = h.device_name.as_deref().unwrap_or(headset_label);
        let chg = if h.is_charging { charging_label } else { "" };
        let _ = write!(&mut main_tip, " | {hname}: {hp}%{chg}");
    } else if h.detected && h.is_charging {
        let hname = h.device_name.as_deref().unwrap_or(headset_label);
        let _ = write!(&mut main_tip, " | {hname}: ⚡ {charging_bare}");
    }

    let h_vis = show_tray_icons && h.percent.is_some();
    let h_key = (h_vis, h.percent, h.is_charging);
    let mut h_tip = String::with_capacity(64);
    if h_vis {
        if let Some(hp) = h.percent {
            let hname = h.device_name.as_deref().unwrap_or(headset_label);
            let chg = if h.is_charging { charging_label } else { "" };
            let _ = write!(&mut h_tip, "{hname}: {hp}%{chg}");
        }
    }

    let m_vis = show_tray_icons && m.connected && m.percent.is_some();
    let m_key = (m_vis, m.percent, mouse_charging);
    let mut m_tip = String::with_capacity(48);
    if m_vis {
        if let Some(mp) = m.percent {
            let chg = if mouse_charging { charging_label } else { "" };
            let _ = write!(&mut m_tip, "{mouse_label}: {mp}%{chg}");
        }
    }

    let mut cache_guard = menus
        .as_ref()
        .map(|m_handles| lock_unpoisoned(&m_handles.render_cache));

    if let Some(tray) = app.tray_by_id("main-tray") {
        let update_tip = cache_guard
            .as_ref()
            .map(|c| c.main_tooltip != main_tip)
            .unwrap_or(true);
        if update_tip {
            if let Err(e) = tray.set_tooltip(Some(&main_tip)) {
                log::debug!("Failed to set main tray tooltip: {e}");
            } else if let Some(c) = cache_guard.as_mut() {
                c.main_tooltip = main_tip;
            }
        }
    }

    // Only show headset battery tray icon when a headset battery (BT or 2.4GHz USB HID) is detected
    if let Some(ht) = app.tray_by_id("headset-batt-tray") {
        let prev = cache_guard.as_ref().and_then(|c| c.headset_state);
        let vis_changed = prev.map(|(v, _, _)| v != h_vis).unwrap_or(true);
        let icon_changed = prev
            .map(|(_, p, c)| p != h.percent || c != h.is_charging)
            .unwrap_or(true);
        let tip_changed = cache_guard
            .as_ref()
            .map(|c| c.headset_tooltip != h_tip)
            .unwrap_or(true);

        if vis_changed {
            if let Err(e) = ht.set_visible(h_vis) {
                log::debug!("Failed to set headset tray visibility: {e}");
            }
        }
        if h_vis {
            if let Some(hp) = h.percent {
                if vis_changed || icon_changed {
                    if let Err(e) = ht.set_icon(Some(render_battery_badge(
                        Some(hp),
                        TrayDeviceKind::Headset,
                    ))) {
                        log::debug!("Failed to set headset tray icon: {e}");
                    }
                }
                if tip_changed {
                    if let Err(e) = ht.set_tooltip(Some(&h_tip)) {
                        log::debug!("Failed to set headset tray tooltip: {e}");
                    } else if let Some(c) = cache_guard.as_mut() {
                        c.headset_tooltip = h_tip;
                    }
                }
            }
        }
        if let Some(c) = cache_guard.as_mut() {
            c.headset_state = Some(h_key);
        }
    }

    // Only show mouse battery tray icon when a wireless battery-reporting mouse is connected
    if let Some(mt) = app.tray_by_id("mouse-batt-tray") {
        let prev = cache_guard.as_ref().and_then(|c| c.mouse_state);
        let vis_changed = prev.map(|(v, _, _)| v != m_vis).unwrap_or(true);
        let icon_changed = prev
            .map(|(_, p, c)| p != m.percent || c != mouse_charging)
            .unwrap_or(true);
        let tip_changed = cache_guard
            .as_ref()
            .map(|c| c.mouse_tooltip != m_tip)
            .unwrap_or(true);

        if vis_changed {
            if let Err(e) = mt.set_visible(m_vis) {
                log::debug!("Failed to set mouse tray visibility: {e}");
            }
        }
        if m_vis {
            if let Some(mp) = m.percent {
                if vis_changed || icon_changed {
                    if let Err(e) =
                        mt.set_icon(Some(render_battery_badge(Some(mp), TrayDeviceKind::Mouse)))
                    {
                        log::debug!("Failed to set mouse tray icon: {e}");
                    }
                }
                if tip_changed {
                    if let Err(e) = mt.set_tooltip(Some(&m_tip)) {
                        log::debug!("Failed to set mouse tray tooltip: {e}");
                    } else if let Some(c) = cache_guard.as_mut() {
                        c.mouse_tooltip = m_tip;
                    }
                }
            }
        }
        if let Some(c) = cache_guard.as_mut() {
            c.mouse_state = Some(m_key);
        }
    }

    sync_taskbar_strip(app);
}

struct TaskbarStripRuntime {
    history: Mutex<BatteryHistoryStore>,
    extra_bt: Mutex<Vec<BluetoothBatteryDevice>>,
    laptop: Mutex<Option<(u8, bool)>>,
    last_telemetry: Mutex<SystemTelemetry>,
}

/// Wakes the background telemetry/mic updater thread immediately after preferences change.
pub fn wake_telemetry_worker(app: &tauri::AppHandle) {
    let st = app.state::<AppState>();
    let (lock, cvar) = &*st.telemetry_notify;
    let mut seq = lock_unpoisoned(lock);
    *seq = seq.wrapping_add(1);
    cvar.notify_all();
}

/// Pushes the latest configuration and telemetry snapshot to the standalone draggable
/// temperature / CPU / RAM OSD overlay.
pub fn sync_telemetry_overlay(app: &tauri::AppHandle, fresh_telemetry: Option<SystemTelemetry>) {
    let st = app.state::<AppState>();
    let Some(overlay) = lock_unpoisoned(&st.telemetry_overlay).clone() else {
        return;
    };

    let telemetry = if let Some(t) = fresh_telemetry {
        if let Some(runtime) = app.try_state::<TaskbarStripRuntime>() {
            *lock_unpoisoned(&runtime.last_telemetry) = t.clone();
        }
        t
    } else if let Some(runtime) = app.try_state::<TaskbarStripRuntime>() {
        lock_unpoisoned(&runtime.last_telemetry).clone()
    } else {
        SystemTelemetry::default()
    };

    let (enabled, show_cpu_ram, show_gpu_temp, bg_mode, theme, saved_pos) = {
        let cfg = lock_unpoisoned(&st.config);
        (
            cfg.telemetry_overlay_enabled,
            cfg.taskbar_strip_show_cpu_ram,
            cfg.taskbar_strip_show_gpu_temp,
            cfg.telemetry_overlay_bg.clone(),
            cfg.theme.clone(),
            cfg.telemetry_overlay_pos,
        )
    };

    overlay.update(
        enabled,
        show_cpu_ram,
        show_gpu_temp,
        telemetry,
        &bg_mode,
        &theme,
        saved_pos,
    );
}

#[derive(Default)]
struct GameProfileBaseline {
    active_rule_id: Option<String>,
    prev_keyboard_profile: Option<usize>,
    prev_power_plan: Option<String>,
    prev_gamepad_emulation: Option<String>,
}

fn handle_foreground_change(
    app: &tauri::AppHandle,
    baseline: &Mutex<GameProfileBaseline>,
    raw_exe: String,
) {
    let exe = raw_exe.trim().to_ascii_lowercase();
    if exe.is_empty() || exe == "devicehub.exe" || exe == "devicehub" {
        return;
    }

    let st = app.state::<AppState>();
    let (matched_rule, current_kb_profile, current_emu_target) = {
        let cfg = lock_unpoisoned(&st.config);
        (
            match_game_profile(&cfg.game_profiles, &exe).cloned(),
            cfg.active_profile,
            cfg.gamepad.emulation_target.clone(),
        )
    };

    enum Transition {
        None,
        Activate {
            rule: crate::game_profiles::GameProfileRule,
            capture_baseline: bool,
        },
        Restore {
            prev_kb: Option<usize>,
            prev_plan: Option<String>,
            prev_emu: Option<String>,
        },
    }

    let transition = {
        let guard = lock_unpoisoned(baseline);
        match matched_rule {
            Some(rule) => {
                if guard.active_rule_id.as_deref() == Some(rule.id.as_str()) {
                    Transition::None
                } else {
                    Transition::Activate {
                        capture_baseline: guard.active_rule_id.is_none(),
                        rule,
                    }
                }
            }
            None => {
                if guard.active_rule_id.is_some() {
                    Transition::Restore {
                        prev_kb: guard.prev_keyboard_profile,
                        prev_plan: guard.prev_power_plan.clone(),
                        prev_emu: guard.prev_gamepad_emulation.clone(),
                    }
                } else {
                    Transition::None
                }
            }
        }
    };

    match transition {
        Transition::None => {}
        Transition::Activate {
            rule,
            capture_baseline,
        } => {
            if capture_baseline {
                let prev_plan = if rule.power_plan.is_some() {
                    Some(get_game_mode_status().power_plan)
                } else {
                    None
                };
                let mut guard = lock_unpoisoned(baseline);
                guard.prev_keyboard_profile = if rule.keyboard_profile.is_some() {
                    Some(current_kb_profile)
                } else {
                    None
                };
                guard.prev_power_plan = prev_plan;
                guard.prev_gamepad_emulation = if rule.gamepad_emulation.is_some() {
                    Some(current_emu_target)
                } else {
                    None
                };
                guard.active_rule_id = Some(rule.id.clone());
            } else {
                let mut guard = lock_unpoisoned(baseline);
                if guard.prev_keyboard_profile.is_none() && rule.keyboard_profile.is_some() {
                    guard.prev_keyboard_profile = Some(current_kb_profile);
                }
                if guard.prev_power_plan.is_none() && rule.power_plan.is_some() {
                    guard.prev_power_plan = Some(get_game_mode_status().power_plan);
                }
                if guard.prev_gamepad_emulation.is_none() && rule.gamepad_emulation.is_some() {
                    guard.prev_gamepad_emulation = Some(current_emu_target);
                }
                guard.active_rule_id = Some(rule.id.clone());
            }

            if let Some(idx) = rule.keyboard_profile {
                let kb_opt = {
                    let cfg = lock_unpoisoned(&st.config);
                    cfg.profiles.get(idx).cloned()
                };
                if let Some(kb) = kb_opt {
                    if let Err(e) = apply_keyboard_config_serialized(&st, &kb) {
                        log::warn!("Game profile '{}' keyboard apply failed: {e}", rule.name);
                    }
                }
            }
            if let Some(b) = rule.monitor_brightness {
                let count = set_all_monitors_brightness(b);
                log::debug!(
                    "Game profile '{}' set {count} monitor(s) to {b}%",
                    rule.name
                );
            }
            if let Some(ref plan) = rule.power_plan {
                if let Err(e) = set_power_plan(plan) {
                    log::warn!(
                        "Game profile '{}' power plan '{}' failed: {e}",
                        rule.name,
                        plan
                    );
                }
            }
            if let Some(ref emu) = rule.gamepad_emulation {
                if let Err(e) = st.gamepad_runtime.set_emulation(emu, None) {
                    log::warn!(
                        "Game profile '{}' gamepad emulation '{}' failed: {e}",
                        rule.name,
                        emu
                    );
                }
            }
            if let Some(ref audio_id) = rule.audio_output_id {
                if let Err(e) = set_default_audio_output(audio_id) {
                    log::warn!(
                        "Game profile '{}' audio output switch failed: {e}",
                        rule.name
                    );
                }
            }

            let evt = ActiveGameProfileEvent {
                active: true,
                rule_id: Some(rule.id),
                rule_name: Some(rule.name),
                exe_name: Some(rule.exe_name),
            };
            *lock_unpoisoned(&st.active_game_profile) = evt.clone();
            if let Err(e) = app.emit("active-game-profile-changed", &evt) {
                log::debug!("Failed to emit active-game-profile-changed: {e}");
            }
        }
        Transition::Restore {
            prev_kb,
            prev_plan,
            prev_emu,
        } => {
            {
                let mut guard = lock_unpoisoned(baseline);
                *guard = GameProfileBaseline::default();
            }

            if let Some(idx) = prev_kb {
                let kb_opt = {
                    let cfg = lock_unpoisoned(&st.config);
                    cfg.profiles.get(idx).cloned()
                };
                if let Some(kb) = kb_opt {
                    if let Err(e) = apply_keyboard_config_serialized(&st, &kb) {
                        log::warn!("Game profile restore keyboard failed: {e}");
                    }
                }
            }
            if let Some(ref plan) = prev_plan {
                if plan != "custom" {
                    if let Err(e) = set_power_plan(plan) {
                        log::warn!("Game profile restore power plan '{plan}' failed: {e}");
                    }
                }
            }
            if let Some(ref emu) = prev_emu {
                if let Err(e) = st.gamepad_runtime.set_emulation(emu, None) {
                    log::warn!("Game profile restore gamepad emulation '{emu}' failed: {e}");
                }
            }

            let evt = ActiveGameProfileEvent {
                active: false,
                rule_id: None,
                rule_name: None,
                exe_name: None,
            };
            *lock_unpoisoned(&st.active_game_profile) = evt.clone();
            if let Err(e) = app.emit("active-game-profile-changed", &evt) {
                log::debug!("Failed to emit active-game-profile-changed (restore): {e}");
            }
        }
    }
}

/// Rebuilds the live multi-device battery list (mouse, headset, extra Bluetooth devices,
/// laptop battery), records 12-hour history samples, and pushes the snapshot to the native
/// Win32 taskbar strip + hover card. (Temperature / CPU / RAM live on the separate
/// `TelemetryOverlayHandle`!)
pub fn sync_taskbar_strip(app: &tauri::AppHandle) {
    let Some(runtime) = app.try_state::<TaskbarStripRuntime>() else {
        return;
    };
    let st = app.state::<AppState>();
    let Some(widget) = lock_unpoisoned(&st.taskbar_widget).clone() else {
        return;
    };
    let (enabled, show_bt_extras, show_laptop, show_mic_mute, bg, theme, saved_pos, lang, batt) = {
        let cfg = lock_unpoisoned(&st.config);
        let batt = lock_unpoisoned(&st.battery_summary).clone();
        (
            cfg.taskbar_strip_enabled,
            cfg.taskbar_strip_show_bt_extras,
            cfg.taskbar_strip_show_laptop,
            cfg.taskbar_strip_show_mic_mute,
            StripBackground::from_str_lossy(&cfg.taskbar_strip_bg),
            cfg.theme_enum(),
            cfg.taskbar_strip_pos,
            cfg.language_enum(),
            batt,
        )
    };

    widget.set_extra_flags(false, false, show_mic_mute);

    if !enabled {
        widget.update(false, lang, bg, theme, saved_pos, Vec::new());
        return;
    }

    let mut history = lock_unpoisoned(&runtime.history);
    let mut items: Vec<TaskbarBatteryItem> = Vec::new();

    // 1. Wireless Mouse (Attack Shark)
    if batt.mouse.connected {
        if let Some(pct) = batt.mouse.percent {
            let charging = batt.mouse.state.as_deref() == Some("charging");
            let key = "mouse:attack_shark".to_string();
            history.record(&key, pct, charging);
            items.push(TaskbarBatteryItem {
                name: "Attack Shark X11".to_string(),
                kind: BatteryDeviceKind::Mouse,
                percent: pct,
                charging,
                connection: "2.4 GHz".to_string(),
                samples: history.samples_for(&key),
                estimated_minutes: history.estimate_minutes(&key, charging),
                key,
            });
        }
    }

    // 2. Primary Headset (2.4 GHz USB HID or Bluetooth)
    let mut primary_headset_lower: Option<String> = None;
    if batt.headset.detected {
        if let Some(pct) = batt.headset.percent {
            let name = batt
                .headset
                .device_name
                .clone()
                .unwrap_or_else(|| tr(lang.as_str(), "headset").to_string());
            primary_headset_lower = Some(name.to_lowercase());
            let key = format!("headset:{}", name.to_lowercase());
            let conn = batt
                .headset
                .connection_type
                .clone()
                .unwrap_or_else(|| batt.headset.source.clone());
            history.record(&key, pct, batt.headset.is_charging);
            items.push(TaskbarBatteryItem {
                name,
                kind: BatteryDeviceKind::Headset,
                percent: pct,
                charging: batt.headset.is_charging,
                connection: conn,
                samples: history.samples_for(&key),
                estimated_minutes: history.estimate_minutes(&key, batt.headset.is_charging),
                key,
            });
        }
    }

    // 3. Extra Bluetooth devices (gamepads, phones, speakers, keyboards, secondary audio)
    if show_bt_extras {
        let extras = lock_unpoisoned(&runtime.extra_bt).clone();
        for dev in extras {
            let lower = dev.name.to_lowercase();
            if primary_headset_lower.as_deref() == Some(lower.as_str()) {
                continue;
            }
            let key = format!("bt:{lower}");
            history.record(&key, dev.percent, false);
            items.push(TaskbarBatteryItem {
                name: dev.name,
                kind: dev.kind,
                percent: dev.percent,
                charging: false,
                connection: "Bluetooth".to_string(),
                samples: history.samples_for(&key),
                estimated_minutes: history.estimate_minutes(&key, false),
                key,
            });
        }
    }

    // 4. Laptop system battery
    if show_laptop {
        if let Some((pct, charging)) = *lock_unpoisoned(&runtime.laptop) {
            let key = "laptop:system".to_string();
            let name = match lang {
                Language::En => "Laptop Battery",
                Language::Ru => "Батарея ноутбука",
                Language::Uk => "Батарея ноутбука",
            };
            let conn = if charging { "AC Power" } else { "Battery" };
            history.record(&key, pct, charging);
            items.push(TaskbarBatteryItem {
                name: name.to_string(),
                kind: BatteryDeviceKind::Laptop,
                percent: pct,
                charging,
                connection: conn.to_string(),
                samples: history.samples_for(&key),
                estimated_minutes: history.estimate_minutes(&key, charging),
                key,
            });
        }
    }

    drop(history);
    widget.update(true, lang, bg, theme, saved_pos, items);
}

pub fn run() {
    logging::init_logging();
    log::info!("Starting DeviceHUB v{APP_VERSION}");

    // A2: Clean up stale OTA artifacts from previous updates
    backends::system::cleanup_ota_artifacts();

    // C6: Keep Windows autostart registry command pointing at the current executable + --minimized
    if let Err(e) = backends::system::ensure_autostart_path_current() {
        log::warn!("Failed to verify autostart registry path: {e}");
    }

    let start_minimized = std::env::args().any(|a| a.eq_ignore_ascii_case("--minimized"));

    let loaded_cfg = AppConfig::load();
    let initial_lang = loaded_cfg.language.clone();
    let initial_show_icons = loaded_cfg.show_taskbar_widget;
    let initial_show_strip = loaded_cfg.taskbar_strip_enabled;

    let config_saver = ConfigSaver::start();
    let dual_engine = DualEffectEngine::start();
    let gamepad_runtime = GamepadRuntime::start(loaded_cfg.gamepad.clone());
    let input_tester = Arc::new(InputTesterRuntime::new());
    let active_game_profile = Arc::new(Mutex::new(ActiveGameProfileEvent {
        active: false,
        rule_id: None,
        rule_name: None,
        exe_name: None,
    }));
    let telemetry_notify = Arc::new((Mutex::new(0u64), Condvar::new()));
    let initial_restore_charge_limit = if loaded_cfg.restore_on_startup {
        loaded_cfg.battery_charge_limit
    } else {
        None
    };

    if loaded_cfg.restore_on_startup {
        if let Err(e) = apply_keyboard_config(&dual_engine, &loaded_cfg.keyboard) {
            log::warn!("Failed to restore keyboard config on startup: {e}");
        }
    }

    if let Some(limit) = initial_restore_charge_limit {
        let _ = thread::Builder::new()
            .name("asus-charge-limit-restore".into())
            .spawn(move || {
                let tuf = AsusTufController::new();
                if tuf.is_connected() {
                    if let Err(e) = tuf.set_battery_charge_limit(limit) {
                        log::warn!("Failed to restore ASUS battery charge limit ({limit}%): {e}");
                    } else {
                        log::info!("Restored ASUS battery charge limit to {limit}%");
                    }
                }
            });
    }

    let battery_summary = Arc::new(Mutex::new(BatterySummary::default()));

    let app = tauri::Builder::default()
        .manage(AppState {
            config: Mutex::new(loaded_cfg),
            config_saver,
            dual_engine,
            gamepad_runtime,
            input_tester,
            taskbar_widget: Mutex::new(None),
            telemetry_overlay: Mutex::new(None),
            active_game_profile,
            game_watcher: Mutex::new(None),
            telemetry_notify,
            keyboard_apply_lock: Arc::new(Mutex::new(())),
            battery_summary: Arc::clone(&battery_summary),
            last_update_check: Mutex::new(None),
            hotkey_status: Mutex::new(Vec::new()),
        })
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let bindings = {
                        let st = app.state::<AppState>();
                        let cfg = lock_unpoisoned(&st.config);
                        cfg.hotkey_bindings.clone()
                    };
                    match resolve_hotkey_action(&bindings, shortcut) {
                        Some("brightness_up") => {
                            spawn_brightness_action(app, "hotkey_up", |st| {
                                commands::step_keyboard_brightness_shared(st, 10)
                            });
                        }
                        Some("brightness_down") => {
                            spawn_brightness_action(app, "hotkey_down", |st| {
                                commands::step_keyboard_brightness_shared(st, -10)
                            });
                        }
                        Some("toggle_backlight") => {
                            spawn_brightness_action(
                                app,
                                "hotkey_toggle",
                                commands::toggle_keyboard_backlight_shared,
                            );
                        }
                        Some("toggle_overlay") => {
                            toggle_taskbar_battery_strip(app);
                        }
                        Some("toggle_mic_mute") => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn_blocking(move || {
                                match toggle_default_mic_mute() {
                                    Ok(muted) => {
                                        let widget_opt = {
                                            let st = app_handle.state::<AppState>();
                                            let guard = lock_unpoisoned(&st.taskbar_widget);
                                            guard.clone()
                                        };
                                        if let Some(widget) = widget_opt {
                                            widget.set_mic_muted(muted);
                                        }
                                        if let Err(e) = app_handle.emit("mic-mute-changed", muted) {
                                            log::debug!("Failed to emit mic-mute-changed: {e}");
                                        }
                                    }
                                    Err(e) => {
                                        log::warn!("Hotkey toggle_mic_mute failed: {e}");
                                    }
                                }
                            });
                        }
                        Some("cycle_audio_output") => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn_blocking(move || {
                                match cycle_default_audio_output() {
                                    Ok(dev) => {
                                        if let Err(e) =
                                            app_handle.emit("audio-output-changed", &dev)
                                        {
                                            log::debug!("Failed to emit audio-output-changed: {e}");
                                        }
                                    }
                                    Err(e) => {
                                        log::warn!("Hotkey cycle_audio_output failed: {e}");
                                    }
                                }
                            });
                        }
                        _ => {}
                    }
                })
                .build(),
        )
        .setup(move |app| {
            app.state::<AppState>()
                .gamepad_runtime
                .attach_app_handle(app.handle().clone());

            // C6 + B2: Start silently in the tray when launched with --minimized
            if start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    if let Err(e) = window.hide() {
                        log::warn!("Failed to hide main window for --minimized launch: {e}");
                    }
                }
                if let Err(e) = app.emit("window-visibility-changed", false) {
                    log::debug!("Failed to emit window-visibility-changed(false): {e}");
                }
            }

            // C7: Register all configured global hotkeys individually and record statuses
            let initial_bindings = {
                let st = app.state::<AppState>();
                let cfg = lock_unpoisoned(&st.config);
                cfg.hotkey_bindings.clone()
            };
            let hotkey_statuses = register_all_hotkeys(app.handle(), &initial_bindings);
            *lock_unpoisoned(&app.state::<AppState>().hotkey_status) = hotkey_statuses;

            // D2: Localized main System Tray menu with CheckMenuItem
            let lang = normalize_lang(&initial_lang);
            let open_i = MenuItem::with_id(app, "open", tr(lang, "menu_open"), true, None::<&str>)?;
            let strip_i = CheckMenuItem::with_id(
                app,
                "toggle_battery_strip",
                tr(lang, "menu_battery_strip"),
                true,
                initial_show_strip,
                None::<&str>,
            )?;
            let icons_i = CheckMenuItem::with_id(
                app,
                "toggle_tray_icons",
                tr(lang, "menu_tray_icons"),
                true,
                initial_show_icons,
                None::<&str>,
            )?;
            let b_100 = MenuItem::with_id(
                app,
                "bright_100",
                tr(lang, "menu_bright_100"),
                true,
                None::<&str>,
            )?;
            let b_66 = MenuItem::with_id(
                app,
                "bright_66",
                tr(lang, "menu_bright_66"),
                true,
                None::<&str>,
            )?;
            let b_33 = MenuItem::with_id(
                app,
                "bright_33",
                tr(lang, "menu_bright_33"),
                true,
                None::<&str>,
            )?;
            let b_0 = MenuItem::with_id(
                app,
                "bright_0",
                tr(lang, "menu_bright_0"),
                true,
                None::<&str>,
            )?;
            let quit_i = MenuItem::with_id(app, "quit", tr(lang, "menu_quit"), true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[
                    &open_i, &strip_i, &icons_i, &b_100, &b_66, &b_33, &b_0, &quit_i,
                ],
            )?;

            app.manage(TrayMenuHandles {
                open: open_i,
                battery_strip: strip_i,
                tray_icons: icons_i,
                bright_100: b_100,
                bright_66: b_66,
                bright_33: b_33,
                bright_0: b_0,
                quit: quit_i,
                last_lang: Mutex::new(lang.to_string()),
                last_checked: Mutex::new(initial_show_icons),
                last_strip_checked: Mutex::new(initial_show_strip),
                render_cache: Mutex::new(TrayRenderCache::default()),
            });

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .tooltip(tr(lang, "tooltip_main"))
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "toggle_battery_strip" => toggle_taskbar_battery_strip(app),
                    "toggle_tray_icons" => toggle_tray_battery_icons(app),
                    "bright_100" => spawn_brightness_action(app, "bright_100", |st| {
                        commands::set_keyboard_brightness_shared(st, 100)
                    }),
                    "bright_66" => spawn_brightness_action(app, "bright_66", |st| {
                        commands::set_keyboard_brightness_shared(st, 66)
                    }),
                    "bright_33" => spawn_brightness_action(app, "bright_33", |st| {
                        commands::set_keyboard_brightness_shared(st, 33)
                    }),
                    "bright_0" => spawn_brightness_action(app, "bright_0", |st| {
                        commands::set_keyboard_brightness_shared(st, 0)
                    }),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(handle_tray_left_click);

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder.build(app)?;

            // Native Windows Taskbar Tray Icon #2: Headset Battery % (hidden until battery detected)
            let h_tray = TrayIconBuilder::with_id("headset-batt-tray")
                .icon(render_battery_badge(None, TrayDeviceKind::Headset))
                .tooltip(tr(lang, "headset"))
                .on_tray_icon_event(handle_tray_left_click)
                .build(app)?;
            if let Err(e) = h_tray.set_visible(false) {
                log::debug!("Failed to hide initial headset tray icon: {e}");
            }

            // Native Windows Taskbar Tray Icon #3: Mouse Battery % (hidden until wireless mouse battery detected)
            let m_tray = TrayIconBuilder::with_id("mouse-batt-tray")
                .icon(render_battery_badge(None, TrayDeviceKind::Mouse))
                .tooltip(tr(lang, "mouse"))
                .on_tray_icon_event(handle_tray_left_click)
                .build(app)?;
            if let Err(e) = m_tray.set_visible(false) {
                log::debug!("Failed to hide initial mouse tray icon: {e}");
            }

            // B4: Thread 1 — Attack Shark HID interrupt-IN battery & DPI listener
            let app_mouse = app.handle().clone();
            thread::spawn(move || {
                let mut buf = [0u8; 16];
                let mut last_mouse_info: Option<MouseBatteryInfo> = None;
                let mut backoff_secs = MOUSE_BACKOFF_MIN_SECS;
                let mut synced_live_once = false;

                loop {
                    let mut devices = AttackSharkController::open_all_vendor_collections();
                    if devices.is_empty() {
                        synced_live_once = false;
                        let disconnected = MouseBatteryInfo {
                            connected: false,
                            percent: None,
                            state: None,
                        };
                        let changed = last_mouse_info
                            .as_ref()
                            .map(|prev| !mouse_battery_eq(prev, &disconnected))
                            .unwrap_or(false);
                        if changed {
                            let summary = {
                                let st = app_mouse.state::<AppState>();
                                let mut bg = lock_unpoisoned(&st.battery_summary);
                                bg.mouse = disconnected.clone();
                                bg.clone()
                            };
                            if let Err(e) = app_mouse.emit("battery-summary-changed", &summary) {
                                log::debug!(
                                    "Failed to emit battery-summary-changed (mouse disconnect): {e}"
                                );
                            }
                            update_tray_displays(&app_mouse, &summary.headset, &summary.mouse);
                        }
                        last_mouse_info = Some(disconnected);

                        thread::sleep(Duration::from_secs(backoff_secs));
                        backoff_secs = (backoff_secs * 2).min(MOUSE_BACKOFF_MAX_SECS);
                        continue;
                    }

                    backoff_secs = MOUSE_BACKOFF_MIN_SECS;

                    let (initial_connected, should_emit_connect) = {
                        let st = app_mouse.state::<AppState>();
                        let mut bg = lock_unpoisoned(&st.battery_summary);
                        let was_connected = bg.mouse.connected;
                        bg.mouse.connected = true;
                        let snap = bg.clone();
                        let need_emit = !was_connected
                            || last_mouse_info
                                .as_ref()
                                .map(|prev| !mouse_battery_eq(prev, &snap.mouse))
                                .unwrap_or(true);
                        (snap, need_emit)
                    };
                    if should_emit_connect {
                        if let Err(e) =
                            app_mouse.emit("battery-summary-changed", &initial_connected)
                        {
                            log::debug!(
                                "Failed to emit battery-summary-changed (mouse connect): {e}"
                            );
                        }
                        update_tray_displays(
                            &app_mouse,
                            &initial_connected.headset,
                            &initial_connected.mouse,
                        );
                        last_mouse_info = Some(initial_connected.mouse);
                    }

                    'poll: loop {
                        if devices.is_empty() {
                            break 'poll;
                        }
                        let mut idx = 0usize;
                        while idx < devices.len() {
                            let timeout_ms = if devices.len() <= 1 { 200 } else { 40 };
                            match devices[idx].read_timeout(&mut buf, timeout_ms) {
                                Ok(0) => {
                                    idx += 1;
                                    continue;
                                }
                                Ok(n) => {
                                    idx += 1;
                                    // First packet after connect/wake proves mouse RF link is awake:
                                    // trigger a one-shot live DPI + polling rate sync so Overview never stays on sleep-stale cache.
                                    if !synced_live_once && n >= 4 && buf[0] == 0x03 {
                                        synced_live_once = true;
                                        let app_wake = app_mouse.clone();
                                        tauri::async_runtime::spawn_blocking(move || {
                                            let st = app_wake.state::<AppState>();
                                            let cached_batt =
                                                lock_unpoisoned(&st.battery_summary).mouse.clone();
                                            let saved = lock_unpoisoned(&st.config).mouse.clone();
                                            let ctrl = AttackSharkController::new();
                                            let fallback =
                                                crate::backends::attack_shark::MouseStatus {
                                                    connected: true,
                                                    model: ctrl.device_name(),
                                                    connection_mode: "2.4GHz / USB".into(),
                                                    polling_rate_hz: saved.polling_rate_hz,
                                                    battery_percent: cached_batt.percent,
                                                    battery_state: cached_batt.state.clone(),
                                                    dpi: saved.dpi,
                                                    lighting: saved.lighting,
                                                };
                                            let partial = ctrl.read_status_partial();
                                            let (mut live, any_live_read_ok) =
                                                AttackSharkController::merge_status_with_fallback(
                                                    &partial,
                                                    &fallback,
                                                );
                                            if live.battery_percent.is_none() {
                                                live.battery_percent = cached_batt.percent;
                                                live.battery_state = cached_batt.state;
                                            }
                                            if any_live_read_ok {
                                                let cfg_snapshot = {
                                                    let mut cfg = lock_unpoisoned(&st.config);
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
                                                st.schedule_save(cfg_snapshot);
                                                let resp = crate::commands::MouseStatusResponse {
                                                    status: live,
                                                    from_cache: false,
                                                };
                                                if let Err(e) =
                                                    app_wake.emit("mouse-status-changed", &resp)
                                                {
                                                    log::debug!(
                                                        "Failed to emit mouse-status-changed (wake sync): {e}"
                                                    );
                                                }
                                            }
                                        });
                                    }
                                    if let Some((pct, state_str)) =
                                        AttackSharkController::parse_battery_event(&buf[..n])
                                    {
                                        let next = MouseBatteryInfo {
                                            connected: true,
                                            percent: Some(pct),
                                            state: Some(state_str),
                                        };
                                        let changed = last_mouse_info
                                            .as_ref()
                                            .map(|prev| !mouse_battery_eq(prev, &next))
                                            .unwrap_or(true);
                                        if changed {
                                            let prev_pct = last_mouse_info
                                                .as_ref()
                                                .and_then(|prev| prev.percent);
                                            let summary = {
                                                let st = app_mouse.state::<AppState>();
                                                let mut bg = lock_unpoisoned(&st.battery_summary);
                                                bg.mouse = next.clone();
                                                bg.clone()
                                            };
                                            if let Err(e) = app_mouse
                                                .emit("battery-summary-changed", &summary)
                                            {
                                                log::debug!(
                                                    "Failed to emit battery-summary-changed (mouse update): {e}"
                                                );
                                            }
                                            update_tray_displays(
                                                &app_mouse,
                                                &summary.headset,
                                                &summary.mouse,
                                            );
                                            if let Some(pct) = next.percent {
                                                if prev_pct != Some(pct) {
                                                    commands::sync_mouse_battery_led_if_enabled(
                                                        &app_mouse.state::<AppState>(),
                                                        pct,
                                                    );
                                                }
                                            }
                                            last_mouse_info = Some(next);
                                        }
                                    }

                                    if let Some(stage_0based) =
                                        AttackSharkController::parse_dpi_cycle_event(&buf[..n])
                                    {
                                        let st = app_mouse.state::<AppState>();
                                        let (clamped_stage, dpi_val, cfg_snapshot) = {
                                            let mut cfg = lock_unpoisoned(&st.config);
                                            let max_idx = cfg.mouse.dpi.stages.len().saturating_sub(1);
                                            let clamped = (stage_0based as usize).min(max_idx) as u8;
                                            cfg.mouse.dpi.current_stage = clamped;
                                            let dpi = cfg
                                                .mouse
                                                .dpi
                                                .stages
                                                .get(clamped as usize)
                                                .map(|s| s.dpi);
                                            (clamped, dpi, cfg.clone())
                                        };
                                        st.schedule_save(cfg_snapshot);
                                        let payload = serde_json::json!({
                                            "current_stage": clamped_stage,
                                            "dpi": dpi_val,
                                        });
                                        if let Err(e) = app_mouse.emit("mouse-dpi-changed", &payload) {
                                            log::debug!(
                                                "Failed to emit mouse-dpi-changed: {e}"
                                            );
                                        }
                                    }

                                    if let Some(profile) =
                                        AttackSharkController::parse_profile_changed_event(&buf[..n])
                                    {
                                        let app_refresh = app_mouse.clone();
                                        tauri::async_runtime::spawn_blocking(move || {
                                            let st = app_refresh.state::<AppState>();
                                            let cached_batt =
                                                lock_unpoisoned(&st.battery_summary).mouse.clone();
                                            let saved = lock_unpoisoned(&st.config).mouse.clone();
                                            let ctrl = AttackSharkController::new();
                                            let fallback = crate::backends::attack_shark::MouseStatus {
                                                connected: true,
                                                model: ctrl.device_name(),
                                                connection_mode: "2.4GHz / USB".into(),
                                                polling_rate_hz: saved.polling_rate_hz,
                                                battery_percent: cached_batt.percent,
                                                battery_state: cached_batt.state.clone(),
                                                dpi: saved.dpi,
                                                lighting: saved.lighting,
                                            };
                                            let partial = ctrl.read_status_partial();
                                            let (mut live, any_live_read_ok) =
                                                AttackSharkController::merge_status_with_fallback(
                                                    &partial,
                                                    &fallback,
                                                );
                                            live.dpi.profile = profile;
                                            if live.battery_percent.is_none() {
                                                live.battery_percent = cached_batt.percent;
                                                live.battery_state = cached_batt.state;
                                            }
                                            if any_live_read_ok {
                                                let cfg_snapshot = {
                                                    let mut cfg = lock_unpoisoned(&st.config);
                                                    if let Some(hz) = partial.polling_rate_hz {
                                                        cfg.mouse.polling_rate_hz = hz;
                                                    }
                                                    if let Some(dpi) = partial.dpi {
                                                        cfg.mouse.dpi = dpi;
                                                    }
                                                    if let Some(lighting) = partial.lighting {
                                                        cfg.mouse.lighting = lighting;
                                                    }
                                                    cfg.mouse.dpi.profile = profile;
                                                    cfg.clone()
                                                };
                                                st.schedule_save(cfg_snapshot);
                                            }
                                            let resp = crate::commands::MouseStatusResponse {
                                                status: live,
                                                from_cache: !any_live_read_ok,
                                            };
                                            if let Err(e) =
                                                app_refresh.emit("mouse-status-changed", &resp)
                                            {
                                                log::debug!(
                                                    "Failed to emit mouse-status-changed: {e}"
                                                );
                                            }
                                        });
                                    }
                                }
                                Err(e) => {
                                    log::debug!(
                                        "Attack Shark HID read_timeout failed on handle {idx} (dropping handle): {e}"
                                    );
                                    devices.swap_remove(idx);
                                    if devices.is_empty() {
                                        break 'poll;
                                    }
                                }
                            }
                        }
                    }
                }
            });

            // Spawn native Win32 taskbar battery strip + 12h hover card
            let app_for_widget = app.handle().clone();
            let app_for_pos = app.handle().clone();
            let strip_widget = Arc::new(TaskbarWidgetHandle::spawn(
                Arc::new(move || {
                    show_main_window(&app_for_widget);
                }),
                Arc::new(move |new_pos| {
                    let st = app_for_pos.state::<AppState>();
                    let cfg_snapshot = {
                        let mut cfg = lock_unpoisoned(&st.config);
                        cfg.taskbar_strip_pos = new_pos;
                        cfg.clone()
                    };
                    st.schedule_save(cfg_snapshot);
                }),
            ));
            *lock_unpoisoned(&app.state::<AppState>().taskbar_widget) = Some(strip_widget);

            // Spawn standalone draggable Win32 telemetry overlay (GPU Temp / CPU / RAM)
            let app_for_telem_pos = app.handle().clone();
            let telemetry_overlay = Arc::new(TelemetryOverlayHandle::spawn(move |new_pos| {
                let st = app_for_telem_pos.state::<AppState>();
                let cfg_snapshot = {
                    let mut cfg = lock_unpoisoned(&st.config);
                    cfg.telemetry_overlay_pos = new_pos;
                    cfg.clone()
                };
                st.schedule_save(cfg_snapshot);
            }));
            *lock_unpoisoned(&app.state::<AppState>().telemetry_overlay) = Some(telemetry_overlay);

            app.manage(TaskbarStripRuntime {
                history: Mutex::new(BatteryHistoryStore::new()),
                extra_bt: Mutex::new(Vec::new()),
                laptop: Mutex::new(query_laptop_battery()),
                last_telemetry: Mutex::new(SystemTelemetry::default()),
            });
            sync_taskbar_strip(app.handle());
            sync_telemetry_overlay(app.handle(), None);

            // Thread 3 — Opt-in telemetry overlay & mic-mute badge updater (0% CPU when disabled)
            let app_telem = app.handle().clone();
            let telem_notify = Arc::clone(&app.state::<AppState>().telemetry_notify);
            if let Err(e) = thread::Builder::new()
                .name("devicehub-telemetry-updater".into())
                .spawn(move || {
                    let mut reader = TelemetryReader::new();
                    let mut last_seq = 0u64;

                    loop {
                        let (
                            telem_enabled,
                            show_cpu_ram,
                            show_gpu_temp,
                            strip_enabled,
                            show_mic_mute,
                        ) = {
                            let st = app_telem.state::<AppState>();
                            let cfg = lock_unpoisoned(&st.config);
                            (
                                cfg.telemetry_overlay_enabled,
                                cfg.taskbar_strip_show_cpu_ram,
                                cfg.taskbar_strip_show_gpu_temp,
                                cfg.taskbar_strip_enabled,
                                cfg.taskbar_strip_show_mic_mute,
                            )
                        };

                        if telem_enabled && (show_cpu_ram || show_gpu_temp) {
                            let mut snap = reader.sample(show_cpu_ram, show_gpu_temp);
                            if show_cpu_ram && snap.cpu_percent.is_none() {
                                thread::sleep(Duration::from_millis(200));
                                snap = reader.sample(show_cpu_ram, show_gpu_temp);
                            }
                            sync_telemetry_overlay(&app_telem, Some(snap));
                        } else {
                            // Clear prev_cpu baseline when inactive so zero Win32/NVML APIs run.
                            let _ = reader.sample(false, false);
                            sync_telemetry_overlay(&app_telem, Some(SystemTelemetry::default()));
                        }

                        if strip_enabled && show_mic_mute {
                            let muted = is_default_mic_muted();
                            let widget_opt = {
                                let st = app_telem.state::<AppState>();
                                let guard = lock_unpoisoned(&st.taskbar_widget);
                                guard.clone()
                            };
                            if let Some(widget) = widget_opt {
                                widget.set_mic_muted(muted);
                            }
                        }

                        let (lock, cvar) = &*telem_notify;
                        let guard = lock_unpoisoned(lock);
                        if *guard == last_seq {
                            let (after, _) = cvar
                                .wait_timeout(guard, Duration::from_secs(TELEMETRY_POLL_SECS))
                                .unwrap_or_else(|e| e.into_inner());
                            last_seq = *after;
                        } else {
                            last_seq = *guard;
                        }
                    }
                })
            {
                log::warn!("Failed to spawn telemetry updater thread: {e}");
            }

            // Event-driven per-game auto-profile foreground watcher (0% idle CPU)
            let app_gp = app.handle().clone();
            let baseline = Arc::new(Mutex::new(GameProfileBaseline::default()));
            match ForegroundWatcher::start(Arc::new(move |exe| {
                handle_foreground_change(&app_gp, &baseline, exe);
            })) {
                Ok(watcher) => {
                    *lock_unpoisoned(&app.state::<AppState>().game_watcher) = Some(watcher);
                }
                Err(e) => {
                    log::warn!("Failed to start per-game foreground watcher: {e}");
                }
            }

            // B1: Thread 2 — Headset, extra Bluetooth & laptop battery monitor with adaptive backoff
            let app_headset = app.handle().clone();
            thread::spawn(move || {
                let mut alerted_low = false;
                let mut last_headset_info: Option<HeadsetBatteryInfo> = None;
                let mut backoff_idx: usize = 0;

                loop {
                    let preferred_id = {
                        let st = app_headset.state::<AppState>();
                        let cfg = lock_unpoisoned(&st.config);
                        cfg.preferred_headset_id.clone()
                    };
                    let preferred_name = active_headset_name(preferred_id.as_deref());
                    let h_info = read_headset_battery(preferred_name.as_deref());
                    let all_bt = query_all_bluetooth_battery_devices();
                    let laptop_batt = query_laptop_battery();

                    if let Some(runtime) = app_headset.try_state::<TaskbarStripRuntime>() {
                        *lock_unpoisoned(&runtime.extra_bt) = all_bt;
                        *lock_unpoisoned(&runtime.laptop) = laptop_batt;
                    }

                    let (notify_enabled, threshold, lang, changed, summary) = {
                        let st = app_headset.state::<AppState>();
                        let changed = last_headset_info
                            .as_ref()
                            .map(|prev| !headset_battery_eq(prev, &h_info))
                            .unwrap_or(true);
                        let summary = {
                            let mut bg = lock_unpoisoned(&st.battery_summary);
                            if changed {
                                bg.headset = h_info.clone();
                            }
                            bg.clone()
                        };
                        let cfg = lock_unpoisoned(&st.config);
                        (
                            cfg.headset_low_battery_notify,
                            cfg.headset_low_battery_threshold,
                            cfg.language.clone(),
                            changed,
                            summary,
                        )
                    };

                    if changed {
                        if let Err(e) = app_headset.emit("headset-battery-changed", &h_info) {
                            log::debug!("Failed to emit headset-battery-changed: {e}");
                        }
                        if let Err(e) = app_headset.emit("battery-summary-changed", &summary) {
                            log::debug!(
                                "Failed to emit battery-summary-changed (headset update): {e}"
                            );
                        }
                        update_tray_displays(&app_headset, &summary.headset, &summary.mouse);
                        last_headset_info = Some(h_info.clone());
                    } else {
                        sync_taskbar_strip(&app_headset);
                    }

                    if let Some(pct) = h_info.percent {
                        if notify_enabled && pct <= threshold && !alerted_low {
                            let dev = h_info
                                .device_name
                                .as_deref()
                                .unwrap_or_else(|| tr(&lang, "headset"));
                            let title = tr(&lang, "low_batt_title");
                            let body = format_low_battery_body(&lang, dev, pct);
                            if let Err(e) = send_windows_notification(title, &body) {
                                log::warn!("Failed to send low-battery notification: {e}");
                            }
                            alerted_low = true;
                        } else if pct > threshold.saturating_add(5) {
                            alerted_low = false;
                        }
                    } else {
                        alerted_low = false;
                    }

                    let sleep_secs = if h_info.detected || h_info.percent.is_some() {
                        backoff_idx = 0;
                        HEADSET_CONNECTED_POLL_SECS
                    } else {
                        let secs = HEADSET_BACKOFF_SECS[backoff_idx];
                        backoff_idx = (backoff_idx + 1).min(HEADSET_BACKOFF_SECS.len() - 1);
                        secs
                    };

                    thread::sleep(Duration::from_secs(sleep_secs));
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize =
                    lock_unpoisoned(&window.app_handle().state::<AppState>().config)
                        .minimize_to_tray;
                if minimize {
                    api.prevent_close();
                    if let Err(e) = window.hide() {
                        log::warn!("Failed to hide main window to tray: {e}");
                    }
                    if let Err(e) = window
                        .app_handle()
                        .emit("window-visibility-changed", false)
                    {
                        log::debug!("Failed to emit window-visibility-changed(false): {e}");
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_overview,
            commands::set_tuf_rgb,
            commands::set_tuf_brightness,
            commands::set_tuf_power_flags,
            commands::select_profile,
            commands::save_preset,
            commands::delete_preset,
            commands::get_mouse_status,
            commands::apply_mouse_dpi,
            commands::apply_mouse_lighting,
            commands::apply_mouse_polling,
            commands::get_mouse_buttons,
            commands::apply_mouse_buttons,
            commands::get_bloody_status,
            commands::set_bloody_brightness,
            commands::apply_bloody_dpi,
            commands::apply_bloody_polling,
            commands::list_configurable_mice,
            commands::apply_native_mouse_dpi,
            commands::apply_native_mouse_polling,
            commands::get_motospeed_status,
            commands::apply_motospeed_rgb,
            commands::set_autostart,
            commands::check_updates,
            commands::install_ota_update,
            commands::open_release_url,
            commands::list_audio_devices,
            commands::set_audio_volume,
            commands::set_audio_mute,
            commands::get_headset_battery,
            commands::get_battery_summary,
            commands::set_taskbar_widget_visible,
            commands::show_main_app,
            commands::test_low_battery_notification,
            commands::scan_openrgb,
            commands::set_openrgb_color,
            commands::set_openrgb_split_color,
            commands::sync_all_rgb,
            commands::update_app_preferences,
            commands::get_presence,
            commands::open_logs_folder,
            commands::get_windows_mouse_settings,
            commands::apply_windows_mouse_settings,
            commands::scan_connected_peripherals,
            commands::scan_native_rgb_devices,
            commands::apply_native_rgb,
            commands::get_gamepad_status,
            commands::set_gamepad_stream_enabled,
            commands::apply_gamepad_config,
            commands::set_gamepad_emulation,
            commands::trigger_gamepad_rumble,
            commands::calibrate_gamepad_gyro,
            commands::open_vigem_download_url,
            commands::list_audio_app_sessions,
            commands::set_audio_app_volume,
            commands::set_audio_app_mute,
            commands::set_default_audio_output,
            commands::cycle_default_audio_output,
            commands::get_mic_mute_status,
            commands::toggle_mic_mute,
            commands::list_monitors,
            commands::set_monitor_brightness,
            commands::set_monitor_contrast,
            commands::set_input_tester_enabled,
            commands::reset_input_tester,
            commands::set_input_tester_threshold,
            commands::set_asus_charge_limit,
            commands::get_game_mode_status,
            commands::set_power_plan,
            commands::set_sticky_filter_hotkeys_disabled,
            commands::list_running_apps,
            commands::save_game_profile,
            commands::delete_game_profile,
            commands::get_active_game_profile,
            commands::update_hotkey_bindings,
            commands::reset_hotkey_bindings,
            commands::export_config_json,
            commands::import_config_json,
        ])
        .build(tauri::generate_context!())
        .expect("error while building DeviceHUB");

    // A4: Flush & shut down background runtimes, overlays, watcher, config saver, and logs on exit
    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { .. } => {
            app_handle.state::<AppState>().flush_config();
        }
        RunEvent::Exit => {
            let st = app_handle.state::<AppState>();
            st.input_tester.shutdown();
            if let Some(watcher) = lock_unpoisoned(&st.game_watcher).take() {
                watcher.shutdown();
            }
            if let Some(overlay) = lock_unpoisoned(&st.telemetry_overlay).take() {
                overlay.shutdown();
            }
            if let Some(widget) = lock_unpoisoned(&st.taskbar_widget).take() {
                widget.shutdown();
            }
            st.gamepad_runtime.shutdown();
            st.shutdown_config();
            logging::flush_logs();
        }
        _ => {}
    });
}
