#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod single_instance {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    const MUTEX_NAME: PCWSTR = w!("Local\\DeviceHUB_SingleInstance_v1");
    const WINDOW_TITLE: PCWSTR = w!("DeviceHUB — RGB & Peripheral Control");
    const OTA_MUTEX_RETRY_COUNT: u32 = 50;
    const OTA_MUTEX_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(100);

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
        let after_ota = std::env::args().any(|a| a.eq_ignore_ascii_case("--after-ota"));
        match single_instance::acquire_or_focus_existing(after_ota) {
            Some(guard) => guard,
            None => return,
        }
    };

    device_hub_lib::run()
}
