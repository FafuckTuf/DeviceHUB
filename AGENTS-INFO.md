# AGENTS-INFO.md — Технический справочник DeviceHUB

> Полный технический справочник для AI-агентов, coding-харнесов и разработчиков.
> Точки автоподхвата харнесами: [AGENTS.md](./AGENTS.md) и [CLAUDE.md](./CLAUDE.md) (оба автоматически подключают этот файл).
> Актуально для **DeviceHUB v2.0.0** (Device Control Center & Compact Mode по [`docs/DeviceHUB_UI_UX_REDESIGN_PLAN.md`](./docs/DeviceHUB_UI_UX_REDESIGN_PLAN.md), Windows + Full Linux + macOS Stage 1, ранее **ASUSlightHub**).

---

## 1. Общая сводка проекта

| Параметр | Значение |
|---|---|
| Название / crate | `DeviceHUB` (`device-hub`, bin `DeviceHUB`, lib `device_hub_lib`) |
| Версия | `2.0.0` (единственный источник: `src-tauri/Cargo.toml`) |
| Платформа | **Windows** (полная Win32/COM/ACPI/ViGEmBus), **Linux** (sysfs/PipeWire/PulseAudio/ddcutil/`/dev/uinput`/AppImage/deb + `docs/99-devicehub.rules`), **macOS** (Apple Silicon Stage 1 preview: USB HID, OpenRGB, Core/osascript audio, LaunchAgent) |
| Стек | Rust (`edition = "2021"`, `rust-version = "1.88"`) + Tauri v2 + Vanilla HTML/CSS/JS (без бандлера для десктоп-UI) |
| Лицензия | `GPL-3.0-only` |
| Identifier | `io.github.devicehub` |
| Репозиторий | `https://github.com/FafuckTuf/DeviceHUB` (OTA-валидатор также принимает legacy `FafuckTuf/ASUSlightHub`) |
| Артефакт | Один портативный `src-tauri/target/release/DeviceHUB.exe` — ~**4.5 MB** |
| Release profile | `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true` |
| IPC-команды | **73** `#[tauri::command]` эндпоинта (без breaking-изменений в v2.0.0) |
| Покрытие тестами | **249** Rust unit-тестов (`cargo test --locked`: **247** lib + **2** bin в `src/main.rs`), 0 failures; **14/14** автопроверок симуляции `T01–T14` для UI |
| Static analysis | 0 предупреждений Clippy под `-D warnings -W clippy::undocumented_unsafe_blocks` (Windows, Linux, macOS) |
| Локализация | 3 языка (`uk`, `ru`, `en`), по **978** ключей в `ui/i18n/{uk,ru,en}.json` (0 diff, 0 Cyrillic в `en.json`, `state.js` и `app.js`, 0 неиспользуемых ключей) |
| Гигиена UI | **0** `innerHTML` в `ui/`, **0** `var`, **0** `transition: all` в `ui/styles.css` |

### Ключевые правила для агентов и харнесов
- **Не изменять** сырые байты HID/ACPI/OpenRGB/ViGEm-пакетов без реального захвата трафика с устройства и синхронного обновления golden-byte тестов.
- **Zero-bloat**: держать размер `DeviceHUB.exe` около **~4.5 MB**. Перед добавлением любой зависимости, увеличивающей бинарник более чем на **0.5 MB**, обязательно оценить и сообщить дельту размера.
- **Zero `innerHTML`**: во всём `ui/app.js` **0** вхождений `innerHTML`; DOM строится только через `createElement` / `DocumentFragment` / `replaceChildren` / `textContent`.
- **Безопасность `unsafe` и Win32**: любой блок `unsafe` (и `unsafe impl`) обязан иметь комментарий `// SAFETY:` с доказательством инвариантов (проверяется в CI через `-W clippy::undocumented_unsafe_blocks`). Все GDI-объекты восстанавливаются через `SelectObject(hdc, prev)` до `DeleteObject`. Все системные DLL (`dxva2.dll`, `nvml.dll`) загружаются строго по абсолютным путям (`%SystemRoot%\System32\...` / `%ProgramFiles%\NVIDIA Corporation\NVSMI\...`).
- **Не запускать PowerShell для опроса железа**: батарея гарнитуры читается нативно через Win32 SetupAPI + USB HID, гарнитура определяется через WASAPI `FormFactor`, автозапуск и BIOS-модель читаются через Win32 Registry API, схемы питания через `powrprof.dll`, мониторы через `dxva2.dll`. (PowerShell вызывается только по абсолютному пути `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe` для Toast-уведомлений, открытия URL и скачивания OTA-ассетов через env-переменные без строковой интерполяции.)
- **CI supply chain**: все third-party GitHub Actions в `.github/workflows/*.yml` закрепляются по полному 40-символьному commit SHA с явными `permissions`, `concurrency` и `timeout-minutes`.

---

## 2. Стек технологий и зависимости

### Cargo (`src-tauri/Cargo.toml`)
- **MSRV**: `rust-version = "1.88"`, `edition = "2021"`, `repository = "https://github.com/FafuckTuf/DeviceHUB"`.
- **Build dependency**: `tauri-build = "2"` (features: `[]`).
- **Core dependencies**:
  - `tauri = { version = "2", features = ["tray-icon"] }` (неиспользуемый `image-png` удалён)
  - `tauri-plugin-global-shortcut = "2"`
  - `serde = { version = "1", features = ["derive"] }`
  - `serde_json = "1"`
  - `hidapi = "2.6"`
  - `dirs = "7"`
  - `log = "0.4"`
  - `url = "2"`
  - `semver = "1"`
  - `sha2 = "0.11"`
- **Windows-only dependency**: `windows = "0.58"` со строго минимальным набором features (**26** шт.):
  - `Win32_Foundation`, `Win32_Security`, `Win32_Storage_FileSystem`, `Win32_System_IO`, `Win32_System_Com`, `Win32_Media_Audio`, `Win32_Media_Audio_Endpoints`, `Win32_UI_Shell_PropertiesSystem`, `Win32_Devices_FunctionDiscovery`, `Win32_System_Com_StructuredStorage`, `Win32_System_Power`, `Win32_System_Registry`, `Win32_Devices_DeviceAndDriverInstallation`, `Win32_Devices_Properties`, `Win32_System_Threading`, `Win32_System_LibraryLoader`, `Win32_UI_WindowsAndMessaging`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_Input_XboxController`, `Win32_Media_Multimedia`, `Win32_System_Ioctl`, `Win32_UI_Shell`, `Win32_UI_HiDpi`, `Win32_UI_Accessibility`, `Win32_Graphics_Gdi`, `Win32_Graphics_Dwm`.

### Tauri config и Capabilities
- `src-tauri/tauri.conf.json`:
  - `frontendDist: "../ui"`, `withGlobalTauri: true`.
  - Окно `main`: `1000×700` (min `840×580`), title `"DeviceHUB — RGB & Peripheral Control"` (используется в `FindWindowW` для single-instance wake!).
  - Строгий CSP: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost; object-src 'none'; base-uri 'self'; form-action 'none'`.
