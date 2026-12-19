use crate::traits::RgbColor;
use serde::{Deserialize, Serialize};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APP_VALUE: &str = "ASUSlightHub";

pub const APP_VERSION: &str = "0.4.0";
const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/FafuckTuf/ASUSlightHub/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceModelInfo {
    pub display_name: String,
    pub short_name: String,
    pub model_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub message: String,
}

/// Reads the real PC / laptop model name dynamically from Windows BIOS Registry
/// (`HKLM\HARDWARE\DESCRIPTION\System\BIOS`) so non-TUF or other ASUS models display accurately.
pub fn detect_system_model() -> DeviceModelInfo {
    #[cfg(windows)]
    {
        let query_val = |value_name: &str| -> Option<String> {
            let out = Command::new("reg")
                .args([
                    "query",
                    r"HKLM\HARDWARE\DESCRIPTION\System\BIOS",
                    "/v",
                    value_name,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if let Some(pos) = line.find("REG_SZ") {
                    let val = line[pos + 6..].trim().to_string();
                    if !val.is_empty() && val != "System Product Name" && val != "To Be Filled By O.E.M." {
                        return Some(val);
                    }
                }
            }
            None
        };

        let raw_product = query_val("SystemProductName")
            .or_else(|| query_val("BaseBoardProduct"))
            .unwrap_or_else(|| "PC Keyboard".into());

        // Split e.g. "ASUS TUF Gaming F17 FX706HEB_FX706HEB" into clean display name + model code
        let parts: Vec<&str> = raw_product.split_whitespace().collect();
        let (display_name, model_code) = if let Some(last) = parts.last() {
            if last.contains('_') && parts.len() > 1 {
                let code = last.split('_').next().unwrap_or(last).to_string();
                let name = parts[..parts.len() - 1].join(" ");
                (name, code)
            } else {
                (raw_product.clone(), String::new())
            }
        } else {
            (raw_product.clone(), String::new())
        };

        let short_name = if display_name.chars().count() > 18 {
            display_name.chars().take(18).collect::<String>().trim().to_string()
        } else {
            display_name.clone()
        };

        return DeviceModelInfo {
            display_name,
            short_name,
            model_code,
        };
    }

    #[cfg(not(windows))]
    DeviceModelInfo {
        display_name: "Keyboard".into(),
        short_name: "Keyboard".into(),
        model_code: String::new(),
    }
}

/// Checks if ASUSlightHub is registered in Windows startup (`HKCU\...\Run`).
pub fn is_autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        Command::new("reg")
            .args(["query", RUN_KEY, "/v", APP_VALUE])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Enables or disables starting ASUSlightHub automatically with Windows.
pub fn set_autostart_enabled(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        if enable {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Cannot resolve exe path: {e}"))?;
            let val = format!("\"{}\"", exe.display());
            let out = Command::new("reg")
                .args(["add", RUN_KEY, "/v", APP_VALUE, "/t", "REG_SZ", "/d", &val, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("reg add failed: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).to_string());
            }
        } else {
            let _ = Command::new("reg")
                .args(["delete", RUN_KEY, "/v", APP_VALUE, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = enable;
        Ok(())
    }
}

/// Checks latest release metadata and direct `.exe` asset download URL for in-app OTA updates.
pub fn check_github_updates() -> UpdateCheckResult {
    let default_url = "https://github.com/FafuckTuf/ASUSlightHub/releases".to_string();
    #[cfg(windows)]
    {
        let script = format!(
            r#"
$ErrorActionPreference = 'Stop'
$r = Invoke-RestMethod -Uri '{GITHUB_RELEASES_API}' -Headers @{{ 'User-Agent' = 'ASUSlightHub' }} -TimeoutSec 8
$asset = $r.assets | Where-Object {{ $_.name -like '*.exe' }} | Select-Object -First 1
$dl = if ($asset) {{ $asset.browser_download_url }} else {{ '' }}
Write-Output "$($r.tag_name)|$($r.html_url)|$dl"
"#
        );
        if let Ok(out) = Command::new("powershell")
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
                let parts: Vec<&str> = text.splitn(3, '|').collect();
                if parts.len() >= 2 {
                    let latest = parts[0].trim().trim_start_matches('v').to_string();
                    let rel_url = parts[1].trim().to_string();
                    let dl_url = parts
                        .get(2)
                        .map(|s| s.trim().to_string())
                        .filter(|s| s.starts_with("https://github.com/"));
                    let update_available = latest != APP_VERSION && !latest.is_empty();
                    let msg = if update_available {
                        format!("Доступне OTA-оновлення v{latest}")
                    } else {
                        format!("У вас остання версія (v{APP_VERSION})")
                    };
                    return UpdateCheckResult {
                        current_version: APP_VERSION.into(),
                        latest_version: Some(latest),
                        update_available,
                        release_url: rel_url,
                        download_url: dl_url,
                        message: msg,
                    };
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
        message: "Не вдалося перевірити оновлення (перевірте інтернет)".into(),
    }
}

/// Full in-app OTA updater: downloads the new `.exe` directly, verifies PE header ("MZ"),
/// spawns a hidden self-swap helper that replaces the running binary and relaunches automatically.
pub fn download_and_schedule_ota(download_url: &str) -> Result<(), String> {
    if !download_url.starts_with("https://github.com/FafuckTuf/ASUSlightHub/releases/download/") {
        return Err("Invalid OTA download URL".into());
    }

    #[cfg(windows)]
    {
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Failed to locate current exe: {e}"))?;
        let current_pid = std::process::id();
        let temp_exe = std::env::temp_dir().join("ASUSlightHub_ota_new.exe");

        let dl_escaped = download_url.replace('\'', "''");
        let temp_escaped = temp_exe.to_string_lossy().replace('\'', "''");

        // 1. Download new binary directly in background
        let dl_script = format!(
            r#"
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest -Uri '{dl_escaped}' -OutFile '{temp_escaped}' -UseBasicParsing -TimeoutSec 60
"#
        );
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &dl_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("OTA download failed: {e}"))?;

        if !out.status.success() {
            return Err(format!(
                "OTA download error: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }

        // 2. Verify downloaded file is a real Windows executable (> 1 MB and starts with "MZ")
        let meta = std::fs::metadata(&temp_exe).map_err(|e| format!("OTA file missing: {e}"))?;
        if meta.len() < 1_000_000 {
            let _ = std::fs::remove_file(&temp_exe);
            return Err("Downloaded OTA binary is unexpectedly small".into());
        }
        let header = std::fs::read(&temp_exe)
            .map_err(|e| format!("Failed to verify OTA file: {e}"))?;
        if header.len() < 2 || &header[0..2] != b"MZ" {
            let _ = std::fs::remove_file(&temp_exe);
            return Err("Downloaded OTA file is not a valid Windows executable".into());
        }

        // 3. Spawn detached hidden swapper: wait for PID exit -> replace exe -> relaunch
        let target_escaped = current_exe.to_string_lossy().replace('\'', "''");
        let swap_script = format!(
            r#"
$ErrorActionPreference = 'SilentlyContinue'
for ($i = 0; $i -lt 40; $i++) {{
  if (-not (Get-Process -Id {current_pid} -ErrorAction SilentlyContinue)) {{ break }}
  Start-Sleep -Milliseconds 250
}}
Start-Sleep -Milliseconds 300
Copy-Item -Path '{temp_escaped}' -Destination '{target_escaped}' -Force
Remove-Item -Path '{temp_escaped}' -Force
Start-Process -FilePath '{target_escaped}'
"#
        );

        Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &swap_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to start OTA installer: {e}"))?;

        Ok(())
    }

    #[cfg(not(windows))]
    {
        Err("OTA update is supported on Windows only".into())
    }
}

/// Returns `(battery_percent 0..=100, is_ac_plugged)` for the laptop via Win32 `GetSystemPowerStatus`.
pub fn get_laptop_battery_status() -> (u8, bool) {
    #[cfg(windows)]
    {
        let mut status = SYSTEM_POWER_STATUS::default();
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

/// Opens a URL in the default browser safely.
pub fn open_url_in_browser(url: &str) -> Result<(), String> {
    if !url.starts_with("https://github.com/") {
        return Err("Only GitHub URLs are allowed".into());
    }
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
