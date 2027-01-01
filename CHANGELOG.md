# Changelog

All notable changes to **DeviceHUB** (formerly **ASUSlightHub**) are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.1.3] - 2027-01-01

### Fixed
- **A4Tech Bloody A70 (`09DA:1BDD`) DPI Jump-Back to `3200` & Polling Rate Preservation**:
  - Removed the invalid `0x05` (`oscarInfo`) fallback from `BloodyController::read_settings_on_device()` — on Bloody 7 (`0xFF30` 72-byte) firmware, `07 05` returns Oscar flash bounds rather than DPI/stage, which clamped `bytes[8]` to stage 5 (`3200 DPI`), falsely marked `"Live"`, and immediately snapped the UI back to `3200` right after `0x0D` successfully applied `800 DPI`.
  - Added verified `OpenMouse-Project` Flash Sector `0xE0` (`0x2F` safe read-modify-write + `0x20` unlock/lock + `0xA4A4A4A4` commit + `0x13` reset) and Bloody 7 Flash Page `0x1F` (`0x25` unlock + `0x02` page `0x1F` reader) alongside `50ms` settle delays after `0x0A` save.
  - Added a disconnect-cleared session cache (`BloodyAppliedCache` with `live_ram_override`) so write-only `0x0D` / partial-readback Bloody mice preserve the exact applied DPI stage and polling rate across refreshes and background polls, and changing polling rate no longer resets DPI or stage count.
  - Marked Bloody stage-tab selection as dirty in `ui/app.js` and passed `preserveDirty: true` on background polls/tab switches so active edits are never overwritten mid-interaction.

## [2.1.2] - 2027-01-01

### Fixed
- **Live Hardware Attack Shark X11 Event Loop & Grant Retry (Verified on Physical `1D57:FA60`)**:
  - Excluded Feature-Report-only `Col04` (`usage_page == 0x000B`) from Interrupt-IN `read_timeout` polling (`ReadFile` error `0x000006F8` previously broke the listener loop on every pass and dropped physical DPI button `03 55 10` events); locked Interrupt-IN polling directly onto `Col03` (`interface 2, usage_page 0x000A`).
  - Fixed Windows Feature Report grant & transfer sizes (`0xA0` = 8B, `0x04` = 56B, `0x06` = 9B, `0x05` = 15B first, with trimmed fallback) and added a 3-attempt grant retry + active profile query (`0x0C`) + wake-on-first-event live status sync for 2.4 GHz RF sleep recovery.
- **Zero Startup Design Flash**:
  - Set `data-shell="control-center"` and active `#tab-overview` directly in static `ui/index.html` so the legacy topbar/keyboard layout never flashes on startup.

## [2.1.1] - 2027-01-01

### Fixed
- **Real-Time DPI & Accurate Polling Rate Readback (Attack Shark X11 & Bloody)**:
  - Fixed Attack Shark X11 `raw[24]` active DPI stage offset (`1..=8` wire 1-based ↔ `0..=7` internal 0-based) and strict DPI checksum + polling-rate inverse-byte validation so failed HID reads never fabricate `1000 Hz` or default DPI stages.
  - Fixed Windows `HidD_GetFeature` descriptor buffer lengths (`52/13/7` before `56/15/9`), `0xA0` read-grant acknowledgment polling (`grant_resp[1] == 0x01`), and prioritized the `interface 2 / usage_page 0x000B` command collection.
  - Added live Interrupt-IN Report `0x03` listeners for hardware DPI button press (`0x10`, emitting `mouse-dpi-changed` immediately) and profile switches (`0x80`, emitting `mouse-status-changed`).
  - Fixed Overview mouse DPI readout to read `stages[current_stage]` (instead of always showing stage 0), added live hardware refresh on startup/reconnect, added throttled Bloody status polling when visible, and stopped highlighting `1000 Hz` as live when Bloody polling readback is unavailable.

## [2.1.0] - 2027-01-01

### Added
- **Full A4Tech Bloody DPI & Polling Rate Control (`src-tauri/src/backends/bloody.rs`)**:
  - Added verified Feature Report `0x07` sensitivity/DPI (`0x02` query & read-modify-write, `0x05` device status fallback, `0x0D` live DPI/stage/polling apply, `0x0A` save) and polling rate (`0x0E`) support for **Bloody A70, A80, A90, A60, V5, V7, V8, V8M, R3, R7, R8, R70, R90 Plus, R36 Ultra, RT5, AL9/AL90, J95S, P85, W70 Max** (`100–10 000 DPI` in `100 DPI` steps, up to 5 stages, `125 / 250 / 500 / 1000 Hz`).
  - Upgraded the Bloody tab UI (`#tab-bloody`) with a 5-stage DPI editor, filled-track DPI slider + numeric input with quantization preview, polling rate selector, and live/estimated readout badge alongside backlight brightness (`0–3`).
