//! External monitor brightness & contrast control via Win32 DDC/CI (`dxva2.dll`).
//!
//! Dynamically loads `dxva2.dll` at runtime so the binary needs no extra crate
//! dependencies or static import-table entries on systems without DDC/CI support.

use serde::{Deserialize, Serialize};

/// Normalized state and metadata for a physical display monitor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MonitorInfo {
    /// Stable monitor identifier (e.g. `\\.\DISPLAY1#0`).
    pub id: String,
    /// Human-friendly monitor name resolved from display device / physical monitor info.
    pub name: String,
    /// Current brightness normalized to `0..=100`.
    pub brightness: u8,
    /// Current contrast normalized to `0..=100` if VCP feature `0x12` is supported.
    pub contrast: Option<u8>,
    /// Whether this monitor is the Windows primary display.
    pub is_primary: bool,
    /// Whether this monitor responded to DDC/CI brightness queries (VCP `0x10`).
    pub supports_ddc: bool,
}

/// Converts a raw VCP feature value `(current, max)` into a rounded `0..=100` percentage.
pub fn vcp_to_percent(current: u32, max: u32) -> u8 {
    if max == 0 {
        return 0;
    }
    let clamped = current.min(max) as u64;
    let max_u64 = max as u64;
    ((clamped * 100 + max_u64 / 2) / max_u64).min(100) as u8
}

/// Converts a `0..=100` percentage into a rounded raw VCP value bounded by `max`.
pub fn percent_to_vcp(pct: u8, max: u32) -> u32 {
    if max == 0 {
        return 0;
    }
    let clamped = pct.min(100) as u64;
    let max_u64 = max as u64;
    ((clamped * max_u64 + 50) / 100).min(max_u64) as u32
}

/// Decodes a NUL-terminated UTF-16 buffer into a trimmed UTF-8 `String`.
#[cfg_attr(not(windows), allow(dead_code))]
fn utf16_zstr_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&ch| ch == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

/// Returns `true` when Windows reports a placeholder monitor description.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_generic_monitor_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower == "generic pnp monitor"
        || lower == "generic non-pnp monitor"
        || lower == "generic monitor"
        || lower == "default monitor"
}

/// Selects the friendliest available monitor name from Win32 sources.
#[cfg_attr(not(windows), allow(dead_code))]
fn pick_friendly_name(display_device: &str, physical_desc: &str, device_name: &str) -> String {
    if !is_generic_monitor_name(display_device) {
        return display_device.trim().to_string();
    }
    if !is_generic_monitor_name(physical_desc) {
        return physical_desc.trim().to_string();
    }
    if !display_device.trim().is_empty() {
        return display_device.trim().to_string();
    }
    if !physical_desc.trim().is_empty() {
        return physical_desc.trim().to_string();
    }
    device_name.trim().to_string()
}

/// Resolves the absolute path to `%SystemRoot%\System32\dxva2.dll`.
#[cfg_attr(not(windows), allow(dead_code))]
fn dxva2_dll_path() -> std::path::PathBuf {
    crate::backends::system::windows_system32_dll_path("dxva2.dll")
}

#[cfg(windows)]
mod platform {
    use super::{
        dxva2_dll_path, percent_to_vcp, pick_friendly_name, utf16_zstr_to_string, vcp_to_percent,
        MonitorInfo,
    };
    use std::mem::{size_of, transmute};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;
    use std::sync::OnceLock;
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::Foundation::{FreeLibrary, BOOL, HMODULE, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, DISPLAY_DEVICEW, HDC, HMONITOR,
        MONITORINFO, MONITORINFOEXW,
    };
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

    /// VCP feature code for monitor luminance (brightness).
    const VCP_BRIGHTNESS: u8 = 0x10;
    /// VCP feature code for monitor contrast.
    const VCP_CONTRAST: u8 = 0x12;
    /// Win32 `PHYSICAL_MONITOR_DESCRIPTION_SIZE`.
    const PHYSICAL_MONITOR_DESCRIPTION_SIZE: usize = 128;

