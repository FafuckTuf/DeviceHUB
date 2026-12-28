//! High-precision mouse polling rate tester (up to 8000 Hz) and double-click detector.
//!
//! Uses a lazy Win32 message-only window (`HWND_MESSAGE`) registered for Raw Input
//! mouse packets (`RIDEV_INPUTSINK`) only while the user explicitly enables the tester.
//! When disabled or shut down, the worker thread unregisters Raw Input and exits so
//! idle CPU usage is 0%. Never installs keyboard hooks (`WH_KEYBOARD_LL`).

use serde::Serialize;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const BUTTON_NAMES: [&str; 5] = ["left", "right", "middle", "x1", "x2"];
const DEFAULT_DOUBLE_CLICK_THRESHOLD_MS: u32 = 80;
const MIN_DOUBLE_CLICK_THRESHOLD_MS: u32 = 20;
const MAX_DOUBLE_CLICK_THRESHOLD_MS: u32 = 150;

const MOVE_WINDOW: Duration = Duration::from_millis(250);
const CURRENT_HZ_WINDOW: Duration = Duration::from_millis(50);
const MIN_PEAK_SAMPLES: usize = 4;
const MAX_VALID_HZ: f64 = 10_000.0;
/// Minimum valid delta between move packets (100 µs => 10_000 Hz ceiling).
const MIN_VALID_DT_NS: u128 = 100_000;

/// Per-button click counter and double-click chatter statistics.
#[derive(Debug, Clone, Serialize, Default)]
pub struct ButtonDoubleClickStats {
    pub button: String,
    pub clicks: u32,
    pub double_clicks: u32,
    pub last_interval_ms: Option<f64>,
    pub min_interval_ms: Option<f64>,
}

/// Immutable snapshot emitted to the UI while the mouse tester is active.
#[derive(Debug, Clone, Serialize, Default)]
pub struct MouseTesterSnapshot {
    pub active: bool,
    pub current_hz: u32,
    pub peak_hz: u32,
    pub avg_hz: u32,
    pub sample_count: u64,
    pub double_click_threshold_ms: u32,
    pub buttons: Vec<ButtonDoubleClickStats>,
    pub double_click_detected: bool,
}

/// Pure, unit-testable state machine for polling rate and double-click detection.
#[derive(Debug, Clone)]
pub struct MouseTesterState {
    active: bool,
    move_times: VecDeque<Instant>,
    peak_hz: u32,
    sample_count: u64,
    double_click_threshold_ms: u32,
    buttons: [ButtonDoubleClickStats; 5],
    last_button_down: [Option<Instant>; 5],
    double_click_detected: bool,
}

impl Default for MouseTesterState {
    fn default() -> Self {
        Self::new()
    }
}

impl MouseTesterState {
    /// Creates a new idle tester state with the default 80 ms double-click threshold.
    pub fn new() -> Self {
        let buttons = BUTTON_NAMES.map(|name| ButtonDoubleClickStats {
            button: name.to_string(),
            clicks: 0,
            double_clicks: 0,
            last_interval_ms: None,
            min_interval_ms: None,
        });
        Self {
            active: false,
            move_times: VecDeque::with_capacity(2048),
            peak_hz: 0,
            sample_count: 0,
            double_click_threshold_ms: DEFAULT_DOUBLE_CLICK_THRESHOLD_MS,
            buttons,
            last_button_down: [None; 5],
            double_click_detected: false,
        }
    }

    /// Marks the tester active or inactive without resetting captured statistics.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Records a mouse move timestamp, ignoring duplicate zero-delta samples and >10 kHz outliers.
    pub fn record_move(&mut self, now: Instant) {
        if let Some(&prev) = self.move_times.back() {
            let Some(dt) = now.checked_duration_since(prev) else {
                return;
            };
            let dt_ns = dt.as_nanos();
            if dt_ns == 0 || dt_ns < MIN_VALID_DT_NS {
                return;
            }
        }

        self.prune_moves(now);
        self.move_times.push_back(now);
        self.sample_count = self.sample_count.saturating_add(1);

        // Require at least MIN_PEAK_SAMPLES in the recent sub-window so a single
        // coalesced packet pair cannot spike peak_hz.
        let recent_hz =
            compute_rate_in_window(&self.move_times, now, CURRENT_HZ_WINDOW, MIN_PEAK_SAMPLES);
        if recent_hz > self.peak_hz {
            self.peak_hz = recent_hz;
        }
    }

