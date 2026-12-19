# AGENTS-INFO.md — Технический справочник DeviceHUB v0.7.1

> Документ предназначен для AI-агентов и разработчиков. Актуально для **DeviceHUB v0.7.1** (ранее **ASUSlightHub**).

---

## 1. Общая сводка проекта (Snapshot v0.7.1)

| Параметр | Значение |
|---|---|
| Название / crate | `DeviceHUB` (`device-hub` / lib `device_hub_lib`) |
| Версия | `0.7.1` (единственный источник: `src-tauri/Cargo.toml`) |
| Платформа | **Windows-only** (Win32 ACPI, SetupAPI, WASAPI, Registry, USB HID) |
| Стек | Rust (`edition = "2021"`) + Tauri v2 + Vanilla HTML/CSS/JS (без бандлера) |
| Лицензия | `GPL-3.0-only` |
| Identifier | `io.github.devicehub` |
| Репозиторий | `https://github.com/FafuckTuf/DeviceHUB` (OTA-валидатор также принимает legacy `FafuckTuf/ASUSlightHub`) |
| Артефакт | Один портативный `src-tauri/target/release/DeviceHUB.exe` — **4.08 MB** |
| Release profile | `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true` |
| Покрытие тестами | **105** Rust unit-тестов (`cargo test --locked`: 103 lib + 2 bin) |
| Локализация | 3 языка (`uk`, `ru`, `en`), по **385** ключей в `ui/i18n/{uk,ru,en}.json` |

### Ключевые правила для агентов
- **Не изменять** сырые байты HID/ACPI/OpenRGB-пакетов без реального захвата трафика с устройства и обновления golden-byte тестов.
- **Zero-bloat**: держать размер `DeviceHUB.exe` около **~4 MB**. Перед добавлением любой зависимости, увеличивающей бинарник более чем на **0.5 MB**, обязательно оценить и сообщить дельту размера.
- **Zero `innerHTML`**: во всём `ui/app.js` **0** вхождений `innerHTML`; DOM строится только через `createElement` / `replaceChildren` / `textContent`.
- **Безопасность `unsafe`**: любой блок `unsafe` обязан иметь комментарий `// SAFETY:` с доказательством инвариантов (проверяется в CI через `-W clippy::undocumented_unsafe_blocks`).
- **Не запускать PowerShell для опроса железа**: батарея гарнитуры читается нативно через Win32 SetupAPI, гарнитура определяется через WASAPI `FormFactor`, автозапуск управляется через Win32 Registry API.

---

## 2. Стек технологий и зависимости

### Cargo (`src-tauri/Cargo.toml`)
- **Build dependency**: `tauri-build = "2"` (features: `[]`).
- **Core dependencies**:
  - `tauri = "2"` (features: `["tray-icon"]`; unused `image-png` removed in v0.7.0)
  - `tauri-plugin-global-shortcut = "2"`
  - `serde = "1"` (features: `["derive"]`)
  - `serde_json = "1"`
  - `hidapi = "2.6"`
  - `dirs = "5"`
  - `log = "0.4"`
  - `url = "2"`
  - `semver = "1"`
  - `sha2 = "0.11"`
- **Windows-only dependency**: `windows = "0.58"` со строго минимальным набором features (16 шт.):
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
  - `Win32_UI_WindowsAndMessaging`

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

