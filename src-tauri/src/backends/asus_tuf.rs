use crate::config::TufPowerFlags;
use crate::traits::{RgbColor, RgbController, RgbEffect, RgbSpeed};
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::sync::atomic::{AtomicU8, Ordering};
#[cfg(windows)]
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use windows::core::w;
#[cfg(windows)]
use windows::Win32::Foundation::{
    CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
#[cfg(windows)]
use windows::Win32::System::IO::DeviceIoControl;

#[cfg(windows)]
const CONTROL_CODE: u32 = 0x0022_240C;
const DEVS: u32 = 0x5356_4544; // "DEVS"

#[cfg(windows)]
const TUF_KB_BRIGHTNESS: u32 = 0x0005_0021;
#[cfg(windows)]
const TUF_KB: u32 = 0x0010_0056;
#[cfg(windows)]
const TUF_KB2: u32 = 0x0010_005A;
#[cfg(windows)]
const TUF_KB_STATE: u32 = 0x0010_0057;
/// Documented ASUS WMI battery charge limit device ID (same as G-Helper / Linux `asus-nb-wmi`).
const ASUS_WMI_DEVID_RSOC: u32 = 0x0012_0057;

#[cfg(windows)]
const POWER_BOOT: u32 = 0x03 << 16;
#[cfg(windows)]
const POWER_AWAKE: u32 = 0x0C << 16;
#[cfg(windows)]
const POWER_SLEEP: u32 = 0x30 << 16;
#[cfg(windows)]
const POWER_SHUTDOWN: u32 = 0xC0 << 16;

#[cfg(windows)]
const MAX_ACPI_ARGS: usize = 24;
#[cfg(windows)]
const MAX_DEVICE_PARAMS: usize = 20;

#[cfg(windows)]
const KB_MODE_UNKNOWN: u8 = 0;
#[cfg(windows)]
const KB_MODE_PRIMARY: u8 = 1; // TUF_KB (0x0010_0056)
#[cfg(windows)]
const KB_MODE_FALLBACK: u8 = 2; // TUF_KB2 (0x0010_005A)

#[cfg(target_os = "linux")]
const LINUX_KBD_BRIGHTNESS_PATH: &str = "/sys/class/leds/asus::kbd_backlight/brightness";
#[cfg(target_os = "linux")]
const LINUX_KBD_RGB_MODE_PATH: &str = "/sys/class/leds/asus::kbd_backlight/kbd_rgb_mode";
#[cfg(target_os = "linux")]
const LINUX_KBD_RGB_STATE_PATH: &str = "/sys/class/leds/asus::kbd_backlight/kbd_rgb_state";
#[cfg(target_os = "linux")]
const LINUX_POWER_SUPPLY_DIR: &str = "/sys/class/power_supply";

/// Serializes all `\\.\ATKACPI` IOCTL calls and caches the persistent kernel handle
/// so 24 FPS animations never pay `CreateFileW`/`CloseHandle` overhead per frame.
#[cfg(windows)]
static ACPI_LOCK: Mutex<Option<AcpiHandle>> = Mutex::new(None);

/// Cached connectivity for the fixed motherboard `\\.\ATKACPI` interface.
#[cfg(windows)]
static ACPI_CONNECTED: OnceLock<bool> = OnceLock::new();

/// Cached keyboard device method (`TUF_KB` vs `TUF_KB2`) to avoid extra IOCTLs per frame.
#[cfg(windows)]
static TUF_KB_MODE: AtomicU8 = AtomicU8::new(KB_MODE_UNKNOWN);

#[cfg(windows)]
struct AcpiHandle(HANDLE);

// SAFETY: Windows kernel file handles (`HANDLE`) are process-wide and safe to send
// across threads; all I/O through `AcpiHandle` is serialized by `ACPI_LOCK`.
#[cfg(windows)]
unsafe impl Send for AcpiHandle {}

#[cfg(windows)]
impl Drop for AcpiHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a valid, owned kernel handle opened via `CreateFileW`
            // and is closed exactly once when `AcpiHandle` is dropped.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Native Win32 ACPI controller for ASUS TUF laptop keyboards (`\\.\ATKACPI`).
pub struct AsusTufController;

impl Default for AsusTufController {
    fn default() -> Self {
        Self::new()
    }
}

impl AsusTufController {
    pub fn new() -> Self {
        Self
    }

    #[cfg(windows)]
    fn open_acpi() -> Result<AcpiHandle, String> {
        // SAFETY: `w!(r"\\.\ATKACPI")` is a valid static NUL-terminated UTF-16 string.
        // All optional pointer arguments are `None` and the returned handle is immediately
        // wrapped in `AcpiHandle` so it cannot leak.
        let handle = unsafe {
            CreateFileW(
                w!(r"\\.\ATKACPI"),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                HANDLE::default(),
            )
        }
        .map_err(|e| format!("Failed to open \\\\.\\ATKACPI: {e}"))?;

        if handle == INVALID_HANDLE_VALUE {
            return Err("Invalid handle returned for \\\\.\\ATKACPI".into());
        }
        Ok(AcpiHandle(handle))
    }

    #[cfg(windows)]
    fn ioctl_call(handle: HANDLE, in_buf: &[u8]) -> Result<i32, String> {
        let in_len =
            u32::try_from(in_buf.len()).map_err(|_| "ACPI buffer too large".to_string())?;
        let mut out_buf = [0u8; 16];
        let mut bytes_returned: u32 = 0;

        // SAFETY: `handle` is valid for the duration of this call; `in_buf` and `out_buf`
        // are valid readable/writable buffers of `in_len` and `out_buf.len()` bytes respectively,
        // and `bytes_returned` is a valid mutable stack variable.
        let res = unsafe {
            DeviceIoControl(
                handle,
                CONTROL_CODE,
                Some(in_buf.as_ptr() as *const c_void),
                in_len,
                Some(out_buf.as_mut_ptr() as *mut c_void),
                out_buf.len() as u32,
                Some(&mut bytes_returned),
                None,
            )
        };

        res.map_err(|e| format!("DeviceIoControl failed: {e}"))?;
        if bytes_returned < 4 {
            return Ok(0);
        }
        Ok(i32::from_le_bytes([
            out_buf[0], out_buf[1], out_buf[2], out_buf[3],
        ]))
    }

    #[cfg(windows)]
    fn send_raw_ioctl(payload: &[u8]) -> Result<i32, String> {
        let mut guard = ACPI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(Self::open_acpi()?);
        }

        let handle = guard.as_ref().expect("ACPI handle initialized above").0;
        match Self::ioctl_call(handle, payload) {
            Ok(val) => Ok(val),
            Err(first_err) => {
                // Drop stale handle and retry once with a fresh connection.
                log::debug!("ATKACPI IOCTL failed ({first_err}); reopening handle and retrying");
                *guard = None;
                let fresh = Self::open_acpi()?;
                let fresh_handle = fresh.0;
                *guard = Some(fresh);
                Self::ioctl_call(fresh_handle, payload)
            }
        }
    }

    #[cfg(windows)]
    fn send_ioctl(&self, payload: &[u8]) -> Result<i32, String> {
        Self::send_raw_ioctl(payload)
    }

    #[cfg(windows)]
    fn call_method(method_id: u32, args: &[u8]) -> Result<i32, String> {
        if args.len() > MAX_ACPI_ARGS {
            return Err("ACPI args too large".into());
        }

        let args_len = args.len() as u32;
        let mut in_buf = [0u8; 8 + MAX_ACPI_ARGS];
        in_buf[0..4].copy_from_slice(&method_id.to_le_bytes());
        in_buf[4..8].copy_from_slice(&args_len.to_le_bytes());
        in_buf[8..8 + args.len()].copy_from_slice(args);
        Self::send_raw_ioctl(&in_buf[..8 + args.len()])
    }

    #[cfg(windows)]
    fn device_set_u32(device_id: u32, status: u32) -> Result<i32, String> {
        let mut args = [0u8; 8];
        args[0..4].copy_from_slice(&device_id.to_le_bytes());
        args[4..8].copy_from_slice(&status.to_le_bytes());
        Self::call_method(DEVS, &args)
    }

    #[cfg(windows)]
    fn device_set_bytes(device_id: u32, params: &[u8]) -> Result<i32, String> {
        if params.len() > MAX_DEVICE_PARAMS {
            return Err("ACPI device params too large".into());
        }
        let mut args = [0u8; 4 + MAX_DEVICE_PARAMS];
        args[0..4].copy_from_slice(&device_id.to_le_bytes());
        args[4..4 + params.len()].copy_from_slice(params);
        Self::call_method(DEVS, &args[..4 + params.len()])
    }

    #[cfg(target_os = "linux")]
    fn find_battery_threshold_path(power_supply_dir: &Path) -> Option<PathBuf> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(power_supply_dir)
            .ok()?
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if !name_str.starts_with("BAT") {
                    return None;
                }
                let threshold = entry.path().join("charge_control_end_threshold");
                threshold.exists().then_some(threshold)
            })
            .collect();
        entries.sort();
        entries.into_iter().next()
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn unavailable_error() -> String {
        #[cfg(target_os = "macos")]
        {
            "ASUS ACPI is not available on macOS".into()
        }
        #[cfg(not(target_os = "macos"))]
        {
            "ASUS ACPI is not available on this platform".into()
        }
    }

    /// Sets TUF keyboard backlight brightness (0 = Off, 1 = Low, 2 = Medium, 3 = High).
    pub fn set_brightness(&self, level: u8) -> Result<(), String> {
        #[cfg(windows)]
        {
            let clamped = level.min(3);
            let param = 0x80u32 | (clamped as u32 & 0x7F);
            Self::device_set_u32(TUF_KB_BRIGHTNESS, param)?;
            Ok(())
        }
        #[cfg(target_os = "linux")]
        {
            let clamped = level.min(3);
            std::fs::write(LINUX_KBD_BRIGHTNESS_PATH, clamped.to_string())
                .map_err(|e| format!("Failed to write {LINUX_KBD_BRIGHTNESS_PATH}: {e}"))
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = level;
            Err(Self::unavailable_error())
        }
    }

    /// Sets TUF keyboard RGB effect, color, and animation speed.
    pub fn set_rgb(
        &self,
        effect: RgbEffect,
        color: RgbColor,
        speed: RgbSpeed,
    ) -> Result<(), String> {
        #[cfg(windows)]
        {
            let mut payload = [
                0xB4u8,
                effect.as_tuf_byte(),
                color.r,
                color.g,
                color.b,
                speed.as_tuf_byte(),
            ];

            match TUF_KB_MODE.load(Ordering::Relaxed) {
                KB_MODE_PRIMARY => {
                    let result = Self::device_set_bytes(TUF_KB, &payload)?;
                    if result != 1 {
                        TUF_KB_MODE.store(KB_MODE_FALLBACK, Ordering::Relaxed);
                        payload[0] = 0xB3;
                        let _ = Self::device_set_bytes(TUF_KB2, &payload);
                        payload[0] = 0xB4;
                        Self::device_set_bytes(TUF_KB2, &payload)?;
                    }
                }
                KB_MODE_FALLBACK => {
                    payload[0] = 0xB3;
                    let _ = Self::device_set_bytes(TUF_KB2, &payload);
                    payload[0] = 0xB4;
                    Self::device_set_bytes(TUF_KB2, &payload)?;
                }
                _ => {
                    let result = Self::device_set_bytes(TUF_KB, &payload)?;
                    if result == 1 {
                        TUF_KB_MODE.store(KB_MODE_PRIMARY, Ordering::Relaxed);
                    } else {
                        TUF_KB_MODE.store(KB_MODE_FALLBACK, Ordering::Relaxed);
                        payload[0] = 0xB3;
                        let _ = Self::device_set_bytes(TUF_KB2, &payload);
                        payload[0] = 0xB4;
                        Self::device_set_bytes(TUF_KB2, &payload)?;
                    }
                }
            }
            Ok(())
        }
        #[cfg(target_os = "linux")]
        {
            let mode = format_linux_rgb_mode(effect, color, speed);
            std::fs::write(LINUX_KBD_RGB_MODE_PATH, mode)
                .map_err(|e| format!("Failed to write {LINUX_KBD_RGB_MODE_PATH}: {e}"))
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = (effect, color, speed);
            Err(Self::unavailable_error())
        }
    }

    /// Sets TUF keyboard backlight power state flags (awake, boot, sleep, shutdown).
    pub fn set_power_flags(&self, flags: &TufPowerFlags) -> Result<(), String> {
        #[cfg(windows)]
        {
            let mut state: u32 = 0xBD | (0x01 << 8);
            if flags.boot {
                state |= POWER_BOOT;
            }
            if flags.awake {
                state |= POWER_AWAKE;
            }
            if flags.sleep {
                state |= POWER_SLEEP;
            }
            if flags.shutdown {
                state |= POWER_SHUTDOWN;
            }

            let res = Self::device_set_u32(TUF_KB_STATE, state)?;
            if res == 0 {
                let _ = Self::device_set_u32(TUF_KB_STATE, state & !(0x01 << 8));
            }
            Ok(())
        }
        #[cfg(target_os = "linux")]
        {
            let state =
                format_linux_rgb_state(flags.boot, flags.awake, flags.sleep, flags.shutdown);
            std::fs::write(LINUX_KBD_RGB_STATE_PATH, state)
                .map_err(|e| format!("Failed to write {LINUX_KBD_RGB_STATE_PATH}: {e}"))
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = flags;
            Err(Self::unavailable_error())
        }
    }

    /// Sets the ASUS laptop battery charge limit percentage (clamped to `40..=100`)
    /// via `DEVS 0x00120057` (`ASUS_WMI_DEVID_RSOC`) on Windows or
    /// `/sys/class/power_supply/BAT*/charge_control_end_threshold` on Linux.
    /// Returns the clamped limit.
    pub fn set_battery_charge_limit(&self, limit_pct: u8) -> Result<u8, String> {
        #[cfg(windows)]
        {
            let (payload, clamped) = build_charge_limit_payload(limit_pct);
            self.send_ioctl(&payload)?;
            Ok(clamped)
        }
        #[cfg(target_os = "linux")]
        {
            let clamped = limit_pct.clamp(40, 100);
            let path = Self::find_battery_threshold_path(Path::new(LINUX_POWER_SUPPLY_DIR))
                .ok_or_else(|| {
                    "No /sys/class/power_supply/BAT*/charge_control_end_threshold found".to_string()
                })?;
            std::fs::write(&path, clamped.to_string())
                .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
            Ok(clamped)
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = limit_pct;
            Err(Self::unavailable_error())
        }
    }
}

