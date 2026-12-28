use crate::traits::RgbColor;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use url::Url;

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
use std::process::Command;
#[cfg(windows)]
use windows::core::{w, PCWSTR};
#[cfg(windows)]
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
#[cfg(windows)]
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
#[cfg(windows)]
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
const RUN_SUBKEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
#[cfg(windows)]
const BIOS_SUBKEY: PCWSTR = w!(r"HARDWARE\DESCRIPTION\System\BIOS");
#[cfg(windows)]
const APP_VALUE_W: PCWSTR = w!("DeviceHUB");
#[cfg(windows)]
const LEGACY_APP_VALUE_W: PCWSTR = w!("ASUSlightHub");

const REPO_PATH: &str = "/FafuckTuf/DeviceHUB";
const REPO_PATH_PREFIX: &str = "/FafuckTuf/DeviceHUB/";
const RELEASE_DOWNLOAD_PREFIX: &str = "/FafuckTuf/DeviceHUB/releases/download/";
const LEGACY_REPO_PATH: &str = "/FafuckTuf/ASUSlightHub";
const LEGACY_REPO_PATH_PREFIX: &str = "/FafuckTuf/ASUSlightHub/";
const LEGACY_RELEASE_DOWNLOAD_PREFIX: &str = "/FafuckTuf/ASUSlightHub/releases/download/";
const EXPECTED_EXE_ASSET: &str = "DeviceHUB.exe";
#[cfg(windows)]
const EXPECTED_SHA256_ASSET: &str = "DeviceHUB.exe.sha256";
const LEGACY_EXE_ASSET: &str = "ASUSlightHub.exe";
#[cfg(windows)]
const LEGACY_SHA256_ASSET: &str = "ASUSlightHub.exe.sha256";
const FALLBACK_SHA256_ASSET: &str = "sha256sums.txt";

#[cfg(windows)]
const MIN_OTA_EXE_BYTES: u64 = 1_000_000;
#[cfg(windows)]
const MAX_OTA_EXE_BYTES: u64 = 200_000_000;
#[cfg(windows)]
const MAX_SHA256_FILE_BYTES: u64 = 64 * 1024;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/FafuckTuf/DeviceHUB/releases/latest";

static CACHED_MODEL: OnceLock<DeviceModelInfo> = OnceLock::new();
static CACHED_MOTHERBOARD: OnceLock<MotherboardInfo> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceModelInfo {
    pub display_name: String,
    pub short_name: String,
    pub model_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MotherboardInfo {
    pub detected: bool,
    pub manufacturer: String,
    pub product: String,
    pub display_name: String,
    pub short_name: String,
    pub is_laptop: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub sha256_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub message: String,
}

#[cfg(windows)]
struct RegKeyGuard(HKEY);

#[cfg(windows)]
impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an owned registry key handle opened via `RegOpenKeyExW`
            // and is closed exactly once when `RegKeyGuard` is dropped.
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn reg_read_sz(root: HKEY, subkey: PCWSTR, value_name: PCWSTR) -> Option<String> {
    let mut size: u32 = 0;
    // SAFETY: Passing `pvdata = None` causes `RegGetValueW` to only write the required
    // byte count into the valid stack variable `size`.
    let err = unsafe {
        RegGetValueW(
            root,
            subkey,
            value_name,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if err != ERROR_SUCCESS || size == 0 {
        return None;
    }

    for _ in 0..3 {
        let mut buf: Vec<u16> = vec![0u16; (size as usize).div_ceil(2).max(1)];
        let mut actual_size = (buf.len() * 2) as u32;
        // SAFETY: `buf` is a live, properly aligned `Vec<u16>` of byte length `actual_size`.
        let err = unsafe {
            RegGetValueW(
                root,
                subkey,
                value_name,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast::<c_void>()),
                Some(&mut actual_size),
            )
        };
        if err == ERROR_MORE_DATA {
            size = actual_size;
            continue;
        }
        if err != ERROR_SUCCESS {
            return None;
        }
        let u16_len = (actual_size as usize) / 2;
        let slice = &buf[..u16_len.min(buf.len())];
        let end = slice.iter().position(|&u| u == 0).unwrap_or(slice.len());
        return Some(String::from_utf16_lossy(&slice[..end]));
    }
    None
}

#[cfg(windows)]
fn reg_open_run_for_write() -> Result<RegKeyGuard, String> {
    let mut raw = HKEY::default();
    // SAFETY: `raw` is a valid out-pointer that receives the opened handle on `ERROR_SUCCESS`.
    let err = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_SET_VALUE, &mut raw) };
    if err != ERROR_SUCCESS {
        return Err(format!("RegOpenKeyExW failed with Win32 error {}", err.0));
    }
    Ok(RegKeyGuard(raw))
}

#[cfg(windows)]
fn reg_write_sz(key: &RegKeyGuard, value_name: PCWSTR, data: &str) -> Result<(), String> {
    let mut bytes = Vec::with_capacity((data.len() + 1) * 2);
    for unit in data.encode_utf16().chain(std::iter::once(0)) {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    // SAFETY: `key.0` is an open handle with `KEY_SET_VALUE` access and `bytes` is a valid
    // NUL-terminated UTF-16LE buffer alive for the duration of the call.
    let err = unsafe { RegSetValueExW(key.0, value_name, 0, REG_SZ, Some(&bytes)) };
    if err != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW failed with Win32 error {}", err.0));
    }
    Ok(())
}

#[cfg(windows)]
fn reg_delete_value_if_exists(key: &RegKeyGuard, value_name: PCWSTR) -> Result<(), String> {
    // SAFETY: `key.0` is an open handle with `KEY_SET_VALUE` access and `value_name`
    // is a valid static NUL-terminated UTF-16 string.
    let del_err = unsafe { RegDeleteValueW(key.0, value_name) };
    if del_err == ERROR_SUCCESS || del_err == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(format!(
            "RegDeleteValueW failed with Win32 error {}",
            del_err.0
        ))
    }
}

#[cfg(windows)]
fn expected_autostart_value() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Cannot resolve exe path: {e}"))?;
    Ok(format!("\"{}\" --minimized", exe.display()))
}

fn parse_semver(raw: &str) -> Option<semver::Version> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    semver::Version::parse(stripped).ok()
}

/// Compares semantic versions using `semver::Version` (handling prereleases) — returns `true`
/// only when both inputs parse cleanly and `latest > current`.
pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// Strictly validates that a URL points to the exact `FafuckTuf/DeviceHUB` or legacy
/// `FafuckTuf/ASUSlightHub` GitHub repository over HTTPS with no userinfo, custom port, path
/// traversal, whitespace, control characters, or shell metacharacters.
pub fn is_safe_github_url(raw: &str) -> bool {
    if raw.is_empty()
        || raw.contains("..")
        || raw.contains('\\')
        || raw.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(
                    c,
                    '&' | '|' | '^' | '%' | '<' | '>' | '"' | '\'' | '`' | '$' | ';' | '(' | ')'
                )
        })
    {
        return false;
    }

    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };

    if parsed.scheme() != "https"
        || parsed.host_str() != Some("github.com")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
    {
        return false;
    }

    let path = parsed.path();
    let allowed = path == REPO_PATH
        || path.starts_with(REPO_PATH_PREFIX)
        || path == LEGACY_REPO_PATH
        || path.starts_with(LEGACY_REPO_PATH_PREFIX);
    if !allowed {
        return false;
    }

    !path.split('/').any(|seg| seg == "..")
}

/// Strictly validates a direct GitHub release asset download URL under
/// `https://github.com/FafuckTuf/DeviceHUB/releases/download/<tag>/<file>` or the legacy
/// `https://github.com/FafuckTuf/ASUSlightHub/releases/download/<tag>/<file>`.
pub fn is_safe_release_download_url(raw: &str) -> bool {
    if !is_safe_github_url(raw) {
        return false;
    }

    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };

    if parsed.query().is_some() || parsed.fragment().is_some() {
        return false;
    }

    let Some(rest) = parsed
        .path()
        .strip_prefix(RELEASE_DOWNLOAD_PREFIX)
        .or_else(|| parsed.path().strip_prefix(LEGACY_RELEASE_DOWNLOAD_PREFIX))
    else {
        return false;
    };

    let mut segments = rest.split('/');
    let Some(tag) = segments.next() else {
        return false;
    };
    let Some(file) = segments.next() else {
        return false;
    };

    !tag.is_empty() && !file.is_empty() && tag != "." && file != "." && segments.next().is_none()
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn decode_sha256_hex(hex: &str) -> Option<[u8; 32]> {
    let bytes = hex.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Some(out)
}

