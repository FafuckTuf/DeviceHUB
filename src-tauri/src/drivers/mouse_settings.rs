//! Universal multi-vendor native mouse DPI & polling rate settings registry.
//!
//! Protocol bytes, framing, checksums, and lookup tables are taken verbatim from
//! verified open-source implementations:
//! - `OpenMouse-Project/mouse-protocol` (Bloody, ASUS ROG, CompX Report-8 / Pulsar / VGN / Hator)
//! - `libratbag` (Logitech HID++ 2.0 `0x2201` / `0x8060`, ASUS ROG settings layout)
//! - `OpenRazer` / `OpenRGB` (Razer 91-byte XOR-CRC DPI & polling commands)
//! - `flozz/rivalcfg` (SteelSeries Rival 3, Aerox 3, Rival 110, Rival 310, Sensei Ten, Prime)

use crate::backends::bloody::{self, BloodyController, BloodyStatus};
use crate::drivers::razer::{
    self, create_report as razer_create_report, finalize_report as razer_finalize_report,
    RAZER_REPORT_LEN, RAZER_VID,
};
use crate::drivers::with_shared_hid_api;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::CString;
use std::thread;
use std::time::Duration;

const HID_READ_TIMEOUT_MS: i32 = 150;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ConfigurableMouseDevice {
    pub id: String,
    pub driver_id: String,
    pub brand: String,
    pub model_name: String,
    pub vid_pid: String,
    pub transport: String,
    pub supports_dpi: bool,
    pub supports_dpi_stages: bool,
    pub max_dpi_stages: u8,
    pub dpi_min: u16,
    pub dpi_max: u16,
    pub dpi_step: u16,
    pub current_dpi: Option<u16>,
    pub active_stage: Option<u8>,
    pub dpi_stages: Vec<u16>,
    pub supports_polling_rate: bool,
    pub polling_rate_hz: Option<u16>,
    pub supported_polling_rates: Vec<u16>,
    pub supports_backlight: bool,
    pub backlight_level: Option<u8>,
    pub settings_read_live: bool,
}

impl Default for ConfigurableMouseDevice {
    fn default() -> Self {
        Self {
            id: String::new(),
            driver_id: String::new(),
            brand: String::new(),
            model_name: String::new(),
            vid_pid: String::new(),
            transport: "USB".into(),
            supports_dpi: true,
            supports_dpi_stages: false,
            max_dpi_stages: 1,
            dpi_min: 100,
            dpi_max: 16000,
            dpi_step: 50,
            current_dpi: None,
            active_stage: None,
            dpi_stages: Vec::new(),
            supports_polling_rate: true,
            polling_rate_hz: None,
            supported_polling_rates: vec![125, 250, 500, 1000],
            supports_backlight: false,
            backlight_level: None,
            settings_read_live: false,
        }
    }
}

/// Derives a physical-device deduplication key across multi-collection HID endpoints.
fn physical_device_key(vid: u16, pid: u16, serial_number: Option<&str>, path: &str) -> String {
    if let Some(serial) = serial_number.map(str::trim).filter(|s| !s.is_empty()) {
        return format!("{vid:04X}:{pid:04X}:serial:{serial}");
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
    format!("{vid:04X}:{pid:04X}:path:{base}")
}

fn open_path(api: &HidApi, path: &str, label: &str) -> Result<HidDevice, String> {
    let c_path = CString::new(path).map_err(|e| format!("Invalid HID path for {label}: {e}"))?;
    api.open_path(&c_path)
        .map_err(|e| format!("Failed to open {label}: {e}"))
}

// ============================================================================
// 1. A4Tech Bloody (VID 0x09DA)
// ============================================================================

pub const BLOODY_DRIVER_ID: &str = "bloody";

fn bloody_status_to_device(status: BloodyStatus) -> ConfigurableMouseDevice {
    ConfigurableMouseDevice {
        id: format!("bloody:{}", status.pid_hex),
        driver_id: BLOODY_DRIVER_ID.into(),
        brand: "A4Tech Bloody".into(),
        model_name: status.model,
        vid_pid: status.pid_hex,
        transport: "USB".into(),
        supports_dpi: true,
        supports_dpi_stages: true,
        max_dpi_stages: 5,
        dpi_min: status.dpi_min,
        dpi_max: status.dpi_max,
        dpi_step: status.dpi_step,
        current_dpi: status.current_dpi,
        active_stage: status.active_stage,
        dpi_stages: status.dpi_stages,
        supports_polling_rate: true,
        polling_rate_hz: status.polling_rate_hz,
        supported_polling_rates: status.supported_polling_rates,
        supports_backlight: true,
        backlight_level: status.brightness,
        settings_read_live: status.settings_read_live,
    }
}

fn detect_bloody_device() -> Option<ConfigurableMouseDevice> {
    let status = BloodyController::new().read_status();
    status.connected.then(|| bloody_status_to_device(status))
}

fn apply_bloody_dpi_for_registry(
    dpi: u16,
    stages: Option<Vec<u16>>,
    active_stage: Option<u8>,
) -> Result<ConfigurableMouseDevice, String> {
    let ctrl = BloodyController::new();
    let cur = ctrl.read_status();
    if !cur.connected {
        return Err("A4Tech Bloody mouse not detected (VID 0x09DA)".into());
    }
    let stage_list = match stages {
        Some(s) if !s.is_empty() => s,
        _ => {
            if cur.dpi_stages.is_empty() {
                vec![bloody::quantize_bloody_dpi(dpi)]
            } else {
                let mut updated = cur.dpi_stages.clone();
                let idx = usize::from(active_stage.or(cur.active_stage).unwrap_or(0))
                    .min(updated.len() - 1);
                updated[idx] = bloody::quantize_bloody_dpi(dpi);
                updated
            }
        }
    };
    let active = active_stage.or(cur.active_stage).unwrap_or(0);
    let updated = ctrl.apply_dpi(&stage_list, active, None)?;
    Ok(bloody_status_to_device(updated))
}

// ============================================================================
// 2. Logitech G & MX HID++ 2.0 (VID 0x046D)
// ============================================================================

pub const LOGITECH_HIDPP_DRIVER_ID: &str = "logitech_hidpp20";
const LOGITECH_VID: u16 = 0x046D;
const HIDPP_REPORT_SHORT: u8 = 0x10;
const HIDPP_REPORT_LONG: u8 = 0x11;
const HIDPP_SW_ID: u8 = 0x0A;
const HIDPP_PAGE_ROOT: u8 = 0x00;
const HIDPP_PAGE_ADJUSTABLE_DPI: u16 = 0x2201;
const HIDPP_PAGE_ADJUSTABLE_REPORT_RATE: u16 = 0x8060;

const LOGITECH_HEADSET_PIDS: &[u16] = &[0x0A5C, 0x0A89, 0x0A5B, 0x0A87, 0x0AB5, 0x0AFE, 0x0B1F];
const LOGITECH_RECEIVER_PIDS: &[u16] = &[0xC52B, 0xC539, 0xC53F, 0xC545, 0xC547, 0xC548];

pub fn is_logitech_receiver_pid(pid: u16) -> bool {
    LOGITECH_RECEIVER_PIDS.contains(&pid)
}

pub fn hidpp20_build_short(dev_idx: u8, feature_idx: u8, func: u8, params: [u8; 3]) -> [u8; 7] {
    [
        HIDPP_REPORT_SHORT,
        dev_idx,
        feature_idx,
        (func & 0xF0) | HIDPP_SW_ID,
        params[0],
        params[1],
        params[2],
    ]
}

pub fn hidpp20_build_long(dev_idx: u8, feature_idx: u8, func: u8, params: &[u8]) -> [u8; 20] {
    let mut buf = [0u8; 20];
    buf[0] = HIDPP_REPORT_LONG;
    buf[1] = dev_idx;
    buf[2] = feature_idx;
    buf[3] = (func & 0xF0) | HIDPP_SW_ID;
    let len = params.len().min(16);
    buf[4..4 + len].copy_from_slice(&params[..len]);
    buf
}

pub fn hidpp20_parse_response(
    resp: &[u8],
    dev_idx: u8,
    feature_idx: u8,
    func: u8,
) -> Option<&[u8]> {
    if resp.len() < 7 || (resp[0] != HIDPP_REPORT_SHORT && resp[0] != HIDPP_REPORT_LONG) {
        return None;
    }
    if resp[1] != dev_idx || resp[2] != feature_idx || resp[3] != ((func & 0xF0) | HIDPP_SW_ID) {
        return None;
    }
    Some(&resp[4..])
}

/// Parses `0x2201` Get Sensor DPI List response params into `(dpi_min, dpi_max, dpi_step)`.
pub fn hidpp20_parse_dpi_list(params: &[u8]) -> (u16, u16, u16) {
    if params.len() < 3 {
        return (100, 25600, 50);
    }
    let mut min_dpi = u16::MAX;
    let mut max_dpi = 0u16;
    let mut step = 50u16;

    for chunk in params[1..].as_chunks::<2>().0 {
        let val = u16::from_be_bytes([chunk[0], chunk[1]]);
        if val == 0 {
            break;
        }
        if val > 0xE000 {
            step = (val - 0xE000).max(1);
        } else {
            min_dpi = min_dpi.min(val);
            max_dpi = max_dpi.max(val);
        }
    }

    if min_dpi == u16::MAX || max_dpi == 0 || min_dpi > max_dpi {
        (100, 25600, step)
    } else {
        (min_dpi, max_dpi, step)
    }
}

pub fn hidpp20_parse_current_dpi(params: &[u8]) -> Option<u16> {
    if params.len() < 3 {
        return None;
    }
    let dpi = u16::from_be_bytes([params[1], params[2]]);
    (dpi > 0).then_some(dpi)
}

pub fn hidpp20_parse_report_rate_list(bitflags_ms: u8) -> Vec<u16> {
    let mut rates = Vec::new();
    for i in 0..8u8 {
        if (bitflags_ms & (1 << i)) != 0 {
            let ms = u16::from(i) + 1;
            if matches!(ms, 1 | 2 | 4 | 8) {
                rates.push(1000 / ms);
            }
        }
    }
    rates.sort_unstable();
    rates.dedup();
    if rates.is_empty() {
        vec![125, 250, 500, 1000]
    } else {
        rates
    }
}

pub fn hidpp20_parse_report_rate(rate_ms: u8) -> Option<u16> {
    if rate_ms == 0 {
        return None;
    }
    let ms = u16::from(rate_ms);
    (1000 % ms == 0).then_some(1000 / ms)
}

pub fn hidpp20_encode_set_report_rate(hz: u16) -> Result<u8, String> {
    match hz {
        125 | 250 | 500 | 1000 => Ok((1000 / hz) as u8),
        _ => Err(format!(
            "Unsupported Logitech HID++ polling rate {hz} Hz (expected 125, 250, 500, or 1000)"
        )),
    }
}

fn logitech_collection_rank(info: &DeviceInfo) -> Option<u8> {
    let pid = info.product_id();
    if info.vendor_id() != LOGITECH_VID || LOGITECH_HEADSET_PIDS.contains(&pid) {
        return None;
    }
    match (info.usage_page(), info.usage()) {
        (0xFF00, 0x0002) => Some(0), // Standard HID++ Long
        (0xFF43, 0x0202) => Some(1), // Vendor HID++ Long
        (0xFF00, 0x0001) => Some(2), // Standard HID++ Short
        (0xFF00, _) => Some(3),
        (0xFF43, u) if u != 0x0201 => Some(4),
        _ => None,
    }
}

fn logitech_prefer_long(info: &DeviceInfo) -> bool {
    matches!(
        (info.usage_page(), info.usage()),
        (0xFF00, 0x0002) | (0xFF43, 0x0202) | (0xFF43, _)
    )
}

fn hidpp_transact(
    dev: &HidDevice,
    prefer_long: bool,
    dev_idx: u8,
    feature_idx: u8,
    func: u8,
    params: [u8; 3],
    timeout_ms: i32,
) -> Option<[u8; 20]> {
    let write_ok = if prefer_long {
        let pkt = hidpp20_build_long(dev_idx, feature_idx, func, &params);
        dev.write(&pkt).is_ok() || {
            let short = hidpp20_build_short(dev_idx, feature_idx, func, params);
            dev.write(&short).is_ok()
        }
    } else {
        let short = hidpp20_build_short(dev_idx, feature_idx, func, params);
        dev.write(&short).is_ok() || {
            let pkt = hidpp20_build_long(dev_idx, feature_idx, func, &params);
            dev.write(&pkt).is_ok()
        }
    };
    if !write_ok {
        return None;
    }

    let mut resp = [0u8; 20];
    for _ in 0..4 {
        match dev.read_timeout(&mut resp, timeout_ms) {
            Ok(n) if n >= 7 => {
                if hidpp20_parse_response(&resp[..n], dev_idx, feature_idx, func).is_some() {
                    return Some(resp);
                }
                // Stop immediately on explicit HID++ 1.0/2.0 error for this device index
                if (resp[0] == HIDPP_REPORT_SHORT || resp[0] == HIDPP_REPORT_LONG)
                    && resp[1] == dev_idx
                    && (resp[2] == 0x8F || resp[2] == 0xFF)
                {
                    return None;
                }
            }
            Ok(0) | Err(_) => break,
            _ => {}
        }
    }
    None
}

fn hidpp_get_feature_index(
    dev: &HidDevice,
    prefer_long: bool,
    dev_idx: u8,
    feature_id: u16,
    timeout_ms: i32,
) -> Option<u8> {
    let [hi, lo] = feature_id.to_be_bytes();
    let resp = hidpp_transact(
        dev,
        prefer_long,
        dev_idx,
        HIDPP_PAGE_ROOT,
        0x00,
        [hi, lo, 0x00],
        timeout_ms,
    )?;
    (resp[4] != 0).then_some(resp[4])
}

fn logitech_known_model_name(pid: u16) -> Option<&'static str> {
    match pid {
        0xC084 => Some("Logitech G203 Prodigy"),
        0xC092 | 0xC09D => Some("Logitech G203 Lightsync"),
        0xC080 => Some("Logitech G303 Daedalus Apex"),
        0xC083 => Some("Logitech G403 Prodigy"),
        0xC08F => Some("Logitech G403 HERO"),
        0xC082 => Some("Logitech G403 Lightspeed"),
        0xC332 => Some("Logitech G502 Proteus Spectrum"),
        0xC08B => Some("Logitech G502 HERO"),
        0xC08D => Some("Logitech G502 Lightspeed"),
        0xC095 => Some("Logitech G502 X Plus"),
        0xC099 => Some("Logitech G502 X"),
        0xC085 => Some("Logitech G Pro"),
        0xC08C => Some("Logitech G Pro HERO"),
        0xC088 => Some("Logitech G Pro Wireless"),
        0xC094 => Some("Logitech G Pro X Superlight"),
        0xC087 => Some("Logitech G703 Lightspeed"),
        0xC090 => Some("Logitech G703 HERO"),
        0xC081 => Some("Logitech G900 Chaos Spectrum"),
        0xC086 => Some("Logitech G903 Lightspeed"),
        0xC091 => Some("Logitech G903 HERO"),
        0xB034 => Some("Logitech MX Master 3S"),
        0x4082 => Some("Logitech MX Master 3"),
        _ => None,
    }
}

