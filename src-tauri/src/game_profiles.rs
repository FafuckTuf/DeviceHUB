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

/// Compares two executable/process names case-insensitively after taking the
/// basename and stripping any trailing `.exe` extension on either side.
/// Lets a rule written as `"cs2.exe"` or `"cs2"` match Linux `"cs2"` and Windows `"cs2.exe"`.
pub fn exe_names_match(rule_exe: &str, running_proc: &str) -> bool {
    let strip_exe = |raw: &str| -> String {
        let norm = normalize_exe_name(raw);
        norm.strip_suffix(".exe").unwrap_or(&norm).to_string()
    };
    let a = strip_exe(rule_exe);
    let b = strip_exe(running_proc);
    !a.is_empty() && a == b
}

/// Returns the first enabled rule matching `exe_name` after cross-platform normalization.
pub fn match_game_profile<'a>(
    rules: &'a [GameProfileRule],
    exe_name: &str,
) -> Option<&'a GameProfileRule> {
    if normalize_exe_name(exe_name).is_empty() {
        return None;
    }
    rules
        .iter()
        .find(|rule| rule.enabled && exe_names_match(&rule.exe_name, exe_name))
}

/// Lists deduplicated visible top-level applications sorted alphabetically by `exe_name`,
/// excluding DeviceHUB itself and common desktop shell hosts.
pub fn list_running_apps() -> Vec<RunningAppInfo> {
    #[cfg(windows)]
    {
        win32_impl::list_running_apps()
    }
    #[cfg(target_os = "linux")]
    {
        linux_impl::list_running_apps()
    }
    #[cfg(target_os = "macos")]
    {
        macos_impl::list_running_apps()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Vec::new()
    }
}

