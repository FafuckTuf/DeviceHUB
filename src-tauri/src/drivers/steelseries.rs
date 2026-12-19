use super::{NativeRgbDevice, NativeRgbRequest, RgbPeripheralDriver};
use crate::traits::RgbColor;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::ffi::CString;

/// USB Vendor ID for SteelSeries devices (`SteelSeriesDevices.h`).
pub const STEELSERIES_VID: u16 = 0x1038;

/// Verified Rival 3 wired PIDs using `SteelSeriesRival3Controller` (`SteelSeriesDevices.h`).
pub const STEELSERIES_RIVAL_3_OLD_PID: u16 = 0x1824;
pub const STEELSERIES_RIVAL_3_PID: u16 = 0x184C;

/// Vendor HID interface number for SteelSeries Rival 3 (`SteelSeriesControllerDetect.cpp`).
pub const STEELSERIES_RIVAL_3_INTERFACE: i32 = 3;

/// Maximum hardware brightness value (`SteelSeriesMouseController.h`: `0x64` = 100).
pub const STEELSERIES_MOUSE_BRIGHTNESS_MAX: u8 = 0x64;

/// Command byte IDs from `SteelSeriesRival3Controller.cpp`.
pub const RIVAL_3_CMD_COLOR: u8 = 0x05;
pub const RIVAL_3_CMD_EFFECT: u8 = 0x06;

/// Hardware lighting effect IDs from `SteelSeriesMouseController.h`.
pub const STEELSERIES_MOUSE_EFFECT_SPECTRUM_CYCLE: u8 = 0x00;
pub const STEELSERIES_MOUSE_EFFECT_BREATHING_MAX: u8 = 0x01;
pub const STEELSERIES_MOUSE_EFFECT_BREATHING_MID: u8 = 0x02;
pub const STEELSERIES_MOUSE_EFFECT_BREATHING_MIN: u8 = 0x03;
pub const STEELSERIES_MOUSE_EFFECT_DIRECT: u8 = 0x04;
pub const STEELSERIES_MOUSE_EFFECT_RAINBOW_BREATHING: u8 = 0x05;
pub const STEELSERIES_MOUSE_EFFECT_DISCO: u8 = 0x06;
pub const STEELSERIES_MOUSE_EFFECT_REACTIVE: u8 = 0x07;
pub const STEELSERIES_MOUSE_EFFECT_RAINBOW: u8 = 0x08;

/// Lighting zone IDs for SteelSeries Rival 3 (`SteelSeriesRival3Controller.h`).
pub const RIVAL_3_ZONE_IDS: &[u8] = &[0x01, 0x02, 0x03, 0x04];

/// Verified SteelSeries Rival 3 mouse descriptor.
///
/// Only Rival 3 wired PIDs (`0x1824`, `0x184C`) are registered here because
/// Rival 100/300/600/650/700, Rival 5, Sensei, and Aerox mice use separate
/// OpenRGB controller protocols (`SteelSeriesRivalController`,
/// `SteelSeriesSenseiController`, `SteelSeriesAerox*Controller`).
pub const SUPPORTED_STEELSERIES_MICE: &[(u16, &str, i32)] = &[
    (
        STEELSERIES_RIVAL_3_OLD_PID,
        "SteelSeries Rival 3 (Old Firmware)",
        STEELSERIES_RIVAL_3_INTERFACE,
    ),
    (
        STEELSERIES_RIVAL_3_PID,
        "SteelSeries Rival 3",
        STEELSERIES_RIVAL_3_INTERFACE,
    ),
];

pub struct SteelSeriesMouseDriver;

pub fn find_rival3_model(vid: u16, pid: u16) -> Option<(&'static str, i32)> {
    if vid != STEELSERIES_VID {
        return None;
    }
    SUPPORTED_STEELSERIES_MICE
        .iter()
        .find_map(|&(known_pid, name, iface)| (known_pid == pid).then_some((name, iface)))
}

pub fn is_supported_vid_pid(vid: u16, pid: u16) -> bool {
    find_rival3_model(vid, pid).is_some()
}

pub fn is_matching_interface(vid: u16, pid: u16, interface_number: i32) -> bool {
    find_rival3_model(vid, pid).is_some_and(|(_, iface)| iface == interface_number)
}

fn is_matching_device_info(info: &DeviceInfo) -> bool {
    is_matching_interface(info.vendor_id(), info.product_id(), info.interface_number())
}

/// Builds the 8-byte Rival 3 `SetColor` HID output report (`hid_write`).
pub fn build_rival3_color_packet(zone_id: u8, color: RgbColor, brightness: u8) -> [u8; 8] {
    [
        0x00,
        RIVAL_3_CMD_COLOR,
        0x00,
        zone_id,
        color.r,
        color.g,
        color.b,
        brightness.min(STEELSERIES_MOUSE_BRIGHTNESS_MAX),
    ]
}

