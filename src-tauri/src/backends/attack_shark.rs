use crate::traits::{RgbColor, RgbController};
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::ffi::CString;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

const PIDS: [u16; 3] = [PID_DONGLE, PID_WIRED_1, PID_WIRED_2];

struct HidCache {
    api: HidApi,
    preferred_feature_path: Option<CString>,
    preferred_feature_pid: Option<u16>,
}

/// Single mutex owning the cached `HidApi` and serializing Attack Shark USB HID
/// transactions so concurrent writes never collide and deadlock is impossible.
static HID_CACHE: Mutex<Option<HidCache>> = Mutex::new(None);

fn with_hid_cache<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce(&mut HidCache) -> Result<T, String>,
{
    let mut guard = HID_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        let api = HidApi::new().map_err(|e| format!("HID API init failed: {e}"))?;
        *guard = Some(HidCache {
            api,
            preferred_feature_path: None,
            preferred_feature_pid: None,
        });
    }
    let cache = guard.as_mut().expect("HID cache initialized above");
    f(cache)
}

/// Priority key for sorting Attack Shark HID candidates.
/// Command collection (`interface == 2 && usage_page == 0x000B`) has highest priority
/// for Feature Reports, followed by vendor collections (`usage_page >= 0xFF00`),
/// followed by other collections on `interface == 2`.
fn candidate_priority_key(interface_number: i32, usage_page: u16) -> (u8, u8) {
    let prio = if interface_number == 2 && usage_page == 0x000B {
        0
    } else if usage_page >= 0xFF00 {
        1
    } else if interface_number == 2 {
        2
    } else {
        3
    };
    let iface_tie = if interface_number == 2 { 0 } else { 1 };
    (prio, iface_tie)
}

/// Enumerates Attack Shark HID candidates sorted with the command collection
/// (`interface == 2 && usage_page == 0x000B`) first, then vendor-defined usage pages
/// (`>= 0xFF00`), then interface 2.
fn sorted_candidates(api: &HidApi) -> Vec<&hidapi::DeviceInfo> {
    let mut candidates: Vec<_> = api
        .device_list()
        .filter(|d| d.vendor_id() == VENDOR_ID && PIDS.contains(&d.product_id()))
        .collect();

    candidates.sort_by_key(|d| candidate_priority_key(d.interface_number(), d.usage_page()));
    candidates
}

pub const VENDOR_ID: u16 = 0x1D57;
pub const PID_DONGLE: u16 = 0xFA60;
pub const PID_WIRED_1: u16 = 0xFA61;
pub const PID_WIRED_2: u16 = 0xFA55;

const RID_EVENT: u8 = 0x03;
const RID_DPI: u8 = 0x04;
const RID_LIGHT: u8 = 0x05;
const RID_POLL: u8 = 0x06;
const RID_BUTTONS: u8 = 0x08;
const RID_READ: u8 = 0xA0;

const DPI_LEN: usize = 0x38;
const LIGHT_LEN: usize = 0x0F;
const POLL_LEN: usize = 0x09;
const BUTTON_LEN: usize = 0x3B;
const GRANT_LEN: usize = 0x08;

const DPI_MIN: u16 = 50;
const DPI_MAX: u16 = 26000;
const DPI_MAGIC: u16 = 20100;
const MAX_DPI_STAGES: usize = 8;

/// PAW3311 optical sensor DPI lookup table (shared across Attack Shark X11 / X6 / X3).
const DPI_3311: [u8; 220] = [
    0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0E, 0x0F, 0x10, 0x11, 0x12,
    0x13, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x22, 0x23, 0x24, 0x25,
    0x26, 0x27, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x36, 0x37, 0x38,
    0x39, 0x3A, 0x3B, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x4A, 0x4B,
    0x4C, 0x4D, 0x4E, 0x4F, 0x51, 0x52, 0x53, 0x54, 0x55, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5E,
    0x5F, 0x60, 0x61, 0x62, 0x63, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6B, 0x6C, 0x6D, 0x6E, 0x6F, 0x70,
    0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7F, 0x80, 0x81, 0x82, 0x83,
    0x84, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x8D, 0x8E, 0x8F, 0x90, 0x91, 0x93, 0x94, 0x95, 0x96,
    0x97, 0x98, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0x9F, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0xA7, 0xA8, 0xA9,
    0xAA, 0xAB, 0xAC, 0xAE, 0xAF, 0xB0, 0xB1, 0xB2, 0xB3, 0xB5, 0xB6, 0xB7, 0xB8, 0xB9, 0xBB, 0xBC,
    0xBD, 0xBE, 0xBF, 0xC0, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCC, 0xCD, 0xCF,
    0xD0, 0xD1, 0xD2, 0xD3, 0xD4, 0xD6, 0xD7, 0xD8, 0xD9, 0xDA, 0xDB, 0xDD, 0xDE, 0xDF, 0xE0, 0xE1,
    0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xE8, 0xEA, 0xEB, 0x76, 0x77, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7F,
    0x80, 0x81, 0x82, 0x83, 0x84, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x8D,
];

fn checksum16(buf: &[u8], start: usize, end: usize) -> u16 {
    buf[start..end].iter().map(|&b| b as u32).sum::<u32>() as u16
}

pub fn dpi_to_bytes(dpi: u16) -> (u8, u8, bool) {
    if dpi == 0 {
        return (0, 0, false);
    }
    let val = dpi.clamp(DPI_MIN, DPI_MAX);
    if val == DPI_MAGIC {
        return (0xEB, 0x01, true);
    }
    let (target, is_double) = if val > 10000 {
        (val.div_ceil(2), true)
    } else {
        (val, false)
    };
    if target > 22000 {
        let combined = 199 + (target - 10100) / 100;
        return (
            (combined & 0xFF) as u8,
            ((combined >> 8) & 0xFF) as u8,
            is_double,
        );
    }
    if target > 5000 && target % 100 == 0 {
        let idx = ((target / 100) as usize)
            .saturating_sub(1)
            .min(DPI_3311.len() - 1);
        return (DPI_3311[idx], 0x01, is_double);
    }
    let idx = (((target.saturating_sub(50)) / 50) as usize).min(DPI_3311.len() - 1);
    (DPI_3311[idx], 0x00, is_double)
}

pub fn bytes_to_dpi(x_byte: u8, y_byte: u8, is_double: bool) -> u16 {
    if x_byte == 0 && y_byte == 0 {
        return 0;
    }
    let mut val: u16 = match y_byte {
        0 => DPI_3311
            .iter()
            .position(|&b| b == x_byte)
            .map(|i| (i as u16) * 50 + 50)
            .unwrap_or(DPI_MIN),
        1 => DPI_3311
            .iter()
            .position(|&b| b == x_byte)
            .map(|i| (i as u16) * 100 + 100)
            .unwrap_or(100),
        _ => {
            let combined = ((y_byte as u16) << 8) | (x_byte as u16);
            10100u16.saturating_add(combined.saturating_sub(199).saturating_mul(100))
        }
    };
    if is_double {
        if x_byte == 0xEB && y_byte == 0x01 {
            return DPI_MAGIC;
        }
        val = val.saturating_mul(2);
    }
    val.min(DPI_MAX)
}

