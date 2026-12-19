use crate::traits::{RgbColor, RgbController};
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::ffi::CString;
use std::sync::Mutex;

pub const SONIX_VID: u16 = 0x0C45;
pub const EVISION_VID: u16 = 0x320F;
pub const EVISION_INTERFACE_NUMBER: i32 = 1;
pub const EVISION_USAGE_PAGE: u16 = 0xFF1C;

const DEFAULT_MODEL_NAME: &str = "Motospeed / EVision RGB";
const PACKET_LEN: usize = 64;
const REPORT_ID: u8 = 0x04;
const CMD_BEGIN: u8 = 0x01;
const CMD_END: u8 = 0x02;
const CMD_SET_PARAMETER: u8 = 0x06;
const PARAM_MODE: u8 = 0x00;
const MODE_EX_PARAM_LEN: u8 = 0x08;
const READ_TIMEOUT_MS: i32 = 300;

/// Verified EVision V1 (Sonix / EVision) VID/PID pairs from OpenRGB's
/// `EVisionKeyboardControllerDetect.cpp`. Sinowealth `0x258A` is intentionally excluded.
const SUPPORTED_VID_PIDS: &[(u16, u16)] = &[
    (SONIX_VID, 0x5004),
    (SONIX_VID, 0x5104),
    (SONIX_VID, 0x5204),
    (SONIX_VID, 0x652F),
    (SONIX_VID, 0x7672),
    (SONIX_VID, 0x7698),
    (SONIX_VID, 0x8513),
    (SONIX_VID, 0x8520),
    (EVISION_VID, 0x5000),
    (EVISION_VID, 0x502A),
    (EVISION_VID, 0x505B),
    (EVISION_VID, 0x5064),
    (EVISION_VID, 0x5078),
    (EVISION_VID, 0x5084),
];

struct MotospeedHidCache {
    api: HidApi,
    preferred_path: Option<CString>,
}

/// Single mutex owning the cached `HidApi` for EVision / Motospeed HID transactions.
static HID_CACHE: Mutex<Option<MotospeedHidCache>> = Mutex::new(None);

fn with_hid_cache<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce(&mut MotospeedHidCache) -> Result<T, String>,
{
    let mut guard = HID_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        let api = HidApi::new().map_err(|e| format!("HID API init failed: {e}"))?;
        *guard = Some(MotospeedHidCache {
            api,
            preferred_path: None,
        });
    }
    let cache = guard
        .as_mut()
        .ok_or_else(|| "HID cache unavailable".to_string())?;
    f(cache)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct MotospeedConfig {
    pub mode: String,
    pub color: RgbColor,
    /// Hardware brightness level (`0..=4`).
    pub brightness: u8,
    /// Hardware speed level (`0..=5`, `0` = fastest, `5` = slowest).
    pub speed: u8,
    /// Hardware direction flag (`0..=1`).
    pub direction: u8,
    pub random_color: bool,
}

impl Default for MotospeedConfig {
    fn default() -> Self {
        Self {
            mode: "static".into(),
            color: RgbColor::new(255, 107, 0),
            brightness: 4,
            speed: 3,
            direction: 0,
            random_color: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MotospeedStatus {
    pub connected: bool,
    pub model_name: String,
    pub vid_pid: String,
    pub config: MotospeedConfig,
}

/// Returns `true` only for the 14 verified EVision V1 VID/PID pairs on interface 1
/// and usage page `0xFF1C`.
pub fn is_supported_device(vid: u16, pid: u16, interface_number: i32, usage_page: u16) -> bool {
    interface_number == EVISION_INTERFACE_NUMBER
        && usage_page == EVISION_USAGE_PAGE
        && SUPPORTED_VID_PIDS.contains(&(vid, pid))
}

/// Verified EVision V1 (`EVISION_KB_MODE_*`) hardware lighting modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotospeedMode {
    WaveShort,
    WaveLong,
    Wheel,
    Spectrum,
    Breathing,
    Static,
    Reactive,
    Ripple,
    ReactiveLine,
    StarlightFast,
    Blooming,
    RainbowVertical,
    Hurricane,
    Visor,
    RainbowCircle,
}

impl MotospeedMode {
    /// Returns the verified OpenRGB `EVISION_KB_MODE_*` wire byte.
    pub const fn as_byte(self) -> u8 {
        match self {
            Self::WaveShort => 0x01,
            Self::WaveLong => 0x02,
            Self::Wheel => 0x03,
            Self::Spectrum => 0x04,
            Self::Breathing => 0x05,
            Self::Static => 0x06,
            Self::Reactive => 0x07,
            Self::Ripple => 0x08,
            Self::ReactiveLine => 0x09,
            Self::StarlightFast => 0x0A,
            Self::Blooming => 0x0B,
            Self::RainbowVertical => 0x0C,
            Self::Hurricane => 0x0D,
            Self::Visor => 0x10,
            Self::RainbowCircle => 0x12,
        }
    }

    /// Parses a `snake_case` mode name into a typed [`MotospeedMode`].
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "wave_short" => Ok(Self::WaveShort),
            "wave_long" => Ok(Self::WaveLong),
            "wheel" => Ok(Self::Wheel),
            "spectrum" => Ok(Self::Spectrum),
            "breathing" => Ok(Self::Breathing),
            "static" => Ok(Self::Static),
            "reactive" => Ok(Self::Reactive),
            "ripple" => Ok(Self::Ripple),
            "reactive_line" => Ok(Self::ReactiveLine),
            "starlight_fast" => Ok(Self::StarlightFast),
            "blooming" => Ok(Self::Blooming),
            "rainbow_vertical" => Ok(Self::RainbowVertical),
            "hurricane" => Ok(Self::Hurricane),
            "visor" => Ok(Self::Visor),
            "rainbow_circle" => Ok(Self::RainbowCircle),
            other => Err(format!("Unsupported Motospeed/EVision RGB mode: '{other}'")),
        }
    }
}