/// Zero/near-zero CPU foreground application watcher.
///
/// On Windows, uses `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` on a dedicated
/// `GetMessageW` message loop thread. On Linux, polls the active X11 window every
/// 1.5s using a `Condvar` wait so shutdown is immediate and idle CPU stays ~0%.
pub struct ForegroundWatcher {
    #[cfg(windows)]
    thread_id: u32,
    #[cfg(windows)]
    join_handle: std::sync::Mutex<Option<std::thread::JoinHandle<()>>>,
    #[cfg(target_os = "linux")]
    stop: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    #[cfg(target_os = "linux")]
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
        #[cfg(target_os = "linux")]
        {
            let (stop, handle) = linux_impl::start_watcher(on_change)?;
            Ok(Self {
                stop,
                join_handle: std::sync::Mutex::new(Some(handle)),
            })
        }
        #[cfg(target_os = "macos")]
        {
            let _ = on_change;
            Ok(Self {})
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            let _ = on_change;
            Err("Foreground watcher is not supported on this platform".to_string())
        }
    }

    /// Stops the watcher thread and joins cleanly. Safe to call more than once.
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
        #[cfg(target_os = "linux")]
        {
            let (lock, cvar) = &*self.stop;
            {
                let mut stopped = lock.lock().unwrap_or_else(|e| e.into_inner());
                *stopped = true;
            }
            cvar.notify_all();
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

#[cfg(any(windows, target_os = "linux"))]
impl Drop for ForegroundWatcher {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(any(target_os = "linux", test))]
fn is_linux_excluded_process(comm: &str) -> bool {
    matches!(
        comm.trim().to_ascii_lowercase().as_str(),
        "" | "devicehub"
            | "device-hub"
            | "gnome-shell"
            | "plasmashell"
            | "xfce4-panel"
            | "kwin_x11"
            | "kwin_wayland"
            | "xwayland"
            | "mutter"
            | "systemd"
            | "dbus-daemon"
            | "pulseaudio"
            | "pipewire"
            | "wireplumber"
    )
}

#[cfg(any(target_os = "linux", test))]
fn parse_wmctrl_lp(output: &str) -> Vec<(u32, String)> {
    let mut rows = Vec::new();
    for line in output.lines() {
        let mut iter = line.split_whitespace();
        let Some(_win_id) = iter.next() else {
            continue;
        };
        let Some(_desktop) = iter.next() else {
            continue;
        };
        let Some(pid_str) = iter.next() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        if pid == 0 {
            continue;
        }
        let Some(_host) = iter.next() else {
            continue;
        };
        // Advance past the 4th whitespace-delimited column so titles containing spaces
        // or text matching the host/pid are preserved intact.
        let mut pos = 0usize;
        let mut ok = true;
        for _ in 0..4 {
            let Some(non_ws) = line[pos..].find(|c: char| !c.is_whitespace()) else {
                ok = false;
                break;
            };
            pos += non_ws;
            let Some(tok_len) = line[pos..].find(char::is_whitespace) else {
                ok = false;
                break;
            };
            pos += tok_len;
        }
        if !ok {
            continue;
        }
        let title = line[pos..].trim().to_string();
        if !title.is_empty() {
            rows.push((pid, title));
        }
    }
    rows
}

#[cfg(any(target_os = "linux", test))]
fn parse_xprop_window_id(output: &str) -> Option<String> {
    let id = output.rsplit('#').next()?.trim();
    if id.is_empty() || id == "0x0" || !id.starts_with("0x") {
        None
    } else {
        Some(id.to_string())
    }
}

#[cfg(any(target_os = "linux", test))]
fn parse_xprop_client_list(output: &str) -> Vec<String> {
    let Some(rest) = output.split_once('#').map(|(_, r)| r) else {
        return Vec::new();
    };
    rest.split(',')
        .map(|s| s.trim())
        .filter(|s| s.starts_with("0x") && *s != "0x0")
        .map(|s| s.to_string())
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn parse_xprop_pid(output: &str) -> Option<u32> {
    let val = output.split_once('=')?.1.trim();
    let pid = val.parse::<u32>().ok()?;
    if pid == 0 {
        None
    } else {
        Some(pid)
    }
}

#[cfg(any(target_os = "linux", test))]
fn parse_xprop_wm_name(output: &str) -> Option<String> {
    let raw = output.split_once('=')?.1.trim();
    let unquoted = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(raw)
        .trim();
    if unquoted.is_empty() {
        None
    } else {
        Some(unquoted.to_string())
    }
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{
        is_linux_excluded_process, parse_wmctrl_lp, parse_xprop_client_list, parse_xprop_pid,
        parse_xprop_window_id, parse_xprop_wm_name, RunningAppInfo,
    };
    use std::collections::BTreeMap;
    use std::fs;
    use std::os::unix::fs::MetadataExt;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::process::Command;
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    const POLL_INTERVAL: Duration = Duration::from_millis(1500);

    fn read_proc_comm(pid: u32) -> Option<String> {
        let comm = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
        let trimmed = comm.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    fn run_cmd(bin: &str, args: &[&str]) -> Option<String> {
        let out = Command::new(bin).args(args).output().ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn query_active_process_name() -> Option<String> {
        if let Some(root_out) = run_cmd("xprop", &["-root", "_NET_ACTIVE_WINDOW"]) {
            if let Some(win_id) = parse_xprop_window_id(&root_out) {
                if let Some(pid_out) = run_cmd("xprop", &["-id", &win_id, "_NET_WM_PID"]) {
                    if let Some(pid) = parse_xprop_pid(&pid_out) {
                        if let Some(comm) = read_proc_comm(pid) {
                            return Some(comm);
                        }
                    }
                }
            }
        }
        if let Some(pid_out) = run_cmd("xdotool", &["getactivewindow", "getwindowpid"]) {
            if let Ok(pid) = pid_out.trim().parse::<u32>() {
                if pid > 0 {
                    return read_proc_comm(pid);
                }
            }
        }
        None
    }

    pub fn list_running_apps() -> Vec<RunningAppInfo> {
        let mut apps: BTreeMap<String, RunningAppInfo> = BTreeMap::new();

        if let Some(wmctrl_out) = run_cmd("wmctrl", &["-lp"]) {
            for (pid, title) in parse_wmctrl_lp(&wmctrl_out) {
                let Some(comm) = read_proc_comm(pid) else {
                    continue;
                };
                if is_linux_excluded_process(&comm) {
                    continue;
                }
                let key = comm.to_lowercase();
                apps.entry(key).or_insert(RunningAppInfo {
                    exe_name: comm,
                    window_title: title,
                });
            }
            if !apps.is_empty() {
                return apps.into_values().collect();
            }
        }

        if let Some(client_out) = run_cmd("xprop", &["-root", "_NET_CLIENT_LIST"]) {
            for win_id in parse_xprop_client_list(&client_out) {
                let Some(pid) = run_cmd("xprop", &["-id", &win_id, "_NET_WM_PID"])
                    .and_then(|s| parse_xprop_pid(&s))
                else {
                    continue;
                };
                let Some(comm) = read_proc_comm(pid) else {
                    continue;
                };
                if is_linux_excluded_process(&comm) {
                    continue;
                }
                let title = run_cmd("xprop", &["-id", &win_id, "_NET_WM_NAME"])
                    .and_then(|s| parse_xprop_wm_name(&s))
                    .or_else(|| {
                        run_cmd("xprop", &["-id", &win_id, "WM_NAME"])
                            .and_then(|s| parse_xprop_wm_name(&s))
                    })
                    .unwrap_or_else(|| comm.clone());
                let key = comm.to_lowercase();
                apps.entry(key).or_insert(RunningAppInfo {
                    exe_name: comm,
                    window_title: title,
                });
            }
            if !apps.is_empty() {
                return apps.into_values().collect();
            }
        }

        // Last-resort fallback when running on pure Wayland without X11 tools.
        let own_uid = fs::metadata("/proc/self").ok().map(|m| m.uid());
        if let Ok(entries) = fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let file_name = entry.file_name();
                let Ok(pid) = file_name.to_string_lossy().parse::<u32>() else {
                    continue;
                };
                if let Some(uid) = own_uid {
                    let entry_uid = fs::metadata(entry.path()).ok().map(|m| m.uid());
                    if entry_uid != Some(uid) {
                        continue;
                    }
                }
                let Some(comm) = read_proc_comm(pid) else {
                    continue;
                };
                if is_linux_excluded_process(&comm) {
                    continue;
                }
                let key = comm.to_lowercase();
                apps.entry(key).or_insert(RunningAppInfo {
                    window_title: comm.clone(),
                    exe_name: comm,
                });
            }
        }

        apps.into_values().collect()
    }

    pub type StopSignal = Arc<(Mutex<bool>, Condvar)>;

    pub fn start_watcher(
        on_change: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Result<(StopSignal, JoinHandle<()>), String> {
        let stop = Arc::new((Mutex::new(false), Condvar::new()));
        let stop_thread = Arc::clone(&stop);

        let handle = thread::Builder::new()
            .name("devicehub-game-profile-watcher".to_string())
            .spawn(move || {
                let mut last_proc = String::new();
                loop {
                    if let Some(proc_name) = query_active_process_name() {
                        if !proc_name.eq_ignore_ascii_case(&last_proc) {
                            last_proc = proc_name.clone();
                            if catch_unwind(AssertUnwindSafe(|| on_change(proc_name))).is_err() {
                                log::warn!("Foreground watcher callback panicked");
                            }
                        }
                    }

                    let (lock, cvar) = &*stop_thread;
                    let stopped = lock.lock().unwrap_or_else(|e| e.into_inner());
                    if *stopped {
                        break;
                    }
                    let (stopped, _) = cvar
                        .wait_timeout(stopped, POLL_INTERVAL)
                        .unwrap_or_else(|e| e.into_inner());
                    if *stopped {
                        break;
                    }
                }
            })
            .map_err(|e| format!("Failed to spawn foreground watcher thread: {e}"))?;

        Ok((stop, handle))
    }
}

#[cfg(any(target_os = "macos", test))]
fn parse_macos_app_list(output: &str) -> Vec<RunningAppInfo> {
    let mut apps: std::collections::BTreeMap<String, RunningAppInfo> =
        std::collections::BTreeMap::new();
    for part in output.split([',', '\n']) {
        let name = part.trim();
        let lower = name.to_ascii_lowercase();
        if name.is_empty() || lower == "devicehub" || lower == "finder" {
            continue;
        }
        apps.entry(lower).or_insert(RunningAppInfo {
            exe_name: name.to_string(),
            window_title: name.to_string(),
        });
    }
    apps.into_values().collect()
}

#[cfg(target_os = "macos")]
mod macos_impl {
    use super::{parse_macos_app_list, RunningAppInfo};
    use std::process::Command;

    pub fn list_running_apps() -> Vec<RunningAppInfo> {
        let Ok(output) = Command::new("osascript")
            .args([
                "-e",
                "tell application \"System Events\" to get name of every application process whose background only is false",
            ])
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        let text = String::from_utf8_lossy(&output.stdout);
        parse_macos_app_list(&text)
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

    #[test]
    fn exe_names_match_cross_platform() {
        assert!(exe_names_match("cs2.exe", "cs2"));
        assert!(exe_names_match("CS2", "cs2.exe"));
        assert!(exe_names_match(r"C:\Steam\cs2.exe", "/opt/steam/CS2"));
        assert!(!exe_names_match("cs2.exe", "dota2"));
        assert!(!exe_names_match(".exe", ""));
        assert!(!exe_names_match("   ", "cs2"));
    }

    #[test]
    fn parses_linux_wmctrl_and_xprop_outputs() {
        let wmctrl = "\
0x03a00003  0 12345  myhost Mozilla Firefox
0x04b00007  0 0      N/A Desktop
0x05c00009  1 67890  myhost Counter-Strike 2
";
        let rows = parse_wmctrl_lp(wmctrl);
        assert_eq!(
            rows,
            vec![
                (12345, "Mozilla Firefox".to_string()),
                (67890, "Counter-Strike 2".to_string()),
            ]
        );

        assert_eq!(
            parse_xprop_window_id("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x3a00003\n"),
            Some("0x3a00003".to_string())
        );
        assert_eq!(
            parse_xprop_window_id("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x0\n"),
            None
        );
        assert_eq!(
            parse_xprop_client_list(
                "_NET_CLIENT_LIST(WINDOW): window id # 0x0, 0x2000003, 0x3a00003\n"
            ),
            vec!["0x2000003".to_string(), "0x3a00003".to_string()]
        );
        assert_eq!(
            parse_xprop_pid("_NET_WM_PID(CARDINAL) = 12345\n"),
            Some(12345)
        );
        assert_eq!(parse_xprop_pid("_NET_WM_PID(CARDINAL) = 0\n"), None);
        assert_eq!(
            parse_xprop_wm_name("_NET_WM_NAME(UTF8_STRING) = \"Counter-Strike 2\"\n"),
            Some("Counter-Strike 2".to_string())
        );
        assert!(is_linux_excluded_process("gnome-shell"));
        assert!(is_linux_excluded_process("DeviceHUB"));
        assert!(!is_linux_excluded_process("cs2"));
    }

    #[test]
    fn parses_macos_visible_apps_list() {
        let apps = parse_macos_app_list("Finder, Safari, DeviceHUB, Discord, safari\n");
        assert_eq!(
            apps,
            vec![
                RunningAppInfo {
                    exe_name: "Discord".to_string(),
                    window_title: "Discord".to_string(),
                },
                RunningAppInfo {
                    exe_name: "Safari".to_string(),
                    window_title: "Safari".to_string(),
                },
            ]
        );
    }
}
