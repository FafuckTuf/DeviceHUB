//! Pure-Rust ViGEmBus kernel IOCTL client for virtual Xbox 360 and DualShock 4 controllers.
//!
//! Talks directly to the official Nefarius ViGEmBus device interface
//! (`GUID_DEVINTERFACE_BUSENUM_VIGEM`) via Win32 `SetupAPI`, `CreateFileW`, and
//! `DeviceIoControl` with zero external C DLLs, runtime wrappers, or subprocesses.

use crate::backends::gamepad::GamepadState;
#[cfg(any(windows, test))]
use std::mem::size_of;

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use std::time::Duration;
#[cfg(windows)]
use windows::core::{GUID, PCWSTR};
#[cfg(windows)]
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
#[cfg(windows)]
use windows::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_FUNCTION, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
#[cfg(windows)]
use windows::Win32::System::IO::DeviceIoControl;

/// Official download page for the Nefarius ViGEmBus kernel driver.
pub const VIGEM_RELEASES_URL: &str = "https://github.com/nefarius/ViGEmBus/releases/latest";

/// Device interface GUID exposed by ViGEmBus (`{96E42B22-F5E9-42F8-B043-ED0F932F014F}`).
#[cfg(windows)]
const GUID_DEVINTERFACE_BUSENUM_VIGEM: GUID =
    GUID::from_u128(0x96E4_2B22_F5E9_42F8_B043_ED0F_932F_014F);

// ViGEmBus protocol constants (from official ViGEmClient/Common.h & km/BusShared.h).
pub const VIGEM_COMMON_VERSION: u32 = 0x0001;
const FILE_DEVICE_BUSENUM: u32 = 0x2A;
const METHOD_BUFFERED: u32 = 0;
const FILE_READ_DATA: u32 = 1;
const FILE_WRITE_DATA: u32 = 2;

const fn ctl_code(device_type: u32, function: u32, method: u32, access: u32) -> u32 {
    (device_type << 16) | (access << 14) | (function << 2) | method
}

const fn busenum_w_ioctl(function: u32) -> u32 {
    ctl_code(
        FILE_DEVICE_BUSENUM,
        function,
        METHOD_BUFFERED,
        FILE_WRITE_DATA,
    )
}

const fn busenum_rw_ioctl(function: u32) -> u32 {
    ctl_code(
        FILE_DEVICE_BUSENUM,
        function,
        METHOD_BUFFERED,
        FILE_READ_DATA | FILE_WRITE_DATA,
    )
}

pub const IOCTL_VIGEM_PLUGIN_TARGET: u32 = busenum_w_ioctl(0x801);
pub const IOCTL_VIGEM_UNPLUG_TARGET: u32 = busenum_w_ioctl(0x801 + 0x001);
pub const IOCTL_VIGEM_CHECK_VERSION: u32 = busenum_w_ioctl(0x801 + 0x002);
pub const IOCTL_VIGEM_WAIT_DEVICE_READY: u32 = busenum_w_ioctl(0x801 + 0x003);
#[allow(dead_code)]
pub const IOCTL_XUSB_REQUEST_NOTIFICATION: u32 = busenum_rw_ioctl(0x801 + 0x200);
pub const IOCTL_XUSB_SUBMIT_REPORT: u32 = busenum_w_ioctl(0x801 + 0x201);
pub const IOCTL_DS4_SUBMIT_REPORT: u32 = busenum_w_ioctl(0x801 + 0x202);
#[allow(dead_code)]
pub const IOCTL_DS4_REQUEST_NOTIFICATION: u32 = busenum_w_ioctl(0x801 + 0x203);
pub const IOCTL_XUSB_GET_USER_INDEX: u32 = busenum_rw_ioctl(0x801 + 0x206);

pub const VIGEM_TARGET_XBOX360_WIRED: u32 = 0;
/// Value `1` is intentionally skipped in the ViGEmBus ABI.
pub const VIGEM_TARGET_DUALSHOCK4_WIRED: u32 = 2;

#[cfg(any(windows, target_os = "linux"))]
const XBOX360_VENDOR_ID: u16 = 0x045E;
#[cfg(any(windows, target_os = "linux"))]
const XBOX360_PRODUCT_ID: u16 = 0x028E;
#[cfg(any(windows, target_os = "linux"))]
const DS4_VENDOR_ID: u16 = 0x054C;
#[cfg(any(windows, target_os = "linux"))]
const DS4_PRODUCT_ID: u16 = 0x05C4;

// XUSB button bitmasks.
pub const XUSB_GAMEPAD_DPAD_UP: u16 = 0x0001;
pub const XUSB_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
pub const XUSB_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
pub const XUSB_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
pub const XUSB_GAMEPAD_START: u16 = 0x0010;
pub const XUSB_GAMEPAD_BACK: u16 = 0x0020;
pub const XUSB_GAMEPAD_LEFT_THUMB: u16 = 0x0040;
pub const XUSB_GAMEPAD_RIGHT_THUMB: u16 = 0x0080;
pub const XUSB_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
pub const XUSB_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
pub const XUSB_GAMEPAD_GUIDE: u16 = 0x0400;
pub const XUSB_GAMEPAD_A: u16 = 0x1000;
pub const XUSB_GAMEPAD_B: u16 = 0x2000;
pub const XUSB_GAMEPAD_X: u16 = 0x4000;
pub const XUSB_GAMEPAD_Y: u16 = 0x8000;

// DS4 D-pad hat values (low 4 bits of `w_buttons`).
pub const DS4_BUTTON_DPAD_NORTH: u16 = 0x0;
pub const DS4_BUTTON_DPAD_NORTHEAST: u16 = 0x1;
pub const DS4_BUTTON_DPAD_EAST: u16 = 0x2;
pub const DS4_BUTTON_DPAD_SOUTHEAST: u16 = 0x3;
pub const DS4_BUTTON_DPAD_SOUTH: u16 = 0x4;
pub const DS4_BUTTON_DPAD_SOUTHWEST: u16 = 0x5;
pub const DS4_BUTTON_DPAD_WEST: u16 = 0x6;
pub const DS4_BUTTON_DPAD_NORTHWEST: u16 = 0x7;
pub const DS4_BUTTON_DPAD_NONE: u16 = 0x8;

// DS4 button bitmasks (`w_buttons`).
pub const DS4_BUTTON_SQUARE: u16 = 1 << 4;
pub const DS4_BUTTON_CROSS: u16 = 1 << 5;
pub const DS4_BUTTON_CIRCLE: u16 = 1 << 6;
pub const DS4_BUTTON_TRIANGLE: u16 = 1 << 7;
pub const DS4_BUTTON_SHOULDER_LEFT: u16 = 1 << 8;
pub const DS4_BUTTON_SHOULDER_RIGHT: u16 = 1 << 9;
pub const DS4_BUTTON_TRIGGER_LEFT: u16 = 1 << 10;
pub const DS4_BUTTON_TRIGGER_RIGHT: u16 = 1 << 11;
pub const DS4_BUTTON_SHARE: u16 = 1 << 12;
pub const DS4_BUTTON_OPTIONS: u16 = 1 << 13;
pub const DS4_BUTTON_THUMB_LEFT: u16 = 1 << 14;
pub const DS4_BUTTON_THUMB_RIGHT: u16 = 1 << 15;

// DS4 special button bitmasks (`b_special`).
pub const DS4_SPECIAL_BUTTON_PS: u8 = 1 << 0;
pub const DS4_SPECIAL_BUTTON_TOUCHPAD: u8 = 1 << 1;

/// Supported virtual controller target types exposed by ViGEmBus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViGEmTargetKind {
    Xbox360,
    DualShock4,
}

