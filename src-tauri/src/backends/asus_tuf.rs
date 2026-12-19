use crate::config::TufPowerFlags;
use crate::traits::{RgbColor, RgbController, RgbEffect, RgbSpeed};
use std::sync::Mutex;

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

const CONTROL_CODE: u32 = 0x0022_240C;
const DEVS: u32 = 0x5356_4544; // "DEVS"

const TUF_KB_BRIGHTNESS: u32 = 0x0005_0021;
const TUF_KB: u32 = 0x0010_0056;
const TUF_KB2: u32 = 0x0010_005A;
const TUF_KB_STATE: u32 = 0x0010_0057;

const POWER_BOOT: u32 = 0x03 << 16;
const POWER_AWAKE: u32 = 0x0C << 16;
const POWER_SLEEP: u32 = 0x30 << 16;
const POWER_SHUTDOWN: u32 = 0xC0 << 16;

/// Serializes all `\\.\ATKACPI` IOCTL calls so background animations never race with user commands.
static ACPI_LOCK: Mutex<()> = Mutex::new(());

#[cfg(windows)]
struct AcpiHandle(HANDLE);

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
    fn call_method(method_id: u32, args: &[u8]) -> Result<i32, String> {
        let _guard = ACPI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let handle = Self::open_acpi()?;

        let args_len = u32::try_from(args.len()).map_err(|_| "ACPI args too large".to_string())?;
        let mut in_buf = Vec::with_capacity(8 + args.len());
        in_buf.extend_from_slice(&method_id.to_le_bytes());
        in_buf.extend_from_slice(&args_len.to_le_bytes());
        in_buf.extend_from_slice(args);

        let in_len =
            u32::try_from(in_buf.len()).map_err(|_| "ACPI buffer too large".to_string())?;
        let mut out_buf = [0u8; 16];
        let mut bytes_returned: u32 = 0;

        // SAFETY: `handle.0` is valid for the duration of this call; `in_buf` and `out_buf`
        // are valid readable/writable buffers of `in_len` and `out_buf.len()` bytes respectively,
        // and `bytes_returned` is a valid mutable stack variable.
        let res = unsafe {
            DeviceIoControl(
                handle.0,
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

    #[cfg(not(windows))]
    fn call_method(_method_id: u32, _args: &[u8]) -> Result<i32, String> {
        Err("ASUS ATKACPI is only supported on Windows".into())
    }

    fn device_set_u32(device_id: u32, status: u32) -> Result<i32, String> {
        let mut args = [0u8; 8];
        args[0..4].copy_from_slice(&device_id.to_le_bytes());
        args[4..8].copy_from_slice(&status.to_le_bytes());
        Self::call_method(DEVS, &args)
    }

    fn device_set_bytes(device_id: u32, params: &[u8]) -> Result<i32, String> {
        let mut args = Vec::with_capacity(4 + params.len());
        args.extend_from_slice(&device_id.to_le_bytes());
        args.extend_from_slice(params);
        Self::call_method(DEVS, &args)
    }

    /// Sets TUF keyboard backlight brightness (0 = Off, 1 = Low, 2 = Medium, 3 = High).
    pub fn set_brightness(&self, level: u8) -> Result<(), String> {
        let clamped = level.min(3);
        let param = 0x80u32 | (clamped as u32 & 0x7F);
        Self::device_set_u32(TUF_KB_BRIGHTNESS, param)?;
        Ok(())
    }

    /// Sets TUF keyboard RGB effect, color, and animation speed.
    pub fn set_rgb(
        &self,
        effect: RgbEffect,
        color: RgbColor,
        speed: RgbSpeed,
    ) -> Result<(), String> {
        let mut payload = [
            0xB4u8,
            effect.as_tuf_byte(),
            color.r,
            color.g,
            color.b,
            speed.as_tuf_byte(),
        ];

        let result = Self::device_set_bytes(TUF_KB, &payload)?;
        if result != 1 {
            payload[0] = 0xB3;
            let _ = Self::device_set_bytes(TUF_KB2, &payload);
            payload[0] = 0xB4;
            Self::device_set_bytes(TUF_KB2, &payload)?;
        }
        Ok(())
    }

    /// Sets TUF keyboard backlight power state flags (awake, boot, sleep, shutdown).
    pub fn set_power_flags(&self, flags: &TufPowerFlags) -> Result<(), String> {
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
}

impl RgbController for AsusTufController {
    fn device_name(&self) -> String {
        "ASUS TUF Keyboard (ATKACPI)".into()
    }

    fn is_connected(&self) -> bool {
        #[cfg(windows)]
        {
            Self::open_acpi().is_ok()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    fn apply_static_color(&self, color: RgbColor) -> Result<(), String> {
        self.set_rgb(RgbEffect::Static, color, RgbSpeed::Normal)
    }
}