fn query_logitech_slot(
    dev: &HidDevice,
    prefer_long: bool,
    info: &DeviceInfo,
    dev_idx: u8,
    timeout_ms: i32,
) -> Option<ConfigurableMouseDevice> {
    let dpi_feat = hidpp_get_feature_index(
        dev,
        prefer_long,
        dev_idx,
        HIDPP_PAGE_ADJUSTABLE_DPI,
        timeout_ms,
    );
    let rate_feat = hidpp_get_feature_index(
        dev,
        prefer_long,
        dev_idx,
        HIDPP_PAGE_ADJUSTABLE_REPORT_RATE,
        timeout_ms,
    );
    if dpi_feat.is_none() && rate_feat.is_none() {
        return None;
    }

    let mut dpi_min = 100u16;
    let mut dpi_max = 25600u16;
    let mut dpi_step = 50u16;
    let mut current_dpi = None;
    let mut settings_read_live = false;

    if let Some(feat) = dpi_feat {
        let _count_resp =
            hidpp_transact(dev, prefer_long, dev_idx, feat, 0x00, [0, 0, 0], timeout_ms);
        if let Some(list_resp) =
            hidpp_transact(dev, prefer_long, dev_idx, feat, 0x10, [0, 0, 0], timeout_ms)
        {
            if let Some(params) = hidpp20_parse_response(&list_resp, dev_idx, feat, 0x10) {
                (dpi_min, dpi_max, dpi_step) = hidpp20_parse_dpi_list(params);
                settings_read_live = true;
            }
        }
        if let Some(dpi_resp) =
            hidpp_transact(dev, prefer_long, dev_idx, feat, 0x20, [0, 0, 0], timeout_ms)
        {
            if let Some(params) = hidpp20_parse_response(&dpi_resp, dev_idx, feat, 0x20) {
                current_dpi = hidpp20_parse_current_dpi(params);
                if current_dpi.is_some() {
                    settings_read_live = true;
                }
            }
        }
    }

    let mut supported_polling_rates = vec![125, 250, 500, 1000];
    let mut polling_rate_hz = None;
    if let Some(feat) = rate_feat {
        if let Some(list_resp) =
            hidpp_transact(dev, prefer_long, dev_idx, feat, 0x00, [0, 0, 0], timeout_ms)
        {
            if let Some(params) = hidpp20_parse_response(&list_resp, dev_idx, feat, 0x00) {
                supported_polling_rates = hidpp20_parse_report_rate_list(params[0]);
                settings_read_live = true;
            }
        }
        if let Some(rate_resp) =
            hidpp_transact(dev, prefer_long, dev_idx, feat, 0x10, [0, 0, 0], timeout_ms)
        {
            if let Some(params) = hidpp20_parse_response(&rate_resp, dev_idx, feat, 0x10) {
                polling_rate_hz = hidpp20_parse_report_rate(params[0]);
                if polling_rate_hz.is_some() {
                    settings_read_live = true;
                }
            }
        }
    }

    let pid = info.product_id();
    let hid_path = info.path().to_string_lossy().into_owned();
    let usb_name = info
        .product_string()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let model_name = logitech_known_model_name(pid)
        .map(String::from)
        .or(usb_name)
        .unwrap_or_else(|| format!("Logitech HID++ Mouse (0x{pid:04X})"));
    let transport = if dev_idx == 0xFF && !is_logitech_receiver_pid(pid) {
        "USB / Bluetooth"
    } else {
        "2.4GHz Receiver"
    };

    Some(ConfigurableMouseDevice {
        id: format!("{LOGITECH_HIDPP_DRIVER_ID}:{pid:04X}:{dev_idx:02X}:{hid_path}"),
        driver_id: LOGITECH_HIDPP_DRIVER_ID.into(),
        brand: "Logitech".into(),
        model_name,
        vid_pid: format!("{LOGITECH_VID:04X}:{pid:04X}"),
        transport: transport.into(),
        supports_dpi: dpi_feat.is_some(),
        supports_dpi_stages: false,
        max_dpi_stages: 1,
        dpi_min,
        dpi_max,
        dpi_step,
        current_dpi,
        active_stage: None,
        dpi_stages: current_dpi.into_iter().collect(),
        supports_polling_rate: rate_feat.is_some(),
        polling_rate_hz,
        supported_polling_rates,
        supports_backlight: false,
        backlight_level: None,
        settings_read_live,
    })
}

fn detect_logitech_mice(api: &HidApi) -> Vec<ConfigurableMouseDevice> {
    let mut candidates: Vec<(&DeviceInfo, u8)> = api
        .device_list()
        .filter_map(|info| logitech_collection_rank(info).map(|rank| (info, rank)))
        .collect();
    candidates.sort_by_key(|(info, rank)| (*rank, info.interface_number()));

    let mut seen_phys = HashSet::new();
    let mut out = Vec::new();
    for (info, _) in candidates {
        let pid = info.product_id();
        let path_str = info.path().to_string_lossy().into_owned();
        let phys_key = physical_device_key(LOGITECH_VID, pid, info.serial_number(), &path_str);
        if seen_phys.contains(&phys_key) {
            continue;
        }
        let Ok(dev) = api.open_path(info.path()) else {
            continue;
        };
        let prefer_long = logitech_prefer_long(info);
        let mut found_any = false;

        if let Some(m) = query_logitech_slot(&dev, prefer_long, info, 0xFF, HID_READ_TIMEOUT_MS) {
            out.push(m);
            found_any = true;
        } else if is_logitech_receiver_pid(pid) {
            for dev_idx in 0x01..=0x06u8 {
                if let Some(m) = query_logitech_slot(&dev, prefer_long, info, dev_idx, 75) {
                    out.push(m);
                    found_any = true;
                }
            }
        }

        if found_any {
            seen_phys.insert(phys_key);
        }
    }
    out
}

fn parse_logitech_device_id(device_id: &str) -> Result<(u16, u8, String), String> {
    let rest = device_id
        .strip_prefix(&format!("{LOGITECH_HIDPP_DRIVER_ID}:"))
        .ok_or_else(|| format!("Invalid Logitech device id: {device_id}"))?;
    let mut parts = rest.splitn(3, ':');
    let pid_str = parts.next().ok_or("Missing Logitech PID in device id")?;
    let idx_str = parts
        .next()
        .ok_or("Missing Logitech dev_idx in device id")?;
    let path = parts.next().ok_or("Missing Logitech path in device id")?;
    let pid = u16::from_str_radix(pid_str, 16)
        .map_err(|_| format!("Invalid Logitech PID in id: {pid_str}"))?;
    let dev_idx = u8::from_str_radix(idx_str, 16)
        .map_err(|_| format!("Invalid Logitech dev_idx in id: {idx_str}"))?;
    Ok((pid, dev_idx, path.to_string()))
}

fn apply_logitech_dpi(
    api: &HidApi,
    device_id: &str,
    dpi: u16,
) -> Result<ConfigurableMouseDevice, String> {
    let (pid, dev_idx, path) = parse_logitech_device_id(device_id)?;
    let info = api
        .device_list()
        .find(|d| d.path().to_string_lossy() == path)
        .ok_or_else(|| format!("Logitech device {pid:04X} not found"))?;
    let prefer_long = logitech_prefer_long(info);
    let dev = open_path(api, &path, "Logitech HID++ mouse")?;
    let feat = hidpp_get_feature_index(
        &dev,
        prefer_long,
        dev_idx,
        HIDPP_PAGE_ADJUSTABLE_DPI,
        HID_READ_TIMEOUT_MS,
    )
    .ok_or_else(|| "Logitech device does not expose Adjustable DPI (0x2201)".to_string())?;

    let (dpi_min, dpi_max, _) = if let Some(list_resp) = hidpp_transact(
        &dev,
        prefer_long,
        dev_idx,
        feat,
        0x10,
        [0, 0, 0],
        HID_READ_TIMEOUT_MS,
    ) {
        hidpp20_parse_response(&list_resp, dev_idx, feat, 0x10)
            .map(hidpp20_parse_dpi_list)
            .unwrap_or((100, 25600, 50))
    } else {
        (100, 25600, 50)
    };
    if dpi < dpi_min || dpi > dpi_max {
        return Err(format!(
            "DPI {dpi} out of supported range ({dpi_min}..={dpi_max})"
        ));
    }

    let [hi, lo] = dpi.to_be_bytes();
    hidpp_transact(
        &dev,
        prefer_long,
        dev_idx,
        feat,
        0x30,
        [0x00, hi, lo],
        HID_READ_TIMEOUT_MS,
    )
    .ok_or_else(|| "Logitech HID++ Set Sensor DPI timed out".to_string())?;

    query_logitech_slot(&dev, prefer_long, info, dev_idx, HID_READ_TIMEOUT_MS)
        .ok_or_else(|| "Failed to read back Logitech mouse state".into())
}

fn apply_logitech_polling(
    api: &HidApi,
    device_id: &str,
    hz: u16,
) -> Result<ConfigurableMouseDevice, String> {
    let rate_ms = hidpp20_encode_set_report_rate(hz)?;
    let (pid, dev_idx, path) = parse_logitech_device_id(device_id)?;
    let info = api
        .device_list()
        .find(|d| d.path().to_string_lossy() == path)
        .ok_or_else(|| format!("Logitech device {pid:04X} not found"))?;
    let prefer_long = logitech_prefer_long(info);
    let dev = open_path(api, &path, "Logitech HID++ mouse")?;
    let feat = hidpp_get_feature_index(
        &dev,
        prefer_long,
        dev_idx,
        HIDPP_PAGE_ADJUSTABLE_REPORT_RATE,
        HID_READ_TIMEOUT_MS,
    )
    .ok_or_else(|| "Logitech device does not expose Report Rate (0x8060)".to_string())?;

    hidpp_transact(
        &dev,
        prefer_long,
        dev_idx,
        feat,
        0x20,
        [rate_ms, 0x00, 0x00],
        HID_READ_TIMEOUT_MS,
    )
    .ok_or_else(|| "Logitech HID++ Set Report Rate timed out".to_string())?;

    query_logitech_slot(&dev, prefer_long, info, dev_idx, HID_READ_TIMEOUT_MS)
        .ok_or_else(|| "Failed to read back Logitech mouse state".into())
}

// ============================================================================
// 3. Razer HID (VID 0x1532)
// ============================================================================

pub const RAZER_SETTINGS_DRIVER_ID: &str = "razer_hid";
const RAZER_VARSTORE: u8 = 0x01;
const RAZER_STATUS_SUCCESS: u8 = 0x02;
const RAZER_SETTLE_DELAY: Duration = Duration::from_millis(25);

const RAZER_8K_PIDS: &[u16] = &[
    0x0091, // Viper 8KHz
    0x00A5, // Viper V2 Pro (Wired)
    0x00A6, // Viper V2 Pro (Wireless)
    0x00B2, // DeathAdder V3
    0x00B6, // DeathAdder V3 Pro (Wired)
    0x00B7, // DeathAdder V3 Pro (Wireless)
    0x00B8, // Viper V3 HyperSpeed
    0x00C0, // Viper V3 Pro (Wired)
    0x00C1, // Viper V3 Pro (Wireless)
    0x00AA, // Basilisk V3 Pro (Wired)
    0x00AB, // Basilisk V3 Pro (Wireless)
    0x00CB, // Basilisk V3 35K
];

struct RazerMouseMeta {
    name: &'static str,
    tx_id: u8,
    extended_8k: bool,
    max_dpi: u16,
    wireless: bool,
}