- **Universal Multi-Vendor Native Mouse Settings Engine (`src-tauri/src/drivers/mouse_settings.rs`)**:
  - **Logitech G & MX (HID++ 2.0 `0x046D`)**: dynamic `IRoot (0x00)` discovery for `0x2201` Adjustable DPI and `0x8060` Adjustable Report Rate across direct USB/BT and Lightspeed/Unifying/Bolt receivers.
  - **Razer (`0x1532`)**: 91-byte XOR-CRC HID DPI X/Y (`0x04/0x85`, `0x04/0x05`), DPI stages (`0x04/0x06`), legacy polling (`0x00/0x05`), and extended 8K polling (`0x00/0x40`) across 35+ verified Razer mice.
  - **SteelSeries (`0x1038`)**: verified `rivalcfg` DPI & polling protocols for Rival 3, Aerox 3, Rival 110/106, Rival 310/Sensei 310, Sensei Ten, and Prime / Prime+.
  - **ASUS ROG (`0x0B05`)**: verified `0x51 0x31` DPI/stage/polling + `0x50 0x03` save for ROG Gladius II/III, Keris, Harpe Ace, Chakram, and Strix Impact II.
  - **CompX Report-8 Family (`0x3554`, `0x3710`, `0x379A`)**: verified `0x55`-checksummed flash read/write for **Hator Quasar 3 Ultra**, **Lamzu Atlantis**, **Pulsar**, and **VGN / VXE / Teevolution** mice.
  - Added 5 async Tauri IPC commands (`apply_bloody_dpi`, `apply_bloody_polling`, `list_configurable_mice`, `apply_native_mouse_dpi`, `apply_native_mouse_polling`) and the dynamic `#tab-native-mouse` UI (`devices/native-mouse`) integrated into Overview and Devices.

### Verified
- **261 / 261** Rust unit tests passing (`259` lib including 12 new golden-byte HID protocol tests + `2` bin), **0** Clippy warnings (`-D warnings`), **14/14** automated `T01–T14` checks, and **1037 / 1037 / 1037** localized keys across `en` / `uk` / `ru`.
- Protocol encoders are verified against upstream open-source references (`OpenMouse-Project/mouse-protocol`, `libratbag`, `OpenRazer`, `rivalcfg`) and covered by golden-byte unit tests; live physical testing on individual mouse models (including Bloody A70 and third-party vendor models) remains distinct from automated tests.

## [2.0.1] - 2027-01-01

### Changed & Polished
- **Reference-Aligned Flat Matte Overview & Sidebar**:
  - Replaced nested card wrappers on Overview (`Your devices`, `Quick controls`, bottom summary bar) with an open matte graphite canvas (`#151516`) and crisp `1px` structural hairline dividers (`#262628`).
  - Grouped all 7 sidebar sections cleanly at top with uniform `18px` outline icons (Home, Display, RGB Triad, Audio, Gamepad, Flask, Settings), warm accent highlight bar, and quick profile selector pill in the Overview header.
  - Added compact studio-lit dark device product renders (`mouse.jpg`, `tuf.jpg`, `earbuds.jpg`, `gamepad.jpg` — `21.6 KB` total) with seamless radial edge blending alongside studio-shaded SVG fallbacks for other peripherals.
  - Upgraded Overview Quick controls with a pill-style `Microphone` toggle switch, custom filled accent `RGB brightness` slider, solid accessible `Sync lighting` CTA (`#C7500F` / `#FFFFFF`, `4.58:1` WCAG AA contrast), and hairline-divided bottom `Active profile | RGB | Power plan` footer bar.
- **UI & Defensive Fixes**:
  - Fixed CSS specificity so the mobile navigation drawer button stays hidden on desktop viewports (`>= 640px`).
  - Added `Array.isArray(...)` guards across audio device rendering paths to prevent crashes on empty/null payloads.
  - Expanded 3-language localization parity to **1001 / 1001 / 1001** keys across `en`, `uk`, and `ru`.

## [2.0.0] - 2026-12-31

### Added
- **Calm Device Control Center Shell & In-Window Compact Mode (`overview/compact`)** (`docs/DeviceHUB_UI_UX_REDESIGN_PLAN.md` Phases B0–R1):
  - Replaced the dynamic top tile strip with **7 permanent left navigation sections** (`Overview`, `Devices`, `RGB Studio`, `Audio`, `Game Profiles`, `Test Lab`, `Settings`) using uniform monochrome SVG icons (`16/20px`), matte graphite surfaces (`#151516` / `#19191A` / `#202022` / `#2F2F31`), and dark-on-accent contrast (`#171717` on `#FF994D` / `#63D5EB` / `#FF8398` / `#BD9DFF`, `>= 7.64:1`).
  - Added **Overview** and **Compact Mode (`overview/compact`)** inside the same WebView (zero extra windows or CPU/GPU/RAM clutter): live device status strip (`0%` battery strictly distinct from unknown), prioritized device list with 1-click `Configure`, right Quick Actions column (Default Audio Output, locked Mic Mute, ASUS TUF Brightness commit-on-release, Global Sync), and bottom active game profile bar.
  - Added **Unified Devices Inventory (`devices`, `devices/:key`)** with `All / Controllable / Info only` filters and search across ASUS TUF, Attack Shark, Bloody, Motospeed, Native RGB, Monitors, Audio/Headsets, Gamepads, and scanned HID peripherals.