### Backend (Rust — `src-tauri/src/`)
| Файл | Строк | Тесты | Назначение и ключевые символы |
|---|---:|---:|---|
| `src-tauri/src/main.rs` | ~96 | 0 | Точка входа. Модуль `single_instance` (`SingleInstanceGuard`, `Local\DeviceHUB_SingleInstance_v1`, `acquire_or_focus_existing(after_ota)` с повтором до 50×100 ms при `--after-ota`), вызов `device_hub_lib::run()`. |
| `src-tauri/src/lib.rs` | ~925 | 0 | Инициализация Tauri, `TrayMenuHandles` + `TrayRenderCache`, локализация трея/уведомлений через `Language`, глобальные хоткеи (`spawn_blocking`), фоновые потоки (мышь HID + гарнитура BT/USB HID), 3 треевых иконки с `TrayDeviceKind` и кэшем рендера (`main-tray`, `headset-batt-tray`, `mouse-batt-tray`), `invoke_handler!` (**39** команд), flush/shutdown `ConfigSaver` + `logging::flush_logs()` на выходе. |
| `src-tauri/src/logging.rs` | ~283 | 2 | `FileLogger` с ротацией на **1 MB** (`devicehub.log` → `devicehub.1.log`) в `%APPDATA%\DeviceHUB\logs`, `logs_dir()`, `init_logging()` + panic hook, `flush_logs()`. |
| `src-tauri/src/config.rs` | ~950 | 8 | `AppConfig`, `KeyboardConfig`, `TufPowerFlags`, `ColorPreset`, `SavedMouseConfig`, `language_enum()`, `theme_enum()`, автомиграция `%APPDATA%\ASUSlightHub\config.json` → `%APPDATA%\DeviceHUB\config.json`, миграция v1→v2 яркости (`migrate_v1_brightness`), бэкап битого JSON (`*.bad-<ts>`), атомарная запись (`*.tmp` → `sync_all` → `rename`), `ConfigSaver` (coalescing debounce **500 ms**, `Box<AppConfig>` в `SaverMsg::Schedule`). |
| `src-tauri/src/commands.rs` | ~1760 | 7 | `AppState` (вкл. `keyboard_apply_lock`), `lock_unpoisoned`, `compute_hybrid_brightness`, `compute_dual_color`, `DualEffectEngine` (поток `dual-effect-engine`, `Acquire`/`Release`, skip `io_gate` без изменений, rate-limited warn 5s, sleep 1500ms в steady `BatteryLevel`), `apply_keyboard_config_serialized`, валидация `PollingRate::try_from`, DPI/пресетов и все **39** `#[tauri::command]`-эндпоинтов. |
| `src-tauri/src/traits.rs` | 326 | 6 | Общие типы `RgbColor` (`lerp`, `scale`, ASCII-safe `from_hex`, `to_hex`), `RgbEffect` (`is_software_dual`, `as_tuf_byte`), `RgbSpeed` (`as_tuf_byte`, `cycle_seconds`), `Language`, `Theme`, `PollingRate` (`TryFrom<u16>`), `TrayDeviceKind`, трейт `RgbController: Send + Sync`. |
| `src-tauri/src/tray_badge.rs` | 279 | 4 | Генератор 32×32 RGBA-иконок заряда (`render_battery_badge(percent, TrayDeviceKind)` + совместимый wrapper `render_battery_tray_icon`): пиксельный шрифт 5×7 для цифр `0–100`/`--`, бейдж `M`/`H` 5×5 (colorblind-friendly) и нижняя полоса цвета. |
| `src-tauri/src/backends/mod.rs` | — | 0 | Реэкспорт 10 модулей бэкендов (включая `win_mouse`). |
| `src-tauri/src/backends/asus_tuf.rs` | 199 | 0 | Нативный IOCTL-драйвер `\\.\ATKACPI` (`AsusTufController`, `AcpiHandle`, `ACPI_LOCK`). |
| `src-tauri/src/backends/motospeed.rs` | — | — | Нативный USB HID драйвер клавиатур Motospeed / EVision (`VID 0x0C45` / `0x320F`, `UsagePage 0xFF1C`): 15 режимов EVision, цвет, random/rainbow, яркость (`0..=4`), скорость (`0..=5`, `0` = быстрее всего), направление (`0\|1`). Sinowealth (`0x258A`) намеренно исключён ради безопасности. |
| `src-tauri/src/backends/attack_shark.rs` | 1264 | 13 | Нативный USB HID драйвер Attack Shark X11/X6/X3 (`VID 0x1D57`), `HID_CACHE`, `DPI_3311`, `quantize_dpi`, сборщики/парсеры Feature Reports `0x04`/`0x05`/`0x06`/`0x08`, grant `0xA0`, event `0x03`, `AttackSharkController`. |
| `src-tauri/src/backends/bloody.rs` | 321 | 4 | Нативный USB HID драйвер A4Tech Bloody (`VID 0x09DA`), `HID_CACHE`, Feature Report `0x07` (72 байта), таблица `known_model_name`, `BloodyController`. |
| `src-tauri/src/backends/audio.rs` | 572 | 2 | WASAPI-контроллер (`AudioController`), `ComGuard`, `CoTaskMemString`, определение гарнитуры по `PKEY_AudioEndpoint_FormFactor` + fallback-ключевым словам, `select_active_headset`, `!Send` `AudioPeakMeter`. |
| `src-tauri/src/backends/battery.rs` | ~563 | 3 | Нативный SetupAPI опрос `DEVPKEY_Bluetooth_Battery` с фильтром `"BTHENUM"` (`DevInfoGuard`, `query_bluetooth_battery`, `read_headset_battery`) + `usb_headset.rs` для 2.4 GHz USB HID гарнитур, `select_best_headset_battery`, поля `connection_type` и `is_charging`, безопасные Toast-уведомления (`send_windows_notification`). |
| `src-tauri/src/backends/usb_headset.rs` | — | — | Нативный USB HID бэкенд заряда беспроводных 2.4 GHz гарнитур (SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer, стандартный HID Battery). |
| `src-tauri/src/backends/win_mouse.rs` | ~624 | 5 | Universal Native Mode: нативные Win32 настройки для **любой** мыши (`SystemParametersInfoW` / `GetDoubleClickTime` / `SetDoubleClickTime`: скорость `1..=20`, Enhance Pointer Precision, прокрутка колеса `1..=20`, двойной клик `200..=900 ms`) и универсальный сканер подключённой ACPI + USB HID периферии (`scan_connected_peripherals`, дедупликация по `(vid, pid)`, уровни поддержки `native_rgb`, `native_mouse`, `native_battery`, `openrgb_ready`, `windows_native`). |
| `src-tauri/src/backends/openrgb.rs` | ~822 | 6 | Zero-dependency TCP-клиент OpenRGB SDK (`OpenRgbClient`), согласование версии `0..=4` (+ поля v5), `set_device_split_color_with_zones`, бинарный парсер `parse_controller_data`, `compute_split_point`, `build_update_leds_payload`. |
| `src-tauri/src/backends/system.rs` | ~1197 | — | `APP_VERSION`, `RegKeyGuard`, BIOS-модель (`detect_system_model`), нативный Win32 Registry автозапуск, `update_is_installable`, строгие валидаторы URL, `verify_sha256`, OTA с откатом (`download_and_install_update_verified`, `cleanup_ota_artifacts`), `get_laptop_battery_status`, `open_url_in_browser`. |

### Frontend, CI/Release и документация
| Файл | Строк | Назначение |
|---|---:|---|
| `ui/index.html` | 707 | Разметка 7 панелей (`keyboard`, `motospeed` / `#panel-motospeed`, `mouse`, `bloody`, `audio`, `openrgb`, `settings`), SVG-клавиатура, `canvas#colorWheel`, `data-i18n*`-атрибуты. |
| `ui/app.js` | 1940 | Состояние UI, i18n-загрузчик с `FALLBACK_I18N`, рендер SVG/DOM без `innerHTML`, Pointer Events для цветового колеса, 6s polling `get_presence` с `presenceInFlight`, подписки на Tauri-события. |
| `ui/styles.css` | 1087 | 4 темы (`fusion`, `cyber`, `crimson`, `violet`), `:focus-visible`, `@media (prefers-reduced-motion: reduce)`. |
| `ui/i18n/{uk,ru,en}.json` | 329×3 | Словари локализации — ровно **327** ключей в каждом файле. |
| `.github/workflows/ci.yml` | 58 | CI на `windows-latest`: `cargo fmt --all -- --check`, `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks`, `cargo build --release --locked`; плюс job `security-audit` (`rustsec/audit-check@v2` на `ubuntu-latest`). |
| `.github/workflows/release.yml` | 46 | Релиз по тегам `v*`: `cargo build --release --locked`, генерация `DeviceHUB.exe.sha256`, публикация через `softprops/action-gh-release@v2`. |
| `docs/ci.yml` | — | Копия/архивная заметка конфигурации CI. |
| `CHANGELOG.md` | — | История изменений по Keep a Changelog (v0.1.0 → v0.5.0). |
| `SECURITY.md` | — | Политика раскрытия уязвимостей, OTA SHA-256, trust boundaries ACPI/HID/SetupAPI/OpenRGB/unsafe. |
| `src-tauri/build.rs` | — | Стандартный `tauri_build::build()`. |

