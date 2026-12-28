//! Lightweight opt-in system telemetry (CPU %, RAM %, and NVIDIA GPU temperature).
//!
//! Uses direct Win32 `GetSystemTimes` / `GlobalMemoryStatusEx` calls and lazily loads
//! `nvml.dll` only when GPU temperature polling is requested. If no NVIDIA GPU or
//! `nvml.dll` is present, unavailability is cached so subsequent samples incur zero overhead.

use serde::Serialize;

/// Optional point-in-time system telemetry snapshot.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct SystemTelemetry {
    pub cpu_percent: Option<u8>,
    pub ram_percent: Option<u8>,
    /// Used physical memory in tenths of a GiB (e.g. `124` => `12.4 GB`).
    pub ram_used_gb_tenths: Option<u16>,
    /// Total physical memory in tenths of a GiB (e.g. `160` => `16.0 GB`).
    pub ram_total_gb_tenths: Option<u16>,
    pub gpu_temp_c: Option<u8>,
}

/// Raw cumulative CPU times returned by Win32 `GetSystemTimes`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    /// Includes `idle` on Windows `GetSystemTimes`.
    pub kernel: u64,
    pub user: u64,
}

/// Computes CPU utilization percentage (`0..=100`) from two consecutive `GetSystemTimes` samples.
///
/// On Windows, `kernel` includes `idle`, so total elapsed time is
/// `(curr.kernel - prev.kernel) + (curr.user - prev.user)`.
/// Returns `None` if timestamps are identical or any counter wrapped backwards.
pub fn compute_cpu_percent(prev: CpuTimes, curr: CpuTimes) -> Option<u8> {
    let idle_delta = curr.idle.checked_sub(prev.idle)?;
    let kernel_delta = curr.kernel.checked_sub(prev.kernel)?;
    let user_delta = curr.user.checked_sub(prev.user)?;

    let total_delta = kernel_delta.checked_add(user_delta)?;
    if total_delta == 0 {
        return None;
    }

    let busy_delta = total_delta.saturating_sub(idle_delta);
    let pct = ((busy_delta as u128) * 100 + (total_delta as u128) / 2) / (total_delta as u128);
    Some(pct.min(100) as u8)
}

/// Converts a byte count to tenths of a GiB (`1024^3` bytes), rounded to nearest and clamped to `u16::MAX`.
pub fn bytes_to_gb_tenths(bytes: u64) -> u16 {
    const GIB: u128 = 1024 * 1024 * 1024;
    let tenths = ((bytes as u128) * 10 + GIB / 2) / GIB;
    tenths.min(u16::MAX as u128) as u16
}

/// Returns trusted absolute candidate paths for `nvml.dll` (System32, then NVSMI).
#[cfg_attr(not(windows), allow(dead_code))]
fn nvml_candidate_paths() -> Vec<std::path::PathBuf> {
    let program_files = std::env::var_os("ProgramFiles")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Program Files"));

    vec![
        crate::backends::system::windows_system32_dll_path("nvml.dll"),
        program_files
            .join("NVIDIA Corporation")
            .join("NVSMI")
            .join("nvml.dll"),
    ]
}

