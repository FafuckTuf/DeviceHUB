use serde::{Deserialize, Serialize};

#[cfg(windows)]
use windows::core::PWSTR;
#[cfg(windows)]
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
#[cfg(windows)]
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
#[cfg(windows)]
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
#[cfg(windows)]
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, EDataFlow, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
#[cfg(windows)]
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
#[cfg(windows)]
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub kind: String, // "output" or "input"
    pub is_default: bool,
    pub is_headset_match: bool,
    pub volume_percent: u8,
    pub muted: bool,
}

#[cfg(windows)]
struct ComGuard {
    should_uninit: bool,
}

#[cfg(windows)]
impl ComGuard {
    fn new() -> Result<Self, String> {
        // SAFETY: `CoInitializeEx` with `None` and `COINIT_MULTITHREADED` is safe on any thread.
        // We pair `S_OK`/`S_FALSE` with `CoUninitialize` in `Drop` and leave `RPC_E_CHANGED_MODE`
        // untouched so an existing STA apartment on this thread is never corrupted.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self { should_uninit: true })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(format!("CoInitializeEx failed: {hr:?}"))
        }
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: Paired with a successful `CoInitializeEx` (`S_OK` / `S_FALSE`) on the same thread.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
struct CoTaskMemString(PWSTR);

#[cfg(windows)]
impl CoTaskMemString {
    fn to_string_lossy(&self) -> String {
        if self.0.is_null() {
            return String::new();
        }
        // SAFETY: `self.0` is a valid NUL-terminated UTF-16 string allocated by COM (`GetId` / `PropVariantToStringAlloc`).
        unsafe { self.0.to_string().unwrap_or_default() }
    }
}

#[cfg(windows)]
impl Drop for CoTaskMemString {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was allocated by COM task memory and is freed exactly once.
            unsafe {
                CoTaskMemFree(Some(self.0 .0 as *const _));
            }
        }
    }
}

pub struct AudioController;

impl AudioController {
    pub fn new() -> Self {
        Self
    }

    #[cfg(windows)]
    fn get_enumerator() -> Result<(ComGuard, IMMDeviceEnumerator), String> {
        let guard = ComGuard::new()?;
        // SAFETY: COM is initialized on this thread via `guard`; `MMDeviceEnumerator` is a valid CLSID.
        let enumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .map_err(|e| format!("Failed to create MMDeviceEnumerator: {e}"))?;
        Ok((guard, enumerator))
    }

    #[cfg(windows)]
    fn device_id_string(dev: &IMMDevice) -> String {
        // SAFETY: `dev` is a valid COM `IMMDevice` interface pointer.
        match unsafe { dev.GetId() } {
            Ok(pwstr) => CoTaskMemString(pwstr).to_string_lossy(),
            Err(_) => String::new(),
        }
    }

    #[cfg(windows)]
    fn device_friendly_name(dev: &IMMDevice) -> String {
        // SAFETY: `dev` is a valid COM `IMMDevice`; returned property store & string are RAII-managed.
        if let Ok(store) = unsafe { dev.OpenPropertyStore(STGM_READ) } {
            if let Ok(prop) = unsafe { store.GetValue(&PKEY_Device_FriendlyName) } {
                if let Ok(pwstr) = unsafe { PropVariantToStringAlloc(&prop) } {
                    let s = CoTaskMemString(pwstr).to_string_lossy();
                    if !s.is_empty() {
                        return s;
                    }
                }
            }
        }
        "Unknown Audio Device".into()
    }

    #[cfg(windows)]
    fn enumerate_flow(flow: EDataFlow, kind_label: &str) -> Result<Vec<AudioDeviceInfo>, String> {
        let (_guard, enumerator) = Self::get_enumerator()?;

        // SAFETY: `enumerator` is a valid COM interface pointer initialized on this thread.
        let default_id = unsafe { enumerator.GetDefaultAudioEndpoint(flow, eConsole) }
            .ok()
            .map(|d| Self::device_id_string(&d))
            .unwrap_or_default();

        // SAFETY: `enumerator` is valid and `DEVICE_STATE_ACTIVE` is a valid bitmask.
        let collection = unsafe { enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) }
            .map_err(|e| format!("EnumAudioEndpoints failed: {e}"))?;

        // SAFETY: `collection` is a valid COM `IMMDeviceCollection`.
        let count = unsafe { collection.GetCount() }.unwrap_or(0);
        let mut devices = Vec::with_capacity(count as usize);