impl ViGEmTargetKind {
    /// Parses a target identifier string (case-insensitive).
    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "xbox360" | "x360" | "xinput" => Some(Self::Xbox360),
            "dualshock4" | "ds4" => Some(Self::DualShock4),
            _ => None,
        }
    }

    /// Returns the canonical lowercase identifier for this target kind.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Xbox360 => "xbox360",
            Self::DualShock4 => "dualshock4",
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VigemCheckVersion {
    pub size: u32,
    pub version: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VigemPluginTarget {
    pub size: u32,
    pub serial_no: u32,
    pub target_type: u32,
    pub vendor_id: u16,
    pub product_id: u16,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VigemUnplugTarget {
    pub size: u32,
    pub serial_no: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VigemWaitDeviceReady {
    pub size: u32,
    pub serial_no: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XusbReport {
    pub w_buttons: u16,
    pub b_left_trigger: u8,
    pub b_right_trigger: u8,
    pub s_thumb_lx: i16,
    pub s_thumb_ly: i16,
    pub s_thumb_rx: i16,
    pub s_thumb_ry: i16,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XusbSubmitReport {
    pub size: u32,
    pub serial_no: u32,
    pub report: XusbReport,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XusbGetUserIndex {
    pub size: u32,
    pub serial_no: u32,
    pub user_index: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ds4Report {
    pub b_thumb_lx: u8,
    pub b_thumb_ly: u8,
    pub b_thumb_rx: u8,
    pub b_thumb_ry: u8,
    pub w_buttons: u16,
    pub b_special: u8,
    pub b_trigger_l: u8,
    pub b_trigger_r: u8,
}

impl Default for Ds4Report {
    fn default() -> Self {
        Self {
            b_thumb_lx: 0x80,
            b_thumb_ly: 0x80,
            b_thumb_rx: 0x80,
            b_thumb_ry: 0x80,
            w_buttons: DS4_BUTTON_DPAD_NONE,
            b_special: 0,
            b_trigger_l: 0,
            b_trigger_r: 0,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ds4SubmitReport {
    pub size: u32,
    pub serial_no: u32,
    pub report: Ds4Report,
}

fn unit_to_i16(v: f32) -> i16 {
    if v.is_nan() {
        return 0;
    }
    let clamped = v.clamp(-1.0, 1.0);
    if clamped >= 0.0 {
        (clamped * 32767.0).round() as i16
    } else {
        (clamped * 32768.0).round().clamp(-32768.0, 0.0) as i16
    }
}

fn unit_to_u8(v: f32) -> u8 {
    if v.is_nan() {
        return 0;
    }
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Maps a normalized stick axis `[-1.0, 1.0]` to DS4 byte space `[0x00, 0xFF]` with `0.0 -> 0x80`.
fn axis_to_ds4_u8(v: f32) -> u8 {
    if v.is_nan() {
        return 0x80;
    }
    let clamped = v.clamp(-1.0, 1.0);
    let raw = if clamped >= 0.0 {
        128.0 + clamped * 127.0
    } else {
        128.0 + clamped * 128.0
    };
    raw.round().clamp(0.0, 255.0) as u8
}

fn ds4_dpad_hat(up: bool, down: bool, left: bool, right: bool) -> u16 {
    let v_up = up && !down;
    let v_down = down && !up;
    let v_left = left && !right;
    let v_right = right && !left;

    match (v_up, v_down, v_left, v_right) {
        (true, false, false, false) => DS4_BUTTON_DPAD_NORTH,
        (true, false, false, true) => DS4_BUTTON_DPAD_NORTHEAST,
        (false, false, false, true) => DS4_BUTTON_DPAD_EAST,
        (false, true, false, true) => DS4_BUTTON_DPAD_SOUTHEAST,
        (false, true, false, false) => DS4_BUTTON_DPAD_SOUTH,
        (false, true, true, false) => DS4_BUTTON_DPAD_SOUTHWEST,
        (false, false, true, false) => DS4_BUTTON_DPAD_WEST,
        (true, false, true, false) => DS4_BUTTON_DPAD_NORTHWEST,
        _ => DS4_BUTTON_DPAD_NONE,
    }
}

/// Converts a normalized [`GamepadState`] into a ViGEmBus [`XusbReport`].
pub fn build_xusb_report(state: &GamepadState) -> XusbReport {
    let b = &state.buttons;
    let a = &state.axes;

    let mut w_buttons: u16 = 0;
    if b.dpad_up {
        w_buttons |= XUSB_GAMEPAD_DPAD_UP;
    }
    if b.dpad_down {
        w_buttons |= XUSB_GAMEPAD_DPAD_DOWN;
    }
    if b.dpad_left {
        w_buttons |= XUSB_GAMEPAD_DPAD_LEFT;
    }
    if b.dpad_right {
        w_buttons |= XUSB_GAMEPAD_DPAD_RIGHT;
    }
    if b.start {
        w_buttons |= XUSB_GAMEPAD_START;
    }
    if b.back {
        w_buttons |= XUSB_GAMEPAD_BACK;
    }
    if b.l3 {
        w_buttons |= XUSB_GAMEPAD_LEFT_THUMB;
    }
    if b.r3 {
        w_buttons |= XUSB_GAMEPAD_RIGHT_THUMB;
    }
    if b.lb {
        w_buttons |= XUSB_GAMEPAD_LEFT_SHOULDER;
    }
    if b.rb {
        w_buttons |= XUSB_GAMEPAD_RIGHT_SHOULDER;
    }
    if b.guide {
        w_buttons |= XUSB_GAMEPAD_GUIDE;
    }
    if b.a {
        w_buttons |= XUSB_GAMEPAD_A;
    }
    if b.b {
        w_buttons |= XUSB_GAMEPAD_B;
    }
    if b.x {
        w_buttons |= XUSB_GAMEPAD_X;
    }
    if b.y {
        w_buttons |= XUSB_GAMEPAD_Y;
    }

    XusbReport {
        w_buttons,
        b_left_trigger: unit_to_u8(a.lt),
        b_right_trigger: unit_to_u8(a.rt),
        s_thumb_lx: unit_to_i16(a.lx),
        s_thumb_ly: unit_to_i16(a.ly),
        s_thumb_rx: unit_to_i16(a.rx),
        s_thumb_ry: unit_to_i16(a.ry),
    }
}

/// Converts a normalized [`GamepadState`] into a ViGEmBus [`Ds4Report`].
///
/// Note that DS4 Y-axes are inverted relative to [`GamepadState`]:
/// `0x00` is UP and `0xFF` is DOWN (`0x80` is neutral).
pub fn build_ds4_report(state: &GamepadState) -> Ds4Report {
    let b = &state.buttons;
    let a = &state.axes;

    let b_trigger_l = unit_to_u8(a.lt);
    let b_trigger_r = unit_to_u8(a.rt);

    let mut w_buttons = ds4_dpad_hat(b.dpad_up, b.dpad_down, b.dpad_left, b.dpad_right);
    if b.x {
        w_buttons |= DS4_BUTTON_SQUARE;
    }
    if b.a {
        w_buttons |= DS4_BUTTON_CROSS;
    }
    if b.b {
        w_buttons |= DS4_BUTTON_CIRCLE;
    }
    if b.y {
        w_buttons |= DS4_BUTTON_TRIANGLE;
    }
    if b.lb {
        w_buttons |= DS4_BUTTON_SHOULDER_LEFT;
    }
    if b.rb {
        w_buttons |= DS4_BUTTON_SHOULDER_RIGHT;
    }
    if b_trigger_l > 0 {
        w_buttons |= DS4_BUTTON_TRIGGER_LEFT;
    }
    if b_trigger_r > 0 {
        w_buttons |= DS4_BUTTON_TRIGGER_RIGHT;
    }
    if b.back {
        w_buttons |= DS4_BUTTON_SHARE;
    }
    if b.start {
        w_buttons |= DS4_BUTTON_OPTIONS;
    }
    if b.l3 {
        w_buttons |= DS4_BUTTON_THUMB_LEFT;
    }
    if b.r3 {
        w_buttons |= DS4_BUTTON_THUMB_RIGHT;
    }

    let mut b_special = 0u8;
    if b.guide {
        b_special |= DS4_SPECIAL_BUTTON_PS;
    }
    if b.touchpad_click {
        b_special |= DS4_SPECIAL_BUTTON_TOUCHPAD;
    }

    Ds4Report {
        b_thumb_lx: axis_to_ds4_u8(a.lx),
        b_thumb_ly: axis_to_ds4_u8(-a.ly),
        b_thumb_rx: axis_to_ds4_u8(a.rx),
        b_thumb_ry: axis_to_ds4_u8(-a.ry),
        w_buttons,
        b_special,
        b_trigger_l,
        b_trigger_r,
    }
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
struct VigemHandle(HANDLE);

// SAFETY: Windows kernel file handles (`HANDLE`) are process-wide and safe to send
// across threads; `VigemHandle` owns the handle exclusively and closes it once on drop.
#[cfg(windows)]
unsafe impl Send for VigemHandle {}

#[cfg(windows)]
impl Drop for VigemHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is a valid, owned kernel handle opened via `CreateFileW`
            // and is closed exactly once when `VigemHandle` is dropped.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn open_vigem_devinfo() -> Option<DevInfoGuard> {
    // SAFETY: `GUID_DEVINTERFACE_BUSENUM_VIGEM` is a valid static GUID; optional arguments
    // are `None`. A returned valid handle is wrapped immediately in `DevInfoGuard`.
    let dev_info = unsafe {
        SetupDiGetClassDevsW(
            Some(&GUID_DEVINTERFACE_BUSENUM_VIGEM),
            None,
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    }
    .ok()?;
    if dev_info.is_invalid() {
        return None;
    }
    Some(DevInfoGuard(dev_info))
}

#[cfg(windows)]
fn find_vigem_device_path() -> Option<String> {
    let dev_info = open_vigem_devinfo()?;
    let mut iface_data = SP_DEVICE_INTERFACE_DATA {
        cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
        ..Default::default()
    };

    // SAFETY: `dev_info.0` is a valid device info set owned by `DevInfoGuard`,
    // `GUID_DEVINTERFACE_BUSENUM_VIGEM` is a valid GUID, and `iface_data.cbSize` is initialized.
    unsafe {
        SetupDiEnumDeviceInterfaces(
            dev_info.0,
            None,
            &GUID_DEVINTERFACE_BUSENUM_VIGEM,
            0,
            &mut iface_data,
        )
    }
    .ok()?;

    let mut required_size: u32 = 0;
    // SAFETY: First call queries the required buffer size with a null detail buffer.
    let _ = unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            dev_info.0,
            &iface_data,
            None,
            0,
            Some(&mut required_size),
            None,
        )
    };

    let min_size = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    let req = required_size as usize;
    if req < min_size {
        return None;
    }

    // Allocate with 4-byte alignment to satisfy `SP_DEVICE_INTERFACE_DETAIL_DATA_W`.
    let mut buf = vec![0u32; req.div_ceil(size_of::<u32>())];
    // Win32 requires `cbSize` to be the size of the fixed struct header (8 on 64-bit, 6 on 32-bit).
    let cb_size: u32 = if size_of::<usize>() == 8 { 8 } else { 6 };
    buf[0] = cb_size;

    // SAFETY: `buf` is 4-byte aligned, has length >= `required_size`, and its leading `cbSize`
    // field is initialized per the Win32 contract for `SP_DEVICE_INTERFACE_DETAIL_DATA_W`.
    unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            dev_info.0,
            &iface_data,
            Some(buf.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>()),
            required_size,
            None,
            None,
        )
    }
    .ok()?;

    let path_offset = std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
    if path_offset >= req {
        return None;
    }

    // SAFETY: `buf` holds `buf.len() * size_of::<u32>()` initialized bytes, and `req` does not
    // exceed that allocation because `buf` was sized via `req.div_ceil(size_of::<u32>())`.
    let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), req) };
    let units: Vec<u16> = bytes[path_offset..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_ne_bytes(c))
        .take_while(|&u| u != 0)
        .collect();
    if units.is_empty() {
        return None;
    }
    Some(String::from_utf16_lossy(&units))
}

#[cfg(windows)]
fn ioctl_in<T>(handle: HANDLE, code: u32, payload: &T) -> Result<(), windows::core::Error> {
    let in_len = u32::try_from(size_of::<T>()).unwrap_or(u32::MAX);
    let mut bytes_returned: u32 = 0;

    // SAFETY: `handle` is an open ViGEmBus device handle valid for the call duration;
    // `payload` is valid to read for `size_of::<T>()` bytes, and `bytes_returned` is writable.
    unsafe {
        DeviceIoControl(
            handle,
            code,
            Some((payload as *const T).cast::<c_void>()),
            in_len,
            None,
            0,
            Some(&mut bytes_returned),
            None,
        )
    }
}

#[cfg(windows)]
fn ioctl_in_out<T>(
    handle: HANDLE,
    code: u32,
    input: &T,
    output: &mut T,
) -> Result<(), windows::core::Error> {
    let len = u32::try_from(size_of::<T>()).unwrap_or(u32::MAX);
    let mut bytes_returned: u32 = 0;

    // SAFETY: `handle` is an open ViGEmBus device handle valid for the call duration;
    // `input` and `output` are distinct non-aliasing stack values of `size_of::<T>()` bytes,
    // and `bytes_returned` is writable.
    unsafe {
        DeviceIoControl(
            handle,
            code,
            Some((input as *const T).cast::<c_void>()),
            len,
            Some((output as *mut T).cast::<c_void>()),
            len,
            Some(&mut bytes_returned),
            None,
        )
    }
}

/// Returns `true` if a present Nefarius ViGEmBus device interface is detected.
#[cfg(windows)]
pub fn is_vigem_installed() -> bool {
    let Some(dev_info) = open_vigem_devinfo() else {
        return false;
    };
    let mut iface_data = SP_DEVICE_INTERFACE_DATA {
        cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
        ..Default::default()
    };

    // SAFETY: `dev_info.0` is a valid device info set owned by `DevInfoGuard`,
    // `GUID_DEVINTERFACE_BUSENUM_VIGEM` is a valid GUID, and `iface_data.cbSize` is initialized.
    unsafe {
        SetupDiEnumDeviceInterfaces(
            dev_info.0,
            None,
            &GUID_DEVINTERFACE_BUSENUM_VIGEM,
            0,
            &mut iface_data,
        )
    }
    .is_ok()
}

/// Returns `true` if a present Nefarius ViGEmBus device interface is detected.
#[cfg(target_os = "linux")]
pub fn is_vigem_installed() -> bool {
    std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .is_ok()
}

/// Returns `true` if a present Nefarius ViGEmBus device interface is detected.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn is_vigem_installed() -> bool {
    false
}

/// Active virtual gamepad target plugged into ViGEmBus.
///
/// Unplugs the virtual controller and closes the bus handle automatically on [`Drop`].
#[cfg(windows)]
pub struct VirtualGamepad {
    handle: VigemHandle,
    kind: ViGEmTargetKind,
    serial_no: u32,
    xinput_slot: Option<u32>,
}

#[cfg(windows)]
impl VirtualGamepad {
    /// Opens ViGEmBus, verifies the protocol version, and plugs in a virtual controller.
    pub fn connect(kind: ViGEmTargetKind) -> Result<Self, String> {
        let path = find_vigem_device_path().ok_or_else(|| {
            format!("ViGEmBus driver not found. Install it from {VIGEM_RELEASES_URL}")
        })?;
        let wide_path: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();

        // SAFETY: `wide_path` is a valid NUL-terminated UTF-16 string living across this call.
        // Optional security attributes are `None`; a valid handle is immediately wrapped in
        // `VigemHandle` so it cannot leak.
        let raw_handle = unsafe {
            CreateFileW(
                PCWSTR::from_raw(wide_path.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                HANDLE::default(),
            )
        }
        .map_err(|e| format!("Failed to open ViGEmBus device: {e}"))?;

        if raw_handle == INVALID_HANDLE_VALUE {
            return Err("Invalid handle returned for ViGEmBus device".into());
        }
        let handle = VigemHandle(raw_handle);

        let version = VigemCheckVersion {
            size: size_of::<VigemCheckVersion>() as u32,
            version: VIGEM_COMMON_VERSION,
        };
        ioctl_in(handle.0, IOCTL_VIGEM_CHECK_VERSION, &version)
            .map_err(|e| format!("ViGEmBus version check failed: {e}"))?;

        let (target_type, vendor_id, product_id) = match kind {
            ViGEmTargetKind::Xbox360 => (
                VIGEM_TARGET_XBOX360_WIRED,
                XBOX360_VENDOR_ID,
                XBOX360_PRODUCT_ID,
            ),
            ViGEmTargetKind::DualShock4 => {
                (VIGEM_TARGET_DUALSHOCK4_WIRED, DS4_VENDOR_ID, DS4_PRODUCT_ID)
            }
        };

        let mut serial_no = None;
        let mut last_err = None;
        for candidate in 1..=4u32 {
            let plugin = VigemPluginTarget {
                size: size_of::<VigemPluginTarget>() as u32,
                serial_no: candidate,
                target_type,
                vendor_id,
                product_id,
            };
            match ioctl_in(handle.0, IOCTL_VIGEM_PLUGIN_TARGET, &plugin) {
                Ok(()) => {
                    serial_no = Some(candidate);
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                }
            }
        }
        let serial_no = serial_no.ok_or_else(|| match last_err {
            Some(e) => format!("Failed to plug in virtual {} target: {e}", kind.as_str()),
            None => format!("Failed to plug in virtual {} target", kind.as_str()),
        })?;

        let wait_req = VigemWaitDeviceReady {
            size: size_of::<VigemWaitDeviceReady>() as u32,
            serial_no,
        };
        if let Err(e) = ioctl_in(handle.0, IOCTL_VIGEM_WAIT_DEVICE_READY, &wait_req) {
            if e.code() == ERROR_INVALID_FUNCTION.to_hresult() {
                // Older ViGEmBus versions do not implement WAIT_DEVICE_READY.
                std::thread::sleep(Duration::from_millis(150));
            } else {
                let unplug = VigemUnplugTarget {
                    size: size_of::<VigemUnplugTarget>() as u32,
                    serial_no,
                };
                let _ = ioctl_in(handle.0, IOCTL_VIGEM_UNPLUG_TARGET, &unplug);
                return Err(format!("ViGEmBus target did not become ready: {e}"));
            }
        }

        let xinput_slot = match kind {
            ViGEmTargetKind::Xbox360 => {
                let req = XusbGetUserIndex {
                    size: size_of::<XusbGetUserIndex>() as u32,
                    serial_no,
                    user_index: 0,
                };
                let mut resp = XusbGetUserIndex::default();
                match ioctl_in_out(handle.0, IOCTL_XUSB_GET_USER_INDEX, &req, &mut resp) {
                    Ok(()) if resp.user_index < 4 => Some(resp.user_index),
                    Ok(()) => {
                        log::debug!(
                            "ViGEmBus returned out-of-range XInput user index: {}",
                            resp.user_index
                        );
                        None
                    }
                    Err(e) => {
                        log::debug!("IOCTL_XUSB_GET_USER_INDEX failed: {e}");
                        None
                    }
                }
            }
            ViGEmTargetKind::DualShock4 => None,
        };

        Ok(Self {
            handle,
            kind,
            serial_no,
            xinput_slot,
        })
    }

    /// Returns the emulated controller type.
    pub fn kind(&self) -> ViGEmTargetKind {
        self.kind
    }

    /// Returns the XInput user index (`0..4`) assigned to a virtual Xbox 360 target, if known.
    pub fn xinput_user_index(&self) -> Option<u32> {
        self.xinput_slot
    }

    /// Submits a normalized [`GamepadState`] report to the virtual controller.
    pub fn submit_state(&self, state: &GamepadState) -> Result<(), String> {
        match self.kind {
            ViGEmTargetKind::Xbox360 => {
                let payload = XusbSubmitReport {
                    size: size_of::<XusbSubmitReport>() as u32,
                    serial_no: self.serial_no,
                    report: build_xusb_report(state),
                };
                ioctl_in(self.handle.0, IOCTL_XUSB_SUBMIT_REPORT, &payload)
                    .map_err(|e| format!("Failed to submit XUSB report: {e}"))
            }
            ViGEmTargetKind::DualShock4 => {
                let payload = Ds4SubmitReport {
                    size: size_of::<Ds4SubmitReport>() as u32,
                    serial_no: self.serial_no,
                    report: build_ds4_report(state),
                };
                ioctl_in(self.handle.0, IOCTL_DS4_SUBMIT_REPORT, &payload)
                    .map_err(|e| format!("Failed to submit DS4 report: {e}"))
            }
        }
    }
}

#[cfg(windows)]
impl Drop for VirtualGamepad {
    fn drop(&mut self) {
        let unplug = VigemUnplugTarget {
            size: size_of::<VigemUnplugTarget>() as u32,
            serial_no: self.serial_no,
        };
        if let Err(e) = ioctl_in(self.handle.0, IOCTL_VIGEM_UNPLUG_TARGET, &unplug) {
            log::debug!(
                "IOCTL_VIGEM_UNPLUG_TARGET failed for serial {}: {e}",
                self.serial_no
            );
        }
    }
}

#[cfg(any(target_os = "linux", test))]
mod uinput_proto {
    use super::{axis_to_ds4_u8, unit_to_i16, unit_to_u8, ViGEmTargetKind};
    use crate::backends::gamepad::GamepadState;
    use std::mem::size_of;

    pub const UINPUT_MAX_NAME_SIZE: usize = 80;
    pub const BUS_USB: u16 = 0x03;

    pub const EV_SYN: u16 = 0x00;
    pub const EV_KEY: u16 = 0x01;
    pub const EV_ABS: u16 = 0x03;
    pub const SYN_REPORT: u16 = 0;

    pub const BTN_SOUTH: u16 = 0x130;
    pub const BTN_EAST: u16 = 0x131;
    pub const BTN_NORTH: u16 = 0x133;
    pub const BTN_WEST: u16 = 0x134;
    pub const BTN_TL: u16 = 0x136;
    pub const BTN_TR: u16 = 0x137;
    pub const BTN_TL2: u16 = 0x138;
    pub const BTN_TR2: u16 = 0x139;
    pub const BTN_SELECT: u16 = 0x13A;
    pub const BTN_START: u16 = 0x13B;
    pub const BTN_MODE: u16 = 0x13C;
    pub const BTN_THUMBL: u16 = 0x13D;
    pub const BTN_THUMBR: u16 = 0x13E;

    pub const ABS_X: u16 = 0x00;
    pub const ABS_Y: u16 = 0x01;
    pub const ABS_Z: u16 = 0x02;
    pub const ABS_RX: u16 = 0x03;
    pub const ABS_RY: u16 = 0x04;
    pub const ABS_RZ: u16 = 0x05;
    pub const ABS_HAT0X: u16 = 0x10;
    pub const ABS_HAT0Y: u16 = 0x11;

    const IOC_NRSHIFT: u32 = 0;
    const IOC_TYPESHIFT: u32 = 8;
    const IOC_SIZESHIFT: u32 = 16;
    const IOC_DIRSHIFT: u32 = 30;
    const IOC_NONE: u32 = 0;
    const IOC_WRITE: u32 = 1;

    const fn ioc(dir: u32, ty: u8, nr: u8, size: usize) -> u32 {
        (dir << IOC_DIRSHIFT)
            | ((ty as u32) << IOC_TYPESHIFT)
            | ((nr as u32) << IOC_NRSHIFT)
            | ((size as u32) << IOC_SIZESHIFT)
    }

    const fn io(ty: u8, nr: u8) -> u32 {
        ioc(IOC_NONE, ty, nr, 0)
    }

    const fn iow<T>(ty: u8, nr: u8) -> u32 {
        ioc(IOC_WRITE, ty, nr, size_of::<T>())
    }

    pub const UI_DEV_CREATE: u32 = io(b'U', 1);
    pub const UI_DEV_DESTROY: u32 = io(b'U', 2);
    pub const UI_DEV_SETUP: u32 = iow::<UinputSetup>(b'U', 3);
    pub const UI_ABS_SETUP: u32 = iow::<UinputAbsSetup>(b'U', 4);
    pub const UI_SET_EVBIT: u32 = iow::<i32>(b'U', 100);
    pub const UI_SET_KEYBIT: u32 = iow::<i32>(b'U', 101);
    pub const UI_SET_ABSBIT: u32 = iow::<i32>(b'U', 103);

    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default)]
    pub struct InputId {
        pub bustype: u16,
        pub vendor: u16,
        pub product: u16,
        pub version: u16,
    }

    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    pub struct UinputSetup {
        pub id: InputId,
        pub name: [u8; UINPUT_MAX_NAME_SIZE],
        pub ff_effects_max: u32,
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default)]
    pub struct InputAbsInfo {
        pub value: i32,
        pub minimum: i32,
        pub maximum: i32,
        pub fuzz: i32,
        pub flat: i32,
        pub resolution: i32,
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default)]
    pub struct UinputAbsSetup {
        pub code: u16,
        pub absinfo: InputAbsInfo,
    }

    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct InputEvent {
        pub tv_sec: isize,
        pub tv_usec: isize,
        pub event_type: u16,
        pub code: u16,
        pub value: i32,
    }

    impl InputEvent {
        pub fn key(code: u16, pressed: bool) -> Self {
            Self {
                tv_sec: 0,
                tv_usec: 0,
                event_type: EV_KEY,
                code,
                value: i32::from(pressed),
            }
        }

        pub fn abs(code: u16, value: i32) -> Self {
            Self {
                tv_sec: 0,
                tv_usec: 0,
                event_type: EV_ABS,
                code,
                value,
            }
        }

        pub fn syn_report() -> Self {
            Self {
                tv_sec: 0,
                tv_usec: 0,
                event_type: EV_SYN,
                code: SYN_REPORT,
                value: 0,
            }
        }
    }

    pub fn build_uinput_setup(vendor: u16, product: u16, label: &str) -> UinputSetup {
        let mut name = [0u8; UINPUT_MAX_NAME_SIZE];
        let src = label.as_bytes();
        let copy_len = src.len().min(UINPUT_MAX_NAME_SIZE - 1);
        name[..copy_len].copy_from_slice(&src[..copy_len]);
        UinputSetup {
            id: InputId {
                bustype: BUS_USB,
                vendor,
                product,
                version: 0x0110,
            },
            name,
            ff_effects_max: 0,
        }
    }

    pub fn build_uinput_events(kind: ViGEmTargetKind, state: &GamepadState) -> Vec<InputEvent> {
        let b = &state.buttons;
        let a = &state.axes;
        let hat_x = i32::from(b.dpad_right) - i32::from(b.dpad_left);
        let hat_y = i32::from(b.dpad_down) - i32::from(b.dpad_up);

        match kind {
            ViGEmTargetKind::Xbox360 => vec![
                InputEvent::key(BTN_SOUTH, b.a),
                InputEvent::key(BTN_EAST, b.b),
                InputEvent::key(BTN_NORTH, b.x),
                InputEvent::key(BTN_WEST, b.y),
                InputEvent::key(BTN_TL, b.lb),
                InputEvent::key(BTN_TR, b.rb),
                InputEvent::key(BTN_SELECT, b.back),
                InputEvent::key(BTN_START, b.start),
                InputEvent::key(BTN_MODE, b.guide),
                InputEvent::key(BTN_THUMBL, b.l3),
                InputEvent::key(BTN_THUMBR, b.r3),
                InputEvent::abs(ABS_X, i32::from(unit_to_i16(a.lx))),
                InputEvent::abs(ABS_Y, i32::from(unit_to_i16(-a.ly))),
                InputEvent::abs(ABS_RX, i32::from(unit_to_i16(a.rx))),
                InputEvent::abs(ABS_RY, i32::from(unit_to_i16(-a.ry))),
                InputEvent::abs(ABS_Z, i32::from(unit_to_u8(a.lt))),
                InputEvent::abs(ABS_RZ, i32::from(unit_to_u8(a.rt))),
                InputEvent::abs(ABS_HAT0X, hat_x),
                InputEvent::abs(ABS_HAT0Y, hat_y),
                InputEvent::syn_report(),
            ],
            ViGEmTargetKind::DualShock4 => {
                let lt = unit_to_u8(a.lt);
                let rt = unit_to_u8(a.rt);
                vec![
                    InputEvent::key(BTN_SOUTH, b.a),
                    InputEvent::key(BTN_EAST, b.b),
                    InputEvent::key(BTN_WEST, b.x),
                    InputEvent::key(BTN_NORTH, b.y),
                    InputEvent::key(BTN_TL, b.lb),
                    InputEvent::key(BTN_TR, b.rb),
                    InputEvent::key(BTN_TL2, lt > 0),
                    InputEvent::key(BTN_TR2, rt > 0),
                    InputEvent::key(BTN_SELECT, b.back),
                    InputEvent::key(BTN_START, b.start),
                    InputEvent::key(BTN_MODE, b.guide),
                    InputEvent::key(BTN_THUMBL, b.l3),
                    InputEvent::key(BTN_THUMBR, b.r3),
                    InputEvent::abs(ABS_X, i32::from(axis_to_ds4_u8(a.lx))),
                    InputEvent::abs(ABS_Y, i32::from(axis_to_ds4_u8(-a.ly))),
                    InputEvent::abs(ABS_RX, i32::from(axis_to_ds4_u8(a.rx))),
                    InputEvent::abs(ABS_RY, i32::from(axis_to_ds4_u8(-a.ry))),
                    InputEvent::abs(ABS_Z, i32::from(lt)),
                    InputEvent::abs(ABS_RZ, i32::from(rt)),
                    InputEvent::abs(ABS_HAT0X, hat_x),
                    InputEvent::abs(ABS_HAT0Y, hat_y),
                    InputEvent::syn_report(),
                ]
            }
        }
    }

    pub fn encode_input_events(events: &[InputEvent]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(std::mem::size_of_val(events));
        for ev in events {
            bytes.extend_from_slice(&ev.tv_sec.to_ne_bytes());
            bytes.extend_from_slice(&ev.tv_usec.to_ne_bytes());
            bytes.extend_from_slice(&ev.event_type.to_ne_bytes());
            bytes.extend_from_slice(&ev.code.to_ne_bytes());
            bytes.extend_from_slice(&ev.value.to_ne_bytes());
        }
        bytes
    }
}

#[cfg(target_os = "linux")]
extern "C" {
    fn ioctl(fd: i32, request: std::ffi::c_ulong, ...) -> i32;
}

#[cfg(target_os = "linux")]
fn uinput_ioctl_int(fd: i32, request: u32, val: i32) -> Result<(), String> {
    // SAFETY: `fd` is an open `/dev/uinput` file descriptor and `UI_SET_*BIT` ioctls
    // accept an integer event/key/axis code by value. Widening to `c_ulong` matches
    // glibc/musl's variadic `va_arg(ap, unsigned long)` extraction width on LP64.
    let rc = unsafe {
        ioctl(
            fd,
            std::ffi::c_ulong::from(request),
            std::ffi::c_ulong::from(val as u32),
        )
    };
    if rc < 0 {
        return Err(format!(
            "uinput ioctl 0x{request:08x}({val}) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn uinput_ioctl_ptr<T>(fd: i32, request: u32, payload: &T) -> Result<(), String> {
    // SAFETY: `fd` is an open `/dev/uinput` file descriptor and `payload` is a valid,
    // initialized `#[repr(C)]` kernel setup struct alive for the duration of the ioctl.
    let rc = unsafe { ioctl(fd, std::ffi::c_ulong::from(request), payload as *const T) };
    if rc < 0 {
        return Err(format!(
            "uinput ioctl 0x{request:08x} failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn uinput_ioctl_none(fd: i32, request: u32) -> Result<(), String> {
    // SAFETY: `fd` is an open `/dev/uinput` file descriptor and `UI_DEV_CREATE` /
    // `UI_DEV_DESTROY` ignore the third argument. Passing `0 as c_ulong` prevents
    // `va_arg(ap, void *)` UB in glibc/musl when the variadic wrapper reads a 3rd arg.
    let rc = unsafe { ioctl(fd, std::ffi::c_ulong::from(request), 0 as std::ffi::c_ulong) };
    if rc < 0 {
        return Err(format!(
            "uinput ioctl 0x{request:08x} failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// Active virtual gamepad target backed by Linux `/dev/uinput`.
///
/// Destroys the virtual device and closes `/dev/uinput` automatically on [`Drop`].
#[cfg(target_os = "linux")]
pub struct VirtualGamepad {
    file: std::fs::File,
    kind: ViGEmTargetKind,
}

#[cfg(target_os = "linux")]
impl VirtualGamepad {
    /// Opens `/dev/uinput` and registers a virtual Xbox 360 or DualShock 4 controller.
    pub fn connect(kind: ViGEmTargetKind) -> Result<Self, String> {
        use std::os::unix::fs::OpenOptionsExt;
        use std::os::unix::io::AsRawFd;

        const O_NONBLOCK_LINUX: i32 = 0o4000;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(O_NONBLOCK_LINUX)
            .open("/dev/uinput")
            .map_err(|e| format!("Failed to open /dev/uinput: {e}"))?;
        let fd = file.as_raw_fd();

        uinput_ioctl_int(
            fd,
            uinput_proto::UI_SET_EVBIT,
            i32::from(uinput_proto::EV_SYN),
        )?;
        uinput_ioctl_int(
            fd,
            uinput_proto::UI_SET_EVBIT,
            i32::from(uinput_proto::EV_KEY),
        )?;
        uinput_ioctl_int(
            fd,
            uinput_proto::UI_SET_EVBIT,
            i32::from(uinput_proto::EV_ABS),
        )?;

        struct UinputDeviceSpec {
            vendor: u16,
            product: u16,
            name: &'static str,
            keys: &'static [u16],
            abs_axes: [(u16, uinput_proto::InputAbsInfo); 8],
        }

        let spec = match kind {
            ViGEmTargetKind::Xbox360 => {
                let stick = uinput_proto::InputAbsInfo {
                    value: 0,
                    minimum: -32768,
                    maximum: 32767,
                    fuzz: 16,
                    flat: 128,
                    resolution: 0,
                };
                let trig = uinput_proto::InputAbsInfo {
                    value: 0,
                    minimum: 0,
                    maximum: 255,
                    fuzz: 0,
                    flat: 0,
                    resolution: 0,
                };
                let hat = uinput_proto::InputAbsInfo {
                    value: 0,
                    minimum: -1,
                    maximum: 1,
                    fuzz: 0,
                    flat: 0,
                    resolution: 0,
                };
                UinputDeviceSpec {
                    vendor: XBOX360_VENDOR_ID,
                    product: XBOX360_PRODUCT_ID,
                    name: "DeviceHUB Virtual Xbox 360",
                    keys: &[
                        uinput_proto::BTN_SOUTH,
                        uinput_proto::BTN_EAST,
                        uinput_proto::BTN_NORTH,
                        uinput_proto::BTN_WEST,
                        uinput_proto::BTN_TL,
                        uinput_proto::BTN_TR,
                        uinput_proto::BTN_SELECT,
                        uinput_proto::BTN_START,
                        uinput_proto::BTN_MODE,
                        uinput_proto::BTN_THUMBL,
                        uinput_proto::BTN_THUMBR,
                    ],
                    abs_axes: [
                        (uinput_proto::ABS_X, stick),
                        (uinput_proto::ABS_Y, stick),
                        (uinput_proto::ABS_RX, stick),
                        (uinput_proto::ABS_RY, stick),
                        (uinput_proto::ABS_Z, trig),
                        (uinput_proto::ABS_RZ, trig),
                        (uinput_proto::ABS_HAT0X, hat),
                        (uinput_proto::ABS_HAT0Y, hat),
                    ],
                }
            }
            ViGEmTargetKind::DualShock4 => {
                let stick = uinput_proto::InputAbsInfo {
                    value: 128,
                    minimum: 0,
                    maximum: 255,
                    fuzz: 0,
                    flat: 0,
                    resolution: 0,
                };
                let trig = uinput_proto::InputAbsInfo {
                    value: 0,
                    minimum: 0,
                    maximum: 255,
                    fuzz: 0,
                    flat: 0,
                    resolution: 0,
                };
                let hat = uinput_proto::InputAbsInfo {
                    value: 0,
                    minimum: -1,
                    maximum: 1,
                    fuzz: 0,
                    flat: 0,
                    resolution: 0,
                };
                UinputDeviceSpec {
                    vendor: DS4_VENDOR_ID,
                    product: DS4_PRODUCT_ID,
                    name: "DeviceHUB Virtual DualShock 4",
                    keys: &[
                        uinput_proto::BTN_SOUTH,
                        uinput_proto::BTN_EAST,
                        uinput_proto::BTN_WEST,
                        uinput_proto::BTN_NORTH,
                        uinput_proto::BTN_TL,
                        uinput_proto::BTN_TR,
                        uinput_proto::BTN_TL2,
                        uinput_proto::BTN_TR2,
                        uinput_proto::BTN_SELECT,
                        uinput_proto::BTN_START,
                        uinput_proto::BTN_MODE,
                        uinput_proto::BTN_THUMBL,
                        uinput_proto::BTN_THUMBR,
                    ],
                    abs_axes: [
                        (uinput_proto::ABS_X, stick),
                        (uinput_proto::ABS_Y, stick),
                        (uinput_proto::ABS_RX, stick),
                        (uinput_proto::ABS_RY, stick),
                        (uinput_proto::ABS_Z, trig),
                        (uinput_proto::ABS_RZ, trig),
                        (uinput_proto::ABS_HAT0X, hat),
                        (uinput_proto::ABS_HAT0Y, hat),
                    ],
                }
            }
        };

        for &key in spec.keys {
            uinput_ioctl_int(fd, uinput_proto::UI_SET_KEYBIT, i32::from(key))?;
        }

        for (code, absinfo) in spec.abs_axes {
            uinput_ioctl_int(fd, uinput_proto::UI_SET_ABSBIT, i32::from(code))?;
            let abs_setup = uinput_proto::UinputAbsSetup { code, absinfo };
            uinput_ioctl_ptr(fd, uinput_proto::UI_ABS_SETUP, &abs_setup)?;
        }

        let setup = uinput_proto::build_uinput_setup(spec.vendor, spec.product, spec.name);
        uinput_ioctl_ptr(fd, uinput_proto::UI_DEV_SETUP, &setup)?;
        uinput_ioctl_none(fd, uinput_proto::UI_DEV_CREATE)?;

        Ok(Self { file, kind })
    }

    /// Returns the emulated controller type.
    pub fn kind(&self) -> ViGEmTargetKind {
        self.kind
    }

    /// Returns `None` on Linux (XInput user slots are Windows-specific).
    pub fn xinput_user_index(&self) -> Option<u32> {
        None
    }

    /// Submits a normalized [`GamepadState`] report via batched `/dev/uinput` events.
    pub fn submit_state(&self, state: &GamepadState) -> Result<(), String> {
        use std::io::Write;
        let events = uinput_proto::build_uinput_events(self.kind, state);
        let bytes = uinput_proto::encode_input_events(&events);
        (&self.file)
            .write_all(&bytes)
            .map_err(|e| format!("Failed to write uinput events: {e}"))
    }
}

#[cfg(target_os = "linux")]
impl Drop for VirtualGamepad {
    fn drop(&mut self) {
        use std::os::unix::io::AsRawFd;
        if let Err(e) = uinput_ioctl_none(self.file.as_raw_fd(), uinput_proto::UI_DEV_DESTROY) {
            log::debug!("UI_DEV_DESTROY failed: {e}");
        }
    }
}

/// Non-Windows, non-Linux stub for [`VirtualGamepad`].
#[cfg(not(any(windows, target_os = "linux")))]
pub struct VirtualGamepad {
    kind: ViGEmTargetKind,
}

#[cfg(not(any(windows, target_os = "linux")))]
impl VirtualGamepad {
    pub fn connect(_kind: ViGEmTargetKind) -> Result<Self, String> {
        Err(
            "Virtual gamepad emulation is supported on Windows (ViGEmBus) and Linux (/dev/uinput)"
                .into(),
        )
    }

    pub fn kind(&self) -> ViGEmTargetKind {
        self.kind
    }

    pub fn xinput_user_index(&self) -> Option<u32> {
        None
    }

    pub fn submit_state(&self, _state: &GamepadState) -> Result<(), String> {
        Err(
            "Virtual gamepad emulation is supported on Windows (ViGEmBus) and Linux (/dev/uinput)"
                .into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::gamepad::{GamepadAxes, GamepadButtons};

    fn neutral_state() -> GamepadState {
        GamepadState {
            axes: GamepadAxes {
                lx: 0.0,
                ly: 0.0,
                rx: 0.0,
                ry: 0.0,
                lt: 0.0,
                rt: 0.0,
            },
            buttons: GamepadButtons {
                a: false,
                b: false,
                x: false,
                y: false,
                lb: false,
                rb: false,
                back: false,
                start: false,
                guide: false,
                l3: false,
                r3: false,
                dpad_up: false,
                dpad_down: false,
                dpad_left: false,
                dpad_right: false,
                touchpad_click: false,
            },
        }
    }

    #[test]
    fn ioctl_codes_match_vigembus_spec() {
        assert_eq!(IOCTL_VIGEM_PLUGIN_TARGET, 0x002A_A004);
        assert_eq!(IOCTL_VIGEM_UNPLUG_TARGET, 0x002A_A008);
        assert_eq!(IOCTL_VIGEM_CHECK_VERSION, 0x002A_A00C);
        assert_eq!(IOCTL_VIGEM_WAIT_DEVICE_READY, 0x002A_A010);
        assert_eq!(IOCTL_XUSB_REQUEST_NOTIFICATION, 0x002A_E804);
        assert_eq!(IOCTL_XUSB_SUBMIT_REPORT, 0x002A_A808);
        assert_eq!(IOCTL_DS4_SUBMIT_REPORT, 0x002A_A80C);
        assert_eq!(IOCTL_DS4_REQUEST_NOTIFICATION, 0x002A_A810);
        assert_eq!(IOCTL_XUSB_GET_USER_INDEX, 0x002A_E81C);
    }

    #[test]
    fn repr_c_struct_sizes_match_msvc_abi() {
        assert_eq!(size_of::<VigemCheckVersion>(), 8);
        assert_eq!(size_of::<VigemPluginTarget>(), 16);
        assert_eq!(size_of::<VigemUnplugTarget>(), 8);
        assert_eq!(size_of::<VigemWaitDeviceReady>(), 8);
        assert_eq!(size_of::<XusbReport>(), 12);
        assert_eq!(size_of::<XusbSubmitReport>(), 20);
        assert_eq!(size_of::<XusbGetUserIndex>(), 12);
        assert_eq!(size_of::<Ds4Report>(), 10);
        assert_eq!(size_of::<Ds4SubmitReport>(), 20);
    }

    #[test]
    fn target_kind_round_trip() {
        assert_eq!(
            ViGEmTargetKind::from_str_opt("xbox360"),
            Some(ViGEmTargetKind::Xbox360)
        );
        assert_eq!(
            ViGEmTargetKind::from_str_opt("DS4"),
            Some(ViGEmTargetKind::DualShock4)
        );
        assert_eq!(
            ViGEmTargetKind::from_str_opt("dualshock4"),
            Some(ViGEmTargetKind::DualShock4)
        );
        assert_eq!(ViGEmTargetKind::from_str_opt("unknown"), None);
        assert_eq!(ViGEmTargetKind::Xbox360.as_str(), "xbox360");
        assert_eq!(ViGEmTargetKind::DualShock4.as_str(), "dualshock4");
    }

    #[test]
    fn xusb_report_neutral_sticks_triggers_and_buttons() {
        let state = neutral_state();
        let report = build_xusb_report(&state);
        assert_eq!(report, XusbReport::default());
    }

    #[test]
    fn xusb_report_full_axes_and_all_buttons() {
        let mut state = neutral_state();
        state.axes = GamepadAxes {
            lx: -1.0,
            ly: 1.0,
            rx: 1.0,
            ry: -1.0,
            lt: 0.5,
            rt: 1.0,
        };
        state.buttons = GamepadButtons {
            a: true,
            b: true,
            x: true,
            y: true,
            lb: true,
            rb: true,
            back: true,
            start: true,
            guide: true,
            l3: true,
            r3: true,
            dpad_up: true,
            dpad_down: true,
            dpad_left: true,
            dpad_right: true,
            touchpad_click: false,
        };

        let report = build_xusb_report(&state);
        assert_eq!(report.s_thumb_lx, -32768);
        assert_eq!(report.s_thumb_ly, 32767);
        assert_eq!(report.s_thumb_rx, 32767);
        assert_eq!(report.s_thumb_ry, -32768);
        assert_eq!(report.b_left_trigger, 128);
        assert_eq!(report.b_right_trigger, 255);
        assert_eq!(
            report.w_buttons,
            XUSB_GAMEPAD_DPAD_UP
                | XUSB_GAMEPAD_DPAD_DOWN
                | XUSB_GAMEPAD_DPAD_LEFT
                | XUSB_GAMEPAD_DPAD_RIGHT
                | XUSB_GAMEPAD_START
                | XUSB_GAMEPAD_BACK
                | XUSB_GAMEPAD_LEFT_THUMB
                | XUSB_GAMEPAD_RIGHT_THUMB
                | XUSB_GAMEPAD_LEFT_SHOULDER
                | XUSB_GAMEPAD_RIGHT_SHOULDER
                | XUSB_GAMEPAD_GUIDE
                | XUSB_GAMEPAD_A
                | XUSB_GAMEPAD_B
                | XUSB_GAMEPAD_X
                | XUSB_GAMEPAD_Y
        );
    }

    #[test]
    fn xusb_report_clamps_out_of_range_and_nan() {
        let mut state = neutral_state();
        state.axes = GamepadAxes {
            lx: -2.5,
            ly: 2.5,
            rx: f32::NAN,
            ry: f32::NAN,
            lt: -1.0,
            rt: 3.0,
        };
        let report = build_xusb_report(&state);
        assert_eq!(report.s_thumb_lx, -32768);
        assert_eq!(report.s_thumb_ly, 32767);
        assert_eq!(report.s_thumb_rx, 0);
        assert_eq!(report.s_thumb_ry, 0);
        assert_eq!(report.b_left_trigger, 0);
        assert_eq!(report.b_right_trigger, 255);
    }

    #[test]
    fn ds4_report_neutral() {
        let state = neutral_state();
        let report = build_ds4_report(&state);
        assert_eq!(report, Ds4Report::default());
        assert_eq!(report.b_thumb_lx, 0x80);
        assert_eq!(report.b_thumb_ly, 0x80);
        assert_eq!(report.b_thumb_rx, 0x80);
        assert_eq!(report.b_thumb_ry, 0x80);
        assert_eq!(report.w_buttons, DS4_BUTTON_DPAD_NONE);
        assert_eq!(report.b_special, 0);
        assert_eq!(report.b_trigger_l, 0);
        assert_eq!(report.b_trigger_r, 0);
    }

    #[test]
    fn ds4_report_inverts_y_axes_and_scales_triggers() {
        let mut state = neutral_state();
        state.axes = GamepadAxes {
            lx: -1.0,
            ly: 1.0, // UP -> DS4 0x00
            rx: 1.0,
            ry: -1.0, // DOWN -> DS4 0xFF
            lt: 1.0,
            rt: 0.5,
        };
        let report = build_ds4_report(&state);
        assert_eq!(report.b_thumb_lx, 0x00);
        assert_eq!(report.b_thumb_ly, 0x00);
        assert_eq!(report.b_thumb_rx, 0xFF);
        assert_eq!(report.b_thumb_ry, 0xFF);
        assert_eq!(report.b_trigger_l, 255);
        assert_eq!(report.b_trigger_r, 128);
        assert_ne!(report.w_buttons & DS4_BUTTON_TRIGGER_LEFT, 0);
        assert_ne!(report.w_buttons & DS4_BUTTON_TRIGGER_RIGHT, 0);
    }

    #[test]
    fn ds4_dpad_all_eight_directions_and_opposing_cancellation() {
        let cases = [
            ((true, false, false, false), DS4_BUTTON_DPAD_NORTH),
            ((true, false, false, true), DS4_BUTTON_DPAD_NORTHEAST),
            ((false, false, false, true), DS4_BUTTON_DPAD_EAST),
            ((false, true, false, true), DS4_BUTTON_DPAD_SOUTHEAST),
            ((false, true, false, false), DS4_BUTTON_DPAD_SOUTH),
            ((false, true, true, false), DS4_BUTTON_DPAD_SOUTHWEST),
            ((false, false, true, false), DS4_BUTTON_DPAD_WEST),
            ((true, false, true, false), DS4_BUTTON_DPAD_NORTHWEST),
            ((false, false, false, false), DS4_BUTTON_DPAD_NONE),
            ((true, true, false, false), DS4_BUTTON_DPAD_NONE),
            ((false, false, true, true), DS4_BUTTON_DPAD_NONE),
            ((true, true, false, true), DS4_BUTTON_DPAD_EAST),
        ];

        for ((up, down, left, right), expected) in cases {
            let mut state = neutral_state();
            state.buttons.dpad_up = up;
            state.buttons.dpad_down = down;
            state.buttons.dpad_left = left;
            state.buttons.dpad_right = right;
            let report = build_ds4_report(&state);
            assert_eq!(report.w_buttons & 0x0F, expected);
        }
    }

    #[test]
    fn ds4_face_shoulder_special_and_stick_click_buttons() {
        let mut state = neutral_state();
        state.buttons = GamepadButtons {
            a: true,
            b: true,
            x: true,
            y: true,
            lb: true,
            rb: true,
            back: true,
            start: true,
            guide: true,
            l3: true,
            r3: true,
            dpad_up: true,
            dpad_down: false,
            dpad_left: false,
            dpad_right: false,
            touchpad_click: true,
        };
        let report = build_ds4_report(&state);
        assert_eq!(
            report.w_buttons,
            DS4_BUTTON_DPAD_NORTH
                | DS4_BUTTON_SQUARE
                | DS4_BUTTON_CROSS
                | DS4_BUTTON_CIRCLE
                | DS4_BUTTON_TRIANGLE
                | DS4_BUTTON_SHOULDER_LEFT
                | DS4_BUTTON_SHOULDER_RIGHT
                | DS4_BUTTON_SHARE
                | DS4_BUTTON_OPTIONS
                | DS4_BUTTON_THUMB_LEFT
                | DS4_BUTTON_THUMB_RIGHT
        );
        assert_eq!(
            report.b_special,
            DS4_SPECIAL_BUTTON_PS | DS4_SPECIAL_BUTTON_TOUCHPAD
        );
    }

    #[test]
    fn ds4_touchpad_click_alone_sets_special_bit() {
        let mut state = neutral_state();
        state.buttons.touchpad_click = true;
        let report = build_ds4_report(&state);
        assert_eq!(report.b_special, DS4_SPECIAL_BUTTON_TOUCHPAD);
    }

    #[test]
    fn linux_uinput_ioctl_codes_and_struct_sizes_match_kernel_abi() {
        assert_eq!(uinput_proto::UI_DEV_CREATE, 0x0000_5501);
        assert_eq!(uinput_proto::UI_DEV_DESTROY, 0x0000_5502);
        assert_eq!(uinput_proto::UI_DEV_SETUP, 0x405C_5503);
        assert_eq!(uinput_proto::UI_ABS_SETUP, 0x401C_5504);
        assert_eq!(uinput_proto::UI_SET_EVBIT, 0x4004_5564);
        assert_eq!(uinput_proto::UI_SET_KEYBIT, 0x4004_5565);
        assert_eq!(uinput_proto::UI_SET_ABSBIT, 0x4004_5567);

        assert_eq!(size_of::<uinput_proto::InputId>(), 8);
        assert_eq!(size_of::<uinput_proto::UinputSetup>(), 92);
        assert_eq!(size_of::<uinput_proto::InputAbsInfo>(), 24);
        assert_eq!(size_of::<uinput_proto::UinputAbsSetup>(), 28);
        if size_of::<usize>() == 8 {
            assert_eq!(size_of::<uinput_proto::InputEvent>(), 24);
        } else {
            assert_eq!(size_of::<uinput_proto::InputEvent>(), 16);
        }
    }

    #[test]
    fn linux_uinput_setup_and_event_batches_for_x360_and_ds4() {
        let setup = uinput_proto::build_uinput_setup(0x045E, 0x028E, "DeviceHUB Virtual Xbox 360");
        assert_eq!(setup.id.bustype, uinput_proto::BUS_USB);
        assert_eq!(setup.id.vendor, 0x045E);
        assert_eq!(setup.id.product, 0x028E);
        assert!(setup.name.starts_with(b"DeviceHUB Virtual Xbox 360\0"));

        let mut state = neutral_state();
        state.axes = GamepadAxes {
            lx: -1.0,
            ly: 1.0,
            rx: 1.0,
            ry: -1.0,
            lt: 0.5,
            rt: 1.0,
        };
        state.buttons.a = true;
        state.buttons.x = true;
        state.buttons.y = true;
        state.buttons.dpad_up = true;
        state.buttons.dpad_right = true;

        let x360_events = uinput_proto::build_uinput_events(ViGEmTargetKind::Xbox360, &state);
        assert_eq!(
            x360_events.last(),
            Some(&uinput_proto::InputEvent::syn_report())
        );
        assert!(x360_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_X, -32768)));
        assert!(x360_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_Y, -32768)));
        assert!(x360_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_HAT0X, 1)));
        assert!(x360_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_HAT0Y, -1)));
        assert!(x360_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_Z, 128)));
        assert!(x360_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_RZ, 255)));

        let ds4_events = uinput_proto::build_uinput_events(ViGEmTargetKind::DualShock4, &state);
        assert_eq!(
            ds4_events.last(),
            Some(&uinput_proto::InputEvent::syn_report())
        );
        assert!(ds4_events.contains(&uinput_proto::InputEvent::key(uinput_proto::BTN_TL2, true)));
        assert!(ds4_events.contains(&uinput_proto::InputEvent::key(uinput_proto::BTN_TR2, true)));
        assert!(ds4_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_X, 0)));
        assert!(ds4_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_Y, 0)));
        assert!(ds4_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_RX, 255)));
        assert!(ds4_events.contains(&uinput_proto::InputEvent::abs(uinput_proto::ABS_RY, 255)));

        let encoded = uinput_proto::encode_input_events(&ds4_events);
        assert_eq!(
            encoded.len(),
            ds4_events.len() * size_of::<uinput_proto::InputEvent>()
        );
    }
}
