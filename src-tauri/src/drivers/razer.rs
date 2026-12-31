//! Native Razer 90-byte USB HID feature report driver.
//!
//! Protocol constants, packet structure, XOR CRC range, transaction IDs,
//! LED IDs, matrix types, and VID/PID entries come directly from OpenRGB's
//! `RazerController.{h,cpp}`, `RazerDevices.{h,cpp}`, and `RazerControllerDetect.cpp`.

use crate::drivers::{NativeRgbDevice, NativeRgbRequest, RgbPeripheralDriver};
use crate::traits::RgbColor;
use hidapi::{DeviceInfo, HidApi};
use std::collections::HashSet;
use std::ffi::CString;

pub const RAZER_VID: u16 = 0x1532;

pub const DRIVER_ID: &str = "razer_hid";
pub const BRAND: &str = "Razer";

/// Leading HID report ID byte (0x00) + 90-byte Razer protocol report.
pub const RAZER_REPORT_LEN: usize = 91;

const RAZER_STORAGE_NO_SAVE: u8 = 0x00;

const RAZER_LED_ID_ZERO: u8 = 0x00;
const RAZER_LED_ID_SCROLL_WHEEL: u8 = 0x01;
const RAZER_LED_ID_LOGO: u8 = 0x04;
const RAZER_LED_ID_BACKLIGHT: u8 = 0x05;

const RAZER_EFFECT_ID_OFF: u8 = 0x00;
const RAZER_EFFECT_ID_STATIC: u8 = 0x01;
const RAZER_EFFECT_ID_BREATHING: u8 = 0x02;
const RAZER_EFFECT_ID_SPECTRUM_CYCLE: u8 = 0x03;

const CMD_CLASS_STANDARD: u8 = 0x03;
const CMD_CLASS_EXTENDED: u8 = 0x0F;