- `src-tauri/capabilities/default.json`:
  - `windows: ["main"]`, `permissions: ["core:default"]` (неиспользуемое `global-shortcut:default` удалено — глобальные хоткеи обрабатываются полностью на стороне Rust).

### Frontend и Landing
- Десктоп-приложение (`ui/`): чистый **Vanilla JS + HTML5 + CSS3** (`ui/index.html`, `ui/state.js`, `ui/app.js`, `ui/styles.css`), без сборщиков, npm и фреймворков. Проверка синтаксиса JS: `node --check ui/state.js` и `node --check ui/app.js`.
- Веб-лендинг (`landing/`): **Vite 6 + React** + plain CSS (`landing/src/`), локализован на EN / UA / RU, деплоится на GitHub Pages через `.github/workflows/deploy-landing.yml`.

---

## 3. Полная карта файлов

### Основные файлы Rust (`src-tauri/src/`) — 10 файлов
| Файл | Строк | Тесты | Назначение и ключевые символы |
|---|---:|---:|---|
| `src-tauri/src/main.rs` | 198 | 2 (bin) | Точка входа. `parse_wait_pid` (`--wait-pid <pid>`), `single_instance` (`SingleInstanceGuard`, `ProcessHandleGuard`, `wait_for_process_exit` через `OpenProcess(PROCESS_SYNCHRONIZE)` + `WaitForSingleObject` до `10_000 ms`, `Local\DeviceHUB_SingleInstance_v1`, `acquire_or_focus_existing(after_ota)` с повтором до `50×100 ms`), вызов `device_hub_lib::run()`. |
| `src-tauri/src/lib.rs` | 1748 | 0 | Инициализация Tauri, `pub mod drivers` / `game_profiles` / `taskbar_widget` / `battery_history`, `ForegroundWatcher` (`handle_foreground_change`, `GameProfileBaseline`), `TaskbarStripRuntime`, `GamepadRuntime`, `TrayMenuHandles` + `TrayRenderCache`, локализация трея/уведомлений через `Language`, 6 настраиваемых глобальных хоткеев (`register_all_hotkeys`, `resolve_hotkey_action`), 3 фоновых потока (мышь HID + гарнитура/BT/ноутбук + телеметрия/микрофон), 3 иконки трея, `invoke_handler!` (**73** команды), чистое завершение (`input_tester`, `game_watcher`, `telemetry_overlay`, `taskbar_widget`, `gamepad_runtime`, `ConfigSaver`, `logging::flush_logs()`). |
| `src-tauri/src/commands.rs` | 3205 | 11 | `AppState`, `lock_unpoisoned`, `compute_hybrid_brightness`, `compute_dual_color`, `resolve_mouse_hardware_lighting`, `sync_mouse_battery_led_if_enabled`, `DualEffectEngine` (вкл. `ScreenSync`), `GamepadRuntime` (с `emulation_gen`), `sanitize_gamepad_config`, `normalize_emulation_target`, `export_config_json` / `import_config_json` (синхронизирует `gamepad_runtime`), все **73** `#[tauri::command]`. |
| `src-tauri/src/taskbar_widget.rs` | 3076 | 2 | `StripBackground` (5 режимов: `dark`, `transparent`, `light`, `accent`, `auto`), `TaskbarWidgetHandle` (Win32 layered оверлей заряда + 12h карточка + красный бейдж **`MIC OFF`**), `TelemetryOverlayHandle` (независимый перетаскиваемый оверлей GPU Temp / CPU / RAM %); восстановление всех GDI `SelectObject`, проверка `GetMessageW <= 0`, `WM_CAPTURECHANGED`, `ComInitGuard`, `shutdown_flag` + `join_handle` + `Drop`, `catch_unwind` вне `RefCell` borrow. |
| `src-tauri/src/config.rs` | 1205 | 13 | `AppConfig`, `HotkeyBindings` (6 настраиваемых хоткеев + `sanitize_hotkey_bindings`), `KeyboardConfig`, `TufPowerFlags`, `ColorPreset`, `SavedMouseConfig`, `GameProfileRule`, настройки геймпада, независимые X/Y координаты Battery Strip и Telemetry Overlay, автомиграция legacy (`ASUSlightHub` → `DeviceHUB`) и v1→v2, бэкап битого JSON (`.bad-*`), атомарная запись, `ConfigSaver`, `export_config_json` / `import_config_json` (лимит 512 KB). |
| `src-tauri/src/game_profiles.rs` | 676 | 5 | `GameProfileRule`, `RunningAppInfo`, `ActiveGameProfileEvent`, `normalize_exe_name`, `sanitize_game_profile_rule`, `match_game_profile`, `list_running_apps`, событийный `ForegroundWatcher` через `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` в потоке с `GetMessageW` (0% idle CPU). |
| `src-tauri/src/traits.rs` | 343 | 7 | `RgbColor` (`lerp`, `scale`, ASCII-safe `from_hex`, `to_hex`), `RgbEffect` (9 режимов вкл. `ScreenSync`, `is_software_dual`, `as_tuf_byte`), `RgbSpeed` (`as_tuf_byte`, `cycle_seconds`), `Language`, `Theme`, `PollingRate` (`TryFrom<u16>`), `TrayDeviceKind`, трейт `RgbController: Send + Sync`. |
| `src-tauri/src/logging.rs` | 290 | 2 | `FileLogger` с динамической ротацией на **1 MB** (`1_048_576` байт: `devicehub.log` → `devicehub.1.log`) в `%APPDATA%\DeviceHUB\logs`, `Once`, немедленный flush для `Warn`/`Error` и panic hook, `logs_dir()`, `init_logging()`, `flush_logs()`. |
| `src-tauri/src/tray_badge.rs` | 279 | 4 | Генератор 32×32 RGBA-иконок заряда (`render_battery_badge(percent, TrayDeviceKind)` + wrapper `render_battery_tray_icon`): пиксельный шрифт 5×7 (`0–100`/`--`), бейдж `M`/`H` 5×5 (colorblind-friendly) и нижняя полоса цвета. |
| `src-tauri/src/battery_history.rs` | 200 | 2 | `BatteryHistoryStore`, `BatteryDeviceKind`, `TaskbarBatteryItem`, `HISTORY_WINDOW_SECS` (12 часов): хранение и расчёт истории заряда и ETA для карточки taskbar widget. |

