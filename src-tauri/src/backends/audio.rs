use serde::{Deserialize, Serialize};

#[cfg(windows)]
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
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
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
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

pub struct AudioController;

impl AudioController {
    pub fn new() -> Self {
        Self
    }

    #[cfg(windows)]
    fn init_com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    #[cfg(windows)]
    fn get_enumerator() -> Result<IMMDeviceEnumerator, String> {
        Self::init_com();
        unsafe {
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("Failed to create MMDeviceEnumerator: {e}"))
        }
    }

    #[cfg(windows)]
    fn device_id_string(dev: &IMMDevice) -> String {
        unsafe {
            if let Ok(pwstr) = dev.GetId() {
                let s = pwstr.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pwstr.0 as *const _));
                return s;
            }
            String::new()
        }
    }

    #[cfg(windows)]
    fn device_friendly_name(dev: &IMMDevice) -> String {
        unsafe {
            if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                if let Ok(prop) = store.GetValue(&PKEY_Device_FriendlyName) {
                    if let Ok(pwstr) = PropVariantToStringAlloc(&prop) {
                        let s = pwstr.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pwstr.0 as *const _));
                        return s;
                    }
                }
            }
            "Unknown Audio Device".into()
        }
    }

    #[cfg(windows)]
    fn enumerate_flow(flow: EDataFlow, kind_label: &str) -> Result<Vec<AudioDeviceInfo>, String> {
        let enumerator = Self::get_enumerator()?;
        let default_id = unsafe {
            enumerator
                .GetDefaultAudioEndpoint(flow, eConsole)
                .ok()
                .map(|d| Self::device_id_string(&d))
                .unwrap_or_default()
        };

        let collection = unsafe {
            enumerator
                .EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)
                .map_err(|e| format!("EnumAudioEndpoints failed: {e}"))?
        };

        let count = unsafe { collection.GetCount().unwrap_or(0) };
        let mut devices = Vec::with_capacity(count as usize);

        for i in 0..count {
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
                || lower.contains("2.4g")
                || lower.contains("wireless");

            let (volume_percent, muted) = unsafe {
                if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                    let level = vol.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                    let mute = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    ((level * 100.0).round().clamp(0.0, 100.0) as u8, mute)
                } else {
                    (50, false)
                }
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

        // Sort headsets & default devices to the top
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
        #[cfg(windows)]
        {
            let enumerator = Self::get_enumerator()?;
            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            let dev = unsafe {
                enumerator
                    .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                    .map_err(|e| format!("Audio device not found: {e}"))?
            };
            let vol = unsafe {
                dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .map_err(|e| format!("Failed to activate volume endpoint: {e}"))?
            };
            let scalar = (volume_percent.min(100) as f32) / 100.0;
            unsafe {
                vol.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
                    .map_err(|e| format!("SetMasterVolumeLevelScalar failed: {e}"))?;
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = (device_id, volume_percent);
            Err("Windows Core Audio only".into())
        }
    }

    pub fn set_mute(&self, device_id: &str, muted: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            let enumerator = Self::get_enumerator()?;
            let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
            let dev = unsafe {
                enumerator
                    .GetDevice(windows::core::PCWSTR(wide.as_ptr()))
                    .map_err(|e| format!("Audio device not found: {e}"))?
            };
            let vol = unsafe {
                dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .map_err(|e| format!("Failed to activate volume endpoint: {e}"))?
            };
            unsafe {
                vol.SetMute(muted, std::ptr::null())
                    .map_err(|e| format!("SetMute failed: {e}"))?;
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = (device_id, muted);
            Err("Windows Core Audio only".into())
        }
    }

    /// Reads the live system audio output peak level (0.0..=1.0) from the default Windows render device.
    /// Used by the Audio-Reactive RGB engine.
    pub fn get_default_output_peak() -> f32 {
        #[cfg(windows)]
        {
            if let Ok(enumerator) = Self::get_enumerator() {
                if let Ok(dev) = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) } {
                    if let Ok(meter) = unsafe { dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) } {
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