/// Maps a mode name to its verified OpenRGB `EVISION_KB_MODE_*` byte value.
pub fn mode_to_byte(mode: &str) -> Result<u8, String> {
    MotospeedMode::parse(mode).map(MotospeedMode::as_byte)
}

fn write_checksum(buf: &mut [u8; PACKET_LEN]) {
    let checksum: u16 = buf[3..].iter().map(|&b| u16::from(b)).sum();
    let [lo, hi] = checksum.to_le_bytes();
    buf[1] = lo;
    buf[2] = hi;
}

/// Builds the fixed 64-byte EVision Begin (`0x01`) packet.
pub fn build_begin_packet() -> [u8; PACKET_LEN] {
    let mut buf = [0u8; PACKET_LEN];
    buf[0] = REPORT_ID;
    buf[1] = CMD_BEGIN;
    buf[2] = 0x00;
    buf[3] = CMD_BEGIN;
    buf
}

/// Builds the fixed 64-byte EVision End (`0x02`) packet.
pub fn build_end_packet() -> [u8; PACKET_LEN] {
    let mut buf = [0u8; PACKET_LEN];
    buf[0] = REPORT_ID;
    buf[1] = CMD_END;
    buf[2] = 0x00;
    buf[3] = CMD_END;
    buf
}

/// Builds the 64-byte EVision `SendKeyboardModeEx` parameter (`0x06`) packet with
/// unsigned LE checksum over `buf[3..64]` stored at `buf[1..3]`.
pub fn build_mode_ex_packet(cfg: &MotospeedConfig) -> Result<[u8; PACKET_LEN], String> {
    let mode_byte = mode_to_byte(&cfg.mode)?;
    let mut buf = [0u8; PACKET_LEN];
    buf[0] = REPORT_ID;
    buf[3] = CMD_SET_PARAMETER;
    buf[4] = MODE_EX_PARAM_LEN;
    buf[5] = PARAM_MODE;
    buf[8] = mode_byte;
    buf[9] = cfg.brightness.min(4);
    buf[10] = cfg.speed.min(5);
    buf[11] = cfg.direction.min(1);
    buf[12] = u8::from(cfg.random_color);
    buf[13] = cfg.color.r;
    buf[14] = cfg.color.g;
    buf[15] = cfg.color.b;
    write_checksum(&mut buf);
    Ok(buf)
}

fn format_device_name(product_string: Option<&str>) -> String {
    product_string
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| DEFAULT_MODEL_NAME.to_string())
}

fn format_vid_pid(vid: u16, pid: u16) -> String {
    format!("{vid:04X}:{pid:04X}")
}

fn send_packet(dev: &HidDevice, packet: &[u8; PACKET_LEN], label: &str) -> Result<(), String> {
    dev.write(packet)
        .map_err(|e| format!("EVision {label} write failed: {e}"))?;
    let mut resp = [0u8; PACKET_LEN];
    if let Err(e) = dev.read_timeout(&mut resp, READ_TIMEOUT_MS) {
        log::debug!("EVision {label} read_timeout failed: {e}");
    }
    Ok(())
}

