use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::ffi::CString;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

pub const BLOODY_VID: u16 = 0x09DA;

const A4TECH_REPORT_ID: u8 = 0x07;
const BACKLIGHT_OPCODE: u8 = 0x11;
const BACKLIGHT_WRITE: u8 = 0x80;
const BACKLIGHT_READ: u8 = 0x00;
const REPORT_LEN: usize = 72;
const BLOODY_SETTLE_DELAY: Duration = Duration::from_millis(25);

pub const BLOODY_DPI_MIN: u16 = 100;
pub const BLOODY_DPI_MAX: u16 = 10000;
pub const BLOODY_DPI_STEP: u16 = 100;
pub const BLOODY_POLLING_RATES: [u16; 4] = [125, 250, 500, 1000];

const BLOODY_OP_SENSITIVITY: u8 = 0x02;
const BLOODY_OP_DEVICE_STATUS: u8 = 0x05;
const BLOODY_OP_SAVE: u8 = 0x0A;
const BLOODY_OP_SET_DPI: u8 = 0x0D;
const BLOODY_OP_POLLING: u8 = 0x0E;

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct BloodyStatus {
    pub connected: bool,
    pub model: String,
    pub pid_hex: String,
    pub brightness: Option<u8>, // 0..=3
    pub dpi_stages: Vec<u16>,
    pub active_stage: Option<u8>,
    pub current_dpi: Option<u16>,
    pub polling_rate_hz: Option<u16>,
    pub dpi_min: u16,
    pub dpi_max: u16,
    pub dpi_step: u16,
    pub supported_polling_rates: Vec<u16>,
    pub settings_read_live: bool,
}

