//! Honest Win32 Game Mode / QoL controls: active Windows power plan switching
//! and one-click disabling of Sticky Keys (5x Shift) and Filter Keys (8s Right Shift)
//! hotkey popups. Zero background processes, zero `powercfg.exe` spawning.

use serde::{Deserialize, Serialize};

pub const BALANCED_GUID_STR: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const HIGH_PERFORMANCE_GUID_STR: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const POWER_SAVER_GUID_STR: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
pub const ULTIMATE_GUID_STR: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

// Standard Win32 flag bit values (mirrored here so pure helpers and unit tests
// run identically on all platforms without needing Windows headers).
const SKF_HOTKEYACTIVE_BIT: u32 = 0x0000_0004;
const SKF_CONFIRMHOTKEY_BIT: u32 = 0x0000_0008;
const SKF_HOTKEYSOUND_BIT: u32 = 0x0000_0010;
const SKF_POPUP_MASK: u32 = SKF_HOTKEYACTIVE_BIT | SKF_CONFIRMHOTKEY_BIT | SKF_HOTKEYSOUND_BIT;

const FKF_HOTKEYACTIVE_BIT: u32 = 0x0000_0004;
const FKF_CONFIRMHOTKEY_BIT: u32 = 0x0000_0008;
const FKF_HOTKEYSOUND_BIT: u32 = 0x0000_0010;
const FKF_POPUP_MASK: u32 = FKF_HOTKEYACTIVE_BIT | FKF_CONFIRMHOTKEY_BIT | FKF_HOTKEYSOUND_BIT;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameModeStatus {
    pub power_plan: String, // "balanced", "high_performance", "power_saver", "ultimate", "custom"
    pub sticky_keys_hotkey: bool, // true = Windows 5x Shift popup is enabled
    pub filter_keys_hotkey: bool, // true = Windows 8s Right Shift popup is enabled
}

/// Maps a Windows power scheme GUID string to a canonical DeviceHUB plan ID.
/// Returns `"custom"` for unrecognized GUIDs.
pub fn power_plan_id_from_guid(guid: &str) -> &'static str {
    let normalized = guid
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .to_ascii_lowercase();
    match normalized.as_str() {
        BALANCED_GUID_STR => "balanced",
        HIGH_PERFORMANCE_GUID_STR => "high_performance",
        POWER_SAVER_GUID_STR => "power_saver",
        ULTIMATE_GUID_STR => "ultimate",
        _ => "custom",
    }
}

/// Maps a DeviceHUB power plan ID (`"balanced"`, `"high_performance"`,
/// `"power_saver"`, `"ultimate"`) to its standard Windows GUID string.
pub fn guid_from_power_plan_id(id: &str) -> Option<&'static str> {
    match id.trim().to_ascii_lowercase().as_str() {
        "balanced" => Some(BALANCED_GUID_STR),
        "high_performance" => Some(HIGH_PERFORMANCE_GUID_STR),
        "power_saver" => Some(POWER_SAVER_GUID_STR),
        "ultimate" => Some(ULTIMATE_GUID_STR),
        _ => None,
    }
}

/// Returns `true` when the Sticky Keys 5x Shift activation hotkey is enabled.
pub fn is_sticky_hotkey_enabled(flags: u32) -> bool {
    (flags & SKF_HOTKEYACTIVE_BIT) != 0
}

/// Returns `true` when the Filter Keys 8s Right Shift activation hotkey is enabled.
pub fn is_filter_hotkey_enabled(flags: u32) -> bool {
    (flags & FKF_HOTKEYACTIVE_BIT) != 0
}

/// Updates Sticky Keys `dwFlags` to disable (clear) or enable (set) the
/// 5x Shift popup hotkey, confirmation dialog, and sound flags while
/// preserving all other flags.
pub fn apply_sticky_hotkey_flags(current_flags: u32, disable: bool) -> u32 {
    if disable {
        current_flags & !SKF_POPUP_MASK
    } else {
        current_flags | SKF_POPUP_MASK
    }
}

/// Updates Filter Keys `dwFlags` to disable (clear) or enable (set) the
/// 8s Right Shift popup hotkey, confirmation dialog, and sound flags while
/// preserving all other flags.
pub fn apply_filter_hotkey_flags(current_flags: u32, disable: bool) -> u32 {
    if disable {
        current_flags & !FKF_POPUP_MASK
    } else {
        current_flags | FKF_POPUP_MASK
    }
}

