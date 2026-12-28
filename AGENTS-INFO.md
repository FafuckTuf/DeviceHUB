# AGENTS-INFO.md — Технический справочник DeviceHUB v1.0.0

> Документ предназначен для AI-агентов и разработчиков. Актуально для **DeviceHUB v1.0.0** (ранее **ASUSlightHub**).

---

## 1. Общая сводка проекта (Snapshot v1.0.0)

| Параметр | Значение |
|---|---|
| Название / crate | `DeviceHUB` (`device-hub`, bin `DeviceHUB`, lib `device_hub_lib`) |
| Версия | `1.0.0` (единственный источник: `src-tauri/Cargo.toml`) |
| Платформа | **Windows-only** (Win32 ACPI, SetupAPI, WASAPI, IPolicyConfig, dxva2 DDC/CI, WM_INPUT Raw Input, SetWinEventHook, powrprof, dynamic NVML, GDI, Registry, USB HID, XInput/WinMM, ViGEmBus IOCTL) |
| Стек | Rust (`edition = "2021"`, `rust-version = "1.88"`) + Tauri v2 + Vanilla HTML/CSS/JS (без бандлера) |
| Лицензия | `GPL-3.0-only` |
| Identifier | `io.github.devicehub` |
| Репозиторий | `https://github.com/FafuckTuf/DeviceHUB` (OTA-валидатор также принимает legacy `FafuckTuf/ASUSlightHub`) |
| Артефакт | Один портативный `src-tauri/target/release/DeviceHUB.exe` — ~**4.5 MB** |
| Release profile | `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true` |
| IPC-команды | **73** `#[tauri::command]` эндпоинта (48 + 25 новых в v1.0.0) |
| Покрытие тестами | **217** Rust unit-тестов (`cargo test --locked`: **215** lib + **2** bin в `src/main.rs`), 0 failures |
| Static analysis | 0 предупреждений Clippy под `-D warnings -W clippy::undocumented_unsafe_blocks` |
| Локализация | 3 языка (`uk`, `ru`, `en`), по **612** ключей в `ui/i18n/{uk,ru,en}.json` (0 diff, 0 Cyrillic в `en.json` и `app.js`) |
| Гигиена UI | **0** `innerHTML` в `ui/app.js`, **0** `transition: all` в `ui/styles.css` |

### Ключевые правила для агентов
- **Не изменять** сырые байты HID/ACPI/OpenRGB-пакетов без реального захвата трафика с устройства и синхронного обновления golden-byte тестов.
- **Zero-bloat**: держать размер `DeviceHUB.exe` около **~4.5 MB**. Перед добавлением любой зависимости, увеличивающей бинарник более чем на **0.5 MB**, обязательно оценить и сообщить дельту размера.
- **Zero `innerHTML`**: во всём `ui/app.js` **0** вхождений `innerHTML`; DOM строится только через `createElement` / `DocumentFragment` / `replaceChildren` / `textContent`.
- **Безопасность `unsafe`**: любой блок `unsafe` (и `unsafe impl`) обязан иметь комментарий `// SAFETY:` с доказательством инвариантов (проверяется в CI через `-W clippy::undocumented_unsafe_blocks`).
- **Не запускать PowerShell для опроса железа**: батарея гарнитуры читается нативно через Win32 SetupAPI + USB HID, гарнитура определяется через WASAPI `FormFactor`, автозапуск и BIOS-модель читаются через Win32 Registry API.

---

## 2. Стек технологий и зависимости

### Cargo (`src-tauri/Cargo.toml`)
- **MSRV**: `rust-version = "1.88"`, `edition = "2021"`.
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
  - `Win32_Foundation`
  - `Win32_Security`
  - `Win32_Storage_FileSystem`
  - `Win32_System_IO`
  - `Win32_System_Com`
  - `Win32_Media_Audio`
  - `Win32_Media_Audio_Endpoints`
  - `Win32_UI_Shell_PropertiesSystem`
  - `Win32_Devices_FunctionDiscovery`
  - `Win32_System_Com_StructuredStorage`
  - `Win32_System_Power`
  - `Win32_System_Registry`
  - `Win32_Devices_DeviceAndDriverInstallation`
  - `Win32_Devices_Properties`
  - `Win32_System_Threading`
  - `Win32_System_LibraryLoader`
  - `Win32_UI_WindowsAndMessaging`
  - `Win32_UI_Input_KeyboardAndMouse`
  - `Win32_UI_Input_XboxController`
  - `Win32_Media_Multimedia`
  - `Win32_System_Ioctl`
  - `Win32_UI_Shell`
  - `Win32_UI_HiDpi`
  - `Win32_UI_Accessibility`
  - `Win32_Graphics_Gdi`
  - `Win32_Graphics_Dwm`

### Tauri config и Capabilities
- `src-tauri/tauri.conf.json`:
  - `frontendDist: "../ui"`, `withGlobalTauri: true`.
  - Окно `main`: `1000×700` (min `840×580`), title `"DeviceHUB — RGB & Peripheral Control"` (используется в `FindWindowW` для single-instance wake!).
  - Строгий CSP: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost`.
- `src-tauri/capabilities/default.json`:
  - `windows: ["main"]`, `permissions: ["core:default", "global-shortcut:default"]`.

### Frontend
- Чистый **Vanilla JS + HTML5 + CSS3** (`ui/index.html`, `ui/app.js`, `ui/styles.css`), без сборщиков, npm и фреймворков.
- Проверка синтаксиса JS: `node --check ui/app.js`.

---

## 3. Полная карта файлов

### Основные файлы Rust (`src-tauri/src/`)
| Файл | Строк | Тесты | Назначение и ключевые символы |
|---|---:|---:|---|
| `src-tauri/src/main.rs` | 198 | 2 (bin) | Точка входа. `parse_wait_pid` (`--wait-pid <pid>`), `single_instance` (`SingleInstanceGuard`, `ProcessHandleGuard`, `wait_for_process_exit` через `OpenProcess(PROCESS_SYNCHRONIZE)` + `WaitForSingleObject` до `10_000 ms`, `Local\DeviceHUB_SingleInstance_v1`, `acquire_or_focus_existing(after_ota)` с повтором до `50×100 ms`), вызов `device_hub_lib::run()`. |
| `src-tauri/src/lib.rs` | 1752 | 0 | Инициализация Tauri, `pub mod drivers`, `game_profiles` watcher, `GamepadRuntime`, `TrayMenuHandles` + `TrayRenderCache`, локализация трея/уведомлений через `Language`, 6 настраиваемых глобальных хоткеев (`Ctrl+Alt+Up/Down/L/B/M/A`), фоновые потоки (мышь HID + гарнитура BT/USB HID + taskbar/telemetry overlays), 3 иконки трея, `invoke_handler!` (**73** команды), flush/shutdown `ConfigSaver` + `logging::flush_logs()`. |
| `src-tauri/src/game_profiles.rs` | 676 | — | Событийный наблюдатель `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` (0% idle CPU, без polling) + список видимых приложений. Автопереключение RGB-профиля, яркости DDC/CI, схемы питания, аудиовывода и эмуляции геймпада с восстановлением при выходе. |
| `src-tauri/src/logging.rs` | 290 | 2 | `FileLogger` с динамической ротацией на **1 MB** (`1_048_576` байт: `devicehub.log` → `devicehub.1.log`) в `%APPDATA%\DeviceHUB\logs`, `INIT_ONCE` (`Once`), немедленный flush для `Warn`/`Error` и panic hook, `logs_dir()`, `init_logging()`, `flush_logs()`. |
| `src-tauri/src/config.rs` | 1205 | 10+ | `AppConfig`, `HotkeyBindings` (6 настраиваемых хоткеев), `GameProfile`, `KeyboardConfig`, `TufPowerFlags`, `ColorPreset`, `SavedMouseConfig`, настройки геймпада, независимые X/Y координаты Battery Strip и Telemetry Overlay, автомиграция legacy, бэкап битого JSON, атомарная запись, `ConfigSaver`. |
| `src-tauri/src/commands.rs` | 3178 | 11+ | `AppState` (вкл. `keyboard_apply_lock` и `GamepadRuntime`), `lock_unpoisoned`, `compute_hybrid_brightness`, `compute_dual_color`, `resolve_mouse_hardware_lighting`, `sync_mouse_battery_led_if_enabled`, `DualEffectEngine`, `GamepadRuntime`, `export_config_json` / `import_config_json`, все **73** `#[tauri::command]`. |
| `src-tauri/src/taskbar_widget.rs` | 2942 | 1+ | Нативный Win32 оверлей заряда возле часов + 12h карточка + красный бейдж **`MIC OFF`**, плюс независимый перетаскиваемый оверлей телеметрии (GPU Temp / CPU / RAM %, 5 тем фона). |
| `src-tauri/src/battery_history.rs` | 200 | 2 | Хранение и расчёт 12-часовой истории заряда и ETA для карточки taskbar widget. |
| `src-tauri/src/traits.rs` | 343 | 6 | `RgbColor` (`lerp`, `scale`, ASCII-safe `from_hex`, `to_hex`), `RgbEffect` (`is_software_dual`, `as_tuf_byte`), `RgbSpeed` (`as_tuf_byte`, `cycle_seconds`), `Language`, `Theme`, `PollingRate` (`TryFrom<u16>`), `TrayDeviceKind`, трейт `RgbController: Send + Sync`. |
| `src-tauri/src/tray_badge.rs` | 279 | 4 | Генератор 32×32 RGBA-иконок заряда (`render_battery_badge(percent, TrayDeviceKind)` + wrapper `render_battery_tray_icon`): пиксельный шрифт 5×7 (`0–100`/`--`), бейдж `M`/`H` 5×5 (colorblind-friendly) и нижняя полоса цвета. |