fn format_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn is_expected_exe_name(raw: &str) -> bool {
    let name = raw
        .trim_start_matches('*')
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(raw);
    name.eq_ignore_ascii_case(EXPECTED_EXE_ASSET) || name.eq_ignore_ascii_case(LEGACY_EXE_ASSET)
}

fn extract_expected_sha256_token(expected_hex: &str) -> Result<&str, String> {
    let lines: Vec<&str> = expected_hex
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if lines.is_empty() {
        return Err("SHA-256 checksum content is empty".into());
    }

    if lines.len() == 1 {
        let mut parts = lines[0].split_whitespace();
        let token = parts
            .next()
            .ok_or_else(|| "SHA-256 checksum line is empty".to_string())?;
        if let Some(name_raw) = parts.next() {
            if !is_expected_exe_name(name_raw) {
                return Err(format!(
                    "Checksum file targets unexpected file {name_raw:?} (expected {EXPECTED_EXE_ASSET} or {LEGACY_EXE_ASSET})"
                ));
            }
        }
        return Ok(token);
    }

    for line in lines {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name_raw) = parts.next() else {
            continue;
        };
        if is_expected_exe_name(name_raw) {
            return Ok(hash);
        }
    }

    Err(format!(
        "Checksum file does not contain an entry for {EXPECTED_EXE_ASSET} or {LEGACY_EXE_ASSET}"
    ))
}

fn compare_sha256_digests(actual: &[u8], expected: &[u8; 32]) -> Result<(), String> {
    let mut diff: u8 = 0;
    for (&a, &b) in actual.iter().zip(expected.iter()) {
        diff |= a ^ b;
    }

    if diff != 0 {
        return Err(format!(
            "SHA-256 mismatch: expected {}, got {}",
            format_hex_lower(expected),
            format_hex_lower(actual)
        ));
    }

    Ok(())
}

/// Verifies that `bytes` matches `expected_hex`, accepting either a plain 64-character hex digest
/// or standard `sha256sum` output (`<hex>  DeviceHUB.exe` or legacy `ASUSlightHub.exe`, case-insensitive).
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), String> {
    let token = extract_expected_sha256_token(expected_hex)?;
    let expected = decode_sha256_hex(token)
        .ok_or_else(|| format!("Malformed SHA-256 digest: expected 64 hex chars, got {token:?}"))?;

    let actual_digest = Sha256::digest(bytes);
    compare_sha256_digests(actual_digest.as_ref(), &expected)
}

/// Streams `path` through SHA-256 in 64 KiB chunks while validating the PE `MZ` header.
#[cfg(any(windows, test))]
fn verify_exe_file_sha256(path: &std::path::Path, expected_hex: &str) -> Result<(), String> {
    use std::io::Read;

    let token = extract_expected_sha256_token(expected_hex)?;
    let expected = decode_sha256_hex(token)
        .ok_or_else(|| format!("Malformed SHA-256 digest: expected 64 hex chars, got {token:?}"))?;

    let file = std::fs::File::open(path)
        .map_err(|e| format!("Failed to open OTA binary for verification: {e}"))?;
    let mut reader = std::io::BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut magic = [0u8; 2];
    let mut magic_len = 0usize;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Failed to read OTA binary: {e}"))?;
        if n == 0 {
            break;
        }
        if magic_len < 2 {
            let take = (2 - magic_len).min(n);
            magic[magic_len..magic_len + take].copy_from_slice(&buf[..take]);
            magic_len += take;
        }
        hasher.update(&buf[..n]);
    }

    if magic_len < 2 || &magic != b"MZ" {
        return Err("Downloaded OTA file is not a valid Windows executable".into());
    }

    let actual_digest = hasher.finalize();
    compare_sha256_digests(actual_digest.as_ref(), &expected)
}

/// Validates that an [`UpdateCheckResult`] represents an installable OTA update with both
/// an executable download URL and a SHA-256 checksum URL.
pub fn update_is_installable(check: &UpdateCheckResult) -> Result<(&str, &str), String> {
    if !check.update_available {
        return Err("No update is currently available".into());
    }
    let download_url = check
        .download_url
        .as_deref()
        .ok_or_else(|| "Release does not provide an executable download URL".to_string())?;
    let sha256_url = check.sha256_url.as_deref().ok_or_else(|| {
        "Refusing unverified OTA update: release does not provide a SHA-256 checksum asset"
            .to_string()
    })?;
    Ok((download_url, sha256_url))
}

const PROTECTED_DIR_MSG: &str = "PROTECTED_DIR: Cannot update inside a protected folder (e.g. Program Files) without Administrator privileges. Run DeviceHUB as Administrator or move it to a user-writable folder.";
const REMOVE_RETRY_ATTEMPTS: usize = 6;
const REMOVE_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(150);

struct ProbeFileGuard(std::path::PathBuf);

impl Drop for ProbeFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn map_probe_error(parent: &Path, err: std::io::Error) -> String {
    let is_readonly = parent.metadata().is_ok_and(|m| m.permissions().readonly());
    if err.kind() == std::io::ErrorKind::PermissionDenied || is_readonly {
        PROTECTED_DIR_MSG.to_string()
    } else {
        format!(
            "Cannot write to executable directory {}: {err}",
            parent.display()
        )
    }
}

/// Verifies that the directory containing `current_exe` is writable before downloading an OTA
/// update, by creating and immediately deleting a temporary probe file.
pub fn ensure_exe_dir_writable(current_exe: &Path) -> Result<(), String> {
    let parent = current_exe
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "Failed to resolve executable directory".to_string())?;
    let probe_path = parent.join(format!(".devicehub_ota_probe_{}.tmp", std::process::id()));

    let file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe_path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&probe_path)
            .map_err(|open_err| map_probe_error(parent, open_err))?,
        Err(e) => return Err(map_probe_error(parent, e)),
    };

    let _guard = ProbeFileGuard(probe_path);
    drop(file);
    Ok(())
}

/// Removes `path` if present, retrying up to 6 times (150ms apart) on `PermissionDenied` so brief
/// antivirus locks immediately after process exit do not leave stale `.exe.old` backups behind.
fn remove_file_with_retry(path: &Path) -> std::io::Result<()> {
    let mut last_err = None;
    for attempt in 0..REMOVE_RETRY_ATTEMPTS {
        match std::fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                last_err = Some(e);
                if attempt + 1 < REMOVE_RETRY_ATTEMPTS {
                    std::thread::sleep(REMOVE_RETRY_DELAY);
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Failed to remove file after retries",
        )
    }))
}

/// Returns `true` for empty strings or common OEM SMBIOS placeholder values.
pub fn is_placeholder_smbios_value(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "to be filled by o.e.m."
            | "to be filled by oem"
            | "default string"
            | "none"
            | "n/a"
            | "not applicable"
            | "not specified"
            | "unknown"
            | "system product name"
            | "system manufacturer"
            | "base board product name"
            | "base board manufacturer"
            | "motherboard"
            | "standard"
            | "0000"
            | "0"
            | "-"
            | "x.x"
    )
}

/// Maps verbose SMBIOS board manufacturer strings to concise display brands.
pub fn normalize_board_manufacturer(raw: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("asustek") || lower.contains("asus") {
        "ASUS".into()
    } else if lower.contains("gigabyte") {
        "GIGABYTE".into()
    } else if lower.contains("micro-star") || lower.contains("msi") {
        "MSI".into()
    } else if lower.contains("asrock") {
        "ASRock".into()
    } else if lower.contains("biostar") {
        "BIOSTAR".into()
    } else if lower.contains("evga") {
        "EVGA".into()
    } else if lower.contains("lenovo") {
        "Lenovo".into()
    } else if lower.contains("hewlett-packard") || lower == "hp" || lower.starts_with("hp ") {
        "HP".into()
    } else if lower.contains("dell") {
        "Dell".into()
    } else if lower.contains("acer") {
        "Acer".into()
    } else if lower.contains("intel") {
        "Intel".into()
    } else if lower.contains("apple") {
        "Apple".into()
    } else if lower.contains("colorful") {
        "Colorful".into()
    } else if lower.contains("maxsun") {
        "MAXSUN".into()
    } else {
        trimmed.to_string()
    }
}