    /// Records a button-down event (`0=left`, `1=right`, `2=middle`, `3=x1`, `4=x2`).
    pub fn record_button_down(&mut self, button_idx: usize, now: Instant) {
        let Some(stat) = self.buttons.get_mut(button_idx) else {
            return;
        };

        stat.clicks = stat.clicks.saturating_add(1);

        if let Some(prev) = self.last_button_down[button_idx] {
            if let Some(dt) = now.checked_duration_since(prev) {
                let interval_ms = dt.as_secs_f64() * 1000.0;
                stat.last_interval_ms = Some(interval_ms);
                stat.min_interval_ms = Some(match stat.min_interval_ms {
                    Some(min) => min.min(interval_ms),
                    None => interval_ms,
                });
                if interval_ms < f64::from(self.double_click_threshold_ms) {
                    stat.double_clicks = stat.double_clicks.saturating_add(1);
                    self.double_click_detected = true;
                }
            }
        }

        self.last_button_down[button_idx] = Some(now);
    }

    /// Clears all recorded move samples, peak rate, and button click statistics.
    /// Preserves the configured double-click threshold and active state.
    pub fn reset(&mut self) {
        self.move_times.clear();
        self.peak_hz = 0;
        self.sample_count = 0;
        self.last_button_down = [None; 5];
        self.double_click_detected = false;
        for (stat, name) in self.buttons.iter_mut().zip(BUTTON_NAMES.iter()) {
            stat.button.clear();
            stat.button.push_str(name);
            stat.clicks = 0;
            stat.double_clicks = 0;
            stat.last_interval_ms = None;
            stat.min_interval_ms = None;
        }
    }

    /// Sets the double-click chatter threshold, clamped to `20..=150` ms.
    pub fn set_threshold_ms(&mut self, ms: u32) {
        self.double_click_threshold_ms =
            ms.clamp(MIN_DOUBLE_CLICK_THRESHOLD_MS, MAX_DOUBLE_CLICK_THRESHOLD_MS);
    }

    /// Produces a current snapshot, pruning move samples older than the 250 ms rolling window.
    pub fn snapshot(&mut self, now: Instant) -> MouseTesterSnapshot {
        self.prune_moves(now);
        let current_hz = compute_rate_in_window(&self.move_times, now, CURRENT_HZ_WINDOW, 2);
        let avg_hz = compute_rate_in_window(&self.move_times, now, MOVE_WINDOW, 2);

        MouseTesterSnapshot {
            active: self.active,
            current_hz,
            peak_hz: self.peak_hz,
            avg_hz,
            sample_count: self.sample_count,
            double_click_threshold_ms: self.double_click_threshold_ms,
            buttons: self.buttons.to_vec(),
            double_click_detected: self.double_click_detected,
        }
    }

    fn prune_moves(&mut self, now: Instant) {
        while let Some(&front) = self.move_times.front() {
            if now.saturating_duration_since(front) > MOVE_WINDOW {
                self.move_times.pop_front();
            } else {
                break;
            }
        }
    }
}

fn compute_rate_in_window(
    move_times: &VecDeque<Instant>,
    now: Instant,
    window: Duration,
    min_samples: usize,
) -> u32 {
    let mut count = 0usize;
    let mut first: Option<Instant> = None;
    let mut last: Option<Instant> = None;

    for &t in move_times.iter().rev() {
        if now.saturating_duration_since(t) > window {
            break;
        }
        if last.is_none() {
            last = Some(t);
        }
        first = Some(t);
        count += 1;
    }

    if count < min_samples {
        return 0;
    }

    let (Some(first), Some(last)) = (first, last) else {
        return 0;
    };

    let Some(span) = last.checked_duration_since(first) else {
        return 0;
    };

    let span_secs = span.as_secs_f64();
    if span_secs <= 0.0 {
        return 0;
    }

    let hz = ((count - 1) as f64) / span_secs;
    if !hz.is_finite() || hz > MAX_VALID_HZ {
        return 0;
    }

    hz.round() as u32
}