impl Default for BloodyStatus {
    fn default() -> Self {
        Self {
            connected: false,
            model: "A4Tech Bloody".into(),
            pid_hex: String::new(),
            brightness: None,
            dpi_stages: Vec::new(),
            active_stage: None,
            current_dpi: None,
            polling_rate_hz: None,
            dpi_min: BLOODY_DPI_MIN,
            dpi_max: BLOODY_DPI_MAX,
            dpi_step: BLOODY_DPI_STEP,
            supported_polling_rates: BLOODY_POLLING_RATES.to_vec(),
            settings_read_live: false,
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
        0x1865 => Some("Bloody W70 Max"),
        0x79EF => Some("Bloody W70 Max"),
        0x56DC => Some("Bloody R90 Plus"),
        0xFA38 => Some("Bloody R36 Ultra"),
        0x2268 => Some("Bloody P85"),
        0x90C0 => Some("Bloody A60"),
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

fn strip_report_id(resp: &[u8]) -> &[u8] {
    if resp.first() == Some(&A4TECH_REPORT_ID) {
        &resp[1..]
    } else {
        resp
    }
}

/// Rounds DPI to the nearest 100 and clamps it to `[100, 10000]`.
pub fn quantize_bloody_dpi(dpi: u16) -> u16 {
    ((dpi.saturating_add(50) / BLOODY_DPI_STEP) * BLOODY_DPI_STEP)
        .clamp(BLOODY_DPI_MIN, BLOODY_DPI_MAX)
}

/// Encodes a Bloody DPI (`100..=10000`) into the verified non-linear raw step byte.
pub fn bloody_dpi_to_raw_step(dpi: u16) -> Result<u8, String> {
    if !(BLOODY_DPI_MIN..=BLOODY_DPI_MAX).contains(&dpi) {
        return Err(format!(
            "Bloody DPI {dpi} out of range ({BLOODY_DPI_MIN}..={BLOODY_DPI_MAX})"
        ));
    }
    let quantized = quantize_bloody_dpi(dpi);
    let input = usize::from(quantized / BLOODY_DPI_STEP);
    let x = (0..input).filter(|i| i % 3 == 1).count();
    let y = input.saturating_sub(x).saturating_sub(1);
    Ok((0x01 + 3 * x + 2 * y) as u8)
}

/// Encodes a polling rate in Hz (`125`, `250`, `500`, `1000`) into the Bloody wire code.
pub fn bloody_hz_to_polling_code(hz: u16) -> Result<u8, String> {
    match hz {
        1000 => Ok(0x01),
        500 => Ok(0x02),
        250 => Ok(0x04),
        125 => Ok(0x08),
        _ => Err(format!(
            "Unsupported Bloody polling rate {hz} Hz (expected 125, 250, 500, or 1000)"
        )),
    }
}

/// Decodes a Bloody polling rate wire code into Hz.
pub fn bloody_polling_code_to_hz(code: u8) -> Option<u16> {
    match code {
        0x01 => Some(1000),
        0x02 => Some(500),
        0x04 => Some(250),
        0x08 => Some(125),
        _ => None,
    }
}

/// Builds the 72-byte Feature Report `0x07` sensitivity query (`0x02`).
pub fn build_sensitivity_query_report() -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_SENSITIVITY;
    buf[3] = 0x2A;
    buf[5] = 0x60;
    buf
}

/// Parses a Bloody sensitivity query (`0x02`) response into `(stages, active_stage, current_dpi)`.
pub fn parse_sensitivity_response(resp: &[u8]) -> Option<(Vec<u16>, u8, u16)> {
    let bytes = strip_report_id(resp);
    if bytes.len() < 49
        || bytes[0] != BLOODY_OP_SENSITIVITY
        || (bytes[2] != 0x2A && bytes[2] != 0x00)
    {
        return None;
    }
    if bytes[19] == 0 && bytes[20] == 0 {
        return None;
    }

    let total_stages = (usize::from(bytes[15]) + 1).clamp(1, 5);
    let active_stage = usize::from(bytes[17]).min(total_stages - 1) as u8;

    let mut stages = Vec::with_capacity(5);
    for i in 0..5 {
        let step = bytes[19 + i * 6 + 1];
        if step == 0 {
            if i < total_stages {
                return None;
            }
            break;
        }
        stages.push(u16::from(step) * 50);
    }

    if stages.len() < total_stages {
        return None;
    }
    stages.truncate(total_stages);
    let current_dpi = stages[usize::from(active_stage)];
    Some((stages, active_stage, current_dpi))
}

/// Builds the 72-byte Feature Report `0x07` device status query (`0x05`).
pub fn build_device_status_query_report() -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_DEVICE_STATUS;
    buf
}

/// Parses a Bloody device status (`0x05`) response into `(dpi, active_stage, modes_enabled)`.
pub fn parse_device_status_response(resp: &[u8]) -> Option<(u16, u8, u8)> {
    let bytes = strip_report_id(resp);
    if bytes.len() < 12 || bytes[0] != BLOODY_OP_DEVICE_STATUS {
        return None;
    }
    let dpi = u16::from_le_bytes([bytes[9], bytes[10]]);
    if dpi == 0 || dpi > 20000 {
        return None;
    }
    let active_stage = bytes[8].min(4);
    let modes_enabled = (usize::from(bytes[7]) + 1).clamp(1, 5) as u8;
    Some((dpi, active_stage, modes_enabled))
}

/// Builds the 72-byte Feature Report `0x07` polling rate query (`0x0E`).
pub fn build_polling_query_report() -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_POLLING;
    buf
}

/// Parses a Bloody polling rate (`0x0E`) response into Hz.
pub fn parse_polling_response(resp: &[u8]) -> Option<u16> {
    let bytes = strip_report_id(resp);
    if bytes.len() < 15 || bytes[0] != BLOODY_OP_POLLING {
        return None;
    }
    bloody_polling_code_to_hz(bytes[14]).or_else(|| bloody_polling_code_to_hz(bytes[13]))
}