/// Builds a sanitized [`MotherboardInfo`] from optional raw SMBIOS strings and laptop flag.
pub fn build_motherboard_info(
    raw_manufacturer: Option<&str>,
    raw_product: Option<&str>,
    is_laptop: bool,
) -> MotherboardInfo {
    let clean_manufacturer = raw_manufacturer
        .map(str::trim)
        .filter(|s| !is_placeholder_smbios_value(s))
        .map(normalize_board_manufacturer)
        .unwrap_or_default();

    let product = raw_product
        .map(str::trim)
        .filter(|s| !is_placeholder_smbios_value(s))
        .unwrap_or_default()
        .to_string();

    if product.is_empty() {
        return MotherboardInfo {
            detected: false,
            manufacturer: String::new(),
            product: String::new(),
            display_name: String::new(),
            short_name: String::new(),
            is_laptop,
        };
    }

    let display_name = if clean_manufacturer.is_empty()
        || product
            .to_ascii_lowercase()
            .starts_with(&clean_manufacturer.to_ascii_lowercase())
    {
        product.clone()
    } else {
        format!("{clean_manufacturer} {product}")
    };

    let short_name = if display_name.chars().count() > 18 {
        display_name
            .chars()
            .take(18)
            .collect::<String>()
            .trim()
            .to_string()
    } else {
        display_name.clone()
    };

    MotherboardInfo {
        detected: true,
        manufacturer: clean_manufacturer,
        product,
        display_name,
        short_name,
        is_laptop,
    }
}

/// Formats a raw system product name into a sanitized [`DeviceModelInfo`].
pub fn build_device_model_info(raw_product: &str) -> DeviceModelInfo {
    let parts: Vec<&str> = raw_product.split_whitespace().collect();
    let (display_name, model_code) = if let Some(last) = parts.last() {
        if last.contains('_') && parts.len() > 1 {
            let code = last.split('_').next().unwrap_or(last).to_string();
            let name = parts[..parts.len() - 1].join(" ");
            (name, code)
        } else {
            (raw_product.to_string(), String::new())
        }
    } else {
        (raw_product.to_string(), String::new())
    };

    let short_name = if display_name.chars().count() > 18 {
        display_name
            .chars()
            .take(18)
            .collect::<String>()
            .trim()
            .to_string()
    } else {
        display_name.clone()
    };

    DeviceModelInfo {
        display_name,
        short_name,
        model_code,
    }
}

#[cfg(target_os = "linux")]
fn read_dmi_field(path: &str) -> Option<String> {
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if is_placeholder_smbios_value(trimmed) {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(target_os = "linux")]
fn detect_linux_is_laptop() -> bool {
    if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
        if entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("BAT"))
        {
            return true;
        }
    }
    if let Ok(chassis) = std::fs::read_to_string("/sys/class/dmi/id/chassis_type") {
        return is_laptop_chassis_type(&chassis);
    }
    false
}

#[cfg(any(target_os = "linux", test))]
fn is_laptop_chassis_type(raw: &str) -> bool {
    matches!(
        raw.trim(),
        "8" | "9" | "10" | "11" | "14" | "30" | "31" | "32"
    )
}

#[cfg(target_os = "macos")]
fn read_macos_hw_model() -> Option<String> {
    let out = Command::new("sysctl")
        .args(["-n", "hw.model"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let model = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if model.is_empty() {
        None
    } else {
        Some(model)
    }
}

#[cfg(target_os = "linux")]
fn linux_autostart_path() -> Option<PathBuf> {
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))?;
    Some(config_home.join("autostart").join("devicehub.desktop"))
}

#[cfg(any(target_os = "linux", test))]
fn format_linux_desktop_entry(exe_path: &Path) -> String {
    let escaped = exe_path
        .to_string_lossy()
        .replace(['\r', '\n'], "")
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=DeviceHUB\n\
         Exec=\"{escaped}\" --minimized\n\
         X-GNOME-Autostart-enabled=true\n\
         Terminal=false\n"
    )
}

#[cfg(target_os = "macos")]
fn macos_launch_agent_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| {
        h.join("Library")
            .join("LaunchAgents")
            .join("com.devicehub.app.plist")
    })
}

#[cfg(any(target_os = "macos", test))]
fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(any(target_os = "macos", test))]
fn format_macos_launch_agent_plist(exe_path: &Path) -> String {
    let escaped = xml_escape(&exe_path.to_string_lossy());
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
             <key>Label</key>\n\
             <string>com.devicehub.app</string>\n\
             <key>ProgramArguments</key>\n\
             <array>\n\
                 <string>{escaped}</string>\n\
                 <string>--minimized</string>\n\
             </array>\n\
             <key>RunAtLoad</key>\n\
             <true/>\n\
         </dict>\n\
         </plist>\n"
    )
}

#[cfg(any(not(windows), test))]
fn parse_github_release_json_for_suffix(
    json: &str,
    preferred_suffix: &str,
    default_url: &str,
) -> Option<UpdateCheckResult> {
    let root: serde_json::Value = serde_json::from_str(json).ok()?;
    let raw_tag = root.get("tag_name")?.as_str()?.trim();
    if raw_tag.is_empty() {
        return None;
    }
    let latest = raw_tag
        .strip_prefix('v')
        .or_else(|| raw_tag.strip_prefix('V'))
        .unwrap_or(raw_tag)
        .to_string();
    let rel_url = root
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| is_safe_github_url(s))
        .unwrap_or(default_url)
        .to_string();

    let suffix_lower = preferred_suffix.to_ascii_lowercase();
    let mut dl_asset_name: Option<String> = None;
    let mut dl_url: Option<String> = None;
    let mut sha_url: Option<String> = None;

    if let Some(assets) = root.get("assets").and_then(serde_json::Value::as_array) {
        for asset in assets {
            let Some(name) = asset.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Some(url) = asset
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            if !is_safe_release_download_url(url) {
                continue;
            }
            if dl_url.is_none() && name.to_ascii_lowercase().ends_with(&suffix_lower) {
                dl_asset_name = Some(name.to_ascii_lowercase());
                dl_url = Some(url.to_string());
            }
        }

        let expected_sha_name = dl_asset_name.map(|n| format!("{n}.sha256"));
        for asset in assets {
            let Some(name) = asset.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Some(url) = asset
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            if !is_safe_release_download_url(url) {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            if expected_sha_name.as_deref() == Some(lower.as_str()) {
                sha_url = Some(url.to_string());
                break;
            }
            if sha_url.is_none() && lower == FALLBACK_SHA256_ASSET {
                sha_url = Some(url.to_string());
            }
        }
    }

    let update_available = is_newer_version(&latest, APP_VERSION);
    let message = if update_available {
        format!("Доступне оновлення v{latest}")
    } else {
        format!("У вас остання версія (v{APP_VERSION})")
    };

    Some(UpdateCheckResult {
        current_version: APP_VERSION.into(),
        latest_version: Some(latest),
        update_available,
        release_url: rel_url,
        download_url: dl_url,
        sha256_url: sha_url,
        expected_sha256: None,
        message,
    })
}