### Бэкенды (`src-tauri/src/backends/`) — 17 модулей
| Файл | Строк | Тесты | Назначение и ключевые символы |
|---|---:|---:|---|
| `src-tauri/src/backends/mod.rs` | 17 | 0 | Реэкспорт 17 модулей бэкендов. |
| `src-tauri/src/backends/asus_tuf.rs` | 391 | — | Нативный IOCTL-драйвер `\\.\ATKACPI` (`AsusTufController`, постоянный `AcpiHandle`, stack-буферы, кэш `ACPI_CONNECTED` и `TUF_KB_MODE`), плюс лимит заряда батареи (`60/80/100%` через `DEVS 0x00120057`). |
| `src-tauri/src/backends/attack_shark.rs` | 1442 | 15 | Нативный USB HID драйвер Attack Shark X11/X6/X3 (`VID 0x1D57`), `HID_CACHE`, `DPI_3311` (8 ступеней `MAX_DPI_STAGES = 8`), `quantize_dpi`, строгая проверка `y_byte == 0x01` для `DPI_MAGIC = 20100`, Feature Reports `0x04`/`0x05`/`0x06`/`0x08` (однобайтовая контрольная сумма по смещению `58`, fallback `default_buttons_raw`, слот DPI Cycle `#6`), grant `0xA0`, event `0x03`. |
| `src-tauri/src/backends/audio.rs` | 1275 | — | WASAPI-контроллер (`AudioController`), `ComGuard`, `CoTaskMemString`, микшер по приложениям `IAudioSessionManager2`, переключение вывода `IPolicyConfig` COM, глобальный Mute микрофона, `AudioPeakMeter`. |
| `src-tauri/src/backends/battery.rs` | 744 | 4 | Нативный SetupAPI опрос `DEVPKEY_Bluetooth_Battery` с фильтром `"BTHENUM"` и строгим `should_accept_bt_battery_device` (`DEVPKEY_Device_IsConnected == Some(true)`), `DevInfoGuard`, `usb_headset.rs` для 2.4 GHz USB HID, `select_best_headset_battery`, Toast-уведомления. |
| `src-tauri/src/backends/bloody.rs` | 408 | 5 | Нативный USB HID драйвер A4Tech Bloody (`VID 0x09DA`, 15 именованных моделей вкл. **Bloody A70 `09DA:1BDD`**), `HID_CACHE`, Feature Report `0x07` (72 байта), строгая проверка заголовка ответа `parse_brightness_response` (`0x07`/`0x11`, уровень `<= 3`). |
| `src-tauri/src/backends/game_mode.rs` | 417 | — | Honest Game Mode: нативный переключатель схем питания `powrprof.dll` (`Balanced`, `High Performance`, `Power Saver`, `Ultimate`) и отключение всплывающих окон Sticky Keys / Filter Keys (`SystemParametersInfoW`). |
| `src-tauri/src/backends/input_tester.rs` | 1000 | — | Win32 `WM_INPUT` Raw Input тестер мыши до **8000 Hz** (live / peak / avg) + детектор дабл-клика (`<80 ms`), интерактивный ANSI тестер NKRO и дребезга свитчей (`<35 ms`). 0% CPU при закрытии, ноль клавиатурных хуков. |
| `src-tauri/src/backends/monitor.rs` | 630 | — | Нативное управление яркостью (`VCP 0x10`) и контрастностью (`VCP 0x12`) внешних мониторов по DDC/CI через `dxva2.dll` (без дополнительных крейтов). |
| `src-tauri/src/backends/motospeed.rs` | 634 | 12 | Нативный USB HID драйвер Motospeed / EVision V1 (**14** проверенных PID на `VID 0x0C45`/`0x320F`, `IF 1`, `UsagePage 0xFF1C`), типизированный `MotospeedMode` (15 режимов), гарантированный пакет `end` после успешного `begin`. Sinowealth (`0x258A`) намеренно исключён. |
| `src-tauri/src/backends/openrgb.rs` | 822 | 7 | Zero-dependency TCP-клиент OpenRGB SDK (`OpenRgbClient`), согласование `0..=4` (+ пропуск `zone.flags` при `v >= 5`), `MAX_CONTROLLERS = 256`, `SET_CLIENT_NAME = "DeviceHUB\0"`, single-stream `sync_all_color`, отказ при 0 LED, `set_device_split_color_with_zones`, бинарный парсер `parse_controller_data`. |
| `src-tauri/src/backends/screen_sync.rs` | 459 | — | Screen Sync / Ambilight RGB: GDI 16×9 downscaled сэмплер экрана (~15 FPS, <0.3% CPU, спит при простое) с экспоненциальным сглаживанием и усилением насыщенности. |
| `src-tauri/src/backends/telemetry.rs` | 443 | — | Динамическая загрузка `nvml.dll` для температуры NVIDIA GPU (°C, опционально, без kernel-драйверов) и расчёт CPU / RAM % через `GetSystemTimes` / `GlobalMemoryStatusEx`. |
| `src-tauri/src/backends/gamepad.rs` | 1711 | 17 | XInput + WinMM `joyGetPosEx` (DirectInput) чтение геймпадов; радиальные inner/outer/anti-deadzone; кривые отклика (`Linear`, `Precision`, `Aggressive`, custom gamma); trigger deadzone & hair-trigger; пресеты DirectInput (`generic`, `ps_dinput`, `playstation`, `swapped_zr`, `swapped_z`); USB HID IMU-гироскоп (Sony DS4, DualSense, Nintendo Switch Pro) с калибровкой, `SendInput` mouse-delta aim и подмешиванием к правому стику; 2-пальцевый мультитач-тачпад и клик Sony DS4/DualSense. |
| `src-tauri/src/backends/vigem.rs` | 1149 | 11 | Чистый Rust-клиент kernel IOCTL для `ViGEmBus` (без C++-зависимостей): эмуляция виртуального **Xbox 360** или **DualShock 4** (вкл. клик тачпада DS4), чистое отключение при выходе. |
| `src-tauri/src/backends/system.rs` | 1613 | 14 | `APP_VERSION`, `MotherboardInfo` (`BaseBoardManufacturer` & `BaseBoardProduct` из `HKLM\HARDWARE\DESCRIPTION\System\BIOS` с фильтрацией OEM-заглушек и нормализацией брендов), `RegKeyGuard`, BIOS-модель, нативный Win32 Registry автозапуск, `update_is_installable`, строгие URL-валидаторы, preflight `ensure_exe_dir_writable` (`PROTECTED_DIR:`), потоковый `BufReader` SHA-256 (`verify_exe_file_sha256`), staging + `.exe.old` rollback, `--after-ota --wait-pid <pid>`, `cleanup_ota_artifacts`, `get_laptop_battery_status`, `open_url_in_browser`. |
| `src-tauri/src/backends/usb_headset.rs` | 3275 | 17 | Нативный USB HID бэкенд заряда беспроводных 2.4 GHz гарнитур: **80** проверенных PID в 5 вендорских семействах (SteelSeries: 34, Corsair: 22, Logitech: 17, HyperX: 6, Razer: 1) + стандартный HID `USAGE_BATTERY_STRENGTH = 0x0065` (с поддержкой `0%`), `BatteryParse::ChargingUnknownPercent` → `percent: None, charging: true`. |
| `src-tauri/src/backends/win_mouse.rs` | 640 | 5 | Universal Native Mode: Win32 `SystemParametersInfoW` / `GetDoubleClickTime` / `SetDoubleClickTime` для любой мыши (`pointer_speed 1..=20`, Enhance Pointer Precision, `wheel_scroll_lines 1..=20`, `double_click_ms 200..=900`) и универсальный сканер ACPI/USB HID периферии (`scan_connected_peripherals`, дедупликация по `(vid, pid)`, приоритет `native_rgb` перед `openrgb_ready`). |

