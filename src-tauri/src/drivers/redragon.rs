use super::{NativeRgbDevice, NativeRgbRequest, RgbPeripheralDriver};
use crate::traits::RgbColor;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::ffi::CString;

/// USB Vendor ID used by supported Redragon gaming mice.
pub const REDRAGON_MOUSE_VID: u16 = 0x04D9;
/// Vendor HID interface number used for Redragon mouse lighting reports.
pub const REDRAGON_MOUSE_INTERFACE: i32 = 2;
/// Vendor HID usage page used for Redragon mouse lighting reports.
pub const REDRAGON_MOUSE_USAGE_PAGE: u16 = 0xFFA0;

/// HID Feature Report ID for Redragon mouse control packets.
pub const REDRAGON_MOUSE_REPORT_ID: u8 = 0x02;
/// Total length in bytes of a Redragon mouse HID Feature Report.
pub const REDRAGON_MOUSE_REPORT_SIZE: usize = 16;

/// Register command byte: write register bytes (`address`, `data_size`, payload at `0x08`).
pub const REDRAGON_CMD_WRITE: u8 = 0xF3;
/// Register command byte: apply pending lighting changes.
pub const REDRAGON_CMD_APPLY: u8 = 0xF1;

/// Onboard profile register address (set to `0x00` during initialization).
pub const REDRAGON_ADDR_PROFILE: u16 = 0x002C;
/// Onboard RGB color register address (`[R, G, B]`, optionally followed by `[on, speed, mode]`).
pub const REDRAGON_ADDR_COLOR: u16 = 0x0449;
/// Onboard lighting mode register address (`[on, speed, mode]`).
pub const REDRAGON_ADDR_MODE: u16 = 0x044C;

/// Hardware mode bytes from `RedragonMouseController.h` (OpenRGB).
pub const REDRAGON_MOUSE_MODE_WAVE: u8 = 0x00;
pub const REDRAGON_MOUSE_MODE_RANDOM_BREATHING: u8 = 0x01;
pub const REDRAGON_MOUSE_MODE_STATIC: u8 = 0x02;
pub const REDRAGON_MOUSE_MODE_BREATHING: u8 = 0x04;
pub const REDRAGON_MOUSE_MODE_RAINBOW: u8 = 0x08;
pub const REDRAGON_MOUSE_MODE_FLASHING: u8 = 0x10;

/// Verified Redragon mouse PIDs and model names from `RedragonControllerDetect.cpp`.
pub const SUPPORTED_REDRAGON_MICE: &[(u16, &str)] = &[
    (0xFC30, "Redragon M711 Cobra"),
    (0xFC39, "Redragon M715 Dagger"),
    (0xFC3A, "Redragon M716 Inquisitor"),
    (0xFC4D, "Redragon M908 Impact"),
    (0xFC38, "Redragon M602 Griffin"),
    (0xFC5F, "Redragon M808 Storm"),
    (0xFC58, "Redragon M801 Sniper"),
    (0xFA7E, "Redragon M810 Taipan"),
    (0xFC69, "Redragon M987 Reaping"),
    (0xFC40, "Redragon M921 Azzinoth"),
    (0xFC62, "Redragon M711-FPS-1 Cobra FPS"),
    (0xFC5E, "Redragon M901-K-2 Perdition"),
];

pub struct RedragonMouseDriver;

pub fn is_supported_vid_pid(vid: u16, pid: u16) -> bool {
    vid == REDRAGON_MOUSE_VID && model_name_for_pid(pid).is_some()
}

pub fn model_name_for_pid(pid: u16) -> Option<&'static str> {
    SUPPORTED_REDRAGON_MICE
        .iter()
        .find_map(|(known_pid, name)| (*known_pid == pid).then_some(*name))
}

