use super::{NativeRgbDevice, NativeRgbRequest, RgbPeripheralDriver};
use crate::traits::RgbColor;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::ffi::CString;

/// USB Vendor ID for Kingston HyperX devices.
pub const HYPERX_VID_KINGSTON: u16 = 0x0951;
/// USB Vendor ID for HP HyperX devices.
pub const HYPERX_VID_HP: u16 = 0x03F0;

/// Packet IDs from `HyperXPulsefireHasteController.h` (OpenRGB).
pub const HASTE_PACKET_ID_SETUP: u8 = 0x04;
pub const HASTE_PACKET_ID_COLOR: u8 = 0x81;
pub const HASTE_REPORT_SIZE: usize = 65;

/// Packet ID from `HyperXPulsefireFPSProController.h` (OpenRGB).
pub const FPS_PRO_PACKET_ID_DIRECT: u8 = 0x0A;

/// Packet IDs from `HyperXPulsefireSurgeController.h` (OpenRGB).
pub const SURGE_PACKET_ID_SET_CONFIGURATION: u8 = 0x01;
pub const SURGE_PACKET_ID_SET_BRIGHTNESS: u8 = 0x03;
pub const SURGE_PACKET_ID_SELECT_PROFILE: u8 = 0x07;
pub const SURGE_PACKET_ID_DIRECT: u8 = 0x14;
pub const SURGE_REPORT_SIZE: usize = 264;
pub const SURGE_LED_RING_COUNT: usize = 32;

/// Protocol variant used by a supported HyperX Pulsefire mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HyperXVariant {
    PulsefireSurge,
    PulsefireFpsPro,
    PulsefireHaste,
}

/// Verified HyperX mouse descriptor from `HyperXMouseControllerDetect.cpp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HyperXDeviceSpec {
    pub vid: u16,
    pub pid: u16,
    pub model_name: &'static str,
    pub variant: HyperXVariant,
    pub interface_number: i32,
    pub usage_page: u16,
}

pub const SUPPORTED_HYPERX_MICE: &[HyperXDeviceSpec] = &[
    HyperXDeviceSpec {
        vid: HYPERX_VID_KINGSTON,
        pid: 0x16D3,
        model_name: "HyperX Pulsefire Surge",
        variant: HyperXVariant::PulsefireSurge,
        interface_number: 1,
        usage_page: 0xFF01,
    },
    HyperXDeviceSpec {
        vid: HYPERX_VID_HP,
        pid: 0x0490,
        model_name: "HyperX Pulsefire Surge (HP)",
        variant: HyperXVariant::PulsefireSurge,
        interface_number: 1,
        usage_page: 0xFF01,
    },
    HyperXDeviceSpec {
        vid: HYPERX_VID_KINGSTON,
        pid: 0x16D7,
        model_name: "HyperX Pulsefire FPS Pro",
        variant: HyperXVariant::PulsefireFpsPro,
        interface_number: 1,
        usage_page: 0xFF01,
    },
    HyperXDeviceSpec {
        vid: HYPERX_VID_KINGSTON,
        pid: 0x16DE,
        model_name: "HyperX Pulsefire Core",
        variant: HyperXVariant::PulsefireFpsPro,
        interface_number: 1,
        usage_page: 0xFF01,
    },
    HyperXDeviceSpec {
        vid: HYPERX_VID_HP,
        pid: 0x0D8F,
        model_name: "HyperX Pulsefire Core (HP)",
        variant: HyperXVariant::PulsefireFpsPro,
        interface_number: 1,
        usage_page: 0xFF01,
    },
    HyperXDeviceSpec {
        vid: HYPERX_VID_KINGSTON,
        pid: 0x1727,
        model_name: "HyperX Pulsefire Haste",
        variant: HyperXVariant::PulsefireHaste,
        interface_number: 3,
        usage_page: 0xFF90,
    },
    HyperXDeviceSpec {
        vid: HYPERX_VID_HP,
        pid: 0x0F8F,
        model_name: "HyperX Pulsefire Haste (HP)",
        variant: HyperXVariant::PulsefireHaste,
        interface_number: 3,
        usage_page: 0xFF90,
    },
];

pub struct HyperXMouseDriver;

pub fn find_spec(vid: u16, pid: u16) -> Option<&'static HyperXDeviceSpec> {
    SUPPORTED_HYPERX_MICE
        .iter()
        .find(|spec| spec.vid == vid && spec.pid == pid)
}