### Модульные нативные RGB-драйверы (`src-tauri/src/drivers/`) — **84** проверенных PID
| Файл | Строк | Тесты | PID | Назначение и протокол |
|---|---:|---:|---:|---|
| `src-tauri/src/drivers/mod.rs` | 174 | 0 | — | Трейт `RgbPeripheralDriver: Send + Sync`, `DriverRegistry`, `NativeRgbDevice`, `NativeRgbRequest`, общий кэш `DRIVER_HID_API`. |
| `src-tauri/src/drivers/logitech.rs` | 631 | 6 | **26** | **Logitech G Lightsync** (19 мышей + 7 гарнитур): HID++ 2.0 (`0x10`/`0x11`, `DEV_INDEX_DIRECT = 0xFF`, features `0x8070`/`0x8071`). |
| `src-tauri/src/drivers/razer.rs` | 849 | 7 | **37** | **Razer** (35 мышей + 2 гарнитуры): 91-байтные feature reports (`0x00` report ID + 90-байтный пакет, XOR CRC `[3..89]` → `[89]`). |
| `src-tauri/src/drivers/redragon.rs` | 396 | 6 | **12** | **Redragon** (`VID 0x04D9`, `IF 2`, `UsagePage 0xFFA0`): 16-байтные feature reports `0x02` (`0xF3` write / `0xF1` apply). |
| `src-tauri/src/drivers/hyperx.rs` | 445 | 6 | **7** | **HyperX Pulsefire** (Surge, FPS Pro, Core, Haste; Kingston `0x0951` & HP `0x03F0`): Direct HID feature reports (65 / 264 байта). |
| `src-tauri/src/drivers/steelseries.rs` | 347 | 4 | **2** | **SteelSeries Rival 3** (`0x1824`, `0x184C`, `IF 3`): HID output reports (`0x05` color / `0x06` effect). Другие модели намеренно исключены. |

### Frontend, CI/Release и документация
| Файл | Строк | Назначение |
|---|---:|---|
| `ui/index.html` | 2454 | Единая вкладка **Hub & Tools** (`#navHub`) с сегментированными подвкладками (`Devices`, `OpenRGB`, автоскрываемый `Gamepad`), интерактивный портретный ATX Motherboard SVG (`#mbSvg`, `380×440`) с переключателем `Motherboard | Keyboard` на ASUS TUF ноутбуках, 3D-затенённые SVG-контроллеры (Xbox Series X|S Carbon Black + DualShock 4 / DualSense Jet Black с тачпадом и лайтбаром), 2D-холсты стиков, `canvas#colorWheel`, `data-i18n*`-атрибуты. |
| `ui/app.js` | 4390 | Состояние UI, i18n-загрузчик с `FALLBACK_I18N`, `Promise.allSettled` при старте и на вкладках, батчинг через `DocumentFragment`, 0 `innerHTML`, 0 кириллицы, `tablist` Arrow/Home/End + Escape-восстановление фокуса, 6 s polling `get_presence` (с автоскрытием Gamepad при 0 физ. контроллеров), 60 Гц тестер геймпада, тихая OTA-проверка через 4 s (`check_updates_on_startup`). |
| `ui/styles.css` | 3051 | 4 темы (`fusion`, `cyber`, `crimson`, `violet`), стили `#mbSvg`, `#navHub` и геймпада, `content-visibility: auto`, `font-variant-numeric: tabular-nums`, 0 `transition: all`, `:focus-visible`, `@media (prefers-reduced-motion: reduce)`. |
| `ui/i18n/{en,ru,uk}.json` | 614×3 | Словари локализации — ровно **612** ключей в каждом файле, 0 diff между языками. |
| `.github/workflows/ci.yml` | 58 | CI на `windows-latest`: `cargo fmt --all -- --check`, `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks`, `cargo build --release --locked`; плюс job `security-audit` (`rustsec/audit-check@v2` на `ubuntu-latest`). |
| `.github/workflows/release.yml` | 46 | Релиз по тегам `v*`: `cargo build --release --locked`, генерация `DeviceHUB.exe.sha256`, публикация через `softprops/action-gh-release@v2`. |
| `docs/ci.yml` | 58 | Копия конфигурации CI в `docs/`. |
| `CHANGELOG.md` | актуально | История изменений по Keep a Changelog (вкл. `1.0.0`). |
| `SECURITY.md` | 43 | Политика раскрытия уязвимостей, OTA SHA-256, trust boundaries. |
| `README.md` | 188 | Пользовательская документация и список поддерживаемых устройств. |
| `src-tauri/build.rs` | 3 | Стандартный `tauri_build::build()`. |

---

## 4. Архитектура, конкурентность и инварианты блокировок

### 4.1. Жизненный цикл запуска и завершения
1. **`main.rs`**:
   - Разбирает `--wait-pid <old_pid>` (case-insensitive, игнорирует `0`, собственный PID и нечисловые значения). Если PID задан — вызывает `single_instance::wait_for_process_exit(pid, 10_000)` (`OpenProcess(PROCESS_SYNCHRONIZE)` → `ProcessHandleGuard` → `WaitForSingleObject` до **10 s**).
   - Разбирает `--after-ota` и вызывает `single_instance::acquire_or_focus_existing(after_ota)` для мьютекса `Local\DeviceHUB_SingleInstance_v1`. При `after_ota == true` делает до **50×100 ms** (5 s) ретраев, ожидая освобождения мьютекса старым процессом. Если другой экземпляр жив — вызывает `FindWindowW(null, "DeviceHUB — RGB & Peripheral Control")`, `ShowWindow(SW_SHOW)`, `ShowWindow(SW_RESTORE)`, `SetForegroundWindow` и завершается.
2. **`lib.rs::run()`**:
   - `logging::init_logging()` — защищён `Once`, динамическая ротация на **1 MB** прямо в рантайме (flush & drop writer перед `rename`), немедленный flush на `Warn`/`Error` и в panic hook.
   - `backends::system::cleanup_ota_artifacts()` — явное удаление `<exe>.exe.old` с ретраем **6×150 ms** на `PermissionDenied` (защита от кратких блокировок антивирусом), а также прочих `*.exe.old`, `devicehub_ota_*.{exe,sha256}` и legacy `asuslighthub_ota_*.{exe,sha256}`.
   - `backends::system::ensure_autostart_path_current()` — автопочинка пути exe + `--minimized` в `HKCU\...\Run`.
   - Парсинг флага `--minimized`.
   - `AppConfig::load()` (с автомиграцией legacy/v1→v2 и бэкапом битого JSON).
   - `ConfigSaver::start()` (debounce 500 ms + синхронный fallback при закрытом канале) и `DualEffectEngine::start()`.
   - Если `restore_on_startup == true` — `apply_keyboard_config(&dual_engine, &loaded_cfg.keyboard)`.
3. **`setup()`**:
   - При `--minimized` — скрывает окно `main` и эмитит `window-visibility-changed(false)`.
   - Регистрация глобальных хоткеев (`Ctrl+Alt+Up`, `Ctrl+Alt+Down`, `Ctrl+Alt+L`) по отдельности с сохранением результата в `AppState.hotkey_status`.
   - Построение локализованного меню трея (`CheckMenuItem` для `toggle_tray_icons`) и 3 иконок: `main-tray`, `headset-batt-tray`, `mouse-batt-tray`.
   - Запуск 2 фоновых потоков (мышь HID + гарнитура SetupAPI/USB HID).
4. **Закрытие и выход**:
   - `WindowEvent::CloseRequested`: при `minimize_to_tray == true` предотвращает закрытие, прячет окно и эмитит `window-visibility-changed(false)`.
   - `RunEvent::ExitRequested` → `state.flush_config()`.
   - `RunEvent::Exit` → `state.shutdown_config()` + `logging::flush_logs()`.

### 4.2. `AppState` и инварианты блокировок
```rust
pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub config_saver: ConfigSaver,
    pub dual_engine: DualEffectEngine,
    pub keyboard_apply_lock: Arc<Mutex<()>>,
    pub battery_summary: Arc<Mutex<BatterySummary>>,
    pub last_update_check: Mutex<Option<UpdateCheckResult>>,
    pub hotkey_status: Mutex<Vec<HotkeyStatus>>,
}
```
Строгие инварианты:
- **Никогда** не вкладывать `config` → `battery_summary` и **никогда** не удерживать `config` через `keyboard_apply_lock`, дисковый или аппаратный I/O.
- Все блокировки в `commands.rs` / `lib.rs` берутся через `lock_unpoisoned(&mutex)` (не паникует на poisoned mutex при `panic = "abort"`).
- **`keyboard_apply_lock`**: сериализует все записи клавиатуры и переходы `DualEffectEngine`.
- **`battery_summary`**: единый `Mutex<BatterySummary { headset, mouse }>` исключает ABBA-дедлоки и torn reads.
- **`TrayRenderCache`** (`lib.rs`, внутри `TrayMenuHandles`): leaf-lock, кэширующий `main_tooltip`, `(visible, percent, is_charging)` и tooltip каждого треевого значка — `set_visible` / `set_icon` / `set_tooltip` вызываются только при реальном изменении.
- **`ACPI_LOCK`** (`asus_tuf.rs`): `Mutex<Option<AcpiHandle>>` (с `unsafe impl Send for AcpiHandle`) держит **постоянный** открытый kernel handle `\\.\ATKACPI` и сериализует все `DeviceIoControl`; при ошибке переоткрывает handle и делает 1 retry.
- **`HID_CACHE`** (отдельный `static Mutex<Option<HidCache>>` в `attack_shark.rs`, `bloody.rs`, `motospeed.rs`, `usb_headset.rs`, и `DRIVER_HID_API` в `drivers/mod.rs`): один мьютекс владеет кэшированным `HidApi` (и предпочтительным путём).
- **`DualEffectEngine`**:
  - `generation: Arc<AtomicU64>` (порядок **`Acquire`** в воркере / **`Release`** в `stop()` и `run_dual()`) + `io_gate: Arc<Mutex<()>>`.
  - В `stop()`: сначала инкремент `generation` (`Release`), затем сброс `active = false` + `notify_all()`, затем захват `io_gate` — гарантирует отсутствие устаревших кадров `set_rgb` после возврата из `stop()`.
  - Пропускает захват `io_gate`, если `last_sent == Some(next_color)`.
  - Rate-limit логов ошибок: `log::warn!` не чаще раза в **5 s** (`last_warn_at`).
  - Интервалы сна: **42 ms** (`AudioReactive`), **150 ms** (пульсирующий `BatteryLevel`: `<= 20%` или зарядка `< 100%`), **1500 ms** (спокойный `BatteryLevel`), **70 ms** (`DualFade`/`DualPulse`), **120 ms** (`hw_level == 0`).
  - `audio_meter: Option<AudioPeakMeter>` живёт **только** внутри потока `dual-effect-engine` и сбрасывается в `None` при простое (0 COM-ресурсов в idle).