fn lookup_razer_mouse_meta(pid: u16) -> Option<RazerMouseMeta> {
    let extended_8k = RAZER_8K_PIDS.contains(&pid);
    if let Some(spec) = razer::lookup_mouse_spec(pid) {
        return Some(RazerMouseMeta {
            name: spec.name,
            tx_id: spec.transaction_id,
            extended_8k,
            max_dpi: if pid == 0x00CB { 35000 } else { 30000 },
            wireless: spec.name.contains("Wireless"),
        });
    }
    let (name, wireless, max_dpi) = match pid {
        0x00A5 => ("Razer Viper V2 Pro (Wired)", false, 30000),
        0x00A6 => ("Razer Viper V2 Pro (Wireless)", true, 30000),
        0x00B2 => ("Razer DeathAdder V3", false, 30000),
        0x00B6 => ("Razer DeathAdder V3 Pro (Wired)", false, 30000),
        0x00B7 => ("Razer DeathAdder V3 Pro (Wireless)", true, 30000),
        0x00B8 => ("Razer Viper V3 HyperSpeed", true, 30000),
        0x00C0 => ("Razer Viper V3 Pro (Wired)", false, 35000),
        0x00C1 => ("Razer Viper V3 Pro (Wireless)", true, 35000),
        _ => return None,
    };
    Some(RazerMouseMeta {
        name,
        tx_id: 0x1F,
        extended_8k,
        max_dpi,
        wireless,
    })
}

pub fn razer_build_get_dpi_report(tx_id: u8) -> [u8; RAZER_REPORT_LEN] {
    let mut r = razer_create_report(tx_id, 0x04, 0x85, 0x07);
    r[9] = RAZER_VARSTORE;
    razer_finalize_report(r)
}

pub fn razer_parse_get_dpi_response(resp: &[u8]) -> Option<u16> {
    if resp.len() < RAZER_REPORT_LEN
        || resp[1] != RAZER_STATUS_SUCCESS
        || resp[7] != 0x04
        || resp[8] != 0x85
    {
        return None;
    }
    let dpi = u16::from_be_bytes([resp[10], resp[11]]);
    (dpi > 0).then_some(dpi)
}

pub fn razer_build_set_dpi_report(tx_id: u8, dpi: u16) -> [u8; RAZER_REPORT_LEN] {
    let [hi, lo] = dpi.to_be_bytes();
    let mut r = razer_create_report(tx_id, 0x04, 0x05, 0x07);
    r[9] = RAZER_VARSTORE;
    r[10] = hi;
    r[11] = lo;
    r[12] = hi;
    r[13] = lo;
    razer_finalize_report(r)
}

pub fn razer_build_set_dpi_stages_report(
    tx_id: u8,
    stages: &[u16],
    active_stage: u8,
) -> Result<[u8; RAZER_REPORT_LEN], String> {
    if stages.is_empty() {
        return Err("Razer DPI stages must contain at least 1 stage".into());
    }
    let count = stages.len().min(5);
    let active_1based = (usize::from(active_stage).min(count - 1) + 1) as u8;
    let mut r = razer_create_report(tx_id, 0x04, 0x06, 0x26);
    r[9] = RAZER_VARSTORE;
    r[10] = active_1based;
    r[11] = count as u8;
    for (i, &dpi) in stages.iter().take(5).enumerate() {
        let [hi, lo] = dpi.to_be_bytes();
        let off = 9 + 3 + i * 7;
        r[off] = i as u8;
        r[off + 1] = hi;
        r[off + 2] = lo;
        r[off + 3] = hi;
        r[off + 4] = lo;
    }
    Ok(razer_finalize_report(r))
}

pub fn razer_build_get_polling_legacy_report(tx_id: u8) -> [u8; RAZER_REPORT_LEN] {
    let r = razer_create_report(tx_id, 0x00, 0x85, 0x01);
    razer_finalize_report(r)
}

pub fn razer_parse_get_polling_legacy_response(resp: &[u8]) -> Option<u16> {
    if resp.len() < RAZER_REPORT_LEN
        || resp[1] != RAZER_STATUS_SUCCESS
        || resp[7] != 0x00
        || resp[8] != 0x85
    {
        return None;
    }
    match resp[9] {
        1 => Some(1000),
        2 => Some(500),
        8 => Some(125),
        _ => None,
    }
}

pub fn razer_build_set_polling_legacy_report(
    tx_id: u8,
    hz: u16,
) -> Result<[u8; RAZER_REPORT_LEN], String> {
    let code = match hz {
        1000 => 1u8,
        500 => 2u8,
        125 => 8u8,
        _ => {
            return Err(format!(
                "Unsupported Razer legacy polling rate {hz} Hz (expected 125, 500, or 1000)"
            ))
        }
    };
    let mut r = razer_create_report(tx_id, 0x00, 0x05, 0x01);
    r[9] = code;
    Ok(razer_finalize_report(r))
}

pub fn razer_build_get_polling_ext_report(tx_id: u8) -> [u8; RAZER_REPORT_LEN] {
    let r = razer_create_report(tx_id, 0x00, 0xC0, 0x02);
    razer_finalize_report(r)
}

pub fn razer_parse_get_polling_ext_response(resp: &[u8]) -> Option<u16> {
    if resp.len() < RAZER_REPORT_LEN
        || resp[1] != RAZER_STATUS_SUCCESS
        || resp[7] != 0x00
        || resp[8] != 0xC0
    {
        return None;
    }
    match resp[10] {
        1 => Some(8000),
        2 => Some(4000),
        4 => Some(2000),
        8 => Some(1000),
        16 => Some(500),
        64 => Some(125),
        _ => None,
    }
}

pub fn razer_build_set_polling_ext_report(
    tx_id: u8,
    hz: u16,
) -> Result<[u8; RAZER_REPORT_LEN], String> {
    let code = match hz {
        8000 => 1u8,
        4000 => 2u8,
        2000 => 4u8,
        1000 => 8u8,
        500 => 16u8,
        125 => 64u8,
        _ => {
            return Err(format!(
                "Unsupported Razer 8K polling rate {hz} Hz (expected 125, 500, 1000, 2000, 4000, or 8000)"
            ))
        }
    };
    let mut r = razer_create_report(tx_id, 0x00, 0x40, 0x02);
    r[9] = 0x00;
    r[10] = code;
    Ok(razer_finalize_report(r))
}

fn razer_transact(
    dev: &HidDevice,
    req: &[u8; RAZER_REPORT_LEN],
) -> Result<[u8; RAZER_REPORT_LEN], String> {
    dev.send_feature_report(req)
        .map_err(|e| format!("Razer send_feature_report failed: {e}"))?;
    thread::sleep(RAZER_SETTLE_DELAY);
    let mut resp = [0u8; RAZER_REPORT_LEN];
    resp[0] = 0x00;
    let n = dev
        .get_feature_report(&mut resp)
        .map_err(|e| format!("Razer get_feature_report failed: {e}"))?;
    if n < RAZER_REPORT_LEN {
        return Err(format!("Razer short response ({n} bytes)"));
    }
    Ok(resp)
}

fn query_razer_mouse(
    dev: &HidDevice,
    pid: u16,
    path: String,
    meta: &RazerMouseMeta,
) -> ConfigurableMouseDevice {
    let mut current_dpi = None;
    let mut polling_rate_hz = None;
    let mut settings_read_live = false;

    if let Ok(resp) = razer_transact(dev, &razer_build_get_dpi_report(meta.tx_id)) {
        if let Some(dpi) = razer_parse_get_dpi_response(&resp) {
            current_dpi = Some(dpi);
            settings_read_live = true;
        }
    }

    if meta.extended_8k {
        if let Ok(resp) = razer_transact(dev, &razer_build_get_polling_ext_report(meta.tx_id)) {
            if let Some(hz) = razer_parse_get_polling_ext_response(&resp) {
                polling_rate_hz = Some(hz);
                settings_read_live = true;
            }
        }
    }
    if polling_rate_hz.is_none() {
        if let Ok(resp) = razer_transact(dev, &razer_build_get_polling_legacy_report(meta.tx_id)) {
            if let Some(hz) = razer_parse_get_polling_legacy_response(&resp) {
                polling_rate_hz = Some(hz);
                settings_read_live = true;
            }
        }
    }

    let supported_polling_rates = if meta.extended_8k {
        vec![125, 500, 1000, 2000, 4000, 8000]
    } else {
        vec![125, 500, 1000]
    };

    ConfigurableMouseDevice {
        id: format!("{RAZER_SETTINGS_DRIVER_ID}:{pid:04X}:{path}"),
        driver_id: RAZER_SETTINGS_DRIVER_ID.into(),
        brand: "Razer".into(),
        model_name: meta.name.into(),
        vid_pid: format!("{RAZER_VID:04X}:{pid:04X}"),
        transport: if meta.wireless {
            "2.4GHz Wireless"
        } else {
            "USB"
        }
        .into(),
        supports_dpi: true,
        supports_dpi_stages: true,
        max_dpi_stages: 5,
        dpi_min: 100,
        dpi_max: meta.max_dpi,
        dpi_step: 50,
        current_dpi,
        active_stage: None,
        dpi_stages: current_dpi.into_iter().collect(),
        supports_polling_rate: true,
        polling_rate_hz,
        supported_polling_rates,
        supports_backlight: false,
        backlight_level: None,
        settings_read_live,
    }
}

fn detect_razer_mice(api: &HidApi) -> Vec<ConfigurableMouseDevice> {
    let mut candidates: Vec<(&DeviceInfo, RazerMouseMeta)> = api
        .device_list()
        .filter_map(|info| {
            if info.vendor_id() != RAZER_VID {
                return None;
            }
            lookup_razer_mouse_meta(info.product_id()).map(|meta| (info, meta))
        })
        .collect();

    candidates.sort_by_key(|(info, _)| {
        let rank = razer::lookup_mouse_spec(info.product_id())
            .map(|spec| razer::candidate_rank(info, spec))
            .unwrap_or_else(|| if info.interface_number() == 0 { 0 } else { 1 });
        (rank, info.interface_number())
    });

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (info, meta) in candidates {
        let pid = info.product_id();
        let path_str = info.path().to_string_lossy().into_owned();
        let phys_key = razer::physical_device_key(pid, info.serial_number(), &path_str);
        if seen.contains(&phys_key) {
            continue;
        }
        if let Ok(dev) = api.open_path(info.path()) {
            let device = query_razer_mouse(&dev, pid, path_str, &meta);
            seen.insert(phys_key);
            out.push(device);
        }
    }
    out
}

fn parse_razer_device_id(device_id: &str) -> Result<(u16, String), String> {
    let rest = device_id
        .strip_prefix(&format!("{RAZER_SETTINGS_DRIVER_ID}:"))
        .ok_or_else(|| format!("Invalid Razer device id: {device_id}"))?;
    let mut parts = rest.splitn(2, ':');
    let pid_str = parts.next().ok_or("Missing Razer PID in device id")?;
    let path = parts.next().ok_or("Missing Razer path in device id")?;
    let pid = u16::from_str_radix(pid_str, 16)
        .map_err(|_| format!("Invalid Razer PID in id: {pid_str}"))?;
    Ok((pid, path.to_string()))
}

fn apply_razer_dpi(
    api: &HidApi,
    device_id: &str,
    dpi: u16,
    stages: Option<Vec<u16>>,
    active_stage: Option<u8>,
) -> Result<ConfigurableMouseDevice, String> {
    let (pid, path) = parse_razer_device_id(device_id)?;
    let meta = lookup_razer_mouse_meta(pid)
        .ok_or_else(|| format!("Unsupported Razer mouse PID: {pid:04X}"))?;
    let dev = open_path(api, &path, meta.name)?;

    if let Some(ref stage_list) = stages {
        if !stage_list.is_empty() {
            let clamped: Vec<u16> = stage_list
                .iter()
                .take(5)
                .map(|&d| d.clamp(100, meta.max_dpi))
                .collect();
            let active = active_stage.unwrap_or(0).min((clamped.len() - 1) as u8);
            let stages_pkt = razer_build_set_dpi_stages_report(meta.tx_id, &clamped, active)?;
            let _ = razer_transact(&dev, &stages_pkt)?;
            let active_dpi = clamped[usize::from(active)];
            let dpi_pkt = razer_build_set_dpi_report(meta.tx_id, active_dpi);
            let _ = razer_transact(&dev, &dpi_pkt)?;
            let mut out = query_razer_mouse(&dev, pid, path, &meta);
            out.dpi_stages = clamped;
            out.active_stage = Some(active);
            if out.current_dpi.is_none() {
                out.current_dpi = Some(active_dpi);
            }
            return Ok(out);
        }
    }

    let clamped_dpi = dpi.clamp(100, meta.max_dpi);
    let dpi_pkt = razer_build_set_dpi_report(meta.tx_id, clamped_dpi);
    let _ = razer_transact(&dev, &dpi_pkt)?;
    let mut out = query_razer_mouse(&dev, pid, path, &meta);
    if out.current_dpi.is_none() {
        out.current_dpi = Some(clamped_dpi);
    }
    Ok(out)
}

fn apply_razer_polling(
    api: &HidApi,
    device_id: &str,
    hz: u16,
) -> Result<ConfigurableMouseDevice, String> {
    let (pid, path) = parse_razer_device_id(device_id)?;
    let meta = lookup_razer_mouse_meta(pid)
        .ok_or_else(|| format!("Unsupported Razer mouse PID: {pid:04X}"))?;
    let dev = open_path(api, &path, meta.name)?;

    let mut applied = false;
    let mut last_err = String::new();
    if meta.extended_8k {
        if let Ok(pkt) = razer_build_set_polling_ext_report(meta.tx_id, hz) {
            match razer_transact(&dev, &pkt) {
                Ok(resp) if resp[1] == RAZER_STATUS_SUCCESS => applied = true,
                Ok(resp) => {
                    last_err = format!("Razer 8K polling status 0x{:02X}", resp[1]);
                }
                Err(e) => last_err = e,
            }
        }
    }

    if !applied {
        let pkt = razer_build_set_polling_legacy_report(meta.tx_id, hz).map_err(|e| {
            if last_err.is_empty() {
                e
            } else {
                format!("{last_err}; {e}")
            }
        })?;
        let resp = razer_transact(&dev, &pkt)?;
        if resp[1] != RAZER_STATUS_SUCCESS {
            return Err(format!(
                "Razer polling command failed (status 0x{:02X})",
                resp[1]
            ));
        }
    }

    let mut out = query_razer_mouse(&dev, pid, path, &meta);
    if out.polling_rate_hz.is_none() {
        out.polling_rate_hz = Some(hz);
    }
    Ok(out)
}