### Бэкенды (`src-tauri/src/backends/`) — `mod.rs` + 17 модулей
| Файл | Строк | Тесты | Назначение и ключевые символы |
|---|---:|---:|---|
| `src-tauri/src/backends/mod.rs` | 17 | 0 | Реэкспорт 17 модулей бэкендов. |
| `src-tauri/src/backends/usb_headset.rs` | 3278 | 17 | Нативный USB HID бэкенд заряда беспроводных 2.4 GHz гарнитур: **80** проверенных PID в 5 вендорских семействах (SteelSeries: 34, Corsair: 22, Logitech: 17, HyperX: 6, Razer: 1) + стандартный HID `USAGE_BATTERY_STRENGTH = 0x0065` (с поддержкой `0%`), `BatteryParse::ChargingUnknownPercent`, сериализация запросов через `HID_QUERY_LOCK`. |
| `src-tauri/src/backends/gamepad.rs` | 1711 | 17 | XInput + WinMM `joyGetPosEx` (DirectInput) чтение геймпадов; радиальные inner/outer/anti-deadzone; кривые отклика (`Linear`, `Precision`, `Aggressive`, custom gamma); trigger deadzone & hair-trigger; пресеты DirectInput (`generic`, `ps_dinput`, `playstation`, `swapped_zr`, `swapped_z`); USB HID IMU-гироскоп (Sony DS4, DualSense, Nintendo Switch Pro) с калибровкой, `SendInput` mouse-delta aim и подмешиванием к правому стику; 2-пальцевый мультитач-тачпад и клик Sony DS4/DualSense. |
| `src-tauri/src/backends/system.rs` | 1617 | 14 | `APP_VERSION`, `MotherboardInfo` (`BaseBoardManufacturer` & `BaseBoardProduct` из `HKLM\HARDWARE\DESCRIPTION\System\BIOS` с `is_placeholder_smbios_value` в `detect_motherboard` и `detect_system_model`), `windows_system32_dll_path`, `windows_powershell_path`, `windows_explorer_path`, `RegKeyGuard`, нативный Win32 Registry автозапуск, `update_is_installable`, строгие URL-валидаторы, preflight `ensure_exe_dir_writable` (`PROTECTED_DIR:`), потоковый `BufReader` SHA-256 (`verify_exe_file_sha256`), staging + `.exe.old` rollback, `--after-ota --wait-pid <pid>`, `cleanup_ota_artifacts`, `get_laptop_battery_status`, `open_url_in_browser`, `open_vigem_releases_url`. |
| `src-tauri/src/backends/attack_shark.rs` | 1442 | 15 | Нативный USB HID драйвер Attack Shark X11/X6/X3 (`VID 0x1D57`), `HID_CACHE`, `DPI_3311` (8 ступеней `MAX_DPI_STAGES = 8`), `quantize_dpi`, строгая проверка `y_byte == 0x01` для `DPI_MAGIC = 20100`, Feature Reports `0x04`/`0x05`/`0x06`/`0x08` (однобайтовая контрольная сумма по смещению `58`, fallback `default_buttons_raw`, слот DPI Cycle `#6`), grant `0xA0`, event `0x03`. |
| `src-tauri/src/backends/audio.rs` | 1288 | 5 | WASAPI-контроллер (`AudioController`), `ComGuard`, `CoTaskMemString`, микшер по приложениям `IAudioSessionManager2` (`list_audio_app_sessions`, `set_audio_app_volume`, `set_audio_app_mute` с пропуском `!is_system && raw_pid == 0`), UTF-8-безопасный `friendly_app_name_from_exe`, переключение вывода `IPolicyConfig` COM (`set_default_audio_output`, `cycle_default_audio_output`), глобальный Mute микрофона (`is_default_mic_muted`, `toggle_default_mic_mute`), `AudioPeakMeter`. |
| `src-tauri/src/backends/vigem.rs` | 1149 | 11 | Чистый Rust-клиент kernel IOCTL для `ViGEmBus` (без C++-зависимостей): эмуляция виртуального **Xbox 360** или **DualShock 4** (вкл. клик тачпада DS4), чистое отключение при выходе. |
| `src-tauri/src/backends/input_tester.rs` | 1008 | 8 | `InputTesterRuntime` (сериализация `set_enabled`/`shutdown` через `lifecycle: Mutex<()>`), `MouseTesterState`, `MouseTesterSnapshot`: ленивый Win32 `HWND_MESSAGE` + `WM_INPUT` (`RIDEV_INPUTSINK`) Raw Input тестер мыши до **8000 Hz** (live / peak / avg, порог `20..=150 ms`, дефолт `80 ms`) + детектор дабл-клика. 0% CPU и выход потока при выключении, ноль клавиатурных хуков (`WH_KEYBOARD_LL`). |
| `src-tauri/src/backends/openrgb.rs` | 857 | 7 | Zero-dependency TCP-клиент OpenRGB SDK (`OpenRgbClient`), перебор всех `SocketAddr` из `to_socket_addrs()`, согласование `0..=4` (+ пропуск `zone.flags` при `v >= 5`), валидация `pkt_id == PKT_REQUEST_CONTROLLER_COUNT`, `MAX_CONTROLLERS = 256`, `SET_CLIENT_NAME = "DeviceHUB\0"`, single-stream `sync_all_color`, отказ при 0 LED, `set_device_split_color_with_zones`, бинарный парсер `parse_controller_data`. |
| `src-tauri/src/backends/battery.rs` | 744 | 4 | Нативный SetupAPI опрос `DEVPKEY_Bluetooth_Battery` с фильтром `"BTHENUM"` и строгим `should_accept_bt_battery_device` (`DEVPKEY_Device_IsConnected == Some(true)`), `DevInfoGuard`, `query_all_bluetooth_battery_devices`, `query_laptop_battery`, интеграция с `usb_headset.rs`, `select_best_headset_battery`, Toast-уведомления. |
| `src-tauri/src/backends/monitor.rs` | 653 | 6 | `MonitorInfo`, `list_monitors`, `set_monitor_brightness`, `set_monitor_contrast`, `set_all_monitors_brightness`: нативное управление яркостью (`VCP 0x10`) и контрастностью (`VCP 0x12`) внешних мониторов по DDC/CI через абсолютный путь `%SystemRoot%\System32\dxva2.dll`. |
| `src-tauri/src/backends/win_mouse.rs` | 640 | 5 | Universal Native Mode: Win32 `SystemParametersInfoW` / `GetDoubleClickTime` / `SetDoubleClickTime` для любой мыши (`pointer_speed 1..=20`, Enhance Pointer Precision, `wheel_scroll_lines 1..=20`, `double_click_ms 200..=900`) и универсальный сканер ACPI/USB HID периферии (`scan_connected_peripherals`, дедупликация по `(vid, pid)`, приоритет `native_rgb` перед `openrgb_ready`). |
| `src-tauri/src/backends/motospeed.rs` | 634 | 12 | Нативный USB HID драйвер Motospeed / EVision V1 (**14** проверенных PID на `VID 0x0C45`/`0x320F`, `IF 1`, `UsagePage 0xFF1C`), типизированный `MotospeedMode` (15 режимов), гарантированный пакет `end` после успешного `begin`. Sinowealth (`0x258A`) намеренно исключён. |
| `src-tauri/src/backends/telemetry.rs` | 489 | 6 | `SystemTelemetry`, `TelemetryReader`, `compute_cpu_percent`, `bytes_to_gb_tenths`: загрузка `nvml.dll` строго по доверенным абсолютным путям (`%SystemRoot%\System32\nvml.dll`, `%ProgramFiles%\NVIDIA Corporation\NVSMI\nvml.dll`) для температуры NVIDIA GPU (°C, опционально) и расчёт CPU / RAM % через `GetSystemTimes` / `GlobalMemoryStatusEx`. |
| `src-tauri/src/backends/screen_sync.rs` | 459 | 6 | `ScreenSyncSampler`, `smooth_ambilight`: Screen Sync / Ambilight RGB — GDI 16×9 downscaled сэмплер экрана (работает в `DualEffectEngine` с шагом `65 ms` ~15 FPS, <0.3% CPU, сбрасывается и спит при простое) с экспоненциальным сглаживанием (`alpha = 0.30`) и усилением насыщенности (`1.25`). |
| `src-tauri/src/backends/game_mode.rs` | 417 | 3 | Honest Game Mode: нативный переключатель схем питания `powrprof.dll` (`Balanced`, `High Performance`, `Power Saver`, `Ultimate`) и отключение всплывающих окон Sticky Keys / Filter Keys (`SystemParametersInfoW`). |
| `src-tauri/src/backends/bloody.rs` | 408 | 5 | Нативный USB HID драйвер A4Tech Bloody (`VID 0x09DA`, 15 именованных моделей вкл. **Bloody A70 `09DA:1BDD`**), `HID_CACHE`, Feature Report `0x07` (72 байта), строгая проверка заголовка ответа `parse_brightness_response` (`0x07`/`0x11`, уровень `<= 3`). |
| `src-tauri/src/backends/asus_tuf.rs` | 391 | 2 | Нативный IOCTL-драйвер `\\.\ATKACPI` (`AsusTufController`, постоянный `AcpiHandle`, stack-буферы, кэш `ACPI_CONNECTED` и `TUF_KB_MODE`), плюс лимит заряда батареи (`set_battery_charge_limit` — clamp `40..=100`, UI `60/80/100%` через `DEVS 0x00120057`). |

