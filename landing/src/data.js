// All static content and translations live at module level (no re-creation on render).
// Facts verified against DeviceHUB v2.0.1 (4.7 MB release binary, 249 unit tests, 73 Tauri IPC commands, 1001 i18n keys).

export const VERSION = "2.0.1";
export const REPO = "https://github.com/FafuckTuf/DeviceHUB";
export const RELEASES_ALL = `${REPO}/releases`;
export const LATEST_RELEASE_API = "https://api.github.com/repos/FafuckTuf/DeviceHUB/releases/latest";
export const STORAGE_LANG_KEY = "devicehub-landing-lang";

export const DEFAULT_RELEASE = {
  version: `v${VERSION}`,
  exeUrl: `${REPO}/releases/latest/download/DeviceHUB.exe`,
  exeSizeMb: "4.5 MB",
  shaUrl: `${REPO}/releases/latest/download/DeviceHUB.exe.sha256`,
  shaSizeKb: "< 1 KB",
  appImageUrl: RELEASES_ALL,
  debUrl: RELEASES_ALL,
  dmgUrl: RELEASES_ALL,
};

export const VALID_SECTIONS = ["top", "main", "devices", "features", "how", "screens", "proof", "faq", "download"];

export const LANGUAGES = [
  { code: "en", label: "EN", name: "English" },
  { code: "uk", label: "UA", name: "Українська" },
  { code: "ru", label: "RU", name: "Русский" },
];

export const BRANDS = [
  "ASUS TUF",
  "Attack Shark",
  "A4Tech Bloody",
  "Motospeed",
  "Logitech G",
  "Razer",
  "Redragon",
  "HyperX",
  "SteelSeries",
  "Corsair",
];

// Screenshot slots (relative paths matching `base: "./"` in vite.config.js).
export const SHOTS = {
  hero: { src: "./shots/hero.png", w: 1000, h: 700 },
  keyboard: { src: "./shots/keyboard.png", w: 1000, h: 700 },
  mouse: { src: "./shots/mouse.png", w: 1000, h: 700 },
  audio: { src: "./shots/audio.png", w: 1000, h: 700 },
  devices: { src: "./shots/devices.png", w: 1000, h: 700 },
  tray: { src: "./shots/tray.png", w: 600, h: 400 },
  themes: { src: "./shots/themes.png", w: 1000, h: 700 },
};

export const GALLERY_IDS = ["keyboard", "mouse", "audio", "devices", "tray", "themes"];

