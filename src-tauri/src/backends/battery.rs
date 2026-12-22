use crate::backends::usb_headset;
use crate::battery_history::BatteryDeviceKind;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
use windows::core::{w, GUID, HRESULT};
#[cfg(windows)]
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceInstanceIdW, SetupDiGetDevicePropertyW, DIGCF_ALLCLASSES, DIGCF_PRESENT,
    HDEVINFO, SP_DEVINFO_DATA,
};
#[cfg(windows)]
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_FriendlyName, DEVPROPKEY, DEVPROPTYPE,
    DEVPROP_TYPE_BOOLEAN, DEVPROP_TYPE_BYTE, DEVPROP_TYPE_STRING, DEVPROP_TYPE_UINT32,
};
#[cfg(windows)]
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS, HWND};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// `DEVPKEY_Bluetooth_Battery`: `{104EA319-6EE2-4701-BD47-8DDBF425BBE5}, pid 2` (u8, 0..=100).
#[cfg(windows)]
const DEVPKEY_BLUETOOTH_BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};

/// `DEVPKEY_Device_IsConnected`: `{83DA6326-97A6-4088-9453-A1923F573B29}, pid 15` (DEVPROP_BOOLEAN).
#[cfg(windows)]
const DEVPKEY_DEVICE_IS_CONNECTED: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29),
    pid: 15,
};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct HeadsetBatteryInfo {
    pub detected: bool,
    pub device_name: Option<String>,
    pub percent: Option<u8>,
    pub source: String,
    #[serde(default)]
    pub connection_type: Option<String>,
    #[serde(default)]
    pub is_charging: bool,
}

#[cfg(windows)]
struct DevInfoGuard(HDEVINFO);

#[cfg(windows)]
impl Drop for DevInfoGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was returned by a successful `SetupDiGetClassDevsW` call
            // and is destroyed exactly once when `DevInfoGuard` is dropped.
            if let Err(e) = unsafe { SetupDiDestroyDeviceInfoList(self.0) } {
                log::warn!("SetupDiDestroyDeviceInfoList failed: {e}");
            }
        }
    }
}

#[cfg(windows)]
fn decode_utf16le_trimmed(bytes: &[u8]) -> Option<String> {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_le_bytes(c))
        .take_while(|&u| u != 0)
        .collect();
    if units.is_empty() {
        return None;
    }
    let s = String::from_utf16_lossy(&units).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(windows)]
fn get_device_battery_percent(dev_info: HDEVINFO, dev_data: &SP_DEVINFO_DATA) -> Option<u8> {
    let mut prop_type = DEVPROPTYPE::default();
    let mut buf = [0u8; 4];
    let mut required: u32 = 0;

    // SAFETY: `dev_info` is a valid device info set owned by `DevInfoGuard`, `dev_data` was
    // populated by `SetupDiEnumDeviceInfo`, and `buf` is a writable 4-byte stack buffer.
    let res = unsafe {
        SetupDiGetDevicePropertyW(
            dev_info,
            dev_data,
            &DEVPKEY_BLUETOOTH_BATTERY,
            &mut prop_type,
            Some(&mut buf),
            Some(&mut required),
            0,
        )
    };
    if res.is_err() {
        return None;
    }

    if prop_type == DEVPROP_TYPE_BYTE && required >= 1 {
        let pct = buf[0];
        if pct <= 100 {
            return Some(pct);
        }
    } else if prop_type == DEVPROP_TYPE_UINT32 && required >= 4 {
        let val = u32::from_le_bytes(buf);
        if val <= 100 {
            return Some(val as u8);
        }
    }
    None
}

#[cfg(windows)]
fn get_device_bool_property(
    dev_info: HDEVINFO,
    dev_data: &SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
) -> Option<bool> {
    let mut prop_type = DEVPROPTYPE::default();
    let mut buf = [0u8; 1];
    let mut required: u32 = 0;

    // SAFETY: `dev_info` is valid, `dev_data` was populated by `SetupDiEnumDeviceInfo`,
    // and `buf` is a writable 1-byte stack buffer.
    let ok = unsafe {
        SetupDiGetDevicePropertyW(
            dev_info,
            dev_data,
            key,
            &mut prop_type,
            Some(&mut buf),
            Some(&mut required),
            0,
        )
    }
    .is_ok();

    if ok && prop_type == DEVPROP_TYPE_BOOLEAN && required >= 1 {
        Some(buf[0] != 0)
    } else {
        None
    }
}