/// Reads motherboard SMBIOS identity once from the OS and caches it via `OnceLock`.
pub fn detect_motherboard() -> MotherboardInfo {
    CACHED_MOTHERBOARD
        .get_or_init(|| {
            #[cfg(windows)]
            {
                let mfg = reg_read_sz(HKEY_LOCAL_MACHINE, BIOS_SUBKEY, w!("BaseBoardManufacturer"));
                let prod = reg_read_sz(HKEY_LOCAL_MACHINE, BIOS_SUBKEY, w!("BaseBoardProduct"));
                let is_laptop = crate::backends::battery::query_laptop_battery().is_some();
                build_motherboard_info(mfg.as_deref(), prod.as_deref(), is_laptop)
            }

            #[cfg(target_os = "linux")]
            {
                let mfg = read_dmi_field("/sys/class/dmi/id/board_vendor");
                let prod = read_dmi_field("/sys/class/dmi/id/board_name");
                let is_laptop = detect_linux_is_laptop();
                build_motherboard_info(mfg.as_deref(), prod.as_deref(), is_laptop)
            }

            #[cfg(target_os = "macos")]
            {
                let model = read_macos_hw_model();
                let is_laptop = model.as_deref().is_some_and(|m| m.starts_with("MacBook"));
                build_motherboard_info(Some("Apple"), model.as_deref(), is_laptop)
            }

            #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
            {
                build_motherboard_info(None, None, false)
            }
        })
        .clone()
}

/// Reads the real PC / laptop model name once from the OS and caches it via `OnceLock`.
pub fn detect_system_model() -> DeviceModelInfo {
    CACHED_MODEL
        .get_or_init(|| {
            #[cfg(windows)]
            {
                let query_val = |value_name: PCWSTR| -> Option<String> {
                    let val = reg_read_sz(HKEY_LOCAL_MACHINE, BIOS_SUBKEY, value_name)?;
                    let trimmed = val.trim();
                    if is_placeholder_smbios_value(trimmed) {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                };

                let raw_product = query_val(w!("SystemProductName"))
                    .or_else(|| query_val(w!("BaseBoardProduct")))
                    .unwrap_or_else(|| "PC Keyboard".into());

                build_device_model_info(&raw_product)
            }

            #[cfg(target_os = "linux")]
            {
                let raw_product = read_dmi_field("/sys/class/dmi/id/product_name")
                    .or_else(|| read_dmi_field("/sys/class/dmi/id/board_name"))
                    .unwrap_or_else(|| "PC Keyboard".into());
                build_device_model_info(&raw_product)
            }

            #[cfg(target_os = "macos")]
            {
                let raw_product = read_macos_hw_model().unwrap_or_else(|| "Mac".into());
                build_device_model_info(&raw_product)
            }

            #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
            DeviceModelInfo {
                display_name: "Keyboard".into(),
                short_name: "Keyboard".into(),
                model_code: String::new(),
            }
        })
        .clone()
}

/// Checks if DeviceHUB is registered to launch at login/startup.
pub fn is_autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        reg_read_sz(HKEY_CURRENT_USER, RUN_SUBKEY, APP_VALUE_W)
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
    }
    #[cfg(target_os = "linux")]
    {
        linux_autostart_path().is_some_and(|p| p.is_file())
    }
    #[cfg(target_os = "macos")]
    {
        macos_launch_agent_path().is_some_and(|p| p.is_file())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        false
    }
}

/// Enables or disables starting DeviceHUB automatically with the OS (launching with `--minimized`).
/// On Windows, also removes any legacy `ASUSlightHub` Run value so Windows never launches duplicate entries.
pub fn set_autostart_enabled(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        if enable {
            let val = expected_autostart_value()?;
            let key = reg_open_run_for_write()?;
            reg_write_sz(&key, APP_VALUE_W, &val)?;
            let _ = reg_delete_value_if_exists(&key, LEGACY_APP_VALUE_W);
            Ok(())
        } else {
            let mut raw = HKEY::default();
            // SAFETY: `raw` is a valid out-pointer receiving the opened handle on `ERROR_SUCCESS`.
            let open_err =
                unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_SET_VALUE, &mut raw) };
            if open_err == ERROR_FILE_NOT_FOUND {
                return Ok(());
            }
            if open_err != ERROR_SUCCESS {
                return Err(format!(
                    "RegOpenKeyExW failed with Win32 error {}",
                    open_err.0
                ));
            }
            let key = RegKeyGuard(raw);
            reg_delete_value_if_exists(&key, APP_VALUE_W)?;
            let _ = reg_delete_value_if_exists(&key, LEGACY_APP_VALUE_W);
            Ok(())
        }
    }
    #[cfg(target_os = "linux")]
    {
        let path = linux_autostart_path()
            .ok_or_else(|| "Cannot resolve XDG autostart directory".to_string())?;
        if enable {
            let exe =
                std::env::current_exe().map_err(|e| format!("Cannot resolve exe path: {e}"))?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
            }
            std::fs::write(&path, format_linux_desktop_entry(&exe))
                .map_err(|e| format!("Failed to write {}: {e}", path.display()))
        } else {
            match std::fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("Failed to remove {}: {e}", path.display())),
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let path = macos_launch_agent_path()
            .ok_or_else(|| "Cannot resolve ~/Library/LaunchAgents directory".to_string())?;
        if enable {
            let exe =
                std::env::current_exe().map_err(|e| format!("Cannot resolve exe path: {e}"))?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
            }
            std::fs::write(&path, format_macos_launch_agent_plist(&exe))
                .map_err(|e| format!("Failed to write {}: {e}", path.display()))
        } else {
            match std::fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("Failed to remove {}: {e}", path.display())),
            }
        }
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = enable;
        Ok(())
    }
}

/// If autostart is currently enabled, ensures its command points to the current
/// executable path and includes `--minimized`. Returns `Ok(true)` if the entry was updated.
pub fn ensure_autostart_path_current() -> Result<bool, String> {
    #[cfg(windows)]
    {
        let Some(existing) = reg_read_sz(HKEY_CURRENT_USER, RUN_SUBKEY, APP_VALUE_W) else {
            return Ok(false);
        };
        let expected = expected_autostart_value()?;
        if existing.trim().eq_ignore_ascii_case(&expected) {
            return Ok(false);
        }
        let key = reg_open_run_for_write()?;
        reg_write_sz(&key, APP_VALUE_W, &expected)?;
        log::info!(
            "Updated autostart registry entry from {:?} to {:?}",
            existing,
            expected
        );
        Ok(true)
    }
    #[cfg(target_os = "linux")]
    {
        let Some(path) = linux_autostart_path() else {
            return Ok(false);
        };
        if !path.is_file() {
            return Ok(false);
        }
        let exe = std::env::current_exe().map_err(|e| format!("Cannot resolve exe path: {e}"))?;
        let expected = format_linux_desktop_entry(&exe);
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        if existing == expected {
            return Ok(false);
        }
        std::fs::write(&path, expected)
            .map_err(|e| format!("Failed to update {}: {e}", path.display()))?;
        Ok(true)
    }
    #[cfg(target_os = "macos")]
    {
        let Some(path) = macos_launch_agent_path() else {
            return Ok(false);
        };
        if !path.is_file() {
            return Ok(false);
        }
        let exe = std::env::current_exe().map_err(|e| format!("Cannot resolve exe path: {e}"))?;
        let expected = format_macos_launch_agent_plist(&exe);
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        if existing == expected {
            return Ok(false);
        }
        std::fs::write(&path, expected)
            .map_err(|e| format!("Failed to update {}: {e}", path.display()))?;
        Ok(true)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Ok(false)
    }
}