// ============================================================================
// 4. SteelSeries (VID 0x1038, rivalcfg profiles)
// ============================================================================

pub const STEELSERIES_SETTINGS_DRIVER_ID: &str = "steelseries_rivalcfg";
const STEELSERIES_VID: u16 = 0x1038;

/// Verbatim TrueMove Core lookup table (`flozz/rivalcfg/rivalcfg/devices/dpi/truemove_core.py`).
const TRUEMOVE_CORE_BYTES: [u8; 84] = [
    0x04, 0x06, 0x08, 0x0B, 0x0D, 0x0F, 0x12, 0x14, 0x16, 0x19, 0x1B, 0x1D, 0x20, 0x22, 0x24, 0x27,
    0x29, 0x2B, 0x2E, 0x30, 0x32, 0x34, 0x37, 0x39, 0x3B, 0x3E, 0x40, 0x42, 0x45, 0x47, 0x49, 0x4C,
    0x4E, 0x50, 0x53, 0x55, 0x57, 0x5A, 0x5C, 0x5E, 0x61, 0x63, 0x65, 0x68, 0x6A, 0x6C, 0x6F, 0x71,
    0x73, 0x76, 0x78, 0x7A, 0x7D, 0x7F, 0x81, 0x84, 0x86, 0x88, 0x8B, 0x8D, 0x8F, 0x92, 0x94, 0x96,
    0x99, 0x9B, 0x9D, 0xA0, 0xA2, 0xA4, 0xA7, 0xA9, 0xAB, 0xAD, 0xB0, 0xB2, 0xB4, 0xB7, 0xB9, 0xBC,
    0xBE, 0xC0, 0xC3, 0xC5,
];

/// Verbatim PixArt PMW3326 lookup table (`flozz/rivalcfg/rivalcfg/devices/dpi/pmw3326.py`).
const PMW3326_BYTES: [u8; 71] = [
    0x04, 0x06, 0x08, 0x0B, 0x0D, 0x0F, 0x12, 0x14, 0x16, 0x19, 0x1B, 0x1D, 0x20, 0x22, 0x24, 0x27,
    0x29, 0x2B, 0x2E, 0x30, 0x32, 0x34, 0x37, 0x39, 0x3B, 0x3E, 0x40, 0x42, 0x45, 0x47, 0x49, 0x4C,
    0x4E, 0x50, 0x53, 0x55, 0x57, 0x5A, 0x5C, 0x5E, 0x61, 0x63, 0x65, 0x68, 0x6A, 0x6C, 0x6F, 0x71,
    0x73, 0x76, 0x78, 0x7A, 0x7D, 0x7F, 0x81, 0x84, 0x86, 0x88, 0x8B, 0x8D, 0x8F, 0x92, 0x94, 0x96,
    0x99, 0x9B, 0x9D, 0xA0, 0xA2, 0xA4, 0xA7,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteelSeriesProfileKind {
    Rival3,
    Aerox3,
    Rival110,
    Rival310,
    SenseiTen,
    Prime,
}

#[derive(Debug, Clone, Copy)]
struct SteelSeriesSpec {
    pid: u16,
    name: &'static str,
    interface_number: i32,
    kind: SteelSeriesProfileKind,
    dpi_min: u16,
    dpi_max: u16,
    dpi_step: u16,
    max_stages: u8,
}

const STEELSERIES_SPECS: &[SteelSeriesSpec] = &[
    SteelSeriesSpec {
        pid: 0x1824,
        name: "SteelSeries Rival 3 (Old Firmware)",
        interface_number: 3,
        kind: SteelSeriesProfileKind::Rival3,
        dpi_min: 200,
        dpi_max: 8500,
        dpi_step: 100,
        max_stages: 5,
    },
    SteelSeriesSpec {
        pid: 0x184C,
        name: "SteelSeries Rival 3",
        interface_number: 3,
        kind: SteelSeriesProfileKind::Rival3,
        dpi_min: 200,
        dpi_max: 8500,
        dpi_step: 100,
        max_stages: 5,
    },
    SteelSeriesSpec {
        pid: 0x1836,
        name: "SteelSeries Aerox 3",
        interface_number: 3,
        kind: SteelSeriesProfileKind::Aerox3,
        dpi_min: 200,
        dpi_max: 8500,
        dpi_step: 100,
        max_stages: 5,
    },
    SteelSeriesSpec {
        pid: 0x1729,
        name: "SteelSeries Rival 110",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Rival110,
        dpi_min: 200,
        dpi_max: 7200,
        dpi_step: 100,
        max_stages: 2,
    },
    SteelSeriesSpec {
        pid: 0x1816,
        name: "SteelSeries Rival 106",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Rival110,
        dpi_min: 200,
        dpi_max: 7200,
        dpi_step: 100,
        max_stages: 2,
    },
    SteelSeriesSpec {
        pid: 0x1720,
        name: "SteelSeries Rival 310",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Rival310,
        dpi_min: 100,
        dpi_max: 12000,
        dpi_step: 100,
        max_stages: 2,
    },
    SteelSeriesSpec {
        pid: 0x171E,
        name: "SteelSeries Rival 310 CS:GO Howl",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Rival310,
        dpi_min: 100,
        dpi_max: 12000,
        dpi_step: 100,
        max_stages: 2,
    },
    SteelSeriesSpec {
        pid: 0x1736,
        name: "SteelSeries Rival 310 PUBG",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Rival310,
        dpi_min: 100,
        dpi_max: 12000,
        dpi_step: 100,
        max_stages: 2,
    },
    SteelSeriesSpec {
        pid: 0x1722,
        name: "SteelSeries Sensei 310",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Rival310,
        dpi_min: 100,
        dpi_max: 12000,
        dpi_step: 100,
        max_stages: 2,
    },
    SteelSeriesSpec {
        pid: 0x1832,
        name: "SteelSeries Sensei Ten",
        interface_number: 0,
        kind: SteelSeriesProfileKind::SenseiTen,
        dpi_min: 50,
        dpi_max: 18000,
        dpi_step: 50,
        max_stages: 5,
    },
    SteelSeriesSpec {
        pid: 0x1834,
        name: "SteelSeries Sensei Ten Neon Rider",
        interface_number: 0,
        kind: SteelSeriesProfileKind::SenseiTen,
        dpi_min: 50,
        dpi_max: 18000,
        dpi_step: 50,
        max_stages: 5,
    },
    SteelSeriesSpec {
        pid: 0x182E,
        name: "SteelSeries Prime",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Prime,
        dpi_min: 50,
        dpi_max: 18000,
        dpi_step: 50,
        max_stages: 5,
    },
    SteelSeriesSpec {
        pid: 0x182A,
        name: "SteelSeries Prime CS:GO Neo Noir",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Prime,
        dpi_min: 50,
        dpi_max: 18000,
        dpi_step: 50,
        max_stages: 5,
    },
    SteelSeriesSpec {
        pid: 0x1856,
        name: "SteelSeries Prime Black Ice",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Prime,
        dpi_min: 50,
        dpi_max: 18000,
        dpi_step: 50,
        max_stages: 5,
    },
    SteelSeriesSpec {
        pid: 0x182C,
        name: "SteelSeries Prime+",
        interface_number: 0,
        kind: SteelSeriesProfileKind::Prime,
        dpi_min: 50,
        dpi_max: 18000,
        dpi_step: 50,
        max_stages: 5,
    },
];

fn lookup_steelseries_spec(pid: u16) -> Option<&'static SteelSeriesSpec> {
    STEELSERIES_SPECS.iter().find(|s| s.pid == pid)
}

pub fn truemove_core_dpi_byte(dpi: u16) -> Result<u8, String> {
    if !(200..=8500).contains(&dpi) || !dpi.is_multiple_of(100) {
        return Err(format!(
            "TrueMove Core DPI {dpi} must be 200..=8500 in steps of 100"
        ));
    }
    Ok(TRUEMOVE_CORE_BYTES[usize::from((dpi - 200) / 100)])
}

pub fn pmw3326_dpi_byte(dpi: u16) -> Result<u8, String> {
    if !(200..=7200).contains(&dpi) || !dpi.is_multiple_of(100) {
        return Err(format!(
            "PMW3326 DPI {dpi} must be 200..=7200 in steps of 100"
        ));
    }
    Ok(PMW3326_BYTES[usize::from((dpi - 200) / 100)])
}

pub fn steelseries_polling_code(hz: u16) -> Result<u8, String> {
    match hz {
        1000 => Ok(0x01),
        500 => Ok(0x02),
        250 => Ok(0x03),
        125 => Ok(0x04),
        _ => Err(format!(
            "Unsupported SteelSeries polling rate {hz} Hz (expected 125, 250, 500, or 1000)"
        )),
    }
}

fn pad_to_33(mut pkt: Vec<u8>) -> Vec<u8> {
    pkt.resize(33, 0);
    pkt
}

pub fn steelseries_build_dpi_packets(
    kind: SteelSeriesProfileKind,
    stages: &[u16],
    active_stage: u8,
) -> Result<Vec<Vec<u8>>, String> {
    if stages.is_empty() {
        return Err("SteelSeries DPI stages must contain at least 1 stage".into());
    }
    match kind {
        SteelSeriesProfileKind::Rival3 => {
            let count = stages.len().min(5);
            let active_1based = (usize::from(active_stage).min(count - 1) + 1) as u8;
            let mut pkt = vec![0x00, 0x0B, 0x00, count as u8, active_1based];
            for &d in stages.iter().take(5) {
                let q = ((d.saturating_add(50) / 100) * 100).clamp(200, 8500);
                pkt.push(truemove_core_dpi_byte(q)?);
            }
            Ok(vec![pkt])
        }
        SteelSeriesProfileKind::Aerox3 => {
            let count = stages.len().min(5);
            let active_1based = (usize::from(active_stage).min(count - 1) + 1) as u8;
            let mut pkt = vec![0x00, 0x2D, count as u8, active_1based];
            for &d in stages.iter().take(5) {
                let q = ((d.saturating_add(50) / 100) * 100).clamp(200, 8500);
                pkt.push(truemove_core_dpi_byte(q)?);
            }
            Ok(vec![pkt])
        }
        SteelSeriesProfileKind::Rival110 => {
            let mut out = Vec::new();
            for (idx, &d) in stages.iter().take(2).enumerate() {
                let q = ((d.saturating_add(50) / 100) * 100).clamp(200, 7200);
                let code = pmw3326_dpi_byte(q)?;
                out.push(pad_to_33(vec![0x00, 0x03, (idx + 1) as u8, code]));
            }
            Ok(out)
        }
        SteelSeriesProfileKind::Rival310 => {
            let mut out = Vec::new();
            for (idx, &d) in stages.iter().take(2).enumerate() {
                let q = ((d.saturating_add(50) / 100) * 100).clamp(100, 12000);
                let code = ((q / 100) - 1) as u8;
                out.push(vec![0x00, 0x53, 0x00, (idx + 1) as u8, code, 0x00, 0x42]);
            }
            Ok(out)
        }
        SteelSeriesProfileKind::SenseiTen => {
            let count = stages.len().min(5);
            let count_flag = ((1u16 << count) - 1) as u8;
            let active_1based = (usize::from(active_stage).min(count - 1) + 1) as u8;
            let mut pkt = vec![0x00, 0x55, 0x00, count_flag, active_1based];
            for &d in stages.iter().take(5) {
                let q = ((d.saturating_add(25) / 50) * 50).clamp(50, 18000);
                pkt.extend_from_slice(&(q / 50).to_le_bytes());
            }
            Ok(vec![pkt])
        }
        SteelSeriesProfileKind::Prime => {
            let count = stages.len().min(5);
            let active_0based = usize::from(active_stage).min(count - 1) as u8;
            let mut pkt = vec![0x00, 0x61, count as u8, active_0based];
            for &d in stages.iter().take(5) {
                let q = ((d.saturating_add(25) / 50) * 50).clamp(50, 18000);
                pkt.extend_from_slice(&(q / 50).to_le_bytes());
            }
            Ok(vec![pkt])
        }
    }
}

pub fn steelseries_build_polling_packet(
    kind: SteelSeriesProfileKind,
    hz: u16,
) -> Result<Vec<u8>, String> {
    let code = steelseries_polling_code(hz)?;
    Ok(match kind {
        SteelSeriesProfileKind::Rival3 => vec![0x00, 0x04, 0x00, code],
        SteelSeriesProfileKind::Aerox3 => vec![0x00, 0x2B, code],
        SteelSeriesProfileKind::Rival110 => pad_to_33(vec![0x00, 0x04, 0x00, code]),
        SteelSeriesProfileKind::Rival310 | SteelSeriesProfileKind::SenseiTen => {
            vec![0x00, 0x54, 0x00, code]
        }
        SteelSeriesProfileKind::Prime => vec![0x00, 0x5D, code],
    })
}