#[cfg(windows)]
mod win {
    use super::{bytes_to_gb_tenths, nvml_candidate_paths, CpuTimes};
    use std::ffi::c_void;
    use std::mem::{size_of, transmute};
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{s, PCWSTR};
    use windows::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    const NVML_SUCCESS: i32 = 0;
    const NVML_TEMPERATURE_GPU: u32 = 0;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        fn as_u64(self) -> u64 {
            (u64::from(self.high) << 32) | u64::from(self.low)
        }
    }

    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(
            lp_idle_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;

        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    }

    pub fn read_cpu_times() -> Option<CpuTimes> {
        let mut idle = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();

        // SAFETY: All three pointers reference valid writable stack `FileTime` structs.
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }

        Some(CpuTimes {
            idle: idle.as_u64(),
            kernel: kernel.as_u64(),
            user: user.as_u64(),
        })
    }

    pub fn read_ram_usage() -> Option<(u8, u16, u16)> {
        let mut status = MemoryStatusEx {
            dw_length: size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_extended_virtual: 0,
        };

        // SAFETY: `status.dw_length` is initialized to `size_of::<MemoryStatusEx>()` and
        // `&mut status` points to valid writable stack memory.
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        if ok == 0 {
            return None;
        }

        let percent = status.dw_memory_load.min(100) as u8;
        let used_bytes = status.ull_total_phys.saturating_sub(status.ull_avail_phys);
        Some((
            percent,
            bytes_to_gb_tenths(used_bytes),
            bytes_to_gb_tenths(status.ull_total_phys),
        ))
    }

    type NvmlInitV2Fn = unsafe extern "C" fn() -> i32;
    type NvmlShutdownFn = unsafe extern "C" fn() -> i32;
    type NvmlDeviceGetHandleByIndexV2Fn = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
    type NvmlDeviceGetTemperatureFn = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;

    struct ModuleGuard(HMODULE);

    impl Drop for ModuleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was returned by `LoadLibraryW` and is freed exactly once.
                unsafe {
                    let _ = FreeLibrary(self.0);
                }
            }
        }
    }

    pub struct NvmlClient {
        _module: ModuleGuard,
        shutdown_fn: NvmlShutdownFn,
        get_temp_fn: NvmlDeviceGetTemperatureFn,
        device_handle: *mut c_void,
    }

    // SAFETY: NVML device handles are process-wide opaque pointers and `NvmlClient` is
    // accessed exclusively through `&mut TelemetryReader` / `&self` with no aliasing mutation.
    unsafe impl Send for NvmlClient {}

    impl NvmlClient {
        pub fn try_load() -> Option<Self> {
            let module = nvml_candidate_paths().into_iter().find_map(|path| {
                let wide: Vec<u16> = path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                // SAFETY: `wide` is a NUL-terminated UTF-16 absolute path to a trusted
                // `%SystemRoot%\System32\nvml.dll` or `%ProgramFiles%\NVIDIA Corporation\NVSMI\nvml.dll` location.
                unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }.ok()
            })?;
            let module_guard = ModuleGuard(module);

            // SAFETY: Each `GetProcAddress` call queries a documented NVML export from the
            // loaded `nvml.dll` handle, and each `transmute` matches the C ABI signature.
            let (init_fn, shutdown_fn, get_handle_fn, get_temp_fn) = unsafe {
                let init: NvmlInitV2Fn =
                    transmute(GetProcAddress(module_guard.0, s!("nvmlInit_v2"))?);
                let shutdown: NvmlShutdownFn =
                    transmute(GetProcAddress(module_guard.0, s!("nvmlShutdown"))?);
                let get_handle: NvmlDeviceGetHandleByIndexV2Fn = transmute(GetProcAddress(
                    module_guard.0,
                    s!("nvmlDeviceGetHandleByIndex_v2"),
                )?);
                let get_temp: NvmlDeviceGetTemperatureFn = transmute(GetProcAddress(
                    module_guard.0,
                    s!("nvmlDeviceGetTemperature"),
                )?);
                (init, shutdown, get_handle, get_temp)
            };

            // SAFETY: `init_fn` was resolved from `nvml.dll` and takes no arguments.
            if unsafe { init_fn() } != NVML_SUCCESS {
                return None;
            }

            let mut device_handle: *mut c_void = std::ptr::null_mut();
            // SAFETY: NVML is initialized and `device_handle` is a valid out-pointer.
            if unsafe { get_handle_fn(0, &mut device_handle) } != NVML_SUCCESS
                || device_handle.is_null()
            {
                // SAFETY: `nvmlInit_v2` succeeded above and must be balanced with `nvmlShutdown`.
                unsafe {
                    let _ = shutdown_fn();
                }
                return None;
            }

            Some(Self {
                _module: module_guard,
                shutdown_fn,
                get_temp_fn,
                device_handle,
            })
        }

        pub fn read_gpu_temp_c(&self) -> Option<u8> {
            let mut temp_c: u32 = 0;
            // SAFETY: `device_handle` is a valid NVML GPU handle, `NVML_TEMPERATURE_GPU`
            // is the documented sensor ID, and `temp_c` is a valid writable out-parameter.
            let rc = unsafe {
                (self.get_temp_fn)(self.device_handle, NVML_TEMPERATURE_GPU, &mut temp_c)
            };
            if rc != NVML_SUCCESS {
                return None;
            }
            u8::try_from(temp_c).ok()
        }
    }

    impl Drop for NvmlClient {
        fn drop(&mut self) {
            // SAFETY: `nvmlInit_v2` succeeded during construction and `_module` stays loaded
            // until after `Drop::drop` returns (Rust drops fields after the struct's `drop`).
            unsafe {
                let _ = (self.shutdown_fn)();
            }
        }
    }
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct LinuxCpuTimes {
    total: u64,
    idle: u64,
}