#[cfg(windows)]
mod win_runtime {
    use super::{MouseTesterSnapshot, MouseTesterState};
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::Instant;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        GetLastError, ERROR_CLASS_ALREADY_EXISTS, HANDLE, HINSTANCE, HMODULE, HWND, LPARAM,
        LRESULT, WPARAM,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, KillTimer, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer,
        SetWindowLongPtrW, TranslateMessage, CREATESTRUCTW, GWLP_USERDATA, HMENU, HWND_MESSAGE,
        MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_DESTROY, WM_INPUT, WM_NCCREATE,
        WM_NCDESTROY, WM_TIMER, WNDCLASSW,
    };

    const CLASS_NAME: PCWSTR = w!("DeviceHUB_RawMouseTester_MsgWnd");
    const TIMER_ID: usize = 1;
    const TIMER_INTERVAL_MS: u32 = 33;

    const HID_USAGE_PAGE_GENERIC: u16 = 0x01;
    const HID_USAGE_GENERIC_MOUSE: u16 = 0x02;
    const RIDEV_REMOVE: u32 = 0x0000_0001;
    const RIDEV_INPUTSINK: u32 = 0x0000_0100;
    const RID_INPUT: u32 = 0x1000_0003;
    const RIM_TYPEMOUSE: u32 = 0;

    const RI_MOUSE_LEFT_BUTTON_DOWN: u16 = 0x0001;
    const RI_MOUSE_RIGHT_BUTTON_DOWN: u16 = 0x0004;
    const RI_MOUSE_MIDDLE_BUTTON_DOWN: u16 = 0x0010;
    const RI_MOUSE_BUTTON_4_DOWN: u16 = 0x0040;
    const RI_MOUSE_BUTTON_5_DOWN: u16 = 0x0100;

    #[repr(C)]
    struct RawInputDevice {
        us_usage_page: u16,
        us_usage: u16,
        dw_flags: u32,
        hwnd_target: HWND,
    }

    #[repr(C)]
    struct RawInputHeader {
        dw_type: u32,
        dw_size: u32,
        h_device: HANDLE,
        w_param: WPARAM,
    }

    #[repr(C)]
    struct RawMouse {
        us_flags: u16,
        _pad: u16,
        us_button_flags: u16,
        us_button_data: u16,
        ul_raw_buttons: u32,
        l_last_x: i32,
        l_last_y: i32,
        ul_extra_information: u32,
    }

    #[repr(C)]
    struct RawInputMousePacket {
        header: RawInputHeader,
        mouse: RawMouse,
    }

    #[repr(C, align(8))]
    struct RawInputStackBuf([u8; 64]);

    #[link(name = "user32")]
    extern "system" {
        fn RegisterRawInputDevices(
            p_raw_input_devices: *const RawInputDevice,
            ui_num_devices: u32,
            cb_size: u32,
        ) -> i32;

        fn GetRawInputData(
            h_raw_input: isize,
            ui_command: u32,
            p_data: *mut c_void,
            pcb_size: *mut u32,
            cb_size_header: u32,
        ) -> u32;
    }

    struct WndContext {
        state: Arc<Mutex<MouseTesterState>>,
        on_tick: Box<dyn Fn(MouseTesterSnapshot) + Send + 'static>,
    }

    struct WorkerShared {
        stop_requested: AtomicBool,
        hwnd: Mutex<isize>,
    }

    struct WorkerHandle {
        shared: Arc<WorkerShared>,
        join: Option<JoinHandle<()>>,
    }

    pub struct RuntimeInner {
        state: Arc<Mutex<MouseTesterState>>,
        worker: Mutex<Option<WorkerHandle>>,
        lifecycle: Mutex<()>,
    }

    impl RuntimeInner {
        pub fn new() -> Self {
            Self {
                state: Arc::new(Mutex::new(MouseTesterState::new())),
                worker: Mutex::new(None),
                lifecycle: Mutex::new(()),
            }
        }

        pub fn set_enabled(
            &self,
            enabled: bool,
            on_tick: impl Fn(MouseTesterSnapshot) + Send + 'static,
        ) {
            let _life = self.lifecycle.lock().unwrap_or_else(|e| e.into_inner());
            self.shutdown_locked();
            if !enabled {
                return;
            }

            {
                let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.set_active(true);
            }

            let shared = Arc::new(WorkerShared {
                stop_requested: AtomicBool::new(false),
                hwnd: Mutex::new(0),
            });
            let worker_shared = Arc::clone(&shared);
            let worker_state = Arc::clone(&self.state);

            let join = thread::Builder::new()
                .name("devicehub-mouse-tester".to_string())
                .spawn(move || run_worker(worker_shared, worker_state, Box::new(on_tick)));

            match join {
                Ok(handle) => {
                    let mut worker_guard = self.worker.lock().unwrap_or_else(|e| e.into_inner());
                    *worker_guard = Some(WorkerHandle {
                        shared,
                        join: Some(handle),
                    });
                }
                Err(err) => {
                    log::warn!("input_tester: failed to spawn Raw Input thread: {err}");
                    let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    guard.set_active(false);
                }
            }
        }

        pub fn reset(&self) {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.reset();
        }

        pub fn set_threshold_ms(&self, ms: u32) {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.set_threshold_ms(ms);
        }

        pub fn snapshot(&self) -> MouseTesterSnapshot {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.snapshot(Instant::now())
        }

        pub fn shutdown(&self) {
            let _life = self.lifecycle.lock().unwrap_or_else(|e| e.into_inner());
            self.shutdown_locked();
        }

        fn shutdown_locked(&self) {
            let handle = {
                let mut worker_guard = self.worker.lock().unwrap_or_else(|e| e.into_inner());
                worker_guard.take()
            };

            if let Some(mut worker) = handle {
                worker.shared.stop_requested.store(true, Ordering::SeqCst);
                let hwnd_raw = {
                    let hwnd_guard = worker.shared.hwnd.lock().unwrap_or_else(|e| e.into_inner());
                    *hwnd_guard
                };
                if hwnd_raw != 0 {
                    // SAFETY: `hwnd_raw` is a live message-only window handle created by
                    // `run_worker` and cleared under the same mutex before the window is
                    // destroyed, or if already closed `PostMessageW` harmlessly returns Err.
                    unsafe {
                        let _ = PostMessageW(
                            HWND(hwnd_raw as *mut c_void),
                            WM_CLOSE,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
                if let Some(join) = worker.join.take() {
                    let _ = join.join();
                }
            }

            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.set_active(false);
        }
    }

    fn register_window_class() -> Option<HMODULE> {
        // SAFETY: Passing `PCWSTR::null()` retrieves the current executable module handle.
        let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }.ok()?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: HINSTANCE::from(hinstance),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };

        // SAFETY: `wc` is a valid initialized `WNDCLASSW` whose `lpszClassName` points
        // to a `'static` null-terminated UTF-16 string and `lpfnWndProc` is valid for
        // the lifetime of the process.
        let atom = unsafe { RegisterClassW(&wc) };
        if atom == 0 {
            // SAFETY: Calling `GetLastError` immediately after `RegisterClassW` failed.
            let last_err = unsafe { GetLastError() };
            if last_err != ERROR_CLASS_ALREADY_EXISTS {
                log::warn!("input_tester: RegisterClassW failed: {last_err:?}");
                return None;
            }
        }
        Some(hinstance)
    }

    fn set_raw_input_mouse(hwnd: HWND, register: bool) -> bool {
        let rid = RawInputDevice {
            us_usage_page: HID_USAGE_PAGE_GENERIC,
            us_usage: HID_USAGE_GENERIC_MOUSE,
            dw_flags: if register {
                RIDEV_INPUTSINK
            } else {
                RIDEV_REMOVE
            },
            hwnd_target: if register { hwnd } else { HWND(null_mut()) },
        };
        // SAFETY: `rid` points to a single valid `RawInputDevice` struct of size
        // `size_of::<RawInputDevice>()`. When unregistering, `hwnd_target` is null as
        // required by the Win32 `RIDEV_REMOVE` contract.
        let ok = unsafe { RegisterRawInputDevices(&rid, 1, size_of::<RawInputDevice>() as u32) };
        ok != 0
    }

    fn run_worker(
        shared: Arc<WorkerShared>,
        state: Arc<Mutex<MouseTesterState>>,
        on_tick: Box<dyn Fn(MouseTesterSnapshot) + Send + 'static>,
    ) {
        let Some(hinstance) = register_window_class() else {
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            guard.set_active(false);
            return;
        };

        // Kept alive on this thread until after `DestroyWindow` / the message loop exits.
        let mut ctx = Box::new(WndContext {
            state: Arc::clone(&state),
            on_tick,
        });
        let ctx_ptr: *mut WndContext = &mut *ctx;

        // SAFETY: Creates a hidden message-only window (`HWND_MESSAGE`) belonging to
        // this thread. `ctx_ptr` remains valid for the entire lifetime of the window
        // and is cleared from `GWLP_USERDATA` in `WM_NCDESTROY`.
        let hwnd = match unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS_NAME,
                w!("DeviceHUB Mouse Tester"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                HMENU::default(),
                HINSTANCE::from(hinstance),
                Some(ctx_ptr as *const c_void),
            )
        } {
            Ok(h) => h,
            Err(err) => {
                log::warn!("input_tester: CreateWindowExW failed: {err}");
                let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                guard.set_active(false);
                return;
            }
        };

        if !set_raw_input_mouse(hwnd, true) {
            log::warn!("input_tester: RegisterRawInputDevices failed");
            // SAFETY: `hwnd` was just created on this thread and is valid.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
            guard.set_active(false);
            return;
        }

        // SAFETY: `hwnd` is a valid window owned by this thread.
        let timer_id = unsafe { SetTimer(hwnd, TIMER_ID, TIMER_INTERVAL_MS, None) };

        // Synchronize publication of `hwnd` with `stop_requested` under the same mutex
        // so `shutdown()` can never miss posting `WM_CLOSE`.
        {
            let mut hwnd_guard = shared.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            if shared.stop_requested.load(Ordering::SeqCst) {
                drop(hwnd_guard);
                let _ = set_raw_input_mouse(hwnd, false);
                if timer_id != 0 {
                    // SAFETY: `hwnd` and `TIMER_ID` are owned by this thread.
                    unsafe {
                        let _ = KillTimer(hwnd, TIMER_ID);
                    }
                }
                // SAFETY: `hwnd` is valid and owned by this thread.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return;
            }
            *hwnd_guard = hwnd.0 as isize;
        }

        let mut msg = MSG::default();
        loop {
            // SAFETY: `msg` is a valid mutable `MSG` struct on this thread's stack.
            let ret = unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) };
            if ret.0 <= 0 {
                break;
            }
            // SAFETY: `msg` was just populated by `GetMessageW`.
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // Clear published handle before destroying/unwinding.
        {
            let mut hwnd_guard = shared.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            *hwnd_guard = 0;
        }

        let _ = set_raw_input_mouse(hwnd, false);
        if timer_id != 0 {
            // SAFETY: `KillTimer` is a no-op if `hwnd` was already destroyed via `WM_CLOSE`.
            unsafe {
                let _ = KillTimer(hwnd, TIMER_ID);
            }
        }

        // `ctx` drops here, strictly after the message loop has finished.
        drop(ctx);
    }

    fn handle_raw_input(lparam: LPARAM, ctx: &WndContext) {
        let mut buf = RawInputStackBuf([0u8; 64]);
        let mut size = size_of::<RawInputStackBuf>() as u32;
        let header_size = size_of::<RawInputHeader>() as u32;

        // SAFETY: `lparam.0` is the `HRAWINPUT` passed by Windows for `WM_INPUT`.
        // `buf` is 8-byte aligned and 64 bytes long, which fits `RAWINPUTHEADER` + `RAWMOUSE`.
        let copied = unsafe {
            GetRawInputData(
                lparam.0,
                RID_INPUT,
                buf.0.as_mut_ptr() as *mut c_void,
                &mut size,
                header_size,
            )
        };
        if copied == u32::MAX || (copied as usize) < size_of::<RawInputMousePacket>() {
            return;
        }

        // SAFETY: `copied >= size_of::<RawInputMousePacket>()` and `RawInputStackBuf`
        // is `align(8)`, matching the alignment requirements of `RawInputMousePacket`.
        let packet = unsafe { &*(buf.0.as_ptr() as *const RawInputMousePacket) };
        if packet.header.dw_type != RIM_TYPEMOUSE {
            return;
        }

        let now = Instant::now();
        let mouse = &packet.mouse;
        let has_move = mouse.l_last_x != 0 || mouse.l_last_y != 0;
        let btn_flags = mouse.us_button_flags;

        if !has_move && btn_flags == 0 {
            return;
        }

        let mut state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
        if has_move {
            state.record_move(now);
        }
        if btn_flags & RI_MOUSE_LEFT_BUTTON_DOWN != 0 {
            state.record_button_down(0, now);
        }
        if btn_flags & RI_MOUSE_RIGHT_BUTTON_DOWN != 0 {
            state.record_button_down(1, now);
        }
        if btn_flags & RI_MOUSE_MIDDLE_BUTTON_DOWN != 0 {
            state.record_button_down(2, now);
        }
        if btn_flags & RI_MOUSE_BUTTON_4_DOWN != 0 {
            state.record_button_down(3, now);
        }
        if btn_flags & RI_MOUSE_BUTTON_5_DOWN != 0 {
            state.record_button_down(4, now);
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_NCCREATE => {
                // SAFETY: During `WM_NCCREATE`, Windows guarantees `lparam` points to a
                // valid `CREATESTRUCTW` whose `lpCreateParams` is our `ctx_ptr`.
                let cs = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
                // SAFETY: Stores `ctx_ptr` in this window's user-data slot.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
                }
                // SAFETY: Forward to default window procedure.
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_INPUT => {
                // SAFETY: Reads the pointer previously stored in `GWLP_USERDATA`.
                let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WndContext;
                if !ptr.is_null() {
                    // SAFETY: `ctx` lives on `run_worker`'s stack until after the message
                    // loop exits and is only mutated via interior `Mutex`.
                    let ctx = unsafe { &*ptr };
                    handle_raw_input(lparam, ctx);
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_ID => {
                // SAFETY: Reads the pointer previously stored in `GWLP_USERDATA`.
                let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WndContext;
                if !ptr.is_null() {
                    // SAFETY: `ctx` lives on `run_worker`'s stack until after the message
                    // loop exits. The state lock is released before invoking `on_tick`.
                    let ctx = unsafe { &*ptr };
                    let snapshot = {
                        let mut state = ctx.state.lock().unwrap_or_else(|e| e.into_inner());
                        state.snapshot(Instant::now())
                    };
                    (ctx.on_tick)(snapshot);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                // SAFETY: `hwnd` is the valid message-only window owned by this thread.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                // SAFETY: Signals this thread's `GetMessageW` loop to exit cleanly.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            WM_NCDESTROY => {
                // SAFETY: Clears user-data pointer so no subsequent message can access `ctx`.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
                // SAFETY: Forward to default window procedure.
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            // SAFETY: Forward unhandled messages to default window procedure.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }
}

#[cfg(not(windows))]
mod win_runtime {
    use super::{MouseTesterSnapshot, MouseTesterState};
    use std::sync::Mutex;
    use std::time::Instant;

    pub struct RuntimeInner {
        state: Mutex<MouseTesterState>,
    }

    impl RuntimeInner {
        pub fn new() -> Self {
            Self {
                state: Mutex::new(MouseTesterState::new()),
            }
        }

        pub fn set_enabled(
            &self,
            _enabled: bool,
            _on_tick: impl Fn(MouseTesterSnapshot) + Send + 'static,
        ) {
        }

        pub fn reset(&self) {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.reset();
        }

        pub fn set_threshold_ms(&self, ms: u32) {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.set_threshold_ms(ms);
        }

        pub fn snapshot(&self) -> MouseTesterSnapshot {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.snapshot(Instant::now())
        }

        pub fn shutdown(&self) {}
    }
}

/// Manages the lifecycle of the on-demand Raw Input mouse tester thread.
///
/// Spawns zero background threads at construction and shuts down cleanly when
/// disabled or dropped (0% idle CPU).
pub struct InputTesterRuntime {
    inner: win_runtime::RuntimeInner,
}

impl Default for InputTesterRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl InputTesterRuntime {
    /// Creates a new idle runtime with zero background threads.
    pub fn new() -> Self {
        Self {
            inner: win_runtime::RuntimeInner::new(),
        }
    }

    /// Starts or stops the Raw Input mouse tester worker thread.
    ///
    /// While enabled, `on_tick` receives a `MouseTesterSnapshot` roughly every 33 ms.
    /// When `enabled` is `false`, the worker thread unregisters Raw Input and joins cleanly.
    pub fn set_enabled(
        &self,
        enabled: bool,
        on_tick: impl Fn(MouseTesterSnapshot) + Send + 'static,
    ) {
        self.inner.set_enabled(enabled, on_tick);
    }

    /// Resets polling rate history, peak Hz, and button double-click statistics.
    pub fn reset(&self) {
        self.inner.reset();
    }

    /// Updates the double-click chatter threshold in milliseconds (clamped to `20..=150`).
    pub fn set_threshold_ms(&self, ms: u32) {
        self.inner.set_threshold_ms(ms);
    }

    /// Returns the latest snapshot immediately without waiting for the next 33 ms tick.
    pub fn snapshot(&self) -> MouseTesterSnapshot {
        self.inner.snapshot()
    }

    /// Stops the worker thread if running and joins it cleanly.
    pub fn shutdown(&self) {
        self.inner.shutdown();
    }
}

impl Drop for InputTesterRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_rate(state: &mut MouseTesterState, start: Instant, hz: u32, count: usize) -> Instant {
        let interval = Duration::from_nanos(1_000_000_000 / u64::from(hz));
        let mut t = start;
        for _ in 0..count {
            state.record_move(t);
            t += interval;
        }
        t - interval
    }

    #[test]
    fn polling_rate_1000hz() {
        let mut state = MouseTesterState::new();
        let t0 = Instant::now();
        let last = feed_rate(&mut state, t0, 1000, 100);
        let snap = state.snapshot(last);
        assert_eq!(snap.current_hz, 1000);
        assert_eq!(snap.avg_hz, 1000);
        assert_eq!(snap.peak_hz, 1000);
        assert_eq!(snap.sample_count, 100);
    }

    #[test]
    fn polling_rate_4000hz() {
        let mut state = MouseTesterState::new();
        let t0 = Instant::now();
        let last = feed_rate(&mut state, t0, 4000, 150);
        let snap = state.snapshot(last);
        assert_eq!(snap.current_hz, 4000);
        assert_eq!(snap.avg_hz, 4000);
        assert_eq!(snap.peak_hz, 4000);
        assert_eq!(snap.sample_count, 150);
    }

    #[test]
    fn polling_rate_8000hz() {
        let mut state = MouseTesterState::new();
        let t0 = Instant::now();
        let last = feed_rate(&mut state, t0, 8000, 200);
        let snap = state.snapshot(last);
        assert_eq!(snap.current_hz, 8000);
        assert_eq!(snap.avg_hz, 8000);
        assert_eq!(snap.peak_hz, 8000);
        assert_eq!(snap.sample_count, 200);
    }

    #[test]
    fn ignores_zero_delta_and_over_10khz_outliers() {
        let mut state = MouseTesterState::new();
        let t0 = Instant::now();
        state.record_move(t0);
        state.record_move(t0); // duplicate timestamp
        state.record_move(t0 + Duration::from_micros(50)); // 20_000 Hz outlier
        state.record_move(t0 + Duration::from_micros(125)); // valid 8000 Hz
        state.record_move(t0 + Duration::from_micros(250));
        state.record_move(t0 + Duration::from_micros(375));
        let snap = state.snapshot(t0 + Duration::from_micros(375));
        assert_eq!(snap.sample_count, 4);
        assert_eq!(snap.current_hz, 8000);
        assert_eq!(snap.peak_hz, 8000);
    }

    #[test]
    fn polling_rate_drops_to_zero_after_window_expires() {
        let mut state = MouseTesterState::new();
        let t0 = Instant::now();
        let last = feed_rate(&mut state, t0, 1000, 50);
        let snap = state.snapshot(last + Duration::from_millis(300));
        assert_eq!(snap.current_hz, 0);
        assert_eq!(snap.avg_hz, 0);
        assert_eq!(snap.peak_hz, 1000);
    }

    #[test]
    fn double_click_detection_flags_below_threshold_only() {
        let mut state = MouseTesterState::new();
        let t0 = Instant::now();

        // Normal click spacing: 80 ms (>= threshold) is NOT a double-click fault.
        state.record_button_down(0, t0);
        state.record_button_down(0, t0 + Duration::from_millis(80));
        let snap = state.snapshot(t0 + Duration::from_millis(80));
        assert!(!snap.double_click_detected);
        assert_eq!(snap.buttons[0].clicks, 2);
        assert_eq!(snap.buttons[0].double_clicks, 0);
        assert_eq!(snap.buttons[0].min_interval_ms, Some(80.0));

        // Chatter click spacing: 45 ms (< 80 ms) IS flagged.
        state.record_button_down(0, t0 + Duration::from_millis(125));
        let snap = state.snapshot(t0 + Duration::from_millis(125));
        assert!(snap.double_click_detected);
        assert_eq!(snap.buttons[0].clicks, 3);
        assert_eq!(snap.buttons[0].double_clicks, 1);
        assert_eq!(snap.buttons[0].last_interval_ms, Some(45.0));
        assert_eq!(snap.buttons[0].min_interval_ms, Some(45.0));

        // Out-of-range button index is safely ignored.
        state.record_button_down(99, t0 + Duration::from_millis(130));
        assert_eq!(
            state
                .snapshot(t0 + Duration::from_millis(130))
                .buttons
                .len(),
            5
        );
    }

    #[test]
    fn threshold_clamps_to_20_through_150() {
        let mut state = MouseTesterState::new();
        assert_eq!(state.snapshot(Instant::now()).double_click_threshold_ms, 80);

        state.set_threshold_ms(5);
        assert_eq!(state.snapshot(Instant::now()).double_click_threshold_ms, 20);

        state.set_threshold_ms(500);
        assert_eq!(
            state.snapshot(Instant::now()).double_click_threshold_ms,
            150
        );

        state.set_threshold_ms(65);
        assert_eq!(state.snapshot(Instant::now()).double_click_threshold_ms, 65);
    }

    #[test]
    fn reset_clears_stats_but_preserves_threshold_and_active() {
        let mut state = MouseTesterState::new();
        let t0 = Instant::now();
        state.set_active(true);
        state.set_threshold_ms(60);
        let last = feed_rate(&mut state, t0, 1000, 20);
        state.record_button_down(4, t0);
        state.record_button_down(4, t0 + Duration::from_millis(30));

        state.reset();
        let snap = state.snapshot(last);
        assert!(snap.active);
        assert_eq!(snap.double_click_threshold_ms, 60);
        assert_eq!(snap.current_hz, 0);
        assert_eq!(snap.avg_hz, 0);
        assert_eq!(snap.peak_hz, 0);
        assert_eq!(snap.sample_count, 0);
        assert!(!snap.double_click_detected);
        assert_eq!(snap.buttons[4].button, "x2");
        assert_eq!(snap.buttons[4].clicks, 0);
        assert_eq!(snap.buttons[4].double_clicks, 0);
        assert_eq!(snap.buttons[4].last_interval_ms, None);
        assert_eq!(snap.buttons[4].min_interval_ms, None);
    }
}
