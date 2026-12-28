use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::collections::HashMap;
#[cfg(windows)]
use std::ffi::c_void;
use std::marker::PhantomData;
#[cfg(windows)]
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows::core::{IUnknown, Interface, GUID, HRESULT, PCWSTR, PWSTR};
#[cfg(windows)]
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, HANDLE, RPC_E_CHANGED_MODE, S_FALSE, S_OK};
#[cfg(windows)]
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
#[cfg(windows)]
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive,
    AudioSessionStateInactive, EDataFlow, ERole, Headphones, Headset, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    PKEY_AudioEndpoint_FormFactor, DEVICE_STATE_ACTIVE,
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
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[cfg(windows)]
const PEAK_METER_REFRESH_INTERVAL: Duration = Duration::from_secs(2);

/// Undocumented Windows `PolicyConfigClient` CLSID used to switch the default audio endpoint.
#[cfg(windows)]
const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870a_f99c_171d_4f9e_af0d_e63d_f40c_2bc9);
/// Undocumented Windows `IPolicyConfig` IID (Windows 7/8/10/11).
#[cfg(windows)]
const IID_IPOLICY_CONFIG: GUID = GUID::from_u128(0xf867_9f50_850a_41cf_9c72_430f_2902_90c8);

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioAppSession {
    pub pid: u32,
    pub exe_name: String,     // e.g. "Discord.exe"
    pub display_name: String, // friendly label e.g. "Discord" or "System Sounds"
    pub volume: u8,           // 0..=100
    pub muted: bool,
    pub is_system: bool,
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

#[cfg(windows)]
struct ProcessHandle(HANDLE);

#[cfg(windows)]
impl Drop for ProcessHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` is an owned process handle opened by `OpenProcess` and closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Minimal `IPolicyConfig` vtable matching Windows `{f8679f50-850a-41cf-9c72-430f290290c8}`.
/// Slot order:
/// 0..=2: `IUnknown` (`QueryInterface`, `AddRef`, `Release`)
/// 3..=12: `GetMixFormat`..=`SetPropertyValue`
/// 13: `SetDefaultEndpoint(PCWSTR wszDeviceId, ERole role)`
/// 14: `SetEndpointVisibility(PCWSTR wszDeviceId, INT bVisible)`
#[cfg(windows)]
#[repr(C)]
struct IPolicyConfigVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_mix_format: *const c_void,
    get_device_format: *const c_void,
    reset_device_format: *const c_void,
    set_device_format: *const c_void,
    get_processing_period: *const c_void,
    set_processing_period: *const c_void,
    get_share_mode: *const c_void,
    set_share_mode: *const c_void,
    get_property_value: *const c_void,
    set_property_value: *const c_void,
    set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
    set_endpoint_visibility: *const c_void,
}

#[cfg(windows)]
struct PolicyConfigGuard(*mut c_void);

#[cfg(windows)]
impl PolicyConfigGuard {
    fn create() -> Result<Self, String> {
        // SAFETY: COM is initialized on the calling thread by the caller's `ComGuard`.
        // Creating as `IUnknown` guarantees RAII release even if `QueryInterface` fails.
        let unknown: IUnknown =
            unsafe { CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL) }
                .map_err(|e| format!("Failed to create PolicyConfigClient: {e}"))?;

        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: `unknown` is a valid COM object, `IID_IPOLICY_CONFIG` is static, and `raw`
        // is immediately wrapped in `PolicyConfigGuard` on success so `Release` runs on drop.
        let hr = unsafe { unknown.query(&IID_IPOLICY_CONFIG, &mut raw) };
        if hr.is_err() || raw.is_null() {
            return Err(format!("QueryInterface(IPolicyConfig) failed: {hr:?}"));
        }
        Ok(Self(raw))
    }

    fn set_default_endpoint(&self, device_id: PCWSTR, role: ERole) -> Result<(), String> {
        if self.0.is_null() {
            return Err("IPolicyConfig pointer is null".into());
        }
        // SAFETY: `self.0` is a valid `IPolicyConfig` COM interface whose first field is a
        // pointer to `IPolicyConfigVtbl` with `SetDefaultEndpoint` at slot 13.
        let vtbl = unsafe { *(self.0 as *const *const IPolicyConfigVtbl) };
        if vtbl.is_null() {
            return Err("IPolicyConfig vtable pointer is null".into());
        }
        // SAFETY: `vtbl` is valid and `device_id` points to a NUL-terminated UTF-16 string
        // kept alive by the caller for the duration of this synchronous COM call.
        let hr = unsafe { ((*vtbl).set_default_endpoint)(self.0, device_id, role) };
        if hr.is_err() {
            return Err(format!("SetDefaultEndpoint({role:?}) failed: {hr:?}"));
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for PolicyConfigGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is a live COM interface pointer owned by this guard; releasing
            // it once balances the `AddRef` performed by `QueryInterface`.
            unsafe {
                let vtbl = *(self.0 as *const *const IPolicyConfigVtbl);
                if !vtbl.is_null() {
                    ((*vtbl).release)(self.0);
                }
            }
            self.0 = std::ptr::null_mut();
        }
    }
}

#[cfg(windows)]
fn query_process_exe_name(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    // SAFETY: `OpenProcess` with `PROCESS_QUERY_LIMITED_INFORMATION` is safe for any PID;
    // the returned handle is immediately wrapped in `ProcessHandle` for RAII closing.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return String::new();
    };
    let handle = ProcessHandle(handle);

    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: `handle.0` is valid, `buf` is writable for `size` UTF-16 code units, and
    // `size` is a valid mutable stack variable updated with the written length.
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle.0,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    };
    if ok.is_err() || size == 0 {
        return String::new();
    }

    let full_path = String::from_utf16_lossy(&buf[..size as usize]);
    full_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(&full_path)
        .to_string()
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
    fn device_properties(dev: &IMMDevice, read_form_factor: bool) -> (String, Option<u32>) {
        // SAFETY: `dev` is a valid COM `IMMDevice`; returned property store & strings are RAII-managed.
        let Ok(store) = (unsafe { dev.OpenPropertyStore(STGM_READ) }) else {
            return ("Unknown Audio Device".into(), None);
        };

        // SAFETY: `store` is a valid COM `IPropertyStore`.
        let name = unsafe { store.GetValue(&PKEY_Device_FriendlyName) }
            .ok()
            .and_then(|prop| {
                // SAFETY: `prop` is a valid initialized `PROPVARIANT`.
                unsafe { PropVariantToStringAlloc(&prop) }.ok()
            })
            .map(|pwstr| CoTaskMemString(pwstr).to_string_lossy())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown Audio Device".into());

        let form_factor = if read_form_factor {
            // SAFETY: `store` is a valid COM `IPropertyStore` and `PKEY_AudioEndpoint_FormFactor` is static.
            unsafe { store.GetValue(&PKEY_AudioEndpoint_FormFactor) }
                .ok()
                .and_then(|prop| {
                    // SAFETY: `prop` is a valid initialized `PROPVARIANT`.
                    unsafe { PropVariantToUInt32(&prop) }.ok()
                })
        } else {
            None
        };

        (name, form_factor)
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
            let (name, form_factor) = Self::device_properties(&dev, flow == eRender);
            let is_headset = detect_is_headset(form_factor, &name);

            let (volume_percent, muted) = if include_volume {
                // SAFETY: `dev` is valid; `IAudioEndpointVolume` activation uses `None` params.
                match unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) } {
                    Ok(vol) => {
                        // SAFETY: `vol` is a valid COM `IAudioEndpointVolume` interface pointer.
                        let level = match unsafe { vol.GetMasterVolumeLevelScalar() } {
                            Ok(v) => v,
                            Err(e) => {
                                log::debug!("AudioController GetMasterVolumeLevelScalar failed for '{name}': {e}");
                                0.5
                            }
                        };
                        // SAFETY: `vol` is a valid COM `IAudioEndpointVolume` interface pointer.
                        let mute = match unsafe { vol.GetMute() } {
                            Ok(b) => b.as_bool(),
                            Err(e) => {
                                log::debug!("AudioController GetMute failed for '{name}': {e}");
                                false
                            }
                        };
                        ((level * 100.0).round().clamp(0.0, 100.0) as u8, mute)
                    }
                    Err(e) => {
                        log::debug!("AudioController failed to activate IAudioEndpointVolume for '{name}': {e}");
                        (50, false)
                    }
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

        devices.sort_by(|a, b| {
            (!a.is_headset, !a.is_default, a.name.as_str()).cmp(&(
                !b.is_headset,
                !b.is_default,
                b.name.as_str(),
            ))
        });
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
}

/// Returns a clean human-readable app name from an executable filename and optional WASAPI display name.
pub fn friendly_app_name_from_exe(exe_name: &str, raw_display: &str, is_system: bool) -> String {
    if is_system {
        return "System Sounds".into();
    }

    let trimmed_display = raw_display.trim();
    if !trimmed_display.is_empty()
        && !trimmed_display.starts_with('@')
        && !trimmed_display
            .to_ascii_lowercase()
            .contains("%systemroot%")
    {
        return trimmed_display.to_string();
    }

    let base = exe_name
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .trim();
    let stem = if base.len() >= 4 && base[base.len() - 4..].eq_ignore_ascii_case(".exe") {
        &base[..base.len() - 4]
    } else {
        base
    };
    let stem = stem.trim();
    if stem.is_empty() {
        return "Unknown App".into();
    }

    let lower = stem.to_ascii_lowercase();
    match lower.as_str() {
        "discord" => "Discord".into(),
        "chrome" => "Chrome".into(),
        "msedge" => "Edge".into(),
        "firefox" => "Firefox".into(),
        "brave" => "Brave".into(),
        "opera" => "Opera".into(),
        "spotify" => "Spotify".into(),
        "vlc" => "VLC".into(),
        "steam" | "steamwebhelper" => "Steam".into(),
        "cs2" => "CS2".into(),
        "obs" | "obs32" | "obs64" => "OBS Studio".into(),
        "telegram" => "Telegram".into(),
        "slack" => "Slack".into(),
        "teams" | "ms-teams" => "Teams".into(),
        "zoom" => "Zoom".into(),
        "code" => "VS Code".into(),
        "audacity" => "Audacity".into(),
        "wmplayer" => "Media Player".into(),
        _ => {
            let has_upper = stem.chars().any(|c| c.is_uppercase());
            if has_upper {
                stem.to_string()
            } else {
                let mut chars = stem.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().chain(chars).collect(),
                    None => "Unknown App".into(),
                }
            }
        }
    }
}

/// Picks the next output device cyclically after the currently default output device.
pub fn pick_next_output_device(outputs: &[AudioDeviceInfo]) -> Option<&AudioDeviceInfo> {
    if outputs.is_empty() {
        return None;
    }
    if outputs.len() == 1 {
        return Some(&outputs[0]);
    }
    match outputs.iter().position(|d| d.is_default) {
        Some(idx) => Some(&outputs[(idx + 1) % outputs.len()]),
        None => Some(&outputs[0]),
    }
}

#[cfg(windows)]
fn for_each_matching_app_session(
    pid: u32,
    mut apply: impl FnMut(&ISimpleAudioVolume) -> Result<(), String>,
) -> Result<usize, String> {
    let (_guard, enumerator) = AudioController::get_enumerator()?;
    // SAFETY: `enumerator` is a valid COM `IMMDeviceEnumerator`.
    let dev = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }
        .map_err(|e| format!("Failed to get default render endpoint: {e}"))?;
    // SAFETY: `dev` is a valid COM `IMMDevice`.
    let manager = unsafe { dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }
        .map_err(|e| format!("Failed to activate IAudioSessionManager2: {e}"))?;
    // SAFETY: `manager` is a valid COM `IAudioSessionManager2`.
    let session_enum = unsafe { manager.GetSessionEnumerator() }
        .map_err(|e| format!("GetSessionEnumerator failed: {e}"))?;
    // SAFETY: `session_enum` is a valid COM `IAudioSessionEnumerator`.
    let count = unsafe { session_enum.GetCount() }
        .map_err(|e| format!("GetCount on session enumerator failed: {e}"))?;

    let mut updated = 0usize;
    for i in 0..count {
        // SAFETY: `i < count` is guaranteed by the loop bound.
        let Ok(ctrl) = (unsafe { session_enum.GetSession(i) }) else {
            continue;
        };
        // SAFETY: `ctrl` is a valid COM `IAudioSessionControl`.
        let Ok(state) = (unsafe { ctrl.GetState() }) else {
            continue;
        };
        if state != AudioSessionStateActive && state != AudioSessionStateInactive {
            continue;
        }
        let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
            continue;
        };
        // SAFETY: `ctrl2` is a valid COM `IAudioSessionControl2`.
        let is_system = unsafe { ctrl2.IsSystemSoundsSession() } == S_OK;
        // SAFETY: `ctrl2` is a valid COM `IAudioSessionControl2`.
        let raw_pid = unsafe { ctrl2.GetProcessId() }.unwrap_or(0);
        let session_pid = if is_system { 0 } else { raw_pid };
        if session_pid != pid {
            continue;
        }
        let Ok(simple_vol) = ctrl.cast::<ISimpleAudioVolume>() else {
            continue;
        };
        apply(&simple_vol)?;
        updated += 1;
    }

    Ok(updated)
}

/// Enumerates per-application audio sessions on the default render (`eMultimedia`) endpoint.
pub fn list_audio_app_sessions() -> Result<Vec<AudioAppSession>, String> {
    #[cfg(windows)]
    {
        let (_guard, enumerator) = AudioController::get_enumerator()?;
        // SAFETY: `enumerator` is a valid COM `IMMDeviceEnumerator`.
        let dev = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }
            .map_err(|e| format!("Failed to get default render endpoint: {e}"))?;
        // SAFETY: `dev` is a valid COM `IMMDevice`.
        let manager = unsafe { dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }
            .map_err(|e| format!("Failed to activate IAudioSessionManager2: {e}"))?;
        // SAFETY: `manager` is a valid COM `IAudioSessionManager2`.
        let session_enum = unsafe { manager.GetSessionEnumerator() }
            .map_err(|e| format!("GetSessionEnumerator failed: {e}"))?;
        // SAFETY: `session_enum` is a valid COM `IAudioSessionEnumerator`.
        let count = unsafe { session_enum.GetCount() }
            .map_err(|e| format!("GetCount on session enumerator failed: {e}"))?;

        let mut dedup: HashMap<u32, (AudioAppSession, bool)> = HashMap::new();
        for i in 0..count {
            // SAFETY: `i < count` is guaranteed by the loop bound.
            let Ok(ctrl) = (unsafe { session_enum.GetSession(i) }) else {
                continue;
            };
            // SAFETY: `ctrl` is a valid COM `IAudioSessionControl`.
            let Ok(state) = (unsafe { ctrl.GetState() }) else {
                continue;
            };
            let is_active = if state == AudioSessionStateActive {
                true
            } else if state == AudioSessionStateInactive {
                false
            } else {
                continue;
            };

            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            // SAFETY: `ctrl2` is a valid COM `IAudioSessionControl2`.
            let is_system = unsafe { ctrl2.IsSystemSoundsSession() } == S_OK;
            // SAFETY: `ctrl2` is a valid COM `IAudioSessionControl2`.
            let raw_pid = unsafe { ctrl2.GetProcessId() }.unwrap_or(0);
            if !is_system && raw_pid == 0 {
                continue;
            }
            let pid = if is_system { 0 } else { raw_pid };

            let Ok(simple_vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            // SAFETY: `simple_vol` is a valid COM `ISimpleAudioVolume`.
            let volume = unsafe { simple_vol.GetMasterVolume() }
                .map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u8)
                .unwrap_or(100);
            // SAFETY: `simple_vol` is a valid COM `ISimpleAudioVolume`.
            let muted = unsafe { simple_vol.GetMute() }
                .map(|b| b.as_bool())
                .unwrap_or(false);

            // SAFETY: `ctrl` is a valid COM `IAudioSessionControl`; returned PWSTR is freed by `CoTaskMemString`.
            let raw_display = unsafe { ctrl.GetDisplayName() }
                .map(|p| CoTaskMemString(p).to_string_lossy())
                .unwrap_or_default();
            let exe_name = if is_system {
                String::new()
            } else {
                query_process_exe_name(pid)
            };
            let display_name = friendly_app_name_from_exe(&exe_name, &raw_display, is_system);

            let candidate = AudioAppSession {
                pid,
                exe_name,
                display_name,
                volume,
                muted,
                is_system,
            };

            match dedup.get(&pid) {
                Some((_, existing_active)) if *existing_active || !is_active => {}
                _ => {
                    dedup.insert(pid, (candidate, is_active));
                }
            }
        }

        let mut sessions: Vec<AudioAppSession> =
            dedup.into_values().map(|(session, _)| session).collect();
        sessions.sort_by(|a, b| {
            (a.is_system, a.display_name.to_lowercase(), a.pid).cmp(&(
                b.is_system,
                b.display_name.to_lowercase(),
                b.pid,
            ))
        });
        Ok(sessions)
    }
    #[cfg(not(windows))]
    {
        Ok(vec![])
    }
}

/// Sets the per-application volume (`0..=100`) for all matching sessions of `pid`
/// on the default render endpoint (`pid == 0` targets System Sounds).
pub fn set_audio_app_volume(pid: u32, volume_pct: u8) -> Result<(), String> {
    #[cfg(windows)]
    {
        let scalar = (volume_pct.min(100) as f32) / 100.0;
        let updated = for_each_matching_app_session(pid, |simple_vol| {
            // SAFETY: `simple_vol` is a valid COM `ISimpleAudioVolume` and `scalar` is in `0.0..=1.0`.
            unsafe { simple_vol.SetMasterVolume(scalar, std::ptr::null()) }
                .map_err(|e| format!("SetMasterVolume failed: {e}"))
        })?;
        if updated == 0 {
            return Err(format!("No audio session found for PID {pid}"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, volume_pct);
        Err("Windows Core Audio only".into())
    }
}

/// Sets the per-application mute flag for all matching sessions of `pid`
/// on the default render endpoint (`pid == 0` targets System Sounds).
pub fn set_audio_app_mute(pid: u32, muted: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let updated = for_each_matching_app_session(pid, |simple_vol| {
            // SAFETY: `simple_vol` is a valid COM `ISimpleAudioVolume`.
            unsafe { simple_vol.SetMute(muted, std::ptr::null()) }
                .map_err(|e| format!("SetMute failed: {e}"))
        })?;
        if updated == 0 {
            return Err(format!("No audio session found for PID {pid}"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, muted);
        Err("Windows Core Audio only".into())
    }
}

/// Sets the system default audio output endpoint for `eConsole`, `eMultimedia`, and `eCommunications`.
pub fn set_default_audio_output(device_id: &str) -> Result<(), String> {
    if device_id.is_empty() || device_id.contains('\0') {
        return Err("Invalid audio device ID".into());
    }
    #[cfg(windows)]
    {
        let _guard = ComGuard::new()?;
        let policy = PolicyConfigGuard::create()?;
        let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
        let pcwstr = PCWSTR(wide.as_ptr());
        for role in [eConsole, eMultimedia, eCommunications] {
            policy.set_default_endpoint(pcwstr, role)?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = device_id;
        Err("Windows Core Audio only".into())
    }
}

/// Cycles to the next active audio output device and returns the newly selected device info.
pub fn cycle_default_audio_output() -> Result<AudioDeviceInfo, String> {
    #[cfg(windows)]
    {
        let outputs = AudioController::enumerate_flow(eRender, "output", true)?;
        let Some(next) = pick_next_output_device(&outputs) else {
            return Err("No active audio output devices found".into());
        };
        let mut chosen = next.clone();
        set_default_audio_output(&chosen.id)?;
        chosen.is_default = true;
        Ok(chosen)
    }
    #[cfg(not(windows))]
    {
        Err("Windows Core Audio only".into())
    }
}

#[cfg(windows)]
fn default_capture_endpoint(enumerator: &IMMDeviceEnumerator) -> Result<IMMDevice, String> {
    // SAFETY: `enumerator` is a valid COM `IMMDeviceEnumerator`.
    unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eCommunications) }
        // SAFETY: Fallback to `eConsole` when no communications capture endpoint is configured.
        .or_else(|_| unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) })
        .map_err(|e| format!("Failed to get default capture endpoint: {e}"))
}

/// Returns whether the default microphone (`eCommunications`, falling back to `eConsole`) is muted.
pub fn is_default_mic_muted() -> bool {
    #[cfg(windows)]
    {
        let Ok((_guard, enumerator)) = AudioController::get_enumerator() else {
            return false;
        };
        let Ok(dev) = default_capture_endpoint(&enumerator) else {
            return false;
        };
        // SAFETY: `dev` is a valid COM `IMMDevice`.
        let Ok(vol) = (unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }) else {
            return false;
        };
        // SAFETY: `vol` is a valid COM `IAudioEndpointVolume`.
        unsafe { vol.GetMute() }
            .map(|b| b.as_bool())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Toggles mute on the default microphone (`eCommunications`, falling back to `eConsole`)
/// and mirrors the new mute state to `eConsole` if it is a different device. Returns the new state.
pub fn toggle_default_mic_mute() -> Result<bool, String> {
    #[cfg(windows)]
    {
        let (_guard, enumerator) = AudioController::get_enumerator()?;
        let primary = default_capture_endpoint(&enumerator)?;
        let primary_id = AudioController::device_id_string(&primary);
        // SAFETY: `primary` is a valid COM `IMMDevice`.
        let vol = unsafe { primary.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
            .map_err(|e| format!("Failed to activate microphone volume endpoint: {e}"))?;
        // SAFETY: `vol` is a valid COM `IAudioEndpointVolume`.
        let current = unsafe { vol.GetMute() }
            .map(|b| b.as_bool())
            .map_err(|e| format!("GetMute failed: {e}"))?;
        let new_muted = !current;
        // SAFETY: `vol` is a valid COM `IAudioEndpointVolume`.
        unsafe { vol.SetMute(new_muted, std::ptr::null()) }
            .map_err(|e| format!("SetMute failed: {e}"))?;

        // Mirror to `eConsole` when it resolves to a distinct capture device.
        // SAFETY: `enumerator` is a valid COM `IMMDeviceEnumerator`.
        if let Ok(console_dev) = unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) } {
            let console_id = AudioController::device_id_string(&console_dev);
            if !console_id.is_empty() && console_id != primary_id {
                // SAFETY: `console_dev` is a valid COM `IMMDevice`.
                match unsafe { console_dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) } {
                    Ok(console_vol) => {
                        // SAFETY: `console_vol` is a valid COM `IAudioEndpointVolume`.
                        if let Err(e) = unsafe { console_vol.SetMute(new_muted, std::ptr::null()) }
                        {
                            log::warn!("Failed to mirror mic mute to eConsole endpoint: {e}");
                        }
                    }
                    Err(e) => {
                        log::warn!(
                            "Failed to activate eConsole capture endpoint for mic mute mirror: {e}"
                        );
                    }
                }
            }
        }

        Ok(new_muted)
    }
    #[cfg(not(windows))]
    {
        Err("Windows Core Audio only".into())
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

    #[test]
    fn friendly_app_name_formats_known_and_indirect_names() {
        assert_eq!(
            friendly_app_name_from_exe(
                "audiodg.exe",
                "@%SystemRoot%\\System32\\AudioSrv.Dll,-202",
                true
            ),
            "System Sounds"
        );
        assert_eq!(
            friendly_app_name_from_exe("Discord.exe", "", false),
            "Discord"
        );
        assert_eq!(
            friendly_app_name_from_exe("discord.exe", "@%SystemRoot%\\foo.dll,-1", false),
            "Discord"
        );
        assert_eq!(
            friendly_app_name_from_exe("chrome.exe", "", false),
            "Chrome"
        );
        assert_eq!(
            friendly_app_name_from_exe("spotify.exe", "", false),
            "Spotify"
        );
        assert_eq!(friendly_app_name_from_exe("cs2.exe", "", false), "CS2");
        assert_eq!(
            friendly_app_name_from_exe("custom.exe", "My Custom App", false),
            "My Custom App"
        );
        assert_eq!(
            friendly_app_name_from_exe("notepad.exe", "", false),
            "Notepad"
        );
        assert_eq!(
            friendly_app_name_from_exe("MyGame.exe", "", false),
            "MyGame"
        );
        assert_eq!(friendly_app_name_from_exe("", "", false), "Unknown App");
    }

    #[test]
    fn pick_next_output_device_cycles_and_wraps() {
        assert!(pick_next_output_device(&[]).is_none());

        let single = vec![dev("a", "Speakers", true, false)];
        assert_eq!(
            pick_next_output_device(&single).map(|d| d.id.as_str()),
            Some("a")
        );

        let outputs = vec![
            dev("a", "Speakers", true, false),
            dev("b", "Headset", false, true),
            dev("c", "HDMI", false, false),
        ];
        assert_eq!(
            pick_next_output_device(&outputs).map(|d| d.id.as_str()),
            Some("b")
        );

        let last_default = vec![
            dev("a", "Speakers", false, false),
            dev("b", "Headset", false, true),
            dev("c", "HDMI", true, false),
        ];
        assert_eq!(
            pick_next_output_device(&last_default).map(|d| d.id.as_str()),
            Some("a")
        );

        let no_default = vec![
            dev("a", "Speakers", false, false),
            dev("b", "Headset", false, true),
        ];
        assert_eq!(
            pick_next_output_device(&no_default).map(|d| d.id.as_str()),
            Some("a")
        );
    }
}