/// Formats the Linux `asus-nb-wmi` sysfs payload for `kbd_rgb_mode`:
/// `"1 <mode> <r> <g> <b> <speed>\n"` using `effect.as_tuf_byte()` and `speed.as_tuf_byte()`.
pub fn format_linux_rgb_mode(effect: RgbEffect, color: RgbColor, speed: RgbSpeed) -> String {
    format!(
        "1 {} {} {} {} {}\n",
        effect.as_tuf_byte(),
        color.r,
        color.g,
        color.b,
        speed.as_tuf_byte()
    )
}

/// Formats the Linux `asus-nb-wmi` sysfs payload for `kbd_rgb_state`:
/// `"1 <boot> <awake> <sleep> <shutdown>\n"` with `0`/`1` flags.
pub fn format_linux_rgb_state(boot: bool, awake: bool, sleep: bool, shutdown: bool) -> String {
    format!(
        "1 {} {} {} {}\n",
        u8::from(boot),
        u8::from(awake),
        u8::from(sleep),
        u8::from(shutdown)
    )
}

/// Builds the 16-byte `DEVS` ATKACPI payload `[DEVS, 8, ASUS_WMI_DEVID_RSOC, clamped]`
/// in little-endian order, clamping `limit_pct` to `40..=100`.
pub fn build_charge_limit_payload(limit_pct: u8) -> ([u8; 16], u8) {
    let clamped = limit_pct.clamp(40, 100);
    let mut payload = [0u8; 16];
    payload[0..4].copy_from_slice(&DEVS.to_le_bytes());
    payload[4..8].copy_from_slice(&8u32.to_le_bytes());
    payload[8..12].copy_from_slice(&ASUS_WMI_DEVID_RSOC.to_le_bytes());
    payload[12..16].copy_from_slice(&(clamped as u32).to_le_bytes());
    (payload, clamped)
}