- **`AudioPeakMeter`**: содержит `_not_send: PhantomData<*const ()>` (строго `!Send`/`!Sync`); COM-поля объявлены **до** `_com: Option<ComGuard>`, поэтому освобождаются до `CoUninitialize()`.

### 4.3. Фоновые потоки (workers)
1. **Mouse HID interrupt-IN listener** (`lib.rs`, `Thread 1`):
   - `AttackSharkController::open_all_vendor_collections()` открывает vendor-коллекции (`MI_02` / usage page `>= 0xFF00`).
   - При отсутствии мыши: при изменении эмитит disconnect (`battery-summary-changed` + `update_tray_displays`), backoff **4 → 8 → 15 s**.
   - В подключённом цикле: `dev.read_timeout(&mut buf, 500)`; при ошибке чтения — немедленный `break 'poll`. Эмит только при изменении (`mouse_battery_eq`).
   - При изменении `percent` вызывает `commands::sync_mouse_battery_led_if_enabled(&state, pct)` — динамически обновляет LED мыши, если выбран режим `lighting.mode == "battery"`.
2. **Headset battery worker** (`lib.rs`, `Thread 2`):
   - Берёт `preferred_headset_id` → `active_headset_name()` → `read_headset_battery()` (2.4 GHz USB HID + нативный SetupAPI `BTHENUM`).
   - **Фильтр «призраков» Bluetooth**: принимаются только устройства с `DEVPKEY_Device_IsConnected == Some(true)` (сопряжённые, но выключенные гарнитуры с кэшированным зарядом отбрасываются).
   - **USB short-circuit**: если найден 2.4 GHz USB HID с `u.percent.is_some()` и `preferred_audio_name.is_none()`, SetupAPI-сканирование Bluetooth пропускается.
   - Эмитит `headset-battery-changed` и `battery-summary-changed` только при изменении (`headset_battery_eq`).
   - Низкий заряд: при `pct <= threshold` отправляет Toast один раз; гистерезис сброса `pct > threshold.saturating_add(5)`.
   - Интервал: **30 s** при обнаружении; backoff **[25, 60, 180, 300] s** при отсутствии.
3. **`DualEffectEngine` worker** (`commands.rs`, поток `"dual-effect-engine"`): см. §4.2.

### 4.4. Polling во frontend (`ui/app.js`)
- При старте параллельный `Promise.allSettled([get_overview, loadTranslations(guessLang), get_windows_mouse_settings, scan_connected_peripherals, scan_native_rgb_devices])` — ноль последовательных IPC-водопадов.
- Далее каждые **6 s** (`PRESENCE_POLL_MS = 6000`) лёгкая `get_presence` с защитой `presenceInFlight`; полностью останавливается при `document.hidden` или `window-visibility-changed(false)`.

---

## 5. Аппаратные протоколы и модульная архитектура драйверов

> **КРИТИЧЕСКОЕ ПРЕДУПРЕЖДЕНИЕ:** Запрещено менять Report ID, смещения байтов, длины дескрипторов, формулы CRC/checksum, таблицы `DPI_3311`, IOCTL-коды или порядок fallback без реального захвата трафика и синхронного обновления golden-byte тестов!

### 5.1. Как добавить новый нативный RGB-драйвер (`src-tauri/src/drivers/`)
Архитектура v0.8.0 позволяет добавить новый бренд **без единой правки** в `commands.rs`, `lib.rs` или логике `SYNC ALL`:
1. Создать `src-tauri/src/drivers/<brand>.rs` с публичной функцией `pub fn is_supported_vid_pid(vid: u16, pid: u16) -> bool` и структурой драйвера.
2. Реализовать трейт `RgbPeripheralDriver: Send + Sync`:
   - `fn id(&self) -> &'static str`
   - `fn brand(&self) -> &'static str`
   - `fn detect(&self, api: &HidApi) -> Vec<NativeRgbDevice>` (уникальный `id`, корректный `supports_modes` / `supports_brightness` / `supports_speed`, фильтрация по интерфейсу и usage page!)
   - `fn apply_lighting(&self, api: &HidApi, device: &NativeRgbDevice, req: &NativeRgbRequest) -> Result<(), String>`
3. Добавить `pub mod <brand>;` в `src-tauri/src/drivers/mod.rs`.
4. Зарегистрировать `Box::new(<brand>::<DriverStruct>)` в `DriverRegistry::new()` и добавить `<brand>::is_supported_vid_pid(vid, pid)` в `DriverRegistry::is_known_native_rgb_vid_pid`.
5. Добавить golden-byte unit-тесты внутри `<brand>.rs`.
   - Вкладки **Devices**, команды `scan_native_rgb_devices` / `apply_native_rgb`, классификатор `win_mouse.rs` (`native_rgb` вместо `openrgb_ready`) и кнопка **`SYNC ALL`** подхватят новый драйвер автоматически.

### 5.2. `asus_tuf.rs` — ASUS TUF Keyboard (`\\.\ATKACPI`)
- IOCTL: `CONTROL_CODE = 0x0022_240C`, метод `DEVS = 0x5356_4544`.
- Постоянный `AcpiHandle` внутри `ACPI_LOCK` (без `CreateFileW`/`CloseHandle` на каждый кадр), stack-буферы (`8 + MAX_ACPI_ARGS = 32` байт и `4 + MAX_DEVICE_PARAMS = 24` байта), кэш `ACPI_CONNECTED: OnceLock<bool>` и `TUF_KB_MODE: AtomicU8` (`TUF_KB = 0x0010_0056` vs fallback `TUF_KB2 = 0x0010_005A` с предварительным `0xB3`).
- `TUF_KB_BRIGHTNESS = 0x0005_0021`: `0x80 | (level.min(3) & 0x7F)`.
- `TUF_KB_STATE = 0x0010_0057`: `0xBD | (0x01 << 8)` + флаги `POWER_BOOT/AWAKE/SLEEP/SHUTDOWN` (fallback без бита `0x01 << 8` при `res == 0`).
- **Гибридная яркость** (`compute_hybrid_brightness(0..=100)`): `0→(0, 0.0)`, `1..=33→(1, clamp 0.12..1.0)`, `34..=66→(2, clamp 0.50..1.0)`, `67..=100→(3, clamp 0.66..1.0)`.
- Эффекты: `Static`/dual → `0`, `Breathing` → `1`, `ColorCycle` → `2`, `Strobe` → `10`. Скорость: `Slow = 0xE1`, `Normal = 0xEB`, `Fast = 0xF5`.

### 5.3. `attack_shark.rs` — Attack Shark X11 / X6 / X3 (`VID 0x1D57`)
- PIDs: `PID_DONGLE = 0xFA60`, `PID_WIRED_1 = 0xFA61`, `PID_WIRED_2 = 0xFA55`.
- Reports:
  - `RID_EVENT = 0x03`: interrupt-IN батарея, `len >= 5`, `buf[2] ∈ {0x40, 0x41}`, `buf[3]` = состояние (`1=discharging`, `2=full`, `3=charging`), `buf[4]` = `%`.
  - `RID_DPI = 0x04`: `56→52` байта, **8** ступеней (`MAX_DPI_STAGES = 8`), checksum16 BE `buf[3..50]` → `buf[50..52]`.
  - `RID_LIGHT = 0x05`: `15→13` байт, checksum16 BE `buf[3..11]` → `buf[11..13]`.
  - `RID_POLL = 0x06`: `9→7` байт, `buf[3] = rate_byte` (`125→0x08`, `250→0x04`, `500→0x02`, `1000→0x01`), `buf[4] = !rate_byte`.
  - `RID_BUTTONS = 0x08`: `59` байт, checksum16 BE `buf[3..57]` → `buf[57..59]`, RMW (слоты `0`, `5`, `>18`, `read_only` не трогаются).
  - `RID_READ = 0xA0`: grant `[0xA0, rid, len, 0x00, param]` → пауза **260 ms** → ack `0xA0` → `GET_FEATURE rid`.