/// Returns the true hardware-applied DPI after sensor table quantization and clamping.
pub fn quantize_dpi(dpi: u16) -> u16 {
    let (x, y, is_double) = dpi_to_bytes(dpi);
    bytes_to_dpi(x, y, is_double)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseDpiStage {
    pub stage: u8,
    pub dpi: u16,
    pub enabled: bool,
    pub color: RgbColor,
}

impl Default for MouseDpiStage {
    fn default() -> Self {
        Self {
            stage: 1,
            dpi: 800,
            enabled: true,
            color: RgbColor::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseDpiConfig {
    pub profile: u8,
    pub current_stage: u8,     // 0-based index
    pub lift_off_distance: u8, // 0, 1, 2
    pub angle_snap: bool,
    pub motion_sync: bool,
    pub ripple_control: bool,
    pub stages: Vec<MouseDpiStage>,
}

impl Default for MouseDpiConfig {
    fn default() -> Self {
        let defaults = [
            (800, RgbColor::new(255, 0, 0)),
            (1600, RgbColor::new(0, 255, 0)),
            (2400, RgbColor::new(0, 0, 255)),
            (3200, RgbColor::new(255, 255, 0)),
            (5000, RgbColor::new(0, 255, 255)),
            (22000, RgbColor::new(255, 0, 255)),
        ];
        Self {
            profile: 1,
            current_stage: 1,
            lift_off_distance: 0,
            angle_snap: false,
            motion_sync: false,
            ripple_control: true,
            stages: defaults
                .iter()
                .enumerate()
                .map(|(i, &(dpi, color))| MouseDpiStage {
                    stage: (i + 1) as u8,
                    dpi,
                    enabled: true,
                    color,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseLightingConfig {
    pub profile: u8,
    pub mode: String, // off, steady, breathing, neon, rainbow, steady-dpi, breathing-dpi
    pub led_speed: u8, // 1..=5
    pub brightness: u8, // 1..=8
    pub color: RgbColor,
    pub sleep_minutes: f32,     // 0.5..=30.0 (0.5 step)
    pub deep_sleep_minutes: u8, // 1..=60
    pub debounce_ms: u8,        // 4..=50 (even)
}

impl Default for MouseLightingConfig {
    fn default() -> Self {
        Self {
            profile: 1,
            mode: "steady".into(),
            led_speed: 3,
            brightness: 8,
            color: RgbColor::new(0, 229, 255),
            sleep_minutes: 3.0,
            deep_sleep_minutes: 10,
            debounce_ms: 8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseButtonBinding {
    pub slot: u8,
    pub label: String,
    pub action: String,
    pub read_only: bool,
}

impl Default for MouseButtonBinding {
    fn default() -> Self {
        Self {
            slot: 1,
            label: String::new(),
            action: "left-click".into(),
            read_only: false,
        }
    }
}

fn action_to_byte(name: &str) -> u8 {
    match name {
        "disabled" => 0x01,
        "left-click" => 0x02,
        "right-click" => 0x03,
        "middle-click" => 0x04,
        "backward" => 0x05,
        "forward" => 0x06,
        "double-click" => 0x07,
        "fire" => 0x08,
        "scroll-up" => 0x09,
        "scroll-down" => 0x0A,
        "dpi-cycle" => 0x0D,
        "dpi-plus" => 0x0E,
        "dpi-minus" => 0x0F,
        "play-pause" => 0x18,
        "mute" => 0x1A,
        "volume-up" => 0x1B,
        "volume-down" => 0x1C,
        "polling-rate-cycle" => 0x40,
        _ => 0x02,
    }
}

fn byte_to_action(code: u8) -> String {
    match code {
        0x01 => "disabled",
        0x02 => "left-click",
        0x03 => "right-click",
        0x04 => "middle-click",
        0x05 => "backward",
        0x06 => "forward",
        0x07 => "double-click",
        0x08 => "fire",
        0x09 => "scroll-up",
        0x0A => "scroll-down",
        0x0D => "dpi-cycle",
        0x0E => "dpi-plus",
        0x0F => "dpi-minus",
        0x18 => "play-pause",
        0x1A => "mute",
        0x1B => "volume-up",
        0x1C => "volume-down",
        0x40 => "polling-rate-cycle",
        _ => "left-click",
    }
    .into()
}

pub fn default_button_bindings() -> Vec<MouseButtonBinding> {
    vec![
        MouseButtonBinding {
            slot: 1,
            label: "Left Click".into(),
            action: "left-click".into(),
            read_only: false,
        },
        MouseButtonBinding {
            slot: 2,
            label: "Right Click".into(),
            action: "right-click".into(),
            read_only: false,
        },
        MouseButtonBinding {
            slot: 3,
            label: "Middle Click".into(),
            action: "middle-click".into(),
            read_only: false,
        },
        MouseButtonBinding {
            slot: 6,
            label: "DPI Cycle".into(),
            action: "dpi-cycle".into(),
            read_only: false,
        },
        MouseButtonBinding {
            slot: 7,
            label: "Side Forward".into(),
            action: "forward".into(),
            read_only: false,
        },
        MouseButtonBinding {
            slot: 8,
            label: "Side Backward".into(),
            action: "backward".into(),
            read_only: false,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MouseBatteryInfo {
    pub connected: bool,
    pub percent: Option<u8>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseStatus {
    pub connected: bool,
    pub model: String,
    pub connection_mode: String,
    pub polling_rate_hz: u16,
    pub battery_percent: Option<u8>,
    pub battery_state: Option<String>,
    pub dpi: MouseDpiConfig,
    pub lighting: MouseLightingConfig,
}

impl Default for MouseStatus {
    fn default() -> Self {
        Self {
            connected: false,
            model: "Attack Shark X11".into(),
            connection_mode: "Disconnected".into(),
            polling_rate_hz: 1000,
            battery_percent: None,
            battery_state: None,
            dpi: MouseDpiConfig::default(),
            lighting: MouseLightingConfig::default(),
        }
    }
}

fn light_mode_to_byte(mode: &str) -> u8 {
    match mode {
        "off" => 0x00,
        "steady" => 0x01,
        "breathing" => 0x02,
        "neon" => 0x03,
        "rainbow" => 0x04,
        "steady-dpi" => 0x05,
        "breathing-dpi" => 0x06,
        _ => 0x01,
    }
}

fn byte_to_light_mode(b: u8) -> String {
    match b {
        0x00 => "off",
        0x01 => "steady",
        0x02 => "breathing",
        0x03 => "neon",
        0x04 => "rainbow",
        0x05 => "steady-dpi",
        0x06 => "breathing-dpi",
        _ => "steady",
    }
    .into()
}

/// Builds the 56-byte Feature Report `0x04` (DPI & sensor settings).
/// Descriptor transfer size on Windows is 52 bytes.
pub fn build_dpi_report(cfg: &MouseDpiConfig) -> [u8; DPI_LEN] {
    let mut buf = [0u8; DPI_LEN];
    buf[0] = RID_DPI;
    buf[1] = DPI_LEN as u8;
    buf[2] = cfg.profile.clamp(1, 5);
    buf[3] = ((cfg.lift_off_distance.min(2) & 0x0F) << 4) | if cfg.angle_snap { 1 } else { 0 };
    buf[4] = (if cfg.motion_sync { 0x10 } else { 0 }) | if cfg.ripple_control { 1 } else { 0 };

    let mut active_mask = 0u8;
    let mut double_mask = 0u8;

    for (i, st) in cfg.stages.iter().take(MAX_DPI_STAGES).enumerate() {
        if st.enabled {
            active_mask |= 1 << i;
        }
        let (x, y, is_double) = dpi_to_bytes(st.dpi);
        buf[8 + i] = x;
        buf[16 + i] = y;
        if is_double {
            double_mask |= 1 << i;
        }
        let base = 25 + 3 * i;
        buf[base] = st.color.r;
        buf[base + 1] = st.color.g;
        buf[base + 2] = st.color.b;
    }

    buf[5] = if active_mask == 0 { 0x3F } else { active_mask };
    buf[6] = double_mask;
    buf[7] = 0x20;
    // Attack Shark X11 wire byte 24 is 1-based (1..=8), whereas internal `current_stage` is 0-based (0..=7).
    buf[24] = (cfg.current_stage.saturating_add(1)).clamp(1, MAX_DPI_STAGES as u8);
    buf[49] = 0x02; // confirmation flash

    let sum = checksum16(&buf, 3, 50);
    buf[50] = (sum >> 8) as u8;
    buf[51] = (sum & 0xFF) as u8;
    buf
}

/// Builds the 15-byte Feature Report `0x05` (lighting, sleep & debounce settings).
/// Descriptor transfer size on Windows is 13 bytes.
pub fn build_lighting_report(cfg: &MouseLightingConfig) -> [u8; LIGHT_LEN] {
    let mut buf = [0u8; LIGHT_LEN];
    buf[0] = RID_LIGHT;
    buf[1] = LIGHT_LEN as u8;
    buf[2] = cfg.profile.clamp(1, 5);
    buf[3] = (light_mode_to_byte(&cfg.mode) << 4) & 0xF0;

    let deep_sleep = cfg.deep_sleep_minutes.clamp(1, 60);
    let speed = cfg.led_speed.clamp(1, 5);
    let bright = cfg.brightness.clamp(1, 8);

    buf[4] = (deep_sleep & 0xF0) | (speed & 0x0F);
    buf[5] = ((deep_sleep & 0x0F) << 4) | (bright & 0x0F);
    buf[6] = cfg.color.r;
    buf[7] = cfg.color.g;
    buf[8] = cfg.color.b;
    buf[9] = ((cfg.sleep_minutes * 2.0).round() as u8).clamp(1, 60);
    let debounce_even = (cfg.debounce_ms.clamp(4, 50) / 2) * 2;
    buf[10] = debounce_even / 2;

    let sum = checksum16(&buf, 3, 11);
    buf[11] = (sum >> 8) as u8;
    buf[12] = (sum & 0xFF) as u8;
    buf
}

/// Builds the 9-byte Feature Report `0x06` (polling rate).
/// Descriptor transfer size on Windows is 7 bytes.
pub fn build_polling_report(profile: u8, hz: u16) -> Result<[u8; POLL_LEN], String> {
    let rate_byte: u8 = match hz {
        125 => 0x08,
        250 => 0x04,
        500 => 0x02,
        1000 => 0x01,
        _ => return Err(format!("Unsupported polling rate: {hz} Hz")),
    };
    let mut buf = [0u8; POLL_LEN];
    buf[0] = RID_POLL;
    buf[1] = POLL_LEN as u8;
    buf[2] = profile.clamp(1, 5);
    buf[3] = rate_byte;
    buf[4] = !rate_byte;
    Ok(buf)
}

/// Builds a clean 59-byte vendor-default Feature Report `0x08` buffer containing all 18
/// button slots (1=left, 2=right, 3=middle, 4..5=disabled, 6=dpi-cycle, 7=forward,
/// 8=backward, 9..16=disabled, 17=scroll-up, 18=scroll-down) with the single-byte write checksum.
pub fn default_buttons_raw(profile: u8) -> Vec<u8> {
    let mut buf = vec![0u8; BUTTON_LEN];
    buf[0] = RID_BUTTONS;
    buf[1] = BUTTON_LEN as u8;
    buf[2] = profile.clamp(1, 5);

    const VENDOR_DEFAULT_ACTIONS: [u8; 18] = [
        0x02, // 1: left-click
        0x03, // 2: right-click
        0x04, // 3: middle-click
        0x01, // 4: disabled
        0x01, // 5: disabled (read-only)
        0x0D, // 6: dpi-cycle
        0x06, // 7: forward
        0x05, // 8: backward
        0x01, // 9: disabled
        0x01, // 10: disabled
        0x01, // 11: disabled
        0x01, // 12: disabled
        0x01, // 13: disabled
        0x01, // 14: disabled
        0x01, // 15: disabled
        0x01, // 16: disabled
        0x09, // 17: scroll-up
        0x0A, // 18: scroll-down
    ];

    for (idx, &action) in VENDOR_DEFAULT_ACTIONS.iter().enumerate() {
        let off = 3 + 3 * idx;
        buf[off] = action;
    }

    let sum = checksum16(&buf, 3, 57);
    buf[57] = 0x00;
    buf[58] = (sum & 0xFF) as u8;
    buf
}

/// Validates that a raw buffer returned by `GET_FEATURE 0x08` actually contains a button report
/// (and not stale/garbage dongle memory such as `[0xA0, 0x00, ...]`).
fn is_valid_buttons_frame(raw: &[u8]) -> bool {
    if raw.len() < BUTTON_LEN || raw[0] != RID_BUTTONS {
        return false;
    }
    let actual = checksum16(raw, 3, 57);
    let as_u16_be = ((raw[57] as u16) << 8) | (raw[58] as u16);
    as_u16_be == actual || (raw[57] == 0x00 && raw[58] == (actual & 0xFF) as u8)
}

/// Applies button binding edits onto a Feature Report `0x08` buffer and writes the firmware's
/// single-byte trailing checksum at byte 58 (`buf[57] = 0x00`).
pub fn build_buttons_report(
    mut buf: Vec<u8>,
    profile: u8,
    bindings: &[MouseButtonBinding],
) -> Vec<u8> {
    let prof = profile.clamp(1, 5);
    if buf.len() < BUTTON_LEN {
        buf.resize(BUTTON_LEN, 0);
    }
    buf[0] = RID_BUTTONS;
    buf[1] = BUTTON_LEN as u8;
    buf[2] = prof;

    for b in bindings {
        if b.read_only || b.slot == 5 || b.slot == 0 || b.slot > 18 {
            continue;
        }
        let off = 3 + 3 * ((b.slot as usize) - 1);
        if off + 2 < buf.len() {
            buf[off] = action_to_byte(&b.action);
            buf[off + 1] = 0x00;
            buf[off + 2] = 0x00;
        }
    }

    // Attack Shark X11 Report 0x08 write checksum is a single low byte at offset 58 (byte 57 = 0x00).
    if buf.len() >= 59 {
        let sum = checksum16(&buf, 3, 57);
        buf[57] = 0x00;
        buf[58] = (sum & 0xFF) as u8;
    }
    buf
}

/// Produces a lighting config with steady mode and the given color while preserving
/// profile, speed, brightness, sleep, deep-sleep, and debounce settings.
pub fn with_static_color(base: &MouseLightingConfig, color: RgbColor) -> MouseLightingConfig {
    MouseLightingConfig {
        mode: "steady".into(),
        color,
        ..base.clone()
    }
}

/// Parses and validates a raw Feature Report `0x04` DPI response buffer.
pub fn parse_dpi_response(raw: &[u8]) -> Result<MouseDpiConfig, String> {
    if raw.len() < 52 {
        return Err(format!(
            "Short Attack Shark DPI response: {} bytes (expected >= 52)",
            raw.len()
        ));
    }
    if raw[0] != RID_DPI {
        return Err(format!(
            "Unexpected Attack Shark DPI report ID: 0x{:02X}",
            raw[0]
        ));
    }
    let expected = u16::from_be_bytes([raw[50], raw[51]]);
    let actual = checksum16(raw, 3, 50);
    if expected != 0 && actual != expected {
        return Err(format!(
            "Invalid Attack Shark DPI report checksum: expected 0x{expected:04X}, got 0x{actual:04X}"
        ));
    }

    let active_mask = raw[5];
    let double_mask = raw[6];
    let mut stages = Vec::with_capacity(MAX_DPI_STAGES);
    for i in 0..MAX_DPI_STAGES {
        let base = 25 + 3 * i;
        if 16 + i >= raw.len() || base + 2 >= raw.len() {
            break;
        }
        let x = raw[8 + i];
        let y = raw[16 + i];
        let is_double = ((double_mask >> i) & 1) != 0;
        stages.push(MouseDpiStage {
            stage: (i + 1) as u8,
            dpi: bytes_to_dpi(x, y, is_double),
            enabled: ((active_mask >> i) & 1) != 0,
            color: RgbColor::new(raw[base], raw[base + 1], raw[base + 2]),
        });
    }
    Ok(MouseDpiConfig {
        profile: raw[2].clamp(1, 5),
        lift_off_distance: (raw[3] >> 4).min(2),
        angle_snap: (raw[3] & 0x0F) == 1,
        motion_sync: (raw[4] >> 4) == 1,
        ripple_control: (raw[4] & 0x0F) == 1,
        current_stage: raw[24].saturating_sub(1).min((MAX_DPI_STAGES - 1) as u8),
        stages,
    })
}

/// Parses and strictly validates a raw Feature Report `0x06` polling rate response buffer.
pub fn parse_polling_response(raw: &[u8]) -> Result<u16, String> {
    if raw.len() < 5 || raw[0] != RID_POLL {
        return Err("Invalid Attack Shark polling rate response header".into());
    }
    if raw[4] != 0 && raw[4] != !raw[3] {
        return Err(format!(
            "Attack Shark polling rate complement mismatch: raw[3]=0x{:02X}, raw[4]=0x{:02X}",
            raw[3], raw[4]
        ));
    }
    match raw[3] {
        0x08 => Ok(125),
        0x04 => Ok(250),
        0x02 => Ok(500),
        0x01 => Ok(1000),
        other => Err(format!(
            "Invalid Attack Shark polling rate code: 0x{other:02X}"
        )),
    }
}

/// Partial live hardware read from the Attack Shark X11 where each sub-report is `Some`
/// only when its HID feature read and validation succeeded.
#[derive(Debug, Clone)]
pub struct PartialMouseStatus {
    pub connected: bool,
    pub connection_mode: String,
    pub polling_rate_hz: Option<u16>,
    pub battery_percent: Option<u8>,
    pub battery_state: Option<String>,
    pub dpi: Option<MouseDpiConfig>,
    pub lighting: Option<MouseLightingConfig>,
}

fn descriptor_trimmed_len(rid: u8) -> Option<usize> {
    match rid {
        RID_DPI => Some(52),
        RID_LIGHT => Some(13),
        RID_POLL => Some(7),
        _ => None,
    }
}

fn probe_read_grant(dev: &HidDevice) -> bool {
    for probe_len in [7usize, GRANT_LEN] {
        let mut probe = [0u8; GRANT_LEN];
        probe[0] = RID_READ;
        if dev.get_feature_report(&mut probe[..probe_len]).is_ok() {
            return true;
        }
    }
    false
}

pub struct AttackSharkController;

impl Default for AttackSharkController {
    fn default() -> Self {
        Self::new()
    }
}

impl AttackSharkController {
    pub fn new() -> Self {
        Self
    }

    fn connection_mode_for_pid(pid: u16) -> String {
        if pid == PID_DONGLE {
            "2.4GHz Wireless"
        } else {
            "USB-C Wired"
        }
        .into()
    }

    fn try_send_feature(
        dev: &HidDevice,
        payload: &[u8],
        trimmed_len: Option<usize>,
    ) -> Result<(), String> {
        // 1) Try full vendor payload length first (Windows X11 wireless descriptors use 56 / 15 / 9 bytes)
        match dev.send_feature_report(payload) {
            Ok(()) => Ok(()),
            Err(full_err) => {
                // 2) Fallback to descriptor-trimmed length (some wired descriptors use 52 / 13 / 7 bytes)
                if let Some(tlen) = trimmed_len {
                    if tlen < payload.len() && dev.send_feature_report(&payload[..tlen]).is_ok() {
                        return Ok(());
                    }
                }
                Err(full_err.to_string())
            }
        }
    }

    /// Sends a Feature Report using the cached working collection path first, falling back
    /// to probing all sorted vendor HID collections on the Attack Shark dongle.
    fn send_feature_smart_cached(
        cache: &mut HidCache,
        payload: &[u8],
        trimmed_len: Option<usize>,
    ) -> Result<(), String> {
        let mut last_err = String::from("No matching HID feature collection accepted the report");

        if let Some(path) = cache.preferred_feature_path.clone() {
            match cache.api.open_path(&path) {
                Ok(dev) => match Self::try_send_feature(&dev, payload, trimmed_len) {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        log::debug!(
                            "Cached Attack Shark feature path failed write ({e}); re-scanning"
                        );
                        last_err = e;
                    }
                },
                Err(e) => {
                    log::debug!("Cached Attack Shark feature path failed open ({e}); re-scanning");
                    last_err = e.to_string();
                }
            }
            cache.preferred_feature_path = None;
            cache.preferred_feature_pid = None;
        }

        if let Err(e) = cache.api.refresh_devices() {
            log::debug!("Attack Shark HID refresh_devices failed: {e}");
        }

        let candidate_info: Vec<(CString, u16)> = sorted_candidates(&cache.api)
            .into_iter()
            .map(|d| (d.path().to_owned(), d.product_id()))
            .collect();

        if candidate_info.is_empty() {
            return Err("Attack Shark mouse not detected (VID 0x1D57)".into());
        }

        for (path, pid) in candidate_info {
            if let Ok(dev) = cache.api.open_path(&path) {
                match Self::try_send_feature(&dev, payload, trimmed_len) {
                    Ok(()) => {
                        cache.preferred_feature_path = Some(path);
                        cache.preferred_feature_pid = Some(pid);
                        return Ok(());
                    }
                    Err(e) => last_err = e,
                }
            }
        }

        Err(format!(
            "HID SetFeature failed on all collections: {last_err}"
        ))
    }

    fn send_feature_smart(payload: &[u8], trimmed_len: Option<usize>) -> Result<(), String> {
        with_hid_cache(|cache| Self::send_feature_smart_cached(cache, payload, trimmed_len))
    }

    /// Finds the exact HID collection that accepts Feature Report 0xA0 (read grant),
    /// trying the cached working path first before re-enumerating.
    fn open_feature_device_cached(cache: &mut HidCache) -> Result<(HidDevice, String), String> {
        if let (Some(path), Some(pid)) = (
            cache.preferred_feature_path.clone(),
            cache.preferred_feature_pid,
        ) {
            if let Ok(dev) = cache.api.open_path(&path) {
                if probe_read_grant(&dev) {
                    return Ok((dev, Self::connection_mode_for_pid(pid)));
                }
            }
            cache.preferred_feature_path = None;
            cache.preferred_feature_pid = None;
        }

        if let Err(e) = cache.api.refresh_devices() {
            log::debug!("Attack Shark HID refresh_devices failed: {e}");
        }

        let candidate_info: Vec<(CString, u16)> = sorted_candidates(&cache.api)
            .into_iter()
            .map(|d| (d.path().to_owned(), d.product_id()))
            .collect();

        if candidate_info.is_empty() {
            return Err("Attack Shark mouse not detected (VID 0x1D57)".into());
        }

        // Probe with a harmless GET_FEATURE 0xA0 to identify the config collection
        for (path, pid) in &candidate_info {
            if let Ok(dev) = cache.api.open_path(path) {
                if probe_read_grant(&dev) {
                    cache.preferred_feature_path = Some(path.clone());
                    cache.preferred_feature_pid = Some(*pid);
                    return Ok((dev, Self::connection_mode_for_pid(*pid)));
                }
            }
        }

        // Fallback to first openable sorted vendor device
        for (path, pid) in candidate_info {
            if let Ok(dev) = cache.api.open_path(&path) {
                return Ok((dev, Self::connection_mode_for_pid(pid)));
            }
        }

        Err("Found Attack Shark X11, but failed to open vendor HID interface".into())
    }

    fn read_feature_with_grant(
        dev: &HidDevice,
        rid: u8,
        len: usize,
        param: u8,
    ) -> Result<Vec<u8>, String> {
        let mut grant = [0u8; GRANT_LEN];
        grant[0] = RID_READ;
        grant[1] = rid;
        grant[2] = len as u8;
        grant[3] = 0x00;
        grant[4] = param;

        let mut try_lens = Vec::with_capacity(2);
        // Full vendor report length (56 / 15 / 9) matches Windows HID descriptors; trimmed (52 / 13 / 7) is fallback.
        try_lens.push(len);
        if let Some(trimmed) = descriptor_trimmed_len(rid) {
            if trimmed < len {
                try_lens.push(trimmed);
            }
        }

        let mut last_err = format!("GET_FEATURE 0x{rid:02X} failed");
        // Wireless 2.4GHz X11 dongles often need a second 0xA0 grant after waking/priming the RF buffer.
        for attempt in 0..3 {
            let mut sent_grant_len = None;
            let mut last_grant_err = String::new();
            for grant_len in [GRANT_LEN, 7usize] {
                match dev.send_feature_report(&grant[..grant_len]) {
                    Ok(()) => {
                        sent_grant_len = Some(grant_len);
                        break;
                    }
                    Err(e) => {
                        last_grant_err = e.to_string();
                    }
                }
            }
            let sent_len = match sent_grant_len {
                Some(n) => n,
                None => {
                    last_err = format!("Grant SET_FEATURE 0xA0 failed: {last_grant_err}");
                    continue;
                }
            };

            let ack_lens = if sent_len == GRANT_LEN {
                [GRANT_LEN, 7usize]
            } else {
                [7usize, GRANT_LEN]
            };
            let mut granted = false;
            for _ in 0..8 {
                thread::sleep(Duration::from_millis(40));
                for ack_len in ack_lens {
                    let mut grant_resp = [0u8; GRANT_LEN];
                    grant_resp[0] = RID_READ;
                    if let Ok(n) = dev.get_feature_report(&mut grant_resp[..ack_len]) {
                        if n >= 2 && grant_resp[0] == RID_READ && grant_resp[1] == 0x01 {
                            granted = true;
                        }
                        break;
                    }
                }
                if granted {
                    break;
                }
            }
            if !granted {
                log::debug!(
                    "Grant GET_FEATURE 0xA0 did not return 0x01 ack for 0x{rid:02X} (attempt {})",
                    attempt + 1
                );
                thread::sleep(Duration::from_millis(80));
            }

            for &try_len in &try_lens {
                let mut payload = vec![0u8; try_len];
                payload[0] = rid;
                match dev.get_feature_report(&mut payload) {
                    Ok(read) => {
                        if read < 4 {
                            last_err =
                                format!("Short read for 0x{rid:02X}: got {read}/{try_len} bytes");
                            continue;
                        }
                        if payload[0] != rid {
                            last_err = format!(
                                "Unexpected report ID for 0x{rid:02X}: got 0x{:02X}",
                                payload[0]
                            );
                            continue;
                        }
                        payload.truncate(read);
                        payload.resize(len, 0);
                        return Ok(payload);
                    }
                    Err(e) => {
                        last_err = format!("GET_FEATURE 0x{rid:02X} ({try_len}B) failed: {e}");
                    }
                }
            }
            thread::sleep(Duration::from_millis(60));
        }

        Err(last_err)
    }

    fn read_active_profile_internal(dev: &HidDevice) -> u8 {
        match Self::read_feature_with_grant(dev, 0x0C, 10, 0) {
            Ok(raw) if raw.len() >= 3 && (1..=5).contains(&raw[2]) => raw[2],
            _ => 1,
        }
    }

    /// Reads only the hardware sub-reports that succeed and pass validation, leaving failed reads as `None`.
    pub fn read_status_partial(&self) -> PartialMouseStatus {
        let res = with_hid_cache(|cache| {
            let (dev, conn_mode) = Self::open_feature_device_cached(cache)?;
            let active_profile = Self::read_active_profile_internal(&dev);
            let dpi = match Self::read_dpi_internal(&dev, active_profile) {
                Ok(v) => Some(v),
                Err(e) => {
                    log::warn!("Attack Shark read_dpi failed: {e}");
                    None
                }
            };
            let lighting = match Self::read_lighting_internal(&dev, active_profile) {
                Ok(v) => Some(v),
                Err(e) => {
                    log::warn!("Attack Shark read_lighting failed: {e}");
                    None
                }
            };
            let polling_rate_hz = match Self::read_polling_internal(&dev, active_profile) {
                Ok(v) => Some(v),
                Err(e) => {
                    log::warn!("Attack Shark read_polling failed: {e}");
                    None
                }
            };
            let (battery_percent, battery_state) = Self::poll_battery_internal(&dev);
            Ok(PartialMouseStatus {
                connected: true,
                connection_mode: conn_mode,
                polling_rate_hz,
                battery_percent,
                battery_state,
                dpi,
                lighting,
            })
        });

        match res {
            Ok(partial) => partial,
            Err(e) => {
                log::debug!("Attack Shark read_status_partial could not open device: {e}");
                PartialMouseStatus {
                    connected: false,
                    connection_mode: "Disconnected".into(),
                    polling_rate_hz: None,
                    battery_percent: None,
                    battery_state: None,
                    dpi: None,
                    lighting: None,
                }
            }
        }
    }

    /// Merges a partial hardware read onto `fallback` without fabricating defaults for failed sub-reads.
    /// Returns `(status, any_live_read_ok)`.
    pub fn merge_status_with_fallback(
        partial: &PartialMouseStatus,
        fallback: &MouseStatus,
    ) -> (MouseStatus, bool) {
        if !partial.connected {
            return (fallback.clone(), false);
        }
        let any_live_read_ok = partial.dpi.is_some()
            || partial.lighting.is_some()
            || partial.polling_rate_hz.is_some();
        let status = MouseStatus {
            connected: true,
            model: "Attack Shark X11".into(),
            connection_mode: partial.connection_mode.clone(),
            polling_rate_hz: partial.polling_rate_hz.unwrap_or(fallback.polling_rate_hz),
            battery_percent: partial.battery_percent.or(fallback.battery_percent),
            battery_state: partial
                .battery_state
                .clone()
                .or_else(|| fallback.battery_state.clone()),
            dpi: partial.dpi.clone().unwrap_or_else(|| fallback.dpi.clone()),
            lighting: partial
                .lighting
                .clone()
                .unwrap_or_else(|| fallback.lighting.clone()),
        };
        (status, any_live_read_ok)
    }

    /// Reads live status, falling back per-field to `fallback` instead of fabricating defaults on failed reads.
    /// Returns `(status, any_live_read_ok)`.
    pub fn read_status_with_fallback(&self, fallback: &MouseStatus) -> (MouseStatus, bool) {
        let partial = self.read_status_partial();
        Self::merge_status_with_fallback(&partial, fallback)
    }

    pub fn read_status(&self) -> MouseStatus {
        self.read_status_with_fallback(&MouseStatus::default()).0
    }

    fn read_dpi_internal(dev: &HidDevice, profile: u8) -> Result<MouseDpiConfig, String> {
        let raw = Self::read_feature_with_grant(dev, RID_DPI, DPI_LEN, profile.clamp(1, 5))?;
        parse_dpi_response(&raw)
    }

    fn read_lighting_internal(dev: &HidDevice, profile: u8) -> Result<MouseLightingConfig, String> {
        let raw = Self::read_feature_with_grant(dev, RID_LIGHT, LIGHT_LEN, profile.clamp(1, 5))?;
        let mode = byte_to_light_mode(raw[3] >> 4);
        let led_speed = (raw[4] & 0x0F).clamp(1, 5);
        let brightness = (raw[5] & 0x0F).clamp(1, 8);
        let deep_sleep = ((raw[4] & 0xF0) | (raw[5] >> 4)).clamp(1, 60);
        let sleep_byte = raw[9].clamp(1, 60);
        let debounce = (raw[10].saturating_mul(2)).clamp(4, 50);

        Ok(MouseLightingConfig {
            profile: raw[2].clamp(1, 5),
            mode,
            led_speed,
            brightness,
            color: RgbColor::new(raw[6], raw[7], raw[8]),
            sleep_minutes: (sleep_byte as f32) / 2.0,
            deep_sleep_minutes: deep_sleep,
            debounce_ms: debounce,
        })
    }

    fn read_polling_internal(dev: &HidDevice, profile: u8) -> Result<u16, String> {
        let raw = Self::read_feature_with_grant(dev, RID_POLL, POLL_LEN, profile.clamp(1, 5))?;
        parse_polling_response(&raw)
    }

    fn poll_battery_internal(dev: &HidDevice) -> (Option<u8>, Option<String>) {
        // Drain up to 4 interrupt-IN packets (total ~160ms) looking for Report 0x03 battery event
        let mut buf = [0u8; 8];
        for _ in 0..4 {
            match dev.read_timeout(&mut buf, 45) {
                Ok(n) => {
                    if n >= 5 && buf[0] == RID_EVENT && (buf[2] == 0x40 || buf[2] == 0x41) {
                        let state = match buf[3] {
                            0x01 => "discharging",
                            0x02 => "full",
                            0x03 => "charging",
                            _ => "unknown",
                        };
                        return (Some(buf[4].min(100)), Some(state.into()));
                    }
                }
                Err(e) => {
                    log::debug!("Attack Shark battery interrupt read ended: {e}");
                    break;
                }
            }
        }
        (None, None)
    }

    /// Opens Interrupt-IN event HID collections on interface 2 of the Attack Shark dongle.
    ///
    /// On Windows, MI_02 splits into Col01..Col04:
    /// - `usage_page == 0x000A` (Col03) carries Report 0x03 Interrupt-IN events (DPI cycle `0x10`,
    ///   battery `0x40/0x41`, profile change `0x80`).
    /// - `usage_page == 0x000B` (Col04) is Feature-Report-only; calling `read_timeout` on it
    ///   immediately returns Windows error `0x000006F8` and must NEVER be included here.
    pub fn open_all_vendor_collections() -> Vec<HidDevice> {
        with_hid_cache(|cache| {
            if let Err(e) = cache.api.refresh_devices() {
                log::debug!("Attack Shark HID refresh_devices failed: {e}");
            }
            let candidates = sorted_candidates(&cache.api);
            let mut primary = Vec::new();
            for info in &candidates {
                if info.interface_number() == 2 && info.usage_page() == 0x000A {
                    if let Ok(dev) = info.open_device(&cache.api) {
                        primary.push(dev);
                    }
                }
            }
            if !primary.is_empty() {
                return Ok(primary);
            }

            let mut out = Vec::new();
            for info in candidates {
                // Skip Feature-only command collection (0x000B) whose ReadFile always fails with 0x6F8.
                if info.usage_page() == 0x000B {
                    continue;
                }
                if info.interface_number() == 2 || info.usage_page() >= 0xFF00 {
                    if let Ok(dev) = info.open_device(&cache.api) {
                        out.push(dev);
                    }
                }
            }
            Ok(out)
        })
        .unwrap_or_default()
    }

    /// Parses a raw 5-byte interrupt-IN Report 0x03 battery event if present.
    pub fn parse_battery_event(buf: &[u8]) -> Option<(u8, String)> {
        if buf.len() >= 5 && buf[0] == RID_EVENT && (buf[2] == 0x40 || buf[2] == 0x41) {
            let state = match buf[3] {
                0x01 => "discharging",
                0x02 => "full",
                0x03 => "charging",
                _ => "unknown",
            };
            return Some((buf[4].min(100), state.into()));
        }
        None
    }

    /// Parses an interrupt-IN Report `0x03` DPI cycle event (`03 <dev_id> 10 <stage_1based> ...`)
    /// into a 0-based stage index (`0..=7`).
    pub fn parse_dpi_cycle_event(buf: &[u8]) -> Option<u8> {
        if buf.len() >= 4 && buf[0] == RID_EVENT && buf[2] == 0x10 && (1..=8).contains(&buf[3]) {
            Some(buf[3] - 1)
        } else {
            None
        }
    }

    /// Parses an interrupt-IN Report `0x03` profile changed event (`03 <dev_id> 80 <profile> ...`)
    /// into a 1-based profile number (`1..=5`).
    pub fn parse_profile_changed_event(buf: &[u8]) -> Option<u8> {
        if buf.len() >= 4 && buf[0] == RID_EVENT && buf[2] == 0x80 && (1..=5).contains(&buf[3]) {
            Some(buf[3])
        } else {
            None
        }
    }

    pub fn apply_dpi(&self, cfg: &MouseDpiConfig) -> Result<(), String> {
        let buf = build_dpi_report(cfg);
        // Descriptor transfer size for 0x04 is 52 bytes (full vendor buffer is 56)
        Self::send_feature_smart(&buf, Some(52))
            .map_err(|e| format!("Failed to write Attack Shark DPI report: {e}"))
    }

    pub fn apply_lighting(&self, cfg: &MouseLightingConfig) -> Result<(), String> {
        let buf = build_lighting_report(cfg);
        // Descriptor transfer size for 0x05 is 13 bytes (full vendor buffer is 15)
        Self::send_feature_smart(&buf, Some(13))
            .map_err(|e| format!("Failed to write Attack Shark lighting report: {e}"))
    }

    pub fn apply_polling_rate(&self, profile: u8, hz: u16) -> Result<(), String> {
        let buf = build_polling_report(profile, hz)?;
        // Descriptor transfer size for 0x06 is 7 bytes (full vendor buffer is 9)
        Self::send_feature_smart(&buf, Some(7))
            .map_err(|e| format!("Failed to write Attack Shark polling rate: {e}"))
    }

    /// Reads current button mappings (Report 0x08) from Attack Shark mouse.
    pub fn read_buttons(&self, profile: u8) -> Vec<MouseButtonBinding> {
        let prof = profile.clamp(1, 5);
        let res = with_hid_cache(|cache| {
            let (dev, _) = Self::open_feature_device_cached(cache)?;
            Self::read_feature_with_grant(&dev, RID_BUTTONS, BUTTON_LEN, prof)
        });
        let raw = match res {
            Ok(raw) if is_valid_buttons_frame(&raw) => raw,
            Ok(_) => {
                log::warn!("Attack Shark read_buttons returned invalid frame for profile {prof}");
                return default_button_bindings();
            }
            Err(e) => {
                log::warn!("Attack Shark read_buttons failed for profile {prof}: {e}");
                return default_button_bindings();
            }
        };
        let mut out = default_button_bindings();
        for b in &mut out {
            let off = 3 + 3 * ((b.slot as usize).saturating_sub(1));
            if off < raw.len() {
                b.action = byte_to_action(raw[off]);
            }
        }
        out
    }

    /// Writes custom button mappings (Report 0x08).
    /// Uses read-modify-write when the dongle returns a valid 0x08 frame, and otherwise starts
    /// from the clean vendor-default 18-slot table so uninitialized dongle memory is never written.
    pub fn apply_buttons(
        &self,
        profile: u8,
        bindings: &[MouseButtonBinding],
    ) -> Result<(), String> {
        let prof = profile.clamp(1, 5);
        with_hid_cache(|cache| {
            let (dev, _) = Self::open_feature_device_cached(cache)?;
            let base = match Self::read_feature_with_grant(&dev, RID_BUTTONS, BUTTON_LEN, prof) {
                Ok(raw) if is_valid_buttons_frame(&raw) => raw,
                Ok(_) => {
                    log::debug!(
                        "Attack Shark 0x08 read returned non-button frame; using clean vendor defaults"
                    );
                    default_buttons_raw(prof)
                }
                Err(e) => {
                    log::debug!(
                        "Attack Shark 0x08 read unavailable ({e}); using clean vendor defaults"
                    );
                    default_buttons_raw(prof)
                }
            };
            let buf = build_buttons_report(base, prof, bindings);
            if Self::try_send_feature(&dev, &buf, Some(59)).is_ok() {
                return Ok(());
            }
            drop(dev);
            Self::send_feature_smart_cached(cache, &buf, Some(59))
                .map_err(|e| format!("Failed to write Attack Shark button mapping: {e}"))
        })
    }
}

impl RgbController for AttackSharkController {
    fn device_name(&self) -> String {
        "Attack Shark X11 Mouse".into()
    }

    fn is_connected(&self) -> bool {
        with_hid_cache(|cache| {
            if let Err(e) = cache.api.refresh_devices() {
                log::debug!("Attack Shark HID refresh_devices failed: {e}");
            }
            for info in sorted_candidates(&cache.api) {
                if info.open_device(&cache.api).is_ok() {
                    return Ok(true);
                }
            }
            Ok(false)
        })
        .unwrap_or(false)
    }

    /// Applies a steady static color while preserving the user's existing lighting
    /// settings (profile, speed, brightness, sleep timers, debounce) via read-modify-write.
    /// Returns an error if existing settings cannot be read instead of overwriting them with defaults.
    fn apply_static_color(&self, color: RgbColor) -> Result<(), String> {
        with_hid_cache(|cache| {
            let (dev, _) = Self::open_feature_device_cached(cache)?;
            let active_profile = Self::read_active_profile_internal(&dev);
            let current = Self::read_lighting_internal(&dev, active_profile).map_err(|e| {
                log::warn!(
                    "Attack Shark apply_static_color aborted because reading existing lighting failed (refusing to overwrite user settings): {e}"
                );
                format!(
                    "Failed to read current Attack Shark lighting before applying static color: {e}"
                )
            })?;
            let updated = with_static_color(&current, color);
            let buf = build_lighting_report(&updated);
            if Self::try_send_feature(&dev, &buf, Some(13)).is_ok() {
                return Ok(());
            }
            drop(dev);
            Self::send_feature_smart_cached(cache, &buf, Some(13))
                .map_err(|e| format!("Failed to write Attack Shark lighting report: {e}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_roundtrip_common_values() {
        for dpi in [
            400u16, 800, 1200, 1600, 2400, 3200, 5000, 8000, 10000, 16000, 20000,
        ] {
            let (x, y, dbl) = dpi_to_bytes(dpi);
            assert_eq!(bytes_to_dpi(x, y, dbl), dpi, "round-trip failed for {dpi}");
        }
    }

    #[test]
    fn dpi_edge_cases_and_quantize() {
        assert_eq!(dpi_to_bytes(0), (0, 0, false));
        assert_eq!(quantize_dpi(0), 0);

        for (input, expected_bytes, expected_dpi) in [
            (50u16, (0x01, 0x00, false), 50u16),
            (800, (0x12, 0x00, false), 800),
            (1600, (0x25, 0x00, false), 1600),
            (20100, (0xEB, 0x01, true), 20100),
            (22000, (0x81, 0x01, true), 22000),
            (26000, (0x98, 0x01, true), 26000),
            // Clamping and quantization
            (20, (0x01, 0x00, false), 50),
            (30000, (0x98, 0x01, true), 26000),
            (55, (0x01, 0x00, false), 50),
            (10050, (0x75, 0x00, true), 10000),
        ] {
            assert_eq!(
                dpi_to_bytes(input),
                expected_bytes,
                "bytes mismatch for {input}"
            );
            let applied = quantize_dpi(input);
            assert_eq!(applied, expected_dpi, "quantized DPI mismatch for {input}");
            assert_eq!(
                quantize_dpi(applied),
                applied,
                "quantize_dpi not idempotent for {input}"
            );
        }
    }

    #[test]
    fn action_byte_roundtrip_all_supported() {
        let actions = [
            ("disabled", 0x01u8),
            ("left-click", 0x02),
            ("right-click", 0x03),
            ("middle-click", 0x04),
            ("backward", 0x05),
            ("forward", 0x06),
            ("double-click", 0x07),
            ("fire", 0x08),
            ("scroll-up", 0x09),
            ("scroll-down", 0x0A),
            ("dpi-cycle", 0x0D),
            ("dpi-plus", 0x0E),
            ("dpi-minus", 0x0F),
            ("play-pause", 0x18),
            ("mute", 0x1A),
            ("volume-up", 0x1B),
            ("volume-down", 0x1C),
            ("polling-rate-cycle", 0x40),
        ];
        for (name, byte) in actions {
            assert_eq!(
                action_to_byte(name),
                byte,
                "action_to_byte mismatch for {name}"
            );
            assert_eq!(
                byte_to_action(byte),
                name,
                "byte_to_action mismatch for 0x{byte:02X}"
            );
        }
        assert_eq!(action_to_byte("unknown-action"), 0x02);
        assert_eq!(byte_to_action(0xFE), "left-click");
    }

    #[test]
    fn light_mode_byte_roundtrip_all_supported() {
        let modes = [
            ("off", 0x00u8),
            ("steady", 0x01),
            ("breathing", 0x02),
            ("neon", 0x03),
            ("rainbow", 0x04),
            ("steady-dpi", 0x05),
            ("breathing-dpi", 0x06),
        ];
        for (mode, byte) in modes {
            assert_eq!(light_mode_to_byte(mode), byte, "mode mismatch for {mode}");
            assert_eq!(
                byte_to_light_mode(byte),
                mode,
                "byte mismatch for 0x{byte:02X}"
            );
        }
    }

    #[test]
    fn golden_dpi_report_default() {
        let report = build_dpi_report(&MouseDpiConfig::default());
        assert_eq!(report.len(), 56);
        let mut expected = [0u8; 56];
        expected[0] = 0x04; // RID_DPI
        expected[1] = 0x38; // DPI_LEN
        expected[2] = 0x01; // profile 1
        expected[3] = 0x00; // LOD 0, angle_snap false
        expected[4] = 0x01; // motion_sync false, ripple_control true
        expected[5] = 0x3F; // 6 enabled stages
        expected[6] = 0x20; // stage 6 (22000) has double flag
        expected[7] = 0x20; // constant marker
        expected[8..14].copy_from_slice(&[0x12, 0x25, 0x38, 0x4B, 0x75, 0x81]);
        expected[16..22].copy_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x01]);
        expected[24] = 0x02; // current_stage (0-based 1 => 1-based wire 2)
        expected[25..43].copy_from_slice(&[
            255, 0, 0, // stage 1 red
            0, 255, 0, // stage 2 green
            0, 0, 255, // stage 3 blue
            255, 255, 0, // stage 4 yellow
            0, 255, 255, // stage 5 cyan
            255, 0, 255, // stage 6 magenta
        ]);
        expected[49] = 0x02; // confirmation flash
        expected[50] = 0x0B; // checksum BE high
        expected[51] = 0x2C; // checksum BE low
        assert_eq!(report, expected);
    }

    #[test]
    fn golden_dpi_report_flags_and_disabled_stages() {
        let cfg = MouseDpiConfig {
            profile: 9,           // clamped to 5
            current_stage: 9,     // clamped to 7
            lift_off_distance: 5, // clamped to 2
            angle_snap: true,
            motion_sync: true,
            ripple_control: false,
            stages: vec![
                MouseDpiStage {
                    stage: 1,
                    dpi: 20100,
                    enabled: false,
                    color: RgbColor::new(10, 20, 30),
                },
                MouseDpiStage {
                    stage: 2,
                    dpi: 26000,
                    enabled: false,
                    color: RgbColor::new(40, 50, 60),
                },
            ],
        };
        let report = build_dpi_report(&cfg);
        assert_eq!(report[0], RID_DPI);
        assert_eq!(report[1], 0x38);
        assert_eq!(report[2], 5);
        assert_eq!(report[3], 0x21); // LOD=2 << 4 | angle_snap=1
        assert_eq!(report[4], 0x10); // motion_sync=1 | ripple=0
        assert_eq!(report[5], 0x3F); // all disabled falls back to 0x3F
        assert_eq!(report[6], 0x03); // both stages doubled
        assert_eq!(report[8], 0xEB);
        assert_eq!(report[9], 0x98);
        assert_eq!(report[16], 0x01);
        assert_eq!(report[17], 0x01);
        assert_eq!(report[24], 8);
        assert_eq!(report[49], 0x02);
        let sum = checksum16(&report, 3, 50);
        assert_eq!(
            [report[50], report[51]],
            [(sum >> 8) as u8, (sum & 0xFF) as u8]
        );
    }

    #[test]
    fn golden_lighting_report_default() {
        let report = build_lighting_report(&MouseLightingConfig::default());
        let expected: [u8; 15] = [
            0x05, // RID_LIGHT
            0x0F, // LIGHT_LEN
            0x01, // profile 1
            0x10, // mode steady (1 << 4)
            0x03, // deep_sleep high (0) | speed (3)
            0xA8, // deep_sleep low (10 << 4) | brightness (8)
            0x00, // R
            0xE5, // G (229)
            0xFF, // B (255)
            0x06, // sleep_minutes 3.0 * 2
            0x04, // debounce_ms 8 / 2
            0x02, // checksum BE high
            0xA9, // checksum BE low
            0x00, 0x00,
        ];
        assert_eq!(report, expected);
    }

    #[test]
    fn golden_polling_reports_all_rates() {
        for (hz, byte) in [(125u16, 0x08u8), (250, 0x04), (500, 0x02), (1000, 0x01)] {
            let report = build_polling_report(2, hz).expect("supported polling rate");
            assert_eq!(report, [0x06, 0x09, 0x02, byte, !byte, 0, 0, 0, 0]);
        }
        assert!(build_polling_report(1, 2000).is_err());
    }

    #[test]
    fn golden_buttons_report_rmw_and_skips_readonly() {
        let mut base = default_buttons_raw(1);
        // Pre-populate slot 5 (offset 15) and slot 9 (offset 27) to verify read-only/untouched slots stay intact.
        base[15] = 0xAA;
        base[27] = 0xBB;

        let mut bindings = default_button_bindings();
        bindings.push(MouseButtonBinding {
            slot: 5,
            label: "Side 2".into(),
            action: "disabled".into(),
            read_only: false,
        });
        bindings.push(MouseButtonBinding {
            slot: 9,
            label: "Locked".into(),
            action: "disabled".into(),
            read_only: true,
        });

        let out = build_buttons_report(base, 1, &bindings);
        assert_eq!(out.len(), 59);
        assert_eq!(out[0], 0x08);
        assert_eq!(out[1], 0x3B);
        assert_eq!(out[2], 0x01);
        assert_eq!(out[3], 0x02); // slot 1 left-click
        assert_eq!(out[6], 0x03); // slot 2 right-click
        assert_eq!(out[9], 0x04); // slot 3 middle-click
        assert_eq!(out[12], 0x01); // slot 4 vendor default disabled
        assert_eq!(out[15], 0xAA); // slot 5 untouched (hardcoded read-only)
        assert_eq!(out[18], 0x0D); // slot 6 dpi-cycle
        assert_eq!(out[21], 0x06); // slot 7 forward
        assert_eq!(out[24], 0x05); // slot 8 backward
        assert_eq!(out[27], 0xBB); // slot 9 read-only untouched
        assert_eq!(out[51], 0x09); // slot 17 scroll-up preserved
        assert_eq!(out[54], 0x0A); // slot 18 scroll-down preserved
        let expected_sum = checksum16(&out, 3, 57);
        assert_eq!(out[57], 0x00);
        assert_eq!(out[58], (expected_sum & 0xFF) as u8);
        assert!(is_valid_buttons_frame(&out));
    }

    #[test]
    fn rejects_non_button_or_corrupt_button_frames() {
        let garbage = vec![0xA0u8; BUTTON_LEN];
        assert!(!is_valid_buttons_frame(&garbage));

        let mut bad_sum = default_buttons_raw(1);
        bad_sum[58] ^= 0xFF;
        assert!(!is_valid_buttons_frame(&bad_sum));
    }

    #[test]
    fn with_static_color_preserves_settings() {
        let base = MouseLightingConfig {
            profile: 3,
            mode: "rainbow".into(),
            led_speed: 5,
            brightness: 4,
            color: RgbColor::new(1, 2, 3),
            sleep_minutes: 7.5,
            deep_sleep_minutes: 30,
            debounce_ms: 12,
        };
        let next = with_static_color(&base, RgbColor::new(200, 100, 50));
        assert_eq!(next.mode, "steady");
        assert_eq!(next.color, RgbColor::new(200, 100, 50));
        assert_eq!(next.profile, 3);
        assert_eq!(next.led_speed, 5);
        assert_eq!(next.brightness, 4);
        assert_eq!(next.sleep_minutes, 7.5);
        assert_eq!(next.deep_sleep_minutes, 30);
        assert_eq!(next.debounce_ms, 12);
    }

    #[test]
    fn serde_defaults_allow_partial_json() {
        let dpi: MouseDpiConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(dpi.profile, 1);
        assert_eq!(dpi.stages.len(), 6);

        let stage: MouseDpiStage = serde_json::from_str(r#"{"dpi":1600}"#).unwrap();
        assert_eq!(stage.dpi, 1600);
        assert!(stage.enabled);

        let light: MouseLightingConfig = serde_json::from_str(r#"{"brightness":5}"#).unwrap();
        assert_eq!(light.brightness, 5);
        assert_eq!(light.mode, "steady");

        let btn: MouseButtonBinding = serde_json::from_str(r#"{"slot":2}"#).unwrap();
        assert_eq!(btn.slot, 2);
        assert_eq!(btn.action, "left-click");

        let status: MouseStatus = serde_json::from_str("{}").unwrap();
        assert!(!status.connected);
        assert_eq!(status.polling_rate_hz, 1000);
    }

    #[test]
    fn checksum16_matches_sum() {
        let data = [0x04, 0x38, 0x01, 0x10, 0x20, 0xFF];
        assert_eq!(checksum16(&data, 3, 6), 0x10 + 0x20 + 0xFF);
    }

    #[test]
    fn parse_battery_event_decodes_valid_frame() {
        let frame = [0x03, 0x55, 0x40, 0x03, 87];
        let parsed = AttackSharkController::parse_battery_event(&frame);
        assert_eq!(parsed, Some((87, "charging".to_string())));
        assert_eq!(
            AttackSharkController::parse_battery_event(&[0x01, 0x00]),
            None
        );
    }

    #[test]
    fn bytes_to_dpi_magic_requires_y_byte_one() {
        // True magic encoding (20100 DPI)
        assert_eq!(bytes_to_dpi(0xEB, 0x01, true), 20100);
        // Same x_byte with y_byte == 0 must NOT trigger DPI_MAGIC (index 199 -> 10000 * 2 = 20000)
        assert_eq!(bytes_to_dpi(0xEB, 0x00, true), 20000);
    }

    #[test]
    fn candidate_priority_prefers_interface2_usage_000b_then_vendor_then_iface2() {
        let p_cmd = candidate_priority_key(2, 0x000B);
        let p_vendor_i2 = candidate_priority_key(2, 0xFF00);
        let p_vendor_i1 = candidate_priority_key(1, 0xFF01);
        let p_event = candidate_priority_key(2, 0x000A);
        let p_other = candidate_priority_key(0, 0x0001);
        assert!(p_cmd < p_vendor_i2);
        assert!(p_vendor_i2 < p_vendor_i1);
        assert!(p_vendor_i1 < p_event);
        assert!(p_event < p_other);
    }

    #[test]
    fn dpi_report_current_stage_one_based_roundtrip_and_checksum() {
        for stage_0based in 0u8..8 {
            let cfg = MouseDpiConfig {
                current_stage: stage_0based,
                ..Default::default()
            };
            let raw = build_dpi_report(&cfg);
            assert_eq!(
                raw[24],
                stage_0based + 1,
                "wire byte 24 must be 1-based for stage {stage_0based}"
            );

            let parsed = parse_dpi_response(&raw).expect("valid DPI response");
            assert_eq!(parsed.current_stage, stage_0based);
            assert_eq!(parsed.stages.len(), MAX_DPI_STAGES);
            assert_eq!(parsed.stages[0].dpi, 800);
            assert_eq!(parsed.stages[1].dpi, 1600);
        }

        // Corrupt checksum must fail validation
        let mut corrupt = build_dpi_report(&MouseDpiConfig::default());
        corrupt[51] ^= 0xFF;
        assert!(parse_dpi_response(&corrupt).is_err());

        // Zeroed checksum field is tolerated when firmware omits checksum
        let mut zero_sum = build_dpi_report(&MouseDpiConfig::default());
        zero_sum[50] = 0;
        zero_sum[51] = 0;
        assert!(parse_dpi_response(&zero_sum).is_ok());
    }

    #[test]
    fn parse_polling_response_strict_validation() {
        for (hz, code) in [(125u16, 0x08u8), (250, 0x04), (500, 0x02), (1000, 0x01)] {
            let valid = [RID_POLL, 0x09, 0x01, code, !code, 0, 0, 0, 0];
            assert_eq!(parse_polling_response(&valid).unwrap(), hz);

            let zero_complement = [RID_POLL, 0x09, 0x01, code, 0x00, 0, 0, 0, 0];
            assert_eq!(parse_polling_response(&zero_complement).unwrap(), hz);
        }

        // Invalid rate byte
        assert!(parse_polling_response(&[RID_POLL, 0x09, 0x01, 0x00, 0x00]).is_err());
        assert!(parse_polling_response(&[RID_POLL, 0x09, 0x01, 0x03, !0x03]).is_err());
        // Complement mismatch
        assert!(parse_polling_response(&[RID_POLL, 0x09, 0x01, 0x01, 0x55]).is_err());
        // Wrong report ID
        assert!(parse_polling_response(&[0xA0, 0x09, 0x01, 0x01, !0x01]).is_err());
    }

    #[test]
    fn parse_dpi_cycle_and_profile_changed_events() {
        for stage_1based in 1u8..=8 {
            let pkt = [RID_EVENT, 0x01, 0x10, stage_1based, 0x00];
            assert_eq!(
                AttackSharkController::parse_dpi_cycle_event(&pkt),
                Some(stage_1based - 1)
            );
        }
        assert_eq!(
            AttackSharkController::parse_dpi_cycle_event(&[RID_EVENT, 0x01, 0x10, 0x00, 0x00]),
            None
        );
        assert_eq!(
            AttackSharkController::parse_dpi_cycle_event(&[RID_EVENT, 0x01, 0x10, 0x09, 0x00]),
            None
        );
        assert_eq!(
            AttackSharkController::parse_dpi_cycle_event(&[RID_EVENT, 0x01, 0x10]),
            None
        );

        for profile in 1u8..=5 {
            let pkt = [RID_EVENT, 0x01, 0x80, profile, 0x00];
            assert_eq!(
                AttackSharkController::parse_profile_changed_event(&pkt),
                Some(profile)
            );
        }
        assert_eq!(
            AttackSharkController::parse_profile_changed_event(&[RID_EVENT, 0x01, 0x80, 0x00]),
            None
        );
        assert_eq!(
            AttackSharkController::parse_profile_changed_event(&[RID_EVENT, 0x01, 0x80, 0x06]),
            None
        );
        assert_eq!(
            AttackSharkController::parse_profile_changed_event(&[0x04, 0x01, 0x80, 0x01]),
            None
        );
    }

    #[test]
    fn merge_status_with_fallback_preserves_saved_values_on_failed_reads() {
        let fallback = MouseStatus {
            connected: false,
            model: "Attack Shark X11".into(),
            connection_mode: "Disconnected".into(),
            polling_rate_hz: 500,
            battery_percent: Some(64),
            battery_state: Some("discharging".into()),
            dpi: MouseDpiConfig {
                current_stage: 0,
                ..Default::default()
            },
            lighting: MouseLightingConfig::default(),
        };

        // All sub-reads fail => preserves fallback 500 Hz & stage 0, reports any_live_read_ok = false
        let partial_fail = PartialMouseStatus {
            connected: true,
            connection_mode: "2.4GHz Wireless".into(),
            polling_rate_hz: None,
            battery_percent: None,
            battery_state: None,
            dpi: None,
            lighting: None,
        };
        let (merged_fail, any_ok_fail) =
            AttackSharkController::merge_status_with_fallback(&partial_fail, &fallback);
        assert!(!any_ok_fail);
        assert!(merged_fail.connected);
        assert_eq!(merged_fail.polling_rate_hz, 500);
        assert_eq!(merged_fail.dpi.current_stage, 0);
        assert_eq!(merged_fail.battery_percent, Some(64));

        // Partial live read (DPI succeeds, polling fails) => updates DPI, keeps fallback 500 Hz, any_ok = true
        let live_dpi = MouseDpiConfig {
            current_stage: 3,
            ..Default::default()
        };
        let partial_dpi_only = PartialMouseStatus {
            connected: true,
            connection_mode: "2.4GHz Wireless".into(),
            polling_rate_hz: None,
            battery_percent: Some(80),
            battery_state: Some("charging".into()),
            dpi: Some(live_dpi),
            lighting: None,
        };
        let (merged_partial, any_ok_partial) =
            AttackSharkController::merge_status_with_fallback(&partial_dpi_only, &fallback);
        assert!(any_ok_partial);
        assert_eq!(merged_partial.dpi.current_stage, 3);
        assert_eq!(merged_partial.polling_rate_hz, 500);
        assert_eq!(merged_partial.battery_percent, Some(80));
    }
}