impl RgbController for AsusTufController {
    fn device_name(&self) -> String {
        #[cfg(target_os = "linux")]
        {
            "ASUS TUF Keyboard (asus-nb-wmi)".into()
        }
        #[cfg(not(target_os = "linux"))]
        {
            "ASUS TUF Keyboard (ATKACPI)".into()
        }
    }

    fn is_connected(&self) -> bool {
        #[cfg(windows)]
        {
            *ACPI_CONNECTED.get_or_init(|| {
                let mut guard = ACPI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
                if guard.is_some() {
                    return true;
                }
                match Self::open_acpi() {
                    Ok(handle) => {
                        *guard = Some(handle);
                        true
                    }
                    Err(_) => false,
                }
            })
        }
        #[cfg(target_os = "linux")]
        {
            Path::new(LINUX_KBD_BRIGHTNESS_PATH).exists()
                || Path::new(LINUX_KBD_RGB_MODE_PATH).exists()
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            false
        }
    }

    fn apply_static_color(&self, color: RgbColor) -> Result<(), String> {
        self.set_rgb(RgbEffect::Static, color, RgbSpeed::Normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charge_limit_payload_clamps_bounds() {
        let (low_payload, low) = build_charge_limit_payload(10);
        assert_eq!(low, 40);
        assert_eq!(
            low_payload,
            [
                0x44, 0x45, 0x56, 0x53, // "DEVS"
                0x08, 0x00, 0x00, 0x00, // args len = 8
                0x57, 0x00, 0x12, 0x00, // ASUS_WMI_DEVID_RSOC (0x0012_0057)
                0x28, 0x00, 0x00, 0x00, // 40
            ]
        );

        let (high_payload, high) = build_charge_limit_payload(250);
        assert_eq!(high, 100);
        assert_eq!(
            high_payload,
            [
                0x44, 0x45, 0x56, 0x53, 0x08, 0x00, 0x00, 0x00, 0x57, 0x00, 0x12, 0x00, 0x64, 0x00,
                0x00, 0x00, // 100
            ]
        );
    }

    #[test]
    fn charge_limit_payload_golden_values() {
        for (limit, byte) in [(60u8, 0x3Cu8), (80, 0x50), (100, 0x64)] {
            let (payload, clamped) = build_charge_limit_payload(limit);
            assert_eq!(clamped, limit);
            assert_eq!(
                payload,
                [
                    0x44, 0x45, 0x56, 0x53, 0x08, 0x00, 0x00, 0x00, 0x57, 0x00, 0x12, 0x00, byte,
                    0x00, 0x00, 0x00,
                ]
            );
        }
    }

    #[test]
    fn linux_rgb_mode_formatting() {
        let color = RgbColor::new(255, 100, 0);
        assert_eq!(
            format_linux_rgb_mode(RgbEffect::Static, color, RgbSpeed::Normal),
            "1 0 255 100 0 235\n"
        );
        assert_eq!(
            format_linux_rgb_mode(
                RgbEffect::Breathing,
                RgbColor::new(10, 20, 30),
                RgbSpeed::Slow
            ),
            "1 1 10 20 30 225\n"
        );
        assert_eq!(
            format_linux_rgb_mode(
                RgbEffect::Strobe,
                RgbColor::new(0, 255, 128),
                RgbSpeed::Fast
            ),
            "1 10 0 255 128 245\n"
        );
    }

    #[test]
    fn linux_rgb_state_formatting() {
        assert_eq!(
            format_linux_rgb_state(true, true, false, false),
            "1 1 1 0 0\n"
        );
        assert_eq!(
            format_linux_rgb_state(false, true, true, false),
            "1 0 1 1 0\n"
        );
        assert_eq!(
            format_linux_rgb_state(true, false, false, true),
            "1 1 0 0 1\n"
        );
        assert_eq!(
            format_linux_rgb_state(false, false, false, false),
            "1 0 0 0 0\n"
        );
    }
}