    /// Win32 `PHYSICAL_MONITOR` struct layout from `physicalmonitorenumerationapi.h`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct PhysicalMonitor {
        h_physical_monitor: isize,
        sz_physical_monitor_description: [u16; PHYSICAL_MONITOR_DESCRIPTION_SIZE],
    }

    impl Default for PhysicalMonitor {
        fn default() -> Self {
            Self {
                h_physical_monitor: 0,
                sz_physical_monitor_description: [0; PHYSICAL_MONITOR_DESCRIPTION_SIZE],
            }
        }
    }

    type FnGetNumberOfPhysicalMonitors = unsafe extern "system" fn(HMONITOR, *mut u32) -> BOOL;
    type FnGetPhysicalMonitors =
        unsafe extern "system" fn(HMONITOR, u32, *mut PhysicalMonitor) -> BOOL;
    type FnGetVcpFeature =
        unsafe extern "system" fn(isize, u8, *mut u32, *mut u32, *mut u32) -> BOOL;
    type FnSetVcpFeature = unsafe extern "system" fn(isize, u8, u32) -> BOOL;
    type FnDestroyPhysicalMonitors = unsafe extern "system" fn(u32, *const PhysicalMonitor) -> BOOL;

    /// Dynamically resolved `dxva2.dll` entry points.
    ///
    /// The underlying module is kept loaded for the lifetime of the process once
    /// all required symbols are resolved, so these function pointers never dangle.
    struct Dxva2Api {
        get_number_of_physical_monitors: FnGetNumberOfPhysicalMonitors,
        get_physical_monitors: FnGetPhysicalMonitors,
        get_vcp_feature: FnGetVcpFeature,
        set_vcp_feature: FnSetVcpFeature,
        destroy_physical_monitors: FnDestroyPhysicalMonitors,
    }

    /// RAII guard that releases a loaded `HMODULE` if symbol resolution fails.
    struct ModuleGuard(HMODULE);

    impl Drop for ModuleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was returned by `LoadLibraryW` and ownership was not
                // transferred to the static `OnceLock`, so it must be freed once here.
                unsafe {
                    let _ = FreeLibrary(self.0);
                }
            }
        }
    }

    /// RAII guard ensuring `DestroyPhysicalMonitors` is always invoked.
    struct PhysicalMonitorsGuard<'a> {
        api: &'a Dxva2Api,
        monitors: Vec<PhysicalMonitor>,
    }

    impl Drop for PhysicalMonitorsGuard<'_> {
        fn drop(&mut self) {
            if !self.monitors.is_empty() {
                // SAFETY: `self.monitors` was populated by a successful call to
                // `GetPhysicalMonitorsFromHMONITOR`, and `self.api` remains valid for
                // the lifetime of the process.
                unsafe {
                    let _ = (self.api.destroy_physical_monitors)(
                        self.monitors.len() as u32,
                        self.monitors.as_ptr(),
                    );
                }
            }
        }
    }

    static DXVA2_API: OnceLock<Option<Dxva2Api>> = OnceLock::new();

    /// Loads a named procedure from `module` and transmutes it to a concrete Win32 fn type.
    macro_rules! load_symbol {
        ($module:expr, $name:literal, $ty:ty) => {{
            // SAFETY: `$module` is a valid loaded `dxva2.dll` handle and `$name` is a
            // NUL-terminated C string literal.
            let proc = unsafe { GetProcAddress($module, PCSTR($name.as_ptr().cast::<u8>())) }?;
            // SAFETY: Caller specifies the exact Win32 ABI function pointer type `$ty`,
            // and `transmute` statically verifies matching size at compile time.
            unsafe { transmute::<unsafe extern "system" fn() -> isize, $ty>(proc) }
        }};
    }

    fn dxva2_api() -> Option<&'static Dxva2Api> {
        DXVA2_API
            .get_or_init(|| {
                let dll_path = dxva2_dll_path();
                let wide: Vec<u16> = dll_path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                // SAFETY: `wide` is a NUL-terminated UTF-16 absolute path to `%SystemRoot%\System32\dxva2.dll`.
                let module = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }.ok()?;
                let guard = ModuleGuard(module);

                let api = Dxva2Api {
                    get_number_of_physical_monitors: load_symbol!(
                        guard.0,
                        c"GetNumberOfPhysicalMonitorsFromHMONITOR",
                        FnGetNumberOfPhysicalMonitors
                    ),
                    get_physical_monitors: load_symbol!(
                        guard.0,
                        c"GetPhysicalMonitorsFromHMONITOR",
                        FnGetPhysicalMonitors
                    ),
                    get_vcp_feature: load_symbol!(
                        guard.0,
                        c"GetVCPFeatureAndVCPFeatureReply",
                        FnGetVcpFeature
                    ),
                    set_vcp_feature: load_symbol!(guard.0, c"SetVCPFeature", FnSetVcpFeature),
                    destroy_physical_monitors: load_symbol!(
                        guard.0,
                        c"DestroyPhysicalMonitors",
                        FnDestroyPhysicalMonitors
                    ),
                };

                // Intentionally leak the module handle so function pointers stored in the
                // process-global `OnceLock` stay valid until process exit.
                std::mem::forget(guard);
                Some(api)
            })
            .as_ref()
    }

    struct EnumMonitorEntry {
        hmonitor: HMONITOR,
        device_name: String,
        display_string: String,
        is_primary: bool,
    }

    unsafe extern "system" fn enum_monitors_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        if lparam.0 == 0 {
            return BOOL(0);
        }
        // SAFETY: `lparam` carries a valid `&mut Vec<EnumMonitorEntry>` pointer created by
        // `enumerate_hmonitors` for the synchronous duration of `EnumDisplayMonitors`.
        let entries = unsafe { &mut *(lparam.0 as *mut Vec<EnumMonitorEntry>) };

        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

        // SAFETY: `MONITORINFOEXW` starts with `MONITORINFO` under `#[repr(C)]`, and
        // `cbSize` is initialized to the full `MONITORINFOEXW` size per Win32 docs.
        let ok = unsafe {
            GetMonitorInfoW(
                hmonitor,
                (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>(),
            )
        };
        if !ok.as_bool() {
            return BOOL(1);
        }

        let device_name = utf16_zstr_to_string(&info.szDevice);
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

        let mut display_string = String::new();
        let mut dev = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: `info.szDevice` is a NUL-terminated UTF-16 buffer of length 32 and
        // `dev.cb` is initialized to `size_of::<DISPLAY_DEVICEW>()`.
        let has_dev =
            unsafe { EnumDisplayDevicesW(PCWSTR(info.szDevice.as_ptr()), 0, &mut dev, 0) };
        if has_dev.as_bool() {
            display_string = utf16_zstr_to_string(&dev.DeviceString);
        }

        entries.push(EnumMonitorEntry {
            hmonitor,
            device_name,
            display_string,
            is_primary,
        });

        BOOL(1)
    }

    fn enumerate_hmonitors() -> Vec<EnumMonitorEntry> {
        let mut entries = Vec::<EnumMonitorEntry>::new();
        let lparam = LPARAM((&mut entries as *mut Vec<EnumMonitorEntry>) as isize);
        // SAFETY: `EnumDisplayMonitors` invokes `enum_monitors_proc` synchronously on this
        // thread before returning, so `entries` outlives the callback pointer.
        unsafe {
            let _ = EnumDisplayMonitors(HDC::default(), None, Some(enum_monitors_proc), lparam);
        }
        entries
    }

    fn acquire_physical_monitors(
        api: &Dxva2Api,
        hmonitor: HMONITOR,
    ) -> Option<PhysicalMonitorsGuard<'_>> {
        let mut count: u32 = 0;
        // SAFETY: `count` is a valid stack output pointer and `hmonitor` came from
        // `EnumDisplayMonitors`.
        let ok = unsafe { (api.get_number_of_physical_monitors)(hmonitor, &mut count) };
        if !ok.as_bool() || count == 0 {
            return None;
        }

        let mut monitors = vec![PhysicalMonitor::default(); count as usize];
        // SAFETY: `monitors` has capacity and initialized length equal to `count`.
        let ok = unsafe { (api.get_physical_monitors)(hmonitor, count, monitors.as_mut_ptr()) };
        if !ok.as_bool() {
            return None;
        }

        Some(PhysicalMonitorsGuard { api, monitors })
    }

    fn get_vcp_feature(api: &Dxva2Api, handle: isize, code: u8) -> Option<(u32, u32)> {
        let mut current: u32 = 0;
        let mut max: u32 = 0;
        // SAFETY: `handle` is an active physical monitor handle owned by `PhysicalMonitorsGuard`,
        // `pvct` is optional (nullable), and `current`/`max` are valid output pointers.
        let ok = unsafe { (api.get_vcp_feature)(handle, code, null_mut(), &mut current, &mut max) };
        if ok.as_bool() && max > 0 {
            Some((current, max))
        } else {
            None
        }
    }

    fn set_vcp_feature(api: &Dxva2Api, handle: isize, code: u8, value: u32) -> bool {
        // SAFETY: `handle` is an active physical monitor handle owned by `PhysicalMonitorsGuard`.
        unsafe { (api.set_vcp_feature)(handle, code, value) }.as_bool()
    }

    fn monitor_id(device_name: &str, phys_index: usize) -> String {
        format!("{device_name}#{phys_index}")
    }

    pub fn list_monitors() -> Vec<MonitorInfo> {
        let entries = enumerate_hmonitors();
        let api = dxva2_api();
        let mut result = Vec::new();

        for entry in entries {
            let Some(api) = api else {
                result.push(MonitorInfo {
                    id: monitor_id(&entry.device_name, 0),
                    name: pick_friendly_name(&entry.display_string, "", &entry.device_name),
                    brightness: 0,
                    contrast: None,
                    is_primary: entry.is_primary,
                    supports_ddc: false,
                });
                continue;
            };

            let Some(guard) = acquire_physical_monitors(api, entry.hmonitor) else {
                result.push(MonitorInfo {
                    id: monitor_id(&entry.device_name, 0),
                    name: pick_friendly_name(&entry.display_string, "", &entry.device_name),
                    brightness: 0,
                    contrast: None,
                    is_primary: entry.is_primary,
                    supports_ddc: false,
                });
                continue;
            };

            for (idx, phys) in guard.monitors.iter().enumerate() {
                let phys_desc = utf16_zstr_to_string(&phys.sz_physical_monitor_description);
                let name =
                    pick_friendly_name(&entry.display_string, &phys_desc, &entry.device_name);

                let (supports_ddc, brightness, contrast) =
                    match get_vcp_feature(api, phys.h_physical_monitor, VCP_BRIGHTNESS) {
                        Some((cur, max)) => {
                            let contrast =
                                get_vcp_feature(api, phys.h_physical_monitor, VCP_CONTRAST)
                                    .map(|(c_cur, c_max)| vcp_to_percent(c_cur, c_max));
                            (true, vcp_to_percent(cur, max), contrast)
                        }
                        None => (false, 0, None),
                    };

                result.push(MonitorInfo {
                    id: monitor_id(&entry.device_name, idx),
                    name,
                    brightness,
                    contrast,
                    is_primary: entry.is_primary,
                    supports_ddc,
                });
            }
        }

        result
    }

    fn set_monitor_vcp(
        monitor_id_target: &str,
        vcp_code: u8,
        percent: u8,
        label: &str,
    ) -> Result<u8, String> {
        let clamped = percent.min(100);
        let api =
            dxva2_api().ok_or_else(|| "dxva2.dll is unavailable on this system".to_string())?;
        let entries = enumerate_hmonitors();

        for entry in entries {
            let Some(guard) = acquire_physical_monitors(api, entry.hmonitor) else {
                continue;
            };

            for (idx, phys) in guard.monitors.iter().enumerate() {
                let id = monitor_id(&entry.device_name, idx);
                if id != monitor_id_target {
                    continue;
                }

                let (_, max) =
                    get_vcp_feature(api, phys.h_physical_monitor, vcp_code).ok_or_else(|| {
                        format!("Monitor '{monitor_id_target}' does not support DDC/CI {label}")
                    })?;

                let raw_value = percent_to_vcp(clamped, max);
                if set_vcp_feature(api, phys.h_physical_monitor, vcp_code, raw_value) {
                    return Ok(clamped);
                }
                return Err(format!(
                    "Failed to set {label} to {clamped}% on monitor '{monitor_id_target}'"
                ));
            }
        }

        Err(format!("Monitor '{monitor_id_target}' not found"))
    }

    pub fn set_monitor_brightness(monitor_id: &str, brightness: u8) -> Result<u8, String> {
        set_monitor_vcp(monitor_id, VCP_BRIGHTNESS, brightness, "brightness")
    }

    pub fn set_monitor_contrast(monitor_id: &str, contrast: u8) -> Result<u8, String> {
        set_monitor_vcp(monitor_id, VCP_CONTRAST, contrast, "contrast")
    }

    pub fn set_all_monitors_brightness(brightness: u8) -> usize {
        let clamped = brightness.min(100);
        let Some(api) = dxva2_api() else {
            return 0;
        };

        let mut updated = 0usize;
        for entry in enumerate_hmonitors() {
            let Some(guard) = acquire_physical_monitors(api, entry.hmonitor) else {
                continue;
            };

            for phys in &guard.monitors {
                let Some((_, max)) = get_vcp_feature(api, phys.h_physical_monitor, VCP_BRIGHTNESS)
                else {
                    continue;
                };
                let raw_value = percent_to_vcp(clamped, max);
                if set_vcp_feature(api, phys.h_physical_monitor, VCP_BRIGHTNESS, raw_value) {
                    updated += 1;
                }
            }
        }

        updated
    }
}

