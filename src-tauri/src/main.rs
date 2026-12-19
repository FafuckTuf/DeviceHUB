#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
fn parse_wait_pid<I, S>(args: I) -> Option<u32>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let self_pid = std::process::id();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if arg.as_ref().eq_ignore_ascii_case("--wait-pid") {
            if let Some(val) = iter.next() {
                if let Ok(pid) = val.as_ref().trim().parse::<u32>() {
                    if pid != 0 && pid != self_pid {
                        return Some(pid);
                    }
                }
            }
        }
    }
    None
}

#[cfg(windows)]
mod single_instance {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows::Win32::System::Threading::{
        CreateMutexW, OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    const MUTEX_NAME: PCWSTR = w!("Local\\DeviceHUB_SingleInstance_v1");
    const WINDOW_TITLE: PCWSTR = w!("DeviceHUB — RGB & Peripheral Control");
    const OTA_MUTEX_RETRY_COUNT: u32 = 50;
    const OTA_MUTEX_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(100);
    pub const OTA_WAIT_PID_TIMEOUT_MS: u32 = 10_000;

    pub struct SingleInstanceGuard(HANDLE);

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` is an owned mutex handle returned by `CreateMutexW`
                // and is closed exactly once when `SingleInstanceGuard` is dropped.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    struct ProcessHandleGuard(HANDLE);

    impl Drop for ProcessHandleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` is an owned process handle returned by `OpenProcess`
                // and is closed exactly once when `ProcessHandleGuard` is dropped.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    /// Waits up to `timeout_ms` for the outgoing process `pid` to exit before continuing startup.
    /// Returns silently if `pid` is invalid, equals self, has already exited, or cannot be opened.
    pub fn wait_for_process_exit(pid: u32, timeout_ms: u32) {
        if pid == 0 || pid == std::process::id() {
            return;
        }

        // SAFETY: `OpenProcess` takes only scalar parameters and returns an owned handle on
        // success, which is immediately wrapped in `ProcessHandleGuard` for closing on drop.
        let handle = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
            Ok(h) if !h.is_invalid() => h,
            _ => return,
        };
        let guard = ProcessHandleGuard(handle);

        // SAFETY: `guard.0` is a valid, open process handle with `PROCESS_SYNCHRONIZE` access.
        unsafe {
            let _ = WaitForSingleObject(guard.0, timeout_ms);
        }
    }

    /// Acquires the process-wide single-instance mutex. When `after_ota` is true, retries
    /// up to 50 times (5s max) waiting for the outgoing pre-update process to release the mutex.
    /// If another instance remains active, restores/focuses its main window and returns `None`.
    pub fn acquire_or_focus_existing(after_ota: bool) -> Option<SingleInstanceGuard> {
        let max_attempts = if after_ota { OTA_MUTEX_RETRY_COUNT } else { 1 };

        for attempt in 0..max_attempts {
            // SAFETY: `lpmutexattributes` is `None` (default security descriptor), `binitialowner`
            // is `false`, and `MUTEX_NAME` is a valid static NUL-terminated UTF-16 string.
            let handle = match unsafe { CreateMutexW(None, false, MUTEX_NAME) } {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("CreateMutexW failed unexpectedly: {e}");
                    log::warn!("CreateMutexW failed unexpectedly: {e}");
                    return Some(SingleInstanceGuard(HANDLE::default()));
                }
            };

            // SAFETY: `GetLastError` immediately reads the calling thread's last-error code
            // produced by `CreateMutexW` before any intervening Win32 calls.
            let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            let guard = SingleInstanceGuard(handle);

            if !already_exists {
                return Some(guard);
            }

            // Close the duplicate handle before sleeping/retrying or focusing the existing window.
            drop(guard);

            if attempt + 1 < max_attempts {
                std::thread::sleep(OTA_MUTEX_RETRY_DELAY);
                continue;
            }

            // SAFETY: `lpclassname` is null (match any class) and `WINDOW_TITLE` is a valid
            // static NUL-terminated UTF-16 string.
            if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR::null(), WINDOW_TITLE) } {
                if !hwnd.is_invalid() {
                    // SAFETY: `hwnd` is a valid non-null window handle returned by `FindWindowW`.
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
            }
            return None;
        }

        None
    }
}

fn main() {
    #[cfg(windows)]
    let _instance_guard = {
        let args: Vec<String> = std::env::args().collect();
        if let Some(wait_pid) = parse_wait_pid(&args) {
            single_instance::wait_for_process_exit(
                wait_pid,
                single_instance::OTA_WAIT_PID_TIMEOUT_MS,
            );
        }
        let after_ota = args.iter().any(|a| a.eq_ignore_ascii_case("--after-ota"));
        match single_instance::acquire_or_focus_existing(after_ota) {
            Some(guard) => guard,
            None => return,
        }
    };

    device_hub_lib::run()
}

#[cfg(test)]
mod tests {
    use super::parse_wait_pid;

    #[test]
    fn parse_wait_pid_extracts_valid_other_pid() {
        let other_pid = std::process::id().wrapping_add(1).max(1);
        let other_str = other_pid.to_string();
        assert_eq!(
            parse_wait_pid(["DeviceHUB.exe", "--after-ota", "--wait-pid", &other_str]),
            Some(other_pid)
        );
        assert_eq!(
            parse_wait_pid(["DeviceHUB.exe", "--WAIT-PID", &other_str]),
            Some(other_pid)
        );
    }

    #[test]
    fn parse_wait_pid_ignores_zero_self_and_invalid_values() {
        let self_str = std::process::id().to_string();
        assert_eq!(parse_wait_pid(["DeviceHUB.exe"]), None);
        assert_eq!(parse_wait_pid(["DeviceHUB.exe", "--wait-pid"]), None);
        assert_eq!(parse_wait_pid(["DeviceHUB.exe", "--wait-pid", "0"]), None);
        assert_eq!(
            parse_wait_pid(["DeviceHUB.exe", "--wait-pid", &self_str]),
            None
        );
        assert_eq!(
            parse_wait_pid(["DeviceHUB.exe", "--wait-pid", "not-a-pid"]),
            None
        );
    }
}