export const COPY = {
  en: {
    metaTitle: "DeviceHUB: RGB, audio, monitor and gamepad hub for Windows in 4.5 MB",
    skipToContent: "Skip to content",
    navLabel: "Main",
    openMenu: "Open menu",
    closeMenu: "Close menu",
    langSwitcherLabel: "Select language",
    nav: [
      { id: "devices", label: "Devices" },
      { id: "features", label: "Features" },
      { id: "how", label: "How it works" },
      { id: "screens", label: "Screenshots" },
      { id: "faq", label: "FAQ" },
    ],
    navCta: "Download",
    ctaPrimary: "Download for Windows",
    hero: {
      titleLines: ["Calm Control Center", "for RGB, audio and", "devices in 4.5 MB"],
      sub: "DeviceHUB v2.0.1 brings a flat matte 7-section Device Control Center, studio device cards, Compact Mode and safe-write confirmations across Windows, Linux and macOS — with per-game profiles, per-app audio, DDC/CI monitors, 8000 Hz tester, GPU overlay and Xbox 360 / DS4 emulation.",
      proof: "v2.0.1 · GPL-3.0 · 249 tests · 73 IPC commands · 1001 i18n keys · Zero telemetry",
    },
    brandsTitle: "Works with hardware from",
    stats: [
      { value: "4.5 MB", label: "portable Windows exe" },
      { value: "84", label: "native RGB device IDs" },
      { value: "80", label: "wireless 2.4 GHz headset IDs" },
      { value: "249", label: "Rust unit tests" },
      { value: "73", label: "Tauri IPC commands" },
    ],
    problem: {
      title: "Seven background utilities for one gaming PC is too many",
      body: "DeviceHUB replaces Armoury Crate, G HUB, DS4Windows, EarTrumpet, SoundSwitch, Twinkle Tray and MyASUS charge limits with one native exe.",
      items: [
        "One vendor app per device, each sitting in the tray and eating RAM.",
        "Switching audio output, monitor brightness and game profiles takes four separate tools.",
        "Headset battery and mic mute status stay hidden when you play borderless.",
      ],
    },
    benefits: {
      title: "Less software, full control",
      items: [
        {
          icon: "Lightning",
          title: "Per-game auto-profiles",
          body: "An event-driven Win32 watcher switches RGB profile, DDC/CI monitor brightness, power plan, audio output and gamepad emulation on launch, then restores your desktop on exit.",
        },
        {
          icon: "FileArchive",
          title: "Compact Mode & safe writes",
          body: "Switch between full Control Center and Compact Mode inside one 4.5 MB window. Draft Apply bars, Global Sync preview dialogs and quantized DPI notices prevent accidental writes.",
        },
        {
          icon: "BatteryCharging",
          title: "Battery, mic and GPU overlays",
          body: "Draggable taskbar battery strip with a 12h chart and red MIC OFF badge, plus a separate GPU temp, CPU and RAM overlay.",
        },
        {
          icon: "Palette",
          title: "Screen Sync and reactive RGB",
          body: "16x9 GDI Ambilight at ~15 FPS (<0.3% CPU), audio-reactive pulse, battery-mapped mouse LEDs and 84 native RGB driver IDs.",
        },
        {
          icon: "GithubLogo",
          title: "Open source, GPL-3.0",
          body: "Every HID packet is tested against golden bytes across 249 unit tests. Updates verify SHA-256 before replacing the running exe.",
        },
      ],
    },
    tagline: "One 4.5 MB Rust binary instead of seven tray utilities. Zero telemetry, zero kernel bloat.",
    how: {
      title: "Running in three steps",
      steps: [
        {
          title: "Download the exe",
          body: "Grab DeviceHUB.exe and its .sha256 file from the latest GitHub release. Windows 10 and 11.",
        },
        {
          title: "Plug in your devices",
          body: "Supported hardware shows up in the Devices tab within a few seconds. No driver bundle to install.",
        },
        {
          title: "Tune profiles and hotkeys",
          body: "Set per-game rules, lighting, audio and custom global hotkeys. Everything saves locally and restores on boot.",
        },
      ],
      features: [
        { title: "Per-app audio & mic mute", body: "WASAPI per-app volume sliders, Ctrl+Alt+A output switching (Headphones / Speakers) and Ctrl+Alt+M mic mute with a red MIC OFF badge." },
        { title: "DDC/CI monitor brightness", body: "Native dxva2.dll brightness (VCP 0x10) and contrast (VCP 0x12) for connected monitors without Twinkle Tray or Monitorian." },
        { title: "8000 Hz mouse & NKRO tester", body: "Raw Input polling rate up to 8000 Hz, double-click (<80 ms) debounce advice and ANSI NKRO / chatter (<35 ms) tests with zero keyboard hooks." },
        { title: "Independent GPU temp overlay", body: "Standalone draggable overlay with opt-in NVIDIA GPU temp (dynamic nvml.dll, zero kernel drivers) plus CPU and RAM % in 5 themes." },
        { title: "Honest Game Mode & ASUS limit", body: "Native powrprof.dll power plans, 1-click Sticky/Filter Keys killer and 60/80/100% ASUS laptop battery charge limit via ATKACPI." },
        { title: "Gamepads & custom hotkeys", body: "ViGEmBus Xbox 360 / DS4 emulation, gyro/touchpad support, 6 live-rebindable global hotkeys and 1-click JSON config export/import." },
      ],
    },
    screens: {
      title: "See it before you run it",
      fallbackPrefix: "Screenshot",
      labels: {
        hero: { label: "Main window, Keyboard tab", hint: "1000x700 dark theme with keyboard lighting controls" },
        keyboard: { label: "Keyboard tab", hint: "ASUS TUF color wheel, effects and brightness" },
        mouse: { label: "Mouse tab", hint: "Attack Shark DPI stages, polling rate and battery" },
        audio: { label: "Audio tab", hint: "Headset volume, mute and battery charge" },
        devices: { label: "Devices tab", hint: "Detected peripherals with SYNC ALL action" },
        tray: { label: "Tray icons", hint: "Mouse and headset battery badges in the system tray" },
        themes: { label: "Themes", hint: "fusion, cyber, crimson and violet themes" },
      },
    },
    proof: {
      title: "Open code, verifiable builds",
      body: "The repository is public, every claim maps to source code and CI logs, and updates verify checksums before touching your exe.",
      cta: "View source on GitHub",
      specs: [
        ["Platform", "Windows 10/11, Linux x64, macOS (Stage 1)"],
        ["Stack", "Rust, Tauri v2, Vanilla JS (73 IPC)"],
        ["Binary", "4.5 MB portable exe"],
        ["Tests", "249 Rust unit tests"],
        ["Languages", "Ukrainian, Russian, English"],
        ["License", "GPL-3.0 only"],
      ],
      cards: [
        {
          icon: "CheckCircle",
          title: "Golden-byte protocol tests",
          body: "HID reports for Attack Shark, Bloody, Motospeed, USB headsets, gamepads, DDC/CI and 84 native RGB IDs are covered by 249 Rust unit tests.",
        },
        {
          icon: "Lightning",
          title: "Zero bloat, native Win32",
          body: "Per-app audio, output switching, DDC/CI, Raw Input, SetWinEventHook, dynamic NVML, power plans and autostart call Windows APIs directly.",
        },
        {
          icon: "ArrowsClockwise",
          title: "SHA-256 verified OTA with rollback",
          body: "Updates download beside the exe, verify streaming SHA-256 plus PE MZ magic bytes, keep a backup copy and roll back on any failure.",
        },
        {
          icon: "LockKey",
          title: "Strict CSP and anti-cheat safe",
          body: "Zero innerHTML calls, strict CSP, zero keyboard hooks in the input tester, and CI enforces safety proofs on every unsafe block.",
        },
      ],
    },
    faq: {
      title: "Questions people ask first",
      items: [
        {
          q: "Which operating systems does DeviceHUB support?",
          a: "Windows 10 and 11 (full portable .exe), Linux x64 (AppImage and .deb with ASUS sysfs RGB and charge limit, PipeWire/PulseAudio per-app mixer, ddcutil monitors, and native /dev/uinput gamepad emulation), and macOS Apple Silicon Stage 1 preview (.dmg with USB HID peripherals, OpenRGB, audio via Core/osascript, and LaunchAgent autostart).",
        },
        {
          q: "Which devices are supported?",
          a: "ASUS TUF keyboards (plus 60/80/100% battery charge limit), SMBIOS motherboard RGB detection, DDC/CI external monitors, Attack Shark X11, X6 and X3 mice, A4Tech Bloody mice, Motospeed and EVision keyboards, and 84 native RGB IDs across Logitech G, Razer, Redragon, HyperX and SteelSeries. 80 wireless 2.4 GHz headset IDs report battery alongside Bluetooth headsets. Generic, DualShock 4 and DualSense gamepads get drift testing, gyro/touchpad support and Xbox 360 / DS4 emulation.",
        },
        {
          q: "Do I need to install anything?",
          a: "No. One 4.5 MB portable exe. Drop it anywhere and run it.",
        },
        {
          q: "Is it safe to run?",
          a: "The source is public under GPL-3.0. CI checks formatting, runs 249 Rust unit tests, denies Clippy warnings including undocumented unsafe blocks, and runs a RustSec audit. The input tester uses zero keyboard hooks, and every release ships with a SHA-256 checksum.",
        },
        {
          q: "How do updates work?",
          a: "DeviceHUB checks GitHub Releases on startup, verifies the streaming SHA-256 digest and PE header of the downloaded binary, keeps the previous exe as a rollback copy, and replaces itself atomically.",
        },
        {
          q: "Will it replace Armoury Crate or my mouse software?",
          a: "Yes for RGB lighting, Screen Sync, ASUS battery charge limits, DPI, polling rate, bindings, battery monitoring, per-app audio, output switching, mic mute and monitor brightness. Laptop fan curves and MUX switching stay with G-Helper or BIOS.",
        },
        {
          q: "My device is not listed. Can I add it?",
          a: "Yes. A new brand is one Rust module implementing the peripheral driver trait plus golden-byte tests. Open an issue on GitHub with a USB capture to get started.",
        },
        {
          q: "What does it cost?",
          a: "Free and open source under GPL-3.0 with no ads or telemetry. Pull requests, bug reports and USB captures are welcome on GitHub.",
        },
      ],
    },
    download: {
      title: "DeviceHUB for your system",
      sub: "Builds are fetched directly from the latest GitHub release.",
      yourSystem: "Your system",
      comingSoon: "Coming soon",
      windows: {
        name: "Windows",
        sub: "Windows 10 and 11",
        exeLabel: "Portable (.exe)",
        shaLabel: "SHA-256 Checksum",
        shaMeta: ".sha256",
      },
      macos: {
        name: "macOS",
        badge: "Stage 1 Preview",
        sub: "Apple Silicon (.dmg). USB HID mice, keyboards and headsets, OpenRGB, Core/osascript audio, LaunchAgent autostart.",
        rows: [
          { label: "Apple Silicon (.dmg)", status: "Stage 1 Preview (GitHub Releases)", meta: ".dmg", href: RELEASES_ALL },
        ],
        note: "Unsigned open-source .dmg: right-click then Open, or run xattr -cr /Applications/DeviceHUB.app.",
      },
      linux: {
        name: "Linux",
        badge: "Full Support",
        sub: "x64. ASUS sysfs RGB & charge limit, PipeWire/PulseAudio per-app mixer, ddcutil monitors, native /dev/uinput Xbox 360 / DS4 emulation.",
        rows: [
          { label: "AppImage", status: "x64 (GitHub Releases)", meta: ".AppImage", href: RELEASES_ALL },
          { label: "Debian & Ubuntu", status: "x64 .deb (GitHub Releases)", meta: ".deb", href: RELEASES_ALL },
        ],
        note: "For rootless USB HID and /dev/uinput access, install docs/99-devicehub.rules into /etc/udev/rules.d/ and reload udev.",
      },
      allReleases: "All releases and changelogs",
    },
    footer: {
      version: `DeviceHUB v${VERSION} · GPL-3.0 only`,
      github: "GitHub",
      changelog: "Changelog",
      security: "Security",
      license: "License",
      privacy: "Privacy",
      terms: "Terms",
    },
    backHome: "Back to home",
    privacy: {
      title: "Privacy policy",
      updated: "Last updated: DeviceHUB v2.0.1",
      intro: "DeviceHUB runs locally on your PC and never phones home.",
      sections: [
        {
          heading: "Desktop application",
          body: "DeviceHUB reads device states over local Win32, ACPI, WASAPI and USB HID interfaces and saves your configuration only to %APPDATA%\\DeviceHUB on your computer. No device data, usage events or logs ever leave your PC.",
        },
        {
          heading: "Update checks",
          body: "By default, DeviceHUB checks the public GitHub Releases API for newer versions shortly after startup. You can disable automatic checks in Settings. Only standard HTTPS requests to api.github.com and github.com are made.",
        },
        {
          heading: "This landing page",
          body: "No cookies, no trackers. Only your selected language (EN, UA or RU) is saved locally in your browser via localStorage.",
        },
        {
          heading: "Contact and source verification",
          body: "Because the code is open source under GPL-3.0, you can inspect every network call and file write directly in the repository on GitHub.",
        },
      ],
    },
    terms: {
      title: "Terms of use",
      updated: "Last updated: DeviceHUB v2.0.1",
      intro: "DeviceHUB is free and open source software licensed under GPL 3.0 only.",
      sections: [
        {
          heading: "License grant",
          body: "You may run, study, share and modify DeviceHUB under the terms of the GNU General Public License version 3.0 only. The full license text is published in the GitHub repository.",
        },
        {
          heading: "Provided as is",
          body: "DeviceHUB is provided without warranty of any kind, express or implied. You verify checksums and run software controlling hardware interfaces at your own discretion.",
        },
        {
          heading: "Hardware compatibility",
          body: "Protocol implementations are tested with golden byte unit tests and documented in the repository. If you use an unsupported revision, please verify behavior and open an issue on GitHub with details.",
        },
        {
          heading: "Third party links",
          body: "Downloads, source code, changelogs and issue reports are hosted on GitHub under GitHub terms and privacy practices.",
        },
      ],
    },
    notFound: {
      code: "404",
      title: "Page not found",
      body: "That route does not exist on the DeviceHUB landing page. Head back to the main page to explore supported devices or download the latest release.",
    },
  },

  uk: {
    metaTitle: "DeviceHUB: RGB, аудіо, монітори й геймпади Windows в одному файлі 4.5 МБ",
    skipToContent: "Перейти до вмісту",
    navLabel: "Головна навігація",
    openMenu: "Відкрити меню",
    closeMenu: "Закрити меню",
    langSwitcherLabel: "Вибір мови",
    nav: [
      { id: "devices", label: "Пристрої" },
      { id: "features", label: "Можливості" },
      { id: "how", label: "Як це працює" },
      { id: "screens", label: "Знімки" },
      { id: "faq", label: "Питання" },
    ],
    navCta: "Завантажити",
    ctaPrimary: "Завантажити для Windows",
    hero: {
      titleLines: ["Спокійний центр", "керування RGB, аудіо", "та пристроями в 4.5 МБ"],
      sub: "DeviceHUB v2.0.1 поєднує матовий 7-роздільний Device Control Center, студійні рендери пристроїв, Compact Mode і захист від випадкового запису на Windows, Linux і macOS — автопрофілі ігор, мікшер програм, DDC/CI, тестер 8000 Гц, оверлей GPU та емуляцію Xbox 360 / DS4.",
      proof: "v2.0.1 · GPL-3.0 · 249 тестів · 73 IPC-команди · 1001 ключ i18n · Нуль телеметрії",
    },
    brandsTitle: "Працює з обладнанням від",
    stats: [
      { value: "4.5 МБ", label: "портативний exe для Windows" },
      { value: "84", label: "нативних RGB ID пристроїв" },
      { value: "80", label: "ID гарнітур 2.4 ГГц" },
      { value: "249", label: "unit-тестів на Rust" },
      { value: "73", label: "команди Tauri IPC" },
    ],
    problem: {
      title: "Сім фонових утиліт для одного ПК — це занадто",
      body: "DeviceHUB замінює Armoury Crate, G HUB, DS4Windows, EarTrumpet, SoundSwitch, Twinkle Tray та ліміт заряду MyASUS одним нативним файлом.",
      items: [
        "Окрема програма під кожен пристрій висить у треї та забирає оперативну пам'ять.",
        "Для звуку, яскравості монітора та профілів доводиться тримати чотири різні утиліти.",
        "Заряд гарнітури й статус мікрофона не видно в borderless-іграх.",
      ],
    },
    benefits: {
      title: "Менше програм, повний контроль",
      items: [
        {
          icon: "Lightning",
          title: "Автопрофілі під ігри",
          body: "Подійний Win32-наглядач перемикає RGB, яскравість DDC/CI, схему живлення, аудіовихід і емуляцію геймпада при старті гри та повертає налаштування після виходу.",
        },
        {
          icon: "FileArchive",
          title: "Compact Mode і безпечний запис",
          body: "Перемикайтеся між повним Control Center і Compact Mode в одному вікні 4.5 МБ. Чернетки Apply, діалог Global Sync та підказки квантованого DPI захищають від помилок.",
        },
        {
          icon: "BatteryCharging",
          title: "Оверлеї батареї, мікрофона й GPU",
          body: "Перетягувана панель заряду з 12-годинним графіком і значком MIC OFF плюс окремий оверлей температури GPU, CPU і RAM.",
        },
        {
          icon: "Palette",
          title: "Screen Sync і жива підсвітка",
          body: "GDI Ambilight 16x9 (~15 FPS, <0.3% CPU), аудіо-пульсація, колір миші від заряду та 84 нативних RGB ID.",
        },
        {
          icon: "GithubLogo",
          title: "Відкритий код, GPL-3.0",
          body: "Кожен HID-пакет перевірений golden-byte тестами у 249 unit-тестах. Оновлення звіряють SHA-256 перед заміною exe.",
        },
      ],
    },
    tagline: "Один бінарник на Rust розміром 4.5 МБ замість семи фонових утиліт. Нуль телеметрії, нуль драйверного баласту.",
    how: {
      title: "Запуск у три кроки",
      steps: [
        {
          title: "Завантажте exe",
          body: "Візьміть DeviceHUB.exe і файл .sha256 з останнього релізу на GitHub. Підтримуються Windows 10 і 11.",
        },
        {
          title: "Підключіть пристрої",
          body: "Сумісне обладнання з'являється у вкладці «Пристрої» за кілька секунд без встановлення додаткових драйверів.",
        },
        {
          title: "Налаштуйте профілі й хоткеї",
          body: "Задайте правила для ігор, підсвітку, звук і 6 глобальних клавіш. Параметри зберігаються локально й відновлюються при старті.",
        },
      ],
      features: [
        { title: "Мікшер програм і Mute мікрофона", body: "Повзунки WASAPI по додатках, перемикання виводу Ctrl+Alt+A (навушники / колонки) та глобальний Mute мікрофона Ctrl+Alt+M із червоним бейджем MIC OFF." },
        { title: "Яскравість моніторів DDC/CI", body: "Нативне керування яскравістю (VCP 0x10) і контрастом (VCP 0x12) через dxva2.dll без Twinkle Tray або Monitorian." },
        { title: "Тестер 8000 Гц і NKRO", body: "Raw Input до 8000 Гц, детектор дабл-кліку (<80 мс) з порадами щодо Debounce та тест NKRO / брязкоту (<35 мс) без клавіатурних хуків." },
        { title: "Окремий оверлей GPU", body: "Незалежний перетягуваний оверлей з опційною температурою NVIDIA GPU (динамічний nvml.dll, без kernel-драйверів), CPU і RAM у 5 темах." },
        { title: "Чесний Game Mode і ліміт ASUS", body: "Схеми живлення powrprof.dll, вимкнення вікон Sticky/Filter Keys і ліміт заряду ноутбуків ASUS 60/80/100% через ATKACPI." },
        { title: "Геймпади й свої хоткеї", body: "Емуляція Xbox 360 / DS4 через ViGEmBus, гіроскоп і тачпад, 6 перепризначуваних хоткеїв і експорт/імпорт конфігу в JSON." },
      ],
    },
    screens: {
      title: "Подивіться перед запуском",
      fallbackPrefix: "Знімок екрана",
      labels: {
        hero: { label: "Головне вікно, вкладка Клавіатура", hint: "1000x700 темна тема з керуванням підсвіткою" },
        keyboard: { label: "Вкладка Клавіатура", hint: "Колірне коло ASUS TUF, ефекти та яскравість" },
        mouse: { label: "Вкладка Миша", hint: "Ступені DPI, частота опитування та заряд Attack Shark" },
        audio: { label: "Вкладка Аудіо", hint: "Гучність гарнітури, mute та рівень заряду" },
        devices: { label: "Вкладка Пристрої", hint: "Знайдена периферія з кнопкою SYNC ALL" },
        tray: { label: "Значки у треї", hint: "Окремі індикатори заряду миші та гарнітури" },
        themes: { label: "Теми оформлення", hint: "fusion, cyber, crimson та violet" },
      },
    },
    proof: {
      title: "Відкритий код, перевірені збірки",
      body: "Репозиторій відкритий, кожне твердження підтверджується кодом і CI, а оновлення перевіряють контрольну суму до заміни exe.",
      cta: "Відкрити код на GitHub",
      specs: [
        ["Платформа", "Windows 10/11, Linux x64, macOS (Stage 1)"],
        ["Стек", "Rust, Tauri v2, Vanilla JS (73 IPC)"],
        ["Бінарник", "4.5 МБ портативний exe"],
        ["Тести", "249 unit-тестів на Rust"],
        ["Мови", "Українська, російська, англійська"],
        ["Ліцензія", "Тільки GPL-3.0"],
      ],
      cards: [
        {
          icon: "CheckCircle",
          title: "Golden-byte тести протоколів",
          body: "HID-пакети для Attack Shark, Bloody, Motospeed, USB-гарнітур, геймпадів, DDC/CI і 84 нативних RGB ID покриті 249 unit-тестами на Rust.",
        },
        {
          icon: "Lightning",
          title: "Чистий Win32 без баласту",
          body: "Мікшер програм, перемикання виводу, DDC/CI, Raw Input, SetWinEventHook, динамічний NVML, схеми живлення й автозапуск працюють напряму через API Windows.",
        },
        {
          icon: "ArrowsClockwise",
          title: "OTA з перевіркою SHA-256 і відкатом",
          body: "Оновлення завантажується поруч із exe, перевіряє потоковий SHA-256 та заголовок PE MZ і автоматично відкочується при збої.",
        },
        {
          icon: "LockKey",
          title: "Суворий CSP і безпечно для античитів",
          body: "Нуль innerHTML, суворий CSP, жодних клавіатурних хуків у тестері, а CI перевіряє обґрунтування кожного unsafe-блоку.",
        },
      ],
    },
    faq: {
      title: "Часті запитання",
      items: [
        {
          q: "Які операційні системи підтримує DeviceHUB?",
          a: "Windows 10 і 11 (портативний .exe), Linux x64 (AppImage і .deb: ASUS sysfs RGB і ліміт заряду, PipeWire/PulseAudio мікшер, монітори ddcutil, нативна емуляція /dev/uinput) та macOS Apple Silicon Stage 1 (.dmg: USB HID периферія, OpenRGB, аудіо Core/osascript і автозапуск LaunchAgent).",
        },
        {
          q: "Які пристрої підтримуються?",
          a: "Клавіатури ASUS TUF (і ліміт заряду 60/80/100%), визначення RGB материнських плат через SMBIOS, зовнішні монітори DDC/CI, миші Attack Shark X11, X6 і X3, A4Tech Bloody, клавіатури Motospeed і EVision, а також 84 нативних RGB ID Logitech G, Razer, Redragon, HyperX і SteelSeries. Плюс 80 ID гарнітур 2.4 ГГц і Bluetooth, та тестер/емуляція Xbox 360 / DS4 для геймпадів.",
        },
        {
          q: "Чи потрібно щось встановлювати?",
          a: "Ні. Один портативний файл 4.5 МБ. Покладіть куди завгодно й запускайте.",
        },
        {
          q: "Чи безпечно запускати програму?",
          a: "Код відкритий під GPL-3.0. CI перевіряє форматування, 249 тестів на Rust, Clippy із забороною попереджень і недокументованого unsafe, а також RustSec-аудит. Тестер вводу не ставить клавіатурних хуків, а кожен реліз має SHA-256 суму.",
        },
        {
          q: "Як працюють оновлення?",
          a: "DeviceHUB перевіряє GitHub Releases під час запуску, звіряє потоковий SHA-256 та заголовок PE, зберігає стару копію для відкату і замінює exe атомарно.",
        },
        {
          q: "Чи замінить це Armoury Crate або фірмову програму миші?",
          a: "Так у частині RGB, Screen Sync, ліміту заряду ASUS, DPI, частоти опитування, кнопок, батареї, мікшера програм, перемикання виводу, Mute мікрофона та яскравості монітора. Криві вентиляторів і MUX залишаються за G-Helper або BIOS.",
        },
        {
          q: "Мого пристрою немає у списку. Чи можна його додати?",
          a: "Так. Новий бренд — це один Rust-модуль із реалізацією трейту драйвера та golden-byte тестами. Відкрийте issue на GitHub із захопленням USB-трафіку.",
        },
        {
          q: "Скільки коштує програма?",
          a: "Безкоштовно і з відкритим кодом під GPL-3.0, без реклами та телеметрії. Вітаються пул-реквести, баг-репорти та USB-дампи на GitHub.",
        },
      ],
    },
    download: {
      title: "DeviceHUB для вашої системи",
      sub: "Збірки беруться напряму з останнього релізу на GitHub.",
      yourSystem: "Ваша система",
      comingSoon: "Незабаром",
      windows: {
        name: "Windows",
        sub: "Windows 10 і 11",
        exeLabel: "Portable (.exe)",
        shaLabel: "Контрольна сума SHA-256",
        shaMeta: ".sha256",
      },
      macos: {
        name: "macOS",
        badge: "Stage 1 прев'ю",
        sub: "Apple Silicon (.dmg). USB HID миші, клавіатури та гарнітури, OpenRGB, аудіо Core/osascript, автозапуск LaunchAgent.",
        rows: [
          { label: "Apple Silicon (.dmg)", status: "Stage 1 прев'ю (GitHub Releases)", meta: ".dmg", href: RELEASES_ALL },
        ],
        note: "Непідписаний open-source .dmg: клікніть правою кнопкою й оберіть «Відкрити» або виконайте xattr -cr /Applications/DeviceHUB.app.",
      },
      linux: {
        name: "Linux",
        badge: "Повна підтримка",
        sub: "x64. ASUS sysfs RGB і ліміт заряду, мікшер PipeWire/PulseAudio, монітори ddcutil, нативна емуляція Xbox 360 / DS4 через /dev/uinput.",
        rows: [
          { label: "AppImage", status: "x64 (GitHub Releases)", meta: ".AppImage", href: RELEASES_ALL },
          { label: "Debian & Ubuntu", status: "x64 .deb (GitHub Releases)", meta: ".deb", href: RELEASES_ALL },
        ],
        note: "Для доступу до USB HID і /dev/uinput без root скопіюйте docs/99-devicehub.rules у /etc/udev/rules.d/ і перезавантажте udev.",
      },
      allReleases: "Усі релізи та списки змін",
    },
    footer: {
      version: `DeviceHUB v${VERSION} · Тільки GPL-3.0`,
      github: "GitHub",
      changelog: "Зміни",
      security: "Безпека",
      license: "Ліцензія",
      privacy: "Приватність",
      terms: "Умови",
    },
    backHome: "На головну",
    privacy: {
      title: "Політика приватності",
      updated: "Оновлено: DeviceHUB v2.0.1",
      intro: "DeviceHUB працює локально на вашому ПК і нікуди не надсилає дані.",
      sections: [
        {
          heading: "Настільний застосунок",
          body: "DeviceHUB зчитує стан пристроїв через локальні інтерфейси Win32, ACPI, WASAPI та USB HID і зберігає налаштування лише у %APPDATA%\\DeviceHUB. Жодні дані про пристрої або логи не залишають ваш ПК.",
        },
        {
          heading: "Перевірка оновлень",
          body: "За замовчуванням DeviceHUB перевіряє публічний API GitHub Releases після запуску. Автоматичну перевірку можна вимкнути в налаштуваннях. Виконуються лише стандартні HTTPS-запити до api.github.com і github.com.",
        },
        {
          heading: "Ця сторінка",
          body: "Жодних cookie й трекерів. У браузері локально через localStorage зберігається лише обрана мова (EN, UA або RU).",
        },
        {
          heading: "Перевірка коду",
          body: "Завдяки відкритому коду під GPL-3.0 кожен мережевий запит і запис у файл можна перевірити напряму в репозиторії на GitHub.",
        },
      ],
    },
    terms: {
      title: "Умови використання",
      updated: "Оновлено: DeviceHUB v2.0.1",
      intro: "DeviceHUB є вільним програмним забезпеченням з відкритим кодом під ліцензією тільки GPL 3.0.",
      sections: [
        {
          heading: "Ліцензія",
          body: "Ви можете запускати, вивчати, поширювати та змінювати DeviceHUB на умовах GNU General Public License версії 3.0 only. Повний текст розміщено у репозиторії GitHub.",
        },
        {
          heading: "Надання як є",
          body: "Програма надається без жодних гарантій. Ви перевіряєте контрольні суми та користуєтеся інструментом керування обладнанням на власний розсуд.",
        },
        {
          heading: "Сумісність обладнання",
          body: "Реалізації протоколів перевірені golden byte тестами та описані в репозиторії. Якщо ви використовуєте іншу ревізію пристрою, перевірте поведінку та створіть issue на GitHub.",
        },
        {
          heading: "Зовнішні посилання",
          body: "Файли релізів, код, журнал змін та звернення розміщуються на GitHub за правилами цієї платформи.",
        },
      ],
    },
    notFound: {
      code: "404",
      title: "Сторінку не знайдено",
      body: "Такого розділу на сайті DeviceHUB немає. Поверніться на головну, щоб переглянути підтримувані пристрої або завантажити останній реліз.",
    },
  },

  ru: {
    metaTitle: "DeviceHUB: RGB, аудио, мониторы и геймпады Windows в одном файле 4.5 МБ",
    skipToContent: "Перейти к содержимому",
    navLabel: "Основная навигация",
    openMenu: "Открыть меню",
    closeMenu: "Закрыть меню",
    langSwitcherLabel: "Выбор языка",
    nav: [
      { id: "devices", label: "Устройства" },
      { id: "features", label: "Функции" },
      { id: "how", label: "Как работает" },
      { id: "screens", label: "Скриншоты" },
      { id: "faq", label: "Вопросы" },
    ],
    navCta: "Скачать",
    ctaPrimary: "Скачать для Windows",
    hero: {
      titleLines: ["Спокойный центр", "управления RGB, аудио", "и устройствами в 4.5 МБ"],
      sub: "DeviceHUB v2.0.1 объединяет матовый 7-раздельный Device Control Center, студийные рендеры устройств, Compact Mode и подтверждение записи на Windows, Linux и macOS — автопрофили игр, микшер приложений, DDC/CI, тестер 8000 Гц, оверлей GPU и эмуляцию Xbox 360 / DS4.",
      proof: "v2.0.1 · GPL-3.0 · 249 тестов · 73 IPC-команды · 1001 ключ i18n · Ноль телеметрии",
    },
    brandsTitle: "Работает с оборудованием от",
    stats: [
      { value: "4.5 МБ", label: "портативный exe для Windows" },
      { value: "84", label: "нативных RGB ID устройств" },
      { value: "80", label: "ID гарнитур 2.4 ГГц" },
      { value: "249", label: "unit-тестов на Rust" },
      { value: "73", label: "команды Tauri IPC" },
    ],
    problem: {
      title: "Семь фоновых утилит для одного ПК — это перебор",
      body: "DeviceHUB заменяет Armoury Crate, G HUB, DS4Windows, EarTrumpet, SoundSwitch, Twinkle Tray и лимит заряда MyASUS одним нативным файлом.",
      items: [
        "Отдельное приложение под каждое устройство сидит в трее и занимает память.",
        "Для звука, яркости монитора и профилей приходится держать четыре разных утилиты.",
        "Заряд гарнитуры и статус микрофона не видны в borderless-играх.",
      ],
    },
    benefits: {
      title: "Меньше программ, полный контроль",
      items: [
        {
          icon: "Lightning",
          title: "Автопрофили под игры",
          body: "Событийный Win32-наблюдатель переключает RGB, яркость DDC/CI, схему питания, аудиовыход и эмуляцию геймпада при старте игры и возвращает настройки после выхода.",
        },
        {
          icon: "FileArchive",
          title: "Compact Mode и безопасная запись",
          body: "Переключайтесь между полным Control Center и Compact Mode в одном окне 4.5 МБ. Черновики Apply, диалог Global Sync и уведомления о квантовании DPI исключают случайную запись.",
        },
        {
          icon: "BatteryCharging",
          title: "Оверлеи батареи, микрофона и GPU",
          body: "Перетаскиваемая полоска заряда с 12-часовым графиком и значком MIC OFF плюс отдельный оверлей температуры GPU, CPU и RAM.",
        },
        {
          icon: "Palette",
          title: "Screen Sync и живая подсветка",
          body: "GDI Ambilight 16x9 (~15 FPS, <0.3% CPU), аудио-пульсация, цвет мыши от заряда и 84 нативных RGB ID.",
        },
        {
          icon: "GithubLogo",
          title: "Открытый код, GPL-3.0",
          body: "Каждый HID-пакет проверен golden-byte тестами в 249 unit-тестах. Обновления сверяют SHA-256 перед заменой exe.",
        },
      ],
    },
    tagline: "Один бинарник на Rust размером 4.5 МБ вместо семи фоновых утилит. Ноль телеметрии, ноль драйверного балласта.",
    how: {
      title: "Запуск в три шага",
      steps: [
        {
          title: "Скачайте exe",
          body: "Возьмите DeviceHUB.exe и файл .sha256 из последнего релиза на GitHub. Поддерживаются Windows 10 и 11.",
        },
        {
          title: "Подключите устройства",
          body: "Совместимое железо появляется во вкладке «Устройства» за пару секунд без установки драйверов.",
        },
        {
          title: "Настройте профили и хоткеи",
          body: "Задайте правила для игр, подсветку, звук и 6 глобальных клавиш. Параметры сохраняются локально и возвращаются при старте.",
        },
      ],
      features: [
        { title: "Микшер программ и Mute микрофона", body: "Ползунки WASAPI по приложениям, переключение вывода Ctrl+Alt+A (наушники / колонки) и глобальный Mute микрофона Ctrl+Alt+M с красным бейджем MIC OFF." },
        { title: "Яркость мониторов DDC/CI", body: "Нативное управление яркостью (VCP 0x10) и контрастом (VCP 0x12) через dxva2.dll без Twinkle Tray или Monitorian." },
        { title: "Тестер 8000 Гц и NKRO", body: "Raw Input до 8000 Гц, детектор дабл-клика (<80 мс) с советами по Debounce и тест NKRO / дребезга (<35 мс) без клавиатурных хуков." },
        { title: "Отдельный оверлей GPU", body: "Независимый перетаскиваемый оверлей с опциональной температурой NVIDIA GPU (динамическая nvml.dll, без kernel-драйверов), CPU и RAM в 5 темах." },
        { title: "Честный Game Mode и лимит ASUS", body: "Схемы питания powrprof.dll, отключение окон Sticky/Filter Keys и лимит заряда ноутбуков ASUS 60/80/100% через ATKACPI." },
        { title: "Геймпады и свои хоткеи", body: "Эмуляция Xbox 360 / DS4 через ViGEmBus, гироскоп и тачпад, 6 переназначаемых хоткеев и экспорт/импорт конфига в JSON." },
      ],
    },
    screens: {
      title: "Посмотрите перед запуском",
      fallbackPrefix: "Скриншот",
      labels: {
        hero: { label: "Главное окно, вкладка Клавиатура", hint: "1000x700 темная тема с управлением подсветкой" },
        keyboard: { label: "Вкладка Клавиатура", hint: "Цветовой круг ASUS TUF, эффекты и яркость" },
        mouse: { label: "Вкладка Мышь", hint: "Ступени DPI, частота опроса и заряд Attack Shark" },
        audio: { label: "Вкладка Аудио", hint: "Громкость гарнитуры, mute и уровень заряда" },
        devices: { label: "Вкладка Устройства", hint: "Найденная периферия с кнопкой SYNC ALL" },
        tray: { label: "Значки в трее", hint: "Отдельные индикаторы заряда мыши и гарнитуры" },
        themes: { label: "Темы оформления", hint: "fusion, cyber, crimson и violet" },
      },
    },
    proof: {
      title: "Открытый код, проверяемые сборки",
      body: "Репозиторий открыт, каждое утверждение подтверждается кодом и CI, а обновления сверяют контрольную сумму до замены exe.",
      cta: "Открыть код на GitHub",
      specs: [
        ["Платформа", "Windows 10/11, Linux x64, macOS (Stage 1)"],
        ["Стек", "Rust, Tauri v2, Vanilla JS (73 IPC)"],
        ["Бинарник", "4.5 МБ портативный exe"],
        ["Тесты", "249 unit-тестов на Rust"],
        ["Языки", "Украинский, русский, английский"],
        ["Лицензия", "Только GPL-3.0"],
      ],
      cards: [
        {
          icon: "CheckCircle",
          title: "Golden-byte тесты протоколов",
          body: "HID-пакеты для Attack Shark, Bloody, Motospeed, USB-гарнитур, геймпадов, DDC/CI и 84 нативных RGB ID покрыты 249 unit-тестами на Rust.",
        },
        {
          icon: "Lightning",
          title: "Чистый Win32 без балласта",
          body: "Микшер программ, переключение вывода, DDC/CI, Raw Input, SetWinEventHook, динамическая NVML, схемы питания и автозапуск вызывают API Windows напрямую.",
        },
        {
          icon: "ArrowsClockwise",
          title: "OTA с проверкой SHA-256 и откатом",
          body: "Обновление скачивается рядом с exe, проверяет потоковый SHA-256 и заголовок PE MZ и автоматически откатывается при ошибке.",
        },
        {
          icon: "LockKey",
          title: "Строгий CSP и безопасно для античитов",
          body: "Ноль innerHTML, строгий CSP, нет клавиатурных хуков в тестере, а CI требует обоснования для каждого unsafe-блока.",
        },
      ],
    },
    faq: {
      title: "Частые вопросы",
      items: [
        {
          q: "Какие операционные системы поддерживает DeviceHUB?",
          a: "Windows 10 и 11 (портативный .exe), Linux x64 (AppImage и .deb: ASUS sysfs RGB и лимит заряда, микшер PipeWire/PulseAudio, мониторы ddcutil, нативная эмуляция /dev/uinput) и macOS Apple Silicon Stage 1 (.dmg: USB HID периферия, OpenRGB, аудио Core/osascript и автозапуск LaunchAgent).",
        },
        {
          q: "Какие устройства поддерживаются?",
          a: "Клавиатуры ASUS TUF (и лимит заряда 60/80/100%), определение RGB материнских плат через SMBIOS, внешние мониторы DDC/CI, мыши Attack Shark X11, X6 и X3, A4Tech Bloody, клавиатуры Motospeed и EVision, а также 84 нативных RGB ID Logitech G, Razer, Redragon, HyperX и SteelSeries. Плюс 80 ID гарнитур 2.4 ГГц и Bluetooth, и тестер/эмуляция Xbox 360 / DS4 для геймпадов.",
        },
        {
          q: "Нужно ли что-либо устанавливать?",
          a: "Нет. Один портативный файл 4.5 МБ. Положите куда угодно и запускайте.",
        },
        {
          q: "Безопасно ли запускать программу?",
          a: "Код открыт под GPL-3.0. CI проверяет форматирование, 249 тестов на Rust, Clippy с запретом предупреждений и недокументированного unsafe, а также RustSec-аудит. Тестер ввода не ставит клавиатурных хуков, а каждый релиз идет с SHA-256 суммой.",
        },
        {
          q: "Как работают обновления?",
          a: "DeviceHUB проверяет GitHub Releases при запуске, сверяет потоковый SHA-256 и заголовок PE, хранит прошлую копию для отката и заменяет exe атомарно.",
        },
        {
          q: "Заменит ли программа Armoury Crate или софт для мыши?",
          a: "Да в части RGB, Screen Sync, лимита заряда ASUS, DPI, частоты опроса, кнопок, батареи, микшера программ, переключения вывода, Mute микрофона и яркости монитора. Кривые вентиляторов и MUX остаются за G-Helper или BIOS.",
        },
        {
          q: "Моего устройства нет в списке. Можно ли его добавить?",
          a: "Да. Новый бренд — это один Rust-модуль с реализацией трейта драйвера и golden-byte тестами. Откройте issue на GitHub с дампом USB-трафика.",
        },
        {
          q: "Сколько стоит программа?",
          a: "Бесплатно и с открытым кодом под GPL-3.0, без рекламы и телеметрии. Приветствуются правки, отчеты об ошибках и USB-дампы на GitHub.",
        },
      ],
    },
    download: {
      title: "DeviceHUB для вашей системы",
      sub: "Сборки загружаются напрямую из последнего релиза на GitHub.",
      yourSystem: "Ваша система",
      comingSoon: "Скоро",
      windows: {
        name: "Windows",
        sub: "Windows 10 и 11",
        exeLabel: "Portable (.exe)",
        shaLabel: "Контрольная сумма SHA-256",
        shaMeta: ".sha256",
      },
      macos: {
        name: "macOS",
        badge: "Stage 1 превью",
        sub: "Apple Silicon (.dmg). USB HID мыши, клавиатуры и гарнитуры, OpenRGB, аудио Core/osascript, автозапуск LaunchAgent.",
        rows: [
          { label: "Apple Silicon (.dmg)", status: "Stage 1 превью (GitHub Releases)", meta: ".dmg", href: RELEASES_ALL },
        ],
        note: "Неподписанный open-source .dmg: нажмите правой кнопкой и выберите «Открыть» или выполните xattr -cr /Applications/DeviceHUB.app.",
      },
      linux: {
        name: "Linux",
        badge: "Полная поддержка",
        sub: "x64. ASUS sysfs RGB и лимит заряда, микшер PipeWire/PulseAudio, мониторы ddcutil, нативная эмуляция Xbox 360 / DS4 через /dev/uinput.",
        rows: [
          { label: "AppImage", status: "x64 (GitHub Releases)", meta: ".AppImage", href: RELEASES_ALL },
          { label: "Debian & Ubuntu", status: "x64 .deb (GitHub Releases)", meta: ".deb", href: RELEASES_ALL },
        ],
        note: "Для доступа к USB HID и /dev/uinput без root скопируйте docs/99-devicehub.rules в /etc/udev/rules.d/ и перезагрузите udev.",
      },
      allReleases: "Все релизы и списки изменений",
    },
    footer: {
      version: `DeviceHUB v${VERSION} · Только GPL-3.0`,
      github: "GitHub",
      changelog: "Изменения",
      security: "Безопасность",
      license: "Лицензия",
      privacy: "Конфиденциальность",
      terms: "Условия",
    },
    backHome: "На главную",
    privacy: {
      title: "Политика конфиденциальности",
      updated: "Обновлено: DeviceHUB v2.0.1",
      intro: "DeviceHUB работает локально на вашем ПК и никуда не отправляет данные.",
      sections: [
        {
          heading: "Настольное приложение",
          body: "DeviceHUB считывает состояние устройств через локальные интерфейсы Win32, ACPI, WASAPI и USB HID и сохраняет настройки только в %APPDATA%\\DeviceHUB. Никакие данные об устройствах или логи не покидают ваш ПК.",
        },
        {
          heading: "Проверка обновлений",
          body: "По умолчанию DeviceHUB обращается к публичному API GitHub Releases после запуска. Автоматическую проверку можно отключить в настройках. Выполняются только стандартные HTTPS-запросы к api.github.com и github.com.",
        },
        {
          heading: "Эта страница",
          body: "Никаких cookie и трекеров. В браузере локально через localStorage сохраняется только выбранный язык (EN, UA или RU).",
        },
        {
          heading: "Проверка кода",
          body: "Поскольку код открыт под GPL-3.0, каждый сетевой запрос и запись в файл можно проверить напрямую в репозитории на GitHub.",
        },
      ],
    },
    terms: {
      title: "Условия использования",
      updated: "Обновлено: DeviceHUB v2.0.1",
      intro: "DeviceHUB является свободным программным обеспечением с открытым кодом под лицензией только GPL-3.0.",
      sections: [
        {
          heading: "Лицензия",
          body: "Вы можете запускать, изучать, распространять и изменять DeviceHUB на условиях GNU General Public License версии 3.0 only. Полный текст доступен в репозитории GitHub.",
        },
        {
          heading: "Предоставляется как есть",
          body: "Программа предоставляется без каких-либо гарантий. Вы сверяете контрольные суммы и используете утилиту управления оборудованием на собственное усмотрение.",
        },
        {
          heading: "Совместимость оборудования",
          body: "Реализации протоколов проверены golden-byte тестами и описаны в репозитории. При работе с другой ревизией устройства проверьте поведение и откройте issue на GitHub.",
        },
        {
          heading: "Сторонние ссылки",
          body: "Файлы релизов, исходный код, журнал изменений и обращения размещаются на GitHub по правилам этой платформы.",
        },
      ],
    },
    notFound: {
      code: "404",
      title: "Страница не найдена",
      body: "Такого раздела на сайте DeviceHUB нет. Вернитесь на главную, чтобы посмотреть поддерживаемые устройства или скачать последний релиз.",
    },
  },
};

export function detectInitialLang() {
  if (typeof window === "undefined") return "en";
  try {
    const saved = window.localStorage.getItem(STORAGE_LANG_KEY);
    if (saved && Object.hasOwn(COPY, saved)) return saved;
  } catch {
    // Ignore storage access errors in restricted contexts.
  }
  const candidates = Array.isArray(navigator.languages) && navigator.languages.length
    ? navigator.languages
    : [navigator.language || "en"];
  for (const tag of candidates) {
    const lower = String(tag).toLowerCase();
    if (lower.startsWith("uk")) return "uk";
    if (lower.startsWith("ru")) return "ru";
    if (lower.startsWith("en")) return "en";
  }
  return "en";
}