---

## 4. Архитектура и поток данных

### 4.1. Жизненный цикл запуска и завершения
1. **`main.rs`**: `single_instance::acquire_or_focus_existing()` создаёт Win32-мьютекс `Local\DeviceHUB_SingleInstance_v1`. Если процесс уже запущен — ищет окно `FindWindowW(null, "DeviceHUB — RGB & Peripheral Control")`, вызывает `ShowWindow(SW_SHOW)`, `ShowWindow(SW_RESTORE)`, `SetForegroundWindow` и завершается.
2. **`lib.rs::run()`**:
   - `logging::init_logging()` — инициализация ротируемого логгера и panic hook.
   - `backends::system::cleanup_ota_artifacts()` — очистка старых `*.exe.old`, `devicehub_ota_*.{exe,sha256}` и legacy `asuslighthub_ota_*.{exe,sha256}`.
   - `backends::system::ensure_autostart_path_current()` — автопочинка пути exe + `--minimized` в `HKCU\...\Run`.
   - Парсинг флага `--minimized`.
   - `AppConfig::load()` (с автомиграцией v1→v2 и бэкапом битого JSON).
   - `ConfigSaver::start()` и `DualEffectEngine::start()`.
   - Если `restore_on_startup == true` — `apply_keyboard_config(&dual_engine, &loaded_cfg.keyboard)`.
3. **`setup()`**:
   - При `--minimized` — скрывает окно `main` и эмитит `window-visibility-changed(false)`.
   - Регистрация глобальных хоткеев (`Ctrl+Alt+Up`, `Ctrl+Alt+Down`, `Ctrl+Alt+L`) по отдельности с сохранением результата в `AppState.hotkey_status`.
   - Построение локализованного меню трея (`CheckMenuItem` для `toggle_tray_icons`) и 3 иконок: `main-tray`, `headset-batt-tray`, `mouse-batt-tray` (две последние скрыты до детекта заряда).
   - Запуск 2 фоновых потоков (мышь HID + гарнитура SetupAPI).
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
- **Никогда** не удерживать `state.config` (или `battery_summary`) через дисковый I/O, аппаратный I/O или при захвате другого `AppState`-мьютекса (строгий запрет вложенных `config` → `battery_summary` и `config` → `keyboard_apply_lock`).
- Все блокировки в `commands.rs` / `lib.rs` берутся через `lock_unpoisoned(&mutex)` (учитывает `panic = "abort"` и не вызывает повторной паники на poisoned mutex).
- **`keyboard_apply_lock`**: сериализует все записи клавиатуры (`set_tuf_rgb`, `set_tuf_brightness`, `set_keyboard_brightness_shared`, `select_profile`, `sync_all_rgb`) и переходы `DualEffectEngine`.
- **`battery_summary`**: единый `Mutex<BatterySummary { headset, mouse }>` исключает ABBA-дедлоки и torn reads.
- **`TrayRenderCache`** (`lib.rs`, внутри `TrayMenuHandles`): leaf-lock, кэширующий последние состояния `(visible, percent, is_charging)` и tooltip каждого треевого значка — `set_visible` / `set_icon` / `set_tooltip` вызываются только при реальном изменении.
- **`ACPI_LOCK`** (`asus_tuf.rs`): сериализует все `DeviceIoControl` к `\\.\ATKACPI`.
- **`HID_CACHE`** (отдельный `static Mutex<Option<HidCache>>` в `attack_shark.rs` и `bloody.rs`): один мьютекс владеет кэшированным `HidApi` и `preferred_feature_path`, что исключает гонки и дедлоки между записью и пересканированием.
- **`DualEffectEngine`**:
  - `generation: Arc<AtomicU64>` (порядок `SeqCst`) + `io_gate: Arc<Mutex<()>>`.
  - В `stop()`: сначала инкремент `generation`, затем сброс `active = false` + `notify_all()`, затем захват `io_gate` — гарантирует, что ни один устаревший кадр `set_rgb` не уйдёт в железо после возврата из `stop()`.
  - `audio_meter: Option<AudioPeakMeter>` живёт **только** внутри потока `dual-effect-engine` и сбрасывается в `None` при простое (0 ресурсов COM в idle).
- **`AudioPeakMeter`**: содержит `_not_send: PhantomData<*const ()>` (строго `!Send` и `!Sync` на всех платформах); COM-поля (`meter`, `enumerator`) объявлены **до** `_com: Option<ComGuard>`, поэтому гарантированно освобождаются перед `CoUninitialize()`.

### 4.3. Фоновые потоки (workers)
1. **Mouse HID interrupt-IN listener** (`lib.rs`, `Thread 1`):
   - `AttackSharkController::open_all_vendor_collections()` открывает все vendor-коллекции интерфейса `MI_02` / usage page `>= 0xFF00`.
   - Если мыши нет: при смене состояния эмитит disconnect (`battery-summary-changed` + `update_tray_displays`), затем backoff **4 → 8 → 15 с** (`MOUSE_BACKOFF_MIN_SECS = 4`, `MOUSE_BACKOFF_MAX_SECS = 15`).
   - В подключённом цикле: `dev.read_timeout(&mut buf, 500)`. При ошибке чтения — немедленный `break 'poll` для быстрого детекта отключения. Эмит **только при изменении** (`mouse_battery_eq`).
