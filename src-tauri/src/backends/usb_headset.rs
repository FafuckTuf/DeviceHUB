//! 2.4 GHz USB HID wireless headset battery telemetry.
//!
//! All VIDs, PIDs, usage pages, report IDs, request payloads, response byte offsets,
//! charging flags, and voltage calibration curves are verified against the reference
//! `Sapd/HeadsetControl` device headers, plus the USB HID Power Device / Battery System
//! specification (`UsagePage 0x0084` / `0x0085`, `Usage 0x0065` BatteryStrength).
//!
//! Safe Rust only: no `unsafe` blocks are required because `hidapi` handles enumeration
//! and I/O directly. Every `read_timeout` is capped at [`HID_READ_TIMEOUT_MS`] (300 ms)
//! so background polling never hangs when a dongle is plugged in while the headset is off.

use crate::backends::battery;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::ffi::CString;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// Maximum blocking read timeout for any headset HID query (milliseconds).
pub const HID_READ_TIMEOUT_MS: i32 = 300;

/// Public battery reading returned by [`read_usb_headset_battery`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbHeadsetBattery {
    pub device_name: String,
    /// Battery percentage (`0..=100`), or `None` when the device is charging and omits a percentage.
    pub percent: Option<u8>,
    pub charging: bool,
    pub vendor_family: &'static str,
}

/// Verified vendor IDs from `Sapd/HeadsetControl`.
pub const VID_STEELSERIES: u16 = 0x1038;
pub const VID_LOGITECH: u16 = 0x046D;
pub const VID_HYPERX_KINGSTON: u16 = 0x0951;
pub const VID_HYPERX_HP: u16 = 0x03F0;
pub const VID_CORSAIR: u16 = 0x1B1C;
pub const VID_RAZER: u16 = 0x1532;

/// USB HID Power Device / Battery System usage pages & BatteryStrength usage.
pub const USAGE_PAGE_POWER_DEVICE: u16 = 0x0084;
pub const USAGE_PAGE_BATTERY_SYSTEM: u16 = 0x0085;
pub const USAGE_BATTERY_STRENGTH: u16 = 0x0065;

/// Parsed result from a pure protocol response parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryParse {
    /// Headset is online and reported a valid percentage (`0..=100`).
    Available { percent: u8, charging: bool },
    /// Headset is powered off, unlinked, or not responding to the dongle.
    Offline,
    /// Protocol reported charging without a numeric percentage (e.g., HyperX Alpha / Flight).
    ChargingUnknownPercent,
    /// Frame was unrelated, too short, or failed header/value validation.
    Invalid,
}

/// Protocol variant descriptor used by VID/PID lookup and HID dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadsetProtocol {
    // SteelSeries (VID 0x1038)
    SteelSeriesArctis1,
    SteelSeriesArctis7,
    SteelSeriesArctis7Plus,
    SteelSeriesArctis9,
    SteelSeriesArctisProWireless,
    SteelSeriesNova5,
    SteelSeriesNova7Discrete,
    SteelSeriesNova7Percent,
    SteelSeriesNovaProWireless,
    // Logitech (VID 0x046D)
    LogitechG533,
    LogitechG535,
    LogitechGPro,
    LogitechG633Family,
    LogitechGProX2Lightspeed,
    LogitechG930,
    LogitechAstroA50,
    // HyperX (VID 0x0951 Kingston & 0x03F0 HP)
    HyperXCloudFlight,
    HyperXCloud2WirelessKingston,
    HyperXCloud2WirelessHp,
    HyperXCloudAlphaWireless,
    // Corsair (VID 0x1B1C)
    CorsairVoid,
    CorsairVirtuosoXt,
    // Razer (VID 0x1532)
    RazerBlackSharkV2ProPs,
}

/// Exact collection matching criteria from `hc_specs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadsetSpec {
    pub vid: u16,
    pub pid: u16,
    pub name: &'static str,
    pub vendor_family: &'static str,
    pub protocol: HeadsetProtocol,
    pub usage_page: Option<u16>,
    pub usage: Option<u16>,
    pub interface_number: Option<i32>,
}

/// Verified VID/PID registry built directly from `Sapd/HeadsetControl` headers.
///
/// Note: `HyperX Cloud 3` (`0x03F0:0x089D`, `0x03F0:0x03CC`) is wired-only and exposes no
/// battery capability in `hyperx_cloud_3.hpp`, so it is intentionally omitted.
pub const SUPPORTED_HEADSETS: &[HeadsetSpec] = &[
    // --- SteelSeries Arctis 1 / 7X / 7P Wireless (`steelseries_arctis_1.hpp`) ---
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12B3,
        name: "SteelSeries Arctis 1 Wireless",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis1,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12B6,
        name: "SteelSeries Arctis 1 Wireless Xbox",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis1,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12D7,
        name: "SteelSeries Arctis 7X Wireless",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis1,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12D5,
        name: "SteelSeries Arctis 7P Wireless",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis1,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(3),
    },
    // --- SteelSeries Arctis 7 / Pro (`steelseries_arctis_7.hpp`) ---
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x1260,
        name: "SteelSeries Arctis 7",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis7,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(5),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12AD,
        name: "SteelSeries Arctis 7 2019",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis7,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(5),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x1252,
        name: "SteelSeries Arctis Pro 2019",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis7,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(5),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x1280,
        name: "SteelSeries Arctis Pro GameDAC",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis7,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(5),
    },
    // --- SteelSeries Arctis 7+ (`steelseries_arctis_7_plus.hpp`) ---
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x220E,
        name: "SteelSeries Arctis 7+",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis7Plus,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2212,
        name: "SteelSeries Arctis 7+ PS5",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis7Plus,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2216,
        name: "SteelSeries Arctis 7+ Xbox",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis7Plus,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2236,
        name: "SteelSeries Arctis 7+ Destiny",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis7Plus,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    // --- SteelSeries Arctis 9 (`steelseries_arctis_9.hpp`) ---
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12C2,
        name: "SteelSeries Arctis 9",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis9,
        usage_page: None,
        usage: None,
        interface_number: Some(0),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12C4,
        name: "SteelSeries Arctis 9",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctis9,
        usage_page: None,
        usage: None,
        interface_number: Some(0),
    },
    // --- SteelSeries Arctis Pro Wireless (`steelseries_arctis_pro_wireless.hpp`) ---
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x1290,
        name: "SteelSeries Arctis Pro Wireless",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesArctisProWireless,
        usage_page: None,
        usage: None,
        interface_number: Some(0),
    },
    // --- SteelSeries Arctis Nova 5 / 5X (`steelseries_arctis_nova_5.hpp`) ---
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2232,
        name: "SteelSeries Arctis Nova 5",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova5,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2253,
        name: "SteelSeries Arctis Nova 5X",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova5,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    // --- SteelSeries Arctis Nova 7 / 7X / 7P (`steelseries_arctis_nova_7.hpp`, `_7p.hpp`) ---
    // Discrete battery (0..=4 -> 0..=100)
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2202,
        name: "SteelSeries Arctis Nova 7",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Discrete,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2206,
        name: "SteelSeries Arctis Nova 7X",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Discrete,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x220A,
        name: "SteelSeries Arctis Nova 7P",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Discrete,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x223A,
        name: "SteelSeries Arctis Nova 7 Diablo IV",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Discrete,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x227A,
        name: "SteelSeries Arctis Nova 7 WoW Edition",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Discrete,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x22A4,
        name: "SteelSeries Arctis Nova 7X",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Discrete,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    // Direct percentage battery (0..=100)
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x22A1,
        name: "SteelSeries Arctis Nova 7",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x227E,
        name: "SteelSeries Arctis Nova 7 Gen 2",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2258,
        name: "SteelSeries Arctis Nova 7X v2",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x229E,
        name: "SteelSeries Arctis Nova 7X v2",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x22AD,
        name: "SteelSeries Arctis Nova 7X v2",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x22A9,
        name: "SteelSeries Arctis Nova 7 Diablo IV",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x22A5,
        name: "SteelSeries Arctis Nova 7X",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x22A7,
        name: "SteelSeries Arctis Nova 7P V2",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x2298,
        name: "SteelSeries Arctis Nova 7P V2",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNova7Percent,
        usage_page: Some(0xFFC0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    // --- SteelSeries Arctis Nova Pro Wireless (`steelseries_arctis_nova_pro_wireless.hpp`) ---
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12E0,
        name: "SteelSeries Arctis Nova Pro Wireless",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNovaProWireless,
        usage_page: None,
        usage: None,
        interface_number: Some(4),
    },
    HeadsetSpec {
        vid: VID_STEELSERIES,
        pid: 0x12E5,
        name: "SteelSeries Arctis Nova Pro Wireless X",
        vendor_family: "SteelSeries",
        protocol: HeadsetProtocol::SteelSeriesNovaProWireless,
        usage_page: None,
        usage: None,
        interface_number: Some(4),
    },
    // --- Logitech G Wireless (`logitech_*.hpp`) ---
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0A66,
        name: "Logitech G533",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG533,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0AC4,
        name: "Logitech G535",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG535,
        usage_page: Some(0x000C),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0AA7,
        name: "Logitech G PRO",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechGPro,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0AAA,
        name: "Logitech G PRO X",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechGPro,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0ABA,
        name: "Logitech G PRO X",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechGPro,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0AFB,
        name: "Logitech G PRO X2",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechGPro,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0AFC,
        name: "Logitech G PRO X2",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechGPro,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0A5C,
        name: "Logitech G633",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG633Family,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0A89,
        name: "Logitech G635",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG633Family,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0A5B,
        name: "Logitech G933",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG633Family,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0A87,
        name: "Logitech G935",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG633Family,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0AB5,
        name: "Logitech G733",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG633Family,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0AFE,
        name: "Logitech G733",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG633Family,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0B1F,
        name: "Logitech G733",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG633Family,
        usage_page: Some(0xFF43),
        usage: Some(0x0202),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0AF7,
        name: "Logitech G PRO X 2 LIGHTSPEED",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechGProX2Lightspeed,
        usage_page: Some(0xFFA0),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0A1F,
        name: "Logitech G930",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechG930,
        usage_page: Some(0xFF00),
        usage: Some(0x0001),
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_LOGITECH,
        pid: 0x0B1C,
        name: "Logitech ASTRO A50 Gen 5",
        vendor_family: "Logitech",
        protocol: HeadsetProtocol::LogitechAstroA50,
        usage_page: Some(0xFF32),
        usage: Some(0x0074),
        interface_number: Some(8),
    },
    // --- HyperX Wireless (`hyperx_*.hpp`) ---
    HeadsetSpec {
        vid: VID_HYPERX_KINGSTON,
        pid: 0x16C4,
        name: "HyperX Cloud Flight Wireless",
        vendor_family: "HyperX",
        protocol: HeadsetProtocol::HyperXCloudFlight,
        usage_page: None,
        usage: None,
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_HYPERX_KINGSTON,
        pid: 0x1723,
        name: "HyperX Cloud Flight Wireless",
        vendor_family: "HyperX",
        protocol: HeadsetProtocol::HyperXCloudFlight,
        usage_page: None,
        usage: None,
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_HYPERX_KINGSTON,
        pid: 0x1718,
        name: "HyperX Cloud II Wireless (Kingston)",
        vendor_family: "HyperX",
        protocol: HeadsetProtocol::HyperXCloud2WirelessKingston,
        usage_page: None,
        usage: None,
        interface_number: None,
    },
    HeadsetSpec {
        vid: VID_HYPERX_HP,
        pid: 0x0696,
        name: "HyperX Cloud II Wireless",
        vendor_family: "HyperX",
        protocol: HeadsetProtocol::HyperXCloud2WirelessHp,
        usage_page: Some(0xFF90),
        usage: Some(0x0303),
        interface_number: Some(0),
    },
    HeadsetSpec {
        vid: VID_HYPERX_HP,
        pid: 0x018B,
        name: "HyperX Cloud II Wireless",
        vendor_family: "HyperX",
        protocol: HeadsetProtocol::HyperXCloud2WirelessHp,
        usage_page: Some(0xFF90),
        usage: Some(0x0303),
        interface_number: Some(0),
    },
    HeadsetSpec {
        vid: VID_HYPERX_HP,
        pid: 0x098D,
        name: "HyperX Cloud Alpha Wireless",
        vendor_family: "HyperX",
        protocol: HeadsetProtocol::HyperXCloudAlphaWireless,
        usage_page: None,
        usage: None,
        interface_number: None,
    },
    // --- Corsair Void / HS70 (`corsair_void_rich.hpp`) ---
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x1B1C,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x1B27,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A14,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A16,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A17,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A1D,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A1A,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x1B2A,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x1B23,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x1B29,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A55,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A51,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A52,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A38,
        name: "Corsair HS70 Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A4F,
        name: "Corsair HS70 Pro Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A2B,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A75,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A56,
        name: "Corsair Void Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVoid,
        usage_page: Some(0xFFC5),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    // --- Corsair Virtuoso XT / SE (`corsair_virtuoso_xt.hpp`) ---
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A64,
        name: "Corsair Virtuoso XT Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVirtuosoXt,
        usage_page: Some(0xFF42),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A62,
        name: "Corsair Virtuoso XT Wired",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVirtuosoXt,
        usage_page: Some(0xFF42),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A3E,
        name: "Corsair Virtuoso SE Wireless",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVirtuosoXt,
        usage_page: Some(0xFF42),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    HeadsetSpec {
        vid: VID_CORSAIR,
        pid: 0x0A3D,
        name: "Corsair Virtuoso SE Wired",
        vendor_family: "Corsair",
        protocol: HeadsetProtocol::CorsairVirtuosoXt,
        usage_page: Some(0xFF42),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
    // --- Razer BlackShark V2 Pro (PlayStation) (`razer_blackshark_v2_pro_ps.hpp`) ---
    HeadsetSpec {
        vid: VID_RAZER,
        pid: 0x1014,
        name: "Razer BlackShark V2 Pro (PlayStation)",
        vendor_family: "Razer",
        protocol: HeadsetProtocol::RazerBlackSharkV2ProPs,
        usage_page: Some(0xFF00),
        usage: Some(0x0001),
        interface_number: Some(3),
    },
];

