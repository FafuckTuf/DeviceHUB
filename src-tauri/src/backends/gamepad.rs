use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::mem::size_of;
#[cfg(windows)]
use windows::Win32::Foundation::ERROR_SUCCESS;
#[cfg(windows)]
use windows::Win32::Media::Multimedia::{
    joyGetDevCapsW, joyGetNumDevs, joyGetPosEx, JOYCAPSW, JOYCAPS_HASPOV, JOYCAPS_HASR,
    JOYCAPS_HASU, JOYCAPS_HASV, JOYCAPS_HASZ, JOYERR_NOERROR, JOYINFOEX,
};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT,
};
#[cfg(windows)]
use windows::Win32::UI::Input::XboxController::{
    XInputGetCapabilities, XInputGetState, XInputSetState, XINPUT_CAPABILITIES,
    XINPUT_CAPS_FFB_SUPPORTED, XINPUT_FLAG_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B,
    XINPUT_GAMEPAD_BACK, XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT,
    XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER,
    XINPUT_GAMEPAD_LEFT_THUMB, XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB,
    XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_STATE, XINPUT_VIBRATION,
    XUSER_MAX_COUNT,
};

#[cfg(windows)]
const JOY_RETURNALL: u32 = 0x00FF;
#[cfg(windows)]
const MAX_WINMM_JOYSTICKS: u32 = 16;
#[cfg(windows)]
const VID_MICROSOFT: u16 = 0x045E;

const VID_SONY: u16 = 0x054C;
const PID_DS4_V1: u16 = 0x05C4;
const PID_DS4_V2: u16 = 0x09CC;
const PID_DUALSENSE: u16 = 0x0CE6;
const PID_DUALSENSE_EDGE: u16 = 0x0DF2;
const VID_NINTENDO: u16 = 0x057E;
const PID_SWITCH_PRO: u16 = 0x2009;

const DS_GYRO_SCALE: f32 = 1.0 / 16.0;
const DS_ACCEL_SCALE: f32 = 1.0 / 8192.0;
const SWITCH_GYRO_SCALE: f32 = 0.070;
const SWITCH_ACCEL_SCALE: f32 = 1.0 / 4096.0;

const GYRO_STICK_FULL_DEG_PER_SEC: f32 = 90.0;
const GYRO_MOUSE_COUNTS_PER_DEG: f32 = 0.25;
const GYRO_MOUSE_MAX_DELTA: i32 = 500;
const GYRO_RESCAN_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadConfig {
    pub inner_deadzone_l: u8,
    pub inner_deadzone_r: u8,
    pub outer_deadzone_l: u8,
    pub outer_deadzone_r: u8,
    pub anti_deadzone_l: u8,
    pub anti_deadzone_r: u8,
    pub curve_l: String,
    pub curve_r: String,
    pub curve_gamma_l: f32,
    pub curve_gamma_r: f32,
    pub invert_ly: bool,
    pub invert_ry: bool,
    pub trigger_deadzone: u8,
    pub trigger_hair: u8,
    pub rumble_scale: u8,
    pub dinput_preset: String,
    pub swap_ab_xy: bool,
    pub swap_triggers_bumpers: bool,
    pub emulation_target: String,
    pub selected_source_id: Option<String>,
    pub gyro_enabled: bool,
    pub gyro_mode: String,
    pub gyro_activation: String,
    pub gyro_sensitivity: f32,
    pub gyro_deadzone: f32,
    pub gyro_smoothing: u8,
    pub gyro_invert_x: bool,
    pub gyro_invert_y: bool,
    pub gyro_yaw_axis: String,
}