#[cfg(any(target_os = "linux", test))]
fn parse_linux_proc_stat(text: &str) -> Option<LinuxCpuTimes> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    let mut vals = line
        .split_whitespace()
        .skip(1)
        .filter_map(|t| t.parse::<u64>().ok());

    let user = vals.next()?;
    let nice = vals.next()?;
    let system = vals.next()?;
    let idle = vals.next()?;
    let iowait = vals.next().unwrap_or(0);
    let irq = vals.next().unwrap_or(0);
    let softirq = vals.next().unwrap_or(0);
    let steal = vals.next().unwrap_or(0);

    let total = user
        .saturating_add(nice)
        .saturating_add(system)
        .saturating_add(idle)
        .saturating_add(iowait)
        .saturating_add(irq)
        .saturating_add(softirq)
        .saturating_add(steal);
    let idle_all = idle.saturating_add(iowait);
    Some(LinuxCpuTimes {
        total,
        idle: idle_all,
    })
}

#[cfg(any(target_os = "linux", test))]
fn compute_linux_cpu_percent(prev: LinuxCpuTimes, curr: LinuxCpuTimes) -> Option<u8> {
    let total_delta = curr.total.checked_sub(prev.total)?;
    let idle_delta = curr.idle.checked_sub(prev.idle)?;
    if total_delta == 0 {
        return None;
    }
    let busy_delta = total_delta.saturating_sub(idle_delta);
    let pct = ((busy_delta as u128) * 100 + (total_delta as u128) / 2) / (total_delta as u128);
    Some(pct.min(100) as u8)
}

#[cfg(any(target_os = "linux", test))]
fn parse_linux_meminfo(text: &str) -> Option<(u8, u16, u16)> {
    let mut total_kib: Option<u64> = None;
    let mut avail_kib: Option<u64> = None;
    let mut free_kib: Option<u64> = None;

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kib = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok());
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kib = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok());
        } else if let Some(rest) = line.strip_prefix("MemFree:") {
            free_kib = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok());
        }
    }

    let total_kib = total_kib.filter(|&v| v > 0)?;
    let avail_kib = avail_kib.or(free_kib)?;
    let total_bytes = total_kib.saturating_mul(1024);
    let avail_bytes = avail_kib.saturating_mul(1024).min(total_bytes);
    let used_bytes = total_bytes.saturating_sub(avail_bytes);
    let pct = ((used_bytes as u128) * 100 + (total_bytes as u128) / 2) / (total_bytes as u128);
    Some((
        pct.min(100) as u8,
        bytes_to_gb_tenths(used_bytes),
        bytes_to_gb_tenths(total_bytes),
    ))
}

#[cfg(any(target_os = "linux", test))]
fn parse_millidegrees_temp_c(text: &str) -> Option<u8> {
    let milli = text.trim().parse::<i64>().ok()?;
    if milli < 0 {
        return None;
    }
    let deg = (milli + 500) / 1000;
    if deg > 200 {
        return None;
    }
    u8::try_from(deg).ok()
}