#[cfg(any(target_os = "linux", test))]
fn parse_ddcutil_detect_brief(output: &str) -> Vec<(u32, String)> {
    let mut monitors = Vec::new();
    let mut current_display: Option<u32> = None;
    let mut current_model: Option<String> = None;

    let flush =
        |display: &mut Option<u32>, model: &mut Option<String>, out: &mut Vec<(u32, String)>| {
            if let Some(num) = display.take() {
                let raw = model.take().unwrap_or_default();
                let clean = raw
                    .split(':')
                    .filter(|part| !part.trim().is_empty())
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ");
                let name = if clean.is_empty() {
                    format!("Display {num}")
                } else {
                    clean
                };
                out.push((num, name));
            } else {
                *model = None;
            }
        };

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Display ") {
            flush(&mut current_display, &mut current_model, &mut monitors);
            if let Ok(num) = rest.trim().parse::<u32>() {
                current_display = Some(num);
            }
        } else if trimmed.starts_with("Invalid display") {
            flush(&mut current_display, &mut current_model, &mut monitors);
        } else if let Some(rest) = trimmed.strip_prefix("Monitor:") {
            if current_display.is_some() {
                current_model = Some(rest.trim().to_string());
            }
        }
    }
    flush(&mut current_display, &mut current_model, &mut monitors);
    monitors
}