fn send_lighting_sequence(dev: &HidDevice, mode_ex: &[u8; PACKET_LEN]) -> Result<(), String> {
    let begin = build_begin_packet();
    let end = build_end_packet();
    send_packet(dev, &begin, "begin")?;
    let mode_ex_res = send_packet(dev, mode_ex, "mode_ex");
    // Always send `end` once `begin` succeeded so the keyboard is never left in packet-receiving mode.
    let end_res = send_packet(dev, &end, "end");
    match (mode_ex_res, end_res) {
        (Err(mode_err), Err(end_err)) => {
            log::debug!("EVision end packet also failed after mode_ex error: {end_err}");
            Err(mode_err)
        }
        (Err(mode_err), Ok(())) => Err(mode_err),
        (Ok(()), Err(end_err)) => Err(end_err),
        (Ok(()), Ok(())) => Ok(()),
    }
}

/// Native USB HID controller for Motospeed / EVision / Sonix V1 keyboards
/// (`VID 0x0C45` / `0x320F`, Interface `1`, `UsagePage 0xFF1C`).
pub struct MotospeedController;

impl Default for MotospeedController {
    fn default() -> Self {
        Self::new()
    }
}

impl MotospeedController {
    pub fn new() -> Self {
        Self
    }

    pub fn is_connected(&self) -> bool {
        with_hid_cache(|cache| {
            if let Err(e) = cache.api.refresh_devices() {
                log::debug!("EVision HID refresh_devices failed: {e}");
            }
            Ok(cache.api.device_list().any(|d| {
                is_supported_device(
                    d.vendor_id(),
                    d.product_id(),
                    d.interface_number(),
                    d.usage_page(),
                )
            }))
        })
        .unwrap_or(false)
    }

    /// Returns `(friendly_model_name, "VID:PID")` when a supported EVision keyboard is connected.
    pub fn detected_device_info(&self) -> Option<(String, String)> {
        with_hid_cache(|cache| {
            if let Err(e) = cache.api.refresh_devices() {
                log::debug!("EVision HID refresh_devices failed: {e}");
            }
            Ok(cache
                .api
                .device_list()
                .find(|d| {
                    is_supported_device(
                        d.vendor_id(),
                        d.product_id(),
                        d.interface_number(),
                        d.usage_page(),
                    )
                })
                .map(|d| {
                    (
                        format_device_name(d.product_string()),
                        format_vid_pid(d.vendor_id(), d.product_id()),
                    )
                }))
        })
        .ok()
        .flatten()
    }

    /// Applies lighting mode, color, brightness (`0..=4`), speed (`0..=5`), direction (`0..=1`),
    /// and random color flag using the verified Begin -> ModeEx -> End sequence.
    pub fn apply_lighting(&self, cfg: &MotospeedConfig) -> Result<(), String> {
        let mode_ex = build_mode_ex_packet(cfg)?;
        with_hid_cache(|cache| {
            let mut last_err =
                String::from("No supported EVision HID device accepted the RGB packet");

            if let Some(path) = cache.preferred_path.clone() {
                match cache.api.open_path(&path) {
                    Ok(dev) => match send_lighting_sequence(&dev, &mode_ex) {
                        Ok(()) => return Ok(()),
                        Err(e) => {
                            log::debug!("Cached EVision path failed write ({e}); re-scanning");
                            last_err = e;
                        }
                    },
                    Err(e) => {
                        log::debug!("Cached EVision path failed open ({e}); re-scanning");
                        last_err = e.to_string();
                    }
                }
                cache.preferred_path = None;
            }

            if let Err(e) = cache.api.refresh_devices() {
                log::debug!("EVision HID refresh_devices failed: {e}");
            }

            let candidates: Vec<CString> = cache
                .api
                .device_list()
                .filter(|d| {
                    is_supported_device(
                        d.vendor_id(),
                        d.product_id(),
                        d.interface_number(),
                        d.usage_page(),
                    )
                })
                .map(|d| d.path().to_owned())
                .collect();

            if candidates.is_empty() {
                return Err(
                    "Motospeed / EVision keyboard not detected (VID 0x0C45 / 0x320F, IF1, 0xFF1C)"
                        .into(),
                );
            }

            for path in candidates {
                match cache.api.open_path(&path) {
                    Ok(dev) => match send_lighting_sequence(&dev, &mode_ex) {
                        Ok(()) => {
                            cache.preferred_path = Some(path);
                            return Ok(());
                        }
                        Err(e) => last_err = e,
                    },
                    Err(e) => last_err = e.to_string(),
                }
            }

            Err(format!("Motospeed / EVision apply failed: {last_err}"))
        })
    }
}