/// Looks up a verified headset specification by USB VID/PID.
pub fn lookup_headset(vid: u16, pid: u16) -> Option<&'static HeadsetSpec> {
    SUPPORTED_HEADSETS
        .iter()
        .find(|spec| spec.vid == vid && spec.pid == pid)
}

// ============================================================================
// Shared pure math & mapping helpers (matching `device_utils.hpp`)
// ============================================================================

/// Linear integer range mapping matching `headsetcontrol::map` in `device_utils.hpp`.
pub fn map_range(value: i64, in_min: i64, in_max: i64, out_min: i64, out_max: i64) -> i64 {
    if in_max == in_min {
        return out_min;
    }
    let clamped = value.clamp(in_min, in_max);
    let in_range = in_max - in_min;
    let out_range = out_max - out_min;
    out_min + ((clamped - in_min) * out_range) / in_range
}

/// Voltage-to-percent calibration point sorted ascending by `voltage_mv`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalibrationPoint {
    pub percent: u8,
    pub voltage_mv: u16,
}

/// Piecewise linear voltage-to-percent curve matching `headsetcontrol::voltageToPercent`.
pub fn voltage_to_percent(voltage_mv: u16, points: &[CalibrationPoint]) -> u8 {
    let Some(first) = points.first() else {
        return 0;
    };
    let Some(last) = points.last() else {
        return 0;
    };
    if voltage_mv <= first.voltage_mv {
        return first.percent;
    }
    if voltage_mv >= last.voltage_mv {
        return last.percent;
    }
    for window in points.windows(2) {
        let p0 = window[0];
        let p1 = window[1];
        if voltage_mv <= p1.voltage_mv {
            return map_range(
                i64::from(voltage_mv),
                i64::from(p0.voltage_mv),
                i64::from(p1.voltage_mv),
                i64::from(p0.percent),
                i64::from(p1.percent),
            )
            .clamp(0, 100) as u8;
        }
    }
    last.percent
}

/// Exact calibration points from `protocols_logitech_calibrations.hpp` (stored ascending).
pub const CAL_LOGITECH_G533: &[CalibrationPoint] = &[
    CalibrationPoint {
        percent: 0,
        voltage_mv: 3330,
    },
    CalibrationPoint {
        percent: 5,
        voltage_mv: 3680,
    },
    CalibrationPoint {
        percent: 20,
        voltage_mv: 3750,
    },
    CalibrationPoint {
        percent: 30,
        voltage_mv: 3790,
    },
    CalibrationPoint {
        percent: 50,
        voltage_mv: 3850,
    },
    CalibrationPoint {
        percent: 100,
        voltage_mv: 4200,
    },
];

pub const CAL_LOGITECH_G535: &[CalibrationPoint] = &[
    CalibrationPoint {
        percent: 0,
        voltage_mv: 3310,
    },
    CalibrationPoint {
        percent: 5,
        voltage_mv: 3664,
    },
    CalibrationPoint {
        percent: 20,
        voltage_mv: 3730,
    },
    CalibrationPoint {
        percent: 30,
        voltage_mv: 3766,
    },
    CalibrationPoint {
        percent: 50,
        voltage_mv: 3817,
    },
    CalibrationPoint {
        percent: 100,
        voltage_mv: 4175,
    },
];

pub const CAL_LOGITECH_GPRO: &[CalibrationPoint] = &[
    CalibrationPoint {
        percent: 0,
        voltage_mv: 3320,
    },
    CalibrationPoint {
        percent: 5,
        voltage_mv: 3670,
    },
    CalibrationPoint {
        percent: 20,
        voltage_mv: 3740,
    },
    CalibrationPoint {
        percent: 30,
        voltage_mv: 3780,
    },
    CalibrationPoint {
        percent: 50,
        voltage_mv: 3830,
    },
    CalibrationPoint {
        percent: 100,
        voltage_mv: 4150,
    },
];

pub const CAL_LOGITECH_G633: &[CalibrationPoint] = &[
    CalibrationPoint {
        percent: 0,
        voltage_mv: 3150,
    },
    CalibrationPoint {
        percent: 5,
        voltage_mv: 3300,
    },
    CalibrationPoint {
        percent: 10,
        voltage_mv: 3500,
    },
    CalibrationPoint {
        percent: 20,
        voltage_mv: 3650,
    },
    CalibrationPoint {
        percent: 40,
        voltage_mv: 3750,
    },
    CalibrationPoint {
        percent: 60,
        voltage_mv: 3850,
    },
    CalibrationPoint {
        percent: 80,
        voltage_mv: 3950,
    },
    CalibrationPoint {
        percent: 100,
        voltage_mv: 4100,
    },
];

/// Exact firmware battery table from `razer_blackshark_v2_pro_ps.hpp`.
pub const CAL_RAZER_BLACKSHARK_V2_PRO_PS: &[CalibrationPoint] = &[
    CalibrationPoint {
        percent: 0,
        voltage_mv: 3304,
    },
    CalibrationPoint {
        percent: 10,
        voltage_mv: 3683,
    },
    CalibrationPoint {
        percent: 20,
        voltage_mv: 3734,
    },
    CalibrationPoint {
        percent: 30,
        voltage_mv: 3766,
    },
    CalibrationPoint {
        percent: 40,
        voltage_mv: 3782,
    },
    CalibrationPoint {
        percent: 50,
        voltage_mv: 3809,
    },
    CalibrationPoint {
        percent: 60,
        voltage_mv: 3869,
    },
    CalibrationPoint {
        percent: 70,
        voltage_mv: 3929,
    },
    CalibrationPoint {
        percent: 80,
        voltage_mv: 3982,
    },
    CalibrationPoint {
        percent: 90,
        voltage_mv: 4074,
    },
    CalibrationPoint {
        percent: 100,
        voltage_mv: 4150,
    },
];

/// Exact polynomial curve from `hyperx_cloud_flight.hpp`.
pub fn hyperx_cloud_flight_voltage_to_percent(voltage_mv: u16) -> u8 {
    if voltage_mv <= 3648 {
        return (0.00125_f32 * f32::from(voltage_mv))
            .round()
            .clamp(0.0, 100.0) as u8;
    }
    if voltage_mv > 3975 {
        return 100;
    }
    let v = f64::from(voltage_mv);
    let pct = 0.000_000_025_475_05 * v.powi(4) - 0.000_390_029_9 * v.powi(3)
        + 2.238_321 * v.powi(2)
        - 5_706.256 * v
        + 5_452_299.0;
    pct.round().clamp(0.0, 100.0) as u8
}

// ============================================================================
// Pure request builders & response parsers
// ============================================================================

// --- SteelSeries ---

pub const STEELSERIES_LEGACY_PACKET_SIZE: usize = 31;
pub const STEELSERIES_NOVA_PACKET_SIZE: usize = 64;

pub fn build_steelseries_nova_status_request() -> [u8; STEELSERIES_NOVA_PACKET_SIZE] {
    let mut pkt = [0u8; STEELSERIES_NOVA_PACKET_SIZE];
    pkt[0] = 0x00;
    pkt[1] = 0xB0;
    pkt
}

pub fn build_steelseries_arctis_pro_status_request() -> [u8; STEELSERIES_LEGACY_PACKET_SIZE] {
    let mut pkt = [0u8; STEELSERIES_LEGACY_PACKET_SIZE];
    pkt[0] = 0x41;
    pkt[1] = 0xAA;
    pkt
}

pub fn build_steelseries_arctis_pro_battery_request() -> [u8; STEELSERIES_LEGACY_PACKET_SIZE] {
    let mut pkt = [0u8; STEELSERIES_LEGACY_PACKET_SIZE];
    pkt[0] = 0x40;
    pkt[1] = 0xAA;
    pkt
}

pub fn build_steelseries_nova_pro_battery_request() -> [u8; STEELSERIES_LEGACY_PACKET_SIZE] {
    let mut pkt = [0u8; STEELSERIES_LEGACY_PACKET_SIZE];
    pkt[0] = 0x06;
    pkt[1] = 0xB0;
    pkt
}

pub fn parse_steelseries_arctis_1(resp: &[u8]) -> BatteryParse {
    if resp.len() < 4 {
        return BatteryParse::Invalid;
    }
    if resp[2] == 0x01 {
        return BatteryParse::Offline;
    }
    BatteryParse::Available {
        percent: resp[3].min(100),
        charging: false,
    }
}

pub fn parse_steelseries_arctis_7(resp: &[u8]) -> BatteryParse {
    if resp.len() < 3 {
        return BatteryParse::Invalid;
    }
    BatteryParse::Available {
        percent: resp[2].min(100),
        charging: false,
    }
}

pub fn parse_steelseries_arctis_7_plus(resp: &[u8]) -> BatteryParse {
    if resp.len() < 4 {
        return BatteryParse::Invalid;
    }
    if resp[1] == 0x01 {
        return BatteryParse::Offline;
    }
    let charging = resp[3] == 0x01;
    let percent = map_range(i64::from(resp[2]), 0, 4, 0, 100).clamp(0, 100) as u8;
    BatteryParse::Available { percent, charging }
}

pub fn parse_steelseries_arctis_9(resp: &[u8]) -> BatteryParse {
    if resp.len() < 5 {
        return BatteryParse::Invalid;
    }
    let charging = resp[4] == 0x01;
    let percent = map_range(i64::from(resp[3]), 0x64, 0x9A, 0, 100).clamp(0, 100) as u8;
    BatteryParse::Available { percent, charging }
}

