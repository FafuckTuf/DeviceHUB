use crate::backends::{asus_tuf::AsusTufController, attack_shark, bloody, motospeed, usb_headset};
use crate::traits::RgbController;
use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, SetDoubleClickTime};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETMOUSE, SPI_GETMOUSESPEED,
    SPI_GETWHEELSCROLLLINES, SPI_SETMOUSE, SPI_SETMOUSESPEED, SPI_SETWHEELSCROLLLINES,
};

const HID_USAGE_PAGE_GENERIC_DESKTOP: u16 = 0x01;
const HID_USAGE_MOUSE: u16 = 0x02;
const HID_USAGE_JOYSTICK: u16 = 0x04;
const HID_USAGE_GAMEPAD: u16 = 0x05;
const HID_USAGE_KEYBOARD: u16 = 0x06;

const VID_MICROSOFT: u16 = 0x045E;
const VID_ASUS: u16 = 0x0B05;

const OPENRGB_MOUSE_VIDS: &[u16] = &[0x046D, 0x1532, 0x1B1C, 0x1038, 0x0951, 0x03F0];
const OPENRGB_KEYBOARD_VIDS: &[u16] = &[
    0x046D, 0x1532, 0x1B1C, 0x1038, 0x0951, 0x03F0, 0x0B05, 0x3151,
];

const AUDIO_PRODUCT_KEYWORDS: &[&str] = &[
    "headset",
    "headphone",
    "earbud",
    "earphone",
    "audio",
    "buds",
    "arctis",
    "blackshark",
    "barracuda",
    "kraken",
    "virtuoso",
    "void",
    "cloud",
    "onikuma",
    "gt808",
];

/// Native Windows pointer, scroll, and double-click settings paired with the primary HID mouse.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowsMouseSettings {
    pub pointer_speed: u8,
    pub enhance_pointer_precision: bool,
    pub wheel_scroll_lines: u32,
    pub double_click_ms: u32,
    pub detected_mouse_name: String,
    pub detected_mouse_vid_pid: String,
}

/// Connected USB HID or ACPI peripheral discovered for universal DeviceHUB overview.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ConnectedPeripheral {
    pub name: String,
    pub manufacturer: String,
    pub vid_pid: String,
    pub category: String,
    pub support: String,
    pub detail: String,
}

fn clamp_mouse_settings(
    pointer_speed: u8,
    wheel_scroll_lines: u32,
    double_click_ms: u32,
) -> (u8, u32, u32) {
    (
        pointer_speed.clamp(1, 20),
        wheel_scroll_lines.clamp(1, 20),
        double_click_ms.clamp(200, 900),
    )
}

