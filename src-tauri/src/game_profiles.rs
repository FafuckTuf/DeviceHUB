//! Zero-CPU event-driven per-game auto-profiles engine.
//!
//! Provides rule sanitization/matching helpers, a deduplicated visible running
//! apps picker, and an event-driven `ForegroundWatcher` backed by Win32
//! `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` on a dedicated `GetMessageW` thread.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct GameProfileRule {
    pub id: String,
    pub name: String,
    pub exe_name: String, // e.g. "cs2.exe" (normalized lowercase basename)
    pub enabled: bool,
    pub keyboard_profile: Option<usize>, // 0, 1, or 2 (P1 / P2 / P3)
    pub monitor_brightness: Option<u8>,  // 0..=100 (DDC/CI)
    pub power_plan: Option<String>,      // "high_performance" | "balanced" | "power_saver"
    pub gamepad_emulation: Option<String>, // "x360" | "ds4" | "off"
    pub audio_output_id: Option<String>, // WASAPI endpoint id
}

impl Default for GameProfileRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            exe_name: String::new(),
            enabled: true,
            keyboard_profile: None,
            monitor_brightness: None,
            power_plan: None,
            gamepad_emulation: None,
            audio_output_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunningAppInfo {
    pub exe_name: String,
    pub window_title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveGameProfileEvent {
    pub active: bool,
    pub rule_id: Option<String>,
    pub rule_name: Option<String>,
    pub exe_name: Option<String>,
}

const MAX_RULE_NAME_CHARS: usize = 48;

/// Extracts a normalized lowercase executable basename ending in `.exe`.
/// Returns an empty string when `raw` does not contain a usable filename.
pub fn normalize_exe_name(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let basename = trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim();
    if basename.is_empty() {
        return String::new();
    }
    let lower = basename.to_lowercase();
    if lower == ".exe" {
        return String::new();
    }
    if lower.ends_with(".exe") {
        lower
    } else {
        format!("{lower}.exe")
    }
}

fn deterministic_rule_id(exe_name: &str, name: &str) -> String {
    // 64-bit FNV-1a hash: deterministic across runs and platforms, zero extra deps.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in exe_name
        .as_bytes()
        .iter()
        .chain(std::iter::once(&b'|'))
        .chain(name.to_lowercase().as_bytes())
    {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("gp-{hash:016x}")
}

fn normalize_power_plan(raw: Option<String>) -> Option<String> {
    let value = raw?.trim().to_ascii_lowercase();
    match value.as_str() {
        "high_performance" | "balanced" | "power_saver" | "ultimate" => Some(value),
        _ => None,
    }
}

fn normalize_gamepad_emulation(raw: Option<String>) -> Option<String> {
    let value = raw?.trim().to_ascii_lowercase();
    match value.as_str() {
        "x360" | "ds4" | "off" => Some(value),
        _ => None,
    }
}

/// Validates and normalizes a `GameProfileRule`.
///
/// - Rejects empty names or names longer than 48 characters.
/// - Normalizes and rejects empty executable names.
/// - Clamps `keyboard_profile` to `0..=2` and `monitor_brightness` to `0..=100`.
/// - Normalizes `power_plan` and `gamepad_emulation` (unknown/blank values become `None`).
/// - Generates a deterministic `id` when empty.
pub fn sanitize_game_profile_rule(mut rule: GameProfileRule) -> Result<GameProfileRule, String> {
    rule.name = rule.name.trim().to_string();
    if rule.name.is_empty() {
        return Err("Game profile rule name cannot be empty".to_string());
    }
    if rule.name.chars().count() > MAX_RULE_NAME_CHARS {
        return Err(format!(
            "Game profile rule name cannot exceed {MAX_RULE_NAME_CHARS} characters"
        ));
    }

    rule.exe_name = normalize_exe_name(&rule.exe_name);
    if rule.exe_name.is_empty() {
        return Err("Game profile executable name cannot be empty".to_string());
    }

    rule.keyboard_profile = rule.keyboard_profile.map(|idx| idx.min(2));
    rule.monitor_brightness = rule.monitor_brightness.map(|val| val.min(100));
    rule.power_plan = normalize_power_plan(rule.power_plan);
    rule.gamepad_emulation = normalize_gamepad_emulation(rule.gamepad_emulation);
    rule.audio_output_id = rule
        .audio_output_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    rule.id = rule.id.trim().to_string();
    if rule.id.is_empty() {
        rule.id = deterministic_rule_id(&rule.exe_name, &rule.name);
    }

    Ok(rule)
}

/// Returns the first enabled rule matching `exe_name` after normalization.
pub fn match_game_profile<'a>(
    rules: &'a [GameProfileRule],
    exe_name: &str,
) -> Option<&'a GameProfileRule> {
    let target = normalize_exe_name(exe_name);
    if target.is_empty() {
        return None;
    }
    rules
        .iter()
        .find(|rule| rule.enabled && normalize_exe_name(&rule.exe_name) == target)
}

