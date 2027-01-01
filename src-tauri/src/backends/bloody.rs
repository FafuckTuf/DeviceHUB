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
const BLOODY_SETTLE_DELAY: Duration = Duration::from_millis(50);
const BLOODY_FLASH_CHUNK_DELAY: Duration = Duration::from_millis(20);

pub const BLOODY_DPI_MIN: u16 = 100;
pub const BLOODY_DPI_MAX: u16 = 10000;
pub const BLOODY_DPI_STEP: u16 = 100;
pub const BLOODY_POLLING_RATES: [u16; 4] = [125, 250, 500, 1000];

pub const BLOODY_FLASH_SECTOR_HEADER: [u8; 8] = [0xFF, 0xFF, 0xFF, 0xFF, 0xD4, 0x92, 0x45, 0x97];
pub const BLOODY_FLASH_SECTOR_SIZE: usize = 256;
pub const BLOODY_FLASH_SECTOR_ADDR: u8 = 0xE0;

const BLOODY_OP_SENSITIVITY: u8 = 0x02;
const BLOODY_OP_DEVICE_STATUS: u8 = 0x05;
const BLOODY_OP_SAVE: u8 = 0x0A;
const BLOODY_OP_SET_DPI: u8 = 0x0D;
const BLOODY_OP_POLLING: u8 = 0x0E;
const BLOODY_OP_RESET: u8 = 0x13;
const BLOODY_OP_FLASH_UNLOCK: u8 = 0x20;
const BLOODY_OP_UNLOCK_READ: u8 = 0x25;
const BLOODY_OP_FLASH_SECTOR: u8 = 0x2F;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BloodyAppliedCache {
    pub dpi_stages: Vec<u16>,
    pub active_stage: u8,
    pub current_dpi: u16,
    pub polling_rate_hz: Option<u16>,
    /// True when the last write updated live mouse RAM (`0x0D`) without rewriting an onboard
    /// flash table (e.g. Bloody 7 page `0x1F` read-only models), so stale flash readback must
    /// not override the active RAM state in the UI.
    pub live_ram_override: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveBloodySettings {
    pub dpi_stages: Vec<u16>,
    pub active_stage: Option<u8>,
    pub current_dpi: Option<u16>,
    pub polling_rate_hz: Option<u16>,
    pub settings_read_live: bool,
}

struct HidCache {
    api: HidApi,
    preferred_feature_path: Option<CString>,
    last_applied: Option<BloodyAppliedCache>,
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
            last_applied: None,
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

/// Decodes a Bloody raw DPI step byte back into quantized DPI (`100..=10000` step `100`).
pub fn bloody_raw_step_to_dpi(raw: u8) -> Option<u16> {
    (BLOODY_DPI_MIN..=BLOODY_DPI_MAX)
        .step_by(usize::from(BLOODY_DPI_STEP))
        .find(|&dpi| bloody_dpi_to_raw_step(dpi).ok() == Some(raw))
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

/// Builds the 72-byte Feature Report `0x07` legacy status query (`0x05`).
///
/// NOTE: On Bloody 7 (`0xFF30` 72-byte) firmware (e.g. Bloody A70 `09DA:1BDD`), opcode `0x05`
/// returns `oscarInfo` (Oscar flash memory bounds), NOT DPI or active stage. It is NOT a
/// universal DPI query and must never be used in live readback (`read_settings_on_device`).
/// Kept only for backwards compatibility.
pub fn build_device_status_query_report() -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_DEVICE_STATUS;
    buf
}

/// Parses a legacy Bloody `0x05` response into `(dpi, active_stage, modes_enabled)`.
///
/// NOTE: On Bloody 7 (`0xFF30`) firmware `0x05` is Oscar flash metadata (`oscarInfo`), not DPI/stage.
/// Do not call this from `read_settings_on_device`; kept only for backwards compatibility.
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

/// Builds a 32-byte flash sector read chunk request (`0x2F` read).
pub fn build_flash_read_chunk_report(sector_offset: u8, sector_addr: u8) -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_FLASH_SECTOR;
    buf[2] = 0x00;
    buf[1 + 23] = 0x08;
    buf[1 + 27] = sector_offset;
    buf[1 + 28] = sector_addr;
    buf
}

/// Parses a 32-byte chunk from a `0x2F` flash sector read response.
pub fn parse_flash_read_chunk(resp: &[u8]) -> Option<[u8; 32]> {
    let bytes = strip_report_id(resp);
    if bytes.len() < 63 || bytes[0] != BLOODY_OP_FLASH_SECTOR {
        return None;
    }
    let mut chunk = [0u8; 32];
    chunk.copy_from_slice(&bytes[31..63]);
    Some(chunk)
}

/// Validates that a 256-byte buffer has the Bloody flash sector `0xE0` magic header.
pub fn is_valid_flash_sector(sector: &[u8]) -> bool {
    sector.len() == BLOODY_FLASH_SECTOR_SIZE && sector[..8] == BLOODY_FLASH_SECTOR_HEADER
}

/// Decodes all 5 stage slots and enabled count from a validated 256-byte flash sector.
pub fn decode_flash_sector_pool(sector: &[u8]) -> Option<([u16; 5], u8)> {
    if !is_valid_flash_sector(sector) {
        return None;
    }
    let count = sector[8].checked_add(1)?;
    if !(1..=5).contains(&count) {
        return None;
    }
    let mut pool = [0u16; 5];
    for (i, slot) in pool.iter_mut().enumerate() {
        let raw = sector[12 + i * 6 + 4];
        *slot = bloody_raw_step_to_dpi(raw)?;
    }
    Some((pool, count))
}

/// Decodes the active DPI stages (`1..=5`) and enabled count from a 256-byte flash sector.
pub fn decode_flash_sector(sector: &[u8]) -> Option<(Vec<u16>, u8)> {
    let (pool, count) = decode_flash_sector_pool(sector)?;
    Some((pool[..usize::from(count)].to_vec(), count))
}

/// Patches enabled stage count and stage DPI slots in a validated 256-byte flash sector,
/// keeping untouched tail slots and unrelated flash metadata intact.
pub fn patch_flash_sector(
    base_sector: &[u8],
    stages: &[u16],
    enabled_count: u8,
) -> Result<[u8; BLOODY_FLASH_SECTOR_SIZE], String> {
    if !is_valid_flash_sector(base_sector) {
        return Err("Invalid Bloody flash sector header or size".into());
    }
    let mut sector = [0u8; BLOODY_FLASH_SECTOR_SIZE];
    sector.copy_from_slice(base_sector);
    sector[8] = enabled_count.clamp(1, 5) - 1;
    for (i, &raw_dpi) in stages.iter().take(5).enumerate() {
        let quantized = quantize_bloody_dpi(raw_dpi);
        sector[12 + i * 6 + 4] = bloody_dpi_to_raw_step(quantized)?;
    }
    Ok(sector)
}

/// Builds the flash unlock/lock report (`0x20`).
pub fn build_flash_unlock_report(unlock: bool) -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_FLASH_UNLOCK;
    buf[1 + 6] = if unlock { 0x01 } else { 0x00 };
    buf
}