pub fn parse_steelseries_arctis_pro_wireless(
    status_resp: &[u8],
    battery_resp: &[u8],
) -> BatteryParse {
    if status_resp.is_empty() {
        return BatteryParse::Invalid;
    }
    if status_resp[0] == 0x02 {
        return BatteryParse::Offline;
    }
    if battery_resp.is_empty() {
        return BatteryParse::Invalid;
    }
    let percent = map_range(i64::from(battery_resp[0]), 0, 4, 0, 100).clamp(0, 100) as u8;
    BatteryParse::Available {
        percent,
        charging: false,
    }
}

pub fn parse_steelseries_nova_5(resp: &[u8]) -> BatteryParse {
    if resp.len() < 16 {
        return BatteryParse::Invalid;
    }
    if resp[1] == 0x02 {
        return BatteryParse::Offline;
    }
    let charging = resp[4] == 0x01;
    let percent = resp[3].min(100);
    BatteryParse::Available { percent, charging }
}

pub fn parse_steelseries_nova_7(resp: &[u8], discrete: bool) -> BatteryParse {
    if resp.len() < 4 {
        return BatteryParse::Invalid;
    }
    if resp[3] == 0x00 {
        return BatteryParse::Offline;
    }
    let charging = resp[3] == 0x01 || resp[3] == 0x02;
    let percent = if discrete {
        map_range(i64::from(resp[2]), 0, 4, 0, 100).clamp(0, 100) as u8
    } else {
        resp[2].min(100)
    };
    BatteryParse::Available { percent, charging }
}

pub fn parse_steelseries_nova_pro_wireless(resp: &[u8]) -> BatteryParse {
    if resp.len() < 16 {
        return BatteryParse::Invalid;
    }
    if resp[15] == 0x01 {
        return BatteryParse::Offline;
    }
    let charging = resp[15] == 0x02;
    let percent = map_range(i64::from(resp[6]), 0, 8, 0, 100).clamp(0, 100) as u8;
    BatteryParse::Available { percent, charging }
}

// --- Logitech ---

pub const HIDPP_LONG_MESSAGE: u8 = 0x11;
pub const HIDPP_DEVICE_RECEIVER: u8 = 0xFF;
pub const HIDPP_LONG_MESSAGE_LENGTH: usize = 20;

pub fn build_logitech_hidpp_request(cmd: [u8; 2]) -> [u8; HIDPP_LONG_MESSAGE_LENGTH] {
    let mut pkt = [0u8; HIDPP_LONG_MESSAGE_LENGTH];
    pkt[0] = HIDPP_LONG_MESSAGE;
    pkt[1] = HIDPP_DEVICE_RECEIVER;
    pkt[2] = cmd[0];
    pkt[3] = cmd[1];
    pkt
}

pub fn parse_logitech_hidpp_battery(resp: &[u8], calibration: &[CalibrationPoint]) -> BatteryParse {
    if resp.len() < 7 {
        return BatteryParse::Invalid;
    }
    if resp[2] == 0xFF {
        return BatteryParse::Offline;
    }
    let Some(min_point) = calibration.first() else {
        return BatteryParse::Invalid;
    };
    let voltage_mv = u16::from_be_bytes([resp[4], resp[5]]);
    if voltage_mv < min_point.voltage_mv {
        return BatteryParse::Offline;
    }
    let charging = resp[6] == 0x03;
    let percent = voltage_to_percent(voltage_mv, calibration);
    BatteryParse::Available { percent, charging }
}

pub const LOGITECH_GPRO_X2_PACKET_SIZE: usize = 64;
pub const LOGITECH_GPRO_X2_PREFIX: u8 = 0x51;

pub fn build_logitech_gpro_x2_legacy_request() -> [u8; LOGITECH_GPRO_X2_PACKET_SIZE] {
    let mut req = [0u8; LOGITECH_GPRO_X2_PACKET_SIZE];
    req[0] = LOGITECH_GPRO_X2_PREFIX;
    req[1] = 0x08;
    req[3] = 0x03;
    req[4] = 0x1A;
    req[6] = 0x03;
    req[8] = 0x04;
    req[9] = 0x0A;
    req
}

pub fn parse_logitech_gpro_x2_legacy_response(resp: &[u8]) -> BatteryParse {
    if resp.len() >= 7 && resp[0] == LOGITECH_GPRO_X2_PREFIX && resp[1] == 0x05 && resp[6] == 0x00 {
        return BatteryParse::Offline;
    }
    if resp.len() < 13 || resp[0] != LOGITECH_GPRO_X2_PREFIX || resp[1] != 0x0B || resp[8] != 0x04 {
        return BatteryParse::Invalid;
    }
    let percent = resp[10];
    if percent > 100 {
        return BatteryParse::Invalid;
    }
    let charging = resp[12] == 0x02;
    BatteryParse::Available { percent, charging }
}

pub fn build_logitech_g930_feature_request() -> [u8; 64] {
    let mut buf = [0u8; 64];
    buf[0] = 0xFF;
    buf[1] = 0x09;
    buf[2] = 0x00;
    buf[3] = 0xFD;
    buf[4] = 0xF4;
    buf[5] = 0x10;
    buf[6] = 0x05;
    buf[7] = 0xB1;
    buf[8] = 0xBF;
    buf[9] = 0xA0;
    buf[10] = 0x04;
    buf
}

pub fn parse_logitech_g930_battery(resp: &[u8]) -> BatteryParse {
    if resp.len() < 14 {
        return BatteryParse::Invalid;
    }
    let raw = resp[13];
    if raw == 0 {
        return BatteryParse::Offline;
    }
    let percent = map_range(i64::from(raw), 44, 91, 0, 100).clamp(0, 100) as u8;
    BatteryParse::Available {
        percent,
        charging: false,
    }
}

pub const ASTRO_A50_REPORT_ID: u8 = 0x02;
pub const ASTRO_A50_MARKER: u8 = 0x0C;
pub const ASTRO_A50_CMD_BATTERY: u8 = 0x06;
pub const ASTRO_A50_HEADER_LEN: u8 = 3;

pub fn build_logitech_astro_a50_battery_request() -> [u8; 64] {
    let mut frame = [0u8; 64];
    frame[0] = ASTRO_A50_REPORT_ID;
    frame[1] = ASTRO_A50_MARKER;
    frame[2] = ASTRO_A50_HEADER_LEN;
    frame[3] = 0x00;
    frame[4] = ASTRO_A50_CMD_BATTERY;
    frame[5] = 0x0C;
    frame
}

pub fn parse_logitech_astro_a50_battery(resp: &[u8]) -> BatteryParse {
    if resp.len() < 9
        || resp[0] != ASTRO_A50_REPORT_ID
        || resp[1] != ASTRO_A50_MARKER
        || resp[4] != ASTRO_A50_CMD_BATTERY
        || resp[2] <= ASTRO_A50_HEADER_LEN
    {
        return BatteryParse::Invalid;
    }
    let percent = resp[6];
    if percent > 100 {
        return BatteryParse::Invalid;
    }
    let charging = resp[8] != 0;
    BatteryParse::Available { percent, charging }
}

// --- HyperX ---

pub const HYPERX_FLIGHT_CHARGING_THRESHOLD_MV: u16 = 0x100B;

pub fn build_hyperx_cloud_flight_request() -> [u8; 20] {
    let mut req = [0u8; 20];
    req[0] = 0x21;
    req[1] = 0xFF;
    req[2] = 0x05;
    req
}

pub fn parse_hyperx_cloud_flight(resp: &[u8]) -> BatteryParse {
    if resp.len() != 0x0F && resp.len() != 0x14 {
        return BatteryParse::Invalid;
    }
    let voltage_mv = u16::from_be_bytes([resp[3], resp[4]]);
    if voltage_mv == 0 {
        return BatteryParse::Offline;
    }
    if voltage_mv > HYPERX_FLIGHT_CHARGING_THRESHOLD_MV {
        return BatteryParse::ChargingUnknownPercent;
    }
    BatteryParse::Available {
        percent: hyperx_cloud_flight_voltage_to_percent(voltage_mv),
        charging: false,
    }
}

pub fn build_hyperx_cloud2_hp_request(command: u8) -> [u8; 52] {
    let mut req = [0u8; 52];
    req[0] = 0x06;
    req[1] = 0xFF;
    req[2] = 0xBB;
    req[3] = command;
    req
}

pub fn parse_hyperx_cloud2_hp(level_resp: &[u8], charging_resp: &[u8]) -> BatteryParse {
    if level_resp.len() != 20
        || level_resp[0] != 0x06
        || level_resp[1] != 0xFF
        || level_resp[2] != 0xBB
        || level_resp[3] != 0x02
    {
        return BatteryParse::Invalid;
    }
    if charging_resp.len() != 20
        || charging_resp[0] != 0x06
        || charging_resp[1] != 0xFF
        || charging_resp[2] != 0xBB
        || charging_resp[3] != 0x03
    {
        return BatteryParse::Invalid;
    }
    let percent = level_resp[7];
    if percent > 100 {
        return BatteryParse::Invalid;
    }
    let charging = charging_resp[4] == 1;
    BatteryParse::Available { percent, charging }
}

pub fn build_hyperx_cloud2_kingston_request(command: u8) -> [u8; 62] {
    let mut req = [0u8; 62];
    req[0] = 0x06;
    req[2] = 0x02;
    req[4] = 0x9A;
    req[7] = 0x68;
    req[8] = 0x4A;
    req[9] = 0x8E;
    req[10] = 0x0A;
    req[14] = 0xBB;
    req[15] = command;
    req
}

pub fn parse_hyperx_cloud2_kingston(level_resp: &[u8], charging_resp: &[u8]) -> BatteryParse {
    if level_resp.len() < 8
        || level_resp[0] != 0x0B
        || level_resp[2] != 0xBB
        || level_resp[3] != 0x02
    {
        return BatteryParse::Invalid;
    }
    if charging_resp.len() < 5
        || charging_resp[0] != 0x0B
        || charging_resp[2] != 0xBB
        || charging_resp[3] != 0x03
    {
        return BatteryParse::Invalid;
    }
    let percent = level_resp[7];
    if percent > 100 {
        return BatteryParse::Invalid;
    }
    let charging = charging_resp[4] == 1;
    BatteryParse::Available { percent, charging }
}

pub fn build_hyperx_cloud_alpha_request(cmd: u8) -> [u8; 31] {
    let mut req = [0u8; 31];
    req[0] = 0x21;
    req[1] = 0xBB;
    req[2] = cmd;
    req
}

pub fn parse_hyperx_cloud_alpha(
    conn_resp: &[u8],
    charge_resp: &[u8],
    level_resp: Option<&[u8]>,
) -> BatteryParse {
    if conn_resp.len() < 4 || charge_resp.len() < 4 {
        return BatteryParse::Invalid;
    }
    if conn_resp[3] == 0x01 {
        return BatteryParse::Offline;
    }
    if charge_resp[3] == 0x01 {
        return BatteryParse::ChargingUnknownPercent;
    }
    let Some(level) = level_resp else {
        return BatteryParse::Invalid;
    };
    if level.len() < 4 || level[3] > 100 {
        return BatteryParse::Invalid;
    }
    BatteryParse::Available {
        percent: level[3],
        charging: false,
    }
}

// --- Corsair ---

pub fn build_corsair_void_battery_request() -> [u8; 2] {
    [0xC9, 0x64]
}

pub fn parse_corsair_void_battery(resp: &[u8]) -> BatteryParse {
    if resp.len() < 5 || resp[0] != 0x64 {
        return BatteryParse::Invalid;
    }
    let status = resp[4];
    if status == 0 {
        return BatteryParse::Offline;
    }
    let charging = match status {
        1 | 2 => false,
        4 | 5 => true,
        _ => return BatteryParse::Invalid,
    };
    // Clear bit 7 (boom microphone-up flag) to extract battery percentage.
    let percent = resp[2] & !0x80;
    if percent > 100 {
        return BatteryParse::Invalid;
    }
    BatteryParse::Available { percent, charging }
}