pub fn is_supported_vid_pid(vid: u16, pid: u16) -> bool {
    find_spec(vid, pid).is_some()
}

pub fn is_matching_interface(
    vid: u16,
    pid: u16,
    interface_number: i32,
    usage_page: u16,
) -> Option<&'static HyperXDeviceSpec> {
    find_spec(vid, pid)
        .filter(|spec| spec.interface_number == interface_number && spec.usage_page == usage_page)
}

fn find_matching_device_info(info: &DeviceInfo) -> Option<&'static HyperXDeviceSpec> {
    is_matching_interface(
        info.vendor_id(),
        info.product_id(),
        info.interface_number(),
        info.usage_page(),
    )
}

/// Builds the 65-byte Pulsefire Haste Direct Setup feature report.
pub fn build_haste_setup_packet() -> [u8; HASTE_REPORT_SIZE] {
    let mut buf = [0u8; HASTE_REPORT_SIZE];
    buf[0x00] = 0x00;
    buf[0x01] = HASTE_PACKET_ID_SETUP;
    buf[0x02] = 0xF2;
    buf[0x08] = 0x02;
    buf
}

/// Builds the 65-byte Pulsefire Haste Direct Color feature report.
pub fn build_haste_color_packet(color: RgbColor) -> [u8; HASTE_REPORT_SIZE] {
    let mut buf = [0u8; HASTE_REPORT_SIZE];
    buf[0x00] = 0x00;
    buf[0x01] = HASTE_PACKET_ID_COLOR;
    buf[0x02] = color.r;
    buf[0x03] = color.g;
    buf[0x04] = color.b;
    buf[0x08] = 0x02;
    buf
}

/// Builds the 264-byte Pulsefire FPS Pro / Core Direct feature report.
pub fn build_fps_pro_direct_packet(color: RgbColor) -> [u8; SURGE_REPORT_SIZE] {
    let mut buf = [0u8; SURGE_REPORT_SIZE];
    buf[0x00] = 0x07;
    buf[0x01] = FPS_PRO_PACKET_ID_DIRECT;
    buf[0x02] = color.r;
    buf[0x03] = color.g;
    buf[0x04] = color.b;
    buf[0x08] = 0xA0;
    buf
}

/// Builds the 264-byte Pulsefire Surge Select Profile feature report.
pub fn build_surge_select_profile_packet(profile: u8) -> [u8; SURGE_REPORT_SIZE] {
    let mut buf = [0u8; SURGE_REPORT_SIZE];
    buf[0x00] = 0x07;
    buf[0x01] = SURGE_PACKET_ID_SELECT_PROFILE;
    buf[0x02] = profile;
    buf
}

/// Builds the 264-byte Pulsefire Surge Set Profile Brightness feature report.
pub fn build_surge_brightness_packet(profile: u8, brightness: u8) -> [u8; SURGE_REPORT_SIZE] {
    let mut buf = [0u8; SURGE_REPORT_SIZE];
    buf[0x00] = 0x07;
    buf[0x01] = SURGE_PACKET_ID_SET_BRIGHTNESS;
    buf[0x02] = profile;
    buf[0x03] = 0x01;
    buf[0x04] = 0x01;
    buf[0x05] = 0x01;
    buf[0x06] = brightness;
    buf
}

/// Builds the 264-byte Pulsefire Surge Direct feature report filling all 32 ring LEDs
/// (`0x08..0x28` R, `0x28..0x48` G, `0x48..0x68` B) and LED 32 (`0x6C..0x6F`).
pub fn build_surge_direct_packet(color: RgbColor) -> [u8; SURGE_REPORT_SIZE] {
    let mut buf = [0u8; SURGE_REPORT_SIZE];
    buf[0x00] = 0x07;
    buf[0x01] = SURGE_PACKET_ID_DIRECT;
    buf[0x03] = 0xA0;

    buf[0x08..0x08 + SURGE_LED_RING_COUNT].fill(color.r);
    buf[0x28..0x28 + SURGE_LED_RING_COUNT].fill(color.g);
    buf[0x48..0x48 + SURGE_LED_RING_COUNT].fill(color.b);

    buf[0x6C] = color.r;
    buf[0x6D] = color.g;
    buf[0x6E] = color.b;
    buf
}

/// Computes the effective direct color for a lighting request (`"off"` forces black,
/// other modes apply `brightness` scaling).
pub fn effective_color(req: &NativeRgbRequest) -> RgbColor {
    if req.mode.trim().eq_ignore_ascii_case("off") {
        RgbColor::new(0, 0, 0)
    } else {
        req.color.scale(f32::from(req.brightness.min(100)) / 100.0)
    }
}