#[cfg(windows)]
fn get_device_string_property(
    dev_info: HDEVINFO,
    dev_data: &SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
) -> Option<String> {
    let mut prop_type = DEVPROPTYPE::default();
    let mut stack_buf = [0u8; 512];
    let mut required: u32 = 0;

    // SAFETY: `dev_info` is valid, `dev_data` was populated by `SetupDiEnumDeviceInfo`,
    // and `stack_buf` is a writable 512-byte stack buffer.
    let res = unsafe {
        SetupDiGetDevicePropertyW(
            dev_info,
            dev_data,
            key,
            &mut prop_type,
            Some(&mut stack_buf),
            Some(&mut required),
            0,
        )
    };

    match res {
        Ok(()) => {
            if prop_type != DEVPROP_TYPE_STRING {
                return None;
            }
            let len = (required as usize).min(stack_buf.len());
            decode_utf16le_trimmed(&stack_buf[..len])
        }
        Err(ref e)
            if e.code() == HRESULT::from_win32(ERROR_INSUFFICIENT_BUFFER.0)
                && required > 0
                && required <= 65_536 =>
        {
            let mut heap_buf = vec![0u8; required as usize];
            let mut required2: u32 = 0;
            // SAFETY: `dev_info` and `dev_data` are valid, and `heap_buf` holds `required` writable bytes.
            if let Err(err) = unsafe {
                SetupDiGetDevicePropertyW(
                    dev_info,
                    dev_data,
                    key,
                    &mut prop_type,
                    Some(&mut heap_buf),
                    Some(&mut required2),
                    0,
                )
            } {
                log::warn!("SetupDiGetDevicePropertyW retry failed: {err}");
                return None;
            }
            if prop_type != DEVPROP_TYPE_STRING {
                return None;
            }
            let len = (required2 as usize).min(heap_buf.len());
            decode_utf16le_trimmed(&heap_buf[..len])
        }
        Err(_) => None,
    }
}

#[cfg(windows)]
fn get_device_instance_id(dev_info: HDEVINFO, dev_data: &SP_DEVINFO_DATA) -> Option<String> {
    let mut buf = [0u16; 512];
    let mut required: u32 = 0;

    // SAFETY: `dev_info` and `dev_data` are valid; `buf` holds 512 writable UTF-16 code units.
    if unsafe {
        SetupDiGetDeviceInstanceIdW(dev_info, dev_data, Some(&mut buf), Some(&mut required))
    }
    .is_ok()
    {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..len]);
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

/// Strips trailing Bluetooth Hands-Free profile suffixes for cleaner display and name matching.
fn clean_bt_device_name(raw: &str) -> String {
    let trimmed = raw.trim();
    for suffix in ["hands-free ag audio", "hands-free ag", "hands-free"] {
        if let Some(cut) = trimmed.len().checked_sub(suffix.len()) {
            if let (Some(prefix), Some(tail)) = (trimmed.get(..cut), trimmed.get(cut..)) {
                if tail.eq_ignore_ascii_case(suffix) {
                    return prefix.trim().to_string();
                }
            }
        }
    }
    trimmed.to_string()
}

/// Scores how well a headset battery device name matches the active/preferred audio endpoint name.
pub(crate) fn score_name_match(device_name: &str, preferred_audio_name: Option<&str>) -> i32 {
    let Some(pref_raw) = preferred_audio_name else {
        return 0;
    };
    let pref = pref_raw.trim().to_lowercase();
    let clean = device_name.trim().to_lowercase();
    if pref.len() < 2 || clean.len() < 2 {
        return 0;
    }
    if pref.contains(&clean) || clean.contains(&pref) {
        return 100;
    }

    let pref_tokens: Vec<&str> = pref
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 3)
        .collect();
    if pref_tokens.is_empty() {
        return 0;
    }

    let matches = clean
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 3 && pref_tokens.contains(t))
        .count();
    if matches > 0 {
        60 + (matches.min(4) as i32) * 5
    } else {
        0
    }
}