/// Builds the 72-byte Feature Report `0x07` sensitivity table write (`0x02`),
/// optionally preserving unrelated firmware bytes from a prior `0x02` reply.
pub fn build_sensitivity_set_report(
    stages: &[u16],
    active_stage: u8,
    base_reply: Option<&[u8]>,
) -> Result<[u8; REPORT_LEN], String> {
    if stages.is_empty() {
        return Err("Bloody DPI stages must contain at least 1 stage".into());
    }

    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;

    let copied_base = base_reply.and_then(|reply| {
        let src = strip_report_id(reply);
        (src.len() >= 25).then_some(src)
    });
    if let Some(src) = copied_base {
        let copy_len = src.len().min(REPORT_LEN - 1);
        buf[1..1 + copy_len].copy_from_slice(&src[..copy_len]);
    } else {
        buf[1] = BLOODY_OP_SENSITIVITY;
        buf[3] = 0x2A;
        buf[5] = 0x60;
    }

    buf[1] = BLOODY_OP_SENSITIVITY;
    buf[8] = 0xFF;
    buf[9] = 0xFF;

    let total = stages.len().clamp(1, 5) as u8;
    let active = active_stage.min(total - 1);
    buf[1 + 15] = total - 1;
    buf[1 + 17] = active;

    for (i, &raw_dpi) in stages.iter().take(5).enumerate() {
        let dpi = quantize_bloody_dpi(raw_dpi);
        let step = bloody_dpi_to_raw_step(dpi)?;
        let dpi_step = (dpi / 50).clamp(1, 255) as u8;
        let off = 1 + 19 + i * 6;
        buf[off] = step;
        buf[off + 1] = dpi_step;
        buf[off + 2] = step;
        buf[off + 3] = dpi_step;
        buf[off + 4] = 0;
        buf[off + 5] = 0;
    }

    Ok(buf)
}

/// Builds the 72-byte Feature Report `0x07` live DPI & polling rate write (`0x0D`).
pub fn build_set_dpi_report(
    dpi: u16,
    active_stage: u8,
    total_stages: u8,
    polling_hz: u16,
) -> Result<[u8; REPORT_LEN], String> {
    let raw_step = bloody_dpi_to_raw_step(dpi)?;
    let polling_code = bloody_hz_to_polling_code(polling_hz)?;
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_SET_DPI;
    buf[1 + 7] = total_stages.clamp(1, 5) - 1;
    buf[1 + 8] = active_stage.min(4);
    buf[1 + 9] = 0x40;
    buf[1 + 10] = 0x40;
    buf[1 + 11] = raw_step;
    buf[1 + 12] = polling_code;
    Ok(buf)
}