- PAW3311: `DPI_3311` (220 байт), `50..=26000`, `DPI_MAGIC = 20100` (требуется строгая проверка `x_byte == 0xEB && y_byte == 0x01` в `bytes_to_dpi`!).
- **Режим `"battery"`** (`resolve_mouse_hardware_lighting`): берёт живой заряд мыши (или fallback на батарею ноутбука), маппит через `battery_percent_to_color`, включает `breathing` при `<= 20%` (иначе `steady`). Конфиг сохраняет исходное значение `"battery"`.
- **Порядок**: validate → hardware write → save config; `apply_buttons` и `apply_static_color` строго read-modify-write.

### 5.4. `bloody.rs` — A4Tech Bloody (`VID 0x09DA`)
- 15 именованных моделей (`known_model_name`): `0x7E36` (A7/A70), **`0x1BDD` (Bloody A70)**, `0x1003` (A9/A90), `0x7F1B` (RT5), `0xFEE3` (J95S), `0x1094` (V8M), `0x7C10` (R8), `0x172A` (V5), `0xF613` (V7), `0x11F5` (V8), `0x1485` (R7), `0x14EE` (R8-1), `0x1A5A` (R3), `0xF633` (AL9/AL90), `0xF643` (R70) + любой другой PID `0x09DA`.
- Протокол: 72-байтный Feature Report `0x07`, `BACKLIGHT_OPCODE = 0x11`, `buf[4] = 0x00` (read) / `0x80` (write), `buf[8] = 0..=3`.
- Строгая верификация ответа (`parse_brightness_response`): требует `resp.len() > 8 && resp[0] == 0x07 && resp[1] == 0x11 && resp[8] <= 3` (отбрасывает нулевые/невалидные буферы, не кэшируя ложный path).
- Fallback записи: `send_feature_report` **72 → 65 → 64**, затем `dev.write` **65 → 64**.

### 5.5. `motospeed.rs` — Motospeed / EVision V1 (`VID 0x0C45` / `0x320F`)
- Строго **14** проверенных пар VID/PID (`IF 1`, `UsagePage 0xFF1C`):
  - Sonix `0x0C45`: `0x5004`, `0x5104`, `0x5204`, `0x652F`, `0x7672`, `0x7698`, `0x8513`, `0x8520`.
  - EVision `0x320F`: `0x5000`, `0x502A`, `0x505B`, `0x5064`, `0x5078`, `0x5084`.
- **Исключение ради безопасности**: Sinowealth (`0x258A`) намеренно исключён и никогда не опрашивается.
- Типизированный `enum MotospeedMode` (15 режимов, `snake_case` serde): `wave_short` (`0x01`), `wave_long` (`0x02`), `wheel` (`0x03`), `spectrum` (`0x04`), `breathing` (`0x05`), `static` (`0x06`), `reactive` (`0x07`), `ripple` (`0x08`), `reactive_line` (`0x09`), `starlight_fast` (`0x0A`), `blooming` (`0x0B`), `rainbow_vertical` (`0x0C`), `hurricane` (`0x0D`), `visor` (`0x10`), `rainbow_circle` (`0x12`).
- Пакеты 64 байта, Report ID `0x04`, LE-сумма `buf[3..64]` в `buf[1..3]`. Яркость `0..=4`, скорость `0..=5` (`0` = быстрее), направление `0|1`, `random_color`.
- Последовательность `send_lighting_sequence`: `begin (0x01)` → `mode_ex (0x06)` → **гарантированный `end (0x02)`** (клавиатура никогда не остаётся в режиме приёма пакетов, даже если `mode_ex` завершился ошибкой).

### 5.6. `usb_headset.rs` — 2.4 GHz USB HID гарнитуры (**80** PID + стандарт HID)
- Семейства (80 записей `HeadsetSpec`):
  - **SteelSeries (`0x1038`)**: **34** PID (`Arctis 1/7/7+/9/Pro Wireless`, `Nova 5/7/Pro Wireless`).
  - **Corsair (`0x1B1C`)**: **22** PID (`Void`, `Virtuoso XT` / Bragi).
  - **Logitech (`0x046D`)**: **17** PID (`G533`, `G535`, `G Pro`, `G633 Family`, `G Pro X 2`, `G930`, `Astro A50`).
  - **HyperX (`0x0951` / `0x03F0`)**: **6** PID (`Cloud Flight`, `Cloud II Wireless`, `Cloud Alpha Wireless`).
  - **Razer (`0x1532`)**: **1** PID (`BlackShark V2 Pro PS`).
- Стандартный fallback: HID Power Device (`0x0084`) / Battery System (`0x0085`), `USAGE_BATTERY_STRENGTH = 0x0065` (Report ID `0x00`/`0x01` + input read), корректно принимает **`0%`** (`buf[1] <= 100`).
- `BatteryParse::ChargingUnknownPercent` (например, HyperX Alpha/Flight во время зарядки) маппится в `percent: None, charging: true` (отображается в трее/UI как зарядка без выдуманного `%`).

### 5.7. Модульные нативные RGB-драйверы (`src-tauri/src/drivers/`) — **84** PID
| Драйвер | PID | Фрейминг и протокол | Поддерживаемые режимы | Исключения ради безопасности |
|---|---:|---|---|---|
| `logitech.rs` | **26** (19 мышей + 7 гарнитур) | HID++ 2.0 (`0x10` short / `0x11` long, `DEV_INDEX_DIRECT = 0xFF`), обнаружение `0x8070`/`0x8071` через root `0x00`, usage page `0xFF00`/`0xFF43` (`0x0002` / `0x0202`). | `static`, `breathing`, `cycle`, `off`; яркость + скорость (`0xC8..=0x0A`). | Только проверенные PID из `LogitechControllerDetect.cpp`. |
| `razer.rs` | **37** (35 мышей + 2 гарнитуры) | **91 байт**: `[0] = 0x00` report ID + 90-байтный пакет OpenRazer; XOR CRC строго по `report[3..89]` (исключая `report_id`, `status`, `tx_id`) → `report[89]`, `report[90] = 0x00`. Матрицы `Standard` (`0x03`), `Extended` (`0x0F`), `CustomDeathAdderChroma`. | `static`, `breathing` (где `supports_breathing == true`), `cycle`, `off`; яркость (`max_brightness = 255`), `supports_speed: false`. | Строгая привязка `(interface_number, usage_page, usage)` на каждую модель. |
| `redragon.rs` | **12** (мыши) | `VID 0x04D9`, `IF 2`, `UsagePage 0xFFA0`; 16-байтный Feature Report `0x02`, `0xF3` write (`addr_lo`, `addr_hi`, `len`, data @ `0x08`) + `0xF1` apply (`0x02 0x04`). Без trailing checksum. | `static`, `breathing`, `cycle`, `off`; яркость + скорость (`1..=5`). | Только 12 проверенных PID из `RedragonControllerDetect.cpp`. |
| `hyperx.rs` | **7** (мыши) | Kingston `0x0951` & HP `0x03F0`: `PulsefireSurge` / `PulsefireFpsPro` (`IF 1`, `0xFF01`, 264 байта), `PulsefireHaste` (`IF 3`, `0xFF90`, 65 байт). | `static`, `off`; яркость, `supports_speed: false` (в заголовках OpenRGB подтверждены только Direct-пакеты). | Нет неподтверждённых эффектов/режимов. |
| `steelseries.rs` | **2** (мыши) | `VID 0x1038`, `IF 3`, только `0x1824` и `0x184C` (Rival 3). HID output reports: 8-байтный `0x05` color (зоны `0x01..=0x04`, яркость `0..=0x64`) + 4-байтный `0x06` effect. | `static`, `breathing` (3 скорости), `cycle`, `off`; яркость + скорость. | Rival 100/300/600/650/700, Rival 5, Sensei и Aerox **намеренно исключены** (используют другие контроллеры). |

### 5.8. `win_mouse.rs` — Universal Native Mode & сканер периферии
- Нативные Win32 API: `SPI_GETMOUSESPEED`/`SPI_SETMOUSESPEED` (`1..=20`), `SPI_GETMOUSE`/`SPI_SETMOUSE` (Enhance Pointer Precision с сохранением порогов или дефолтом `[6, 10, 1]`), `SPI_GETWHEELSCROLLLINES`/`SPI_SETWHEELSCROLLLINES` (`1..=20`), `GetDoubleClickTime`/`SetDoubleClickTime` (`200..=900 ms`).
- `scan_connected_peripherals()`: ACPI (`ASUS TUF Keyboard`) + USB HID, дедупликация по `(vid, pid)`, пропуск безымянных виртуальных устройств Microsoft/ASUS, уровни поддержки: `native_battery`, `native_mouse`, `native_rgb` (**проверяется через `DriverRegistry::is_known_native_rgb_vid_pid` до `openrgb_ready`!**), `openrgb_ready`, `windows_native`.