/// Builds a 32-byte flash sector write chunk report (`0x2F` write).
pub fn build_flash_write_chunk_report(
    sector_offset: u8,
    chunk32: &[u8; 32],
    sector_addr: u8,
) -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_FLASH_SECTOR;
    buf[2] = 0x01;
    buf[1 + 23] = 0x08;
    buf[1 + 27] = sector_offset;
    buf[1 + 28] = sector_addr;
    buf[1 + 31..1 + 63].copy_from_slice(chunk32);
    buf
}

/// Builds the flash sector magic commit report (`0x2F` commit `A4 A4 A4 A4`).
pub fn build_flash_magic_commit_report(sector_addr: u8) -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_FLASH_SECTOR;
    buf[2] = 0x01;
    buf[1 + 23] = 0x01;
    buf[1 + 27] = 0x00;
    buf[1 + 28] = sector_addr;
    buf[1 + 31..1 + 35].copy_from_slice(&[0xA4, 0xA4, 0xA4, 0xA4]);
    buf
}

/// Builds the Bloody MCU reload/reset report (`0x13`).
pub fn build_flash_reset_report() -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_RESET;
    buf[1 + 3] = 0x80;
    buf[1 + 7] = 0x80;
    buf
}

/// Builds the Bloody 7 (`0xFF30`) flash read unlock report (`0x25`).
pub fn build_unlock_read_report() -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_UNLOCK_READ;
    buf[4..9].copy_from_slice(&[0x52, 0x49, 0x18, 0x22, 0x01]);
    buf
}

/// Builds the Bloody 7 (`0xFF30`) flash page `0x1F` read report (`0x02`).
pub fn build_config_page_read_report() -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    buf[0] = A4TECH_REPORT_ID;
    buf[1] = BLOODY_OP_SENSITIVITY;
    buf[3] = 0x1F;
    buf[5] = 0x1C;
    buf
}

