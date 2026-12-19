use serde::{Deserialize, Serialize};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HeadsetBatteryInfo {
    pub detected: bool,
    pub device_name: Option<String>,
    pub percent: Option<u8>,
    pub source: String,
}

/// Queries Windows PnP `DEVPKEY_Bluetooth_Battery` (`{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2`)
/// across Bluetooth Hands-Free AG (`Class = System`, `BTHENUM\{0000111E-...}`).
pub fn read_headset_battery(preferred_audio_name: Option<&str>) -> HeadsetBatteryInfo {
    #[cfg(windows)]
    {
        let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$pref = ($env:LH_PREF_AUDIO + '').ToLower()
$candidates = @()
$devs = Get-PnpDevice -Class System -PresentOnly | Where-Object { $_.InstanceId -like 'BTHENUM\{0000111E-*' -and $_.Status -eq 'OK' }
foreach ($d in $devs) {
  $p = Get-PnpDeviceProperty -InstanceId $d.InstanceId -KeyName '{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2'
  if ($p -and $null -ne $p.Data) {
    $val = [int]$p.Data
    if ($val -ge 0 -and $val -le 100) {
      $conn = Get-PnpDeviceProperty -InstanceId $d.InstanceId -KeyName '{83DA6326-97A6-4088-9453-A1923F573B29} 15'
      $isConn = ($conn -and $conn.Data -eq $true)
      $clean = ($d.FriendlyName -replace '\s*Hands-Free\s*AG\s*$', '').Trim()
      $matchPref = ($pref.Length -gt 2 -and ($pref.Contains($clean.ToLower()) -or $clean.ToLower().Contains($pref)))
      $score = 0
      if ($matchPref) { $score += 100 }
      if ($isConn) { $score += 50 }
      $candidates += [PSCustomObject]@{ score = $score; name = $clean; percent = $val }
    }
  }
}
$best = $candidates | Sort-Object -Property score -Descending | Select-Object -First 1
if ($best) { Write-Output "$($best.percent)|$($best.name)" }
"#;

        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("LH_PREF_AUDIO", preferred_audio_name.unwrap_or(""))
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        if let Ok(out) = output {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if let Some((pct_str, name)) = text.split_once('|') {
                if let Ok(pct) = pct_str.trim().parse::<u8>() {
                    return HeadsetBatteryInfo {
                        detected: true,
                        device_name: Some(name.trim().to_string()),
                        percent: Some(pct.min(100)),
                        source: "Bluetooth".into(),
                    };
                }
            }
        }
    }

    HeadsetBatteryInfo {
        detected: false,
        device_name: None,
        percent: None,
        source: "Bluetooth battery telemetry not found".into(),
    }
}

/// Fires a native Windows Toast notification safely (passes title/body via env vars + XML escaping
/// so device names containing `$()`, `&`, `"`, `<`, `>` can never inject PowerShell or break XML).
pub fn send_windows_notification(title: &str, body: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
$t = [System.Security.SecurityElement]::Escape($env:LH_TOAST_TITLE)
$b = [System.Security.SecurityElement]::Escape($env:LH_TOAST_BODY)
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
$xml.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$t</text><text>$b</text></binding></visual></toast>")
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
$notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('ASUSlightHub')
$notifier.Show($toast)
"#;

        Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("LH_TOAST_TITLE", title)
            .env("LH_TOAST_BODY", body)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to trigger notification: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body);
        Ok(())
    }
}