### 5.9. `audio.rs` и `battery.rs`
- `audio.rs`: `PKEY_AudioEndpoint_FormFactor` (`Headphones = 3` / `Headset = 5`) + fallback-подстроки; `list_render_devices_light()` без `IAudioEndpointVolume`; `AudioPeakMeter` с кэшем на 2 s.
- `battery.rs`: `DEVPKEY_Bluetooth_Battery` (`{104EA319-...}, pid 2`) + `DEVPKEY_Device_IsConnected` (`{83DA6326-...}, pid 15`, строго `Some(true)`), фильтр `"BTHENUM"`, бонус `+10` для HFP AG (`0000111E-`), очистка суффиксов `Hands-Free*`, Toast через `LH_TOAST_TITLE`/`LH_TOAST_BODY` + `[System.Security.SecurityElement]::Escape`.

### 5.10. `openrgb.rs` — OpenRGB SDK TCP Client
- Default `127.0.0.1:6742`, magic `b"ORGB"`, лимиты `MAX_PACKET_SIZE = 1_048_576`, `MAX_UPDATE_LEDS = 1024`, **`MAX_CONTROLLERS = 256`**.
- `CLIENT_PROTOCOL_VERSION = 4` (fallback `0..=4` + пропуск `zone.flags` при `v >= 5`), `SET_CLIENT_NAME = "DeviceHUB\0"`.
- `set_device_color` и split-payload **отклоняют** устройства с `led_count == 0` (`"Device reports 0 LEDs"`).
- `sync_all_color` работает **по одному TCP-соединению** (`connect_and_handshake` → `scan_on_stream` → `PKT_RGBCONTROLLER_UPDATELEDS` для каждого устройства с `led_count > 0`).
- Split-zone (`compute_split_point`): режет по границе зоны, ближайшей к `total / 2`, иначе пополам.

---

## 6. Справочник Tauri IPC

### 6.1. Все 73 `#[tauri::command]` эндпоинта (48 + 25 новых в v1.0.0)

#### Обзор, присутствие и логи (3)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_overview` | — | `async` | Полный срез: версия, модель ПК, `MotherboardInfo`, autostart, подключения (вкл. Motospeed, `gamepad_connected`, `gamepad_count`), батареи, `hotkey_status`, `config`. |
| `get_presence` | — | `async` | Лёгкая проверка присутствия без Registry и `IAudioEndpointVolume`; включает `gamepad_connected` и `gamepad_count` (исключая виртуальный слот ViGEm); переиспользует `battery_summary.mouse.connected`. |
| `open_logs_folder` | — | `async` | Создаёт при необходимости и открывает `%APPDATA%\DeviceHUB\logs` в `explorer`. |

#### Клавиатура ASUS TUF, профили и пресеты (6)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `set_tuf_rgb` | `color`, `color2?`, `effect`, `speed` | `async` | Обновляет активный профиль, планирует сохранение, применяет под `keyboard_apply_lock`. |
| `set_tuf_brightness` | `level: u8` | `async` | Hybrid brightness `0..=100`, обновляет `last_nonzero_brightness`, возвращает clamped `%`. |
| `set_tuf_power_flags` | `flags: TufPowerFlags` | `async` | Сначала пишет в ATKACPI (если подключена), затем сохраняет. |
| `select_profile` | `index: usize` | `async` | Проверяет индекс, применяет в железо, затем сохраняет `active_profile` и `keyboard`. |
| `save_preset` | `preset: ColorPreset` | `async` | Валидация: не пустое, `<= 20` символов, максимум **24** пресета (перезапись по имени разрешена). |
| `delete_preset` | `name: String` | `async` | Удаляет пресет по точному имени. |

#### Клавиатура Motospeed / EVision USB HID (2)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_motospeed_status` | — | `async` | `{ connected, model_name, vid_pid, config }`. |
| `apply_motospeed_rgb` | `mode`, `r`, `g`, `b`, `brightness`, `speed`, `direction`, `randomColor` | `async` | Применяет один из 15 режимов `MotospeedMode` (`begin → mode_ex → end`) и возвращает `MotospeedConfig`. |

#### Мышь Attack Shark (6)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_mouse_status` | `refresh?: bool` | `async` | Live через `0xA0` при `refresh: true` (`from_cache: false`), иначе кэш. |
| `apply_mouse_dpi` | `config: MouseDpiConfig` | `async` | 1..8 ступеней (`50..=26000`), `quantize_dpi`, запись → сохранение. |
| `apply_mouse_lighting` | `config: MouseLightingConfig` | `async` | Режим `"battery"` резолвится через `resolve_mouse_hardware_lighting` (живой заряд мыши или fallback на ПК; `breathing` при `<= 20%`). |
| `apply_mouse_polling` | `profile: u8`, `hz: u16` | `async` | Только `125 \| 250 \| 500 \| 1000`. |
| `get_mouse_buttons` | `profile: u8`, `refresh?: bool` | `async` | Live-чтение Report `0x08` или сохранённые привязки. |
| `apply_mouse_buttons` | `profile: u8`, `bindings: Vec<MouseButtonBinding>` | `async` | Read-modify-write Report `0x08` → сохранение. |

#### Мышь A4Tech Bloody (2)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_bloody_status` | — | `async` | Детект `VID 0x09DA` и проверенное чтение яркости `0..=3`. |
| `set_bloody_brightness` | `level: u8` | `async` | Запись Report `0x07` (`0..=3`). |

#### Универсальные настройки Windows, нативные RGB-драйверы и сканер периферии (5)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_windows_mouse_settings` | — | `async` | Читает `pointer_speed`, `enhance_pointer_precision`, `wheel_scroll_lines`, `double_click_ms` и основную HID-мышь. |
| `apply_windows_mouse_settings` | `pointer_speed`, `enhance_pointer_precision`, `wheel_scroll_lines`, `double_click_ms` | `async` | Применяет clamped настройки через Win32 API и возвращает подтверждённое состояние. |
| `scan_connected_peripherals` | — | `async` | ACPI/USB HID устройства, дедупликация по `(VID, PID)`, `native_rgb` проверяется до `openrgb_ready`. |
| `scan_native_rgb_devices` | — | `async` | Сканирует устройства через `DriverRegistry::new().scan_all()` (**84** PID). |
| `apply_native_rgb` | `device_id`, `mode`, `r`, `g`, `b`, `brightness`, `speed` | `async` | Применяет `NativeRgbRequest` через `DriverRegistry::new().apply(...)`. |

#### Аудио и батареи (7)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `list_audio_devices` | — | `async` | Список `output` и `input` WASAPI. |
| `set_audio_volume` | `device_id: String`, `volume_percent: u8` | `async` | Отклоняет `\0` в `device_id`; `SetMasterVolumeLevelScalar`. |
| `set_audio_mute` | `device_id: String`, `muted: bool` | `async` | Отклоняет `\0` в `device_id`; `SetMute`. |
| `get_headset_battery` | — | `async` | Свежий опрос USB HID / SetupAPI BT, обновляет `battery_summary`, трей и эмитит `battery-summary-changed`. |
| `get_battery_summary` | — | sync | Снимок `BatterySummary` из памяти (без I/O). |
| `set_taskbar_widget_visible` | `visible: bool` | sync | Переключает видимость треевых иконок заряда и сохраняет. |
| `test_low_battery_notification` | — | `async` | Локализованное тестовое Toast-уведомление. |

#### OpenRGB и синхронизация (4)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `scan_openrgb` | `host: String`, `port: u16` | `async` | Сохраняет `host`/`port` и сканирует SDK-сервер. |
| `set_openrgb_color` | `host`, `port`, `device_index`, `led_count`, `color` | `async` | Заливка одним цветом (отказ при `led_count == 0`). |
| `set_openrgb_split_color` | `host`, `port`, `device_index`, `led_count`, `color1`, `color2` | `async` | Двухцветная заливка по границам зон (или пополам). |
| `sync_all_rgb` | `color`, `color2?`, `effect` | `async` | Синхронизирует **ASUS TUF + Attack Shark** (сохраняя speed/brightness/sleep/debounce) **+ Motospeed + `DriverRegistry` (84 PID) + OpenRGB** (single-stream или split-zone). |

#### Геймпад, гироскоп и эмуляция ViGEmBus (7)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_gamepad_status` | — | `async` | Возвращает список подключённых геймпадов, активную эмуляцию ViGEmBus и состояние конфига. |
| `set_gamepad_stream_enabled` | `enabled: bool` | sync | Включает/останавливает 60 Гц поток живого тестера в `GamepadRuntime` (0% CPU на `Condvar` при простое). |
| `apply_gamepad_config` | `config` | `async` | Сохраняет и применяет deadzone, кривые отклика, пресет DirectInput, параметры курков и гироскопа. |
| `set_gamepad_emulation` | `mode` | `async` | Включает/выключает виртуальный контроллер **Xbox 360** или **DualShock 4** через pure-Rust `ViGEmBus` (250 Гц). |
| `trigger_gamepad_rumble` | — | `async` | Тестовая вибрация активного геймпада. |
| `calibrate_gamepad_gyro` | — | `async` | Калибрует смещение USB HID IMU-гироскопа (DS4, DualSense, Switch Pro). |
| `open_vigem_download_url` | — | sync | Открывает официальную страницу загрузки `ViGEmBus` в браузере. |