pub fn steelseries_build_save_packet(kind: SteelSeriesProfileKind) -> Vec<u8> {
    match kind {
        SteelSeriesProfileKind::Rival3 => vec![0x00, 0x09, 0x00],
        SteelSeriesProfileKind::Aerox3 => vec![0x00, 0x11, 0x00],
        SteelSeriesProfileKind::Rival110 => pad_to_33(vec![0x00, 0x09, 0x00]),
        SteelSeriesProfileKind::Rival310 | SteelSeriesProfileKind::SenseiTen => {
            vec![0x00, 0x59, 0x00]
        }
        SteelSeriesProfileKind::Prime => vec![0x00, 0x59],
    }
}

fn steelseries_to_device(spec: &SteelSeriesSpec, path: String) -> ConfigurableMouseDevice {
    ConfigurableMouseDevice {
        id: format!("{STEELSERIES_SETTINGS_DRIVER_ID}:{:04X}:{path}", spec.pid),
        driver_id: STEELSERIES_SETTINGS_DRIVER_ID.into(),
        brand: "SteelSeries".into(),
        model_name: spec.name.into(),
        vid_pid: format!("{STEELSERIES_VID:04X}:{:04X}", spec.pid),
        transport: "USB".into(),
        supports_dpi: true,
        supports_dpi_stages: spec.max_stages > 1,
        max_dpi_stages: spec.max_stages,
        dpi_min: spec.dpi_min,
        dpi_max: spec.dpi_max,
        dpi_step: spec.dpi_step,
        current_dpi: None,
        active_stage: None,
        dpi_stages: Vec::new(),
        supports_polling_rate: true,
        polling_rate_hz: None,
        supported_polling_rates: vec![125, 250, 500, 1000],
        supports_backlight: false,
        backlight_level: None,
        settings_read_live: false,
    }
}

fn detect_steelseries_mice(api: &HidApi) -> Vec<ConfigurableMouseDevice> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != STEELSERIES_VID {
            continue;
        }
        let Some(spec) = lookup_steelseries_spec(info.product_id()) else {
            continue;
        };
        if info.interface_number() != spec.interface_number {
            continue;
        }
        let path_str = info.path().to_string_lossy().into_owned();
        let phys = physical_device_key(STEELSERIES_VID, spec.pid, info.serial_number(), &path_str);
        if seen.insert(phys) {
            out.push(steelseries_to_device(spec, path_str));
        }
    }
    out
}

fn write_steelseries_packet(
    dev: &HidDevice,
    kind: SteelSeriesProfileKind,
    pkt: &[u8],
) -> Result<(), String> {
    match dev.write(pkt) {
        Ok(_) => Ok(()),
        Err(e) if kind == SteelSeriesProfileKind::Rival110 && pkt.len() == 33 => dev
            .write(&pkt[..32])
            .map(|_| ())
            .map_err(|e2| format!("SteelSeries write failed: {e} / {e2}")),
        Err(e) => Err(format!("SteelSeries write failed: {e}")),
    }
}

fn parse_steelseries_device_id(device_id: &str) -> Result<(u16, String), String> {
    let rest = device_id
        .strip_prefix(&format!("{STEELSERIES_SETTINGS_DRIVER_ID}:"))
        .ok_or_else(|| format!("Invalid SteelSeries device id: {device_id}"))?;
    let mut parts = rest.splitn(2, ':');
    let pid_str = parts.next().ok_or("Missing SteelSeries PID")?;
    let path = parts.next().ok_or("Missing SteelSeries path")?;
    let pid = u16::from_str_radix(pid_str, 16)
        .map_err(|_| format!("Invalid SteelSeries PID: {pid_str}"))?;
    Ok((pid, path.to_string()))
}

fn apply_steelseries_dpi(
    api: &HidApi,
    device_id: &str,
    dpi: u16,
    stages: Option<Vec<u16>>,
    active_stage: Option<u8>,
) -> Result<ConfigurableMouseDevice, String> {
    let (pid, path) = parse_steelseries_device_id(device_id)?;
    let spec = lookup_steelseries_spec(pid)
        .ok_or_else(|| format!("Unsupported SteelSeries PID: {pid:04X}"))?;
    let dev = open_path(api, &path, spec.name)?;

    let stage_list: Vec<u16> = match stages {
        Some(s) if !s.is_empty() => s.into_iter().take(usize::from(spec.max_stages)).collect(),
        _ => vec![dpi],
    };
    let active = active_stage.unwrap_or(0).min((stage_list.len() - 1) as u8);
    let pkts = steelseries_build_dpi_packets(spec.kind, &stage_list, active)?;
    for pkt in pkts {
        write_steelseries_packet(&dev, spec.kind, &pkt)?;
    }
    let save = steelseries_build_save_packet(spec.kind);
    write_steelseries_packet(&dev, spec.kind, &save)?;

    let mut device = steelseries_to_device(spec, path);
    device.dpi_stages = stage_list
        .iter()
        .map(|&d| {
            let step = spec.dpi_step;
            ((d.saturating_add(step / 2) / step) * step).clamp(spec.dpi_min, spec.dpi_max)
        })
        .collect();
    device.active_stage = Some(active);
    device.current_dpi = device.dpi_stages.get(usize::from(active)).copied();
    Ok(device)
}

fn apply_steelseries_polling(
    api: &HidApi,
    device_id: &str,
    hz: u16,
) -> Result<ConfigurableMouseDevice, String> {
    let (pid, path) = parse_steelseries_device_id(device_id)?;
    let spec = lookup_steelseries_spec(pid)
        .ok_or_else(|| format!("Unsupported SteelSeries PID: {pid:04X}"))?;
    let dev = open_path(api, &path, spec.name)?;

    let pkt = steelseries_build_polling_packet(spec.kind, hz)?;
    write_steelseries_packet(&dev, spec.kind, &pkt)?;
    let save = steelseries_build_save_packet(spec.kind);
    write_steelseries_packet(&dev, spec.kind, &save)?;

    let mut device = steelseries_to_device(spec, path);
    device.polling_rate_hz = Some(hz);
    Ok(device)
}

// ============================================================================
// 5. ASUS ROG (VID 0x0B05, Usage Page 0xFF01 / Usage 0x0001)
// ============================================================================

pub const ASUS_ROG_DRIVER_ID: &str = "asus_rog";
const ASUS_VID: u16 = 0x0B05;
const ASUS_USAGE_PAGE: u16 = 0xFF01;
const ASUS_USAGE: u16 = 0x0001;
const ASUS_REPORT_LEN: usize = 65; // Leading 0x00 Report ID + 64-byte report

fn lookup_asus_rog_model(pid: u16) -> Option<(&'static str, bool)> {
    match pid {
        0x1877 => Some(("ASUS ROG Gladius II Origin", false)),
        0x18DD => Some(("ASUS ROG Gladius II Core", false)),
        0x197B => Some(("ASUS ROG Gladius III", false)),
        0x197D => Some(("ASUS ROG Gladius III Wireless (Wired)", false)),
        0x197F => Some(("ASUS ROG Gladius III Wireless", true)),
        0x195C => Some(("ASUS ROG Keris", false)),
        0x195E => Some(("ASUS ROG Keris Wireless (Wired)", false)),
        0x1960 => Some(("ASUS ROG Keris Wireless", true)),
        0x1A91 => Some(("ASUS ROG Harpe Ace", false)),
        0x1A93 => Some(("ASUS ROG Harpe Ace (Wireless)", true)),
        0x18E3 => Some(("ASUS ROG Chakram (Wired)", false)),
        0x18E5 => Some(("ASUS ROG Chakram (Wireless)", true)),
        0x1958 => Some(("ASUS ROG Chakram Core", false)),
        0x18E1 => Some(("ASUS ROG Strix Impact II", false)),
        0x1947 => Some(("ASUS ROG Strix Impact II Wireless", true)),
        _ => None,
    }
}

pub fn asus_rog_build_set_dpi_packet(stage: u8, dpi: u16) -> Result<[u8; ASUS_REPORT_LEN], String> {
    if !(100..=26000).contains(&dpi) || !dpi.is_multiple_of(50) {
        return Err(format!(
            "ASUS ROG DPI {dpi} must be 100..=26000 in steps of 50"
        ));
    }
    let enc = dpi / 50 - 1;
    let [enc_lo, enc_hi] = enc.to_le_bytes();
    let mut buf = [0u8; ASUS_REPORT_LEN];
    buf[0] = 0x00;
    buf[1] = 0x51;
    buf[2] = 0x31;
    buf[3] = stage.min(3);
    buf[4] = 0x00;
    buf[5] = enc_lo;
    buf[6] = enc_hi;
    Ok(buf)
}

pub fn asus_rog_build_active_stage_packet(stage: u8) -> [u8; ASUS_REPORT_LEN] {
    let mut buf = [0u8; ASUS_REPORT_LEN];
    buf[0] = 0x00;
    buf[1] = 0x51;
    buf[2] = 0x31;
    buf[3] = 0x09;
    buf[4] = 0x00;
    buf[5] = stage.min(3) + 1;
    buf
}

pub fn asus_rog_build_polling_packet(hz: u16) -> Result<[u8; ASUS_REPORT_LEN], String> {
    let rate_idx = match hz {
        125 => 0u8,
        250 => 1u8,
        500 => 2u8,
        1000 => 3u8,
        _ => {
            return Err(format!(
                "Unsupported ASUS ROG polling rate {hz} Hz (expected 125, 250, 500, or 1000)"
            ))
        }
    };
    let mut buf = [0u8; ASUS_REPORT_LEN];
    buf[0] = 0x00;
    buf[1] = 0x51;
    buf[2] = 0x31;
    buf[3] = 0x04;
    buf[4] = 0x00;
    buf[5] = rate_idx;
    Ok(buf)
}

pub fn asus_rog_build_save_packet() -> [u8; ASUS_REPORT_LEN] {
    let mut buf = [0u8; ASUS_REPORT_LEN];
    buf[0] = 0x00;
    buf[1] = 0x50;
    buf[2] = 0x03;
    buf
}

pub fn asus_rog_parse_settings_reply(raw: &[u8]) -> Option<(Vec<u16>, u16)> {
    let data = if raw.len() >= 65 && raw[0] == 0x00 {
        &raw[1..]
    } else {
        raw
    };
    if data.len() < 13 || data[0] != 0x12 || data[1] != 0x04 || data[2] != 0x00 {
        return None;
    }
    let mut stages = Vec::with_capacity(4);
    for i in 0..4 {
        let enc = u16::from_le_bytes([data[4 + i * 2], data[5 + i * 2]]);
        let dpi = enc.saturating_add(1).saturating_mul(50);
        if !(50..=36000).contains(&dpi) {
            return None;
        }
        stages.push(dpi);
    }
    let hz = match data[12] & 0x07 {
        0 => 125,
        1 => 250,
        2 => 500,
        3 => 1000,
        _ => return None,
    };
    Some((stages, hz))
}

pub fn asus_rog_parse_profile_reply(raw: &[u8]) -> Option<u8> {
    let data = if raw.len() >= 65 && raw[0] == 0x00 {
        &raw[1..]
    } else {
        raw
    };
    if data.len() < 12 || data[0] != 0x12 || data[1] != 0x00 || data[2] != 0x00 {
        return None;
    }
    let stage = data[11];
    (1..=4).contains(&stage).then_some(stage - 1)
}

fn asus_write_and_read(
    dev: &HidDevice,
    req: &[u8; ASUS_REPORT_LEN],
) -> Option<[u8; ASUS_REPORT_LEN]> {
    if dev.write(req).is_err() {
        let _ = dev.write(&req[1..]);
    }
    let mut resp = [0u8; ASUS_REPORT_LEN];
    match dev.read_timeout(&mut resp, HID_READ_TIMEOUT_MS) {
        Ok(n) if n >= 13 => Some(resp),
        _ => None,
    }
}

fn write_asus_packet(dev: &HidDevice, pkt: &[u8; ASUS_REPORT_LEN]) -> Result<(), String> {
    match dev.write(pkt) {
        Ok(_) => Ok(()),
        Err(e) => dev
            .write(&pkt[1..])
            .map(|_| ())
            .map_err(|e2| format!("ASUS ROG HID write failed: {e} / {e2}")),
    }
}

fn query_asus_rog_mouse(
    dev: &HidDevice,
    pid: u16,
    path: String,
    name: &str,
    wireless: bool,
) -> ConfigurableMouseDevice {
    let mut read_settings = [0u8; ASUS_REPORT_LEN];
    read_settings[1] = 0x12;
    read_settings[2] = 0x04;
    read_settings[3] = 0x00;

    let mut read_profile = [0u8; ASUS_REPORT_LEN];
    read_profile[1] = 0x12;
    read_profile[2] = 0x00;

    let mut dpi_stages = Vec::new();
    let mut polling_rate_hz = None;
    let mut active_stage = None;
    let mut settings_read_live = false;

    if let Some(reply) = asus_write_and_read(dev, &read_settings) {
        if let Some((stages, hz)) = asus_rog_parse_settings_reply(&reply) {
            dpi_stages = stages;
            polling_rate_hz = Some(hz);
            settings_read_live = true;
        }
    }
    if let Some(reply) = asus_write_and_read(dev, &read_profile) {
        if let Some(stage) = asus_rog_parse_profile_reply(&reply) {
            active_stage = Some(stage);
            settings_read_live = true;
        }
    }
    let current_dpi = active_stage
        .and_then(|idx| dpi_stages.get(usize::from(idx)).copied())
        .or_else(|| dpi_stages.first().copied());

    ConfigurableMouseDevice {
        id: format!("{ASUS_ROG_DRIVER_ID}:{pid:04X}:{path}"),
        driver_id: ASUS_ROG_DRIVER_ID.into(),
        brand: "ASUS ROG".into(),
        model_name: name.into(),
        vid_pid: format!("{ASUS_VID:04X}:{pid:04X}"),
        transport: if wireless { "2.4GHz Wireless" } else { "USB" }.into(),
        supports_dpi: true,
        supports_dpi_stages: true,
        max_dpi_stages: 4,
        dpi_min: 100,
        dpi_max: 26000,
        dpi_step: 50,
        current_dpi,
        active_stage,
        dpi_stages,
        supports_polling_rate: true,
        polling_rate_hz,
        supported_polling_rates: vec![125, 250, 500, 1000],
        supports_backlight: false,
        backlight_level: None,
        settings_read_live,
    }
}