/// Checks whether a HID interface matches the Redragon mouse vendor lighting endpoint.
pub fn is_matching_interface(vid: u16, pid: u16, interface_number: i32, usage_page: u16) -> bool {
    is_supported_vid_pid(vid, pid)
        && interface_number == REDRAGON_MOUSE_INTERFACE
        && usage_page == REDRAGON_MOUSE_USAGE_PAGE
}

fn is_matching_device_info(info: &DeviceInfo) -> bool {
    is_matching_interface(
        info.vendor_id(),
        info.product_id(),
        info.interface_number(),
        info.usage_page(),
    )
}

/// Builds a 16-byte Redragon register write feature report (`0xF3`).
///
/// Layout from `RedragonMouseController::SendWritePacket`:
/// - `[0x00]`: Report ID (`0x02`)
/// - `[0x01]`: Command (`0xF3`)
/// - `[0x02]`: Address low byte
/// - `[0x03]`: Address high byte
/// - `[0x04]`: Data length
/// - `[0x08..]`: Data payload bytes (up to 8 bytes)
///
/// Note: `RedragonMouseController.cpp` uses no trailing checksum byte.
pub fn build_write_packet(address: u16, data: &[u8]) -> [u8; REDRAGON_MOUSE_REPORT_SIZE] {
    let mut buf = [0u8; REDRAGON_MOUSE_REPORT_SIZE];
    let len = data.len().min(REDRAGON_MOUSE_REPORT_SIZE - 0x08);
    buf[0x00] = REDRAGON_MOUSE_REPORT_ID;
    buf[0x01] = REDRAGON_CMD_WRITE;
    buf[0x02] = (address & 0xFF) as u8;
    buf[0x03] = (address >> 8) as u8;
    buf[0x04] = len as u8;
    buf[0x08..0x08 + len].copy_from_slice(&data[..len]);
    buf
}

/// Builds the 16-byte Apply packet (`0xF1 0x02 0x04`).
pub fn build_apply_packet() -> [u8; REDRAGON_MOUSE_REPORT_SIZE] {
    let mut buf = [0u8; REDRAGON_MOUSE_REPORT_SIZE];
    buf[0x00] = REDRAGON_MOUSE_REPORT_ID;
    buf[0x01] = REDRAGON_CMD_APPLY;
    buf[0x02] = 0x02;
    buf[0x03] = 0x04;
    buf
}

/// Builds the initialization packet selecting onboard profile `0x00`.
pub fn build_select_profile_packet(profile: u8) -> [u8; REDRAGON_MOUSE_REPORT_SIZE] {
    build_write_packet(REDRAGON_ADDR_PROFILE, &[profile])
}

/// Builds a color-only write packet targeting `0x0449`.
pub fn build_color_packet(color: RgbColor) -> [u8; REDRAGON_MOUSE_REPORT_SIZE] {
    build_write_packet(REDRAGON_ADDR_COLOR, &[color.r, color.g, color.b])
}

/// Builds a mode-only write packet targeting `0x044C` (`[on, speed, mode]`).
pub fn build_mode_packet(mode: u8, speed: u8, enabled: bool) -> [u8; REDRAGON_MOUSE_REPORT_SIZE] {
    build_write_packet(REDRAGON_ADDR_MODE, &[u8::from(enabled), speed, mode])
}

/// Builds a combined color + mode write packet targeting `0x0449`
/// (`[R, G, B, on, speed, mode]`).
pub fn build_color_mode_packet(
    mode: u8,
    speed: u8,
    color: RgbColor,
    enabled: bool,
) -> [u8; REDRAGON_MOUSE_REPORT_SIZE] {
    build_write_packet(
        REDRAGON_ADDR_COLOR,
        &[color.r, color.g, color.b, u8::from(enabled), speed, mode],
    )
}