### Модульные нативные RGB-драйверы (`src-tauri/src/drivers/`) — **84** проверенных PID
| Файл | Строк | Тесты | PID | Назначение и протокол |
|---|---:|---:|---:|---|
| `src-tauri/src/drivers/mod.rs` | 174 | 0 | — | Трейт `RgbPeripheralDriver: Send + Sync`, `DriverRegistry`, `NativeRgbDevice`, `NativeRgbRequest`, общий кэш `DRIVER_HID_API`. |
| `src-tauri/src/drivers/razer.rs` | 897 | 8 | **37** | **Razer** (35 мышей + 2 гарнитуры): 91-байтные feature reports (`0x00` report ID + 90-байтный пакет, XOR CRC `[3..89]` → `[89]`), `physical_device_key` + уникальные ID для нескольких устройств одной модели. |
| `src-tauri/src/drivers/logitech.rs` | 701 | 8 | **26** | **Logitech G Lightsync** (19 мышей + 7 гарнитур): 20-байтные HID++ 2.0 `REPORT_ID_LONG` (`0x11`) пакеты для discovery/direct/lightsync, `DEV_INDEX_DIRECT = 0xFF`, `0x8070`/`0x8071`, без двойного масштабирования яркости в `breathing`/`cycle`, `physical_device_key` + уникальные ID. |
| `src-tauri/src/drivers/hyperx.rs` | 435 | 6 | **7** | **HyperX Pulsefire** (Surge, FPS Pro, Core, Haste; Kingston `0x0951` & HP `0x03F0`): Direct HID feature reports (65 / 264 байта), строгое открытие по `device.hid_path`. |
| `src-tauri/src/drivers/redragon.rs` | 390 | 6 | **12** | **Redragon** (`VID 0x04D9`, `IF 2`, `UsagePage 0xFFA0`): 16-байтные feature reports `0x02` (`0xF3` write / `0xF1` apply), строгое открытие по `device.hid_path`. |
| `src-tauri/src/drivers/steelseries.rs` | 342 | 4 | **2** | **SteelSeries Rival 3** (`0x1824`, `0x184C`, `IF 3`): HID output reports (`0x05` color / `0x06` effect), строгое открытие по `device.hid_path`. Другие модели намеренно исключены. |

### Frontend, Landing, CI/Release и документация
| Файл | Строк | Назначение |
|---|---:|---|
| `ui/index.html` | 3210 | Device Control Center (7 постоянных разделов: `Overview`, `Devices`, `RGB Studio`, `Audio`, `Game Profiles`, `Test Lab`, `Settings`), компактный режим (`overview/compact`), `<dialog>` подтверждения (`#modalSyncAll`, `#modalDraftGuard`, `#modalImportPreview`, `#modalConfirmAction`), 654 уникальных ID, skip-link `#ccMainWorkspace`, портретный ATX Motherboard SVG (`#mbSvg`, `380×440`), 3D-затенённые SVG-контроллеры, плюс legacy shell для отката (`__DEVICEHUB_CONTROL_CENTER__`). |
| `ui/state.js` | 670 | Ядро Device Control Center: типизированные конструкторы `Support` / `Reading` / `EditState` / `RequestState`, `PlatformCapabilities`, `RequestCoordinator` (`connectionGeneration`, блокировки по ресурсам), `RouteCoordinator` (слоистый `Escape` и история `Back`), `evaluateSyncResult`, несохраняемый флаг отката `CONTROL_CENTER_ENABLED` и адаптер `__DEVICEHUB_ADAPTER__`. |
| `ui/app.js` | 9489 | Контроллер UI: логика Control Center + Compact Mode, safe-write черновики (`#tufApplyBar`, квантование DPI `777 → 750`, изоляция `devices/pointer`, `preferences-updated` с сохранением несохранённых черновиков, отмена `brightDebounce`), i18n-загрузчик с `FALLBACK_I18N` и защитой от stale fetch, **0** `innerHTML`, **0** `var`, **0** кириллицы, 6 s polling `get_presence`, 60 Гц тестер геймпада, тихая OTA-проверка через 4 s. |
| `ui/styles.css` | 5110 | Матовая графитовая палитра (`#151516 / #19191A / #202022 / #2F2F31`), 4 темы (`fusion`, `cyber`, `crimson`, `violet`) с контрастом `>= 7.64:1` тёмного текста (`#171717`) на акцентах, брейкпоинты до `840×580` и `<640px`, `@media (forced-colors: active)`, `@media (pointer: coarse)`, `prefers-reduced-motion`, `tabular-nums`, **0** `transition: all`. |
| `ui/i18n/{en,ru,uk}.json` | 980×3 | Словари локализации — ровно **978** ключей в каждом файле, 0 diff между языками, 0 неиспользуемых ключей. |
| `docs/DeviceHUB_UI_UX_REDESIGN_PLAN.md` | 614 | Полное ТЗ и архитектурный план переработки UI/UX в Device Control Center и компактный режим (Phases B0 → E0/E1 → F1–F5 → Q1 → R1). |
| `landing/src/*`, `landing/index.html`, `landing/INFO.md` | 2986 + 33 | Веб-лендинг на Vite + React + plain CSS (`src/App.jsx` 933 — `inert` на `#mobile-menu`, строгий regex `safeReleaseUrl`, карточка macOS с бейджем, `src/data.js` 879, `src/styles.css` 1015, `index.html` 148), 7 скриншотов в `landing/public/shots/*.png` и `landing/public/og.png`. |
| `.github/workflows/ci.yml` | 152 | Мульти-ОС CI (`windows-latest`, `ubuntu-22.04`, `macos-latest`): `permissions: contents: read`, `concurrency`, `timeout-minutes` (25 / 10), SHA-pinned `dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `rustsec/audit-check`; `cargo fmt`, `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks`, `node --check ui/app.js`. |
| `.github/workflows/release.yml` | 175 | Мульти-ОС релизы по тегам `v*`: `concurrency`, `timeout-minutes: 30`, SHA-pinned `dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `softprops/action-gh-release`; Windows `.exe`, Linux `.AppImage`/`.deb`, macOS `.dmg` (Apple Silicon) + `.sha256` контрольные суммы. |
| `.github/workflows/deploy-landing.yml` | 65 | Деплой `landing/` на GitHub Pages (`timeout-minutes` 10 / 5, `actions/upload-pages-artifact@v4`, `actions/deploy-pages@v4`). |
| `AGENTS.md`, `CLAUDE.md`, `AGENTS-INFO.md` | — | Автоподхватываемые харнесами инструкции (`AGENTS.md`, `CLAUDE.md`) и полный техсправочник (`AGENTS-INFO.md`). |
| `CHANGELOG.md`, `SECURITY.md`, `README.md` | — | История изменений по Keep a Changelog, политика безопасности и пользовательская документация (EN / RU). |
| `src-tauri/build.rs` | 3 | Стандартный `tauri_build::build()`. |