/// Returns `true` only when `DEVPKEY_Device_IsConnected` is explicitly `true`.
/// Disconnected or indeterminate Bluetooth entries often retain stale cached battery values.
#[cfg(any(windows, test))]
fn should_accept_bt_battery_device(is_connected: Option<bool>) -> bool {
    matches!(is_connected, Some(true))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BluetoothBatteryDevice {
    pub name: String,
    pub percent: u8,
    pub kind: BatteryDeviceKind,
    pub is_hfp_ag: bool,
}

/// Classifies a Bluetooth PnP device into an icon category for the taskbar battery strip.
pub fn classify_bt_device_kind(name: &str, is_hfp_ag: bool) -> BatteryDeviceKind {
    let lower = name.to_ascii_lowercase();
    let lower_uni = name.to_lowercase();

    for kw in [
        "xbox",
        "dualsense",
        "dualshock",
        "wireless controller",
        "gamepad",
        "8bitdo",
        "pro controller",
        "joy-con",
        "геймпад",
    ] {
        if lower.contains(kw) || lower_uni.contains(kw) {
            return BatteryDeviceKind::Gamepad;
        }
    }
    for kw in [
        "iphone",
        "pixel",
        "galaxy s",
        "galaxy a",
        "galaxy z",
        "redmi",
        "xiaomi",
        "poco",
        "oneplus",
        "huawei",
        "honor",
        "realme",
        "oppo",
        "vivo",
        "nothing phone",
        "smartphone",
        "телефон",
    ] {
        if lower.contains(kw) || lower_uni.contains(kw) {
            return BatteryDeviceKind::Phone;
        }
    }
    for kw in [
        "mouse",
        "mx master",
        "mx anywhere",
        "basilisk",
        "superlight",
        "deathadder",
        "attack shark",
        "миш",
        "мыш",
    ] {
        if lower.contains(kw) || lower_uni.contains(kw) {
            return BatteryDeviceKind::Mouse;
        }
    }
    for kw in ["keyboard", "keychron", "клавіатур", "клавиатур"] {
        if lower.contains(kw) || lower_uni.contains(kw) {
            return BatteryDeviceKind::Keyboard;
        }
    }
    if is_hfp_ag {
        return BatteryDeviceKind::Headset;
    }
    for kw in [
        "headset",
        "headphone",
        "airpod",
        "buds",
        "earbud",
        "wh-",
        "wf-",
        "arctis",
        "barracuda",
        "kraken",
        "hyperx",
        "onikuma",
        "навушник",
        "наушник",
        "гарнітур",
        "гарнитур",
    ] {
        if lower.contains(kw) || lower_uni.contains(kw) {
            return BatteryDeviceKind::Headset;
        }
    }
    BatteryDeviceKind::Other
}

/// Queries ALL currently connected Bluetooth PnP devices exposing `DEVPKEY_Bluetooth_Battery`,
/// deduplicated by cleaned device name.
pub fn query_all_bluetooth_battery_devices() -> Vec<BluetoothBatteryDevice> {
    #[cfg(windows)]
    {
        // SAFETY: Querying only present Bluetooth-enumerated PnP devices (`BTHENUM`) with no
        // class filter and null parent window. Returned handle is wrapped in `DevInfoGuard`.
        let handle = match unsafe {
            SetupDiGetClassDevsW(
                None,
                w!("BTHENUM"),
                HWND::default(),
                DIGCF_ALLCLASSES | DIGCF_PRESENT,
            )
        } {
            Ok(h) => h,
            Err(e) => {
                log::warn!("SetupDiGetClassDevsW failed while querying Bluetooth battery: {e}");
                return Vec::new();
            }
        };
        let guard = DevInfoGuard(handle);

        let mut dedup: HashMap<String, BluetoothBatteryDevice> = HashMap::new();
        let mut idx: u32 = 0;

        loop {
            let mut dev_data = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };

            // SAFETY: `guard.0` is a valid device info set and `dev_data.cbSize` is initialized
            // to `size_of::<SP_DEVINFO_DATA>()`.
            if let Err(e) = unsafe { SetupDiEnumDeviceInfo(guard.0, idx, &mut dev_data) } {
                if e.code() != HRESULT::from_win32(ERROR_NO_MORE_ITEMS.0) {
                    log::warn!("SetupDiEnumDeviceInfo stopped unexpectedly at index {idx}: {e}");
                }
                break;
            }
            idx += 1;

            let Some(pct) = get_device_battery_percent(guard.0, &dev_data) else {
                continue;
            };

            let connected_prop =
                get_device_bool_property(guard.0, &dev_data, &DEVPKEY_DEVICE_IS_CONNECTED);
            if !should_accept_bt_battery_device(connected_prop) {
                continue;
            }

            let raw_name =
                get_device_string_property(guard.0, &dev_data, &DEVPKEY_Device_FriendlyName)
                    .or_else(|| {
                        get_device_string_property(guard.0, &dev_data, &DEVPKEY_Device_DeviceDesc)
                    })
                    .unwrap_or_else(|| "Bluetooth Device".to_string());
            let clean_name = clean_bt_device_name(&raw_name);
            let display_name = if clean_name.is_empty() {
                "Bluetooth Device".to_string()
            } else {
                clean_name
            };

            let is_hfp_ag = get_device_instance_id(guard.0, &dev_data)
                .map(|id| id.to_ascii_uppercase().starts_with("BTHENUM\\{0000111E-"))
                .unwrap_or(false);

            let kind = classify_bt_device_kind(&display_name, is_hfp_ag);
            let key = display_name.to_lowercase();
            let entry = BluetoothBatteryDevice {
                name: display_name,
                percent: pct,
                kind,
                is_hfp_ag,
            };

            match dedup.get_mut(&key) {
                Some(existing) => {
                    // Prefer HFP AG node if both exist for the same headset
                    if entry.is_hfp_ag && !existing.is_hfp_ag {
                        *existing = entry;
                    }
                }
                None => {
                    dedup.insert(key, entry);
                }
            }
        }

        let mut list: Vec<BluetoothBatteryDevice> = dedup.into_values().collect();
        list.sort_by_key(|a| a.name.to_lowercase());
        list
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Queries the system laptop battery via Win32 `GetSystemPowerStatus`.
/// Returns `None` on desktop PCs without a battery (`BatteryFlag == 128`).
pub fn query_laptop_battery() -> Option<(u8, bool)> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut sps = SYSTEM_POWER_STATUS::default();
        // SAFETY: `sps` is a valid mutable `SYSTEM_POWER_STATUS` out-pointer.
        if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
            // 128 = No system battery, 255 = Unknown
            if sps.BatteryFlag == 128 || sps.BatteryLifePercent > 100 {
                return None;
            }
            let charging = sps.ACLineStatus == 1 || (sps.BatteryFlag & 8) != 0;
            return Some((sps.BatteryLifePercent, charging));
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Queries Windows PnP `DEVPKEY_Bluetooth_Battery` (`{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2`)
/// natively via SetupAPI with zero subprocess spawns.
pub fn query_bluetooth_battery(preferred_audio_name: Option<&str>) -> Option<HeadsetBatteryInfo> {
    let all = query_all_bluetooth_battery_devices();
    let mut best: Option<(i32, HeadsetBatteryInfo)> = None;

    for dev in all {
        // Only consider audio/headset or unclassified devices as the primary headset battery
        if !matches!(
            dev.kind,
            BatteryDeviceKind::Headset | BatteryDeviceKind::Other
        ) && !dev.is_hfp_ag
        {
            continue;
        }
        let mut score = score_name_match(&dev.name, preferred_audio_name);
        if dev.is_hfp_ag {
            score += 10;
        }
        if dev.kind == BatteryDeviceKind::Headset {
            score += 5;
        }
        let candidate = HeadsetBatteryInfo {
            detected: true,
            device_name: Some(dev.name),
            percent: Some(dev.percent),
            source: "Bluetooth".into(),
            connection_type: Some("Bluetooth".into()),
            is_charging: false,
        };
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, candidate));
        }
    }

    best.map(|(_, info)| info)
}

