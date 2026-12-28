use crate::backends::telemetry::SystemTelemetry;
use crate::battery_history::TaskbarBatteryItem;
#[cfg(windows)]
use crate::battery_history::{BatteryDeviceKind, HISTORY_WINDOW_SECS};
use crate::traits::{Language, Theme};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StripBackground {
    #[default]
    Dark,
    Transparent,
    Light,
    Accent,
    Auto,
}

impl StripBackground {
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "transparent" | "none" | "clear" => Self::Transparent,
            "light" => Self::Light,
            "accent" | "theme" => Self::Accent,
            "auto" | "system" => Self::Auto,
            _ => Self::Dark,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Transparent => "transparent",
            Self::Light => "light",
            Self::Accent => "accent",
            Self::Auto => "auto",
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
struct WidgetSnapshot {
    enabled: bool,
    lang: Language,
    bg: StripBackground,
    theme: Theme,
    saved_pos: Option<(i32, i32)>,
    items: Vec<TaskbarBatteryItem>,
    telemetry: SystemTelemetry,
    mic_muted: bool,
    show_cpu_ram: bool,
    show_gpu_temp: bool,
    show_mic_mute: bool,
}

impl Default for WidgetSnapshot {
    fn default() -> Self {
        Self {
            enabled: false,
            lang: Language::default(),
            bg: StripBackground::default(),
            theme: Theme::default(),
            saved_pos: None,
            items: Vec::new(),
            telemetry: SystemTelemetry::default(),
            mic_muted: false,
            show_cpu_ram: false,
            show_gpu_temp: false,
            show_mic_mute: true,
        }
    }
}

#[cfg(any(windows, test))]
#[derive(Debug, Clone, PartialEq, Eq)]
enum StripChip {
    MicMuted,
    Metric {
        label: &'static str,
        value: String,
        value_rgb: (u8, u8, u8),
    },
}

#[cfg(any(windows, test))]
fn gpu_temp_rgb(temp_c: u8, light_theme: bool) -> (u8, u8, u8) {
    if temp_c >= 83 {
        (255, 68, 68)
    } else if temp_c >= 70 {
        (255, 165, 36)
    } else if light_theme {
        (16, 124, 16)
    } else {
        (52, 211, 120)
    }
}

#[cfg(any(windows, test))]
fn build_extra_chips(
    telemetry: &SystemTelemetry,
    mic_muted: bool,
    show_cpu_ram: bool,
    show_gpu_temp: bool,
    show_mic_mute: bool,
    light_theme: bool,
) -> Vec<StripChip> {
    let mut chips = Vec::new();
    if show_mic_mute && mic_muted {
        chips.push(StripChip::MicMuted);
    }
    if show_cpu_ram {
        let val_rgb = if light_theme {
            (24u8, 24u8, 24u8)
        } else {
            (245u8, 245u8, 245u8)
        };
        if let Some(cpu) = telemetry.cpu_percent {
            chips.push(StripChip::Metric {
                label: "CPU",
                value: format!("{cpu}%"),
                value_rgb: val_rgb,
            });
        }
        if let Some(ram) = telemetry.ram_percent {
            chips.push(StripChip::Metric {
                label: "RAM",
                value: format!("{ram}%"),
                value_rgb: val_rgb,
            });
        }
    }
    if show_gpu_temp {
        if let Some(temp) = telemetry.gpu_temp_c {
            chips.push(StripChip::Metric {
                label: "GPU",
                value: format!("{temp}°"),
                value_rgb: gpu_temp_rgb(temp, light_theme),
            });
        }
    }
    chips
}

pub type PosChangedCallback = Arc<dyn Fn(Option<(i32, i32)>) + Send + Sync>;

/// Handle to the native Win32 taskbar battery strip + 12h hover card thread.
/// Safe to share across threads; updates are non-blocking.
pub struct TaskbarWidgetHandle {
    snapshot: Arc<Mutex<WidgetSnapshot>>,
    #[cfg(windows)]
    strip_hwnd: Arc<AtomicIsize>,
    #[cfg(windows)]
    shutdown_flag: Arc<AtomicBool>,
    #[cfg(windows)]
    join_handle: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl TaskbarWidgetHandle {
    pub fn spawn(
        on_open_main: Arc<dyn Fn() + Send + Sync>,
        on_pos_changed: PosChangedCallback,
    ) -> Self {
        let snapshot = Arc::new(Mutex::new(WidgetSnapshot::default()));
        #[cfg(windows)]
        {
            let strip_hwnd = Arc::new(AtomicIsize::new(0));
            let shutdown_flag = Arc::new(AtomicBool::new(false));
            let snap_clone = Arc::clone(&snapshot);
            let hwnd_clone = Arc::clone(&strip_hwnd);
            let shutdown_clone = Arc::clone(&shutdown_flag);
            let join_handle = std::thread::Builder::new()
                .name("devicehub-taskbar-widget".into())
                .spawn(move || {
                    win32_impl::run_widget_loop(
                        snap_clone,
                        hwnd_clone,
                        shutdown_clone,
                        on_open_main,
                        on_pos_changed,
                    );
                })
                .ok();
            Self {
                snapshot,
                strip_hwnd,
                shutdown_flag,
                join_handle: Mutex::new(join_handle),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (on_open_main, on_pos_changed);
            Self { snapshot }
        }
    }

    fn notify_sync(&self) {
        #[cfg(windows)]
        {
            let raw = self.strip_hwnd.load(Ordering::Acquire);
            if raw != 0 {
                win32_impl::post_sync(raw);
            }
        }
    }

    pub fn update(
        &self,
        enabled: bool,
        lang: Language,
        bg: StripBackground,
        theme: Theme,
        saved_pos: Option<(i32, i32)>,
        items: Vec<TaskbarBatteryItem>,
    ) {
        {
            let mut guard = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
            guard.enabled = enabled;
            guard.lang = lang;
            guard.bg = bg;
            guard.theme = theme;
            guard.saved_pos = saved_pos;
            guard.items = items;
        }
        self.notify_sync();
    }

    /// Updates cached system telemetry and repaints only if a visible metric changed.
    pub fn set_telemetry(&self, telemetry: SystemTelemetry) {
        let changed = {
            let mut guard = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
            if guard.telemetry == telemetry {
                false
            } else {
                guard.telemetry = telemetry;
                guard.show_cpu_ram || guard.show_gpu_temp
            }
        };
        if changed {
            self.notify_sync();
        }
    }

    /// Updates microphone mute state and repaints only when visible state changes.
    pub fn set_mic_muted(&self, muted: bool) {
        let changed = {
            let mut guard = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
            if guard.mic_muted == muted {
                false
            } else {
                guard.mic_muted = muted;
                guard.show_mic_mute
            }
        };
        if changed {
            self.notify_sync();
        }
    }

    /// Toggles optional CPU/RAM, GPU temp, and mic-muted chips in the taskbar strip.
    pub fn set_extra_flags(&self, show_cpu_ram: bool, show_gpu_temp: bool, show_mic_mute: bool) {
        let changed = {
            let mut guard = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
            if guard.show_cpu_ram == show_cpu_ram
                && guard.show_gpu_temp == show_gpu_temp
                && guard.show_mic_mute == show_mic_mute
            {
                false
            } else {
                guard.show_cpu_ram = show_cpu_ram;
                guard.show_gpu_temp = show_gpu_temp;
                guard.show_mic_mute = show_mic_mute;
                true
            }
        };
        if changed {
            self.notify_sync();
        }
    }

    pub fn shutdown(&self) {
        #[cfg(windows)]
        {
            self.shutdown_flag.store(true, Ordering::SeqCst);
            let raw = self.strip_hwnd.load(Ordering::SeqCst);
            if raw != 0 {
                win32_impl::post_quit(raw);
            }
            let handle = self
                .join_handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(h) = handle {
                if h.thread().id() != std::thread::current().id() {
                    let _ = h.join();
                }
            }
        }
    }
}

impl Drop for TaskbarWidgetHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
struct TelemetryOverlaySnapshot {
    enabled: bool,
    show_cpu_ram: bool,
    show_gpu_temp: bool,
    telemetry: SystemTelemetry,
    bg: StripBackground,
    theme: Theme,
    saved_pos: Option<(i32, i32)>,
}

impl Default for TelemetryOverlaySnapshot {
    fn default() -> Self {
        Self {
            enabled: false,
            show_cpu_ram: false,
            show_gpu_temp: false,
            telemetry: SystemTelemetry::default(),
            bg: StripBackground::Dark,
            theme: Theme::Fusion,
            saved_pos: None,
        }
    }
}

/// Handle to the standalone, freely draggable Win32 telemetry OSD overlay
/// (`GPU XX°`, `CPU XX%`, `RAM XX%`). Operates completely independently of the
/// taskbar battery strip.
pub struct TelemetryOverlayHandle {
    snapshot: Arc<Mutex<TelemetryOverlaySnapshot>>,
    #[cfg(windows)]
    overlay_hwnd: Arc<AtomicIsize>,
    #[cfg(windows)]
    shutdown_flag: Arc<AtomicBool>,
    #[cfg(windows)]
    join_handle: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl TelemetryOverlayHandle {
    pub fn spawn<F>(on_pos_changed: F) -> Self
    where
        F: Fn(Option<(i32, i32)>) + Send + Sync + 'static,
    {
        let snapshot = Arc::new(Mutex::new(TelemetryOverlaySnapshot::default()));
        #[cfg(windows)]
        {
            let overlay_hwnd = Arc::new(AtomicIsize::new(0));
            let shutdown_flag = Arc::new(AtomicBool::new(false));
            let snap_clone = Arc::clone(&snapshot);
            let hwnd_clone = Arc::clone(&overlay_hwnd);
            let shutdown_clone = Arc::clone(&shutdown_flag);
            let cb: PosChangedCallback = Arc::new(on_pos_changed);
            let join_handle = std::thread::Builder::new()
                .name("devicehub-telemetry-overlay".into())
                .spawn(move || {
                    win32_impl::run_telemetry_overlay_loop(
                        snap_clone,
                        hwnd_clone,
                        shutdown_clone,
                        cb,
                    );
                })
                .ok();
            Self {
                snapshot,
                overlay_hwnd,
                shutdown_flag,
                join_handle: Mutex::new(join_handle),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = on_pos_changed;
            Self { snapshot }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &self,
        enabled: bool,
        show_cpu_ram: bool,
        show_gpu_temp: bool,
        telemetry: SystemTelemetry,
        bg_mode: &str,
        theme: &str,
        custom_pos: Option<(i32, i32)>,
    ) {
        {
            let mut guard = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
            guard.enabled = enabled;
            guard.show_cpu_ram = show_cpu_ram;
            guard.show_gpu_temp = show_gpu_temp;
            guard.telemetry = telemetry;
            guard.bg = StripBackground::from_str_lossy(bg_mode);
            guard.theme = Theme::from_str_lossy(theme);
            guard.saved_pos = custom_pos;
        }
        #[cfg(windows)]
        {
            let raw = self.overlay_hwnd.load(Ordering::Acquire);
            if raw != 0 {
                win32_impl::post_sync(raw);
            }
        }
    }

    pub fn shutdown(&self) {
        #[cfg(windows)]
        {
            self.shutdown_flag.store(true, Ordering::SeqCst);
            let raw = self.overlay_hwnd.load(Ordering::SeqCst);
            if raw != 0 {
                win32_impl::post_quit(raw);
            }
            let handle = self
                .join_handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(h) = handle {
                if h.thread().id() != std::thread::current().id() {
                    let _ = h.join();
                }
            }
        }
    }
}

impl Drop for TelemetryOverlayHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Formats estimated remaining minutes into a compact localized string (e.g. `~7h 20m`).
pub fn format_eta(lang: Language, minutes: u32, charging: bool) -> String {
    let hours = minutes / 60;
    let mins = minutes % 60;
    let dur = if hours >= 24 {
        let days = hours / 24;
        let rem_h = hours % 24;
        match lang {
            Language::En => format!("{days}d {rem_h}h"),
            Language::Ru => format!("{days} д {rem_h} ч"),
            Language::Uk => format!("{days} д {rem_h} год"),
        }
    } else if hours > 0 {
        match lang {
            Language::En => format!("{hours}h {mins}m"),
            Language::Ru => format!("{hours} ч {mins} м"),
            Language::Uk => format!("{hours} год {mins} хв"),
        }
    } else {
        match lang {
            Language::En => format!("{mins}m"),
            Language::Ru => format!("{mins} мин"),
            Language::Uk => format!("{mins} хв"),
        }
    };

    if charging {
        match lang {
            Language::En => format!("Charging · ~{dur} to full"),
            Language::Ru => format!("Заряжается · ~{dur}"),
            Language::Uk => format!("Заряджається · ~{dur}"),
        }
    } else {
        match lang {
            Language::En => format!("~{dur} left"),
            Language::Ru => format!("Осталось ~{dur}"),
            Language::Uk => format!("Залишилось ~{dur}"),
        }
    }
}

#[cfg(windows)]
fn format_status_fallback(lang: Language, charging: bool) -> &'static str {
    if charging {
        match lang {
            Language::En => "Charging",
            Language::Ru => "Заряжается",
            Language::Uk => "Заряджається",
        }
    } else {
        match lang {
            Language::En => "Live monitoring",
            Language::Ru => "Мониторинг активен",
            Language::Uk => "Моніторинг активний",
        }
    }
}

#[cfg(windows)]
fn format_chart_labels(lang: Language) -> (&'static str, &'static str) {
    match lang {
        Language::En => ("-12h", "Now"),
        Language::Ru => ("-12ч", "Сейчас"),
        Language::Uk => ("-12г", "Зараз"),
    }
}

#[cfg(windows)]
mod win32_impl {
    use super::*;
    use crate::battery_history::now_unix_secs;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush,
        DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, GetDC, InvalidateRect,
        LineTo, MoveToEx, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor,
        AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
        CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS,
        DT_CALCRECT, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FF_SWISS,
        FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, HFONT, HPEN, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
        PS_SOLID, TRANSPARENT,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW,
        FindWindowW, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowRect, IsWindowVisible,
        KillTimer, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer, SetWindowPos,
        ShowWindow, TranslateMessage, UpdateLayeredWindow, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW,
        HWND_TOPMOST, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
        SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    const WM_MOUSELEAVE: u32 = 0x02A3;
    const WM_CAPTURECHANGED_MSG: u32 = 0x0215;

    const WM_APP_SYNC: u32 = WM_APP + 1;
    const WM_APP_QUIT: u32 = WM_APP + 2;
    const TIMER_POLL_ID: usize = 1;
    const TIMER_HOVER_HIDE_ID: usize = 2;

    struct StripState {
        snapshot: Arc<Mutex<WidgetSnapshot>>,
        on_open_main: Arc<dyn Fn() + Send + Sync>,
        on_pos_changed: PosChangedCallback,
        uia: Option<IUIAutomation>,
        strip_hwnd: HWND,
        card_hwnd: HWND,
        items: Vec<TaskbarBatteryItem>,
        item_rects: Vec<(i32, i32)>, // (x0, x1) in strip client px
        telemetry: SystemTelemetry,
        mic_muted: bool,
        show_cpu_ram: bool,
        show_gpu_temp: bool,
        show_mic_mute: bool,
        enabled: bool,
        lang: Language,
        bg: StripBackground,
        theme: Theme,
        dpi: u32,
        light_theme: bool,
        hovered_idx: Option<usize>,
        pinned_idx: Option<usize>,
        tracking_mouse: bool,
        last_bounds: (i32, i32, i32, i32),
        visible: bool,
        user_pos_override: Option<(i32, i32)>,
        dragging: bool,
        drag_moved: bool,
        drag_start_cursor: (i32, i32),
        drag_start_win: (i32, i32),
    }

    thread_local! {
        static STATE: RefCell<Option<StripState>> = const { RefCell::new(None) };
    }

    pub fn post_sync(raw_hwnd: isize) {
        let hwnd = HWND(raw_hwnd as *mut c_void);
        // SAFETY: `hwnd` is the live message-loop window handle stored in `strip_hwnd`.
        let _ = unsafe { PostMessageW(hwnd, WM_APP_SYNC, WPARAM(0), LPARAM(0)) };
    }

    pub fn post_quit(raw_hwnd: isize) {
        let hwnd = HWND(raw_hwnd as *mut c_void);
        // SAFETY: `hwnd` is the live message-loop window handle stored in `strip_hwnd`.
        let _ = unsafe { PostMessageW(hwnd, WM_APP_QUIT, WPARAM(0), LPARAM(0)) };
    }

    fn scale(px: i32, dpi: u32) -> i32 {
        ((px as i64 * dpi as i64 + 48) / 96).max(1) as i32
    }

    fn is_taskbar_light_theme() -> bool {
        let mut val: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        // SAFETY: Reading a single DWORD from HKCU Personalize registry key.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
                w!("SystemUsesLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut val as *mut u32 as *mut c_void),
                Some(&mut size),
            )
        };
        status.is_ok() && val == 1
    }

    struct TaskbarLayout {
        tray_rc: RECT,
        real_tray_left: i32,
        real_tray_right: i32,
        is_floating_dock: bool,
        dpi: u32,
    }

    /// Inspects Windows 11 XAML `SystemTray.*` elements via UI Automation so we know the
    /// exact visual bounds of the system tray even when Windhawk / dock mods reshape it.
    fn query_uia_system_tray_bounds(uia: &IUIAutomation, tray: HWND) -> Option<(i32, i32)> {
        // SAFETY: All COM calls use valid `uia` instance and `tray` HWND on this STA thread.
        unsafe {
            let root = uia.ElementFromHandle(tray).ok()?;
            let cond = uia.CreateTrueCondition().ok()?;
            let elements = root.FindAll(TreeScope_Descendants, &cond).ok()?;
            let count = elements.Length().ok()?;

            let mut min_left = i32::MAX;
            let mut max_right = i32::MIN;

            for i in 0..count {
                let Ok(el) = elements.GetElement(i) else {
                    continue;
                };
                let Ok(cls) = el.CurrentClassName() else {
                    continue;
                };
                let cls_str = cls.to_string();
                if !cls_str.starts_with("SystemTray.") {
                    continue;
                }
                let Ok(rc) = el.CurrentBoundingRectangle() else {
                    continue;
                };
                let w = rc.right - rc.left;
                let h = rc.bottom - rc.top;
                if w > 0 && w < 800 && h > 0 && h < 120 {
                    if rc.left < min_left {
                        min_left = rc.left;
                    }
                    if rc.right > max_right {
                        max_right = rc.right;
                    }
                }
            }

            if min_left < max_right {
                Some((min_left, max_right))
            } else {
                None
            }
        }
    }

    fn find_taskbar_layout(uia: Option<&IUIAutomation>) -> Option<TaskbarLayout> {
        // SAFETY: Standard Win32 shell window lookup by class name.
        let tray = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.ok()?;
        // SAFETY: `tray` is a valid HWND returned by `FindWindowW`.
        if !unsafe { IsWindowVisible(tray) }.as_bool() {
            return None;
        }
        // SAFETY: Looking up `TrayNotifyWnd` child inside `Shell_TrayWnd`.
        let notify =
            unsafe { FindWindowExW(tray, HWND::default(), w!("TrayNotifyWnd"), PCWSTR::null()) }
                .ok()?;

        let mut tray_rc = RECT::default();
        let mut notify_rc = RECT::default();
        // SAFETY: Both HWNDs are valid; `tray_rc` and `notify_rc` are writable stack structs.
        unsafe {
            GetWindowRect(tray, &mut tray_rc).ok()?;
            GetWindowRect(notify, &mut notify_rc).ok()?;
        }
        // SAFETY: `tray` is a valid HWND; returns 96 if unavailable.
        let dpi = unsafe { GetDpiForWindow(tray) };
        let dpi = if dpi == 0 { 96 } else { dpi };

        // Ensure horizontal bottom/top taskbar with sane geometry
        if tray_rc.right - tray_rc.left < 200 || tray_rc.bottom - tray_rc.top < 24 {
            return None;
        }

        let (real_tray_left, real_tray_right) = uia
            .and_then(|u| query_uia_system_tray_bounds(u, tray))
            .unwrap_or((notify_rc.left, notify_rc.right));

        let is_floating_dock = real_tray_right < tray_rc.right - scale(24, dpi);

        Some(TaskbarLayout {
            tray_rc,
            real_tray_left,
            real_tray_right,
            is_floating_dock,
            dpi,
        })
    }

    fn measure_text_width(font: HFONT, text: &str) -> i32 {
        // SAFETY: Measuring text width on a temporary memory DC using `DT_CALCRECT`.
        unsafe {
            let dc = CreateCompatibleDC(HDC::default());
            if dc.is_invalid() {
                return (text.len() as i32) * 8;
            }
            let old = SelectObject(dc, font);
            let mut wide = to_wide_chars(text);
            let mut rc = RECT::default();
            DrawTextW(
                dc,
                &mut wide,
                &mut rc,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            (rc.right - rc.left).max(16)
        }
    }

    fn accent_rgb(pct: u8, charging: bool, light_theme: bool) -> (u8, u8, u8) {
        if charging {
            if light_theme {
                (0, 120, 212)
            } else {
                (76, 194, 255)
            }
        } else if pct <= 20 {
            (255, 68, 68)
        } else if pct <= 45 {
            (255, 165, 36)
        } else if light_theme {
            (16, 124, 16)
        } else {
            (52, 211, 120)
        }
    }

    fn colorref(r: u8, g: u8, b: u8) -> COLORREF {
        COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
    }

    fn to_wide_chars(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn create_font(face: PCWSTR, height: i32, bold: bool) -> HFONT {
        // SAFETY: Standard Win32 GDI `CreateFontW` call with static face name.
        unsafe {
            CreateFontW(
                height,
                0,
                0,
                0,
                if bold { FW_SEMIBOLD.0 } else { FW_NORMAL.0 } as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
                face,
            )
        }
    }

    /// Blends a premultiplied ARGB pixel onto a 32-bit BGRA buffer.
    #[allow(clippy::too_many_arguments)]
    fn blend_px(buf: &mut [u8], w: i32, h: i32, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
        if x < 0 || y < 0 || x >= w || y >= h || a == 0 {
            return;
        }
        let idx = ((y * w + x) * 4) as usize;
        let af = a as u32;
        let inv = 255 - af;
        let sr = (r as u32 * af + 127) / 255;
        let sg = (g as u32 * af + 127) / 255;
        let sb = (b as u32 * af + 127) / 255;
        let db = buf[idx] as u32;
        let dg = buf[idx + 1] as u32;
        let dr = buf[idx + 2] as u32;
        let da = buf[idx + 3] as u32;

        buf[idx] = (sb + (db * inv + 127) / 255).min(255) as u8;
        buf[idx + 1] = (sg + (dg * inv + 127) / 255).min(255) as u8;
        buf[idx + 2] = (sr + (dr * inv + 127) / 255).min(255) as u8;
        buf[idx + 3] = (af + (da * inv + 127) / 255).min(255) as u8;
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_round_rect_argb(
        buf: &mut [u8],
        w: i32,
        h: i32,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        radius: i32,
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    ) {
        let rad = radius.min((x1 - x0) / 2).min((y1 - y0) / 2).max(0);
        for y in y0..y1 {
            for x in x0..x1 {
                let dx = if x < x0 + rad {
                    (x0 + rad) - x
                } else if x >= x1 - rad {
                    x - (x1 - rad - 1)
                } else {
                    0
                };
                let dy = if y < y0 + rad {
                    (y0 + rad) - y
                } else if y >= y1 - rad {
                    y - (y1 - rad - 1)
                } else {
                    0
                };
                if dx * dx + dy * dy <= rad * rad {
                    blend_px(buf, w, h, x, y, r, g, b, a);
                }
            }
        }
    }

    /// Draws crisp minimalist 14x14-scaled vector-style glyphs for each device kind.
    #[allow(clippy::too_many_arguments)]
    fn draw_device_glyph_argb(
        buf: &mut [u8],
        w: i32,
        h: i32,
        cx: i32,
        cy: i32,
        dpi: u32,
        kind: BatteryDeviceKind,
        r: u8,
        g: u8,
        b: u8,
    ) {
        let s = |v: i32| scale(v, dpi);
        let t = s(1).max(1);
        let rect = |buf: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, alpha: u8| {
            for y in y0..y1 {
                for x in x0..x1 {
                    blend_px(buf, w, h, x, y, r, g, b, alpha);
                }
            }
        };

        match kind {
            BatteryDeviceKind::Mouse => {
                // Rounded mouse body outline + scroll wheel dot
                let bw = s(9);
                let bh = s(13);
                let x0 = cx - bw / 2;
                let y0 = cy - bh / 2;
                let x1 = x0 + bw;
                let y1 = y0 + bh;
                // Outer shell (subtle fill + crisp border)
                fill_round_rect_argb(buf, w, h, x0, y0, x1, y1, s(4), r, g, b, 45);
                // Top, bottom, left, right strokes
                rect(buf, x0 + s(2), y0, x1 - s(2), y0 + t, 235);
                rect(buf, x0 + s(2), y1 - t, x1 - s(2), y1, 235);
                rect(buf, x0, y0 + s(2), x0 + t, y1 - s(2), 235);
                rect(buf, x1 - t, y0 + s(2), x1, y1 - s(2), 235);
                // Scroll wheel
                rect(buf, cx - t / 2, y0 + s(3), cx - t / 2 + t, y0 + s(6), 255);
            }
            BatteryDeviceKind::Headset => {
                // Headband arc + two earcups
                let hw = s(12);
                let hh = s(11);
                let x0 = cx - hw / 2;
                let y0 = cy - hh / 2;
                let x1 = x0 + hw;
                let y1 = y0 + hh;
                // Top band
                rect(buf, x0 + s(2), y0, x1 - s(2), y0 + t, 240);
                // Side stems
                rect(buf, x0 + s(1), y0 + s(1), x0 + s(1) + t, y0 + s(6), 230);
                rect(buf, x1 - s(1) - t, y0 + s(1), x1 - s(1), y0 + s(6), 230);
                // Earcups
                fill_round_rect_argb(buf, w, h, x0, y0 + s(5), x0 + s(4), y1, s(1), r, g, b, 235);
                fill_round_rect_argb(buf, w, h, x1 - s(4), y0 + s(5), x1, y1, s(1), r, g, b, 235);
            }
            BatteryDeviceKind::Gamepad => {
                // Wide controller body + D-pad & face buttons
                let gw = s(14);
                let gh = s(9);
                let x0 = cx - gw / 2;
                let y0 = cy - gh / 2;
                let x1 = x0 + gw;
                let y1 = y0 + gh;
                fill_round_rect_argb(buf, w, h, x0, y0, x1, y1, s(3), r, g, b, 70);
                rect(buf, x0 + s(2), y0, x1 - s(2), y0 + t, 235);
                rect(buf, x0 + s(2), y1 - t, x1 - s(2), y1, 235);
                // D-pad left
                rect(buf, x0 + s(3), cy - t / 2, x0 + s(6), cy - t / 2 + t, 255);
                rect(buf, x0 + s(4), cy - s(1), x0 + s(4) + t, cy + s(2), 255);
                // Buttons right
                rect(buf, x1 - s(5), cy - s(1), x1 - s(5) + t, cy - s(1) + t, 255);
                rect(buf, x1 - s(3), cy + s(1), x1 - s(3) + t, cy + s(1) + t, 255);
            }
            BatteryDeviceKind::Phone => {
                let pw = s(8);
                let ph = s(13);
                let x0 = cx - pw / 2;
                let y0 = cy - ph / 2;
                let x1 = x0 + pw;
                let y1 = y0 + ph;
                fill_round_rect_argb(buf, w, h, x0, y0, x1, y1, s(2), r, g, b, 45);
                rect(buf, x0 + s(1), y0, x1 - s(1), y0 + t, 240);
                rect(buf, x0 + s(1), y1 - t, x1 - s(1), y1, 240);
                rect(buf, x0, y0 + s(1), x0 + t, y1 - s(1), 240);
                rect(buf, x1 - t, y0 + s(1), x1, y1 - s(1), 240);
                // Home bar
                rect(buf, x0 + s(2), y1 - s(3), x1 - s(2), y1 - s(3) + t, 240);
            }
            BatteryDeviceKind::Keyboard => {
                let kw = s(14);
                let kh = s(8);
                let x0 = cx - kw / 2;
                let y0 = cy - kh / 2;
                let x1 = x0 + kw;
                let y1 = y0 + kh;
                fill_round_rect_argb(buf, w, h, x0, y0, x1, y1, s(1), r, g, b, 55);
                rect(buf, x0, y0, x1, y0 + t, 235);
                rect(buf, x0, y1 - t, x1, y1, 235);
                rect(buf, x0, y0, x0 + t, y1, 235);
                rect(buf, x1 - t, y0, x1, y1, 235);
                // Spacebar
                rect(buf, x0 + s(3), y1 - s(3), x1 - s(3), y1 - s(3) + t, 250);
            }
            BatteryDeviceKind::Laptop | BatteryDeviceKind::Other => {
                // Horizontal battery icon with terminal nub
                let bw = s(12);
                let bh = s(8);
                let x0 = cx - bw / 2 - s(1);
                let y0 = cy - bh / 2;
                let x1 = x0 + bw;
                let y1 = y0 + bh;
                fill_round_rect_argb(buf, w, h, x0, y0, x1, y1, s(1), r, g, b, 45);
                rect(buf, x0, y0, x1, y0 + t, 240);
                rect(buf, x0, y1 - t, x1, y1, 240);
                rect(buf, x0, y0, x0 + t, y1, 240);
                rect(buf, x1 - t, y0, x1, y1, 240);
                // Terminal nub
                rect(buf, x1, cy - s(2), x1 + s(2), cy + s(2), 240);
                // Inner bar
                rect(buf, x0 + s(2), y0 + s(2), x1 - s(3), y1 - s(2), 210);
            }
        }
    }

    /// Renders white text onto a temporary black DIB and alpha-blends it cleanly onto the ARGB surface.
    #[allow(clippy::too_many_arguments)]
    fn draw_text_argb(
        buf: &mut [u8],
        w: i32,
        h: i32,
        text: &str,
        font: HFONT,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        r: u8,
        g: u8,
        b: u8,
    ) {
        let tw = (x1 - x0).max(1);
        let th = (y1 - y0).max(1);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: tw,
                biHeight: -th, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        // SAFETY: Creating a temporary memory DC + 32bpp DIB to rasterize text mask.
        unsafe {
            let mem_dc = CreateCompatibleDC(HDC::default());
            if mem_dc.is_invalid() {
                return;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = match CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(b) if !b.is_invalid() && !bits.is_null() => b,
                _ => {
                    let _ = DeleteDC(mem_dc);
                    return;
                }
            };
            let old_bmp = SelectObject(mem_dc, bmp);
            let old_font = SelectObject(mem_dc, font);
            SetBkMode(mem_dc, TRANSPARENT);
            SetTextColor(mem_dc, colorref(255, 255, 255));

            let mut wide = to_wide_chars(text);
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: tw,
                bottom: th,
            };
            DrawTextW(
                mem_dc,
                &mut wide,
                &mut rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            let mask = std::slice::from_raw_parts(bits as *const u8, (tw * th * 4) as usize);
            for y in 0..th {
                for x in 0..tw {
                    let midx = ((y * tw + x) * 4) as usize;
                    // Average R/G/B luminance from ClearType subpixels into smooth alpha
                    let cov = ((mask[midx] as u32 + mask[midx + 1] as u32 + mask[midx + 2] as u32)
                        / 3) as u8;
                    if cov > 0 {
                        blend_px(buf, w, h, x0 + x, y0 + y, r, g, b, cov);
                    }
                }
            }

            SelectObject(mem_dc, old_font);
            SelectObject(mem_dc, old_bmp);
            let _ = DeleteObject(bmp);
            let _ = DeleteDC(mem_dc);
        }
    }

    /// Draws a compact muted-microphone glyph with a diagonal slash.
    #[allow(clippy::too_many_arguments)]
    fn draw_mic_off_glyph_argb(
        buf: &mut [u8],
        w: i32,
        h: i32,
        cx: i32,
        cy: i32,
        dpi: u32,
        r: u8,
        g: u8,
        b: u8,
    ) {
        let s = |v: i32| scale(v, dpi);
        let t = s(1).max(1);
        let rect = |buf: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, alpha: u8| {
            for y in y0..y1 {
                for x in x0..x1 {
                    blend_px(buf, w, h, x, y, r, g, b, alpha);
                }
            }
        };
        // Capsule mic head
        let mw = s(4).max(2);
        let mh = s(7).max(4);
        let mx0 = cx - mw / 2;
        let my0 = cy - s(5);
        fill_round_rect_argb(
            buf,
            w,
            h,
            mx0,
            my0,
            mx0 + mw,
            my0 + mh,
            mw / 2,
            r,
            g,
            b,
            240,
        );
        // Cradle U-arc and stem
        rect(buf, cx - s(4), cy - s(1), cx - s(4) + t, cy + s(2), 230);
        rect(buf, cx + s(4) - t, cy - s(1), cx + s(4), cy + s(2), 230);
        rect(buf, cx - s(4), cy + s(2) - t, cx + s(4), cy + s(2), 230);
        rect(buf, cx - t / 2, cy + s(2), cx - t / 2 + t, cy + s(5), 235);
        rect(buf, cx - s(3), cy + s(5) - t, cx + s(3), cy + s(5), 235);
        // Diagonal slash across the icon
        let half = s(5).max(4);
        for d in -half..=half {
            let sx = cx + d;
            let sy = cy + d;
            rect(buf, sx, sy, sx + t, sy + t, 255);
        }
    }

    fn render_strip(st: &mut StripState) {
        let sys_light = is_taskbar_light_theme();
        st.light_theme = match st.bg {
            StripBackground::Light => true,
            StripBackground::Dark | StripBackground::Accent | StripBackground::Transparent => false,
            StripBackground::Auto => sys_light,
        };
        let extra_chips = build_extra_chips(
            &st.telemetry,
            st.mic_muted,
            st.show_cpu_ram,
            st.show_gpu_temp,
            st.show_mic_mute,
            st.light_theme,
        );
        if !st.enabled || (st.items.is_empty() && extra_chips.is_empty()) {
            if st.visible {
                // SAFETY: Valid HWNDs owned by this thread.
                unsafe {
                    let _ = ShowWindow(st.strip_hwnd, SW_HIDE);
                    let _ = ShowWindow(st.card_hwnd, SW_HIDE);
                }
                st.visible = false;
                st.hovered_idx = None;
                st.pinned_idx = None;
            }
            return;
        }

        // SAFETY: Standard Win32 screen dimension queries.
        let (scr_w, scr_h) = unsafe {
            (
                GetSystemMetrics(SM_CXSCREEN).max(640),
                GetSystemMetrics(SM_CYSCREEN).max(480),
            )
        };

        let layout = find_taskbar_layout(st.uia.as_ref());
        let dpi = layout.as_ref().map(|l| l.dpi).unwrap_or(st.dpi.max(96));
        st.dpi = dpi;

        let is_transparent = st.bg == StripBackground::Transparent;
        let draw_capsule = !is_transparent;

        let bar_h = layout
            .as_ref()
            .map(|l| l.tray_rc.bottom - l.tray_rc.top)
            .unwrap_or_else(|| scale(48, dpi));
        let item_h = (bar_h - scale(6, dpi)).clamp(scale(28, dpi), scale(42, dpi));
        let outer_pad = if draw_capsule {
            scale(6, dpi)
        } else {
            scale(4, dpi)
        };
        let pad_x = scale(8, dpi);
        let gap = scale(4, dpi);
        let glyph_w = scale(15, dpi);
        let glyph_gap = scale(6, dpi);
        let chip_pad_x = scale(7, dpi);
        let chip_inner_gap = scale(4, dpi);
        let sep_w = scale(1, dpi);
        let sep_gap = scale(6, dpi);

        let font = create_font(w!("Segoe UI Variable Text"), -scale(13, dpi), false);
        let font_bold = create_font(w!("Segoe UI Variable Text"), -scale(12, dpi), true);
        let font_small = create_font(w!("Segoe UI Variable Text"), -scale(10, dpi), true);

        // Compute exact per-item widths using GDI text measurement so text never overlaps
        let mut labels: Vec<String> = Vec::with_capacity(st.items.len());
        st.item_rects.clear();
        let mut cursor_x = outer_pad;
        for item in &st.items {
            let label = if item.charging {
                format!("{}%⚡", item.percent)
            } else {
                format!("{}%", item.percent)
            };
            let text_w = measure_text_width(font, &label) + scale(3, dpi);
            let iw = pad_x + glyph_w + glyph_gap + text_w + pad_x;
            st.item_rects.push((cursor_x, cursor_x + iw));
            labels.push(label);
            cursor_x += iw + gap;
        }

        let sep_x = if !st.items.is_empty() && !extra_chips.is_empty() {
            let sx = cursor_x + sep_gap / 2;
            cursor_x += sep_gap + sep_w + sep_gap;
            Some(sx)
        } else {
            None
        };

        struct ExtraChipLayout {
            x0: i32,
            x1: i32,
            label_w: i32,
        }
        let mut extra_layouts: Vec<ExtraChipLayout> = Vec::with_capacity(extra_chips.len());
        let mic_glyph_w = scale(12, dpi);
        for chip in &extra_chips {
            let (cw, label_w) = match chip {
                StripChip::MicMuted => {
                    let tw = measure_text_width(font_bold, "MIC");
                    (
                        chip_pad_x + mic_glyph_w + chip_inner_gap + tw + chip_pad_x,
                        tw,
                    )
                }
                StripChip::Metric { label, value, .. } => {
                    let lw = measure_text_width(font_small, label);
                    let vw = measure_text_width(font_bold, value);
                    (chip_pad_x + lw + chip_inner_gap + vw + chip_pad_x, lw)
                }
            };
            extra_layouts.push(ExtraChipLayout {
                x0: cursor_x,
                x1: cursor_x + cw,
                label_w,
            });
            cursor_x += cw + gap;
        }

        let strip_w = (cursor_x - gap + outer_pad).max(scale(56, dpi));
        let strip_h = item_h;

        let margin = scale(10, dpi);
        let (auto_x, auto_y) = if let Some(ref l) = layout {
            let ax = if l.is_floating_dock {
                let right_candidate = l.real_tray_right + margin;
                if right_candidate + strip_w <= l.tray_rc.right - margin {
                    right_candidate
                } else {
                    (l.real_tray_left - strip_w - margin).max(l.tray_rc.left + margin)
                }
            } else {
                (l.real_tray_left - strip_w - scale(8, dpi)).max(l.tray_rc.left + margin)
            };
            let ay = l.tray_rc.top + ((l.tray_rc.bottom - l.tray_rc.top) - strip_h) / 2;
            (ax, ay)
        } else {
            // Taskbar auto-hidden or fullscreen game: stay anchored in bottom-right corner
            (scr_w - strip_w - margin, scr_h - strip_h - margin)
        };

        let (raw_x, raw_y) = st.user_pos_override.unwrap_or((auto_x, auto_y));
        let max_x = (scr_w - strip_w - scale(4, dpi)).max(scale(4, dpi));
        let max_y = (scr_h - strip_h - scale(4, dpi)).max(scale(4, dpi));
        let x = raw_x.clamp(scale(4, dpi), max_x);
        let y = raw_y.clamp(scale(4, dpi), max_y);

        // Render ARGB surface
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: strip_w,
                biHeight: -strip_h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let (fg_r, fg_g, fg_b) = if st.light_theme {
            (24u8, 24u8, 24u8)
        } else {
            (245u8, 245u8, 245u8)
        };
        let (hov_r, hov_g, hov_b, hov_a) = if st.light_theme {
            (0u8, 0u8, 0u8, 20u8)
        } else {
            (255u8, 255u8, 255u8, 28u8)
        };

        // SAFETY: Creating offscreen DIB, drawing into it, and pushing via `UpdateLayeredWindow`.
        unsafe {
            let screen_dc = GetDC(HWND::default());
            let mem_dc = CreateCompatibleDC(screen_dc);
            let mut bits: *mut c_void = std::ptr::null_mut();
            if let Ok(bmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                if !bmp.is_invalid() && !bits.is_null() {
                    let old_bmp = SelectObject(mem_dc, bmp);
                    let pixels = std::slice::from_raw_parts_mut(
                        bits as *mut u8,
                        (strip_w * strip_h * 4) as usize,
                    );
                    pixels.fill(0);

                    if draw_capsule {
                        let (br, bg_c, bb, ba) = match st.bg {
                            StripBackground::Light => (242u8, 243u8, 247u8, 236u8),
                            StripBackground::Accent => match st.theme {
                                Theme::Fusion => (54u8, 26u8, 12u8, 232u8),
                                Theme::Cyber => (10u8, 42u8, 52u8, 232u8),
                                Theme::Crimson => (56u8, 14u8, 24u8, 232u8),
                                Theme::Violet => (38u8, 20u8, 58u8, 232u8),
                            },
                            StripBackground::Auto if sys_light => (242u8, 243u8, 247u8, 236u8),
                            _ => (34u8, 34u8, 38u8, 232u8),
                        };
                        fill_round_rect_argb(
                            pixels,
                            strip_w,
                            strip_h,
                            0,
                            0,
                            strip_w,
                            strip_h,
                            strip_h / 2,
                            br,
                            bg_c,
                            bb,
                            ba,
                        );
                    } else {
                        // Transparent mode: fill with minimal alpha (1/255) across the full capsule
                        // so the user can always grab and drag it anywhere with LMB (no click-through).
                        let drag_alpha = if st.dragging { 72u8 } else { 1u8 };
                        fill_round_rect_argb(
                            pixels,
                            strip_w,
                            strip_h,
                            0,
                            0,
                            strip_w,
                            strip_h,
                            strip_h / 2,
                            20,
                            20,
                            24,
                            drag_alpha,
                        );
                    }

                    for (i, item) in st.items.iter().enumerate() {
                        let (ix0, ix1) = st.item_rects[i];
                        let is_active = st.hovered_idx == Some(i) || st.pinned_idx == Some(i);
                        let pill_pad_y = scale(3, dpi);
                        let pill_r = (strip_h - pill_pad_y * 2) / 2;
                        if is_active {
                            fill_round_rect_argb(
                                pixels,
                                strip_w,
                                strip_h,
                                ix0,
                                pill_pad_y,
                                ix1,
                                strip_h - pill_pad_y,
                                pill_r,
                                hov_r,
                                hov_g,
                                hov_b,
                                hov_a,
                            );
                        }

                        let (gr, gg, gb) = if item.percent <= 20 || item.charging {
                            accent_rgb(item.percent, item.charging, st.light_theme)
                        } else {
                            (fg_r, fg_g, fg_b)
                        };

                        let gcx = ix0 + pad_x + glyph_w / 2;
                        let gcy = strip_h / 2;
                        if is_transparent {
                            draw_device_glyph_argb(
                                pixels,
                                strip_w,
                                strip_h,
                                gcx + 1,
                                gcy + 1,
                                dpi,
                                item.kind,
                                0,
                                0,
                                0,
                            );
                        }
                        draw_device_glyph_argb(
                            pixels, strip_w, strip_h, gcx, gcy, dpi, item.kind, gr, gg, gb,
                        );

                        let tx0 = ix0 + pad_x + glyph_w + glyph_gap;
                        let (tr, tg, tb) = if item.percent <= 20 {
                            (255u8, 86u8, 86u8)
                        } else {
                            (fg_r, fg_g, fg_b)
                        };
                        if is_transparent {
                            draw_text_argb(
                                pixels,
                                strip_w,
                                strip_h,
                                &labels[i],
                                font,
                                tx0 + 1,
                                1,
                                ix1 - pad_x + scale(3, dpi),
                                strip_h + 1,
                                0,
                                0,
                                0,
                            );
                        }
                        draw_text_argb(
                            pixels,
                            strip_w,
                            strip_h,
                            &labels[i],
                            font,
                            tx0,
                            0,
                            ix1 - pad_x + scale(2, dpi),
                            strip_h,
                            tr,
                            tg,
                            tb,
                        );
                    }

                    if let Some(sx) = sep_x {
                        let sep_pad_y = scale(7, dpi);
                        let (sr, sg, sb, sa) = if st.light_theme {
                            (0u8, 0u8, 0u8, 42u8)
                        } else {
                            (255u8, 255u8, 255u8, 42u8)
                        };
                        for py in sep_pad_y..(strip_h - sep_pad_y) {
                            for px in sx..(sx + sep_w) {
                                blend_px(pixels, strip_w, strip_h, px, py, sr, sg, sb, sa);
                            }
                        }
                    }

                    let muted_label_rgb = if st.light_theme {
                        (96u8, 102u8, 114u8)
                    } else {
                        (164u8, 170u8, 184u8)
                    };
                    let chip_pill_y = scale(4, dpi);
                    let chip_pill_r = ((strip_h - chip_pill_y * 2) / 2).max(2);

                    for (chip, lo) in extra_chips.iter().zip(extra_layouts.iter()) {
                        match chip {
                            StripChip::MicMuted => {
                                fill_round_rect_argb(
                                    pixels,
                                    strip_w,
                                    strip_h,
                                    lo.x0,
                                    chip_pill_y,
                                    lo.x1,
                                    strip_h - chip_pill_y,
                                    chip_pill_r,
                                    255,
                                    59,
                                    92,
                                    226,
                                );
                                let gcx = lo.x0 + chip_pad_x + mic_glyph_w / 2;
                                let gcy = strip_h / 2;
                                draw_mic_off_glyph_argb(
                                    pixels, strip_w, strip_h, gcx, gcy, dpi, 255, 255, 255,
                                );
                                let tx0 = lo.x0 + chip_pad_x + mic_glyph_w + chip_inner_gap;
                                draw_text_argb(
                                    pixels,
                                    strip_w,
                                    strip_h,
                                    "MIC",
                                    font_bold,
                                    tx0,
                                    0,
                                    lo.x1 - chip_pad_x + scale(2, dpi),
                                    strip_h,
                                    255,
                                    255,
                                    255,
                                );
                            }
                            StripChip::Metric {
                                label,
                                value,
                                value_rgb: (vr, vg, vb),
                            } => {
                                let lx0 = lo.x0 + chip_pad_x;
                                let vx0 = lx0 + lo.label_w + chip_inner_gap;
                                if is_transparent {
                                    draw_text_argb(
                                        pixels,
                                        strip_w,
                                        strip_h,
                                        label,
                                        font_small,
                                        lx0 + 1,
                                        1,
                                        vx0 + 1,
                                        strip_h + 1,
                                        0,
                                        0,
                                        0,
                                    );
                                    draw_text_argb(
                                        pixels,
                                        strip_w,
                                        strip_h,
                                        value,
                                        font_bold,
                                        vx0 + 1,
                                        1,
                                        lo.x1 - chip_pad_x + scale(3, dpi),
                                        strip_h + 1,
                                        0,
                                        0,
                                        0,
                                    );
                                }
                                draw_text_argb(
                                    pixels,
                                    strip_w,
                                    strip_h,
                                    label,
                                    font_small,
                                    lx0,
                                    0,
                                    vx0,
                                    strip_h,
                                    muted_label_rgb.0,
                                    muted_label_rgb.1,
                                    muted_label_rgb.2,
                                );
                                draw_text_argb(
                                    pixels,
                                    strip_w,
                                    strip_h,
                                    value,
                                    font_bold,
                                    vx0,
                                    0,
                                    lo.x1 - chip_pad_x + scale(2, dpi),
                                    strip_h,
                                    *vr,
                                    *vg,
                                    *vb,
                                );
                            }
                        }
                    }

                    let pt_dst = POINT { x, y };
                    let sz = SIZE {
                        cx: strip_w,
                        cy: strip_h,
                    };
                    let pt_src = POINT { x: 0, y: 0 };
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    let _ = UpdateLayeredWindow(
                        st.strip_hwnd,
                        screen_dc,
                        Some(&pt_dst),
                        Some(&sz),
                        mem_dc,
                        Some(&pt_src),
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    );

                    SelectObject(mem_dc, old_bmp);
                    let _ = DeleteObject(bmp);
                }
            }
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(HWND::default(), screen_dc);
            let _ = DeleteObject(font);
            let _ = DeleteObject(font_bold);
            let _ = DeleteObject(font_small);
        }

        st.last_bounds = (x, y, strip_w, strip_h);
        if !st.visible {
            // SAFETY: Show topmost non-activating strip window above taskbar.
            unsafe {
                let _ = SetWindowPos(
                    st.strip_hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    strip_w,
                    strip_h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            st.visible = true;
        } else {
            // Keep z-order above taskbar
            // SAFETY: Reposition without activating.
            unsafe {
                let _ = SetWindowPos(
                    st.strip_hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    strip_w,
                    strip_h,
                    SWP_NOACTIVATE,
                );
            }
        }

        // Refresh hover card if open
        if let Some(idx) = st.pinned_idx.or(st.hovered_idx) {
            if idx < st.items.len() {
                show_card_for(st, idx);
            } else {
                hide_card(st);
            }
        }
    }

    fn show_card_for(st: &StripState, idx: usize) {
        if idx >= st.items.len() || idx >= st.item_rects.len() {
            return;
        }
        let dpi = st.dpi;
        let card_w = scale(300, dpi);
        let card_h = scale(214, dpi);
        let (sx, sy, _, _) = st.last_bounds;
        let (ix0, ix1) = st.item_rects[idx];
        let item_cx = sx + (ix0 + ix1) / 2;

        // SAFETY: Standard Win32 screen dimension queries.
        let (scr_w, scr_h) =
            unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let margin = scale(10, dpi);
        let cx = (item_cx - card_w / 2).clamp(margin, (scr_w - card_w - margin).max(margin));
        let cy = if sy > card_h + margin {
            sy - card_h - margin
        } else {
            (sy + scale(46, dpi)).min(scr_h - card_h - margin)
        };

        // SAFETY: Positioning and showing our non-activating popup hover card.
        unsafe {
            let _ = SetWindowPos(
                st.card_hwnd,
                HWND_TOPMOST,
                cx,
                cy,
                card_w,
                card_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(st.card_hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(st.card_hwnd, None, true);
        }
    }

    fn hide_card(st: &StripState) {
        // SAFETY: Valid HWND owned by this thread.
        unsafe {
            let _ = ShowWindow(st.card_hwnd, SW_HIDE);
        }
    }

    fn paint_card(hwnd: HWND) {
        let mut ps = PAINTSTRUCT::default();
        // SAFETY: Standard Win32 `WM_PAINT` BeginPaint/EndPaint pair.
        let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
        if hdc.is_invalid() {
            return;
        }

        STATE.with(|cell| {
            let borrow = cell.borrow();
            let Some(st) = borrow.as_ref() else {
                return;
            };
            let Some(idx) = st.pinned_idx.or(st.hovered_idx) else {
                return;
            };
            let Some(item) = st.items.get(idx) else {
                return;
            };

            let dpi = st.dpi;
            let light = st.light_theme;
            let mut rc = RECT::default();
            // SAFETY: Valid `hwnd` and writable `rc`.
            let _ = unsafe { GetWindowRect(hwnd, &mut rc) };
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;

            let bg_col = if light {
                colorref(246, 246, 248)
            } else {
                colorref(28, 28, 32)
            };
            let border_col = if light {
                colorref(210, 212, 218)
            } else {
                colorref(56, 58, 66)
            };
            let fg_col = if light {
                colorref(22, 22, 26)
            } else {
                colorref(244, 245, 248)
            };
            let muted_col = if light {
                colorref(105, 110, 120)
            } else {
                colorref(154, 160, 174)
            };
            let track_col = if light {
                colorref(224, 226, 232)
            } else {
                colorref(48, 50, 58)
            };
            let chart_bg = if light {
                colorref(236, 238, 243)
            } else {
                colorref(20, 21, 25)
            };
            let (ar, ag, ab) = accent_rgb(item.percent, item.charging, light);
            let acc_col = colorref(ar, ag, ab);

            // SAFETY: All GDI objects created below are deleted before returning.
            unsafe {
                let bg_brush: HBRUSH = CreateSolidBrush(bg_col);
                let full_rc = RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                };
                FillRect(hdc, &full_rc, bg_brush);
                let _ = DeleteObject(bg_brush);

                // Subtle 1px outer border
                let border_pen: HPEN = CreatePen(PS_SOLID, 1, border_col);
                let old_pen = SelectObject(hdc, border_pen);
                let null_brush = CreateSolidBrush(bg_col);
                let old_br = SelectObject(hdc, null_brush);
                let _ = RoundRect(hdc, 0, 0, w, h, scale(12, dpi), scale(12, dpi));
                SelectObject(hdc, old_br);
                let _ = DeleteObject(null_brush);

                SetBkMode(hdc, TRANSPARENT);
                let pad = scale(14, dpi);

                // Header: device name + connection badge
                let f_title = create_font(w!("Segoe UI Variable Text"), -scale(14, dpi), true);
                let f_small = create_font(w!("Segoe UI Variable Text"), -scale(11, dpi), false);
                let f_big = create_font(w!("Segoe UI Variable Display"), -scale(28, dpi), true);

                let old_font = SelectObject(hdc, f_title);
                SetTextColor(hdc, fg_col);
                let mut name_w = to_wide_chars(&item.name);
                let mut r_name = RECT {
                    left: pad,
                    top: pad,
                    right: w - pad - scale(76, dpi),
                    bottom: pad + scale(20, dpi),
                };
                DrawTextW(
                    hdc,
                    &mut name_w,
                    &mut r_name,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );

                SelectObject(hdc, f_small);
                SetTextColor(hdc, muted_col);
                let mut conn_w = to_wide_chars(&item.connection);
                let mut r_conn = RECT {
                    left: w - pad - scale(84, dpi),
                    top: pad,
                    right: w - pad,
                    bottom: pad + scale(20, dpi),
                };
                DrawTextW(
                    hdc,
                    &mut conn_w,
                    &mut r_conn,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );

                // Big percentage + ETA / status
                SelectObject(hdc, f_big);
                SetTextColor(hdc, acc_col);
                let pct_str = format!("{}%", item.percent);
                let mut pct_w = to_wide_chars(&pct_str);
                let mut r_pct = RECT {
                    left: pad,
                    top: pad + scale(24, dpi),
                    right: pad + scale(96, dpi),
                    bottom: pad + scale(58, dpi),
                };
                DrawTextW(
                    hdc,
                    &mut pct_w,
                    &mut r_pct,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );

                SelectObject(hdc, f_small);
                SetTextColor(hdc, muted_col);
                let status_str = match item.estimated_minutes {
                    Some(m) if m > 0 => format_eta(st.lang, m, item.charging),
                    _ => format_status_fallback(st.lang, item.charging).to_string(),
                };
                let mut status_w = to_wide_chars(&status_str);
                let mut r_status = RECT {
                    left: pad + scale(90, dpi),
                    top: pad + scale(32, dpi),
                    right: w - pad,
                    bottom: pad + scale(54, dpi),
                };
                DrawTextW(
                    hdc,
                    &mut status_w,
                    &mut r_status,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );

                // Progress bar
                let bar_y0 = pad + scale(64, dpi);
                let bar_h = scale(8, dpi);
                let bar_w = w - pad * 2;
                let track_br = CreateSolidBrush(track_col);
                let track_pen = CreatePen(PS_SOLID, 1, track_col);
                let old_track_pen = SelectObject(hdc, track_pen);
                let old_track_br = SelectObject(hdc, track_br);
                let _ = RoundRect(hdc, pad, bar_y0, pad + bar_w, bar_y0 + bar_h, bar_h, bar_h);
                SelectObject(hdc, old_track_br);
                SelectObject(hdc, old_track_pen);
                let _ = DeleteObject(track_br);
                let _ = DeleteObject(track_pen);
                let fill_w = ((bar_w as u32 * item.percent as u32) / 100) as i32;
                if fill_w > 2 {
                    let acc_br = CreateSolidBrush(acc_col);
                    let acc_pen = CreatePen(PS_SOLID, 1, acc_col);
                    let old_acc_pen = SelectObject(hdc, acc_pen);
                    let old_acc_br = SelectObject(hdc, acc_br);
                    let _ = RoundRect(
                        hdc,
                        pad,
                        bar_y0,
                        pad + fill_w.max(bar_h),
                        bar_y0 + bar_h,
                        bar_h,
                        bar_h,
                    );
                    SelectObject(hdc, old_acc_br);
                    SelectObject(hdc, old_acc_pen);
                    let _ = DeleteObject(acc_br);
                    let _ = DeleteObject(acc_pen);
                }

                // 12-hour history chart box
                let cx0 = pad;
                let cy0 = bar_y0 + bar_h + scale(12, dpi);
                let cx1 = w - pad;
                let cy1 = h - pad - scale(16, dpi);
                let c_br = CreateSolidBrush(chart_bg);
                let c_pen = CreatePen(PS_SOLID, 1, border_col);
                let old_c_pen = SelectObject(hdc, c_pen);
                let old_c_br = SelectObject(hdc, c_br);
                let _ = RoundRect(hdc, cx0, cy0, cx1, cy1, scale(6, dpi), scale(6, dpi));
                SelectObject(hdc, old_c_br);
                let _ = DeleteObject(c_br);

                // Midline 50% grid
                let mid_y = (cy0 + cy1) / 2;
                let _ = MoveToEx(hdc, cx0 + 2, mid_y, None);
                let _ = LineTo(hdc, cx1 - 2, mid_y);
                SelectObject(hdc, old_c_pen);
                let _ = DeleteObject(c_pen);

                // Plot 12h polyline
                let now = now_unix_secs();
                let start_ts = now.saturating_sub(HISTORY_WINDOW_SECS);
                let plot_w = (cx1 - cx0 - scale(8, dpi)).max(1);
                let plot_h = (cy1 - cy0 - scale(8, dpi)).max(1);
                let px_left = cx0 + scale(4, dpi);
                let py_bottom = cy1 - scale(4, dpi);

                let line_pen = CreatePen(PS_SOLID, scale(2, dpi).max(2), acc_col);
                let old_line_pen = SelectObject(hdc, line_pen);

                let span_secs = item
                    .samples
                    .first()
                    .zip(item.samples.last())
                    .map(|(a, b)| b.timestamp_secs.saturating_sub(a.timestamp_secs))
                    .unwrap_or(0);
                let cur_y = py_bottom - ((item.percent as i32 * plot_h) / 100);

                if item.samples.len() >= 2 && span_secs >= 900 {
                    let mut first = true;
                    for s in &item.samples {
                        let rel = s
                            .timestamp_secs
                            .saturating_sub(start_ts)
                            .min(HISTORY_WINDOW_SECS);
                        let px = px_left + ((rel * plot_w as u64) / HISTORY_WINDOW_SECS) as i32;
                        let py = py_bottom - ((s.percent as i32 * plot_h) / 100);
                        if first {
                            let _ = MoveToEx(hdc, px, py, None);
                            first = false;
                        } else {
                            let _ = LineTo(hdc, px, py);
                        }
                    }
                    let _ = LineTo(hdc, px_left + plot_w, cur_y);
                } else {
                    // Less than 15 minutes of history yet: draw a clean full-width reference line
                    let _ = MoveToEx(hdc, px_left, cur_y, None);
                    let _ = LineTo(hdc, px_left + plot_w, cur_y);
                }
                // Highlight current-level dot at the right edge ("Now")
                let dot_r = scale(3, dpi).max(3);
                let dot_br = CreateSolidBrush(acc_col);
                let old_dot_br = SelectObject(hdc, dot_br);
                let _ = Ellipse(
                    hdc,
                    px_left + plot_w - dot_r,
                    cur_y - dot_r,
                    px_left + plot_w + dot_r,
                    cur_y + dot_r,
                );
                SelectObject(hdc, old_dot_br);
                let _ = DeleteObject(dot_br);
                SelectObject(hdc, old_line_pen);
                let _ = DeleteObject(line_pen);

                // Chart axis footer labels (-12h .. Now)
                let (lbl_left, lbl_right) = format_chart_labels(st.lang);
                SelectObject(hdc, f_small);
                SetTextColor(hdc, muted_col);
                let mut l_w = to_wide_chars(lbl_left);
                let mut r_l = RECT {
                    left: cx0,
                    top: cy1 + scale(2, dpi),
                    right: cx0 + scale(60, dpi),
                    bottom: h - scale(4, dpi),
                };
                DrawTextW(
                    hdc,
                    &mut l_w,
                    &mut r_l,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );

                let mut r_w = to_wide_chars(lbl_right);
                let mut r_r = RECT {
                    left: cx1 - scale(60, dpi),
                    top: cy1 + scale(2, dpi),
                    right: cx1,
                    bottom: h - scale(4, dpi),
                };
                DrawTextW(
                    hdc,
                    &mut r_w,
                    &mut r_r,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );

                SelectObject(hdc, old_font);
                SelectObject(hdc, old_pen);
                let _ = DeleteObject(f_title);
                let _ = DeleteObject(f_small);
                let _ = DeleteObject(f_big);
                let _ = DeleteObject(border_pen);
            }
        });

        // SAFETY: Pairs with `BeginPaint` above.
        unsafe {
            let _ = EndPaint(hwnd, &ps);
        }
    }

    fn hit_test(st: &StripState, x: i32) -> Option<usize> {
        st.item_rects.iter().position(|&(x0, x1)| x >= x0 && x < x1)
    }

    unsafe extern "system" fn strip_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_APP_SYNC => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        let (
                            enabled,
                            lang,
                            bg,
                            theme,
                            saved_pos,
                            items,
                            telemetry,
                            mic_muted,
                            show_cpu_ram,
                            show_gpu_temp,
                            show_mic_mute,
                        ) = {
                            let guard = st.snapshot.lock().unwrap_or_else(|e| e.into_inner());
                            (
                                guard.enabled,
                                guard.lang,
                                guard.bg,
                                guard.theme,
                                guard.saved_pos,
                                guard.items.clone(),
                                guard.telemetry.clone(),
                                guard.mic_muted,
                                guard.show_cpu_ram,
                                guard.show_gpu_temp,
                                guard.show_mic_mute,
                            )
                        };
                        st.enabled = enabled;
                        st.lang = lang;
                        st.bg = bg;
                        st.theme = theme;
                        if !st.dragging {
                            st.user_pos_override = saved_pos;
                        }
                        st.items = items;
                        st.telemetry = telemetry;
                        st.mic_muted = mic_muted;
                        st.show_cpu_ram = show_cpu_ram;
                        st.show_gpu_temp = show_gpu_temp;
                        st.show_mic_mute = show_mic_mute;
                        render_strip(st);
                    }
                });
                LRESULT(0)
            }
            WM_APP_QUIT => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow().as_ref() {
                        // SAFETY: Destroying thread-owned windows on shutdown.
                        unsafe {
                            let _ = KillTimer(hwnd, TIMER_POLL_ID);
                            let _ = KillTimer(hwnd, TIMER_HOVER_HIDE_ID);
                            let _ = DestroyWindow(st.card_hwnd);
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                });
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == TIMER_POLL_ID {
                    STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            render_strip(st);
                        }
                    });
                } else if wparam.0 == TIMER_HOVER_HIDE_ID {
                    // SAFETY: Kill one-shot hide timer.
                    unsafe {
                        let _ = KillTimer(hwnd, TIMER_HOVER_HIDE_ID);
                    }
                    STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            if st.hovered_idx.is_none() && st.pinned_idx.is_none() {
                                hide_card(st);
                            }
                        }
                    });
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if st.dragging {
                            let mut pt = POINT::default();
                            // SAFETY: Retrieving global cursor position during active LMB drag.
                            if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                                let dx = pt.x - st.drag_start_cursor.0;
                                let dy = pt.y - st.drag_start_cursor.1;
                                if dx.abs() >= 5 || dy.abs() >= 5 {
                                    st.drag_moved = true;
                                }
                                if st.drag_moved {
                                    st.user_pos_override =
                                        Some((st.drag_start_win.0 + dx, st.drag_start_win.1 + dy));
                                    render_strip(st);
                                }
                            }
                            return;
                        }
                        if !st.tracking_mouse {
                            let mut tme = TRACKMOUSEEVENT {
                                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_LEAVE,
                                hwndTrack: hwnd,
                                dwHoverTime: 0,
                            };
                            // SAFETY: `tme` is properly initialized with `hwnd`.
                            let _ = unsafe { TrackMouseEvent(&mut tme) };
                            st.tracking_mouse = true;
                        }
                        let hit = hit_test(st, x);
                        if hit != st.hovered_idx {
                            st.hovered_idx = hit;
                            // SAFETY: Cancel any pending hide delay when hovering again.
                            unsafe {
                                let _ = KillTimer(hwnd, TIMER_HOVER_HIDE_ID);
                            }
                            render_strip(st);
                            if let Some(idx) = hit {
                                show_card_for(st, idx);
                            } else if st.pinned_idx.is_none() {
                                hide_card(st);
                            }
                        }
                    }
                });
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        st.tracking_mouse = false;
                        st.hovered_idx = None;
                        render_strip(st);
                        if st.pinned_idx.is_none() {
                            // Short 180ms grace before hiding hover card
                            // SAFETY: Standard Win32 timer on owned window.
                            unsafe {
                                let _ = SetTimer(hwnd, TIMER_HOVER_HIDE_ID, 180, None);
                            }
                        }
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        let mut pt = POINT::default();
                        // SAFETY: Capture mouse to distinguish click vs horizontal drag.
                        unsafe {
                            let _ = GetCursorPos(&mut pt);
                            SetCapture(hwnd);
                        }
                        st.dragging = true;
                        st.drag_moved = false;
                        st.drag_start_cursor = (pt.x, pt.y);
                        st.drag_start_win = (st.last_bounds.0, st.last_bounds.1);
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let mut pos_cb: Option<(PosChangedCallback, (i32, i32))> = None;
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if st.dragging {
                            // SAFETY: Releases mouse capture acquired in `WM_LBUTTONDOWN`.
                            unsafe {
                                let _ = ReleaseCapture();
                            }
                            let was_drag = st.drag_moved;
                            st.dragging = false;
                            st.drag_moved = false;
                            if was_drag {
                                let final_pos = (st.last_bounds.0, st.last_bounds.1);
                                st.user_pos_override = Some(final_pos);
                                render_strip(st);
                                pos_cb = Some((Arc::clone(&st.on_pos_changed), final_pos));
                            } else {
                                let hit = hit_test(st, x);
                                if st.pinned_idx == hit {
                                    st.pinned_idx = None;
                                    if st.hovered_idx.is_none() {
                                        hide_card(st);
                                    }
                                } else {
                                    st.pinned_idx = hit;
                                    if let Some(idx) = hit {
                                        show_card_for(st, idx);
                                    }
                                }
                                render_strip(st);
                            }
                        }
                    }
                });
                if let Some((cb, final_pos)) = pos_cb {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        cb(Some(final_pos));
                    }));
                }
                LRESULT(0)
            }
            WM_CAPTURECHANGED_MSG => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if st.dragging {
                            st.dragging = false;
                            st.drag_moved = false;
                            render_strip(st);
                        }
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK | WM_RBUTTONUP => {
                let open_cb = STATE.with(|cell| {
                    cell.borrow_mut().as_mut().map(|st| {
                        st.pinned_idx = None;
                        hide_card(st);
                        Arc::clone(&st.on_open_main)
                    })
                });
                if let Some(cb) = open_cb {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cb()));
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                // SAFETY: Terminates the widget thread's message loop cleanly.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            // SAFETY: Default handling for all other messages.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    unsafe extern "system" fn card_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_PAINT => {
                paint_card(hwnd);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let open_cb = STATE.with(|cell| {
                    cell.borrow_mut().as_mut().map(|st| {
                        st.pinned_idx = None;
                        hide_card(st);
                        Arc::clone(&st.on_open_main)
                    })
                });
                if let Some(cb) = open_cb {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cb()));
                }
                LRESULT(0)
            }
            // SAFETY: Default handling for all other messages.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    struct ComInitGuard(bool);

    impl Drop for ComInitGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: Matches a successful `CoInitializeEx` call on this thread.
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    pub fn run_widget_loop(
        snapshot: Arc<Mutex<WidgetSnapshot>>,
        strip_hwnd_out: Arc<AtomicIsize>,
        shutdown_flag: Arc<AtomicBool>,
        on_open_main: Arc<dyn Fn() + Send + Sync>,
        on_pos_changed: PosChangedCallback,
    ) {
        // SAFETY: Registers two private window classes and creates hidden popup windows on
        // this dedicated Win32 GUI thread.
        unsafe {
            let _com_guard = ComInitGuard(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
            let uia: Option<IUIAutomation> =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();

            let hinst = GetModuleHandleW(PCWSTR::null()).unwrap_or_default();

            let strip_class = w!("DeviceHUB_TaskbarStrip_v1");
            let card_class = w!("DeviceHUB_TaskbarCard_v1");

            let wc_strip = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(strip_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: strip_class,
                ..Default::default()
            };
            RegisterClassW(&wc_strip);

            let wc_card = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(card_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: card_class,
                ..Default::default()
            };
            RegisterClassW(&wc_card);

            let Ok(strip_hwnd) = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                strip_class,
                w!("DeviceHUB Battery Strip"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                HWND::default(),
                None,
                hinst,
                None,
            ) else {
                log::warn!("Failed to create taskbar battery strip window");
                return;
            };

            let Ok(card_hwnd) = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                card_class,
                w!("DeviceHUB Battery Card"),
                WS_POPUP,
                0,
                0,
                300,
                214,
                HWND::default(),
                None,
                hinst,
                None,
            ) else {
                log::warn!("Failed to create taskbar battery hover card window");
                let _ = DestroyWindow(strip_hwnd);
                return;
            };

            // Apply Windows 11 rounded corners + shadow to the hover card
            let corner_pref = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                card_hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const c_void,
                std::mem::size_of_val(&corner_pref) as u32,
            );

            STATE.with(|cell| {
                *cell.borrow_mut() = Some(StripState {
                    snapshot,
                    on_open_main,
                    on_pos_changed,
                    uia,
                    strip_hwnd,
                    card_hwnd,
                    items: Vec::new(),
                    item_rects: Vec::new(),
                    telemetry: SystemTelemetry::default(),
                    mic_muted: false,
                    show_cpu_ram: false,
                    show_gpu_temp: false,
                    show_mic_mute: true,
                    enabled: false,
                    lang: Language::Uk,
                    bg: StripBackground::Dark,
                    theme: Theme::Fusion,
                    dpi: 96,
                    light_theme: false,
                    hovered_idx: None,
                    pinned_idx: None,
                    tracking_mouse: false,
                    last_bounds: (0, 0, 0, 0),
                    visible: false,
                    user_pos_override: None,
                    dragging: false,
                    drag_moved: false,
                    drag_start_cursor: (0, 0),
                    drag_start_win: (0, 0),
                });
            });

            strip_hwnd_out.store(strip_hwnd.0 as isize, Ordering::SeqCst);

            // Poll taskbar geometry / fullscreen state every 1000ms
            let _ = SetTimer(strip_hwnd, TIMER_POLL_ID, 1000, None);
            // Trigger initial sync
            let _ = PostMessageW(strip_hwnd, WM_APP_SYNC, WPARAM(0), LPARAM(0));

            if shutdown_flag.load(Ordering::SeqCst) {
                let _ = PostMessageW(strip_hwnd, WM_APP_QUIT, WPARAM(0), LPARAM(0));
            }

            let mut msg = MSG::default();
            loop {
                let ret = GetMessageW(&mut msg, HWND::default(), 0, 0);
                if ret.0 <= 0 {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            strip_hwnd_out.store(0, Ordering::SeqCst);
            STATE.with(|cell| {
                *cell.borrow_mut() = None;
            });
        }
    }

    const DEFAULT_TELEM_X: i32 = 18;
    const DEFAULT_TELEM_Y: i32 = 18;
    const TIMER_TELEM_ZORDER_ID: usize = 3;

    struct TelemetryState {
        snapshot: Arc<Mutex<TelemetryOverlaySnapshot>>,
        on_pos_changed: PosChangedCallback,
        hwnd: HWND,
        enabled: bool,
        show_cpu_ram: bool,
        show_gpu_temp: bool,
        telemetry: SystemTelemetry,
        bg: StripBackground,
        theme: Theme,
        dpi: u32,
        light_theme: bool,
        visible: bool,
        last_bounds: (i32, i32, i32, i32),
        user_pos_override: Option<(i32, i32)>,
        dragging: bool,
        drag_moved: bool,
        drag_start_cursor: (i32, i32),
        drag_start_win: (i32, i32),
    }

    thread_local! {
        static TELEM_STATE: RefCell<Option<TelemetryState>> = const { RefCell::new(None) };
    }

    fn render_telemetry_overlay(st: &mut TelemetryState) {
        let sys_light = is_taskbar_light_theme();
        st.light_theme = match st.bg {
            StripBackground::Light => true,
            StripBackground::Dark | StripBackground::Accent | StripBackground::Transparent => false,
            StripBackground::Auto => sys_light,
        };
        let chips = build_extra_chips(
            &st.telemetry,
            false,
            st.show_cpu_ram,
            st.show_gpu_temp,
            false,
            st.light_theme,
        );
        if !st.enabled || chips.is_empty() {
            if st.visible {
                // SAFETY: Valid overlay HWND owned by this thread.
                unsafe {
                    let _ = ShowWindow(st.hwnd, SW_HIDE);
                }
                st.visible = false;
            }
            return;
        }

        // SAFETY: `st.hwnd` is a valid HWND owned by this thread; fallback to 96 DPI.
        let dpi = unsafe { GetDpiForWindow(st.hwnd) };
        let dpi = if dpi == 0 { st.dpi.max(96) } else { dpi };
        st.dpi = dpi;

        // SAFETY: Standard Win32 screen dimension queries.
        let (scr_w, scr_h) = unsafe {
            (
                GetSystemMetrics(SM_CXSCREEN).max(640),
                GetSystemMetrics(SM_CYSCREEN).max(480),
            )
        };

        let is_transparent = st.bg == StripBackground::Transparent;
        let draw_capsule = !is_transparent;

        let outer_pad = if draw_capsule {
            scale(8, dpi)
        } else {
            scale(4, dpi)
        };
        let chip_pad_x = scale(7, dpi);
        let chip_inner_gap = scale(4, dpi);
        let gap = scale(6, dpi);
        let strip_h = scale(30, dpi);

        let font_bold = create_font(w!("Segoe UI Variable Text"), -scale(12, dpi), true);
        let font_small = create_font(w!("Segoe UI Variable Text"), -scale(10, dpi), true);

        struct ChipLayout {
            x0: i32,
            x1: i32,
            label_w: i32,
        }
        let mut layouts: Vec<ChipLayout> = Vec::with_capacity(chips.len());
        let mut cursor_x = outer_pad;
        for chip in &chips {
            if let StripChip::Metric { label, value, .. } = chip {
                let lw = measure_text_width(font_small, label);
                let vw = measure_text_width(font_bold, value);
                let cw = chip_pad_x + lw + chip_inner_gap + vw + chip_pad_x;
                layouts.push(ChipLayout {
                    x0: cursor_x,
                    x1: cursor_x + cw,
                    label_w: lw,
                });
                cursor_x += cw + gap;
            }
        }

        let strip_w = (cursor_x - gap + outer_pad).max(scale(64, dpi));
        let (raw_x, raw_y) = st
            .user_pos_override
            .unwrap_or((DEFAULT_TELEM_X, DEFAULT_TELEM_Y));
        let max_x = (scr_w - strip_w - scale(4, dpi)).max(scale(4, dpi));
        let max_y = (scr_h - strip_h - scale(4, dpi)).max(scale(4, dpi));
        let x = raw_x.clamp(scale(4, dpi), max_x);
        let y = raw_y.clamp(scale(4, dpi), max_y);

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: strip_w,
                biHeight: -strip_h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let muted_label_rgb = if st.light_theme {
            (96u8, 102u8, 114u8)
        } else {
            (164u8, 170u8, 184u8)
        };

        // SAFETY: Creating offscreen 32bpp DIB, rendering ARGB pixels, and calling `UpdateLayeredWindow`.
        unsafe {
            let screen_dc = GetDC(HWND::default());
            let mem_dc = CreateCompatibleDC(screen_dc);
            let mut bits: *mut c_void = std::ptr::null_mut();
            if let Ok(bmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                if !bmp.is_invalid() && !bits.is_null() {
                    let old_bmp = SelectObject(mem_dc, bmp);
                    let pixels = std::slice::from_raw_parts_mut(
                        bits as *mut u8,
                        (strip_w * strip_h * 4) as usize,
                    );
                    pixels.fill(0);

                    if draw_capsule {
                        let (br, bg_c, bb, ba) = match st.bg {
                            StripBackground::Light => (242u8, 243u8, 247u8, 232u8),
                            StripBackground::Accent => match st.theme {
                                Theme::Fusion => (54u8, 26u8, 12u8, 228u8),
                                Theme::Cyber => (10u8, 42u8, 52u8, 228u8),
                                Theme::Crimson => (56u8, 14u8, 24u8, 228u8),
                                Theme::Violet => (38u8, 20u8, 58u8, 228u8),
                            },
                            StripBackground::Auto if sys_light => (242u8, 243u8, 247u8, 232u8),
                            _ => (24u8, 25u8, 30u8, 224u8),
                        };
                        fill_round_rect_argb(
                            pixels,
                            strip_w,
                            strip_h,
                            0,
                            0,
                            strip_w,
                            strip_h,
                            strip_h / 2,
                            br,
                            bg_c,
                            bb,
                            ba,
                        );
                    } else {
                        // Subtle hit-testable alpha so left-click drag always works in transparent mode.
                        let drag_alpha = if st.dragging { 72u8 } else { 1u8 };
                        fill_round_rect_argb(
                            pixels,
                            strip_w,
                            strip_h,
                            0,
                            0,
                            strip_w,
                            strip_h,
                            strip_h / 2,
                            20,
                            20,
                            24,
                            drag_alpha,
                        );
                    }

                    // Subtle vertical divider between chips
                    let sep_pad_y = scale(7, dpi);
                    let (sr, sg, sb, sa) = if st.light_theme {
                        (0u8, 0u8, 0u8, 38u8)
                    } else {
                        (255u8, 255u8, 255u8, 38u8)
                    };
                    for (idx, (chip, lo)) in chips.iter().zip(layouts.iter()).enumerate() {
                        if idx > 0 {
                            let sx = lo.x0 - gap / 2;
                            for py in sep_pad_y..(strip_h - sep_pad_y) {
                                blend_px(pixels, strip_w, strip_h, sx, py, sr, sg, sb, sa);
                            }
                        }
                        if let StripChip::Metric {
                            label,
                            value,
                            value_rgb: (vr, vg, vb),
                        } = chip
                        {
                            let lx0 = lo.x0 + chip_pad_x;
                            let vx0 = lx0 + lo.label_w + chip_inner_gap;
                            if is_transparent {
                                draw_text_argb(
                                    pixels,
                                    strip_w,
                                    strip_h,
                                    label,
                                    font_small,
                                    lx0 + 1,
                                    1,
                                    vx0 + 1,
                                    strip_h + 1,
                                    0,
                                    0,
                                    0,
                                );
                                draw_text_argb(
                                    pixels,
                                    strip_w,
                                    strip_h,
                                    value,
                                    font_bold,
                                    vx0 + 1,
                                    1,
                                    lo.x1 - chip_pad_x + scale(3, dpi),
                                    strip_h + 1,
                                    0,
                                    0,
                                    0,
                                );
                            }
                            draw_text_argb(
                                pixels,
                                strip_w,
                                strip_h,
                                label,
                                font_small,
                                lx0,
                                0,
                                vx0,
                                strip_h,
                                muted_label_rgb.0,
                                muted_label_rgb.1,
                                muted_label_rgb.2,
                            );
                            draw_text_argb(
                                pixels,
                                strip_w,
                                strip_h,
                                value,
                                font_bold,
                                vx0,
                                0,
                                lo.x1 - chip_pad_x + scale(2, dpi),
                                strip_h,
                                *vr,
                                *vg,
                                *vb,
                            );
                        }
                    }

                    let pt_dst = POINT { x, y };
                    let sz = SIZE {
                        cx: strip_w,
                        cy: strip_h,
                    };
                    let pt_src = POINT { x: 0, y: 0 };
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    let _ = UpdateLayeredWindow(
                        st.hwnd,
                        screen_dc,
                        Some(&pt_dst),
                        Some(&sz),
                        mem_dc,
                        Some(&pt_src),
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    );

                    SelectObject(mem_dc, old_bmp);
                    let _ = DeleteObject(bmp);
                }
            }
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(HWND::default(), screen_dc);
            let _ = DeleteObject(font_bold);
            let _ = DeleteObject(font_small);
        }

        st.last_bounds = (x, y, strip_w, strip_h);
        let flags = if st.visible {
            SWP_NOACTIVATE
        } else {
            st.visible = true;
            SWP_NOACTIVATE | SWP_SHOWWINDOW
        };
        // SAFETY: Reposition/show topmost non-activating telemetry overlay window.
        unsafe {
            let _ = SetWindowPos(st.hwnd, HWND_TOPMOST, x, y, strip_w, strip_h, flags);
        }
    }

    unsafe extern "system" fn telemetry_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_APP_SYNC => {
                TELEM_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        let (enabled, show_cpu_ram, show_gpu_temp, telemetry, bg, theme, saved_pos) = {
                            let g = st.snapshot.lock().unwrap_or_else(|e| e.into_inner());
                            (
                                g.enabled,
                                g.show_cpu_ram,
                                g.show_gpu_temp,
                                g.telemetry.clone(),
                                g.bg,
                                g.theme,
                                g.saved_pos,
                            )
                        };
                        st.enabled = enabled;
                        st.show_cpu_ram = show_cpu_ram;
                        st.show_gpu_temp = show_gpu_temp;
                        st.telemetry = telemetry;
                        st.bg = bg;
                        st.theme = theme;
                        if !st.dragging {
                            st.user_pos_override = saved_pos;
                        }
                        render_telemetry_overlay(st);
                    }
                });
                LRESULT(0)
            }
            WM_APP_QUIT => {
                // SAFETY: Destroying thread-owned overlay window on shutdown.
                unsafe {
                    let _ = KillTimer(hwnd, TIMER_TELEM_ZORDER_ID);
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_TELEM_ZORDER_ID => {
                TELEM_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if st.visible {
                            let (x, y, w, h) = st.last_bounds;
                            // SAFETY: Keeps topmost z-order over borderless windows without activating.
                            unsafe {
                                let _ =
                                    SetWindowPos(st.hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
                            }
                        }
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                TELEM_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        let mut pt = POINT::default();
                        // SAFETY: Captures mouse pointer for smooth X/Y drag-to-move.
                        unsafe {
                            let _ = GetCursorPos(&mut pt);
                            SetCapture(hwnd);
                        }
                        st.dragging = true;
                        st.drag_moved = false;
                        st.drag_start_cursor = (pt.x, pt.y);
                        st.drag_start_win = (st.last_bounds.0, st.last_bounds.1);
                    }
                });
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                TELEM_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if st.dragging {
                            let mut pt = POINT::default();
                            // SAFETY: Query cursor coordinates while holding capture during drag.
                            if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                                let dx = pt.x - st.drag_start_cursor.0;
                                let dy = pt.y - st.drag_start_cursor.1;
                                if dx.abs() >= 3 || dy.abs() >= 3 {
                                    st.drag_moved = true;
                                }
                                if st.drag_moved {
                                    st.user_pos_override =
                                        Some((st.drag_start_win.0 + dx, st.drag_start_win.1 + dy));
                                    render_telemetry_overlay(st);
                                }
                            }
                        }
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let mut pos_cb: Option<(PosChangedCallback, (i32, i32))> = None;
                TELEM_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if st.dragging {
                            // SAFETY: Releases capture acquired in `WM_LBUTTONDOWN`.
                            unsafe {
                                let _ = ReleaseCapture();
                            }
                            let was_drag = st.drag_moved;
                            st.dragging = false;
                            st.drag_moved = false;
                            if was_drag {
                                let final_pos = (st.last_bounds.0, st.last_bounds.1);
                                st.user_pos_override = Some(final_pos);
                                pos_cb = Some((Arc::clone(&st.on_pos_changed), final_pos));
                            }
                            render_telemetry_overlay(st);
                        }
                    }
                });
                if let Some((cb, final_pos)) = pos_cb {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        cb(Some(final_pos));
                    }));
                }
                LRESULT(0)
            }
            WM_CAPTURECHANGED_MSG => {
                TELEM_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if st.dragging {
                            st.dragging = false;
                            st.drag_moved = false;
                            render_telemetry_overlay(st);
                        }
                    }
                });
                LRESULT(0)
            }
            WM_DESTROY => {
                // SAFETY: Signals this thread's message loop to exit cleanly.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            // SAFETY: Default window procedure for unhandled messages.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn run_telemetry_overlay_loop(
        snapshot: Arc<Mutex<TelemetryOverlaySnapshot>>,
        hwnd_out: Arc<AtomicIsize>,
        shutdown_flag: Arc<AtomicBool>,
        on_pos_changed: PosChangedCallback,
    ) {
        // SAFETY: Registers private class and creates a layered topmost tool window on
        // this dedicated Win32 GUI thread.
        unsafe {
            let hinst = GetModuleHandleW(PCWSTR::null()).unwrap_or_default();
            let class_name = w!("DeviceHUB_TelemetryOverlay_v1");

            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(telemetry_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            let Ok(hwnd) = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                class_name,
                w!("DeviceHUB Telemetry Overlay"),
                WS_POPUP,
                DEFAULT_TELEM_X,
                DEFAULT_TELEM_Y,
                1,
                1,
                HWND::default(),
                None,
                hinst,
                None,
            ) else {
                log::warn!("Failed to create telemetry overlay window");
                return;
            };

            TELEM_STATE.with(|cell| {
                *cell.borrow_mut() = Some(TelemetryState {
                    snapshot,
                    on_pos_changed,
                    hwnd,
                    enabled: false,
                    show_cpu_ram: false,
                    show_gpu_temp: false,
                    telemetry: SystemTelemetry::default(),
                    bg: StripBackground::Dark,
                    theme: Theme::Fusion,
                    dpi: 96,
                    light_theme: false,
                    visible: false,
                    last_bounds: (DEFAULT_TELEM_X, DEFAULT_TELEM_Y, 1, 1),
                    user_pos_override: None,
                    dragging: false,
                    drag_moved: false,
                    drag_start_cursor: (0, 0),
                    drag_start_win: (DEFAULT_TELEM_X, DEFAULT_TELEM_Y),
                });
            });

            hwnd_out.store(hwnd.0 as isize, Ordering::SeqCst);

            let _ = SetTimer(hwnd, TIMER_TELEM_ZORDER_ID, 2000, None);
            let _ = PostMessageW(hwnd, WM_APP_SYNC, WPARAM(0), LPARAM(0));

            if shutdown_flag.load(Ordering::SeqCst) {
                let _ = PostMessageW(hwnd, WM_APP_QUIT, WPARAM(0), LPARAM(0));
            }

            let mut msg = MSG::default();
            loop {
                let ret = GetMessageW(&mut msg, HWND::default(), 0, 0);
                if ret.0 <= 0 {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            hwnd_out.store(0, Ordering::SeqCst);
            TELEM_STATE.with(|cell| {
                *cell.borrow_mut() = None;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_eta_across_languages_and_ranges() {
        assert_eq!(format_eta(Language::En, 45, false), "~45m left");
        assert_eq!(
            format_eta(Language::Uk, 130, false),
            "Залишилось ~2 год 10 хв"
        );
        assert_eq!(format_eta(Language::Ru, 90, true), "Заряжается · ~1 ч 30 м");
        assert_eq!(format_eta(Language::En, 26 * 60, false), "~1d 2h left");
    }

    #[test]
    fn extra_chips_respect_flags_and_gpu_temp_colors() {
        let telem = SystemTelemetry {
            cpu_percent: Some(24),
            ram_percent: Some(58),
            ram_used_gb_tenths: Some(92),
            ram_total_gb_tenths: Some(160),
            gpu_temp_c: Some(74),
        };

        assert!(build_extra_chips(&telem, false, false, false, true, false).is_empty());

        let mic_only = build_extra_chips(&telem, true, false, false, true, false);
        assert_eq!(mic_only, vec![StripChip::MicMuted]);

        let all = build_extra_chips(&telem, true, true, true, true, false);
        assert_eq!(
            all,
            vec![
                StripChip::MicMuted,
                StripChip::Metric {
                    label: "CPU",
                    value: "24%".into(),
                    value_rgb: (245, 245, 245),
                },
                StripChip::Metric {
                    label: "RAM",
                    value: "58%".into(),
                    value_rgb: (245, 245, 245),
                },
                StripChip::Metric {
                    label: "GPU",
                    value: "74°".into(),
                    value_rgb: (255, 165, 36),
                },
            ]
        );

        assert_eq!(gpu_temp_rgb(69, false), (52, 211, 120));
        assert_eq!(gpu_temp_rgb(70, false), (255, 165, 36));
        assert_eq!(gpu_temp_rgb(82, false), (255, 165, 36));
        assert_eq!(gpu_temp_rgb(83, false), (255, 68, 68));
    }
}