---

## 4. Архитектура, конкурентность и инварианты блокировок

### 4.1. Жизненный цикл запуска и завершения
1. **`main.rs`**:
   - Разбирает `--wait-pid <old_pid>` (case-insensitive, игнорирует `0`, собственный PID и нечисловые значения). Если PID задан — вызывает `single_instance::wait_for_process_exit(pid, 10_000)` (`OpenProcess(PROCESS_SYNCHRONIZE)` → `ProcessHandleGuard` → `WaitForSingleObject` до **10 s**).
   - Разбирает `--after-ota` и вызывает `single_instance::acquire_or_focus_existing(after_ota)` для мьютекса `Local\DeviceHUB_SingleInstance_v1` (до **50×100 ms** ретраев после OTA). При наличии другого экземпляра пробуждает окно `"DeviceHUB — RGB & Peripheral Control"` и завершается.
2. **`lib.rs::run()`**:
   - `logging::init_logging()`, `cleanup_ota_artifacts()`, `ensure_autostart_path_current()`, парсинг `--minimized`, `AppConfig::load()`, `ConfigSaver::start()`, `DualEffectEngine::start()`, `GamepadRuntime::start()`, `InputTesterRuntime::new()`.
   - При `restore_on_startup == true`: применяет `apply_keyboard_config` и восстанавливает `battery_charge_limit` в фоне (`asus-charge-limit-restore`).
3. **`setup()`**:
   - Привязывает `AppHandle` к `GamepadRuntime`; при `--minimized` прячет `main` и эмитит `window-visibility-changed(false)`.
   - Регистрирует 6 глобальных хоткеев (`register_all_hotkeys`), строит локализованное меню трея (`toggle_battery_strip`, `toggle_tray_icons`) и 3 иконки трея, поднимает `TaskbarWidgetHandle`, `TelemetryOverlayHandle`, `TaskbarStripRuntime`, `ForegroundWatcher` и 3 фоновых потока.
4. **Закрытие и выход**:
   - `WindowEvent::CloseRequested`: при `minimize_to_tray == true` прячет окно и эмитит `window-visibility-changed(false)`.
   - `RunEvent::ExitRequested` → `state.flush_config()`.
   - `RunEvent::Exit` → `input_tester.shutdown()`, `game_watcher.shutdown()`, `telemetry_overlay.shutdown()`, `taskbar_widget.shutdown()`, `gamepad_runtime.shutdown()`, `state.shutdown_config()`, `logging::flush_logs()`.

### 4.2. `AppState` и инварианты блокировок
```rust
pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub config_saver: ConfigSaver,
    pub dual_engine: DualEffectEngine,
    pub gamepad_runtime: Arc<GamepadRuntime>,
    pub input_tester: Arc<InputTesterRuntime>,
    pub taskbar_widget: Mutex<Option<Arc<TaskbarWidgetHandle>>>,
    pub telemetry_overlay: Mutex<Option<Arc<TelemetryOverlayHandle>>>,
    pub active_game_profile: Arc<Mutex<ActiveGameProfileEvent>>,
    pub game_watcher: Mutex<Option<ForegroundWatcher>>,
    pub telemetry_notify: Arc<(Mutex<u64>, Condvar)>,
    pub keyboard_apply_lock: Arc<Mutex<()>>,
    pub battery_summary: Arc<Mutex<BatterySummary>>,
    pub last_update_check: Mutex<Option<UpdateCheckResult>>,
    pub hotkey_status: Mutex<Vec<HotkeyStatus>>,
}
```
Строгие инварианты:
- **Никогда** не вкладывать `config` → `battery_summary` и **никогда** не удерживать `config` через `keyboard_apply_lock`, дисковый или аппаратный I/O.
- Все блокировки в `commands.rs` / `lib.rs` берутся через `lock_unpoisoned(&mutex)`.
- **`keyboard_apply_lock`**: сериализует все записи клавиатуры и переходы `DualEffectEngine`.
- **`battery_summary`**: единый `Mutex<BatterySummary { headset, mouse }>` исключает ABBA-дедлоки и torn reads.
- **`GamepadRuntime`**: никогда не захватывать `virtual_pad` при удержании `shared.0` (`GamepadRuntimeInner`); `emulation_gen` предотвращает затирание нового `VirtualGamepad` ошибкой старого.
- **`InputTesterRuntime`**: `lifecycle: Mutex<()>` сериализует `set_enabled` и `shutdown` (shutdown + spawn + store атомарны).
- **`usb_headset.rs`**: `HID_QUERY_LOCK` сериализует многопакетные USB HID запросы между фоновым воркером и IPC `get_headset_battery`.
- **`TrayRenderCache`**: leaf-lock, кэширующий tooltip и `(visible, percent, is_charging)` для треевых значков.
- **`ACPI_LOCK`** (`asus_tuf.rs`): постоянный `AcpiHandle` с 1 retry при ошибке IOCTL.
- **`HID_CACHE` / `DRIVER_HID_API`**: кэшированные `HidApi` под отдельными мьютексами по бэкенду/реестру.
- **`DualEffectEngine`**: `generation: AtomicU64` (`Acquire`/`Release`) + `io_gate`; интервалы сна: `42 ms` (`AudioReactive`), `65 ms` (`ScreenSync`), `150 ms` (пульсирующий `BatteryLevel`), `1500 ms` (спокойный `BatteryLevel`), `70 ms` (`DualFade`/`DualPulse`), `120 ms` (`hw_level == 0`); при простое сбрасывает `audio_meter = None` и `screen_sync.reset()`.