2. **Bluetooth headset SetupAPI worker** (`lib.rs`, `Thread 2`):
   - Берёт `preferred_headset_id` → `active_headset_name()` → `read_headset_battery()` (нативный SetupAPI, 0 PowerShell).
   - Эмитит `headset-battery-changed` и `battery-summary-changed` **только при изменении** (`headset_battery_eq`).
   - Низкий заряд: при `pct <= threshold` отправляет Toast один раз; сброс флага `alerted_low` при `pct > threshold.saturating_add(5)` (гистерезис +5%) или отключении.
   - Адаптивный интервал: **30 с** при обнаружении (`HEADSET_CONNECTED_POLL_SECS`); backoff **[25, 60, 180, 300] с** при отсутствии (`HEADSET_BACKOFF_SECS`).
3. **`DualEffectEngine` worker** (`commands.rs`, поток `"dual-effect-engine"`):
   - Паркуется на `Condvar::wait`, когда `active == false` (0% CPU в idle).
   - Интервалы кадров: **42 ms** (`AudioReactive`), **150 ms** (`BatteryLevel`), **70 ms** (`DualFade` / `DualPulse`), **120 ms** (когда `hw_level == 0`).

### 4.4. Polling во frontend (`ui/app.js`)
- На старте вызывается `get_overview` **один раз** (плюс фоновый `loadAudioDevices()` и тихая проверка обновлений через 4 с).
- Далее каждые **6 с** (`PRESENCE_POLL_MS = 6000`) вызывается лёгкая команда `get_presence` с защитой от наложений `presenceInFlight`.
- При `document.hidden === true` или `window-visibility-changed(false)` таймер полностью останавливается (`stopPresencePolling()`) и возобновляется при возврате видимости.

---

## 5. Аппаратные протоколы и строгие правила не-регрессии

> **КРИТИЧЕСКОЕ ПРЕДУПРЕЖДЕНИЕ:** Запрещено менять Report ID, смещения байтов, длины дескрипторов, формулы `checksum16`, таблицу `DPI_3311`, IOCTL-коды или порядок fallback без реального аппаратного захвата (Wireshark/USBPcap/ACPI dump) и синхронного обновления golden-byte тестов!

### 5.1. `asus_tuf.rs` — ASUS TUF Keyboard (`\\.\ATKACPI`)
- IOCTL: `CONTROL_CODE = 0x0022_240C`, метод `DEVS = 0x5356_4544`.
- Device IDs:
  - `TUF_KB_BRIGHTNESS = 0x0005_0021`: значение `0x80 | (level.min(3) & 0x7F)`.
  - `TUF_KB = 0x0010_0056` (fallback `TUF_KB2 = 0x0010_005A`): 6 байт `[0xB4, effect_byte, r, g, b, speed_byte]`; при `result != 1` отправляется `0xB3` и затем `0xB4` на `TUF_KB2`.
  - `TUF_KB_STATE = 0x0010_0057`: `state = 0xBD | (0x01 << 8)` + флаги `POWER_BOOT = 0x03 << 16`, `POWER_AWAKE = 0x0C << 16`, `POWER_SLEEP = 0x30 << 16`, `POWER_SHUTDOWN = 0xC0 << 16` (fallback со сброшенным битом `0x01 << 8` при `res == 0`).
- **Гибридная яркость** (`compute_hybrid_brightness(0..=100)`):
  - `0%` → `(0, 0.0)`
  - `1..=33%` → `(1, (p / 33.0).clamp(0.12, 1.0))`
  - `34..=66%` → `(2, (p / 66.0).clamp(0.50, 1.0))`
  - `67..=100%` → `(3, (p / 100.0).clamp(0.66, 1.0))`
- Маппинг эффектов: `Static`/все software dual → `0`, `Breathing` → `1`, `ColorCycle` → `2`, `Strobe` → `10`. Скорость: `Slow = 0xE1`, `Normal = 0xEB`, `Fast = 0xF5`.
- На ПК без ASUS `\\.\ATKACPI` `apply_keyboard_config` мягко делает no-op, не ломая профили и `SYNC ALL`.

### 5.2. `attack_shark.rs` — Attack Shark X11 / X6 / X3 (`VID 0x1D57`)
- PIDs: `PID_DONGLE = 0xFA60` (2.4GHz), `PID_WIRED_1 = 0xFA61`, `PID_WIRED_2 = 0xFA55`.
- Report IDs и длины (вендорский буфер → descriptor-trimmed для Windows `HidD_SetFeature`):
  - `RID_EVENT = 0x03`: interrupt-IN батарея, `len >= 5`, `buf[2] ∈ {0x40, 0x41}`, `buf[3]` = состояние (`1=discharging`, `2=full`, `3=charging`), `buf[4]` = `%`.
  - `RID_DPI = 0x04`: `DPI_LEN = 0x38` (56 байт), trimmed **52** байта; checksum16 BE `buf[3..50]` → `buf[50..52]`.
  - `RID_LIGHT = 0x05`: `LIGHT_LEN = 0x0F` (15 байт), trimmed **13** байт; checksum16 BE `buf[3..11]` → `buf[11..13]`.
  - `RID_POLL = 0x06`: `POLL_LEN = 0x09` (9 байт), trimmed **7** байт; `buf[3] = rate_byte` (`125→0x08`, `250→0x04`, `500→0x02`, `1000→0x01`), `buf[4] = !rate_byte`.
  - `RID_BUTTONS = 0x08`: `BUTTON_LEN = 0x3B` (59 байт), trimmed **59** байт; checksum16 BE `buf[3..57]` → `buf[57..59]`. Слоты `0`, `5`, `>18` и `read_only` не перезаписываются.
  - `RID_READ = 0xA0`: `GRANT_LEN = 0x08` — перед `GET_FEATURE` отправляется grant `[0xA0, rid, len, 0x00, param]`, пауза **260 ms**, ack-чтение `0xA0`, затем `GET_FEATURE rid`.
