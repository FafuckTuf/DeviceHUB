//! Native Logitech G Lightsync (HID++ 2.0) driver.
//!
//! Protocol constants, report layouts, and VID/PID entries come directly from
//! OpenRGB's `LogitechGLightsyncController.{h,cpp}` and `LogitechControllerDetect.cpp`.

use crate::drivers::{NativeRgbDevice, NativeRgbRequest, RgbPeripheralDriver};
use crate::traits::RgbColor;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::collections::HashSet;
use std::ffi::CString;

pub const LOGITECH_VID: u16 = 0x046D;

pub const DRIVER_ID: &str = "logitech_lightsync";
pub const BRAND: &str = "Logitech G";

const REPORT_ID_SHORT: u8 = 0x10;
const REPORT_ID_LONG: u8 = 0x11;
const DEV_INDEX_DIRECT: u8 = 0xFF;

const FEATURE_ROOT: u8 = 0x00;
const ROOT_GET_FEATURE_FUNC_SW: u8 = 0x0A;
const FEATURE_RGB_EFFECTS: u16 = 0x8070;
const FEATURE_RGB_EFFECTS_V2: u16 = 0x8071;

const DEFAULT_FEATURE_INDEX: u8 = 0x0E;
const DEFAULT_FCTN_ASE_ID: u8 = 0x3A;
const GPRO_FCTN_ASE_ID: u8 = 0x3C;

const DIRECT_MODE_FUNC_SW: u8 = 0x8A;

const MODE_OFF: u8 = 0x00;
const MODE_STATIC: u8 = 0x01;
const MODE_CYCLE: u8 = 0x02;
const MODE_BREATHING: u8 = 0x03;

const SPEED_SLOWEST: u16 = 0xC8; // 200 -> * 100 = 20000 ms
const SPEED_NORMAL: u16 = 0x32; // 50  -> * 100 = 5000 ms
const SPEED_FASTEST: u16 = 0x0A; // 10  -> * 100 = 1000 ms

const USAGE_PAGE_HIDPP_STANDARD: u16 = 0xFF00;
const USAGE_PAGE_HIDPP_VENDOR: u16 = 0xFF43;
const USAGE_HIDPP_LONG: u16 = 0x0002;
const USAGE_HIDPP_HEADSET_LONG: u16 = 0x0202; // 514

const READ_TIMEOUT_MS: i32 = 200;

#[derive(Debug, Clone, Copy)]
struct LogitechDeviceSpec {
    pid: u16,
    name: &'static str,
    category: &'static str,
    zones: u8,
    default_feature_index: u8,
    default_fctn_ase_id: u8,
}