/// Checks latest release metadata and exact `DeviceHUB.exe` (or legacy `ASUSlightHub.exe`) /
/// checksum asset download URLs.
pub fn check_github_updates() -> UpdateCheckResult {
    let default_url = "https://github.com/FafuckTuf/DeviceHUB/releases".to_string();
    #[cfg(windows)]
    {
        let script = format!(
            r#"
$ErrorActionPreference = 'Stop'
$r = Invoke-RestMethod -Uri '{GITHUB_RELEASES_API}' -Headers @{{ 'User-Agent' = 'DeviceHUB' }} -TimeoutSec 8
$exe = $r.assets | Where-Object {{ $_.name -ieq '{EXPECTED_EXE_ASSET}' }} | Select-Object -First 1
if (-not $exe) {{
    $exe = $r.assets | Where-Object {{ $_.name -ieq '{LEGACY_EXE_ASSET}' }} | Select-Object -First 1
}}
$sha = $r.assets | Where-Object {{ $_.name -ieq '{EXPECTED_SHA256_ASSET}' }} | Select-Object -First 1
if (-not $sha) {{
    $sha = $r.assets | Where-Object {{ $_.name -ieq '{LEGACY_SHA256_ASSET}' }} | Select-Object -First 1
}}
if (-not $sha) {{
    $sha = $r.assets | Where-Object {{ $_.name -ieq '{FALLBACK_SHA256_ASSET}' }} | Select-Object -First 1
}}
$dl = if ($exe) {{ $exe.browser_download_url }} else {{ '' }}
$sh = if ($sha) {{ $sha.browser_download_url }} else {{ '' }}
Write-Output "$($r.tag_name)|$($r.html_url)|$dl|$sh"
"#
        );
        if let Ok(out) = Command::new(windows_powershell_path())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let parts: Vec<&str> = text.splitn(4, '|').collect();
                if parts.len() >= 2 {
                    let raw_tag = parts[0].trim();
                    let latest = raw_tag
                        .strip_prefix('v')
                        .or_else(|| raw_tag.strip_prefix('V'))
                        .unwrap_or(raw_tag)
                        .to_string();
                    let rel_url = parts[1].trim().to_string();
                    let dl_url = parts
                        .get(2)
                        .map(|s| s.trim().to_string())
                        .filter(|s| is_safe_release_download_url(s));
                    let sha_url = parts
                        .get(3)
                        .map(|s| s.trim().to_string())
                        .filter(|s| is_safe_release_download_url(s));
                    let update_available = is_newer_version(&latest, APP_VERSION);
                    let msg = if update_available {
                        format!("Доступне OTA-оновлення v{latest}")
                    } else {
                        format!("У вас остання версія (v{APP_VERSION})")
                    };
                    return UpdateCheckResult {
                        current_version: APP_VERSION.into(),
                        latest_version: Some(latest),
                        update_available,
                        release_url: if is_safe_github_url(&rel_url) {
                            rel_url
                        } else {
                            default_url
                        },
                        download_url: dl_url,
                        sha256_url: sha_url,
                        expected_sha256: None,
                        message: msg,
                    };
                }
            }
        }
    }

    #[cfg(not(windows))]
    {
        let preferred_suffix = if cfg!(target_os = "macos") {
            ".dmg"
        } else {
            ".appimage"
        };
        if let Ok(out) = Command::new("curl")
            .args([
                "-fsSL",
                "-H",
                "User-Agent: DeviceHUB",
                "-H",
                "Accept: application/vnd.github+json",
                "--max-time",
                "10",
                GITHUB_RELEASES_API,
            ])
            .output()
        {
            if out.status.success() {
                let body = String::from_utf8_lossy(&out.stdout);
                if let Some(res) =
                    parse_github_release_json_for_suffix(&body, preferred_suffix, &default_url)
                {
                    return res;
                }
            }
        }
    }

    UpdateCheckResult {
        current_version: APP_VERSION.into(),
        latest_version: None,
        update_available: false,
        release_url: default_url,
        download_url: None,
        sha256_url: None,
        expected_sha256: None,
        message: "Не вдалося перевірити оновлення (перевірте інтернет)".into(),
    }
}

/// Downloads a new release binary and its SHA-256 checksum asset, verifies PE header and exact
/// SHA-256 digest, swaps the running executable in-place with immediate rollback on error, and
/// relaunches the updated binary.
pub fn download_and_install_update_verified(
    download_url: &str,
    sha256_url: Option<&str>,
) -> Result<(), String> {
    if !is_safe_release_download_url(download_url) {
        return Err("Invalid OTA download URL".into());
    }

    let sha_url = sha256_url.ok_or_else(|| {
        "Refusing unverified OTA update: release does not provide a SHA-256 checksum asset"
            .to_string()
    })?;
    if !is_safe_release_download_url(sha_url) {
        return Err("Invalid OTA SHA-256 checksum URL".into());
    }

    #[cfg(windows)]
    {
        let current_exe =
            std::env::current_exe().map_err(|e| format!("Failed to locate current exe: {e}"))?;
        ensure_exe_dir_writable(&current_exe)?;
        let current_pid = std::process::id();
        // Stage next to `current_exe` (already verified writable) so `fs::rename` is atomic.
        let stage_dir = current_exe
            .parent()
            .ok_or_else(|| "Failed to resolve executable directory".to_string())?
            .to_path_buf();
        let temp_exe = stage_dir.join(format!("DeviceHUB_ota_{current_pid}.exe"));
        let temp_sha = stage_dir.join(format!("DeviceHUB_ota_{current_pid}.sha256"));

        let cleanup_temps = || {
            let _ = std::fs::remove_file(&temp_exe);
            let _ = std::fs::remove_file(&temp_sha);
        };

        // 1. Download executable and checksum using env vars (no string interpolation).
        let dl_script = r#"
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest -Uri $env:LH_OTA_URL -OutFile $env:LH_OTA_TMP -UseBasicParsing -TimeoutSec 60
Invoke-WebRequest -Uri $env:LH_OTA_SHA_URL -OutFile $env:LH_OTA_SHA_TMP -UseBasicParsing -TimeoutSec 30
"#;
        let out = Command::new(windows_powershell_path())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                dl_script,
            ])
            .env("LH_OTA_URL", download_url)
            .env("LH_OTA_TMP", &temp_exe)
            .env("LH_OTA_SHA_URL", sha_url)
            .env("LH_OTA_SHA_TMP", &temp_sha)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| {
                cleanup_temps();
                format!("OTA download failed: {e}")
            })?;

        if !out.status.success() {
            cleanup_temps();
            return Err(format!(
                "OTA download error: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }

        // 2. Read and validate checksum file.
        let sha_meta = std::fs::metadata(&temp_sha).map_err(|e| {
            cleanup_temps();
            format!("OTA checksum file missing: {e}")
        })?;
        if sha_meta.len() == 0 || sha_meta.len() > MAX_SHA256_FILE_BYTES {
            cleanup_temps();
            return Err("OTA checksum file has an unexpected size".into());
        }
        let sha_text = std::fs::read_to_string(&temp_sha).map_err(|e| {
            cleanup_temps();
            format!("Failed to read OTA checksum file: {e}")
        })?;
        let _ = std::fs::remove_file(&temp_sha);

        // 3. Validate downloaded executable size, PE magic ("MZ"), and exact SHA-256 digest.
        let exe_meta = std::fs::metadata(&temp_exe).map_err(|e| {
            let _ = std::fs::remove_file(&temp_exe);
            format!("OTA file missing: {e}")
        })?;
        if exe_meta.len() < MIN_OTA_EXE_BYTES || exe_meta.len() > MAX_OTA_EXE_BYTES {
            let _ = std::fs::remove_file(&temp_exe);
            return Err(format!(
                "Downloaded OTA binary has unexpected size ({} bytes)",
                exe_meta.len()
            ));
        }

        if let Err(err) = verify_exe_file_sha256(&temp_exe, &sha_text) {
            let _ = std::fs::remove_file(&temp_exe);
            return Err(format!("OTA integrity verification failed: {err}"));
        }

        // 4. Atomic-style in-place swap with immediate rollback on any failure.
        let old_exe = current_exe.with_extension("exe.old");
        if old_exe.exists() {
            if let Err(e) = std::fs::remove_file(&old_exe) {
                log::warn!("Could not remove stale backup {}: {e}", old_exe.display());
            }
        }

        if let Err(e) = std::fs::rename(&current_exe, &old_exe) {
            let _ = std::fs::remove_file(&temp_exe);
            return Err(format!("Failed to move current executable aside: {e}"));
        }

        let install_res = match std::fs::rename(&temp_exe, &current_exe) {
            Ok(()) => Ok(()),
            Err(_) => std::fs::copy(&temp_exe, &current_exe)
                .map(|_| {
                    let _ = std::fs::remove_file(&temp_exe);
                })
                .map_err(|e| format!("Failed to place updated executable: {e}")),
        };

        if let Err(err) = install_res {
            let _ = std::fs::remove_file(&current_exe);
            if let Err(rb_err) = std::fs::rename(&old_exe, &current_exe) {
                log::error!("OTA rollback failed: {rb_err}");
            }
            let _ = std::fs::remove_file(&temp_exe);
            log::error!("OTA install failed and was rolled back: {err}");
            return Err(err);
        }

        // 5. Relaunch updated binary with --after-ota and --wait-pid so it waits for our exit;
        //    rollback if spawning fails.
        if let Err(spawn_err) = Command::new(&current_exe)
            .arg("--after-ota")
            .arg("--wait-pid")
            .arg(current_pid.to_string())
            .spawn()
        {
            let _ = std::fs::rename(&current_exe, &temp_exe);
            if let Err(rb_err) = std::fs::rename(&old_exe, &current_exe) {
                log::error!("OTA relaunch rollback failed: {rb_err}");
            }
            log::error!("Failed to launch updated executable, rolled back: {spawn_err}");
            return Err(format!(
                "Failed to launch updated executable (rolled back): {spawn_err}"
            ));
        }

        log::info!(
            "OTA update verified, installed, and relaunched from {}",
            current_exe.display()
        );
        Ok(())
    }

    #[cfg(not(windows))]
    {
        Err("OTA update is supported on Windows only".into())
    }
}

/// Removes stale `*.exe.old` backups next to the current executable and temporary
/// `DeviceHUB_ota_*` / legacy `ASUSlightHub_ota_*` files left behind by previous update attempts.
pub fn cleanup_ota_artifacts() {
    if let Ok(current_exe) = std::env::current_exe() {
        let explicit_old = current_exe.with_extension("exe.old");
        if explicit_old.exists() {
            if let Err(e) = remove_file_with_retry(&explicit_old) {
                log::warn!(
                    "Failed to remove stale OTA backup {}: {e}",
                    explicit_old.display()
                );
            }
        }

        if let Some(dir) = current_exe.parent() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path == explicit_old {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if name.ends_with(".exe.old") {
                        if let Err(e) = remove_file_with_retry(&path) {
                            log::warn!("Failed to remove stale OTA backup {}: {e}", path.display());
                        }
                    }
                }
            }
        }
    }

    let mut candidate_dirs = vec![std::env::temp_dir()];
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(dir) = current_exe.parent() {
            candidate_dirs.push(dir.to_path_buf());
        }
    }
    if let Some(cfg_dir) = dirs::config_dir() {
        candidate_dirs.push(cfg_dir.join("DeviceHUB"));
        candidate_dirs.push(cfg_dir.join("ASUSlightHub"));
    }

    for dir in candidate_dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let is_ota_temp = (name.starts_with("devicehub_ota_")
                || name.starts_with("asuslighthub_ota_"))
                && (name.ends_with(".exe") || name.ends_with(".sha256"));
            if is_ota_temp {
                if let Err(e) = std::fs::remove_file(&path) {
                    log::warn!("Failed to remove stale OTA temp {}: {e}", path.display());
                }
            }
        }
    }
}