pub const CORSAIR_BRAGI_REPORT_OUT: u8 = 0x02;
pub const CORSAIR_BRAGI_REPORT_IN: u8 = 0x01;
pub const CORSAIR_BRAGI_TARGET_HEADSET: u8 = 0x09;
pub const CORSAIR_BRAGI_TARGET_SELF: u8 = 0x08;
pub const CORSAIR_BRAGI_GET: u8 = 0x02;
pub const CORSAIR_BRAGI_PROP_BATTERY_LEVEL: u8 = 0x0F;
pub const CORSAIR_BRAGI_PROP_BATTERY_STATUS: u8 = 0x10;

pub fn build_corsair_bragi_get_request(target: u8, property: u8) -> [u8; 64] {
    let mut req = [0u8; 64];
    req[0] = CORSAIR_BRAGI_REPORT_OUT;
    req[1] = target;
    req[2] = CORSAIR_BRAGI_GET;
    req[3] = property;
    req
}

pub fn parse_corsair_bragi_u32_reply(resp: &[u8], target: u8) -> Option<u32> {
    let expected_source = if target == CORSAIR_BRAGI_TARGET_SELF {
        0x00
    } else {
        0x01
    };
    if resp.len() < 8
        || resp[0] != CORSAIR_BRAGI_REPORT_IN
        || resp[1] != expected_source
        || resp[2] != CORSAIR_BRAGI_GET
    {
        return None;
    }
    if resp[3] != 0x00 {
        return None;
    }
    Some(u32::from_le_bytes([resp[4], resp[5], resp[6], resp[7]]))
}

pub fn parse_corsair_virtuoso_battery(
    raw_level_tenths: u32,
    charge_state: Option<u32>,
) -> BatteryParse {
    if raw_level_tenths > 1000 {
        return BatteryParse::Invalid;
    }
    BatteryParse::Available {
        percent: (raw_level_tenths / 10) as u8,
        charging: charge_state == Some(1),
    }
}

// --- Razer BlackShark V2 Pro (PlayStation) ---

pub const RAZER_REPORT_SIZE: usize = 64;
pub const RAZER_REPORT_ID: u8 = 0x02;
pub const RAZER_FRAME_OUT: u8 = 0x80;
pub const RAZER_ACK_OK: u8 = 0x4F;
pub const RAZER_PAYLOAD_OFFSET: usize = 5;
const RAZER_MAX_PAYLOAD: usize = RAZER_REPORT_SIZE - RAZER_PAYLOAD_OFFSET;
pub const RAZER_REPLY_TYPE: usize = 12;
pub const RAZER_REPLY_SEQUENCE: usize = 13;
pub const RAZER_REPLY_STATUS: usize = 14;
pub const RAZER_TYPE_OTA: u8 = 0x06;
pub const RAZER_TYPE_LINK: u8 = 0x0E;
pub const RAZER_LINK_STATUS: u8 = 0xE6;
pub const RAZER_GET_MODE: u8 = 0xE0;
pub const RAZER_SET_MODE: u8 = 0xE1;
pub const RAZER_MODE_LOCAL: u8 = 0x00;
pub const RAZER_MODE_REMOTE: u8 = 0x01;
pub const RAZER_LINK_HEADSET: u8 = 0x08;
pub const RAZER_GET_BATTERY: u8 = 0x31;
pub const RAZER_FRAME_CUSTOM: u8 = 0x08;
pub const RAZER_CUSTOM_REPLY: u8 = 0x01;
pub const RAZER_CUSTOM_NOTIFY: u8 = 0x02;
pub const RAZER_IND_BATTERY: u8 = 0x21;
pub const RAZER_IND_CHARGING: u8 = 0x2A;
pub const RAZER_CHARGE_CHARGING: u8 = 0x01;

/// CRC16-CCITT (poly `0x1021`, init `0`, no reflection) from `razer_blackshark_v2_pro_ps.hpp`.
pub fn razer_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Wraps a Razer Airoha payload into a 64-byte CRC-protected output report.
pub fn build_razer_frame(payload: &[u8]) -> [u8; RAZER_REPORT_SIZE] {
    assert!(
        payload.len() <= RAZER_MAX_PAYLOAD,
        "Razer payload length {} exceeds max {RAZER_MAX_PAYLOAD}",
        payload.len()
    );
    let mut frame = [0u8; RAZER_REPORT_SIZE];
    frame[0] = RAZER_REPORT_ID;
    frame[1] = RAZER_FRAME_OUT;
    frame[2] = payload.len() as u8;
    frame[RAZER_PAYLOAD_OFFSET..RAZER_PAYLOAD_OFFSET + payload.len()].copy_from_slice(payload);
    let crc = razer_crc16(&frame);
    frame[3] = (crc & 0xFF) as u8;
    frame[4] = (crc >> 8) as u8;
    frame
}

pub fn build_razer_command_frame(cmd_type: u8, seq: u8, body: &[u8]) -> [u8; RAZER_REPORT_SIZE] {
    let mut payload = Vec::with_capacity(6 + body.len());
    payload.push(0x50); // 'P'
    payload.push(0x41); // 'A'
    payload.push(cmd_type);
    payload.push(seq);
    payload.push((body.len() & 0xFF) as u8);
    if cmd_type == RAZER_TYPE_OTA {
        payload.push((body.len() >> 8) as u8);
    }
    payload.extend_from_slice(body);
    build_razer_frame(&payload)
}

pub fn parse_razer_voltage_reply(data: &[u8]) -> Option<u16> {
    if data.len() < 3 || data[0] != 0 {
        return None;
    }
    let mv = u16::from_le_bytes([data[1], data[2]]);
    if (2500..=4500).contains(&mv) {
        Some(mv)
    } else {
        None
    }
}

pub fn parse_razer_battery(
    voltage_mv: u16,
    custom_percent: Option<u8>,
    charging: bool,
) -> BatteryParse {
    if !(2500..=4500).contains(&voltage_mv) {
        return BatteryParse::Invalid;
    }
    let percent = match custom_percent {
        Some(p) if p <= 100 => p,
        _ => voltage_to_percent(voltage_mv, CAL_RAZER_BLACKSHARK_V2_PRO_PS),
    };
    BatteryParse::Available { percent, charging }
}

// ============================================================================
// Name matching & standard HID Battery System filtering
// ============================================================================

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    if needle.len() > haystack.len() {
        return false;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

fn is_standard_hid_audio_candidate(info: &DeviceInfo, preferred_audio_name: Option<&str>) -> bool {
    let up = info.usage_page();
    if up != USAGE_PAGE_POWER_DEVICE && up != USAGE_PAGE_BATTERY_SYSTEM {
        return false;
    }
    if info.usage() != USAGE_BATTERY_STRENGTH {
        return false;
    }
    // Skip VID/PID pairs already covered by a dedicated vendor protocol.
    if lookup_headset(info.vendor_id(), info.product_id()).is_some() {
        return false;
    }
    let product = info.product_string().unwrap_or("");
    let mfg = info.manufacturer_string().unwrap_or("");

    const EXCLUDE: &[&str] = &[
        "ups",
        "apc",
        "cyberpower",
        "eaton",
        "tripp",
        "mouse",
        "keyboard",
        "gamepad",
        "controller",
    ];
    if EXCLUDE
        .iter()
        .any(|k| contains_ascii_ci(product, k) || contains_ascii_ci(mfg, k))
    {
        return false;
    }

    if !product.is_empty() && battery::score_name_match(product, preferred_audio_name) >= 60 {
        return true;
    }
    if !mfg.is_empty() && battery::score_name_match(mfg, preferred_audio_name) >= 60 {
        return true;
    }

    const AUDIO_KEYWORDS: &[&str] = &[
        "headset",
        "headphone",
        "earbud",
        "earphone",
        "audio",
        "arctis",
        "cloud",
        "hyperx",
        "blackshark",
        "barracuda",
        "kraken",
        "virtuoso",
        "void",
        "hs70",
        "hs80",
        "astro",
        "pulse",
        "g435",
        "g533",
        "g535",
        "g733",
        "g933",
        "g935",
        "nova",
    ];
    AUDIO_KEYWORDS
        .iter()
        .any(|k| contains_ascii_ci(product, k) || contains_ascii_ci(mfg, k))
}

fn matches_collection(info: &DeviceInfo, spec: &HeadsetSpec) -> bool {
    if let Some(up) = spec.usage_page {
        if info.usage_page() != up {
            return false;
        }
    }
    if let Some(u) = spec.usage {
        if info.usage() != u {
            return false;
        }
    }
    if let Some(iface) = spec.interface_number {
        if info.interface_number() != iface {
            return false;
        }
    }
    true
}

// ============================================================================
// Cached HidApi & Razer mode-switch cache
// ============================================================================

#[derive(Clone, Copy)]
struct RazerState {
    seq: u8,
    last: Option<(Instant, u16, Option<u8>, bool)>,
}

struct UsbHeadsetHidCache {
    api: HidApi,
    razer: RazerState,
    preferred_path: Option<(CString, u16, u16)>,
    preferred_std_name: Option<String>,
}

static HID_CACHE: Mutex<Option<UsbHeadsetHidCache>> = Mutex::new(None);
static HID_QUERY_LOCK: Mutex<()> = Mutex::new(());
const RAZER_CACHE_TTL: Duration = Duration::from_secs(60);

fn lock_hid_cache() -> Option<std::sync::MutexGuard<'static, Option<UsbHeadsetHidCache>>> {
    let mut guard = HID_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        match HidApi::new() {
            Ok(api) => {
                *guard = Some(UsbHeadsetHidCache {
                    api,
                    razer: RazerState { seq: 1, last: None },
                    preferred_path: None,
                    preferred_std_name: None,
                });
            }
            Err(e) => {
                log::debug!("usb_headset: HidApi init failed: {e}");
                return None;
            }
        }
    }
    Some(guard)
}

// ============================================================================
// HID transport helpers (all reads capped at HID_READ_TIMEOUT_MS)
// ============================================================================

fn read_with_timeout(dev: &HidDevice, buf: &mut [u8]) -> Option<usize> {
    match dev.read_timeout(buf, HID_READ_TIMEOUT_MS) {
        Ok(0) => None,
        Ok(n) => Some(n),
        Err(e) => {
            log::debug!("usb_headset: read_timeout failed: {e}");
            None
        }
    }
}

fn query_steelseries_nova_status(dev: &HidDevice) -> Option<Vec<u8>> {
    let req = build_steelseries_nova_status_request();
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: SteelSeries Nova write failed: {e}");
        return None;
    }
    let mut buf = [0u8; 128];
    let n = read_with_timeout(dev, &mut buf)?;
    Some(buf[..n].to_vec())
}

fn query_logitech_hidpp(dev: &HidDevice, cmd: [u8; 2], cal: &[CalibrationPoint]) -> BatteryParse {
    let req = build_logitech_hidpp_request(cmd);
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: Logitech HID++ write failed: {e}");
        return BatteryParse::Invalid;
    }
    let mut resp = [0u8; 7];
    let Some(n) = read_with_timeout(dev, &mut resp) else {
        return BatteryParse::Offline;
    };
    parse_logitech_hidpp_battery(&resp[..n], cal)
}

fn query_logitech_gpro_x2(dev: &HidDevice) -> BatteryParse {
    let req = build_logitech_gpro_x2_legacy_request();
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: Logitech G PRO X2 write failed: {e}");
        return BatteryParse::Invalid;
    }
    for _ in 0..4 {
        let mut resp = [0u8; LOGITECH_GPRO_X2_PACKET_SIZE];
        let Some(n) = read_with_timeout(dev, &mut resp) else {
            return BatteryParse::Offline;
        };
        let slice = &resp[..n];
        if slice.len() >= 2 && slice[0] == LOGITECH_GPRO_X2_PREFIX && slice[1] == 0x03 {
            continue;
        }
        let parsed = parse_logitech_gpro_x2_legacy_response(slice);
        if matches!(
            parsed,
            BatteryParse::Available { .. } | BatteryParse::Offline
        ) {
            return parsed;
        }
    }
    BatteryParse::Offline
}