#[cfg(any(target_os = "linux", test))]
fn is_linux_gpu_hwmon_name(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "amdgpu" | "nouveau" | "radeon" | "i915" | "xe" | "nvidia"
    )
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{
        is_linux_gpu_hwmon_name, parse_linux_meminfo, parse_linux_proc_stat,
        parse_millidegrees_temp_c, LinuxCpuTimes,
    };
    use std::fs;
    use std::process::Command;

    pub fn read_cpu_times() -> Option<LinuxCpuTimes> {
        let text = fs::read_to_string("/proc/stat").ok()?;
        parse_linux_proc_stat(&text)
    }

    pub fn read_ram_usage() -> Option<(u8, u16, u16)> {
        let text = fs::read_to_string("/proc/meminfo").ok()?;
        parse_linux_meminfo(&text)
    }

    pub fn read_hwmon_gpu_temp_c() -> Option<u8> {
        let entries = fs::read_dir("/sys/class/hwmon").ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(name) = fs::read_to_string(path.join("name")) else {
                continue;
            };
            if !is_linux_gpu_hwmon_name(&name) {
                continue;
            }
            if let Ok(temp_text) = fs::read_to_string(path.join("temp1_input")) {
                if let Some(temp_c) = parse_millidegrees_temp_c(&temp_text) {
                    return Some(temp_c);
                }
            }
        }
        None
    }

    pub enum NvidiaSmiRead {
        Temp(u8),
        TransientNone,
        Unavailable,
    }

    pub fn read_nvidia_smi_temp_c() -> NvidiaSmiRead {
        let output = match Command::new("nvidia-smi")
            .args([
                "--query-gpu=temperature.gpu",
                "--format=csv,noheader,nounits",
            ])
            .output()
        {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return NvidiaSmiRead::Unavailable;
            }
            Err(_) => return NvidiaSmiRead::Unavailable,
        };
        if !output.status.success() {
            return NvidiaSmiRead::Unavailable;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        match text
            .lines()
            .next()
            .and_then(|l| l.trim().parse::<u8>().ok())
        {
            Some(temp_c) => NvidiaSmiRead::Temp(temp_c),
            None => NvidiaSmiRead::TransientNone,
        }
    }
}

#[cfg(any(target_os = "macos", test))]
fn parse_macos_vm_stat_ram(total_bytes: u64, vm_stat_output: &str) -> Option<(u8, u16, u16)> {
    if total_bytes == 0 {
        return None;
    }

    let mut page_size: u64 = 4096;
    let mut active_pages: Option<u64> = None;
    let mut wired_pages: Option<u64> = None;
    let mut compressed_pages: u64 = 0;

    for line in vm_stat_output.lines() {
        let trimmed = line.trim();
        if let Some(idx) = trimmed.find("page size of ") {
            let rest = &trimmed[idx + "page size of ".len()..];
            if let Some(sz) = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|&v| v > 0)
            {
                page_size = sz;
            }
            continue;
        }
        let parse_pages = |prefix: &str| -> Option<u64> {
            let rest = trimmed.strip_prefix(prefix)?;
            rest.trim().trim_end_matches('.').parse::<u64>().ok()
        };
        if let Some(v) = parse_pages("Pages active:") {
            active_pages = Some(v);
        } else if let Some(v) = parse_pages("Pages wired down:") {
            wired_pages = Some(v);
        } else if let Some(v) = parse_pages("Pages occupied by compressor:") {
            compressed_pages = v;
        }
    }

    let used_pages = active_pages?
        .saturating_add(wired_pages.unwrap_or(0))
        .saturating_add(compressed_pages);
    let used_bytes = used_pages.saturating_mul(page_size).min(total_bytes);
    let pct = ((used_bytes as u128) * 100 + (total_bytes as u128) / 2) / (total_bytes as u128);
    Some((
        pct.min(100) as u8,
        bytes_to_gb_tenths(used_bytes),
        bytes_to_gb_tenths(total_bytes),
    ))
}