### 4.3. Фоновые потоки и наблюдатели
1. **Mouse HID interrupt-IN listener** (`lib.rs`, `Thread 1`): vendor-коллекции Attack Shark, backoff `4 → 8 → 15 s`, `sync_mouse_battery_led_if_enabled`.
2. **Headset, Extra BT & Laptop battery worker** (`lib.rs`, `Thread 2`): `read_headset_battery` + `query_all_bluetooth_battery_devices` + `query_laptop_battery`, фильтр `DEVPKEY_Device_IsConnected == Some(true)`, USB short-circuit, Toast с гистерезисом `+5%`, интервал `30 s` / backoff `[25, 60, 180, 300] s`.
3. **`devicehub-telemetry-updater`** (`lib.rs`, `Thread 3`): `TelemetryReader::sample` и `is_default_mic_muted()` (передаётся напрямую в `widget.set_mic_muted` без устаревающего кэша), спит на `telemetry_notify` `Condvar` (2 s).
4. **Событийный `ForegroundWatcher`** (`game_profiles.rs`): `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` в потоке `GetMessageW` (0% idle CPU). Примечание: `GameProfileBaseline` восстанавливает `keyboard_profile`, `power_plan` и `gamepad_emulation`; `monitor_brightness` и `audio_output_id` применяются однонаправленно.
5. **`DualEffectEngine`** (`commands.rs`), **`GamepadRuntime`** (`commands.rs`, 250 Hz / 60 Hz / 0% idle CPU), **`InputTesterRuntime`** (`input_tester.rs`, ленивый `HWND_MESSAGE`), **Win32 оверлеи** (`taskbar_widget.rs`: `TaskbarWidgetHandle` и `TelemetryOverlayHandle` с `shutdown_flag` + `join_handle` + `Drop`).

---

## 5. Аппаратные протоколы и модульная архитектура драйверов

> **КРИТИЧЕСКОЕ ПРЕДУПРЕЖДЕНИЕ:** Запрещено менять Report ID, смещения байтов, длины дескрипторов, формулы CRC/checksum, таблицы `DPI_3311`, IOCTL-коды или порядок fallback без реального захвата трафика и синхронного обновления golden-byte тестов!

- **Как добавить новый нативный RGB-драйвер (`src-tauri/src/drivers/`)**: создать `<brand>.rs` с `is_supported_vid_pid` и реализацией `RgbPeripheralDriver: Send + Sync`, добавить `pub mod <brand>;` и регистрацию в `DriverRegistry` (`drivers/mod.rs`), добавить golden-byte тесты.
- **`asus_tuf.rs`**: `\\.\ATKACPI` IOCTL `0x0022_240C`, `DEVS`, `TUF_KB` (`0x0010_0056`) / `TUF_KB2` (`0x0010_005A`), `TUF_KB_BRIGHTNESS` (`0x0005_0021`), `TUF_KB_STATE` (`0x0010_0057`), лимит заряда `ASUS_WMI_DEVID_RSOC = 0x0012_0057` (`40..=100`, UI `60/80/100%`), гибридная яркость `compute_hybrid_brightness(0..=100)`.
- **`attack_shark.rs`** (`VID 0x1D57`, `0xFA60`/`0xFA61`/`0xFA55`): Reports `0x03`/`0x04`/`0x05`/`0x06`/`0x08` (однобайтовая checksum @ `58`, `default_buttons_raw`, слот DPI Cycle `#6`), `0xA0` grant (260 ms), `DPI_3311` (`50..=26000`, `DPI_MAGIC = 20100` при `y_byte == 0x01`), режим `"battery"`.
- **`bloody.rs`** (`VID 0x09DA`, 15 именованных моделей вкл. `0x1BDD` A70): 72-байтный Feature Report `0x07`, opcode `0x11`, `parse_brightness_response`, fallback `72→65→64` / `write 65→64`.
- **`motospeed.rs`** (`0x0C45`/`0x320F`, 14 проверенных PID, `IF 1`, `UsagePage 0xFF1C`; Sinowealth `0x258A` исключён): 15 режимов `MotospeedMode`, `begin → mode_ex → end`.
- **`usb_headset.rs`**: **80** PID (SteelSeries 34, Corsair 22, Logitech 17, HyperX 6, Razer 1) + стандартный HID `USAGE_BATTERY_STRENGTH = 0x0065` (с `0%`), сериализация через `HID_QUERY_LOCK`.
- **Модульные RGB-драйверы (`src-tauri/src/drivers/`, 84 PID)**:
  - `logitech.rs` (26): 20-байтные HID++ 2.0 `REPORT_ID_LONG` (`0x11`), `physical_device_key`, масштабирование цвета только для `MODE_STATIC` (без двойного затухания в `breathing`/`cycle`).
  - `razer.rs` (37): 91-байтные feature reports (`0x00` + 90 байт, XOR CRC `[3..89]` → `[89]`), `physical_device_key`.
  - `redragon.rs` (12, `0x04D9`, `IF 2`, `0xFFA0`), `hyperx.rs` (7, `0x0951`/`0x03F0`), `steelseries.rs` (2, Rival 3 `0x1824`/`0x184C`, `IF 3`): строгое открытие по `device.hid_path`.
- **`openrgb.rs`**: TCP `127.0.0.1:6742` (перебор всех `SocketAddr`), magic `b"ORGB"`, `CLIENT_PROTOCOL_VERSION = 4` (`0..=4` + `v >= 5` skip `zone.flags`), проверка `pkt_id == PKT_REQUEST_CONTROLLER_COUNT`, лимиты `MAX_PACKET_SIZE = 1 MiB`, `MAX_CONTROLLERS = 256`, `MAX_UPDATE_LEDS = 1024`.
- **`audio.rs`, `monitor.rs`, `game_mode.rs`, `telemetry.rs`, `input_tester.rs`, `screen_sync.rs`, `win_mouse.rs`**: нативные Win32/COM/GDI бэкенды; `dxva2.dll` и `nvml.dll` загружаются строго по абсолютным путям.

---

## 6. Справочник Tauri IPC и событий