#[cfg(any(target_os = "linux", test))]
fn parse_ddcutil_getvcp_brief(output: &str) -> Option<(u32, u32)> {
    for line in output.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        // Expected format: VCP <code_hex> C <current> <max>
        if parts.len() >= 5 && parts[0] == "VCP" && parts[2] == "C" {
            let cur = parts[3].parse::<u32>().ok()?;
            let max = parts[4].parse::<u32>().ok()?;
            if max > 0 {
                return Some((cur, max));
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
mod linux_platform {
    use super::{
        parse_ddcutil_detect_brief, parse_ddcutil_getvcp_brief, percent_to_vcp, vcp_to_percent,
        MonitorInfo,
    };
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const BACKLIGHT_DIR: &str = "/sys/class/backlight";

    fn backlight_dir_path(name: &str) -> Option<PathBuf> {
        if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
            return None;
        }
        Some(Path::new(BACKLIGHT_DIR).join(name))
    }

    fn read_u32_file(path: &Path) -> Option<u32> {
        std::fs::read_to_string(path)
            .ok()?
            .trim()
            .parse::<u32>()
            .ok()
    }

    fn ddcutil_getvcp(display_num: u32, feature_hex: &str) -> Option<(u32, u32)> {
        let out = Command::new("ddcutil")
            .args([
                "-d",
                &display_num.to_string(),
                "getvcp",
                feature_hex,
                "--brief",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        parse_ddcutil_getvcp_brief(&String::from_utf8_lossy(&out.stdout))
    }

    fn ddcutil_setvcp(display_num: u32, feature_hex: &str, value: u8) -> Result<u8, String> {
        let clamped = value.min(100);
        let out = Command::new("ddcutil")
            .args([
                "-d",
                &display_num.to_string(),
                "setvcp",
                feature_hex,
                &clamped.to_string(),
            ])
            .output()
            .map_err(|e| format!("Failed to execute ddcutil: {e}"))?;
        if out.status.success() {
            Ok(clamped)
        } else {
            Err(format!(
                "ddcutil setvcp {feature_hex} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }

    pub fn list_monitors() -> Vec<MonitorInfo> {
        let mut result = Vec::new();

        // 1. Internal laptop panel via /sys/class/backlight/*
        if let Ok(entries) = std::fs::read_dir(BACKLIGHT_DIR) {
            let mut dirs: Vec<_> = entries.flatten().collect();
            dirs.sort_by_key(|e| e.file_name());
            for entry in dirs {
                let dir_name = entry.file_name().to_string_lossy().to_string();
                let path = entry.path();
                if let (Some(cur), Some(max)) = (
                    read_u32_file(&path.join("brightness")),
                    read_u32_file(&path.join("max_brightness")),
                ) {
                    if max > 0 {
                        result.push(MonitorInfo {
                            id: format!("backlight:{dir_name}"),
                            name: format!("Internal Display ({dir_name})"),
                            brightness: vcp_to_percent(cur, max),
                            contrast: None,
                            is_primary: true,
                            supports_ddc: true,
                        });
                    }
                }
            }
        }

        // 2. External DDC/CI monitors via ddcutil
        if let Ok(out) = Command::new("ddcutil").args(["detect", "--brief"]).output() {
            if out.status.success() {
                for (num, name) in parse_ddcutil_detect_brief(&String::from_utf8_lossy(&out.stdout))
                {
                    let (supports_ddc, brightness, contrast) = match ddcutil_getvcp(num, "10") {
                        Some((cur, max)) => {
                            let contrast =
                                ddcutil_getvcp(num, "12").map(|(c, m)| vcp_to_percent(c, m));
                            (true, vcp_to_percent(cur, max), contrast)
                        }
                        None => (false, 0, None),
                    };
                    result.push(MonitorInfo {
                        id: format!("ddc:{num}"),
                        name,
                        brightness,
                        contrast,
                        is_primary: result.is_empty(),
                        supports_ddc,
                    });
                }
            }
        }

        result
    }

    pub fn set_monitor_brightness(monitor_id: &str, brightness: u8) -> Result<u8, String> {
        let clamped = brightness.min(100);
        if let Some(dir_name) = monitor_id.strip_prefix("backlight:") {
            let dir = backlight_dir_path(dir_name)
                .ok_or_else(|| format!("Invalid backlight id '{monitor_id}'"))?;
            let max = read_u32_file(&dir.join("max_brightness"))
                .filter(|&m| m > 0)
                .ok_or_else(|| format!("Monitor '{monitor_id}' max_brightness unavailable"))?;
            let raw = percent_to_vcp(clamped, max);
            std::fs::write(dir.join("brightness"), raw.to_string())
                .map_err(|e| format!("Failed to write brightness for '{monitor_id}': {e}"))?;
            return Ok(clamped);
        }
        if let Some(num_str) = monitor_id.strip_prefix("ddc:") {
            let num = num_str
                .parse::<u32>()
                .map_err(|_| format!("Invalid DDC display id '{monitor_id}'"))?;
            return ddcutil_setvcp(num, "10", clamped);
        }
        Err(format!("Monitor '{monitor_id}' not found"))
    }

    pub fn set_monitor_contrast(monitor_id: &str, contrast: u8) -> Result<u8, String> {
        let clamped = contrast.min(100);
        if monitor_id.starts_with("backlight:") {
            return Err("Internal backlight does not support contrast control".into());
        }
        if let Some(num_str) = monitor_id.strip_prefix("ddc:") {
            let num = num_str
                .parse::<u32>()
                .map_err(|_| format!("Invalid DDC display id '{monitor_id}'"))?;
            return ddcutil_setvcp(num, "12", clamped);
        }
        Err(format!("Monitor '{monitor_id}' not found"))
    }

    pub fn set_all_monitors_brightness(brightness: u8) -> usize {
        let mut updated = 0usize;
        for mon in list_monitors() {
            if set_monitor_brightness(&mon.id, brightness).is_ok() {
                updated += 1;
            }
        }
        updated
    }
}

/// Lists connected display monitors along with their DDC/CI brightness and contrast.
pub fn list_monitors() -> Vec<MonitorInfo> {
    #[cfg(windows)]
    {
        platform::list_monitors()
    }
    #[cfg(target_os = "linux")]
    {
        linux_platform::list_monitors()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Vec::new()
    }
}

/// Sets DDC/CI brightness (`0..=100`) on the monitor matching `monitor_id`.
pub fn set_monitor_brightness(monitor_id: &str, brightness: u8) -> Result<u8, String> {
    #[cfg(windows)]
    {
        platform::set_monitor_brightness(monitor_id, brightness)
    }
    #[cfg(target_os = "linux")]
    {
        linux_platform::set_monitor_brightness(monitor_id, brightness)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (monitor_id, brightness);
        Err("macOS DDC/CI monitor control is planned for macOS Stage 2".into())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (monitor_id, brightness);
        Err("Monitors DDC/CI is not supported on this platform".into())
    }
}

/// Sets DDC/CI contrast (`0..=100`) on the monitor matching `monitor_id`.
pub fn set_monitor_contrast(monitor_id: &str, contrast: u8) -> Result<u8, String> {
    #[cfg(windows)]
    {
        platform::set_monitor_contrast(monitor_id, contrast)
    }
    #[cfg(target_os = "linux")]
    {
        linux_platform::set_monitor_contrast(monitor_id, contrast)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (monitor_id, contrast);
        Err("macOS DDC/CI monitor control is planned for macOS Stage 2".into())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (monitor_id, contrast);
        Err("Monitors DDC/CI is not supported on this platform".into())
    }
}

/// Sets DDC/CI brightness (`0..=100`) on every connected monitor that supports it.
///
/// Returns the number of monitors successfully updated.
pub fn set_all_monitors_brightness(brightness: u8) -> usize {
    #[cfg(windows)]
    {
        platform::set_all_monitors_brightness(brightness)
    }
    #[cfg(target_os = "linux")]
    {
        linux_platform::set_all_monitors_brightness(brightness)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = brightness;
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vcp_to_percent_handles_range_and_edges() {
        assert_eq!(vcp_to_percent(0, 100), 0);
        assert_eq!(vcp_to_percent(50, 100), 50);
        assert_eq!(vcp_to_percent(100, 100), 100);
        assert_eq!(vcp_to_percent(32, 64), 50);
        assert_eq!(vcp_to_percent(1, 3), 33);
        assert_eq!(vcp_to_percent(2, 3), 67);
        assert_eq!(vcp_to_percent(150, 100), 100);
        assert_eq!(vcp_to_percent(40, 0), 0);
    }

    #[test]
    fn percent_to_vcp_handles_range_and_edges() {
        assert_eq!(percent_to_vcp(0, 100), 0);
        assert_eq!(percent_to_vcp(50, 100), 50);
        assert_eq!(percent_to_vcp(100, 100), 100);
        assert_eq!(percent_to_vcp(50, 64), 32);
        assert_eq!(percent_to_vcp(100, 255), 255);
        assert_eq!(percent_to_vcp(50, 255), 128);
        assert_eq!(percent_to_vcp(180, 100), 100);
        assert_eq!(percent_to_vcp(50, 0), 0);
    }

    #[test]
    fn utf16_zstr_trims_nul_and_whitespace() {
        let ascii: Vec<u16> = "  ASUS VG249Q \0ignored".encode_utf16().collect();
        assert_eq!(utf16_zstr_to_string(&ascii), "ASUS VG249Q");

        let empty = [0u16; 8];
        assert_eq!(utf16_zstr_to_string(&empty), "");

        let full_no_nul: Vec<u16> = "DELL U2723QE".encode_utf16().collect();
        assert_eq!(utf16_zstr_to_string(&full_no_nul), "DELL U2723QE");

        let unicode: Vec<u16> = "Монітор 27\"\0".encode_utf16().collect();
        assert_eq!(utf16_zstr_to_string(&unicode), "Монітор 27\"");
    }

    #[test]
    fn pick_friendly_name_prefers_non_generic() {
        assert_eq!(
            pick_friendly_name("ASUS VG249Q", "Generic PnP Monitor", r"\\.\DISPLAY1"),
            "ASUS VG249Q"
        );
        assert_eq!(
            pick_friendly_name("Generic PnP Monitor", "LG ULTRAGEAR", r"\\.\DISPLAY2"),
            "LG ULTRAGEAR"
        );
        assert_eq!(
            pick_friendly_name(
                "Generic PnP Monitor",
                "Generic Non-PnP Monitor",
                r"\\.\DISPLAY1"
            ),
            "Generic PnP Monitor"
        );
        assert_eq!(pick_friendly_name("", "", r"\\.\DISPLAY3"), r"\\.\DISPLAY3");
    }

    #[test]
    fn monitor_info_serde_roundtrip() {
        let info = MonitorInfo {
            id: r"\\.\DISPLAY1#0".into(),
            name: "ASUS VG249Q".into(),
            brightness: 72,
            contrast: Some(65),
            is_primary: true,
            supports_ddc: true,
        };
        let json = serde_json::to_string(&info).unwrap();
        let parsed: MonitorInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, info);

        let no_contrast = MonitorInfo {
            id: r"\\.\DISPLAY2#0".into(),
            name: "Internal Panel".into(),
            brightness: 0,
            contrast: None,
            is_primary: false,
            supports_ddc: false,
        };
        let json2 = serde_json::to_string(&no_contrast).unwrap();
        let parsed2: MonitorInfo = serde_json::from_str(&json2).unwrap();
        assert_eq!(parsed2, no_contrast);
    }

    #[test]
    fn parses_ddcutil_detect_and_getvcp_brief() {
        let detect = r#"
Display 1
   I2C bus:             /dev/i2c-4
   DRM connector:       card0-HDMI-A-1
   Monitor:             AUS:VG249Q:123456

Invalid display
   I2C bus:             /dev/i2c-5
   DRM connector:       card0-eDP-1

Display 2
   I2C bus:             /dev/i2c-6
   DRM connector:       card0-DP-1
   Monitor:             DEL:DELL U2723QE:ABC
"#;
        let found = parse_ddcutil_detect_brief(detect);
        assert_eq!(
            found,
            vec![
                (1, "AUS VG249Q".to_string()),
                (2, "DEL DELL U2723QE".to_string())
            ]
        );

        assert_eq!(
            parse_ddcutil_getvcp_brief("VCP 10 C 75 100\n"),
            Some((75, 100))
        );
        assert_eq!(
            parse_ddcutil_getvcp_brief("VCP 12 C 32 64\n"),
            Some((32, 64))
        );
        assert_eq!(parse_ddcutil_getvcp_brief("VCP 10 ERR\n"), None);
        assert_eq!(parse_ddcutil_getvcp_brief("VCP 10 C 0 0\n"), None);
    }

    #[test]
    fn dxva2_dll_path_is_under_system32() {
        let path = dxva2_dll_path();
        assert!(
            path.ends_with(std::path::Path::new("System32").join("dxva2.dll")),
            "expected System32 dxva2.dll path, got {path:?}"
        );
    }
}