const DEVICES: &[LogitechDeviceSpec] = &[
    // Mice (LogitechControllerDetect.cpp)
    LogitechDeviceSpec {
        pid: 0xC084,
        name: "Logitech G203 Prodigy",
        category: "mouse",
        zones: 1,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC092,
        name: "Logitech G203 Lightsync",
        category: "mouse",
        zones: 1,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC09D,
        name: "Logitech G203 Lightsync",
        category: "mouse",
        zones: 1,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC080,
        name: "Logitech G303 Daedalus Apex",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC083,
        name: "Logitech G403 Prodigy",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC08F,
        name: "Logitech G403 HERO",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC082,
        name: "Logitech G403 Lightspeed",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC332,
        name: "Logitech G502 Proteus Spectrum",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC08B,
        name: "Logitech G502 HERO",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC08D,
        name: "Logitech G502 Lightspeed",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC095,
        name: "Logitech G502 X Plus",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC085,
        name: "Logitech G Pro",
        category: "mouse",
        zones: 1,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: GPRO_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC08C,
        name: "Logitech G Pro HERO",
        category: "mouse",
        zones: 1,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: GPRO_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC088,
        name: "Logitech G Pro Wireless",
        category: "mouse",
        zones: 1,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: GPRO_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC087,
        name: "Logitech G703 Lightspeed",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC090,
        name: "Logitech G703 HERO",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC081,
        name: "Logitech G900 Chaos Spectrum",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC086,
        name: "Logitech G903 Lightspeed",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0xC091,
        name: "Logitech G903 HERO",
        category: "mouse",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    // Headsets (LogitechControllerDetect.cpp)
    LogitechDeviceSpec {
        pid: 0x0A5C,
        name: "Logitech G633 Gaming Headset",
        category: "headset",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0x0A89,
        name: "Logitech G635 Gaming Headset",
        category: "headset",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0x0A5B,
        name: "Logitech G933 Gaming Headset",
        category: "headset",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0x0A87,
        name: "Logitech G935 Gaming Headset",
        category: "headset",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0x0AB5,
        name: "Logitech G733 Gaming Headset",
        category: "headset",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0x0AFE,
        name: "Logitech G733 Gaming Headset",
        category: "headset",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
    LogitechDeviceSpec {
        pid: 0x0B1F,
        name: "Logitech G733 Gaming Headset",
        category: "headset",
        zones: 2,
        default_feature_index: DEFAULT_FEATURE_INDEX,
        default_fctn_ase_id: DEFAULT_FCTN_ASE_ID,
    },
];

fn lookup_spec(pid: u16) -> Option<&'static LogitechDeviceSpec> {
    DEVICES.iter().find(|d| d.pid == pid)
}

pub fn is_supported_vid_pid(vid: u16, pid: u16) -> bool {
    vid == LOGITECH_VID && lookup_spec(pid).is_some()
}

fn speed_to_raw(speed: u8) -> u16 {
    match speed.clamp(1, 5) {
        1 => SPEED_SLOWEST,
        2 => 0x7D,
        3 => SPEED_NORMAL,
        4 => 0x1E,
        _ => SPEED_FASTEST,
    }
}

fn parse_mode(mode: &str) -> u8 {
    match mode.trim().to_ascii_lowercase().as_str() {
        "off" => MODE_OFF,
        "breathing" => MODE_BREATHING,
        "cycle" | "color-cycle" => MODE_CYCLE,
        _ => MODE_STATIC,
    }
}

/// Builds a 7-byte HID++ 2.0 IRoot `GetFeature` request packet for feature discovery.
pub fn build_get_feature_packet(dev_index: u8, feature_id: u16) -> [u8; 7] {
    let [hi, lo] = feature_id.to_be_bytes();
    [
        REPORT_ID_SHORT,
        dev_index,
        FEATURE_ROOT,
        ROOT_GET_FEATURE_FUNC_SW,
        hi,
        lo,
        0x00,
    ]
}

/// Builds a 7-byte HID++ 2.0 `SetDirectMode` command packet (`LogitechGLightsyncController.cpp`).
pub fn build_direct_mode_packet(dev_index: u8, feature_index: u8, direct: bool) -> [u8; 7] {
    let flag = u8::from(direct);
    [
        REPORT_ID_SHORT,
        dev_index,
        feature_index,
        DIRECT_MODE_FUNC_SW,
        flag,
        flag,
        0x00,
    ]
}

/// Builds a 20-byte HID++ 2.0 Lightsync `UpdateMouseLED` packet (`LogitechGLightsyncController.cpp`).
#[allow(clippy::too_many_arguments)]
pub fn build_lightsync_packet(
    dev_index: u8,
    feature_index: u8,
    fctn_ase_id: u8,
    zone: u8,
    mode: u8,
    color: RgbColor,
    speed_raw: u16,
    brightness: u8,
) -> [u8; 20] {
    let mut buf = [0u8; 20];
    buf[0x00] = REPORT_ID_LONG;
    buf[0x01] = dev_index;
    buf[0x02] = feature_index;
    buf[0x03] = fctn_ase_id;
    buf[0x04] = zone;
    buf[0x05] = mode;
    buf[0x06] = color.r;
    buf[0x07] = color.g;
    buf[0x08] = color.b;

    let speed_ms = speed_raw.saturating_mul(100);
    let [speed_hi, speed_lo] = speed_ms.to_be_bytes();

    match mode {
        MODE_STATIC => {
            buf[0x09] = 0x02;
        }
        MODE_CYCLE => {
            buf[0x0B] = speed_hi;
            buf[0x0C] = speed_lo;
            buf[0x0D] = brightness;
        }
        MODE_BREATHING => {
            buf[0x09] = speed_hi;
            buf[0x0A] = speed_lo;
            buf[0x0C] = brightness;
        }
        _ => {}
    }

    buf
}

fn discover_rgb_feature_index(dev: &HidDevice, dev_index: u8) -> Option<u8> {
    for feature_id in [FEATURE_RGB_EFFECTS, FEATURE_RGB_EFFECTS_V2] {
        let req = build_get_feature_packet(dev_index, feature_id);
        if dev.write(&req).is_err() {
            continue;
        }
        let mut resp = [0u8; 20];
        for _ in 0..3 {
            match dev.read_timeout(&mut resp, READ_TIMEOUT_MS) {
                Ok(n)
                    if n >= 5
                        && (resp[0] == REPORT_ID_SHORT || resp[0] == REPORT_ID_LONG)
                        && resp[1] == dev_index
                        && resp[2] == FEATURE_ROOT
                        && resp[3] == ROOT_GET_FEATURE_FUNC_SW =>
                {
                    if resp[4] != 0 {
                        return Some(resp[4]);
                    }
                    break;
                }
                Ok(0) | Err(_) => break,
                _ => {}
            }
        }
    }
    None
}

fn candidate_rank(info: &DeviceInfo) -> u8 {
    match (info.usage_page(), info.usage()) {
        (USAGE_PAGE_HIDPP_STANDARD, USAGE_HIDPP_LONG) => 0,
        (USAGE_PAGE_HIDPP_VENDOR, USAGE_HIDPP_HEADSET_LONG) => 1,
        (USAGE_PAGE_HIDPP_STANDARD, 1) => 2,
        (USAGE_PAGE_HIDPP_STANDARD, _) => 3,
        (USAGE_PAGE_HIDPP_VENDOR, _) => 4,
        _ => 9,
    }
}

pub struct LogitechLightsyncDriver;

impl RgbPeripheralDriver for LogitechLightsyncDriver {
    fn id(&self) -> &'static str {
        DRIVER_ID
    }

    fn brand(&self) -> &'static str {
        BRAND
    }

    fn detect(&self, api: &HidApi) -> Vec<NativeRgbDevice> {
        let mut candidates: Vec<&DeviceInfo> = api
            .device_list()
            .filter(|d| {
                d.vendor_id() == LOGITECH_VID
                    && lookup_spec(d.product_id()).is_some()
                    && matches!(
                        d.usage_page(),
                        USAGE_PAGE_HIDPP_STANDARD | USAGE_PAGE_HIDPP_VENDOR
                    )
            })
            .collect();

        candidates.sort_by_key(|d| (candidate_rank(d), d.interface_number()));

        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for info in candidates {
            let pid = info.product_id();
            let Some(spec) = lookup_spec(pid) else {
                continue;
            };
            let id = format!("logitech:{LOGITECH_VID:04X}:{pid:04X}");
            if !seen.insert(id.clone()) {
                continue;
            }
            let hid_path = info.path().to_string_lossy().into_owned();
            out.push(NativeRgbDevice {
                id,
                driver_id: DRIVER_ID.to_string(),
                brand: BRAND.to_string(),
                model_name: spec.name.to_string(),
                vid_pid: format!("{LOGITECH_VID:04X}:{pid:04X}"),
                category: spec.category.to_string(),
                supports_modes: vec![
                    "static".into(),
                    "breathing".into(),
                    "cycle".into(),
                    "off".into(),
                ],
                supports_brightness: true,
                supports_speed: true,
                vid: LOGITECH_VID,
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
            .ok_or_else(|| format!("Unsupported Logitech PID: {:04X}", device.pid))?;
        let path = CString::new(device.hid_path.as_str())
            .map_err(|e| format!("Invalid HID path for {}: {e}", device.model_name))?;
        let dev = api
            .open_path(&path)
            .map_err(|e| format!("Failed to open {}: {e}", device.model_name))?;

        let feature_index = discover_rgb_feature_index(&dev, DEV_INDEX_DIRECT)
            .unwrap_or(spec.default_feature_index);
        let mode_byte = parse_mode(&req.mode);
        let brightness = req.brightness.min(100);
        let scaled_color = if mode_byte == MODE_OFF {
            RgbColor::new(0, 0, 0)
        } else {
            req.color.scale(f32::from(brightness) / 100.0)
        };
        let speed_raw = speed_to_raw(req.speed);

        let mut resp = [0u8; 20];
        let direct_pkt = build_direct_mode_packet(DEV_INDEX_DIRECT, feature_index, false);
        let _ = dev.write(&direct_pkt);
        let _ = dev.read_timeout(&mut resp, READ_TIMEOUT_MS);

        for zone in 0..spec.zones {
            let pkt = build_lightsync_packet(
                DEV_INDEX_DIRECT,
                feature_index,
                spec.default_fctn_ase_id,
                zone,
                mode_byte,
                scaled_color,
                speed_raw,
                brightness,
            );
            dev.write(&pkt)
                .map_err(|e| format!("Logitech write failed on {}: {e}", device.model_name))?;
            let _ = dev.read_timeout(&mut resp, READ_TIMEOUT_MS);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_verified_mice_and_headsets() {
        assert!(is_supported_vid_pid(0x046D, 0xC092)); // G203 Lightsync
        assert!(is_supported_vid_pid(0x046D, 0xC08B)); // G502 HERO
        assert!(is_supported_vid_pid(0x046D, 0xC088)); // G Pro Wireless
        assert!(is_supported_vid_pid(0x046D, 0x0A87)); // G935 Headset
        assert!(is_supported_vid_pid(0x046D, 0x0AB5)); // G733 Headset
        assert!(!is_supported_vid_pid(0x046D, 0xFFFF));
        assert!(!is_supported_vid_pid(0x1532, 0xC08B));
    }

    #[test]
    fn builds_hidpp20_get_feature_discovery_packets() {
        assert_eq!(
            build_get_feature_packet(0xFF, 0x8070),
            [0x10, 0xFF, 0x00, 0x0A, 0x80, 0x70, 0x00]
        );
        assert_eq!(
            build_get_feature_packet(0xFF, 0x8071),
            [0x10, 0xFF, 0x00, 0x0A, 0x80, 0x71, 0x00]
        );
    }

    #[test]
    fn builds_direct_mode_packets() {
        assert_eq!(
            build_direct_mode_packet(0xFF, 0x0E, false),
            [0x10, 0xFF, 0x0E, 0x8A, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            build_direct_mode_packet(0xFF, 0x0E, true),
            [0x10, 0xFF, 0x0E, 0x8A, 0x01, 0x01, 0x00]
        );
    }

    #[test]
    fn builds_static_lightsync_packet() {
        let pkt = build_lightsync_packet(
            0xFF,
            0x0E,
            0x3A,
            0,
            MODE_STATIC,
            RgbColor::new(0x11, 0x22, 0x33),
            SPEED_NORMAL,
            100,
        );
        let mut expected = [0u8; 20];
        expected[..10]
            .copy_from_slice(&[0x11, 0xFF, 0x0E, 0x3A, 0x00, 0x01, 0x11, 0x22, 0x33, 0x02]);
        assert_eq!(pkt, expected);
    }

    #[test]
    fn builds_breathing_lightsync_packet() {
        let pkt = build_lightsync_packet(
            0xFF,
            0x0E,
            0x3C,
            1,
            MODE_BREATHING,
            RgbColor::new(0xFF, 0x80, 0x00),
            SPEED_NORMAL, // 50 * 100 = 5000 = 0x1388
            75,
        );
        let mut expected = [0u8; 20];
        expected[..13].copy_from_slice(&[
            0x11, 0xFF, 0x0E, 0x3C, 0x01, 0x03, 0xFF, 0x80, 0x00, 0x13, 0x88, 0x00, 75,
        ]);
        assert_eq!(pkt, expected);
    }

    #[test]
    fn builds_cycle_and_off_lightsync_packets() {
        let cycle = build_lightsync_packet(
            0xFF,
            0x0E,
            0x3A,
            0,
            MODE_CYCLE,
            RgbColor::new(0, 0, 0),
            SPEED_FASTEST, // 10 * 100 = 1000 = 0x03E8
            90,
        );
        let mut expected_cycle = [0u8; 20];
        expected_cycle[..14].copy_from_slice(&[
            0x11, 0xFF, 0x0E, 0x3A, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0xE8, 90,
        ]);
        assert_eq!(cycle, expected_cycle);

        let off = build_lightsync_packet(
            0xFF,
            0x0E,
            0x3A,
            0,
            MODE_OFF,
            RgbColor::new(0, 0, 0),
            SPEED_NORMAL,
            0,
        );
        let mut expected_off = [0u8; 20];
        expected_off[..6].copy_from_slice(&[0x11, 0xFF, 0x0E, 0x3A, 0x00, 0x00]);
        assert_eq!(off, expected_off);
    }
}
