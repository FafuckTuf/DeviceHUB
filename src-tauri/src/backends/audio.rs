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

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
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
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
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
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn is_headset_by_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    HEADSET_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

/// Determines whether an audio endpoint represents a headset/headphones using
/// language-independent `EndpointFormFactor` first, with localized keyword fallback.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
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

fn is_valid_audio_device_id(device_id: &str) -> bool {
    !device_id.is_empty() && !device_id.starts_with('-') && !device_id.chars().any(char::is_control)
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
        #[cfg(target_os = "linux")]
        {
            linux_impl::list_devices()
        }
        #[cfg(target_os = "macos")]
        {
            macos_impl::list_devices()
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            Ok(vec![])
        }
    }

    pub fn set_volume(&self, device_id: &str, volume_percent: u8) -> Result<(), String> {
        if !is_valid_audio_device_id(device_id) {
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
        #[cfg(target_os = "linux")]
        {
            linux_impl::set_volume(device_id, volume_percent)
        }
        #[cfg(target_os = "macos")]
        {
            macos_impl::set_volume(device_id, volume_percent)
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            let _ = (device_id, volume_percent);
            Err("Audio control is not supported on this platform".into())
        }
    }

    pub fn set_mute(&self, device_id: &str, muted: bool) -> Result<(), String> {
        if !is_valid_audio_device_id(device_id) {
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
        #[cfg(target_os = "linux")]
        {
            linux_impl::set_mute(device_id, muted)
        }
        #[cfg(target_os = "macos")]
        {
            macos_impl::set_mute(device_id, muted)
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            let _ = (device_id, muted);
            Err("Audio control is not supported on this platform".into())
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
    let stem = if base.len() >= 4 && base.as_bytes()[base.len() - 4..].eq_ignore_ascii_case(b".exe")
    {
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
        if !is_system && raw_pid == 0 {
            continue;
        }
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
    #[cfg(target_os = "linux")]
    {
        linux_impl::list_audio_app_sessions()
    }
    #[cfg(target_os = "macos")]
    {
        Ok(vec![])
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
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
    #[cfg(target_os = "linux")]
    {
        linux_impl::set_audio_app_volume(pid, volume_pct)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (pid, volume_pct);
        Err("Per-app volume mixer is not yet supported on macOS (Stage 1)".into())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (pid, volume_pct);
        Err("Per-app volume mixer is not supported on this platform".into())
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
    #[cfg(target_os = "linux")]
    {
        linux_impl::set_audio_app_mute(pid, muted)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (pid, muted);
        Err("Per-app volume mixer is not yet supported on macOS (Stage 1)".into())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (pid, muted);
        Err("Per-app volume mixer is not supported on this platform".into())
    }
}

/// Sets the system default audio output endpoint for `eConsole`, `eMultimedia`, and `eCommunications`.
pub fn set_default_audio_output(device_id: &str) -> Result<(), String> {
    if !is_valid_audio_device_id(device_id) {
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
    #[cfg(target_os = "linux")]
    {
        linux_impl::set_default_audio_output(device_id)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = device_id;
        Err("Switching default audio output is not yet supported on macOS (Stage 1)".into())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = device_id;
        Err("Switching default audio output is not supported on this platform".into())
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
    #[cfg(target_os = "linux")]
    {
        linux_impl::cycle_default_audio_output()
    }
    #[cfg(target_os = "macos")]
    {
        Err("Cycling default audio output is not yet supported on macOS (Stage 1)".into())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Err("Cycling default audio output is not supported on this platform".into())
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
    #[cfg(target_os = "linux")]
    {
        linux_impl::is_default_mic_muted()
    }
    #[cfg(target_os = "macos")]
    {
        macos_impl::is_default_mic_muted()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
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
    #[cfg(target_os = "linux")]
    {
        linux_impl::toggle_default_mic_mute()
    }
    #[cfg(target_os = "macos")]
    {
        macos_impl::toggle_default_mic_mute()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Err("Microphone mute toggle is not supported on this platform".into())
    }
}

/// Lists active render endpoints without activating `IAudioEndpointVolume` (fast path for presence/headset checks).
pub fn list_render_devices_light() -> Result<Vec<AudioDeviceInfo>, String> {
    #[cfg(windows)]
    {
        AudioController::enumerate_flow(eRender, "output", false)
    }
    #[cfg(target_os = "linux")]
    {
        linux_impl::list_sinks()
    }
    #[cfg(target_os = "macos")]
    {
        macos_impl::list_render_devices_light()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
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

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct PactlSinkInput {
    index: u32,
    pid: u32,
    binary: String,
    app_name: String,
    media_name: String,
    volume: u8,
    muted: bool,
}

#[cfg(any(target_os = "linux", test))]
fn parse_first_percent(line: &str) -> Option<u8> {
    for token in line.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| !c.is_ascii_digit() && c != '%');
        if let Some(num) = cleaned.strip_suffix('%') {
            if let Ok(pct) = num.parse::<u16>() {
                return Some(pct.min(100) as u8);
            }
        }
    }
    None
}

#[cfg(any(target_os = "linux", test))]
fn parse_pactl_property(trimmed: &str, key: &str) -> Option<String> {
    let rest = trimmed.strip_prefix(key)?.trim_start();
    let rest = rest.strip_prefix('=')?.trim();
    if let Some(inner) = rest.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        Some(inner.to_string())
    } else {
        Some(rest.to_string())
    }
}

#[cfg(any(target_os = "linux", test))]
fn parse_pactl_mute_output(output: &str) -> Option<bool> {
    let lower = output.trim().to_ascii_lowercase();
    let val = lower
        .strip_prefix("mute:")
        .map(|s| s.trim())
        .unwrap_or(lower.as_str());
    match val {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

#[cfg(any(target_os = "linux", test))]
fn parse_pactl_devices(text: &str, kind: &str, default_name: &str) -> Vec<AudioDeviceInfo> {
    let header_prefix = if kind == "output" {
        "Sink #"
    } else {
        "Source #"
    };

    let mut devices = Vec::new();
    let mut cur_id = String::new();
    let mut cur_name = String::new();
    let mut cur_volume: u8 = 0;
    let mut cur_muted = false;
    let mut cur_form_factor: Option<u32> = None;
    let mut in_block = false;

    let flush = |devices: &mut Vec<AudioDeviceInfo>,
                 id: &mut String,
                 name: &mut String,
                 volume: &mut u8,
                 muted: &mut bool,
                 form_factor: &mut Option<u32>| {
        if !id.is_empty() && !(kind == "input" && id.ends_with(".monitor")) {
            let friendly = if name.is_empty() {
                id.clone()
            } else {
                name.clone()
            };
            let is_headset = if kind == "output" {
                detect_is_headset(*form_factor, &friendly)
            } else {
                false
            };
            devices.push(AudioDeviceInfo {
                is_default: !default_name.is_empty() && id.as_str() == default_name,
                id: std::mem::take(id),
                name: friendly,
                kind: kind.to_string(),
                is_headset_match: is_headset,
                is_headset,
                volume_percent: *volume,
                muted: *muted,
            });
        } else {
            id.clear();
        }
        name.clear();
        *volume = 0;
        *muted = false;
        *form_factor = None;
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(header_prefix) && !line.starts_with([' ', '\t']) {
            if in_block {
                flush(
                    &mut devices,
                    &mut cur_id,
                    &mut cur_name,
                    &mut cur_volume,
                    &mut cur_muted,
                    &mut cur_form_factor,
                );
            }
            in_block = true;
            continue;
        }
        if !in_block {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("Name:") {
            cur_id = rest.trim().to_string();
        } else if let Some(rest) = trimmed.strip_prefix("Description:") {
            cur_name = rest.trim().to_string();
        } else if let Some(rest) = trimmed.strip_prefix("Mute:") {
            cur_muted = rest.trim().eq_ignore_ascii_case("yes");
        } else if let Some(rest) = trimmed.strip_prefix("Volume:") {
            if let Some(pct) = parse_first_percent(rest) {
                cur_volume = pct;
            }
        } else if let Some(ff) = parse_pactl_property(trimmed, "device.form_factor") {
            let lower = ff.to_ascii_lowercase();
            if lower.contains("headset") {
                cur_form_factor = Some(5);
            } else if lower.contains("headphone") {
                cur_form_factor = Some(3);
            }
        } else if cur_form_factor.is_none() {
            if let Some(icon) = parse_pactl_property(trimmed, "device.icon_name") {
                let lower = icon.to_ascii_lowercase();
                if lower.contains("headset") {
                    cur_form_factor = Some(5);
                } else if lower.contains("headphone") {
                    cur_form_factor = Some(3);
                }
            }
        }
    }

    if in_block {
        flush(
            &mut devices,
            &mut cur_id,
            &mut cur_name,
            &mut cur_volume,
            &mut cur_muted,
            &mut cur_form_factor,
        );
    }

    devices.sort_by(|a, b| {
        (!a.is_headset, !a.is_default, a.name.as_str()).cmp(&(
            !b.is_headset,
            !b.is_default,
            b.name.as_str(),
        ))
    });
    devices
}

#[cfg(any(target_os = "linux", test))]
fn parse_pactl_sink_inputs(text: &str) -> Vec<PactlSinkInput> {
    let mut inputs = Vec::new();
    let mut current: Option<PactlSinkInput> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if !line.starts_with([' ', '\t']) {
            if let Some(rest) = trimmed.strip_prefix("Sink Input #") {
                if let Some(item) = current.take() {
                    inputs.push(item);
                }
                if let Ok(index) = rest.trim().parse::<u32>() {
                    current = Some(PactlSinkInput {
                        index,
                        pid: 0,
                        binary: String::new(),
                        app_name: String::new(),
                        media_name: String::new(),
                        volume: 100,
                        muted: false,
                    });
                }
                continue;
            }
        }
        let Some(item) = current.as_mut() else {
            continue;
        };
        if let Some(rest) = trimmed.strip_prefix("Mute:") {
            item.muted = rest.trim().eq_ignore_ascii_case("yes");
        } else if let Some(rest) = trimmed.strip_prefix("Volume:") {
            if let Some(pct) = parse_first_percent(rest) {
                item.volume = pct;
            }
        } else if let Some(val) = parse_pactl_property(trimmed, "application.process.id") {
            if let Ok(pid) = val.parse::<u32>() {
                item.pid = pid;
            }
        } else if let Some(val) = parse_pactl_property(trimmed, "application.process.binary") {
            item.binary = val;
        } else if let Some(val) = parse_pactl_property(trimmed, "application.name") {
            item.app_name = val;
        } else if let Some(val) = parse_pactl_property(trimmed, "media.name") {
            item.media_name = val;
        }
    }

    if let Some(item) = current {
        inputs.push(item);
    }
    inputs
}

#[cfg(any(target_os = "linux", test))]
fn sink_inputs_to_app_sessions(inputs: &[PactlSinkInput]) -> Vec<AudioAppSession> {
    let mut dedup: std::collections::HashMap<u32, AudioAppSession> =
        std::collections::HashMap::new();
    for item in inputs {
        if item.pid == 0 {
            continue;
        }
        let raw_display = if !item.app_name.trim().is_empty() {
            item.app_name.as_str()
        } else {
            item.media_name.as_str()
        };
        let display_name = friendly_app_name_from_exe(&item.binary, raw_display, false);
        dedup.entry(item.pid).or_insert(AudioAppSession {
            pid: item.pid,
            exe_name: item.binary.clone(),
            display_name,
            volume: item.volume,
            muted: item.muted,
            is_system: false,
        });
    }
    let mut sessions: Vec<AudioAppSession> = dedup.into_values().collect();
    sessions.sort_by(|a, b| {
        (a.is_system, a.display_name.to_lowercase(), a.pid).cmp(&(
            b.is_system,
            b.display_name.to_lowercase(),
            b.pid,
        ))
    });
    sessions
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{
        parse_pactl_devices, parse_pactl_mute_output, parse_pactl_sink_inputs,
        pick_next_output_device, sink_inputs_to_app_sessions, AudioAppSession, AudioDeviceInfo,
    };
    use std::process::Command;

    fn run_pactl(args: &[&str]) -> Result<String, String> {
        let output = Command::new("pactl")
            .env("LC_ALL", "C")
            .args(args)
            .output()
            .map_err(|e| format!("Failed to run pactl: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "pactl {} failed: {}",
                args.join(" "),
                stderr.trim()
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn device_exists_in_short(subcmd: &str, device_id: &str) -> bool {
        let Ok(out) = run_pactl(&["list", "short", subcmd]) else {
            return false;
        };
        out.lines().any(|line| {
            line.split('\t')
                .nth(1)
                .map(|name| name.trim() == device_id)
                .unwrap_or(false)
        })
    }

    pub fn list_sinks() -> Result<Vec<AudioDeviceInfo>, String> {
        let default_sink = run_pactl(&["get-default-sink"])
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let sinks_text = run_pactl(&["list", "sinks"])?;
        Ok(parse_pactl_devices(&sinks_text, "output", &default_sink))
    }

    pub fn list_devices() -> Result<Vec<AudioDeviceInfo>, String> {
        let mut out = list_sinks()?;
        let default_source = run_pactl(&["get-default-source"])
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let sources_text = run_pactl(&["list", "sources"])?;
        let mut inp = parse_pactl_devices(&sources_text, "input", &default_source);
        out.append(&mut inp);
        Ok(out)
    }

    pub fn set_volume(device_id: &str, volume_percent: u8) -> Result<(), String> {
        let vol_arg = format!("{}%", volume_percent.min(100));
        if device_exists_in_short("sources", device_id) {
            run_pactl(&["set-source-volume", device_id, &vol_arg])?;
        } else {
            run_pactl(&["set-sink-volume", device_id, &vol_arg])?;
        }
        Ok(())
    }

    pub fn set_mute(device_id: &str, muted: bool) -> Result<(), String> {
        let mute_arg = if muted { "1" } else { "0" };
        if device_exists_in_short("sources", device_id) {
            run_pactl(&["set-source-mute", device_id, mute_arg])?;
        } else {
            run_pactl(&["set-sink-mute", device_id, mute_arg])?;
        }
        Ok(())
    }

    pub fn list_audio_app_sessions() -> Result<Vec<AudioAppSession>, String> {
        let text = run_pactl(&["list", "sink-inputs"])?;
        let inputs = parse_pactl_sink_inputs(&text);
        Ok(sink_inputs_to_app_sessions(&inputs))
    }

    pub fn set_audio_app_volume(pid: u32, volume_pct: u8) -> Result<(), String> {
        let text = run_pactl(&["list", "sink-inputs"])?;
        let inputs = parse_pactl_sink_inputs(&text);
        let vol_arg = format!("{}%", volume_pct.min(100));
        let mut updated = 0usize;
        for item in inputs.iter().filter(|item| item.pid == pid) {
            let idx = item.index.to_string();
            run_pactl(&["set-sink-input-volume", &idx, &vol_arg])?;
            updated += 1;
        }
        if updated == 0 {
            return Err(format!("No audio session found for PID {pid}"));
        }
        Ok(())
    }

    pub fn set_audio_app_mute(pid: u32, muted: bool) -> Result<(), String> {
        let text = run_pactl(&["list", "sink-inputs"])?;
        let inputs = parse_pactl_sink_inputs(&text);
        let mute_arg = if muted { "1" } else { "0" };
        let mut updated = 0usize;
        for item in inputs.iter().filter(|item| item.pid == pid) {
            let idx = item.index.to_string();
            run_pactl(&["set-sink-input-mute", &idx, mute_arg])?;
            updated += 1;
        }
        if updated == 0 {
            return Err(format!("No audio session found for PID {pid}"));
        }
        Ok(())
    }

    pub fn set_default_audio_output(device_id: &str) -> Result<(), String> {
        run_pactl(&["set-default-sink", device_id])?;
        if let Ok(text) = run_pactl(&["list", "sink-inputs"]) {
            for item in parse_pactl_sink_inputs(&text) {
                let idx = item.index.to_string();
                if let Err(e) = run_pactl(&["move-sink-input", &idx, device_id]) {
                    log::warn!("Failed to move sink-input {idx} to {device_id}: {e}");
                }
            }
        }
        Ok(())
    }

    pub fn cycle_default_audio_output() -> Result<AudioDeviceInfo, String> {
        let outputs = list_sinks()?;
        let Some(next) = pick_next_output_device(&outputs) else {
            return Err("No active audio output devices found".into());
        };
        let mut chosen = next.clone();
        set_default_audio_output(&chosen.id)?;
        chosen.is_default = true;
        Ok(chosen)
    }

    pub fn is_default_mic_muted() -> bool {
        run_pactl(&["get-source-mute", "@DEFAULT_SOURCE@"])
            .ok()
            .and_then(|out| parse_pactl_mute_output(&out))
            .unwrap_or(false)
    }

    pub fn toggle_default_mic_mute() -> Result<bool, String> {
        run_pactl(&["set-source-mute", "@DEFAULT_SOURCE@", "toggle"])?;
        let out = run_pactl(&["get-source-mute", "@DEFAULT_SOURCE@"])?;
        parse_pactl_mute_output(&out)
            .ok_or_else(|| format!("Unexpected pactl get-source-mute output: {}", out.trim()))
    }
}

#[cfg(any(target_os = "macos", test))]
fn parse_macos_volume_settings(output: &str) -> Option<(u8, bool, u8)> {
    let mut output_volume: Option<u8> = None;
    let mut output_muted = false;
    let mut input_volume: u8 = 0;

    for part in output.split(',') {
        let Some((key, val)) = part.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim().to_ascii_lowercase();
        match key.as_str() {
            "output volume" => {
                output_volume = val.parse::<u16>().ok().map(|v| v.min(100) as u8);
            }
            "output muted" => {
                output_muted = val == "true";
            }
            "input volume" => {
                input_volume = val
                    .parse::<u16>()
                    .ok()
                    .map(|v| v.min(100) as u8)
                    .unwrap_or(0);
            }
            _ => {}
        }
    }

    Some((output_volume?, output_muted, input_volume))
}

#[cfg(target_os = "macos")]
mod macos_impl {
    use super::{parse_macos_volume_settings, AudioDeviceInfo};
    use std::process::Command;

    const DEFAULT_OUTPUT_ID: &str = "macos-default-output";
    const DEFAULT_INPUT_ID: &str = "macos-default-input";

    fn run_osascript(script: &str) -> Result<String, String> {
        let output = Command::new("osascript")
            .args(["-e", script])
            .output()
            .map_err(|e| format!("Failed to run osascript: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("osascript failed: {}", stderr.trim()));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn read_volume_settings() -> Result<(u8, bool, u8), String> {
        let out = run_osascript("get volume settings")?;
        parse_macos_volume_settings(&out)
            .ok_or_else(|| format!("Unexpected osascript volume settings: {}", out.trim()))
    }

    pub fn list_render_devices_light() -> Result<Vec<AudioDeviceInfo>, String> {
        let (out_vol, out_muted, _) = read_volume_settings()?;
        Ok(vec![AudioDeviceInfo {
            id: DEFAULT_OUTPUT_ID.into(),
            name: "Default Output".into(),
            kind: "output".into(),
            is_default: true,
            is_headset_match: false,
            is_headset: false,
            volume_percent: out_vol,
            muted: out_muted,
        }])
    }

    pub fn list_devices() -> Result<Vec<AudioDeviceInfo>, String> {
        let (out_vol, out_muted, in_vol) = read_volume_settings()?;
        Ok(vec![
            AudioDeviceInfo {
                id: DEFAULT_OUTPUT_ID.into(),
                name: "Default Output".into(),
                kind: "output".into(),
                is_default: true,
                is_headset_match: false,
                is_headset: false,
                volume_percent: out_vol,
                muted: out_muted,
            },
            AudioDeviceInfo {
                id: DEFAULT_INPUT_ID.into(),
                name: "Default Input".into(),
                kind: "input".into(),
                is_default: true,
                is_headset_match: false,
                is_headset: false,
                volume_percent: in_vol,
                muted: in_vol == 0,
            },
        ])
    }

    pub fn set_volume(device_id: &str, volume_percent: u8) -> Result<(), String> {
        let vol = volume_percent.min(100);
        match device_id {
            DEFAULT_OUTPUT_ID => {
                run_osascript(&format!("set volume output volume {vol}"))?;
                Ok(())
            }
            DEFAULT_INPUT_ID => {
                run_osascript(&format!("set volume input volume {vol}"))?;
                Ok(())
            }
            _ => Err(format!("Unknown macOS audio device ID: {device_id}")),
        }
    }

    pub fn set_mute(device_id: &str, muted: bool) -> Result<(), String> {
        match device_id {
            DEFAULT_OUTPUT_ID => {
                let flag = if muted { "true" } else { "false" };
                run_osascript(&format!("set volume output muted {flag}"))?;
                Ok(())
            }
            DEFAULT_INPUT_ID => {
                let vol = if muted { 0 } else { 100 };
                run_osascript(&format!("set volume input volume {vol}"))?;
                Ok(())
            }
            _ => Err(format!("Unknown macOS audio device ID: {device_id}")),
        }
    }

    pub fn is_default_mic_muted() -> bool {
        read_volume_settings()
            .map(|(_, _, in_vol)| in_vol == 0)
            .unwrap_or(false)
    }

    pub fn toggle_default_mic_mute() -> Result<bool, String> {
        let (_, _, in_vol) = read_volume_settings()?;
        let new_muted = in_vol > 0;
        let target_vol = if new_muted { 0 } else { 100 };
        run_osascript(&format!("set volume input volume {target_vol}"))?;
        Ok(new_muted)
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
    fn friendly_app_name_handles_multibyte_utf8_without_panicking() {
        assert_eq!(friendly_app_name_from_exe("中ab", "", false), "中ab");
        assert_eq!(friendly_app_name_from_exe("🎮ab", "", false), "🎮ab");
        assert_eq!(friendly_app_name_from_exe("Привіт", "", false), "Привіт");
        assert_eq!(friendly_app_name_from_exe("привіт", "", false), "Привіт");
        assert_eq!(friendly_app_name_from_exe("中.exe", "", false), "中");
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

    #[test]
    fn parses_pactl_sinks_and_sources() {
        let sinks = "\
Sink #42
\tState: RUNNING
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo
\tDescription: Built-in Audio Analog Stereo
\tMute: no
\tVolume: front-left: 42598 /  65% / -11.24 dB,   front-right: 42598 /  65% / -11.24 dB
\tBase Volume: 65536 / 100% / 0.00 dB
\tProperties:
\t\tdevice.form_factor = \"internal\"
Sink #47
\tState: IDLE
\tName: bluez_output.AA_BB_CC.a2dp-sink
\tDescription: HyperX Cloud Flight
\tMute: yes
\tVolume: front-left: 52428 /  80% / -5.81 dB
\tProperties:
\t\tdevice.form_factor = \"headset\"
";
        let parsed = parse_pactl_devices(
            sinks,
            "output",
            "alsa_output.pci-0000_00_1f.3.analog-stereo",
        );
        assert_eq!(parsed.len(), 2);
        // Headset sorted first
        assert_eq!(parsed[0].id, "bluez_output.AA_BB_CC.a2dp-sink");
        assert!(parsed[0].is_headset);
        assert!(!parsed[0].is_default);
        assert_eq!(parsed[0].volume_percent, 80);
        assert!(parsed[0].muted);

        assert_eq!(parsed[1].id, "alsa_output.pci-0000_00_1f.3.analog-stereo");
        assert!(!parsed[1].is_headset);
        assert!(parsed[1].is_default);
        assert_eq!(parsed[1].volume_percent, 65);
        assert!(!parsed[1].muted);

        let sources = "\
Source #1
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo.monitor
\tDescription: Monitor of Built-in Audio
\tMute: no
\tVolume: front-left: 65536 / 100% / 0.00 dB
Source #2
\tName: alsa_input.usb-Blue_Microphones.mono-fallback
\tDescription: Yeti Stereo Microphone
\tMute: yes
\tVolume: mono: 32768 /  50% / -18.06 dB
";
        let parsed_in = parse_pactl_devices(
            sources,
            "input",
            "alsa_input.usb-Blue_Microphones.mono-fallback",
        );
        assert_eq!(parsed_in.len(), 1);
        assert_eq!(
            parsed_in[0].id,
            "alsa_input.usb-Blue_Microphones.mono-fallback"
        );
        assert_eq!(parsed_in[0].name, "Yeti Stereo Microphone");
        assert!(parsed_in[0].is_default);
        assert!(parsed_in[0].muted);
        assert_eq!(parsed_in[0].volume_percent, 50);
    }

    #[test]
    fn parses_pactl_sink_inputs_and_dedups_sessions() {
        let text = "\
Sink Input #10
\tSink: 42
\tMute: no
\tVolume: front-left: 49152 /  75% / -7.50 dB,   front-right: 49152 /  75% / -7.50 dB
\tProperties:
\t\tapplication.name = \"Discord\"
\t\tapplication.process.id = \"1234\"
\t\tapplication.process.binary = \"discord\"
Sink Input #11
\tSink: 42
\tMute: yes
\tVolume: front-left: 65536 / 100% / 0.00 dB
\tProperties:
\t\tapplication.name = \"Discord\"
\t\tapplication.process.id = \"1234\"
\t\tapplication.process.binary = \"discord\"
Sink Input #12
\tSink: 42
\tMute: no
\tVolume: front-left: 32768 /  50% / -18.06 dB
\tProperties:
\t\tapplication.process.id = \"5678\"
\t\tapplication.process.binary = \"cs2\"
\t\tmedia.name = \"Counter-Strike 2\"
";
        let inputs = parse_pactl_sink_inputs(text);
        assert_eq!(inputs.len(), 3);
        assert_eq!(inputs[0].index, 10);
        assert_eq!(inputs[0].pid, 1234);
        assert_eq!(inputs[0].volume, 75);
        assert!(!inputs[0].muted);

        let sessions = sink_inputs_to_app_sessions(&inputs);
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions[0].display_name, "Counter-Strike 2");
        assert_eq!(sessions[0].pid, 5678);
        assert_eq!(sessions[0].volume, 50);
        assert_eq!(sessions[1].display_name, "Discord");
        assert_eq!(sessions[1].pid, 1234);
        assert_eq!(sessions[1].volume, 75);
    }

    #[test]
    fn parses_pactl_mute_and_macos_volume_settings() {
        assert_eq!(parse_pactl_mute_output("Mute: yes\n"), Some(true));
        assert_eq!(parse_pactl_mute_output("Mute: no\n"), Some(false));
        assert_eq!(parse_pactl_mute_output("unknown"), None);

        assert_eq!(
            parse_macos_volume_settings(
                "output volume:65, input volume:80, alert volume:100, output muted:false\n"
            ),
            Some((65, false, 80))
        );
        assert_eq!(
            parse_macos_volume_settings(
                "output volume:0, input volume:missing value, alert volume:100, output muted:true\n"
            ),
            Some((0, true, 0))
        );
        assert_eq!(parse_macos_volume_settings("invalid output"), None);
    }

    #[test]
    fn validates_audio_device_ids_against_flags_and_control_chars() {
        for invalid in [
            "",
            "-s",
            "--server=evil",
            "sink\nname",
            "sink\rname",
            "sink\0name",
            "sink\tname",
        ] {
            assert!(
                !is_valid_audio_device_id(invalid),
                "expected {invalid:?} to be rejected"
            );
            assert!(AudioController::new().set_volume(invalid, 50).is_err());
            assert!(AudioController::new().set_mute(invalid, true).is_err());
            assert!(set_default_audio_output(invalid).is_err());
        }

        for valid in [
            "{0.0.0.00000000}.{12345678-1234-1234-1234-1234567890ab}",
            "alsa_output.pci-0000_00_1f.3.analog-stereo",
            "bluez_output.AA_BB_CC.a2dp-sink",
            "@DEFAULT_SINK@",
            "macos-default-output",
        ] {
            assert!(
                is_valid_audio_device_id(valid),
                "expected {valid:?} to be accepted"
            );
        }
    }
}