/// Builds the exact HID feature reports to send for a given HyperX variant and request.
pub fn build_packets_for_variant(variant: HyperXVariant, req: &NativeRgbRequest) -> Vec<Vec<u8>> {
    let color = effective_color(req);
    match variant {
        HyperXVariant::PulsefireHaste => vec![
            build_haste_setup_packet().to_vec(),
            build_haste_color_packet(color).to_vec(),
        ],
        HyperXVariant::PulsefireFpsPro => vec![build_fps_pro_direct_packet(color).to_vec()],
        HyperXVariant::PulsefireSurge => vec![build_surge_direct_packet(color).to_vec()],
    }
}

fn open_hyperx_device(
    api: &HidApi,
    device: &NativeRgbDevice,
    spec: &HyperXDeviceSpec,
) -> Result<HidDevice, String> {
    if !device.hid_path.is_empty() {
        if let Ok(c_path) = CString::new(device.hid_path.as_str()) {
            if let Ok(dev) = api.open_path(&c_path) {
                return Ok(dev);
            }
        }
    }

    for info in api.device_list() {
        if info.vendor_id() == spec.vid
            && info.product_id() == spec.pid
            && info.interface_number() == spec.interface_number
            && info.usage_page() == spec.usage_page
        {
            if let Ok(dev) = info.open_device(api) {
                return Ok(dev);
            }
        }
    }

    Err(format!(
        "Failed to open HyperX mouse HID endpoint ({})",
        device.vid_pid
    ))
}