- Сенсор PAW3311: таблица `DPI_3311` (220 байт), диапазон `50..=26000`, `DPI_MAGIC = 20100`, `dpi_to_bytes` / `bytes_to_dpi` / `quantize_dpi`.
- **Порядок операций (не нарушать)**:
  - В командах: **validate → hardware write → save config** (не сохранять невалидные или отклонённые железом значения).
  - `apply_buttons` и `apply_static_color` — строго **read-modify-write**; при ошибке чтения возвращают `Err` вместо перезаписи настроек нулями/дефолтами.

### 5.3. `bloody.rs` — A4Tech Bloody (`VID 0x09DA`)
- Поддерживаемые именованные модели (`known_model_name`): `0x7E36` (A7/A70), `0x1003` (A9/A90), `0x7F1B` (RT5), `0xFEE3` (J95S), `0x1094` (V8M), `0x7C10` (R8), `0x172A` (V5), `0xF613` (V7), `0x11F5` (V8), `0x1485` (R7), `0x14EE` (R8-1), `0x1A5A` (R3), `0xF633` (AL9/AL90), `0xF643` (R70), а также любой другой PID `0x09DA` (имя из USB product string или `A4Tech Bloody (0xXXXX)`).
- Протокол: 72-байтный Feature Report `0x07`, `BACKLIGHT_OPCODE = 0x11`, `buf[4]` = `0x00` (read) / `0x80` (write), `buf[8]` = уровень `0..=3`.
- Порядок fallback записи: `send_feature_report` с длинами **72 → 65 → 64**, затем Output Report `dev.write` с длинами **65 → 64**.

### 5.4. `audio.rs` — WASAPI Audio & `AudioPeakMeter`
- Определение гарнитуры (`detect_is_headset`): сначала языконезависимый `PKEY_AudioEndpoint_FormFactor` (`Headphones = 3` или `Headset = 5`), затем fallback по подстрокам `HEADSET_KEYWORDS` (`навушн`, `наушн`, `гарнітур`, `гарнитур`, `headset`, `headphone`, `buds`, `gt808`, `onikuma`).
- Приоритет выбора (`select_active_headset`): `preferred_id` → default render endpoint если `is_headset` → первый render endpoint с `is_headset`.
- `list_render_devices_light()` не активирует `IAudioEndpointVolume` (быстрый путь для `get_presence`).
- `AudioPeakMeter` кэширует `IMMDeviceEnumerator` и `IAudioMeterInformation` с обновлением раз в **2 с** (`PEAK_METER_REFRESH_INTERVAL`) или немедленно при ошибке `GetPeakValue`.

### 5.5. `battery.rs` — SetupAPI Bluetooth Battery & Toast
- `DEVPKEY_Bluetooth_Battery`: `{104EA319-6EE2-4701-BD47-8DDBF425BBE5}, pid 2` (`BYTE` или `UINT32`, валидация `<= 100`).
- `DEVPKEY_Device_IsConnected`: `{83DA6326-97A6-4088-9453-A1923F573B29}, pid 15` (`DEVPROP_BOOLEAN`).
- Скоринг кандидатов: совпадение имени (`100` подстрока, `60..80` токены) + `50` если connected + `10` если `BTHENUM\{0000111E-...` (HFP AG).
- Очистка суффиксов: `Hands-Free AG Audio`, `Hands-Free AG`, `Hands-Free`.
- Toast-уведомление: `title`/`body` передаются **только** через env-переменные `LH_TOAST_TITLE` / `LH_TOAST_BODY` и экранируются через `[System.Security.SecurityElement]::Escape`.

### 5.6. `openrgb.rs` — OpenRGB SDK TCP Client
- Default `127.0.0.1:6742`, magic `b"ORGB"`, лимиты `MAX_PACKET_SIZE = 1_048_576`, `MAX_UPDATE_LEDS = 1024`.
- Таймауты: connect `450 ms`, version reply `300 ms`, read/write `800 ms`.
- Пакеты: `0` (`REQUEST_CONTROLLER_COUNT`), `1` (`REQUEST_CONTROLLER_DATA`), `40` (`REQUEST_PROTOCOL_VERSION`, `CLIENT_PROTOCOL_VERSION = 4` с fallback до `v0`), `50` (`SET_CLIENT_NAME = "DeviceHUB\0"`), `1050` (`RGBCONTROLLER_UPDATELEDS`).
- Парсер `parse_controller_data` поддерживает версии `0..=4` (+ пропуск `zone.flags` при `v >= 5`); при `num_leds == 0` суммирует `zone_led_counts`.
- Split-zone (`compute_split_point`): при 2+ зонах режет по границе зоны, ближайшей к середине `total / 2`; иначе делит пополам.

---

## 6. Справочник Tauri IPC

### 6.1. Все 39 `#[tauri::command]` эндпоинтов

#### Обзор, присутствие и логи (3)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_overview` | — | `async` (`spawn_blocking`) | Полный срез: версия, модель ПК, autostart, подключения (включая `motospeed_connected`, `motospeed_model`), батареи, `hotkey_status`, `config`. |
| `get_presence` | — | `async` (`spawn_blocking`) | Лёгкая проверка присутствия (включая `motospeed_connected`, `motospeed_model`) без Registry и `IAudioEndpointVolume`; переиспользует `battery_summary.mouse.connected`, если мышь уже подключена. |
| `open_logs_folder` | — | `async` (`spawn_blocking`) | Создаёт при необходимости и открывает `%APPDATA%\DeviceHUB\logs` в `explorer`. |

