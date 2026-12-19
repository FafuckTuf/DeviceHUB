use serde::{Deserialize, Serialize};
use std::marker::PhantomData;
#[cfg(windows)]
use std::time::{Duration, Instant};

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
    eCapture, eConsole, eRender, EDataFlow, Headphones, Headset, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, PKEY_AudioEndpoint_FormFactor, DEVICE_STATE_ACTIVE,
};
#[cfg(windows)]
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantToStringAlloc, PropVariantToUInt32,
};
#[cfg(windows)]
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};

#[cfg(windows)]
const PEAK_METER_REFRESH_INTERVAL: Duration = Duration::from_secs(2);

const HEADSET_KEYWORDS: &[&str] = &[
    "навушн",
    "наушн",
    "гарнітур",
    "гарнитур",
    "headset",
    "headphone",
    "buds",
    "gt808",
    "onikuma",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub kind: String, // "output" or "input"
    pub is_default: bool,
    pub is_headset_match: bool,
    #[serde(default)]
    pub is_headset: bool,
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
            Ok(Self {
                should_uninit: true,
            })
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

/// Returns `true` when `PKEY_AudioEndpoint_FormFactor` equals `Headphones` (3) or `Headset` (5).
fn is_headset_by_form_factor(form_factor: Option<u32>) -> bool {
    #[cfg(windows)]
    {
        matches!(
            form_factor,
            Some(v) if v == Headphones.0 as u32 || v == Headset.0 as u32
        )
    }
    #[cfg(not(windows))]
    {
        matches!(form_factor, Some(3 | 5))
    }
}

/// Localized fallback keyword detection when an audio driver does not report headset form factor.
fn is_headset_by_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    HEADSET_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

/// Determines whether an audio endpoint represents a headset/headphones using
/// language-independent `EndpointFormFactor` first, with localized keyword fallback.
fn detect_is_headset(form_factor: Option<u32>, name: &str) -> bool {
    is_headset_by_form_factor(form_factor) || is_headset_by_name(name)
}

/// Selects the active headset name from render devices with priority:
/// 1. Explicit `preferred_id` match
/// 2. Default render device if `is_headset`
/// 3. First connected render device with `is_headset`
fn select_active_headset(
    devices: &[AudioDeviceInfo],
    preferred_id: Option<&str>,
) -> Option<String> {
    if let Some(pref) = preferred_id.filter(|s| !s.is_empty()) {
        if let Some(found) = devices.iter().find(|d| d.id == pref) {
            return Some(found.name.clone());
        }
    }

    if let Some(default_hs) = devices.iter().find(|d| d.is_default && d.is_headset) {
        return Some(default_hs.name.clone());
    }

    devices
        .iter()
        .find(|d| d.is_headset)
        .map(|d| d.name.clone())
}

/// Reusable, thread-affine (`!Send`) WASAPI peak meter that keeps COM initialized once
/// and caches `IMMDeviceEnumerator` + `IAudioMeterInformation` across animation ticks.
pub struct AudioPeakMeter {
    // Field declaration order matters: COM interfaces MUST drop before `_com` calls `CoUninitialize`.
    #[cfg(windows)]
    meter: Option<IAudioMeterInformation>,
    #[cfg(windows)]
    enumerator: Option<IMMDeviceEnumerator>,
    #[cfg(windows)]
    current_device_id: String,
    #[cfg(windows)]
    last_refresh: Instant,
    #[cfg(windows)]
    _com: Option<ComGuard>,
    /// Marks `AudioPeakMeter` explicitly `!Send` and `!Sync` across all platforms.
    _not_send: PhantomData<*const ()>,
}

impl Default for AudioPeakMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioPeakMeter {
    pub fn new() -> Self {
        #[cfg(windows)]
        {
            let com = match ComGuard::new() {
                Ok(guard) => Some(guard),
                Err(e) => {
                    log::warn!("AudioPeakMeter failed to initialize COM: {e}");
                    None
                }
            };
            let mut this = Self {
                meter: None,
                enumerator: None,
                current_device_id: String::new(),
                last_refresh: Instant::now(),
                _com: com,
                _not_send: PhantomData,
            };
            if this._com.is_some() {
                this.refresh_meter();
            }
            this
        }
        #[cfg(not(windows))]
        {
            Self {
                _not_send: PhantomData,
            }
        }
    }

    #[cfg(windows)]
    fn refresh_meter(&mut self) {
        self.last_refresh = Instant::now();
        if self._com.is_none() {
            return;
        }

        if self.enumerator.is_none() {
            // SAFETY: COM is initialized on this thread via `self._com`, and `MMDeviceEnumerator` is a valid CLSID.
            match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
                Ok(en) => self.enumerator = Some(en),
                Err(e) => {
                    log::warn!("AudioPeakMeter failed to create MMDeviceEnumerator: {e}");
                    self.meter = None;
                    self.current_device_id.clear();
                    return;
                }
            }
        }

        let Some(enumerator) = &self.enumerator else {
            return;
        };

        // SAFETY: `enumerator` is a valid COM `IMMDeviceEnumerator` on this thread.
        let dev = match unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) } {
            Ok(d) => d,
            Err(e) => {
                log::warn!("AudioPeakMeter failed to get default render endpoint: {e}");
                self.meter = None;
                self.current_device_id.clear();
                return;
            }
        };

        let dev_id = AudioController::device_id_string(&dev);
        if self.meter.is_some() && !dev_id.is_empty() && dev_id == self.current_device_id {
            return;
        }

        // SAFETY: `dev` is a valid COM `IMMDevice`; activating `IAudioMeterInformation` with `None` params is valid.
        match unsafe { dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) } {
            Ok(meter) => {
                self.meter = Some(meter);
                self.current_device_id = dev_id;
            }
            Err(e) => {
                log::warn!("AudioPeakMeter failed to activate IAudioMeterInformation: {e}");
                self.meter = None;
                self.current_device_id.clear();
            }
        }
    }

    /// Samples the live peak output level (`0.0..=1.0`), lazily refreshing the cached endpoint
    /// every ~2 seconds or immediately if `GetPeakValue` fails (e.g. default device unplugged/switched).
    pub fn sample_peak(&mut self) -> f32 {
        #[cfg(windows)]
        {
            if self.meter.is_none() || self.last_refresh.elapsed() >= PEAK_METER_REFRESH_INTERVAL {
                self.refresh_meter();
            }

            if let Some(meter) = &self.meter {
                // SAFETY: `meter` is a valid COM `IAudioMeterInformation` interface bound to this thread.
                match unsafe { meter.GetPeakValue() } {
                    Ok(peak) => return peak.clamp(0.0, 1.0),
                    Err(e) => {
                        log::warn!("AudioPeakMeter GetPeakValue failed; refreshing endpoint: {e}");
                        self.meter = None;
                        self.current_device_id.clear();
                        self.refresh_meter();
                        if let Some(retry_meter) = &self.meter {
                            // SAFETY: `retry_meter` was just activated on this thread.
                            if let Ok(peak) = unsafe { retry_meter.GetPeakValue() } {
                                return peak.clamp(0.0, 1.0);
                            }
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

pub struct AudioController;

impl Default for AudioController {
    fn default() -> Self {
        Self::new()
    }
}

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
            // SAFETY: `store` is a valid COM `IPropertyStore`.
            if let Ok(prop) = unsafe { store.GetValue(&PKEY_Device_FriendlyName) } {
                // SAFETY: `prop` is a valid initialized `PROPVARIANT`.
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
    fn device_form_factor(dev: &IMMDevice) -> Option<u32> {
        // SAFETY: `dev` is a valid COM `IMMDevice`.
        let store = unsafe { dev.OpenPropertyStore(STGM_READ) }.ok()?;
        // SAFETY: `store` is a valid COM `IPropertyStore` and `PKEY_AudioEndpoint_FormFactor` is static.
        let prop = unsafe { store.GetValue(&PKEY_AudioEndpoint_FormFactor) }.ok()?;
        // SAFETY: `prop` is a valid initialized `PROPVARIANT`.
        unsafe { PropVariantToUInt32(&prop) }.ok()
    }

    #[cfg(windows)]
    fn enumerate_flow(
        flow: EDataFlow,
        kind_label: &str,
        include_volume: bool,
    ) -> Result<Vec<AudioDeviceInfo>, String> {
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
            let form_factor = if flow == eRender {
                Self::device_form_factor(&dev)
            } else {
                None
            };
            let is_headset = detect_is_headset(form_factor, &name);

            let (volume_percent, muted) = if include_volume {
                // SAFETY: `dev` is valid; `IAudioEndpointVolume` activation uses `None` params.
                match unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) } {
                    Ok(vol) => {
                        // SAFETY: `vol` is a valid COM `IAudioEndpointVolume` interface pointer.
                        let level = unsafe { vol.GetMasterVolumeLevelScalar() }.unwrap_or(0.5);
                        // SAFETY: `vol` is a valid COM `IAudioEndpointVolume` interface pointer.
                        let mute = unsafe { vol.GetMute() }
                            .map(|b| b.as_bool())
                            .unwrap_or(false);
                        ((level * 100.0).round().clamp(0.0, 100.0) as u8, mute)
                    }
                    Err(_) => (50, false),
                }
            } else {
                (0, false)
            };

            devices.push(AudioDeviceInfo {
                is_default: id == default_id,
                id,
                name,
                kind: kind_label.into(),
                is_headset_match: is_headset,
                is_headset,
                volume_percent,
                muted,
            });
        }

        devices.sort_by_key(|d| (!d.is_headset, !d.is_default, d.name.clone()));
        Ok(devices)
    }

    pub fn list_devices(&self) -> Result<Vec<AudioDeviceInfo>, String> {
        #[cfg(windows)]
        {
            let mut out = Self::enumerate_flow(eRender, "output", true)?;
            let mut inp = Self::enumerate_flow(eCapture, "input", true)?;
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
                        // SAFETY: `dev` is a valid COM `IMMDevice`; activating `IAudioMeterInformation` with `None` params is valid.
                        unsafe { dev.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) }
                    {
                        // SAFETY: `meter` is a valid COM `IAudioMeterInformation`.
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

/// Lists active render endpoints without activating `IAudioEndpointVolume` (fast path for presence/headset checks).
pub fn list_render_devices_light() -> Result<Vec<AudioDeviceInfo>, String> {
    #[cfg(windows)]
    {
        AudioController::enumerate_flow(eRender, "output", false)
    }
    #[cfg(not(windows))]
    {
        Ok(vec![])
    }
}

/// Returns the active headset name with priority:
/// 1. `preferred_id` match among active render endpoints
/// 2. Default render endpoint if it is a headset/headphones
/// 3. First active render endpoint detected as a headset/headphones
pub fn active_headset_name(preferred_id: Option<&str>) -> Option<String> {
    match list_render_devices_light() {
        Ok(devices) => select_active_headset(&devices, preferred_id),
        Err(e) => {
            log::warn!("active_headset_name failed to list render devices: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, name: &str, is_default: bool, is_headset: bool) -> AudioDeviceInfo {
        AudioDeviceInfo {
            id: id.into(),
            name: name.into(),
            kind: "output".into(),
            is_default,
            is_headset_match: is_headset,
            is_headset,
            volume_percent: 0,
            muted: false,
        }
    }

    #[test]
    fn detects_headset_by_form_factor_and_localized_names() {
        assert!(detect_is_headset(Some(3), "Generic Output")); // Headphones
        assert!(detect_is_headset(Some(5), "USB Audio")); // Headset
        assert!(!detect_is_headset(Some(1), "Realtek Speakers")); // Speakers
        assert!(detect_is_headset(Some(1), "Навушники HyperX"));
        assert!(detect_is_headset(None, "Наушники Sony"));
        assert!(detect_is_headset(None, "Гарнітура BT"));
        assert!(detect_is_headset(None, "Гарнитура USB"));
        assert!(detect_is_headset(None, "Onikuma GT808"));
        assert!(detect_is_headset(None, "Galaxy Buds"));
    }

    #[test]
    fn active_headset_selection_priority() {
        let devices = vec![
            dev("spk", "Speakers", true, false),
            dev("hs1", "Headset Alpha", false, true),
            dev("hs2", "Headset Beta", false, true),
        ];
        // Preferred ID wins
        assert_eq!(
            select_active_headset(&devices, Some("hs2")).as_deref(),
            Some("Headset Beta")
        );
        // Falls back to first headset when default is speakers
        assert_eq!(
            select_active_headset(&devices, None).as_deref(),
            Some("Headset Alpha")
        );

        let devices_default_hs = vec![
            dev("hs1", "Headset Alpha", false, true),
            dev("hs2", "Headset Beta", true, true),
        ];
        // Default headset beats earlier non-default headset
        assert_eq!(
            select_active_headset(&devices_default_hs, None).as_deref(),
            Some("Headset Beta")
        );
    }
}
