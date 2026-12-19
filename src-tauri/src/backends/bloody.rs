use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::ffi::CString;
use std::sync::Mutex;

pub const BLOODY_VID: u16 = 0x09DA;

const A4TECH_REPORT_ID: u8 = 0x07;
const BACKLIGHT_OPCODE: u8 = 0x11;
const BACKLIGHT_WRITE: u8 = 0x80;
const BACKLIGHT_READ: u8 = 0x00;
const REPORT_LEN: usize = 72;

struct HidCache {
    api: HidApi,
    preferred_feature_path: Option<CString>,
}

/// Single mutex owning the cached `HidApi` for A4Tech Bloody HID transactions.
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
        });
    }
    let cache = guard.as_mut().expect("HID cache initialized above");
    f(cache)
}

pub fn is_bloody_vid(vid: u16) -> bool {
    vid == BLOODY_VID
}

/// Enumerates A4Tech Bloody HID candidates sorted with vendor-defined usage pages
/// (`>= 0xFF00`) on interface 2 first.
fn sorted_candidates(api: &HidApi) -> Vec<&hidapi::DeviceInfo> {
    let mut candidates: Vec<_> = api
        .device_list()
        .filter(|d| is_bloody_vid(d.vendor_id()))
        .collect();

    candidates.sort_by_key(|d| {
        let usage_score = if d.usage_page() >= 0xFF00 { 0 } else { 1 };
        let iface_score = if d.interface_number() == 2 { 0 } else { 1 };
        (usage_score, iface_score)
    });
    candidates
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BloodyStatus {
    pub connected: bool,
    pub model: String,
    pub pid_hex: String,
    pub brightness: Option<u8>, // 0..=3
}

impl Default for BloodyStatus {
    fn default() -> Self {
        Self {
            connected: false,
            model: "A4Tech Bloody".into(),
            pid_hex: String::new(),
            brightness: None,
        }
    }
}

pub fn known_model_name(pid: u16) -> Option<&'static str> {
    match pid {
        0x7E36 => Some("Bloody A7 / A70"),
        0x1BDD => Some("Bloody A70"),
        0x1003 => Some("Bloody A9 / A90"),
        0x7F1B => Some("Bloody RT5"),
        0xFEE3 => Some("Bloody J95S"),
        0x1094 => Some("Bloody V8M"),
        0x7C10 => Some("Bloody R8"),
        0x172A => Some("Bloody V5"),
        0xF613 => Some("Bloody V7"),
        0x11F5 => Some("Bloody V8"),
        0x1485 => Some("Bloody R7"),
        0x14EE => Some("Bloody R8-1"),
        0x1A5A => Some("Bloody R3"),
        0xF633 => Some("Bloody AL9 / AL90"),
        0xF643 => Some("Bloody R70"),
        _ => None,
    }
}

pub fn format_model_name(pid: u16, usb_product_string: Option<&str>) -> String {
    let usb_name = usb_product_string
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    known_model_name(pid)
        .map(String::from)
        .or(usb_name)
        .unwrap_or_else(|| format!("A4Tech Bloody (0x{pid:04X})"))
}

pub fn format_pid_hex(pid: u16) -> String {
    format!("09DA:{pid:04X}")
}

/// Builds the 72-byte Feature Report `0x07` backlight read request.
pub fn build_backlight_read_report() -> [u8; REPORT_LEN] {
    let mut req = [0u8; REPORT_LEN];
    req[0] = A4TECH_REPORT_ID;
    req[1] = BACKLIGHT_OPCODE;
    req[4] = BACKLIGHT_READ;
    req
}

/// Builds the 72-byte Feature Report `0x07` backlight write request.
pub fn build_backlight_write_report(level: u8) -> [u8; REPORT_LEN] {
    let mut payload = [0u8; REPORT_LEN];
    payload[0] = A4TECH_REPORT_ID;
    payload[1] = BACKLIGHT_OPCODE;
    payload[4] = BACKLIGHT_WRITE;
    payload[8] = level.min(3);
    payload
}

/// Validates a Bloody Feature Report `0x07` backlight read response header and level.
fn parse_brightness_response(resp: &[u8]) -> Option<u8> {
    if resp.len() > 8 && resp[0] == A4TECH_REPORT_ID && resp[1] == BACKLIGHT_OPCODE && resp[8] <= 3
    {
        Some(resp[8])
    } else {
        None
    }
}

/// Native USB HID controller for A4Tech Bloody mice (`VID 0x09DA` — A80, A70, A90, A60, V-series, R-series, AL9, J95S, etc.).
/// Communicates using 72-byte Feature Report `0x07` (`BACKLIGHT_OPCODE = 0x11`).
pub struct BloodyController;

