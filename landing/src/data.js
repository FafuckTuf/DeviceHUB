// All static content lives at module level (no re-creation on render).
// Facts come from AGENTS-INFO.md. Anything unknown is a {{placeholder}}.

export const REPO = "https://github.com/FafuckTuf/DeviceHUB";
export const RELEASES = `${REPO}/releases/latest`;

export const NAV = [
  { id: "devices", label: "Devices" },
  { id: "features", label: "Features" },
  { id: "how", label: "How it works" },
  { id: "screens", label: "Screenshots" },
  { id: "faq", label: "FAQ" },
];

// Screenshot slots. Drop files into public/shots and set `src` (e.g. "/shots/hero.png").
export const SHOTS = {
  hero: { src: null, w: 1000, h: 700, label: "Main window, Keyboard tab", hint: "1000x700, dark theme, keyboard lighting applied" },
  keyboard: { src: null, w: 1000, h: 700, label: "Keyboard tab", hint: "ASUS TUF color wheel, effects, brightness" },
  mouse: { src: null, w: 1000, h: 700, label: "Mouse tab", hint: "Attack Shark DPI stages, polling rate, battery" },
  audio: { src: null, w: 1000, h: 700, label: "Audio tab", hint: "Headset volume and battery" },
  devices: { src: null, w: 1000, h: 700, label: "Devices tab", hint: "Detected peripherals with SYNC ALL button" },
  tray: { src: null, w: 600, h: 400, label: "Tray icons", hint: "Mouse and headset battery badges in the system tray" },
  themes: { src: null, w: 1000, h: 700, label: "Themes", hint: "fusion, cyber, crimson, violet side by side" },
};

export const BRANDS = ["ASUS TUF", "Attack Shark", "A4Tech Bloody", "Motospeed", "Logitech G", "Razer", "Redragon", "HyperX", "SteelSeries", "Corsair"];

export const STATS = [
  { value: "4.1 MB", label: "single portable exe" },
  { value: "84", label: "native RGB device IDs" },
  { value: "80", label: "wireless headset IDs" },
  { value: "3", label: "languages: uk, ru, en" },
];

export const PROBLEMS = [
  "One vendor app per device, each running in the tray and each eating memory.",
  "Lighting resets after a reboot because the app that set it never started.",
  "Headset battery is hidden behind a vendor dashboard you opened once.",
];

export const BENEFITS = [
  {
    icon: "Lightning",
    title: "One window for every device",
    body: "Keyboard, mouse and headset live in eight tabs. Press SYNC ALL and every supported device takes the same color.",
  },
  {
    icon: "FileArchive",
    title: "No installer, no account",
    body: "DeviceHUB is one portable exe of about 4.1 MB. Copy it, run it, delete it when you are done.",
  },
  {
    icon: "BatteryCharging",
    title: "Battery in the tray",
    body: "Separate tray badges show mouse and headset charge. A toast appears once when the level drops below your threshold.",
  },
  {
    icon: "Palette",
    title: "Lighting that follows state",
    body: "Mouse lighting can turn from green to red with its own charge, and keyboard effects can react to audio.",
  },
  {
    icon: "GithubLogo",
    title: "Open source, GPL 3.0",
    body: "Every HID packet is tested against golden bytes. Updates are verified by SHA 256 before they replace the exe.",
  },
];

export const TAGLINE =
  "Your keyboard, mouse and headset already speak USB. DeviceHUB just gives them one place to listen.";

export const STEPS = [
  { title: "Download the exe", body: "Grab DeviceHUB.exe and its .sha256 file from the latest release. Windows only." },
  { title: "Plug in your devices", body: "Supported hardware shows up in the Devices tab within a few seconds. No driver bundle to install." },
  { title: "Pick a color and apply", body: "Set lighting, DPI or volume per tab. Turn on restore on startup and it comes back after every boot." },
];

export const FEATURES = [
  { title: "ASUS TUF keyboard", body: "Native ACPI control: color, effects, speed, brightness and power state flags." },
  { title: "Mice", body: "Attack Shark DPI stages, polling rate and button bindings. Windows pointer speed for any mouse." },
  { title: "Headsets", body: "Battery for Bluetooth and 2.4 GHz USB dongles. Volume and mute from the same window." },
  { title: "OpenRGB bridge", body: "Talks to a running OpenRGB server to reach devices that have no native driver yet." },
  { title: "Global hotkeys", body: "Ctrl+Alt+Up, Ctrl+Alt+Down and Ctrl+Alt+L work while the window is hidden." },
  { title: "Four themes", body: "fusion, cyber, crimson and violet, with full keyboard navigation and reduced motion support." },
];

export const FAQ = [
  {
    q: "Which operating systems does DeviceHUB support?",
    a: "Windows only. It uses Win32 ACPI, SetupAPI, WASAPI, the Registry and USB HID directly.",
  },
  {
    q: "Which devices are supported?",
    a: "ASUS TUF keyboards, Attack Shark X11, X6 and X3 mice, A4Tech Bloody, Motospeed and EVision keyboards, plus native RGB for Logitech G, Razer, Redragon, HyperX and SteelSeries. 80 wireless headset IDs report battery. The full list is in the README.",
  },
  {
    q: "Do I need to install anything?",
    a: "No. It is one portable exe. There is no installer, no service and no account.",
  },
  {
    q: "Is it safe to run?",
    a: "The source is public under GPL 3.0 and CI runs clippy with warnings denied plus a security audit. Every unsafe block carries a written safety proof. Release files ship with a SHA 256 checksum.",
  },
  {
    q: "How do updates work?",
    a: "DeviceHUB checks GitHub releases on startup, verifies the SHA 256 of the new exe and keeps the old one as a rollback copy.",
  },
  {
    q: "Will it replace Armoury Crate or my mouse software?",
    a: "For lighting, DPI and battery, yes for supported models. Features outside that scope stay with the vendor app. {{confirm wording with the author}}",
  },
  {
    q: "My device is not listed. Can I add it?",
    a: "Yes. A new brand is one Rust file implementing a driver trait, plus golden byte tests. Open an issue with a USB capture to start.",
  },
  {
    q: "What does it cost?",
    a: "Free. {{donation or sponsor link, if any}}",
  },
];

export const SPECS = [
  ["Platform", "Windows"],
  ["Stack", "Rust, Tauri v2, vanilla JS"],
  ["Binary", "about 4.1 MB, portable"],
  ["Tests", "136 Rust unit tests"],
  ["Languages", "Ukrainian, Russian, English"],
  ["License", "GPL 3.0 only"],
];