#### Клавиатура ASUS TUF, профили и пресеты (6)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `set_tuf_rgb` | `color`, `color2?`, `effect`, `speed` | `async` (`spawn_blocking`) | Обновляет активный профиль, планирует сохранение, применяет цвет/эффект. |
| `set_tuf_brightness` | `level: u8` | `async` (`spawn_blocking`) | Hybrid brightness `0..=100`, обновляет `last_nonzero_brightness`, возвращает clamped `%`. |
| `set_tuf_power_flags` | `flags: TufPowerFlags` | `async` (`spawn_blocking`) | Сначала пишет в ATKACPI (если подключена), затем сохраняет. |
| `select_profile` | `index: usize` | `async` (`spawn_blocking`) | Проверяет индекс, применяет в железо, затем сохраняет `active_profile` и `keyboard`. |
| `save_preset` | `preset: ColorPreset` | `async` | Валидация: не пустое, `<= 20` символов, максимум **24** пресета (перезапись по имени разрешена). |
| `delete_preset` | `name: String` | `async` | Удаляет пресет по точному имени. |

#### Клавиатура Motospeed / EVision USB HID (2)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_motospeed_status` | — | `async` (`spawn_blocking`) | Возвращает `{ connected, model_name, vid_pid, config: { mode, color: { r, g, b }, brightness (0..4), speed (0..5), direction (0\|1), random_color } }`. |
| `apply_motospeed_rgb` | `mode`, `r`, `g`, `b`, `brightness`, `speed`, `direction`, `randomColor` | `async` (`spawn_blocking`) | Применяет один из 15 режимов EVision (`static`, `breathing`, `spectrum`, `wave_short`, `wave_long`, `wheel`, `reactive`, `ripple`, `reactive_line`, `starlight_fast`, `blooming`, `rainbow_vertical`, `hurricane`, `visor`, `rainbow_circle`) и возвращает применённый `MotospeedConfig`. |

#### Мышь Attack Shark (6)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_mouse_status` | `refresh?: bool` | `async` (`spawn_blocking`) | При `refresh: true` читает live через `0xA0` (`from_cache: false`), иначе/при сбое — из кэша (`from_cache: true`). |
| `apply_mouse_dpi` | `config: MouseDpiConfig` | `async` (`spawn_blocking`) | Валидирует 1..8 ступеней (`50..=26000`), квантует `quantize_dpi`, пишет в мышь, затем сохраняет. |
| `apply_mouse_lighting` | `config: MouseLightingConfig` | `async` (`spawn_blocking`) | Пишет Report `0x05`, затем сохраняет. |
| `apply_mouse_polling` | `profile: u8`, `hz: u16` | `async` (`spawn_blocking`) | Допускаются только `125 \| 250 \| 500 \| 1000`. |
| `get_mouse_buttons` | `profile: u8`, `refresh?: bool` | `async` (`spawn_blocking`) | Live-чтение Report `0x08` при `refresh: true` или возврат сохранённых привязок. |
| `apply_mouse_buttons` | `profile: u8`, `bindings: Vec<MouseButtonBinding>` | `async` (`spawn_blocking`) | Read-modify-write Report `0x08`, затем сохранение. |

#### Мышь A4Tech Bloody (2)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_bloody_status` | — | `async` (`spawn_blocking`) | Детект VID `0x09DA` и чтение яркости `0..=3`. |
| `set_bloody_brightness` | `level: u8` | `async` (`spawn_blocking`) | Запись Report `0x07` (`0..=3`). |

#### Универсальные настройки Windows и сканер периферии (`win_mouse.rs`, 3)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `get_windows_mouse_settings` | — | `async` (`spawn_blocking`) | Читает `pointer_speed` (1–20), `enhance_pointer_precision`, `wheel_scroll_lines`, `double_click_ms` и имя/VID:PID основной HID-мыши. |
| `apply_windows_mouse_settings` | `pointer_speed`, `enhance_pointer_precision`, `wheel_scroll_lines`, `double_click_ms` | `async` (`spawn_blocking`) | Применяет настройки (с clamp) через Win32 API и возвращает подтверждённое состояние. |
| `scan_connected_peripherals` | — | `async` (`spawn_blocking`) | Возвращает список ACPI/USB HID устройств, дедуплицированный по `(VID, PID)`, с категорией и уровнем поддержки. |

#### Аудио и батареи (7)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `list_audio_devices` | — | `async` (`spawn_blocking`) | Список `output` и `input` WASAPI с громкостью и mute. |
| `set_audio_volume` | `device_id: String`, `volume_percent: u8` | `async` (`spawn_blocking`) | Отклоняет `\0` в `device_id`; `SetMasterVolumeLevelScalar`. |
| `set_audio_mute` | `device_id: String`, `muted: bool` | `async` (`spawn_blocking`) | Отклоняет `\0` в `device_id`; `SetMute`. |
| `get_headset_battery` | — | `async` (`spawn_blocking`) | Свежий опрос SetupAPI/USB HID с учётом `preferred_headset_id`, обновляет `battery_summary`, трей и эмитит `battery-summary-changed`. |
| `get_battery_summary` | — | sync | Возвращает снимок `BatterySummary` из памяти (без I/O). |
| `set_taskbar_widget_visible` | `visible: bool` | sync | Переключает видимость треевых иконок заряда и сохраняет. |
| `test_low_battery_notification` | — | `async` (`spawn_blocking`) | Отправляет локализованное тестовое Toast-уведомление. |

#### OpenRGB и синхронизация (4)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `scan_openrgb` | `host: String`, `port: u16` | `async` (`spawn_blocking`) | Сохраняет `host`/`port` и сканирует SDK-сервер. |
| `set_openrgb_color` | `host`, `port`, `device_index`, `led_count`, `color` | `async` (`spawn_blocking`) | Заливает устройство одним цветом. |
| `set_openrgb_split_color` | `host`, `port`, `device_index`, `led_count`, `color1`, `color2` | `async` (`spawn_blocking`) | Двухцветная заливка по границам зон (или пополам). |
| `sync_all_rgb` | `color`, `color2?`, `effect` | `async` (`spawn_blocking`) | Синхронизирует ASUS TUF + Attack Shark (сохраняя speed/brightness/sleep/debounce) + OpenRGB (включая split-zone и battery mode). |