#### Система, обновления, окно и настройки (6)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `set_autostart` | `enabled: bool` | `async` | Пишет/удаляет `HKCU\...\Run\DeviceHUB` (и legacy `ASUSlightHub`) через Win32 Registry API. |
| `check_updates` | — | `async` | Запрос к GitHub API latest release, сохраняет результат в `AppState.last_update_check`. |
| `install_ota_update` | — | `async` | Проверяет `update_is_installable`, вызывает `flush_config()` + `logging::flush_logs()` **до** запуска `--after-ota --wait-pid <pid>`, проверяет и атомарно заменяет exe, затем `app.exit(0)`. |
| `open_release_url` | `url: String` | sync | Только URL, прошедший `is_safe_github_url`. |
| `show_main_app` | — | sync | Делегирует `show_main_window(&app)`. |
| `update_app_preferences` | `minimize_to_tray`, `restore_on_startup`, `hide_disconnected`, `headset_low_battery_notify`, `headset_low_battery_threshold`, `show_taskbar_widget?`, `language?`, `theme?`, `preferred_headset_id?`, `check_updates_on_startup?` | `async` | Clamp threshold `5..=50`, нормализует `language`/`theme`, синхронизирует трей; при смене языка эмитит `preferences-updated`. |

#### Новые команды v1.0.0 (25)
| Категория | Команды |
|---|---|
| Микшер по приложениям, вывод и Mute микрофона (7) | `list_audio_app_sessions`, `set_audio_app_volume`, `set_audio_app_mute`, `set_default_audio_output`, `cycle_default_audio_output`, `get_mic_mute_status`, `toggle_mic_mute` |
| Внешние мониторы DDC/CI (3) | `list_monitors`, `set_monitor_brightness`, `set_monitor_contrast` |
| Raw Input тестер (3) | `set_input_tester_enabled`, `reset_input_tester`, `set_input_tester_threshold` |
| Лимит заряда батареи ASUS (1) | `set_asus_charge_limit` |
| Honest Game Mode (3) | `get_game_mode_status`, `set_power_plan`, `set_sticky_filter_hotkeys_disabled` |
| Автопрофили для игр (4) | `list_running_apps`, `save_game_profile`, `delete_game_profile`, `get_active_game_profile` |
| Настраиваемые хоткеи и бэкап конфига (4) | `update_hotkey_bindings`, `reset_hotkey_bindings`, `export_config_json`, `import_config_json` |