fn query_logitech_g930(dev: &HidDevice) -> BatteryParse {
    let mut buf = build_logitech_g930_feature_request();
    if let Err(e) = dev.send_feature_report(&buf) {
        log::debug!("usb_headset: Logitech G930 send_feature_report failed: {e}");
        return BatteryParse::Invalid;
    }
    let mut last_len = 0;
    for i in 0..3 {
        match dev.get_feature_report(&mut buf) {
            Ok(n) => last_len = n,
            Err(e) => {
                log::debug!("usb_headset: Logitech G930 get_feature_report failed: {e}");
                return BatteryParse::Offline;
            }
        }
        if i < 2 {
            thread::sleep(Duration::from_millis(100));
        }
    }
    parse_logitech_g930_battery(&buf[..last_len])
}

fn query_logitech_astro_a50(dev: &HidDevice) -> BatteryParse {
    let req = build_logitech_astro_a50_battery_request();
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: ASTRO A50 write failed: {e}");
        return BatteryParse::Invalid;
    }
    for _ in 0..8 {
        let mut resp = [0u8; 64];
        let Some(n) = read_with_timeout(dev, &mut resp) else {
            return BatteryParse::Offline;
        };
        let parsed = parse_logitech_astro_a50_battery(&resp[..n]);
        if !matches!(parsed, BatteryParse::Invalid) {
            return parsed;
        }
    }
    BatteryParse::Offline
}

fn query_hyperx_cloud2_hp_cmd(dev: &HidDevice, cmd: u8) -> Option<[u8; 20]> {
    let req = build_hyperx_cloud2_hp_request(cmd);
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: HyperX Cloud II HP write failed: {e}");
        return None;
    }
    thread::sleep(Duration::from_millis(100));
    let mut resp = [0u8; 20];
    let n = read_with_timeout(dev, &mut resp)?;
    if n == 20 {
        Some(resp)
    } else {
        None
    }
}

fn query_hyperx_cloud2_kingston_cmd(dev: &HidDevice, cmd: u8) -> Option<Vec<u8>> {
    let mut prep = [0u8; 64];
    prep[0] = 0x06;
    let _ = dev.get_input_report(&mut prep);

    let req = build_hyperx_cloud2_kingston_request(cmd);
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: HyperX Cloud II Kingston write failed: {e}");
        return None;
    }
    thread::sleep(Duration::from_millis(100));
    let mut resp = [0u8; 64];
    let n = read_with_timeout(dev, &mut resp)?;
    Some(resp[..n].to_vec())
}

fn query_hyperx_alpha_cmd(dev: &HidDevice, cmd: u8) -> Option<[u8; 31]> {
    let req = build_hyperx_cloud_alpha_request(cmd);
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: HyperX Cloud Alpha write failed: {e}");
        return None;
    }
    let mut resp = [0u8; 31];
    let n = read_with_timeout(dev, &mut resp)?;
    if n >= 4 {
        Some(resp)
    } else {
        None
    }
}

fn query_corsair_void(dev: &HidDevice) -> BatteryParse {
    let req = build_corsair_void_battery_request();
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: Corsair Void write failed: {e}");
        return BatteryParse::Invalid;
    }
    for _ in 0..5 {
        let mut resp = [0u8; 5];
        let Some(n) = read_with_timeout(dev, &mut resp) else {
            return BatteryParse::Offline;
        };
        if n >= 5 && resp[0] == 0x64 {
            return parse_corsair_void_battery(&resp[..n]);
        }
    }
    BatteryParse::Offline
}

fn corsair_bragi_read_property(dev: &HidDevice, target: u8, prop: u8) -> Option<u32> {
    let mut stale = [0u8; 64];
    for _ in 0..32 {
        match dev.read_timeout(&mut stale, 0) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
    }
    let req = build_corsair_bragi_get_request(target, prop);
    if let Err(e) = dev.write(&req) {
        log::debug!("usb_headset: Corsair Bragi write failed: {e}");
        return None;
    }
    for _ in 0..8 {
        let mut resp = [0u8; 64];
        let n = read_with_timeout(dev, &mut resp)?;
        if let Some(val) = parse_corsair_bragi_u32_reply(&resp[..n], target) {
            return Some(val);
        }
    }
    None
}

fn query_corsair_virtuoso(dev: &HidDevice, pid: u16) -> BatteryParse {
    let self_hint = pid == 0x0A62; // Wired XT answers on self (0x08); others use 0x09.
    let targets = if self_hint {
        [CORSAIR_BRAGI_TARGET_SELF, CORSAIR_BRAGI_TARGET_HEADSET]
    } else {
        [CORSAIR_BRAGI_TARGET_HEADSET, CORSAIR_BRAGI_TARGET_SELF]
    };
    for target in targets {
        if let Some(raw_level) =
            corsair_bragi_read_property(dev, target, CORSAIR_BRAGI_PROP_BATTERY_LEVEL)
        {
            let charge_state =
                corsair_bragi_read_property(dev, target, CORSAIR_BRAGI_PROP_BATTERY_STATUS);
            return parse_corsair_virtuoso_battery(raw_level, charge_state);
        }
    }
    BatteryParse::Offline
}

fn razer_command(
    dev: &HidDevice,
    seq: &mut u8,
    cmd_type: u8,
    body: &[u8],
    custom_id: Option<u8>,
) -> Option<Vec<u8>> {
    let header_len = if cmd_type == RAZER_TYPE_OTA { 6 } else { 5 };
    if body.len() > RAZER_MAX_PAYLOAD - header_len {
        return None;
    }
    *seq = (*seq % 127) + 1;
    let cur_seq = *seq;
    let expect = 0x80 | cur_seq;
    let frame = build_razer_command_frame(cmd_type, cur_seq, body);

    let mut ack = [0u8; RAZER_REPORT_SIZE];
    let delays_ms = [0_u64, 20, 60];
    for delay in delays_ms {
        if delay > 0 {
            thread::sleep(Duration::from_millis(delay));
        }
        if dev.write(&frame).is_err() {
            return None;
        }
        ack.fill(0);
        ack[0] = RAZER_REPORT_ID;
        if dev.get_input_report(&mut ack).is_err() {
            return None;
        }
        if ack[1] == RAZER_ACK_OK {
            break;
        }
    }
    if ack[1] != RAZER_ACK_OK {
        return None;
    }

    let deadline = Instant::now() + Duration::from_millis(HID_READ_TIMEOUT_MS as u64);
    let mut reply = [0u8; RAZER_REPORT_SIZE];
    while Instant::now() < deadline {
        let remaining_ms = deadline
            .saturating_duration_since(Instant::now())
            .as_millis()
            .min(HID_READ_TIMEOUT_MS as u128) as i32;
        if remaining_ms <= 0 {
            break;
        }
        let Ok(n) = dev.read_timeout(&mut reply, remaining_ms) else {
            return None;
        };
        if n < 2 {
            continue;
        }
        let end = n.min(2 + usize::from(reply[1]));
        if custom_id.is_none()
            && end > RAZER_REPLY_STATUS
            && reply[0] == RAZER_REPORT_ID
            && reply[2] == 0x50
            && reply[3] == 0x49
            && reply[4] == 0x01
            && reply[RAZER_REPLY_TYPE] == cmd_type
            && reply[RAZER_REPLY_SEQUENCE] == expect
        {
            return Some(reply[RAZER_REPLY_STATUS..end].to_vec());
        }
        if let Some(id) = custom_id {
            if end == 16
                && reply[0] == RAZER_REPORT_ID
                && reply[2] == 0x50
                && reply[3] == 0x49
                && reply[4] == RAZER_FRAME_CUSTOM
                && reply[10] == 0x04
                && reply[11] == 0x00
                && reply[12] == id
                && reply[13] == RAZER_CUSTOM_REPLY
                && reply[14] == 0x01
            {
                return Some(vec![reply[15]]);
            }
        }
    }
    None
}

fn razer_get_link_value(dev: &HidDevice, seq: &mut u8, id: u8) -> Option<u8> {
    let data = razer_command(dev, seq, RAZER_TYPE_LINK, &[id], None)?;
    if data.len() < 13 || data[0] != 0 || data[1] != 0x50 || data[2] != 0x49 || data[11] != id {
        return None;
    }
    Some(data[12])
}

fn query_razer_blackshark_v2_pro_ps(
    dev: &HidDevice,
    seq: &mut u8,
    last: &mut Option<(Instant, u16, Option<u8>, bool)>,
) -> BatteryParse {
    let Some(link) = razer_get_link_value(dev, seq, RAZER_LINK_STATUS) else {
        return BatteryParse::Offline;
    };
    if (link & RAZER_LINK_HEADSET) == 0 {
        *last = None;
        return BatteryParse::Offline;
    }

    if let Some((at, mv, pct, chg)) = *last {
        if at.elapsed() < RAZER_CACHE_TTL {
            return parse_razer_battery(mv, pct, chg);
        }
    }

    let Some(mode) = razer_get_link_value(dev, seq, RAZER_GET_MODE) else {
        return BatteryParse::Offline;
    };
    if mode != RAZER_MODE_LOCAL {
        // Avoid colliding with an external session (e.g., firmware updater).
        return BatteryParse::Offline;
    }

    let switched = razer_command(
        dev,
        seq,
        RAZER_TYPE_LINK,
        &[RAZER_SET_MODE, RAZER_MODE_REMOTE],
        None,
    )
    .is_some_and(|d| !d.is_empty() && d[0] == 0);

    if !switched {
        return BatteryParse::Offline;
    }

    // Send the updater's read-max-length ioctl after switching to remote mode.
    const READ_MAX_LEN: [u8; 13] = [
        0x25, 0x34, 0x12, 0x5A, 0x5A, 0x01, 0x00, 0x00, 0x00, 0xF0, 0x00, 0x00, 0x00,
    ];
    let _ = razer_command(dev, seq, RAZER_TYPE_OTA, &READ_MAX_LEN, None);

    let voltage_mv = razer_command(dev, seq, RAZER_TYPE_OTA, &[RAZER_GET_BATTERY], None)
        .and_then(|d| parse_razer_voltage_reply(&d));
    let charging = razer_command(
        dev,
        seq,
        RAZER_FRAME_CUSTOM,
        &[RAZER_IND_CHARGING, 0x00, 0x00],
        Some(RAZER_IND_CHARGING),
    )
    .is_some_and(|d| d.first() == Some(&RAZER_CHARGE_CHARGING));
    let custom_pct = razer_command(
        dev,
        seq,
        RAZER_FRAME_CUSTOM,
        &[RAZER_IND_BATTERY, 0x00, 0x00],
        Some(RAZER_IND_BATTERY),
    )
    .and_then(|d| d.first().copied())
    .filter(|&p| p <= 100);

    // Always restore local mode (normal dongle operating mode).
    for _ in 0..3 {
        let _ = razer_command(
            dev,
            seq,
            RAZER_TYPE_LINK,
            &[RAZER_SET_MODE, RAZER_MODE_LOCAL],
            None,
        );
        if razer_get_link_value(dev, seq, RAZER_GET_MODE) == Some(RAZER_MODE_LOCAL) {
            break;
        }
    }

    let Some(mv) = voltage_mv else {
        return BatteryParse::Offline;
    };
    *last = Some((Instant::now(), mv, custom_pct, charging));
    parse_razer_battery(mv, custom_pct, charging)
}