fn detect_asus_rog_mice(api: &HidApi) -> Vec<ConfigurableMouseDevice> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for info in api.device_list() {
        if info.vendor_id() != ASUS_VID
            || info.usage_page() != ASUS_USAGE_PAGE
            || info.usage() != ASUS_USAGE
        {
            continue;
        }
        let pid = info.product_id();
        let Some((name, wireless)) = lookup_asus_rog_model(pid) else {
            continue;
        };
        let path_str = info.path().to_string_lossy().into_owned();
        let phys = physical_device_key(ASUS_VID, pid, info.serial_number(), &path_str);
        if seen.contains(&phys) {
            continue;
        }
        if let Ok(dev) = api.open_path(info.path()) {
            seen.insert(phys);
            out.push(query_asus_rog_mouse(&dev, pid, path_str, name, wireless));
        }
    }
    out
}

fn parse_asus_device_id(device_id: &str) -> Result<(u16, String), String> {
    let rest = device_id
        .strip_prefix(&format!("{ASUS_ROG_DRIVER_ID}:"))
        .ok_or_else(|| format!("Invalid ASUS ROG device id: {device_id}"))?;
    let mut parts = rest.splitn(2, ':');
    let pid_str = parts.next().ok_or("Missing ASUS PID")?;
    let path = parts.next().ok_or("Missing ASUS path")?;
    let pid =
        u16::from_str_radix(pid_str, 16).map_err(|_| format!("Invalid ASUS PID: {pid_str}"))?;
    Ok((pid, path.to_string()))
}

fn apply_asus_rog_dpi(
    api: &HidApi,
    device_id: &str,
    dpi: u16,
    stages: Option<Vec<u16>>,
    active_stage: Option<u8>,
) -> Result<ConfigurableMouseDevice, String> {
    let (pid, path) = parse_asus_device_id(device_id)?;
    let (name, wireless) =
        lookup_asus_rog_model(pid).ok_or_else(|| format!("Unsupported ASUS ROG PID: {pid:04X}"))?;
    let dev = open_path(api, &path, name)?;

    let quant = |d: u16| ((d.saturating_add(25) / 50) * 50).clamp(100, 26000);
    if let Some(stage_list) = stages.filter(|s| !s.is_empty()) {
        let clamped: Vec<u16> = stage_list.iter().take(4).map(|&d| quant(d)).collect();
        for (i, &stage_dpi) in clamped.iter().enumerate() {
            let pkt = asus_rog_build_set_dpi_packet(i as u8, stage_dpi)?;
            write_asus_packet(&dev, &pkt)?;
        }
        let active = active_stage.unwrap_or(0).min((clamped.len() - 1) as u8);
        write_asus_packet(&dev, &asus_rog_build_active_stage_packet(active))?;
    } else {
        let stage = active_stage.unwrap_or(0).min(3);
        let pkt = asus_rog_build_set_dpi_packet(stage, quant(dpi))?;
        write_asus_packet(&dev, &pkt)?;
        write_asus_packet(&dev, &asus_rog_build_active_stage_packet(stage))?;
    }
    write_asus_packet(&dev, &asus_rog_build_save_packet())?;
    Ok(query_asus_rog_mouse(&dev, pid, path, name, wireless))
}

fn apply_asus_rog_polling(
    api: &HidApi,
    device_id: &str,
    hz: u16,
) -> Result<ConfigurableMouseDevice, String> {
    let (pid, path) = parse_asus_device_id(device_id)?;
    let (name, wireless) =
        lookup_asus_rog_model(pid).ok_or_else(|| format!("Unsupported ASUS ROG PID: {pid:04X}"))?;
    let dev = open_path(api, &path, name)?;

    let pkt = asus_rog_build_polling_packet(hz)?;
    write_asus_packet(&dev, &pkt)?;
    write_asus_packet(&dev, &asus_rog_build_save_packet())?;
    Ok(query_asus_rog_mouse(&dev, pid, path, name, wireless))
}

// ============================================================================
// 6. CompX Report-8 Family (VID 0x3554 / 0x3710 / 0x379A)
// ============================================================================

pub const COMPX_DRIVER_ID: &str = "compx_hid";
const COMPX_VID_VGN_LAMZU: u16 = 0x3554;
const COMPX_VID_PULSAR: u16 = 0x3710;
const COMPX_VID_HATOR: u16 = 0x379A;
const COMPX_USAGE_PAGE: u16 = 0xFF02;
const COMPX_USAGE: u16 = 0x0002;
const COMPX_REPORT_ID: u8 = 0x08;
const COMPX_PACKET_LEN: usize = 17;
const COMPX_CMD_WRITE_FLASH: u8 = 0x07;
const COMPX_CMD_READ_FLASH: u8 = 0x08;

const PULSAR_XS1_OR_PRO_PIDS: &[u16] = &[
    0x3404, 0x3409, 0x3410, 0x5402, 0x5403, 0x5405, 0x5406, 0x7401,
];

pub fn compx_checksum(buf: &[u8]) -> u8 {
    let sum = buf[..16.min(buf.len())]
        .iter()
        .fold(0u8, |acc, &b| acc.wrapping_add(b));
    0x55u8.wrapping_sub(sum)
}

pub fn compx_build_packet(cmd: u8, addr: u16, len: u8, payload: &[u8]) -> [u8; COMPX_PACKET_LEN] {
    let mut buf = [0u8; COMPX_PACKET_LEN];
    buf[0] = COMPX_REPORT_ID;
    buf[1] = cmd;
    buf[2] = 0x00;
    let [addr_hi, addr_lo] = addr.to_be_bytes();
    buf[3] = addr_hi;
    buf[4] = addr_lo;
    let copy_len = payload.len().min(10);
    buf[5] = len.min(10);
    buf[6..6 + copy_len].copy_from_slice(&payload[..copy_len]);
    buf[16] = compx_checksum(&buf[..16]);
    buf
}

pub fn compx_build_read_flash(addr: u16, len: u8) -> [u8; COMPX_PACKET_LEN] {
    compx_build_packet(COMPX_CMD_READ_FLASH, addr, len, &[])
}

pub fn compx_build_write_flash(addr: u16, payload: &[u8]) -> [u8; COMPX_PACKET_LEN] {
    compx_build_packet(
        COMPX_CMD_WRITE_FLASH,
        addr,
        payload.len().min(10) as u8,
        payload,
    )
}

pub fn compx_build_write_scalar(addr: u16, value: u8) -> [u8; COMPX_PACKET_LEN] {
    compx_build_write_flash(addr, &[value, 0x55u8.wrapping_sub(value)])
}

pub fn compx_parse_read_flash(resp: &[u8], addr: u16, len: u8) -> Option<&[u8]> {
    let packet = if resp.len() >= COMPX_PACKET_LEN && resp[0] == COMPX_REPORT_ID {
        &resp[..COMPX_PACKET_LEN]
    } else {
        return None;
    };
    if compx_checksum(&packet[..16]) != packet[16] {
        return None;
    }
    let [addr_hi, addr_lo] = addr.to_be_bytes();
    if packet[1] != COMPX_CMD_READ_FLASH
        || packet[2] != 0x00
        || packet[3] != addr_hi
        || packet[4] != addr_lo
        || packet[5] != len
    {
        return None;
    }
    Some(&packet[6..6 + usize::from(len.min(10))])
}

pub fn pulsar_encode_polling_rate(rate: u16) -> Result<u8, String> {
    match rate {
        125 | 250 | 500 | 1000 => Ok((1000 / rate) as u8),
        2000 | 4000 | 8000 => Ok(((rate / 2000) * 16) as u8),
        _ => Err(format!("Unsupported CompX/Pulsar polling rate {rate} Hz")),
    }
}

pub fn pulsar_decode_polling_rate(encoded: u8) -> Option<u16> {
    if encoded == 0 {
        return None;
    }
    if encoded >= 16 {
        let rate = (u16::from(encoded) / 16).saturating_mul(2000);
        matches!(rate, 2000 | 4000 | 8000).then_some(rate)
    } else if 1000 % u16::from(encoded) == 0 {
        let rate = 1000 / u16::from(encoded);
        matches!(rate, 125 | 250 | 500 | 1000).then_some(rate)
    } else {
        None
    }
}

pub fn pulsar_encode_dpi(dpi: u16) -> Result<[u8; 4], String> {
    if !(10..=32000).contains(&dpi) {
        return Err(format!("Pulsar DPI {dpi} out of range (10..=32000)"));
    }
    let (raw, dpi_ex): (u16, u8) = if dpi >= 30100 {
        if !dpi.is_multiple_of(100) {
            return Err(format!(
                "Pulsar DPI {dpi} >= 30100 must be a multiple of 100"
            ));
        }
        ((dpi / 2 - 10050) / 50, 0x33)
    } else if dpi >= 10050 {
        if !dpi.is_multiple_of(50) {
            return Err(format!(
                "Pulsar DPI {dpi} >= 10050 must be a multiple of 50"
            ));
        }
        ((dpi - 10050) / 50, 0x22)
    } else {
        if !dpi.is_multiple_of(10) {
            return Err(format!(
                "Pulsar DPI {dpi} <= 10000 must be a multiple of 10"
            ));
        }
        (dpi / 10 - 1, 0x00)
    };
    let low = (raw & 0xFF) as u8;
    let high = ((raw >> 8) & 0x03) as u8;
    let flags = (high << 2) | (high << 6) | dpi_ex | (dpi_ex << 4);
    let csum = 0x55u8.wrapping_sub(low.wrapping_add(low).wrapping_add(flags));
    Ok([low, low, flags, csum])
}

pub fn pulsar_decode_dpi(data: &[u8]) -> Option<u16> {
    if data.len() < 4 {
        return None;
    }
    let (low, dup, flags, csum) = (data[0], data[1], data[2], data[3]);
    if low != dup || low.wrapping_add(dup).wrapping_add(flags).wrapping_add(csum) != 0x55 {
        return None;
    }
    let raw = u16::from(low) + (u16::from((flags & 0x0C) >> 2) << 8);
    let mut dpi = (raw + 1) * 10;
    if (flags & 0x02) != 0 {
        dpi = dpi * 5 + 10000;
    }
    if (flags & 0x01) != 0 {
        dpi *= 2;
    }
    Some(dpi)
}

pub fn pulsar_vgn_encode_dpi(dpi: u16) -> Result<[u8; 4], String> {
    if !(50..=26000).contains(&dpi) || !dpi.is_multiple_of(50) {
        return Err(format!(
            "CompX/VGN DPI {dpi} must be 50..=26000 in steps of 50"
        ));
    }
    let encoded = dpi / 50 - 1;
    let low = (encoded & 0xFF) as u8;
    let high = ((encoded >> 8) & 0x03) as u8;
    let flags = (high << 2) | (high << 6);
    let csum = 0x55u8.wrapping_sub(low.wrapping_add(low).wrapping_add(flags));
    Ok([low, low, flags, csum])
}

pub fn pulsar_vgn_decode_dpi(data: &[u8]) -> Option<u16> {
    if data.len() < 4 {
        return None;
    }
    let (low, dup, flags, csum) = (data[0], data[1], data[2], data[3]);
    if low != dup || low.wrapping_add(dup).wrapping_add(flags).wrapping_add(csum) != 0x55 {
        return None;
    }
    let encoded = (u16::from((flags >> 2) & 0x03) << 8) + u16::from(low);
    Some((encoded + 1) * 50)
}

fn is_compx_supported(vid: u16, pid: u16) -> bool {
    match vid {
        COMPX_VID_VGN_LAMZU => true,
        COMPX_VID_PULSAR => !PULSAR_XS1_OR_PRO_PIDS.contains(&pid),
        COMPX_VID_HATOR => pid == 0x0CEC,
        _ => false,
    }
}

fn compx_brand_and_name(vid: u16, pid: u16, usb_name: Option<&str>) -> (&'static str, String) {
    let brand = match vid {
        COMPX_VID_PULSAR => "Pulsar",
        COMPX_VID_HATOR => "Hator",
        _ => "Lamzu / VGN / CompX",
    };
    let clean_usb = usb_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let known = match (vid, pid) {
        (COMPX_VID_HATOR, 0x0CEC) => Some("Hator Quasar 3 Ultra 8K"),
        _ => None,
    };
    let model = known
        .map(String::from)
        .or(clean_usb)
        .unwrap_or_else(|| format!("{brand} Mouse (0x{pid:04X})"));
    (brand, model)
}

fn compx_transact(dev: &HidDevice, req: &[u8; COMPX_PACKET_LEN]) -> Option<[u8; COMPX_PACKET_LEN]> {
    dev.write(req).ok()?;
    let mut resp = [0u8; COMPX_PACKET_LEN];
    for _ in 0..3 {
        match dev.read_timeout(&mut resp, HID_READ_TIMEOUT_MS) {
            Ok(n) if n >= COMPX_PACKET_LEN && resp[0] == COMPX_REPORT_ID => return Some(resp),
            Ok(0) | Err(_) => break,
            _ => {}
        }
    }
    None
}