### 6.1. Все 73 `#[tauri::command]` эндпоинта
- **Обзор и логи (3)**: `get_overview`, `get_presence`, `open_logs_folder`.
- **ASUS TUF, профили, пресеты и лимит заряда (7)**: `set_tuf_rgb`, `set_tuf_brightness`, `set_tuf_power_flags`, `select_profile`, `save_preset`, `delete_preset`, `set_asus_charge_limit`.
- **Motospeed / EVision (2)**: `get_motospeed_status`, `apply_motospeed_rgb`.
- **Attack Shark (6)**: `get_mouse_status`, `apply_mouse_dpi`, `apply_mouse_lighting`, `apply_mouse_polling`, `get_mouse_buttons`, `apply_mouse_buttons`.
- **A4Tech Bloody (2)**: `get_bloody_status`, `set_bloody_brightness`.
- **Windows Mouse, сканер и нативные RGB-драйверы (5)**: `get_windows_mouse_settings`, `apply_windows_mouse_settings`, `scan_connected_peripherals`, `scan_native_rgb_devices`, `apply_native_rgb`.
- **Raw Input тестер (3)**: `set_input_tester_enabled`, `reset_input_tester`, `set_input_tester_threshold`.
- **Аудио, микшер по приложениям, вывод, микрофон и батареи (14)**: `list_audio_devices`, `set_audio_volume`, `set_audio_mute`, `list_audio_app_sessions`, `set_audio_app_volume`, `set_audio_app_mute`, `set_default_audio_output`, `cycle_default_audio_output`, `get_mic_mute_status`, `toggle_mic_mute`, `get_headset_battery`, `get_battery_summary`, `set_taskbar_widget_visible`, `test_low_battery_notification`.
- **Внешние мониторы DDC/CI (3)**: `list_monitors`, `set_monitor_brightness`, `set_monitor_contrast`.
- **OpenRGB и синхронизация (4)**: `scan_openrgb`, `set_openrgb_color`, `set_openrgb_split_color`, `sync_all_rgb`.
- **Геймпад, гироскоп и ViGEmBus (7)**: `get_gamepad_status`, `set_gamepad_stream_enabled`, `apply_gamepad_config`, `set_gamepad_emulation`, `trigger_gamepad_rumble`, `calibrate_gamepad_gyro`, `open_vigem_download_url`.
- **Honest Game Mode и автопрофили игр (7)**: `get_game_mode_status`, `set_power_plan`, `set_sticky_filter_hotkeys_disabled`, `list_running_apps`, `save_game_profile`, `delete_game_profile`, `get_active_game_profile`.
- **Система, OTA, хоткеи, бэкап и настройки (10)**: `set_autostart`, `check_updates`, `install_ota_update`, `open_release_url`, `show_main_app`, `update_hotkey_bindings`, `reset_hotkey_bindings`, `export_config_json`, `import_config_json`, `update_app_preferences`.

### 6.2. События Tauri (Rust → UI) — 12 событий (11 слушаются в `ui/app.js`)
- Слушаются в `ui/app.js`: `brightness-changed`, `battery-summary-changed`, `widget-visibility-changed`, `taskbar-strip-changed`, `window-visibility-changed`, `gamepad-state`, `mic-mute-changed`, `audio-output-changed`, `input-tester-tick`, `active-game-profile-changed`, `preferences-updated`.
- Для совместимости (не слушается, UI берёт из `battery-summary-changed`): `headset-battery-changed`.

---

## 7. Безопасность и OTA-конвейер

- **CSP**: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost; object-src 'none'; base-uri 'self'; form-action 'none'`.
- **DOM**: **0** `innerHTML` во всём UI.
- **Защита от DLL/Binary planting**: `powershell.exe`, `explorer.exe`, `dxva2.dll` (`%SystemRoot%\System32\dxva2.dll`) и `nvml.dll` (`%SystemRoot%\System32\nvml.dll`, `%ProgramFiles%\NVIDIA Corporation\NVSMI\nvml.dll`) загружаются строго по абсолютным путям.
- **URL и OTA**: `is_safe_github_url` / `is_safe_release_download_url`, fail-closed `update_is_installable` (требует `download_url` + `sha256_url`), preflight `ensure_exe_dir_writable` (`PROTECTED_DIR:`), staging рядом с `current_exe`, TLS 1.2 + env `LH_OTA_*`, проверка `MZ` + потоковый SHA-256 (`verify_exe_file_sha256`), атомарная замена с откатом `.exe.old`, перезапуск `--after-ota --wait-pid <pid>`, очистка `cleanup_ota_artifacts` (6×150 ms retry).
- **RAII-обёртки Win32/COM** (все `unsafe` документированы `// SAFETY:`): `SingleInstanceGuard`, `ProcessHandleGuard`, `AcpiHandle`, `ComGuard`, `CoTaskMemString`, `ComInitGuard`, `DevInfoGuard`, `RegKeyGuard`, `PhysicalMonitorsGuard`, `LocalAllocGuard`, `ModuleGuard`, `DibGuard`, `MemDcGuard`, `ScreenDcGuard`, `VigemHandle`.

---

## 8. Локализация (i18n) и конвенции frontend

- 3 словаря `ui/i18n/{en,ru,uk}.json`: ровно по **978** ключей, **0** diff, **0** неиспользуемых ключей.
- Кириллица: **0** в `ui/i18n/en.json`, `ui/state.js` и `ui/app.js`; языковые названия в `<select id="prefLanguage">` в `ui/index.html`.
- `FALLBACK_I18N` (English) встроен в `ui/app.js`; `applyLanguage` защищён от stale fetch гонок и сохраняет несохранённые черновики при `preferences-updated`.
- Доступность и CSS: `<nav>` + `<main>` + skip-link `#ccMainWorkspace`, `aria-current="page"`, слоистый `Escape`, `Cancel`-фокус в `<dialog>`, `@media (forced-colors: active)`, `@media (prefers-reduced-motion: reduce)`, `@media (pointer: coarse)`, **0** `innerHTML`, **0** `var`, **0** `transition: all`.

---

## 9. Сборка, тесты и Quality Gates

```powershell
# Из src-tauri:
cargo fmt --all -- --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks
cargo build --release --locked

# Из корня репозитория:
node --check ui/state.js
node --check ui/app.js
```

### Точное распределение 249 unit-тестов (247 lib + 2 bin, вкл. 24 кросс-платформенных Linux/macOS теста)