#[cfg(target_os = "macos")]
mod macos_impl {
    use super::parse_macos_vm_stat_ram;
    use std::process::Command;

    pub fn read_ram_usage() -> Option<(u8, u16, u16)> {
        let memsize_out = Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok()?;
        if !memsize_out.status.success() {
            return None;
        }
        let total_bytes = String::from_utf8_lossy(&memsize_out.stdout)
            .trim()
            .parse::<u64>()
            .ok()?;

        let vm_out = Command::new("vm_stat").output().ok()?;
        if !vm_out.status.success() {
            return None;
        }
        let vm_text = String::from_utf8_lossy(&vm_out.stdout);
        parse_macos_vm_stat_ram(total_bytes, &vm_text)
    }
}

#[cfg(windows)]
enum NvmlState {
    Uninitialized,
    Available(win::NvmlClient),
    Unavailable,
}

#[cfg(target_os = "linux")]
enum NvidiaSmiState {
    Available,
    Unavailable,
}

/// Stateful, opt-in reader for CPU %, RAM %, and GPU temperature.
///
/// Performs no system calls or library loads during construction.
pub struct TelemetryReader {
    #[cfg(windows)]
    prev_cpu: Option<CpuTimes>,
    #[cfg(windows)]
    nvml: NvmlState,
    #[cfg(target_os = "linux")]
    prev_linux_cpu: Option<LinuxCpuTimes>,
    #[cfg(target_os = "linux")]
    nvidia_smi: NvidiaSmiState,
}

impl Default for TelemetryReader {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryReader {
    /// Creates a new telemetry reader with zero upfront overhead.
    pub fn new() -> Self {
        Self {
            #[cfg(windows)]
            prev_cpu: None,
            #[cfg(windows)]
            nvml: NvmlState::Uninitialized,
            #[cfg(target_os = "linux")]
            prev_linux_cpu: None,
            #[cfg(target_os = "linux")]
            nvidia_smi: NvidiaSmiState::Available,
        }
    }

    /// Samples enabled telemetry counters, skipping disabled subsystems completely.
    pub fn sample(&mut self, read_cpu_ram: bool, read_gpu_temp: bool) -> SystemTelemetry {
        let mut out = SystemTelemetry::default();

        if read_cpu_ram {
            #[cfg(windows)]
            {
                if let Some(curr) = win::read_cpu_times() {
                    if let Some(prev) = self.prev_cpu {
                        out.cpu_percent = compute_cpu_percent(prev, curr);
                    }
                    self.prev_cpu = Some(curr);
                }

                if let Some((pct, used_tenths, total_tenths)) = win::read_ram_usage() {
                    out.ram_percent = Some(pct);
                    out.ram_used_gb_tenths = Some(used_tenths);
                    out.ram_total_gb_tenths = Some(total_tenths);
                }
            }
            #[cfg(target_os = "linux")]
            {
                if let Some(curr) = linux_impl::read_cpu_times() {
                    if let Some(prev) = self.prev_linux_cpu {
                        out.cpu_percent = compute_linux_cpu_percent(prev, curr);
                    }
                    self.prev_linux_cpu = Some(curr);
                }

                if let Some((pct, used_tenths, total_tenths)) = linux_impl::read_ram_usage() {
                    out.ram_percent = Some(pct);
                    out.ram_used_gb_tenths = Some(used_tenths);
                    out.ram_total_gb_tenths = Some(total_tenths);
                }
            }
            #[cfg(target_os = "macos")]
            {
                if let Some((pct, used_tenths, total_tenths)) = macos_impl::read_ram_usage() {
                    out.ram_percent = Some(pct);
                    out.ram_used_gb_tenths = Some(used_tenths);
                    out.ram_total_gb_tenths = Some(total_tenths);
                }
            }
        } else {
            #[cfg(windows)]
            {
                self.prev_cpu = None;
            }
            #[cfg(target_os = "linux")]
            {
                self.prev_linux_cpu = None;
            }
        }

        if read_gpu_temp {
            out.gpu_temp_c = self.read_gpu_temp_c();
        }

        out
    }