/// Parses a Bloody 7 (`0xFF30`) flash page `0x1F` reply into
/// `(stages, active_stage, current_dpi, polling_hz)`.
pub fn parse_config_page_0x1f(resp: &[u8]) -> Option<(Vec<u16>, u8, u16, Option<u16>)> {
    let bytes = strip_report_id(resp);
    if bytes.len() < 71 || bytes[0] != BLOODY_OP_SENSITIVITY || bytes[2] != 0x1F {
        return None;
    }
    let mut words = [0u16; 32];
    for (i, word) in words.iter_mut().enumerate() {
        let off = 7 + i * 2;
        *word = u16::from_le_bytes([bytes[off], bytes[off + 1]]);
    }
    if words[0] != 0xA4A4 || words[1] != 0xFFFF || words[5] > 4 {
        return None;
    }
    let mut stages = Vec::with_capacity(5);
    for &idx in &[6usize, 9, 12, 15, 18] {
        let code = words[idx] & 0xFF;
        if !(1..=0xFF).contains(&code) {
            return None;
        }
        let dpi = (((u32::from(code) + 1) * 43 + 50) / 100 * 100)
            .clamp(u32::from(BLOODY_DPI_MIN), u32::from(BLOODY_DPI_MAX)) as u16;
        stages.push(dpi);
    }
    let active_stage = words[5] as u8;
    let current_dpi = stages[usize::from(active_stage)];
    let polling_hz = bloody_polling_code_to_hz((words[30] & 0xFF) as u8);
    Some((stages, active_stage, current_dpi, polling_hz))
}

