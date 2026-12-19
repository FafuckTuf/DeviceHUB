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

pub const APP_VERSION: &str = "0.2.3";
const GITHUB_RELEASES_API: &str = "https://api.github.com/repos/FafuckTuf/ASUSlightHub/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub message: String,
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

/// Checks GitHub Releases for a newer version of ASUSlightHub.
pub fn check_github_updates() -> UpdateCheckResult {
    let default_url = "https://github.com/FafuckTuf/ASUSlightHub/releases".to_string();
    #[cfg(windows)]
    {
        let script = format!(
            r#"
$ErrorActionPreference = 'Stop'
$r = Invoke-RestMethod -Uri '{GITHUB_RELEASES_API}' -Headers @{{ 'User-Agent' = 'ASUSlightHub' }} -TimeoutSec 6
Write-Output "$($r.tag_name)|$($r.html_url)"
"#
        );
        if let Ok(out) = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if let Some((tag, url)) = text.split_once('|') {
                    let latest = tag.trim().trim_start_matches('v').to_string();
                    let update_available = latest != APP_VERSION && !latest.is_empty();
                    let msg = if update_available {
                        format!("Доступна нова версія v{latest}")
                    } else {
                        format!("У вас остання версія (v{APP_VERSION})")
                    };
                    return UpdateCheckResult {
                        current_version: APP_VERSION.into(),
                        latest_version: Some(latest),
                        update_available,
                        release_url: url.trim().to_string(),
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
        message: "Не вдалося перевірити оновлення (немає з'єднання з GitHub)".into(),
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

/// Maps laptop battery percentage (0..=100) to an intuitive RGB color:
/// 0-20% red, 20-50% orange/amber, 50-85% lime/green, 85-100% emerald.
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