#[cfg(any(target_os = "linux", test))]
fn power_plan_id_from_linux_profile(profile: &str) -> &'static str {
    match profile.trim().to_ascii_lowercase().as_str() {
        "performance" => "high_performance",
        "balanced" | "balanced-performance" => "balanced",
        "power-saver" | "low-power" | "quiet" => "power_saver",
        _ => "custom",
    }
}

#[cfg(any(target_os = "linux", test))]
fn linux_profile_from_power_plan_id(plan: &str) -> Option<&'static str> {
    match plan.trim().to_ascii_lowercase().as_str() {
        "high_performance" | "ultimate" => Some("performance"),
        "balanced" => Some("balanced"),
        "power_saver" => Some("power-saver"),
        _ => None,
    }
}

#[cfg(any(target_os = "linux", test))]
fn acpi_platform_profile_from_power_plan_id(plan: &str) -> Option<&'static str> {
    match plan.trim().to_ascii_lowercase().as_str() {
        "high_performance" | "ultimate" => Some("performance"),
        "balanced" => Some("balanced"),
        "power_saver" => Some("low-power"),
        _ => None,
    }
}

/// Reads the current power plan and Sticky Keys / Filter Keys hotkey states.
pub fn get_game_mode_status() -> GameModeStatus {
    #[cfg(windows)]
    {
        win32_impl::get_game_mode_status()
    }
    #[cfg(target_os = "linux")]
    {
        linux_impl::get_game_mode_status()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        GameModeStatus {
            power_plan: "balanced".to_string(),
            sticky_keys_hotkey: false,
            filter_keys_hotkey: false,
        }
    }
}

/// Switches the active power plan.
/// Accepts `"balanced"`, `"high_performance"`, `"power_saver"`, or `"ultimate"`.
/// Returns the normalized plan ID on success.
pub fn set_power_plan(plan: &str) -> Result<String, String> {
    let normalized = plan.trim().to_ascii_lowercase();
    if guid_from_power_plan_id(&normalized).is_none() {
        return Err(format!(
            "Unsupported power plan '{plan}'. Expected one of: balanced, high_performance, power_saver, ultimate"
        ));
    }
    #[cfg(windows)]
    {
        win32_impl::set_power_plan(&normalized)?;
        Ok(normalized)
    }
    #[cfg(target_os = "linux")]
    {
        linux_impl::set_power_plan(&normalized)?;
        Ok(normalized)
    }
    #[cfg(target_os = "macos")]
    {
        Err("Power plan switching is not yet supported on macOS (Stage 1)".to_string())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Err("Power plan switching is not supported on this platform".to_string())
    }
}

/// Disables (or re-enables) the Sticky Keys 5x Shift and Filter Keys 8s Right Shift
/// popup hotkeys via `SystemParametersInfoW` and returns the refreshed status.
pub fn set_sticky_filter_hotkeys_disabled(disable: bool) -> Result<GameModeStatus, String> {
    #[cfg(windows)]
    {
        win32_impl::set_sticky_filter_hotkeys_disabled(disable)
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let _ = disable;
        Ok(get_game_mode_status())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = disable;
        Err("Sticky/Filter Keys control is only supported on Windows".to_string())
    }
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{
        acpi_platform_profile_from_power_plan_id, linux_profile_from_power_plan_id,
        power_plan_id_from_linux_profile, GameModeStatus,
    };
    use std::fs;
    use std::process::Command;

    const ACPI_PLATFORM_PROFILE_PATH: &str = "/sys/firmware/acpi/platform_profile";

    pub fn get_game_mode_status() -> GameModeStatus {
        let power_plan = if let Ok(output) = Command::new("powerprofilesctl").arg("get").output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                power_plan_id_from_linux_profile(&text).to_string()
            } else {
                read_acpi_platform_profile()
            }
        } else {
            read_acpi_platform_profile()
        };

        GameModeStatus {
            power_plan,
            sticky_keys_hotkey: false,
            filter_keys_hotkey: false,
        }
    }

    fn read_acpi_platform_profile() -> String {
        fs::read_to_string(ACPI_PLATFORM_PROFILE_PATH)
            .map(|s| power_plan_id_from_linux_profile(&s).to_string())
            .unwrap_or_else(|_| "balanced".to_string())
    }

    pub fn set_power_plan(plan: &str) -> Result<(), String> {
        let profile = linux_profile_from_power_plan_id(plan)
            .ok_or_else(|| format!("Unsupported power plan '{plan}'"))?;

        let ppc_err = match Command::new("powerprofilesctl")
            .args(["set", profile])
            .output()
        {
            Ok(out) if out.status.success() => return Ok(()),
            Ok(out) => format!(
                "powerprofilesctl failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
            Err(e) => format!("powerprofilesctl unavailable: {e}"),
        };

        if let Some(acpi_profile) = acpi_platform_profile_from_power_plan_id(plan) {
            if fs::write(ACPI_PLATFORM_PROFILE_PATH, format!("{acpi_profile}\n")).is_ok() {
                return Ok(());
            }
        }

        Err(format!(
            "Failed to set Linux power plan '{plan}' ({ppc_err}; ACPI fallback failed)"
        ))
    }
}