- **Safe-Write Architecture (`ui/state.js`) & P0 Hardware Protections**:
  - Introduced type-driven `Target / Support / Reading / Edit / Request` state constructors, `PlatformCapabilities`, `RequestCoordinator` (`connectionGeneration`, per-resource locks, stale-response rejection), `RouteCoordinator` (layered `Escape` & `Back` history), and a non-persistent `CONTROL_CENTER_ENABLED` (`__DEVICEHUB_CONTROL_CENTER__`) legacy-shell rollback switch.
  - **Global Sync Confirmation (`#modalSyncAll`)**: all global sync triggers (including Attack Shark `"battery"` LED mode with laptop-battery fallback disclosure) open a single accessible `<dialog>` with `Cancel` focused by default, live presence-change invalidation, and per-target / partial outcome reporting (`evaluateSyncResult`).
  - **RGB Studio Draft & Apply Bar (`#tufApplyBar`) + Unsaved Draft Guard (`#modalDraftGuard`)**: local preview with explicit `Apply` / `Reset`, external `brightness-changed` conflict banner (`#tufConflictBanner`), strobe photosensitivity notice, and OpenRGB stale-index lock until rescan after host/port edits.
  - **Attack Shark X11 & Isolated Windows Pointer (`devices/pointer`)**: DPI & sensor first with quantized DPI diff notices (`777 → 750`), explicit polling-rate Apply, primary-click loss warning, model-swap draft quarantine (`#mouseModelSwapNotice`), and positive `"Enhance pointer precision"` polarity with diff confirmation (hidden on Linux/macOS).
  - **Audio, Game Profiles, Test Lab & Safe Config Import**: Audio/App Mixer/Headset sub-views with macOS capability gating, in-place Game Profile rule editor with duplicate-exe warning (`#gpDuplicateRuleWarning`) + pre-save monitor/audio persistence disclosure (`#gpRuleScopeDisclosure`) + custom power-plan preservation + Sticky Keys confirmation, explicit Test Lab Start/Stop capture with zero-leak symmetric teardown on leave/hide, and client-side `#modalImportPreview` with backup export before calling `import_config_json`.
- **Accessibility, Responsive Layout & Localization**:
  - Full `@media (forced-colors: active)`, `@media (prefers-reduced-motion: reduce)`, `@media (pointer: coarse)` 44×44 touch targets, and responsive breakpoints down to `840×580` / `<640px` without horizontal scroll.
  - Expanded localization parity to **978 / 978 / 978** keys across `en`, `uk`, and `ru` (`0` diff).

### Changed & Verified
- Preserved **zero breaking backend, config, or IPC changes** (**73** Tauri IPC commands intact; existing `config.json` and legacy shell rollback remain compatible).
- **Quality & Verification**: **249** Rust unit tests (`247` lib + `2` bin), **0** Clippy warnings (`-D warnings -W clippy::undocumented_unsafe_blocks`), **0** `innerHTML`, **0** `var`, **0** `transition: all`, and **14/14** automated `T01–T14` DOM/VM simulation checks passing. Physical multi-OS WebView2/WebKitGTK/WKWebView and USB/HID hardware bench runs for the new UI flows remain distinct from automated simulation.

## [1.1.1] - 2026-12-28

### Fixed
- Eliminated `ReferenceError: nextSub is not defined` in `ui/app.js` (`setActiveTab` / `handleVisibilityChange`) that interrupted tab switching and kept background Raw Input capture active on hide.
- Fixed duplicate/phantom `2.4G` mouse tile alongside `A4Tech Bloody`: ranked real gaming mice above generic `2.4G` wireless receivers in `win_mouse::select_primary_mouse_candidate` and automatically consolidated Universal Windows Pointer controls inside the Bloody tab when Bloody is connected without Attack Shark.
- Fixed Linux `/dev/uinput` variadic `ioctl` 3rd-argument width (`c_ulong`) in `vigem.rs`.

### Security
- Added defense-in-depth `device_id` validation against leading `-` and ASCII control characters in `audio.rs` and XDG `%`/newline escaping in `system::format_linux_desktop_entry` (**249** unit tests total).

## [1.1.0] - 2026-12-28

### Added
- **Full Linux Support (`x64`)**:
  - `asus-nb-wmi` sysfs keyboard RGB and battery charge limit (`asus_tuf.rs`).
  - PipeWire / PulseAudio (`pactl`) Per-App audio mixer, output switcher, and global mic mute (`audio.rs`).
  - `/dev/input/js*` gamepad reader and native Linux `/dev/uinput` virtual **Xbox 360 / DualShock 4** emulation (`gamepad.rs`, `vigem.rs`).
  - `ddcutil` + `/sys/class/backlight` monitor brightness and contrast control (`monitor.rs`).
  - `/proc` + `hwmon` + `nvidia-smi` telemetry (`telemetry.rs`), `powerprofilesctl` power profile switching (`game_mode.rs`), X11 / `/proc` game profiles (`game_profiles.rs`), XDG autostart (`system.rs`), and non-root HID / `/dev/uinput` udev rules (`docs/99-devicehub.rules`).