const CMD_ID_SET_LED_RGB: u8 = 0x01;
const CMD_ID_SET_LED_EFFECT: u8 = 0x02;
const CMD_ID_EXTENDED_EFFECT: u8 = 0x02;
const CMD_ID_STANDARD_BRIGHTNESS: u8 = 0x03;
const CMD_ID_EXTENDED_BRIGHTNESS: u8 = 0x04;
const CMD_ID_STANDARD_EFFECT: u8 = 0x0A;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RazerMatrixType {
    Standard,
    Extended,
    CustomDeathAdderChroma,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RazerDeviceSpec {
    pub(crate) pid: u16,
    pub(crate) name: &'static str,
    pub(crate) category: &'static str,
    pub(crate) matrix_type: RazerMatrixType,
    pub(crate) transaction_id: u8,
    pub(crate) led_id: u8,
    pub(crate) interface_number: i32,
    pub(crate) usage_page: u16,
    pub(crate) usage: u16,
    pub(crate) max_brightness: u8,
    pub(crate) supports_breathing: bool,
}

const fn mouse_std(
    pid: u16,
    name: &'static str,
    matrix_type: RazerMatrixType,
    transaction_id: u8,
    led_id: u8,
) -> RazerDeviceSpec {
    RazerDeviceSpec {
        pid,
        name,
        category: "mouse",
        matrix_type,
        transaction_id,
        led_id,
        interface_number: 0x00,
        usage_page: 0x01,
        usage: 0x02,
        max_brightness: 255,
        supports_breathing: true,
    }
}

const DEVICES: &[RazerDeviceSpec] = &[
    // Mice (RazerDevices.cpp + RazerControllerDetect.cpp)
    mouse_std(
        0x0064,
        "Razer Basilisk",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x0065,
        "Razer Basilisk Essential",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x0085,
        "Razer Basilisk V2",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    RazerDeviceSpec {
        pid: 0x0099,
        name: "Razer Basilisk V3",
        category: "mouse",
        matrix_type: RazerMatrixType::Extended,
        transaction_id: 0x1F,
        led_id: RAZER_LED_ID_ZERO,
        interface_number: 0x03,
        usage_page: 0x0C,
        usage: 0x01,
        max_brightness: 255,
        supports_breathing: false,
    },
    RazerDeviceSpec {
        pid: 0x00CB,
        name: "Razer Basilisk V3 35K",
        category: "mouse",
        matrix_type: RazerMatrixType::Extended,
        transaction_id: 0x1F,
        led_id: RAZER_LED_ID_ZERO,
        interface_number: 0x03,
        usage_page: 0x0C,
        usage: 0x01,
        max_brightness: 255,
        supports_breathing: false,
    },
    mouse_std(
        0x0086,
        "Razer Basilisk Ultimate (Wired)",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x0088,
        "Razer Basilisk Ultimate (Wireless)",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    RazerDeviceSpec {
        pid: 0x00AA,
        name: "Razer Basilisk V3 Pro (Wired)",
        category: "mouse",
        matrix_type: RazerMatrixType::Extended,
        transaction_id: 0x1F,
        led_id: RAZER_LED_ID_ZERO,
        interface_number: 0x00,
        usage_page: 0x01,
        usage: 0x02,
        max_brightness: 255,
        supports_breathing: false,
    },
    RazerDeviceSpec {
        pid: 0x00AB,
        name: "Razer Basilisk V3 Pro (Wireless)",
        category: "mouse",
        matrix_type: RazerMatrixType::Extended,
        transaction_id: 0x1F,
        led_id: RAZER_LED_ID_ZERO,
        interface_number: 0x00,
        usage_page: 0x01,
        usage: 0x02,
        max_brightness: 255,
        supports_breathing: false,
    },
    mouse_std(
        0x00A3,
        "Razer Cobra",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x00AF,
        "Razer Cobra Pro (Wired)",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x00B0,
        "Razer Cobra Pro (Wireless)",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x0043,
        "Razer DeathAdder Chroma",
        RazerMatrixType::CustomDeathAdderChroma,
        0x1F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x005C,
        "Razer DeathAdder Elite",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x006E,
        "Razer DeathAdder Essential",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    RazerDeviceSpec {
        pid: 0x0098,
        name: "Razer DeathAdder Essential V2",
        category: "mouse",
        matrix_type: RazerMatrixType::Extended,
        transaction_id: 0x1F,
        led_id: RAZER_LED_ID_ZERO,
        interface_number: 0x00,
        usage_page: 0x01,
        usage: 0x02,
        max_brightness: 100,
        supports_breathing: true,
    },
    mouse_std(
        0x0071,
        "Razer DeathAdder Essential (White)",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x0084,
        "Razer DeathAdder V2",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x008C,
        "Razer DeathAdder V2 Mini",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x007C,
        "Razer DeathAdder V2 Pro (Wired)",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x007D,
        "Razer DeathAdder V2 Pro (Wireless)",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x006C,
        "Razer Mamba Elite",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x0046,
        "Razer Mamba Tournament Edition",
        RazerMatrixType::Standard,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x0050,
        "Razer Naga Hex V2",
        RazerMatrixType::Standard,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x0053,
        "Razer Naga Chroma",
        RazerMatrixType::Standard,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x0067,
        "Razer Naga Trinity",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x008F,
        "Razer Naga Pro (Wired)",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x0090,
        "Razer Naga Pro (Wireless)",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x00A7,
        "Razer Naga Pro V2 (Wired)",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x00A8,
        "Razer Naga Pro V2 (Wireless)",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_ZERO,
    ),
    mouse_std(
        0x0078,
        "Razer Viper",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_LOGO,
    ),
    mouse_std(
        0x008A,
        "Razer Viper Mini",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_LOGO,
    ),
    mouse_std(
        0x0091,
        "Razer Viper 8KHz",
        RazerMatrixType::Extended,
        0x1F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x007A,
        "Razer Viper Ultimate (Wired)",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    mouse_std(
        0x007B,
        "Razer Viper Ultimate (Wireless)",
        RazerMatrixType::Extended,
        0x3F,
        RAZER_LED_ID_BACKLIGHT,
    ),
    // Headsets using the 90-byte RazerController protocol (RazerControllerDetect.cpp)
    RazerDeviceSpec {
        pid: 0x0F19,
        name: "Razer Kraken Kitty Edition",
        category: "headset",
        matrix_type: RazerMatrixType::Extended,
        transaction_id: 0x1F,
        led_id: RAZER_LED_ID_BACKLIGHT,
        interface_number: 0x01,
        usage_page: 0x01,
        usage: 0x03,
        max_brightness: 255,
        supports_breathing: true,
    },
    RazerDeviceSpec {
        pid: 0x0F03,
        name: "Razer Tiamat 7.1 V2",
        category: "headset",
        matrix_type: RazerMatrixType::Extended,
        transaction_id: 0x3F,
        led_id: RAZER_LED_ID_BACKLIGHT,
        interface_number: 0x00,
        usage_page: 0x00,
        usage: 0x00,
        max_brightness: 255,
        supports_breathing: true,
    },
];

fn lookup_spec(pid: u16) -> Option<&'static RazerDeviceSpec> {
    DEVICES.iter().find(|d| d.pid == pid)
}

pub(crate) fn lookup_mouse_spec(pid: u16) -> Option<&'static RazerDeviceSpec> {
    DEVICES
        .iter()
        .find(|d| d.pid == pid && d.category == "mouse")
}

pub fn is_supported_vid_pid(vid: u16, pid: u16) -> bool {
    vid == RAZER_VID && lookup_spec(pid).is_some()
}

/// Computes the Razer checksum: XOR of bytes `3..89` in the 91-byte report
/// (shifted by +1 from OpenRazer's 90-byte report due to the leading HID report ID at byte 0).
/// Matches `RazerController::razer_calculate_crc` in OpenRGB.
pub fn razer_calculate_crc(report: &[u8; RAZER_REPORT_LEN]) -> u8 {
    let mut crc = 0u8;
    for &b in &report[3..89] {
        crc ^= b;
    }
    crc
}

pub(crate) fn create_report(
    tx_id: u8,
    cmd_class: u8,
    cmd_id: u8,
    data_size: u8,
) -> [u8; RAZER_REPORT_LEN] {
    let mut buf = [0u8; RAZER_REPORT_LEN];
    buf[0] = 0x00; // report_id
    buf[1] = 0x00; // status = RAZER_STATUS_NEW
    buf[2] = tx_id;
    // buf[3..5] remaining_packets = 0
    // buf[5] protocol_type = 0
    buf[6] = data_size;
    buf[7] = cmd_class;
    buf[8] = cmd_id;
    buf
}

pub(crate) fn finalize_report(mut report: [u8; RAZER_REPORT_LEN]) -> [u8; RAZER_REPORT_LEN] {
    report[89] = razer_calculate_crc(&report);
    report[90] = 0x00; // reserved
    report
}

pub fn build_brightness_report(
    matrix_type: RazerMatrixType,
    tx_id: u8,
    led_id: u8,
    brightness: u8,
) -> [u8; RAZER_REPORT_LEN] {
    let (cmd_class, cmd_id) = match matrix_type {
        RazerMatrixType::Extended => (CMD_CLASS_EXTENDED, CMD_ID_EXTENDED_BRIGHTNESS),
        RazerMatrixType::Standard | RazerMatrixType::CustomDeathAdderChroma => {
            (CMD_CLASS_STANDARD, CMD_ID_STANDARD_BRIGHTNESS)
        }
    };
    let mut report = create_report(tx_id, cmd_class, cmd_id, 0x03);
    report[9] = RAZER_STORAGE_NO_SAVE;
    report[10] = led_id;
    report[11] = brightness;
    finalize_report(report)
}

pub fn build_extended_effect_report(
    tx_id: u8,
    led_id: u8,
    mode: &str,
    color: RgbColor,
) -> [u8; RAZER_REPORT_LEN] {
    let report = match mode.trim().to_ascii_lowercase().as_str() {
        "off" => {
            let mut r = create_report(tx_id, CMD_CLASS_EXTENDED, CMD_ID_EXTENDED_EFFECT, 0x06);
            r[9] = RAZER_STORAGE_NO_SAVE;
            r[10] = led_id;
            r[11] = RAZER_EFFECT_ID_OFF;
            r
        }
        "breathing" => {
            let mut r = create_report(tx_id, CMD_CLASS_EXTENDED, CMD_ID_EXTENDED_EFFECT, 0x09);
            r[9] = RAZER_STORAGE_NO_SAVE;
            r[10] = led_id;
            r[11] = RAZER_EFFECT_ID_BREATHING;
            r[12] = 0x01; // 1 color
            r[14] = 0x01;
            r[15] = color.r;
            r[16] = color.g;
            r[17] = color.b;
            r
        }
        "cycle" | "color-cycle" => {
            let mut r = create_report(tx_id, CMD_CLASS_EXTENDED, CMD_ID_EXTENDED_EFFECT, 0x06);
            r[9] = RAZER_STORAGE_NO_SAVE;
            r[10] = led_id;
            r[11] = RAZER_EFFECT_ID_SPECTRUM_CYCLE;
            r
        }
        _ => {
            let mut r = create_report(tx_id, CMD_CLASS_EXTENDED, CMD_ID_EXTENDED_EFFECT, 0x09);
            r[9] = RAZER_STORAGE_NO_SAVE;
            r[10] = led_id;
            r[11] = RAZER_EFFECT_ID_STATIC;
            r[14] = 0x01;
            r[15] = color.r;
            r[16] = color.g;
            r[17] = color.b;
            r
        }
    };
    finalize_report(report)
}

pub fn build_standard_effect_report(
    tx_id: u8,
    mode: &str,
    color: RgbColor,
) -> [u8; RAZER_REPORT_LEN] {
    let report = match mode.trim().to_ascii_lowercase().as_str() {
        "off" => {
            let mut r = create_report(tx_id, CMD_CLASS_STANDARD, CMD_ID_STANDARD_EFFECT, 0x01);
            r[9] = 0x00;
            r
        }
        "breathing" => {
            let mut r = create_report(tx_id, CMD_CLASS_STANDARD, CMD_ID_STANDARD_EFFECT, 0x08);
            r[9] = 0x03;
            r[10] = 0x01; // 1 color
            r[11] = color.r;
            r[12] = color.g;
            r[13] = color.b;
            r
        }
        "cycle" | "color-cycle" => {
            let mut r = create_report(tx_id, CMD_CLASS_STANDARD, CMD_ID_STANDARD_EFFECT, 0x01);
            r[9] = 0x04;
            r
        }
        _ => {
            let mut r = create_report(tx_id, CMD_CLASS_STANDARD, CMD_ID_STANDARD_EFFECT, 0x04);
            r[9] = 0x06;
            r[10] = color.r;
            r[11] = color.g;
            r[12] = color.b;
            r
        }
    };
    finalize_report(report)
}

fn build_set_led_rgb_report(tx_id: u8, led_id: u8, color: RgbColor) -> [u8; RAZER_REPORT_LEN] {
    let mut r = create_report(tx_id, CMD_CLASS_STANDARD, CMD_ID_SET_LED_RGB, 0x05);
    r[9] = RAZER_STORAGE_NO_SAVE;
    r[10] = led_id;
    r[11] = color.r;
    r[12] = color.g;
    r[13] = color.b;
    finalize_report(r)
}

fn build_set_led_effect_report(tx_id: u8, led_id: u8, effect: u8) -> [u8; RAZER_REPORT_LEN] {
    let mut r = create_report(tx_id, CMD_CLASS_STANDARD, CMD_ID_SET_LED_EFFECT, 0x03);
    r[9] = RAZER_STORAGE_NO_SAVE;
    r[10] = led_id;
    r[11] = effect.min(5);
    finalize_report(r)
}

fn scale_brightness(percent: u8, max_brightness: u8) -> u8 {
    let pct = u16::from(percent.min(100));
    let max_b = u16::from(max_brightness);
    ((pct * max_b + 50) / 100) as u8
}

pub(crate) fn candidate_rank(info: &DeviceInfo, spec: &RazerDeviceSpec) -> u8 {
    let iface_match = info.interface_number() == spec.interface_number;
    let page_usage_match = spec.usage_page == 0
        || (info.usage_page() == spec.usage_page && info.usage() == spec.usage);
    match (iface_match, page_usage_match) {
        (true, true) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (false, false) => 3,
    }
}

fn supported_modes_for(spec: &RazerDeviceSpec) -> Vec<String> {
    if spec.supports_breathing {
        vec![
            "static".into(),
            "breathing".into(),
            "cycle".into(),
            "off".into(),
        ]
    } else {
        vec!["static".into(), "cycle".into(), "off".into()]
    }
}

pub struct RazerHidDriver;

/// Derives a physical-device deduplication key so multiple HID interfaces on one
/// physical device collapse while distinct physical devices of the same PID stay separate.
pub(crate) fn physical_device_key(pid: u16, serial_number: Option<&str>, path: &str) -> String {
    if let Some(serial) = serial_number.map(str::trim).filter(|s| !s.is_empty()) {
        return format!("{pid:04X}:serial:{serial}");
    }
    let lower = path.to_ascii_lowercase();
    let cutoff = [lower.find("&col"), lower.find("&mi_")]
        .into_iter()
        .flatten()
        .min();
    let base = match cutoff {
        Some(idx) if idx > 0 => &path[..idx],
        _ => path,
    };
    format!("{pid:04X}:path:{base}")
}

impl RgbPeripheralDriver for RazerHidDriver {
    fn id(&self) -> &'static str {
        DRIVER_ID
    }

    fn brand(&self) -> &'static str {
        BRAND
    }

    fn detect(&self, api: &HidApi) -> Vec<NativeRgbDevice> {
        let mut candidates: Vec<(&DeviceInfo, &RazerDeviceSpec)> = api
            .device_list()
            .filter_map(|d| {
                if d.vendor_id() != RAZER_VID {
                    return None;
                }
                lookup_spec(d.product_id()).map(|spec| (d, spec))
            })
            .collect();

        candidates.sort_by_key(|(d, spec)| (candidate_rank(d, spec), d.interface_number()));

        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (info, spec) in candidates {
            let pid = info.product_id();
            let hid_path = info.path().to_string_lossy().into_owned();
            let key = physical_device_key(pid, info.serial_number(), &hid_path);
            if !seen.insert(key) {
                continue;
            }
            let id = format!("razer:{RAZER_VID:04X}:{pid:04X}:{hid_path}");
            out.push(NativeRgbDevice {
                id,
                driver_id: DRIVER_ID.to_string(),
                brand: BRAND.to_string(),
                model_name: spec.name.to_string(),
                vid_pid: format!("{RAZER_VID:04X}:{pid:04X}"),
                category: spec.category.to_string(),
                supports_modes: supported_modes_for(spec),
                supports_brightness: true,
                supports_speed: false,
                vid: RAZER_VID,
                pid,
                hid_path,
            });
        }
        out
    }

    fn apply_lighting(
        &self,
        api: &HidApi,
        device: &NativeRgbDevice,
        req: &NativeRgbRequest,
    ) -> Result<(), String> {
        let spec = lookup_spec(device.pid)
            .ok_or_else(|| format!("Unsupported Razer PID: {:04X}", device.pid))?;
        let path = CString::new(device.hid_path.as_str())
            .map_err(|e| format!("Invalid HID path for {}: {e}", device.model_name))?;
        let dev = api
            .open_path(&path)
            .map_err(|e| format!("Failed to open {}: {e}", device.model_name))?;

        let brightness_val = scale_brightness(req.brightness, spec.max_brightness);
        let mode_lower = req.mode.trim().to_ascii_lowercase();

        match spec.matrix_type {
            RazerMatrixType::Extended => {
                if mode_lower != "off" {
                    let b_report = build_brightness_report(
                        spec.matrix_type,
                        spec.transaction_id,
                        spec.led_id,
                        brightness_val,
                    );
                    dev.send_feature_report(&b_report)
                        .map_err(|e| format!("Razer brightness write failed: {e}"))?;
                }
                let report = build_extended_effect_report(
                    spec.transaction_id,
                    spec.led_id,
                    &mode_lower,
                    req.color,
                );
                dev.send_feature_report(&report).map_err(|e| {
                    format!("Razer effect write failed on {}: {e}", device.model_name)
                })?;
            }
            RazerMatrixType::Standard => {
                if mode_lower != "off" {
                    let b_report = build_brightness_report(
                        spec.matrix_type,
                        spec.transaction_id,
                        spec.led_id,
                        brightness_val,
                    );
                    dev.send_feature_report(&b_report)
                        .map_err(|e| format!("Razer brightness write failed: {e}"))?;
                }
                let report =
                    build_standard_effect_report(spec.transaction_id, &mode_lower, req.color);
                dev.send_feature_report(&report).map_err(|e| {
                    format!("Razer effect write failed on {}: {e}", device.model_name)
                })?;
            }
            RazerMatrixType::CustomDeathAdderChroma => {
                let (rgb, effect) = match mode_lower.as_str() {
                    "off" => (RgbColor::new(0, 0, 0), 0),
                    "breathing" => (
                        req.color.scale(f32::from(req.brightness.min(100)) / 100.0),
                        2,
                    ),
                    "cycle" | "color-cycle" => (req.color, 4),
                    _ => (
                        req.color.scale(f32::from(req.brightness.min(100)) / 100.0),
                        0,
                    ),
                };
                for led_id in [RAZER_LED_ID_SCROLL_WHEEL, RAZER_LED_ID_LOGO] {
                    if !matches!(mode_lower.as_str(), "cycle" | "color-cycle") {
                        let rgb_report = build_set_led_rgb_report(spec.transaction_id, led_id, rgb);
                        dev.send_feature_report(&rgb_report)
                            .map_err(|e| format!("Razer LED RGB write failed: {e}"))?;
                    }
                    let fx_report =
                        build_set_led_effect_report(spec.transaction_id, led_id, effect);
                    dev.send_feature_report(&fx_report)
                        .map_err(|e| format!("Razer LED effect write failed: {e}"))?;
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_razer_91_byte_crc_range() {
        let mut report = [0u8; RAZER_REPORT_LEN];
        report[0] = 0x00; // report_id (excluded)
        report[1] = 0x00; // status (excluded)
        report[2] = 0x1F; // tx_id (excluded from CRC in OpenRGB/OpenRazer!)
        report[6] = 0x09; // data_size
        report[7] = 0x0F; // command_class
        report[8] = 0x02; // command_id
        report[11] = 0x01;
        report[15] = 0xAA;
        report[16] = 0x55;
        report[17] = 0x0F;
        let expected_crc = 0x09 ^ 0x0F ^ 0x02 ^ 0x01 ^ 0xAA ^ 0x55 ^ 0x0F;
        let finalized = finalize_report(report);
        assert_eq!(finalized[89], expected_crc);
        assert_eq!(finalized[90], 0x00);
        assert_eq!(razer_calculate_crc(&finalized), expected_crc);
    }

    #[test]
    fn builds_extended_static_report_golden_bytes() {
        let r = build_extended_effect_report(0x1F, 0x00, "static", RgbColor::new(0xFF, 0x40, 0x00));
        assert_eq!(r[0], 0x00);
        assert_eq!(r[1], 0x00);
        assert_eq!(r[2], 0x1F);
        assert_eq!(r[6], 0x09);
        assert_eq!(r[7], 0x0F);
        assert_eq!(r[8], 0x02);
        assert_eq!(
            &r[9..18],
            &[0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0xFF, 0x40, 0x00]
        );
        assert_eq!(r[89], 0x09 ^ 0x0F ^ 0x02 ^ 0x01 ^ 0x01 ^ 0xFF ^ 0x40);
        assert_eq!(r[90], 0x00);
    }

    #[test]
    fn builds_extended_breathing_report_golden_bytes() {
        let r =
            build_extended_effect_report(0x3F, 0x05, "breathing", RgbColor::new(0x10, 0x20, 0x30));
        assert_eq!(r[2], 0x3F);
        assert_eq!(r[6], 0x09);
        assert_eq!(r[7], 0x0F);
        assert_eq!(r[8], 0x02);
        assert_eq!(
            &r[9..18],
            &[0x00, 0x05, 0x02, 0x01, 0x00, 0x01, 0x10, 0x20, 0x30]
        );
        assert_eq!(r[89], razer_calculate_crc(&r));
    }

    #[test]
    fn builds_extended_cycle_and_off_reports() {
        let cycle = build_extended_effect_report(0x1F, 0x05, "cycle", RgbColor::new(0, 0, 0));
        assert_eq!(cycle[6], 0x06);
        assert_eq!(cycle[7], 0x0F);
        assert_eq!(cycle[8], 0x02);
        assert_eq!(&cycle[9..12], &[0x00, 0x05, 0x03]);
        assert_eq!(cycle[89], 0x06 ^ 0x0F ^ 0x02 ^ 0x05 ^ 0x03);

        let off = build_extended_effect_report(0x1F, 0x05, "off", RgbColor::new(0, 0, 0));
        assert_eq!(off[6], 0x06);
        assert_eq!(&off[9..12], &[0x00, 0x05, 0x00]);
        assert_eq!(off[89], 0x06 ^ 0x0F ^ 0x02 ^ 0x05);
    }

    #[test]
    fn builds_standard_matrix_effect_reports() {
        let st = build_standard_effect_report(0x3F, "static", RgbColor::new(0x01, 0x02, 0x03));
        assert_eq!(st[6], 0x04);
        assert_eq!(st[7], 0x03);
        assert_eq!(st[8], 0x0A);
        assert_eq!(&st[9..13], &[0x06, 0x01, 0x02, 0x03]);
        assert_eq!(st[89], razer_calculate_crc(&st));

        let br = build_standard_effect_report(0x3F, "breathing", RgbColor::new(0x0A, 0x0B, 0x0C));
        assert_eq!(br[6], 0x08);
        assert_eq!(&br[9..14], &[0x03, 0x01, 0x0A, 0x0B, 0x0C]);

        let cy = build_standard_effect_report(0x3F, "cycle", RgbColor::new(0, 0, 0));
        assert_eq!(cy[6], 0x01);
        assert_eq!(cy[9], 0x04);

        let off = build_standard_effect_report(0x3F, "off", RgbColor::new(0, 0, 0));
        assert_eq!(off[6], 0x01);
        assert_eq!(off[9], 0x00);
    }

    #[test]
    fn builds_brightness_reports_and_scales_max_brightness() {
        let ext = build_brightness_report(RazerMatrixType::Extended, 0x1F, 0x00, 128);
        assert_eq!(ext[6], 0x03);
        assert_eq!(ext[7], 0x0F);
        assert_eq!(ext[8], 0x04);
        assert_eq!(&ext[9..12], &[0x00, 0x00, 128]);
        assert_eq!(ext[89], 0x03 ^ 0x0F ^ 0x04 ^ 128);

        let std_r = build_brightness_report(RazerMatrixType::Standard, 0x3F, 0x05, 255);
        assert_eq!(std_r[7], 0x03);
        assert_eq!(std_r[8], 0x03);
        assert_eq!(&std_r[9..12], &[0x00, 0x05, 255]);

        assert_eq!(scale_brightness(100, 100), 100);
        assert_eq!(scale_brightness(50, 100), 50);
        assert_eq!(scale_brightness(100, 255), 255);
        assert_eq!(scale_brightness(0, 255), 0);
    }

    #[test]
    fn classifies_mice_and_headsets_and_modes() {
        assert!(is_supported_vid_pid(0x1532, 0x0084)); // DeathAdder V2
        assert_eq!(lookup_spec(0x0084).unwrap().category, "mouse");
        assert!(is_supported_vid_pid(0x1532, 0x008A)); // Viper Mini
        assert!(is_supported_vid_pid(0x1532, 0x0099)); // Basilisk V3
        assert!(!supported_modes_for(lookup_spec(0x0099).unwrap()).contains(&"breathing".into()));
        assert_eq!(lookup_spec(0x0098).unwrap().max_brightness, 100);
        assert!(is_supported_vid_pid(0x1532, 0x0F19)); // Kraken Kitty Edition
        assert_eq!(lookup_spec(0x0F19).unwrap().category, "headset");
        assert!(is_supported_vid_pid(0x1532, 0x0F03)); // Tiamat 7.1 V2
        assert_eq!(lookup_spec(0x0F03).unwrap().category, "headset");
        assert!(!is_supported_vid_pid(0x1532, 0xFFFF));
        assert!(!is_supported_vid_pid(0x046D, 0x0084));
    }

    #[test]
    fn physical_device_key_deduplicates_interfaces_and_separates_devices() {
        assert_eq!(
            physical_device_key(0x0084, Some("RZ-01"), "/dev/hidraw2"),
            physical_device_key(0x0084, Some(" RZ-01 "), "/dev/hidraw3")
        );
        assert_ne!(
            physical_device_key(0x0084, Some("RZ-01"), "/dev/hidraw2"),
            physical_device_key(0x0084, Some("RZ-02"), "/dev/hidraw2")
        );
        assert_eq!(
            physical_device_key(
                0x0084,
                None,
                r"\\?\HID#VID_1532&PID_0084&MI_00#7&aaaa&0&0000#{guid}"
            ),
            physical_device_key(
                0x0084,
                Some(""),
                r"\\?\HID#VID_1532&PID_0084&mi_01&Col02#7&bbbb&0&0001#{guid}"
            )
        );
        assert_ne!(
            physical_device_key(0x0084, None, "/dev/hidraw2"),
            physical_device_key(0x0084, None, "/dev/hidraw3")
        );
    }
}