#[cfg(windows)]
mod win32_impl {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::core::GUID;
    use windows::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
    use windows::Win32::System::Power::{PowerGetActiveScheme, PowerSetActiveScheme};
    use windows::Win32::UI::Accessibility::{
        FILTERKEYS, SKF_CONFIRMHOTKEY, SKF_HOTKEYACTIVE, SKF_HOTKEYSOUND, STICKYKEYS,
        STICKYKEYS_FLAGS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, FKF_CONFIRMHOTKEY, FKF_HOTKEYACTIVE, FKF_HOTKEYSOUND,
        SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETFILTERKEYS, SPI_GETSTICKYKEYS,
        SPI_SETFILTERKEYS, SPI_SETSTICKYKEYS,
    };

    const GUID_BALANCED: GUID = GUID {
        data1: 0x381b_4222,
        data2: 0xf694,
        data3: 0x41f0,
        data4: [0x96, 0x85, 0xff, 0x5b, 0xb2, 0x60, 0xdf, 0x2e],
    };
    const GUID_HIGH_PERFORMANCE: GUID = GUID {
        data1: 0x8c5e_7fda,
        data2: 0xe8bf,
        data3: 0x4a96,
        data4: [0x9a, 0x85, 0xa6, 0xe2, 0x3a, 0x8c, 0x63, 0x5c],
    };
    const GUID_POWER_SAVER: GUID = GUID {
        data1: 0xa184_1308,
        data2: 0x3541,
        data3: 0x4fab,
        data4: [0xbc, 0x81, 0xf7, 0x15, 0x56, 0xf2, 0x0b, 0x4a],
    };
    const GUID_ULTIMATE: GUID = GUID {
        data1: 0xe9a4_2b02,
        data2: 0xd5df,
        data3: 0x448d,
        data4: [0xaa, 0x00, 0x03, 0xf1, 0x47, 0x49, 0xeb, 0x61],
    };

    struct LocalAllocGuard(HLOCAL);

    impl Drop for LocalAllocGuard {
        fn drop(&mut self) {
            if !self.0 .0.is_null() {
                // SAFETY: `self.0` was allocated by `PowerGetActiveScheme` via `LocalAlloc`
                // and is freed exactly once when this guard is dropped.
                unsafe {
                    let _ = LocalFree(self.0);
                }
            }
        }
    }

    fn guid_to_canonical_string(guid: &GUID) -> String {
        format!(
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            guid.data1,
            guid.data2,
            guid.data3,
            guid.data4[0],
            guid.data4[1],
            guid.data4[2],
            guid.data4[3],
            guid.data4[4],
            guid.data4[5],
            guid.data4[6],
            guid.data4[7],
        )
    }

    fn win_guid_from_plan_id(id: &str) -> Option<GUID> {
        match id {
            "balanced" => Some(GUID_BALANCED),
            "high_performance" => Some(GUID_HIGH_PERFORMANCE),
            "power_saver" => Some(GUID_POWER_SAVER),
            "ultimate" => Some(GUID_ULTIMATE),
            _ => None,
        }
    }

    fn get_active_power_plan() -> String {
        let mut raw_guid: *mut GUID = std::ptr::null_mut();
        // SAFETY: `PowerGetActiveScheme` accepts a null root HKEY and writes a
        // LocalAlloc-owned `*mut GUID` into the valid stack pointer `&mut raw_guid`.
        let err = unsafe { PowerGetActiveScheme(None, &mut raw_guid) };
        if err != ERROR_SUCCESS || raw_guid.is_null() {
            log::warn!("PowerGetActiveScheme failed with Win32 error {}", err.0);
            return "custom".to_string();
        }
        let _guard = LocalAllocGuard(HLOCAL(raw_guid.cast::<c_void>()));
        // SAFETY: `PowerGetActiveScheme` succeeded and returned a non-null, properly
        // aligned pointer to a valid `GUID`, kept alive by `_guard`.
        let guid = unsafe { &*raw_guid };
        power_plan_id_from_guid(&guid_to_canonical_string(guid)).to_string()
    }