        for i in 0..count {
            // SAFETY: `i < count` is guaranteed by the loop bound.
            let Ok(dev) = (unsafe { collection.Item(i) }) else {
                continue;
            };
            let id = Self::device_id_string(&dev);
            let name = Self::device_friendly_name(&dev);
            let lower = name.to_lowercase();
            let is_headset_match = lower.contains("gt808")
                || lower.contains("onikuma")
                || lower.contains("headset")
                || lower.contains("headphone")
                || lower.contains("buds")
                || lower.contains("2.4g")
                || lower.contains("wireless");

            // SAFETY: `dev` is valid; `IAudioEndpointVolume` activation uses `None` params.
            let (volume_percent, muted) =
                match unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) } {
                    Ok(vol) => {
                        let level = unsafe { vol.GetMasterVolumeLevelScalar() }.unwrap_or(0.5);
                        let mute = unsafe { vol.GetMute() }
                            .map(|b| b.as_bool())
                            .unwrap_or(false);
                        ((level * 100.0).round().clamp(0.0, 100.0) as u8, mute)
                    }
                    Err(_) => (50, false),
                };

            devices.push(AudioDeviceInfo {
                is_default: id == default_id,
                id,
                name,
                kind: kind_label.into(),
                is_headset_match,
                volume_percent,
                muted,
            });
        }

        devices.sort_by_key(|d| (!d.is_headset_match, !d.is_default, d.name.clone()));
        Ok(devices)
    }

    pub fn list_devices(&self) -> Result<Vec<AudioDeviceInfo>, String> {
        #[cfg(windows)]
        {
            let mut out = Self::enumerate_flow(eRender, "output")?;
            let mut inp = Self::enumerate_flow(eCapture, "input")?;
            out.append(&mut inp);
            Ok(out)
        }
        #[cfg(not(windows))]
        {
            Ok(vec![])
        }
    }

    pub fn set_volume(&self, device_id: &str, volume_percent: u8) -> Result<(), String> {
        if device_id.contains('\0') {
            return Err("Invalid audio device ID".into());
        }
        #[cfg(windows)]
        {
            let (_guard, enumerator) = Self::get_enumerator()?;
            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` is NUL-terminated UTF-16 and lives across the `GetDevice` call.
            let dev = unsafe { enumerator.GetDevice(windows::core::PCWSTR(wide.as_ptr())) }
                .map_err(|e| format!("Audio device not found: {e}"))?;
            // SAFETY: `dev` is a valid `IMMDevice`.
            let vol = unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
                .map_err(|e| format!("Failed to activate volume endpoint: {e}"))?;
            let scalar = (volume_percent.min(100) as f32) / 100.0;
            // SAFETY: `vol` is valid and `scalar` is clamped to `0.0..=1.0`.
            unsafe { vol.SetMasterVolumeLevelScalar(scalar, std::ptr::null()) }
                .map_err(|e| format!("SetMasterVolumeLevelScalar failed: {e}"))?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = (device_id, volume_percent);
            Err("Windows Core Audio only".into())
        }
    }

    pub fn set_mute(&self, device_id: &str, muted: bool) -> Result<(), String> {
        if device_id.contains('\0') {
            return Err("Invalid audio device ID".into());
        }
        #[cfg(windows)]
        {
            let (_guard, enumerator) = Self::get_enumerator()?;
            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` is NUL-terminated UTF-16 and lives across the `GetDevice` call.
            let dev = unsafe { enumerator.GetDevice(windows::core::PCWSTR(wide.as_ptr())) }
                .map_err(|e| format!("Audio device not found: {e}"))?;
            // SAFETY: `dev` is a valid `IMMDevice`.
            let vol = unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
                .map_err(|e| format!("Failed to activate volume endpoint: {e}"))?;
            // SAFETY: `vol` is valid.
            unsafe { vol.SetMute(muted, std::ptr::null()) }
                .map_err(|e| format!("SetMute failed: {e}"))?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = (device_id, muted);
            Err("Windows Core Audio only".into())
        }
    }

    /// Reads the live system audio output peak level (0.0..=1.0) from the default Windows render device.
    pub fn get_default_output_peak() -> f32 {
        #[cfg(windows)]
        {
            if let Ok((_guard, enumerator)) = Self::get_enumerator() {
                // SAFETY: `enumerator` is valid and COM is initialized via `_guard`.
                if let Ok(dev) = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) } {
                    if let Ok(meter) =
                        unsafe { dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) }
                    {
                        if let Ok(peak) = unsafe { meter.GetPeakValue() } {
                            return peak.clamp(0.0, 1.0);
                        }
                    }
                }
            }
            0.0
        }
        #[cfg(not(windows))]
        {
            0.0
        }
    }
}