- **macOS Apple Silicon Stage 1 Preview**:
  - `hw.model` system detection, LaunchAgent autostart, `pmset` / `ioreg` battery reporting, `osascript` audio & mic mute control, plus full USB HID peripheral drivers and OpenRGB SDK support.
- **Multi-OS GitHub Actions CI & Release Matrix** (`.github/workflows/ci.yml`, `.github/workflows/release.yml`):
  - Automated `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks` across **Windows (`windows-latest`)**, **Linux (`ubuntu-22.04`)**, and **macOS (`macos-latest`)**, plus RustSec dependency audit and Node JS syntax check.
  - Tag-triggered release matrix publishing **Windows `.exe`**, **Linux `.AppImage` / `.deb`**, and **macOS `.dmg` (Apple Silicon)** bundles with `.sha256` checksums.
- **AI Harness Auto-Discovery (`AGENTS.md`, `CLAUDE.md`)**: added root `AGENTS.md` and `CLAUDE.md` entry points referencing `AGENTS-INFO.md` so AI coding harnesses automatically load project rules, build/test gates, lock invariants, and full technical documentation; synchronized `AGENTS-INFO.md` and `README.md` with current metrics (**247** unit tests, **756** i18n keys, **73** IPC commands).
- **Unit Test Coverage (+6 OCR tests, 247 total)**: added tests for multi-byte UTF-8 app names in `audio.rs`, trusted `System32\dxva2.dll` and `nvml.dll` path resolution in `monitor.rs` / `telemetry.rs`, and Logitech/Razer `physical_device_key` + non-double-attenuated breathing brightness in `drivers/`.

### Fixed
- **Win32 Overlays & GDI Safety (`src-tauri/src/taskbar_widget.rs`)**:
  - Restored prior `SelectObject` handles before `DeleteObject` for all 7 temporary `HBRUSH`/`HPEN` objects in `paint_card`, eliminating per-repaint GDI handle leaks.
  - Fixed `GetMessageW` loops in `run_widget_loop` and `run_telemetry_overlay_loop` to break on `ret.0 <= 0` (preventing 100% CPU spin on Win32 `-1` errors).
  - Handled `WM_CAPTURECHANGED` in both strip and telemetry window procedures so drag state never sticks on external capture loss.
  - Added `shutdown_flag`, joined GUI thread `JoinHandle`s on `shutdown()`/`Drop`, added RAII `ComInitGuard` for `CoUninitialize()`, and invoked callbacks outside `RefCell` borrows inside `catch_unwind`.
- **Concurrency, Protocol & Core State Fixes**:
  - Fixed UTF-8 byte-index panic in `audio::friendly_app_name_from_exe` for multi-byte non-`.exe` names and skipped non-system `raw_pid == 0` sessions in `for_each_matching_app_session`.
  - Synced imported gamepad settings into `GamepadRuntime` during `import_config_json` and added `emulation_gen` to prevent stale submit errors from clobbering a newly attached virtual controller.
  - Removed stale `last_mic_muted` cache in `devicehub-telemetry-updater` (`lib.rs`) so external mic-mute changes always stay in sync with the taskbar `MIC OFF` badge.
  - Serialized `InputTesterRuntime::set_enabled` / `shutdown` via `lifecycle: Mutex<()>` (`input_tester.rs`) and concurrent USB HID headset queries via `HID_QUERY_LOCK` (`usb_headset.rs`).
  - Updated `OpenRgbClient::connect` to try all resolved `SocketAddr`s (fixing IPv6-first `localhost` failures) and validated `PKT_REQUEST_CONTROLLER_COUNT` in `scan_on_stream`.
  - Fixed Logitech HID++ 2.0 driver (`drivers/logitech.rs`) to use 20-byte `REPORT_ID_LONG` (`0x11`) packets on long collections and avoided quadratic brightness double-attenuation in `MODE_BREATHING` / `MODE_CYCLE`; added per-device `physical_device_key` IDs in `logitech.rs` and `razer.rs`; removed unsafe cross-device VID:PID open fallbacks in `redragon.rs`, `hyperx.rs`, and `steelseries.rs`.
  - Reused `is_placeholder_smbios_value` in `system::detect_system_model`.
- **Desktop UI, Accessibility & Localization (`ui/`)**:
  - Fixed Gamepad `@media (max-width: 1020px)` rules being overridden by later base rules in `ui/styles.css`, replaced 12 hardcoded Fusion Orange colors with theme-aware `var(--fusion)` / `color-mix`, fixed `.device-strip` overflow/focus clipping (`justify-content: safe center`), and removed dead `.hotkey-badge*` CSS selectors.
  - Replaced invalid `<div class="pref-copy">` inside `<label class="pref-row">` with `<span class="pref-copy">`, fixed ARIA roles (`#tab-settings`, `#kbTesterGrid`, `#gpStickL`/`#gpStickR`), and localized 11 `aria-label` attributes across `en`/`ru`/`uk` while pruning 28 orphaned legacy i18n keys (**756** keys with 0 diff).
  - Fixed `ui/app.js`: cleared `recordingHotkeyAction` on leaving Settings, cleared stuck NKRO tester keys on blur/tab switch, guarded `applyLanguage` against stale fetches, moved `applyLanguage` inside `try/catch` in `savePrefs`, cancelled `brightDebounce` on effect/preset clicks, preserved imported `"uk"` language and hydrated gamepad/mouse/motospeed in `applyLoadedConfigToUI`, deduplicated `init()`, and flattened nested ternaries.
  - Fixed macOS `cargo clippy --all-targets -- -D warnings` unused warnings in `vigem.rs`, `audio.rs`, and `system.rs` so all three CI targets (Windows, Linux, macOS) pass with 0 warnings.