### 6.2. События Tauri (Rust → UI)
| Событие | Payload | Источник | Слушатель в `ui/app.js` |
|---|---|---|---|
| `brightness-changed` | `u8` (`0..=100`) | `lib.rs` (хоткеи / меню трея) | Да |
| `battery-summary-changed` | `BatterySummary` | `lib.rs` (оба фоновых потока) | Да |
| `widget-visibility-changed` | `bool` | `lib.rs` (переключатель в меню трея) | Да |
| `window-visibility-changed` | `bool` | `lib.rs` (показ/скрытие окна, `--minimized`) | Да |
| `headset-battery-changed` | `HeadsetBatteryInfo` | `lib.rs` (поток гарнитуры) | Нет (событие для совместимости; UI читает `battery-summary-changed`) |
| `preferences-updated` | `()` | `commands.rs` (смена `language`) | Нет (эмитится backend'ом при смене языка) |

---

## 7. Безопасность и OTA-конвейер (Security & OTA Pipeline)

- **CSP**: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost`.
- **DOM**: **0** вхождений `innerHTML` во всём UI.
- **URL-валидация (`system.rs`)**:
  - `is_safe_github_url`: только `https://github.com/FafuckTuf/DeviceHUB` (или legacy `FafuckTuf/ASUSlightHub`), без userinfo, порта, `..`, `\`, пробелов, управляющих и shell-символов.
  - `is_safe_release_download_url`: дополнительно запрещает query/fragment и требует `/releases/download/<tag>/<file>`.
  - `open_url_in_browser`: передаёт URL через env `LH_OPEN_URL` (без `cmd /C`).
- **OTA-обновление (`install_ota_update` → `download_and_install_update_verified`)**:
  1. Берёт **только** сохранённые на стороне Rust URL из `AppState.last_update_check`.
  2. `update_is_installable`: требует `update_available == true`, `download_url` и `sha256_url` (fail-closed без checksum).
  3. Preflight `ensure_exe_dir_writable(&current_exe)` **до скачивания**: создаёт и удаляет probe-файл (через RAII `ProbeFileGuard`) в папке exe; при `PermissionDenied` возвращает ошибку с префиксом **`PROTECTED_DIR:`** (в UI переводится в `toast_ota_protected_dir`).
  4. Staging на том же томе рядом с `current_exe`: `DeviceHUB_ota_<pid>.exe` и `.sha256` (чтобы `fs::rename` был атомарным).
  5. Проверки: размер `.sha256` `1..=64 KB`, размер exe `1 MB..=200 MB`, валидация имени файла (`DeviceHUB.exe` / legacy `ASUSlightHub.exe`), **потоковый** `BufReader` (64 KiB) SHA-256 (`verify_exe_file_sha256`) + проверка PE-магии `MZ` + constant-time XOR сравнение дайджеста.
  6. Атомарная замена `current_exe → .exe.old`, перемещение нового exe (с fallback `copy`), **немедленный откат** при ошибке замены или `spawn`.
  7. Перезапуск нового бинарника с **`--after-ota --wait-pid <current_pid>`**; старый процесс к этому моменту уже сделал `flush_config()` + `logging::flush_logs()`.
  8. На старте новый процесс ждёт завершения `<old_pid>` (до 10 s), берёт single-instance mutex (ретраи 50×100 ms), а `cleanup_ota_artifacts()` удаляет `.exe.old` (6×150 ms retry).
- **Реестр и подпроцессы**: автозапуск и BIOS-модель читаются через Win32 Registry API (0 `reg.exe`). Toast изолирует строки через `LH_TOAST_TITLE`/`LH_TOAST_BODY` + `SecurityElement::Escape`.
- **RAII-обёртки Win32/COM** (все `unsafe` документированы `// SAFETY:`):
  - `SingleInstanceGuard`, `ProcessHandleGuard` (`main.rs` — `CloseHandle`)
  - `AcpiHandle` (`asus_tuf.rs` — `CloseHandle`, `unsafe impl Send`)
  - `ComGuard`, `CoTaskMemString` (`audio.rs` — `CoUninitialize`, `CoTaskMemFree`)
  - `DevInfoGuard` (`battery.rs` — `SetupDiDestroyDeviceInfoList`)
  - `RegKeyGuard` (`system.rs` — `RegCloseKey`)

---

## 8. Локализация (i18n) и конвенции frontend

- 3 словаря: `ui/i18n/{en,ru,uk}.json` — ровно по **612** ключей, **0** расхождений между языками.
- Кириллица: **0** вхождений в `ui/i18n/en.json` и `ui/app.js`; в `ui/index.html` ровно **2** строки (`Українська (UA)` и `Русский (RU)` в `<select id="prefLanguage">`).
- `FALLBACK_I18N` (English) встроен в `ui/app.js` на случай отсутствия JSON-файлов.
- Локализация на стороне Rust: `tr(lang, key)` + `format_low_battery_body` в `src-tauri/src/lib.rs` и `localized_low_battery_test_copy` в `src-tauri/src/commands.rs`.
- Производительность и доступность:
  - `Promise.allSettled` при старте (`init()`) и при переключении вкладок (0 последовательных водопадов).
  - Батчинг всех списков и SVG-клавиатуры через `DocumentFragment`.
  - CSS: `content-visibility: auto` на тяжёлых секциях, `font-variant-numeric: tabular-nums` на числах/процентах, **0** `transition: all`.
  - Семантика вкладок: `role="tablist"` + `ArrowLeft`/`ArrowRight`/`Home`/`End` с перемещением фокуса; `Escape` закрывает Settings и возвращает фокус на `#btnTabSettings`.
  - `:focus-visible` и `@media (prefers-reduced-motion: reduce)`.
  - Тихая фоновая проверка обновлений через **4 s** после запуска (если `check_updates_on_startup !== false`) с бейджем на кнопке Settings (`syncSettingsUpdateBadge()`).
  - 4 темы через `body[data-theme]`: `fusion`, `cyber`, `crimson`, `violet`.
  - Версия (`#lblAppVersion`) приходит строго из `overview.app_version`.

---

## 9. Сборка, тесты и Quality Gates

```powershell
# Из src-tauri:
cargo fmt --all -- --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks
cargo build --release --locked

# Из корня репозитория:
node --check ui/app.js
```

Перед перезаписью работающего бинарника на Windows:
```powershell
Stop-Process -Name DeviceHUB -ErrorAction SilentlyContinue
```

### Точное распределение 217 unit-тестов (215 lib + 2 bin)
> В **v1.0.0** добавлен **41** новый unit-тест (с **176** в v0.10.0 до **217**: **215** lib + **2** bin) на новые модули `game_profiles.rs`, `game_mode.rs`, `monitor.rs`, `input_tester.rs`, `telemetry.rs`, `screen_sync.rs`, расширенные `audio.rs` / `asus_tuf.rs` / `config.rs` / `commands.rs` / `taskbar_widget.rs`. Ниже приведена базовая матрица v0.10.0.

| Модуль | Кол-во | Что проверяют |
|---|---:|---|
| `backends/gamepad.rs` | 17 | XInput/DirectInput маппинг и пресеты, deadzone/anti-deadzone, кривые отклика стиков, курки/hair-trigger, парсеры IMU-гироскопа (DS4/DualSense/Switch Pro) и тачпада. |
| `backends/usb_headset.rs` | 17 | Lookup 5 вендорских семейств (80 PID), парсеры SteelSeries Arctis/Nova/7+, golden requests, кривые напряжения Logitech/HyperX/Razer, Corsair Void/Virtuoso Bragi, CRC и bounds Razer, стандартный HID Battery `0%` + валидация Report ID, ASCII case-insensitive поиск. |
| `backends/attack_shark.rs` | 15 | DPI round-trip/quantize, action/light mode bytes, golden reports (`0x04`, `0x05`, `0x06`, `0x08` RMW с checksum @ 58 и `default_buttons_raw`), `with_static_color`, serde defaults, `checksum16`, `parse_battery_event`, строгий `y_byte == 0x01` для `DPI_MAGIC`. |
| `backends/system.rs` | 14 | `semver`, строгий GitHub/release URL валидатор, `verify_sha256`, потоковый `verify_exe_file_sha256` + `MZ`, `update_is_installable`, градиент батареи, `ensure_exe_dir_writable`, `remove_file_with_retry`, `MotherboardInfo` (фильтрация OEM-заглушек и нормализация брендов). |
| `backends/motospeed.rs` | 12 | 14 проверенных PID, отклонение Sinowealth `0x258A` и неверных IF/UsagePage, 15 режимов `MotospeedMode` + serde, golden `begin`/`end`/`mode_ex` + LE checksum + clamp, форматирование имён. |
| `commands.rs` | 11 | `compute_hybrid_brightness`, `DualFade`, `DualPulse`/`DualSplit`, `AudioPulse` clamp, `BatteryLevel`/charging, `validate_and_quantize_dpi`, `validate_preset`, `resolve_mouse_hardware_lighting`, хелперы `GamepadRuntime`/эмуляции. |
| `backends/vigem.rs` | 11 | Протокол IOCTL `ViGEmBus`, сериализация отчётов Xbox 360 / DualShock 4 (вкл. клик тачпада), маппинг состояний и границы. |
| `config.rs` | 10 | `ConfigSaver: Send + Sync`, round-trip, default при отсутствии, `.bad-*` бэкап, v1→v2, совместимость старого JSON, coalesce/flush/shutdown, legacy-миграция, частичные профили/clamp `active_profile`, нормализация `language`/`theme`. |
| `backends/openrgb.rs` | 7 | Фикстуры v3 (12-LED mouse), v4 (64-LED 2-zone keyboard с matrix/segments), v0 (сумма зон), усечённый буфер, `compute_split_point`, `build_update_leds_payload`, 0/1-LED кейсы. |
| `drivers/razer.rs` | 7 | 91-байтный XOR CRC `[3..89]`, golden reports `Extended`/`Standard` (static/breathing/cycle/off), яркость/масштабирование, классификация 37 PID. |
| `drivers/logitech.rs` | 6 | 26 мышей/гарнитур, discovery-пакеты HID++ 2.0, direct mode, static/breathing/cycle/off. |
| `drivers/redragon.rs` | 6 | 12 PID, guard `(IF 2, 0xFFA0)`, golden profile/apply/color/mode, яркость/режимы, безопасная обрезка payload. |
| `drivers/hyperx.rs` | 6 | Dispatch 7 PID/вариантов, guard IF/UsagePage, golden Haste/FPS Pro/Surge, яркость/off. |
| `traits.rs` | 6 | `RgbColor` hex round-trip, ASCII-safe UTF-8, `lerp`/`scale`, `Language`/`Theme` serde, `PollingRate::try_from`. |
| `backends/bloody.rs` | 5 | Golden read/write `0x07`, clamp, VID/PID/model helpers, serde defaults, строгий `parse_brightness_response`. |
| `backends/win_mouse.rs` | 5 | Clamp Win32 настроек, `updated_mouse_params`, классификация уровней (`native_rgb` до `openrgb_ready`), пропуск безымянных MS/ASUS, дедупликация/upgrade по `(vid, pid)`. |
| `backends/battery.rs` | 4 | Очистка `Hands-Free*`, скоринг имён, `select_best_headset_battery` (USB tie-break + preferred name), `should_accept_bt_battery_device`. |
| `drivers/steelseries.rs` | 4 | Matching `0x1824`/`0x184C` на `IF 3`, golden color/effect, static/off последовательности, speed mapping. |
| `tray_badge.rs` | 4 | 32×32 RGBA, различие `M`/`H`, `format_percent_bytes`, совместимость wrapper API. |
| `backends/audio.rs` | 2 | Детект гарнитуры (`FormFactor` + локализованные имена), приоритет `select_active_headset`. |
| `battery_history.rs` | 2 | Кольцевой буфер 12h истории заряда и расчёт ETA. |
| `logging.rs` | 2 | Ротация при старте > 1 MB, динамическая ротация в рантайме. |
| `taskbar_widget.rs` | 1 | Базовые проверки оверлея батареи. |
| **Lib итого** | **174** | |
| `src/main.rs` (bin) | **2** | `parse_wait_pid_extracts_valid_other_pid`, `parse_wait_pid_ignores_zero_self_and_invalid_values`. |
| **Всего** | **176** | **0 failures** |

---

## 10. Матрица аппаратной верификации и открытые задачи

### Проверено автоматически (v1.0.0)
- Релизная сборка `DeviceHUB.exe` (~**4.5 MB**), `cargo fmt --all -- --check`, `cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks` (0 warnings), **217** unit-тестов (**215** lib + **2** bin), **73** Tauri IPC команды, **0** новых внешних крейтов.
- Локализация `ui/i18n/{en,ru,uk}.json`: по **612** ключей, 0 diff, 0 Cyrillic в `en.json` и `app.js`, 0 `innerHTML`, 0 `transition: all`.
- Golden-byte тесты для `gamepad.rs`, `vigem.rs`, `attack_shark.rs`, `bloody.rs` (вкл. A70 `09DA:1BDD`), `motospeed.rs` (14 PID), `usb_headset.rs` (80 PID + `0x0065`), `openrgb.rs`, `system.rs` (`MotherboardInfo`), и всех 5 модульных драйверов в `src-tauri/src/drivers/` (**84** PID).

### Требует ручной проверки на реальном железе / окружении (`🔬`)
- `🔬` **C8**: восстановление подсветки и фоновых воркеров после Sleep/Hibernate Resume (вкл. переоткрытие `AcpiHandle` и `sync_mouse_battery_led_if_enabled`).
- `🔬` **C9**: отображение Toast-уведомлений на «чистой» Windows (проверка AUMID `'DeviceHUB'`).
- `🔬` **C2**: живое чтение настроек Attack Shark через Feature Report `0xA0` на физическом донгле/кабеле и динамическая смена LED в режиме `"battery"`.
- `🔬` **C4**: интеграционная проверка с реальным сервером OpenRGB (`v4`/`v5` и split-zone на многозонных устройствах).
- `🔬` **Drivers (84 PID)**: физическая проверка живых устройств Logitech G, Razer, Redragon, HyperX Pulsefire и SteelSeries Rival 3 (отчёт о возможных отличиях `interface_number`/`usage_page` в новых ревизиях).
- `🔬` **OTA in-place**: проверка реального обновления из `Program Files` (`PROTECTED_DIR:`) и из пользовательской папки (`--after-ota --wait-pid` + очистка `.exe.old`).
- `🔬` **Tray idle CPU**: 10-минутный замер CPU/RAM в свёрнутом состоянии в трее.

### Статус улучшений
- ~~**E6**: модульный реестр устройств~~ — выполнено в **v0.8.0** (`src-tauri/src/drivers/`, `RgbPeripheralDriver`, `DriverRegistry`, 84 PID).
- **E2** (отложено, P3): декомпозиция крупных файлов (`commands.rs`, `usb_headset.rs`, `attack_shark.rs`, `ui/app.js`) на подмодули.