/// Merges verified live hardware settings with session-cached applied settings.
///
/// Each field prefers the verified live hardware value when present and otherwise falls back
/// to `cached`. `current_dpi` is synchronized with `dpi_stages[active_stage]` whenever
/// `live.current_dpi` is `None` and both `dpi_stages` and `active_stage` are known.
/// `settings_read_live` is `true` only when hardware returned verified live data.
pub fn merge_live_and_cached(
    live: &LiveBloodySettings,
    cached: Option<&BloodyAppliedCache>,
) -> (Vec<u16>, Option<u8>, Option<u16>, Option<u16>, bool) {
    if let Some(c) = cached.filter(|c| c.live_ram_override) {
        let active = if c.dpi_stages.is_empty() {
            c.active_stage.min(4)
        } else {
            c.active_stage.min((c.dpi_stages.len() - 1) as u8)
        };
        let cur = c
            .dpi_stages
            .get(usize::from(active))
            .copied()
            .unwrap_or(c.current_dpi);
        return (
            c.dpi_stages.clone(),
            Some(active),
            Some(cur),
            c.polling_rate_hz.or(live.polling_rate_hz),
            live.settings_read_live,
        );
    }

    let dpi_stages = if !live.dpi_stages.is_empty() {
        live.dpi_stages.clone()
    } else if let Some(c) = cached {
        c.dpi_stages.clone()
    } else {
        Vec::new()
    };

    let active_stage = live
        .active_stage
        .or_else(|| cached.map(|c| c.active_stage))
        .map(|idx| {
            if dpi_stages.is_empty() {
                idx.min(4)
            } else {
                idx.min((dpi_stages.len() - 1) as u8)
            }
        });

    let current_dpi = live.current_dpi.or_else(|| {
        if let (Some(idx), false) = (active_stage, dpi_stages.is_empty()) {
            dpi_stages.get(usize::from(idx)).copied()
        } else {
            cached.map(|c| c.current_dpi)
        }
    });

    let polling_rate_hz = live
        .polling_rate_hz
        .or_else(|| cached.and_then(|c| c.polling_rate_hz));

    (
        dpi_stages,
        active_stage,
        current_dpi,
        polling_rate_hz,
        live.settings_read_live,
    )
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

fn log_reply_hex(tag: &str, resp: &[u8]) {
    if log::log_enabled!(log::Level::Debug) {
        let preview = resp
            .iter()
            .take(20)
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        log::debug!("Bloody {tag} reply ({} bytes): {preview}", resp.len());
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

    fn query_feature_report_with_delay(
        dev: &HidDevice,
        req: &[u8; REPORT_LEN],
        delay: Duration,
    ) -> Option<([u8; REPORT_LEN], usize)> {
        Self::send_feature_with_fallback(dev, req).ok()?;
        thread::sleep(delay);
        let mut resp = [0u8; REPORT_LEN];
        resp[0] = A4TECH_REPORT_ID;
        let n = dev.get_feature_report(&mut resp).ok()?;
        Some((resp, n))
    }

    fn query_feature_report(
        dev: &HidDevice,
        req: &[u8; REPORT_LEN],
    ) -> Option<([u8; REPORT_LEN], usize)> {
        Self::query_feature_report_with_delay(dev, req, BLOODY_SETTLE_DELAY)
    }

    fn read_flash_sector(dev: &HidDevice) -> Option<[u8; BLOODY_FLASH_SECTOR_SIZE]> {
        let mut sector = [0u8; BLOODY_FLASH_SECTOR_SIZE];
        for chunk_idx in 0..8u8 {
            let offset = chunk_idx * 32;
            let req = build_flash_read_chunk_report(offset, BLOODY_FLASH_SECTOR_ADDR);
            let (resp, n) =
                Self::query_feature_report_with_delay(dev, &req, BLOODY_FLASH_CHUNK_DELAY)?;
            let chunk = parse_flash_read_chunk(&resp[..n])?;
            let start = usize::from(offset);
            sector[start..start + 32].copy_from_slice(&chunk);
        }
        is_valid_flash_sector(&sector).then_some(sector)
    }

    fn write_flash_sector_rmw(
        dev: &HidDevice,
        base_sector: &[u8; BLOODY_FLASH_SECTOR_SIZE],
        stages: &[u16],
        active_stage: u8,
        active_dpi: u16,
        effective_hz: u16,
    ) -> Result<(), String> {
        let patched = patch_flash_sector(base_sector, stages, stages.len() as u8)?;
        Self::try_write_report(dev, &build_flash_unlock_report(true))?;
        thread::sleep(BLOODY_FLASH_CHUNK_DELAY);

        let write_res = (|| -> Result<(), String> {
            for chunk_idx in 0..8usize {
                let offset = (chunk_idx * 32) as u8;
                let mut chunk32 = [0u8; 32];
                chunk32.copy_from_slice(&patched[chunk_idx * 32..(chunk_idx + 1) * 32]);
                let req =
                    build_flash_write_chunk_report(offset, &chunk32, BLOODY_FLASH_SECTOR_ADDR);
                Self::try_write_report(dev, &req)?;
                thread::sleep(BLOODY_FLASH_CHUNK_DELAY);
            }

            let commit = build_flash_magic_commit_report(BLOODY_FLASH_SECTOR_ADDR);
            Self::try_write_report(dev, &commit)?;
            thread::sleep(BLOODY_FLASH_CHUNK_DELAY);

            let reset = build_flash_reset_report();
            Self::try_write_report(dev, &reset)?;
            thread::sleep(BLOODY_SETTLE_DELAY);

            let dpi_set =
                build_set_dpi_report(active_dpi, active_stage, stages.len() as u8, effective_hz)?;
            Self::try_write_report(dev, &dpi_set)?;
            thread::sleep(BLOODY_SETTLE_DELAY);
            Ok(())
        })();

        // Always re-lock flash and issue save even if an intermediate write failed.
        let lock_res = Self::try_write_report(dev, &build_flash_unlock_report(false));
        thread::sleep(BLOODY_FLASH_CHUNK_DELAY);
        let save_res = Self::try_write_report(dev, &build_save_report());
        thread::sleep(BLOODY_SETTLE_DELAY);

        write_res?;
        lock_res?;
        save_res
    }

    fn query_config_page_0x1f(dev: &HidDevice) -> Option<(Vec<u16>, u8, u16, Option<u16>)> {
        let unlock = build_unlock_read_report();
        Self::try_write_report(dev, &unlock).ok()?;
        thread::sleep(BLOODY_SETTLE_DELAY);
        let page_req = build_config_page_read_report();
        let (resp, n) = Self::query_feature_report(dev, &page_req)?;
        log_reply_hex("0x1F", &resp[..n]);
        parse_config_page_0x1f(&resp[..n])
    }

    fn read_settings_on_device(dev: &HidDevice) -> LiveBloodySettings {
        let mut live = LiveBloodySettings::default();

        // 1. Legacy 0x02 sensitivity query
        let sens_req = build_sensitivity_query_report();
        if let Some((resp, n)) = Self::query_feature_report(dev, &sens_req) {
            log_reply_hex("0x02", &resp[..n]);
            if let Some((stages, active, cur)) = parse_sensitivity_response(&resp[..n]) {
                live.dpi_stages = stages;
                live.active_stage = Some(active);
                live.current_dpi = Some(cur);
                live.settings_read_live = true;
            }
        }

        // 2. Flash Sector 0xE0 (0x2F)
        if live.dpi_stages.is_empty() {
            if let Some(sector) = Self::read_flash_sector(dev) {
                if let Some((stages, _count)) = decode_flash_sector(&sector) {
                    live.dpi_stages = stages;
                    live.settings_read_live = true;
                }
            }
        }

        // 3. Bloody 7 (0xFF30) Flash Page 0x1F (0x25 unlock + 0x02 page 0x1F)
        if live.dpi_stages.is_empty() {
            if let Some((stages, active, cur, hz)) = Self::query_config_page_0x1f(dev) {
                live.dpi_stages = stages;
                live.active_stage = Some(active);
                live.current_dpi = Some(cur);
                if hz.is_some() {
                    live.polling_rate_hz = hz;
                }
                live.settings_read_live = true;
            }
        }

        // 4. Polling rate query (0x0E)
        if live.polling_rate_hz.is_none() {
            let poll_req = build_polling_query_report();
            if let Some((resp, n)) = Self::query_feature_report(dev, &poll_req) {
                log_reply_hex("0x0E", &resp[..n]);
                if let Some(hz) = parse_polling_response(&resp[..n]) {
                    live.polling_rate_hz = Some(hz);
                    live.settings_read_live = true;
                }
            }
        }

        // Note: NEVER call 0x05 (oscarInfo) here; it is Oscar flash metadata on Bloody 7 mice.
        live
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
            cache.last_applied = None;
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
        let mut live = LiveBloodySettings::default();

        if let Some(path) = cache.preferred_feature_path.clone() {
            if let Ok(dev) = cache.api.open_path(&path) {
                brightness = Self::try_read_brightness(&dev, &req);
                let read = Self::read_settings_on_device(&dev);
                if brightness.is_some() || read.settings_read_live {
                    live = read;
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
                    let read = Self::read_settings_on_device(&dev);
                    if b.is_some() || read.settings_read_live {
                        cache.preferred_feature_path = Some(path);
                        brightness = b;
                        live = read;
                        break;
                    }
                }
            }
        }

        let (dpi_stages, active_stage, current_dpi, polling_rate_hz, settings_read_live) =
            merge_live_and_cached(&live, cache.last_applied.as_ref());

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

    fn with_feature_device_cached<F>(&self, mut op: F) -> Result<BloodyStatus, String>
    where
        F: FnMut(
            &HidDevice,
            Option<&BloodyAppliedCache>,
        ) -> Result<Option<BloodyAppliedCache>, String>,
    {
        with_hid_cache(|cache| {
            let mut last_err =
                String::from("No HID collection accepted Bloody Feature Report 0x07");

            if let Some(path) = cache.preferred_feature_path.clone() {
                match cache.api.open_path(&path) {
                    Ok(dev) => match op(&dev, cache.last_applied.as_ref()) {
                        Ok(applied) => {
                            if let Some(next_cache) = applied {
                                cache.last_applied = Some(next_cache);
                            }
                            return Ok(Self::read_status_in_cache(cache));
                        }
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
                cache.last_applied = None;
                return Err("A4Tech Bloody mouse not detected (VID 0x09DA)".into());
            }

            for path in candidate_paths {
                if let Ok(dev) = cache.api.open_path(&path) {
                    match op(&dev, cache.last_applied.as_ref()) {
                        Ok(applied) => {
                            cache.preferred_feature_path = Some(path);
                            if let Some(next_cache) = applied {
                                cache.last_applied = Some(next_cache);
                            }
                            return Ok(Self::read_status_in_cache(cache));
                        }
                        Err(e) => last_err = e,
                    }
                }
            }

            Err(format!("Bloody SetFeature failed: {last_err}"))
        })
    }

    fn with_feature_device<F>(&self, mut op: F) -> Result<BloodyStatus, String>
    where
        F: FnMut(&HidDevice) -> Result<(), String>,
    {
        self.with_feature_device_cached(|dev, _| {
            op(dev)?;
            Ok(None)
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

        self.with_feature_device_cached(|dev, cached| {
            let sens_query = build_sensitivity_query_report();
            let base_reply = Self::query_feature_report(dev, &sens_query)
                .filter(|(resp, n)| parse_sensitivity_response(&resp[..*n]).is_some());

            let effective_hz = match polling_rate_hz {
                Some(hz) => hz,
                None => {
                    let poll_query = build_polling_query_report();
                    Self::query_feature_report(dev, &poll_query)
                        .and_then(|(resp, n)| parse_polling_response(&resp[..n]))
                        .or_else(|| Self::query_config_page_0x1f(dev).and_then(|(_, _, _, hz)| hz))
                        .or_else(|| cached.and_then(|c| c.polling_rate_hz))
                        .unwrap_or(1000)
                }
            };

            let mut live_ram_override = false;
            if let Some((base_buf, base_n)) = base_reply {
                let sens_set =
                    build_sensitivity_set_report(&quantized, active, Some(&base_buf[..base_n]))?;
                Self::try_write_report(dev, &sens_set)?;
                thread::sleep(BLOODY_SETTLE_DELAY);

                let dpi_set =
                    build_set_dpi_report(active_dpi, active, quantized.len() as u8, effective_hz)?;
                Self::try_write_report(dev, &dpi_set)?;
                thread::sleep(BLOODY_SETTLE_DELAY);

                let save = build_save_report();
                Self::try_write_report(dev, &save)?;
                thread::sleep(BLOODY_SETTLE_DELAY);
            } else if let Some(sector) = Self::read_flash_sector(dev) {
                Self::write_flash_sector_rmw(
                    dev,
                    &sector,
                    &quantized,
                    active,
                    active_dpi,
                    effective_hz,
                )?;
            } else {
                live_ram_override = true;
                let dpi_set =
                    build_set_dpi_report(active_dpi, active, quantized.len() as u8, effective_hz)?;
                Self::try_write_report(dev, &dpi_set)?;
                thread::sleep(BLOODY_SETTLE_DELAY);

                let save = build_save_report();
                Self::try_write_report(dev, &save)?;
                thread::sleep(BLOODY_SETTLE_DELAY);
            }

            Ok(Some(BloodyAppliedCache {
                dpi_stages: quantized.clone(),
                active_stage: active,
                current_dpi: active_dpi,
                polling_rate_hz: Some(effective_hz),
                live_ram_override,
            }))
        })
    }

    /// Sets Bloody polling rate (`125`, `250`, `500`, `1000` Hz) and saves to onboard flash.
    pub fn apply_polling_rate(&self, hz: u16) -> Result<BloodyStatus, String> {
        bloody_hz_to_polling_code(hz)?;

        self.with_feature_device_cached(|dev, cached| {
            let live = Self::read_settings_on_device(dev);
            let (merged_stages, merged_active, merged_cur, _, _) =
                merge_live_and_cached(&live, cached);
            let stages = if merged_stages.is_empty() {
                vec![800, 1200, 1600, 2400, 3200]
            } else {
                merged_stages
            };
            let active_idx = merged_active.unwrap_or(0).min((stages.len() - 1) as u8);
            let dpi = quantize_bloody_dpi(merged_cur.unwrap_or(stages[usize::from(active_idx)]));
            let total = stages.len().clamp(1, 5) as u8;

            let dpi_set = build_set_dpi_report(dpi, active_idx, total, hz)?;
            Self::try_write_report(dev, &dpi_set)?;
            thread::sleep(BLOODY_SETTLE_DELAY);

            let save = build_save_report();
            Self::try_write_report(dev, &save)?;
            thread::sleep(BLOODY_SETTLE_DELAY);

            Ok(Some(BloodyAppliedCache {
                dpi_stages: stages,
                active_stage: active_idx,
                current_dpi: dpi,
                polling_rate_hz: Some(hz),
                live_ram_override: true,
            }))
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

    #[test]
    fn bloody_raw_step_roundtrips_all_dpi_steps() {
        for dpi in (BLOODY_DPI_MIN..=BLOODY_DPI_MAX).step_by(usize::from(BLOODY_DPI_STEP)) {
            let raw = bloody_dpi_to_raw_step(dpi).unwrap();
            assert_eq!(
                bloody_raw_step_to_dpi(raw),
                Some(dpi),
                "roundtrip mismatch at {dpi} DPI (raw 0x{raw:02X})"
            );
        }
        assert_eq!(bloody_raw_step_to_dpi(0x00), None);
        assert_eq!(bloody_raw_step_to_dpi(0x02), None);
        assert_eq!(bloody_raw_step_to_dpi(0xE9), None);
        assert_eq!(bloody_raw_step_to_dpi(0xFF), None);
    }

    #[test]
    fn golden_bloody_flash_sector_0xe0_reports_and_patching() {
        let read_req = build_flash_read_chunk_report(0x40, BLOODY_FLASH_SECTOR_ADDR);
        assert_eq!(read_req[0], 0x07);
        assert_eq!(read_req[1], 0x2F);
        assert_eq!(read_req[2], 0x00);
        assert_eq!(read_req[1 + 23], 0x08);
        assert_eq!(read_req[1 + 27], 0x40);
        assert_eq!(read_req[1 + 28], 0xE0);

        let mut read_resp = [0u8; 72];
        read_resp[0] = 0x07;
        read_resp[1] = 0x2F;
        read_resp[1 + 31..1 + 39].copy_from_slice(&BLOODY_FLASH_SECTOR_HEADER);
        assert_eq!(
            &parse_flash_read_chunk(&read_resp).unwrap()[..8],
            &BLOODY_FLASH_SECTOR_HEADER
        );
        assert_eq!(
            &parse_flash_read_chunk(&read_resp[1..]).unwrap()[..8],
            &BLOODY_FLASH_SECTOR_HEADER
        );
        read_resp[1] = 0x05;
        assert_eq!(parse_flash_read_chunk(&read_resp), None);

        let mut sector = [0u8; BLOODY_FLASH_SECTOR_SIZE];
        sector[..8].copy_from_slice(&BLOODY_FLASH_SECTOR_HEADER);
        sector[8] = 2; // 3 enabled stages
        let pool_dpis = [800u16, 1200, 1600, 2400, 3200];
        for (i, &dpi) in pool_dpis.iter().enumerate() {
            sector[12 + i * 6 + 4] = bloody_dpi_to_raw_step(dpi).unwrap();
        }
        sector[200] = 0x5A; // unrelated flash metadata to preserve
        assert!(is_valid_flash_sector(&sector));
        assert!(!is_valid_flash_sector(&sector[..128]));

        assert_eq!(
            decode_flash_sector(&sector),
            Some((vec![800, 1200, 1600], 3))
        );
        assert_eq!(
            decode_flash_sector_pool(&sector),
            Some(([800, 1200, 1600, 2400, 3200], 3))
        );

        let patched = patch_flash_sector(&sector, &[400, 1000], 2).unwrap();
        assert_eq!(patched[200], 0x5A);
        assert_eq!(decode_flash_sector(&patched), Some((vec![400, 1000], 2)));
        // Untouched tail slots 2..5 stay intact in pool
        assert_eq!(
            decode_flash_sector_pool(&patched),
            Some(([400, 1000, 1600, 2400, 3200], 2))
        );

        let unlock = build_flash_unlock_report(true);
        assert_eq!(unlock[0], 0x07);
        assert_eq!(unlock[1], 0x20);
        assert_eq!(unlock[1 + 6], 0x01);
        let lock = build_flash_unlock_report(false);
        assert_eq!(lock[1 + 6], 0x00);

        let mut chunk = [0u8; 32];
        chunk[0] = 0xAB;
        chunk[31] = 0xCD;
        let write_req = build_flash_write_chunk_report(0x20, &chunk, BLOODY_FLASH_SECTOR_ADDR);
        assert_eq!(write_req[0], 0x07);
        assert_eq!(write_req[1], 0x2F);
        assert_eq!(write_req[2], 0x01);
        assert_eq!(write_req[1 + 23], 0x08);
        assert_eq!(write_req[1 + 27], 0x20);
        assert_eq!(write_req[1 + 28], 0xE0);
        assert_eq!(&write_req[1 + 31..1 + 63], &chunk);

        let commit = build_flash_magic_commit_report(BLOODY_FLASH_SECTOR_ADDR);
        assert_eq!(commit[0], 0x07);
        assert_eq!(commit[1], 0x2F);
        assert_eq!(commit[2], 0x01);
        assert_eq!(commit[1 + 23], 0x01);
        assert_eq!(commit[1 + 27], 0x00);
        assert_eq!(commit[1 + 28], 0xE0);
        assert_eq!(&commit[1 + 31..1 + 35], &[0xA4, 0xA4, 0xA4, 0xA4]);

        let reset = build_flash_reset_report();
        assert_eq!(reset[0], 0x07);
        assert_eq!(reset[1], 0x13);
        assert_eq!(reset[1 + 3], 0x80);
        assert_eq!(reset[1 + 7], 0x80);
    }

    #[test]
    fn golden_bloody7_flash_page_0x1f_read_and_parse() {
        let unlock = build_unlock_read_report();
        assert_eq!(
            &unlock[..9],
            &[0x07, 0x25, 0x00, 0x00, 0x52, 0x49, 0x18, 0x22, 0x01]
        );

        let page_req = build_config_page_read_report();
        assert_eq!(&page_req[..6], &[0x07, 0x02, 0x00, 0x1F, 0x00, 0x1C]);

        let mut resp = [0u8; 72];
        resp[0] = 0x07;
        resp[1] = 0x02;
        resp[3] = 0x1F;
        let mut words = [0u16; 32];
        words[0] = 0xA4A4;
        words[1] = 0xFFFF;
        words[5] = 1; // active stage 1
        words[6] = 0x0012; // ~800 DPI
        words[9] = 0x001B; // ~1200 DPI
        words[12] = 0x0024; // ~1600 DPI
        words[15] = 0x0037; // ~2400 DPI
        words[18] = 0x0049; // ~3200 DPI
        words[30] = 0x0002; // 500 Hz
        for (i, w) in words.iter().enumerate() {
            resp[8 + i * 2..8 + i * 2 + 2].copy_from_slice(&w.to_le_bytes());
        }

        assert_eq!(
            parse_config_page_0x1f(&resp),
            Some((vec![800, 1200, 1600, 2400, 3200], 1, 1200, Some(500)))
        );
        assert_eq!(
            parse_config_page_0x1f(&resp[1..]),
            Some((vec![800, 1200, 1600, 2400, 3200], 1, 1200, Some(500)))
        );

        // Reject invalid magic header or out-of-range active stage
        resp[8..10].copy_from_slice(&0x0000u16.to_le_bytes());
        assert_eq!(parse_config_page_0x1f(&resp), None);
    }

    #[test]
    fn merge_live_and_cached_preserves_applied_and_syncs_current_dpi() {
        let cached = BloodyAppliedCache {
            dpi_stages: vec![800, 1200, 1600],
            active_stage: 0,
            current_dpi: 800,
            polling_rate_hz: Some(500),
            live_ram_override: false,
        };

        // No live readback: falls back to cached values with settings_read_live = false
        let empty_live = LiveBloodySettings::default();
        assert_eq!(
            merge_live_and_cached(&empty_live, Some(&cached)),
            (vec![800, 1200, 1600], Some(0), Some(800), Some(500), false)
        );

        // Partial live (e.g. Flash Sector 0xE0 read stages, no active_stage/current_dpi):
        // preserves cached active_stage and syncs current_dpi = stages[active_stage]
        let sector_live = LiveBloodySettings {
            dpi_stages: vec![400, 1000, 2000],
            active_stage: None,
            current_dpi: None,
            polling_rate_hz: Some(1000),
            settings_read_live: true,
        };
        assert_eq!(
            merge_live_and_cached(&sector_live, Some(&cached)),
            (vec![400, 1000, 2000], Some(0), Some(400), Some(1000), true)
        );

        // Full live overrides cache completely
        let full_live = LiveBloodySettings {
            dpi_stages: vec![1600, 3200],
            active_stage: Some(1),
            current_dpi: Some(3200),
            polling_rate_hz: Some(250),
            settings_read_live: true,
        };
        assert_eq!(
            merge_live_and_cached(&full_live, Some(&cached)),
            (vec![1600, 3200], Some(1), Some(3200), Some(250), true)
        );

        // Live RAM override (`0x0D` written without flash table rewrite) must not snap back
        // to stale onboard flash values (e.g. Bloody 7 page `0x1F` still showing stage 4 / 3200).
        let ram_override = BloodyAppliedCache {
            dpi_stages: vec![800, 1200, 1600, 2400, 3200],
            active_stage: 0,
            current_dpi: 800,
            polling_rate_hz: Some(1000),
            live_ram_override: true,
        };
        let stale_flash = LiveBloodySettings {
            dpi_stages: vec![800, 1200, 1600, 2400, 3200],
            active_stage: Some(4),
            current_dpi: Some(3200),
            polling_rate_hz: Some(500),
            settings_read_live: true,
        };
        assert_eq!(
            merge_live_and_cached(&stale_flash, Some(&ram_override)),
            (
                vec![800, 1200, 1600, 2400, 3200],
                Some(0),
                Some(800),
                Some(1000),
                true
            )
        );

        // Neither live nor cached
        assert_eq!(
            merge_live_and_cached(&empty_live, None),
            (Vec::new(), None, None, None, false)
        );
    }
}