/// Returns `(battery_percent 0..=100, is_ac_plugged)` for the laptop via OS power telemetry.
pub fn get_laptop_battery_status() -> (u8, bool) {
    #[cfg(windows)]
    {
        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: `&mut status` is a valid, properly aligned pointer to `SYSTEM_POWER_STATUS`.
        if unsafe { GetSystemPowerStatus(&mut status) }.is_ok() {
            let pct = if status.BatteryLifePercent <= 100 {
                status.BatteryLifePercent
            } else {
                100
            };
            let plugged = status.ACLineStatus == 1;
            return (pct, plugged);
        }
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        if let Some(info) = crate::backends::battery::query_laptop_battery() {
            return info;
        }
    }
    (100, true)
}

/// Maps laptop battery percentage (0..=100) to an intuitive RGB color.
pub fn battery_percent_to_color(percent: u8) -> RgbColor {
    let p = percent.min(100);
    let red = RgbColor::new(255, 20, 32);
    let orange = RgbColor::new(255, 130, 0);
    let lime = RgbColor::new(110, 255, 40);
    let green = RgbColor::new(0, 255, 110);

    if p <= 20 {
        red
    } else if p <= 50 {
        RgbColor::lerp(red, orange, (p - 20) as f32 / 30.0)
    } else if p <= 85 {
        RgbColor::lerp(orange, lime, (p - 50) as f32 / 35.0)
    } else {
        RgbColor::lerp(lime, green, (p - 85) as f32 / 15.0)
    }
}

fn system_root_dir() -> PathBuf {
    std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

/// Resolves the absolute path to a Windows system DLL under `%SystemRoot%\System32`
/// (default `C:\Windows\System32`) to prevent DLL planting via unqualified `LoadLibraryW` calls.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn windows_system32_dll_path(dll_name: &str) -> PathBuf {
    system_root_dir().join("System32").join(dll_name)
}

/// Resolves the absolute path to Windows PowerShell under `%SystemRoot%` (default `C:\Windows`)
/// so `CreateProcessW` never falls back to a planted `powershell.exe` next to `DeviceHUB.exe`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn windows_powershell_path() -> PathBuf {
    system_root_dir()
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe")
}

/// Resolves the absolute path to Windows Explorer under `%SystemRoot%` (default `C:\Windows`)
/// to prevent binary planting when launching from `Downloads\` or shared folders.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn windows_explorer_path() -> PathBuf {
    system_root_dir().join("explorer.exe")
}

/// Opens a strictly validated GitHub URL in the default browser without `cmd /C` shell injection.
pub fn open_url_in_browser(url: &str) -> Result<(), String> {
    if !is_safe_github_url(url) {
        return Err("Only safe DeviceHUB GitHub URLs are allowed".into());
    }
    #[cfg(windows)]
    {
        Command::new(windows_powershell_path())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "Start-Process -FilePath $env:LH_OPEN_URL",
            ])
            .env("LH_OPEN_URL", url)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Failed to launch xdg-open: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Failed to launch open: {e}"))?;
    }
    Ok(())
}