    pub fn set_power_plan(plan: &str) -> Result<(), String> {
        let guid = win_guid_from_plan_id(plan)
            .ok_or_else(|| format!("Unsupported power plan '{plan}'"))?;
        // SAFETY: `guid` is a valid stack `GUID` living for the entire duration of the call.
        let err = unsafe { PowerSetActiveScheme(None, Some(&guid)) };
        if err != ERROR_SUCCESS {
            return Err(format!(
                "Failed to activate power plan '{plan}': Win32 error {}",
                err.0
            ));
        }
        Ok(())
    }

    fn get_sticky_keys() -> Result<STICKYKEYS, String> {
        let mut sk = STICKYKEYS {
            cbSize: size_of::<STICKYKEYS>() as u32,
            dwFlags: STICKYKEYS_FLAGS(0),
        };
        // SAFETY: `sk.cbSize` is set to `size_of::<STICKYKEYS>()`, and `pvparam` points
        // to the valid stack-allocated `sk` for the duration of the call.
        unsafe {
            SystemParametersInfoW(
                SPI_GETSTICKYKEYS,
                sk.cbSize,
                Some((&mut sk as *mut STICKYKEYS).cast::<c_void>()),
                windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(|e| format!("SPI_GETSTICKYKEYS failed: {e}"))?;
        Ok(sk)
    }

    fn get_filter_keys() -> Result<FILTERKEYS, String> {
        let mut fk = FILTERKEYS {
            cbSize: size_of::<FILTERKEYS>() as u32,
            dwFlags: 0,
            iWaitMSec: 0,
            iDelayMSec: 0,
            iRepeatMSec: 0,
            iBounceMSec: 0,
        };
        // SAFETY: `fk.cbSize` is set to `size_of::<FILTERKEYS>()`, and `pvparam` points
        // to the valid stack-allocated `fk` for the duration of the call.
        unsafe {
            SystemParametersInfoW(
                SPI_GETFILTERKEYS,
                fk.cbSize,
                Some((&mut fk as *mut FILTERKEYS).cast::<c_void>()),
                windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .map_err(|e| format!("SPI_GETFILTERKEYS failed: {e}"))?;
        Ok(fk)
    }

    pub fn get_game_mode_status() -> GameModeStatus {
        let sticky_keys_hotkey = match get_sticky_keys() {
            Ok(sk) => is_sticky_hotkey_enabled(sk.dwFlags.0),
            Err(err) => {
                log::warn!("{err}");
                false
            }
        };
        let filter_keys_hotkey = match get_filter_keys() {
            Ok(fk) => is_filter_hotkey_enabled(fk.dwFlags),
            Err(err) => {
                log::warn!("{err}");
                false
            }
        };
        GameModeStatus {
            power_plan: get_active_power_plan(),
            sticky_keys_hotkey,
            filter_keys_hotkey,
        }
    }

    pub fn set_sticky_filter_hotkeys_disabled(disable: bool) -> Result<GameModeStatus, String> {
        debug_assert_eq!(
            SKF_HOTKEYACTIVE.0 | SKF_CONFIRMHOTKEY.0 | SKF_HOTKEYSOUND.0,
            SKF_POPUP_MASK
        );
        debug_assert_eq!(
            FKF_HOTKEYACTIVE | FKF_CONFIRMHOTKEY | FKF_HOTKEYSOUND,
            FKF_POPUP_MASK
        );

        let update_flags = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;

        let mut sk = get_sticky_keys()?;
        sk.cbSize = size_of::<STICKYKEYS>() as u32;
        sk.dwFlags = STICKYKEYS_FLAGS(apply_sticky_hotkey_flags(sk.dwFlags.0, disable));
        // SAFETY: `sk.cbSize` matches `size_of::<STICKYKEYS>()` and `pvparam` points to
        // a valid initialized `STICKYKEYS` struct for the duration of the call.
        unsafe {
            SystemParametersInfoW(
                SPI_SETSTICKYKEYS,
                sk.cbSize,
                Some((&mut sk as *mut STICKYKEYS).cast::<c_void>()),
                update_flags,
            )
        }
        .map_err(|e| format!("SPI_SETSTICKYKEYS failed: {e}"))?;

        let mut fk = get_filter_keys()?;
        fk.cbSize = size_of::<FILTERKEYS>() as u32;
        fk.dwFlags = apply_filter_hotkey_flags(fk.dwFlags, disable);
        // SAFETY: `fk.cbSize` matches `size_of::<FILTERKEYS>()` and `pvparam` points to
        // a valid initialized `FILTERKEYS` struct for the duration of the call.
        unsafe {
            SystemParametersInfoW(
                SPI_SETFILTERKEYS,
                fk.cbSize,
                Some((&mut fk as *mut FILTERKEYS).cast::<c_void>()),
                update_flags,
            )
        }
        .map_err(|e| format!("SPI_SETFILTERKEYS failed: {e}"))?;

        Ok(get_game_mode_status())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_plan_guid_roundtrip() {
        for plan in ["balanced", "high_performance", "power_saver", "ultimate"] {
            let guid = guid_from_power_plan_id(plan).expect("standard plan should map to GUID");
            assert_eq!(power_plan_id_from_guid(guid), plan);
            let braced_upper = format!("{{{}}}", guid.to_ascii_uppercase());
            assert_eq!(power_plan_id_from_guid(&braced_upper), plan);
        }
        assert_eq!(
            power_plan_id_from_guid("00000000-0000-0000-0000-000000000000"),
            "custom"
        );
        assert_eq!(
            guid_from_power_plan_id("  HIGH_PERFORMANCE "),
            Some(HIGH_PERFORMANCE_GUID_STR)
        );
        assert_eq!(guid_from_power_plan_id("custom"), None);
        assert_eq!(guid_from_power_plan_id(""), None);
    }

    #[test]
    fn sticky_and_filter_hotkey_flag_helpers() {
        let unrelated_flag = 0x0000_0002u32; // AVAILABLE flag
        let enabled =
            unrelated_flag | SKF_HOTKEYACTIVE_BIT | SKF_CONFIRMHOTKEY_BIT | SKF_HOTKEYSOUND_BIT;

        assert!(is_sticky_hotkey_enabled(enabled));
        let disabled = apply_sticky_hotkey_flags(enabled, true);
        assert!(!is_sticky_hotkey_enabled(disabled));
        assert_eq!(disabled, unrelated_flag);
        assert_eq!(apply_sticky_hotkey_flags(disabled, false), enabled);

        let fk_enabled =
            unrelated_flag | FKF_HOTKEYACTIVE_BIT | FKF_CONFIRMHOTKEY_BIT | FKF_HOTKEYSOUND_BIT;
        assert!(is_filter_hotkey_enabled(fk_enabled));
        let fk_disabled = apply_filter_hotkey_flags(fk_enabled, true);
        assert!(!is_filter_hotkey_enabled(fk_disabled));
        assert_eq!(fk_disabled, unrelated_flag);
        assert_eq!(apply_filter_hotkey_flags(fk_disabled, false), fk_enabled);
    }

    #[test]
    fn set_power_plan_rejects_unknown_id() {
        let err = set_power_plan("turbo_max_overdrive").unwrap_err();
        assert!(err.contains("Unsupported power plan"));
    }

    #[test]
    fn linux_power_profile_mapping() {
        assert_eq!(
            power_plan_id_from_linux_profile("performance\n"),
            "high_performance"
        );
        assert_eq!(power_plan_id_from_linux_profile("balanced"), "balanced");
        assert_eq!(
            power_plan_id_from_linux_profile("power-saver"),
            "power_saver"
        );
        assert_eq!(power_plan_id_from_linux_profile("low-power"), "power_saver");
        assert_eq!(power_plan_id_from_linux_profile("mystery"), "custom");

        assert_eq!(
            linux_profile_from_power_plan_id("high_performance"),
            Some("performance")
        );
        assert_eq!(
            linux_profile_from_power_plan_id("ultimate"),
            Some("performance")
        );
        assert_eq!(
            linux_profile_from_power_plan_id("balanced"),
            Some("balanced")
        );
        assert_eq!(
            linux_profile_from_power_plan_id("power_saver"),
            Some("power-saver")
        );
        assert_eq!(linux_profile_from_power_plan_id("custom"), None);

        assert_eq!(
            acpi_platform_profile_from_power_plan_id("power_saver"),
            Some("low-power")
        );
    }
}
