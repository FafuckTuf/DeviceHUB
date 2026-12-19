use hidapi::HidApi;
use serde::{Deserialize, Serialize};

pub const BLOODY_VID: u16 = 0x09DA;

const A4TECH_REPORT_ID: u8 = 0x07;
const BACKLIGHT_OPCODE: u8 = 0x11;
const BACKLIGHT_WRITE: u8 = 0x80;
const BACKLIGHT_READ: u8 = 0x00;
const REPORT_LEN: usize = 72;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BloodyStatus {
    pub connected: bool,
    pub model: String,
    pub pid_hex: String,
    pub brightness: Option<u8>, // 0..=3
}

fn known_model_name(pid: u16) -> Option<&'static str> {
    match pid {
        0x7E36 => Some("Bloody A7"),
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

/// Native USB HID controller for A4Tech Bloody mice (`VID 0x09DA` — A80, A70, A90, A60, V-series, R-series, AL9, J95S, etc.).
/// Communicates using 72-byte Feature Report `0x07` (`BACKLIGHT_OPCODE = 0x11`).
pub struct BloodyController;

impl BloodyController {
    pub fn new() -> Self {
        Self
    }

    pub fn is_connected(&self) -> bool {
        let Ok(api) = HidApi::new() else {
            return false;
        };
        let found = api.device_list().any(|d| d.vendor_id() == BLOODY_VID);
        found
    }

    pub fn read_status(&self) -> BloodyStatus {
        let Ok(api) = HidApi::new() else {
            return BloodyStatus {
                connected: false,
                model: "A4Tech Bloody".into(),
                pid_hex: String::new(),
                brightness: None,
            };
        };

        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == BLOODY_VID)
            .collect();

        if candidates.is_empty() {
            return BloodyStatus {
                connected: false,
                model: "A4Tech Bloody".into(),
                pid_hex: String::new(),
                brightness: None,
            };
        }

        // Prioritize vendor-defined usage pages (>= 0xFF00) on interface 2
        candidates.sort_by_key(|d| {
            let pid_score = if known_model_name(d.product_id()).is_some() { 0 } else { 1 };
            let usage_score = if d.usage_page() >= 0xFF00 { 0 } else { 1 };
            let iface_score = if d.interface_number() == 2 { 0 } else { 1 };
            (pid_score, usage_score, iface_score)
        });

        let first = candidates[0];
        let pid = first.product_id();
        let usb_name = first
            .product_string()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let model = known_model_name(pid)
            .map(String::from)
            .or(usb_name)
            .unwrap_or_else(|| format!("A4Tech Bloody (0x{pid:04X})"));

        // Try reading current backlight brightness across vendor collections
        let mut brightness = None;
        let mut req = [0u8; REPORT_LEN];
        req[0] = A4TECH_REPORT_ID;
        req[1] = BACKLIGHT_OPCODE;
        req[4] = BACKLIGHT_READ;

        for info in candidates {
            if let Ok(dev) = info.open_device(&api) {
                if dev.send_feature_report(&req).is_ok() {
                    let mut resp = [0u8; REPORT_LEN];
                    resp[0] = A4TECH_REPORT_ID;
                    if dev.get_feature_report(&mut resp).is_ok() && resp[8] <= 3 {
                        brightness = Some(resp[8]);
                        break;
                    }
                }
            }
        }

        BloodyStatus {
            connected: true,
            model,
            pid_hex: format!("09DA:{pid:04X}"),
            brightness,
        }
    }

    /// Sets A4Tech Bloody mouse backlight brightness (`0` = Off, `1` = Low, `2` = Medium, `3` = High).
    pub fn set_brightness(&self, level: u8) -> Result<(), String> {
        let clamped = level.min(3);
        let api = HidApi::new().map_err(|e| format!("HID API init failed: {e}"))?;
        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == BLOODY_VID)
            .collect();

        if candidates.is_empty() {
            return Err("A4Tech Bloody mouse not detected (VID 0x09DA)".into());
        }

        candidates.sort_by_key(|d| {
            let pid_score = if known_model_name(d.product_id()).is_some() { 0 } else { 1 };
            let usage_score = if d.usage_page() >= 0xFF00 { 0 } else { 1 };
            let iface_score = if d.interface_number() == 2 { 0 } else { 1 };
            (pid_score, usage_score, iface_score)
        });

        let mut payload = [0u8; REPORT_LEN];
        payload[0] = A4TECH_REPORT_ID;
        payload[1] = BACKLIGHT_OPCODE;
        payload[4] = BACKLIGHT_WRITE;
        payload[8] = clamped;

        let mut last_err = String::from("No HID collection accepted Bloody Feature Report 0x07");
        for info in candidates {
            if let Ok(dev) = info.open_device(&api) {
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
            }
        }

        Err(format!("Bloody SetFeature failed: {last_err}"))
    }
}
