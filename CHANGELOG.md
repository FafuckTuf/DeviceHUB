# Changelog

All notable changes to **DeviceHUB** (formerly **ASUSlightHub**) are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.6.1] - 2026-12-19

### Added
- Native **Motospeed / EVision USB HID RGB Keyboard** support (`src-tauri/src/backends/motospeed.rs`) targeting `VID 0x0C45` / `0x320F` (`UsagePage 0xFF1C`) with 15 EVision lighting modes, RGB color, rainbow/random color toggle, brightness (`0–4`), speed (`0–5`), and direction (`0`/`1`). Sinowealth (`0x258A`) devices are intentionally excluded for hardware safety.
- Two new Tauri IPC commands: `get_motospeed_status` and `apply_motospeed_rgb` (36 commands total), plus `motospeed_connected` and `motospeed_model` fields in `get_overview` and `get_presence`.
- Dedicated Motospeed nav tile (`#navMotospeed`, auto-hidden until connected and auto-selected on startup when ASUS TUF is unavailable) and control panel (`#panel-motospeed`) with inverted speed slider (sliding right = faster), quick color swatches, and full UA / RU / EN localization (51 new i18n keys, 327 total).

### Changed
- Updated hardware verification tables in `README.md` (EN/RU) to document Motospeed / EVision status honestly as verified by OpenRGB protocol spec / tests with hardware verification pending.

## [0.6.0] - 2026-12-19

### Added
- Native **2.4 GHz USB HID headset battery** backend (`src-tauri/src/backends/usb_headset.rs`) supporting SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer, and standard HID Battery devices, including `connection_type` and `is_charging` reporting.
- Automatic one-time migration from `%APPDATA%\ASUSlightHub\config.json` to `%APPDATA%\DeviceHUB\config.json` (never overwrites an existing DeviceHUB config).
- DeviceHUB image brand logo (`ui/logo.png`) rendered cleanly in the top bar.

### Changed
- Rebranded application from **ASUSlightHub** to **DeviceHUB** across Cargo package/binary/lib (`device-hub`, `DeviceHUB.exe`, `device_hub_lib`), Tauri config (`io.github.devicehub`), single-instance mutex (`Local\DeviceHUB_SingleInstance_v1`), logs (`%APPDATA%\DeviceHUB\logs\devicehub.log`), Windows Run autostart entry, tray menus, notifications, UI, i18n (`uk`, `ru`, `en`), release workflow, and docs.
- Updated OTA validator and asset matcher to allow both `FafuckTuf/DeviceHUB` and legacy `FafuckTuf/ASUSlightHub` URLs, preferring `DeviceHUB.exe` / `DeviceHUB.exe.sha256` with fallback to legacy `ASUSlightHub.exe` assets.
- Updated autostart management to remove legacy `ASUSlightHub` Run entries when enabling/disabling `DeviceHUB` autostart, and extended OTA artifact cleanup to remove both `DeviceHUB_ota_*` and legacy `ASUSlightHub_ota_*` files.
- Updated headset battery UI and i18n strings (UA/RU/EN) to document both Bluetooth and 2.4 GHz USB HID support and display connection type and charging indicator (`⚡`).

## [0.5.0] - 2026-12-19

### Added
- Strict Content Security Policy (CSP) and zero `innerHTML` DOM rendering across the UI.
- Full UA / RU / EN localization (`ui/i18n/{uk,ru,en}.json`, 275 keys) plus localized Rust tray menus, `CheckMenuItem`, and notifications.
- Accessibility improvements (`:focus-visible`, `prefers-reduced-motion`, `aria-live`, keyboard-accessible preset buttons) and Pointer Events live color wheel drag.
- Preferred headset selector, hotkey registration status indicators, and "Open logs folder" action in Settings.
- Native Win32 single-instance guard and `--minimized` startup flag for clean background autostart.
- Structured rotating file logging (`%APPDATA%\ASUSlightHub\logs`) with a panic hook for crash diagnostics.
- Strict GitHub URL validation, SHA-256 checksum verification, and `.exe.old` atomic rollback in the OTA updater.
- Native Win32 Registry autostart management and auto-healing executable path (replacing `reg.exe` spawning).
- GitHub Actions CI & release workflows (`.github/workflows/ci.yml`, `.github/workflows/release.yml`) building `ASUSlightHub.exe` and `ASUSlightHub.exe.sha256` on `v*` tags.
- `SECURITY.md`, `CHANGELOG.md`, and CI `rustfmt`, `clippy -D warnings`, and `rustsec/audit-check@v2` jobs.
- 51 Rust unit tests including protocol golden-byte tests, OpenRGB protocol parser fixtures, config recovery/migration, and `M`/`H` device glyphs on taskbar battery tray icons.

### Changed
- Converted Bluetooth battery polling to native Win32 SetupAPI (`DEVPKEY_Bluetooth_Battery`) and headset detection to WASAPI `FormFactor` (zero PowerShell polling).
- Introduced persistent `AudioPeakMeter` and race-free `DualEffectEngine` with async Tauri commands and live mouse telemetry refresh.
- Cached `HidApi` instances across Attack Shark and A4Tech Bloody backends with deduplicated device handling.
- Hardened config persistence with `serde(default)`, corrupt-file backup, and coalescing debounced `ConfigSaver`.
- Localized tray menus and low-battery notification copy.

### Fixed
- Resolved all Rust Clippy warnings across backends, commands, config, and tray icon rendering to satisfy `-D warnings -W clippy::undocumented_unsafe_blocks`.
- Boxed `SaverMsg::Schedule(Box<AppConfig>)` to eliminate the `large_enum_variant` bloat.
- Untracked generated `src-tauri/gen` artifacts, cleaned `Cargo.toml` crate-type and unused dependencies, and deduplicated version metadata.

## [0.4.1]
- Security and safety audit fixes: RAII Win32/COM guards, XSS/injection hardening, deadlock fix, atomic config saves, unit tests, and initial CI workflow.

## [0.4.0]
- Dynamic PC/laptop model detection and 1-click in-app OTA self-updater.

## [0.3.3]
- Graceful handling for non-ASUS PCs (suppressed `\\.\ATKACPI` error toast on profile/color switch).

## [0.3.2]
- Added dedicated Settings gear icon and separate Settings tab.

## [0.3.1]
- Auto-hide disconnected tray battery icons, fixed RGB/APPLY panel overflow, and improved A4Tech Bloody HID compatibility.

## [0.3.0]
- Added native A4Tech Bloody mouse support (`VID 0x09DA`: A80, A70, A90, V/R/AL/J series).

## [0.2.4]
- Aligned all 6 SVG keyboard rows cleanly inside the frame (18.0 units per row).

## [0.2.3]
- Initial GPL-3.0 public release.

## [0.1.0] - 0.2.2
- Earlier development builds (pre-public git history): ASUS TUF `\\.\ATKACPI` RGB control, Attack Shark USB HID mouse support, WASAPI audio mixer, Bluetooth battery monitor, and OpenRGB SDK client.