- **Landing Page (`landing/`)**: added `inert` / `visibility: hidden` on closed `#mobile-menu`, tightened `safeReleaseUrl` regex against percent-encoded traversal (supporting `.exe`, `.AppImage`, `.deb`, `.dmg`, and `.sha256`), fixed two Ukrainian typos in `landing/src/data.js`, and cleaned up unbundled `"Geist Mono"` in `landing/src/styles.css`.

### Security
- **Prevented DLL Planting (`monitor.rs`, `telemetry.rs`, `system.rs`)**: loaded `dxva2.dll` and `nvml.dll` via explicit absolute paths (`%SystemRoot%\System32\...` and `%ProgramFiles%\NVIDIA Corporation\NVSMI\nvml.dll`) instead of unqualified `LoadLibraryW`.
- **CI/Release Supply Chain & Tauri Hardening**: pinned all third-party GitHub Actions in `.github/workflows/{ci,release}.yml` to immutable 40-char commit SHAs, added top-level `permissions: contents: read`, `concurrency`, and `timeout-minutes` across all workflows, upgraded `actions/upload-pages-artifact@v4`, added `repository` metadata to `src-tauri/Cargo.toml`, and tightened `src-tauri/tauri.conf.json` CSP with `object-src 'none'; base-uri 'self'; form-action 'none'`.

## [1.0.0] - 2026-12-28

### Added
- **Per-Game Auto-Profiles** (`src-tauri/src/game_profiles.rs`):
  - Event-driven `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` foreground watcher (0% idle CPU, zero polling) with a picker for currently running visible apps.
  - Automatically switches keyboard RGB profile (`P1`/`P2`/`P3`), external monitor brightness (DDC/CI), Windows Power Plan, default audio output, and Xbox 360 / DualShock 4 gamepad emulation when a matching game gains focus, and restores your desktop settings on exit.
- **Per-App Audio Mixer, Quick Output Switch & Global Mic Mute** (`src-tauri/src/backends/audio.rs`):
  - Native WASAPI `IAudioSessionManager2` per-application volume sliders and mute controls (replaces EarTrumpet).
  - 1-click and global hotkey (`Ctrl+Alt+A`) default audio output switcher (`Headphones ⇄ Speakers`) via Windows `IPolicyConfig` COM (replaces SoundSwitch).
  - Global Mic Mute hotkey (`Ctrl+Alt+M`) with a live red **`MIC OFF`** badge in the taskbar and in-game overlay.
- **External Monitor Brightness & Contrast via DDC/CI** (`src-tauri/src/backends/monitor.rs`):
  - Native `dxva2.dll` DDC/CI control for brightness (`VCP 0x10`) and contrast (`VCP 0x12`) across connected monitors (replaces Twinkle Tray / Monitorian with zero extra crates).
- **Raw Input Hardware Tester** (`src-tauri/src/backends/input_tester.rs`):
  - Win32 `WM_INPUT` mouse polling rate tester up to **8000 Hz** (live / peak / avg) and **double-click (<80 ms) detector** with actionable Debounce guidance (0% CPU when closed; zero keyboard hooks, anti-cheat safe).
  - Interactive ANSI **Keyboard NKRO & Switch Chatter (<35 ms) Tester**.
- **Independent Draggable Temperature & Telemetry Overlay** (`src-tauri/src/backends/telemetry.rs`, `src-tauri/src/taskbar_widget.rs`):
  - Standalone Win32 layered overlay for opt-in **NVIDIA GPU Temperature (°C)** (dynamic `nvml.dll`, zero kernel drivers) and **CPU / RAM %** (`GetSystemTimes` / `GlobalMemoryStatusEx`).
  - Runs independently from the Battery Strip with its own X/Y draggable position (e.g. top-left corner in borderless games) and 5 background themes (including Transparent).
- **Screen Sync / Ambilight RGB** (`src-tauri/src/backends/screen_sync.rs`):
  - 16×9 GDI downscaled screen color sampler (~15 FPS, <0.3% CPU, sleeps completely when inactive) with exponential smoothing and saturation boost.
- **Honest Game Mode & ASUS Battery Charge Limit** (`src-tauri/src/backends/game_mode.rs`, `src-tauri/src/backends/asus_tuf.rs`):
  - Native `powrprof.dll` Power Plan switcher (`Balanced`, `High Performance`, `Power Saver`, `Ultimate`) and 1-click **Sticky Keys / Filter Keys** popup killer (`SystemParametersInfoW`).
  - ASUS laptop **Battery Charge Limit (`60% / 80% / 100%`)** via `\\.\ATKACPI` (`DEVS 0x00120057`), replacing MyASUS charge-limit bloat.