impl RgbController for MotospeedController {
    fn device_name(&self) -> String {
        self.detected_device_info()
            .map(|(name, _)| name)
            .unwrap_or_else(|| DEFAULT_MODEL_NAME.to_string())
    }

    fn is_connected(&self) -> bool {
        Self::is_connected(self)
    }

    fn apply_static_color(&self, color: RgbColor) -> Result<(), String> {
        let cfg = MotospeedConfig {
            color,
            ..MotospeedConfig::default()
        };
        self.apply_lighting(&cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_vid_pid_matching_accepts_all_14_verified_pairs() {
        let expected = [
            (0x0C45, 0x5004),
            (0x0C45, 0x5104),
            (0x0C45, 0x5204),
            (0x0C45, 0x652F),
            (0x0C45, 0x7672),
            (0x0C45, 0x7698),
            (0x0C45, 0x8513),
            (0x0C45, 0x8520),
            (0x320F, 0x5000),
            (0x320F, 0x502A),
            (0x320F, 0x505B),
            (0x320F, 0x5064),
            (0x320F, 0x5078),
            (0x320F, 0x5084),
        ];
        assert_eq!(expected.len(), 14);
        for (vid, pid) in expected {
            assert!(
                is_supported_device(vid, pid, 1, 0xFF1C),
                "expected {vid:04X}:{pid:04X} on IF1/0xFF1C to match"
            );
        }
    }

    #[test]
    fn supported_vid_pid_rejects_sinowealth_and_wrong_interface_or_usage_page() {
        // Sinowealth must never be touched
        assert!(!is_supported_device(0x258A, 0x002A, 1, 0xFF1C));
        assert!(!is_supported_device(0x258A, 0x5004, 1, 0xFF1C));
        assert!(!is_supported_device(0x258A, 0x502A, 1, 0xFF1C));

        // Wrong interface or usage page on otherwise valid VID/PID
        assert!(!is_supported_device(0x0C45, 0x5004, 0, 0xFF1C));
        assert!(!is_supported_device(0x0C45, 0x5004, 2, 0xFF1C));
        assert!(!is_supported_device(0x320F, 0x502A, 1, 0xFF00));
        assert!(!is_supported_device(0x320F, 0x502A, 1, 0x0001));

        // Unknown PID under valid VID
        assert!(!is_supported_device(0x0C45, 0xFFFF, 1, 0xFF1C));
        assert!(!is_supported_device(0x320F, 0x1234, 1, 0xFF1C));
    }

    #[test]
    fn mode_mapping_covers_all_15_evision_modes() {
        let cases = [
            ("wave_short", 0x01),
            ("wave_long", 0x02),
            ("wheel", 0x03),
            ("spectrum", 0x04),
            ("breathing", 0x05),
            ("static", 0x06),
            ("reactive", 0x07),
            ("ripple", 0x08),
            ("reactive_line", 0x09),
            ("starlight_fast", 0x0A),
            ("blooming", 0x0B),
            ("rainbow_vertical", 0x0C),
            ("hurricane", 0x0D),
            ("visor", 0x10),
            ("rainbow_circle", 0x12),
        ];
        assert_eq!(cases.len(), 15);
        for (name, byte) in cases {
            assert_eq!(mode_to_byte(name), Ok(byte), "mismatch for mode '{name}'");
        }
    }

    #[test]
    fn mode_mapping_rejects_unknown_mode() {
        assert!(mode_to_byte("unknown").is_err());
        assert!(mode_to_byte("STATIC").is_err());
        assert!(mode_to_byte("").is_err());
        assert!(mode_to_byte("custom").is_err());
    }

    #[test]
    fn golden_begin_packet() {
        let pkt = build_begin_packet();
        let mut expected = [0u8; 64];
        expected[0] = 0x04;
        expected[1] = 0x01;
        expected[2] = 0x00;
        expected[3] = 0x01;
        assert_eq!(pkt, expected);
    }

    #[test]
    fn golden_end_packet() {
        let pkt = build_end_packet();
        let mut expected = [0u8; 64];
        expected[0] = 0x04;
        expected[1] = 0x02;
        expected[2] = 0x00;
        expected[3] = 0x02;
        assert_eq!(pkt, expected);
    }

    #[test]
    fn golden_mode_ex_packet_checksum_and_fields() {
        let cfg = MotospeedConfig::default();
        let pkt = build_mode_ex_packet(&cfg).expect("default config should build");

        let mut expected = [0u8; 64];
        expected[0] = 0x04;
        expected[1] = 0x85; // 389 & 0xFF
        expected[2] = 0x01; // 389 >> 8
        expected[3] = 0x06;
        expected[4] = 0x08;
        expected[5] = 0x00;
        expected[8] = 0x06; // static
        expected[9] = 0x04; // brightness
        expected[10] = 0x03; // speed
        expected[11] = 0x00; // direction
        expected[12] = 0x00; // random_color = false
        expected[13] = 0xFF; // r = 255
        expected[14] = 0x6B; // g = 107
        expected[15] = 0x00; // b = 0

        assert_eq!(pkt, expected);
    }

    #[test]
    fn mode_ex_packet_clamps_ranges_and_sets_random_flag() {
        let cfg = MotospeedConfig {
            mode: "rainbow_circle".into(),
            color: RgbColor::new(255, 255, 255),
            brightness: 9,
            speed: 99,
            direction: 7,
            random_color: true,
        };
        let pkt = build_mode_ex_packet(&cfg).expect("valid mode should build");
        assert_eq!(pkt[8], 0x12);
        assert_eq!(pkt[9], 4);
        assert_eq!(pkt[10], 5);
        assert_eq!(pkt[11], 1);
        assert_eq!(pkt[12], 1);
        assert_eq!(&pkt[13..16], &[255, 255, 255]);
        // Sum = 6 + 8 + 18 + 4 + 5 + 1 + 1 + 765 = 808 = 0x0328
        assert_eq!(pkt[1], 0x28);
        assert_eq!(pkt[2], 0x03);
    }

    #[test]
    fn mode_ex_packet_rejects_invalid_mode() {
        let cfg = MotospeedConfig {
            mode: "invalid_mode".into(),
            ..MotospeedConfig::default()
        };
        assert!(build_mode_ex_packet(&cfg).is_err());
    }

    #[test]
    fn motospeed_config_and_status_serde_defaults() {
        let cfg: MotospeedConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.mode, "static");
        assert_eq!(cfg.color, RgbColor::new(255, 107, 0));
        assert_eq!(cfg.brightness, 4);
        assert_eq!(cfg.speed, 3);
        assert_eq!(cfg.direction, 0);
        assert!(!cfg.random_color);

        let status: MotospeedStatus = serde_json::from_str("{}").unwrap();
        assert!(!status.connected);
        assert_eq!(status.model_name, "");
        assert_eq!(status.vid_pid, "");
        assert_eq!(status.config, MotospeedConfig::default());
    }

    #[test]
    fn device_name_and_vid_pid_formatting() {
        assert_eq!(
            format_device_name(Some("  Motospeed CK62  ")),
            "Motospeed CK62"
        );
        assert_eq!(format_device_name(Some("   ")), DEFAULT_MODEL_NAME);
        assert_eq!(format_device_name(None), DEFAULT_MODEL_NAME);
        assert_eq!(format_vid_pid(0x0C45, 0x5004), "0C45:5004");
        assert_eq!(format_vid_pid(0x320F, 0x502A), "320F:502A");
    }

    #[test]
    fn motospeed_mode_enum_serde_and_byte_mapping() {
        let cases = [
            ("wave_short", MotospeedMode::WaveShort, 0x01),
            ("wave_long", MotospeedMode::WaveLong, 0x02),
            ("wheel", MotospeedMode::Wheel, 0x03),
            ("spectrum", MotospeedMode::Spectrum, 0x04),
            ("breathing", MotospeedMode::Breathing, 0x05),
            ("static", MotospeedMode::Static, 0x06),
            ("reactive", MotospeedMode::Reactive, 0x07),
            ("ripple", MotospeedMode::Ripple, 0x08),
            ("reactive_line", MotospeedMode::ReactiveLine, 0x09),
            ("starlight_fast", MotospeedMode::StarlightFast, 0x0A),
            ("blooming", MotospeedMode::Blooming, 0x0B),
            ("rainbow_vertical", MotospeedMode::RainbowVertical, 0x0C),
            ("hurricane", MotospeedMode::Hurricane, 0x0D),
            ("visor", MotospeedMode::Visor, 0x10),
            ("rainbow_circle", MotospeedMode::RainbowCircle, 0x12),
        ];
        for (name, variant, byte) in cases {
            assert_eq!(MotospeedMode::parse(name), Ok(variant));
            assert_eq!(variant.as_byte(), byte);
            let json = serde_json::to_string(&variant).unwrap();
            assert_eq!(json, format!("\"{name}\""));
            let back: MotospeedMode = serde_json::from_str(&json).unwrap();
            assert_eq!(back, variant);
        }
    }
}