/// Selects the best available headset battery reading between 2.4 GHz USB HID and Bluetooth.
///
/// When `preferred_audio_name` is set, the candidate with the stronger name match wins.
/// On a tie (or when no preferred name is given), 2.4 GHz USB HID is preferred over Bluetooth.
pub fn select_best_headset_battery(
    usb: Option<HeadsetBatteryInfo>,
    bt: Option<HeadsetBatteryInfo>,
    preferred_audio_name: Option<&str>,
) -> HeadsetBatteryInfo {
    match (usb, bt) {
        (Some(u), Some(b)) => {
            if preferred_audio_name.is_some() {
                let u_score = u
                    .device_name
                    .as_deref()
                    .map(|n| score_name_match(n, preferred_audio_name))
                    .unwrap_or(0);
                let b_score = b
                    .device_name
                    .as_deref()
                    .map(|n| score_name_match(n, preferred_audio_name))
                    .unwrap_or(0);
                if b_score > u_score {
                    return b;
                }
            }
            u
        }
        (Some(u), None) => u,
        (None, Some(b)) => b,
        (None, None) => HeadsetBatteryInfo {
            detected: false,
            device_name: None,
            percent: None,
            source: "Headset battery telemetry not found".into(),
            connection_type: None,
            is_charging: false,
        },
    }
}