fn query_protocol(dev: &HidDevice, spec: &HeadsetSpec, razer: &mut RazerState) -> BatteryParse {
    match spec.protocol {
        HeadsetProtocol::SteelSeriesArctis1 => {
            if dev.write(&[0x06, 0x12]).is_err() {
                return BatteryParse::Invalid;
            }
            let mut resp = [0u8; 8];
            let Some(n) = read_with_timeout(dev, &mut resp) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_arctis_1(&resp[..n])
        }
        HeadsetProtocol::SteelSeriesArctis7 => {
            if dev.write(&[0x06, 0x18]).is_err() {
                return BatteryParse::Invalid;
            }
            let mut resp = [0u8; 8];
            let Some(n) = read_with_timeout(dev, &mut resp) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_arctis_7(&resp[..n])
        }
        HeadsetProtocol::SteelSeriesArctis7Plus => {
            let Some(resp) = query_steelseries_nova_status(dev) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_arctis_7_plus(&resp)
        }
        HeadsetProtocol::SteelSeriesArctis9 => {
            if dev.write(&[0x00, 0x20]).is_err() {
                return BatteryParse::Invalid;
            }
            let mut resp = [0u8; 12];
            let Some(n) = read_with_timeout(dev, &mut resp) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_arctis_9(&resp[..n])
        }
        HeadsetProtocol::SteelSeriesArctisProWireless => {
            let status_req = build_steelseries_arctis_pro_status_request();
            if dev.write(&status_req).is_err() {
                return BatteryParse::Invalid;
            }
            let mut status_resp = [0u8; 2];
            let Some(sn) = read_with_timeout(dev, &mut status_resp) else {
                return BatteryParse::Offline;
            };
            if status_resp[0] == 0x02 {
                return BatteryParse::Offline;
            }
            let bat_req = build_steelseries_arctis_pro_battery_request();
            if dev.write(&bat_req).is_err() {
                return BatteryParse::Invalid;
            }
            let mut bat_resp = [0u8; 1];
            let Some(bn) = read_with_timeout(dev, &mut bat_resp) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_arctis_pro_wireless(&status_resp[..sn], &bat_resp[..bn])
        }
        HeadsetProtocol::SteelSeriesNova5 => {
            let Some(resp) = query_steelseries_nova_status(dev) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_nova_5(&resp)
        }
        HeadsetProtocol::SteelSeriesNova7Discrete => {
            let Some(resp) = query_steelseries_nova_status(dev) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_nova_7(&resp, true)
        }
        HeadsetProtocol::SteelSeriesNova7Percent => {
            let Some(resp) = query_steelseries_nova_status(dev) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_nova_7(&resp, false)
        }
        HeadsetProtocol::SteelSeriesNovaProWireless => {
            let req = build_steelseries_nova_pro_battery_request();
            if dev.write(&req).is_err() {
                return BatteryParse::Invalid;
            }
            let mut resp = [0u8; 128];
            let Some(n) = read_with_timeout(dev, &mut resp) else {
                return BatteryParse::Offline;
            };
            parse_steelseries_nova_pro_wireless(&resp[..n])
        }
        HeadsetProtocol::LogitechG533 => query_logitech_hidpp(dev, [0x07, 0x01], CAL_LOGITECH_G533),
        HeadsetProtocol::LogitechG535 => query_logitech_hidpp(dev, [0x05, 0x0D], CAL_LOGITECH_G535),
        HeadsetProtocol::LogitechGPro => query_logitech_hidpp(dev, [0x06, 0x0D], CAL_LOGITECH_GPRO),
        HeadsetProtocol::LogitechG633Family => {
            query_logitech_hidpp(dev, [0x08, 0x0A], CAL_LOGITECH_G633)
        }
        HeadsetProtocol::LogitechGProX2Lightspeed => query_logitech_gpro_x2(dev),
        HeadsetProtocol::LogitechG930 => query_logitech_g930(dev),
        HeadsetProtocol::LogitechAstroA50 => query_logitech_astro_a50(dev),
        HeadsetProtocol::HyperXCloudFlight => {
            let req = build_hyperx_cloud_flight_request();
            if dev.write(&req).is_err() {
                return BatteryParse::Invalid;
            }
            let mut resp = [0u8; 20];
            let Some(n) = read_with_timeout(dev, &mut resp) else {
                return BatteryParse::Offline;
            };
            parse_hyperx_cloud_flight(&resp[..n])
        }
        HeadsetProtocol::HyperXCloud2WirelessKingston => {
            let Some(level_resp) = query_hyperx_cloud2_kingston_cmd(dev, 0x02) else {
                return BatteryParse::Offline;
            };
            let Some(charge_resp) = query_hyperx_cloud2_kingston_cmd(dev, 0x03) else {
                return BatteryParse::Offline;
            };
            parse_hyperx_cloud2_kingston(&level_resp, &charge_resp)
        }
        HeadsetProtocol::HyperXCloud2WirelessHp => {
            let Some(level_resp) = query_hyperx_cloud2_hp_cmd(dev, 0x02) else {
                return BatteryParse::Offline;
            };
            let Some(charge_resp) = query_hyperx_cloud2_hp_cmd(dev, 0x03) else {
                return BatteryParse::Offline;
            };
            parse_hyperx_cloud2_hp(&level_resp, &charge_resp)
        }
        HeadsetProtocol::HyperXCloudAlphaWireless => {
            let Some(conn) = query_hyperx_alpha_cmd(dev, 0x03) else {
                return BatteryParse::Offline;
            };
            if conn[3] == 0x01 {
                return BatteryParse::Offline;
            }
            let Some(charge) = query_hyperx_alpha_cmd(dev, 0x0C) else {
                return BatteryParse::Offline;
            };
            if charge[3] == 0x01 {
                return BatteryParse::ChargingUnknownPercent;
            }
            let level = query_hyperx_alpha_cmd(dev, 0x0B);
            parse_hyperx_cloud_alpha(&conn, &charge, level.as_ref().map(AsRef::as_ref))
        }
        HeadsetProtocol::CorsairVoid => query_corsair_void(dev),
        HeadsetProtocol::CorsairVirtuosoXt => query_corsair_virtuoso(dev, spec.pid),
        HeadsetProtocol::RazerBlackSharkV2ProPs => {
            query_razer_blackshark_v2_pro_ps(dev, &mut razer.seq, &mut razer.last)
        }
    }
}

fn parse_standard_hid_battery_report(buf: &[u8], expected_report_id: u8) -> Option<u8> {
    if buf.len() >= 2 && (expected_report_id == 0 || buf[0] == expected_report_id) && buf[1] <= 100
    {
        Some(buf[1])
    } else {
        None
    }
}

fn query_standard_hid_battery(dev: &HidDevice) -> Option<u8> {
    // Check feature report IDs 0x00 / 0x01 on HID Power Device / Battery System collections.
    for report_id in [0x00_u8, 0x01_u8] {
        let mut buf = [0u8; 8];
        buf[0] = report_id;
        if let Ok(n) = dev.get_feature_report(&mut buf) {
            if let Some(pct) = parse_standard_hid_battery_report(&buf[..n], report_id) {
                return Some(pct);
            }
        }
    }
    let mut input = [0u8; 8];
    if let Ok(n) = dev.read_timeout(&mut input, 100) {
        if let Some(pct) = parse_standard_hid_battery_report(&input[..n], 0) {
            return Some(pct);
        }
    }
    None
}