/// Opens the official Nefarius ViGEmBus releases page in the default browser without shell interpolation.
pub fn open_vigem_releases_url() -> Result<(), String> {
    let url = crate::backends::vigem::VIGEM_RELEASES_URL;
    #[cfg(windows)]
    {
        Command::new(windows_powershell_path())
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "Start-Process -FilePath $env:LH_OPEN_URL",
            ])
            .env("LH_OPEN_URL", url)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        let _ = url;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.5.0", "0.4.1"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(is_newer_version("V1.0.0", "0.9.9"));
        assert!(is_newer_version("0.5.0", "0.5.0-beta.1"));
        assert!(is_newer_version("0.5.0-alpha.1", "0.4.1"));
        assert!(!is_newer_version("0.5.0-beta.1", "0.5.0"));
        assert!(!is_newer_version("0.5.0", "0.5.0"));
        assert!(!is_newer_version("0.4.9", "0.5.0"));
        assert!(!is_newer_version("invalid", "0.4.1"));
        assert!(!is_newer_version("0.5.0", "not-a-version"));
        assert!(!is_newer_version("vv1.0.0", "0.9.9"));
    }

    #[test]
    fn github_url_validator_enforces_strict_repo_bounds() {
        assert!(is_safe_github_url("https://github.com/FafuckTuf/DeviceHUB"));
        assert!(is_safe_github_url(
            "https://github.com/FafuckTuf/DeviceHUB/releases/latest"
        ));
        assert!(is_safe_github_url(
            "https://github.com/FafuckTuf/DeviceHUB/releases"
        ));
        assert!(is_safe_github_url(
            "https://github.com/FafuckTuf/ASUSlightHub"
        ));
        assert!(is_safe_github_url(
            "https://github.com/FafuckTuf/ASUSlightHub/releases/latest"
        ));
        assert!(is_safe_github_url(
            "https://github.com/FafuckTuf/ASUSlightHub/releases"
        ));

        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/DeviceHUB2"
        ));
        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/DeviceHUBAnything"
        ));
        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/ASUSlightHub2"
        ));
        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/ASUSlightHubAnything"
        ));
        assert!(!is_safe_github_url(
            "https://github.com@evil.com/FafuckTuf/DeviceHUB"
        ));
        assert!(!is_safe_github_url(
            "https://github.com@evil.com/FafuckTuf/ASUSlightHub"
        ));
        assert!(!is_safe_github_url(
            "https://user:pass@github.com/FafuckTuf/DeviceHUB"
        ));
        assert!(!is_safe_github_url(
            "https://github.com:8443/FafuckTuf/DeviceHUB"
        ));
        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/DeviceHUB/../other"
        ));
        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/ASUSlightHub/releases/download/../evil"
        ));
        assert!(!is_safe_github_url("http://github.com/FafuckTuf/DeviceHUB"));
        assert!(!is_safe_github_url("https://evil.com/FafuckTuf/DeviceHUB"));
        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/DeviceHUB&calc.exe"
        ));
        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/DeviceHUB | whoami"
        ));
        assert!(!is_safe_github_url(
            "https://github.com/FafuckTuf/DeviceHUB\n"
        ));
    }

    #[test]
    fn release_download_url_validator_works() {
        assert!(is_safe_release_download_url(
            "https://github.com/FafuckTuf/DeviceHUB/releases/download/v0.6.0/DeviceHUB.exe"
        ));
        assert!(is_safe_release_download_url(
            "https://github.com/FafuckTuf/DeviceHUB/releases/download/v0.6.0/DeviceHUB.exe.sha256"
        ));
        assert!(is_safe_release_download_url(
            "https://github.com/FafuckTuf/ASUSlightHub/releases/download/v0.5.0/ASUSlightHub.exe"
        ));
        assert!(is_safe_release_download_url(
            "https://github.com/FafuckTuf/ASUSlightHub/releases/download/v0.5.0/ASUSlightHub.exe.sha256"
        ));
        assert!(is_safe_release_download_url(
            "https://github.com/FafuckTuf/ASUSlightHub/releases/download/v0.6.0/DeviceHUB.exe"
        ));
        assert!(!is_safe_release_download_url(
            "https://github.com/FafuckTuf/DeviceHUB/releases/latest"
        ));
        assert!(!is_safe_release_download_url(
            "https://github.com/FafuckTuf/DeviceHUB/releases/download/v0.6.0/../DeviceHUB.exe"
        ));
        assert!(!is_safe_release_download_url(
            "https://github.com/other/repo/releases/download/v0.6.0/DeviceHUB.exe"
        ));
        assert!(!is_safe_release_download_url(
            "https://github.com@evil.com/FafuckTuf/DeviceHUB/releases/download/v0.6.0/DeviceHUB.exe"
        ));
        assert!(!is_safe_release_download_url(
            "https://github.com/FafuckTuf/DeviceHUB/releases/download/v0.6.0/DeviceHUB.exe?foo=bar"
        ));
    }

    #[test]
    fn verify_sha256_accepts_valid_and_rejects_tampered() {
        let payload = b"DeviceHUB-test-binary";
        let expected_lower = format_hex_lower(Sha256::digest(payload).as_ref());
        let expected_upper = expected_lower.to_ascii_uppercase();

        assert!(verify_sha256(payload, &expected_lower).is_ok());
        assert!(verify_sha256(payload, &expected_upper).is_ok());
        assert!(verify_sha256(payload, &format!("{expected_lower}  DeviceHUB.exe")).is_ok());
        assert!(verify_sha256(payload, &format!("{expected_upper} *DeviceHUB.exe\r\n")).is_ok());
        assert!(verify_sha256(payload, &format!("{expected_lower}  ASUSlightHub.exe")).is_ok());

        let multi = format!(
            "0000000000000000000000000000000000000000000000000000000000000000  other.exe\n\
             {expected_lower}  DeviceHUB.exe\n"
        );
        assert!(verify_sha256(payload, &multi).is_ok());

        let multi_legacy = format!(
            "0000000000000000000000000000000000000000000000000000000000000000  other.exe\n\
             {expected_lower}  ASUSlightHub.exe\n"
        );
        assert!(verify_sha256(payload, &multi_legacy).is_ok());

        let mut tampered = payload.to_vec();
        tampered[0] ^= 0x01;
        assert!(verify_sha256(&tampered, &expected_lower).is_err());

        assert!(verify_sha256(payload, "not-a-valid-hash").is_err());
        assert!(verify_sha256(payload, "").is_err());
        assert!(verify_sha256(payload, &format!("{expected_lower}  other.exe")).is_err());
        assert!(verify_sha256(payload, &format!("{expected_lower}  *other.exe")).is_err());
    }

    #[test]
    fn verify_exe_file_sha256_streams_and_checks_magic() {
        let pid = std::process::id();
        let valid_path = std::env::temp_dir().join(format!("devicehub_stream_valid_{pid}.exe"));
        let bad_magic_path = std::env::temp_dir().join(format!("devicehub_stream_bad_{pid}.exe"));

        let mut valid_payload = b"MZ".to_vec();
        valid_payload.extend(vec![0x5Au8; 100_000]);
        std::fs::write(&valid_path, &valid_payload).expect("write valid exe");
        let valid_hash = format_hex_lower(Sha256::digest(&valid_payload).as_ref());

        assert!(
            verify_exe_file_sha256(&valid_path, &format!("{valid_hash}  DeviceHUB.exe")).is_ok()
        );
        assert!(verify_exe_file_sha256(&valid_path, &format!("{valid_hash}  other.exe")).is_err());

        let bad_payload = b"NO-MZ-HEADER";
        std::fs::write(&bad_magic_path, bad_payload).expect("write bad magic file");
        let bad_hash = format_hex_lower(Sha256::digest(bad_payload).as_ref());
        assert!(verify_exe_file_sha256(&bad_magic_path, &bad_hash).is_err());

        let _ = std::fs::remove_file(&valid_path);
        let _ = std::fs::remove_file(&bad_magic_path);
    }

    #[test]
    fn update_is_installable_requires_flag_and_both_urls() {
        let mut check = UpdateCheckResult {
            current_version: "0.7.0".into(),
            latest_version: Some("0.8.0".into()),
            update_available: false,
            release_url: "https://github.com/FafuckTuf/DeviceHUB/releases".into(),
            download_url: Some(
                "https://github.com/FafuckTuf/DeviceHUB/releases/download/v0.8.0/DeviceHUB.exe"
                    .into(),
            ),
            sha256_url: Some(
                "https://github.com/FafuckTuf/DeviceHUB/releases/download/v0.8.0/DeviceHUB.exe.sha256"
                    .into(),
            ),
            expected_sha256: None,
            message: String::new(),
        };
        assert!(update_is_installable(&check).is_err());

        check.update_available = true;
        assert_eq!(
            update_is_installable(&check).unwrap(),
            (
                "https://github.com/FafuckTuf/DeviceHUB/releases/download/v0.8.0/DeviceHUB.exe",
                "https://github.com/FafuckTuf/DeviceHUB/releases/download/v0.8.0/DeviceHUB.exe.sha256"
            )
        );

        let mut no_sha = check.clone();
        no_sha.sha256_url = None;
        assert!(update_is_installable(&no_sha).is_err());

        let mut no_dl = check;
        no_dl.download_url = None;
        assert!(update_is_installable(&no_dl).is_err());
    }

    #[test]
    fn battery_color_gradient_bounds() {
        assert_eq!(battery_percent_to_color(10), RgbColor::new(255, 20, 32));
        assert_eq!(battery_percent_to_color(100), RgbColor::new(0, 255, 110));
    }

    #[test]
    fn ensure_exe_dir_writable_checks_target_directory() {
        let pid = std::process::id();
        let writable_dir = std::env::temp_dir().join(format!("devicehub_ota_writable_{pid}"));
        std::fs::create_dir_all(&writable_dir).expect("create writable temp dir");
        let writable_exe = writable_dir.join("DeviceHUB.exe");

        let res = ensure_exe_dir_writable(&writable_exe);
        assert!(res.is_ok(), "expected writable dir to pass: {res:?}");
        let probe = writable_dir.join(format!(".devicehub_ota_probe_{pid}.tmp"));
        assert!(!probe.exists(), "probe file should be removed immediately");

        let _ = std::fs::remove_dir_all(&writable_dir);

        let missing_exe = std::env::temp_dir()
            .join(format!("devicehub_ota_missing_{pid}"))
            .join("DeviceHUB.exe");
        assert!(
            ensure_exe_dir_writable(&missing_exe).is_err(),
            "nonexistent dir should fail cleanly"
        );
    }

    #[test]
    fn remove_file_with_retry_deletes_old_exe_and_handles_missing() {
        let pid = std::process::id();
        let test_dir = std::env::temp_dir().join(format!("devicehub_ota_cleanup_{pid}"));
        std::fs::create_dir_all(&test_dir).expect("create cleanup temp dir");
        let old_exe = test_dir.join("DeviceHUB.exe.old");
        std::fs::write(&old_exe, b"old-binary").expect("write stale .exe.old");

        assert!(remove_file_with_retry(&old_exe).is_ok());
        assert!(!old_exe.exists(), "expected .exe.old to be removed");
        assert!(
            remove_file_with_retry(&old_exe).is_ok(),
            "removing already-absent file should succeed"
        );

        let _ = std::fs::remove_dir_all(&test_dir);
    }

    #[test]
    fn system_binary_paths_are_absolute_and_under_system_root() {
        let ps = windows_powershell_path();
        let ex = windows_explorer_path();
        #[cfg(windows)]
        {
            assert!(ps.is_absolute(), "powershell path must be absolute: {ps:?}");
            assert!(ex.is_absolute(), "explorer path must be absolute: {ex:?}");
        }
        #[cfg(not(windows))]
        {
            assert!(
                ps.to_string_lossy().starts_with("C:\\"),
                "fallback Windows powershell path must be rooted: {ps:?}"
            );
            assert!(
                ex.to_string_lossy().starts_with("C:\\"),
                "fallback Windows explorer path must be rooted: {ex:?}"
            );
        }
        assert!(ps.ends_with(
            Path::new("System32")
                .join("WindowsPowerShell")
                .join("v1.0")
                .join("powershell.exe")
        ));
        assert!(ex.ends_with("explorer.exe"));
    }

    #[test]
    fn motherboard_placeholder_values_are_rejected() {
        for raw in [
            "To Be Filled By O.E.M.",
            "Default string",
            "N/A",
            "",
            "   ",
            "System Product Name",
            "Base Board Manufacturer",
            "0000",
            "x.x",
        ] {
            assert!(
                is_placeholder_smbios_value(raw),
                "expected {raw:?} to be filtered as placeholder"
            );
            let info = build_motherboard_info(Some("ASUSTeK COMPUTER INC."), Some(raw), false);
            assert!(
                !info.detected,
                "expected detected=false for product {raw:?}"
            );
            assert!(info.manufacturer.is_empty());
            assert!(info.product.is_empty());
            assert!(info.display_name.is_empty());
            assert!(info.short_name.is_empty());
        }
    }

    #[test]
    fn motherboard_asus_laptop_board_normalizes_cleanly() {
        let info = build_motherboard_info(Some("ASUSTeK COMPUTER INC."), Some("FX706HEB"), true);
        assert!(info.detected);
        assert_eq!(info.manufacturer, "ASUS");
        assert_eq!(info.product, "FX706HEB");
        assert_eq!(info.display_name, "ASUS FX706HEB");
        assert_eq!(info.short_name, "ASUS FX706HEB");
        assert!(info.is_laptop);
    }

    #[test]
    fn motherboard_gigabyte_desktop_board_truncates_short_name() {
        let info = build_motherboard_info(
            Some("Gigabyte Technology Co., Ltd."),
            Some("B550M AORUS PRO-P"),
            false,
        );
        assert!(info.detected);
        assert_eq!(info.manufacturer, "GIGABYTE");
        assert_eq!(info.display_name, "GIGABYTE B550M AORUS PRO-P");
        assert!(info.short_name.chars().count() <= 18);
        assert!(!info.is_laptop);
    }

    #[test]
    fn motherboard_msi_board_avoids_duplicate_vendor_prefix() {
        let info = build_motherboard_info(
            Some("Micro-Star International Co., Ltd."),
            Some("MSI MAG B660M MORTAR"),
            false,
        );
        assert!(info.detected);
        assert_eq!(info.manufacturer, "MSI");
        assert_eq!(info.display_name, "MSI MAG B660M MORTAR");
        assert!(!info.display_name.starts_with("MSI MSI"));
        assert!(!info.is_laptop);
    }

    #[test]
    fn device_model_info_splits_model_code_and_truncates() {
        let tuf = build_device_model_info("ASUS TUF Gaming F17 FX706HEB_FX706HEB");
        assert_eq!(tuf.display_name, "ASUS TUF Gaming F17");
        assert_eq!(tuf.model_code, "FX706HEB");
        assert!(tuf.short_name.chars().count() <= 18);

        let mac = build_device_model_info("MacBookPro18,1");
        assert_eq!(mac.display_name, "MacBookPro18,1");
        assert!(mac.model_code.is_empty());
        assert_eq!(mac.short_name, "MacBookPro18,1");
    }

    #[test]
    fn laptop_chassis_types_match_dmi_spec() {
        for ct in ["8", "9", "10", "11", "14", "30", "31", "32", " 10\n"] {
            assert!(is_laptop_chassis_type(ct));
        }
        for ct in ["3", "4", "6", "7", "15", "", "unknown"] {
            assert!(!is_laptop_chassis_type(ct));
        }
    }

    #[test]
    fn linux_desktop_and_macos_plist_format_properly() {
        let desktop = format_linux_desktop_entry(Path::new("/usr/local/bin/DeviceHUB"));
        assert!(desktop.contains("Type=Application"));
        assert!(desktop.contains("Name=DeviceHUB"));
        assert!(desktop.contains("Exec=\"/usr/local/bin/DeviceHUB\" --minimized"));
        assert!(desktop.contains("X-GNOME-Autostart-enabled=true"));

        let sanitized_desktop =
            format_linux_desktop_entry(Path::new("/opt/My%f\"App\\Bin\r\nExec=evil"));
        assert!(
            sanitized_desktop.contains("Exec=\"/opt/My%%f\\\"App\\\\BinExec=evil\" --minimized")
        );
        assert!(!sanitized_desktop.contains("\nExec=evil"));
        assert!(!sanitized_desktop.contains('\r'));

        let plist = format_macos_launch_agent_plist(Path::new(
            "/Applications/Device & HUB.app/Contents/MacOS/DeviceHUB",
        ));
        assert!(plist.contains("<string>com.devicehub.app</string>"));
        assert!(plist.contains(
            "<string>/Applications/Device &amp; HUB.app/Contents/MacOS/DeviceHUB</string>"
        ));
        assert!(plist.contains("<string>--minimized</string>"));
        assert!(plist.contains("<true/>"));
    }

    #[test]
    fn parses_github_release_json_for_linux_and_macos() {
        let json = r#"{
            "tag_name": "v99.1.0",
            "html_url": "https://github.com/FafuckTuf/DeviceHUB/releases/tag/v99.1.0",
            "assets": [
                {
                    "name": "DeviceHUB_99.1.0_amd64.AppImage",
                    "browser_download_url": "https://github.com/FafuckTuf/DeviceHUB/releases/download/v99.1.0/DeviceHUB_99.1.0_amd64.AppImage"
                },
                {
                    "name": "DeviceHUB_99.1.0_aarch64.dmg",
                    "browser_download_url": "https://github.com/FafuckTuf/DeviceHUB/releases/download/v99.1.0/DeviceHUB_99.1.0_aarch64.dmg"
                },
                {
                    "name": "sha256sums.txt",
                    "browser_download_url": "https://github.com/FafuckTuf/DeviceHUB/releases/download/v99.1.0/sha256sums.txt"
                }
            ]
        }"#;
        let default_url = "https://github.com/FafuckTuf/DeviceHUB/releases";

        let linux = parse_github_release_json_for_suffix(json, ".appimage", default_url).unwrap();
        assert!(linux.update_available);
        assert_eq!(linux.latest_version.as_deref(), Some("99.1.0"));
        assert!(linux
            .download_url
            .as_deref()
            .unwrap()
            .ends_with(".AppImage"));
        assert!(linux
            .sha256_url
            .as_deref()
            .unwrap()
            .ends_with("sha256sums.txt"));

        let macos = parse_github_release_json_for_suffix(json, ".dmg", default_url).unwrap();
        assert!(macos.update_available);
        assert!(macos.download_url.as_deref().unwrap().ends_with(".dmg"));
        assert!(macos
            .sha256_url
            .as_deref()
            .unwrap()
            .ends_with("sha256sums.txt"));
    }
}