/// Builds the exact sequence of 16-byte HID feature reports for a lighting request.
pub fn build_request_packets(req: &NativeRgbRequest) -> Vec<[u8; REDRAGON_MOUSE_REPORT_SIZE]> {
    let scaled = req.color.scale(f32::from(req.brightness.min(100)) / 100.0);
    let speed = req.speed.clamp(1, 5);

    let mode_pkt = match req.mode.trim().to_ascii_lowercase().as_str() {
        "static" => build_color_mode_packet(REDRAGON_MOUSE_MODE_STATIC, speed, scaled, true),
        "breathing" => build_color_mode_packet(REDRAGON_MOUSE_MODE_BREATHING, speed, scaled, true),
        "cycle" => build_mode_packet(REDRAGON_MOUSE_MODE_RAINBOW, speed, true),
        "off" => {
            build_color_mode_packet(REDRAGON_MOUSE_MODE_STATIC, 0, RgbColor::new(0, 0, 0), false)
        }
        _ => build_color_mode_packet(REDRAGON_MOUSE_MODE_STATIC, speed, scaled, true),
    };

    vec![
        build_select_profile_packet(0x00),
        mode_pkt,
        build_apply_packet(),
    ]
}

fn send_report(dev: &HidDevice, report: &[u8; REDRAGON_MOUSE_REPORT_SIZE]) -> Result<(), String> {
    dev.send_feature_report(report)
        .map_err(|e| format!("Redragon HID send_feature_report failed: {e}"))
}

fn open_redragon_device(api: &HidApi, device: &NativeRgbDevice) -> Result<HidDevice, String> {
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
            && info.interface_number() == REDRAGON_MOUSE_INTERFACE
            && info.usage_page() == REDRAGON_MOUSE_USAGE_PAGE
        {
            if let Ok(dev) = info.open_device(api) {
                return Ok(dev);
            }
        }
    }

    Err(format!(
        "Failed to open Redragon mouse HID endpoint ({})",
        device.vid_pid
    ))
}

