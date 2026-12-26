pub mod backends;
pub mod battery_history;
pub mod commands;
pub mod config;
pub mod drivers;
pub mod logging;
pub mod taskbar_widget;
pub mod traits;
pub mod tray_badge;

use crate::backends::attack_shark::{AttackSharkController, MouseBatteryInfo};
use crate::backends::audio::active_headset_name;
use crate::backends::battery::{
    query_all_bluetooth_battery_devices, query_laptop_battery, read_headset_battery,
    send_windows_notification, BluetoothBatteryDevice, HeadsetBatteryInfo,
};
use crate::backends::system::APP_VERSION;
use crate::battery_history::{BatteryDeviceKind, BatteryHistoryStore, TaskbarBatteryItem};
use crate::commands::{
    apply_keyboard_config, lock_unpoisoned, AppState, BatterySummary, DualEffectEngine,
    GamepadRuntime, HotkeyStatus,
};
use crate::config::{AppConfig, ConfigSaver};
use crate::taskbar_widget::{StripBackground, TaskbarWidgetHandle};
use crate::traits::{Language, TrayDeviceKind};
use crate::tray_badge::render_battery_badge;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, RunEvent, WindowEvent, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const MOUSE_BACKOFF_MIN_SECS: u64 = 4;
const MOUSE_BACKOFF_MAX_SECS: u64 = 15;
const HEADSET_CONNECTED_POLL_SECS: u64 = 30;
const HEADSET_BACKOFF_SECS: [u64; 4] = [25, 60, 180, 300];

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
    widget: TaskbarWidgetHandle,
}

/// Rebuilds the live multi-device battery list (mouse, headset, extra Bluetooth devices,
/// laptop battery), records 12-hour history samples, and pushes the snapshot to the native
/// Win32 taskbar strip + hover card.
pub fn sync_taskbar_strip(app: &tauri::AppHandle) {
    let Some(runtime) = app.try_state::<TaskbarStripRuntime>() else {
        return;
    };
    let (enabled, show_bt_extras, show_laptop, bg, theme, saved_pos, lang, batt) = {
        let st = app.state::<AppState>();
        let cfg = lock_unpoisoned(&st.config);
        let batt = lock_unpoisoned(&st.battery_summary).clone();
        (
            cfg.taskbar_strip_enabled,
            cfg.taskbar_strip_show_bt_extras,
            cfg.taskbar_strip_show_laptop,
            StripBackground::from_str_lossy(&cfg.taskbar_strip_bg),
            cfg.theme_enum(),
            cfg.taskbar_strip_pos,
            cfg.language_enum(),
            batt,
        )
    };

    if !enabled {
        runtime
            .widget
            .update(false, lang, bg, theme, saved_pos, Vec::new());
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
    runtime
        .widget
        .update(true, lang, bg, theme, saved_pos, items);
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
    if loaded_cfg.restore_on_startup {
        if let Err(e) = apply_keyboard_config(&dual_engine, &loaded_cfg.keyboard) {
            log::warn!("Failed to restore keyboard config on startup: {e}");
        }
    }

    let battery_summary = Arc::new(Mutex::new(BatterySummary::default()));

    let app = tauri::Builder::default()
        .manage(AppState {
            config: Mutex::new(loaded_cfg),
            config_saver,
            dual_engine,
            gamepad_runtime,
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
                    let up = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowUp);
                    let down =
                        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowDown);
                    let toggle =
                        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyL);
                    let toggle_strip =
                        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyB);

                    if shortcut == &up {
                        spawn_brightness_action(app, "hotkey_up", |st| {
                            commands::step_keyboard_brightness_shared(st, 10)
                        });
                    } else if shortcut == &down {
                        spawn_brightness_action(app, "hotkey_down", |st| {
                            commands::step_keyboard_brightness_shared(st, -10)
                        });
                    } else if shortcut == &toggle {
                        spawn_brightness_action(
                            app,
                            "hotkey_toggle",
                            commands::toggle_keyboard_backlight_shared,
                        );
                    } else if shortcut == &toggle_strip {
                        toggle_taskbar_battery_strip(app);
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

            // C7: Register global hotkeys individually and record statuses
            let shortcuts = [
                (
                    "Ctrl+Alt+Up",
                    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowUp),
                ),
                (
                    "Ctrl+Alt+Down",
                    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowDown),
                ),
                (
                    "Ctrl+Alt+L",
                    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyL),
                ),
                (
                    "Ctrl+Alt+B",
                    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyB),
                ),
            ];
            let gs = app.global_shortcut();
            let mut hotkey_statuses = Vec::with_capacity(shortcuts.len());
            for (label, shortcut) in shortcuts {
                match gs.register(shortcut) {
                    Ok(()) => {
                        hotkey_statuses.push(HotkeyStatus {
                            shortcut: label.to_string(),
                            registered: true,
                            error: None,
                        });
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        log::warn!("Failed to register global hotkey {label}: {msg}");
                        hotkey_statuses.push(HotkeyStatus {
                            shortcut: label.to_string(),
                            registered: false,
                            error: Some(msg),
                        });
                    }
                }
            }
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

            // B4: Thread 1 — Attack Shark HID interrupt-IN battery listener
            let app_mouse = app.handle().clone();
            thread::spawn(move || {
                let mut buf = [0u8; 16];
                let mut last_mouse_info: Option<MouseBatteryInfo> = None;
                let mut backoff_secs = MOUSE_BACKOFF_MIN_SECS;

                loop {
                    let devices = AttackSharkController::open_all_vendor_collections();
                    if devices.is_empty() {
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
                        for dev in &devices {
                            match dev.read_timeout(&mut buf, 500) {
                                Ok(0) => continue,
                                Ok(n) => {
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
                                }
                                Err(e) => {
                                    log::debug!(
                                        "Attack Shark HID read_timeout failed (re-scanning): {e}"
                                    );
                                    break 'poll;
                                }
                            }
                        }
                    }
                }
            });

            // Spawn native Win32 taskbar battery strip + 12h hover card
            let app_for_widget = app.handle().clone();
            let app_for_pos = app.handle().clone();
            let strip_widget = TaskbarWidgetHandle::spawn(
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
            );
            app.manage(TaskbarStripRuntime {
                history: Mutex::new(BatteryHistoryStore::new()),
                extra_bt: Mutex::new(Vec::new()),
                laptop: Mutex::new(query_laptop_battery()),
                widget: strip_widget,
            });
            sync_taskbar_strip(app.handle());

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
        ])
        .build(tauri::generate_context!())
        .expect("error while building DeviceHUB");

    // A4: Flush & shut down debounced ConfigSaver (and flush logs) on exit so pending writes are never lost
    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { .. } => {
            app_handle.state::<AppState>().flush_config();
        }
        RunEvent::Exit => {
            app_handle.state::<AppState>().gamepad_runtime.shutdown();
            if let Some(runtime) = app_handle.try_state::<TaskbarStripRuntime>() {
                runtime.widget.shutdown();
            }
            app_handle.state::<AppState>().shutdown_config();
            logging::flush_logs();
        }
        _ => {}
    });
}
