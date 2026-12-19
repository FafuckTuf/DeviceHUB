#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod single_instance {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    const MUTEX_NAME: PCWSTR = w!("Local\\ASUSlightHub_SingleInstance_v1");
    const WINDOW_TITLE: PCWSTR = w!("ASUSlightHub — RGB & Peripheral Control");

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

    /// Acquires the process-wide single-instance mutex. If another instance is already
    /// running, attempts to show/restore/focus its main window and returns `None`.
    pub fn acquire_or_focus_existing() -> Option<SingleInstanceGuard> {
        // SAFETY: `lpmutexattributes` is `None` (default security descriptor), `binitialowner`
        // is `false`, and `MUTEX_NAME` is a valid static NUL-terminated UTF-16 string.
        let handle = match unsafe { CreateMutexW(None, false, MUTEX_NAME) } {
            Ok(h) => h,
            Err(_) => return Some(SingleInstanceGuard(HANDLE::default())),
        };

        // SAFETY: `GetLastError` immediately reads the calling thread's last-error code
        // produced by `CreateMutexW` before any intervening Win32 calls.
        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let guard = SingleInstanceGuard(handle);

        if already_exists {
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

        Some(guard)
    }
}

fn main() {
    #[cfg(windows)]
    let _instance_guard = match single_instance::acquire_or_focus_existing() {
        Some(guard) => guard,
        None => return,
    };

    asuslight_hub_lib::run()
}