/// Builds the 4-byte Rival 3 `SetLightEffectAll` HID output report (`hid_write`).
pub fn build_rival3_effect_packet(effect: u8) -> [u8; 4] {
    [0x00, RIVAL_3_CMD_EFFECT, 0x00, effect]
}

/// Maps UI speed (`1..=5`, slowest to fastest) to OpenRGB's Rival 3 breathing effect byte.
pub fn map_breathing_effect(speed: u8) -> u8 {
    match speed.clamp(1, 5) {
        1 | 2 => STEELSERIES_MOUSE_EFFECT_BREATHING_MIN,
        3 => STEELSERIES_MOUSE_EFFECT_BREATHING_MID,
        _ => STEELSERIES_MOUSE_EFFECT_BREATHING_MAX,
    }
}

/// Builds the exact sequence of HID output reports for a Rival 3 lighting request.
pub fn build_rival3_request_packets(req: &NativeRgbRequest) -> Vec<Vec<u8>> {
    let brightness = req.brightness.min(STEELSERIES_MOUSE_BRIGHTNESS_MAX);
    match req.mode.trim().to_ascii_lowercase().as_str() {
        "cycle" => {
            vec![build_rival3_effect_packet(STEELSERIES_MOUSE_EFFECT_SPECTRUM_CYCLE).to_vec()]
        }
        "breathing" => {
            let mut pkts: Vec<Vec<u8>> = RIVAL_3_ZONE_IDS
                .iter()
                .map(|&zone| build_rival3_color_packet(zone, req.color, brightness).to_vec())
                .collect();
            pkts.push(build_rival3_effect_packet(map_breathing_effect(req.speed)).to_vec());
            pkts
        }
        "off" => {
            let black = RgbColor::new(0, 0, 0);
            let mut pkts: Vec<Vec<u8>> = RIVAL_3_ZONE_IDS
                .iter()
                .map(|&zone| build_rival3_color_packet(zone, black, 0x00).to_vec())
                .collect();
            pkts.push(build_rival3_effect_packet(STEELSERIES_MOUSE_EFFECT_DIRECT).to_vec());
            pkts
        }
        _ => {
            let mut pkts: Vec<Vec<u8>> = RIVAL_3_ZONE_IDS
                .iter()
                .map(|&zone| build_rival3_color_packet(zone, req.color, brightness).to_vec())
                .collect();
            pkts.push(build_rival3_effect_packet(STEELSERIES_MOUSE_EFFECT_DIRECT).to_vec());
            pkts
        }
    }
}

fn open_steelseries_device(api: &HidApi, device: &NativeRgbDevice) -> Result<HidDevice, String> {
    if !device.hid_path.is_empty() {
        if let Ok(c_path) = CString::new(device.hid_path.as_str()) {
            if let Ok(dev) = api.open_path(&c_path) {
                return Ok(dev);
            }
        }
    }

    for info in api.device_list() {
        if info.vendor_id() == device.vid
            && info.product_id() == device.pid
            && is_matching_device_info(info)
        {
            if let Ok(dev) = info.open_device(api) {
                return Ok(dev);
            }
        }
    }

    Err(format!(
        "Failed to open SteelSeries mouse HID endpoint ({})",
        device.vid_pid
    ))
}