- **Live Configurable Global Hotkeys & Config Backup / Restore**:
  - Rebind or disable all 6 global hotkeys live in Settings without restarting (`update_hotkey_bindings`, `reset_hotkey_bindings`).
  - 1-click JSON config export and import (`export_config_json`, `import_config_json`).
- **25 new Tauri IPC commands** (**73 total**): per-app audio & mic mute (7), DDC/CI monitor control (3), input tester (3), ASUS charge limit (1), Game Mode (3), per-game auto-profiles (4), and configurable hotkeys / config backup (4).

### Changed
- **Quality & Metrics**: **217 Rust unit tests** (`215` lib + `2` bin), **0** Clippy warnings (`-D warnings -W clippy::undocumented_unsafe_blocks`), **73** Tauri IPC commands, zero new external crates added, ~**4.5 MB** single portable `.exe`.

## [0.10.0] - 2026-12-28

### Added
- **Full Gamepad Suite: Tester, Calibration, Gyroscope, Touchpad & Controller Emulation** (`src-tauri/src/backends/gamepad.rs`, `src-tauri/src/backends/vigem.rs`):
  - XInput + WinMM `joyGetPosEx` (DirectInput) input reader with radial inner/outer/anti-deadzone, stick response curves (`Linear`, `Precision`, `Aggressive`, custom gamma), trigger deadzone & hair-trigger, and DirectInput layout presets (`generic`, `ps_dinput`, `playstation`, `swapped_zr`, `swapped_z`).
  - USB HID IMU **Gyroscope** support for Sony DualShock 4, DualSense, and Nintendo Switch Pro with calibration, `SendInput` mouse-delta aim, and right-stick mixing.
  - Sony DualShock 4 / DualSense **2-finger multitouch touchpad** and physical click reader.
  - Pure-Rust **ViGEmBus** kernel IOCTL client (zero C++ dependencies) emulating virtual **Xbox 360** or **DualShock 4** controllers (including DS4 touchpad click) so generic/DirectInput gamepads work seamlessly in modern PC games.
  - **`GamepadRuntime`** (`src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`): 250 Hz emulation loop, 60 Hz live tester stream, **0% idle CPU** via `Condvar`, and clean virtual controller unplug on exit.
  - Seven new Tauri IPC commands (**48 total**): `get_gamepad_status`, `set_gamepad_stream_enabled`, `apply_gamepad_config`, `set_gamepad_emulation`, `trigger_gamepad_rumble`, `calibrate_gamepad_gyro`, and `open_vigem_download_url`.
  - Photorealistic 3D-shaded inline SVG controllers (Xbox Series X|S Carbon Black + PlayStation DualShock 4 / DualSense Jet Black with interactive lightbar & 2-finger multitouch touchpad), 2D stick drift/circularity tester canvases, and simple mode + collapsible Advanced settings.
- **Native Motherboard Detection & Authentic ATX Motherboard SVG** (`MotherboardInfo` in `src-tauri/src/backends/system.rs`):
  - Reads `BaseBoardManufacturer` & `BaseBoardProduct` natively from `HKLM\HARDWARE\DESCRIPTION\System\BIOS`, filtering OEM placeholders and normalizing vendor names (ASUS, GIGABYTE, MSI, ASRock, Lenovo, HP, Dell, Acer).
  - Main stage renders a portrait ATX (`380×440`, 244×305 mm proportions) interactive RGB Motherboard SVG (`#mbSvg` — Rear I/O shroud, VRM heatsinks, CPU socket, 4 vertical DDR5 RGB RAM slots, M.2 NVMe shield with live detected model silkscreen, reinforced PCIe x16, audio isolation trace, chipset RGB emblem, 5V ARGB header) by default when a motherboard is recognized.
  - ASUS TUF laptops with `\\.\ATKACPI` show a compact `Motherboard | Keyboard` toggle; desktop PCs without TUF ACPI never show the laptop keyboard.