/// Lists deduplicated visible top-level applications sorted alphabetically by `exe_name`,
/// excluding DeviceHUB itself and common Windows shell hosts.
pub fn list_running_apps() -> Vec<RunningAppInfo> {
    #[cfg(windows)]
    {
        win32_impl::list_running_apps()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Zero-CPU event-driven foreground application watcher.
///
/// Runs a Win32 `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` inside a dedicated
/// `GetMessageW` message loop thread and invokes the provided callback with the
/// normalized lowercase `.exe` basename whenever the foreground app changes.
pub struct ForegroundWatcher {
    #[cfg(windows)]
    thread_id: u32,
    #[cfg(windows)]
    join_handle: std::sync::Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl ForegroundWatcher {
    /// Starts the background foreground-window watcher thread.
    pub fn start(on_change: Arc<dyn Fn(String) + Send + Sync>) -> Result<Self, String> {
        #[cfg(windows)]
        {
            let (thread_id, handle) = win32_impl::start_watcher(on_change)?;
            Ok(Self {
                thread_id,
                join_handle: std::sync::Mutex::new(Some(handle)),
            })
        }
        #[cfg(not(windows))]
        {
            let _ = on_change;
            Err("Foreground watcher is only supported on Windows".to_string())
        }
    }

    /// Posts `WM_QUIT` to the watcher thread, unhooks the WinEvent hook, and joins cleanly.
    /// Safe to call more than once.
    pub fn shutdown(&self) {
        #[cfg(windows)]
        {
            win32_impl::post_quit(self.thread_id);
            let handle = self
                .join_handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(h) = handle {
                if let Err(err) = h.join() {
                    log::warn!("Foreground watcher thread panicked during shutdown: {err:?}");
                }
            }
        }
    }
}

#[cfg(windows)]
impl Drop for ForegroundWatcher {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(windows)]
mod win32_impl {
    use super::{normalize_exe_name, RunningAppInfo};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::{mpsc, Arc};
    use std::thread::{self, JoinHandle};
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM, WPARAM};
    use windows::Win32::System::Threading::{
        GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, EnumWindows, GetMessageW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, PeekMessageW, PostThreadMessageW,
        TranslateMessage, EVENT_SYSTEM_FOREGROUND, MSG, PM_NOREMOVE, WINEVENT_OUTOFCONTEXT,
        WINEVENT_SKIPOWNPROCESS, WM_QUIT,
    };

    const EXCLUDED_EXES: &[&str] = &[
        "devicehub.exe",
        "explorer.exe",
        "textinputhost.exe",
        "applicationframehost.exe",
        "shellexperiencehost.exe",
        "searchhost.exe",
        "startmenuexperiencehost.exe",
    ];

    struct ProcessHandleGuard(HANDLE);

    impl Drop for ProcessHandleGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` is an owned process handle opened by `OpenProcess`
                // and is closed exactly once when this guard is dropped.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    struct WinEventHookGuard(HWINEVENTHOOK);

    impl Drop for WinEventHookGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was installed on this exact thread by `SetWinEventHook`
                // and is unhooked exactly once before the watcher thread exits.
                unsafe {
                    let _ = UnhookWinEvent(self.0);
                }
            }
        }
    }

    struct WatcherState {
        callback: Arc<dyn Fn(String) + Send + Sync>,
        last_exe: String,
    }

    thread_local! {
        static WATCHER_STATE: RefCell<Option<WatcherState>> = const { RefCell::new(None) };
    }

    fn query_hwnd_exe_name(hwnd: HWND) -> Option<String> {
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        // SAFETY: `lpdwprocessid` points to the valid stack variable `pid`.
        let _thread_id = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == 0 {
            return None;
        }
        // SAFETY: Standard Win32 query handle open with minimal access rights.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let _guard = ProcessHandleGuard(handle);

        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` is a live writable UTF-16 buffer of length `len`, and `handle`
        // is a valid process handle kept alive by `_guard`.
        unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
        }
        .ok()?;

        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let exe = normalize_exe_name(&path);
        if exe.is_empty() {
            None
        } else {
            Some(exe)
        }
    }

    fn query_window_title(hwnd: HWND) -> String {
        // SAFETY: `GetWindowTextLengthW` only queries the length of `hwnd`'s caption.
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        // SAFETY: `buf` is a mutable slice passed directly to `GetWindowTextW`.
        let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
            .trim()
            .to_string()
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if lparam.0 == 0 {
            return BOOL(0);
        }
        // SAFETY: `lparam` is a pointer to the stack `BTreeMap<String, RunningAppInfo>`
        // owned by `list_running_apps`, which remains alive and exclusively borrowed
        // for the entire synchronous `EnumWindows` call.
        let apps = unsafe { &mut *(lparam.0 as *mut BTreeMap<String, RunningAppInfo>) };

        // SAFETY: `IsWindowVisible` safely accepts any `HWND` during enumeration.
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return BOOL(1);
        }

        let title = query_window_title(hwnd);
        if title.is_empty() {
            return BOOL(1);
        }

        let Some(exe_name) = query_hwnd_exe_name(hwnd) else {
            return BOOL(1);
        };
        if EXCLUDED_EXES.contains(&exe_name.as_str()) {
            return BOOL(1);
        }

        apps.entry(exe_name.clone()).or_insert(RunningAppInfo {
            exe_name,
            window_title: title,
        });

        BOOL(1)
    }

    pub fn list_running_apps() -> Vec<RunningAppInfo> {
        let mut apps: BTreeMap<String, RunningAppInfo> = BTreeMap::new();
        let lparam = LPARAM((&mut apps as *mut BTreeMap<String, RunningAppInfo>) as isize);
        // SAFETY: `apps` lives on the stack until synchronous `EnumWindows` returns,
        // and `enum_windows_proc` matches `WNDENUMPROC`.
        if let Err(err) = unsafe { EnumWindows(Some(enum_windows_proc), lparam) } {
            log::warn!("EnumWindows failed while listing running apps: {err}");
        }
        apps.into_values().collect()
    }

    unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _id_event_thread: u32,
        _event_time: u32,
    ) {
        if event != EVENT_SYSTEM_FOREGROUND {
            return;
        }
        let Some(exe_name) = query_hwnd_exe_name(hwnd) else {
            return;
        };

        let maybe_cb = WATCHER_STATE.with(|slot| {
            let mut borrow = slot.borrow_mut();
            let state = borrow.as_mut()?;
            if state.last_exe == exe_name {
                return None;
            }
            state.last_exe = exe_name.clone();
            Some(Arc::clone(&state.callback))
        });

        if let Some(callback) = maybe_cb {
            // Never allow a Rust panic to unwind across the `extern "system"` callback boundary.
            if catch_unwind(AssertUnwindSafe(|| callback(exe_name))).is_err() {
                log::warn!("Foreground watcher callback panicked");
            }
        }
    }

    pub fn start_watcher(
        on_change: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Result<(u32, JoinHandle<()>), String> {
        let (tx, rx) = mpsc::sync_channel::<Result<u32, String>>(1);
        let handle = thread::Builder::new()
            .name("devicehub-game-profile-watcher".to_string())
            .spawn(move || {
                // Ensure the thread message queue exists before advertising `thread_id`,
                // so an immediate `PostThreadMessageW(..., WM_QUIT, ...)` cannot race.
                let mut msg = MSG::default();
                // SAFETY: `msg` is a valid stack `MSG` struct. `PM_NOREMOVE` forces
                // Windows to initialize this thread's message queue without blocking.
                let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };

                // SAFETY: `GetCurrentThreadId` has no preconditions.
                let thread_id = unsafe { GetCurrentThreadId() };

                WATCHER_STATE.with(|slot| {
                    *slot.borrow_mut() = Some(WatcherState {
                        callback: on_change,
                        last_exe: String::new(),
                    });
                });

                // SAFETY: `WINEVENT_OUTOFCONTEXT` requires no DLL module (`None`), and
                // `win_event_proc` is a valid `WINEVENTPROC` dispatched via this thread's
                // message loop.
                let hook = unsafe {
                    SetWinEventHook(
                        EVENT_SYSTEM_FOREGROUND,
                        EVENT_SYSTEM_FOREGROUND,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    )
                };

                if hook.is_invalid() {
                    WATCHER_STATE.with(|slot| {
                        *slot.borrow_mut() = None;
                    });
                    let _ = tx.send(Err(
                        "SetWinEventHook(EVENT_SYSTEM_FOREGROUND) failed".to_string()
                    ));
                    return;
                }

                let _hook_guard = WinEventHookGuard(hook);
                let _ = tx.send(Ok(thread_id));

                loop {
                    // SAFETY: `msg` is a valid writable stack `MSG` struct; passing `None`
                    // retrieves thread messages (including `WM_QUIT`) with zero CPU idle usage.
                    let ret = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                    if ret.0 <= 0 {
                        break;
                    }
                    // SAFETY: `msg` was just populated by a successful `GetMessageW` call.
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        let _ = DispatchMessageW(&msg);
                    }
                }

                WATCHER_STATE.with(|slot| {
                    *slot.borrow_mut() = None;
                });
            })
            .map_err(|e| format!("Failed to spawn foreground watcher thread: {e}"))?;

        match rx.recv() {
            Ok(Ok(thread_id)) => Ok((thread_id, handle)),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("Foreground watcher thread exited before initializing".to_string())
            }
        }
    }

    pub fn post_quit(thread_id: u32) {
        if thread_id == 0 {
            return;
        }
        // SAFETY: `PostThreadMessageW` safely returns an error if the target thread
        // has already exited.
        let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_exe_name_handles_paths_quotes_case_and_suffix() {
        assert_eq!(
            normalize_exe_name(r#" "C:\Program Files\Steam\CS2.EXE" "#),
            "cs2.exe"
        );
        assert_eq!(normalize_exe_name("/games/bin/Doom"), "doom.exe");
        assert_eq!(normalize_exe_name("valorant.exe"), "valorant.exe");
        assert_eq!(normalize_exe_name("   "), "");
        assert_eq!(normalize_exe_name(r"C:\folder\"), "");
        assert_eq!(normalize_exe_name(".exe"), "");
        assert_eq!(normalize_exe_name("'.exe'"), "");
    }

    #[test]
    fn sanitize_rule_validates_clamps_normalizes_and_generates_id() {
        let raw = GameProfileRule {
            id: "  ".to_string(),
            name: "  Counter-Strike 2  ".to_string(),
            exe_name: r"C:\Steam\CS2".to_string(),
            enabled: true,
            keyboard_profile: Some(9),
            monitor_brightness: Some(150),
            power_plan: Some("  HIGH_PERFORMANCE ".to_string()),
            gamepad_emulation: Some(" DS4 ".to_string()),
            audio_output_id: Some("  {0.0.0.00000000}.{abc}  ".to_string()),
        };

        let sanitized = sanitize_game_profile_rule(raw.clone()).expect("rule should be valid");
        assert_eq!(sanitized.name, "Counter-Strike 2");
        assert_eq!(sanitized.exe_name, "cs2.exe");
        assert_eq!(sanitized.keyboard_profile, Some(2));
        assert_eq!(sanitized.monitor_brightness, Some(100));
        assert_eq!(sanitized.power_plan.as_deref(), Some("high_performance"));
        assert_eq!(sanitized.gamepad_emulation.as_deref(), Some("ds4"));
        assert_eq!(
            sanitized.audio_output_id.as_deref(),
            Some("{0.0.0.00000000}.{abc}")
        );
        assert!(sanitized.id.starts_with("gp-"));

        // Deterministic id check
        let sanitized_again = sanitize_game_profile_rule(raw).expect("rule should be valid");
        assert_eq!(sanitized.id, sanitized_again.id);
    }

    #[test]
    fn sanitize_rule_rejects_invalid_name_or_exe_and_clears_unknown_enums() {
        let empty_name = GameProfileRule {
            name: "   ".to_string(),
            exe_name: "cs2.exe".to_string(),
            ..Default::default()
        };
        assert!(sanitize_game_profile_rule(empty_name).is_err());

        let long_name = GameProfileRule {
            name: "a".repeat(MAX_RULE_NAME_CHARS + 1),
            exe_name: "cs2.exe".to_string(),
            ..Default::default()
        };
        assert!(sanitize_game_profile_rule(long_name).is_err());

        let empty_exe = GameProfileRule {
            name: "Valid".to_string(),
            exe_name: r"   \\  ".to_string(),
            ..Default::default()
        };
        assert!(sanitize_game_profile_rule(empty_exe).is_err());

        let unknown_enums = GameProfileRule {
            id: "custom-id".to_string(),
            name: "Valid".to_string(),
            exe_name: "game.exe".to_string(),
            power_plan: Some("nuclear".to_string()),
            gamepad_emulation: Some("nes".to_string()),
            audio_output_id: Some("   ".to_string()),
            ..Default::default()
        };
        let sanitized = sanitize_game_profile_rule(unknown_enums).expect("should succeed");
        assert_eq!(sanitized.id, "custom-id");
        assert_eq!(sanitized.power_plan, None);
        assert_eq!(sanitized.gamepad_emulation, None);
        assert_eq!(sanitized.audio_output_id, None);
    }

    #[test]
    fn match_game_profile_skips_disabled_and_matches_normalized() {
        let rules = vec![
            GameProfileRule {
                id: "1".to_string(),
                name: "Disabled CS2".to_string(),
                exe_name: "cs2.exe".to_string(),
                enabled: false,
                ..Default::default()
            },
            GameProfileRule {
                id: "2".to_string(),
                name: "Enabled CS2".to_string(),
                exe_name: r"C:\Games\CS2.EXE".to_string(),
                enabled: true,
                ..Default::default()
            },
            GameProfileRule {
                id: "3".to_string(),
                name: "Second CS2".to_string(),
                exe_name: "cs2.exe".to_string(),
                enabled: true,
                ..Default::default()
            },
        ];

        let matched = match_game_profile(&rules, "CS2").expect("should match enabled rule");
        assert_eq!(matched.id, "2");
        assert!(match_game_profile(&rules, "notepad.exe").is_none());
        assert!(match_game_profile(&rules, "   ").is_none());
    }

    #[test]
    fn game_profile_rule_serde_defaults() {
        let rule: GameProfileRule =
            serde_json::from_str(r#"{"name":"Elden Ring","exe_name":"eldenring.exe"}"#)
                .expect("minimal JSON should deserialize using defaults");
        assert_eq!(rule.id, "");
        assert_eq!(rule.name, "Elden Ring");
        assert_eq!(rule.exe_name, "eldenring.exe");
        assert!(rule.enabled);
        assert_eq!(rule.keyboard_profile, None);
        assert_eq!(rule.monitor_brightness, None);
        assert_eq!(rule.power_plan, None);
        assert_eq!(rule.gamepad_emulation, None);
        assert_eq!(rule.audio_output_id, None);

        let empty: GameProfileRule =
            serde_json::from_str("{}").expect("empty object should deserialize");
        assert_eq!(empty, GameProfileRule::default());
    }
}