impl RgbPeripheralDriver for SteelSeriesMouseDriver {
    fn id(&self) -> &'static str {
        "steelseries_mouse"
    }

    fn brand(&self) -> &'static str {
        "SteelSeries"
    }

    fn detect(&self, api: &HidApi) -> Vec<NativeRgbDevice> {
        let mut devices = Vec::new();
        for info in api.device_list() {
            if !is_matching_device_info(info) {
                continue;
            }
            let vid = info.vendor_id();
            let pid = info.product_id();
            let Some((model_name, _)) = find_rival3_model(vid, pid) else {
                continue;
            };
            let path = info.path().to_string_lossy().into_owned();
            devices.push(NativeRgbDevice {
                id: format!("steelseries:{vid:04X}:{pid:04X}:{path}"),
                driver_id: self.id().to_string(),
                brand: self.brand().to_string(),
                model_name: model_name.to_string(),
                vid_pid: format!("{vid:04X}:{pid:04X}"),
                category: "mouse".to_string(),
                supports_modes: vec![
                    "static".to_string(),
                    "breathing".to_string(),
                    "cycle".to_string(),
                    "off".to_string(),
                ],
                supports_brightness: true,
                supports_speed: true,
                vid,
                pid,
                hid_path: path,
            });
        }
        devices
    }

    fn apply_lighting(
        &self,
        api: &HidApi,
        device: &NativeRgbDevice,
        req: &NativeRgbRequest,
    ) -> Result<(), String> {
        let dev = open_steelseries_device(api, device)?;
        for packet in build_rival3_request_packets(req) {
            dev.write(&packet)
                .map_err(|e| format!("SteelSeries HID write failed: {e}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rival3_vid_pid_and_interface_matching() {
        assert!(is_supported_vid_pid(0x1038, 0x1824));
        assert!(is_supported_vid_pid(0x1038, 0x184C));
        assert!(!is_supported_vid_pid(0x1038, 0x1836)); // Aerox 3 uses separate controller
        assert!(!is_supported_vid_pid(0x04D9, 0x184C));

        assert!(is_matching_interface(0x1038, 0x184C, 3));
        assert!(!is_matching_interface(0x1038, 0x184C, 0));
        assert!(is_matching_interface(0x1038, 0x1824, 3));
        assert!(!is_matching_interface(0x1038, 0x1824, 1));
    }

    #[test]
    fn rival3_golden_color_and_effect_packets() {
        assert_eq!(
            build_rival3_color_packet(0x01, RgbColor::new(0xFF, 0x40, 0x10), 0x64),
            [0x00, 0x05, 0x00, 0x01, 0xFF, 0x40, 0x10, 0x64]
        );
        // Brightness is clamped to hardware max 0x64 (100).
        assert_eq!(
            build_rival3_color_packet(0x04, RgbColor::new(0x01, 0x02, 0x03), 0xFF),
            [0x00, 0x05, 0x00, 0x04, 0x01, 0x02, 0x03, 0x64]
        );
        assert_eq!(
            build_rival3_effect_packet(STEELSERIES_MOUSE_EFFECT_DIRECT),
            [0x00, 0x06, 0x00, 0x04]
        );
        assert_eq!(
            build_rival3_effect_packet(STEELSERIES_MOUSE_EFFECT_SPECTRUM_CYCLE),
            [0x00, 0x06, 0x00, 0x00]
        );
    }

    #[test]
    fn rival3_static_and_off_sequences() {
        let static_req = NativeRgbRequest {
            mode: "static".to_string(),
            color: RgbColor::new(10, 20, 30),
            brightness: 75,
            speed: 3,
        };
        let static_pkts = build_rival3_request_packets(&static_req);
        assert_eq!(static_pkts.len(), 5);
        for (idx, zone_id) in RIVAL_3_ZONE_IDS.iter().enumerate() {
            assert_eq!(
                static_pkts[idx],
                vec![0x00, 0x05, 0x00, *zone_id, 10, 20, 30, 75]
            );
        }
        assert_eq!(static_pkts[4], vec![0x00, 0x06, 0x00, 0x04]);

        let off_req = NativeRgbRequest {
            mode: "off".to_string(),
            color: RgbColor::new(255, 255, 255),
            brightness: 100,
            speed: 3,
        };
        let off_pkts = build_rival3_request_packets(&off_req);
        assert_eq!(off_pkts.len(), 5);
        for (idx, zone_id) in RIVAL_3_ZONE_IDS.iter().enumerate() {
            assert_eq!(
                off_pkts[idx],
                vec![0x00, 0x05, 0x00, *zone_id, 0x00, 0x00, 0x00, 0x00]
            );
        }
        assert_eq!(off_pkts[4], vec![0x00, 0x06, 0x00, 0x04]);
    }

    #[test]
    fn rival3_cycle_and_breathing_speed_mapping() {
        assert_eq!(
            map_breathing_effect(1),
            STEELSERIES_MOUSE_EFFECT_BREATHING_MIN
        );
        assert_eq!(
            map_breathing_effect(2),
            STEELSERIES_MOUSE_EFFECT_BREATHING_MIN
        );
        assert_eq!(
            map_breathing_effect(3),
            STEELSERIES_MOUSE_EFFECT_BREATHING_MID
        );
        assert_eq!(
            map_breathing_effect(4),
            STEELSERIES_MOUSE_EFFECT_BREATHING_MAX
        );
        assert_eq!(
            map_breathing_effect(5),
            STEELSERIES_MOUSE_EFFECT_BREATHING_MAX
        );

        let cycle_req = NativeRgbRequest {
            mode: "cycle".to_string(),
            color: RgbColor::new(0, 0, 0),
            brightness: 50,
            speed: 2,
        };
        assert_eq!(
            build_rival3_request_packets(&cycle_req),
            vec![vec![0x00, 0x06, 0x00, 0x00]]
        );

        let breath_req = NativeRgbRequest {
            mode: "breathing".to_string(),
            color: RgbColor::new(12, 34, 56),
            brightness: 80,
            speed: 5,
        };
        let breath_pkts = build_rival3_request_packets(&breath_req);
        assert_eq!(breath_pkts.len(), 5);
        assert_eq!(
            breath_pkts[4],
            vec![0x00, 0x06, 0x00, STEELSERIES_MOUSE_EFFECT_BREATHING_MAX]
        );
    }
}