impl RgbPeripheralDriver for HyperXMouseDriver {
    fn id(&self) -> &'static str {
        "hyperx_mouse"
    }

    fn brand(&self) -> &'static str {
        "HyperX"
    }

    fn detect(&self, api: &HidApi) -> Vec<NativeRgbDevice> {
        let mut devices = Vec::new();
        for info in api.device_list() {
            let Some(spec) = find_matching_device_info(info) else {
                continue;
            };
            let path = info.path().to_string_lossy().into_owned();
            devices.push(NativeRgbDevice {
                id: format!("hyperx:{:04X}:{:04X}:{path}", spec.vid, spec.pid),
                driver_id: self.id().to_string(),
                brand: self.brand().to_string(),
                model_name: spec.model_name.to_string(),
                vid_pid: format!("{:04X}:{:04X}", spec.vid, spec.pid),
                category: "mouse".to_string(),
                // Only verified SendDirect bytes exist in the OpenRGB headers for these models.
                supports_modes: vec!["static".to_string(), "off".to_string()],
                supports_brightness: true,
                supports_speed: false,
                vid: spec.vid,
                pid: spec.pid,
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
        let spec = find_spec(device.vid, device.pid)
            .ok_or_else(|| format!("Unsupported HyperX mouse VID:PID {}", device.vid_pid))?;
        let dev = open_hyperx_device(api, device, spec)?;
        for packet in build_packets_for_variant(spec.variant, req) {
            dev.send_feature_report(&packet)
                .map_err(|e| format!("HyperX HID send_feature_report failed: {e}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vid_pid_and_variant_dispatch() {
        assert_eq!(SUPPORTED_HYPERX_MICE.len(), 7);
        assert_eq!(
            find_spec(0x0951, 0x16D3).map(|s| s.variant),
            Some(HyperXVariant::PulsefireSurge)
        );
        assert_eq!(
            find_spec(0x03F0, 0x0490).map(|s| s.variant),
            Some(HyperXVariant::PulsefireSurge)
        );
        assert_eq!(
            find_spec(0x0951, 0x16D7).map(|s| s.variant),
            Some(HyperXVariant::PulsefireFpsPro)
        );
        assert_eq!(
            find_spec(0x0951, 0x16DE).map(|s| s.variant),
            Some(HyperXVariant::PulsefireFpsPro)
        );
        assert_eq!(
            find_spec(0x03F0, 0x0D8F).map(|s| s.variant),
            Some(HyperXVariant::PulsefireFpsPro)
        );
        assert_eq!(
            find_spec(0x0951, 0x1727).map(|s| s.variant),
            Some(HyperXVariant::PulsefireHaste)
        );
        assert_eq!(
            find_spec(0x03F0, 0x0F8F).map(|s| s.variant),
            Some(HyperXVariant::PulsefireHaste)
        );
        assert!(!is_supported_vid_pid(0x0951, 0x9999));
        assert!(!is_supported_vid_pid(0x04D9, 0x16D3));
    }

    #[test]
    fn interface_and_usage_page_filtering() {
        assert!(is_matching_interface(0x0951, 0x16D3, 1, 0xFF01).is_some());
        assert!(is_matching_interface(0x0951, 0x16D3, 3, 0xFF01).is_none());
        assert!(is_matching_interface(0x0951, 0x16D3, 1, 0xFF90).is_none());
        assert!(is_matching_interface(0x03F0, 0x0F8F, 3, 0xFF90).is_some());
        assert!(is_matching_interface(0x03F0, 0x0F8F, 1, 0xFF01).is_none());
    }

    #[test]
    fn haste_golden_setup_and_color_packets() {
        let setup = build_haste_setup_packet();
        assert_eq!(setup.len(), 65);
        assert_eq!(
            &setup[0..9],
            &[0x00, 0x04, 0xF2, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02]
        );
        assert!(setup[9..].iter().all(|&b| b == 0));

        let color = build_haste_color_packet(RgbColor::new(0x11, 0x22, 0x33));
        assert_eq!(color.len(), 65);
        assert_eq!(
            &color[0..9],
            &[0x00, 0x81, 0x11, 0x22, 0x33, 0x00, 0x00, 0x00, 0x02]
        );
        assert!(color[9..].iter().all(|&b| b == 0));
    }

    #[test]
    fn fps_pro_golden_direct_packet() {
        let pkt = build_fps_pro_direct_packet(RgbColor::new(0xAA, 0xBB, 0xCC));
        assert_eq!(pkt.len(), 264);
        assert_eq!(
            &pkt[0..9],
            &[0x07, 0x0A, 0xAA, 0xBB, 0xCC, 0x00, 0x00, 0x00, 0xA0]
        );
        assert!(pkt[9..].iter().all(|&b| b == 0));
    }

    #[test]
    fn surge_golden_profile_brightness_and_direct_packets() {
        let profile = build_surge_select_profile_packet(0x01);
        assert_eq!(profile.len(), 264);
        assert_eq!(&profile[0..3], &[0x07, 0x07, 0x01]);
        assert!(profile[3..].iter().all(|&b| b == 0));

        let brightness = build_surge_brightness_packet(0x01, 0x64);
        assert_eq!(brightness.len(), 264);
        assert_eq!(
            &brightness[0..7],
            &[0x07, 0x03, 0x01, 0x01, 0x01, 0x01, 0x64]
        );
        assert!(brightness[7..].iter().all(|&b| b == 0));

        let direct = build_surge_direct_packet(RgbColor::new(0x10, 0x20, 0x30));
        assert_eq!(direct.len(), 264);
        assert_eq!(
            &direct[0..8],
            &[0x07, 0x14, 0x00, 0xA0, 0x00, 0x00, 0x00, 0x00]
        );
        assert!(direct[0x08..0x28].iter().all(|&b| b == 0x10));
        assert!(direct[0x28..0x48].iter().all(|&b| b == 0x20));
        assert!(direct[0x48..0x68].iter().all(|&b| b == 0x30));
        assert!(direct[0x68..0x6C].iter().all(|&b| b == 0x00));
        assert_eq!(&direct[0x6C..0x6F], &[0x10, 0x20, 0x30]);
        assert!(direct[0x6F..].iter().all(|&b| b == 0x00));
    }

    #[test]
    fn variant_packets_apply_brightness_and_off() {
        let req = NativeRgbRequest {
            mode: "static".to_string(),
            color: RgbColor::new(200, 100, 40),
            brightness: 50,
            speed: 3,
        };
        let haste_pkts = build_packets_for_variant(HyperXVariant::PulsefireHaste, &req);
        assert_eq!(haste_pkts.len(), 2);
        assert_eq!(&haste_pkts[1][2..5], &[100, 50, 20]);

        let off_req = NativeRgbRequest {
            mode: "off".to_string(),
            color: RgbColor::new(255, 255, 255),
            brightness: 100,
            speed: 3,
        };
        let fps_pkts = build_packets_for_variant(HyperXVariant::PulsefireFpsPro, &off_req);
        assert_eq!(fps_pkts.len(), 1);
        assert_eq!(&fps_pkts[0][2..5], &[0, 0, 0]);
    }
}