impl Default for BloodyController {
    fn default() -> Self {
        Self::new()
    }
}

impl BloodyController {
    pub fn new() -> Self {
        Self
    }

    fn try_read_brightness(dev: &HidDevice, req: &[u8; REPORT_LEN]) -> Option<u8> {
        if dev.send_feature_report(req).is_ok() {
            let mut resp = [0u8; REPORT_LEN];
            resp[0] = A4TECH_REPORT_ID;
            if let Ok(n) = dev.get_feature_report(&mut resp) {
                return parse_brightness_response(&resp[..n]);
            }
        }
        None
    }

    fn try_write_brightness(dev: &HidDevice, payload: &[u8; REPORT_LEN]) -> Result<(), String> {
        let mut last_err = String::from("No HID report length accepted Bloody Feature Report 0x07");
        // Different Bloody models declare Feature Report 0x07 as 72, 65, or 64 bytes on Windows
        for &len in &[72usize, 65usize, 64usize] {
            match dev.send_feature_report(&payload[..len]) {
                Ok(()) => return Ok(()),
                Err(e) => last_err = e.to_string(),
            }
        }
        // Fallback: some Bloody A-series firmwares accept Output Report write()
        if dev.write(&payload[..65]).is_ok() || dev.write(&payload[..64]).is_ok() {
            return Ok(());
        }
        Err(last_err)
    }

    pub fn is_connected(&self) -> bool {
        with_hid_cache(|cache| {
            if let Err(e) = cache.api.refresh_devices() {
                log::debug!("Bloody HID refresh_devices failed: {e}");
            }
            Ok(cache
                .api
                .device_list()
                .any(|d| is_bloody_vid(d.vendor_id())))
        })
        .unwrap_or(false)
    }

    pub fn read_status(&self) -> BloodyStatus {
        with_hid_cache(|cache| {
            if let Err(e) = cache.api.refresh_devices() {
                log::debug!("Bloody HID refresh_devices failed: {e}");
            }

            let candidates = sorted_candidates(&cache.api);
            if candidates.is_empty() {
                cache.preferred_feature_path = None;
                return Ok(BloodyStatus::default());
            }

            let first = candidates[0];
            let pid = first.product_id();
            let model = format_model_name(pid, first.product_string());
            let candidate_paths: Vec<CString> = candidates
                .into_iter()
                .map(|d| d.path().to_owned())
                .collect();

            let req = build_backlight_read_report();
            let mut brightness = None;

            if let Some(path) = cache.preferred_feature_path.clone() {
                if let Ok(dev) = cache.api.open_path(&path) {
                    brightness = Self::try_read_brightness(&dev, &req);
                }
                if brightness.is_none() {
                    log::debug!(
                        "Cached Bloody feature path did not return brightness; re-scanning"
                    );
                    cache.preferred_feature_path = None;
                }
            }

            if brightness.is_none() {
                for path in candidate_paths {
                    if let Ok(dev) = cache.api.open_path(&path) {
                        if let Some(level) = Self::try_read_brightness(&dev, &req) {
                            cache.preferred_feature_path = Some(path);
                            brightness = Some(level);
                            break;
                        }
                    }
                }
            }

            Ok(BloodyStatus {
                connected: true,
                model,
                pid_hex: format_pid_hex(pid),
                brightness,
            })
        })
        .unwrap_or_default()
    }

