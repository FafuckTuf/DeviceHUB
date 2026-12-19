pub mod backends;
pub mod commands;
pub mod config;
pub mod traits;
pub mod tray_badge;

use crate::backends::attack_shark::{AttackSharkController, MouseBatteryInfo};
use crate::backends::audio::AudioController;
use crate::backends::battery::{
    read_headset_battery, send_windows_notification, HeadsetBatteryInfo,
};
use crate::commands::{apply_keyboard_config, AppState, BatterySummary, DualEffectEngine};
use crate::config::AppConfig;
use crate::tray_badge::render_battery_tray_icon;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn step_brightness(app: &tauri::AppHandle, delta: i16) {
    let state = app.state::<AppState>();
    let kb = {
        let mut cfg = state.config.lock().unwrap();
        let next = (cfg.keyboard.brightness as i16 + delta).clamp(0, 100) as u8;
        cfg.keyboard.brightness = next;
        let _ = cfg.save();
        cfg.keyboard.clone()
    };
    let _ = apply_keyboard_config(&state.dual_engine, &kb);
    let _ = app.emit("brightness-changed", kb.brightness);
}

fn toggle_backlight(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let kb = {
        let mut cfg = state.config.lock().unwrap();
        let next = if cfg.keyboard.brightness > 0 { 0 } else { 100 };
        cfg.keyboard.brightness = next;
        let _ = cfg.save();
        cfg.keyboard.clone()
    };
    let _ = apply_keyboard_config(&state.dual_engine, &kb);
    let _ = app.emit("brightness-changed", kb.brightness);
}

fn set_tray_brightness(app: &tauri::AppHandle, pct: u8) {
    let state = app.state::<AppState>();
    let kb = {
        let mut cfg = state.config.lock().unwrap();
        cfg.keyboard.brightness = pct.min(100);
        let _ = cfg.save();
        cfg.keyboard.clone()
    };
    let _ = apply_keyboard_config(&state.dual_engine, &kb);
    let _ = app.emit("brightness-changed", kb.brightness);
}

fn toggle_tray_battery_icons(app: &tauri::AppHandle) {
    let next = {
        let st = app.state::<AppState>();
        let mut cfg = st.config.lock().unwrap();
        cfg.show_taskbar_widget = !cfg.show_taskbar_widget;
        let _ = cfg.save();
        cfg.show_taskbar_widget
    };
    if let Some(t) = app.tray_by_id("headset-batt-tray") {
        let _ = t.set_visible(next);
    }
    if let Some(t) = app.tray_by_id("mouse-batt-tray") {
        let _ = t.set_visible(next);
    }
    let _ = app.emit("widget-visibility-changed", next);
}