| Модуль | Кол-во | Что проверяют |
|---|---:|---|
| `backends/gamepad.rs` | 17 | XInput/DirectInput маппинг, deadzone/curves, курки, IMU-гироскоп (DS4/DualSense/Switch Pro), 2-пальцевый тачпад. |
| `backends/usb_headset.rs` | 17 | 80 PID (5 вендоров), golden-пакеты, кривые напряжения, CRC Razer, стандартный HID Battery `0%`. |
| `backends/attack_shark.rs` | 15 | DPI round-trip/quantize, golden reports (`0x04`/`0x05`/`0x06`/`0x08`), `checksum16`, `parse_battery_event`, `DPI_MAGIC`. |
| `backends/system.rs` | 14 | `semver`, URL-валидаторы, потоковый SHA-256 + `MZ`, `update_is_installable`, `ensure_exe_dir_writable`, `MotherboardInfo`, `%SystemRoot%` пути. |
| `config.rs` | 13 | `ConfigSaver`, round-trip, `.bad-*` бэкап, миграции v1→v2/v0.10/legacy, `export_import`, `sanitize_hotkey_bindings`. |
| `backends/motospeed.rs` | 12 | 14 PID, отклонение Sinowealth `0x258A`, 15 режимов `MotospeedMode`, golden `begin`/`end`/`mode_ex` + LE checksum. |
| `commands.rs` | 11 | Hybrid brightness, dual/audio/battery эффекты, DPI/preset валидация, mouse `"battery"` LED, `GamepadRuntime` хелперы. |
| `backends/vigem.rs` | 11 | IOCTL `ViGEmBus`, `#[repr(C)]` MSVC ABI размеры, X360 / DS4 (вкл. клик тачпада) отчёты. |
| `backends/input_tester.rs` | 8 | 1000/4000/8000 Hz, фильтрация >10 kHz, дабл-клик, clamp `20..=150 ms`, `reset`. |
| `drivers/logitech.rs` | 8 | 26 PID, 20-байтные HID++ 2.0 `0x11` пакеты, `physical_device_key`, `effective_color` (без двойного затухания). |
| `drivers/razer.rs` | 8 | 37 PID, 91-байтный XOR CRC `[3..89]`, golden reports `Extended`/`Standard`, `physical_device_key`. |
| `backends/openrgb.rs` | 7 | Фикстуры v0/v3/v4, усечённый буфер, `compute_split_point`, `build_update_leds_payload`, 0/1-LED. |
| `traits.rs` | 7 | `RgbColor` hex/UTF-8/`lerp`/`scale`, `Language`/`Theme`/`ScreenSync` serde, `PollingRate::try_from`. |
| `backends/monitor.rs` | 6 | `vcp_to_percent`/`percent_to_vcp`, `utf16_zstr`, `pick_friendly_name`, `MonitorInfo` serde, путь `System32\dxva2.dll`. |
| `backends/screen_sync.rs` | 6 | Сэмплинг split-цветов, веса насыщенности, короткие буферы, `smooth_ambilight`, `reset`. |
| `backends/telemetry.rs` | 6 | `compute_cpu_percent`, `bytes_to_gb_tenths`, `TelemetryReader`, доверенные пути `nvml_candidate_paths`. |
| `drivers/hyperx.rs` | 6 | 7 PID, guard IF/UsagePage, golden Haste/FPS Pro/Surge. |
| `drivers/redragon.rs` | 6 | 12 PID, guard `(IF 2, 0xFFA0)`, golden profile/apply/color/mode. |
| `backends/audio.rs` | 6 | Детект гарнитуры, приоритет, `friendly_app_name_from_exe` (вкл. multi-byte UTF-8), `pick_next_output_device`, валидация `device_id` (`-`/control chars). |
| `backends/bloody.rs` | 5 | Golden read/write `0x07`, clamp, модели, строгий `parse_brightness_response`. |
| `backends/win_mouse.rs` | 6 | Clamp Win32 настроек, `updated_mouse_params`, классификация уровней, дедупликация `(vid, pid)`, `select_primary_mouse_candidate`. |
| `game_profiles.rs` | 5 | `normalize_exe_name`, `sanitize_game_profile_rule`, `match_game_profile`, serde defaults. |
| `backends/battery.rs` | 4 | Очистка `Hands-Free*`, скоринг, `select_best_headset_battery`, `should_accept_bt_battery_device`. |
| `drivers/steelseries.rs` | 4 | Rival 3 `0x1824`/`0x184C` на `IF 3`, golden color/effect, speed mapping. |
| `tray_badge.rs` | 4 | 32×32 RGBA, различие `M`/`H`, `format_percent_bytes`, wrapper API. |
| `backends/game_mode.rs` | 3 | Round-trip GUID схем питания, битовые маски Sticky/Filter Keys, валидация `plan`. |
| `backends/asus_tuf.rs` | 2 | Clamp (`40..=100`) и golden-байты `DEVS 0x00120057`. |
| `battery_history.rs` | 2 | Кольцевой буфер 12h истории и ETA. |
| `logging.rs` | 2 | Ротация > 1 MB при старте и в рантайме. |
| `taskbar_widget.rs` | 2 | Форматирование ETA (EN/RU/UA), `build_extra_chips` (MIC OFF, CPU/RAM, GPU Temp). |
| **Lib итого (вкл. Linux/macOS тесты)** | **247** | |
| `src/main.rs` (bin) | **2** | `parse_wait_pid_extracts_valid_other_pid`, `parse_wait_pid_ignores_zero_self_and_invalid_values`. |
| **Всего** | **249** | **0 failures** |

---

## 10. Матрица аппаратной верификации и открытые задачи

### Требует ручной проверки на реальном железе (`🔬`)
- `🔬` Живой стендовый прогон новых сценариев **DeviceHUB v2.0.0** Control Center и Compact Mode в нативных окнах (`WebView2` на Windows, `WebKitGTK` на Linux, `WKWebView` на macOS) + экранные дикторы (`NVDA` / `Orca` / `VoiceOver`), так как автоматика `T01–T14` пройдена в DOM/VM-симуляции (`Node.js`).
- `🔬` Sleep/Hibernate Resume (переоткрытие `AcpiHandle`, `sync_mouse_battery_led_if_enabled`).
- `🔬` Toast-уведомления на «чистой» Windows (AUMID `'DeviceHUB'`).
- `🔬` Живые прогоны Attack Shark `0xA0`, OpenRGB (`v4`/`v5` + split-zone), нативных RGB-драйверов (**84** PID, особенно Logitech HID++ 2.0 `0x11` и multi-device), DDC/CI мониторов, 8000 Hz Raw Input тестера, NVML GPU Temp и автопрофилей игр.
- `🔬` OTA in-place из `Program Files` (`PROTECTED_DIR:`) и пользовательской папки (`--after-ota --wait-pid` + очистка `.exe.old`).
- `🔬` 10-минутный замер CPU/RAM в трее.

### Отложенные улучшения
- **E2** (P3): декомпозиция крупных файлов (`commands.rs`, `usb_headset.rs`, `attack_shark.rs`, `taskbar_widget.rs`, `ui/app.js`).
- **Auto-profiles restore**: опциональное сохранение/восстановление `monitor_brightness` и `audio_output_id` в `GameProfileBaseline` (сейчас восстанавливаются `keyboard_profile`, `power_plan`, `gamepad_emulation`).