    /// Sets A4Tech Bloody mouse backlight brightness (`0` = Off, `1` = Low, `2` = Medium, `3` = High).
    pub fn set_brightness(&self, level: u8) -> Result<(), String> {
        let payload = build_backlight_write_report(level);
        with_hid_cache(|cache| {
            let mut last_err =
                String::from("No HID collection accepted Bloody Feature Report 0x07");

            if let Some(path) = cache.preferred_feature_path.clone() {
                match cache.api.open_path(&path) {
                    Ok(dev) => match Self::try_write_brightness(&dev, &payload) {
                        Ok(()) => return Ok(()),
                        Err(e) => {
                            log::debug!(
                                "Cached Bloody feature path failed write ({e}); re-scanning"
                            );
                            last_err = e;
                        }
                    },
                    Err(e) => {
                        log::debug!("Cached Bloody feature path failed open ({e}); re-scanning");
                        last_err = e.to_string();
                    }
                }
                cache.preferred_feature_path = None;
            }

            if let Err(e) = cache.api.refresh_devices() {
                log::debug!("Bloody HID refresh_devices failed: {e}");
            }

            let candidate_paths: Vec<CString> = sorted_candidates(&cache.api)
                .into_iter()
                .map(|d| d.path().to_owned())
                .collect();

            if candidate_paths.is_empty() {
                return Err("A4Tech Bloody mouse not detected (VID 0x09DA)".into());
            }

            for path in candidate_paths {
                if let Ok(dev) = cache.api.open_path(&path) {
                    match Self::try_write_brightness(&dev, &payload) {
                        Ok(()) => {
                            cache.preferred_feature_path = Some(path);
                            return Ok(());
                        }
                        Err(e) => last_err = e,
                    }
                }
            }

            Err(format!("Bloody SetFeature failed: {last_err}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_backlight_read_report() {
        let report = build_backlight_read_report();
        assert_eq!(report.len(), 72);
        let mut expected = [0u8; 72];
        expected[0] = 0x07;
        expected[1] = 0x11;
        expected[4] = 0x00;
        assert_eq!(report, expected);
    }

    #[test]
    fn golden_backlight_write_report_and_clamp() {
        for (input, expected_level) in [(0u8, 0u8), (1, 1), (2, 2), (3, 3), (9, 3)] {
            let report = build_backlight_write_report(input);
            assert_eq!(report.len(), 72);
            let mut expected = [0u8; 72];
            expected[0] = 0x07;
            expected[1] = 0x11;
            expected[4] = 0x80;
            expected[8] = expected_level;
            assert_eq!(report, expected, "mismatch for level {input}");
        }
    }

    #[test]
    fn vid_and_pid_detection_helpers() {
        assert!(is_bloody_vid(0x09DA));
        assert!(!is_bloody_vid(0x1D57));
        assert_eq!(format_pid_hex(0x7E36), "09DA:7E36");
        assert_eq!(format_pid_hex(0x000A), "09DA:000A");

        assert_eq!(known_model_name(0x7E36), Some("Bloody A7 / A70"));
        assert_eq!(known_model_name(0x1003), Some("Bloody A9 / A90"));
        assert_eq!(known_model_name(0xFEE3), Some("Bloody J95S"));
        assert_eq!(known_model_name(0xF633), Some("Bloody AL9 / AL90"));
        assert_eq!(known_model_name(0xFFFF), None);

        assert_eq!(
            format_model_name(0x7E36, Some("Generic USB")),
            "Bloody A7 / A70"
        );
        assert_eq!(
            format_model_name(0x9999, Some("  Bloody A80  ")),
            "Bloody A80"
        );
        assert_eq!(
            format_model_name(0x9999, Some("   ")),
            "A4Tech Bloody (0x9999)"
        );
        assert_eq!(format_model_name(0x9999, None), "A4Tech Bloody (0x9999)");
    }

    #[test]
    fn bloody_status_serde_defaults() {
        let status: BloodyStatus = serde_json::from_str("{}").unwrap();
        assert!(!status.connected);
        assert_eq!(status.model, "A4Tech Bloody");
        assert!(status.brightness.is_none());
    }

    #[test]
    fn brightness_response_rejects_zero_filled_and_invalid_headers() {
        // Zero-filled report must be rejected (never cached as a valid feature collection).
        let zeros = [0u8; REPORT_LEN];
        assert_eq!(parse_brightness_response(&zeros), None);

        // Pre-filled report ID with zero opcode must also be rejected.
        let mut only_rid = [0u8; REPORT_LEN];
        only_rid[0] = A4TECH_REPORT_ID;
        assert_eq!(parse_brightness_response(&only_rid), None);

        // Wrong opcode or out-of-range brightness level must be rejected.
        let mut bad_op = [0u8; REPORT_LEN];
        bad_op[0] = A4TECH_REPORT_ID;
        bad_op[1] = 0x22;
        assert_eq!(parse_brightness_response(&bad_op), None);

        let mut bad_level = [0u8; REPORT_LEN];
        bad_level[0] = A4TECH_REPORT_ID;
        bad_level[1] = BACKLIGHT_OPCODE;
        bad_level[8] = 4;
        assert_eq!(parse_brightness_response(&bad_level), None);

        // Short response must be rejected.
        assert_eq!(parse_brightness_response(&bad_level[..8]), None);

        // Valid response returns the brightness level.
        let mut valid = [0u8; REPORT_LEN];
        valid[0] = A4TECH_REPORT_ID;
        valid[1] = BACKLIGHT_OPCODE;
        valid[8] = 2;
        assert_eq!(parse_brightness_response(&valid), Some(2));
    }
}