### Changed
- **Unified Hub & Tools Tab (`#navHub`) & Auto-Hide Gamepad**:
  - Grouped **Devices**, **OpenRGB**, and **Gamepad** into a single topbar tab (**Hub & Tools**) with an internal segmented sub-tab bar so topbar device tiles stay spacious and never truncate.
  - `get_overview` and `get_presence` now report `gamepad_connected` and `gamepad_count` (excluding DeviceHUB's own virtual ViGEm slot); the Gamepad sub-tab completely disappears when 0 gamepads are connected and reappears automatically on plug-in.
- **Quality & Metrics**: **176 Rust unit tests** (`174 lib + 2 bin`), 0 Clippy warnings (`-D warnings -W clippy::undocumented_unsafe_blocks`), **612 i18n keys** across EN/UK/RU, ~**4.4 MB** single portable `.exe`.

## [0.9.0] - 2026-12-22

### Added
- **Native Win32 Taskbar Battery Overlay + 12h Hover Card** (`src-tauri/src/taskbar_widget.rs`, `src-tauri/src/battery_history.rs`):
  - Per-pixel alpha native Windows 11/10 overlay near the clock (UI Automation `SystemTray.*` bounds detection for both standard Windows 11 and Windhawk / floating dock taskbars).
  - Hover or click any device for a rounded Windows 11 card showing device name, connection badge (`2.4 GHz` / `Bluetooth` / `AC Power`), large %, progress bar, estimated time remaining (UA/RU/EN), and a 12-hour battery history chart.
  - Supports Attack Shark mice, 2.4 GHz & Bluetooth headsets, extra Bluetooth devices (gamepads, phones, speakers, keyboards), and laptop system battery.
  - Persistent in borderless games, freely draggable in X/Y with auto-saved position (`config.json`), **5 background modes** (Dark, Transparent with drop-shadow, Light, Theme Accent, Auto), Reset Position button, tray menu toggle, and global hotkey **`Ctrl + Alt + B`**.

### Fixed
- **Attack Shark X11 Button Remapping** (`src-tauri/src/backends/attack_shark.rs`, `src-tauri/src/config.rs`):
  - Fixed Report `0x08` write checksum to single-byte at offset `58` (`buf[57] = 0x00`) per firmware spec.
  - Validated `GET_FEATURE 0x08` responses with a clean 18-slot vendor-default fallback (`default_buttons_raw`) so uninitialized dongle memory is never written back.
  - Fixed DPI Cycle button hardware slot (`#6` instead of `#4`) with automatic `config.json` migration.

### Security & Polish
- Resolved `%SystemRoot%` absolute paths for `powershell.exe` and `explorer.exe` to prevent Windows binary planting; switched OTA PowerShell TLS to `-bor [Net.SecurityProtocolType]::Tls12`; removed unused `global-shortcut:default` WebView capability; added `persist-credentials: false` across CI/Release workflows.
- Landing page (`landing/`): `impeccable` UI polish, `no-ai-slop` copy pass across EN/UA/RU, strict CSP & `safeReleaseUrl` validation, and `vite` upgraded to `6.4.6` (`0` npm vulnerabilities).

## [0.8.1] - 2026-12-19

### Fixed
- **Audio / Headset Tab Auto-Hide:** Completely hides the Audio/Headset navigation tab when no headset is connected (and automatically switches away if the active headset disconnects), reappearing instantly when a Bluetooth, 2.4 GHz USB, or wired headset connects.
- **RGB Numeric Input Fit:** Tightened `.rgb-inputs` padding so 3-digit values (`255`) never clip at `1000px` window width.

### Added
- **DeviceHUB Landing Page (`landing/`):** Completed full Vite + React landing page with EN / UA / RU switcher, 7 real 2x retina UI screenshots, `1200×630` OpenGraph card, `SoftwareApplication` + `FAQPage` JSON-LD, Privacy/Terms/404 routes, direct Phosphor icon imports (61 modules vs 4,574), 390px mobile layout, and `.github/workflows/deploy-landing.yml` for GitHub Pages.

## [0.8.0] - 2026-12-19

### Added
- **Modular native RGB driver architecture** (`src-tauri/src/drivers/` with `RgbPeripheralDriver` trait & `DriverRegistry`) adding **84 verified native RGB PIDs** with zero OpenRGB dependency:
  - **Logitech G** (`drivers/logitech.rs`): **26** PIDs (19 mice + 7 headsets) via HID++ 2.0 Lightsync.
  - **Razer** (`drivers/razer.rs`): **37** PIDs (35 mice + 2 headsets) via 90-byte USB HID feature reports.
  - **Redragon** (`drivers/redragon.rs`): **12** mouse PIDs via vendor feature reports (`0x04D9`).
  - **HyperX Pulsefire** (`drivers/hyperx.rs`): **7** mouse PIDs (Surge, FPS Pro, Core, Haste; Kingston & HP).
  - **SteelSeries Rival 3** (`drivers/steelseries.rs`): **2** mouse PIDs (`0x1824`, `0x184C`).
- Two new Tauri IPC commands (**41 total**): `scan_native_rgb_devices` and `apply_native_rgb`, integrated into both the **Devices** tab and **`SYNC ALL`**.
- Updated peripheral classifier (`src-tauri/src/backends/win_mouse.rs`) to report supported Logitech G, Razer, SteelSeries, HyperX, and Redragon devices as **`native_rgb`** instead of `openrgb_ready`.

### Fixed
- **Ghost disconnected Bluetooth headsets** (e.g., `F666`): SetupAPI enumeration now strictly requires `DEVPKEY_Device_IsConnected == true` so previously paired but powered-off headsets are no longer shown as connected.
- **Attack Shark `"battery"` LED mode (`Battery Level (Sync)` / `Заряд батареї (Sync)`)**: added `resolve_mouse_hardware_lighting` and `sync_mouse_battery_led_if_enabled` to map live mouse battery percentage (falling back to laptop battery when unavailable) to the color gradient (`steady`, or `breathing` at `<= 20%`) and automatically update the mouse LED as charge changes.

## [0.7.1] - 2026-12-19

### Added
- **Automatic silent startup update check**: silently checks GitHub Releases once per session ~4 seconds after startup (toggleable via Settings → *Automatically check for updates on startup*, persisted in `check_updates_on_startup`), displays a crisp orange indicator dot on the Settings gear button when an update is available, pre-populates the Settings update card with the new version and release notes link, and shows a localized toast notification.
- **Preflight protected-directory check**: checks write permissions before downloading OTA updates and returns `PROTECTED_DIR:` when `DeviceHUB.exe` resides in a protected folder (e.g., `Program Files`) without administrator privileges, displaying localized guidance in EN/UK/RU.

### Changed
- **Deterministic OTA restart (`--wait-pid <pid>`)**: the restarted process waits on the previous instance via `WaitForSingleObject` before initializing the system tray, HID devices, or cleanup — eliminating tray icon flicker, HID contention, and ensuring immediate `.exe.old` removal.
- **Retry-hardened `.exe.old` cleanup**: retries removing leftover `.exe.old` binaries on startup to handle transient Windows file locks cleanly.

## [0.7.0] - 2026-12-19

### Added
- **Universal Native Mode** (`src-tauri/src/backends/win_mouse.rs`):
  - Native Win32 mouse settings for **any connected mouse** (`SPI_GETMOUSESPEED` / `SPI_SETMOUSESPEED` 1–20, Enhance Pointer Precision via `SPI_GETMOUSE` / `SPI_SETMOUSE`, wheel scroll lines via `SPI_GETWHEELSCROLLLINES` / `SPI_SETWHEELSCROLLLINES`, and double-click interval via `GetDoubleClickTime` / `SetDoubleClickTime`).
  - Universal ACPI + USB HID **Connected Peripheral Scanner** deduplicated by `(VID, PID)` with support tiers (`native_rgb`, `native_mouse`, `native_battery`, `openrgb_ready`, `windows_native`).
  - Three new Tauri IPC commands (**39 total**): `get_windows_mouse_settings`, `apply_windows_mouse_settings`, and `scan_connected_peripherals`.
  - Smart Auto-Tab detection and Universal Native Mode controls in the frontend UI.
- Type-driven domain enums in `src-tauri/src/traits.rs`: `Language`, `Theme`, `PollingRate` (`TryFrom<u16>`), and `TrayDeviceKind`.
- `update_is_installable(&UpdateCheckResult)` gate in `src-tauri/src/backends/system.rs`.
- `OpenRgbClient::set_device_split_color_with_zones` avoiding redundant metadata round-trips during `sync_all_rgb`.
- Serialized keyboard apply lock (`AppState::keyboard_apply_lock` / `apply_keyboard_config_serialized`) preventing races between concurrent keyboard commands, hotkeys, and tray actions.
- Cached tray icon rendering (`TrayRenderCache`) so `set_icon`, `set_visible`, and `set_tooltip` are only invoked when displayed state actually changes, plus graceful charging-only headset tooltips when `percent` is unavailable.

### Changed
- **UI/UX redesign** guided by `web-design-guidelines` and `vercel-react-best-practices`.
- **Rust `type-driven-design` refactor**: normalized `language` and `theme` via `Language`/`Theme` enums across config, IPC, and tray localization; validated mouse polling rate with `PollingRate::try_from`.
- **Performance optimizations**:
  - Zero-allocation 24 FPS ACPI buffer path in `asus_tuf.rs`.
  - Scoped SetupAPI Bluetooth battery enumeration with `"BTHENUM"` filter in `battery.rs`.
  - Removed unused `image-png` Tauri feature to shrink binary size.
  - `get_presence` reuses cached `battery_summary.mouse.connected` state instead of redundant HID scans when connected.
  - `DualEffectEngine` skips locking `io_gate` when the frame color is unchanged, rate-limits failure warnings (1 per 5s), uses `Acquire`/`Release` ordering on `generation`, and sleeps `1500 ms` in steady `BatteryLevel` mode (`150 ms` while pulsing).
  - Tray tooltips format directly into a single `String::with_capacity(96)` buffer instead of `Vec<String>::join`.
  - Hotkey/tray brightness actions run on `tauri::async_runtime::spawn_blocking` instead of spawning raw OS threads per repeat.

### Fixed
- **P0 OTA & Single-Instance**: added `--after-ota` mutex retry handling in `main.rs`, gated `install_ota_update` on `update_is_installable` (rejecting updates when `!update_available` or URLs are missing), and flushed both `ConfigSaver` and logs **before** spawning the replacement process (and on `RunEvent::Exit`).
- **UTF-8 safety**: `RgbColor::from_hex` rejects non-ASCII input before slicing so multi-byte UTF-8 strings can never panic.
- **Lock ordering**: eliminated nested `config` → `battery_summary` locking across `commands.rs` and `lib.rs` to prevent lock-order inversions.
- **Window & tray sync**: `show_main_app` now delegates to `show_main_window` so `window-visibility-changed` (`true`) is always emitted; `get_headset_battery` refreshes tray displays and emits `battery-summary-changed`.
- **Profile preservation**: `select_profile` holds `keyboard_apply_lock` during hardware apply and only commits `active_profile` / `keyboard` on `Ok`; `sync_all_rgb` preserves per-device lighting parameters and uses cached OpenRGB zone metadata.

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
