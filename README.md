# DeviceHUB

> Formerly **ASUSlightHub** — existing settings in `%APPDATA%\ASUSlightHub\config.json` are migrated automatically on first launch.
>
> **Language / Язык:** [English](#english) · [Русский](#русский)

---

<a id="english"></a>
## English

### Why I built this
If you own an **ASUS TUF** laptop, you probably know the pain: Armoury Crate is huge, eats RAM, and runs a dozen background services just to change your keyboard color. Lightweight alternatives like G-Helper are great for performance, but their RGB controls are super basic and inconvenient if you like tweaking your setup.

**DeviceHUB** (formerly ASUSlightHub) started as a personal project to solve that exact problem — a clean, fast, **Gigabyte RGB Fusion 2.0-inspired** hub written in **Rust + Tauri v2**. It compiles into a single **~4.4 MB `.exe`**, uses **0% CPU when idle in the tray**, and brings **Motherboard RGB view** & keyboard RGB, **Attack Shark & gaming mice** settings, **Bluetooth & 2.4 GHz USB HID headset** battery monitoring, Windows audio controls, a full **Gamepad Tester + Xbox 360 / DualShock 4 emulation + Gyroscope** suite, and **OpenRGB** devices together behind a clean **unified Hub tab**.

---

### What it can do right now (v0.10.0)

#### 1. Motherboard RGB View & ASUS TUF Keyboard Control (`\\.\ATKACPI`)
- **Native Motherboard Detection & Interactive ATX SVG**: reads `BaseBoardManufacturer` & `BaseBoardProduct` natively from `HKLM\HARDWARE\DESCRIPTION\System\BIOS` (filtering OEM placeholders and normalizing vendors like ASUS, GIGABYTE, MSI, ASRock, Lenovo, HP, Dell, Acer). The main stage displays a portrait ATX (`380×440`, 244×305 mm proportions) interactive RGB Motherboard SVG (`#mbSvg` — Rear I/O shroud, VRM heatsinks, CPU socket, 4 vertical DDR5 RGB RAM slots, M.2 NVMe shield with live detected model silkscreen, reinforced PCIe x16, audio isolation trace, chipset RGB emblem, and 5V ARGB header) by default whenever recognized. On ASUS TUF laptops with `\\.\ATKACPI`, a compact `Motherboard | Keyboard` toggle lets you flip between both views; on desktop PCs without TUF ACPI, the laptop keyboard is never shown.
- **No Armoury Crate required** — talks directly to the ASUS System Control Interface driver via Win32 `DeviceIoControl`.
- **RGB Fusion 2.0-style interface**: circular HSV color wheel, live glowing SVG keyboard preview, RGB/HEX fields, quick swatches, **11 built-in presets** (+ custom saved presets), **4 UI themes** (`Fusion Orange`, `Cyber Cyan`, `ROG Crimson`, `Stealth Violet`), **UA / RU / EN language switcher**, and **3 instant profiles (P1 / P2 / P3)**.
- **Smooth 0–100% brightness (1% steps)**: ASUS TUF keyboards only have 3 hardware brightness levels (33% / 66% / 100%). DeviceHUB combines those hardware steps with smooth RGB scaling so you can actually set 15%, 40%, 50%, 75%, etc.
- **Hardware, Dual-Color & Audio-Reactive effects**:
  - Hardware: `Static`, `Pulse` (Breathing), `Flash` (Strobe), `Color Cycle`, `Off`.
  - Software Dual-Color: `Dual Fade` and `Dual Pulse` — smooth crossfade or alternating pulse between Color 1 and Color 2.
  - **Audio Pulse (Audio-Reactive RGB)**: live WASAPI peak metering that pulses the keyboard in real time to your music and games (0% CPU when switched back to hardware modes).
- **Power states, Autostart, Auto-Update & Global Hotkeys**: 1-click **Start with Windows**, built-in **GitHub update checker**, backlight power states (`Awake / Boot / Sleep / Shutdown`), and global hotkeys `Ctrl + Alt + ↑ / ↓` (±10%), `Ctrl + Alt + L` (toggle keyboard On/Off), and `Ctrl + Alt + B` (toggle battery overlay On/Off in games).

#### 2. Gaming Mice — Universal Windows Controls, Attack Shark & Bloody
- **Universal Native Mode (ANY mouse)** (`win_mouse.rs`): control Windows pointer speed (`1–20`), Enhance Pointer Precision (mouse acceleration), wheel scroll lines (`1–20`), and double-click interval (`200–900 ms`) via native Win32 APIs (`SystemParametersInfoW` / `SetDoubleClickTime`) — works out of the box with every USB/Bluetooth mouse.
- **Connected Peripheral Scanner & Smart Auto-Tab**: scans connected ACPI & USB HID peripherals (mice, keyboards, headsets, controllers) deduplicated by `(VID, PID)` with support tier detection (`native_rgb`, `native_mouse`, `native_battery`, `openrgb_ready`, `windows_native`).
- **Modular native RGB drivers (`src-tauri/src/drivers/`) — zero OpenRGB required**: **84 verified PIDs** across **Logitech G** (26), **Razer** (37), **Redragon** (12), **HyperX Pulsefire** (7), and **SteelSeries Rival 3** (2), controllable directly in the **Devices** tab and synced via **`SYNC ALL`**.
- Native USB HID support for the **Attack Shark** family (**X11, X6, X3, X3 Max, M3**) and **all A4Tech Bloody mice** (`VID 0x09DA`: **A80, A70, A90, A60, V5/V7/V8/V8M, R3/R7/R8/R70, AL9/AL90, J95S**, etc. — backlight control without Bloody 7).
- Plus **universal RGB support** for additional brands via the built-in **OpenRGB SDK** client.
- **6 DPI stages (50–26,000 DPI)** with individual stage colors.
- **Sensor & performance**: Polling Rate (`125 / 250 / 500 / 1000 Hz`), Lift-Off Distance (`1 / 2 / 3 mm`), Angle Snapping, Motion Sync, Ripple Control, Debounce (`4–50 ms`), and sleep timers.
- **Button remapping** (HID Report `0x08`: Left/Right/Middle, DPI Cycle, Side Forward/Backward -> clicks, media, volume, rapid fire, DPI +/-).
- **Lighting & live battery**: control LED modes/brightness/speed and track battery telemetry continuously across all vendor HID collections.

#### 3. Headsets, Audio & Windows Taskbar Battery Icons
- **Windows WASAPI audio mixer**: instant volume sliders and mute buttons for all active headphones, speakers, and microphones.
- **Bluetooth & 2.4 GHz USB HID headset battery monitor**: automatically reads battery % from Windows PnP (`DEVPKEY_Bluetooth_Battery`) for Bluetooth headsets (works with realme Buds, Onikuma GT808 in BT mode, etc.) and over native USB HID (`usb_headset.rs`) for 2.4 GHz wireless dongles (SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer, and standard HID Battery devices), including charging state.
- **Low-battery Windows notifications**: native Windows Toast alerts when your headset drops below a chosen threshold (`10%–30%`), with a toggle to turn them on/off anytime.
- **Native Windows Taskbar Battery Overlay + 12h Hover Card (`taskbar_widget.rs`, `battery_history.rs`)**: per-pixel alpha Win32 overlay near the clock (UI Automation tray detection for both standard Windows 11 and Windhawk / floating docks) showing mouse, headset, extra Bluetooth devices (gamepads, phones, speakers, keyboards), and laptop battery. Hover or click for a rounded Windows 11 card with a **12-hour battery chart** and ETA. Stays visible in borderless games, freely draggable in X/Y with saved position, **5 background modes** (`Dark`, `Transparent`, `Light`, `Theme Accent`, `Auto`), and instant toggle via `Ctrl + Alt + B` or tray menu.
- **Native Windows Taskbar numeric battery icons**: optional crisp numeric icons rendered in Rust directly inside the Windows system tray (next to the clock).

#### 4. Unified Hub Tab: Devices, OpenRGB & Sync (`#navHub`)
- Groups **Devices**, **OpenRGB**, and **Gamepad** into one clean topbar tab (**Hub & Tools**) with an internal segmented sub-tab bar, keeping topbar device tiles spacious so names never truncate.
- Built-in TCP client for **OpenRGB SDK Server** (`127.0.0.1:6742`).
- **Split 2-Color mode** for multi-LED OpenRGB devices (left half = Color 1, right half = Color 2).
- **One-click `SYNC ALL`** to sync keyboard, mouse, and OpenRGB devices together.
- **Auto-detect**: unplug a mouse, headset, or gamepad and its tab/tile disappears automatically; plug it back in and it returns.

#### 5. Gamepad Tester, Calibration, Gyroscope & Xbox 360 / DualShock 4 Emulation
- **XInput + DirectInput (`joyGetPosEx`) reader** (`gamepad.rs`): works with Xbox, PlayStation, Switch Pro, and generic USB/Bluetooth gamepads, with DirectInput layout presets (`generic`, `ps_dinput`, `playstation`, `swapped_zr`, `swapped_z`).
- **Pure-Rust `ViGEmBus` emulation** (`vigem.rs`, zero C++ deps): turn any generic or DirectInput gamepad into a virtual **Xbox 360** or **DualShock 4** controller (including DS4 touchpad click) so it works out of the box in modern PC games. Unplugs the virtual controller cleanly on exit.
- **Photorealistic SVG controllers & live tester**: 3D-shaded inline SVG visuals (Xbox Series X|S Carbon Black and PlayStation DualShock 4 / DualSense Jet Black with interactive lightbar and 2-finger multitouch touchpad), 2D stick drift/circularity canvases, and simple mode + collapsible Advanced settings.
- **Calibration & tuning**: radial inner/outer/anti-deadzone, stick response curves (`Linear`, `Precision`, `Aggressive`, custom gamma), trigger deadzone & hair-trigger, and rumble test.
- **USB HID IMU Gyroscope & Touchpad**: native DualShock 4, DualSense, and Nintendo Switch Pro gyro with calibration, `SendInput` mouse-delta aim, and right-stick mixing; plus 2-finger multitouch touchpad and physical click reading on Sony DS4/DualSense.
- **Efficient runtime & auto-hide**: runs emulation at 250 Hz and live tester updates at 60 Hz with **0% idle CPU** on a `Condvar`. `get_overview` and `get_presence` exclude DeviceHUB's own virtual ViGEm slot, hiding the Gamepad sub-tab completely when no physical gamepad is connected.

---

### Hardware Verification Status

| Device / Subsystem | Status | Notes |
| --- | --- | --- |
| Native Motherboard SMBIOS Detection (`system.rs`) | Verified by unit tests; Win32 native | Reads `BaseBoardManufacturer` & `BaseBoardProduct` from `HKLM\HARDWARE\DESCRIPTION\System\BIOS`; interactive ATX `#mbSvg` view |
| ASUS TUF Laptop Keyboard (`\\.\ATKACPI`) | Verified on hardware | Direct Win32 `DeviceIoControl` RGB, brightness & power states |
| Universal Windows Mouse & Peripheral Scanner (`win_mouse.rs`) | Verified by unit tests; Win32 native | Any mouse pointer speed, acceleration, scroll lines, double-click speed & HID/ACPI inventory (**48** Tauri IPC commands total) |
| Gamepad Suite (`gamepad.rs`, `vigem.rs`) | Verified by unit tests; hardware check pending for some controllers | XInput + DirectInput reader, pure-Rust ViGEmBus X360/DS4 emulation, DS4/DualSense/Switch Pro IMU gyro, DS4/DualSense 2-finger touchpad |
| Modular Native RGB Drivers (`src-tauri/src/drivers/`) | Verified by OpenRGB protocol spec / golden-byte tests; hardware check pending | **84 PIDs** — **Logitech G** (26: 19 mice, 7 headsets), **Razer** (37: 35 mice, 2 headsets), **Redragon** (12 mice), **HyperX Pulsefire** (7 mice), **SteelSeries Rival 3** (2 mice); zero OpenRGB required |
| Motospeed / EVision USB RGB Keyboards (`0x0C45` / `0x320F`, `UsagePage 0xFF1C`) | Verified by OpenRGB protocol spec / tests; hardware check pending | 15 EVision lighting modes, color/random, brightness (`0–4`), speed (`0–5`), direction; Sinowealth `0x258A` intentionally excluded for safety |
| Attack Shark X11 (`VID 0x1D57`) | Verified on hardware | USB HID DPI, polling, buttons, lighting & battery |
| Attack Shark X6 / X3 / X3 Max / M3 | Verified by spec/code | Shared PAW3311/HID report protocol |
| A4Tech Bloody (`VID 0x09DA`) | Verified by spec/code | Feature Report `0x07` backlight control (`A70/A80/A90/V/R/AL/J`) |
| Bluetooth Headsets (`DEVPKEY_Bluetooth_Battery`) | Verified on hardware | *realme Buds T310* (zero-PowerShell native Win32 SetupAPI) |
| 2.4 GHz USB HID Headsets (`usb_headset.rs`) | Verified by spec/code | SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer & standard HID Battery |
| Windows Audio / WASAPI Peak Meter | Verified on hardware | Native COM volume, mute, `FormFactor` & audio-reactive pulse |
| OpenRGB SDK (`127.0.0.1:6742`) | Verified by spec/code | Protocol parser unit-tested against golden fixtures |

### Security & Telemetry Notes
- **Zero-PowerShell native Win32 polling:** Bluetooth battery levels, audio endpoints, peak metering, single-instance locking, and Windows autostart use native Win32/COM/Registry APIs (`SetupAPI`, `WASAPI`, `RegSetValueExW`) without spawning PowerShell.
- **SHA-256 OTA verification:** Releases include `DeviceHUB.exe.sha256` (legacy `ASUSlightHub.exe.sha256` fallback supported); the in-app updater validates official GitHub HTTPS URLs and verifies SHA-256 checksums with rollback on failure. See [SECURITY.md](SECURITY.md) for details.

### Download & Build
- **Ready-to-run binary:** grab `DeviceHUB.exe` from [Releases](https://github.com/FafuckTuf/DeviceHUB/releases).
- **Build from source (Windows 10/11 + Rust MSVC + VS Build Tools):**
  ```powershell
  cd src-tauri
  cargo build --release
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

**DeviceHUB** (ранее ASUSlightHub) делался для себя как лёгкая, быстрая и реально удобная замена всему этому зоопарку — в стиле **Gigabyte RGB Fusion 2.0**, полностью на **Rust + Tauri v2**. Итоговый файл весит всего **~4.4 МБ**, в трее почти не ест ресурсы (**0% CPU в простое**) и объединяет в одном окне **схему материнской платы (Motherboard RGB view)** и клавиатуру ASUS TUF, **игровые мышки (линейка Attack Shark и любые другие через OpenRGB)**, управление звуком и зарядом **Bluetooth и 2.4 GHz USB HID наушников**, **тестер геймпадов с эмуляцией Xbox 360 / DualShock 4 и гироскопом**, а также прочую RGB-периферию в единой вкладке **Hub**.

---

### Что уже умеет программа (v0.10.0)

#### 1. Материнская плата (ATX SVG) и подсветка клавиатуры ASUS TUF (`\\.\ATKACPI`)
- **Нативное определение материнской платы и интерактивная ATX-схема**: программа читает `BaseBoardManufacturer` и `BaseBoardProduct` напрямую из `HKLM\HARDWARE\DESCRIPTION\System\BIOS` (фильтруя заглушки OEM и нормализуя бренды вроде ASUS, GIGABYTE, MSI, ASRock, Lenovo, HP, Dell, Acer). На главном экране по умолчанию отображается портретная ATX (`380×440`, пропорции 244×305 мм) интерактивная RGB-схема платы (`#mbSvg` — кожух Rear I/O, радиаторы VRM, сокет CPU, 4 вертикальных слота DDR5 RGB RAM, радиатор M.2 NVMe с названием обнаруженной модели, усиленный PCIe x16, аудиотракт, RGB-эмблема чипсета и коннектор 5V ARGB). На ноутбуках ASUS TUF с `\\.\ATKACPI` доступен компактный переключатель `Motherboard | Keyboard`; на настольных ПК без TUF ACPI клавиатура ноутбука не показывается.
- **Работает напрямую через системный драйвер ASUS** (`DeviceIoControl`) — без Armoury Crate и лишних фоновых служб.
- **Дизайн в духе Gigabyte RGB Fusion 2.0**: круглое цветовое колесо HSV, живая SVG-схема клавиатуры, ввод `R / G / B` и `HEX`, **11 готовых пресетов** (+ свои), **4 темы интерфейса** (`Fusion Orange`, `Cyber Cyan`, `ROG Crimson`, `Stealth Violet`), **переключатель языка (UA / RU / EN)** и **3 быстрых профиля (P1 / P2 / P3)**.
- **Плавная яркость от 0% до 100% (шаг 1%)**: аппаратные уровни ASUS TUF + плавное масштабирование RGB — можно выставить 15%, 40%, 50%, 75% и любое другое значение.
- **Эффекты, двухцветные переливы и Audio Pulse**:
  - Аппаратные: `Static`, `Pulse` (дыхание), `Flash` (стробоскоп), `Color Cycle`, `Off`.
  - Программные двухцветные: `Dual Fade` и `Dual Pulse` — плавный перелив или чередование между **Цветом 1** и **Цветом 2**.
  - **Audio Pulse (аудио-реактивная подсветка)**: пульсация клавиатуры в реальном времени в такт музыке и звукам в играх (через Windows WASAPI; при переключении на обычные режимы фоновый поток полностью засыпает с 0% CPU).
- **Автозапуск, автопроверка обновлений и хоткеи**: **автозапуск вместе с Windows** в один клик, **проверка обновлений с GitHub**, режимы питания (`Awake / Boot / Sleep / Shutdown`) и глобальные хоткеи `Ctrl + Alt + ↑ / ↓` (±10%), `Ctrl + Alt + L` (вкл/выкл клавиатуры) и `Ctrl + Alt + B` (вкл/выкл виджета заряда прямо в игре).

#### 2. Игровые мышки (универсальный режим Windows + Attack Shark + Bloody)
- **Universal Native Mode (любая мышь)** (`win_mouse.rs`): настройка скорости указателя Windows (`1–20`), акселерации (Enhance Pointer Precision), строк прокрутки колеса (`1–20`) и интервала двойного клика (`200–900 мс`) напрямую через Win32 (`SystemParametersInfoW` / `SetDoubleClickTime`).
- **Сканер подключённой периферии и Smart Auto-Tab**: автоматический поиск ACPI и USB HID устройств (мыши, клавиатуры, гарнитуры, геймпады) с дедупликацией по `(VID, PID)` и определением уровня поддержки (`native_rgb`, `native_mouse`, `native_battery`, `openrgb_ready`, `windows_native`).
- **Модульные нативные RGB-драйверы (`src-tauri/src/drivers/`) — без OpenRGB**: **84 проверенных PID** для **Logitech G** (26), **Razer** (37), **Redragon** (12), **HyperX Pulsefire** (7) и **SteelSeries Rival 3** (2), с управлением во вкладке **Устройства** и поддержкой **`SYNC ALL`**.
- Нативная работа по USB HID со всей линейкой **Attack Shark** (**X11, X6, X3, X3 Max, M3**) и **всеми мышками A4Tech Bloody** (`VID 0x09DA`: **A80, A70, A90, A60, V5/V7/V8/V8M, R3/R7/R8/R70, AL9/AL90, J95S** и др.) — без тяжёлого фирменного софта Bloody 7.
- Поддержка **других RGB-устройств** (Corsair, Ajazz и др.) через встроенный **OpenRGB SDK**.
- **6 уровней DPI (от 50 до 26 000 DPI)** с индивидуальным цветом под каждый уровень.
- **Тонкая настройка сенсора**: Polling Rate (`125 / 250 / 500 / 1000 Гц`), высота отрыва LOD (`1 / 2 / 3 мм`), Angle Snapping, Motion Sync, Ripple Control, Debounce (`4–50 мс`) и таймеры сна.
- **Переназначение кнопок мышки** (HID Report `0x08`: клики, медиа, громкость, Rapid Fire, DPI +/-, отключение кнопок).
- **Подсветка и заряд**: настройка режимов/яркости/скорости LED и фоновый мониторинг заряда батареи по HID.

#### 3. Наушники, звук и заряд прямо в панели задач Windows
- **Быстрый микшер Windows (WASAPI)**: плавная громкость и быстрый Mute для всех подключённых наушников, колонок и микрофонов.
- **Отслеживание заряда Bluetooth и 2.4 GHz USB HID гарнитур**: программа читает процент заряда Bluetooth-наушников из Windows (проверено на *realme Buds T310*, работает с *Onikuma GT808* в BT-режиме и другими BT-гарнитурами) и беспроводных 2.4 GHz донглов через нативный USB HID (`usb_headset.rs`: SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer и стандартные HID Battery), включая статус зарядки.
- **Уведомления о низком заряде**: нативные уведомления Windows при падении заряда ниже выбранного порога (`10%–30%`), с возможностью включить/выключить и кнопкой теста.
- **Нативный виджет заряда возле часов + карточка с 12-часовым графиком (`taskbar_widget.rs`, `battery_history.rs`)**: лёгкий Win32-оверлей с UI Automation (работает и на стандартной Windows 11, и с Windhawk / док-панелью) для мышки, гарнитуры, других Bluetooth-устройств (геймпады, телефоны, колонки) и батареи ноутбука. При наведении/клике открывается карточка с уровнем заряда, типом подключения, прогнозом времени и 12-часовым графиком. Работает поверх borderless-игр, свободно перетаскивается мышкой (позиция сохраняется), поддерживает **5 режимов фона** (`Тёмный`, `Прозрачный`, `Светлый`, `Цвет темы`, `Авто`) и быстрое переключение по `Ctrl + Alt + B`.
- **Цифровые иконки заряда в трее Windows**: опциональные иконки с цифрой заряда отдельно для гарнитуры и мышки в системном трее.

#### 4. Единая вкладка Hub: Устройства, OpenRGB и синхронизация (`#navHub`)
- **Устройства**, **OpenRGB** и **Геймпад** собраны в одну аккуратную вкладку верхней панели (**Hub & Tools**) с внутренним сегментированным переключателем подвкладок — плитки устройств не обрезаются и не теснятся.
- Встроенный лёгкий клиент **OpenRGB SDK** (`127.0.0.1:6742`) — если поменяешь мышку, наушники или добавишь LED-ленту, программа подхватит их без переписывания кода.
- **Режим Split 1 + 2**: для многозонных устройств OpenRGB можно покрасить левую половину в Цвет 1, а правую — в Цвет 2.
- **Кнопка `SYNC ALL`**: синхронизирует подсветку всех подключённых устройств в один клик.
- **Авто-детекция**: отключил мышку, гарнитуру или геймпад — вкладка/плитка исчезла; подключил обратно — сразу появилась.

#### 5. Тестер геймпадов, калибровка, гироскоп и эмуляция Xbox 360 / DualShock 4
- **Чтение XInput и DirectInput (`joyGetPosEx`)** (`gamepad.rs`): поддержка Xbox, PlayStation, Switch Pro и любых универсальных USB/Bluetooth-геймпадов с пресетами раскладок DirectInput (`generic`, `ps_dinput`, `playstation`, `swapped_zr`, `swapped_z`).
- **Эмуляция `ViGEmBus` на чистом Rust** (`vigem.rs`, без C++-зависимостей): превращает обычный или DirectInput-геймпад в виртуальный **Xbox 360** или **DualShock 4** (включая клик тачпада DS4), чтобы он без проблем работал в современных ПК-играх. При выходе виртуальный контроллер корректно отключается.
- **Реалистичные SVG-контроллеры и тестер**: 3D-затенённые встроенные SVG-модели (Xbox Series X|S Carbon Black и PlayStation DualShock 4 / DualSense Jet Black с интерактивной подсветкой и 2-пальцевым тачпадом), 2D-холсты проверки дрифта/круговости стиков, простой режим и сворачиваемые расширенные настройки.
- **Калибровка и кривые**: радиальные inner/outer/anti-deadzone, кривые отклика стиков (`Linear`, `Precision`, `Aggressive`, своя gamma), мёртвая зона и hair-trigger для курков, тест вибрации.
- **USB HID IMU-гироскоп и тачпад**: нативная работа с гироскопом DualShock 4, DualSense и Nintendo Switch Pro (калибровка, прицеливание мышью через `SendInput` и подмешивание к правому стику), а также 2-пальцевый мультитач-тачпад и клик на Sony DS4/DualSense.
- **Экономичный рантайм и автоскрытие**: эмуляция работает на 250 Гц, поток тестера — на 60 Гц, в простое — **0% CPU** на `Condvar`. `get_overview` и `get_presence` не считают собственный виртуальный слот ViGEm, поэтому подвкладка геймпада полностью скрывается, когда физические контроллеры отключены.

---

### Статус проверки на железе

| Устройство / подсистема | Статус | Примечание |
| --- | --- | --- |
| Нативное определение материнской платы (`system.rs`) | Проверено тестами; нативный Win32 | Читает `BaseBoardManufacturer` и `BaseBoardProduct` из `HKLM\HARDWARE\DESCRIPTION\System\BIOS`; интерактивная ATX-схема `#mbSvg` |
| Клавиатура ASUS TUF (`\\.\ATKACPI`) | Проверено на железе | Прямой Win32 `DeviceIoControl` (цвет, яркость, режимы питания) |
| Универсальные настройки мыши и сканер периферии (`win_mouse.rs`) | Проверено тестами; нативный Win32 | Скорость курсора, акселерация, прокрутка, двойной клик для любой мыши и инвентарь HID/ACPI (всего **48** команд Tauri IPC) |
| Геймпад (`gamepad.rs`, `vigem.rs`) | Проверено тестами; часть контроллеров ожидает проверки на железе | XInput + DirectInput, ViGEmBus X360/DS4 на чистом Rust, гироскоп DS4/DualSense/Switch Pro, 2-пальцевый тачпад DS4/DualSense |
| Модульные нативные RGB-драйверы (`src-tauri/src/drivers/`) | Проверено по спецификации OpenRGB / golden-byte тестам; ожидает проверки на железе | **84 PID** — **Logitech G** (26: 19 мышей, 7 гарнитур), **Razer** (37: 35 мышей, 2 гарнитуры), **Redragon** (12 мышей), **HyperX Pulsefire** (7 мышей), **SteelSeries Rival 3** (2 мыши); без OpenRGB |
| USB RGB клавиатуры Motospeed / EVision (`0x0C45` / `0x320F`, `UsagePage 0xFF1C`) | Проверено по спецификации OpenRGB / тестам; ожидает проверки на железе | 15 режимов подсветки EVision, цвет/случайный, яркость (`0–4`), скорость (`0–5`), направление; Sinowealth `0x258A` намеренно исключён ради безопасности |
| Attack Shark X11 (`VID 0x1D57`) | Проверено на железе | USB HID DPI, polling rate, кнопки, подсветка и заряд |
| Attack Shark X6 / X3 / X3 Max / M3 | Проверено по спецификации/коду | Общий протокол PAW3311 / HID-отчётов |
| A4Tech Bloody (`VID 0x09DA`) | Проверено по спецификации/коду | Управление подсветкой через Feature Report `0x07` |
| Bluetooth-гарнитуры (`DEVPKEY_Bluetooth_Battery`) | Проверено на железе | *realme Buds T310* (нативный Win32 SetupAPI без PowerShell) |
| 2.4 GHz USB HID гарнитуры (`usb_headset.rs`) | Проверено по спецификации/коду | SteelSeries Arctis/Nova, Logitech G, HyperX Cloud Wireless, Corsair, Razer и стандартный HID Battery |
| Аудио Windows / WASAPI Peak Meter | Проверено на железе | Нативный COM (громкость, Mute, `FormFactor`, Audio Pulse) |
| OpenRGB SDK (`127.0.0.1:6742`) | Проверено по спецификации/коду | Парсер протокола покрыт тестами по фикстурам |

### Безопасность и нативный Win32-опрос
- **Без PowerShell:** опрос заряда Bluetooth-гарнитур, аудио-устройств, Audio Pulse, single-instance и автозапуск работают напрямую через нативные API Windows (`SetupAPI`, `WASAPI`, реестр Win32).
- **Проверка SHA-256 в OTA:** релизы публикуются с `DeviceHUB.exe.sha256` (с обратной совместимостью для `ASUSlightHub.exe.sha256`); встроенный апдейтер проверяет официальные HTTPS-ссылки GitHub и контрольную сумму SHA-256 с откатом при ошибке. Подробности в [SECURITY.md](SECURITY.md).

### Как скачать или собрать самому
- **Готовый `.exe` (без установки):** просто скачай `DeviceHUB.exe` в разделе [Releases](https://github.com/FafuckTuf/DeviceHUB/releases) и запусти.
- **Если хочешь собрать из исходников (Windows 10/11 + Rust MSVC + VS Build Tools):**
  ```powershell
  cd src-tauri
  cargo build --release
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
