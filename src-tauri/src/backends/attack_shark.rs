use crate::traits::{RgbColor, RgbController};
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

/// Serializes Attack Shark USB HID Feature Report transactions so concurrent writes never collide.
static HID_LOCK: Mutex<()> = Mutex::new(());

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
        ((val + 1) / 2, true)
    } else {
        (val, false)
    };
    if target > 22000 {
        let combined = 199 + (target - 10100) / 100;
        return ((combined & 0xFF) as u8, ((combined >> 8) & 0xFF) as u8, is_double);
    }
    if target > 5000 && target % 100 == 0 {
        let idx = ((target / 100) as usize).saturating_sub(1).min(DPI_3311.len() - 1);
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
        if x_byte == 0xEB {
            return DPI_MAGIC;
        }
        val = val.saturating_mul(2);
    }
    val.min(DPI_MAX)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseDpiStage {
    pub stage: u8,
    pub dpi: u16,
    pub enabled: bool,
    pub color: RgbColor,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseDpiConfig {
    pub profile: u8,
    pub current_stage: u8, // 0-based index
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
pub struct MouseLightingConfig {
    pub profile: u8,
    pub mode: String, // off, steady, breathing, neon, rainbow, steady-dpi, breathing-dpi
    pub led_speed: u8, // 1..=5
    pub brightness: u8, // 1..=8
    pub color: RgbColor,
    pub sleep_minutes: f32, // 0.5..=30.0 (0.5 step)
    pub deep_sleep_minutes: u8, // 1..=60
    pub debounce_ms: u8, // 4..=50 (even)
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
pub struct MouseButtonBinding {
    pub slot: u8,
    pub label: String,
    pub action: String,
    pub read_only: bool,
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
        MouseButtonBinding { slot: 1, label: "Left Click".into(), action: "left-click".into(), read_only: false },
        MouseButtonBinding { slot: 2, label: "Right Click".into(), action: "right-click".into(), read_only: false },
        MouseButtonBinding { slot: 3, label: "Middle Click".into(), action: "middle-click".into(), read_only: false },
        MouseButtonBinding { slot: 4, label: "DPI Cycle".into(), action: "dpi-cycle".into(), read_only: false },
        MouseButtonBinding { slot: 7, label: "Side Forward".into(), action: "forward".into(), read_only: false },
        MouseButtonBinding { slot: 8, label: "Side Backward".into(), action: "backward".into(), read_only: false },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MouseBatteryInfo {
    pub connected: bool,
    pub percent: Option<u8>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

pub struct AttackSharkController;

impl AttackSharkController {
    pub fn new() -> Self {
        Self
    }

    fn open_vendor_device() -> Result<(HidDevice, String), String> {
        let api = HidApi::new().map_err(|e| format!("HID API init failed: {e}"))?;
        let pids = [PID_DONGLE, PID_WIRED_1, PID_WIRED_2];

        // Prefer vendor-defined usage page (>= 0xFF00) on interface 2 (COL03/COL04)
        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == VENDOR_ID && pids.contains(&d.product_id()))
            .collect();

        if candidates.is_empty() {
            return Err("Attack Shark X11 not detected (VID 0x1D57)".into());
        }

        // Sort so vendor-defined usage pages on interface 2 come first
        candidates.sort_by_key(|d| {
            let iface_score = if d.interface_number() == 2 { 0 } else { 1 };
            let usage_score = if d.usage_page() >= 0xFF00 { 0 } else { 1 };
            (iface_score, usage_score)
        });

        for info in candidates {
            if let Ok(dev) = info.open_device(&api) {
                let mode = if info.product_id() == PID_DONGLE {
                    "2.4GHz Wireless"
                } else {
                    "USB-C Wired"
                };
                return Ok((dev, mode.into()));
            }
        }

        Err("Found Attack Shark X11, but failed to open vendor HID interface".into())
    }

    /// Sends a Feature Report by probing all vendor HID collections on the Attack Shark dongle
    /// (Windows splits MI_02 into COL01..COL04, and only one collection exposes Feature Reports 0x04..0xA0)
    /// and trying both the trimmed HID descriptor transfer size and full vendor frame size.
    fn send_feature_smart(payload: &[u8], trimmed_len: Option<usize>) -> Result<(), String> {
        let _guard = HID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let api = HidApi::new().map_err(|e| format!("HID API init failed: {e}"))?;
        let pids = [PID_DONGLE, PID_WIRED_1, PID_WIRED_2];
        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == VENDOR_ID && pids.contains(&d.product_id()))
            .collect();

        if candidates.is_empty() {
            return Err("Attack Shark mouse not detected (VID 0x1D57)".into());
        }

        // Prioritize vendor-defined usage pages (>= 0xFF00) on interface 2
        candidates.sort_by_key(|d| {
            let usage_score = if d.usage_page() >= 0xFF00 { 0 } else { 1 };
            let iface_score = if d.interface_number() == 2 { 0 } else { 1 };
            (usage_score, iface_score)
        });

        let mut last_err = String::from("No matching HID feature collection accepted the report");

        for info in candidates {
            if let Ok(dev) = info.open_device(&api) {
                // 1) Try descriptor-trimmed length first (Windows HidD_SetFeature requires exact descriptor size)
                if let Some(tlen) = trimmed_len {
                    if tlen <= payload.len() && dev.send_feature_report(&payload[..tlen]).is_ok() {
                        return Ok(());
                    }
                }
                // 2) Try full vendor payload length
                match dev.send_feature_report(payload) {
                    Ok(()) => return Ok(()),
                    Err(e) => last_err = e.to_string(),
                }
            }
        }

        Err(format!("HID SetFeature failed on all collections: {last_err}"))
    }

    /// Finds the exact HID collection that accepts Feature Report 0xA0 (read grant).
    fn open_feature_device() -> Result<(HidDevice, String), String> {
        let api = HidApi::new().map_err(|e| format!("HID API init failed: {e}"))?;
        let pids = [PID_DONGLE, PID_WIRED_1, PID_WIRED_2];
        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == VENDOR_ID && pids.contains(&d.product_id()))
            .collect();

        if candidates.is_empty() {
            return Err("Attack Shark mouse not detected (VID 0x1D57)".into());
        }

        candidates.sort_by_key(|d| {
            let usage_score = if d.usage_page() >= 0xFF00 { 0 } else { 1 };
            let iface_score = if d.interface_number() == 2 { 0 } else { 1 };
            (usage_score, iface_score)
        });

        // Probe with a harmless GET_FEATURE 0xA0 to identify the config collection
        for info in &candidates {
            if let Ok(dev) = info.open_device(&api) {
                let mut probe = [0u8; GRANT_LEN];
                probe[0] = RID_READ;
                if dev.get_feature_report(&mut probe).is_ok() {
                    let mode = if info.product_id() == PID_DONGLE {
                        "2.4GHz Wireless"
                    } else {
                        "USB-C Wired"
                    };
                    return Ok((dev, mode.into()));
                }
            }
        }

        // Fallback to first vendor device
        Self::open_vendor_device()
    }

    fn read_feature_with_grant(dev: &HidDevice, rid: u8, len: usize, param: u8) -> Result<Vec<u8>, String> {
        let mut grant = [0u8; GRANT_LEN];
        grant[0] = RID_READ;
        grant[1] = rid;
        grant[2] = len as u8;
        grant[3] = 0x00;
        grant[4] = param;

        dev.send_feature_report(&grant)
            .map_err(|e| format!("Grant SET_FEATURE 0xA0 failed: {e}"))?;

        thread::sleep(Duration::from_millis(260));

        let mut grant_resp = [0u8; GRANT_LEN];
        grant_resp[0] = RID_READ;
        let _ = dev.get_feature_report(&mut grant_resp);

        let mut payload = vec![0u8; len];
        payload[0] = rid;
        let read = dev
            .get_feature_report(&mut payload)
            .map_err(|e| format!("GET_FEATURE 0x{rid:02X} failed: {e}"))?;
        if read < 4 {
            return Err(format!("Short read for 0x{rid:02X}: got {read}/{len} bytes"));
        }
        // Zero-pad if descriptor returned trimmed transfer size (e.g. 52 vs 56, 13 vs 15)
        payload.resize(len, 0);
        Ok(payload)
    }

    pub fn read_status(&self) -> MouseStatus {
        let Ok((dev, conn_mode)) = Self::open_feature_device() else {
            return MouseStatus {
                connected: false,
                model: "Attack Shark X11".into(),
                connection_mode: "Disconnected".into(),
                polling_rate_hz: 1000,
                battery_percent: None,
                battery_state: None,
                dpi: MouseDpiConfig::default(),
                lighting: MouseLightingConfig::default(),
            };
        };

        let dpi = Self::read_dpi_internal(&dev).unwrap_or_default();
        let lighting = Self::read_lighting_internal(&dev).unwrap_or_default();
        let polling_rate_hz = Self::read_polling_internal(&dev).unwrap_or(1000);
        let (battery_percent, battery_state) = Self::poll_battery_internal(&dev);

        MouseStatus {
            connected: true,
            model: "Attack Shark X11".into(),
            connection_mode: conn_mode,
            polling_rate_hz,
            battery_percent,
            battery_state,
            dpi,
            lighting,
        }
    }

    fn read_dpi_internal(dev: &HidDevice) -> Result<MouseDpiConfig, String> {
        let raw = Self::read_feature_with_grant(dev, RID_DPI, DPI_LEN, 1)?;
        let active_mask = raw[5];
        let double_mask = raw[6];
        let mut stages = Vec::with_capacity(6);
        for i in 0..6 {
            let x = raw[8 + i];
            let y = raw[16 + i];
            let is_double = ((double_mask >> i) & 1) != 0;
            let base = 25 + 3 * i;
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
            current_stage: raw[24].min(5),
            stages,
        })
    }

    fn read_lighting_internal(dev: &HidDevice) -> Result<MouseLightingConfig, String> {
        let raw = Self::read_feature_with_grant(dev, RID_LIGHT, LIGHT_LEN, 1)?;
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

    fn read_polling_internal(dev: &HidDevice) -> Result<u16, String> {
        let raw = Self::read_feature_with_grant(dev, RID_POLL, POLL_LEN, 1)?;
        let hz = match raw[3] {
            0x08 => 125,
            0x04 => 250,
            0x02 => 500,
            0x01 => 1000,
            _ => 1000,
        };
        Ok(hz)
    }

    fn poll_battery_internal(dev: &HidDevice) -> (Option<u8>, Option<String>) {
        // Drain up to 4 interrupt-IN packets (total ~160ms) looking for Report 0x03 battery event
        let mut buf = [0u8; 8];
        for _ in 0..4 {
            if let Ok(n) = dev.read_timeout(&mut buf, 45) {
                if n >= 5 && buf[0] == RID_EVENT && (buf[2] == 0x40 || buf[2] == 0x41) {
                    let state = match buf[3] {
                        0x01 => "discharging",
                        0x02 => "full",
                        0x03 => "charging",
                        _ => "unknown",
                    };
                    return (Some(buf[4].min(100)), Some(state.into()));
                }
            } else {
                break;
            }
        }
        (None, None)
    }

    /// Opens ALL vendor-defined HID collections on interface 2 of the Attack Shark dongle
    /// (Windows splits MI_02 into separate COL01..COL04 handles; Report 0x03 interrupt-IN
    /// events may arrive on a different collection than Feature Reports).
    pub fn open_all_vendor_collections() -> Vec<HidDevice> {
        let Ok(api) = HidApi::new() else {
            return vec![];
        };
        let pids = [PID_DONGLE, PID_WIRED_1, PID_WIRED_2];
        let mut out = Vec::new();
        for info in api.device_list() {
            if info.vendor_id() == VENDOR_ID
                && pids.contains(&info.product_id())
                && (info.interface_number() == 2 || info.usage_page() >= 0xFF00)
            {
                if let Ok(dev) = info.open_device(&api) {
                    let _ = dev.set_blocking_mode(false);
                    out.push(dev);
                }
            }
        }
        out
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

    /// Lightweight background probe across ALL vendor HID collections for Report 0x03 battery events.
    pub fn probe_battery(&self) -> MouseBatteryInfo {
        let devices = Self::open_all_vendor_collections();
        if devices.is_empty() {
            return MouseBatteryInfo {
                connected: false,
                percent: None,
                state: None,
            };
        }

        // Listen for ~600ms across all vendor collections
        let mut buf = [0u8; 16];
        for _ in 0..12 {
            for dev in &devices {
                if let Ok(n) = dev.read(&mut buf) {
                    if let Some((pct, st)) = Self::parse_battery_event(&buf[..n]) {
                        return MouseBatteryInfo {
                            connected: true,
                            percent: Some(pct),
                            state: Some(st),
                        };
                    }
                }
            }
            thread::sleep(Duration::from_millis(50));
        }

        MouseBatteryInfo {
            connected: true,
            percent: None,
            state: None,
        }
    }

    pub fn apply_dpi(&self, cfg: &MouseDpiConfig) -> Result<(), String> {
        let mut buf = [0u8; DPI_LEN];
        buf[0] = RID_DPI;
        buf[1] = DPI_LEN as u8;
        buf[2] = cfg.profile.clamp(1, 5);
        buf[3] = ((cfg.lift_off_distance.min(2) & 0x0F) << 4) | if cfg.angle_snap { 1 } else { 0 };
        buf[4] = (if cfg.motion_sync { 0x10 } else { 0 }) | if cfg.ripple_control { 1 } else { 0 };

        let mut active_mask = 0u8;
        let mut double_mask = 0u8;

        for (i, st) in cfg.stages.iter().take(8).enumerate() {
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
        buf[24] = cfg.current_stage.min(7);
        buf[49] = 0x02; // confirmation flash

        let sum = checksum16(&buf, 3, 50);
        buf[50] = (sum >> 8) as u8;
        buf[51] = (sum & 0xFF) as u8;

        // Descriptor transfer size for 0x04 is 52 bytes (full vendor buffer is 56)
        Self::send_feature_smart(&buf, Some(52))
            .map_err(|e| format!("Failed to write Attack Shark DPI report: {e}"))
    }

    pub fn apply_lighting(&self, cfg: &MouseLightingConfig) -> Result<(), String> {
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

        // Descriptor transfer size for 0x05 is 13 bytes (full vendor buffer is 15)
        Self::send_feature_smart(&buf, Some(13))
            .map_err(|e| format!("Failed to write Attack Shark lighting report: {e}"))
    }

    pub fn apply_polling_rate(&self, profile: u8, hz: u16) -> Result<(), String> {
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

        // Descriptor transfer size for 0x06 is 7 bytes (full vendor buffer is 9)
        Self::send_feature_smart(&buf, Some(7))
            .map_err(|e| format!("Failed to write Attack Shark polling rate: {e}"))
    }

    /// Reads current button mappings (Report 0x08) from Attack Shark mouse.
    pub fn read_buttons(&self, profile: u8) -> Vec<MouseButtonBinding> {
        let Ok((dev, _)) = Self::open_feature_device() else {
            return default_button_bindings();
        };
        let Ok(raw) = Self::read_feature_with_grant(&dev, RID_BUTTONS, BUTTON_LEN, profile.clamp(1, 5)) else {
            return default_button_bindings();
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

    /// Writes custom button mappings (Report 0x08) using read-modify-write.
    /// Returns an error if reading the existing bindings fails rather than wiping untouched slots with zeros.
    pub fn apply_buttons(&self, profile: u8, bindings: &[MouseButtonBinding]) -> Result<(), String> {
        let prof = profile.clamp(1, 5);
        let (dev, _) = Self::open_feature_device()?;
        let mut buf = Self::read_feature_with_grant(&dev, RID_BUTTONS, BUTTON_LEN, prof)?;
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

        // Trailing checksum at bytes 57..59 (u16 BE sum of bytes 3..57)
        if buf.len() >= 59 {
            let sum = checksum16(&buf, 3, 57);
            buf[57] = (sum >> 8) as u8;
            buf[58] = (sum & 0xFF) as u8;
        }

        Self::send_feature_smart(&buf, Some(59))
            .map_err(|e| format!("Failed to write Attack Shark button mapping: {e}"))
    }
}

impl RgbController for AttackSharkController {
    fn device_name(&self) -> String {
        "Attack Shark X11 Mouse".into()
    }

    fn is_connected(&self) -> bool {
        Self::open_vendor_device().is_ok()
    }

    fn apply_static_color(&self, color: RgbColor) -> Result<(), String> {
        let cfg = MouseLightingConfig {
            mode: "steady".into(),
            color,
            ..Default::default()
        };
        self.apply_lighting(&cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_roundtrip_common_values() {
        for dpi in [400u16, 800, 1200, 1600, 2400, 3200, 5000, 8000, 10000, 16000, 20000] {
            let (x, y, dbl) = dpi_to_bytes(dpi);
            assert_eq!(bytes_to_dpi(x, y, dbl), dpi, "round-trip failed for {dpi}");
        }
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
        assert_eq!(AttackSharkController::parse_battery_event(&[0x01, 0x00]), None);
    }
}
