pub mod hyperx;
pub mod logitech;
pub mod mouse_settings;
pub mod razer;
pub mod redragon;
pub mod steelseries;

use crate::traits::RgbColor;
use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NativeRgbDevice {
    pub id: String,
    pub driver_id: String,
    pub brand: String,
    pub model_name: String,
    pub vid_pid: String,
    pub category: String,
    pub supports_modes: Vec<String>,
    pub supports_brightness: bool,
    pub supports_speed: bool,
    #[serde(skip)]
    pub vid: u16,
    #[serde(skip)]
    pub pid: u16,
    #[serde(skip)]
    pub hid_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NativeRgbRequest {
    pub mode: String,
    pub color: RgbColor,
    pub brightness: u8,
    pub speed: u8,
}

pub trait RgbPeripheralDriver: Send + Sync {
    fn id(&self) -> &'static str;
    fn brand(&self) -> &'static str;
    fn detect(&self, api: &HidApi) -> Vec<NativeRgbDevice>;
    fn apply_lighting(
        &self,
        api: &HidApi,
        device: &NativeRgbDevice,
        req: &NativeRgbRequest,
    ) -> Result<(), String>;
}

static DRIVER_HID_API: Mutex<Option<HidApi>> = Mutex::new(None);

pub(crate) fn with_shared_hid_api<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce(&HidApi) -> Result<T, String>,
{
    let mut guard = DRIVER_HID_API.lock().unwrap_or_else(|e| e.into_inner());
    match guard.as_mut() {
        Some(api) => {
            if let Err(e) = api.refresh_devices() {
                log::warn!("HID API refresh_devices failed: {e}");
            }
        }
        None => {
            let api = HidApi::new().map_err(|e| format!("HID API init failed: {e}"))?;
            *guard = Some(api);
        }
    }
    let api = guard.as_ref().expect("DRIVER_HID_API initialized above");
    f(api)
}

pub struct DriverRegistry {
    drivers: Vec<Box<dyn RgbPeripheralDriver>>,
}

impl Default for DriverRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DriverRegistry {
    pub fn new() -> Self {
        Self {
            drivers: vec![
                Box::new(logitech::LogitechLightsyncDriver),
                Box::new(razer::RazerHidDriver),
                Box::new(steelseries::SteelSeriesMouseDriver),
                Box::new(hyperx::HyperXMouseDriver),
                Box::new(redragon::RedragonMouseDriver),
            ],
        }
    }

    pub fn is_known_native_rgb_vid_pid(vid: u16, pid: u16) -> bool {
        logitech::is_supported_vid_pid(vid, pid)
            || razer::is_supported_vid_pid(vid, pid)
            || steelseries::is_supported_vid_pid(vid, pid)
            || hyperx::is_supported_vid_pid(vid, pid)
            || redragon::is_supported_vid_pid(vid, pid)
    }

    pub fn scan_all(&self) -> Vec<NativeRgbDevice> {
        let result = with_shared_hid_api(|api| {
            let mut seen = HashSet::new();
            let mut devices = Vec::new();
            for driver in &self.drivers {
                for dev in driver.detect(api) {
                    if seen.insert(dev.id.clone()) {
                        devices.push(dev);
                    }
                }
            }
            Ok(devices)
        });

        match result {
            Ok(devices) => devices,
            Err(e) => {
                log::warn!("Native RGB driver scan failed: {e}");
                Vec::new()
            }
        }
    }

    pub fn apply(&self, device_id: &str, req: &NativeRgbRequest) -> Result<(), String> {
        with_shared_hid_api(|api| {
            for driver in &self.drivers {
                if let Some(dev) = driver.detect(api).into_iter().find(|d| d.id == device_id) {
                    return driver.apply_lighting(api, &dev, req);
                }
            }
            Err(format!("Native RGB device not found: {device_id}"))
        })
    }

    pub fn sync_all(&self, color: RgbColor, mode: &str) -> Vec<String> {
        let req = NativeRgbRequest {
            mode: mode.to_string(),
            color,
            brightness: 100,
            speed: 3,
        };

        let result = with_shared_hid_api(|api| {
            let mut seen = HashSet::new();
            let mut synced = Vec::new();
            for driver in &self.drivers {
                for dev in driver.detect(api) {
                    if !seen.insert(dev.id.clone()) {
                        continue;
                    }
                    match driver.apply_lighting(api, &dev, &req) {
                        Ok(()) => synced.push(format!("{}: synced", dev.model_name)),
                        Err(e) => {
                            log::warn!("Failed to sync native RGB device {}: {e}", dev.model_name);
                        }
                    }
                }
            }
            Ok(synced)
        });

        match result {
            Ok(synced) => synced,
            Err(e) => {
                log::warn!("Native RGB sync_all failed: {e}");
                Vec::new()
            }
        }
    }
}
