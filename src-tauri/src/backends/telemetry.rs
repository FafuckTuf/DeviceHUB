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

#[cfg(windows)]
mod win {
    use super::{bytes_to_gb_tenths, CpuTimes};
    use std::ffi::c_void;
    use std::mem::{size_of, transmute};
    use windows::core::{s, w};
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
            // SAFETY: Loads `nvml.dll` via standard Windows loader search path.
            let module = unsafe { LoadLibraryW(w!("nvml.dll")) }.ok()?;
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

#[cfg(windows)]
enum NvmlState {
    Uninitialized,
    Available(win::NvmlClient),
    Unavailable,
}

/// Stateful, opt-in reader for CPU %, RAM %, and NVIDIA GPU temperature.
///
/// Performs no system calls or library loads during construction.
pub struct TelemetryReader {
    prev_cpu: Option<CpuTimes>,
    #[cfg(windows)]
    nvml: NvmlState,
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
            prev_cpu: None,
            #[cfg(windows)]
            nvml: NvmlState::Uninitialized,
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
        } else {
            self.prev_cpu = None;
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

    #[cfg(not(windows))]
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
}