fn update_tray_displays(app: &tauri::AppHandle, h: &HeadsetBatteryInfo, m: &MouseBatteryInfo) {
    let show_tray_icons = app
        .state::<AppState>()
        .config
        .lock()
        .unwrap()
        .show_taskbar_widget;

    if let Some(tray) = app.tray_by_id("main-tray") {
        let mut parts = vec!["ASUSlightHub".to_string()];
        if let Some(mp) = m.percent {
            parts.push(format!("🖱 {mp}%"));
        }
        if let Some(hp) = h.percent {
            let hname = h.device_name.as_deref().unwrap_or("Гарнітура");
            parts.push(format!("🎧 {hname}: {hp}%"));
        }
        let _ = tray.set_tooltip(Some(&parts.join(" | ")));
    }

    // Only show headset battery tray icon when a Bluetooth headset battery is actually detected
    if let Some(ht) = app.tray_by_id("headset-batt-tray") {
        let vis = show_tray_icons && h.percent.is_some();
        let _ = ht.set_visible(vis);
        if vis {
            let _ = ht.set_icon(Some(render_battery_tray_icon(h.percent, false)));
            let tip = format!(
                "🎧 {}: {}%",
                h.device_name.as_deref().unwrap_or("Гарнітура"),
                h.percent.unwrap_or(0)
            );
            let _ = ht.set_tooltip(Some(&tip));
        }
    }

    // Only show mouse battery tray icon when a wireless battery-reporting mouse is connected
    if let Some(mt) = app.tray_by_id("mouse-batt-tray") {
        let vis = show_tray_icons && m.connected && m.percent.is_some();
        let _ = mt.set_visible(vis);
        if vis {
            let _ = mt.set_icon(Some(render_battery_tray_icon(m.percent, true)));
            let chg = if m.state.as_deref() == Some("charging") {
                " (заряджається)"
            } else {
                ""
            };
            let tip = format!("🖱 Мишка: {}%{chg}", m.percent.unwrap_or(0));
            let _ = mt.set_tooltip(Some(&tip));
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();

    let loaded_cfg = AppConfig::load();
    let show_tray_icons_initially = loaded_cfg.show_taskbar_widget;
    let dual_engine = DualEffectEngine::start();
    if loaded_cfg.restore_on_startup {
        let _ = apply_keyboard_config(&dual_engine, &loaded_cfg.keyboard);
    }

    let headset_battery = Arc::new(Mutex::new(HeadsetBatteryInfo::default()));
    let mouse_battery = Arc::new(Mutex::new(MouseBatteryInfo::default()));

    tauri::Builder::default()
        .manage(AppState {
            config: Mutex::new(loaded_cfg),
            dual_engine,
            headset_battery: Arc::clone(&headset_battery),
            mouse_battery: Arc::clone(&mouse_battery),
        })
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let up = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowUp);
                    let down = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowDown);
                    let toggle = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyL);

                    if shortcut == &up {
                        step_brightness(app, 10);
                    } else if shortcut == &down {
                        step_brightness(app, -10);
                    } else if shortcut == &toggle {
                        toggle_backlight(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            // Register global hotkeys
            let gs = app.global_shortcut();
            let _ = gs.register(Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::ALT),
                Code::ArrowUp,
            ));
            let _ = gs.register(Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::ALT),
                Code::ArrowDown,
            ));
            let _ = gs.register(Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::ALT),
                Code::KeyL,
            ));

            // Main System Tray menu
            let open_i = MenuItem::with_id(app, "open", "Open ASUSlightHub", true, None::<&str>)?;
            let icons_i = MenuItem::with_id(
                app,
                "toggle_tray_icons",
                "Іконки заряду в панелі задач",
                true,
                None::<&str>,
            )?;
            let b_high = MenuItem::with_id(app, "b_high", "Keyboard: 100%", true, None::<&str>)?;
            let b_med = MenuItem::with_id(app, "b_med", "Keyboard: 50%", true, None::<&str>)?;
            let b_low = MenuItem::with_id(app, "b_low", "Keyboard: 20%", true, None::<&str>)?;
            let b_off = MenuItem::with_id(app, "b_off", "Keyboard: Off (0%)", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[&open_i, &icons_i, &b_high, &b_med, &b_low, &b_off, &quit_i],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .tooltip("ASUSlightHub — RGB & Peripheral Control")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "toggle_tray_icons" => toggle_tray_battery_icons(app),
                    "b_high" => set_tray_brightness(app, 100),
                    "b_med" => set_tray_brightness(app, 50),
                    "b_low" => set_tray_brightness(app, 20),
                    "b_off" => set_tray_brightness(app, 0),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            // Native Windows Taskbar Tray Icon #2: Headset Battery % (hidden until battery detected)
            let h_tray = TrayIconBuilder::with_id("headset-batt-tray")
                .icon(render_battery_tray_icon(None, false))
                .tooltip("🎧 Гарнітура")
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;
            let _ = h_tray.set_visible(false);

            // Native Windows Taskbar Tray Icon #3: Mouse Battery % (hidden until wireless mouse battery detected)
            let m_tray = TrayIconBuilder::with_id("mouse-batt-tray")
                .icon(render_battery_tray_icon(None, true))
                .tooltip("🖱 Мишка")
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;
            let _ = m_tray.set_visible(false);
            let _ = show_tray_icons_initially;

            // Thread 1: Continuous Attack Shark X11 HID interrupt-IN battery listener
            let app_mouse = app.handle().clone();
            thread::spawn(move || {
                let mut buf = [0u8; 16];
                loop {
                    let devices = AttackSharkController::open_all_vendor_collections();
                    if devices.is_empty() {
                        let (h_info, m_info) = {
                            let st = app_mouse.state::<AppState>();
                            let mut mg = st.mouse_battery.lock().unwrap();
                            mg.connected = false;
                            mg.percent = None;
                            mg.state = None;
                            let res = (st.headset_battery.lock().unwrap().clone(), mg.clone()); res
                        };
                        update_tray_displays(&app_mouse, &h_info, &m_info);
                        thread::sleep(Duration::from_secs(4));
                        continue;
                    }

                    // Mark connected
                    {
                        let st = app_mouse.state::<AppState>();
                        let mut mg = st.mouse_battery.lock().unwrap();
                        mg.connected = true;
                    }

                    // Listen continuously for ~15s before refreshing device handles
                    for _ in 0..100 {
                        let mut updated = false;
                        for dev in &devices {
                            if let Ok(n) = dev.read(&mut buf) {
                                if let Some((pct, state_str)) =
                                    AttackSharkController::parse_battery_event(&buf[..n])
                                {
                                    let (h_info, m_info) = {
                                        let st = app_mouse.state::<AppState>();
                                        let mut mg = st.mouse_battery.lock().unwrap();
                                        mg.connected = true;
                                        mg.percent = Some(pct);
                                        mg.state = Some(state_str);
                                        let res = (st.headset_battery.lock().unwrap().clone(), mg.clone()); res
                                    };
                                    let summary = BatterySummary {
                                        headset: h_info.clone(),
                                        mouse: m_info.clone(),
                                    };
                                    let _ = app_mouse.emit("battery-summary-changed", &summary);
                                    update_tray_displays(&app_mouse, &h_info, &m_info);
                                    updated = true;
                                }
                            }
                        }
                        if updated {
                            thread::sleep(Duration::from_millis(250));
                        } else {
                            thread::sleep(Duration::from_millis(150));
                        }
                    }
                }
            });

            // Thread 2: Background Bluetooth Headset battery monitor (polls every 25s)
            let app_headset = app.handle().clone();
            thread::spawn(move || {
                let mut alerted_low = false;
                loop {
                    let active_headset = AudioController::new().list_devices().ok().and_then(|list| {
                        list.into_iter()
                            .find(|d| d.kind == "output" && d.is_headset_match)
                            .map(|d| d.name)
                    });
                    let h_info = read_headset_battery(active_headset.as_deref());

                    let (notify_enabled, threshold, m_info) = {
                        let st = app_headset.state::<AppState>();
                        *st.headset_battery.lock().unwrap() = h_info.clone();
                        let m_clone = st.mouse_battery.lock().unwrap().clone();
                        let cfg = st.config.lock().unwrap();
                        (
                            cfg.headset_low_battery_notify,
                            cfg.headset_low_battery_threshold,
                            m_clone,
                        )
                    };

                    let summary = BatterySummary {
                        headset: h_info.clone(),
                        mouse: m_info.clone(),
                    };
                    let _ = app_headset.emit("headset-battery-changed", &h_info);
                    let _ = app_headset.emit("battery-summary-changed", &summary);
                    update_tray_displays(&app_headset, &h_info, &m_info);

                    if let Some(pct) = h_info.percent {
                        if notify_enabled && pct <= threshold && !alerted_low {
                            let dev = h_info.device_name.as_deref().unwrap_or("Гарнітура");
                            let _ = send_windows_notification(
                                "ASUSlightHub — Низький заряд гарнітури",
                                &format!("{dev}: залишилось {pct}% заряду!"),
                            );
                            alerted_low = true;
                        } else if pct > threshold.saturating_add(5) {
                            alerted_low = false;
                        }
                    } else {
                        alerted_low = false;
                    }

                    thread::sleep(Duration::from_secs(25));
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize = window
                    .app_handle()
                    .state::<AppState>()
                    .config
                    .lock()
                    .unwrap()
                    .minimize_to_tray;
                if minimize {
                    api.prevent_close();
                    let _ = window.hide();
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running ASUSlightHub");
}
