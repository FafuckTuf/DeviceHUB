# DeviceHUB

> Formerly **ASUSlightHub** — existing settings in `%APPDATA%\ASUSlightHub\config.json` are migrated automatically on first launch.
>
> **Language / Язык:** [English](#english) · [Русский](#русский) · **Docs:** [Changelog](CHANGELOG.md) · [Security](SECURITY.md) · [Website](https://fafucktuf.github.io/DeviceHUB/)

---

<a id="english"></a>
## English

### Why I built this
If you own an **ASUS TUF** laptop, you probably know the pain: Armoury Crate is huge, eats RAM, and runs a dozen background services just to change your keyboard color. Lightweight alternatives like G-Helper are great for performance, but their RGB controls are super basic and inconvenient if you like tweaking your setup.

**DeviceHUB** (formerly ASUSlightHub) started as a personal project to solve that exact problem. It is a fast, calm **Device Control Center** hub written in **Rust + Tauri v2** that compiles into a single **~4.5 MB `.exe`** (with **249 Rust unit tests**, **73 Tauri IPC commands**, and **978 localization keys** across EN / UA / RU), sits at **0% CPU when idle in the tray**, and replaces the day-to-day bloat of Armoury Crate, G HUB, DS4Windows, EarTrumpet, SoundSwitch, Twinkle Tray, and MyASUS charge limits.

---

### What it can do right now (v2.0.1)

#### 0. Calm Device Control Center, Compact Mode & Safe-Write Confirmations (New in v2.0.0)
- **7-section Device Control Center + In-Window Compact Mode (`overview/compact`)**: replaces the shifting top device strip with permanent left navigation (`Overview`, `Devices`, `RGB Studio`, `Audio`, `Game Profiles`, `Test Lab`, `Settings`), matte graphite surfaces (`>= 7.64:1` dark-on-accent contrast across all 4 themes), `@media (forced-colors: active)`, `prefers-reduced-motion`, and responsive breakpoints down to `840×580` / `<640px`. Compact Mode switches layout inside the same window with zero extra WebView or CPU/GPU/RAM clutter.
- **Unified Devices Inventory**: filterable (`All / Controllable / Info only`) and searchable list across ASUS TUF, Attack Shark, Bloody, Motospeed, Native RGB, DDC/CI Monitors, Audio/Headsets, Gamepads, and scanned HID peripherals, with 1-click `Configure` routing.
- **Safe-Write Architecture (`ui/state.js`) & P0 Protections**:
  - **Global Sync confirmation (`#modalSyncAll`)** with `Cancel` focused by default, live presence invalidation, laptop-battery fallback disclosure for Attack Shark `"battery"` LED mode, and per-target partial result reporting.
  - **RGB Studio Draft & Apply bar (`#tufApplyBar`) + Unsaved Draft Guard (`#modalDraftGuard`)**: previews local changes before hardware writes, warns on external `brightness-changed` conflicts and strobe photosensitivity, and locks OpenRGB per-device actions until rescan after host/port edits.
  - **DPI & Isolated Windows Pointer (`devices/pointer`)**: shows quantized DPI diff notices (`777 → 750`), protects against primary-click loss and model-swap stale drafts, and isolates OS pointer settings with positive `"Enhance pointer precision"` polarity (hidden on Linux/macOS).
  - **Safe Config Import & Profile Disclosures**: client-side `#modalImportPreview` with backup export before `import_config_json`, duplicate-exe warnings and pre-save scope disclosure for Game Profiles, explicit Start/Stop capture in Test Lab, and a non-persistent legacy-shell rollback flag (`__DEVICEHUB_CONTROL_CENTER__`).

#### 1. Motherboard RGB View, ASUS TUF (`\\.\ATKACPI`), Motospeed / EVision & Screen Sync
- **Native Motherboard Detection & Interactive ATX SVG**: reads `BaseBoardManufacturer` & `BaseBoardProduct` natively from `HKLM\HARDWARE\DESCRIPTION\System\BIOS` (filtering OEM placeholders and normalizing vendors like ASUS, GIGABYTE, MSI, ASRock, Lenovo, HP, Dell, Acer). The main stage displays a portrait ATX (`380×440`, 244×305 mm proportions) interactive RGB Motherboard SVG (`#mbSvg` — Rear I/O shroud, VRM heatsinks, CPU socket, 4 vertical DDR5 RGB RAM slots, M.2 NVMe shield with live detected model silkscreen, reinforced PCIe x16, audio isolation trace, chipset RGB emblem, and 5V ARGB header) by default whenever recognized. On ASUS TUF laptops with `\\.\ATKACPI`, a compact `Motherboard | Keyboard` toggle lets you flip between both views; on desktop PCs without TUF ACPI, the laptop keyboard is never shown.
- **No Armoury Crate required** — talks directly to the ASUS System Control Interface driver via Win32 `DeviceIoControl`.
- **ASUS Laptop Battery Charge Limit (`60% / 80% / 100%`)**: caps battery charge via `\\.\ATKACPI` (`DEVS 0x00120057`) without installing MyASUS (restored automatically on startup when enabled).
- **Native Motospeed / EVision USB HID Keyboards** (`0x0C45` / `0x320F`, `UsagePage 0xFF1C`): **14 verified PIDs** with 15 EVision lighting modes, RGB/random color, brightness (`0–4`), speed (`0–5`), and direction (`0/1`). Sinowealth (`0x258A`) is intentionally excluded for hardware safety.
- **RGB Fusion 2.0-style interface**: circular HSV color wheel, live glowing SVG keyboard preview, RGB/HEX fields, quick swatches, **11 built-in presets** (+ custom saved presets up to 24), **4 UI themes** (`Fusion Orange`, `Cyber Cyan`, `ROG Crimson`, `Stealth Violet`), **UA / RU / EN language switcher**, and **3 instant profiles (P1 / P2 / P3)**.
- **Smooth 0–100% brightness (1% steps)**: ASUS TUF keyboards only have 3 hardware brightness levels (33% / 66% / 100%). DeviceHUB combines those hardware steps with smooth RGB scaling so you can actually set 15%, 40%, 50%, 75%, etc.
- **Hardware, Dual-Color, Audio-Reactive & Screen Sync effects**:
  - Hardware: `Static`, `Pulse` (Breathing), `Flash` (Strobe), `Color Cycle`, `Off`.
  - Software Dual-Color: `Dual Fade`, `Dual Pulse`, and `Battery Level` — smooth crossfade, alternating pulse, or laptop battery gradient.
  - **Audio Pulse (Audio-Reactive RGB)**: live WASAPI peak metering that pulses the keyboard in real time to your music and games (0% CPU when switched back to hardware modes).
  - **Screen Sync / Ambilight (`screen_sync.rs`)**: lightweight 16×9 GDI downscaled screen color sampler (~15 FPS, <0.3% CPU, sleeps completely when inactive) with exponential smoothing and saturation boost.
- **Power states, Autostart, Auto-Update, Config Backup & Configurable Global Hotkeys**: 1-click **Start with Windows**, silent startup & manual **GitHub SHA-256 OTA updater**, backlight power states (`Awake / Boot / Sleep / Shutdown`), 1-click **JSON export / import** of your config, and **6 global hotkeys** you can rebind or disable live in Settings (`Ctrl+Alt+Up/Down`, `Ctrl+Alt+L`, `Ctrl+Alt+B`, `Ctrl+Alt+M`, `Ctrl+Alt+A`).

#### 2. Gaming Mice — Universal Windows Controls, Attack Shark, Bloody & 8000 Hz Tester
- **Universal Native Mode (ANY mouse)** (`win_mouse.rs`): control Windows pointer speed (`1–20`), Enhance Pointer Precision (mouse acceleration), wheel scroll lines (`1–20`), and double-click interval (`200–900 ms`) via native Win32 APIs (`SystemParametersInfoW` / `SetDoubleClickTime`) — works out of the box with every USB/Bluetooth mouse.
- **Connected Peripheral Scanner & Smart Auto-Tab**: scans connected ACPI & USB HID peripherals (mice, keyboards, headsets, controllers) deduplicated by `(VID, PID)` with support tier detection (`native_rgb`, `native_mouse`, `native_battery`, `openrgb_ready`, `windows_native`).
- **Modular native RGB drivers (`src-tauri/src/drivers/`) — zero OpenRGB required**: **84 verified PIDs** across **Logitech G** (26), **Razer** (37), **Redragon** (12), **HyperX Pulsefire** (7), and **SteelSeries Rival 3** (2), controllable directly in the **Devices** tab and synced via **`SYNC ALL`**.
- Native USB HID support for the **Attack Shark** family (**X11, X6, X3, X3 Max, M3**) and **A4Tech Bloody mice** (`VID 0x09DA`: **A80, A70, A90, A60, V5/V7/V8/V8M, R3/R7/R8/R70, AL9/AL90, J95S**, etc. — backlight control without Bloody 7).
- Plus **universal RGB support** for additional brands via the built-in **OpenRGB SDK** client.
- **6 DPI stages in UI (up to 8 in protocol, 50–26,000 DPI)** with individual stage colors, **Polling Rate (`125 / 250 / 500 / 1000 Hz`)**, LOD (`1 / 2 / 3 mm`), Angle Snapping, Motion Sync, Ripple Control, Debounce (`4–50 ms`), sleep timers, and **button remapping** (HID Report `0x08`).
- **Raw Input Hardware Tester (`input_tester.rs`)**: Win32 `WM_INPUT` mouse polling rate tester up to **8000 Hz** (live / peak / avg) with an adjustable **double-click (`20–150 ms`, default `<80 ms`) detector** and Debounce advice, plus an interactive ANSI **Keyboard NKRO & Switch Chatter (<35 ms) Tester**. Uses 0% CPU when closed and zero keyboard hooks (anti-cheat safe).

#### 3. Audio Mixer, Output Switcher, Global Mic Mute & Battery Overlays
- **Per-App Audio Mixer (`audio.rs`)**: native WASAPI `IAudioSessionManager2` volume sliders and mute buttons for every running app, plus device sliders (replaces EarTrumpet).
- **Quick Output Switcher & Global Mic Mute**: 1-click or `Ctrl+Alt+A` toggles default output (`Headphones ⇄ Speakers`) via `IPolicyConfig` COM (replaces SoundSwitch). `Ctrl+Alt+M` mutes your microphone globally and puts a red **`MIC OFF`** badge on the taskbar/in-game overlay.
- **Bluetooth & 2.4 GHz USB HID headset battery monitor**: reads battery % from Windows PnP (`DEVPKEY_Bluetooth_Battery` with strict `DEVPKEY_Device_IsConnected == true` filtering) for Bluetooth headsets and over native USB HID (`usb_headset.rs`, **80 verified PIDs** across SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer + standard HID Battery) for 2.4 GHz dongles, including charging state and low-battery Toast alerts (`5%–50%`, default `20%`).
- **Taskbar Battery Strip + 12h Hover Card (`taskbar_widget.rs`, `battery_history.rs`)**: per-pixel alpha Win32 overlay near the clock (UI Automation tray detection for standard Windows 11 and Windhawk / floating docks) showing mouse, headset, extra Bluetooth devices, and laptop battery with a 12-hour history chart and ETA. Freely draggable in X/Y with 5 background modes (`Dark`, `Transparent`, `Light`, `Theme Accent`, `Auto`) and `Ctrl+Alt+B` toggle.
- **Independent Draggable GPU Temp / CPU / RAM Overlay (`telemetry.rs`)**: separate standalone Win32 layered overlay showing opt-in **NVIDIA GPU Temperature (°C)** via dynamic `nvml.dll` (zero kernel drivers) plus **CPU / RAM %** (`GetSystemTimes` / `GlobalMemoryStatusEx`). Drag it anywhere independently from the Battery Strip (e.g. top-left corner in borderless games) with the same 5 background themes.
- **Native Windows Taskbar numeric battery icons**: optional crisp numeric icons rendered in Rust inside the Windows system tray.

#### 4. Per-Game Auto-Profiles, Honest Game Mode & DDC/CI Monitor Brightness
- **Per-Game Auto-Profiles (`game_profiles.rs`)**: event-driven `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` watcher (0% idle CPU, zero polling) with a running visible app picker. Launching or focusing a game automatically switches keyboard RGB profile (`P1`/`P2`/`P3`), external monitor brightness, Windows Power Plan, default audio output, and Xbox 360 / DS4 gamepad emulation, then restores your desktop settings when you exit.
- **Honest Game Mode (`game_mode.rs`)**: native `powrprof.dll` Power Plan switcher (`Balanced`, `High Performance`, `Power Saver`, `Ultimate`) plus a 1-click **Sticky Keys / Filter Keys** popup killer (`SystemParametersInfoW`). No fake "RAM boosters".
- **External Monitor Brightness & Contrast (`monitor.rs`)**: native `dxva2.dll` DDC/CI control for brightness (`VCP 0x10`) and contrast (`VCP 0x12`) across connected monitors (replaces Twinkle Tray / Monitorian, zero extra crates).

#### 5. Unified Hub & Tools Tab (`#navHub`)
- Groups **Devices**, **Monitors**, **Tester**, **Games**, **OpenRGB**, and auto-hiding **Gamepad** into one clean topbar tab (**Hub & Tools**) with an internal segmented sub-tab bar, keeping topbar device tiles spacious so names never truncate.
- Built-in TCP client for **OpenRGB SDK Server** (`127.0.0.1:6742`).
- **Split 2-Color mode** for multi-LED OpenRGB devices (left half = Color 1, right half = Color 2).
- **One-click `SYNC ALL`** to sync ASUS TUF, Motospeed/EVision, Attack Shark, 84 native RGB PIDs, and OpenRGB devices together.
- **Auto-detect**: unplug a mouse, headset, or gamepad and its tab/tile disappears automatically; plug it back in and it returns.

#### 6. Gamepad Tester, Calibration, Gyroscope & Xbox 360 / DualShock 4 Emulation
- **XInput + DirectInput (`joyGetPosEx`) reader** (`gamepad.rs`): works with Xbox, PlayStation, Switch Pro, and generic USB/Bluetooth gamepads, with DirectInput layout presets (`generic`, `ps_dinput`, `playstation`, `swapped_zr`, `swapped_z`).
- **Pure-Rust `ViGEmBus` emulation** (`vigem.rs`, zero C++ deps): turn any generic or DirectInput gamepad into a virtual **Xbox 360** or **DualShock 4** controller (including DS4 touchpad click) so it works out of the box in modern PC games. Unplugs the virtual controller cleanly on exit.
- **Photorealistic SVG controllers & live tester**: 3D-shaded inline SVG visuals (Xbox Series X|S Carbon Black and PlayStation DualShock 4 / DualSense Jet Black with interactive lightbar and 2-finger multitouch touchpad), 2D stick drift/circularity canvases, and simple mode + collapsible Advanced settings.
- **Calibration & tuning**: radial inner/outer/anti-deadzone, stick response curves (`Linear`, `Precision`, `Aggressive`, custom gamma), trigger deadzone & hair-trigger, and rumble test.
- **USB HID IMU Gyroscope & Touchpad**: native DualShock 4, DualSense, and Nintendo Switch Pro gyro with calibration, `SendInput` mouse-delta aim, and right-stick mixing; plus 2-finger multitouch touchpad and physical click reading on Sony DS4/DualSense.
- **Efficient runtime & auto-hide**: runs emulation at 250 Hz and live tester updates at 60 Hz with **0% idle CPU** on a `Condvar`. `get_overview` and `get_presence` exclude DeviceHUB's own virtual ViGEm slot, hiding the Gamepad sub-tab completely when no physical gamepad is connected.

---

### Hardware Verification Status

> **v2.0.0 Verification Note:** All **249** Rust unit tests (`0` Clippy warnings) and **14/14** automated `T01–T14` DOM/VM simulation checks against the production Control Center UI pass. Physical multi-OS WebView (`WebView2` / `WebKitGTK` / `WKWebView`) and live USB/HID bench re-verification for the new v2.0.0 UI flows are tracked separately from automated simulation.

| Device / Subsystem | Status | Notes |
| --- | --- | --- |
| Per-Game Auto-Profiles & Honest Game Mode (`game_profiles.rs`, `game_mode.rs`) | Verified by unit tests; Win32 native | Event-driven `SetWinEventHook` watcher, `powrprof.dll` power plans, Sticky/Filter Keys toggle (**73** Tauri IPC commands total, **249** unit tests) |
| External Monitor DDC/CI (`monitor.rs`) | Verified by unit tests; Win32 native | `dxva2.dll` brightness (`VCP 0x10`) & contrast (`VCP 0x12`), zero extra crates |
| Raw Input Tester (`input_tester.rs`) | Verified by unit tests; Win32 native | `WM_INPUT` 8000 Hz mouse polling, double-click (<80 ms), ANSI NKRO & chatter (<35 ms); zero keyboard hooks |
| Telemetry Overlay (`telemetry.rs`, `taskbar_widget.rs`) | Verified by unit tests; Win32 native | Dynamic `nvml.dll` GPU °C (opt-in, zero kernel drivers) + CPU/RAM % standalone draggable overlay |
| Screen Sync Ambilight (`screen_sync.rs`) | Verified by unit tests; GDI native | 16×9 downscaled sampler (~15 FPS, <0.3% CPU, sleeps when off) |
| Native Motherboard SMBIOS Detection (`system.rs`) | Verified by unit tests; Win32 native | Reads `BaseBoardManufacturer` & `BaseBoardProduct` from `HKLM\HARDWARE\DESCRIPTION\System\BIOS`; interactive ATX `#mbSvg` view |
| ASUS TUF Keyboard & Charge Limit (`\\.\ATKACPI`) | Verified on hardware | Direct Win32 `DeviceIoControl` RGB, brightness, power states & 60/80/100% battery charge limit (`DEVS 0x00120057`) |
| Universal Windows Mouse & Peripheral Scanner (`win_mouse.rs`) | Verified by unit tests; Win32 native | Any mouse pointer speed, acceleration, scroll lines, double-click speed & HID/ACPI inventory |
| Gamepad Suite (`gamepad.rs`, `vigem.rs`) | Verified by unit tests; hardware check pending for some controllers | XInput + DirectInput reader, pure-Rust ViGEmBus X360/DS4 emulation, DS4/DualSense/Switch Pro IMU gyro, DS4/DualSense 2-finger touchpad |
| Modular Native RGB Drivers (`src-tauri/src/drivers/`) | Verified by OpenRGB protocol spec / golden-byte tests; hardware check pending | **84 PIDs** — **Logitech G** (26: 19 mice, 7 headsets), **Razer** (37: 35 mice, 2 headsets), **Redragon** (12 mice), **HyperX Pulsefire** (7 mice), **SteelSeries Rival 3** (2 mice); zero OpenRGB required |
| Motospeed / EVision USB RGB Keyboards (`0x0C45` / `0x320F`, `UsagePage 0xFF1C`) | Verified by OpenRGB protocol spec / tests; hardware check pending | **14 verified PIDs**, 15 EVision lighting modes, color/random, brightness (`0–4`), speed (`0–5`), direction; Sinowealth `0x258A` intentionally excluded for safety |
| Attack Shark X11 (`VID 0x1D57`) | Verified on hardware | USB HID DPI, polling, buttons, lighting & battery |
| Attack Shark X6 / X3 / X3 Max / M3 | Verified by spec/code | Shared PAW3311/HID report protocol |
| A4Tech Bloody (`VID 0x09DA`) | Verified by spec/code | Feature Report `0x07` backlight control (`A70/A80/A90/V/R/AL/J`) |
| Bluetooth Headsets (`DEVPKEY_Bluetooth_Battery`) | Verified on hardware | *realme Buds T310* (zero-PowerShell native Win32 SetupAPI) |
| 2.4 GHz USB HID Headsets (`usb_headset.rs`) | Verified by spec/code | **80 PIDs** — SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer & standard HID Battery |
| Windows Audio / Per-App Mixer / Peak Meter | Verified on hardware | Native COM WASAPI volume, mute, per-app sessions, `IPolicyConfig` output switch, global mic mute & audio-reactive pulse |
| OpenRGB SDK (`127.0.0.1:6742`) | Verified by spec/code | Protocol parser unit-tested against golden fixtures |

### Security & Telemetry Notes
- **Zero-PowerShell native Win32 polling:** Bluetooth battery levels, audio endpoints, peak metering, monitor DDC/CI, power plans, single-instance locking, and Windows autostart use native Win32/COM/Registry APIs (`SetupAPI`, `WASAPI`, `dxva2.dll`, `powrprof.dll`, `RegSetValueExW`) without spawning PowerShell.
- **SHA-256 OTA verification:** Releases include `DeviceHUB.exe.sha256` (legacy `ASUSlightHub.exe.sha256` fallback supported); the in-app updater validates official GitHub HTTPS URLs and verifies SHA-256 checksums with atomic `.exe.old` swap and rollback on failure. See [SECURITY.md](SECURITY.md) for details.

### Download & Build
- **Ready-to-run releases (Windows + Linux + macOS CI & Releases):** download from [Releases](https://github.com/FafuckTuf/DeviceHUB/releases) (every artifact ships with a `.sha256` checksum):
  - **Windows 10/11:** portable `DeviceHUB.exe` (~4.5 MB).
  - **Linux x64 (Full Support):** `.AppImage` and `.deb`. For non-root USB HID and `/dev/uinput` access, install [`docs/99-devicehub.rules`](docs/99-devicehub.rules) into `/etc/udev/rules.d/` and reload udev (`sudo udevadm control --reload-rules && sudo udevadm trigger`).
  - **macOS Apple Silicon (Stage 1 Preview):** `.dmg` (USB HID peripherals, OpenRGB, `osascript` audio/mic, `pmset`/`ioreg` batteries, LaunchAgent autostart).
- **Build from source (Windows 10/11 + Rust MSVC >= 1.88 + VS Build Tools):**
  ```powershell
  cd src-tauri
  cargo build --release --locked
  ```
  Output: `src-tauri\target\release\DeviceHUB.exe`.

---

### Roadmap (What's coming next)
The project is actively evolving! Planned future updates include:
- **Macro editor** with custom key sequences and delays.
- [x] **Modular native RGB driver registry** (`src-tauri/src/drivers/`): Logitech G, Razer, Redragon, HyperX Pulsefire, and SteelSeries Rival 3 (84 verified PIDs, shipped in v0.8.0) — more brands coming next.
- **Windows installer (`.msi` / `.exe`)** alongside the portable `.exe`.

---

<a id="русский"></a>
## Русский

### Зачем вообще была сделана эта программа
Если у тебя ноутбук **ASUS TUF**, ты наверняка знаешь эту боль: родной Armoury Crate весит гигабайты, отжирает оперативку и держит в фоне кучу служб просто ради того, чтобы поменять цвет клавиатуры. Лёгкие утилиты вроде G-Helper отличные, но настраивать там подсветку неудобно — маленькие списки, мало гибкости, а периферию (мышку, наушники) приходится крутить вообще в отдельных программах.

**DeviceHUB** (ранее ASUSlightHub) делался для себя как лёгкая и спокойная **панель управления устройствами (Device Control Center)** на **Rust + Tauri v2**. Итоговый файл весит всего **~4.5 МБ** (**249 unit-тестов**, **73 IPC-команды**, **978 ключей локализации** на EN / UA / RU), в трее держит **0% CPU в простое** и заменяет повседневные функции Armoury Crate, G HUB, DS4Windows, EarTrumpet, SoundSwitch, Twinkle Tray и лимит заряда из MyASUS.

---

### Что уже умеет программа (v2.0.1)

#### 0. Спокойный Device Control Center, компактный режим и защита от случайной записи (Новое в v2.0.0)
- **7 постоянных разделов + компактный режим (`overview/compact`) в одном окне**: вместо прыгающей верхней полосы — боковая навигация (`Обзор`, `Устройства`, `RGB-студия`, `Аудио`, `Игровые профили`, `Лаборатория`, `Настройки`), матовая графитовая палитра (контраст `>= 7.64:1` тёмного текста на акцентах во всех 4 темах), поддержка `@media (forced-colors: active)`, `prefers-reduced-motion` и адаптивность вплоть до `840×580` / `<640px`. Компактный режим переключает компоновку без второго WebView и лишней телеметрии CPU/GPU/RAM.
- **Единый инвентарь устройств**: поиск и фильтры (`Все / Управляемые / Только чтение`) для ASUS TUF, Attack Shark, Bloody, Motospeed, Native RGB, мониторов DDC/CI, аудио/гарнитур, геймпадов и найденной HID-периферии с переходом в настройку в 1 клик.
- **Архитектура безопасной записи (`ui/state.js`) и P0-защиты**:
  - **Диалог подтверждения Global Sync (`#modalSyncAll`)** с фокусом на `Отмена` по умолчанию, инвалидацией при изменении списка устройств, честным предупреждением об источнике заряда в режиме `"battery"` у Attack Shark и по-устройственным статусом результата.
  - **Черновики RGB-студии (`#tufApplyBar`) и защита несохранённых правок (`#modalDraftGuard`)**: локальный предпросмотр до записи в контроллер, баннер внешнего конфликта яркости, предупреждение о стробоскопе и блокировка устаревшего индекса OpenRGB при смене host/port.
  - **DPI и изолированные параметры указателя Windows (`devices/pointer`)**: уведомление о квантовании DPI (`777 → 750`), предупреждение о потере ЛКМ, изоляция черновиков при смене модели мыши и честная прямая полярность «Повысить точность указателя» (скрывается на Linux/macOS).
  - **Безопасный импорт конфига и профили игр**: предпросмотр `#modalImportPreview` с экспортом бэкапа до вызова `import_config_json`, предупреждение о дубликате `.exe` и явное раскрытие поведения монитора/аудио до сохранения, старт/стоп захвата в Test Lab и несохраняемый флаг отката к прежнему интерфейсу (`__DEVICEHUB_CONTROL_CENTER__`).

#### 1. Материнская плата (ATX SVG), ASUS TUF (`\\.\ATKACPI`), Motospeed / EVision и Screen Sync
- **Нативное определение материнской платы и интерактивная ATX-схема**: программа читает `BaseBoardManufacturer` и `BaseBoardProduct` напрямую из `HKLM\HARDWARE\DESCRIPTION\System\BIOS` (фильтруя заглушки OEM и нормализуя бренды вроде ASUS, GIGABYTE, MSI, ASRock, Lenovo, HP, Dell, Acer). На главном экране по умолчанию отображается портретная ATX (`380×440`, пропорции 244×305 мм) интерактивная RGB-схема платы (`#mbSvg` — кожух Rear I/O, радиаторы VRM, сокет CPU, 4 вертикальных слота DDR5 RGB RAM, радиатор M.2 NVMe с названием обнаруженной модели, усиленный PCIe x16, аудиотракт, RGB-эмблема чипсета и коннектор 5V ARGB). На ноутбуках ASUS TUF с `\\.\ATKACPI` доступен компактный переключатель `Motherboard | Keyboard`; на настольных ПК без TUF ACPI клавиатура ноутбука не показывается.
- **Работает напрямую через системный драйвер ASUS** (`DeviceIoControl`) — без Armoury Crate и лишних фоновых служб.
- **Лимит заряда батареи ASUS (`60% / 80% / 100%`)**: прямое управление через `\\.\ATKACPI` (`DEVS 0x00120057`) без установки MyASUS (автоматически восстанавливается при старте).
- **Нативная поддержка USB HID клавиатур Motospeed / EVision** (`0x0C45` / `0x320F`, `UsagePage 0xFF1C`): **14 проверенных PID**, 15 режимов EVision, выбор цвета/случайного цвета, яркость (`0–4`), скорость (`0–5`) и направление (`0/1`). Sinowealth (`0x258A`) намеренно исключён ради безопасности.
- **Дизайн в духе Gigabyte RGB Fusion 2.0**: круглое цветовое колесо HSV, живая SVG-схема клавиатуры, ввод `R / G / B` и `HEX`, **11 готовых пресетов** (+ до 24 своих), **4 темы интерфейса** (`Fusion Orange`, `Cyber Cyan`, `ROG Crimson`, `Stealth Violet`), **переключатель языка (UA / RU / EN)** и **3 быстрых профиля (P1 / P2 / P3)**.
- **Плавная яркость от 0% до 100% (шаг 1%)**: аппаратные уровни ASUS TUF + плавное масштабирование RGB — можно выставить 15%, 40%, 50%, 75% и любое другое значение.
- **Эффекты, двухцветные переливы, Audio Pulse и Screen Sync**:
  - Аппаратные: `Static`, `Pulse` (дыхание), `Flash` (стробоскоп), `Color Cycle`, `Off`.
  - Программные двухцветные и статус: `Dual Fade`, `Dual Pulse` и `Battery Level` — плавный перелив, чередование между **Цветом 1** и **Цветом 2** или градиент заряда батареи ноутбука.
  - **Audio Pulse (аудио-реактивная подсветка)**: пульсация клавиатуры в реальном времени в такт музыке и звукам в играх (через Windows WASAPI; при переключении на обычные режимы фоновый поток полностью засыпает с 0% CPU).
  - **Screen Sync / Ambilight (`screen_sync.rs`)**: лёгкий GDI-сэмплер экрана 16×9 (~15 FPS, <0.3% CPU, полностью засыпает в неактивном режиме) с экспоненциальным сглаживанием и усилением насыщенности.
- **Автозапуск, обновления, бэкап конфига и настраиваемые хоткеи**: **автозапуск с Windows** в один клик, тихая и ручная **проверка обновлений с GitHub (SHA-256 OTA)**, режимы питания (`Awake / Boot / Sleep / Shutdown`), **экспорт/импорт настроек в JSON** и **6 глобальных хоткеев**, которые можно переназначить или отключить прямо в Настройках без перезапуска (`Ctrl+Alt+Up/Down`, `Ctrl+Alt+L`, `Ctrl+Alt+B`, `Ctrl+Alt+M`, `Ctrl+Alt+A`).

#### 2. Игровые мышки (универсальный режим, Attack Shark, Bloody и тестер 8000 Гц)
- **Universal Native Mode (любая мышь)** (`win_mouse.rs`): настройка скорости указателя Windows (`1–20`), акселерации (Enhance Pointer Precision), строк прокрутки колеса (`1–20`) и интервала двойного клика (`200–900 мс`) напрямую через Win32 (`SystemParametersInfoW` / `SetDoubleClickTime`).
- **Сканер подключённой периферии и Smart Auto-Tab**: автоматический поиск ACPI и USB HID устройств (мыши, клавиатуры, гарнитуры, геймпады) с дедупликацией по `(VID, PID)` и определением уровня поддержки (`native_rgb`, `native_mouse`, `native_battery`, `openrgb_ready`, `windows_native`).
- **Модульные нативные RGB-драйверы (`src-tauri/src/drivers/`) — без OpenRGB**: **84 проверенных PID** для **Logitech G** (26), **Razer** (37), **Redragon** (12), **HyperX Pulsefire** (7) и **SteelSeries Rival 3** (2), с управлением во вкладке **Устройства** и поддержкой **`SYNC ALL`**.
- Нативная работа по USB HID со всей линейкой **Attack Shark** (**X11, X6, X3, X3 Max, M3**) и **мышками A4Tech Bloody** (`VID 0x09DA`: **A80, A70, A90, A60, V5/V7/V8/V8M, R3/R7/R8/R70, AL9/AL90, J95S** и др.) — без тяжёлого фирменного софта Bloody 7.
- Поддержка **других RGB-устройств** (Corsair, Ajazz и др.) через встроенный **OpenRGB SDK**.
- **6 уровней DPI в UI (до 8 в протоколе, 50–26 000 DPI)** с индивидуальным цветом, Polling Rate (`125 / 250 / 500 / 1000 Гц`), LOD (`1 / 2 / 3 мм`), Angle Snapping, Motion Sync, Ripple Control, Debounce (`4–50 мс`), таймеры сна и **переназначение кнопок** (HID Report `0x08`).
- **Raw Input тестер железа (`input_tester.rs`)**: Win32 `WM_INPUT` тестер частоты опроса мыши до **8000 Гц** (текущая / пик / средняя) с настраиваемым **детектором дабл-клика (`20–150 мс`, по умолчанию `<80 мс`)** и советами по Debounce, плюс интерактивный ANSI **тестер NKRO и дребезга свитчей (<35 мс)**. В закрытом виде 0% CPU и ноль клавиатурных хуков (безопасно для античитов).

#### 3. Микшер по приложениям, переключение вывода, Mute микрофона и оверлеи
- **Микшер громкости по приложениям (`audio.rs`)**: нативный WASAPI `IAudioSessionManager2` с отдельными ползунками и Mute для каждого приложения (заменяет EarTrumpet).
- **Переключение вывода звука и глобальный Mute микрофона**: 1 клик или `Ctrl+Alt+A` переключает вывод (`Наушники ⇄ Колонки`) через `IPolicyConfig` COM (заменяет SoundSwitch). `Ctrl+Alt+M` глушит микрофон по всей системе и показывает красный значок **`MIC OFF`** в оверлее на панели задач и в играх.
- **Заряд Bluetooth и 2.4 GHz USB HID гарнитур**: чтение заряда из Windows (`DEVPKEY_Bluetooth_Battery` со строгим фильтром `DEVPKEY_Device_IsConnected == true`) и нативных USB HID донглов (`usb_headset.rs`: **80 проверенных PID** для SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer и стандартный HID Battery), статус зарядки и Toast-уведомления при низком заряде (`5%–50%`, по умолчанию `20%`).
- **Виджет заряда возле часов + карточка 12h (`taskbar_widget.rs`, `battery_history.rs`)**: Win32-оверлей с UI Automation (работает на стандартной Windows 11 и с Windhawk / док-панелью) для мышки, гарнитуры, Bluetooth-устройств и батареи ноутбука с 12-часовым графиком и прогнозом. Перетаскивается по X/Y, 5 тем фона (`Тёмный`, `Прозрачный`, `Светлый`, `Цвет темы`, `Авто`) и быстрый показ по `Ctrl+Alt+B`.
- **Независимый оверлей температуры GPU, CPU и RAM (`telemetry.rs`)**: отдельный Win32-оверлей с опциональной **температурой NVIDIA GPU (°C)** через динамическую `nvml.dll` (без kernel-драйверов) и загрузкой **CPU / RAM %** (`GetSystemTimes` / `GlobalMemoryStatusEx`). Позиционируется полностью независимо от полоски заряда (например, в левом верхнем углу в borderless-играх) с теми же 5 темами фона.
- **Цифровые иконки заряда в трее Windows**: опциональные иконки с цифрой заряда отдельно для гарнитуры и мышки в системном трее.

#### 4. Автопрофили под игры, честный Game Mode и яркость мониторов DDC/CI
- **Автопрофили для игр (`game_profiles.rs`)**: событийный наблюдатель `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` (0% CPU в простое, без polling) со списком запущенных видимых окон. При запуске или фокусе на игре сам переключает RGB-профиль клавиатуры (`P1`/`P2`/`P3`), яркость внешнего монитора, схему питания Windows, аудиовывод и эмуляцию геймпада Xbox 360 / DS4, а после выхода возвращает обычные настройки.
- **Честный Game Mode (`game_mode.rs`)**: нативный переключатель схем питания `powrprof.dll` (`Balanced`, `High Performance`, `Power Saver`, `Ultimate`) и отключение всплывающих окон **Sticky Keys / Filter Keys** в один клик (`SystemParametersInfoW`). Без фиктивных «ускорителей ОЗУ».
- **Яркость и контрастность внешних мониторов по DDC/CI (`monitor.rs`)**: нативное управление через `dxva2.dll` (`VCP 0x10` / `VCP 0x12`) без лишних зависимостей (заменяет Twinkle Tray / Monitorian).

#### 5. Единая вкладка Hub & Tools (`#navHub`)
- Собирает **Устройства**, **Мониторы**, **Тестер**, **Игры**, **OpenRGB** и автоскрываемый **Геймпад** в одну аккуратную вкладку верхней панели (**Hub & Tools**) с внутренним сегментированным переключателем подвкладок — плитки устройств не обрезаются и не теснятся.
- Встроенный лёгкий клиент **OpenRGB SDK** (`127.0.0.1:6742`) — если поменяешь мышку, наушники или добавишь LED-ленту, программа подхватит их без переписывания кода.
- **Режим Split 1 + 2**: для многозонных устройств OpenRGB можно покрасить левую половину в Цвет 1, а правую — в Цвет 2.
- **Кнопка `SYNC ALL`**: синхронизирует подсветку ASUS TUF, Motospeed/EVision, Attack Shark, 84 нативных RGB PID и устройств OpenRGB в один клик.
- **Авто-детекция**: отключил мышку, гарнитуру или геймпад — вкладка/плитка исчезла; подключил обратно — сразу появилась.

#### 6. Тестер геймпадов, калибровка, гироскоп и эмуляция Xbox 360 / DualShock 4
- **Чтение XInput и DirectInput (`joyGetPosEx`)** (`gamepad.rs`): поддержка Xbox, PlayStation, Switch Pro и любых универсальных USB/Bluetooth-геймпадов с пресетами раскладок DirectInput (`generic`, `ps_dinput`, `playstation`, `swapped_zr`, `swapped_z`).
- **Эмуляция `ViGEmBus` на чистом Rust** (`vigem.rs`, без C++-зависимостей): превращает обычный или DirectInput-геймпад в виртуальный **Xbox 360** или **DualShock 4** (включая клик тачпада DS4), чтобы он без проблем работал в современных ПК-играх. При выходе виртуальный контроллер корректно отключается.
- **Реалистичные SVG-контроллеры и тестер**: 3D-затенённые встроенные SVG-модели (Xbox Series X|S Carbon Black и PlayStation DualShock 4 / DualSense Jet Black с интерактивной подсветкой и 2-пальцевым тачпадом), 2D-холсты проверки дрифта/круговости стиков, простой режим и сворачиваемые расширенные настройки.
- **Калибровка и кривые**: радиальные inner/outer/anti-deadzone, кривые отклика стиков (`Linear`, `Precision`, `Aggressive`, своя gamma), мёртвая зона и hair-trigger для курков, тест вибрации.
- **USB HID IMU-гироскоп и тачпад**: нативная работа с гироскопом DualShock 4, DualSense и Nintendo Switch Pro (калибровка, прицеливание мышью через `SendInput` и подмешивание к правому стику), а также 2-пальцевый мультитач-тачпад и клик на Sony DS4/DualSense.
- **Экономичный рантайм и автоскрытие**: эмуляция работает на 250 Гц, поток тестера — на 60 Гц, в простое — **0% CPU** на `Condvar`. `get_overview` и `get_presence` не считают собственный виртуальный слот ViGEm, поэтому подвкладка геймпада полностью скрывается, когда физические контроллеры отключены.

---

### Статус проверки на железе

> **Примечание о проверке v2.0.0:** Все **249** Rust unit-тестов (`0` предупреждений Clippy) и **14/14** автоматических проверок симуляции `T01–T14` на реальных файлах Control Center UI пройдены успешно. Физическая стендовая перепроверка новых UI-сценариев в живых окнах WebView (`WebView2` / `WebKitGTK` / `WKWebView`) и на реальном USB/HID-железе по-прежнему ведётся отдельно от симуляции.

| Устройство / подсистема | Статус | Примечание |
| --- | --- | --- |
| Автопрофили для игр и Game Mode (`game_profiles.rs`, `game_mode.rs`) | Проверено тестами; нативный Win32 | Событийный `SetWinEventHook`, схемы питания `powrprof.dll`, Sticky/Filter Keys (всего **73** команды Tauri IPC, **249** unit-тестов) |
| Внешние мониторы DDC/CI (`monitor.rs`) | Проверено тестами; нативный Win32 | `dxva2.dll` яркость (`VCP 0x10`) и контрастность (`VCP 0x12`), без лишних зависимостей |
| Raw Input тестер (`input_tester.rs`) | Проверено тестами; нативный Win32 | `WM_INPUT` 8000 Гц, дабл-клик (<80 мс), ANSI NKRO и дребезг (<35 мс); ноль клавиатурных хуков |
| Оверлей телеметрии (`telemetry.rs`, `taskbar_widget.rs`) | Проверено тестами; нативный Win32 | Динамическая `nvml.dll` (GPU °C без драйверов ядра) + CPU/RAM %, независимая позиция |
| Screen Sync Ambilight (`screen_sync.rs`) | Проверено тестами; нативный GDI | Сэмплер 16×9 (~15 FPS, <0.3% CPU, спит когда выключен) |
| Нативное определение материнской платы (`system.rs`) | Проверено тестами; нативный Win32 | Читает `BaseBoardManufacturer` и `BaseBoardProduct` из `HKLM\HARDWARE\DESCRIPTION\System\BIOS`; интерактивная ATX-схема `#mbSvg` |
| Клавиатура ASUS TUF и лимит заряда (`\\.\ATKACPI`) | Проверено на железе | Прямой Win32 `DeviceIoControl` (цвет, яркость, режимы питания, лимит 60/80/100% через `DEVS 0x00120057`) |
| Универсальные настройки мыши и сканер периферии (`win_mouse.rs`) | Проверено тестами; нативный Win32 | Скорость курсора, акселерация, прокрутка, двойной клик для любой мыши и инвентарь HID/ACPI |
| Геймпад (`gamepad.rs`, `vigem.rs`) | Проверено тестами; часть контроллеров ожидает проверки на железе | XInput + DirectInput, ViGEmBus X360/DS4 на чистом Rust, гироскоп DS4/DualSense/Switch Pro, 2-пальцевый тачпад DS4/DualSense |
| Модульные нативные RGB-драйверы (`src-tauri/src/drivers/`) | Проверено по спецификации OpenRGB / golden-byte тестам; ожидает проверки на железе | **84 PID** — **Logitech G** (26: 19 мышей, 7 гарнитур), **Razer** (37: 35 мышей, 2 гарнитуры), **Redragon** (12 мышей), **HyperX Pulsefire** (7 мышей), **SteelSeries Rival 3** (2 мыши); без OpenRGB |
| USB RGB клавиатуры Motospeed / EVision (`0x0C45` / `0x320F`, `UsagePage 0xFF1C`) | Проверено по спецификации OpenRGB / тестам; ожидает проверки на железе | **14 проверенных PID**, 15 режимов подсветки EVision, цвет/случайный, яркость (`0–4`), скорость (`0–5`), направление; Sinowealth `0x258A` намеренно исключён ради безопасности |
| Attack Shark X11 (`VID 0x1D57`) | Проверено на железе | USB HID DPI, polling rate, кнопки, подсветка и заряд |
| Attack Shark X6 / X3 / X3 Max / M3 | Проверено по спецификации/коду | Общий протокол PAW3311 / HID-отчётов |
| A4Tech Bloody (`VID 0x09DA`) | Проверено по спецификации/коду | Управление подсветкой через Feature Report `0x07` |
| Bluetooth-гарнитуры (`DEVPKEY_Bluetooth_Battery`) | Проверено на железе | *realme Buds T310* (нативный Win32 SetupAPI без PowerShell) |
| 2.4 GHz USB HID гарнитуры (`usb_headset.rs`) | Проверено по спецификации/коду | **80 PID** — SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer и стандартный HID Battery |
| Аудио Windows / микшер по приложениям / Peak Meter | Проверено на железе | Нативный COM WASAPI (громкость, Mute, сессии приложений, переключение вывода `IPolicyConfig`, глобальный Mute микрофона, Audio Pulse) |
| OpenRGB SDK (`127.0.0.1:6742`) | Проверено по спецификации/коду | Парсер протокола покрыт тестами по фикстурам |

### Безопасность и нативный Win32-опрос
- **Без PowerShell:** опрос заряда Bluetooth-гарнитур, аудио-устройств, Audio Pulse, DDC/CI мониторов, схем питания, single-instance и автозапуск работают напрямую через нативные API Windows (`SetupAPI`, `WASAPI`, `dxva2.dll`, `powrprof.dll`, реестр Win32).
- **Проверка SHA-256 в OTA:** релизы публикуются с `DeviceHUB.exe.sha256` (с обратной совместимостью для `ASUSlightHub.exe.sha256`); встроенный апдейтер проверяет официальные HTTPS-ссылки GitHub и контрольную сумму SHA-256 с атомарной заменой и откатом `.exe.old` при ошибке. Подробности в [SECURITY.md](SECURITY.md).

### Как скачать или собрать самому
- **Готовые сборки (CI и релизы для Windows + Linux + macOS):** скачай в разделе [Releases](https://github.com/FafuckTuf/DeviceHUB/releases) (все файлы публикуются с `.sha256`):
  - **Windows 10/11:** портативный `DeviceHUB.exe` (~4.5 МБ).
  - **Linux x64 (полная поддержка):** `.AppImage` и `.deb`. Для доступа к USB HID и `/dev/uinput` без root установите [`docs/99-devicehub.rules`](docs/99-devicehub.rules) в `/etc/udev/rules.d/` и перезагрузите udev (`sudo udevadm control --reload-rules && sudo udevadm trigger`).
  - **macOS Apple Silicon (Stage 1 превью):** `.dmg` (USB HID периферия, OpenRGB, аудио/микрофон через `osascript`, батареи `pmset`/`ioreg`, автозапуск LaunchAgent).
- **Если хочешь собрать из исходников (Windows 10/11 + Rust MSVC >= 1.88 + VS Build Tools):**
  ```powershell
  cd src-tauri
  cargo build --release --locked
  ```
  Готовый файл появится тут: `src-tauri\target\release\DeviceHUB.exe`.

> **Совет:** если подсветка клавиатуры ASUS не меняется, отключи в Windows *«Динамическое освещение» (Dynamic Lighting)* и останови фоновые службы Armoury Crate (например, через G-Helper → Extra).

---

### Что будет в следующих обновлениях (План развития)
Программа будет и дальше дорабатываться. В будущих версиях планируется:
- **Полноценный редактор макросов** с задержками и комбинациями клавиш.
- [x] **Модульная архитектура нативных RGB-драйверов** (`src-tauri/src/drivers/`): Logitech G, Razer, Redragon, HyperX Pulsefire и SteelSeries Rival 3 (84 проверенных PID, добавлено в v0.8.0) — далее поддержка новых брендов.
- **Установщик (`.exe` / `.msi`)** в дополнение к портативному `.exe`.

Если нашли баг, хотите поддержку своей мышки/гарнитуры или есть идеи по улучшению — смело открывайте **Issue** или **Pull Request**!

---

## License

**GNU General Public License v3.0 (GPL-3.0)** — see [LICENSE](LICENSE).
Any modified or redistributed versions of this software must also remain open-source under GPL-3.0.