/// Queries both 2.4 GHz USB HID wireless headsets and Windows PnP `DEVPKEY_Bluetooth_Battery`.
pub fn read_headset_battery(preferred_audio_name: Option<&str>) -> HeadsetBatteryInfo {
    let usb =
        usb_headset::read_usb_headset_battery(preferred_audio_name).map(|u| HeadsetBatteryInfo {
            detected: true,
            device_name: Some(u.device_name),
            percent: u.percent,
            source: format!("2.4GHz USB HID ({})", u.vendor_family),
            connection_type: Some("2.4GHz USB HID".into()),
            is_charging: u.charging,
        });
    if let Some(u) = usb {
        if u.percent.is_some() && preferred_audio_name.is_none() {
            return u;
        }
        let bt = query_bluetooth_battery(preferred_audio_name);
        return select_best_headset_battery(Some(u), bt, preferred_audio_name);
    }
    let bt = query_bluetooth_battery(preferred_audio_name);
    select_best_headset_battery(None, bt, preferred_audio_name)
}

/// Fires a native Windows Toast notification safely (passes title/body via env vars + XML escaping
/// so device names containing `$()`, `&`, `"`, `<`, `>` can never inject PowerShell or break XML).
pub fn send_windows_notification(title: &str, body: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
$t = [System.Security.SecurityElement]::Escape($env:LH_TOAST_TITLE)
$b = [System.Security.SecurityElement]::Escape($env:LH_TOAST_BODY)
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
$xml.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$t</text><text>$b</text></binding></visual></toast>")
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
$notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('DeviceHUB')
$notifier.Show($toast)
"#;

        Command::new(crate::backends::system::windows_powershell_path())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("LH_TOAST_TITLE", title)
            .env("LH_TOAST_BODY", body)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| {
                let msg = format!("Failed to trigger notification: {e}");
                log::warn!("{msg}");
                msg
            })?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_hands_free_suffixes() {
        assert_eq!(
            clean_bt_device_name("Onikuma GT808 Hands-Free AG"),
            "Onikuma GT808"
        );
        assert_eq!(
            clean_bt_device_name("WH-1000XM4 Hands-Free AG Audio"),
            "WH-1000XM4"
        );
        assert_eq!(
            clean_bt_device_name("AirPods Pro Hands-Free"),
            "AirPods Pro"
        );
        assert_eq!(clean_bt_device_name("Soundcore Q30"), "Soundcore Q30");
    }

    #[test]
    fn scores_name_matches_by_substring_and_tokens() {
        assert_eq!(
            score_name_match("Onikuma GT808", Some("Headset (Onikuma GT808)")),
            100
        );
        assert!(score_name_match("GT808 Bluetooth", Some("Навушники GT808 Stereo")) >= 60);
        assert_eq!(score_name_match("Other Device", Some("Onikuma GT808")), 0);
        assert_eq!(score_name_match("Onikuma GT808", None), 0);
    }

    #[test]
    fn select_best_prefers_usb_on_tie_and_matches_preferred_name() {
        let usb = HeadsetBatteryInfo {
            detected: true,
            device_name: Some("SteelSeries Arctis Nova 7".into()),
            percent: Some(80),
            source: "2.4GHz USB HID (SteelSeries)".into(),
            connection_type: Some("2.4GHz USB HID".into()),
            is_charging: false,
        };
        let bt = HeadsetBatteryInfo {
            detected: true,
            device_name: Some("WH-1000XM4".into()),
            percent: Some(65),
            source: "Bluetooth".into(),
            connection_type: Some("Bluetooth".into()),
            is_charging: false,
        };

        // No preferred name -> prefer 2.4 GHz USB HID.
        let picked = select_best_headset_battery(Some(usb.clone()), Some(bt.clone()), None);
        assert_eq!(picked.connection_type.as_deref(), Some("2.4GHz USB HID"));

        // Preferred name matches Bluetooth -> pick Bluetooth.
        let picked_bt = select_best_headset_battery(
            Some(usb),
            Some(bt),
            Some("Headphones (WH-1000XM4 Stereo)"),
        );
        assert_eq!(picked_bt.connection_type.as_deref(), Some("Bluetooth"));

        // Neither available -> disconnected fallback.
        let empty = select_best_headset_battery(None, None, None);
        assert!(!empty.detected);
        assert!(empty.connection_type.is_none());
    }

    #[test]
    fn rejects_disconnected_and_unknown_bt_battery_devices() {
        assert!(should_accept_bt_battery_device(Some(true)));
        assert!(!should_accept_bt_battery_device(Some(false)));
        assert!(!should_accept_bt_battery_device(None));
    }
}