#### Система, обновления, окно и настройки (6)
| Команда | Параметры | Тип | Примечание |
|---|---|---|---|
| `set_autostart` | `enabled: bool` | `async` (`spawn_blocking`) | Пишет/удаляет `HKCU\...\Run\DeviceHUB` через Win32 Registry API (и удаляет legacy `ASUSlightHub`). |
| `check_updates` | — | `async` (`spawn_blocking`) | Запрашивает GitHub API latest release и сохраняет результат в `AppState.last_update_check`. |
| `install_ota_update` | — | `async` (`spawn_blocking`) | Проверяет `update_is_installable(&last_check)` (обязательны `update_available == true`, `download_url` и `sha256_url`), выполняет `flush_config()` + `logging::flush_logs()` **до** запуска `--after-ota`, проверяет и атомарно обновляет exe, затем `app.exit(0)`. |
| `open_release_url` | `url: String` | sync | Открывает только URL, прошедший `is_safe_github_url`. |
| `show_main_app` | — | sync | Делегирует `show_main_window(&app)` (`unminimize` + `show` + `set_focus` + эмит `window-visibility-changed(true)`). |
| `update_app_preferences` | `minimize_to_tray`, `restore_on_startup`, `hide_disconnected`, `headset_low_battery_notify`, `headset_low_battery_threshold`, `show_taskbar_widget?`, `language?`, `theme?`, `preferred_headset_id?` | `async` | Clamps threshold `5..=50`, нормализует `language`/`theme` через `Language`/`Theme`, синхронизирует трей; при смене языка эмитит `preferences-updated`. |