/// Scans connected 2.4 GHz USB HID wireless headsets and returns the best active reading.
///
/// Uses a cached dongle path on steady-state polls and always drops the `HID_CACHE` mutex
/// before performing multi-100ms HID I/O so other callers never stall.
pub fn read_usb_headset_battery(preferred_audio_name: Option<&str>) -> Option<UsbHeadsetBattery> {
    let _query_guard = HID_QUERY_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    // 1) Fast path: open the cached dongle directly without full refresh_devices().
    let cached_attempt = {
        let mut guard = lock_hid_cache()?;
        let cache = guard.as_mut()?;
        cache.preferred_path.clone().and_then(|(path, vid, pid)| {
            let spec = lookup_headset(vid, pid);
            let cached_name = spec.map(|s| s.name).or(cache.preferred_std_name.as_deref());
            let name_matches = preferred_audio_name.is_none()
                || cached_name
                    .is_some_and(|n| battery::score_name_match(n, preferred_audio_name) >= 60);
            if !name_matches {
                return None;
            }
            match cache.api.open_path(&path) {
                Ok(dev) => Some((dev, spec, cache.razer, cache.preferred_std_name.clone())),
                Err(e) => {
                    log::debug!("usb_headset: cached path open failed ({e}); re-scanning");
                    cache.preferred_path = None;
                    cache.preferred_std_name = None;
                    None
                }
            }
        })
    };

    if let Some((dev, spec_opt, mut razer_state, std_name)) = cached_attempt {
        if let Some(spec) = spec_opt {
            let parsed = query_protocol(&dev, spec, &mut razer_state);
            if let Some(mut guard) = lock_hid_cache() {
                if let Some(cache) = guard.as_mut() {
                    cache.razer = razer_state;
                    if matches!(parsed, BatteryParse::Offline | BatteryParse::Invalid) {
                        cache.preferred_path = None;
                        cache.preferred_std_name = None;
                    }
                }
            }
            match parsed {
                BatteryParse::Available { percent, charging } if percent <= 100 => {
                    return Some(UsbHeadsetBattery {
                        device_name: spec.name.to_string(),
                        percent: Some(percent),
                        charging,
                        vendor_family: spec.vendor_family,
                    });
                }
                BatteryParse::ChargingUnknownPercent => {
                    return Some(UsbHeadsetBattery {
                        device_name: spec.name.to_string(),
                        percent: None,
                        charging: true,
                        vendor_family: spec.vendor_family,
                    });
                }
                BatteryParse::Offline | BatteryParse::Invalid | BatteryParse::Available { .. } => {}
            }
        } else if let Some(percent) = query_standard_hid_battery(&dev) {
            return Some(UsbHeadsetBattery {
                device_name: std_name.unwrap_or_else(|| "USB HID Headset".to_string()),
                percent: Some(percent),
                charging: false,
                vendor_family: "USB HID",
            });
        } else if let Some(mut guard) = lock_hid_cache() {
            if let Some(cache) = guard.as_mut() {
                cache.preferred_path = None;
                cache.preferred_std_name = None;
            }
        }
    }

    // 2) Full scan path: refresh devices and collect sorted candidates, then drop lock before I/O.
    struct VendorCandidate {
        score: i32,
        path: CString,
        spec: &'static HeadsetSpec,
    }
    struct StdCandidate {
        score: i32,
        path: CString,
        vid: u16,
        pid: u16,
        name: String,
    }

    let (mut vendor_candidates, mut std_candidates) = {
        let mut guard = lock_hid_cache()?;
        let cache = guard.as_mut()?;
        if let Err(e) = cache.api.refresh_devices() {
            log::debug!("usb_headset: refresh_devices failed: {e}");
        }

        let mut vendor_candidates: Vec<VendorCandidate> = Vec::new();
        let mut std_candidates: Vec<StdCandidate> = Vec::new();

        for info in cache.api.device_list() {
            if let Some(spec) = lookup_headset(info.vendor_id(), info.product_id()) {
                if !matches_collection(info, spec) {
                    continue;
                }
                let display_name = info
                    .product_string()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(spec.name);
                let score = battery::score_name_match(spec.name, preferred_audio_name).max(
                    battery::score_name_match(display_name, preferred_audio_name),
                );
                vendor_candidates.push(VendorCandidate {
                    score,
                    path: info.path().to_owned(),
                    spec,
                });
            } else if is_standard_hid_audio_candidate(info, preferred_audio_name) {
                let name = info
                    .product_string()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("USB HID Headset")
                    .trim()
                    .to_string();
                let mut score = battery::score_name_match(&name, preferred_audio_name);
                if info.usage() == USAGE_BATTERY_STRENGTH {
                    score += 20;
                }
                std_candidates.push(StdCandidate {
                    score,
                    path: info.path().to_owned(),
                    vid: info.vendor_id(),
                    pid: info.product_id(),
                    name,
                });
            }
        }
        (vendor_candidates, std_candidates)
    };

    vendor_candidates.sort_by_key(|a| std::cmp::Reverse(a.score));
    std_candidates.sort_by_key(|a| std::cmp::Reverse(a.score));

    for cand in vendor_candidates {
        let opened = {
            let mut guard = lock_hid_cache()?;
            let cache = guard.as_mut()?;
            match cache.api.open_path(&cand.path) {
                Ok(dev) => Some((dev, cache.razer)),
                Err(e) => {
                    log::debug!("usb_headset: failed to open {}: {e}", cand.spec.name);
                    None
                }
            }
        };
        let Some((dev, mut razer_state)) = opened else {
            continue;
        };

        let parsed = query_protocol(&dev, cand.spec, &mut razer_state);
        let hit = matches!(
            parsed,
            BatteryParse::Available { percent, .. } if percent <= 100
        ) || matches!(parsed, BatteryParse::ChargingUnknownPercent);

        if let Some(mut guard) = lock_hid_cache() {
            if let Some(cache) = guard.as_mut() {
                cache.razer = razer_state;
                if hit {
                    cache.preferred_path = Some((cand.path.clone(), cand.spec.vid, cand.spec.pid));
                    cache.preferred_std_name = None;
                }
            }
        }

        match parsed {
            BatteryParse::Available { percent, charging } if percent <= 100 => {
                return Some(UsbHeadsetBattery {
                    device_name: cand.spec.name.to_string(),
                    percent: Some(percent),
                    charging,
                    vendor_family: cand.spec.vendor_family,
                });
            }
            BatteryParse::ChargingUnknownPercent => {
                return Some(UsbHeadsetBattery {
                    device_name: cand.spec.name.to_string(),
                    percent: None,
                    charging: true,
                    vendor_family: cand.spec.vendor_family,
                });
            }
            BatteryParse::Offline => {
                log::debug!("usb_headset: {} appears offline/asleep", cand.spec.name);
            }
            BatteryParse::Invalid | BatteryParse::Available { .. } => {
                log::debug!(
                    "usb_headset: {} returned invalid battery packet",
                    cand.spec.name
                );
            }
        }
    }

    for cand in std_candidates {
        let dev = {
            let mut guard = lock_hid_cache()?;
            let cache = guard.as_mut()?;
            match cache.api.open_path(&cand.path) {
                Ok(d) => d,
                Err(_) => continue,
            }
        };
        if let Some(percent) = query_standard_hid_battery(&dev) {
            if let Some(mut guard) = lock_hid_cache() {
                if let Some(cache) = guard.as_mut() {
                    cache.preferred_path = Some((cand.path, cand.vid, cand.pid));
                    cache.preferred_std_name = Some(cand.name.clone());
                }
            }
            return Some(UsbHeadsetBattery {
                device_name: cand.name,
                percent: Some(percent),
                charging: false,
                vendor_family: "USB HID",
            });
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vid_pid_lookup_covers_all_five_vendor_families() {
        let steelseries = lookup_headset(VID_STEELSERIES, 0x2202).expect("Nova 7");
        assert_eq!(steelseries.vendor_family, "SteelSeries");
        assert_eq!(
            steelseries.protocol,
            HeadsetProtocol::SteelSeriesNova7Discrete
        );

        let steelseries_pct = lookup_headset(VID_STEELSERIES, 0x227E).expect("Nova 7 Gen 2");
        assert_eq!(
            steelseries_pct.protocol,
            HeadsetProtocol::SteelSeriesNova7Percent
        );

        let logitech = lookup_headset(VID_LOGITECH, 0x0A66).expect("G533");
        assert_eq!(logitech.vendor_family, "Logitech");
        assert_eq!(logitech.protocol, HeadsetProtocol::LogitechG533);

        let astro = lookup_headset(VID_LOGITECH, 0x0B1C).expect("ASTRO A50");
        assert_eq!(astro.protocol, HeadsetProtocol::LogitechAstroA50);

        let hyperx_k = lookup_headset(VID_HYPERX_KINGSTON, 0x1718).expect("Cloud II Kingston");
        assert_eq!(hyperx_k.vendor_family, "HyperX");

        let hyperx_hp = lookup_headset(VID_HYPERX_HP, 0x0696).expect("Cloud II HP");
        assert_eq!(hyperx_hp.vendor_family, "HyperX");

        let corsair_v = lookup_headset(VID_CORSAIR, 0x0A4F).expect("HS70 Pro");
        assert_eq!(corsair_v.vendor_family, "Corsair");
        assert_eq!(corsair_v.protocol, HeadsetProtocol::CorsairVoid);

        let corsair_xt = lookup_headset(VID_CORSAIR, 0x0A64).expect("Virtuoso XT");
        assert_eq!(corsair_xt.protocol, HeadsetProtocol::CorsairVirtuosoXt);

        let razer = lookup_headset(VID_RAZER, 0x1014).expect("BlackShark V2 Pro PS");
        assert_eq!(razer.vendor_family, "Razer");

        // Wired HyperX Cloud 3 has no battery capability in hc_specs.
        assert!(lookup_headset(VID_HYPERX_HP, 0x089D).is_none());
        assert!(lookup_headset(VID_HYPERX_HP, 0x03CC).is_none());
    }

    #[test]
    fn steelseries_arctis_legacy_parsers() {
        assert_eq!(
            parse_steelseries_arctis_1(&[0x06, 0x12, 0x02, 74]),
            BatteryParse::Available {
                percent: 74,
                charging: false
            }
        );
        assert_eq!(
            parse_steelseries_arctis_1(&[0x06, 0x12, 0x01, 0]),
            BatteryParse::Offline
        );

        assert_eq!(
            parse_steelseries_arctis_7(&[0x06, 0x18, 100]),
            BatteryParse::Available {
                percent: 100,
                charging: false
            }
        );

        assert_eq!(
            parse_steelseries_arctis_9(&[0x00, 0x20, 0x00, 0x64, 0x00]),
            BatteryParse::Available {
                percent: 0,
                charging: false
            }
        );
        assert_eq!(
            parse_steelseries_arctis_9(&[0x00, 0x20, 0x00, 0x9A, 0x01]),
            BatteryParse::Available {
                percent: 100,
                charging: true
            }
        );

        assert_eq!(
            parse_steelseries_arctis_pro_wireless(&[0x02, 0x00], &[4]),
            BatteryParse::Offline
        );
        assert_eq!(
            parse_steelseries_arctis_pro_wireless(&[0x04, 0x00], &[3]),
            BatteryParse::Available {
                percent: 75,
                charging: false
            }
        );
    }

    #[test]
    fn steelseries_nova_and_7_plus_parsers() {
        assert_eq!(
            parse_steelseries_arctis_7_plus(&[0xB0, 0x01, 4, 0]),
            BatteryParse::Offline
        );
        assert_eq!(
            parse_steelseries_arctis_7_plus(&[0xB0, 0x03, 2, 0x01]),
            BatteryParse::Available {
                percent: 50,
                charging: true
            }
        );

        let mut nova5 = [0u8; 16];
        nova5[1] = 0x08;
        nova5[3] = 88;
        nova5[4] = 0x01;
        assert_eq!(
            parse_steelseries_nova_5(&nova5),
            BatteryParse::Available {
                percent: 88,
                charging: true
            }
        );
        nova5[1] = 0x02;
        assert_eq!(parse_steelseries_nova_5(&nova5), BatteryParse::Offline);

        assert_eq!(
            parse_steelseries_nova_7(&[0xB0, 0x00, 3, 0x00], true),
            BatteryParse::Offline
        );
        assert_eq!(
            parse_steelseries_nova_7(&[0xB0, 0x00, 3, 0x08], true),
            BatteryParse::Available {
                percent: 75,
                charging: false
            }
        );
        assert_eq!(
            parse_steelseries_nova_7(&[0xB0, 0x00, 62, 0x02], false),
            BatteryParse::Available {
                percent: 62,
                charging: true
            }
        );

        let mut nova_pro = [0u8; 16];
        nova_pro[6] = 6;
        nova_pro[15] = 0x02;
        assert_eq!(
            parse_steelseries_nova_pro_wireless(&nova_pro),
            BatteryParse::Available {
                percent: 75,
                charging: true
            }
        );
        nova_pro[15] = 0x01;
        assert_eq!(
            parse_steelseries_nova_pro_wireless(&nova_pro),
            BatteryParse::Offline
        );
    }

    #[test]
    fn golden_request_packets_match_hc_specs() {
        let nova = build_steelseries_nova_status_request();
        assert_eq!(&nova[..2], &[0x00, 0xB0]);
        assert!(nova[2..].iter().all(|&b| b == 0));

        let g533 = build_logitech_hidpp_request([0x07, 0x01]);
        assert_eq!(&g533[..4], &[0x11, 0xFF, 0x07, 0x01]);
        assert_eq!(g533.len(), 20);

        let gpro_x2 = build_logitech_gpro_x2_legacy_request();
        assert_eq!(
            &gpro_x2[..10],
            &[0x51, 0x08, 0x00, 0x03, 0x1A, 0x00, 0x03, 0x00, 0x04, 0x0A]
        );

        let g930 = build_logitech_g930_feature_request();
        assert_eq!(
            &g930[..11],
            &[0xFF, 0x09, 0x00, 0xFD, 0xF4, 0x10, 0x05, 0xB1, 0xBF, 0xA0, 0x04]
        );

        let astro = build_logitech_astro_a50_battery_request();
        assert_eq!(&astro[..6], &[0x02, 0x0C, 0x03, 0x00, 0x06, 0x0C]);

        let flight = build_hyperx_cloud_flight_request();
        assert_eq!(&flight[..3], &[0x21, 0xFF, 0x05]);

        let c2_hp = build_hyperx_cloud2_hp_request(0x02);
        assert_eq!(&c2_hp[..5], &[0x06, 0xFF, 0xBB, 0x02, 0x00]);
        assert_eq!(c2_hp.len(), 52);

        let c2_k = build_hyperx_cloud2_kingston_request(0x02);
        assert_eq!(c2_k[0], 0x06);
        assert_eq!(c2_k[4], 0x9A);
        assert_eq!(c2_k[7], 0x68);
        assert_eq!(c2_k[8], 0x4A);
        assert_eq!(c2_k[9], 0x8E);
        assert_eq!(c2_k[10], 0x0A);
        assert_eq!(c2_k[14], 0xBB);
        assert_eq!(c2_k[15], 0x02);
        assert_eq!(c2_k.len(), 62);

        assert_eq!(build_corsair_void_battery_request(), [0xC9, 0x64]);
        let bragi = build_corsair_bragi_get_request(0x09, 0x0F);
        assert_eq!(&bragi[..4], &[0x02, 0x09, 0x02, 0x0F]);
    }

    #[test]
    fn voltage_to_percent_interpolates_logitech_curves_accurately() {
        assert_eq!(voltage_to_percent(4200, CAL_LOGITECH_G533), 100);
        assert_eq!(voltage_to_percent(3850, CAL_LOGITECH_G533), 50);
        assert_eq!(voltage_to_percent(3330, CAL_LOGITECH_G533), 0);
        // Midpoint between (30%, 3790 mV) and (50%, 3850 mV) is 3820 mV => 40%.
        assert_eq!(voltage_to_percent(3820, CAL_LOGITECH_G533), 40);

        // G535 exact points from `protocols_logitech_calibrations.hpp`.
        assert_eq!(voltage_to_percent(4175, CAL_LOGITECH_G535), 100);
        assert_eq!(voltage_to_percent(3730, CAL_LOGITECH_G535), 20);
        assert_eq!(voltage_to_percent(3310, CAL_LOGITECH_G535), 0);

        // G PRO exact points.
        assert_eq!(voltage_to_percent(4150, CAL_LOGITECH_GPRO), 100);
        assert_eq!(voltage_to_percent(3670, CAL_LOGITECH_GPRO), 5);

        // G633 midpoint between (60%, 3850 mV) and (80%, 3950 mV) is 3900 mV => 70%.
        assert_eq!(voltage_to_percent(3900, CAL_LOGITECH_G633), 70);
    }

    #[test]
    fn logitech_hidpp_states_discharging_charging_offline() {
        // 3850 mV = 0x0F0A, state 0x01 = discharging
        assert_eq!(
            parse_logitech_hidpp_battery(
                &[0x11, 0xFF, 0x07, 0x01, 0x0F, 0x0A, 0x01],
                CAL_LOGITECH_G533
            ),
            BatteryParse::Available {
                percent: 50,
                charging: false
            }
        );
        // 4200 mV = 0x1068, state 0x03 = charging
        assert_eq!(
            parse_logitech_hidpp_battery(
                &[0x11, 0xFF, 0x07, 0x01, 0x10, 0x68, 0x03],
                CAL_LOGITECH_G533
            ),
            BatteryParse::Available {
                percent: 100,
                charging: true
            }
        );
        // Byte 2 == 0xFF => offline
        assert_eq!(
            parse_logitech_hidpp_battery(
                &[0x11, 0xFF, 0xFF, 0x00, 0x0F, 0x0A, 0x01],
                CAL_LOGITECH_G533
            ),
            BatteryParse::Offline
        );
        // Voltage below calibration floor => offline
        assert_eq!(
            parse_logitech_hidpp_battery(
                &[0x11, 0xFF, 0x07, 0x01, 0x0B, 0xB8, 0x01],
                CAL_LOGITECH_G533
            ),
            BatteryParse::Offline
        );
    }

    #[test]
    fn logitech_non_hidpp_parsers() {
        let mut x2_off = [0u8; 13];
        x2_off[0] = 0x51;
        x2_off[1] = 0x05;
        x2_off[6] = 0x00;
        assert_eq!(
            parse_logitech_gpro_x2_legacy_response(&x2_off),
            BatteryParse::Offline
        );

        let mut x2_ok = [0u8; 13];
        x2_ok[0] = 0x51;
        x2_ok[1] = 0x0B;
        x2_ok[8] = 0x04;
        x2_ok[10] = 94;
        x2_ok[12] = 0x02;
        assert_eq!(
            parse_logitech_gpro_x2_legacy_response(&x2_ok),
            BatteryParse::Available {
                percent: 94,
                charging: true
            }
        );

        let mut g930 = [0u8; 14];
        g930[13] = 44;
        assert_eq!(
            parse_logitech_g930_battery(&g930),
            BatteryParse::Available {
                percent: 0,
                charging: false
            }
        );
        g930[13] = 91;
        assert_eq!(
            parse_logitech_g930_battery(&g930),
            BatteryParse::Available {
                percent: 100,
                charging: false
            }
        );
        g930[13] = 0;
        assert_eq!(parse_logitech_g930_battery(&g930), BatteryParse::Offline);

        let mut astro = [0u8; 9];
        astro[0] = 0x02;
        astro[1] = 0x0C;
        astro[2] = 0x06;
        astro[4] = 0x06;
        astro[6] = 77;
        astro[8] = 1;
        assert_eq!(
            parse_logitech_astro_a50_battery(&astro),
            BatteryParse::Available {
                percent: 77,
                charging: true
            }
        );
    }

    #[test]
    fn hyperx_cloud_flight_voltage_polynomial_and_charging() {
        assert_eq!(hyperx_cloud_flight_voltage_to_percent(3976), 100);
        assert_eq!(hyperx_cloud_flight_voltage_to_percent(3600), 5);
        let mid = hyperx_cloud_flight_voltage_to_percent(3850);
        assert!(
            (50..=90).contains(&mid),
            "unexpected Cloud Flight mid percent: {mid}"
        );

        let mut resp = [0u8; 20];
        // 3980 mV => 100%
        resp[3] = 0x0F;
        resp[4] = 0x8C;
        assert_eq!(
            parse_hyperx_cloud_flight(&resp),
            BatteryParse::Available {
                percent: 100,
                charging: false
            }
        );
        // 0x100C > 0x100B => charging without numeric percent
        resp[3] = 0x10;
        resp[4] = 0x0C;
        assert_eq!(
            parse_hyperx_cloud_flight(&resp),
            BatteryParse::ChargingUnknownPercent
        );
    }

    #[test]
    fn hyperx_cloud2_and_alpha_parsers() {
        let mut hp_lvl = [0u8; 20];
        hp_lvl[0] = 0x06;
        hp_lvl[1] = 0xFF;
        hp_lvl[2] = 0xBB;
        hp_lvl[3] = 0x02;
        hp_lvl[7] = 65;
        let mut hp_chg = [0u8; 20];
        hp_chg[0] = 0x06;
        hp_chg[1] = 0xFF;
        hp_chg[2] = 0xBB;
        hp_chg[3] = 0x03;
        hp_chg[4] = 1;
        assert_eq!(
            parse_hyperx_cloud2_hp(&hp_lvl, &hp_chg),
            BatteryParse::Available {
                percent: 65,
                charging: true
            }
        );

        let mut k_lvl = [0u8; 16];
        k_lvl[0] = 0x0B;
        k_lvl[2] = 0xBB;
        k_lvl[3] = 0x02;
        k_lvl[7] = 42;
        let mut k_chg = [0u8; 16];
        k_chg[0] = 0x0B;
        k_chg[2] = 0xBB;
        k_chg[3] = 0x03;
        k_chg[4] = 0;
        assert_eq!(
            parse_hyperx_cloud2_kingston(&k_lvl, &k_chg),
            BatteryParse::Available {
                percent: 42,
                charging: false
            }
        );

        assert_eq!(
            parse_hyperx_cloud_alpha(&[0x21, 0xBB, 0x03, 0x01], &[0x21, 0xBB, 0x0C, 0x00], None),
            BatteryParse::Offline
        );
        assert_eq!(
            parse_hyperx_cloud_alpha(&[0x21, 0xBB, 0x03, 0x00], &[0x21, 0xBB, 0x0C, 0x01], None),
            BatteryParse::ChargingUnknownPercent
        );
        assert_eq!(
            parse_hyperx_cloud_alpha(
                &[0x21, 0xBB, 0x03, 0x00],
                &[0x21, 0xBB, 0x0C, 0x00],
                Some(&[0x21, 0xBB, 0x0B, 83])
            ),
            BatteryParse::Available {
                percent: 83,
                charging: false
            }
        );
    }

    #[test]
    fn corsair_void_masks_mic_flag_and_handles_all_statuses() {
        // 0x80 | 55 => 55% with boom mic raised
        assert_eq!(
            parse_corsair_void_battery(&[0x64, 0x00, 0x80 | 55, 177, 1]),
            BatteryParse::Available {
                percent: 55,
                charging: false
            }
        );
        // status 2 = low
        assert_eq!(
            parse_corsair_void_battery(&[0x64, 0x00, 12, 177, 2]),
            BatteryParse::Available {
                percent: 12,
                charging: false
            }
        );
        // status 4 / 5 = charging
        assert_eq!(
            parse_corsair_void_battery(&[0x64, 0x00, 80, 177, 4]),
            BatteryParse::Available {
                percent: 80,
                charging: true
            }
        );
        assert_eq!(
            parse_corsair_void_battery(&[0x64, 0x00, 100, 177, 5]),
            BatteryParse::Available {
                percent: 100,
                charging: true
            }
        );
        // status 0 = disconnected
        assert_eq!(
            parse_corsair_void_battery(&[0x64, 0x00, 0, 177, 0]),
            BatteryParse::Offline
        );
        // wrong report header
        assert_eq!(
            parse_corsair_void_battery(&[0x65, 0x00, 50, 177, 1]),
            BatteryParse::Invalid
        );
    }

    #[test]
    fn corsair_virtuoso_bragi_reply_and_tenths_percent() {
        let mut reply = [0u8; 64];
        reply[0] = 0x01;
        reply[1] = 0x01; // relayed from headset
        reply[2] = 0x02; // GET echo
        reply[3] = 0x00; // OK
        reply[4..8].copy_from_slice(&845_u32.to_le_bytes());
        assert_eq!(
            parse_corsair_bragi_u32_reply(&reply, CORSAIR_BRAGI_TARGET_HEADSET),
            Some(845)
        );
        assert_eq!(
            parse_corsair_virtuoso_battery(845, Some(1)),
            BatteryParse::Available {
                percent: 84,
                charging: true
            }
        );
        assert_eq!(
            parse_corsair_virtuoso_battery(1001, Some(0)),
            BatteryParse::Invalid
        );
    }

    #[test]
    fn razer_frame_crc_and_voltage_curve() {
        let payload = [0x50, 0x41, 0x0E, 0x01, 0x01, 0xE6];
        let frame = build_razer_frame(&payload);
        assert_eq!(frame[0], 0x02);
        assert_eq!(frame[1], 0x80);
        assert_eq!(frame[2], 6);
        assert_eq!(&frame[5..11], &payload);

        // Recomputing CRC over the frame with CRC field zeroed must match bytes 3..5 (LE).
        let mut zeroed = frame;
        zeroed[3] = 0;
        zeroed[4] = 0;
        let expected_crc = razer_crc16(&zeroed);
        assert_eq!(u16::from_le_bytes([frame[3], frame[4]]), expected_crc);

        assert_eq!(parse_razer_voltage_reply(&[0x00, 0xE1, 0x0E]), Some(3809)); // 50%
        assert_eq!(parse_razer_voltage_reply(&[0x01, 0xE1, 0x0E]), None);
        assert_eq!(
            parse_razer_battery(3809, None, false),
            BatteryParse::Available {
                percent: 50,
                charging: false
            }
        );
        // Prefer headset's own reported percentage over voltage estimate when present.
        assert_eq!(
            parse_razer_battery(4100, Some(88), true),
            BatteryParse::Available {
                percent: 88,
                charging: true
            }
        );
    }

    #[test]
    fn map_range_clamps_and_handles_degenerate_bounds() {
        assert_eq!(map_range(2, 0, 4, 0, 100), 50);
        assert_eq!(map_range(-5, 0, 4, 0, 100), 0);
        assert_eq!(map_range(9, 0, 4, 0, 100), 100);
        assert_eq!(map_range(42, 5, 5, 10, 20), 10);
    }

    #[test]
    fn razer_command_frame_uses_2byte_len_only_for_ota() {
        let link = build_razer_command_frame(RAZER_TYPE_LINK, 7, &[RAZER_LINK_STATUS]);
        assert_eq!(&link[5..11], &[0x50, 0x41, 0x0E, 7, 1, 0xE6]);

        let ota = build_razer_command_frame(RAZER_TYPE_OTA, 8, &[RAZER_GET_BATTERY]);
        assert_eq!(&ota[5..12], &[0x50, 0x41, 0x06, 8, 1, 0, 0x31]);
    }

    #[test]
    #[should_panic(expected = "exceeds max")]
    fn razer_frame_rejects_oversized_payload() {
        let _ = build_razer_frame(&[0u8; RAZER_MAX_PAYLOAD + 1]);
    }

    #[test]
    fn standard_hid_battery_allows_zero_and_validates_report_id() {
        assert_eq!(parse_standard_hid_battery_report(&[0x00, 0], 0), Some(0));
        assert_eq!(
            parse_standard_hid_battery_report(&[0x00, 100], 0),
            Some(100)
        );
        assert_eq!(parse_standard_hid_battery_report(&[0x00, 101], 0), None);
        assert_eq!(
            parse_standard_hid_battery_report(&[0x01, 42], 0x01),
            Some(42)
        );
        assert_eq!(parse_standard_hid_battery_report(&[0x02, 42], 0x01), None);
        assert_eq!(parse_standard_hid_battery_report(&[0x01], 0x01), None);
    }

    #[test]
    fn ascii_ci_substring_matching_has_no_alloc() {
        assert!(contains_ascii_ci("SteelSeries Arctis Nova 7", "arctis"));
        assert!(contains_ascii_ci("HYPERX CLOUD II", "cloud"));
        assert!(!contains_ascii_ci("Logitech G502", "headset"));
        assert!(!contains_ascii_ci("Hi", "headset"));
    }
}