/// Builds the 72-byte Feature Report `0x07` save-to-flash command (`0x0A`).
pub fn build_save_report() -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_SAVE;
    buf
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

    fn send_feature_with_fallback(
        dev: &HidDevice,
        payload: &[u8; REPORT_LEN],
    ) -> Result<(), String> {
        let mut last_err = String::from("No HID report length accepted Bloody Feature Report 0x07");
        // Different Bloody models declare Feature Report 0x07 as 72, 65, or 64 bytes on Windows
        for &len in &[72usize, 65usize, 64usize] {
            match dev.send_feature_report(&payload[..len]) {
                Ok(()) => return Ok(()),
                Err(e) => last_err = e.to_string(),
            }
        }
        Err(last_err)
    }

    fn try_write_report(dev: &HidDevice, payload: &[u8; REPORT_LEN]) -> Result<(), String> {
        match Self::send_feature_with_fallback(dev, payload) {
            Ok(()) => Ok(()),
            Err(last_err) => {
                // Fallback: some Bloody A-series firmwares accept Output Report write()
                if dev.write(&payload[..65]).is_ok() || dev.write(&payload[..64]).is_ok() {
                    Ok(())
                } else {
                    Err(last_err)
                }
            }
        }
    }

    fn query_feature_report(
        dev: &HidDevice,
        req: &[u8; REPORT_LEN],
    ) -> Option<([u8; REPORT_LEN], usize)> {
        Self::send_feature_with_fallback(dev, req).ok()?;
        thread::sleep(BLOODY_SETTLE_DELAY);
        let mut resp = [0u8; REPORT_LEN];
        resp[0] = A4TECH_REPORT_ID;
        let n = dev.get_feature_report(&mut resp).ok()?;
        Some((resp, n))
    }

    fn read_settings_on_device(
        dev: &HidDevice,
    ) -> (Vec<u16>, Option<u8>, Option<u16>, Option<u16>, bool) {
        let mut dpi_stages = Vec::new();
        let mut active_stage = None;
        let mut current_dpi = None;
        let mut polling_rate_hz = None;
        let mut settings_read_live = false;

        let sens_req = build_sensitivity_query_report();
        if let Some((resp, n)) = Self::query_feature_report(dev, &sens_req) {
            if let Some((stages, active, cur)) = parse_sensitivity_response(&resp[..n]) {
                dpi_stages = stages;
                active_stage = Some(active);
                current_dpi = Some(cur);
                settings_read_live = true;
            }
        }

        if current_dpi.is_none() {
            let status_req = build_device_status_query_report();
            if let Some((resp, n)) = Self::query_feature_report(dev, &status_req) {
                if let Some((dpi, active, _modes)) = parse_device_status_response(&resp[..n]) {
                    current_dpi = Some(dpi);
                    active_stage = Some(active);
                    settings_read_live = true;
                }
            }
        }

        let poll_req = build_polling_query_report();
        if let Some((resp, n)) = Self::query_feature_report(dev, &poll_req) {
            if let Some(hz) = parse_polling_response(&resp[..n]) {
                polling_rate_hz = Some(hz);
                settings_read_live = true;
            }
        }

        (
            dpi_stages,
            active_stage,
            current_dpi,
            polling_rate_hz,
            settings_read_live,
        )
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

    fn read_status_in_cache(cache: &mut HidCache) -> BloodyStatus {
        if let Err(e) = cache.api.refresh_devices() {
            log::debug!("Bloody HID refresh_devices failed: {e}");
        }

        let candidates = sorted_candidates(&cache.api);
        if candidates.is_empty() {
            cache.preferred_feature_path = None;
            return BloodyStatus::default();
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
        let mut dpi_stages = Vec::new();
        let mut active_stage = None;
        let mut current_dpi = None;
        let mut polling_rate_hz = None;
        let mut settings_read_live = false;

        if let Some(path) = cache.preferred_feature_path.clone() {
            if let Ok(dev) = cache.api.open_path(&path) {
                brightness = Self::try_read_brightness(&dev, &req);
                let (stages, active, cur, hz, live) = Self::read_settings_on_device(&dev);
                if brightness.is_some() || live {
                    dpi_stages = stages;
                    active_stage = active;
                    current_dpi = cur;
                    polling_rate_hz = hz;
                    settings_read_live = live;
                } else {
                    log::debug!(
                        "Cached Bloody feature path did not return brightness or settings; re-scanning"
                    );
                    cache.preferred_feature_path = None;
                }
            } else {
                cache.preferred_feature_path = None;
            }
        }

        if cache.preferred_feature_path.is_none() {
            for path in candidate_paths {
                if let Ok(dev) = cache.api.open_path(&path) {
                    let b = Self::try_read_brightness(&dev, &req);
                    let (stages, active, cur, hz, live) = Self::read_settings_on_device(&dev);
                    if b.is_some() || live {
                        cache.preferred_feature_path = Some(path);
                        brightness = b;
                        dpi_stages = stages;
                        active_stage = active;
                        current_dpi = cur;
                        polling_rate_hz = hz;
                        settings_read_live = live;
                        break;
                    }
                }
            }
        }

        BloodyStatus {
            connected: true,
            model,
            pid_hex: format_pid_hex(pid),
            brightness,
            dpi_stages,
            active_stage,
            current_dpi,
            polling_rate_hz,
            settings_read_live,
            ..BloodyStatus::default()
        }
    }

    pub fn read_status(&self) -> BloodyStatus {
        with_hid_cache(|cache| Ok(Self::read_status_in_cache(cache))).unwrap_or_default()
    }

    fn with_feature_device<F>(&self, mut op: F) -> Result<BloodyStatus, String>
    where
        F: FnMut(&HidDevice) -> Result<(), String>,
    {
        with_hid_cache(|cache| {
            let mut last_err =
                String::from("No HID collection accepted Bloody Feature Report 0x07");

            if let Some(path) = cache.preferred_feature_path.clone() {
                match cache.api.open_path(&path) {
                    Ok(dev) => match op(&dev) {
                        Ok(()) => return Ok(Self::read_status_in_cache(cache)),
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
                    match op(&dev) {
                        Ok(()) => {
                            cache.preferred_feature_path = Some(path);
                            return Ok(Self::read_status_in_cache(cache));
                        }
                        Err(e) => last_err = e,
                    }
                }
            }

            Err(format!("Bloody SetFeature failed: {last_err}"))
        })
    }

    /// Sets A4Tech Bloody mouse backlight brightness (`0` = Off, `1` = Low, `2` = Medium, `3` = High).
    pub fn set_brightness(&self, level: u8) -> Result<(), String> {
        let payload = build_backlight_write_report(level);
        self.with_feature_device(|dev| Self::try_write_report(dev, &payload))?;
        Ok(())
    }

    /// Applies Bloody DPI stages (`1..=5`, `100..=10000` step `100`) and optional polling rate
    /// using safe read-modify-write so unrelated firmware bytes are preserved.
    pub fn apply_dpi(
        &self,
        stages: &[u16],
        active_stage: u8,
        polling_rate_hz: Option<u16>,
    ) -> Result<BloodyStatus, String> {
        if stages.is_empty() {
            return Err("At least 1 DPI stage is required".into());
        }
        if let Some(hz) = polling_rate_hz {
            bloody_hz_to_polling_code(hz)?;
        }

        let quantized: Vec<u16> = stages
            .iter()
            .take(5)
            .map(|&d| quantize_bloody_dpi(d))
            .collect();
        let active = active_stage.min((quantized.len() - 1) as u8);
        let active_dpi = quantized[usize::from(active)];

        let mut applied_hz = polling_rate_hz.unwrap_or(1000);
        let mut status = self.with_feature_device(|dev| {
            let sens_query = build_sensitivity_query_report();
            let base_reply = Self::query_feature_report(dev, &sens_query)
                .filter(|(resp, n)| parse_sensitivity_response(&resp[..*n]).is_some());

            let effective_hz = match polling_rate_hz {
                Some(hz) => hz,
                None => {
                    let poll_query = build_polling_query_report();
                    Self::query_feature_report(dev, &poll_query)
                        .and_then(|(resp, n)| parse_polling_response(&resp[..n]))
                        .unwrap_or(1000)
                }
            };
            applied_hz = effective_hz;

            if let Some((base_buf, base_n)) = base_reply {
                let sens_set =
                    build_sensitivity_set_report(&quantized, active, Some(&base_buf[..base_n]))?;
                Self::try_write_report(dev, &sens_set)?;
                thread::sleep(BLOODY_SETTLE_DELAY);
            }

            let dpi_set =
                build_set_dpi_report(active_dpi, active, quantized.len() as u8, effective_hz)?;
            Self::try_write_report(dev, &dpi_set)?;
            thread::sleep(BLOODY_SETTLE_DELAY);

            let save = build_save_report();
            Self::try_write_report(dev, &save)?;
            Ok(())
        })?;

        if status.dpi_stages.is_empty() {
            status.dpi_stages = quantized;
        }
        if status.active_stage.is_none() {
            status.active_stage = Some(active);
        }
        if status.current_dpi.is_none() {
            status.current_dpi = Some(active_dpi);
        }
        if status.polling_rate_hz.is_none() {
            status.polling_rate_hz = Some(applied_hz);
        }
        Ok(status)
    }

    /// Sets Bloody polling rate (`125`, `250`, `500`, `1000` Hz) and saves to onboard flash.
    pub fn apply_polling_rate(&self, hz: u16) -> Result<BloodyStatus, String> {
        bloody_hz_to_polling_code(hz)?;

        let mut applied_dpi = 800u16;
        let mut applied_active = 0u8;
        let mut applied_stages = Vec::new();
        let mut status = self.with_feature_device(|dev| {
            let (stages, active, cur, _, _) = Self::read_settings_on_device(dev);
            let dpi = quantize_bloody_dpi(cur.unwrap_or(800));
            let active_idx = active.unwrap_or(0);
            let total = if stages.is_empty() {
                1
            } else {
                stages.len().clamp(1, 5) as u8
            };
            applied_dpi = dpi;
            applied_active = active_idx;
            applied_stages = stages;

            let dpi_set = build_set_dpi_report(dpi, active_idx, total, hz)?;
            Self::try_write_report(dev, &dpi_set)?;
            thread::sleep(BLOODY_SETTLE_DELAY);

            let save = build_save_report();
            Self::try_write_report(dev, &save)?;
            Ok(())
        })?;

        if status.dpi_stages.is_empty() && !applied_stages.is_empty() {
            status.dpi_stages = applied_stages;
        }
        if status.active_stage.is_none() {
            status.active_stage = Some(applied_active);
        }
        if status.current_dpi.is_none() {
            status.current_dpi = Some(applied_dpi);
        }
        if status.polling_rate_hz.is_none() {
            status.polling_rate_hz = Some(hz);
        }
        Ok(status)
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

    #[test]
    fn extended_bloody_pids_and_status_serde_defaults() {
        assert_eq!(known_model_name(0x1865), Some("Bloody W70 Max"));
        assert_eq!(known_model_name(0x79EF), Some("Bloody W70 Max"));
        assert_eq!(known_model_name(0x56DC), Some("Bloody R90 Plus"));
        assert_eq!(known_model_name(0xFA38), Some("Bloody R36 Ultra"));
        assert_eq!(known_model_name(0x2268), Some("Bloody P85"));
        assert_eq!(known_model_name(0x90C0), Some("Bloody A60"));

        let status: BloodyStatus = serde_json::from_str("{}").unwrap();
        assert_eq!(status.dpi_min, 100);
        assert_eq!(status.dpi_max, 10000);
        assert_eq!(status.dpi_step, 100);
        assert_eq!(status.supported_polling_rates, vec![125, 250, 500, 1000]);
        assert!(!status.settings_read_live);
        assert!(status.dpi_stages.is_empty());
        assert!(status.active_stage.is_none());
        assert!(status.current_dpi.is_none());
        assert!(status.polling_rate_hz.is_none());
    }

    #[test]
    fn golden_bloody_dpi_quantize_and_raw_step() {
        assert_eq!(quantize_bloody_dpi(0), 100);
        assert_eq!(quantize_bloody_dpi(149), 100);
        assert_eq!(quantize_bloody_dpi(150), 200);
        assert_eq!(quantize_bloody_dpi(840), 800);
        assert_eq!(quantize_bloody_dpi(860), 900);
        assert_eq!(quantize_bloody_dpi(15000), 10000);

        assert_eq!(bloody_dpi_to_raw_step(100), Ok(0x01));
        assert_eq!(bloody_dpi_to_raw_step(200), Ok(0x04));
        assert_eq!(bloody_dpi_to_raw_step(300), Ok(0x06));
        assert_eq!(bloody_dpi_to_raw_step(400), Ok(0x08));
        assert_eq!(bloody_dpi_to_raw_step(500), Ok(0x0B));
        assert_eq!(bloody_dpi_to_raw_step(800), Ok(0x12));
        assert_eq!(bloody_dpi_to_raw_step(1600), Ok(0x24));
        assert_eq!(bloody_dpi_to_raw_step(10000), Ok(0xE8));

        assert!(bloody_dpi_to_raw_step(50).is_err());
        assert!(bloody_dpi_to_raw_step(10100).is_err());
    }

    #[test]
    fn golden_bloody_polling_codes() {
        assert_eq!(bloody_hz_to_polling_code(1000), Ok(0x01));
        assert_eq!(bloody_hz_to_polling_code(500), Ok(0x02));
        assert_eq!(bloody_hz_to_polling_code(250), Ok(0x04));
        assert_eq!(bloody_hz_to_polling_code(125), Ok(0x08));
        assert!(bloody_hz_to_polling_code(2000).is_err());
        assert!(bloody_hz_to_polling_code(0).is_err());

        assert_eq!(bloody_polling_code_to_hz(0x01), Some(1000));
        assert_eq!(bloody_polling_code_to_hz(0x02), Some(500));
        assert_eq!(bloody_polling_code_to_hz(0x04), Some(250));
        assert_eq!(bloody_polling_code_to_hz(0x08), Some(125));
        assert_eq!(bloody_polling_code_to_hz(0x00), None);
    }

    #[test]
    fn golden_bloody_sensitivity_query_and_parse() {
        let query = build_sensitivity_query_report();
        assert_eq!(query.len(), 72);
        assert_eq!(query[0], 0x07);
        assert_eq!(query[1], 0x02);
        assert_eq!(query[3], 0x2A);
        assert_eq!(query[5], 0x60);

        let mut resp = [0u8; 72];
        resp[0] = 0x07;
        resp[1] = 0x02;
        resp[3] = 0x2A;
        resp[1 + 15] = 2; // 3 stages
        resp[1 + 17] = 1; // active stage 1
                          // Stage 0: 800 DPI -> step 16 (16 * 50 = 800)
        resp[1 + 19] = 0x12;
        resp[1 + 20] = 16;
        // Stage 1: 1600 DPI -> step 32
        resp[1 + 25] = 0x25;
        resp[1 + 26] = 32;
        // Stage 2: 3200 DPI -> step 64
        resp[1 + 31] = 0x4B;
        resp[1 + 32] = 64;

        assert_eq!(
            parse_sensitivity_response(&resp),
            Some((vec![800, 1600, 3200], 1, 1600))
        );
        // Also works without leading 0x07
        assert_eq!(
            parse_sensitivity_response(&resp[1..]),
            Some((vec![800, 1600, 3200], 1, 1600))
        );

        // Zeroed stage data is rejected
        resp[1 + 19] = 0;
        resp[1 + 20] = 0;
        assert_eq!(parse_sensitivity_response(&resp), None);
    }

    #[test]
    fn golden_bloody_device_status_and_polling_queries() {
        let status_q = build_device_status_query_report();
        assert_eq!(status_q[0], 0x07);
        assert_eq!(status_q[1], 0x05);

        let mut status_resp = [0u8; 72];
        status_resp[0] = 0x07;
        status_resp[1] = 0x05;
        status_resp[1 + 7] = 3; // 4 modes enabled
        status_resp[1 + 8] = 2; // active stage 2
        status_resp[1 + 9..1 + 11].copy_from_slice(&1600u16.to_le_bytes());
        assert_eq!(
            parse_device_status_response(&status_resp),
            Some((1600, 2, 4))
        );
        assert_eq!(
            parse_device_status_response(&status_resp[1..]),
            Some((1600, 2, 4))
        );

        let poll_q = build_polling_query_report();
        assert_eq!(poll_q[0], 0x07);
        assert_eq!(poll_q[1], 0x0E);

        let mut poll_resp = [0u8; 72];
        poll_resp[0] = 0x07;
        poll_resp[1] = 0x0E;
        poll_resp[1 + 14] = 0x02; // 500 Hz
        assert_eq!(parse_polling_response(&poll_resp), Some(500));

        let mut poll_resp_fallback = [0u8; 72];
        poll_resp_fallback[0] = 0x07;
        poll_resp_fallback[1] = 0x0E;
        poll_resp_fallback[1 + 13] = 0x08; // 125 Hz at index 13
        assert_eq!(parse_polling_response(&poll_resp_fallback), Some(125));
    }

    #[test]
    fn golden_bloody_set_reports_and_save() {
        let mut base = [0u8; 72];
        base[0] = 0x07;
        base[1] = 0x02;
        base[3] = 0x2A;
        base[5] = 0x60;
        base[1 + 60] = 0xAB; // Unrelated firmware byte to preserve

        let sens_set = build_sensitivity_set_report(&[400, 800, 1600], 1, Some(&base)).unwrap();
        assert_eq!(sens_set[0], 0x07);
        assert_eq!(sens_set[1], 0x02);
        assert_eq!(sens_set[8], 0xFF);
        assert_eq!(sens_set[9], 0xFF);
        assert_eq!(sens_set[1 + 15], 2);
        assert_eq!(sens_set[1 + 17], 1);
        assert_eq!(sens_set[1 + 60], 0xAB);
        assert_eq!(&sens_set[1 + 19..1 + 25], &[0x08, 8, 0x08, 8, 0x00, 0x00]);
        assert_eq!(&sens_set[1 + 25..1 + 31], &[0x12, 16, 0x12, 16, 0x00, 0x00]);
        assert_eq!(&sens_set[1 + 31..1 + 37], &[0x24, 32, 0x24, 32, 0x00, 0x00]);
        assert_eq!(
            parse_sensitivity_response(&sens_set),
            Some((vec![400, 800, 1600], 1, 800))
        );

        let dpi_set = build_set_dpi_report(800, 1, 3, 500).unwrap();
        assert_eq!(dpi_set[0], 0x07);
        assert_eq!(dpi_set[1], 0x0D);
        assert_eq!(dpi_set[1 + 7], 2);
        assert_eq!(dpi_set[1 + 8], 1);
        assert_eq!(dpi_set[1 + 9], 0x40);
        assert_eq!(dpi_set[1 + 10], 0x40);
        assert_eq!(dpi_set[1 + 11], 0x12);
        assert_eq!(dpi_set[1 + 12], 0x02);

        let save = build_save_report();
        assert_eq!(save[0], 0x07);
        assert_eq!(save[1], 0x0A);
        assert!(save[2..].iter().all(|&b| b == 0));
    }
}