    #[cfg(windows)]
    fn read_gpu_temp_c(&mut self) -> Option<u8> {
        if matches!(self.nvml, NvmlState::Uninitialized) {
            self.nvml = match win::NvmlClient::try_load() {
                Some(client) => NvmlState::Available(client),
                None => NvmlState::Unavailable,
            };
        }

        match &self.nvml {
            NvmlState::Available(client) => client.read_gpu_temp_c(),
            NvmlState::Uninitialized | NvmlState::Unavailable => None,
        }
    }

    #[cfg(target_os = "linux")]
    fn read_gpu_temp_c(&mut self) -> Option<u8> {
        if let Some(temp) = linux_impl::read_hwmon_gpu_temp_c() {
            return Some(temp);
        }
        if matches!(self.nvidia_smi, NvidiaSmiState::Unavailable) {
            return None;
        }
        match linux_impl::read_nvidia_smi_temp_c() {
            linux_impl::NvidiaSmiRead::Temp(temp) => Some(temp),
            linux_impl::NvidiaSmiRead::TransientNone => None,
            linux_impl::NvidiaSmiRead::Unavailable => {
                self.nvidia_smi = NvidiaSmiState::Unavailable;
                None
            }
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn read_gpu_temp_c(&mut self) -> Option<u8> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_percent_zero_fifty_hundred() {
        let base = CpuTimes {
            idle: 1000,
            kernel: 2000,
            user: 3000,
        };

        // 0% busy: all 1000 ticks are idle.
        let idle_all = CpuTimes {
            idle: 2000,
            kernel: 3000,
            user: 3000,
        };
        assert_eq!(compute_cpu_percent(base, idle_all), Some(0));

        // 50% busy: 500 idle out of 1000 total.
        let half_busy = CpuTimes {
            idle: 1500,
            kernel: 2500,
            user: 3500,
        };
        assert_eq!(compute_cpu_percent(base, half_busy), Some(50));

        // 100% busy: 0 idle out of 1000 total.
        let full_busy = CpuTimes {
            idle: 1000,
            kernel: 2600,
            user: 3400,
        };
        assert_eq!(compute_cpu_percent(base, full_busy), Some(100));
    }

    #[test]
    fn cpu_percent_identical_timestamps_returns_none() {
        let t = CpuTimes {
            idle: 500,
            kernel: 1000,
            user: 250,
        };
        assert_eq!(compute_cpu_percent(t, t), None);
    }

    #[test]
    fn cpu_percent_wraparound_protection() {
        let prev = CpuTimes {
            idle: 1000,
            kernel: 5000,
            user: 2000,
        };
        assert_eq!(
            compute_cpu_percent(
                prev,
                CpuTimes {
                    idle: 999,
                    kernel: 6000,
                    user: 2000,
                }
            ),
            None
        );
        assert_eq!(
            compute_cpu_percent(
                prev,
                CpuTimes {
                    idle: 1000,
                    kernel: 4999,
                    user: 2500,
                }
            ),
            None
        );
        assert_eq!(
            compute_cpu_percent(
                prev,
                CpuTimes {
                    idle: 1000,
                    kernel: 5500,
                    user: 1999,
                }
            ),
            None
        );
    }

    #[test]
    fn bytes_to_gb_tenths_conversion() {
        const GIB: u64 = 1024 * 1024 * 1024;
        assert_eq!(bytes_to_gb_tenths(0), 0);
        assert_eq!(bytes_to_gb_tenths(16 * GIB), 160);
        assert_eq!(bytes_to_gb_tenths(12 * GIB + (4 * GIB) / 10), 124);
        assert_eq!(bytes_to_gb_tenths(u64::MAX), u16::MAX);
    }

    #[test]
    fn disabled_telemetry_returns_empty_snapshot() {
        let mut reader = TelemetryReader::new();
        assert_eq!(reader.sample(false, false), SystemTelemetry::default());
    }

    #[test]
    fn linux_proc_stat_parsing_and_cpu_percent() {
        let stat1 = "cpu  1000 0 500 8000 500 0 0 0 0 0\ncpu0 500 0 250 4000 250 0 0 0 0 0\n";
        let stat2 = "cpu  1250 0 750 8500 500 0 0 0 0 0\n";
        let t1 = parse_linux_proc_stat(stat1).expect("stat1 should parse");
        let t2 = parse_linux_proc_stat(stat2).expect("stat2 should parse");
        assert_eq!(
            t1,
            LinuxCpuTimes {
                total: 10000,
                idle: 8500
            }
        );
        assert_eq!(
            t2,
            LinuxCpuTimes {
                total: 11000,
                idle: 9000
            }
        );
        assert_eq!(compute_linux_cpu_percent(t1, t2), Some(50));
        assert_eq!(compute_linux_cpu_percent(t1, t1), None);
        assert_eq!(compute_linux_cpu_percent(t2, t1), None);
        assert_eq!(parse_linux_proc_stat("cpu0 1 2 3 4\n"), None);
    }

    #[test]
    fn linux_meminfo_and_hwmon_temp_parsing() {
        let meminfo = "\
MemTotal:       16777216 kB
MemFree:         2097152 kB
MemAvailable:    8388608 kB
Buffers:          512000 kB
";
        assert_eq!(parse_linux_meminfo(meminfo), Some((50, 80, 160)));

        let meminfo_fallback = "\
MemTotal:       16777216 kB
MemFree:         4194304 kB
";
        assert_eq!(parse_linux_meminfo(meminfo_fallback), Some((75, 120, 160)));
        assert_eq!(parse_linux_meminfo("MemTotal: 0 kB\n"), None);

        assert_eq!(parse_millidegrees_temp_c("64500\n"), Some(65));
        assert_eq!(parse_millidegrees_temp_c("52000"), Some(52));
        assert_eq!(parse_millidegrees_temp_c("-1000"), None);
        assert_eq!(parse_millidegrees_temp_c("250000"), None);
        assert!(is_linux_gpu_hwmon_name("amdgpu\n"));
        assert!(is_linux_gpu_hwmon_name("nvidia"));
        assert!(!is_linux_gpu_hwmon_name("coretemp"));
    }

    #[test]
    fn macos_vm_stat_parsing() {
        let vm_stat = "\
Mach Virtual Memory Statistics: (page size of 16384 bytes)
Pages free:                               10000.
Pages active:                            262144.
Pages inactive:                          100000.
Pages wired down:                        131072.
Pages occupied by compressor:            131072.
";
        // (262144 + 131072 + 131072) * 16384 = 524288 * 16384 = 8 GiB out of 16 GiB
        let total = 16u64 * 1024 * 1024 * 1024;
        assert_eq!(parse_macos_vm_stat_ram(total, vm_stat), Some((50, 80, 160)));
        assert_eq!(parse_macos_vm_stat_ram(0, vm_stat), None);
        assert_eq!(parse_macos_vm_stat_ram(total, "invalid"), None);
    }

    #[test]
    fn nvml_candidate_paths_cover_trusted_locations() {
        let paths = nvml_candidate_paths();
        assert_eq!(paths.len(), 2);
        assert!(
            paths[0].ends_with(std::path::Path::new("System32").join("nvml.dll")),
            "expected System32 nvml.dll path, got {:?}",
            paths[0]
        );
        assert!(
            paths[1].ends_with(
                std::path::Path::new("NVIDIA Corporation")
                    .join("NVSMI")
                    .join("nvml.dll")
            ),
            "expected NVSMI nvml.dll path, got {:?}",
            paths[1]
        );
    }
}