### 6.2. События Tauri (Rust → UI)
| Событие | Payload | Источник | Слушатель в `ui/app.js` |
|---|---|---|---|
| `brightness-changed` | `u8` (`0..=100`) | `lib.rs` (хоткеи / меню трея) | Да |
| `battery-summary-changed` | `BatterySummary` | `lib.rs` (оба фоновых потока) | Да |
| `widget-visibility-changed` | `bool` | `lib.rs` (переключатель в меню трея) | Да |
| `window-visibility-changed` | `bool` | `lib.rs` (показ/скрытие окна, `--minimized`) | Да |
| `headset-battery-changed` | `HeadsetBatteryInfo` | `lib.rs` (поток гарнитуры) | Нет (событие для совместимости; UI читает `battery-summary-changed`) |
| `preferences-updated` | `()` | `commands.rs` (`update_app_preferences` при смене `language`) | Нет (эмитится backend'ом при смене языка) |

---

## 7. Границы безопасности (Security Boundaries)

- **CSP**: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost`.
- **DOM**: **0** вызовов `innerHTML` во всём UI.
- **URL-валидация (`system.rs`)**:
  - `is_safe_github_url`: только `https://github.com/FafuckTuf/DeviceHUB` или legacy `https://github.com/FafuckTuf/ASUSlightHub` (или с префиксом `/`), без userinfo, порта, `..`, `\`, пробелов, управляющих символов и shell-метасимволов (`& | ^ % < > " ' ` $ ; ( )`).
  - `is_safe_release_download_url`: дополнительно запрещает query/fragment и требует строгого пути `/releases/download/<tag>/<file>`.
  - `open_url_in_browser`: передаёт URL через env `LH_OPEN_URL` (без `cmd /C`).
- **OTA-обновление**:
  - `install_ota_update` использует **только** сохранённые на стороне Rust URL из `AppState.last_update_check` (frontend не может подсунуть произвольный URL).
  - Fail-closed: без `sha256_url` установка отклоняется (`download_and_schedule_ota` также всегда отклоняет вызов).
  - Проверки: размер SHA-файла `<= 64 KB`, размер exe `1 MB..=200 MB`, PE-магия `MZ`, constant-time XOR сравнение SHA-256 (`verify_sha256`).
  - Атомарная замена: `current_exe → .exe.old`, установка нового бинарника, немедленный откат при ошибке копирования или `spawn`.
- **Реестр и подпроцессы**: автозапуск и чтение BIOS работают напрямую через Win32 Registry API (без `reg.exe`). Toast-уведомления изолируют пользовательские строки через `LH_TOAST_TITLE` / `LH_TOAST_BODY` + `SecurityElement::Escape`.
- **RAII-обёртки Win32/COM** (все `unsafe` документированы `// SAFETY:`):
  - `SingleInstanceGuard` (`main.rs` — `CloseHandle`)
  - `AcpiHandle` (`asus_tuf.rs` — `CloseHandle`)
  - `ComGuard` (`audio.rs` — `CoUninitialize` только при `S_OK`/`S_FALSE`)
  - `CoTaskMemString` (`audio.rs` — `CoTaskMemFree`)
  - `DevInfoGuard` (`battery.rs` — `SetupDiDestroyDeviceInfoList`)
  - `RegKeyGuard` (`system.rs` — `RegCloseKey`)

---

## 8. Локализация (i18n) и конвенции frontend

- 3 словаря: `ui/i18n/uk.json`, `ui/i18n/ru.json`, `ui/i18n/en.json` — ровно по **327** ключей.
- Кириллица: **0** строк в `ui/i18n/en.json` и `ui/app.js`; в `ui/index.html` ровно **2** строки — названия пунктов в `<select id="prefLanguage">` (`Українська (UA)`, `Русский (RU)`).
- При отсутствии JSON-файла используется минимальный встроенный `FALLBACK_I18N` (English) в `ui/app.js`.
- Выбор языка при старте: учитывает флаг `localStorage["devicehub_lang_explicit"]` (и legacy `asuslighthub_lang_explicit`), сохранённый в `config.language` отличный от `"uk"` язык, иначе `navigator.language`.
- Локализация на стороне Rust: таблица `tr(lang, key)` + `format_low_battery_body` в `src-tauri/src/lib.rs` (меню трея, `CheckMenuItem`, тултипы, уведомления о низком заряде) и `localized_low_battery_test_copy` в `src-tauri/src/commands.rs`.
- Доступность и UX:
  - `:focus-visible` (`outline: 2px solid var(--accent)`) на кнопках, полях, селектах, ссылках, `.dev-tile`, `.preset-chip-btn`, `.preset-del-btn`.
  - `@media (prefers-reduced-motion: reduce)` отключает анимации/переходы.
  - `role="status"` + `aria-live="polite"` на тостах и статусе обновлений; `data-i18n-aria-label` для всех контролов.
  - Цветовое колесо использует Pointer Events (`pointerdown` + throttle `WHEEL_APPLY_THROTTLE_MS = 80`).
  - 4 темы через `body[data-theme]`: `fusion`, `cyber`, `crimson`, `violet`.
  - Версия приложения (`#lblAppVersion`) приходит строго из `overview.app_version` (без хардкода).

---

## 9. Сборка, тесты и Quality Gates

> На Windows с установленным Rust MSVC (`x86_64-pc-windows-msvc`) и Windows SDK команды выполняются из каталога `src-tauri` (кроме `node --check ui/app.js` — из корня репозитория).

### Обязательные проверки (совпадают с `.github/workflows/ci.yml`)
```powershell
cd src-tauri
cargo fmt --all -- --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks
cargo build --release --locked
```
Из корня репозитория:
```powershell
node --check ui/app.js
```

### Перезапись работающего `DeviceHUB.exe`
Перед `cargo build --release` или копированием нового бинарника на Windows нужно закрыть запущенный экземпляр (иначе линкер получит `Access denied`):
```powershell
Stop-Process -Name DeviceHUB -ErrorAction SilentlyContinue
```

### Распределение 51 unit-теста по модулям
| Модуль | Кол-во | Что проверяют |
|---|---:|---|
| `backends/attack_shark.rs` | 13 | DPI round-trip/quantize, action/light mode bytes, golden reports (`0x04`, `0x05`, `0x06`, `0x08` RMW), `with_static_color`, serde defaults, `checksum16`, `parse_battery_event`. |
| `commands.rs` | 7 | `compute_hybrid_brightness`, `DualFade`, `DualPulse`/`DualSplit`, `AudioPulse` clamp, `BatteryLevel`/charging, `validate_and_quantize_dpi`, `validate_preset`. |
| `config.rs` | 7 | `ConfigSaver: Send + Sync`, save/load round-trip, missing file default, corrupt `.bad-*` backup, миграция v1→v2, совместимость старого JSON, debounce/flush/shutdown. |
| `backends/openrgb.rs` | 6 | Парсинг фикстур v3 (12-LED mouse), v4 (64-LED 2-zone keyboard с matrix и segments), v0 (fallback суммы зон), усечённый буфер, `compute_split_point`, `build_update_leds_payload`. |
| `backends/system.rs` | 5 | `semver` сравнение, `is_safe_github_url`, `is_safe_release_download_url`, `verify_sha256`, `battery_percent_to_color`. |
| `backends/bloody.rs` | 4 | Golden read/write report `0x07`, clamp, VID/PID/model helpers, serde defaults. |
| `backends/audio.rs` | 2 | Детект гарнитуры по `FormFactor` и локализованным именам, приоритет `select_active_headset`. |
| `backends/battery.rs` | 2 | Очистка суффиксов `Hands-Free*`, скоринг совпадений имён. |
| `traits.rs` | 2 | `RgbColor` hex round-trip, `lerp` и `scale`. |
| `tray_badge.rs` | 2 | Валидные 32×32 RGBA-буферы, различие иконок `M`/`H` при одинаковом цвете. |
| `logging.rs` | 1 | Ротация лога при превышении **1 MB**. |
| **Итого** | **51** | |

---

## 10. Матрица аппаратной верификации и оставшиеся задачи

### Проверено на реальном железе / в коде vs требует живой проверки (`🔬`)
- **Готово и покрыто unit-тестами / локальной проверкой**:
  - Сборка `DeviceHUB.exe` (`4,280,320` байт / `4.08 MB`), `rustfmt`, `clippy -D warnings -W clippy::undocumented_unsafe_blocks`, **105** тестов, `ui/i18n` (385 ключей × 3), 0 `innerHTML`.
  - Golden-byte отчёты `attack_shark.rs` (`0x04`, `0x05`, `0x06`, `0x08`), `bloody.rs` (`0x07`), `motospeed.rs` (`0x04`), `usb_headset.rs` (80+ PID), бинарные фикстуры `openrgb.rs` (`v0`, `v3`, `v4`), миграция/восстановление `config.rs`, динамическая ротация `logging.rs`.
- **Требует ручной проверки на реальном железе / окружении (`🔬`)**:
  - `🔬` **C8**: восстановление подсветки и фоновых воркеров после выхода из сна Windows (Sleep/Hibernate Resume).
  - `🔬` **C9**: отображение Toast-уведомлений на «чистой» Windows (проверка регистрации AUMID `'DeviceHUB'`).
  - `🔬` **C2**: живое чтение настроек Attack Shark через Feature Report `0xA0` на физическом донгле/кабеле.
  - `🔬` **C4**: интеграционная проверка с реальным сервером OpenRGB (особенно `v4`/`v5` и split-zone на многозонных устройствах).
  - `🔬` **Tray idle CPU**: 10-минутный замер CPU/RAM в свёрнутом состоянии в трее.

### Отложенные P3-улучшения (не блокируют v0.5.0)
- **E2**: декомпозиция крупных файлов (`commands.rs` — 1405 строк, `attack_shark.rs` — 1264 строки, `ui/app.js` — 1588 строк) на подмодули.
- **E6**: модульный реестр устройств (расширение `RgbController` в плагинный/динамический реестр для добавления новых брендов без правок центрального `lib.rs`/`commands.rs`).