fn compx_read_flash_checked(dev: &HidDevice, addr: u16, len: u8) -> Option<Vec<u8>> {
    let req = compx_build_read_flash(addr, len);
    let resp = compx_transact(dev, &req)?;
    compx_parse_read_flash(&resp, addr, len).map(|s| s.to_vec())
}

fn compx_decode_scalar(bytes: &[u8]) -> Option<u8> {
    if bytes.len() < 2 {
        return None;
    }
    (bytes[0].wrapping_add(bytes[1]) == 0x55).then_some(bytes[0])
}

fn query_compx_mouse(
    dev: &HidDevice,
    vid: u16,
    pid: u16,
    path: String,
    usb_name: Option<&str>,
) -> ConfigurableMouseDevice {
    let (brand, model_name) = compx_brand_and_name(vid, pid, usb_name);
    let mut settings_read_live = false;

    let polling_rate_hz = compx_read_flash_checked(dev, 0x0000, 2)
        .and_then(|b| compx_decode_scalar(&b))
        .and_then(pulsar_decode_polling_rate);
    if polling_rate_hz.is_some() {
        settings_read_live = true;
    }

    let stage_count = compx_read_flash_checked(dev, 0x0002, 2)
        .and_then(|b| compx_decode_scalar(&b))
        .map(|c| c.clamp(1, 8))
        .unwrap_or(4);

    let active_stage = compx_read_flash_checked(dev, 0x0004, 2)
        .and_then(|b| compx_decode_scalar(&b))
        .map(|s| s.min(stage_count.saturating_sub(1)));
    if active_stage.is_some() {
        settings_read_live = true;
    }

    let mut dpi_stages = Vec::new();
    for i in 0..usize::from(stage_count.min(6)) {
        if let Some(bytes) = compx_read_flash_checked(dev, 12 + (i as u16) * 4, 4) {
            let decoded = if vid == COMPX_VID_PULSAR {
                pulsar_decode_dpi(&bytes)
            } else {
                pulsar_vgn_decode_dpi(&bytes)
            };
            if let Some(dpi) = decoded {
                dpi_stages.push(dpi);
                settings_read_live = true;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    let current_dpi = active_stage
        .and_then(|idx| dpi_stages.get(usize::from(idx)).copied())
        .or_else(|| dpi_stages.first().copied());

    let (dpi_min, dpi_max, dpi_step) = if vid == COMPX_VID_PULSAR {
        (50, 32000, 10)
    } else {
        (50, 26000, 50)
    };

    ConfigurableMouseDevice {
        id: format!("{COMPX_DRIVER_ID}:{vid:04X}:{pid:04X}:{path}"),
        driver_id: COMPX_DRIVER_ID.into(),
        brand: brand.into(),
        model_name,
        vid_pid: format!("{vid:04X}:{pid:04X}"),
        transport: "USB / 2.4GHz".into(),
        supports_dpi: true,
        supports_dpi_stages: true,
        max_dpi_stages: 6,
        dpi_min,
        dpi_max,
        dpi_step,
        current_dpi,
        active_stage,
        dpi_stages,
        supports_polling_rate: true,
        polling_rate_hz,
        supported_polling_rates: vec![125, 250, 500, 1000, 2000, 4000, 8000],
        supports_backlight: false,
        backlight_level: None,
        settings_read_live,
    }
}

fn detect_compx_mice(api: &HidApi) -> Vec<ConfigurableMouseDevice> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        if !is_compx_supported(vid, pid)
            || info.usage_page() != COMPX_USAGE_PAGE
            || info.usage() != COMPX_USAGE
        {
            continue;
        }
        let path_str = info.path().to_string_lossy().into_owned();
        let phys = physical_device_key(vid, pid, info.serial_number(), &path_str);
        if seen.contains(&phys) {
            continue;
        }
        if let Ok(dev) = api.open_path(info.path()) {
            seen.insert(phys);
            out.push(query_compx_mouse(
                &dev,
                vid,
                pid,
                path_str,
                info.product_string(),
            ));
        }
    }
    out
}

fn parse_compx_device_id(device_id: &str) -> Result<(u16, u16, String), String> {
    let rest = device_id
        .strip_prefix(&format!("{COMPX_DRIVER_ID}:"))
        .ok_or_else(|| format!("Invalid CompX device id: {device_id}"))?;
    let mut parts = rest.splitn(3, ':');
    let vid_str = parts.next().ok_or("Missing CompX VID")?;
    let pid_str = parts.next().ok_or("Missing CompX PID")?;
    let path = parts.next().ok_or("Missing CompX path")?;
    let vid =
        u16::from_str_radix(vid_str, 16).map_err(|_| format!("Invalid CompX VID: {vid_str}"))?;
    let pid =
        u16::from_str_radix(pid_str, 16).map_err(|_| format!("Invalid CompX PID: {pid_str}"))?;
    Ok((vid, pid, path.to_string()))
}

fn apply_compx_dpi(
    api: &HidApi,
    device_id: &str,
    dpi: u16,
    stages: Option<Vec<u16>>,
    active_stage: Option<u8>,
) -> Result<ConfigurableMouseDevice, String> {
    let (vid, pid, path) = parse_compx_device_id(device_id)?;
    let dev = open_path(api, &path, "CompX HID mouse")?;
    let usb_name = api
        .device_list()
        .find(|d| d.path().to_string_lossy() == path)
        .and_then(|d| d.product_string().map(str::to_string));

    let encode = |d: u16| -> Result<[u8; 4], String> {
        if vid == COMPX_VID_PULSAR {
            let step = if d >= 30100 {
                100
            } else if d >= 10050 {
                50
            } else {
                10
            };
            let q = ((d.saturating_add(step / 2) / step) * step).clamp(10, 32000);
            pulsar_encode_dpi(q)
        } else {
            let q = ((d.saturating_add(25) / 50) * 50).clamp(50, 26000);
            pulsar_vgn_encode_dpi(q)
        }
    };

    if let Some(stage_list) = stages.filter(|s| !s.is_empty()) {
        let count = stage_list.len().min(6);
        let active = active_stage.unwrap_or(0).min((count - 1) as u8);
        let count_pkt = compx_build_write_scalar(0x0002, count as u8);
        dev.write(&count_pkt)
            .map_err(|e| format!("CompX stage count write failed: {e}"))?;
        let active_pkt = compx_build_write_scalar(0x0004, active);
        dev.write(&active_pkt)
            .map_err(|e| format!("CompX active stage write failed: {e}"))?;
        for (i, &stage_dpi) in stage_list.iter().take(6).enumerate() {
            let encoded = encode(stage_dpi)?;
            let pkt = compx_build_write_flash(12 + (i as u16) * 4, &encoded);
            dev.write(&pkt)
                .map_err(|e| format!("CompX DPI stage {i} write failed: {e}"))?;
        }
    } else {
        let stage = active_stage.unwrap_or(0).min(5);
        let encoded = encode(dpi)?;
        let pkt = compx_build_write_flash(12 + u16::from(stage) * 4, &encoded);
        dev.write(&pkt)
            .map_err(|e| format!("CompX DPI write failed: {e}"))?;
        if active_stage.is_some() {
            let active_pkt = compx_build_write_scalar(0x0004, stage);
            dev.write(&active_pkt)
                .map_err(|e| format!("CompX active stage write failed: {e}"))?;
        }
    }

    Ok(query_compx_mouse(&dev, vid, pid, path, usb_name.as_deref()))
}

fn apply_compx_polling(
    api: &HidApi,
    device_id: &str,
    hz: u16,
) -> Result<ConfigurableMouseDevice, String> {
    let code = pulsar_encode_polling_rate(hz)?;
    let (vid, pid, path) = parse_compx_device_id(device_id)?;
    let dev = open_path(api, &path, "CompX HID mouse")?;
    let usb_name = api
        .device_list()
        .find(|d| d.path().to_string_lossy() == path)
        .and_then(|d| d.product_string().map(str::to_string));

    let pkt = compx_build_write_scalar(0x0000, code);
    dev.write(&pkt)
        .map_err(|e| format!("CompX polling rate write failed: {e}"))?;

    Ok(query_compx_mouse(&dev, vid, pid, path, usb_name.as_deref()))
}

// ============================================================================
// Public Registry Entry Points
// ============================================================================

/// Scans all connected mice supported by native vendor DPI/polling protocols.
pub fn list_configurable_mice() -> Vec<ConfigurableMouseDevice> {
    let mut devices = Vec::new();
    if let Some(bloody) = detect_bloody_device() {
        devices.push(bloody);
    }

    let hid_devices = with_shared_hid_api(|api| {
        let mut list = Vec::new();
        list.extend(detect_logitech_mice(api));
        list.extend(detect_razer_mice(api));
        list.extend(detect_steelseries_mice(api));
        list.extend(detect_asus_rog_mice(api));
        list.extend(detect_compx_mice(api));
        Ok(list)
    });

    match hid_devices {
        Ok(list) => devices.extend(list),
        Err(e) => log::warn!("Configurable mouse HID scan failed: {e}"),
    }
    devices
}

/// Applies DPI (or DPI stages) to a specific mouse identified by `device_id`.
pub fn apply_native_mouse_dpi(
    device_id: &str,
    dpi: u16,
    stages: Option<Vec<u16>>,
    active_stage: Option<u8>,
) -> Result<ConfigurableMouseDevice, String> {
    if device_id.starts_with(&format!("{BLOODY_DRIVER_ID}:")) {
        return apply_bloody_dpi_for_registry(dpi, stages, active_stage);
    }

    with_shared_hid_api(|api| {
        if device_id.starts_with(&format!("{LOGITECH_HIDPP_DRIVER_ID}:")) {
            apply_logitech_dpi(api, device_id, dpi)
        } else if device_id.starts_with(&format!("{RAZER_SETTINGS_DRIVER_ID}:")) {
            apply_razer_dpi(api, device_id, dpi, stages, active_stage)
        } else if device_id.starts_with(&format!("{STEELSERIES_SETTINGS_DRIVER_ID}:")) {
            apply_steelseries_dpi(api, device_id, dpi, stages, active_stage)
        } else if device_id.starts_with(&format!("{ASUS_ROG_DRIVER_ID}:")) {
            apply_asus_rog_dpi(api, device_id, dpi, stages, active_stage)
        } else if device_id.starts_with(&format!("{COMPX_DRIVER_ID}:")) {
            apply_compx_dpi(api, device_id, dpi, stages, active_stage)
        } else {
            Err(format!("Unknown configurable mouse device id: {device_id}"))
        }
    })
}

/// Applies polling rate (`hz`) to a specific mouse identified by `device_id`.
pub fn apply_native_mouse_polling(
    device_id: &str,
    hz: u16,
) -> Result<ConfigurableMouseDevice, String> {
    if device_id.starts_with(&format!("{BLOODY_DRIVER_ID}:")) {
        let status = BloodyController::new().apply_polling_rate(hz)?;
        return Ok(bloody_status_to_device(status));
    }

    with_shared_hid_api(|api| {
        if device_id.starts_with(&format!("{LOGITECH_HIDPP_DRIVER_ID}:")) {
            apply_logitech_polling(api, device_id, hz)
        } else if device_id.starts_with(&format!("{RAZER_SETTINGS_DRIVER_ID}:")) {
            apply_razer_polling(api, device_id, hz)
        } else if device_id.starts_with(&format!("{STEELSERIES_SETTINGS_DRIVER_ID}:")) {
            apply_steelseries_polling(api, device_id, hz)
        } else if device_id.starts_with(&format!("{ASUS_ROG_DRIVER_ID}:")) {
            apply_asus_rog_polling(api, device_id, hz)
        } else if device_id.starts_with(&format!("{COMPX_DRIVER_ID}:")) {
            apply_compx_polling(api, device_id, hz)
        } else {
            Err(format!("Unknown configurable mouse device id: {device_id}"))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drivers::razer::razer_calculate_crc;

    #[test]
    fn configurable_mouse_device_serde_defaults() {
        let dev: ConfigurableMouseDevice = serde_json::from_str("{}").unwrap();
        assert!(dev.supports_dpi);
        assert!(dev.supports_polling_rate);
        assert_eq!(dev.dpi_min, 100);
        assert_eq!(dev.dpi_max, 16000);
        assert_eq!(dev.dpi_step, 50);
        assert_eq!(dev.supported_polling_rates, vec![125, 250, 500, 1000]);
        assert!(!dev.settings_read_live);
    }

    #[test]
    fn golden_logitech_hidpp20_packets_and_parsers() {
        assert_eq!(
            hidpp20_build_short(0xFF, 0x00, 0x00, [0x22, 0x01, 0x00]),
            [0x10, 0xFF, 0x00, 0x0A, 0x22, 0x01, 0x00]
        );

        let mut expected_long = [0u8; 20];
        expected_long[..7].copy_from_slice(&[0x11, 0x01, 0x05, 0x3A, 0x00, 0x06, 0x40]);
        assert_eq!(
            hidpp20_build_long(0x01, 0x05, 0x30, &[0x00, 0x06, 0x40]),
            expected_long
        );

        // DPI list with min=100, step=50 (0xE032 = 0xE000 + 50), max=25600 (0x6400)
        let mut dpi_list_resp = [0u8; 20];
        dpi_list_resp[..11].copy_from_slice(&[
            0x11, 0xFF, 0x05, 0x1A, 0x00, 0x00, 0x64, 0xE0, 0x32, 0x64, 0x00,
        ]);
        let params = hidpp20_parse_response(&dpi_list_resp, 0xFF, 0x05, 0x10).unwrap();
        assert_eq!(hidpp20_parse_dpi_list(params), (100, 25600, 50));

        let mut cur_dpi_resp = [0u8; 20];
        cur_dpi_resp[..9].copy_from_slice(&[0x11, 0xFF, 0x05, 0x2A, 0x00, 0x03, 0x20, 0x03, 0x20]);
        let cur_params = hidpp20_parse_response(&cur_dpi_resp, 0xFF, 0x05, 0x20).unwrap();
        assert_eq!(hidpp20_parse_current_dpi(cur_params), Some(800));

        // Report rate bitflags: bit 0 (1ms=1000Hz), bit 1 (2ms=500Hz), bit 3 (4ms=250Hz), bit 7 (8ms=125Hz)
        assert_eq!(
            hidpp20_parse_report_rate_list(0x8B),
            vec![125, 250, 500, 1000]
        );
        assert_eq!(hidpp20_parse_report_rate_list(0x03), vec![500, 1000]);
        assert_eq!(hidpp20_parse_report_rate(1), Some(1000));
        assert_eq!(hidpp20_parse_report_rate(2), Some(500));
        assert_eq!(hidpp20_parse_report_rate(4), Some(250));
        assert_eq!(hidpp20_parse_report_rate(8), Some(125));
        assert_eq!(hidpp20_parse_report_rate(0), None);
        assert_eq!(hidpp20_encode_set_report_rate(1000), Ok(1));
        assert_eq!(hidpp20_encode_set_report_rate(125), Ok(8));
        assert!(hidpp20_encode_set_report_rate(2000).is_err());
    }

    #[test]
    fn golden_razer_dpi_and_polling_packets() {
        let get_dpi = razer_build_get_dpi_report(0x1F);
        assert_eq!(get_dpi[2], 0x1F);
        assert_eq!(get_dpi[6], 0x07);
        assert_eq!(get_dpi[7], 0x04);
        assert_eq!(get_dpi[8], 0x85);
        assert_eq!(get_dpi[9], 0x01);
        assert_eq!(get_dpi[89], razer_calculate_crc(&get_dpi));

        let mut get_dpi_resp = get_dpi;
        get_dpi_resp[1] = 0x02;
        get_dpi_resp[10] = 0x06;
        get_dpi_resp[11] = 0x40; // 1600
        assert_eq!(razer_parse_get_dpi_response(&get_dpi_resp), Some(1600));

        let set_dpi = razer_build_set_dpi_report(0x3F, 1600);
        assert_eq!(set_dpi[2], 0x3F);
        assert_eq!(set_dpi[6], 0x07);
        assert_eq!(set_dpi[7], 0x04);
        assert_eq!(set_dpi[8], 0x05);
        assert_eq!(&set_dpi[9..16], &[0x01, 0x06, 0x40, 0x06, 0x40, 0x00, 0x00]);
        assert_eq!(set_dpi[89], razer_calculate_crc(&set_dpi));

        let stages = razer_build_set_dpi_stages_report(0x1F, &[800, 1600], 1).unwrap();
        assert_eq!(stages[6], 0x26);
        assert_eq!(stages[7], 0x04);
        assert_eq!(stages[8], 0x06);
        assert_eq!(&stages[9..12], &[0x01, 0x02, 0x02]);
        assert_eq!(&stages[12..19], &[0x00, 0x03, 0x20, 0x03, 0x20, 0x00, 0x00]);
        assert_eq!(&stages[19..26], &[0x01, 0x06, 0x40, 0x06, 0x40, 0x00, 0x00]);
        assert_eq!(stages[89], razer_calculate_crc(&stages));

        let leg_poll = razer_build_set_polling_legacy_report(0x3F, 500).unwrap();
        assert_eq!(leg_poll[6], 0x01);
        assert_eq!(leg_poll[7], 0x00);
        assert_eq!(leg_poll[8], 0x05);
        assert_eq!(leg_poll[9], 0x02);
        assert_eq!(leg_poll[89], razer_calculate_crc(&leg_poll));

        let mut leg_resp = razer_build_get_polling_legacy_report(0x3F);
        leg_resp[1] = 0x02;
        leg_resp[9] = 0x08;
        assert_eq!(
            razer_parse_get_polling_legacy_response(&leg_resp),
            Some(125)
        );

        let ext_poll = razer_build_set_polling_ext_report(0x1F, 4000).unwrap();
        assert_eq!(ext_poll[6], 0x02);
        assert_eq!(ext_poll[7], 0x00);
        assert_eq!(ext_poll[8], 0x40);
        assert_eq!(&ext_poll[9..11], &[0x00, 0x02]);
        assert_eq!(ext_poll[89], razer_calculate_crc(&ext_poll));

        let mut ext_resp = razer_build_get_polling_ext_report(0x1F);
        ext_resp[1] = 0x02;
        ext_resp[10] = 0x01;
        assert_eq!(razer_parse_get_polling_ext_response(&ext_resp), Some(8000));
        assert!(lookup_razer_mouse_meta(0x00B6).unwrap().extended_8k);
        assert!(lookup_razer_mouse_meta(0x0084).is_some());
    }

    #[test]
    fn golden_steelseries_rivalcfg_packets() {
        assert_eq!(truemove_core_dpi_byte(200), Ok(0x04));
        assert_eq!(truemove_core_dpi_byte(800), Ok(0x12));
        assert_eq!(truemove_core_dpi_byte(1600), Ok(0x24));
        assert_eq!(truemove_core_dpi_byte(8500), Ok(0xC5));
        assert_eq!(pmw3326_dpi_byte(7200), Ok(0xA7));

        // Rival 3
        assert_eq!(
            steelseries_build_dpi_packets(SteelSeriesProfileKind::Rival3, &[800, 1600], 1).unwrap(),
            vec![vec![0x00, 0x0B, 0x00, 0x02, 0x02, 0x12, 0x24]]
        );
        assert_eq!(
            steelseries_build_polling_packet(SteelSeriesProfileKind::Rival3, 500).unwrap(),
            vec![0x00, 0x04, 0x00, 0x02]
        );
        assert_eq!(
            steelseries_build_save_packet(SteelSeriesProfileKind::Rival3),
            vec![0x00, 0x09, 0x00]
        );

        // Aerox 3
        assert_eq!(
            steelseries_build_dpi_packets(SteelSeriesProfileKind::Aerox3, &[400, 800], 0).unwrap(),
            vec![vec![0x00, 0x2D, 0x02, 0x01, 0x08, 0x12]]
        );
        assert_eq!(
            steelseries_build_polling_packet(SteelSeriesProfileKind::Aerox3, 1000).unwrap(),
            vec![0x00, 0x2B, 0x01]
        );
        assert_eq!(
            steelseries_build_save_packet(SteelSeriesProfileKind::Aerox3),
            vec![0x00, 0x11, 0x00]
        );

        // Rival 110 (33-byte buffer = report id 0x00 + 32-byte padded report)
        let r110 = steelseries_build_dpi_packets(SteelSeriesProfileKind::Rival110, &[800, 1600], 0)
            .unwrap();
        assert_eq!(r110.len(), 2);
        assert_eq!(r110[0].len(), 33);
        assert_eq!(&r110[0][..4], &[0x00, 0x03, 0x01, 0x12]);
        assert_eq!(&r110[1][..4], &[0x00, 0x03, 0x02, 0x24]);

        // Rival 310
        assert_eq!(
            steelseries_build_dpi_packets(SteelSeriesProfileKind::Rival310, &[800, 1600], 0)
                .unwrap(),
            vec![
                vec![0x00, 0x53, 0x00, 0x01, 0x07, 0x00, 0x42],
                vec![0x00, 0x53, 0x00, 0x02, 0x0F, 0x00, 0x42],
            ]
        );

        // Sensei Ten (count_flag = (1 << count) - 1, u16_le(dpi / 50))
        assert_eq!(
            steelseries_build_dpi_packets(SteelSeriesProfileKind::SenseiTen, &[800, 1600, 3200], 1)
                .unwrap(),
            vec![vec![0x00, 0x55, 0x00, 0x07, 0x02, 16, 0, 32, 0, 64, 0]]
        );
        assert_eq!(
            steelseries_build_save_packet(SteelSeriesProfileKind::SenseiTen),
            vec![0x00, 0x59, 0x00]
        );

        // Prime (0-based active)
        assert_eq!(
            steelseries_build_dpi_packets(SteelSeriesProfileKind::Prime, &[800, 1600], 1).unwrap(),
            vec![vec![0x00, 0x61, 0x02, 0x01, 16, 0, 32, 0]]
        );
        assert_eq!(
            steelseries_build_polling_packet(SteelSeriesProfileKind::Prime, 125).unwrap(),
            vec![0x00, 0x5D, 0x04]
        );
        assert_eq!(
            steelseries_build_save_packet(SteelSeriesProfileKind::Prime),
            vec![0x00, 0x59]
        );
    }

    #[test]
    fn golden_asus_rog_packets_and_parsers() {
        let dpi_pkt = asus_rog_build_set_dpi_packet(1, 1600).unwrap();
        assert_eq!(&dpi_pkt[..7], &[0x00, 0x51, 0x31, 0x01, 0x00, 0x1F, 0x00]);

        let active_pkt = asus_rog_build_active_stage_packet(2);
        assert_eq!(&active_pkt[..6], &[0x00, 0x51, 0x31, 0x09, 0x00, 0x03]);

        let poll_pkt = asus_rog_build_polling_packet(1000).unwrap();
        assert_eq!(&poll_pkt[..6], &[0x00, 0x51, 0x31, 0x04, 0x00, 0x03]);

        let save_pkt = asus_rog_build_save_packet();
        assert_eq!(&save_pkt[..3], &[0x00, 0x50, 0x03]);

        let mut settings_reply = [0u8; 64];
        settings_reply[..3].copy_from_slice(&[0x12, 0x04, 0x00]);
        // Stages: 400 (7), 800 (15), 1600 (31), 3200 (63)
        settings_reply[4..6].copy_from_slice(&7u16.to_le_bytes());
        settings_reply[6..8].copy_from_slice(&15u16.to_le_bytes());
        settings_reply[8..10].copy_from_slice(&31u16.to_le_bytes());
        settings_reply[10..12].copy_from_slice(&63u16.to_le_bytes());
        settings_reply[12] = 0x02; // 500 Hz
        assert_eq!(
            asus_rog_parse_settings_reply(&settings_reply),
            Some((vec![400, 800, 1600, 3200], 500))
        );

        let mut profile_reply = [0u8; 64];
        profile_reply[..3].copy_from_slice(&[0x12, 0x00, 0x00]);
        profile_reply[11] = 2; // 1-based stage 2 -> 0-based index 1
        assert_eq!(asus_rog_parse_profile_reply(&profile_reply), Some(1));
    }

    #[test]
    fn golden_compx_report8_pulsar_vgn_hator_codecs() {
        let read_pkt = compx_build_read_flash(0x000C, 4);
        assert_eq!(read_pkt[0], 0x08);
        assert_eq!(read_pkt[1], 0x08);
        assert_eq!(read_pkt[3], 0x00);
        assert_eq!(read_pkt[4], 0x0C);
        assert_eq!(read_pkt[5], 0x04);
        assert_eq!(compx_checksum(&read_pkt[..16]), read_pkt[16]);
        assert_eq!(read_pkt[16], 0x55u8.wrapping_sub(0x08 + 0x08 + 0x0C + 0x04));

        // Pulsar 0x3710 DPI encoding (800 -> raw 79 = 0x4F, flags 0, csum 0xB7)
        let pulsar_800 = pulsar_encode_dpi(800).unwrap();
        assert_eq!(pulsar_800, [0x4F, 0x4F, 0x00, 0xB7]);
        assert_eq!(pulsar_decode_dpi(&pulsar_800), Some(800));

        let pulsar_12000 = pulsar_encode_dpi(12000).unwrap();
        assert_eq!(pulsar_decode_dpi(&pulsar_12000), Some(12000));
        let pulsar_31000 = pulsar_encode_dpi(31000).unwrap();
        assert_eq!(pulsar_decode_dpi(&pulsar_31000), Some(31000));

        // VGN / Lamzu / Hator 0x3554 / 0x379A 50-step DPI encoding (800 -> 15 = 0x0F, flags 0, csum 0x37)
        let vgn_800 = pulsar_vgn_encode_dpi(800).unwrap();
        assert_eq!(vgn_800, [0x0F, 0x0F, 0x00, 0x37]);
        assert_eq!(pulsar_vgn_decode_dpi(&vgn_800), Some(800));

        let vgn_16000 = pulsar_vgn_encode_dpi(16000).unwrap();
        assert_eq!(pulsar_vgn_decode_dpi(&vgn_16000), Some(16000));

        // Polling rates (125..8000)
        for (hz, code) in [
            (125u16, 8u8),
            (250, 4),
            (500, 2),
            (1000, 1),
            (2000, 16),
            (4000, 32),
            (8000, 64),
        ] {
            assert_eq!(pulsar_encode_polling_rate(hz), Ok(code));
            assert_eq!(pulsar_decode_polling_rate(code), Some(hz));
        }

        // Write scalar packet + read flash parser roundtrip
        let write_poll = compx_build_write_scalar(0x0000, 1);
        assert_eq!(
            &write_poll[..8],
            &[0x08, 0x07, 0x00, 0x00, 0x00, 0x02, 0x01, 0x54]
        );
        assert_eq!(compx_checksum(&write_poll[..16]), write_poll[16]);

        let mut read_reply = compx_build_packet(COMPX_CMD_READ_FLASH, 0x000C, 4, &vgn_800);
        read_reply[16] = compx_checksum(&read_reply[..16]);
        let parsed = compx_parse_read_flash(&read_reply, 0x000C, 4).unwrap();
        assert_eq!(pulsar_vgn_decode_dpi(parsed), Some(800));
    }
}