#[cfg(any(windows, test))]
fn updated_mouse_params(current: [i32; 3], enhance_pointer_precision: bool) -> [i32; 3] {
    if enhance_pointer_precision {
        if current[0] == 0 && current[1] == 0 {
            [6, 10, 1]
        } else {
            [current[0], current[1], 1]
        }
    } else {
        [current[0], current[1], 0]
    }
}

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    if needle.len() > haystack.len() {
        return false;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

fn is_attack_shark_device(vid: u16, pid: u16) -> bool {
    vid == attack_shark::VENDOR_ID
        && matches!(
            pid,
            attack_shark::PID_DONGLE | attack_shark::PID_WIRED_1 | attack_shark::PID_WIRED_2
        )
}

fn support_tier_rank(support: &str) -> u8 {
    match support {
        "native_rgb" | "native_mouse" | "native_battery" => 3,
        "openrgb_ready" => 2,
        _ => 1,
    }
}

fn category_rank(category: &str) -> u8 {
    match category {
        "mouse" => 4,
        "keyboard" => 3,
        "headset" => 2,
        "controller" => 1,
        _ => 0,
    }
}

fn format_vid_pid(vid: u16, pid: u16) -> String {
    format!("{vid:04X}:{pid:04X}")
}

fn should_skip_virtual_device(vid: u16, category: &str, product_name: &str) -> bool {
    product_name.trim().is_empty()
        && ((vid == VID_MICROSOFT && category != "controller") || vid == VID_ASUS)
}

fn classify_peripheral(
    vid: u16,
    pid: u16,
    interface_number: i32,
    usage_page: u16,
    usage: u16,
    product_name: &str,
) -> Option<(&'static str, &'static str, &'static str)> {
    // 1. Known 2.4 GHz USB HID wireless headsets with dedicated battery protocols.
    if usb_headset::lookup_headset(vid, pid).is_some() {
        return Some((
            "headset",
            "native_battery",
            "2.4GHz USB HID battery telemetry",
        ));
    }

    // 2. EVision / Motospeed RGB keyboard vendor interface.
    if motospeed::is_supported_device(vid, pid, interface_number, usage_page) {
        return Some(("keyboard", "native_rgb", "Native EVision/Sonix RGB HID"));
    }

    // 3. Generic Desktop HID collections (mouse, keyboard, gamepad/joystick).
    if usage_page == HID_USAGE_PAGE_GENERIC_DESKTOP {
        match usage {
            HID_USAGE_MOUSE => {
                if is_attack_shark_device(vid, pid) {
                    return Some((
                        "mouse",
                        "native_mouse",
                        "Attack Shark DPI, RGB, polling & buttons",
                    ));
                }
                if bloody::is_bloody_vid(vid) {
                    return Some(("mouse", "native_mouse", "A4Tech Bloody backlight control"));
                }
                if crate::drivers::DriverRegistry::is_known_native_rgb_vid_pid(vid, pid) {
                    return Some(("mouse", "native_rgb", "Native USB HID RGB driver"));
                }
                if OPENRGB_MOUSE_VIDS.contains(&vid) {
                    return Some((
                        "mouse",
                        "openrgb_ready",
                        "OpenRGB-ready + Windows pointer settings",
                    ));
                }
                return Some((
                    "mouse",
                    "windows_native",
                    "Universal Windows pointer settings",
                ));
            }
            HID_USAGE_KEYBOARD => {
                if crate::drivers::DriverRegistry::is_known_native_rgb_vid_pid(vid, pid) {
                    return Some(("keyboard", "native_rgb", "Native USB HID RGB driver"));
                }
                if OPENRGB_KEYBOARD_VIDS.contains(&vid) {
                    return Some(("keyboard", "openrgb_ready", "OpenRGB-ready keyboard"));
                }
                return Some(("keyboard", "windows_native", "Standard HID keyboard"));
            }
            HID_USAGE_JOYSTICK | HID_USAGE_GAMEPAD => {
                return Some(("controller", "windows_native", "Standard HID controller"));
            }
            _ => {}
        }
    }

    // 4. Audio / headset USB dongles identified by product keywords.
    if AUDIO_PRODUCT_KEYWORDS
        .iter()
        .any(|kw| contains_ascii_ci(product_name, kw))
    {
        return Some(("headset", "windows_native", "USB audio / headset HID"));
    }

    None
}

fn default_name_for_category(category: &str, vid: u16, pid: u16) -> String {
    if let Some(spec) = usb_headset::lookup_headset(vid, pid) {
        return spec.name.to_string();
    }
    if is_attack_shark_device(vid, pid) {
        return "Attack Shark Mouse".into();
    }
    if bloody::is_bloody_vid(vid) {
        return bloody::format_model_name(pid, None);
    }
    match category {
        "mouse" => format!("USB Mouse ({vid:04X}:{pid:04X})"),
        "keyboard" => format!("USB Keyboard ({vid:04X}:{pid:04X})"),
        "headset" => format!("USB Headset ({vid:04X}:{pid:04X})"),
        "controller" => format!("Game Controller ({vid:04X}:{pid:04X})"),
        _ => format!("USB Peripheral ({vid:04X}:{pid:04X})"),
    }
}

fn merge_peripheral_entry(
    map: &mut BTreeMap<(u16, u16), ConnectedPeripheral>,
    vid: u16,
    pid: u16,
    candidate: ConnectedPeripheral,
    has_real_name: bool,
) {
    match map.get_mut(&(vid, pid)) {
        None => {
            map.insert((vid, pid), candidate);
        }
        Some(existing) => {
            let cand_rank = (
                support_tier_rank(&candidate.support),
                category_rank(&candidate.category),
            );
            let exist_rank = (
                support_tier_rank(&existing.support),
                category_rank(&existing.category),
            );
            if cand_rank > exist_rank {
                existing.category = candidate.category;
                existing.support = candidate.support;
                existing.detail = candidate.detail;
            }
            if has_real_name {
                existing.name = candidate.name;
            }
            if existing.manufacturer.is_empty() && !candidate.manufacturer.is_empty() {
                existing.manufacturer = candidate.manufacturer;
            }
        }
    }
}

#[cfg(any(windows, test))]
fn select_primary_mouse_candidate(candidates: &[(u16, u16, String)]) -> Option<(String, String)> {
    let mut best: Option<(i32, String, String)> = None;

    for (vid, pid, raw_product) in candidates {
        let vid = *vid;
        let pid = *pid;
        let product = raw_product.trim();
        let is_priority_vendor = is_attack_shark_device(vid, pid) || bloody::is_bloody_vid(vid);

        let tier_score: i32 = if is_priority_vendor {
            40
        } else if crate::drivers::DriverRegistry::is_known_native_rgb_vid_pid(vid, pid) {
            30
        } else if OPENRGB_MOUSE_VIDS.contains(&vid) {
            20
        } else {
            10
        };

        let mut score = tier_score;
        if !product.is_empty() {
            score += 5;
            if !is_priority_vendor
                && (contains_ascii_ci(product, "2.4g")
                    || contains_ascii_ci(product, "receiver")
                    || contains_ascii_ci(product, "dongle"))
            {
                score -= 8;
            }
        }

        let replace = match &best {
            None => true,
            Some((best_score, _, _)) => score > *best_score,
        };
        if replace {
            let name = if product.is_empty() {
                default_name_for_category("mouse", vid, pid)
            } else {
                product.to_string()
            };
            best = Some((score, name, format_vid_pid(vid, pid)));
        }
    }

    best.map(|(_, name, vid_pid)| (name, vid_pid))
}

#[cfg(windows)]
fn detect_primary_mouse() -> (String, String) {
    let Ok(api) = HidApi::new() else {
        return ("Windows Pointer".into(), String::new());
    };

    let candidates: Vec<(u16, u16, String)> = api
        .device_list()
        .filter(|info| {
            info.usage_page() == HID_USAGE_PAGE_GENERIC_DESKTOP && info.usage() == HID_USAGE_MOUSE
        })
        .map(|info| {
            let product = info
                .product_string()
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            (info.vendor_id(), info.product_id(), product)
        })
        .collect();

    select_primary_mouse_candidate(&candidates)
        .unwrap_or_else(|| ("Windows Pointer".into(), String::new()))
}

#[cfg(windows)]
fn read_mouse_accel_params() -> Result<[i32; 3], String> {
    let mut params = [0i32; 3];
    // SAFETY: `params` is a valid writable `[i32; 3]` stack array matching Win32 `SPI_GETMOUSE`.
    unsafe {
        SystemParametersInfoW(
            SPI_GETMOUSE,
            0,
            Some(params.as_mut_ptr() as *mut c_void),
            Default::default(),
        )
    }
    .map_err(|e| format!("SPI_GETMOUSE failed: {e}"))?;
    Ok(params)
}

/// Reads current Windows pointer speed, Enhance Pointer Precision, wheel scroll lines,
/// double-click interval, and the primary connected USB HID mouse identity.
pub fn read_windows_mouse_settings() -> Result<WindowsMouseSettings, String> {
    #[cfg(windows)]
    {
        let mut speed: u32 = 10;
        // SAFETY: `speed` is a valid writable `u32` stack variable matching Win32 `SPI_GETMOUSESPEED`.
        unsafe {
            SystemParametersInfoW(
                SPI_GETMOUSESPEED,
                0,
                Some((&mut speed as *mut u32).cast::<c_void>()),
                Default::default(),
            )
        }
        .map_err(|e| format!("SPI_GETMOUSESPEED failed: {e}"))?;

        let mouse_params = read_mouse_accel_params()?;

        let mut wheel_lines: u32 = 3;
        // SAFETY: `wheel_lines` is a valid writable `u32` stack variable matching Win32 `SPI_GETWHEELSCROLLLINES`.
        unsafe {
            SystemParametersInfoW(
                SPI_GETWHEELSCROLLLINES,
                0,
                Some((&mut wheel_lines as *mut u32).cast::<c_void>()),
                Default::default(),
            )
        }
        .map_err(|e| format!("SPI_GETWHEELSCROLLLINES failed: {e}"))?;

        // SAFETY: `GetDoubleClickTime` takes no arguments and has no preconditions.
        let double_click_ms = unsafe { GetDoubleClickTime() };

        let (detected_mouse_name, detected_mouse_vid_pid) = detect_primary_mouse();

        Ok(WindowsMouseSettings {
            pointer_speed: speed.clamp(1, 20) as u8,
            enhance_pointer_precision: mouse_params[2] != 0,
            wheel_scroll_lines: wheel_lines,
            double_click_ms,
            detected_mouse_name,
            detected_mouse_vid_pid,
        })
    }
    #[cfg(not(windows))]
    {
        Err("Native Windows mouse settings are only supported on Windows".into())
    }
}

/// Applies clamped native Windows mouse settings immediately and persists them to the user profile.
pub fn apply_windows_mouse_settings(
    pointer_speed: u8,
    enhance_pointer_precision: bool,
    wheel_scroll_lines: u32,
    double_click_ms: u32,
) -> Result<WindowsMouseSettings, String> {
    let (speed, scroll_lines, dbl_click) =
        clamp_mouse_settings(pointer_speed, wheel_scroll_lines, double_click_ms);

    #[cfg(windows)]
    {
        let flags = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;

        // SAFETY: Win32 `SPI_SETMOUSESPEED` takes the integer speed value (1..=20) directly in
        // `pvParam`, not a pointer to memory; `without_provenance_mut` constructs it without dereferencing.
        unsafe {
            SystemParametersInfoW(
                SPI_SETMOUSESPEED,
                0,
                Some(std::ptr::without_provenance_mut(usize::from(speed))),
                flags,
            )
        }
        .map_err(|e| format!("SPI_SETMOUSESPEED failed: {e}"))?;

        let current_params = read_mouse_accel_params()?;
        let mut next_params = updated_mouse_params(current_params, enhance_pointer_precision);
        // SAFETY: `next_params` is a valid writable `[i32; 3]` stack array matching Win32 `SPI_SETMOUSE`.
        unsafe {
            SystemParametersInfoW(
                SPI_SETMOUSE,
                0,
                Some(next_params.as_mut_ptr() as *mut c_void),
                flags,
            )
        }
        .map_err(|e| format!("SPI_SETMOUSE failed: {e}"))?;

        // SAFETY: Win32 `SPI_SETWHEELSCROLLLINES` takes the line count in `uiParam` and `None` for `pvParam`.
        unsafe { SystemParametersInfoW(SPI_SETWHEELSCROLLLINES, scroll_lines, None, flags) }
            .map_err(|e| format!("SPI_SETWHEELSCROLLLINES failed: {e}"))?;

        // SAFETY: `dbl_click` is clamped to 200..=900 ms, a valid Win32 double-click interval.
        unsafe { SetDoubleClickTime(dbl_click) }
            .map_err(|e| format!("SetDoubleClickTime failed: {e}"))?;

        read_windows_mouse_settings()
    }
    #[cfg(not(windows))]
    {
        let _ = (speed, enhance_pointer_precision, scroll_lines, dbl_click);
        Err("Native Windows mouse settings are only supported on Windows".into())
    }
}

/// Scans connected ACPI and USB HID peripherals, deduplicated by `(vid, pid)` with support tiering.
pub fn scan_connected_peripherals() -> Vec<ConnectedPeripheral> {
    let mut out = Vec::new();

    if AsusTufController::new().is_connected() {
        out.push(ConnectedPeripheral {
            name: "ASUS TUF Keyboard".into(),
            manufacturer: "ASUS".into(),
            vid_pid: "ACPI".into(),
            category: "keyboard".into(),
            support: "native_rgb".into(),
            detail: "Native ATKACPI backlight & RGB".into(),
        });
    }

    let Ok(api) = HidApi::new() else {
        log::debug!("win_mouse: HidApi init failed while scanning peripherals");
        return out;
    };

    let mut by_vid_pid: BTreeMap<(u16, u16), ConnectedPeripheral> = BTreeMap::new();

    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        let raw_product = info.product_string().map(str::trim).unwrap_or("");
        let manufacturer = info
            .manufacturer_string()
            .map(str::trim)
            .unwrap_or("")
            .to_string();

        let Some((category, support, detail)) = classify_peripheral(
            vid,
            pid,
            info.interface_number(),
            info.usage_page(),
            info.usage(),
            raw_product,
        ) else {
            continue;
        };

        if should_skip_virtual_device(vid, category, raw_product) {
            continue;
        }

        let has_real_name = !raw_product.is_empty();
        let name = if has_real_name {
            raw_product.to_string()
        } else {
            default_name_for_category(category, vid, pid)
        };

        let entry = ConnectedPeripheral {
            name,
            manufacturer,
            vid_pid: format_vid_pid(vid, pid),
            category: category.into(),
            support: support.into(),
            detail: detail.into(),
        };
        merge_peripheral_entry(&mut by_vid_pid, vid, pid, entry, has_real_name);
    }

    let mut hid_items: Vec<ConnectedPeripheral> = by_vid_pid.into_values().collect();
    hid_items.sort_by(|a, b| {
        support_tier_rank(&b.support)
            .cmp(&support_tier_rank(&a.support))
            .then_with(|| category_rank(&b.category).cmp(&category_rank(&a.category)))
            .then_with(|| a.name.cmp(&b.name))
    });
    out.extend(hid_items);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_mouse_settings_to_valid_win32_ranges() {
        assert_eq!(clamp_mouse_settings(0, 0, 50), (1, 1, 200));
        assert_eq!(clamp_mouse_settings(10, 3, 500), (10, 3, 500));
        assert_eq!(clamp_mouse_settings(99, 100, 5000), (20, 20, 900));
    }

    #[test]
    fn updated_mouse_params_preserves_thresholds_or_applies_defaults() {
        assert_eq!(updated_mouse_params([0, 0, 0], true), [6, 10, 1]);
        assert_eq!(updated_mouse_params([4, 8, 0], true), [4, 8, 1]);
        assert_eq!(updated_mouse_params([6, 10, 1], false), [6, 10, 0]);
    }

    #[test]
    fn classifies_support_tiers_accurately() {
        assert_eq!(
            classify_peripheral(
                attack_shark::VENDOR_ID,
                attack_shark::PID_DONGLE,
                0,
                0x01,
                0x02,
                "X11"
            )
            .map(|(c, s, _)| (c, s)),
            Some(("mouse", "native_mouse"))
        );
        assert_eq!(
            classify_peripheral(bloody::BLOODY_VID, 0x7E36, 0, 0x01, 0x02, "Bloody A70")
                .map(|(c, s, _)| (c, s)),
            Some(("mouse", "native_mouse"))
        );
        assert_eq!(
            classify_peripheral(0x046D, 0xC08B, 0, 0x01, 0x02, "G502 HERO").map(|(c, s, _)| (c, s)),
            Some(("mouse", "native_rgb"))
        );
        assert_eq!(
            classify_peripheral(0x1532, 0x008A, 0, 0x01, 0x02, "Razer Viper Mini")
                .map(|(c, s, _)| (c, s)),
            Some(("mouse", "native_rgb"))
        );
        assert_eq!(
            classify_peripheral(0x1038, 0x184C, 0, 0x01, 0x02, "Rival 3").map(|(c, s, _)| (c, s)),
            Some(("mouse", "native_rgb"))
        );
        assert_eq!(
            classify_peripheral(0x0951, 0x1727, 0, 0x01, 0x02, "Pulsefire Haste")
                .map(|(c, s, _)| (c, s)),
            Some(("mouse", "native_rgb"))
        );
        assert_eq!(
            classify_peripheral(0x04D9, 0xFC30, 0, 0x01, 0x02, "M711 Cobra")
                .map(|(c, s, _)| (c, s)),
            Some(("mouse", "native_rgb"))
        );
        assert_eq!(
            classify_peripheral(0x046D, 0xFFFF, 0, 0x01, 0x02, "Unknown Logitech Mouse")
                .map(|(c, s, _)| (c, s)),
            Some(("mouse", "openrgb_ready"))
        );
        assert_eq!(
            classify_peripheral(0x1234, 0x5678, 0, 0x01, 0x02, "Office Mouse")
                .map(|(c, s, _)| (c, s)),
            Some(("mouse", "windows_native"))
        );
        assert_eq!(
            classify_peripheral(0x0C45, 0x5004, 1, 0xFF1C, 0x0092, "Motospeed CK62")
                .map(|(c, s, _)| (c, s)),
            Some(("keyboard", "native_rgb"))
        );
        assert_eq!(
            classify_peripheral(0x0B05, 0x19B6, 0, 0x01, 0x06, "ROG Strix").map(|(c, s, _)| (c, s)),
            Some(("keyboard", "openrgb_ready"))
        );
        assert_eq!(
            classify_peripheral(0x1038, 0x2202, 3, 0xFFC0, 0x0001, "Arctis Nova 7")
                .map(|(c, s, _)| (c, s)),
            Some(("headset", "native_battery"))
        );
        assert_eq!(
            classify_peripheral(0xAAAA, 0xBBBB, 0, 0x0C, 0x01, "USB Gaming Headset")
                .map(|(c, s, _)| (c, s)),
            Some(("headset", "windows_native"))
        );
        assert_eq!(
            classify_peripheral(0x045E, 0x02FF, 0, 0x01, 0x05, "").map(|(c, s, _)| (c, s)),
            Some(("controller", "windows_native"))
        );
    }

    #[test]
    fn skips_unnamed_microsoft_and_asus_virtual_devices() {
        assert!(should_skip_virtual_device(0x045E, "keyboard", ""));
        assert!(should_skip_virtual_device(0x045E, "mouse", "  "));
        assert!(!should_skip_virtual_device(0x045E, "controller", ""));
        assert!(!should_skip_virtual_device(
            0x045E,
            "mouse",
            "Microsoft Arc Mouse"
        ));
        assert!(should_skip_virtual_device(0x0B05, "keyboard", ""));
        assert!(!should_skip_virtual_device(0x0B05, "keyboard", "ROG Azoth"));
    }

    #[test]
    fn deduplicates_and_upgrades_support_tier_by_vid_pid() {
        let mut map = BTreeMap::new();

        // First collection: IF0 generic keyboard with empty product string.
        let generic = ConnectedPeripheral {
            name: "USB Keyboard (0C45:5004)".into(),
            manufacturer: String::new(),
            vid_pid: "0C45:5004".into(),
            category: "keyboard".into(),
            support: "windows_native".into(),
            detail: "Standard HID keyboard".into(),
        };
        merge_peripheral_entry(&mut map, 0x0C45, 0x5004, generic, false);

        // Second collection: IF1 EVision RGB interface with real product name & manufacturer.
        let native = ConnectedPeripheral {
            name: "Motospeed CK62".into(),
            manufacturer: "Motospeed".into(),
            vid_pid: "0C45:5004".into(),
            category: "keyboard".into(),
            support: "native_rgb".into(),
            detail: "Native EVision/Sonix RGB HID".into(),
        };
        merge_peripheral_entry(&mut map, 0x0C45, 0x5004, native, true);

        assert_eq!(map.len(), 1);
        let item = map.get(&(0x0C45, 0x5004)).expect("merged entry");
        assert_eq!(item.name, "Motospeed CK62");
        assert_eq!(item.manufacturer, "Motospeed");
        assert_eq!(item.support, "native_rgb");
        assert_eq!(item.category, "keyboard");
    }

    #[test]
    fn select_primary_mouse_candidate_prefers_gaming_mouse_over_generic_dongle() {
        assert_eq!(select_primary_mouse_candidate(&[]), None);

        let with_bloody = vec![
            (0x1234, 0x5678, "2.4G Wireless Receiver".into()),
            (bloody::BLOODY_VID, 0x7F8D, "USB Device".into()),
        ];
        assert_eq!(
            select_primary_mouse_candidate(&with_bloody),
            Some(("USB Device".into(), "09DA:7F8D".into()))
        );

        let with_bloody_named = vec![
            (0x1234, 0x5678, "2.4G Wireless Receiver".into()),
            (bloody::BLOODY_VID, 0x7F8D, "A4Tech Bloody".into()),
        ];
        assert_eq!(
            select_primary_mouse_candidate(&with_bloody_named),
            Some(("A4Tech Bloody".into(), "09DA:7F8D".into()))
        );

        let with_logitech = vec![
            (0x1234, 0x5678, "2.4G Wireless Receiver".into()),
            (0x046D, 0xC08B, "G502 HERO".into()),
        ];
        assert_eq!(
            select_primary_mouse_candidate(&with_logitech),
            Some(("G502 HERO".into(), "046D:C08B".into()))
        );

        let dongle_vs_unnamed_generic = vec![
            (0x1234, 0x5678, "2.4G Wireless Receiver".into()),
            (0x4321, 0x8765, String::new()),
        ];
        assert_eq!(
            select_primary_mouse_candidate(&dongle_vs_unnamed_generic),
            Some(("USB Mouse (4321:8765)".into(), "4321:8765".into()))
        );

        let attack_shark_dongle = vec![
            (0x1234, 0x5678, "2.4G Wireless Receiver".into()),
            (
                attack_shark::VENDOR_ID,
                attack_shark::PID_DONGLE,
                "Attack Shark 2.4G Receiver".into(),
            ),
        ];
        assert_eq!(
            select_primary_mouse_candidate(&attack_shark_dongle),
            Some((
                "Attack Shark 2.4G Receiver".into(),
                format_vid_pid(attack_shark::VENDOR_ID, attack_shark::PID_DONGLE)
            ))
        );
    }
}