impl Default for GamepadConfig {
    fn default() -> Self {
        Self {
            inner_deadzone_l: 8,
            inner_deadzone_r: 8,
            outer_deadzone_l: 98,
            outer_deadzone_r: 98,
            anti_deadzone_l: 0,
            anti_deadzone_r: 0,
            curve_l: "linear".into(),
            curve_r: "linear".into(),
            curve_gamma_l: 1.0,
            curve_gamma_r: 1.0,
            invert_ly: false,
            invert_ry: false,
            trigger_deadzone: 5,
            trigger_hair: 95,
            rumble_scale: 100,
            dinput_preset: "generic".into(),
            swap_ab_xy: false,
            swap_triggers_bumpers: false,
            emulation_target: "off".into(),
            selected_source_id: None,
            gyro_enabled: false,
            gyro_mode: "right_stick".into(),
            gyro_activation: "lt".into(),
            gyro_sensitivity: 1.5,
            gyro_deadzone: 1.5,
            gyro_smoothing: 25,
            gyro_invert_x: false,
            gyro_invert_y: false,
            gyro_yaw_axis: "yaw".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadDeviceInfo {
    pub id: String,
    pub name: String,
    pub backend: String,
    pub slot: u32,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub supports_rumble: bool,
}

impl Default for GamepadDeviceInfo {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            backend: "xinput".into(),
            slot: 0,
            vid: None,
            pid: None,
            supports_rumble: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadButtons {
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub lb: bool,
    pub rb: bool,
    pub back: bool,
    pub start: bool,
    pub guide: bool,
    pub l3: bool,
    pub r3: bool,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    #[serde(default)]
    pub touchpad_click: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadAxes {
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub lt: f32,
    pub rt: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadState {
    pub axes: GamepadAxes,
    pub buttons: GamepadButtons,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadGyro {
    pub available: bool,
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub accel_x: f32,
    pub accel_y: f32,
    pub accel_z: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct TouchFinger {
    pub active: bool,
    /// Normalized `0.0..=1.0` left-to-right across the touchpad.
    pub x: f32,
    /// Normalized `0.0..=1.0` top-to-bottom across the touchpad.
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct GamepadTouchpad {
    pub available: bool,
    pub clicked: bool,
    pub finger1: TouchFinger,
    pub finger2: TouchFinger,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadLivePacket {
    pub connected: bool,
    pub device: Option<GamepadDeviceInfo>,
    pub raw: GamepadState,
    pub processed: GamepadState,
    pub emulation_active: bool,
    pub emulation_target: String,
    pub vigem_installed: bool,
    pub gyro: GamepadGyro,
    #[serde(default)]
    pub touchpad: GamepadTouchpad,
}

impl Default for GamepadLivePacket {
    fn default() -> Self {
        Self {
            connected: false,
            device: None,
            raw: GamepadState::default(),
            processed: GamepadState::default(),
            emulation_active: false,
            emulation_target: "off".into(),
            vigem_installed: false,
            gyro: GamepadGyro::default(),
            touchpad: GamepadTouchpad::default(),
        }
    }
}

/// Apply radial deadzone, outer saturation scaling, response curve, anti-deadzone boost,
/// and optional Y-axis inversion to an analog stick pair in `-1.0..=1.0`.
#[allow(clippy::too_many_arguments)]
pub fn apply_stick_tuning(
    x: f32,
    y: f32,
    inner_pct: u8,
    outer_pct: u8,
    anti_pct: u8,
    curve: &str,
    gamma: f32,
    invert_y: bool,
) -> (f32, f32) {
    let x = if x.is_finite() {
        x.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let y = if y.is_finite() {
        y.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let y = if invert_y { -y } else { y };

    let inner = f32::from(inner_pct.min(40)) / 100.0;
    let outer = f32::from(outer_pct.clamp(60, 100)) / 100.0;
    let anti = f32::from(anti_pct.min(25)) / 100.0;

    let mag = (x * x + y * y).sqrt();
    if mag <= inner || mag <= f32::EPSILON {
        return (0.0, 0.0);
    }

    let nx = x / mag;
    let ny = y / mag;
    let span = (outer - inner).max(f32::EPSILON);
    let norm = ((mag - inner) / span).clamp(0.0, 1.0);

    let exp = match curve {
        "precision" => 1.6,
        "aggressive" => 0.65,
        "custom" if gamma.is_finite() => gamma.clamp(0.4, 3.0),
        _ => 1.0,
    };

    let curved = norm.powf(exp).clamp(0.0, 1.0);
    let boosted = (anti + curved * (1.0 - anti)).clamp(0.0, 1.0);

    (
        (nx * boosted).clamp(-1.0, 1.0),
        (ny * boosted).clamp(-1.0, 1.0),
    )
}

/// Apply inner deadzone and outer hair-trigger threshold to an analog trigger in `0.0..=1.0`.
pub fn apply_trigger_tuning(val: f32, deadzone_pct: u8, hair_pct: u8) -> f32 {
    let v = if val.is_finite() {
        val.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dz = f32::from(deadzone_pct.min(40)) / 100.0;
    let hair = f32::from(hair_pct.clamp(40, 100)) / 100.0;

    if v <= dz {
        return 0.0;
    }
    if hair <= dz {
        return 1.0;
    }
    ((v - dz) / (hair - dz)).clamp(0.0, 1.0)
}

/// Apply stick tuning, trigger tuning, and button/trigger swaps to produce processed gamepad state.
pub fn process_gamepad_state(raw: &GamepadState, cfg: &GamepadConfig) -> GamepadState {
    let (lx, ly) = apply_stick_tuning(
        raw.axes.lx,
        raw.axes.ly,
        cfg.inner_deadzone_l,
        cfg.outer_deadzone_l,
        cfg.anti_deadzone_l,
        &cfg.curve_l,
        cfg.curve_gamma_l,
        cfg.invert_ly,
    );
    let (rx, ry) = apply_stick_tuning(
        raw.axes.rx,
        raw.axes.ry,
        cfg.inner_deadzone_r,
        cfg.outer_deadzone_r,
        cfg.anti_deadzone_r,
        &cfg.curve_r,
        cfg.curve_gamma_r,
        cfg.invert_ry,
    );

    let tuned_lt = apply_trigger_tuning(raw.axes.lt, cfg.trigger_deadzone, cfg.trigger_hair);
    let tuned_rt = apply_trigger_tuning(raw.axes.rt, cfg.trigger_deadzone, cfg.trigger_hair);

    let mut buttons = raw.buttons;
    if cfg.swap_ab_xy {
        std::mem::swap(&mut buttons.a, &mut buttons.b);
        std::mem::swap(&mut buttons.x, &mut buttons.y);
    }

    let (lt, rt) = if cfg.swap_triggers_bumpers {
        let orig_lb = buttons.lb;
        let orig_rb = buttons.rb;
        buttons.lb = tuned_lt >= 0.5;
        buttons.rb = tuned_rt >= 0.5;
        (
            if orig_lb { 1.0 } else { 0.0 },
            if orig_rb { 1.0 } else { 0.0 },
        )
    } else {
        (tuned_lt, tuned_rt)
    };

    GamepadState {
        axes: GamepadAxes {
            lx,
            ly,
            rx,
            ry,
            lt,
            rt,
        },
        buttons,
    }
}

#[cfg(any(windows, test))]
fn normalize_xinput_axis(value: i16) -> f32 {
    if value < 0 {
        (f32::from(value) / 32768.0).clamp(-1.0, 1.0)
    } else {
        (f32::from(value) / 32767.0).clamp(-1.0, 1.0)
    }
}

#[cfg(any(windows, test))]
fn normalize_winmm_axis(val: u32, min: u32, max: u32, invert: bool) -> f32 {
    if max <= min {
        return 0.0;
    }
    let span = f64::from(max) - f64::from(min);
    let normalized = ((f64::from(val) - f64::from(min)) / span) * 2.0 - 1.0;
    let signed = if invert { -normalized } else { normalized };
    (signed as f32).clamp(-1.0, 1.0)
}

/// Decode a WinMM POV hat value (0..=35900 hundredths of a degree, 65535 = centered).
/// Returns `(up, down, left, right)`.
#[cfg(any(windows, test))]
fn decode_pov_hat(pov: u32) -> (bool, bool, bool, bool) {
    if pov >= 36_000 {
        return (false, false, false, false);
    }
    let up = pov <= 6_750 || pov >= 29_250;
    let right = (2_250..=15_750).contains(&pov);
    let down = (11_250..=24_750).contains(&pov);
    let left = (20_250..=33_750).contains(&pov);
    (up, down, left, right)
}

#[cfg(any(windows, test))]
#[derive(Clone, Copy)]
struct WinmmRawSample {
    x: u32,
    y: u32,
    z: u32,
    r: u32,
    u: u32,
    v: u32,
    x_min: u32,
    x_max: u32,
    y_min: u32,
    y_max: u32,
    z_min: u32,
    z_max: u32,
    r_min: u32,
    r_max: u32,
    u_min: u32,
    u_max: u32,
    v_min: u32,
    v_max: u32,
    has_z: bool,
    has_r: bool,
    has_u: bool,
    has_v: bool,
    has_pov: bool,
    buttons: u32,
    pov: u32,
}

#[cfg(any(windows, test))]
fn decode_winmm_state(sample: &WinmmRawSample, preset: &str) -> GamepadState {
    let btn = |idx: u32| (sample.buttons & (1u32 << idx)) != 0;

    let lx = normalize_winmm_axis(sample.x, sample.x_min, sample.x_max, false);
    // WinMM reports min at top/up, so invert Y to match +1.0 = UP.
    let ly = normalize_winmm_axis(sample.y, sample.y_min, sample.y_max, true);

    let z_axis = |invert: bool| {
        if sample.has_z && sample.z_max > sample.z_min {
            Some(normalize_winmm_axis(
                sample.z,
                sample.z_min,
                sample.z_max,
                invert,
            ))
        } else {
            None
        }
    };
    let r_axis = |invert: bool| {
        if sample.has_r && sample.r_max > sample.r_min {
            Some(normalize_winmm_axis(
                sample.r,
                sample.r_min,
                sample.r_max,
                invert,
            ))
        } else {
            None
        }
    };
    let u_axis = |invert: bool| {
        if sample.has_u && sample.u_max > sample.u_min {
            Some(normalize_winmm_axis(
                sample.u,
                sample.u_min,
                sample.u_max,
                invert,
            ))
        } else {
            None
        }
    };
    let v_axis = |invert: bool| {
        if sample.has_v && sample.v_max > sample.v_min {
            Some(normalize_winmm_axis(
                sample.v,
                sample.v_min,
                sample.v_max,
                invert,
            ))
        } else {
            None
        }
    };

    let (rx, ry) = match preset {
        "swapped_zr" | "swapped_z" => (
            r_axis(false).or_else(|| u_axis(false)).unwrap_or(0.0),
            z_axis(true).or_else(|| v_axis(true)).unwrap_or(0.0),
        ),
        _ => (
            z_axis(false).or_else(|| u_axis(false)).unwrap_or(0.0),
            r_axis(true).or_else(|| v_axis(true)).unwrap_or(0.0),
        ),
    };

    let (dpad_up, dpad_down, dpad_left, dpad_right) = if sample.has_pov {
        decode_pov_hat(sample.pov)
    } else {
        (false, false, false, false)
    };

    let (a, b, x, y, touchpad_click) = match preset {
        "ps_dinput" | "playstation" => (btn(1), btn(2), btn(0), btn(3), btn(13)),
        _ => (btn(0), btn(1), btn(2), btn(3), false),
    };

    let lt = if btn(6) { 1.0 } else { 0.0 };
    let rt = if btn(7) { 1.0 } else { 0.0 };

    GamepadState {
        axes: GamepadAxes {
            lx,
            ly,
            rx,
            ry,
            lt,
            rt,
        },
        buttons: GamepadButtons {
            a,
            b,
            x,
            y,
            lb: btn(4),
            rb: btn(5),
            back: btn(8),
            start: btn(9),
            guide: false,
            l3: btn(10),
            r3: btn(11),
            dpad_up,
            dpad_down,
            dpad_left,
            dpad_right,
            touchpad_click,
        },
    }
}

#[cfg(windows)]
fn decode_utf16_nul(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

/// Enumerate connected XInput and WinMM/DirectInput gamepads.
/// Pass `exclude_xinput_slot` to hide a virtual ViGEm controller from the source list.
#[cfg(windows)]
pub fn enumerate_gamepads(exclude_xinput_slot: Option<u32>) -> Vec<GamepadDeviceInfo> {
    let mut devices = Vec::new();
    let mut any_xinput_active = false;

    for slot in 0..XUSER_MAX_COUNT {
        let mut state = XINPUT_STATE::default();
        // SAFETY: `state` is a valid writable `XINPUT_STATE` local for the duration of the call.
        let rc = unsafe { XInputGetState(slot, &mut state) };
        if rc != ERROR_SUCCESS.0 {
            continue;
        }
        any_xinput_active = true;
        if exclude_xinput_slot == Some(slot) {
            continue;
        }

        let mut caps = XINPUT_CAPABILITIES::default();
        // SAFETY: `caps` is a valid writable `XINPUT_CAPABILITIES` local for the duration of the call.
        let caps_rc = unsafe { XInputGetCapabilities(slot, XINPUT_FLAG_GAMEPAD, &mut caps) };
        let supports_rumble = if caps_rc == ERROR_SUCCESS.0 {
            caps.Flags.contains(XINPUT_CAPS_FFB_SUPPORTED)
        } else {
            true
        };

        devices.push(GamepadDeviceInfo {
            id: format!("xinput:{slot}"),
            name: format!("Xbox Controller (Slot {})", slot + 1),
            backend: "xinput".into(),
            slot,
            vid: None,
            pid: None,
            supports_rumble,
        });
    }

    // SAFETY: `joyGetNumDevs` takes no pointers and only queries the WinMM joystick slot count.
    let winmm_count = unsafe { joyGetNumDevs() }.min(MAX_WINMM_JOYSTICKS);
    for slot in 0..winmm_count {
        let mut info = JOYINFOEX {
            dwSize: size_of::<JOYINFOEX>() as u32,
            dwFlags: JOY_RETURNALL,
            ..Default::default()
        };
        // SAFETY: `info` has `dwSize` set to `size_of::<JOYINFOEX>()` and is valid for writing.
        let pos_rc = unsafe { joyGetPosEx(slot, &mut info) };
        if pos_rc != JOYERR_NOERROR {
            continue;
        }

        let mut caps = JOYCAPSW::default();
        // SAFETY: `caps` is a valid writable `JOYCAPSW` buffer whose byte size is passed as `cbjc`.
        let caps_rc =
            unsafe { joyGetDevCapsW(slot as usize, &mut caps, size_of::<JOYCAPSW>() as u32) };
        if caps_rc != JOYERR_NOERROR {
            continue;
        }

        // Copy fields by value out of the packed `JOYCAPSW` struct before referencing them.
        let mid = caps.wMid;
        let pid = caps.wPid;
        let pname = caps.szPname;

        // Avoid listing duplicate WinMM entries for XInput controllers (Microsoft VID 0x045E).
        if mid == VID_MICROSOFT && (any_xinput_active || exclude_xinput_slot.is_some()) {
            continue;
        }

        let parsed_name = decode_utf16_nul(&pname);
        let name = if parsed_name.is_empty() {
            format!("DirectInput Gamepad ({mid:04X}:{pid:04X})")
        } else {
            parsed_name
        };

        devices.push(GamepadDeviceInfo {
            id: format!("dinput:{slot}"),
            name,
            backend: "dinput".into(),
            slot,
            vid: Some(mid),
            pid: Some(pid),
            supports_rumble: false,
        });
    }

    devices
}

#[cfg(any(target_os = "linux", test))]
const JS_EVENT_BUTTON: u8 = 0x01;
#[cfg(any(target_os = "linux", test))]
const JS_EVENT_AXIS: u8 = 0x02;
#[cfg(any(target_os = "linux", test))]
const JS_EVENT_INIT: u8 = 0x80;
#[cfg(any(target_os = "linux", test))]
const MAX_LINUX_JS_AXES: usize = 16;
#[cfg(any(target_os = "linux", test))]
const MAX_LINUX_JS_BUTTONS: usize = 32;
#[cfg(any(target_os = "linux", test))]
const LINUX_JS_HAT_THRESHOLD: i16 = 16_000;
#[cfg(any(target_os = "linux", test))]
const VIRTUAL_X360_NAME: &str = "DeviceHUB Virtual Xbox 360";
#[cfg(any(target_os = "linux", test))]
const VIRTUAL_DS4_NAME: &str = "DeviceHUB Virtual DualShock 4";
#[cfg(target_os = "linux")]
const MAX_LINUX_JS_DEVICES: u32 = 16;
#[cfg(target_os = "linux")]
const O_NONBLOCK_LINUX: i32 = 0o4000;

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinuxJsEvent {
    _time: u32,
    value: i16,
    kind: u8,
    number: u8,
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct LinuxJsDeviceState {
    axes: [i16; MAX_LINUX_JS_AXES],
    axis_seen: [bool; MAX_LINUX_JS_AXES],
    axis_count: usize,
    buttons: [bool; MAX_LINUX_JS_BUTTONS],
}

#[cfg(any(target_os = "linux", test))]
impl Default for LinuxJsDeviceState {
    fn default() -> Self {
        Self {
            axes: [0; MAX_LINUX_JS_AXES],
            axis_seen: [false; MAX_LINUX_JS_AXES],
            axis_count: 0,
            buttons: [false; MAX_LINUX_JS_BUTTONS],
        }
    }
}

#[cfg(any(target_os = "linux", test))]
fn parse_linux_js_event(packet: &[u8]) -> Option<LinuxJsEvent> {
    if packet.len() < 8 {
        return None;
    }
    Some(LinuxJsEvent {
        _time: u32::from_ne_bytes([packet[0], packet[1], packet[2], packet[3]]),
        value: i16::from_ne_bytes([packet[4], packet[5]]),
        kind: packet[6],
        number: packet[7],
    })
}

#[cfg(any(target_os = "linux", test))]
fn apply_linux_js_event(state: &mut LinuxJsDeviceState, event: LinuxJsEvent) {
    let idx = usize::from(event.number);
    match event.kind & !JS_EVENT_INIT {
        JS_EVENT_BUTTON => {
            if let Some(slot) = state.buttons.get_mut(idx) {
                *slot = event.value != 0;
            }
        }
        JS_EVENT_AXIS => {
            if let Some(slot) = state.axes.get_mut(idx) {
                *slot = event.value;
                state.axis_seen[idx] = true;
                if idx + 1 > state.axis_count {
                    state.axis_count = idx + 1;
                }
            }
        }
        _ => {}
    }
}

#[cfg(any(target_os = "linux", test))]
fn normalize_linux_axis(value: i16, invert: bool) -> f32 {
    let norm = if value < 0 {
        (f32::from(value) / 32768.0).clamp(-1.0, 1.0)
    } else {
        (f32::from(value) / 32767.0).clamp(-1.0, 1.0)
    };
    if invert {
        -norm
    } else {
        norm
    }
}

#[cfg(any(target_os = "linux", test))]
fn normalize_linux_trigger(state: &LinuxJsDeviceState, axis_idx: usize) -> f32 {
    if !state.axis_seen.get(axis_idx).copied().unwrap_or(false) {
        return 0.0;
    }
    let val = normalize_linux_axis(state.axes[axis_idx], false);
    ((val + 1.0) * 0.5).clamp(0.0, 1.0)
}

#[cfg(any(target_os = "linux", test))]
fn is_virtual_gamepad_name(name: &str) -> bool {
    let trimmed = name.trim();
    trimmed == VIRTUAL_X360_NAME
        || trimmed == VIRTUAL_DS4_NAME
        || trimmed.starts_with("DeviceHUB Virtual ")
}

#[cfg(any(target_os = "linux", test))]
fn parse_sysfs_hex_u16(text: &str) -> Option<u16> {
    let trimmed = text
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    if trimmed.is_empty() {
        return None;
    }
    u16::from_str_radix(trimmed, 16).ok()
}

#[cfg(any(target_os = "linux", test))]
fn linux_js_to_gamepad_state(raw: &LinuxJsDeviceState, preset: &str) -> GamepadState {
    let btn = |idx: usize| raw.buttons.get(idx).copied().unwrap_or(false);
    let axis = |idx: usize, invert: bool| {
        normalize_linux_axis(raw.axes.get(idx).copied().unwrap_or(0), invert)
    };

    let lx = axis(0, false);
    // Linux joystick Y axes report negative upward and positive downward.
    let ly = axis(1, true);

    let has_modern_axes = raw.axis_count >= 8;
    let swapped = matches!(preset, "swapped_zr" | "swapped_z");
    let is_ps = matches!(preset, "ps_dinput" | "playstation");

    let (rx, ry, lt, rt, dpad_up, dpad_down, dpad_left, dpad_right) = if has_modern_axes {
        let (rx, ry) = if swapped {
            (axis(4, false), axis(3, true))
        } else {
            (axis(3, false), axis(4, true))
        };
        let hat_x = raw.axes[6];
        let hat_y = raw.axes[7];
        (
            rx,
            ry,
            normalize_linux_trigger(raw, 2),
            normalize_linux_trigger(raw, 5),
            hat_y <= -LINUX_JS_HAT_THRESHOLD,
            hat_y >= LINUX_JS_HAT_THRESHOLD,
            hat_x <= -LINUX_JS_HAT_THRESHOLD,
            hat_x >= LINUX_JS_HAT_THRESHOLD,
        )
    } else {
        let (rx, ry) = if swapped {
            (axis(3, false), axis(2, true))
        } else {
            (axis(2, false), axis(3, true))
        };
        let (hat_x, hat_y) = if raw.axis_count >= 6 {
            (raw.axes[4], raw.axes[5])
        } else {
            (0, 0)
        };
        (
            rx,
            ry,
            if btn(6) { 1.0 } else { 0.0 },
            if btn(7) { 1.0 } else { 0.0 },
            hat_y <= -LINUX_JS_HAT_THRESHOLD,
            hat_y >= LINUX_JS_HAT_THRESHOLD,
            hat_x <= -LINUX_JS_HAT_THRESHOLD,
            hat_x >= LINUX_JS_HAT_THRESHOLD,
        )
    };

    let (a, b, x, y, back, start, guide, l3, r3, touchpad_click) = if is_ps {
        (
            btn(1),
            btn(2),
            btn(0),
            btn(3),
            btn(8),
            btn(9),
            btn(12),
            btn(10),
            btn(11),
            btn(13),
        )
    } else if has_modern_axes {
        (
            btn(0),
            btn(1),
            btn(2),
            btn(3),
            btn(6),
            btn(7),
            btn(8),
            btn(9),
            btn(10),
            btn(11),
        )
    } else {
        (
            btn(0),
            btn(1),
            btn(2),
            btn(3),
            btn(8),
            btn(9),
            btn(12),
            btn(10),
            btn(11),
            false,
        )
    };

    GamepadState {
        axes: GamepadAxes {
            lx,
            ly,
            rx,
            ry,
            lt,
            rt,
        },
        buttons: GamepadButtons {
            a,
            b,
            x,
            y,
            lb: btn(4),
            rb: btn(5),
            back,
            start,
            guide,
            l3,
            r3,
            dpad_up,
            dpad_down,
            dpad_left,
            dpad_right,
            touchpad_click,
        },
    }
}

#[cfg(target_os = "linux")]
struct LinuxJsHandle {
    file: std::fs::File,
    state: LinuxJsDeviceState,
}

#[cfg(target_os = "linux")]
fn linux_js_cache() -> &'static std::sync::Mutex<std::collections::HashMap<u32, LinuxJsHandle>> {
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<u32, LinuxJsHandle>>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

#[cfg(target_os = "linux")]
fn open_linux_js(slot: u32) -> Option<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let path = format!("/dev/input/js{slot}");
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK_LINUX)
        .open(path)
        .ok()
}

#[cfg(target_os = "linux")]
pub fn enumerate_gamepads(_exclude_xinput_slot: Option<u32>) -> Vec<GamepadDeviceInfo> {
    let mut devices = Vec::new();
    for slot in 0..MAX_LINUX_JS_DEVICES {
        let dev_path = format!("/dev/input/js{slot}");
        if !std::path::Path::new(&dev_path).exists() {
            continue;
        }

        let sys_base = format!("/sys/class/input/js{slot}/device");
        let name = std::fs::read_to_string(format!("{sys_base}/name"))
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Linux Gamepad ({slot})"));

        if is_virtual_gamepad_name(&name) {
            continue;
        }

        let vid = std::fs::read_to_string(format!("{sys_base}/id/vendor"))
            .ok()
            .and_then(|s| parse_sysfs_hex_u16(&s));
        let pid = std::fs::read_to_string(format!("{sys_base}/id/product"))
            .ok()
            .and_then(|s| parse_sysfs_hex_u16(&s));

        devices.push(GamepadDeviceInfo {
            id: format!("linux_js:{slot}"),
            name,
            backend: "evdev".into(),
            slot,
            vid,
            pid,
            supports_rumble: false,
        });
    }
    devices
}

#[cfg(target_os = "macos")]
pub fn enumerate_gamepads(_exclude_xinput_slot: Option<u32>) -> Vec<GamepadDeviceInfo> {
    Vec::new()
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn enumerate_gamepads(_exclude_xinput_slot: Option<u32>) -> Vec<GamepadDeviceInfo> {
    Vec::new()
}

/// Read the raw normalized state of a gamepad device using the selected DirectInput preset.
#[cfg(windows)]
pub fn read_gamepad_raw(device: &GamepadDeviceInfo, dinput_preset: &str) -> Option<GamepadState> {
    match device.backend.as_str() {
        "xinput" => {
            if device.slot >= XUSER_MAX_COUNT {
                return None;
            }
            let mut state = XINPUT_STATE::default();
            // SAFETY: `state` is a valid writable `XINPUT_STATE` local for the duration of the call.
            let rc = unsafe { XInputGetState(device.slot, &mut state) };
            if rc != ERROR_SUCCESS.0 {
                return None;
            }

            let gp = state.Gamepad;
            let btn = gp.wButtons;
            Some(GamepadState {
                axes: GamepadAxes {
                    lx: normalize_xinput_axis(gp.sThumbLX),
                    ly: normalize_xinput_axis(gp.sThumbLY),
                    rx: normalize_xinput_axis(gp.sThumbRX),
                    ry: normalize_xinput_axis(gp.sThumbRY),
                    lt: f32::from(gp.bLeftTrigger) / 255.0,
                    rt: f32::from(gp.bRightTrigger) / 255.0,
                },
                buttons: GamepadButtons {
                    a: btn.contains(XINPUT_GAMEPAD_A),
                    b: btn.contains(XINPUT_GAMEPAD_B),
                    x: btn.contains(XINPUT_GAMEPAD_X),
                    y: btn.contains(XINPUT_GAMEPAD_Y),
                    lb: btn.contains(XINPUT_GAMEPAD_LEFT_SHOULDER),
                    rb: btn.contains(XINPUT_GAMEPAD_RIGHT_SHOULDER),
                    back: btn.contains(XINPUT_GAMEPAD_BACK),
                    start: btn.contains(XINPUT_GAMEPAD_START),
                    // Standard XInputGetState does not expose the Guide button.
                    guide: false,
                    l3: btn.contains(XINPUT_GAMEPAD_LEFT_THUMB),
                    r3: btn.contains(XINPUT_GAMEPAD_RIGHT_THUMB),
                    dpad_up: btn.contains(XINPUT_GAMEPAD_DPAD_UP),
                    dpad_down: btn.contains(XINPUT_GAMEPAD_DPAD_DOWN),
                    dpad_left: btn.contains(XINPUT_GAMEPAD_DPAD_LEFT),
                    dpad_right: btn.contains(XINPUT_GAMEPAD_DPAD_RIGHT),
                    touchpad_click: false,
                },
            })
        }
        "dinput" => {
            let mut info = JOYINFOEX {
                dwSize: size_of::<JOYINFOEX>() as u32,
                dwFlags: JOY_RETURNALL,
                ..Default::default()
            };
            // SAFETY: `info` has `dwSize` set to `size_of::<JOYINFOEX>()` and is valid for writing.
            if unsafe { joyGetPosEx(device.slot, &mut info) } != JOYERR_NOERROR {
                return None;
            }

            let mut caps = JOYCAPSW::default();
            // SAFETY: `caps` is a valid writable `JOYCAPSW` buffer whose byte size is passed as `cbjc`.
            if unsafe {
                joyGetDevCapsW(
                    device.slot as usize,
                    &mut caps,
                    size_of::<JOYCAPSW>() as u32,
                )
            } != JOYERR_NOERROR
            {
                return None;
            }

            // Copy fields by value out of the packed WinMM structs.
            let w_caps = caps.wCaps;
            let sample = WinmmRawSample {
                x: info.dwXpos,
                y: info.dwYpos,
                z: info.dwZpos,
                r: info.dwRpos,
                u: info.dwUpos,
                v: info.dwVpos,
                x_min: caps.wXmin,
                x_max: caps.wXmax,
                y_min: caps.wYmin,
                y_max: caps.wYmax,
                z_min: caps.wZmin,
                z_max: caps.wZmax,
                r_min: caps.wRmin,
                r_max: caps.wRmax,
                u_min: caps.wUmin,
                u_max: caps.wUmax,
                v_min: caps.wVmin,
                v_max: caps.wVmax,
                has_z: (w_caps & JOYCAPS_HASZ) != 0,
                has_r: (w_caps & JOYCAPS_HASR) != 0,
                has_u: (w_caps & JOYCAPS_HASU) != 0,
                has_v: (w_caps & JOYCAPS_HASV) != 0,
                has_pov: (w_caps & JOYCAPS_HASPOV) != 0,
                buttons: info.dwButtons,
                pov: info.dwPOV,
            };

            Some(decode_winmm_state(&sample, dinput_preset))
        }
        _ => None,
    }
}

#[cfg(target_os = "linux")]
pub fn read_gamepad_raw(device: &GamepadDeviceInfo, dinput_preset: &str) -> Option<GamepadState> {
    use std::io::{ErrorKind, Read};

    if device.backend != "evdev" || device.slot >= MAX_LINUX_JS_DEVICES {
        return None;
    }

    let mut cache = linux_js_cache().lock().unwrap_or_else(|e| e.into_inner());
    let entry = match cache.entry(device.slot) {
        std::collections::hash_map::Entry::Occupied(occ) => occ.into_mut(),
        std::collections::hash_map::Entry::Vacant(vac) => {
            let file = open_linux_js(device.slot)?;
            vac.insert(LinuxJsHandle {
                file,
                state: LinuxJsDeviceState::default(),
            })
        }
    };

    let mut buf = [0u8; 8];
    let mut disconnected = false;
    for _ in 0..128 {
        match entry.file.read(&mut buf) {
            Ok(8) => {
                if let Some(ev) = parse_linux_js_event(&buf) {
                    apply_linux_js_event(&mut entry.state, ev);
                }
            }
            Ok(0) => {
                disconnected = true;
                break;
            }
            Ok(_) => break,
            Err(err) if err.kind() == ErrorKind::WouldBlock => break,
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(_) => {
                disconnected = true;
                break;
            }
        }
    }

    if disconnected {
        cache.remove(&device.slot);
        return None;
    }

    Some(linux_js_to_gamepad_state(&entry.state, dinput_preset))
}

#[cfg(target_os = "macos")]
pub fn read_gamepad_raw(_device: &GamepadDeviceInfo, _dinput_preset: &str) -> Option<GamepadState> {
    None
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn read_gamepad_raw(_device: &GamepadDeviceInfo, _dinput_preset: &str) -> Option<GamepadState> {
    None
}

/// Set XInput vibration motor intensities (`0..=255` scaled to XInput `0..=65535`).
#[cfg(windows)]
pub fn set_xinput_rumble(slot: u32, left: u8, right: u8) -> Result<(), String> {
    if slot >= XUSER_MAX_COUNT {
        return Err(format!("Invalid XInput slot {slot}"));
    }
    let vibration = XINPUT_VIBRATION {
        wLeftMotorSpeed: u16::from(left) * 257,
        wRightMotorSpeed: u16::from(right) * 257,
    };
    // SAFETY: `vibration` is a valid initialized `XINPUT_VIBRATION` local alive during the call.
    let rc = unsafe { XInputSetState(slot, &vibration) };
    if rc == ERROR_SUCCESS.0 {
        Ok(())
    } else {
        Err(format!("XInputSetState failed for slot {slot} (code {rc})"))
    }
}

#[cfg(target_os = "linux")]
pub fn set_xinput_rumble(_slot: u32, _left: u8, _right: u8) -> Result<(), String> {
    Err("Gamepad rumble is not yet supported on Linux joystick devices".into())
}

#[cfg(target_os = "macos")]
pub fn set_xinput_rumble(_slot: u32, _left: u8, _right: u8) -> Result<(), String> {
    Err("Gamepad rumble is not yet supported on macOS".into())
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub fn set_xinput_rumble(_slot: u32, _left: u8, _right: u8) -> Result<(), String> {
    Err("XInput rumble is only supported on Windows".into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImuDeviceKind {
    DualShock4,
    DualSense,
    SwitchPro,
}

fn identify_imu_device(vid: u16, pid: u16) -> Option<ImuDeviceKind> {
    match (vid, pid) {
        (VID_SONY, PID_DS4_V1 | PID_DS4_V2) => Some(ImuDeviceKind::DualShock4),
        (VID_SONY, PID_DUALSENSE | PID_DUALSENSE_EDGE) => Some(ImuDeviceKind::DualSense),
        (VID_NINTENDO, PID_SWITCH_PRO) => Some(ImuDeviceKind::SwitchPro),
        _ => None,
    }
}

fn read_i16_le(report: &[u8], offset: usize) -> Option<i16> {
    let bytes = report.get(offset..offset + 2)?;
    Some(i16::from_le_bytes([bytes[0], bytes[1]]))
}

fn parse_imu_report(kind: ImuDeviceKind, report: &[u8]) -> Option<GamepadGyro> {
    let (expected_id, gyro_off, accel_off, gyro_scale, accel_scale) = match kind {
        ImuDeviceKind::DualShock4 => (0x01u8, 13usize, 19usize, DS_GYRO_SCALE, DS_ACCEL_SCALE),
        ImuDeviceKind::DualSense => (0x01u8, 16usize, 22usize, DS_GYRO_SCALE, DS_ACCEL_SCALE),
        ImuDeviceKind::SwitchPro => (
            0x30u8,
            19usize,
            13usize,
            SWITCH_GYRO_SCALE,
            SWITCH_ACCEL_SCALE,
        ),
    };

    if *report.first()? != expected_id {
        return None;
    }

    let pitch = f32::from(read_i16_le(report, gyro_off)?) * gyro_scale;
    let yaw = f32::from(read_i16_le(report, gyro_off + 2)?) * gyro_scale;
    let roll = f32::from(read_i16_le(report, gyro_off + 4)?) * gyro_scale;

    let accel_x = f32::from(read_i16_le(report, accel_off)?) * accel_scale;
    let accel_y = f32::from(read_i16_le(report, accel_off + 2)?) * accel_scale;
    let accel_z = f32::from(read_i16_le(report, accel_off + 4)?) * accel_scale;

    Some(GamepadGyro {
        available: true,
        pitch,
        yaw,
        roll,
        accel_x,
        accel_y,
        accel_z,
    })
}

fn decode_sony_touch_finger(bytes: &[u8], max_x: f32, max_y: f32) -> TouchFinger {
    if bytes.len() < 4 {
        return TouchFinger::default();
    }
    let active = (bytes[0] & 0x80) == 0;
    let raw_x = u16::from(bytes[1]) | (u16::from(bytes[2] & 0x0F) << 8);
    let raw_y = u16::from(bytes[2] >> 4) | (u16::from(bytes[3]) << 4);
    let x = (f32::from(raw_x) / max_x).clamp(0.0, 1.0);
    let y = (f32::from(raw_y) / max_y).clamp(0.0, 1.0);
    TouchFinger { active, x, y }
}

fn parse_touchpad_report(kind: ImuDeviceKind, report: &[u8]) -> Option<GamepadTouchpad> {
    match kind {
        ImuDeviceKind::DualShock4 => {
            if report.len() < 43 || report[0] != 0x01 {
                return None;
            }
            Some(GamepadTouchpad {
                available: true,
                clicked: (report[7] & 0x02) != 0,
                finger1: decode_sony_touch_finger(&report[35..39], 1919.0, 941.0),
                finger2: decode_sony_touch_finger(&report[39..43], 1919.0, 941.0),
            })
        }
        ImuDeviceKind::DualSense => {
            if report.len() < 41 || report[0] != 0x01 {
                return None;
            }
            Some(GamepadTouchpad {
                available: true,
                clicked: (report[10] & 0x02) != 0,
                finger1: decode_sony_touch_finger(&report[33..37], 1919.0, 1079.0),
                finger2: decode_sony_touch_finger(&report[37..41], 1919.0, 1079.0),
            })
        }
        ImuDeviceKind::SwitchPro => Some(GamepadTouchpad::default()),
    }
}

/// Non-blocking USB HID gyroscope/accelerometer and Sony touchpad reader
/// for DualShock 4, DualSense, and Switch Pro.
pub struct GyroSensor {
    device: Option<hidapi::HidDevice>,
    kind: Option<ImuDeviceKind>,
    bias: (f32, f32, f32),
    last_raw: (f32, f32, f32),
    last_gyro: GamepadGyro,
    last_touchpad: GamepadTouchpad,
    last_scan: Option<Instant>,
}

impl Default for GyroSensor {
    fn default() -> Self {
        Self::new()
    }
}

impl GyroSensor {
    pub fn new() -> Self {
        Self {
            device: None,
            kind: None,
            bias: (0.0, 0.0, 0.0),
            last_raw: (0.0, 0.0, 0.0),
            last_gyro: GamepadGyro::default(),
            last_touchpad: GamepadTouchpad::default(),
            last_scan: None,
        }
    }

    fn ensure_connected(&mut self) {
        if self.device.is_some() {
            return;
        }
        if let Some(last) = self.last_scan {
            if last.elapsed() < GYRO_RESCAN_INTERVAL {
                return;
            }
        }
        self.last_scan = Some(Instant::now());

        let api = match hidapi::HidApi::new() {
            Ok(api) => api,
            Err(_) => return,
        };

        for info in api.device_list() {
            let Some(kind) = identify_imu_device(info.vendor_id(), info.product_id()) else {
                continue;
            };
            if let Ok(dev) = info.open_device(&api) {
                let _ = dev.set_blocking_mode(false);
                self.device = Some(dev);
                self.kind = Some(kind);
                self.bias = (0.0, 0.0, 0.0);
                self.last_raw = (0.0, 0.0, 0.0);
                self.last_gyro = GamepadGyro::default();
                self.last_touchpad = GamepadTouchpad::default();
                break;
            }
        }
    }

    fn apply_bias(&self, mut sample: GamepadGyro) -> GamepadGyro {
        sample.pitch -= self.bias.0;
        sample.yaw -= self.bias.1;
        sample.roll -= self.bias.2;
        sample
    }

    /// Sample the resting sensor offset and store it as the calibration bias.
    pub fn calibrate(&mut self) {
        self.ensure_connected();
        let (Some(dev), Some(kind)) = (self.device.as_ref(), self.kind) else {
            return;
        };

        let mut buf = [0u8; 64];
        let mut sum_p = 0.0f32;
        let mut sum_y = 0.0f32;
        let mut sum_r = 0.0f32;
        let mut count = 0u32;

        for _ in 0..20 {
            match dev.read_timeout(&mut buf, 10) {
                Ok(n) if n > 0 => {
                    if let Some(parsed) = parse_imu_report(kind, &buf[..n]) {
                        sum_p += parsed.pitch;
                        sum_y += parsed.yaw;
                        sum_r += parsed.roll;
                        count += 1;
                    }
                }
                Ok(_) => break,
                Err(_) => {
                    self.device = None;
                    self.kind = None;
                    self.last_gyro = GamepadGyro::default();
                    self.last_touchpad = GamepadTouchpad::default();
                    return;
                }
            }
        }

        if count > 0 {
            let denom = count as f32;
            self.bias = (sum_p / denom, sum_y / denom, sum_r / denom);
            self.last_raw = self.bias;
        } else if self.last_gyro.available {
            self.bias = self.last_raw;
        }
    }

    /// Non-blocking IMU + touchpad read (`read_timeout(0)`), draining stale packets for minimal latency.
    pub fn read_all(&mut self) -> (GamepadGyro, GamepadTouchpad) {
        self.ensure_connected();
        let (Some(dev), Some(kind)) = (self.device.as_ref(), self.kind) else {
            return (GamepadGyro::default(), GamepadTouchpad::default());
        };

        let mut buf = [0u8; 64];
        let mut newest_gyro: Option<GamepadGyro> = None;
        let mut newest_touchpad: Option<GamepadTouchpad> = None;

        for _ in 0..8 {
            match dev.read_timeout(&mut buf, 0) {
                Ok(0) => break,
                Ok(n) => {
                    let slice = &buf[..n];
                    if let Some(parsed) = parse_imu_report(kind, slice) {
                        newest_gyro = Some(parsed);
                    }
                    if let Some(parsed_tp) = parse_touchpad_report(kind, slice) {
                        newest_touchpad = Some(parsed_tp);
                    }
                }
                Err(_) => {
                    self.device = None;
                    self.kind = None;
                    self.last_gyro = GamepadGyro::default();
                    self.last_touchpad = GamepadTouchpad::default();
                    return (GamepadGyro::default(), GamepadTouchpad::default());
                }
            }
        }

        if let Some(raw) = newest_gyro {
            self.last_raw = (raw.pitch, raw.yaw, raw.roll);
            self.last_gyro = self.apply_bias(raw);
        }
        if let Some(tp) = newest_touchpad {
            self.last_touchpad = tp;
        }

        (self.last_gyro, self.last_touchpad)
    }

    /// Non-blocking IMU read (`read_timeout(0)`), draining stale packets for minimal latency.
    pub fn read(&mut self) -> GamepadGyro {
        self.read_all().0
    }
}

/// Returns whether gyro aim should currently be active based on config, buttons, and LT value.
pub fn gyro_is_active(cfg: &GamepadConfig, buttons: &GamepadButtons, lt: f32) -> bool {
    if !cfg.gyro_enabled {
        return false;
    }
    match cfg.gyro_activation.as_str() {
        "always" => true,
        "lb" => buttons.lb,
        "rb" => buttons.rb,
        _ => lt.is_finite() && lt >= 0.25,
    }
}

fn gyro_aim_axes(gyro: &GamepadGyro, cfg: &GamepadConfig) -> (f32, f32) {
    if !gyro.available {
        return (0.0, 0.0);
    }
    let raw_x = if cfg.gyro_yaw_axis == "roll" {
        gyro.roll
    } else {
        gyro.yaw
    };
    let raw_y = gyro.pitch;

    let raw_x = if raw_x.is_finite() { raw_x } else { 0.0 };
    let raw_y = if raw_y.is_finite() { raw_y } else { 0.0 };

    let dz = if cfg.gyro_deadzone.is_finite() {
        cfg.gyro_deadzone.clamp(0.0, 15.0)
    } else {
        1.5
    };
    let mag = (raw_x * raw_x + raw_y * raw_y).sqrt();
    if mag <= dz || mag <= f32::EPSILON {
        return (0.0, 0.0);
    }

    let scale = (mag - dz) / mag;
    let mut gx = raw_x * scale;
    let mut gy = raw_y * scale;
    if cfg.gyro_invert_x {
        gx = -gx;
    }
    if cfg.gyro_invert_y {
        gy = -gy;
    }

    let sens = if cfg.gyro_sensitivity.is_finite() {
        cfg.gyro_sensitivity.clamp(0.2, 5.0)
    } else {
        1.5
    };
    (gx * sens, gy * sens)
}

/// Mix gyro angular velocity into the right analog stick coordinates (`-1.0..=1.0`).
pub fn apply_gyro_to_stick(
    rx: f32,
    ry: f32,
    gyro: &GamepadGyro,
    buttons: &GamepadButtons,
    lt: f32,
    cfg: &GamepadConfig,
) -> (f32, f32) {
    if !gyro.available || !gyro_is_active(cfg, buttons, lt) {
        return (rx, ry);
    }
    let (gx, gy) = gyro_aim_axes(gyro, cfg);
    let out_x = (rx + gx / GYRO_STICK_FULL_DEG_PER_SEC).clamp(-1.0, 1.0);
    let out_y = (ry + gy / GYRO_STICK_FULL_DEG_PER_SEC).clamp(-1.0, 1.0);
    (out_x, out_y)
}

/// Compute relative Win32 mouse movement counts `(dx, dy)` from the current gyro reading.
pub fn compute_gyro_mouse_delta(
    gyro: &GamepadGyro,
    buttons: &GamepadButtons,
    lt: f32,
    cfg: &GamepadConfig,
) -> (i32, i32) {
    if !gyro.available || !gyro_is_active(cfg, buttons, lt) {
        return (0, 0);
    }
    let (gx, gy) = gyro_aim_axes(gyro, cfg);
    let dx = (gx * GYRO_MOUSE_COUNTS_PER_DEG)
        .round()
        .clamp(-GYRO_MOUSE_MAX_DELTA as f32, GYRO_MOUSE_MAX_DELTA as f32) as i32;
    // Mouse Y is positive downward, whereas positive pitch aims upward.
    let dy = (-gy * GYRO_MOUSE_COUNTS_PER_DEG)
        .round()
        .clamp(-GYRO_MOUSE_MAX_DELTA as f32, GYRO_MOUSE_MAX_DELTA as f32) as i32;
    (dx, dy)
}

/// Emit a relative mouse move event via Win32 `SendInput`.
#[cfg(windows)]
pub fn send_gyro_mouse_delta(dx: i32, dy: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    // SAFETY: `input` is a fully initialized `INPUT` struct in a 1-element slice whose exact
    // byte size `size_of::<INPUT>()` is passed as `cbsize`.
    let _ = unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

#[cfg(not(windows))]
pub fn send_gyro_mouse_delta(_dx: i32, _dy: i32) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn radial_deadzone_zeros_inside_and_scales_outside() {
        // Inside 10% radial deadzone (magnitude = 0.0707)
        let (x, y) = apply_stick_tuning(0.05, 0.05, 10, 100, 0, "linear", 1.0, false);
        assert_eq!((x, y), (0.0, 0.0));

        // Exactly on 10% boundary
        let (x, y) = apply_stick_tuning(0.10, 0.0, 10, 100, 0, "linear", 1.0, false);
        assert_eq!((x, y), (0.0, 0.0));

        // Halfway between 10% inner and 100% outer -> 0.5
        let (x, y) = apply_stick_tuning(0.55, 0.0, 10, 100, 0, "linear", 1.0, false);
        assert!(approx_eq(x, 0.5, 1e-4), "got {x}");
        assert!(approx_eq(y, 0.0, 1e-4), "got {y}");

        // Diagonal outside unit circle is clamped to unit circle
        let (x, y) = apply_stick_tuning(1.0, 1.0, 8, 98, 0, "linear", 1.0, false);
        let mag = (x * x + y * y).sqrt();
        assert!(approx_eq(mag, 1.0, 1e-4), "got mag={mag}");
        assert!(approx_eq(x, std::f32::consts::FRAC_1_SQRT_2, 1e-4));
        assert!(approx_eq(y, std::f32::consts::FRAC_1_SQRT_2, 1e-4));
    }

    #[test]
    fn outer_saturation_reaches_full_before_physical_edge() {
        let (x, y) = apply_stick_tuning(0.85, 0.0, 10, 85, 0, "linear", 1.0, false);
        assert!(approx_eq(x, 1.0, 1e-4), "got {x}");
        assert!(approx_eq(y, 0.0, 1e-4), "got {y}");

        let (x, _) = apply_stick_tuning(0.95, 0.0, 10, 85, 0, "linear", 1.0, false);
        assert!(approx_eq(x, 1.0, 1e-4), "got {x}");
    }

    #[test]
    fn anti_deadzone_boosts_non_zero_output() {
        let (x, _) = apply_stick_tuning(0.11, 0.0, 10, 100, 20, "linear", 1.0, false);
        assert!(x > 0.20 && x < 0.22, "expected just above 0.20, got {x}");

        // Still zero inside inner deadzone
        let (x0, y0) = apply_stick_tuning(0.09, 0.0, 10, 100, 20, "linear", 1.0, false);
        assert_eq!((x0, y0), (0.0, 0.0));

        // Still reaches exactly 1.0 at outer deadzone
        let (x1, _) = apply_stick_tuning(1.0, 0.0, 10, 100, 20, "linear", 1.0, false);
        assert!(approx_eq(x1, 1.0, 1e-4), "got {x1}");
    }

    #[test]
    fn curve_modes_match_expected_exponents() {
        let (lin, _) = apply_stick_tuning(0.5, 0.0, 0, 100, 0, "linear", 1.0, false);
        let (prec, _) = apply_stick_tuning(0.5, 0.0, 0, 100, 0, "precision", 1.0, false);
        let (agg, _) = apply_stick_tuning(0.5, 0.0, 0, 100, 0, "aggressive", 1.0, false);
        let (cust, _) = apply_stick_tuning(0.5, 0.0, 0, 100, 0, "custom", 2.0, false);
        let (cust_clamped, _) = apply_stick_tuning(0.5, 0.0, 0, 100, 0, "custom", 9.0, false);

        assert!(approx_eq(lin, 0.5, 1e-4));
        assert!(approx_eq(prec, 0.5_f32.powf(1.6), 1e-4));
        assert!(approx_eq(agg, 0.5_f32.powf(0.65), 1e-4));
        assert!(approx_eq(cust, 0.25, 1e-4));
        assert!(approx_eq(cust_clamped, 0.5_f32.powf(3.0), 1e-4));
        assert!(prec < lin && agg > lin);
    }

    #[test]
    fn invert_y_flips_vertical_axis_only() {
        let (x, y) = apply_stick_tuning(0.4, 0.6, 0, 100, 0, "linear", 1.0, true);
        assert!(approx_eq(x, 0.4, 1e-4));
        assert!(approx_eq(y, -0.6, 1e-4));
    }

    #[test]
    fn trigger_tuning_deadzone_and_hair_trigger() {
        assert_eq!(apply_trigger_tuning(0.05, 5, 95), 0.0);
        assert_eq!(apply_trigger_tuning(0.03, 5, 95), 0.0);
        assert!(approx_eq(apply_trigger_tuning(0.5, 0, 100), 0.5, 1e-4));
        assert_eq!(apply_trigger_tuning(0.7, 10, 70), 1.0);
        assert_eq!(apply_trigger_tuning(0.9, 10, 70), 1.0);
        assert!(approx_eq(apply_trigger_tuning(0.4, 10, 70), 0.5, 1e-4));
        // Degenerate dz == hair == 40% edge case
        assert_eq!(apply_trigger_tuning(0.41, 40, 40), 1.0);
        assert_eq!(apply_trigger_tuning(0.40, 40, 40), 0.0);
    }

    #[test]
    fn process_gamepad_state_swaps_ab_xy_and_triggers_bumpers() {
        let raw = GamepadState {
            axes: GamepadAxes {
                lx: 0.0,
                ly: 0.5,
                rx: -0.5,
                ry: 0.0,
                lt: 0.8,
                rt: 0.1,
            },
            buttons: GamepadButtons {
                a: true,
                b: false,
                x: true,
                y: false,
                lb: false,
                rb: true,
                ..Default::default()
            },
        };
        let cfg = GamepadConfig {
            inner_deadzone_l: 0,
            inner_deadzone_r: 0,
            outer_deadzone_l: 100,
            outer_deadzone_r: 100,
            trigger_deadzone: 0,
            trigger_hair: 100,
            invert_ly: true,
            swap_ab_xy: true,
            swap_triggers_bumpers: true,
            ..Default::default()
        };

        let out = process_gamepad_state(&raw, &cfg);
        assert!(approx_eq(out.axes.ly, -0.5, 1e-4));
        assert!(!out.buttons.a && out.buttons.b);
        assert!(!out.buttons.x && out.buttons.y);
        assert!(out.buttons.lb, "lt=0.8 should trigger lb");
        assert!(!out.buttons.rb, "rt=0.1 should leave rb false");
        assert_eq!(out.axes.lt, 0.0, "lb=false should yield lt=0.0");
        assert_eq!(out.axes.rt, 1.0, "rb=true should yield rt=1.0");
    }

    #[test]
    fn pov_hat_decodes_all_directions_and_center() {
        assert_eq!(decode_pov_hat(65_535), (false, false, false, false));
        assert_eq!(decode_pov_hat(u32::MAX), (false, false, false, false));
        assert_eq!(decode_pov_hat(0), (true, false, false, false));
        assert_eq!(decode_pov_hat(4_500), (true, false, false, true));
        assert_eq!(decode_pov_hat(9_000), (false, false, false, true));
        assert_eq!(decode_pov_hat(13_500), (false, true, false, true));
        assert_eq!(decode_pov_hat(18_000), (false, true, false, false));
        assert_eq!(decode_pov_hat(22_500), (false, true, true, false));
        assert_eq!(decode_pov_hat(27_000), (false, false, true, false));
        assert_eq!(decode_pov_hat(31_500), (true, false, true, false));
    }

    #[test]
    fn winmm_presets_map_axes_and_buttons() {
        let sample = WinmmRawSample {
            x: 32_768,
            y: 0, // WinMM top = up -> +1.0
            z: 65_535,
            r: 0,
            u: 32_768,
            v: 32_768,
            x_min: 0,
            x_max: 65_535,
            y_min: 0,
            y_max: 65_535,
            z_min: 0,
            z_max: 65_535,
            r_min: 0,
            r_max: 65_535,
            u_min: 0,
            u_max: 65_535,
            v_min: 0,
            v_max: 65_535,
            has_z: true,
            has_r: true,
            has_u: false,
            has_v: false,
            has_pov: true,
            buttons: 0b0000_0000_0001, // button 0 pressed
            pov: 9_000,
        };

        let generic = decode_winmm_state(&sample, "generic");
        assert!(approx_eq(generic.axes.ly, 1.0, 1e-3));
        assert!(approx_eq(generic.axes.rx, 1.0, 1e-3));
        assert!(approx_eq(generic.axes.ry, 1.0, 1e-3));
        assert!(generic.buttons.a && !generic.buttons.x);
        assert!(generic.buttons.dpad_right);

        let ps = decode_winmm_state(&sample, "ps_dinput");
        assert!(ps.buttons.x && !ps.buttons.a);

        let ps_alias = decode_winmm_state(&sample, "playstation");
        assert!(ps_alias.buttons.x && !ps_alias.buttons.a);

        let swapped = decode_winmm_state(&sample, "swapped_zr");
        assert!(approx_eq(swapped.axes.rx, -1.0, 1e-3));
        assert!(approx_eq(swapped.axes.ry, -1.0, 1e-3));

        let swapped_alias = decode_winmm_state(&sample, "swapped_z");
        assert!(approx_eq(swapped_alias.axes.rx, -1.0, 1e-3));
        assert!(approx_eq(swapped_alias.axes.ry, -1.0, 1e-3));
    }

    #[test]
    fn gamepad_config_serde_defaults_for_partial_json() {
        let cfg: GamepadConfig = serde_json::from_str(r#"{"inner_deadzone_l": 12}"#).unwrap();
        assert_eq!(cfg.inner_deadzone_l, 12);
        assert_eq!(cfg.inner_deadzone_r, 8);
        assert_eq!(cfg.outer_deadzone_l, 98);
        assert_eq!(cfg.outer_deadzone_r, 98);
        assert_eq!(cfg.anti_deadzone_l, 0);
        assert_eq!(cfg.curve_l, "linear");
        assert_eq!(cfg.curve_gamma_l, 1.0);
        assert_eq!(cfg.trigger_deadzone, 5);
        assert_eq!(cfg.trigger_hair, 95);
        assert_eq!(cfg.rumble_scale, 100);
        assert_eq!(cfg.dinput_preset, "generic");
        assert_eq!(cfg.emulation_target, "off");
        assert_eq!(cfg.selected_source_id, None);
        assert!(!cfg.gyro_enabled);
        assert_eq!(cfg.gyro_mode, "right_stick");
        assert_eq!(cfg.gyro_activation, "lt");
        assert_eq!(cfg.gyro_sensitivity, 1.5);
        assert_eq!(cfg.gyro_deadzone, 1.5);
        assert_eq!(cfg.gyro_smoothing, 25);
        assert!(!cfg.gyro_invert_x);
        assert!(!cfg.gyro_invert_y);
        assert_eq!(cfg.gyro_yaw_axis, "yaw");
    }

    #[test]
    fn xinput_axis_normalization_hits_endpoints() {
        assert_eq!(normalize_xinput_axis(-32768), -1.0);
        assert_eq!(normalize_xinput_axis(0), 0.0);
        assert_eq!(normalize_xinput_axis(32767), 1.0);
    }

    fn write_i16_le(buf: &mut [u8], offset: usize, val: i16) {
        buf[offset..offset + 2].copy_from_slice(&val.to_le_bytes());
    }

    #[test]
    fn parse_ds4_dualsense_and_switch_pro_imu_reports() {
        // DS4 USB report 0x01: gyro 13..19, accel 19..25, scale 1/16 deg/s
        let mut ds4 = [0u8; 64];
        ds4[0] = 0x01;
        write_i16_le(&mut ds4, 13, 160); // 10.0 deg/s
        write_i16_le(&mut ds4, 15, -320); // -20.0 deg/s
        write_i16_le(&mut ds4, 17, 80); // 5.0 deg/s
        write_i16_le(&mut ds4, 19, 8192); // 1.0 g
        write_i16_le(&mut ds4, 21, -4096); // -0.5 g
        write_i16_le(&mut ds4, 23, 0);
        let parsed_ds4 = parse_imu_report(ImuDeviceKind::DualShock4, &ds4).unwrap();
        assert!(parsed_ds4.available);
        assert!(approx_eq(parsed_ds4.pitch, 10.0, 1e-4));
        assert!(approx_eq(parsed_ds4.yaw, -20.0, 1e-4));
        assert!(approx_eq(parsed_ds4.roll, 5.0, 1e-4));
        assert!(approx_eq(parsed_ds4.accel_x, 1.0, 1e-4));
        assert!(approx_eq(parsed_ds4.accel_y, -0.5, 1e-4));
        assert!(parse_imu_report(ImuDeviceKind::DualShock4, &[0x02; 64]).is_none());
        assert!(parse_imu_report(ImuDeviceKind::DualShock4, &[0x01; 20]).is_none());

        // DualSense USB report 0x01: gyro 16..22, accel 22..28, scale 1/16 deg/s
        let mut ds5 = [0u8; 64];
        ds5[0] = 0x01;
        write_i16_le(&mut ds5, 16, -240); // -15.0 deg/s
        write_i16_le(&mut ds5, 18, 480); // 30.0 deg/s
        write_i16_le(&mut ds5, 20, -160); // -10.0 deg/s
        write_i16_le(&mut ds5, 22, 0);
        write_i16_le(&mut ds5, 24, 8192);
        write_i16_le(&mut ds5, 26, -8192);
        let parsed_ds5 = parse_imu_report(ImuDeviceKind::DualSense, &ds5).unwrap();
        assert!(approx_eq(parsed_ds5.pitch, -15.0, 1e-4));
        assert!(approx_eq(parsed_ds5.yaw, 30.0, 1e-4));
        assert!(approx_eq(parsed_ds5.roll, -10.0, 1e-4));
        assert!(approx_eq(parsed_ds5.accel_y, 1.0, 1e-4));
        assert!(approx_eq(parsed_ds5.accel_z, -1.0, 1e-4));

        // Switch Pro report 0x30: accel 13..19, gyro 19..25, scale 0.070 deg/s
        let mut pro = [0u8; 64];
        pro[0] = 0x30;
        write_i16_le(&mut pro, 13, 4096);
        write_i16_le(&mut pro, 15, 0);
        write_i16_le(&mut pro, 17, -4096);
        write_i16_le(&mut pro, 19, 100); // 7.0 deg/s
        write_i16_le(&mut pro, 21, -200); // -14.0 deg/s
        write_i16_le(&mut pro, 23, 300); // 21.0 deg/s
        let parsed_pro = parse_imu_report(ImuDeviceKind::SwitchPro, &pro).unwrap();
        assert!(approx_eq(parsed_pro.pitch, 7.0, 1e-3));
        assert!(approx_eq(parsed_pro.yaw, -14.0, 1e-3));
        assert!(approx_eq(parsed_pro.roll, 21.0, 1e-3));
        assert!(approx_eq(parsed_pro.accel_x, 1.0, 1e-3));
        assert!(approx_eq(parsed_pro.accel_z, -1.0, 1e-3));
        assert!(parse_imu_report(ImuDeviceKind::SwitchPro, &[0x01; 64]).is_none());
    }

    #[test]
    fn gyro_activation_modes_work_as_expected() {
        let mut cfg = GamepadConfig::default();
        let btns = GamepadButtons {
            lb: true,
            rb: false,
            ..Default::default()
        };

        // Disabled by default
        assert!(!gyro_is_active(&cfg, &btns, 1.0));

        cfg.gyro_enabled = true;
        cfg.gyro_activation = "lt".into();
        assert!(!gyro_is_active(&cfg, &btns, 0.1));
        assert!(gyro_is_active(&cfg, &btns, 0.5));

        cfg.gyro_activation = "always".into();
        assert!(gyro_is_active(&cfg, &GamepadButtons::default(), 0.0));

        cfg.gyro_activation = "lb".into();
        assert!(gyro_is_active(&cfg, &btns, 0.0));
        assert!(!gyro_is_active(&cfg, &GamepadButtons::default(), 1.0));

        cfg.gyro_activation = "rb".into();
        assert!(!gyro_is_active(&cfg, &btns, 1.0));
        assert!(gyro_is_active(
            &cfg,
            &GamepadButtons {
                rb: true,
                ..Default::default()
            },
            0.0
        ));
    }

    #[test]
    fn gyro_deadzone_stick_and_mouse_outputs() {
        let cfg = GamepadConfig {
            gyro_enabled: true,
            gyro_activation: "always".into(),
            gyro_sensitivity: 1.5,
            gyro_deadzone: 2.0,
            gyro_yaw_axis: "yaw".into(),
            ..Default::default()
        };
        let btns = GamepadButtons::default();

        // Inside deadzone -> unchanged stick and zero mouse delta
        let quiet = GamepadGyro {
            available: true,
            pitch: 1.0,
            yaw: 1.0,
            roll: 50.0,
            ..Default::default()
        };
        assert_eq!(
            apply_gyro_to_stick(0.2, -0.3, &quiet, &btns, 0.0, &cfg),
            (0.2, -0.3)
        );
        assert_eq!(compute_gyro_mouse_delta(&quiet, &btns, 0.0, &cfg), (0, 0));

        // Above deadzone along yaw & pitch
        let moving = GamepadGyro {
            available: true,
            pitch: 32.0,
            yaw: 0.0,
            roll: 12.0,
            ..Default::default()
        };
        // Net pitch = 30.0 deg/s * 1.5 = 45.0 -> +0.5 on stick Y
        let (sx, sy) = apply_gyro_to_stick(0.1, 0.2, &moving, &btns, 0.0, &cfg);
        assert!(approx_eq(sx, 0.1, 1e-4));
        assert!(approx_eq(sy, 0.7, 1e-4));

        // Mouse delta: dx=0, dy = -(45.0 * 0.25).round() = -11
        let (dx, dy) = compute_gyro_mouse_delta(&moving, &btns, 0.0, &cfg);
        assert_eq!((dx, dy), (0, -11));

        // Roll mode + invert X/Y
        let roll_cfg = GamepadConfig {
            gyro_yaw_axis: "roll".into(),
            gyro_invert_x: true,
            gyro_invert_y: true,
            ..cfg
        };
        let (dx_r, dy_r) = compute_gyro_mouse_delta(&moving, &btns, 0.0, &roll_cfg);
        assert!(
            dx_r < 0,
            "inverted roll should yield negative dx, got {dx_r}"
        );
        assert!(
            dy_r > 0,
            "inverted pitch should yield positive dy, got {dy_r}"
        );

        // Unavailable gyro always returns passthrough / (0, 0)
        let unavail = GamepadGyro::default();
        assert_eq!(
            apply_gyro_to_stick(0.4, -0.2, &unavail, &btns, 1.0, &roll_cfg),
            (0.4, -0.2)
        );
        assert_eq!(
            compute_gyro_mouse_delta(&unavail, &btns, 1.0, &roll_cfg),
            (0, 0)
        );
    }

    fn encode_sony_touch_finger(active: bool, raw_x: u16, raw_y: u16) -> [u8; 4] {
        let b0 = if active { 0x01 } else { 0x81 };
        let b1 = (raw_x & 0xFF) as u8;
        let b2 = (((raw_x >> 8) & 0x0F) as u8) | (((raw_y & 0x0F) as u8) << 4);
        let b3 = ((raw_y >> 4) & 0xFF) as u8;
        [b0, b1, b2, b3]
    }

    #[test]
    fn decode_sony_touch_finger_handles_active_inactive_and_short() {
        let short = decode_sony_touch_finger(&[0x00, 0x10, 0x20], 1919.0, 941.0);
        assert_eq!(short, TouchFinger::default());

        let active_bytes = encode_sony_touch_finger(true, 1919, 941);
        let f1 = decode_sony_touch_finger(&active_bytes, 1919.0, 941.0);
        assert!(f1.active);
        assert!(approx_eq(f1.x, 1.0, 1e-4));
        assert!(approx_eq(f1.y, 1.0, 1e-4));

        let mid_bytes = encode_sony_touch_finger(false, 960, 470);
        let f2 = decode_sony_touch_finger(&mid_bytes, 1919.0, 941.0);
        assert!(!f2.active);
        assert!(approx_eq(f2.x, 960.0 / 1919.0, 1e-4));
        assert!(approx_eq(f2.y, 470.0 / 941.0, 1e-4));
    }

    #[test]
    fn parse_ds4_dualsense_and_switch_pro_touchpad_reports() {
        // DS4 USB report 0x01: clicked at buf[7] & 0x02, fingers at 35..39 and 39..43
        let mut ds4 = [0u8; 64];
        ds4[0] = 0x01;
        ds4[7] = 0x02;
        ds4[35..39].copy_from_slice(&encode_sony_touch_finger(true, 0, 941));
        ds4[39..43].copy_from_slice(&encode_sony_touch_finger(false, 1919, 0));

        let tp_ds4 = parse_touchpad_report(ImuDeviceKind::DualShock4, &ds4).unwrap();
        assert!(tp_ds4.available);
        assert!(tp_ds4.clicked);
        assert!(tp_ds4.finger1.active);
        assert!(approx_eq(tp_ds4.finger1.x, 0.0, 1e-4));
        assert!(approx_eq(tp_ds4.finger1.y, 1.0, 1e-4));
        assert!(!tp_ds4.finger2.active);
        assert!(approx_eq(tp_ds4.finger2.x, 1.0, 1e-4));
        assert!(approx_eq(tp_ds4.finger2.y, 0.0, 1e-4));

        // DS4 unclicked + short/wrong report id rejected
        ds4[7] = 0x00;
        let tp_ds4_unclicked = parse_touchpad_report(ImuDeviceKind::DualShock4, &ds4).unwrap();
        assert!(!tp_ds4_unclicked.clicked);
        assert!(parse_touchpad_report(ImuDeviceKind::DualShock4, &[0x01; 42]).is_none());
        assert!(parse_touchpad_report(ImuDeviceKind::DualShock4, &[0x02; 64]).is_none());

        // DualSense USB report 0x01: clicked at buf[10] & 0x02, fingers at 33..37 and 37..41
        let mut ds5 = [0u8; 64];
        ds5[0] = 0x01;
        ds5[10] = 0x02;
        ds5[33..37].copy_from_slice(&encode_sony_touch_finger(true, 960, 540));
        ds5[37..41].copy_from_slice(&encode_sony_touch_finger(true, 1919, 1079));

        let tp_ds5 = parse_touchpad_report(ImuDeviceKind::DualSense, &ds5).unwrap();
        assert!(tp_ds5.available);
        assert!(tp_ds5.clicked);
        assert!(tp_ds5.finger1.active);
        assert!(approx_eq(tp_ds5.finger1.x, 960.0 / 1919.0, 1e-4));
        assert!(approx_eq(tp_ds5.finger1.y, 540.0 / 1079.0, 1e-4));
        assert!(tp_ds5.finger2.active);
        assert!(approx_eq(tp_ds5.finger2.x, 1.0, 1e-4));
        assert!(approx_eq(tp_ds5.finger2.y, 1.0, 1e-4));
        assert!(parse_touchpad_report(ImuDeviceKind::DualSense, &[0x01; 40]).is_none());

        // Switch Pro has no touchpad
        let tp_pro = parse_touchpad_report(ImuDeviceKind::SwitchPro, &[0x30; 64]).unwrap();
        assert!(!tp_pro.available);
        assert!(!tp_pro.clicked);
    }

    #[test]
    fn winmm_ps_preset_maps_touchpad_click_bit_13() {
        let mut sample = WinmmRawSample {
            x: 32_768,
            y: 32_768,
            z: 32_768,
            r: 32_768,
            u: 32_768,
            v: 32_768,
            x_min: 0,
            x_max: 65_535,
            y_min: 0,
            y_max: 65_535,
            z_min: 0,
            z_max: 65_535,
            r_min: 0,
            r_max: 65_535,
            u_min: 0,
            u_max: 65_535,
            v_min: 0,
            v_max: 65_535,
            has_z: true,
            has_r: true,
            has_u: false,
            has_v: false,
            has_pov: false,
            buttons: 1 << 13,
            pov: 65_535,
        };

        assert!(
            decode_winmm_state(&sample, "ps_dinput")
                .buttons
                .touchpad_click
        );
        assert!(
            decode_winmm_state(&sample, "playstation")
                .buttons
                .touchpad_click
        );
        assert!(
            !decode_winmm_state(&sample, "generic")
                .buttons
                .touchpad_click
        );

        sample.buttons = 0;
        assert!(
            !decode_winmm_state(&sample, "ps_dinput")
                .buttons
                .touchpad_click
        );
    }

    fn encode_linux_js_event(time: u32, value: i16, kind: u8, number: u8) -> [u8; 8] {
        let mut out = [0u8; 8];
        out[0..4].copy_from_slice(&time.to_ne_bytes());
        out[4..6].copy_from_slice(&value.to_ne_bytes());
        out[6] = kind;
        out[7] = number;
        out
    }

    #[test]
    fn linux_js_event_parsing_and_state_updates() {
        assert!(parse_linux_js_event(&[0u8; 7]).is_none());

        let mut state = LinuxJsDeviceState::default();
        // Initial axis events with JS_EVENT_INIT must still populate state and axis_count.
        let init_lt = parse_linux_js_event(&encode_linux_js_event(
            10,
            -32767,
            JS_EVENT_AXIS | JS_EVENT_INIT,
            2,
        ))
        .unwrap();
        let init_hat_y = parse_linux_js_event(&encode_linux_js_event(
            11,
            -32767,
            JS_EVENT_AXIS | JS_EVENT_INIT,
            7,
        ))
        .unwrap();
        let btn_a =
            parse_linux_js_event(&encode_linux_js_event(12, 1, JS_EVENT_BUTTON, 0)).unwrap();
        let btn_oob =
            parse_linux_js_event(&encode_linux_js_event(13, 1, JS_EVENT_BUTTON, 99)).unwrap();

        apply_linux_js_event(&mut state, init_lt);
        apply_linux_js_event(&mut state, init_hat_y);
        apply_linux_js_event(&mut state, btn_a);
        apply_linux_js_event(&mut state, btn_oob);

        assert_eq!(state.axis_count, 8);
        assert!(state.axis_seen[2]);
        assert!(!state.axis_seen[5]);
        assert_eq!(state.axes[2], -32767);
        assert_eq!(state.axes[7], -32767);
        assert!(state.buttons[0]);
    }

    #[test]
    fn linux_js_modern_8_axis_maps_sticks_triggers_hat_and_buttons() {
        let mut raw = LinuxJsDeviceState::default();
        let events = [
            (0, -32768i16, JS_EVENT_AXIS), // LX = -1.0
            (1, -32768, JS_EVENT_AXIS),    // LY = +1.0 (inverted)
            (2, 0, JS_EVENT_AXIS),         // LT = 0.5
            (3, 32767, JS_EVENT_AXIS),     // RX = +1.0
            (4, 32767, JS_EVENT_AXIS),     // RY = -1.0 (inverted)
            // axis 5 unseen -> RT stays 0.0
            (6, 32767, JS_EVENT_AXIS),  // Hat right
            (7, -32767, JS_EVENT_AXIS), // Hat up
            (0, 1, JS_EVENT_BUTTON),    // A
            (6, 1, JS_EVENT_BUTTON),    // Back
            (7, 1, JS_EVENT_BUTTON),    // Start
            (8, 1, JS_EVENT_BUTTON),    // Guide
            (9, 1, JS_EVENT_BUTTON),    // L3
            (10, 1, JS_EVENT_BUTTON),   // R3
        ];
        for (idx, val, kind) in events {
            apply_linux_js_event(
                &mut raw,
                LinuxJsEvent {
                    _time: 0,
                    value: val,
                    kind,
                    number: idx,
                },
            );
        }

        let gp = linux_js_to_gamepad_state(&raw, "generic");
        assert!(approx_eq(gp.axes.lx, -1.0, 1e-4));
        assert!(approx_eq(gp.axes.ly, 1.0, 1e-4));
        assert!(approx_eq(gp.axes.lt, 0.5, 1e-3));
        assert!(approx_eq(gp.axes.rx, 1.0, 1e-4));
        assert!(approx_eq(gp.axes.ry, -1.0, 1e-4));
        assert_eq!(gp.axes.rt, 0.0);
        assert!(gp.buttons.dpad_right);
        assert!(gp.buttons.dpad_up);
        assert!(!gp.buttons.dpad_left);
        assert!(!gp.buttons.dpad_down);
        assert!(gp.buttons.a && gp.buttons.back && gp.buttons.start && gp.buttons.guide);
        assert!(gp.buttons.l3 && gp.buttons.r3);
    }

    #[test]
    fn linux_js_legacy_6_axis_and_ps_preset_and_virtual_skip() {
        let mut raw = LinuxJsDeviceState::default();
        for (idx, val, kind) in [
            (2u8, 32767i16, JS_EVENT_AXIS),
            (3, -32768, JS_EVENT_AXIS),
            (5, 32767, JS_EVENT_AXIS),
            (0, 1, JS_EVENT_BUTTON),
            (6, 1, JS_EVENT_BUTTON),
            (13, 1, JS_EVENT_BUTTON),
        ] {
            apply_linux_js_event(
                &mut raw,
                LinuxJsEvent {
                    _time: 0,
                    value: val,
                    kind,
                    number: idx,
                },
            );
        }

        let ps = linux_js_to_gamepad_state(&raw, "ps_dinput");
        assert!(ps.buttons.x && !ps.buttons.a);
        assert!(ps.buttons.touchpad_click);
        assert_eq!(ps.axes.lt, 1.0);
        assert_eq!(ps.axes.rt, 0.0);
        assert!(ps.buttons.dpad_down);
        assert!(approx_eq(ps.axes.rx, 1.0, 1e-4));
        assert!(approx_eq(ps.axes.ry, 1.0, 1e-4));

        let swapped = linux_js_to_gamepad_state(&raw, "swapped_zr");
        assert!(approx_eq(swapped.axes.rx, -1.0, 1e-4));
        assert!(approx_eq(swapped.axes.ry, -1.0, 1e-4));

        assert!(is_virtual_gamepad_name("DeviceHUB Virtual Xbox 360"));
        assert!(is_virtual_gamepad_name("DeviceHUB Virtual DualShock 4 "));
        assert!(!is_virtual_gamepad_name(
            "Sony Interactive Entertainment DualSense"
        ));
        assert_eq!(parse_sysfs_hex_u16("054c\n"), Some(0x054C));
        assert_eq!(parse_sysfs_hex_u16("0x045e"), Some(0x045E));
        assert_eq!(parse_sysfs_hex_u16(""), None);
    }
}