impl RgbPeripheralDriver for RedragonMouseDriver {
    fn id(&self) -> &'static str {
        "redragon_mouse"
    }

    fn brand(&self) -> &'static str {
        "Redragon"
    }

    fn detect(&self, api: &HidApi) -> Vec<NativeRgbDevice> {
        let mut devices = Vec::new();
        for info in api.device_list() {
            if !is_matching_device_info(info) {
                continue;
            }
            let vid = info.vendor_id();
            let pid = info.product_id();
            let Some(model_name) = model_name_for_pid(pid) else {
                continue;
            };
            let path = info.path().to_string_lossy().into_owned();
            devices.push(NativeRgbDevice {
                id: format!("redragon:{vid:04X}:{pid:04X}:{path}"),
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
        let dev = open_redragon_device(api, device)?;
        for packet in build_request_packets(req) {
            send_report(&dev, &packet)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_12_verified_vid_pids_supported() {
        let expected: &[(u16, &str)] = &[
            (0xFC30, "Redragon M711 Cobra"),
            (0xFC39, "Redragon M715 Dagger"),
            (0xFC3A, "Redragon M716 Inquisitor"),
            (0xFC4D, "Redragon M908 Impact"),
            (0xFC38, "Redragon M602 Griffin"),
            (0xFC5F, "Redragon M808 Storm"),
            (0xFC58, "Redragon M801 Sniper"),
            (0xFA7E, "Redragon M810 Taipan"),
            (0xFC69, "Redragon M987 Reaping"),
            (0xFC40, "Redragon M921 Azzinoth"),
            (0xFC62, "Redragon M711-FPS-1 Cobra FPS"),
            (0xFC5E, "Redragon M901-K-2 Perdition"),
        ];
        assert_eq!(SUPPORTED_REDRAGON_MICE.len(), 12);
        for &(pid, name) in expected {
            assert!(is_supported_vid_pid(0x04D9, pid), "missing PID {pid:#06X}");
            assert_eq!(model_name_for_pid(pid), Some(name));
            assert!(!is_supported_vid_pid(0x1038, pid));
        }
        assert!(!is_supported_vid_pid(0x04D9, 0xFFFF));
    }

    #[test]
    fn interface_and_usage_page_guard() {
        assert!(is_matching_interface(0x04D9, 0xFC30, 2, 0xFFA0));
        assert!(!is_matching_interface(0x04D9, 0xFC30, 0, 0xFFA0));
        assert!(!is_matching_interface(0x04D9, 0xFC30, 2, 0xFF01));
        assert!(!is_matching_interface(0x0951, 0xFC30, 2, 0xFFA0));
        assert!(!is_matching_interface(0x04D9, 0x0001, 2, 0xFFA0));
    }

    #[test]
    fn golden_profile_and_apply_packets() {
        assert_eq!(
            build_select_profile_packet(0x00),
            [
                0x02, 0xF3, 0x2C, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00,
            ]
        );
        assert_eq!(
            build_apply_packet(),
            [
                0x02, 0xF1, 0x02, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00,
            ]
        );
    }

    #[test]
    fn golden_color_and_mode_packets() {
        assert_eq!(
            build_color_packet(RgbColor::new(0x12, 0x34, 0x56)),
            [
                0x02, 0xF3, 0x49, 0x04, 0x03, 0x00, 0x00, 0x00, 0x12, 0x34, 0x56, 0x00, 0x00, 0x00,
                0x00, 0x00,
            ]
        );
        assert_eq!(
            build_mode_packet(REDRAGON_MOUSE_MODE_RAINBOW, 0x03, true),
            [
                0x02, 0xF3, 0x4C, 0x04, 0x03, 0x00, 0x00, 0x00, 0x01, 0x03, 0x08, 0x00, 0x00, 0x00,
                0x00, 0x00,
            ]
        );
        assert_eq!(
            build_color_mode_packet(
                REDRAGON_MOUSE_MODE_BREATHING,
                0x04,
                RgbColor::new(0xFF, 0x80, 0x00),
                true,
            ),
            [
                0x02, 0xF3, 0x49, 0x04, 0x06, 0x00, 0x00, 0x00, 0xFF, 0x80, 0x00, 0x01, 0x04, 0x04,
                0x00, 0x00,
            ]
        );
    }

    #[test]
    fn request_packets_scale_brightness_and_handle_modes() {
        let static_req = NativeRgbRequest {
            mode: "static".to_string(),
            color: RgbColor::new(200, 100, 50),
            brightness: 50,
            speed: 9,
        };
        let packets = build_request_packets(&static_req);
        assert_eq!(packets.len(), 3);
        assert_eq!(packets[0], build_select_profile_packet(0x00));
        assert_eq!(
            packets[1],
            [
                0x02, 0xF3, 0x49, 0x04, 0x06, 0x00, 0x00, 0x00, 100, 50, 25, 0x01, 0x05, 0x02,
                0x00, 0x00,
            ]
        );
        assert_eq!(packets[2], build_apply_packet());

        let cycle_req = NativeRgbRequest {
            mode: "cycle".to_string(),
            color: RgbColor::new(255, 0, 0),
            brightness: 100,
            speed: 2,
        };
        let cycle_pkts = build_request_packets(&cycle_req);
        assert_eq!(
            cycle_pkts[1],
            build_mode_packet(REDRAGON_MOUSE_MODE_RAINBOW, 2, true)
        );

        let off_req = NativeRgbRequest {
            mode: "off".to_string(),
            color: RgbColor::new(255, 255, 255),
            brightness: 100,
            speed: 3,
        };
        let off_pkts = build_request_packets(&off_req);
        assert_eq!(
            off_pkts[1],
            [
                0x02, 0xF3, 0x49, 0x04, 0x06, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02,
                0x00, 0x00,
            ]
        );
    }

    #[test]
    fn write_packet_truncates_oversized_payload_safely() {
        let pkt = build_write_packet(0x0449, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(pkt[0x04], 8);
        assert_eq!(&pkt[0x08..0x10], &[1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
