# AGENTS-INFO — ASUSlightHub v0.3.0

Windows-only утилита (Rust + Tauri v2) для управления RGB/периферией вместо Armoury Crate. GPL-3.0. Один exe (~4.6 МБ), живёт в трее.

## Стек
- Backend: Rust 2021, `tauri 2` (tray-icon, image-png), `tauri-plugin-global-shortcut`, `hidapi`, `windows` 0.58 (WASAPI, DeviceIoControl, PnP, Power), serde, dirs, log/env_logger.
- Frontend: vanilla JS/HTML/CSS без сборщика (`ui/`), общение с Rust через Tauri `invoke` и события (`brightness-changed`, `widget-visibility-changed`).
- Release-профиль: `opt-level="s"`, LTO, `panic="abort"`, strip. Любая паника роняет приложение.

## Структура
```
src-tauri/
  Cargo.toml, tauri.conf.json, build.rs, capabilities/default.json
  src/
    main.rs        — точка входа, вызывает lib
    lib.rs         — setup Tauri: окно, трей (main/headset/mouse), хоткеи, фоновые потоки опроса батарей, обновление тултипов
    commands.rs    — все #[tauri::command], AppState, DualEffectEngine, apply_keyboard_config
    config.rs      — AppConfig (JSON в dirs-конфиге), KeyboardConfig, пресеты, TufPowerFlags, SavedMouseConfig
    traits.rs      — RgbColor (hex, lerp, scale) и общие типы эффектов/скорости
    tray_badge.rs  — рендер числовых иконок батареи для трея
    backends/
      asus_tuf.rs    — клавиатура через \\.\ATKACPI (DeviceIoControl): яркость, режим/цвет/скорость, power-флаги
      attack_shark.rs— мыши Attack Shark по HID: DPI-стадии, подсветка, polling, кнопки, батарея (самый большой файл)
      bloody.rs      — A4Tech Bloody (VID 0x09DA), только подсветка
      audio.rs       — WASAPI: устройства, громкость, mute, пик выхода (для Audio Pulse)
      battery.rs     — батарея BT-наушников (PnP DEVPKEY_Bluetooth_Battery) + Windows Toast
      openrgb.rs     — TCP-клиент OpenRGB SDK (127.0.0.1:6742): scan, цвет, split, sync all
      system.rs      — автозапуск, проверка GitHub-релизов, батарея ноутбука, открытие URL
ui/ index.html, app.js (~47 КБ, монолит), styles.css
```

## Как работает
1. `lib.rs` строит `AppState` (config в `Mutex`, `dual_engine`, контроллеры), регистрирует команды, трей и глобальные хоткеи (`Ctrl+Alt+↑/↓` ±10%, `Ctrl+Alt+L` toggle).
2. UI вызывает команды из `commands.rs` (клавиатура, мышь, аудио, OpenRGB, батарея, настройки, апдейты).
3. Клавиатура: железных уровней яркости 3, поэтому плавные 0–100% = аппаратный уровень + программное `RgbColor::scale`. Программные эффекты (Dual Fade/Pulse, Audio Pulse) крутит `DualEffectEngine` в отдельном потоке, при возврате на аппаратные режимы поток простаивает.
4. Фоновые потоки периодически читают батарею мыши и наушников → обновляют иконки/тултипы в трее и шлют Toast при падении ниже порога.
5. Конфиг сохраняется в JSON (`config_path()`) при каждом изменении; хоткеи тоже пишут конфиг.
6. Автообнаружение: плитки устройств в UI исчезают/появляются при подключении/отключении.

## Команды (commands.rs, основные группы)
keyboard (apply/presets/profiles/power flags), mouse (status, dpi, lighting, polling, buttons, battery), audio (`list_audio_devices`, `set_audio_volume`, `set_audio_mute`), openrgb (`scan_openrgb`, `set_openrgb_color`, `set_openrgb_split_color`, `sync_all_rgb`), battery (`get_headset_battery`, `get_battery_summary`, `test_low_battery_notification`), app (`check_updates`, `open_release_url`, `set_taskbar_widget_visible`, `show_main_app`, `update_app_preferences`).

## Сборка
```powershell
cd src-tauri
cargo build --release   # -> target\release\ASUSlightHub.exe
```
Нужны Windows 10/11, Rust MSVC, VS Build Tools.

## Заметки для агентов / риски
- Тестов и CI нет. Проверять вручную на железе (ASUS TUF, Attack Shark X11).
- `traits.rs` — по сути только общие типы, единого трейта-абстракции бэкендов нет; каждый бэкенд вызывается напрямую из `commands.rs`.
- `config.lock().unwrap()` в `lib.rs` — отравленный mutex при панике; при `panic=abort` не критично, но стоит учесть.
- Протоколы HID/ACPI — сырые байты; изменения в `attack_shark.rs` / `asus_tuf.rs` делать осторожно, ошибки могут привести к некорректной прошивке/настройкам устройства.
- В `lib.rs` строки трея на украинском с эмодзи; при правках сохранять UTF-8 (README в консоли PowerShell показывается кракозябрами из-за кодировки).
- Только Windows: `windows` crate, WASAPI, ATKACPI — не портируется без переписывания бэкендов.
- Язык интерфейса: UA / RU / EN; 4 темы; 11 пресетов.
