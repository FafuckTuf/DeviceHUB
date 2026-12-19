// All static content and translations live at module level (no re-creation on render).
// Facts verified against AGENTS-INFO.md (DeviceHUB v0.8.1) and release binary size (4.16 MB).

export const VERSION = "0.8.1";
export const REPO = "https://github.com/FafuckTuf/DeviceHUB";
export const RELEASES = `${REPO}/releases/latest`;
export const RELEASES_ALL = `${REPO}/releases`;
export const LATEST_RELEASE_API = "https://api.github.com/repos/FafuckTuf/DeviceHUB/releases/latest";
export const ISSUES = `${REPO}/issues`;
export const STORAGE_LANG_KEY = "devicehub-landing-lang";

export const DEFAULT_RELEASE = {
  version: `v${VERSION}`,
  exeUrl: `${REPO}/releases/latest/download/DeviceHUB.exe`,
  exeSizeMb: "4.16 MB",
  shaUrl: `${REPO}/releases/latest/download/DeviceHUB.exe.sha256`,
  shaSizeKb: "< 1 KB",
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
    metaTitle: "DeviceHUB: RGB and peripheral control for Windows in one 4.16 MB file",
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
      titleLines: ["Control every RGB light", "and mouse setting", "from one 4.16 MB app"],
      sub: "DeviceHUB sets keyboard lighting, mouse DPI and wireless headset battery for ASUS TUF, Attack Shark, Logitech G, Razer and more. One portable Windows exe, no account.",
      proof: "GPL 3.0 · 136 tests · 4.16 MB · Zero telemetry",
    },
    brandsTitle: "Works with hardware from",
    stats: [
      { value: "4.16 MB", label: "portable Windows exe" },
      { value: "84", label: "native RGB device IDs" },
      { value: "80", label: "wireless 2.4 GHz headset IDs" },
      { value: "136", label: "Rust unit tests" },
      { value: "3", label: "languages: uk, ru, en" },
    ],
    problem: {
      title: "Five vendor apps for five devices is too many",
      body: "DeviceHUB replaces the lighting, DPI and battery parts of those apps with one small native program.",
      items: [
        "One vendor app per device, each running in the tray and each eating memory.",
        "Lighting resets after a reboot because the app that set it never started.",
        "Headset battery is hidden behind a vendor dashboard you opened once.",
      ],
    },
    benefits: {
      title: "Less software, same control",
      items: [
        {
          icon: "Lightning",
          title: "One window for every device",
          body: "Keyboard, mouse and headset live in eight tabs. Press SYNC ALL and every supported device takes the same color.",
        },
        {
          icon: "FileArchive",
          title: "No installer, no account",
          body: "DeviceHUB is one portable exe of 4.16 MB. Copy it, run it, delete it when you are done.",
        },
        {
          icon: "BatteryCharging",
          title: "Battery in the tray",
          body: "Separate tray badges show mouse and headset charge. A toast appears once when the level drops below your threshold.",
        },
        {
          icon: "Palette",
          title: "Lighting that follows state",
          body: "Mouse lighting shifts from green to red with its own charge, and keyboard effects react to system audio.",
        },
        {
          icon: "GithubLogo",
          title: "Open source, GPL 3.0",
          body: "Every HID packet is tested against golden bytes. Updates verify SHA 256 before they replace the running exe.",
        },
      ],
    },
    tagline: "Your keyboard, mouse and headset already speak USB. DeviceHUB just gives them one place to listen.",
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
          title: "Pick a color and apply",
          body: "Set lighting, DPI or volume per tab. Turn on restore on startup and your look returns after every boot.",
        },
      ],
      features: [
        { title: "ASUS TUF keyboard", body: "Native ACPI control for color, effects, speed, brightness and power state flags." },
        { title: "Mice", body: "Attack Shark DPI stages, polling rate and button bindings. Windows pointer speed for any mouse." },
        { title: "Headsets", body: "Battery for Bluetooth and 2.4 GHz USB dongles. Volume and mute from the same window." },
        { title: "OpenRGB bridge", body: "Connects to a local OpenRGB server to reach devices that have no native driver yet." },
        { title: "Global hotkeys", body: "Ctrl+Alt+Up, Ctrl+Alt+Down and Ctrl+Alt+L work even while the window stays hidden." },
        { title: "Four themes", body: "fusion, cyber, crimson and violet, with full keyboard navigation and reduced motion support." },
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
      title: "Built to be checked",
      body: "The repository is public, every claim maps to source code and CI logs, and updates verify checksums before touching your exe.",
      cta: "View source on GitHub",
      specs: [
        ["Platform", "Windows 10 and 11"],
        ["Stack", "Rust, Tauri v2, Vanilla JS"],
        ["Binary", "4.16 MB portable exe"],
        ["Tests", "136 Rust unit tests"],
        ["Languages", "Ukrainian, Russian, English"],
        ["License", "GPL 3.0 only"],
      ],
      cards: [
        {
          icon: "CheckCircle",
          title: "Golden byte protocol tests",
          body: "HID reports for Attack Shark, Bloody, Motospeed, USB headsets and 84 native RGB IDs are locked against golden bytes inside 136 Rust unit tests.",
        },
        {
          icon: "Lightning",
          title: "Zero PowerShell Win32 native",
          body: "Battery polling, WASAPI audio endpoints, BIOS lookup and autostart call Win32 APIs directly instead of spawning PowerShell processes.",
        },
        {
          icon: "ArrowsClockwise",
          title: "SHA 256 verified OTA with rollback",
          body: "Updates download beside the exe, verify streaming SHA 256 plus PE MZ magic bytes, keep a backup copy and roll back on any failure.",
        },
        {
          icon: "LockKey",
          title: "Strict CSP and 0 innerHTML",
          body: "The UI builds every DOM node safely with zero innerHTML calls, runs under a strict CSP, and CI enforces safety proofs on every unsafe block.",
        },
      ],
    },
    faq: {
      title: "Questions people ask first",
      items: [
        {
          q: "Which operating systems does DeviceHUB support?",
          a: "Windows only. It talks directly to Win32 ACPI, SetupAPI, WASAPI, the Windows Registry and USB HID.",
        },
        {
          q: "Which devices are supported?",
          a: "ASUS TUF keyboards, Attack Shark X11, X6 and X3 mice, A4Tech Bloody mice, Motospeed and EVision keyboards, plus 84 native RGB device IDs across Logitech G, Razer, Redragon, HyperX and SteelSeries. Eighty wireless 2.4 GHz headset IDs report battery alongside Bluetooth headsets.",
        },
        {
          q: "Do I need to install anything?",
          a: "No. It is one portable exe of 4.16 MB. There is no installer, no background service and no account.",
        },
        {
          q: "Is it safe to run?",
          a: "The source is public under GPL 3.0. CI checks formatting, runs 136 Rust unit tests, denies Clippy warnings including undocumented unsafe blocks, and runs a RustSec audit. Every release ships with a SHA 256 checksum.",
        },
        {
          q: "How do updates work?",
          a: "DeviceHUB checks GitHub Releases on startup, verifies the streaming SHA 256 digest and PE header of the downloaded binary, keeps the previous exe as a rollback copy, and replaces itself atomically.",
        },
        {
          q: "Will it replace Armoury Crate or my mouse software?",
          a: "For supported hardware, yes for RGB lighting, DPI, polling rate, button bindings and battery status. Laptop fan curves, power profiles and MUX switching stay with G-Helper or BIOS.",
        },
        {
          q: "My device is not listed. Can I add it?",
          a: "Yes. A new brand is one Rust module implementing the peripheral driver trait plus golden byte tests. Open an issue on GitHub with a USB capture to get started.",
        },
        {
          q: "What does it cost?",
          a: "Free and open source under GPL 3.0 with zero ads and zero telemetry. Contributions, bug reports and USB captures are welcome on GitHub.",
        },
      ],
    },
    download: {
      eyebrow: "DOWNLOAD",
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
      },
      linux: {
        name: "Linux",
        sub: "x64, any distribution",
        rows: [
          { label: "AppImage", status: "Coming soon" },
          { label: "Debian & Ubuntu", status: "Coming soon" },
        ],
      },
      allReleases: "All releases and changelogs",
    },
    final: {
      title: "Try it in under a minute",
      body: "Free, open source, and nothing to uninstall. Delete the exe and it is gone.",
    },
    footer: {
      version: `DeviceHUB v${VERSION} · GPL 3.0 only`,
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
      updated: "Last updated: DeviceHUB v0.8.1",
      intro: "DeviceHUB is built to run locally on your machine. It collects no telemetry, no analytics and no advertising identifiers.",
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
          body: "This static website uses zero cookies, zero tracking scripts and zero third party analytics. Your selected display language (EN, UA or RU) is stored locally in your browser via localStorage.",
        },
        {
          heading: "Contact and source verification",
          body: "Because the code is open source under GPL 3.0, you can inspect every network call and file write directly in the repository on GitHub.",
        },
      ],
    },
    terms: {
      title: "Terms of use",
      updated: "Last updated: DeviceHUB v0.8.1",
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
    metaTitle: "DeviceHUB: керування RGB та периферією Windows в одному файлі 4.16 МБ",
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
      titleLines: ["Керуйте RGB підсвіткою", "та налаштуваннями миші", "з одного файлу 4.16 МБ"],
      sub: "DeviceHUB керує підсвіткою клавіатур, DPI мишей і зарядом бездротових гарнітур ASUS TUF, Attack Shark, Logitech G, Razer та інших. Один портативний exe для Windows без акаунтів.",
      proof: "GPL 3.0 · 136 тестів · 4.16 МБ · Нуль телеметрії",
    },
    brandsTitle: "Працює з обладнанням від",
    stats: [
      { value: "4.16 МБ", label: "портативний exe для Windows" },
      { value: "84", label: "нативних RGB ID пристроїв" },
      { value: "80", label: "ID гарнітур 2.4 ГГц" },
      { value: "136", label: "unit тестів на Rust" },
      { value: "3", label: "мови: uk, ru, en" },
    ],
    problem: {
      title: "П’ять фірмових програм для п’яти пристроїв це забагато",
      body: "DeviceHUB замінює керування підсвіткою, DPI та зарядом однією компактною нативною програмою.",
      items: [
        "Окрема програма під кожен пристрій висить у треї та забирає пам’ять.",
        "Підсвітка скидається після перезавантаження, бо утиліта не запустилася.",
        "Рівень заряду гарнітури схований у важкому інтерфейсі виробника.",
      ],
    },
    benefits: {
      title: "Менше програм, той самий контроль",
      items: [
        {
          icon: "Lightning",
          title: "Одне вікно для всіх пристроїв",
          body: "Клавіатура, миша та гарнітура зібрані у восьми вкладках. Натисніть SYNC ALL, і кожен підтримуваний пристрій отримає однаковий колір.",
        },
        {
          icon: "FileArchive",
          title: "Без інсталятора й акаунту",
          body: "DeviceHUB це один портативний exe розміром 4.16 МБ. Скопіюйте, запустіть і видаліть, коли більше не потрібен.",
        },
        {
          icon: "BatteryCharging",
          title: "Заряд просто в треї",
          body: "Окремі значки в треї показують заряд миші й гарнітури. Сповіщення приходить один раз, коли рівень падає нижче порогу.",
        },
        {
          icon: "Palette",
          title: "Підсвітка реагує на стан",
          body: "Підсвітка миші змінюється від зеленого до червоного за її зарядом, а клавіатура реагує на системний звук.",
        },
        {
          icon: "GithubLogo",
          title: "Відкритий код, GPL 3.0",
          body: "Кожен HID пакет перевірений golden byte тестами. Оновлення звіряють SHA 256 перед заміною exe файлу.",
        },
      ],
    },
    tagline: "Ваші клавіатура, миша й гарнітура вже говорять мовою USB. DeviceHUB просто дає їм спільне місце.",
    how: {
      title: "Запуск у три кроки",
      steps: [
        {
          title: "Завантажте exe",
          body: "Візьміть DeviceHUB.exe і файл .sha256 з останнього релізу на GitHub. Підтримуються Windows 10 і 11.",
        },
        {
          title: "Підключіть пристрої",
          body: "Сумісне обладнання з’являється у вкладці Devices за кілька секунд без встановлення додаткових драйверів.",
        },
        {
          title: "Оберіть колір і застосуйте",
          body: "Налаштуйте підсвітку, DPI або гучність. Увімкніть відновлення під час старту, і параметри повернуться після перезавантаження.",
        },
      ],
      features: [
        { title: "Клавіатура ASUS TUF", body: "Нативне керування ACPI: колір, ефекти, швидкість, яскравість і прапорці живлення." },
        { title: "Миші", body: "Ступені DPI, частота опитування і кнопки Attack Shark. Швидкість вказівника Windows для будь якої миші." },
        { title: "Гарнітури", body: "Заряд для Bluetooth та USB донглів 2.4 ГГц. Гучність і вимкнення звуку в тому самому вікні." },
        { title: "Міст OpenRGB", body: "Підключається до локального сервера OpenRGB для пристроїв без нативного драйвера." },
        { title: "Глобальні клавіші", body: "Ctrl+Alt+Up, Ctrl+Alt+Down і Ctrl+Alt+L працюють, навіть коли вікно приховане." },
        { title: "Чотири теми", body: "fusion, cyber, crimson і violet з навігацією з клавіатури та підтримкою зменшеного руху." },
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
      title: "Створено для перевірки",
      body: "Репозиторій відкритий, кожне твердження підтверджується кодом і CI, а оновлення перевіряють контрольну суму до заміни exe.",
      cta: "Відкрити код на GitHub",
      specs: [
        ["Платформа", "Windows 10 і 11"],
        ["Стек", "Rust, Tauri v2, Vanilla JS"],
        ["Бінарник", "4.16 МБ портативний exe"],
        ["Тести", "136 unit тестів на Rust"],
        ["Мови", "Українська, російська, англійська"],
        ["Ліцензія", "Тільки GPL 3.0"],
      ],
      cards: [
        {
          icon: "CheckCircle",
          title: "Golden byte тести протоколів",
          body: "HID пакети для Attack Shark, Bloody, Motospeed, USB гарнітур і 84 нативних RGB ID зафіксовані у 136 unit тестах на Rust.",
        },
        {
          icon: "Lightning",
          title: "Без PowerShell, чистий Win32",
          body: "Опитування заряду, аудіо WASAPI, модель BIOS і автозапуск викликають Win32 API напряму без запуску PowerShell.",
        },
        {
          icon: "ArrowsClockwise",
          title: "OTA з перевіркою SHA 256 і відкатом",
          body: "Оновлення завантажується поруч із exe, перевіряє потоковий SHA 256 та заголовок PE MZ і автоматично відкочується при збої.",
        },
        {
          icon: "LockKey",
          title: "Суворий CSP і 0 innerHTML",
          body: "Інтерфейс будує DOM без жодного виклику innerHTML, працює під суворим CSP, а CI перевіряє обґрунтування кожного unsafe блоку.",
        },
      ],
    },
    faq: {
      title: "Часті запитання",
      items: [
        {
          q: "Які операційні системи підтримує DeviceHUB?",
          a: "Лише Windows. Програма напряму працює з Win32 ACPI, SetupAPI, WASAPI, реєстром Windows та USB HID.",
        },
        {
          q: "Які пристрої підтримуються?",
          a: "Клавіатури ASUS TUF, миші Attack Shark X11, X6 та X3, A4Tech Bloody, клавіатури Motospeed і EVision, а також 84 нативних RGB ID Logitech G, Razer, Redragon, HyperX та SteelSeries. Плюс 80 ID бездротових гарнітур 2.4 ГГц і Bluetooth.",
        },
        {
          q: "Чи потрібно щось встановлювати?",
          a: "Ні. Це один портативний файл exe на 4.16 МБ без інсталятора, фонових служб та акаунту.",
        },
        {
          q: "Чи безпечно запускати програму?",
          a: "Код відкритий під GPL 3.0. CI перевіряє форматування, 136 тестів на Rust, Clippy із забороною попереджень і недокументованого unsafe, а також RustSec аудит. Кожен реліз має SHA 256 суму.",
        },
        {
          q: "Як працюють оновлення?",
          a: "DeviceHUB перевіряє GitHub Releases під час запуску, звіряє потоковий SHA 256 та заголовок PE, зберігає стару копію для відкату і замінює exe атомарно.",
        },
        {
          q: "Чи замінить це Armoury Crate або фірмову програму миші?",
          a: "Для підтримуваного обладнання так у частині RGB підсвітки, DPI, частоти опитування, кнопок і заряду. Криві вентиляторів, режими живлення та MUX перемикач залишаються за G-Helper або BIOS.",
        },
        {
          q: "Мого пристрою немає у списку. Чи можна його додати?",
          a: "Так. Новий бренд це один Rust модуль із реалізацією трейту драйвера та golden byte тестами. Відкрийте issue на GitHub із захопленням USB трафіку.",
        },
        {
          q: "Скільки коштує програма?",
          a: "Безкоштовно і з відкритим кодом під GPL 3.0, без реклами та телеметрії. Вітаються пул реквести, баг репорти та USB дампи на GitHub.",
        },
      ],
    },
    download: {
      eyebrow: "ЗАВАНТАЖИТИ",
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
      },
      linux: {
        name: "Linux",
        sub: "x64, довільний дистрибутив",
        rows: [
          { label: "AppImage", status: "Незабаром" },
          { label: "Debian & Ubuntu", status: "Незабаром" },
        ],
      },
      allReleases: "Усі релізи та списки змін",
    },
    final: {
      title: "Спробуйте менш ніж за хвилину",
      body: "Безкоштовно, відкрито і без видалення. Просто зітріть exe файл, і програма зникне.",
    },
    footer: {
      version: `DeviceHUB v${VERSION} · Тільки GPL 3.0`,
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
      updated: "Оновлено: DeviceHUB v0.8.1",
      intro: "DeviceHUB працює локально на вашому комп’ютері. Програма не збирає телеметрію, аналітику чи рекламні ідентифікатори.",
      sections: [
        {
          heading: "Настільний застосунок",
          body: "DeviceHUB зчитує стан пристроїв через локальні інтерфейси Win32, ACPI, WASAPI та USB HID і зберігає налаштування лише у %APPDATA%\\DeviceHUB. Жодні дані про пристрої або логи не залишають ваш ПК.",
        },
        {
          heading: "Перевірка оновлень",
          body: "За замовчуванням DeviceHUB перевіряє публічний API GitHub Releases після запуску. Автоматичну перевірку можна вимкнути в налаштуваннях. Виконуються лише стандартні HTTPS запити до api.github.com і github.com.",
        },
        {
          heading: "Ця сторінка",
          body: "Статичний сайт не використовує cookie, трекери чи сторонню аналітику. Обрана мова інтерфейсу (EN, UA або RU) зберігається локально у браузері через localStorage.",
        },
        {
          heading: "Перевірка коду",
          body: "Завдяки відкритому коду під GPL 3.0 кожен мережевий запит і запис у файл можна перевірити напряму в репозиторії на GitHub.",
        },
      ],
    },
    terms: {
      title: "Умови використання",
      updated: "Оновлено: DeviceHUB v0.8.1",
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
    metaTitle: "DeviceHUB: управление RGB и периферией Windows в одном файле 4.16 МБ",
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
      titleLines: ["Управляйте RGB подсветкой", "и настройками мыши", "из одного файла 4.16 МБ"],
      sub: "DeviceHUB управляет подсветкой клавиатур, DPI мышей и зарядом беспроводных гарнитур ASUS TUF, Attack Shark, Logitech G, Razer и других. Один портативный exe для Windows без аккаунтов.",
      proof: "GPL 3.0 · 136 тестов · 4.16 МБ · Ноль телеметрии",
    },
    brandsTitle: "Работает с оборудованием от",
    stats: [
      { value: "4.16 МБ", label: "портативный exe для Windows" },
      { value: "84", label: "нативных RGB ID устройств" },
      { value: "80", label: "ID гарнитур 2.4 ГГц" },
      { value: "136", label: "unit тестов на Rust" },
      { value: "3", label: "языка: uk, ru, en" },
    ],
    problem: {
      title: "Пять программ от производителей для пяти устройств это слишком много",
      body: "DeviceHUB заменяет управление подсветкой, DPI и зарядом одной компактной нативной программой.",
      items: [
        "Отдельное приложение под каждое устройство сидит в трее и занимает память.",
        "Подсветка сбрасывается после перезагрузки, потому что утилита не запустилась.",
        "Заряд гарнитуры спрятан внутри тяжелого интерфейса производителя.",
      ],
    },
    benefits: {
      title: "Меньше программ, тот же контроль",
      items: [
        {
          icon: "Lightning",
          title: "Одно окно для всех устройств",
          body: "Клавиатура, мышь и гарнитура собраны в восьми вкладках. Нажмите SYNC ALL, и каждое поддерживаемое устройство примет один цвет.",
        },
        {
          icon: "FileArchive",
          title: "Без установщика и аккаунта",
          body: "DeviceHUB это один портативный exe размером 4.16 МБ. Скопируйте, запустите и удалите, когда станет не нужен.",
        },
        {
          icon: "BatteryCharging",
          title: "Заряд прямо в трее",
          body: "Отдельные значки в трее показывают заряд мыши и гарнитуры. Уведомление приходит один раз при падении ниже порога.",
        },
        {
          icon: "Palette",
          title: "Подсветка следует состоянию",
          body: "Цвет мыши переходит от зеленого к красному по ее заряду, а клавиатура реагирует на системный звук.",
        },
        {
          icon: "GithubLogo",
          title: "Открытый код, GPL 3.0",
          body: "Каждый HID пакет проверен golden byte тестами. Обновления сверяют SHA 256 перед заменой exe файла.",
        },
      ],
    },
    tagline: "Ваши клавиатура, мышь и гарнитура уже говорят по USB. DeviceHUB просто дает им одно место.",
    how: {
      title: "Запуск в три шага",
      steps: [
        {
          title: "Скачайте exe",
          body: "Возьмите DeviceHUB.exe и файл .sha256 из последнего релиза на GitHub. Поддерживаются Windows 10 и 11.",
        },
        {
          title: "Подключите устройства",
          body: "Совместимое железо появляется во вкладке Devices за пару секунд без установки пакета драйверов.",
        },
        {
          title: "Выберите цвет и примените",
          body: "Настройте подсветку, DPI или громкость. Включите восстановление при запуске, и параметры вернутся после перезагрузки.",
        },
      ],
      features: [
        { title: "Клавиатура ASUS TUF", body: "Нативное управление ACPI: цвет, эффекты, скорость, яркость и флаги питания." },
        { title: "Мыши", body: "Ступени DPI, частота опроса и кнопки Attack Shark. Скорость указателя Windows для любой мыши." },
        { title: "Гарнитуры", body: "Заряд для Bluetooth и USB донглов 2.4 ГГц. Громкость и отключение звука в том же окне." },
        { title: "Мост OpenRGB", body: "Подключается к локальному серверу OpenRGB для устройств без нативного драйвера." },
        { title: "Глобальные клавиши", body: "Ctrl+Alt+Up, Ctrl+Alt+Down и Ctrl+Alt+L работают даже при скрытом окне." },
        { title: "Четыре темы", body: "fusion, cyber, crimson и violet с клавиатурной навигацией и поддержкой уменьшенного движения." },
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
      title: "Создано для проверки",
      body: "Репозиторий открыт, каждое утверждение подтверждается кодом и CI, а обновления сверяют контрольную сумму до замены exe.",
      cta: "Открыть код на GitHub",
      specs: [
        ["Платформа", "Windows 10 и 11"],
        ["Стек", "Rust, Tauri v2, Vanilla JS"],
        ["Бинарник", "4.16 МБ портативный exe"],
        ["Тесты", "136 unit тестов на Rust"],
        ["Языки", "Украинский, русский, английский"],
        ["Лицензия", "Только GPL 3.0"],
      ],
      cards: [
        {
          icon: "CheckCircle",
          title: "Golden byte тесты протоколов",
          body: "HID пакеты для Attack Shark, Bloody, Motospeed, USB гарнитур и 84 нативных RGB ID закреплены в 136 unit тестах на Rust.",
        },
        {
          icon: "Lightning",
          title: "Без PowerShell, чистый Win32",
          body: "Опрос заряда, аудио WASAPI, модель BIOS и автозапуск вызывают Win32 API напрямую без запуска PowerShell.",
        },
        {
          icon: "ArrowsClockwise",
          title: "OTA с проверкой SHA 256 и откатом",
          body: "Обновление скачивается рядом с exe, проверяет потоковый SHA 256 и заголовок PE MZ и автоматически откатывается при ошибке.",
        },
        {
          icon: "LockKey",
          title: "Строгий CSP и 0 innerHTML",
          body: "Интерфейс строит DOM без единого вызова innerHTML, работает под строгим CSP, а CI требует обоснования для каждого unsafe блока.",
        },
      ],
    },
    faq: {
      title: "Частые вопросы",
      items: [
        {
          q: "Какие операционные системы поддерживает DeviceHUB?",
          a: "Только Windows. Программа напрямую работает с Win32 ACPI, SetupAPI, WASAPI, реестром Windows и USB HID.",
        },
        {
          q: "Какие устройства поддерживаются?",
          a: "Клавиатуры ASUS TUF, мыши Attack Shark X11, X6 и X3, A4Tech Bloody, клавиатуры Motospeed и EVision, а также 84 нативных RGB ID Logitech G, Razer, Redragon, HyperX и SteelSeries. Плюс 80 ID беспроводных гарнитур 2.4 ГГц и Bluetooth.",
        },
        {
          q: "Нужно ли что либо устанавливать?",
          a: "Нет. Это один портативный файл exe на 4.16 МБ без установщика, фоновых служб и аккаунта.",
        },
        {
          q: "Безопасно ли запускать программу?",
          a: "Код открыт под GPL 3.0. CI проверяет форматирование, 136 тестов на Rust, Clippy с запретом предупреждений и недокументированного unsafe, а также RustSec аудит. Каждый релиз идет с SHA 256 суммой.",
        },
        {
          q: "Как работают обновления?",
          a: "DeviceHUB проверяет GitHub Releases при запуске, сверяет потоковый SHA 256 и заголовок PE, хранит прошлую копию для отката и заменяет exe атомарно.",
        },
        {
          q: "Заменит ли программа Armoury Crate или софт для мыши?",
          a: "Для поддерживаемого железа да в части RGB подсветки, DPI, частоты опроса, кнопок и заряда. Кривые вентиляторов, режимы питания и MUX переключатель остаются за G-Helper или BIOS.",
        },
        {
          q: "Моего устройства нет в списке. Можно ли его добавить?",
          a: "Да. Новый бренд это один Rust модуль с реализацией трейта драйвера и golden byte тестами. Откройте issue на GitHub с дампом USB трафика.",
        },
        {
          q: "Сколько стоит программа?",
          a: "Бесплатно и с открытым кодом под GPL 3.0, без рекламы и телеметрии. Приветствуются правки, отчеты об ошибках и USB дампы на GitHub.",
        },
      ],
    },
    download: {
      eyebrow: "СКАЧАТЬ",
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
      },
      linux: {
        name: "Linux",
        sub: "x64, любой дистрибутив",
        rows: [
          { label: "AppImage", status: "Скоро" },
          { label: "Debian & Ubuntu", status: "Скоро" },
        ],
      },
      allReleases: "Все релизы и списки изменений",
    },
    final: {
      title: "Попробуйте меньше чем за минуту",
      body: "Бесплатно, открыто и без деинсталляции. Просто удалите exe файл, и программа исчезнет.",
    },
    footer: {
      version: `DeviceHUB v${VERSION} · Только GPL 3.0`,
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
      updated: "Обновлено: DeviceHUB v0.8.1",
      intro: "DeviceHUB работает локально на вашем компьютере. Программа не собирает телеметрию, аналитику или рекламные идентификаторы.",
      sections: [
        {
          heading: "Настольное приложение",
          body: "DeviceHUB считывает состояние устройств через локальные интерфейсы Win32, ACPI, WASAPI и USB HID и сохраняет настройки только в %APPDATA%\\DeviceHUB. Никакие данные об устройствах или логи не покидают ваш ПК.",
        },
        {
          heading: "Проверка обновлений",
          body: "По умолчанию DeviceHUB обращается к публичному API GitHub Releases после запуска. Автоматическую проверку можно отключить в настройках. Выполняются только стандартные HTTPS запросы к api.github.com и github.com.",
        },
        {
          heading: "Эта страница",
          body: "Статический сайт не использует cookie, трекеры и стороннюю аналитику. Выбранный язык интерфейса (EN, UA или RU) сохраняется локально в браузере через localStorage.",
        },
        {
          heading: "Проверка кода",
          body: "Поскольку код открыт под GPL 3.0, каждый сетевой запрос и запись в файл можно проверить напрямую в репозитории на GitHub.",
        },
      ],
    },
    terms: {
      title: "Условия использования",
      updated: "Обновлено: DeviceHUB v0.8.1",
      intro: "DeviceHUB является свободным программным обеспечением с открытым кодом под лицензией только GPL 3.0.",
      sections: [
        {
          heading: "Лицензия",
          body: "Вы можете запускать, изучать, распространять и изменять DeviceHUB на условиях GNU General Public License версии 3.0 only. Полный текст доступен в репозитории GitHub.",
        },
        {
          heading: "Предоставляется как есть",
          body: "Программа предоставляется без каких либо гарантий. Вы сверяете контрольные суммы и используете утилиту управления оборудованием на собственное усмотрение.",
        },
        {
          heading: "Совместимость оборудования",
          body: "Реализации протоколов проверены golden byte тестами и описаны в репозитории. При работе с другой ревизией устройства проверьте поведение и откройте issue на GitHub.",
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
    if (saved && COPY[saved]) return saved;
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
