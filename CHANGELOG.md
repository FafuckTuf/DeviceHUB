# Changelog

All notable changes to **ASUSlightHub** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Native Win32 single-instance guard and `--minimized` startup flag for clean background autostart.
- Structured file logging with a panic hook for crash diagnostics.
- Strict GitHub URL validation, SHA-256 checksum verification, and rollback support in the OTA updater.
- Native Win32 Registry autostart management (replacing PowerShell/external command spawning).
- GitHub Actions release workflow (`.github/workflows/release.yml`) building `ASUSlightHub.exe` and `ASUSlightHub.exe.sha256` on `v*` tags.
- `SECURITY.md`, `CHANGELOG.md`, and CI `rustfmt`, `clippy -D warnings`, and `rustsec/audit-check@v2` jobs.
- Protocol golden-byte tests, hardware/OpenRGB protocol parser tests, and `M`/`H` device glyphs on taskbar battery tray icons.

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
