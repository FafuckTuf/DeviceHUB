const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

// Minimal embedded English fallback used only if fetching ./i18n/<lang>.json fails
const FALLBACK_I18N = {
  app_title: "DeviceHUB — RGB & Peripheral Control",
  refresh_btn: "↻ Refresh",
  preferred_headset_auto: "Auto",
  hotkey_active: "Active",
  hotkey_conflict: "Busy / Conflict",
  mouse_from_cache: "Cached",
  mouse_tile_default: "Mouse",
  mouse_tile_sub_win: "Windows Native",
  audio_batt_charging: "Charging ⚡",
  audio_batt_charging_badge: "⚡ Charging",
  toast_error: "Error: {err}",
  toast_prefs_saved: "Settings saved",
  toast_init_error: "Initialization error: {err}",
  gp_press_hint: "Press any button or move a stick — it lights up right above",
  gp_pressed_label: "Pressed:",
  gp_btn_xb_a: "A",
  gp_btn_xb_b: "B",
  gp_btn_xb_x: "X",
  gp_btn_xb_y: "Y",
  gp_btn_xb_lb: "LB",
  gp_btn_xb_rb: "RB",
  gp_btn_xb_back: "Back",
  gp_btn_xb_start: "Start",
  gp_btn_xb_guide: "Guide",
  gp_btn_ps_cross: "✕",
  gp_btn_ps_circle: "○",
  gp_btn_ps_square: "□",
  gp_btn_ps_triangle: "△",
  gp_btn_ps_l1: "L1",
  gp_btn_ps_r1: "R1",
  gp_btn_ps_share: "Share",
  gp_btn_ps_options: "Options",
  gp_btn_ps_ps: "PS",
  gp_btn_l3: "L3",
  gp_btn_r3: "R3",
  gp_btn_dpad_up: "↑",
  gp_btn_dpad_down: "↓",
  gp_btn_dpad_left: "←",
  gp_btn_dpad_right: "→",
};

const VALID_LANGS = new Set(["uk", "ru", "en"]);
const LANG_OVERRIDE_KEY = "devicehub_lang_explicit";
const LEGACY_LANG_OVERRIDE_KEY = "asuslighthub_lang_explicit";
const PRESENCE_POLL_MS = 6000;
const WHEEL_APPLY_THROTTLE_MS = 80;

const SUPPORT_META = new Map([
  ["native_rgb", { cls: "sup-native-rgb", key: "devices_sup_native_rgb" }],
  ["native_mouse", { cls: "sup-native-mouse", key: "devices_sup_native_mouse" }],
  ["native_battery", { cls: "sup-native-battery", key: "devices_sup_native_battery" }],
  ["windows_native", { cls: "sup-windows-native", key: "devices_sup_windows_native" }],
  ["openrgb_ready", { cls: "sup-openrgb-ready", key: "devices_sup_openrgb_ready" }],
]);

const CATEGORY_META = new Map([
  ["keyboard", { ico: "⌨", key: "devices_cat_keyboard" }],
  ["mouse", { ico: "🖱", key: "devices_cat_mouse" }],
  ["headset", { ico: "🎧", key: "devices_cat_headset" }],
  ["controller", { ico: "🎮", key: "devices_cat_controller" }],
]);

const NATIVE_RGB_SWATCHES = ["#ff6b00", "#ff2a2a", "#00e5ff", "#22c55e", "#ffffff"];

const NATIVE_RGB_MODE_KEYS = new Map([
  ["static", "native_rgb_mode_static"],
  ["breathing", "native_rgb_mode_breathing"],
  ["cycle", "native_rgb_mode_cycle"],
  ["off", "native_rgb_mode_off"],
]);

const GAMEPAD_CIRC_SECTORS = 36;
const GAMEPAD_GYRO_BAR_MAX_DPS = 250;

const DEFAULT_GAMEPAD_CONFIG = {
  inner_deadzone_l: 8,
  inner_deadzone_r: 8,
  outer_deadzone_l: 98,
  outer_deadzone_r: 98,
  anti_deadzone_l: 0,
  anti_deadzone_r: 0,
  curve_l: "linear",
  curve_r: "linear",
  curve_gamma_l: 1.0,
  curve_gamma_r: 1.0,
  invert_ly: false,
  invert_ry: false,
  trigger_deadzone: 5,
  trigger_hair: 95,
  rumble_scale: 100,
  dinput_preset: "generic",
  swap_ab_xy: false,
  swap_triggers_bumpers: false,
  emulation_target: "off",
  selected_source_id: null,
  gyro_enabled: false,
  gyro_mode: "right_stick",
  gyro_activation: "lt",
  gyro_sensitivity: 1.5,
  gyro_deadzone: 1.5,
  gyro_smoothing: 25,
  gyro_invert_x: false,
  gyro_invert_y: false,
  gyro_yaw_axis: "yaw",
};

const GAMEPAD_BUTTON_SKIN_KEYS = {
  xbox: [
    ["a", "gp_btn_xb_a"],
    ["b", "gp_btn_xb_b"],
    ["x", "gp_btn_xb_x"],
    ["y", "gp_btn_xb_y"],
    ["lb", "gp_btn_xb_lb"],
    ["rb", "gp_btn_xb_rb"],
    ["back", "gp_btn_xb_back"],
    ["start", "gp_btn_xb_start"],
    ["guide", "gp_btn_xb_guide"],
    ["l3", "gp_btn_l3"],
    ["r3", "gp_btn_r3"],
    ["dpad_up", "gp_btn_dpad_up"],
    ["dpad_down", "gp_btn_dpad_down"],
    ["dpad_left", "gp_btn_dpad_left"],
    ["dpad_right", "gp_btn_dpad_right"],
    ["touchpad_click", "gp_btn_touchpad"],
  ],
  ps: [
    ["a", "gp_btn_ps_cross"],
    ["b", "gp_btn_ps_circle"],
    ["x", "gp_btn_ps_square"],
    ["y", "gp_btn_ps_triangle"],
    ["lb", "gp_btn_ps_l1"],
    ["rb", "gp_btn_ps_r1"],
    ["back", "gp_btn_ps_share"],
    ["start", "gp_btn_ps_options"],
    ["guide", "gp_btn_ps_ps"],
    ["l3", "gp_btn_l3"],
    ["r3", "gp_btn_r3"],
    ["dpad_up", "gp_btn_dpad_up"],
    ["dpad_down", "gp_btn_dpad_down"],
    ["dpad_left", "gp_btn_dpad_left"],
    ["dpad_right", "gp_btn_dpad_right"],
    ["touchpad_click", "gp_btn_touchpad"],
  ],
};

const GAMEPAD_SVG_TRIG_MAX_W = 104;
const GAMEPAD_SVG_STICK_TRAVEL = 16;
const GAMEPAD_TOUCH_X = 232;
const GAMEPAD_TOUCH_Y = 78;
const GAMEPAD_TOUCH_W = 176;
const GAMEPAD_TOUCH_H = 80;

const i18nCache = new Map();
let activeLang = "en";
let activeDict = FALLBACK_I18N;

function t(key, params) {
  const raw = activeDict[key] ?? FALLBACK_I18N[key] ?? key;
  if (!params) return raw;
  return raw.replace(/\{(\w+)\}/g, (_, k) =>
    params[k] !== undefined && params[k] !== null ? String(params[k]) : `{${k}}`
  );
}

async function loadTranslations(lang) {
  const normalized = VALID_LANGS.has(lang) ? lang : "en";
  if (i18nCache.has(normalized)) return i18nCache.get(normalized);
  try {
    const resp = await fetch(`./i18n/${normalized}.json`, { cache: "no-cache" });
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    const data = await resp.json();
    i18nCache.set(normalized, data);
    return data;
  } catch (err) {
    console.warn(`Failed to load i18n/${normalized}.json:`, err);
    return FALLBACK_I18N;
  }
}

function getBrowserPreferredLang() {
  const nav = (navigator.language || "en").toLowerCase();
  if (nav.startsWith("uk")) return "uk";
  if (nav.startsWith("ru")) return "ru";
  return "en";
}

function detectInitialLanguage(cfgLanguage) {
  let explicit = false;
  try {
    explicit =
      localStorage.getItem(LANG_OVERRIDE_KEY) === "1" ||
      localStorage.getItem(LEGACY_LANG_OVERRIDE_KEY) === "1";
  } catch (_) {}

  if (explicit && VALID_LANGS.has(cfgLanguage)) {
    return cfgLanguage;
  }
  if (cfgLanguage && cfgLanguage !== "uk" && VALID_LANGS.has(cfgLanguage)) {
    return cfgLanguage;
  }
  return getBrowserPreferredLang();
}

function applyStaticTranslations() {
  document.documentElement.lang = activeLang;
  document.title = t("app_title");

  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.dataset.i18n;
    if (key) el.textContent = t(key);
  });
  document.querySelectorAll("[data-i18n-title]").forEach((el) => {
    const key = el.dataset.i18nTitle;
    if (key) el.setAttribute("title", t(key));
  });
  document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
    const key = el.dataset.i18nPlaceholder;
    if (key) el.setAttribute("placeholder", t(key));
  });
  document.querySelectorAll("[data-i18n-aria-label]").forEach((el) => {
    const key = el.dataset.i18nAriaLabel;
    if (key) el.setAttribute("aria-label", t(key));
  });
}

async function applyLanguage(lang, rerenderDynamic = true) {
  const normalized = VALID_LANGS.has(lang) ? lang : "en";
  activeLang = normalized;
  activeDict = await loadTranslations(normalized);
  applyStaticTranslations();

  if (rerenderDynamic) {
    updateAccentUI();
    renderPresets();
    renderHotkeyStatus(state.hotkeyStatus);
    syncSettingsUpdateBadge();
    syncPresenceUI(state.presence);
    if (state.systemModel) renderSystemModel(state.systemModel);
    if (state.winMouse) renderWindowsMouseUI(state.winMouse);
    if (state.mouse) renderMouseUI(state.mouse);
    if (state.mouseButtons.length) renderMouseButtons(state.mouseButtons);
    if (state.mouseBattery) renderMouseBattery(state.mouseBattery);
    if (state.headsetBattery) renderHeadsetBattery(state.headsetBattery);
    if (state.bloodyStatus) renderBloodyUI(state.bloodyStatus);
    if (state.motospeedStatus) renderMotospeedUI(state.motospeedStatus);
    updateMotospeedLabels();
    if (state.peripheralsLoaded) renderConnectedPeripherals(state.peripherals);
    if (state.nativeRgbLoaded) {
      renderNativeRgbDevices(state.nativeRgbDevices);
    } else {
      updateNativeRgbCountBadge(0);
    }
    if (state.audioDevices.length) {
      renderAudioDevices(state.audioDevices);
      renderPreferredHeadsetOptions(state.audioDevices);
    }
    if (state.openrgb && state.openrgb.message !== undefined) {
      renderOpenRgbUI(state.openrgb);
    }
    updateMouseSliderLabels();
    updateWinMouseLabels();
    refreshGamepadI18n();
    renderMicMuteUI();
    renderAsusChargeLimitUI();
    if (state.appAudioSessions.length) renderAppAudioSessions(state.appAudioSessions);
    if (state.monitors.length) renderMonitorsUI(state.monitors);
    renderInputTesterSnapshot(state.inputTesterLast);
    updateKbTesterCounters();
    renderGameModeUI();
    renderGameProfilesList();
    renderActiveGameProfileBanner();
    populateGameRuleAudioOutputs();
    updateSidebarHotkeysUI();
  }
  applyPlatformUI();
}

function applyPlatformUI() {
  const platform = state.platform || "windows";
  document.body.dataset.platform = platform;

  const isMac = platform === "macos";
  const isLinux = platform === "linux";
  const isNonWin = isMac || isLinux;

  const toggleHidden = (id, hide) => {
    const el = $(id);
    if (el) el.classList.toggle("hidden", Boolean(hide));
  };

  toggleHidden("powerStatesCard", isMac && !state.presence?.tuf_connected);
  renderAsusChargeLimitUI();

  toggleHidden("prefTaskbarStripRow", isNonWin);
  toggleHidden("prefTaskbarStripBgRow", isNonWin);
  toggleHidden("prefTaskbarStripBtRow", isNonWin);
  toggleHidden("prefTaskbarStripLaptopRow", isNonWin);
  toggleHidden("prefTaskbarStripMicMuteRow", isNonWin);
  toggleHidden("telemetryOverlaySection", isNonWin);
  toggleHidden("prefShowWidgetRow", isMac);
  toggleHidden("stickyKeysRow", isNonWin);

  toggleHidden("gpEmulationCard", isMac);
  toggleHidden("gpEmulationGroup", isMac);
  renderGamepadEmulationUI();
}

function applyTheme(theme) {
  document.body.dataset.theme = theme || "fusion";
}

const state = {
  platform: "windows",
  kb: {
    color: { r: 255, g: 100, b: 0 },
    color2: { r: 0, g: 229, b: 255 },
    effect: "static",
    speed: "normal",
    brightness: 100,
    power: { awake: true, boot: true, sleep: false, shutdown: false },
  },
  lastNonzeroBrightness: 100,
  hideDisconnected: true,
  activeSlot: 1,
  activeProfile: 0,
  activeTab: "keyboard",
  activeHubSub: "devices",
  lastNonSettingsTab: "keyboard",
  mainVisualMode: "keyboard",
  mainVisualUserOverride: false,
  presets: [],
  presence: {
    tuf_connected: false,
    motospeed_connected: false,
    motospeed_model: "",
    mouse_connected: false,
    bloody_connected: false,
    headset_name: null,
    gamepad_connected: false,
    gamepad_count: 0,
  },
  motherboard: null,
  systemModel: null,
  motospeedStatus: null,
  motospeedDirection: 0,
  winMouse: null,
  winMouseLoadedOnce: false,
  mouse: null,
  mouseLoadedOnce: false,
  mouseButtons: [],
  mouseBattery: null,
  headsetBattery: null,
  bloodyStatus: null,
  audioDevices: [],
  peripherals: [],
  peripheralsLoaded: false,
  nativeRgbDevices: [],
  nativeRgbLoaded: false,
  nativeRgbSelections: new Map(),
  preferredHeadsetId: "",
  hotkeyStatus: [],
  hotkeyBindings: {
    brightness_up: "Ctrl+Alt+Up",
    brightness_down: "Ctrl+Alt+Down",
    toggle_backlight: "Ctrl+Alt+L",
    toggle_overlay: "Ctrl+Alt+B",
    toggle_mic_mute: "Ctrl+Alt+M",
    cycle_audio_output: "Ctrl+Alt+A",
  },
  recordingHotkeyAction: null,
  batteryChargeLimit: null,
  micMuted: false,
  appAudioSessions: [],
  monitors: [],
  monitorsLoaded: false,
  inputTesterEnabled: false,
  inputTesterLast: null,
  gameMode: { power_plan: "balanced", sticky_keys_hotkey: false, filter_keys_hotkey: false },
  gameProfiles: [],
  runningApps: [],
  activeGameProfile: { active: false, rule_id: null, rule_name: null, exe_name: null },
  config: null,
  updateAvailable: false,
  latestVersion: "",
  latestReleaseUrl: "https://github.com/FafuckTuf/DeviceHUB/releases",
  latestDownloadUrl: null,
  openrgb: { host: "127.0.0.1", port: 6742, connected: false, devices: [] },
  gamepad: {
    devices: [],
    config: { ...DEFAULT_GAMEPAD_CONFIG },
    vigem_installed: false,
    emulation_active: false,
    emulation_target: "off",
    emulation_error: null,
    streamEnabled: false,
    loadedOnce: false,
    lastState: {
      connected: false,
      device: null,
      raw: { axes: { lx: 0, ly: 0, rx: 0, ry: 0, lt: 0, rt: 0 }, buttons: {} },
      processed: { axes: { lx: 0, ly: 0, rx: 0, ry: 0, lt: 0, rt: 0 }, buttons: {} },
      gyro: { available: false, pitch: 0, yaw: 0, roll: 0, accel_x: 0, accel_y: 0, accel_z: 0 },
      touchpad: {
        available: false,
        clicked: false,
        finger1: { active: false, x: 0, y: 0 },
        finger2: { active: false, x: 0, y: 0 },
      },
    },
    circActive: false,
    circSectorsL: new Float32Array(GAMEPAD_CIRC_SECTORS),
    circSectorsR: new Float32Array(GAMEPAD_CIRC_SECTORS),
    circVisitedL: new Uint8Array(GAMEPAD_CIRC_SECTORS),
    circVisitedR: new Uint8Array(GAMEPAD_CIRC_SECTORS),
    skin: "xbox",
    svgBtnMap: new Map(),
    lastPressedSig: "",
  },
};

const $ = (id) => document.getElementById(id);

function showToast(msg) {
  const el = $("toast");
  if (!el) return;
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(showToast._t);
  showToast._t = setTimeout(() => el.classList.add("hidden"), 2600);
}

function rgbToHex({ r, g, b }) {
  return (
    "#" +
    [r, g, b]
      .map((v) => Math.max(0, Math.min(255, v)).toString(16).padStart(2, "0"))
      .join("")
      .toUpperCase()
  );
}

function hexToRgb(hex) {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length !== 6) return null;
  const num = parseInt(clean, 16);
  if (Number.isNaN(num)) return null;
  return { r: (num >> 16) & 255, g: (num >> 8) & 255, b: num & 255 };
}

function hsvToRgb(h, s, v) {
  const c = v * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = v - c;
  let r = 0,
    g = 0,
    b = 0;
  if (h < 60) [r, g, b] = [c, x, 0];
  else if (h < 120) [r, g, b] = [x, c, 0];
  else if (h < 180) [r, g, b] = [0, c, x];
  else if (h < 240) [r, g, b] = [0, x, c];
  else if (h < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  return {
    r: Math.round((r + m) * 255),
    g: Math.round((g + m) * 255),
    b: Math.round((b + m) * 255),
  };
}

function rgbToHsv({ r, g, b }) {
  const rn = r / 255,
    gn = g / 255,
    bn = b / 255;
  const max = Math.max(rn, gn, bn),
    min = Math.min(rn, gn, bn);
  const d = max - min;
  let h = 0;
  if (d !== 0) {
    if (max === rn) h = 60 * (((gn - bn) / d) % 6);
    else if (max === gn) h = 60 * ((bn - rn) / d + 2);
    else h = 60 * ((rn - gn) / d + 4);
  }
  if (h < 0) h += 360;
  const s = max === 0 ? 0 : d / max;
  return { h, s, v: max };
}

function activeColor() {
  return state.activeSlot === 2 ? state.kb.color2 : state.kb.color;
}

function setActiveColor(rgb) {
  if (state.activeSlot === 2) state.kb.color2 = rgb;
  else state.kb.color = rgb;
}

function getMouseProfile() {
  return state.mouse?.lighting?.profile ?? state.mouse?.dpi?.profile ?? 1;
}

// --- Render SVG Keyboard Keys (batched via DocumentFragment) ---
function buildKeyboardSvg() {
  const g = $("kbKeysGroup");
  const frag = document.createDocumentFragment();
  const rows = [
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
    [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1],
    [1.5, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1.5, 1, 1, 1],
    [1.75, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2.25, 1, 1, 1],
    [2.25, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2.75, 1, 1, 1],
    [1.25, 1.1, 1.1, 1.15, 5.4, 1.1, 1.1, 1, 1, 1, 1.8, 1],
  ];
  const wasdCoords = new Set(["2-2", "3-1", "3-2", "3-3"]);
  const startX = 24;
  let y = 24;
  const unit = 32.8;
  const gap = 3;
  const h = 24;

  rows.forEach((row, rIdx) => {
    let x = startX;
    row.forEach((wMult, cIdx) => {
      const w = wMult * unit - gap;
      const isWasd = wasdCoords.has(`${rIdx}-${cIdx}`);
      const rect = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      rect.setAttribute("x", x.toFixed(1));
      rect.setAttribute("y", y.toFixed(1));
      rect.setAttribute("width", w.toFixed(1));
      rect.setAttribute("height", h);
      rect.setAttribute("rx", "4");
      rect.setAttribute("fill", isWasd ? "#232836" : "#151821");
      rect.setAttribute("stroke", "url(#kbLedGrad)");
      rect.setAttribute("stroke-width", isWasd ? "1.8" : "1.1");
      rect.setAttribute("stroke-opacity", isWasd ? "0.95" : "0.65");
      frag.appendChild(rect);
      x += w + gap;
    });
    y += h + 4;
  });
  g.replaceChildren(frag);
}

// --- Circular HSV Color Wheel (cached rect avoids layout thrash during drag) ---
function drawColorWheel() {
  const canvas = $("colorWheel");
  const ctx = canvas.getContext("2d");
  const size = canvas.width;
  const rad = size / 2;
  const img = ctx.createImageData(size, size);

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x - rad;
      const dy = y - rad;
      const dist = Math.sqrt(dx * dx + dy * dy);
      if (dist <= rad) {
        let angle = (Math.atan2(dy, dx) * 180) / Math.PI;
        if (angle < 0) angle += 360;
        const sat = Math.min(1, dist / rad);
        const { r, g, b } = hsvToRgb(angle, sat, 1);
        const idx = (y * size + x) * 4;
        img.data[idx] = r;
        img.data[idx + 1] = g;
        img.data[idx + 2] = b;
        img.data[idx + 3] = 255;
      }
    }
  }
  ctx.putImageData(img, 0, 0);
}

function updateWheelCursor(rgb) {
  const { h, s } = rgbToHsv(rgb);
  const rad = 93;
  const angle = (h * Math.PI) / 180;
  const dist = s * rad;
  const x = rad + Math.cos(angle) * dist;
  const y = rad + Math.sin(angle) * dist;
  const cursor = $("wheelCursor");
  cursor.style.left = `${x}px`;
  cursor.style.top = `${y}px`;
  cursor.style.background = rgbToHex(rgb);
}

let wheelPointerId = null;
let wheelRectCache = null;
let wheelThrottleTimer = null;
let wheelLastSentAt = 0;
let wheelPendingApply = false;

function scheduleLiveWheelApply(immediate = false) {
  if (immediate) {
    if (wheelThrottleTimer !== null) {
      clearTimeout(wheelThrottleTimer);
      wheelThrottleTimer = null;
    }
    wheelPendingApply = false;
    wheelLastSentAt = Date.now();
    applyKeyboardRgb(false);
    return;
  }

  const now = Date.now();
  const elapsed = now - wheelLastSentAt;
  if (elapsed >= WHEEL_APPLY_THROTTLE_MS && wheelThrottleTimer === null) {
    wheelLastSentAt = now;
    wheelPendingApply = false;
    applyKeyboardRgb(false);
    return;
  }

  wheelPendingApply = true;
  if (wheelThrottleTimer === null) {
    wheelThrottleTimer = setTimeout(() => {
      wheelThrottleTimer = null;
      if (wheelPendingApply) {
        wheelPendingApply = false;
        wheelLastSentAt = Date.now();
        applyKeyboardRgb(false);
      }
    }, Math.max(10, WHEEL_APPLY_THROTTLE_MS - elapsed));
  }
}

function pickFromWheel(evt) {
  const canvas = $("colorWheel");
  const rect = wheelRectCache || canvas.getBoundingClientRect();
  const rad = rect.width / 2;
  const dx = evt.clientX - rect.left - rad;
  const dy = evt.clientY - rect.top - rad;
  const dist = Math.min(rad, Math.sqrt(dx * dx + dy * dy));
  let angle = (Math.atan2(dy, dx) * 180) / Math.PI;
  if (angle < 0) angle += 360;
  const rgb = hsvToRgb(angle, dist / rad, 1);
  setActiveColor(rgb);
  updateAccentUI();
  scheduleLiveWheelApply(false);
}

function finishWheelDrag(evt) {
  if (wheelPointerId === null || evt.pointerId !== wheelPointerId) return;
  const canvas = $("colorWheel");
  if (canvas.hasPointerCapture && canvas.hasPointerCapture(evt.pointerId)) {
    try {
      canvas.releasePointerCapture(evt.pointerId);
    } catch (_) {}
  }
  wheelPointerId = null;
  wheelRectCache = null;
  scheduleLiveWheelApply(true);
}

const wheelCanvas = $("colorWheel");
wheelCanvas.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 && e.pointerType === "mouse") return;
  wheelPointerId = e.pointerId;
  wheelRectCache = wheelCanvas.getBoundingClientRect();
  if (wheelCanvas.setPointerCapture) {
    try {
      wheelCanvas.setPointerCapture(e.pointerId);
    } catch (_) {}
  }
  pickFromWheel(e);
});
wheelCanvas.addEventListener("pointermove", (e) => {
  if (wheelPointerId === null || e.pointerId !== wheelPointerId) return;
  pickFromWheel(e);
});
wheelCanvas.addEventListener("pointerup", finishWheelDrag);
wheelCanvas.addEventListener("pointercancel", finishWheelDrag);

// --- UI Sync ---
function updateAccentUI() {
  const c1 = rgbToHex(state.kb.color);
  const c2 = rgbToHex(state.kb.color2);
  const cur = activeColor();
  const curHex = rgbToHex(cur);

  $("swatch1").style.background = c1;
  $("swatch2").style.background = c2;
  $("inR").value = cur.r;
  $("inG").value = cur.g;
  $("inB").value = cur.b;
  $("kbHexInput").value = curHex;
  updateWheelCursor(cur);

  const isDual =
    state.kb.effect === "dual-fade" ||
    state.kb.effect === "dual-pulse" ||
    state.kb.effect === "audio-reactive";
  const pct = Math.max(0, Math.min(100, Number(state.kb.brightness) || 0));
  const off = pct === 0;
  const norm = pct / 100;

  $("gradStop1").setAttribute("stop-color", off ? "#222" : c1);
  $("gradStop2").setAttribute("stop-color", off ? "#222" : isDual ? c2 : c1);
  $("kbLedPlate").setAttribute("opacity", off ? "0.02" : (0.06 + norm * 0.28).toFixed(2));
  $("kbAmbientGlow").style.background = isDual
    ? `linear-gradient(90deg, ${c1}, ${c2})`
    : c1;
  $("kbAmbientGlow").style.opacity = off ? "0" : (0.05 + norm * 0.28).toFixed(2);

  const mbStop1 = $("mbGradStop1");
  const mbStop2 = $("mbGradStop2");
  const mbVStop1 = $("mbGradVertStop1");
  const mbVStop2 = $("mbGradVertStop2");
  const mbGlowGroup = $("mbLedGlowGroup");
  const mbAmbient = $("mbAmbientGlow");
  const mbC1 = off ? "#222" : c1;
  const mbC2 = off ? "#222" : isDual ? c2 : c1;
  if (mbStop1) mbStop1.setAttribute("stop-color", mbC1);
  if (mbStop2) mbStop2.setAttribute("stop-color", mbC2);
  if (mbVStop1) mbVStop1.setAttribute("stop-color", mbC1);
  if (mbVStop2) mbVStop2.setAttribute("stop-color", mbC2);
  if (mbGlowGroup) mbGlowGroup.setAttribute("opacity", off ? "0.08" : (0.28 + norm * 0.72).toFixed(2));
  if (mbAmbient) {
    mbAmbient.style.background = isDual
      ? `linear-gradient(90deg, ${c1}, ${c2})`
      : c1;
    mbAmbient.style.opacity = off ? "0" : (0.05 + norm * 0.28).toFixed(2);
  }

  $("lblKbBright").textContent = `${pct}%`;
  $("kbBrightnessSlider").value = pct;
  document.querySelectorAll("#kbBrightQuick button").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.val) === pct);
  });
  $("kbPreviewMode").textContent = off
    ? t("preview_off")
    : `${state.kb.effect.toUpperCase()} · ${state.kb.speed.toUpperCase()} · ${pct}%`;
}

function setActiveInGroup(groupId, val) {
  document.querySelectorAll(`#${groupId} button`).forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.val === String(val));
  });
}

// --- Accessible Tab Navigation (tablist + ArrowLeft/ArrowRight/Home/End + Escape) ---
const tabStrip = document.querySelector(".device-strip");
const hubSubbar = $("hubSubbar");

function isGamepadConnected() {
  return Boolean(
    state.presence.gamepad_connected ||
    (state.gamepad.devices && state.gamepad.devices.length > 0) ||
    state.gamepad.lastState?.connected
  );
}

function updateHubTileSubLabel() {
  const subEl = $("lblHubTileSub");
  if (!subEl) return;
  const gpOn = isGamepadConnected();
  const count = state.peripheralsLoaded ? state.peripherals.length : 0;
  if (count > 0 && gpOn) {
    subEl.textContent = t("hub_tile_sub_devices_gp", { count });
  } else if (count > 0) {
    subEl.textContent = t("hub_tile_sub_devices", { count });
  } else if (gpOn) {
    subEl.textContent = t("hub_tile_sub_gp");
  } else {
    subEl.textContent = t("hub_tile_sub_default");
  }
}

function setActiveHubSub(sub, options = {}) {
  let nextSub = sub;
  const validSubs = new Set(["devices", "monitors", "tester", "games", "openrgb", "gamepad"]);
  if (!validSubs.has(nextSub)) {
    nextSub = "devices";
  }
  if (nextSub === "gamepad" && !isGamepadConnected()) {
    nextSub = "devices";
  }
  state.activeHubSub = nextSub;

  const panelMap = {
    devices: "panel-devices",
    monitors: "panel-monitors",
    tester: "panel-tester",
    games: "panel-games",
    openrgb: "tab-openrgb",
    gamepad: "tab-gamepad",
  };
  let activeBtn = null;
  document.querySelectorAll("#hubSubbar .hub-sub-btn").forEach((btn) => {
    const isTarget = btn.dataset.hubSub === nextSub;
    btn.classList.toggle("active", isTarget);
    btn.setAttribute("aria-selected", isTarget ? "true" : "false");
    btn.setAttribute("tabindex", isTarget ? "0" : "-1");
    if (isTarget) activeBtn = btn;
  });

  Object.entries(panelMap).forEach(([key, panelId]) => {
    const el = $(panelId);
    if (el) el.classList.toggle("active", key === nextSub);
  });

  if (options.focusSub && activeBtn && !activeBtn.classList.contains("hidden")) {
    activeBtn.focus();
  }

  syncGamepadStream();
  syncInputTesterStream();

  if (options.skipLoad) return;
  if (nextSub === "devices") {
    loadDevicesTab();
  } else if (nextSub === "monitors") {
    loadMonitors();
  } else if (nextSub === "games") {
    Promise.allSettled([loadGameModeStatus(), loadRunningApps(), loadActiveGameProfile(), loadAudioDevices()]);
  } else if (nextSub === "gamepad") {
    loadGamepadStatus();
  }
}

function syncGamepadVisibility() {
  const connected = isGamepadConnected();
  const gpBtn = $("hubSubBtnGamepad");
  if (gpBtn) {
    gpBtn.classList.toggle("hidden", !connected);
  }
  updateHubTileSubLabel();
  if (!connected && state.activeTab === "hub" && state.activeHubSub === "gamepad") {
    setActiveHubSub("devices");
  }
}

function setActiveTab(target, options = {}) {
  if (!target) return;
  let requestedHubSub = options.hubSub || null;
  if (["devices", "monitors", "tester", "games", "openrgb", "gamepad"].includes(target)) {
    requestedHubSub = target;
    target = "hub";
  }

  const btn = document.querySelector(`.dev-tile[data-tab="${target}"]`);
  const panel = $(`tab-${target}`) || $(`panel-${target}`);
  if (!btn || !panel) return;

  if (target !== "settings") {
    state.lastNonSettingsTab = target;
  }
  state.activeTab = target;

  document.querySelectorAll(".dev-tile").forEach((b) => {
    const isTarget = b === btn;
    b.classList.toggle("active", isTarget);
    if (b.getAttribute("role") === "tab") {
      b.setAttribute("aria-selected", isTarget ? "true" : "false");
      b.setAttribute("tabindex", isTarget ? "0" : "-1");
    }
  });

  const settingsBtn = $("btnTabSettings");
  if (settingsBtn) {
    settingsBtn.setAttribute("aria-expanded", target === "settings" ? "true" : "false");
  }

  document.querySelectorAll(".tab-panel").forEach((p) => {
    p.classList.toggle("active", p === panel);
  });

  if (options.focusTab) {
    btn.focus();
  }

  if (target === "hub") {
    setActiveHubSub(requestedHubSub || state.activeHubSub, { skipLoad: options.skipLoad });
    return;
  }

  syncGamepadStream();
  syncInputTesterStream();

  if (options.skipLoad) return;

  // Parallelize independent tab loads to avoid waterfalls
  if (target === "motospeed") {
    loadMotospeedStatus();
  } else if (target === "mouse") {
    const tasks = [];
    if (!state.winMouseLoadedOnce) tasks.push(loadWindowsMouseSettings());
    if (state.presence.mouse_connected && !state.mouseLoadedOnce) {
      tasks.push(loadAttackSharkStatus(false));
    }
    if (tasks.length) Promise.allSettled(tasks);
  } else if (target === "bloody") {
    loadBloodyStatus();
  } else if (target === "audio") {
    Promise.allSettled([
      loadAudioDevices(),
      loadAppAudioSessions(),
      refreshMicMuteStatus(),
      refreshHeadsetBatterySilent(),
    ]);
  } else if (target === "settings") {
    loadAudioDevices();
  }
}

document.querySelectorAll(".dev-tile").forEach((btn) => {
  btn.addEventListener("click", () => {
    setActiveTab(btn.dataset.tab);
  });
});

document.querySelectorAll("#hubSubbar .hub-sub-btn").forEach((btn) => {
  btn.addEventListener("click", () => {
    setActiveHubSub(btn.dataset.hubSub);
  });
});

if (hubSubbar) {
  hubSubbar.addEventListener("keydown", (e) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
    const tabs = Array.from(hubSubbar.querySelectorAll('[role="tab"]')).filter(
      (el) => !el.classList.contains("hidden")
    );
    if (!tabs.length) return;
    const currentIndex = tabs.indexOf(document.activeElement);
    const activeIndex = currentIndex >= 0 ? currentIndex : tabs.findIndex((el) => el.classList.contains("active"));
    let nextIndex = activeIndex >= 0 ? activeIndex : 0;

    if (e.key === "ArrowRight") nextIndex = (nextIndex + 1) % tabs.length;
    else if (e.key === "ArrowLeft") nextIndex = (nextIndex - 1 + tabs.length) % tabs.length;
    else if (e.key === "Home") nextIndex = 0;
    else if (e.key === "End") nextIndex = tabs.length - 1;

    e.preventDefault();
    setActiveHubSub(tabs[nextIndex].dataset.hubSub, { focusSub: true });
  });
}

document.querySelectorAll("#stageViewToggle .stage-view-btn").forEach((btn) => {
  btn.addEventListener("click", () => {
    const view = btn.dataset.view === "keyboard" ? "keyboard" : "motherboard";
    state.mainVisualMode = view;
    state.mainVisualUserOverride = true;
    renderMainStageVisual();
  });
});

if (tabStrip) {
  tabStrip.addEventListener("keydown", (e) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
    const tabs = Array.from(tabStrip.querySelectorAll('[role="tab"]')).filter(
      (el) => !el.classList.contains("hidden")
    );
    if (!tabs.length) return;
    const currentIndex = tabs.indexOf(document.activeElement);
    const activeIndex = currentIndex >= 0 ? currentIndex : tabs.findIndex((el) => el.classList.contains("active"));
    let nextIndex = activeIndex >= 0 ? activeIndex : 0;

    if (e.key === "ArrowRight") nextIndex = (nextIndex + 1) % tabs.length;
    else if (e.key === "ArrowLeft") nextIndex = (nextIndex - 1 + tabs.length) % tabs.length;
    else if (e.key === "Home") nextIndex = 0;
    else if (e.key === "End") nextIndex = tabs.length - 1;

    e.preventDefault();
    setActiveTab(tabs[nextIndex].dataset.tab, { focusTab: true });
  });
}

// Escape cancels hotkey recording or closes Settings view and restores focus cleanly
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && state.recordingHotkeyAction) {
    e.preventDefault();
    e.stopPropagation();
    state.recordingHotkeyAction = null;
    renderHotkeyStatus(state.hotkeyStatus);
    return;
  }
  if (e.key === "Escape" && state.activeTab === "settings") {
    e.preventDefault();
    const restoreTab = state.lastNonSettingsTab || "keyboard";
    setActiveTab(restoreTab, { skipLoad: true });
    const settingsBtn = $("btnTabSettings");
    if (settingsBtn) settingsBtn.focus();
  }
});

// --- Color Slot 1 / 2 ---
[$("slotColor1"), $("slotColor2")].forEach((btn) => {
  btn.addEventListener("click", () => {
    state.activeSlot = Number(btn.dataset.slot);
    $("slotColor1").classList.toggle("active", state.activeSlot === 1);
    $("slotColor2").classList.toggle("active", state.activeSlot === 2);
    updateAccentUI();
  });
});

// --- Keyboard Commands ---
async function applyKeyboardRgb(notify = false) {
  updateAccentUI();
  try {
    await invoke("set_tuf_rgb", {
      color: state.kb.color,
      color2: state.kb.color2,
      effect: state.kb.effect,
      speed: state.kb.speed,
    });
    if (notify) showToast(t("toast_color_applied"));
  } catch (err) {
    showToast(t("toast_tuf_error", { err }));
  }
}

$("btnApplyKbColor").addEventListener("click", () => {
  const rgb = hexToRgb($("kbHexInput").value);
  if (!rgb) return showToast(t("toast_invalid_hex"));
  setActiveColor(rgb);
  applyKeyboardRgb(true);
});

["inR", "inG", "inB"].forEach((id) => {
  $(id).addEventListener("change", () => {
    const rgb = {
      r: Math.max(0, Math.min(255, Number($("inR").value) || 0)),
      g: Math.max(0, Math.min(255, Number($("inG").value) || 0)),
      b: Math.max(0, Math.min(255, Number($("inB").value) || 0)),
    };
    setActiveColor(rgb);
    applyKeyboardRgb(false);
  });
});

document.querySelectorAll("#quickSwatches .swatch").forEach((btn) => {
  btn.addEventListener("click", () => {
    const rgb = hexToRgb(btn.dataset.hex);
    if (rgb) {
      setActiveColor(rgb);
      applyKeyboardRgb(false);
    }
  });
});

function restoreBrightnessLevel() {
  return Math.max(10, Math.min(100, Number(state.lastNonzeroBrightness) || 100));
}

let brightDebounce = null;
function applyBrightnessSmooth(level) {
  const clamped = Math.max(0, Math.min(100, Number(level) || 0));
  state.kb.brightness = clamped;
  if (clamped > 0) state.lastNonzeroBrightness = clamped;
  setActiveInGroup("kbEffectGroup", clamped === 0 ? "off" : state.kb.effect);
  updateAccentUI();
  clearTimeout(brightDebounce);
  brightDebounce = setTimeout(async () => {
    try {
      const applied = await invoke("set_tuf_brightness", { level: clamped });
      if (typeof applied === "number") {
        state.kb.brightness = applied;
        if (applied > 0) state.lastNonzeroBrightness = applied;
        updateAccentUI();
      }
    } catch (err) {
      showToast(t("toast_brightness_error", { err }));
    }
  }, 35);
}

$("kbBrightnessSlider").addEventListener("input", (e) => {
  applyBrightnessSmooth(Number(e.target.value));
});

document.querySelectorAll("#kbBrightQuick button").forEach((btn) => {
  btn.addEventListener("click", () => {
    const val = Number(btn.dataset.val);
    if (val === 0 && state.kb.brightness === 0) {
      applyBrightnessSmooth(restoreBrightnessLevel());
    } else {
      applyBrightnessSmooth(val);
    }
  });
});

document.querySelectorAll("#kbEffectGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const val = btn.dataset.val;
    if (val === "off") {
      if (state.kb.brightness === 0) {
        const restored = restoreBrightnessLevel();
        setActiveInGroup("kbEffectGroup", state.kb.effect);
        applyBrightnessSmooth(restored);
      } else {
        setActiveInGroup("kbEffectGroup", "off");
        applyBrightnessSmooth(0);
      }
      return;
    }
    setActiveInGroup("kbEffectGroup", val);
    if (state.kb.brightness === 0) {
      const restored = restoreBrightnessLevel();
      state.kb.brightness = restored;
      await invoke("set_tuf_brightness", { level: restored }).catch(() => {});
    }
    state.kb.effect = val;
    applyKeyboardRgb(false);
  });
});

document.querySelectorAll("#kbSpeedGroup button").forEach((btn) => {
  btn.addEventListener("click", () => {
    state.kb.speed = btn.dataset.val;
    setActiveInGroup("kbSpeedGroup", state.kb.speed);
    applyKeyboardRgb(false);
  });
});

// --- Profiles P1 / P2 / P3 ---
document.querySelectorAll("#profilePills .prof-btn").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const idx = Number(btn.dataset.profile);
    try {
      const kb = await invoke("select_profile", { index: idx });
      state.activeProfile = idx;
      state.kb = kb;
      if (kb.brightness > 0) state.lastNonzeroBrightness = kb.brightness;
      document.querySelectorAll("#profilePills .prof-btn").forEach((b) => {
        b.classList.toggle("active", Number(b.dataset.profile) === idx);
      });
      setActiveInGroup("kbEffectGroup", kb.brightness === 0 ? "off" : kb.effect);
      setActiveInGroup("kbSpeedGroup", kb.speed);
      updateAccentUI();
      showToast(t("toast_profile_activated", { num: idx + 1 }));
    } catch (err) {
      showToast(t("toast_profile_error", { err }));
    }
  });
});

["pwrAwake", "pwrBoot", "pwrSleep", "pwrShutdown"].forEach((id) => {
  $(id).addEventListener("change", async () => {
    state.kb.power = {
      awake: $("pwrAwake").checked,
      boot: $("pwrBoot").checked,
      sleep: $("pwrSleep").checked,
      shutdown: $("pwrShutdown").checked,
    };
    try {
      await invoke("set_tuf_power_flags", { flags: state.kb.power });
      showToast(t("toast_power_updated"));
    } catch (err) {
      showToast(t("toast_error", { err }));
    }
  });
});

// --- Presets (DocumentFragment + accessible non-nested <button> elements) ---
function renderPresets() {
  const list = $("presetList");
  const frag = document.createDocumentFragment();
  state.presets.forEach((p) => {
    const hex1 = rgbToHex(p.color);
    const hex2 = rgbToHex(p.color2 || p.color);
    const isDual =
      p.effect === "dual-fade" ||
      p.effect === "dual-pulse" ||
      p.effect === "audio-reactive";
    const bg = isDual ? `linear-gradient(135deg, ${hex1}, ${hex2})` : hex1;

    const wrap = document.createElement("div");
    wrap.className = "preset-chip-wrap";

    const selectBtn = document.createElement("button");
    selectBtn.type = "button";
    selectBtn.className = "preset-chip-btn";
    const dot = document.createElement("span");
    dot.className = "preset-dot";
    dot.style.background = bg;
    dot.setAttribute("aria-hidden", "true");
    const label = document.createElement("span");
    label.textContent = p.name;
    selectBtn.append(dot, label);

    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "preset-del-btn";
    delBtn.title = t("preset_delete");
    delBtn.setAttribute("aria-label", t("preset_delete_aria", { name: p.name }));
    delBtn.textContent = "×";

    selectBtn.addEventListener("click", async () => {
      state.kb.color = p.color;
      state.kb.color2 = p.color2 || p.color;
      state.kb.effect = p.effect;
      if (state.kb.brightness === 0) {
        const restored = restoreBrightnessLevel();
        state.kb.brightness = restored;
        await invoke("set_tuf_brightness", { level: restored }).catch(() => {});
      }
      setActiveInGroup("kbEffectGroup", p.effect);
      applyKeyboardRgb(false);
      showToast(t("toast_preset_activated", { name: p.name }));
    });

    delBtn.addEventListener("click", async () => {
      try {
        state.presets = await invoke("delete_preset", { name: p.name });
        renderPresets();
      } catch (err) {
        showToast(t("toast_error", { err }));
      }
    });

    wrap.append(selectBtn, delBtn);
    frag.appendChild(wrap);
  });
  list.replaceChildren(frag);
}

$("btnSavePreset").addEventListener("click", async () => {
  const name = $("presetNameInput").value.trim();
  if (!name) return showToast(t("toast_preset_name_required"));
  try {
    state.presets = await invoke("save_preset", {
      preset: {
        name,
        color: state.kb.color,
        color2: state.kb.color2,
        effect: state.kb.effect,
      },
    });
    $("presetNameInput").value = "";
    renderPresets();
    showToast(t("toast_preset_saved", { name }));
  } catch (err) {
    showToast(t("toast_error", { err }));
  }
});

// --- Universal Windows Mouse Settings (Works for ANY mouse brand!) ---
function updateWinMouseLabels() {
  const speedEl = $("winMousePointerSpeed");
  const scrollEl = $("winMouseScrollLines");
  const dblEl = $("winMouseDblClick");
  const accelEl = $("winMouseDisableAccel");
  const badgeEl = $("badgeWinMouseAccel");
  if (!speedEl || !scrollEl || !dblEl || !accelEl || !badgeEl) return;

  $("lblWinMousePointerSpeed").textContent = t("win_mouse_pointer_val", { val: speedEl.value });
  $("lblWinMouseScrollLines").textContent = t("win_mouse_scroll_val", { val: scrollEl.value });
  $("lblWinMouseDblClick").textContent = t("win_mouse_dblclick_val", { val: dblEl.value });

  const accelDisabled = Boolean(accelEl.checked);
  badgeEl.textContent = accelDisabled
    ? t("win_mouse_accel_off_badge")
    : t("win_mouse_accel_on_badge");
  badgeEl.classList.toggle("is-accel-on", !accelDisabled);
}

function renderWindowsMouseUI(wm) {
  if (!wm) return;
  state.winMouse = wm;
  state.winMouseLoadedOnce = true;

  const detectedName = wm.detected_mouse_name || t("win_mouse_detected_default");
  const vidPid = wm.detected_mouse_vid_pid || t("win_mouse_badge_universal");

  $("lblWinMouseCardName").textContent = detectedName;
  $("lblWinMouseCardName").title = detectedName;
  $("lblWinMouseCardVidPid").textContent = vidPid;
  $("lblWinMouseHeaderName").textContent = detectedName;
  $("lblWinMouseHeaderVidPid").textContent = vidPid;

  const speed = Math.max(1, Math.min(20, Number(wm.pointer_speed) || 10));
  const scroll = Math.max(1, Math.min(20, Number(wm.wheel_scroll_lines) || 3));
  const dbl = Math.max(200, Math.min(900, Number(wm.double_click_ms) || 500));

  $("winMousePointerSpeed").value = String(speed);
  $("winMouseScrollLines").value = String(scroll);
  $("winMouseDblClick").value = String(dbl);
  // Checked = Acceleration Disabled (enhance_pointer_precision === false)
  $("winMouseDisableAccel").checked = !Boolean(wm.enhance_pointer_precision);

  updateWinMouseLabels();
  syncMouseTileUI();
}

async function loadWindowsMouseSettings() {
  try {
    const wm = await invoke("get_windows_mouse_settings");
    renderWindowsMouseUI(wm);
  } catch (_) {
    // Non-fatal on environments without Windows pointer settings API
  }
}

["winMousePointerSpeed", "winMouseScrollLines", "winMouseDblClick"].forEach((id) => {
  $(id).addEventListener("input", updateWinMouseLabels);
});
$("winMouseDisableAccel").addEventListener("change", updateWinMouseLabels);

$("btnWinMouseApply").addEventListener("click", async () => {
  const btn = $("btnWinMouseApply");
  const pointerSpeed = Math.max(1, Math.min(20, Number($("winMousePointerSpeed").value) || 10));
  const enhancePointerPrecision = !Boolean($("winMouseDisableAccel").checked);
  const wheelScrollLines = Math.max(1, Math.min(20, Number($("winMouseScrollLines").value) || 3));
  const doubleClickMs = Math.max(200, Math.min(900, Number($("winMouseDblClick").value) || 500));

  btn.disabled = true;
  try {
    const applied = await invoke("apply_windows_mouse_settings", {
      pointerSpeed,
      enhancePointerPrecision,
      wheelScrollLines,
      doubleClickMs,
    });
    renderWindowsMouseUI(applied);
    showToast(t("win_mouse_applied_toast"));
  } catch (err) {
    showToast(t("win_mouse_error_toast", { err }));
  } finally {
    btn.disabled = false;
  }
});

// --- Mouse Tile Sync (Always available for ANY mouse brand) ---
function syncMouseTileUI() {
  const tile = $("tileMouse");
  const nameEl = $("lblMouseTileName");
  const subEl = $("lblMouseTileSub");
  const dot = $("dotMouse");
  const asConnected = Boolean(state.presence.mouse_connected);

  if (tile) tile.classList.remove("hidden");

  $("mouseHeaderAttackShark").classList.toggle("hidden", !asConnected);
  $("mouseHeaderUniversal").classList.toggle("hidden", asConnected);
  document.querySelectorAll("#tab-mouse .as-only").forEach((el) => {
    el.classList.toggle("hidden", !asConnected);
  });

  if (asConnected) {
    nameEl.textContent = "Attack Shark";
    nameEl.title = "Attack Shark X11";
    dot.classList.add("online");
    dot.classList.remove("native");
    if (state.mouseBattery?.percent !== null && state.mouseBattery?.percent !== undefined) {
      const chg = state.mouseBattery.state === "charging" ? " ⚡" : "";
      subEl.textContent = `🔋 ${state.mouseBattery.percent}%${chg}`;
    } else {
      subEl.textContent = t("mouse_tile_sub_usb");
    }
  } else {
    const detected = state.winMouse?.detected_mouse_name || t("mouse_tile_default");
    nameEl.textContent = detected;
    nameEl.title = detected;
    subEl.textContent = t("mouse_tile_sub_win");
    dot.classList.remove("online");
    dot.classList.add("native");
  }
}

// --- Mouse (Attack Shark X11) ---
function updateMouseSliderLabels() {
  $("lblMouseBright").textContent = `${$("mouseBright").value}/8`;
  $("lblMouseSpeed").textContent = `${$("mouseSpeed").value}/5`;
  $("lblMouseDebounce").textContent = `${$("mouseDebounce").value} ${t("mouse_ms")}`;
  $("lblMouseSleep").textContent = `${Number($("mouseSleep").value).toFixed(1)} ${t("mouse_min")}`;
}

function renderDpiStages(dpiConfig) {
  const grid = $("dpiStagesGrid");
  const frag = document.createDocumentFragment();
  (dpiConfig.stages || []).forEach((st, idx) => {
    const card = document.createElement("div");
    card.className = "dpi-card";

    const head = document.createElement("div");
    head.className = "dpi-card-head";

    const label = document.createElement("label");
    const chk = document.createElement("input");
    chk.type = "checkbox";
    chk.checked = Boolean(st.enabled);
    chk.addEventListener("change", (e) => {
      state.mouse.dpi.stages[idx].enabled = e.target.checked;
    });
    label.append(chk, document.createTextNode(` ${t("dpi_stage_label", { stage: st.stage })}`));

    const col = document.createElement("input");
    col.type = "color";
    col.value = rgbToHex(st.color).toLowerCase();
    col.style.width = "26px";
    col.style.height = "22px";
    col.setAttribute("aria-label", t("dpi_stage_color_aria", { stage: st.stage }));
    col.addEventListener("input", (e) => {
      const rgb = hexToRgb(e.target.value);
      if (rgb) state.mouse.dpi.stages[idx].color = rgb;
    });

    head.append(label, col);

    const dpiInput = document.createElement("input");
    dpiInput.type = "number";
    dpiInput.inputMode = "numeric";
    dpiInput.min = "50";
    dpiInput.max = "26000";
    dpiInput.step = "50";
    dpiInput.value = String(st.dpi);
    dpiInput.setAttribute("aria-label", t("dpi_stage_value_aria", { stage: st.stage }));
    dpiInput.addEventListener("change", (e) => {
      const val = Math.max(50, Math.min(26000, Number(e.target.value) || 800));
      state.mouse.dpi.stages[idx].dpi = val;
      e.target.value = String(val);
    });

    card.append(head, dpiInput);
    frag.appendChild(card);
  });
  grid.replaceChildren(frag);
}

function renderMouseUI(m) {
  state.mouse = m;
  $("badgeMouse").textContent = m.connected
    ? t("mouse_connected", { mode: m.connection_mode })
    : t("mouse_disconnected");
  $("badgeMouse").classList.toggle("online", Boolean(m.connected));

  const cacheBadge = $("mouseCacheBadge");
  if (cacheBadge) {
    cacheBadge.classList.toggle("hidden", m.from_cache !== true);
  }

  if (m.battery_percent !== null && m.battery_percent !== undefined) {
    renderMouseBattery({
      connected: m.connected,
      percent: m.battery_percent,
      state: m.battery_state,
    });
  }

  setActiveInGroup("mousePollingGroup", m.polling_rate_hz);
  setActiveInGroup("mouseLodGroup", m.dpi.lift_off_distance);
  $("mouseAngleSnap").checked = Boolean(m.dpi.angle_snap);
  $("mouseMotionSync").checked = Boolean(m.dpi.motion_sync);
  $("mouseRipple").checked = Boolean(m.dpi.ripple_control);

  $("mouseLightMode").value = m.lighting.mode;
  $("mouseLightColor").value = rgbToHex(m.lighting.color).toLowerCase();
  $("mouseBright").value = m.lighting.brightness;
  $("mouseSpeed").value = m.lighting.led_speed;
  $("mouseDebounce").value = m.lighting.debounce_ms;
  $("mouseSleep").value = m.lighting.sleep_minutes;
  updateMouseSliderLabels();

  renderDpiStages(m.dpi);
  syncMouseTileUI();
}

const BUTTON_ACTIONS = [
  ["left-click", "btn_action_left_click"],
  ["right-click", "btn_action_right_click"],
  ["middle-click", "btn_action_middle_click"],
  ["forward", "btn_action_forward"],
  ["backward", "btn_action_backward"],
  ["dpi-cycle", "btn_action_dpi_cycle"],
  ["dpi-plus", "btn_action_dpi_plus"],
  ["dpi-minus", "btn_action_dpi_minus"],
  ["double-click", "btn_action_double_click"],
  ["fire", "btn_action_fire"],
  ["play-pause", "btn_action_play_pause"],
  ["mute", "btn_action_mute"],
  ["volume-up", "btn_action_volume_up"],
  ["volume-down", "btn_action_volume_down"],
  ["polling-rate-cycle", "btn_action_polling_cycle"],
  ["disabled", "btn_action_disabled"],
];

function renderMouseButtons(bindings) {
  state.mouseButtons = bindings;
  const grid = $("mouseButtonsGrid");
  if (!grid) return;
  const frag = document.createDocumentFragment();
  bindings.forEach((b, idx) => {
    const card = document.createElement("div");
    card.className = "dpi-card";

    const head = document.createElement("div");
    head.className = "dpi-card-head";
    const lbl = document.createElement("span");
    lbl.textContent = b.label;
    const slotTag = document.createElement("small");
    slotTag.className = "num-readout";
    slotTag.style.color = "var(--muted)";
    slotTag.textContent = `#${b.slot}`;
    head.append(lbl, slotTag);

    const select = document.createElement("select");
    select.setAttribute("aria-label", b.label);
    BUTTON_ACTIONS.forEach(([val, key]) => {
      const opt = document.createElement("option");
      opt.value = val;
      opt.textContent = t(key);
      if (b.action === val) opt.selected = true;
      select.appendChild(opt);
    });
    select.addEventListener("change", (e) => {
      state.mouseButtons[idx].action = e.target.value;
    });

    card.append(head, select);
    frag.appendChild(card);
  });
  grid.replaceChildren(frag);
}

async function loadAttackSharkStatus(refresh = false) {
  try {
    const profile = getMouseProfile();
    const [statusRes, btnsRes] = await Promise.allSettled([
      invoke("get_mouse_status", { refresh: Boolean(refresh) }),
      invoke("get_mouse_buttons", { profile, refresh: Boolean(refresh) }),
    ]);

    if (statusRes.status === "fulfilled") {
      state.mouseLoadedOnce = true;
      renderMouseUI(statusRes.value);
      const nextProfile = getMouseProfile();
      if (nextProfile !== profile) {
        const refreshedBtns = await invoke("get_mouse_buttons", {
          profile: nextProfile,
          refresh: Boolean(refresh),
        });
        renderMouseButtons(refreshedBtns);
        return;
      }
    } else if (state.presence.mouse_connected) {
      showToast(t("toast_mouse_error", { err: statusRes.reason }));
    }

    if (btnsRes.status === "fulfilled") {
      renderMouseButtons(btnsRes.value);
    }
  } catch (err) {
    showToast(t("toast_mouse_error", { err }));
  }
}

$("btnApplyMouseButtons").addEventListener("click", async () => {
  if (!state.mouseButtons.length) return;
  try {
    await invoke("apply_mouse_buttons", {
      profile: getMouseProfile(),
      bindings: state.mouseButtons,
    });
    showToast(t("toast_mouse_buttons_saved"));
  } catch (err) {
    showToast(t("toast_mouse_buttons_error", { err }));
  }
});

$("btnRefreshMouse").addEventListener("click", () => {
  const tasks = [loadWindowsMouseSettings()];
  if (state.presence.mouse_connected) tasks.push(loadAttackSharkStatus(true));
  Promise.allSettled(tasks);
});

document.querySelectorAll("#mousePollingGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const hz = Number(btn.dataset.val);
    setActiveInGroup("mousePollingGroup", hz);
    try {
      await invoke("apply_mouse_polling", { profile: getMouseProfile(), hz });
      if (state.mouse) state.mouse.polling_rate_hz = hz;
      showToast(t("toast_polling_set", { hz }));
    } catch (err) {
      showToast(t("toast_error", { err }));
    }
  });
});

document.querySelectorAll("#mouseLodGroup button").forEach((btn) => {
  btn.addEventListener("click", () => {
    const lod = Number(btn.dataset.val);
    setActiveInGroup("mouseLodGroup", lod);
    if (state.mouse) state.mouse.dpi.lift_off_distance = lod;
  });
});

["mouseBright", "mouseSpeed", "mouseDebounce", "mouseSleep"].forEach((id) => {
  $(id).addEventListener("input", updateMouseSliderLabels);
});

$("btnApplyMouseLight").addEventListener("click", async () => {
  const modeVal = $("mouseLightMode").value;
  if (modeVal === "battery") {
    try {
      const res = await invoke("sync_all_rgb", {
        color: state.kb.color,
        color2: state.kb.color2,
        effect: "battery-level",
      });
      showToast(res.details.join(" · ") || t("toast_battery_mode_applied"));
    } catch (err) {
      showToast(t("toast_error", { err }));
    }
    return;
  }
  const rgb = hexToRgb($("mouseLightColor").value) || { r: 255, g: 100, b: 0 };
  const nextLighting = {
    profile: state.mouse?.lighting?.profile ?? 1,
    mode: modeVal,
    led_speed: Number($("mouseSpeed").value),
    brightness: Number($("mouseBright").value),
    color: rgb,
    sleep_minutes: Number($("mouseSleep").value),
    deep_sleep_minutes: state.mouse?.lighting?.deep_sleep_minutes ?? 10,
    debounce_ms: Number($("mouseDebounce").value),
  };
  try {
    await invoke("apply_mouse_lighting", { config: nextLighting });
    if (state.mouse) state.mouse.lighting = nextLighting;
    showToast(t("toast_mouse_light_saved"));
  } catch (err) {
    showToast(t("toast_error", { err }));
  }
});

$("btnApplyMouseDpi").addEventListener("click", async () => {
  if (!state.mouse) return;
  const previousValues = state.mouse.dpi.stages.map((s) => s.dpi);
  state.mouse.dpi.angle_snap = $("mouseAngleSnap").checked;
  state.mouse.dpi.motion_sync = $("mouseMotionSync").checked;
  state.mouse.dpi.ripple_control = $("mouseRipple").checked;
  try {
    const applied = await invoke("apply_mouse_dpi", { config: state.mouse.dpi });
    if (applied && Array.isArray(applied.stages)) {
      const quantized = applied.stages.some((s, i) => s.dpi !== previousValues[i]);
      state.mouse.dpi = applied;
      renderDpiStages(applied);
      setActiveInGroup("mouseLodGroup", applied.lift_off_distance);
      showToast(quantized ? t("toast_mouse_dpi_quantized") : t("toast_mouse_dpi_saved"));
    } else {
      showToast(t("toast_mouse_dpi_saved"));
    }
  } catch (err) {
    showToast(t("toast_mouse_dpi_error", { err }));
  }
});

// --- Motospeed / EVision USB HID RGB Keyboard ---
const MOTO_BRIGHTNESS_LABELS = [null, "25%", "50%", "75%", "100%"];

function motoBrightnessText(level) {
  const clamped = Math.max(0, Math.min(4, Math.round(Number(level) || 0)));
  if (clamped === 0) return t("moto_brightness_off");
  return MOTO_BRIGHTNESS_LABELS[clamped] || "100%";
}

function motoUiSpeedToHw(uiSpeed) {
  const clamped = Math.max(0, Math.min(5, Math.round(Number(uiSpeed) || 0)));
  return 5 - clamped;
}

function motoHwSpeedToUi(hwSpeed) {
  const clamped = Math.max(0, Math.min(5, Math.round(Number(hwSpeed) || 0)));
  return 5 - clamped;
}

function motoSpeedText(uiSpeed) {
  const clamped = Math.max(0, Math.min(5, Math.round(Number(uiSpeed) || 0)));
  const step = clamped + 1;
  if (clamped === 0) return t("moto_speed_slowest");
  if (clamped === 5) return t("moto_speed_fastest");
  return t("moto_speed_value", { step });
}

function updateMotospeedLabels() {
  const brightEl = $("motoBrightness");
  const speedEl = $("motoSpeed");
  const colorEl = $("motoColor");
  const randomEl = $("motoRandomColor");
  if (!brightEl || !speedEl || !colorEl || !randomEl) return;

  $("lblMotoBrightness").textContent = motoBrightnessText(brightEl.value);
  $("lblMotoSpeed").textContent = motoSpeedText(speedEl.value);
  $("lblMotoHex").textContent = String(colorEl.value || "#ff6400").toUpperCase();
  const controls = $("motoColorControls");
  if (controls) {
    controls.classList.toggle("is-random", Boolean(randomEl.checked));
  }
}

function renderMotospeedUI(st) {
  if (!st) return;
  state.motospeedStatus = st;
  const connected = Boolean(st.connected);
  const modelName = st.model_name || t("moto_tile_default");

  $("dotMotospeed").classList.toggle("online", connected);
  $("motoModelTitle").textContent = modelName;
  $("lblMotospeedTile").textContent = modelName;
  $("lblMotospeedTile").title = modelName;
  $("motoVidPid").textContent = st.vid_pid || "—";
  $("badgeMotospeed").textContent = connected
    ? t("moto_connected")
    : t("moto_disconnected");
  $("badgeMotospeed").classList.toggle("online", connected);

  const cfg = st.config;
  if (cfg) {
    if (cfg.mode) $("motoMode").value = cfg.mode;
    if (cfg.color) {
      $("motoColor").value = rgbToHex(cfg.color).toLowerCase();
    }
    if (cfg.brightness !== undefined && cfg.brightness !== null) {
      $("motoBrightness").value = String(Math.max(0, Math.min(4, Number(cfg.brightness) || 0)));
    }
    if (cfg.speed !== undefined && cfg.speed !== null) {
      $("motoSpeed").value = String(motoHwSpeedToUi(cfg.speed));
    }
    const dir = Number(cfg.direction) === 1 ? 1 : 0;
    state.motospeedDirection = dir;
    setActiveInGroup("motoDirection", dir);
    $("motoRandomColor").checked = Boolean(cfg.random_color);
  }
  updateMotospeedLabels();
}

async function loadMotospeedStatus() {
  try {
    const st = await invoke("get_motospeed_status");
    renderMotospeedUI(st);
  } catch (err) {
    showToast(t("toast_moto_error", { err }));
  }
}

$("btnMotoRefresh").addEventListener("click", loadMotospeedStatus);
$("motoBrightness").addEventListener("input", updateMotospeedLabels);
$("motoSpeed").addEventListener("input", updateMotospeedLabels);
$("motoColor").addEventListener("input", () => {
  $("motoRandomColor").checked = false;
  updateMotospeedLabels();
});
$("motoRandomColor").addEventListener("change", updateMotospeedLabels);

document.querySelectorAll("#motoSwatches .moto-swatch").forEach((btn) => {
  btn.addEventListener("click", () => {
    const hex = btn.dataset.hex;
    if (!hex) return;
    $("motoColor").value = hex.toLowerCase();
    $("motoRandomColor").checked = false;
    updateMotospeedLabels();
  });
});

document.querySelectorAll("#motoDirection button").forEach((btn) => {
  btn.addEventListener("click", () => {
    const dir = Number(btn.dataset.val) === 1 ? 1 : 0;
    state.motospeedDirection = dir;
    setActiveInGroup("motoDirection", dir);
  });
});

$("btnMotoApply").addEventListener("click", async () => {
  const rgb = hexToRgb($("motoColor").value) || { r: 255, g: 100, b: 0 };
  const mode = $("motoMode").value;
  const brightness = Math.max(0, Math.min(4, Number($("motoBrightness").value) || 0));
  const speed = motoUiSpeedToHw($("motoSpeed").value);
  const direction = state.motospeedDirection === 1 ? 1 : 0;
  const randomColor = Boolean($("motoRandomColor").checked);
  try {
    const applied = await invoke("apply_motospeed_rgb", {
      mode,
      r: rgb.r,
      g: rgb.g,
      b: rgb.b,
      brightness,
      speed,
      direction,
      randomColor,
    });
    if (applied && state.motospeedStatus) {
      state.motospeedStatus.config = applied;
    }
    showToast(t("toast_moto_applied"));
  } catch (err) {
    showToast(t("toast_moto_error", { err }));
  }
});

// --- A4Tech Bloody Mouse ---
function renderBloodyUI(st) {
  state.bloodyStatus = st;
  $("dotBloody").classList.toggle("online", Boolean(st.connected));
  const model = st.model || "A4Tech Bloody";
  $("bloodyModelTitle").textContent = model;
  $("lblBloodyTile").textContent = model;
  $("lblBloodyTile").title = model;
  $("bloodyPidTag").textContent = st.pid_hex || "VID 09DA";
  $("badgeBloody").textContent = st.connected
    ? t("bloody_connected")
    : t("bloody_disconnected");
  $("badgeBloody").classList.toggle("online", Boolean(st.connected));
  if (st.brightness !== null && st.brightness !== undefined) {
    setActiveInGroup("bloodyBrightGroup", st.brightness);
    $("lblBloodyBright").textContent = `${[0, 33, 66, 100][st.brightness] ?? 100}%`;
  }
}

async function loadBloodyStatus() {
  try {
    const st = await invoke("get_bloody_status");
    renderBloodyUI(st);
  } catch (err) {
    showToast(t("toast_bloody_error", { err }));
  }
}

$("btnRefreshBloody").addEventListener("click", loadBloodyStatus);

document.querySelectorAll("#bloodyBrightGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const level = Number(btn.dataset.val);
    const pct = [0, 33, 66, 100][level] ?? 100;
    setActiveInGroup("bloodyBrightGroup", level);
    $("lblBloodyBright").textContent = `${pct}%`;
    try {
      await invoke("set_bloody_brightness", { level });
      if (state.bloodyStatus) state.bloodyStatus.brightness = level;
      showToast(t("toast_bloody_set", { pct }));
    } catch (err) {
      showToast(t("toast_bloody_error", { err }));
    }
  });
});

// --- Gamepad Tester, Circularity, Deadzone/Curve Tuning, Gyroscope & Emulator ---
function getGamepadAccentColor() {
  const val = getComputedStyle(document.body).getPropertyValue("--accent").trim();
  return val || "#ff6400";
}

function getGamepadEmulationLabel(target) {
  if (target === "x360") return t("gp_emu_x360");
  if (target === "ds4") return t("gp_emu_ds4");
  return t("gp_emu_off");
}

function syncGamepadStream() {
  const shouldStream =
    state.activeTab === "hub" &&
    state.activeHubSub === "gamepad" &&
    isGamepadConnected() &&
    isAppVisible();
  if (shouldStream === state.gamepad.streamEnabled) return;
  state.gamepad.streamEnabled = shouldStream;
  invoke("set_gamepad_stream_enabled", { enabled: shouldStream }).catch(() => {});
}

function setGamepadSkin(skin) {
  const normalized = skin === "ps" ? "ps" : "xbox";
  state.gamepad.skin = normalized;

  const stage = $("gpControllerStage");
  if (stage) stage.dataset.gpSkin = normalized;

  document.querySelectorAll("#gpSkinToggle .gp-skin-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.skin === normalized);
  });

  const setText = (id, text) => {
    const el = $(id);
    if (el) el.textContent = text;
  };
  setText("gpXbLblLT", "LT");
  setText("gpXbLblRT", "RT");
  setText("gpXbLblLB", t("gp_btn_xb_lb"));
  setText("gpXbLblRB", t("gp_btn_xb_rb"));
  setText("gpPsLblLT", "L2");
  setText("gpPsLblRT", "R2");
  setText("gpPsLblL1", t("gp_btn_ps_l1"));
  setText("gpPsLblR1", t("gp_btn_ps_r1"));
  setText("gpPsLblShare", t("gp_btn_ps_share"));
  setText("gpPsLblOptions", t("gp_btn_ps_options"));

  const activeButtons = state.gamepad.lastState.processed?.buttons || state.gamepad.lastState.raw?.buttons || {};
  state.gamepad.lastPressedSig = "__refresh__";
  renderGamepadPressedStrip(activeButtons);
  renderGamepadTouchpad(state.gamepad.lastState.touchpad, activeButtons);
}

function bindGamepadSvgButtons() {
  state.gamepad.svgBtnMap.clear();
  const svg = $("gpControllerSvg");
  if (!svg) return;
  svg.querySelectorAll("[data-gp-btn]").forEach((el) => {
    const key = el.dataset.gpBtn;
    if (!key) return;
    const list = state.gamepad.svgBtnMap.get(key) || [];
    list.push(el);
    state.gamepad.svgBtnMap.set(key, list);
  });
}

function getGamepadSkinButtonEntries() {
  return GAMEPAD_BUTTON_SKIN_KEYS[state.gamepad.skin === "ps" ? "ps" : "xbox"];
}

function renderGamepadPressedStrip(buttons) {
  const strip = $("gpPressedStrip");
  if (!strip) return;
  const activeButtons = buttons || {};
  const entries = getGamepadSkinButtonEntries();
  const pressed = entries.filter(([key]) => Boolean(activeButtons[key]));
  const sig = `${state.gamepad.skin}:${activeLang}:${pressed.map(([k]) => k).join(",")}`;
  if (sig === state.gamepad.lastPressedSig) return;
  state.gamepad.lastPressedSig = sig;

  if (!pressed.length) {
    const hint = document.createElement("span");
    hint.className = "gp-press-hint";
    hint.id = "gpPressHint";
    hint.textContent = t("gp_press_hint");
    strip.replaceChildren(hint);
    return;
  }

  const frag = document.createDocumentFragment();
  const tag = document.createElement("span");
  tag.className = "gp-pressed-tag";
  tag.textContent = t("gp_pressed_label");
  frag.appendChild(tag);

  pressed.forEach(([, i18nKey]) => {
    const chip = document.createElement("span");
    chip.className = "gp-pressed-chip";
    chip.textContent = t(i18nKey);
    frag.appendChild(chip);
  });
  strip.replaceChildren(frag);
}

function syncGamepadTileUI() {
  const dot = $("dotGamepad");
  const sub = $("lblGamepadTileSub");
  const badge = $("badgeGamepad");
  const backendTag = $("gpBackendTag");
  if (!dot || !sub || !badge) return;

  const devices = state.gamepad.devices || [];
  const connected = devices.length > 0 || Boolean(state.gamepad.lastState?.connected);
  const selectedId = state.gamepad.config.selected_source_id;
  const activeDev =
    devices.find((d) => d.id === selectedId) ||
    devices[0] ||
    state.gamepad.lastState?.device ||
    null;

  dot.classList.toggle("online", connected);
  dot.classList.toggle("native", !connected);

  if (state.gamepad.emulation_active && state.gamepad.emulation_target !== "off") {
    const shortTarget = state.gamepad.emulation_target === "x360" ? "X360" : "DS4";
    sub.textContent = t("gp_tile_sub_emu", { target: shortTarget });
  } else if (devices.length > 1) {
    sub.textContent = t("gp_tile_sub_count", { count: devices.length });
  } else if (connected) {
    sub.textContent = t("gp_tile_sub_connected");
  } else {
    sub.textContent = t("gp_tile_sub_ready");
  }

  if (connected && activeDev) {
    const backend = String(activeDev.backend || "HID").toUpperCase();
    badge.textContent = t("gp_connected", { backend });
    badge.classList.add("online");
    if (backendTag) {
      let tagText = backend;
      if (activeDev.vid != null && activeDev.pid != null) {
        const vidHex = Number(activeDev.vid).toString(16).toUpperCase().padStart(4, "0");
        const pidHex = Number(activeDev.pid).toString(16).toUpperCase().padStart(4, "0");
        tagText = `${backend} · ${vidHex}:${pidHex}`;
      }
      backendTag.textContent = tagText;
      backendTag.classList.remove("hidden");
    }
  } else {
    badge.textContent = t("gp_waiting");
    badge.classList.remove("online");
    if (backendTag) backendTag.classList.add("hidden");
  }

  const rumbleHint = $("gpRumbleUnsupported");
  if (rumbleHint) {
    rumbleHint.classList.toggle("hidden", !activeDev || activeDev.supports_rumble !== false);
  }
}

function renderGamepadDeviceSelect() {
  const sel = $("gpDeviceSelect");
  if (!sel) return;
  const devices = state.gamepad.devices || [];
  const frag = document.createDocumentFragment();

  if (!devices.length) {
    const opt = document.createElement("option");
    opt.value = "";
    opt.textContent = t("gp_device_none");
    frag.appendChild(opt);
    sel.replaceChildren(frag);
    sel.value = "";
    sel.disabled = true;
    return;
  }

  sel.disabled = false;
  devices.forEach((dev) => {
    const opt = document.createElement("option");
    opt.value = dev.id;
    const backend = String(dev.backend || "").toUpperCase();
    opt.textContent = backend ? `${dev.name} [${backend}]` : dev.name;
    frag.appendChild(opt);
  });
  sel.replaceChildren(frag);

  const wanted = state.gamepad.config.selected_source_id;
  if (wanted && devices.some((d) => d.id === wanted)) {
    sel.value = wanted;
  } else {
    sel.value = devices[0].id;
    state.gamepad.config.selected_source_id = devices[0].id;
  }
}

function renderGamepadEmulationUI() {
  const target = state.gamepad.emulation_target || state.gamepad.config.emulation_target || "off";
  setActiveInGroup("gpEmulationGroup", target);

  const platform = state.platform || "windows";
  const vigemInstalled = Boolean(state.gamepad.vigem_installed);
  const banner = $("gpVigemBanner");
  const readyPill = $("gpVigemReadyPill");
  const bannerPill = $("gpVigemBannerPill");
  const bannerTitle = $("gpVigemBannerTitle");
  const bannerDesc = $("gpVigemBannerDesc");
  const downloadBtn = $("btnGpDownloadVigem");

  if (platform === "macos") {
    if (banner) banner.classList.add("hidden");
    if (readyPill) readyPill.classList.add("hidden");
    if (downloadBtn) downloadBtn.classList.add("hidden");
  } else if (platform === "linux") {
    if (readyPill) {
      readyPill.textContent = t("gp_uinput_ready");
      readyPill.classList.toggle("hidden", !vigemInstalled);
    }
    if (bannerPill) bannerPill.textContent = t("gp_uinput_pill");
    if (bannerTitle) bannerTitle.textContent = t("gp_uinput_title");
    if (bannerDesc) bannerDesc.textContent = t("gp_uinput_hint");
    if (downloadBtn) downloadBtn.classList.add("hidden");
    if (banner) banner.classList.toggle("hidden", vigemInstalled);
  } else {
    if (readyPill) {
      readyPill.textContent = t("gp_vigem_ready");
      readyPill.classList.toggle("hidden", !vigemInstalled);
    }
    if (bannerPill) bannerPill.textContent = "ViGEmBus";
    if (bannerTitle) bannerTitle.textContent = t("gp_vigem_title");
    if (bannerDesc) bannerDesc.textContent = t("gp_vigem_desc");
    if (downloadBtn) downloadBtn.classList.remove("hidden");
    if (banner) banner.classList.toggle("hidden", vigemInstalled);
  }

  const pill = $("gpEmuStatusPill");
  const errEl = $("gpEmuError");
  const emuErr = state.gamepad.emulation_error;

  if (errEl) {
    if (emuErr) {
      errEl.textContent = t("gp_emu_status_error", { err: emuErr });
      errEl.classList.remove("hidden");
    } else {
      errEl.textContent = "";
      errEl.classList.add("hidden");
    }
  }

  if (pill) {
    pill.classList.remove("is-active", "is-error");
    if (emuErr) {
      pill.textContent = t("gp_emu_status_error", { err: String(emuErr).slice(0, 48) });
      pill.classList.add("is-error");
    } else if (state.gamepad.emulation_active && target !== "off") {
      pill.textContent = t("gp_emu_status_active", { target: getGamepadEmulationLabel(target) });
      pill.classList.add("is-active");
    } else {
      pill.textContent = t("gp_emu_status_off");
    }
  }
}

function updateGamepadConfigLabels() {
  const cfg = state.gamepad.config;
  const setText = (id, text) => {
    const el = $(id);
    if (el) el.textContent = text;
  };
  setText("lblGpInnerDzL", `${Math.round(cfg.inner_deadzone_l)}%`);
  setText("lblGpOuterDzL", `${Math.round(cfg.outer_deadzone_l)}%`);
  setText("lblGpAntiDzL", `${Math.round(cfg.anti_deadzone_l)}%`);
  setText("lblGpCurveGammaL", Number(cfg.curve_gamma_l).toFixed(2));
  setText("lblGpInnerDzR", `${Math.round(cfg.inner_deadzone_r)}%`);
  setText("lblGpOuterDzR", `${Math.round(cfg.outer_deadzone_r)}%`);
  setText("lblGpAntiDzR", `${Math.round(cfg.anti_deadzone_r)}%`);
  setText("lblGpCurveGammaR", Number(cfg.curve_gamma_r).toFixed(2));
  setText("lblGpTriggerDz", `${Math.round(cfg.trigger_deadzone)}%`);
  setText("lblGpTriggerHair", `${Math.round(cfg.trigger_hair)}%`);
  setText("lblGpRumbleScale", `${Math.round(cfg.rumble_scale)}%`);

  const dpsUnit = t("gp_gyro_unit_dps");
  setText("lblGpGyroSens", `${Number(cfg.gyro_sensitivity).toFixed(1)}x`);
  setText("lblGpGyroDeadzone", `${Number(cfg.gyro_deadzone).toFixed(1)} ${dpsUnit}`);
  setText("lblGpGyroSmoothing", `${Math.round(cfg.gyro_smoothing)}%`);

  const wrapL = $("gpGammaWrapL");
  const gammaL = $("gpCurveGammaL");
  const isCustomL = cfg.curve_l === "custom";
  if (wrapL) wrapL.classList.toggle("gp-gamma-disabled", !isCustomL);
  if (gammaL) gammaL.disabled = !isCustomL;

  const wrapR = $("gpGammaWrapR");
  const gammaR = $("gpCurveGammaR");
  const isCustomR = cfg.curve_r === "custom";
  if (wrapR) wrapR.classList.toggle("gp-gamma-disabled", !isCustomR);
  if (gammaR) gammaR.disabled = !isCustomR;

  const syncFeelGroup = (groupId, curveVal) => {
    document.querySelectorAll(`#${groupId} .seg-btn`).forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.val === curveVal);
    });
  };
  syncFeelGroup("gpFeelGroupL", cfg.curve_l);
  syncFeelGroup("gpFeelGroupR", cfg.curve_r);
}

function writeGamepadConfigToUI(cfg) {
  const merged = { ...DEFAULT_GAMEPAD_CONFIG, ...(cfg || {}) };
  state.gamepad.config = merged;

  const setVal = (id, v) => {
    const el = $(id);
    if (el) el.value = String(v);
  };
  const setChk = (id, v) => {
    const el = $(id);
    if (el) el.checked = Boolean(v);
  };

  setVal("gpInnerDzL", merged.inner_deadzone_l);
  setVal("gpOuterDzL", merged.outer_deadzone_l);
  setVal("gpAntiDzL", merged.anti_deadzone_l);
  setVal("gpCurveL", merged.curve_l);
  setVal("gpCurveGammaL", merged.curve_gamma_l);
  setChk("gpInvertLY", merged.invert_ly);

  setVal("gpInnerDzR", merged.inner_deadzone_r);
  setVal("gpOuterDzR", merged.outer_deadzone_r);
  setVal("gpAntiDzR", merged.anti_deadzone_r);
  setVal("gpCurveR", merged.curve_r);
  setVal("gpCurveGammaR", merged.curve_gamma_r);
  setChk("gpInvertRY", merged.invert_ry);

  setVal("gpTriggerDz", merged.trigger_deadzone);
  setVal("gpTriggerHair", merged.trigger_hair);
  setVal("gpRumbleScale", merged.rumble_scale);

  setVal("gpDinputPreset", merged.dinput_preset);
  setChk("gpSwapAbXy", merged.swap_ab_xy);
  setChk("gpSwapTriggersBumpers", merged.swap_triggers_bumpers);

  setChk("gpGyroEnabled", merged.gyro_enabled);
  setVal("gpGyroMode", merged.gyro_mode);
  setVal("gpGyroActivation", merged.gyro_activation);
  setVal("gpGyroYawAxis", merged.gyro_yaw_axis);
  setVal("gpGyroSens", merged.gyro_sensitivity);
  setVal("gpGyroDeadzone", merged.gyro_deadzone);
  setVal("gpGyroSmoothing", merged.gyro_smoothing);
  setChk("gpGyroInvertX", merged.gyro_invert_x);
  setChk("gpGyroInvertY", merged.gyro_invert_y);

  updateGamepadConfigLabels();
  drawGamepadSticksFromState();
}

function readGamepadConfigFromUI() {
  const numVal = (id, fallback) => {
    const el = $(id);
    if (!el) return fallback;
    const n = Number(el.value);
    return Number.isFinite(n) ? n : fallback;
  };
  const intVal = (id, fallback) => Math.round(numVal(id, fallback));
  const strVal = (id, fallback) => {
    const el = $(id);
    return el && el.value ? el.value : fallback;
  };
  const chkVal = (id, fallback) => {
    const el = $(id);
    return el ? Boolean(el.checked) : fallback;
  };

  const selectedSource = $("gpDeviceSelect")?.value || null;
  const current = state.gamepad.config;

  return {
    inner_deadzone_l: intVal("gpInnerDzL", current.inner_deadzone_l),
    inner_deadzone_r: intVal("gpInnerDzR", current.inner_deadzone_r),
    outer_deadzone_l: intVal("gpOuterDzL", current.outer_deadzone_l),
    outer_deadzone_r: intVal("gpOuterDzR", current.outer_deadzone_r),
    anti_deadzone_l: intVal("gpAntiDzL", current.anti_deadzone_l),
    anti_deadzone_r: intVal("gpAntiDzR", current.anti_deadzone_r),
    curve_l: strVal("gpCurveL", current.curve_l),
    curve_r: strVal("gpCurveR", current.curve_r),
    curve_gamma_l: numVal("gpCurveGammaL", current.curve_gamma_l),
    curve_gamma_r: numVal("gpCurveGammaR", current.curve_gamma_r),
    invert_ly: chkVal("gpInvertLY", current.invert_ly),
    invert_ry: chkVal("gpInvertRY", current.invert_ry),
    trigger_deadzone: intVal("gpTriggerDz", current.trigger_deadzone),
    trigger_hair: intVal("gpTriggerHair", current.trigger_hair),
    rumble_scale: intVal("gpRumbleScale", current.rumble_scale),
    dinput_preset: strVal("gpDinputPreset", current.dinput_preset),
    swap_ab_xy: chkVal("gpSwapAbXy", current.swap_ab_xy),
    swap_triggers_bumpers: chkVal("gpSwapTriggersBumpers", current.swap_triggers_bumpers),
    emulation_target: state.gamepad.emulation_target || current.emulation_target || "off",
    selected_source_id: selectedSource,
    gyro_enabled: chkVal("gpGyroEnabled", current.gyro_enabled),
    gyro_mode: strVal("gpGyroMode", current.gyro_mode),
    gyro_activation: strVal("gpGyroActivation", current.gyro_activation),
    gyro_sensitivity: numVal("gpGyroSens", current.gyro_sensitivity),
    gyro_deadzone: numVal("gpGyroDeadzone", current.gyro_deadzone),
    gyro_smoothing: intVal("gpGyroSmoothing", current.gyro_smoothing),
    gyro_invert_x: chkVal("gpGyroInvertX", current.gyro_invert_x),
    gyro_invert_y: chkVal("gpGyroInvertY", current.gyro_invert_y),
    gyro_yaw_axis: strVal("gpGyroYawAxis", current.gyro_yaw_axis),
  };
}

function recordCircularitySample(rx, ry, sectors, visited) {
  const mag = Math.hypot(rx, ry);
  if (mag < 0.35) return;
  let angle = Math.atan2(ry, rx);
  if (angle < 0) angle += Math.PI * 2;
  const idx = Math.floor((angle / (Math.PI * 2)) * GAMEPAD_CIRC_SECTORS) % GAMEPAD_CIRC_SECTORS;
  visited[idx] = 1;
  if (mag > sectors[idx]) {
    sectors[idx] = mag;
  }
}

function computeCircularityAvgError(sectors, visited) {
  let count = 0;
  let errSum = 0;
  for (let i = 0; i < GAMEPAD_CIRC_SECTORS; i++) {
    if (visited[i]) {
      errSum += Math.abs(sectors[i] - 1.0);
      count++;
    }
  }
  if (!count) return null;
  return (errSum / count) * 100;
}

function updateCircularityLabels() {
  const btn = $("gpBtnCircularity");
  if (btn) {
    btn.textContent = state.gamepad.circActive ? t("gp_circ_stop") : t("gp_circ_start");
    btn.classList.toggle("primary", state.gamepad.circActive);
    btn.classList.toggle("ghost", !state.gamepad.circActive);
  }

  const updateErr = (id, sectors, visited) => {
    const el = $(id);
    if (!el) return;
    const avg = computeCircularityAvgError(sectors, visited);
    if (avg === null) {
      el.textContent = t("gp_circ_waiting");
      el.classList.remove("has-data");
    } else {
      el.textContent = `${t("gp_circ_err_label")}: ${avg.toFixed(1)}%`;
      el.classList.add("has-data");
    }
  };

  updateErr("gpCircErrL", state.gamepad.circSectorsL, state.gamepad.circVisitedL);
  updateErr("gpCircErrR", state.gamepad.circSectorsR, state.gamepad.circVisitedR);
}

function drawGamepadStick(canvasId, opts) {
  const canvas = $(canvasId);
  if (!canvas) return;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  const cx = w / 2;
  const cy = h / 2;
  const maxR = Math.min(cx, cy) - 10;
  const accent = getGamepadAccentColor();

  ctx.clearRect(0, 0, w, h);

  // Subtle concentric guide rings
  ctx.strokeStyle = "rgba(139, 148, 167, 0.16)";
  ctx.lineWidth = 1;
  [0.25, 0.5, 0.75, 1.0].forEach((f) => {
    ctx.beginPath();
    ctx.arc(cx, cy, maxR * f, 0, Math.PI * 2);
    ctx.stroke();
  });

  // Crosshair
  ctx.strokeStyle = "rgba(139, 148, 167, 0.28)";
  ctx.beginPath();
  ctx.moveTo(cx - maxR, cy);
  ctx.lineTo(cx + maxR, cy);
  ctx.moveTo(cx, cy - maxR);
  ctx.lineTo(cx, cy + maxR);
  ctx.stroke();

  // Outer saturation ring (dashed)
  const outerFrac = Math.max(0.1, Math.min(1.0, (Number(opts.outerDz) || 98) / 100));
  ctx.save();
  ctx.setLineDash([5, 4]);
  ctx.strokeStyle = "rgba(148, 163, 184, 0.65)";
  ctx.lineWidth = 1.4;
  ctx.beginPath();
  ctx.arc(cx, cy, maxR * outerFrac, 0, Math.PI * 2);
  ctx.stroke();
  ctx.restore();

  // Inner deadzone ring (accent)
  const innerFrac = Math.max(0, Math.min(0.9, (Number(opts.innerDz) || 0) / 100));
  if (innerFrac > 0) {
    ctx.save();
    ctx.fillStyle = "rgba(255, 100, 0, 0.08)";
    ctx.strokeStyle = accent;
    ctx.globalAlpha = 0.8;
    ctx.lineWidth = 1.3;
    ctx.beginPath();
    ctx.arc(cx, cy, maxR * innerFrac, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }

  // Circularity sector trace
  if (opts.sectors && opts.visited) {
    let anyVisited = false;
    ctx.save();
    ctx.strokeStyle = "rgba(56, 189, 248, 0.8)";
    ctx.fillStyle = "rgba(56, 189, 248, 0.12)";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    let started = false;
    for (let i = 0; i < GAMEPAD_CIRC_SECTORS; i++) {
      if (!opts.visited[i]) continue;
      anyVisited = true;
      const angle = ((i + 0.5) / GAMEPAD_CIRC_SECTORS) * Math.PI * 2;
      const r = Math.min(1.12, opts.sectors[i]) * maxR;
      const px = cx + Math.cos(angle) * r;
      const py = cy - Math.sin(angle) * r;
      if (!started) {
        ctx.moveTo(px, py);
        started = true;
      } else {
        ctx.lineTo(px, py);
      }
    }
    if (anyVisited) {
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
    }
    ctx.restore();
  }

  const clampAxis = (v) => Math.max(-1.1, Math.min(1.1, Number(v) || 0));
  const rawX = cx + clampAxis(opts.rawX) * maxR;
  const rawY = cy - clampAxis(opts.rawY) * maxR;
  const outX = cx + clampAxis(opts.outX) * maxR;
  const outY = cy - clampAxis(opts.outY) * maxR;

  // Raw stick dot (muted gray)
  ctx.strokeStyle = "rgba(139, 148, 167, 0.35)";
  ctx.lineWidth = 1.2;
  ctx.beginPath();
  ctx.moveTo(cx, cy);
  ctx.lineTo(rawX, rawY);
  ctx.stroke();

  ctx.fillStyle = "#7c879b";
  ctx.beginPath();
  ctx.arc(rawX, rawY, 4.5, 0, Math.PI * 2);
  ctx.fill();

  // Processed stick line & dot (bright accent)
  ctx.strokeStyle = accent;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(cx, cy);
  ctx.lineTo(outX, outY);
  ctx.stroke();

  ctx.fillStyle = accent;
  ctx.beginPath();
  ctx.arc(outX, outY, 5.5, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = "#ffffff";
  ctx.lineWidth = 1.5;
  ctx.stroke();
}

function drawGamepadSticksFromState() {
  const st = state.gamepad.lastState;
  const cfg = state.gamepad.config;
  const raw = st?.raw?.axes || { lx: 0, ly: 0, rx: 0, ry: 0 };
  const proc = st?.processed?.axes || { lx: 0, ly: 0, rx: 0, ry: 0 };

  drawGamepadStick("gpStickL", {
    rawX: raw.lx,
    rawY: raw.ly,
    outX: proc.lx,
    outY: proc.ly,
    innerDz: cfg.inner_deadzone_l,
    outerDz: cfg.outer_deadzone_l,
    sectors: state.gamepad.circSectorsL,
    visited: state.gamepad.circVisitedL,
  });

  drawGamepadStick("gpStickR", {
    rawX: raw.rx,
    rawY: raw.ry,
    outX: proc.rx,
    outY: proc.ry,
    innerDz: cfg.inner_deadzone_r,
    outerDz: cfg.outer_deadzone_r,
    sectors: state.gamepad.circSectorsR,
    visited: state.gamepad.circVisitedR,
  });

  const fmt = (v) => (Number(v) || 0).toFixed(2);
  if ($("gpRawL")) $("gpRawL").textContent = `X ${fmt(raw.lx)} · Y ${fmt(raw.ly)}`;
  if ($("gpOutL")) $("gpOutL").textContent = `X ${fmt(proc.lx)} · Y ${fmt(proc.ly)}`;
  if ($("gpRawR")) $("gpRawR").textContent = `X ${fmt(raw.rx)} · Y ${fmt(raw.ry)}`;
  if ($("gpOutR")) $("gpOutR").textContent = `X ${fmt(proc.rx)} · Y ${fmt(proc.ry)}`;
}

function setBipolarBar(id, value, maxAbs) {
  const el = $(id);
  if (!el) return;
  const clamped = Math.max(-maxAbs, Math.min(maxAbs, Number(value) || 0));
  const halfPct = (Math.abs(clamped) / maxAbs) * 50;
  if (clamped >= 0) {
    el.style.left = "50%";
    el.style.width = `${halfPct.toFixed(1)}%`;
  } else {
    el.style.left = `${(50 - halfPct).toFixed(1)}%`;
    el.style.width = `${halfPct.toFixed(1)}%`;
  }
}

function renderGamepadGyro(gyro) {
  const g = gyro || { available: false, pitch: 0, yaw: 0, roll: 0, accel_x: 0, accel_y: 0, accel_z: 0 };
  const pill = $("gpGyroStatusPill");
  if (pill) {
    const avail = Boolean(g.available);
    pill.textContent = avail ? t("gp_gyro_status_active") : t("gp_gyro_status_unavailable");
    pill.classList.toggle("is-active", avail);
  }

  const unit = t("gp_gyro_unit_dps");
  const fmtDps = (v) => `${(Number(v) || 0).toFixed(1)} ${unit}`;
  if ($("gpLblGyroPitch")) $("gpLblGyroPitch").textContent = fmtDps(g.pitch);
  if ($("gpLblGyroYaw")) $("gpLblGyroYaw").textContent = fmtDps(g.yaw);
  if ($("gpLblGyroRoll")) $("gpLblGyroRoll").textContent = fmtDps(g.roll);

  setBipolarBar("gpBarGyroPitch", g.pitch, GAMEPAD_GYRO_BAR_MAX_DPS);
  setBipolarBar("gpBarGyroYaw", g.yaw, GAMEPAD_GYRO_BAR_MAX_DPS);
  setBipolarBar("gpBarGyroRoll", g.roll, GAMEPAD_GYRO_BAR_MAX_DPS);

  const fmtG = (v) => (Number(v) || 0).toFixed(2);
  if ($("gpLblAccel")) {
    $("gpLblAccel").textContent = `X ${fmtG(g.accel_x)} · Y ${fmtG(g.accel_y)} · Z ${fmtG(g.accel_z)}`;
  }
}

function renderGamepadTouchpad(touchpad, buttons) {
  const clamp01 = (v) => Math.max(0, Math.min(1, Number(v) || 0));
  const tp = touchpad || {
    available: false,
    clicked: false,
    finger1: { active: false, x: 0, y: 0 },
    finger2: { active: false, x: 0, y: 0 },
  };
  const f1 = tp.finger1 || { active: false, x: 0, y: 0 };
  const f2 = tp.finger2 || { active: false, x: 0, y: 0 };
  const f1Active = Boolean(f1.active);
  const f2Active = Boolean(f2.active);
  const f1x = clamp01(f1.x);
  const f1y = clamp01(f1.y);
  const f2x = clamp01(f2.x);
  const f2y = clamp01(f2.y);
  const isAvailable = Boolean(tp.available);
  const isClicked = Boolean(tp.clicked || buttons?.touchpad_click);

  const tpGroup = $("gpTouchpadGroup");
  if (tpGroup) {
    tpGroup.classList.toggle("is-touched", f1Active || f2Active || isClicked);
  }
  const tpSurface = $("gpTouchpadSurface");
  if (tpSurface) {
    tpSurface.classList.toggle("is-pressed", isClicked);
  }

  const updateFingerSvg = (id, active, nx, ny) => {
    const el = $(id);
    if (!el) return;
    el.classList.toggle("is-active", active);
    if (active) {
      const px = (GAMEPAD_TOUCH_X + nx * GAMEPAD_TOUCH_W).toFixed(1);
      const py = (GAMEPAD_TOUCH_Y + ny * GAMEPAD_TOUCH_H).toFixed(1);
      el.setAttribute("transform", `translate(${px}, ${py})`);
    }
  };
  updateFingerSvg("gpTouchFinger1", f1Active, f1x, f1y);
  updateFingerSvg("gpTouchFinger2", f2Active, f2x, f2y);

  const readout = $("gpTouchpadReadout");
  if (readout) {
    const shouldShow =
      state.gamepad.skin === "ps" || isAvailable || isClicked || f1Active || f2Active;
    readout.classList.toggle("hidden", !shouldShow);
  }

  const dot = $("gpTpDot");
  if (dot) dot.classList.toggle("is-active", isAvailable || f1Active || f2Active || isClicked);

  const statusPill = $("gpTpStatus");
  if (statusPill) {
    statusPill.textContent = isAvailable ? t("gp_tp_active") : t("gp_tp_inactive");
    statusPill.classList.toggle("is-active", isAvailable);
  }

  const clickPill = $("gpTpClick");
  if (clickPill) {
    clickPill.classList.toggle("is-active", isClicked);
  }

  const f1Label = t("gp_tp_f1");
  const f2Label = t("gp_tp_f2");
  const f1El = $("gpTpFinger1");
  if (f1El) {
    f1El.classList.toggle("is-active", f1Active);
    f1El.textContent = f1Active
      ? `${f1Label}: X ${f1x.toFixed(2)} · Y ${f1y.toFixed(2)}`
      : `${f1Label}: —`;
  }
  const f2El = $("gpTpFinger2");
  if (f2El) {
    f2El.classList.toggle("is-active", f2Active);
    f2El.textContent = f2Active
      ? `${f2Label}: X ${f2x.toFixed(2)} · Y ${f2y.toFixed(2)}`
      : `${f2Label}: —`;
  }

  const hint = $("gpTpHint");
  if (hint) {
    hint.classList.toggle("hidden", isAvailable);
  }
}

function renderGamepadTriggersAndButtons(raw, processed) {
  const clamp01 = (v) => Math.max(0, Math.min(1, Number(v) || 0));
  const clampAxis = (v) => Math.max(-1, Math.min(1, Number(v) || 0));

  const rawLTNorm = clamp01(raw?.axes?.lt);
  const rawRTNorm = clamp01(raw?.axes?.rt);
  const rawLTPct = Math.round(rawLTNorm * 100);
  const rawRTPct = Math.round(rawRTNorm * 100);
  const ltW = (rawLTNorm * GAMEPAD_SVG_TRIG_MAX_W).toFixed(1);
  const rtW = (rawRTNorm * GAMEPAD_SVG_TRIG_MAX_W).toFixed(1);

  document.querySelectorAll(".gp-trig-fill-lt").forEach((el) => el.setAttribute("width", ltW));
  document.querySelectorAll(".gp-trig-fill-rt").forEach((el) => el.setAttribute("width", rtW));
  document.querySelectorAll(".gp-trig-pct-lt").forEach((el) => {
    el.textContent = `${rawLTPct}%`;
  });
  document.querySelectorAll(".gp-trig-pct-rt").forEach((el) => {
    el.textContent = `${rawRTPct}%`;
  });

  const lx = clampAxis(raw?.axes?.lx);
  const ly = clampAxis(raw?.axes?.ly);
  const rx = clampAxis(raw?.axes?.rx);
  const ry = clampAxis(raw?.axes?.ry);

  const lTransform = `translate(${(lx * GAMEPAD_SVG_STICK_TRAVEL).toFixed(1)}, ${(-ly * GAMEPAD_SVG_STICK_TRAVEL).toFixed(1)})`;
  const rTransform = `translate(${(rx * GAMEPAD_SVG_STICK_TRAVEL).toFixed(1)}, ${(-ry * GAMEPAD_SVG_STICK_TRAVEL).toFixed(1)})`;

  document.querySelectorAll(".gp-stick-cap-l").forEach((el) => el.setAttribute("transform", lTransform));
  document.querySelectorAll(".gp-stick-cap-r").forEach((el) => el.setAttribute("transform", rTransform));

  const buttons = processed?.buttons || raw?.buttons || {};
  state.gamepad.svgBtnMap.forEach((els, key) => {
    const pressed = Boolean(buttons[key]);
    els.forEach((el) => el.classList.toggle("is-pressed", pressed));
  });

  renderGamepadPressedStrip(buttons);
}

function handleGamepadState(payload) {
  if (!payload) return;
  const fallbackTp = {
    available: false,
    clicked: false,
    finger1: { active: false, x: 0, y: 0 },
    finger2: { active: false, x: 0, y: 0 },
  };
  state.gamepad.lastState = {
    connected: Boolean(payload.connected),
    device: payload.device || null,
    raw: payload.raw || { axes: { lx: 0, ly: 0, rx: 0, ry: 0, lt: 0, rt: 0 }, buttons: {} },
    processed: payload.processed || { axes: { lx: 0, ly: 0, rx: 0, ry: 0, lt: 0, rt: 0 }, buttons: {} },
    gyro: payload.gyro || { available: false, pitch: 0, yaw: 0, roll: 0, accel_x: 0, accel_y: 0, accel_z: 0 },
    touchpad: payload.touchpad || fallbackTp,
  };

  if (typeof payload.vigem_installed === "boolean") {
    state.gamepad.vigem_installed = payload.vigem_installed;
  }
  if (typeof payload.emulation_active === "boolean") {
    state.gamepad.emulation_active = payload.emulation_active;
  }
  if (payload.emulation_target) {
    state.gamepad.emulation_target = payload.emulation_target;
  }

  if (state.gamepad.circActive && payload.connected && payload.raw?.axes) {
    recordCircularitySample(
      payload.raw.axes.lx || 0,
      payload.raw.axes.ly || 0,
      state.gamepad.circSectorsL,
      state.gamepad.circVisitedL
    );
    recordCircularitySample(
      payload.raw.axes.rx || 0,
      payload.raw.axes.ry || 0,
      state.gamepad.circSectorsR,
      state.gamepad.circVisitedR
    );
    updateCircularityLabels();
  }

  const activeButtons =
    state.gamepad.lastState.processed?.buttons ||
    state.gamepad.lastState.raw?.buttons ||
    {};

  syncGamepadVisibility();
  syncGamepadTileUI();
  renderGamepadEmulationUI();
  drawGamepadSticksFromState();
  renderGamepadTriggersAndButtons(state.gamepad.lastState.raw, state.gamepad.lastState.processed);
  renderGamepadTouchpad(state.gamepad.lastState.touchpad, activeButtons);
  renderGamepadGyro(state.gamepad.lastState.gyro);
}

function applyGamepadStatus(status) {
  if (!status) return;
  const firstLoad = !state.gamepad.loadedOnce;
  state.gamepad.loadedOnce = true;
  state.gamepad.devices = Array.isArray(status.devices) ? status.devices : [];
  if (!state.gamepad.devices.length && !state.presence.gamepad_connected) {
    state.gamepad.lastState.connected = false;
    state.gamepad.lastState.device = null;
  }
  state.gamepad.vigem_installed = Boolean(status.vigem_installed);
  state.gamepad.emulation_active = Boolean(status.emulation_active);
  state.gamepad.emulation_target = status.emulation_target || status.config?.emulation_target || "off";
  state.gamepad.emulation_error = status.emulation_error || null;

  if (firstLoad) {
    if (state.gamepad.emulation_target === "ds4") setGamepadSkin("ps");
    else if (state.gamepad.emulation_target === "x360") setGamepadSkin("xbox");
  }

  writeGamepadConfigToUI(status.config);
  renderGamepadDeviceSelect();
  renderGamepadEmulationUI();
  syncGamepadVisibility();
  syncGamepadTileUI();
  updateCircularityLabels();
}

function refreshGamepadI18n() {
  const activeButtons =
    state.gamepad.lastState.processed?.buttons ||
    state.gamepad.lastState.raw?.buttons ||
    {};
  setGamepadSkin(state.gamepad.skin);
  renderGamepadDeviceSelect();
  renderGamepadEmulationUI();
  updateGamepadConfigLabels();
  updateCircularityLabels();
  syncGamepadTileUI();
  drawGamepadSticksFromState();
  renderGamepadTriggersAndButtons(state.gamepad.lastState.raw, state.gamepad.lastState.processed);
  renderGamepadTouchpad(state.gamepad.lastState.touchpad, activeButtons);
  renderGamepadGyro(state.gamepad.lastState.gyro);
}

async function loadGamepadStatus(options = {}) {
  try {
    const status = await invoke("get_gamepad_status");
    applyGamepadStatus(status);
  } catch (err) {
    if (!options.silent) {
      showToast(t("toast_gp_status_error", { err }));
    }
  }
}

async function saveGamepadConfig(nextCfg, toastKey = "toast_gp_config_saved") {
  try {
    const saved = await invoke("apply_gamepad_config", { config: nextCfg });
    writeGamepadConfigToUI(saved || nextCfg);
    if (toastKey) showToast(t(toastKey));
  } catch (err) {
    showToast(t("toast_gp_config_error", { err }));
  }
}

async function triggerGamepadRumbleTest(left, right) {
  try {
    await invoke("trigger_gamepad_rumble", {
      left: Math.max(0, Math.min(255, Math.round(left))),
      right: Math.max(0, Math.min(255, Math.round(right))),
      durationMs: 400,
    });
    showToast(t("toast_gp_rumble_sent"));
  } catch (err) {
    showToast(t("toast_gp_rumble_error", { err }));
  }
}

function wireGamepadControls() {
  const refreshBtn = $("btnGpRefresh");
  if (refreshBtn) refreshBtn.addEventListener("click", () => loadGamepadStatus());

  const devSelect = $("gpDeviceSelect");
  if (devSelect) {
    devSelect.addEventListener("change", () => {
      state.gamepad.config.selected_source_id = devSelect.value || null;
      syncGamepadTileUI();
    });
  }

  document.querySelectorAll("#gpSkinToggle .gp-skin-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      setGamepadSkin(btn.dataset.skin || "xbox");
    });
  });

  const wireFeelGroup = (groupId, selectId) => {
    document.querySelectorAll(`#${groupId} .seg-btn`).forEach((btn) => {
      btn.addEventListener("click", () => {
        const val = btn.dataset.val || "linear";
        const sel = $(selectId);
        if (sel) sel.value = val;
        state.gamepad.config = readGamepadConfigFromUI();
        updateGamepadConfigLabels();
        drawGamepadSticksFromState();
      });
    });
  };
  wireFeelGroup("gpFeelGroupL", "gpCurveL");
  wireFeelGroup("gpFeelGroupR", "gpCurveR");

  document.querySelectorAll("#gpEmulationGroup button").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const target = btn.dataset.val || "off";
      const sourceId = $("gpDeviceSelect")?.value || null;
      if (target === "x360") setGamepadSkin("xbox");
      else if (target === "ds4") setGamepadSkin("ps");
      try {
        const status = await invoke("set_gamepad_emulation", { target, sourceId });
        applyGamepadStatus(status);
        if (status?.emulation_error) {
          showToast(t("toast_gp_emu_error", { err: status.emulation_error }));
        } else if (target === "off") {
          showToast(t("toast_gp_emu_off"));
        } else {
          showToast(t("toast_gp_emu_updated", { target: getGamepadEmulationLabel(target) }));
        }
      } catch (err) {
        showToast(t("toast_gp_emu_error", { err }));
      }
    });
  });

  const downloadVigemBtn = $("btnGpDownloadVigem");
  if (downloadVigemBtn) {
    downloadVigemBtn.addEventListener("click", async () => {
      try {
        await invoke("open_vigem_download_url");
        showToast(t("toast_gp_vigem_opened"));
      } catch (err) {
        showToast(t("toast_gp_vigem_error", { err }));
      }
    });
  }

  const circBtn = $("gpBtnCircularity");
  if (circBtn) {
    circBtn.addEventListener("click", () => {
      state.gamepad.circActive = !state.gamepad.circActive;
      updateCircularityLabels();
    });
  }

  const circResetBtn = $("gpBtnCircularityReset");
  if (circResetBtn) {
    circResetBtn.addEventListener("click", () => {
      state.gamepad.circSectorsL.fill(0);
      state.gamepad.circSectorsR.fill(0);
      state.gamepad.circVisitedL.fill(0);
      state.gamepad.circVisitedR.fill(0);
      updateCircularityLabels();
      drawGamepadSticksFromState();
    });
  }

  const rumbleL = $("btnGpRumbleL");
  const rumbleR = $("btnGpRumbleR");
  const rumbleBoth = $("btnGpRumbleBoth");
  if (rumbleL) rumbleL.addEventListener("click", () => triggerGamepadRumbleTest(255, 0));
  if (rumbleR) rumbleR.addEventListener("click", () => triggerGamepadRumbleTest(0, 255));
  if (rumbleBoth) rumbleBoth.addEventListener("click", () => triggerGamepadRumbleTest(255, 255));

  const liveInputIds = [
    "gpInnerDzL", "gpOuterDzL", "gpAntiDzL", "gpCurveGammaL",
    "gpInnerDzR", "gpOuterDzR", "gpAntiDzR", "gpCurveGammaR",
    "gpTriggerDz", "gpTriggerHair", "gpRumbleScale",
    "gpGyroSens", "gpGyroDeadzone", "gpGyroSmoothing",
  ];
  liveInputIds.forEach((id) => {
    const el = $(id);
    if (!el) return;
    el.addEventListener("input", () => {
      state.gamepad.config = readGamepadConfigFromUI();
      updateGamepadConfigLabels();
      drawGamepadSticksFromState();
    });
  });

  const liveChangeIds = [
    "gpCurveL", "gpCurveR", "gpInvertLY", "gpInvertRY",
    "gpDinputPreset", "gpSwapAbXy", "gpSwapTriggersBumpers",
    "gpGyroEnabled", "gpGyroMode", "gpGyroActivation", "gpGyroYawAxis",
    "gpGyroInvertX", "gpGyroInvertY",
  ];
  liveChangeIds.forEach((id) => {
    const el = $(id);
    if (!el) return;
    el.addEventListener("change", () => {
      state.gamepad.config = readGamepadConfigFromUI();
      updateGamepadConfigLabels();
      drawGamepadSticksFromState();
    });
  });

  const applyBtn = $("btnGpApplyConfig");
  if (applyBtn) {
    applyBtn.addEventListener("click", async () => {
      applyBtn.disabled = true;
      try {
        await saveGamepadConfig(readGamepadConfigFromUI(), "toast_gp_config_saved");
      } finally {
        applyBtn.disabled = false;
      }
    });
  }

  const resetBtn = $("btnGpResetConfig");
  if (resetBtn) {
    resetBtn.addEventListener("click", async () => {
      const nextCfg = {
        ...DEFAULT_GAMEPAD_CONFIG,
        emulation_target: state.gamepad.emulation_target || "off",
        selected_source_id: $("gpDeviceSelect")?.value || null,
      };
      writeGamepadConfigToUI(nextCfg);
      await saveGamepadConfig(nextCfg, "toast_gp_config_reset");
    });
  }

  const calGyroBtn = $("gpBtnCalibrateGyro");
  if (calGyroBtn) {
    calGyroBtn.addEventListener("click", async () => {
      calGyroBtn.disabled = true;
      try {
        await invoke("calibrate_gamepad_gyro");
        showToast(t("toast_gp_gyro_calibrated"));
      } catch (err) {
        showToast(t("toast_gp_gyro_cal_error", { err }));
      } finally {
        calGyroBtn.disabled = false;
      }
    });
  }
}

// --- All Connected Peripherals Scanner (DocumentFragment) ---
function renderConnectedPeripherals(items) {
  const list = Array.isArray(items) ? items : [];
  state.peripherals = list;
  state.peripheralsLoaded = true;

  const grid = $("devicesGrid");
  const empty = $("devicesEmptyState");
  const countPill = $("hubDevicesCountPill");
  const totalBadge = $("badgeDevicesTotal");
  const nativeBadge = $("badgeDevicesNative");

  if (countPill) {
    countPill.textContent = String(list.length);
    countPill.classList.toggle("hidden", list.length === 0);
  }
  updateHubTileSubLabel();

  const nativeCount = list.filter(
    (d) =>
      d.support === "native_rgb" ||
      d.support === "native_mouse" ||
      d.support === "native_battery"
  ).length;

  totalBadge.textContent = t("devices_summary_total", { count: list.length });
  totalBadge.classList.toggle("hidden", list.length === 0);
  nativeBadge.textContent = t("devices_summary_native", { count: nativeCount });
  nativeBadge.classList.toggle("hidden", nativeCount === 0);

  if (!list.length) {
    grid.replaceChildren();
    empty.classList.remove("hidden");
    return;
  }

  empty.classList.add("hidden");
  const frag = document.createDocumentFragment();
  list.forEach((dev) => {
    const catMeta = CATEGORY_META.get(dev.category) || {
      ico: "◈",
      key: "devices_cat_other",
    };
    const supMeta = SUPPORT_META.get(dev.support) || {
      cls: "sup-windows-native",
      key: "devices_sup_windows_native",
    };

    const card = document.createElement("article");
    card.className = "device-card";

    const top = document.createElement("div");
    top.className = "device-card-top";

    const titleGroup = document.createElement("div");
    titleGroup.className = "device-card-title-group";

    const ico = document.createElement("span");
    ico.className = "device-card-ico";
    ico.setAttribute("aria-hidden", "true");
    ico.textContent = catMeta.ico;

    const meta = document.createElement("div");
    meta.className = "device-card-meta";

    const nameEl = document.createElement("strong");
    nameEl.className = "device-card-name";
    nameEl.textContent = dev.name || t("devices_cat_other");
    nameEl.title = nameEl.textContent;

    const mfgEl = document.createElement("span");
    mfgEl.className = "device-card-mfg";
    mfgEl.textContent = dev.manufacturer || t("devices_manufacturer_unknown");
    mfgEl.title = mfgEl.textContent;

    meta.append(nameEl, mfgEl);
    titleGroup.append(ico, meta);

    const catBadge = document.createElement("span");
    catBadge.className = "cat-badge";
    catBadge.textContent = t(catMeta.key);

    top.append(titleGroup, catBadge);

    const badges = document.createElement("div");
    badges.className = "device-card-badges";

    if (dev.vid_pid) {
      const vp = document.createElement("span");
      vp.className = "vid-pid-badge num-readout";
      vp.setAttribute("translate", "no");
      vp.textContent = dev.vid_pid;
      badges.appendChild(vp);
    }

    const supBadge = document.createElement("span");
    supBadge.className = `support-badge ${supMeta.cls}`;
    supBadge.textContent = t(supMeta.key);
    badges.appendChild(supBadge);

    card.append(top, badges);

    if (dev.detail) {
      const detail = document.createElement("p");
      detail.className = "device-card-detail";
      detail.textContent = dev.detail;
      card.appendChild(detail);
    }

    frag.appendChild(card);
  });
  grid.replaceChildren(frag);
}

function updateNativeRgbCountBadge(count) {
  const badge = $("badgeNativeRgbCount");
  if (!badge) return;
  badge.textContent = count > 0
    ? t("native_rgb_count_badge", { count })
    : t("native_rgb_count_zero");
  badge.classList.toggle("badge-ok", count > 0);
}

function getNativeRgbSelection(dev) {
  const modes = Array.isArray(dev.supports_modes) && dev.supports_modes.length
    ? dev.supports_modes
    : ["static", "breathing", "cycle", "off"];
  const existing = state.nativeRgbSelections.get(dev.id);
  if (existing) {
    if (!modes.includes(existing.mode)) {
      existing.mode = modes[0];
    }
    return existing;
  }
  const initial = {
    mode: modes[0],
    color: "#ff6b00",
    brightness: 100,
    speed: 3,
  };
  state.nativeRgbSelections.set(dev.id, initial);
  return initial;
}

function renderNativeRgbDevices(items) {
  const list = Array.isArray(items) ? items : [];
  state.nativeRgbDevices = list;
  state.nativeRgbLoaded = true;

  const grid = $("nativeRgbGrid");
  const empty = $("nativeRgbEmptyState");
  updateNativeRgbCountBadge(list.length);

  if (!grid || !empty) return;

  if (!list.length) {
    grid.replaceChildren();
    empty.classList.remove("hidden");
    return;
  }

  empty.classList.add("hidden");
  const frag = document.createDocumentFragment();

  list.forEach((dev, idx) => {
    const selState = getNativeRgbSelection(dev);
    const catMeta = CATEGORY_META.get(dev.category) || {
      ico: "◈",
      key: "devices_cat_other",
    };
    const modelName = dev.model_name || dev.brand || t(catMeta.key);
    const modes = Array.isArray(dev.supports_modes) && dev.supports_modes.length
      ? dev.supports_modes
      : ["static", "breathing", "cycle", "off"];

    const card = document.createElement("article");
    card.className = "native-rgb-card";

    // Header: icon, model name, brand pill, VID:PID, category
    const top = document.createElement("div");
    top.className = "device-card-top";

    const titleGroup = document.createElement("div");
    titleGroup.className = "device-card-title-group";

    const ico = document.createElement("span");
    ico.className = "device-card-ico";
    ico.setAttribute("aria-hidden", "true");
    ico.textContent = catMeta.ico;

    const meta = document.createElement("div");
    meta.className = "device-card-meta";

    const nameEl = document.createElement("strong");
    nameEl.className = "device-card-name";
    nameEl.textContent = modelName;
    nameEl.title = modelName;

    const badgesRow = document.createElement("div");
    badgesRow.className = "device-card-badges";

    if (dev.brand) {
      const brandPill = document.createElement("span");
      brandPill.className = "native-rgb-brand";
      brandPill.textContent = dev.brand;
      badgesRow.appendChild(brandPill);
    }

    if (dev.vid_pid) {
      const vp = document.createElement("span");
      vp.className = "vid-pid-badge num-readout";
      vp.setAttribute("translate", "no");
      vp.textContent = dev.vid_pid;
      badgesRow.appendChild(vp);
    }

    meta.append(nameEl, badgesRow);
    titleGroup.append(ico, meta);

    const catBadge = document.createElement("span");
    catBadge.className = "cat-badge";
    catBadge.textContent = t(catMeta.key);

    top.append(titleGroup, catBadge);

    // Controls Row: Mode select + Color picker with 5 quick swatches
    const row = document.createElement("div");
    row.className = "native-rgb-row";

    const modeBlock = document.createElement("div");
    modeBlock.className = "slider-block";
    const modeHead = document.createElement("div");
    modeHead.className = "slider-head";
    const modeLabel = document.createElement("label");
    const modeId = `nativeRgb-${idx}-mode`;
    modeLabel.setAttribute("for", modeId);
    modeLabel.textContent = t("native_rgb_mode_label");
    modeHead.appendChild(modeLabel);

    const modeSelect = document.createElement("select");
    modeSelect.id = modeId;
    modes.forEach((modeVal) => {
      const opt = document.createElement("option");
      opt.value = modeVal;
      const modeKey = NATIVE_RGB_MODE_KEYS.get(modeVal);
      opt.textContent = modeKey ? t(modeKey) : modeVal;
      modeSelect.appendChild(opt);
    });
    modeSelect.value = selState.mode;
    modeSelect.addEventListener("change", () => {
      selState.mode = modeSelect.value;
    });
    modeBlock.append(modeHead, modeSelect);

    const colorBlock = document.createElement("div");
    colorBlock.className = "slider-block";
    const colorHead = document.createElement("div");
    colorHead.className = "slider-head";
    const colorLabel = document.createElement("label");
    const colorId = `nativeRgb-${idx}-color`;
    colorLabel.setAttribute("for", colorId);
    colorLabel.textContent = t("native_rgb_color_label");
    const colorHexLbl = document.createElement("strong");
    colorHexLbl.className = "num-readout";
    colorHexLbl.setAttribute("translate", "no");
    colorHexLbl.textContent = selState.color.toUpperCase();
    colorHead.append(colorLabel, colorHexLbl);

    const colorRow = document.createElement("div");
    colorRow.className = "native-rgb-color-row";

    const colorInput = document.createElement("input");
    colorInput.type = "color";
    colorInput.id = colorId;
    colorInput.className = "color-native native-rgb-color-input";
    colorInput.value = selState.color;
    colorInput.setAttribute("aria-label", t("native_rgb_color_aria", { name: modelName }));

    const swatchesWrap = document.createElement("div");
    swatchesWrap.className = "native-rgb-swatches";
    const swatchButtons = [];

    const syncSwatchActive = (hexVal) => {
      const norm = String(hexVal || "").toLowerCase();
      swatchButtons.forEach((sb) => {
        sb.classList.toggle("active", sb.dataset.hex.toLowerCase() === norm);
      });
    };

    colorInput.addEventListener("input", () => {
      selState.color = colorInput.value;
      colorHexLbl.textContent = colorInput.value.toUpperCase();
      syncSwatchActive(colorInput.value);
    });

    NATIVE_RGB_SWATCHES.forEach((hex) => {
      const sb = document.createElement("button");
      sb.type = "button";
      sb.className = "native-rgb-swatch";
      sb.dataset.hex = hex;
      sb.style.setProperty("--sw", hex);
      const upper = hex.toUpperCase();
      sb.title = upper;
      sb.setAttribute("aria-label", t("native_rgb_swatch_aria", { hex: upper, name: modelName }));
      sb.addEventListener("click", () => {
        selState.color = hex;
        colorInput.value = hex;
        colorHexLbl.textContent = upper;
        syncSwatchActive(hex);
      });
      swatchButtons.push(sb);
      swatchesWrap.appendChild(sb);
    });
    syncSwatchActive(selState.color);

    colorRow.append(colorInput, swatchesWrap);
    colorBlock.append(colorHead, colorRow);
    row.append(modeBlock, colorBlock);

    card.append(top, row);

    // Optional Sliders: Brightness (0..100) and Speed (1..5)
    if (dev.supports_brightness || dev.supports_speed) {
      const slidersWrap = document.createElement("div");
      slidersWrap.className = "native-rgb-sliders";

      if (dev.supports_brightness) {
        const bBlock = document.createElement("div");
        bBlock.className = "slider-block";
        const bHead = document.createElement("div");
        bHead.className = "slider-head";
        const bId = `nativeRgb-${idx}-bright`;
        const bLbl = document.createElement("label");
        bLbl.setAttribute("for", bId);
        bLbl.textContent = t("native_rgb_brightness_label");
        const bVal = document.createElement("strong");
        bVal.className = "num-readout";
        bVal.textContent = `${selState.brightness}%`;
        bHead.append(bLbl, bVal);

        const bSlider = document.createElement("input");
        bSlider.type = "range";
        bSlider.id = bId;
        bSlider.min = "0";
        bSlider.max = "100";
        bSlider.step = "1";
        bSlider.value = String(selState.brightness);
        bSlider.addEventListener("input", () => {
          const val = Math.max(0, Math.min(100, Number(bSlider.value) || 0));
          selState.brightness = val;
          bVal.textContent = `${val}%`;
        });
        bBlock.append(bHead, bSlider);
        slidersWrap.appendChild(bBlock);
      }

      if (dev.supports_speed) {
        const sBlock = document.createElement("div");
        sBlock.className = "slider-block";
        const sHead = document.createElement("div");
        sHead.className = "slider-head";
        const sId = `nativeRgb-${idx}-speed`;
        const sLbl = document.createElement("label");
        sLbl.setAttribute("for", sId);
        sLbl.textContent = t("native_rgb_speed_label");
        const sVal = document.createElement("strong");
        sVal.className = "num-readout";
        sVal.textContent = t("native_rgb_speed_val", { val: selState.speed });
        sHead.append(sLbl, sVal);

        const sSlider = document.createElement("input");
        sSlider.type = "range";
        sSlider.id = sId;
        sSlider.min = "1";
        sSlider.max = "5";
        sSlider.step = "1";
        sSlider.value = String(selState.speed);
        sSlider.addEventListener("input", () => {
          const val = Math.max(1, Math.min(5, Number(sSlider.value) || 3));
          selState.speed = val;
          sVal.textContent = t("native_rgb_speed_val", { val });
        });
        sBlock.append(sHead, sSlider);
        slidersWrap.appendChild(sBlock);
      }

      card.appendChild(slidersWrap);
    }

    // Apply button
    const applyBtn = document.createElement("button");
    applyBtn.type = "button";
    applyBtn.className = "f-btn primary full";
    applyBtn.textContent = t("native_rgb_apply_btn");
    applyBtn.addEventListener("click", async () => {
      const rgb = hexToRgb(selState.color) || { r: 255, g: 107, b: 0 };
      const brightness = Math.max(0, Math.min(100, Math.round(Number(selState.brightness) || 0)));
      const speed = Math.max(1, Math.min(5, Math.round(Number(selState.speed) || 3)));
      applyBtn.disabled = true;
      try {
        await invoke("apply_native_rgb", {
          deviceId: dev.id,
          mode: selState.mode,
          r: rgb.r,
          g: rgb.g,
          b: rgb.b,
          brightness,
          speed,
        });
        showToast(t("toast_native_rgb_applied", { name: modelName }));
      } catch (err) {
        showToast(t("toast_native_rgb_error", { name: modelName, err }));
      } finally {
        applyBtn.disabled = false;
      }
    });

    card.appendChild(applyBtn);
    frag.appendChild(card);
  });

  grid.replaceChildren(frag);
}

let peripheralScanInFlight = false;
async function loadDevicesTab() {
  if (peripheralScanInFlight) return;
  peripheralScanInFlight = true;
  const statusText = $("devicesStatusText");
  const nativeStatusText = $("nativeRgbStatusText");
  const refreshBtn = $("btnRefreshDevices");
  if (statusText) {
    statusText.textContent = t("devices_scanning");
    statusText.classList.remove("hidden");
  }
  if (nativeStatusText) nativeStatusText.classList.add("hidden");
  if (refreshBtn) refreshBtn.disabled = true;

  try {
    const [peripheralsRes, nativeRgbRes] = await Promise.allSettled([
      invoke("scan_connected_peripherals"),
      invoke("scan_native_rgb_devices"),
    ]);

    if (peripheralsRes.status === "fulfilled") {
      if (statusText) statusText.classList.add("hidden");
      renderConnectedPeripherals(peripheralsRes.value);
    } else {
      if (statusText) {
        statusText.textContent = t("devices_error", { err: peripheralsRes.reason });
        statusText.classList.remove("hidden");
      }
      if (!state.peripheralsLoaded) {
        renderConnectedPeripherals([]);
      }
    }

    if (nativeRgbRes.status === "fulfilled") {
      if (nativeStatusText) nativeStatusText.classList.add("hidden");
      renderNativeRgbDevices(nativeRgbRes.value);
    } else {
      if (nativeStatusText) {
        nativeStatusText.textContent = t("native_rgb_error", { err: nativeRgbRes.reason });
        nativeStatusText.classList.remove("hidden");
      }
      if (!state.nativeRgbLoaded) {
        renderNativeRgbDevices([]);
      }
    }
  } finally {
    peripheralScanInFlight = false;
    if (refreshBtn) refreshBtn.disabled = false;
  }
}

$("btnRefreshDevices").addEventListener("click", loadDevicesTab);

// --- Audio & Preferred Headset Selector (DocumentFragment) ---
function renderPreferredHeadsetOptions(devices) {
  const sel = $("settingPreferredHeadset");
  if (!sel) return;
  const savedId = state.preferredHeadsetId || "";
  const frag = document.createDocumentFragment();

  const autoOpt = document.createElement("option");
  autoOpt.value = "";
  autoOpt.textContent = t("preferred_headset_auto");
  frag.appendChild(autoOpt);

  const outputs = devices.filter((d) => d.kind === "output");
  const sorted = [...outputs].sort((a, b) => {
    const aScore = (a.is_headset || a.is_headset_match ? 0 : 1) * 2 + (a.is_default ? 0 : 1);
    const bScore = (b.is_headset || b.is_headset_match ? 0 : 1) * 2 + (b.is_default ? 0 : 1);
    return aScore - bScore;
  });

  let foundSaved = savedId === "";
  sorted.forEach((dev) => {
    const opt = document.createElement("option");
    opt.value = dev.id;
    opt.textContent = `${dev.is_headset || dev.is_headset_match ? "🎧 " : ""}${dev.name}`;
    if (dev.id === savedId) foundSaved = true;
    frag.appendChild(opt);
  });

  if (!foundSaved && savedId) {
    const missingOpt = document.createElement("option");
    missingOpt.value = savedId;
    missingOpt.textContent = `${t("preferred_headset_saved")} (${savedId.slice(0, 18)})`;
    frag.appendChild(missingOpt);
  }
  sel.replaceChildren(frag);
  sel.value = savedId;
}

function renderAudioDevices(devices) {
  const outList = $("audioOutputsList");
  const inList = $("audioInputsList");
  const outFrag = document.createDocumentFragment();
  const inFrag = document.createDocumentFragment();

  devices.forEach((dev) => {
    const item = document.createElement("div");
    item.className = `audio-item ${dev.is_headset_match ? "headset" : ""}`;

    const head = document.createElement("div");
    head.className = "audio-head";
    const nameSpan = document.createElement("span");
    nameSpan.textContent = `${dev.is_headset_match ? "🎧 " : ""}${dev.name}`;
    nameSpan.title = dev.name;
    head.appendChild(nameSpan);
    if (dev.is_default) {
      const defPill = document.createElement("span");
      defPill.className = "zone-pill";
      defPill.textContent = t("audio_default_pill");
      head.appendChild(defPill);
    } else if (dev.kind === "output") {
      const setDefBtn = document.createElement("button");
      setDefBtn.type = "button";
      setDefBtn.className = "f-btn ghost audio-set-default-btn";
      setDefBtn.textContent = t("audio_set_default_btn");
      setDefBtn.setAttribute("aria-label", t("audio_set_default_aria", { name: dev.name }));
      setDefBtn.addEventListener("click", async () => {
        try {
          await invoke("set_default_audio_output", { deviceId: dev.id });
          showToast(t("toast_audio_default_set", { name: dev.name }));
          await loadAudioDevices();
        } catch (err) {
          showToast(t("toast_audio_error", { err }));
        }
      });
      head.appendChild(setDefBtn);
    }

    const controls = document.createElement("div");
    controls.className = "audio-controls";
    const muteBtn = document.createElement("button");
    muteBtn.type = "button";
    muteBtn.className = "f-btn ghost";
    let muted = Boolean(dev.muted);
    const updateMuteBtn = () => {
      muteBtn.textContent = muted ? "🔇" : "🔊";
      muteBtn.setAttribute(
        "aria-label",
        t(muted ? "audio_unmute_aria" : "audio_mute_aria", { name: dev.name })
      );
    };
    updateMuteBtn();

    const volSlider = document.createElement("input");
    volSlider.type = "range";
    volSlider.min = "0";
    volSlider.max = "100";
    volSlider.value = String(dev.volume_percent);
    volSlider.setAttribute("aria-label", t("audio_vol_aria", { name: dev.name }));

    const lbl = document.createElement("span");
    lbl.className = "audio-vol-label";
    lbl.textContent = `${dev.volume_percent}%`;
    controls.append(muteBtn, volSlider, lbl);
    item.append(head, controls);

    let volTimer = null;
    volSlider.addEventListener("input", () => {
      const v = Number(volSlider.value);
      lbl.textContent = `${v}%`;
      clearTimeout(volTimer);
      volTimer = setTimeout(async () => {
        try {
          await invoke("set_audio_volume", { deviceId: dev.id, volumePercent: v });
        } catch (err) {
          showToast(t("toast_volume_error", { err }));
        }
      }, 35);
    });

    muteBtn.addEventListener("click", async () => {
      const nextMuted = !muted;
      try {
        await invoke("set_audio_mute", { deviceId: dev.id, muted: nextMuted });
        muted = nextMuted;
        updateMuteBtn();
      } catch (err) {
        showToast(t("toast_mute_error", { err }));
      }
    });

    (dev.kind === "output" ? outFrag : inFrag).appendChild(item);
  });

  outList.replaceChildren(outFrag);
  inList.replaceChildren(inFrag);
}

async function loadAudioDevices() {
  try {
    const devices = await invoke("list_audio_devices");
    state.audioDevices = devices;
    renderAudioDevices(devices);
    renderPreferredHeadsetOptions(devices);
    populateGameRuleAudioOutputs();
  } catch (err) {
    showToast(t("toast_audio_error", { err }));
  }
}

async function refreshHeadsetBatterySilent() {
  try {
    renderHeadsetBattery(await invoke("get_headset_battery"));
  } catch (_) {}
}

function renderMouseBattery(info) {
  if (!info) return;
  state.mouseBattery = info;
  const badge = $("badgeBattery");
  const detail = $("mouseBattDetail");
  const stEl = $("mouseBattState");

  if (info.percent !== null && info.percent !== undefined) {
    const isChg = info.state === "charging";
    const isFull = info.state === "full";
    const chg = isChg ? " ⚡" : "";
    const stateLabel = isChg
      ? t("mouse_batt_charging")
      : isFull
        ? t("mouse_batt_full")
        : t("mouse_batt_discharging");
    const color =
      info.percent <= 20 ? "var(--danger)" : info.percent <= 45 ? "var(--fusion)" : "var(--ok)";

    badge.textContent = `🔋 ${info.percent}%${chg}`;
    stEl.textContent = stateLabel;

    const pctStrong = document.createElement("strong");
    pctStrong.className = "num-readout";
    pctStrong.style.color = color;
    pctStrong.textContent = `${info.percent}%`;
    detail.replaceChildren(
      document.createTextNode(t("mouse_batt_detail_prefix")),
      pctStrong,
      document.createTextNode(` (${stateLabel})`)
    );
  } else if (info.connected) {
    badge.textContent = t("mouse_batt_waiting_pill");
    stEl.textContent = t("mouse_batt_connected_mode");
    detail.textContent = t("mouse_batt_connected_detail");
  } else {
    badge.textContent = t("mouse_batt_na_pill");
    stEl.textContent = t("mouse_disconnected");
    detail.textContent = t("mouse_batt_disconnected_detail");
  }

  syncMouseTileUI();
}

function renderHeadsetBattery(info) {
  if (!info) return;
  state.headsetBattery = info;
  const badge = $("badgeHeadsetBatt");
  const status = $("headsetBattStatus");
  const sub = $("lblAudioTileSub");
  const connType =
    info.connection_type || (info.source === "usb_hid" ? "2.4GHz USB HID" : "Bluetooth");

  if (info.detected && info.percent !== null && info.percent !== undefined) {
    const dev = info.device_name || t("audio_header_default");
    const isChg = Boolean(info.is_charging);
    const chgIcon = isChg ? " ⚡" : "";
    badge.textContent = `🔋 ${info.percent}%${chgIcon}`;
    sub.textContent = t("audio_tile_sub_bt", {
      percent: info.percent,
      conn: connType,
      chg: chgIcon,
    });
    const devStrong = document.createElement("strong");
    devStrong.textContent = dev;
    const pctStrong = document.createElement("strong");
    pctStrong.className = "num-readout";
    pctStrong.style.color = info.percent <= 20 && !isChg ? "var(--danger)" : "var(--ok)";
    pctStrong.textContent = `${info.percent}%`;
    const parts = [
      devStrong,
      document.createTextNode(t("audio_batt_charge_word")),
      pctStrong,
    ];
    if (isChg) {
      parts.push(document.createTextNode(` (${t("audio_batt_charging")})`));
    }
    parts.push(document.createTextNode(` · ${connType}`));
    parts.push(document.createTextNode(t("audio_batt_detail_suffix")));
    status.replaceChildren(...parts);
  } else if (info.detected && info.is_charging) {
    // Handles headsets (e.g. HyperX Cloud Alpha/Flight) reporting charging with unknown %
    const dev = info.device_name || t("audio_header_default");
    const chgBadge = t("audio_batt_charging_badge");
    badge.textContent = chgBadge;
    sub.textContent = t("audio_tile_sub_charging", { conn: connType });
    const devStrong = document.createElement("strong");
    devStrong.textContent = dev;
    const chgStrong = document.createElement("strong");
    chgStrong.style.color = "var(--warn)";
    chgStrong.textContent = chgBadge;
    status.replaceChildren(
      devStrong,
      document.createTextNode(" — "),
      chgStrong,
      document.createTextNode(` · ${connType}`),
      document.createTextNode(t("audio_batt_detail_suffix"))
    );
  } else {
    badge.textContent = t("audio_batt_no_data");
    sub.textContent = t("audio_tile_sub_wasapi");
    status.textContent = t("audio_batt_not_found");
  }

  if (state.presence) {
    syncPresenceUI(state.presence);
  }
}

$("btnRefreshAudio").addEventListener("click", () => {
  Promise.allSettled([
    loadAudioDevices(),
    loadAppAudioSessions(),
    refreshMicMuteStatus(),
    refreshHeadsetBatterySilent(),
  ]);
});

$("btnCheckHeadsetBatt").addEventListener("click", async () => {
  try {
    const info = await invoke("get_headset_battery");
    renderHeadsetBattery(info);
    if (info.detected && info.percent !== null && info.percent !== undefined) {
      showToast(t("toast_headset_batt", { percent: info.percent }));
    } else if (info.detected && info.is_charging) {
      showToast(t("toast_headset_batt_charging"));
    } else {
      showToast(t("toast_headset_batt_missing"));
    }
  } catch (err) {
    showToast(t("toast_error", { err }));
  }
});

$("btnTestBattNotif").addEventListener("click", async () => {
  try {
    await invoke("test_low_battery_notification");
    showToast(t("toast_test_notif_sent"));
  } catch (err) {
    showToast(t("toast_notif_error", { err }));
  }
});

// --- OpenRGB & Sync All (DocumentFragment) ---
function renderOpenRgbUI(status) {
  const host = $("openrgbHost").value.trim() || "127.0.0.1";
  const port = Number($("openrgbPort").value) || 6742;

  $("dotOpenRgb").classList.toggle("online", Boolean(status.connected));
  $("badgeOpenRgb").textContent = status.connected ? status.message : t("openrgb_disconnected");
  $("badgeOpenRgb").classList.toggle("online", Boolean(status.connected));

  const list = $("openrgbList");
  if (!status.connected || !status.devices || status.devices.length === 0) {
    if (status.message) {
      const p = document.createElement("p");
      p.className = "muted-text";
      p.textContent = status.message;
      list.replaceChildren(p);
    } else {
      list.replaceChildren();
    }
    return;
  }

  const frag = document.createDocumentFragment();
  status.devices.forEach((dev) => {
    const row = document.createElement("div");
    row.className = "openrgb-item";
    const head = document.createElement("div");
    head.className = "audio-head";
    const title = document.createElement("span");
    title.textContent = `${dev.name} `;
    const typeSpan = document.createElement("span");
    typeSpan.className = "muted-text";
    typeSpan.textContent = `(${dev.device_type})`;
    title.appendChild(typeSpan);

    const actions = document.createElement("div");
    actions.className = "inline-form";
    const solidBtn = document.createElement("button");
    solidBtn.type = "button";
    solidBtn.className = "f-btn ghost";
    solidBtn.textContent = t("openrgb_color1_btn");
    const splitBtn = document.createElement("button");
    splitBtn.type = "button";
    splitBtn.className = "f-btn primary";
    splitBtn.textContent = t("openrgb_split_btn");
    actions.append(solidBtn, splitBtn);
    head.append(title, actions);
    row.appendChild(head);

    solidBtn.addEventListener("click", async () => {
      try {
        await invoke("set_openrgb_color", {
          host,
          port,
          deviceIndex: dev.index,
          ledCount: dev.led_count,
          color: state.kb.color,
        });
        showToast(t("toast_openrgb_applied", { name: dev.name }));
      } catch (err) {
        showToast(t("toast_openrgb_error", { err }));
      }
    });
    splitBtn.addEventListener("click", async () => {
      try {
        await invoke("set_openrgb_split_color", {
          host,
          port,
          deviceIndex: dev.index,
          ledCount: dev.led_count,
          color1: state.kb.color,
          color2: state.kb.color2,
        });
        showToast(t("toast_openrgb_split", { name: dev.name }));
      } catch (err) {
        showToast(t("toast_openrgb_error", { err }));
      }
    });
    frag.appendChild(row);
  });
  list.replaceChildren(frag);
}

async function scanOpenRgb() {
  const host = $("openrgbHost").value.trim() || "127.0.0.1";
  const port = Number($("openrgbPort").value) || 6742;
  try {
    const status = await invoke("scan_openrgb", { host, port });
    state.openrgb = status;
    renderOpenRgbUI(status);
  } catch (err) {
    showToast(t("toast_openrgb_error", { err }));
  }
}

$("btnScanOpenRgb").addEventListener("click", scanOpenRgb);

$("btnSyncAll").addEventListener("click", async () => {
  try {
    const res = await invoke("sync_all_rgb", {
      color: state.kb.color,
      color2: state.kb.color2,
      effect: state.kb.effect,
    });
    showToast(res.details.join(" · ") || t("toast_synced"));
  } catch (err) {
    showToast(t("toast_error", { err }));
  }
});

// --- Hotkey Editor (6 Actions, Interactive Recording & Live Status) ---
const HOTKEY_ACTIONS = [
  { key: "brightness_up", labelKey: "hotkey_action_brightness_up" },
  { key: "brightness_down", labelKey: "hotkey_action_brightness_down" },
  { key: "toggle_backlight", labelKey: "hotkey_action_toggle_backlight" },
  { key: "toggle_overlay", labelKey: "hotkey_action_toggle_overlay" },
  { key: "toggle_mic_mute", labelKey: "hotkey_action_toggle_mic_mute" },
  { key: "cycle_audio_output", labelKey: "hotkey_action_cycle_audio_output" },
];

function updateSidebarHotkeysUI() {
  const brightEl = $("sidebarHotkeyBright");
  const toggleEl = $("sidebarHotkeyToggle");
  const b = state.hotkeyBindings || {};
  if (brightEl) {
    const up = (b.brightness_up || "").trim();
    const down = (b.brightness_down || "").trim();
    if (up && down) {
      const upParts = up.split("+");
      const downParts = down.split("+");
      const upKey = upParts[upParts.length - 1];
      const downKey = downParts[downParts.length - 1];
      const upMod = upParts.slice(0, -1).join("+");
      const downMod = downParts.slice(0, -1).join("+");
      brightEl.textContent = upMod && upMod === downMod ? `${upMod}+${upKey}/${downKey}` : `${up} / ${down}`;
    } else {
      brightEl.textContent = up || down || t("hotkey_disabled");
    }
  }
  if (toggleEl) {
    toggleEl.textContent = (b.toggle_backlight || "").trim() || t("hotkey_disabled");
  }
}

function keyEventToShortcutString(e) {
  const modNames = new Set(["Control", "Alt", "Shift", "Meta", "OS"]);
  if (modNames.has(e.key)) return null;
  const mods = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (!mods.length) return null;

  const code = e.code || "";
  let keyToken = "";
  if (/^Key([A-Z])$/.test(code)) {
    keyToken = code.slice(3);
  } else if (/^Digit([0-9])$/.test(code)) {
    keyToken = code.slice(5);
  } else if (/^F([1-9]|1[0-2])$/.test(code)) {
    keyToken = code;
  } else {
    const specialMap = new Map([
      ["ArrowUp", "Up"],
      ["ArrowDown", "Down"],
      ["ArrowLeft", "Left"],
      ["ArrowRight", "Right"],
      ["Space", "Space"],
      ["Insert", "Insert"],
      ["Home", "Home"],
      ["End", "End"],
      ["PageUp", "PageUp"],
      ["PageDown", "PageDown"],
    ]);
    keyToken = specialMap.get(code) || "";
  }
  if (!keyToken) return null;
  return `${mods.join("+")}+${keyToken}`;
}

async function commitHotkeyBindings(nextBindings, toastMsg) {
  try {
    const statuses = await invoke("update_hotkey_bindings", { bindings: nextBindings });
    state.hotkeyBindings = { ...nextBindings };
    state.hotkeyStatus = Array.isArray(statuses) ? statuses : [];
    renderHotkeyStatus(state.hotkeyStatus);
    updateSidebarHotkeysUI();
    if (toastMsg) showToast(toastMsg);
  } catch (err) {
    showToast(t("toast_hotkey_error", { err }));
  }
}

function renderHotkeyStatus(items) {
  const list = $("hotkeyStatusList");
  if (!list) return;
  const statusMap = new Map();
  (Array.isArray(items) ? items : []).forEach((hk) => {
    if (hk && hk.action) statusMap.set(hk.action, hk);
  });

  const frag = document.createDocumentFragment();
  HOTKEY_ACTIONS.forEach(({ key, labelKey }) => {
    const hk = statusMap.get(key) || null;
    const shortcut = String(
      state.hotkeyBindings?.[key] ?? (hk ? hk.shortcut : "") ?? ""
    ).trim();
    const isDisabled = shortcut.length === 0;
    const isRegistered = Boolean(!isDisabled && hk && hk.registered);
    const isConflict = Boolean(!isDisabled && hk && !hk.registered);
    const isRecording = state.recordingHotkeyAction === key;

    const row = document.createElement("div");
    row.className = `hotkey-editor-row ${isRegistered ? "is-active" : isConflict ? "is-conflict" : ""}`;
    if (hk?.error) row.title = hk.error;

    const left = document.createElement("div");
    left.className = "hotkey-editor-left";
    const dot = document.createElement("span");
    dot.className = "hotkey-editor-dot";
    dot.setAttribute("aria-hidden", "true");
    const lbl = document.createElement("span");
    lbl.className = "hotkey-editor-label";
    lbl.textContent = t(labelKey);
    left.append(dot, lbl);

    const right = document.createElement("div");
    right.className = "hotkey-editor-right";

    const code = document.createElement("code");
    code.className = "hotkey-shortcut-code";
    code.setAttribute("translate", "no");
    code.textContent = isDisabled ? "—" : shortcut;

    const stateSpan = document.createElement("span");
    stateSpan.className = "hotkey-state-pill";
    stateSpan.textContent = isDisabled
      ? t("hotkey_disabled")
      : isRegistered
        ? t("hotkey_active")
        : t("hotkey_conflict");

    const recBtn = document.createElement("button");
    recBtn.type = "button";
    recBtn.className = `f-btn ghost hotkey-rec-btn ${isRecording ? "is-recording" : ""}`;
    recBtn.textContent = isRecording ? t("hotkey_recording_btn") : t("hotkey_record_btn");
    recBtn.setAttribute("aria-label", t("hotkey_record_aria", { action: t(labelKey) }));
    recBtn.addEventListener("click", () => {
      state.recordingHotkeyAction = isRecording ? null : key;
      renderHotkeyStatus(state.hotkeyStatus);
    });

    const clearBtn = document.createElement("button");
    clearBtn.type = "button";
    clearBtn.className = "f-btn ghost hotkey-clear-btn";
    clearBtn.textContent = t("hotkey_clear_btn");
    clearBtn.title = t("hotkey_clear_aria", { action: t(labelKey) });
    clearBtn.setAttribute("aria-label", t("hotkey_clear_aria", { action: t(labelKey) }));
    clearBtn.disabled = isDisabled;
    clearBtn.addEventListener("click", async () => {
      state.recordingHotkeyAction = null;
      const next = { ...state.hotkeyBindings, [key]: "" };
      await commitHotkeyBindings(next, t("toast_hotkey_cleared"));
    });

    right.append(code, stateSpan, recBtn, clearBtn);
    row.append(left, right);
    frag.appendChild(row);
  });

  list.replaceChildren(frag);
  updateSidebarHotkeysUI();
}

document.addEventListener(
  "keydown",
  async (e) => {
    const actionKey = state.recordingHotkeyAction;
    if (!actionKey) return;
    if (e.key === "Escape") return; // Handled by Escape listener
    const shortcut = keyEventToShortcutString(e);
    e.preventDefault();
    e.stopPropagation();
    if (!shortcut) return;
    state.recordingHotkeyAction = null;
    const next = { ...state.hotkeyBindings, [actionKey]: shortcut };
    await commitHotkeyBindings(next, t("toast_hotkey_saved", { shortcut }));
  },
  true
);

$("btnResetHotkeys").addEventListener("click", async () => {
  state.recordingHotkeyAction = null;
  try {
    const res = await invoke("reset_hotkey_bindings");
    if (Array.isArray(res) && res.length === 2) {
      state.hotkeyBindings = res[0] || state.hotkeyBindings;
      state.hotkeyStatus = Array.isArray(res[1]) ? res[1] : [];
    }
    renderHotkeyStatus(state.hotkeyStatus);
    updateSidebarHotkeysUI();
    showToast(t("toast_hotkeys_reset"));
  } catch (err) {
    showToast(t("toast_hotkey_error", { err }));
  }
});

// --- System Model, Motherboard Stage & Presence Sync ---
function resolveMainVisualMode() {
  if (state.motherboard?.detected) {
    if (!state.presence.tuf_connected) return "motherboard";
    if (state.mainVisualUserOverride) return state.mainVisualMode;
    return "motherboard";
  }
  return "keyboard";
}

function renderMainStageVisual() {
  const mode = resolveMainVisualMode();
  state.mainVisualMode = mode;

  const mbOn = Boolean(state.motherboard?.detected);
  const tufOn = Boolean(state.presence.tuf_connected);
  const hasOtherNative = Boolean(
    state.presence.motospeed_connected ||
    state.presence.mouse_connected ||
    state.presence.bloody_connected
  );

  const mbWrap = $("mbVisualWrap");
  const kbWrap = $("kbVisualWrap");
  if (mbWrap) mbWrap.classList.toggle("hidden", mode !== "motherboard");
  if (kbWrap) kbWrap.classList.toggle("hidden", mode !== "keyboard");

  const viewToggle = $("stageViewToggle");
  if (viewToggle) {
    viewToggle.classList.toggle("hidden", !(mbOn && tufOn));
  }
  document.querySelectorAll("#stageViewToggle .stage-view-btn").forEach((btn) => {
    const active = btn.dataset.view === mode;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-pressed", active ? "true" : "false");
  });

  const icoMb = $("icoMainTileMb");
  const icoKb = $("icoMainTileKb");
  if (icoMb) icoMb.classList.toggle("hidden", mode !== "motherboard");
  if (icoKb) icoKb.classList.toggle("hidden", mode !== "keyboard");

  const silkText = $("mbSilkscreenText");
  if (silkText && state.motherboard?.display_name) {
    const label = state.motherboard.display_name.trim().toUpperCase();
    silkText.textContent = label.length > 34 ? `${label.slice(0, 32)}..` : label;
  }

  const tileLbl = $("lblKbTile");
  const tileSub = $("lblKbTileSub");
  const headerTitle = $("kbModelTitle");
  const headerCode = $("kbModelCode");
  const badge = $("badgeTuf");
  const dot = $("dotTuf");
  const tile = $("tileTuf");
  const zoneNote = $("tufZoneNote");

  if (mode === "motherboard" && state.motherboard) {
    const display = state.motherboard.display_name || t("mb_tile_default");
    const shortName = state.motherboard.short_name || display;
    if (tileLbl) {
      tileLbl.textContent = shortName;
      tileLbl.title = display;
    }
    if (headerTitle) headerTitle.textContent = display;

    let codeText = "";
    if (state.motherboard.is_laptop) {
      codeText = state.systemModel?.model_code || "";
    } else {
      const mfg = String(state.motherboard.manufacturer || "").trim();
      if (mfg && !display.toLowerCase().includes(mfg.toLowerCase())) {
        codeText = mfg;
      } else {
        codeText = t("mb_badge_desktop");
      }
    }
    if (headerCode) {
      headerCode.textContent = codeText;
      headerCode.classList.toggle("hidden", !codeText);
    }

    if (tileSub) tileSub.textContent = tufOn ? t("kb_tile_sub_asus") : t("mb_tile_sub");
    if (badge) {
      badge.textContent = tufOn ? t("tuf_connected") : t("mb_detected_badge");
      badge.classList.toggle("online", tufOn || mbOn);
    }
    if (dot) dot.classList.toggle("online", tufOn || mbOn);
    if (tile) tile.classList.toggle("is-dimmed", !(tufOn || mbOn) && hasOtherNative);
    if (zoneNote) zoneNote.classList.toggle("hidden", !tufOn);
  } else {
    const shortName = state.systemModel?.short_name || t("kb_tile_default");
    const displayName = state.systemModel?.display_name || t("kb_model_default");
    if (tileLbl) {
      tileLbl.textContent = shortName;
      tileLbl.title = shortName;
    }
    if (headerTitle) headerTitle.textContent = displayName;
    if (headerCode) {
      if (state.systemModel?.model_code) {
        headerCode.textContent = state.systemModel.model_code;
        headerCode.classList.remove("hidden");
      } else {
        headerCode.classList.add("hidden");
      }
    }
    if (tileSub) tileSub.textContent = tufOn ? t("kb_tile_sub_asus") : t("kb_tile_sub_no_acpi");
    if (badge) {
      badge.textContent = tufOn ? t("tuf_connected") : t("tuf_disconnected");
      badge.classList.toggle("online", tufOn);
    }
    if (dot) dot.classList.toggle("online", tufOn);
    if (tile) tile.classList.toggle("is-dimmed", !tufOn && hasOtherNative);
    if (zoneNote) zoneNote.classList.toggle("hidden", !tufOn);
  }
}

function renderSystemModel(model) {
  if (!model) return;
  state.systemModel = model;
  renderMainStageVisual();
}

function syncPresenceUI(presence) {
  if (!presence) return;
  const prevGpOn = Boolean(state.presence.gamepad_connected);
  const nextGpOn =
    typeof presence.gamepad_connected === "boolean"
      ? presence.gamepad_connected
      : prevGpOn;
  const nextGpCount =
    typeof presence.gamepad_count === "number"
      ? presence.gamepad_count
      : state.presence.gamepad_count || 0;

  state.presence = {
    ...presence,
    gamepad_connected: nextGpOn,
    gamepad_count: nextGpCount,
  };

  if (prevGpOn && !nextGpOn) {
    state.gamepad.devices = [];
    state.gamepad.lastState.connected = false;
    state.gamepad.lastState.device = null;
    renderGamepadDeviceSelect();
  }

  const tufOn = Boolean(state.presence.tuf_connected);
  const mbOn = Boolean(state.motherboard?.detected);
  const motoOn = Boolean(state.presence.motospeed_connected);
  const mouseOn = Boolean(state.presence.mouse_connected);
  const bloodyOn = Boolean(state.presence.bloody_connected);

  renderMainStageVisual();
  renderAsusChargeLimitUI();
  if (state.platform === "macos") {
    const pwrCard = $("powerStatesCard");
    if (pwrCard) pwrCard.classList.toggle("hidden", !tufOn);
  }
  syncGamepadVisibility();
  syncGamepadTileUI();

  // Mouse tile stays ALWAYS visible (Attack Shark or Universal Windows Native)
  syncMouseTileUI();

  $("dotMotospeed").classList.toggle("online", motoOn);
  const motoName = state.presence.motospeed_model || t("moto_tile_default");
  $("lblMotospeedTile").textContent = motoName;
  $("lblMotospeedTile").title = motoName;
  const hideMoto = state.hideDisconnected && !motoOn;
  $("navMotospeed").classList.toggle("hidden", hideMoto);
  if (hideMoto && $("panel-motospeed").classList.contains("active")) {
    setActiveTab(tufOn || mbOn ? "keyboard" : mouseOn ? "mouse" : bloodyOn ? "bloody" : "hub");
  }

  $("dotBloody").classList.toggle("online", bloodyOn);
  const hideBloody = state.hideDisconnected && !bloodyOn;
  $("tileBloody").classList.toggle("hidden", hideBloody);
  if (hideBloody && $("tab-bloody").classList.contains("active")) {
    setActiveTab(tufOn || mbOn ? "keyboard" : motoOn ? "motospeed" : mouseOn ? "mouse" : "hub");
  }

  const headsetOn = Boolean(
    state.presence.headset_name || (state.headsetBattery && state.headsetBattery.detected)
  );
  $("dotAudio").classList.toggle("online", headsetOn);
  $("tileAudio").classList.toggle("hidden", !headsetOn);
  if (!headsetOn && $("tab-audio").classList.contains("active")) {
    setActiveTab(
      tufOn || mbOn ? "keyboard" : motoOn ? "motospeed" : mouseOn ? "mouse" : bloodyOn ? "bloody" : "hub"
    );
  }

  if (state.presence.headset_name) {
    const clean = state.presence.headset_name
      .replace(/^Headphones\s*\((.+)\)$/i, "$1")
      .replace(/^Headset\s*\((.+)\)$/i, "$1")
      .trim();
    $("lblAudioTile").textContent = clean;
    $("lblAudioTile").title = clean;
    $("audioHeaderTitle").textContent = t("audio_header_named", { name: clean });
    const isGt808 = /gt808|onikuma/i.test(state.presence.headset_name);
    $("gt808InfoBanner").classList.toggle("hidden", !isGt808);
  } else if (state.headsetBattery && state.headsetBattery.detected && state.headsetBattery.device_name) {
    const clean = state.headsetBattery.device_name.trim();
    $("lblAudioTile").textContent = clean;
    $("lblAudioTile").title = clean;
    $("audioHeaderTitle").textContent = t("audio_header_named", { name: clean });
    $("gt808InfoBanner").classList.toggle("hidden", !/gt808|onikuma/i.test(clean));
  } else {
    $("lblAudioTile").textContent = t("audio_tile_default");
    $("lblAudioTile").title = t("audio_tile_default");
    $("audioHeaderTitle").textContent = t("audio_header_default");
    $("gt808InfoBanner").classList.add("hidden");
  }
}

function chooseSmartStartupTab(overview) {
  if (overview.tuf_connected || overview.motherboard?.detected) return "keyboard";
  if (overview.motospeed_connected) return "motospeed";
  if (overview.mouse_connected) return "mouse";
  if (overview.bloody_connected) return "bloody";
  return "hub";
}

// --- Preferences ---
async function savePrefs(options = {}) {
  state.hideDisconnected = $("prefHideDisconnected").checked;
  const lang = $("prefLanguage").value;
  const theme = $("prefTheme").value;
  const preferredHeadsetId = $("settingPreferredHeadset")
    ? $("settingPreferredHeadset").value
    : state.preferredHeadsetId;
  const checkUpdatesOnStartup = $("settingCheckUpdatesOnStartup")
    ? $("settingCheckUpdatesOnStartup").checked
    : true;
  state.preferredHeadsetId = preferredHeadsetId;
  state.config = { ...(state.config || {}), check_updates_on_startup: checkUpdatesOnStartup };

  if (options.explicitLangChange) {
    try {
      localStorage.setItem(LANG_OVERRIDE_KEY, "1");
    } catch (_) {}
  }

  applyTheme(theme);
  await applyLanguage(lang, true);
  try {
    await invoke("update_app_preferences", {
      minimizeToTray: $("prefMinimizeTray").checked,
      restoreOnStartup: $("prefRestoreStartup").checked,
      hideDisconnected: state.hideDisconnected,
      headsetLowBatteryNotify: $("prefHeadsetLowNotify").checked,
      headsetLowBatteryThreshold: Number($("prefHeadsetLowThreshold").value) || 20,
      showTaskbarWidget: $("prefShowWidget").checked,
      taskbarStripEnabled: $("prefTaskbarStrip").checked,
      taskbarStripShowBtExtras: $("prefTaskbarStripBtExtras").checked,
      taskbarStripShowLaptop: $("prefTaskbarStripLaptop").checked,
      taskbarStripBg: $("prefTaskbarStripBg") ? $("prefTaskbarStripBg").value : "dark",
      resetTaskbarStripPos: Boolean(options.resetStripPos),
      taskbarStripShowMicMute: $("prefTaskbarStripMicMute")
        ? $("prefTaskbarStripMicMute").checked
        : true,
      telemetryOverlayEnabled: $("prefTelemetryOverlay")
        ? $("prefTelemetryOverlay").checked
        : false,
      taskbarStripShowCpuRam: $("prefTelemetryCpuRam")
        ? $("prefTelemetryCpuRam").checked
        : false,
      taskbarStripShowGpuTemp: $("prefTelemetryGpuTemp")
        ? $("prefTelemetryGpuTemp").checked
        : false,
      telemetryOverlayBg: $("prefTelemetryBg") ? $("prefTelemetryBg").value : "dark",
      resetTelemetryPos: Boolean(options.resetTelemetryPos),
      checkUpdatesOnStartup,
      language: lang,
      theme: theme,
      preferredHeadsetId: preferredHeadsetId,
    });
    const presence = await invoke("get_presence");
    syncPresenceUI(presence);
    if (options.headsetChanged) {
      await refreshHeadsetBatterySilent();
    }
    showToast(t("toast_prefs_saved"));
  } catch (err) {
    showToast(t("toast_error", { err }));
  }
}

$("prefAutostart").addEventListener("change", async () => {
  const enabled = $("prefAutostart").checked;
  try {
    await invoke("set_autostart", { enabled });
    showToast(enabled ? t("toast_autostart_on") : t("toast_autostart_off"));
  } catch (err) {
    showToast(t("toast_autostart_error", { err }));
  }
});

// --- Open Logs Folder ---
$("btnOpenLogs").addEventListener("click", async () => {
  try {
    await invoke("open_logs_folder");
    showToast(t("toast_logs_opened"));
  } catch (err) {
    showToast(t("toast_logs_error", { err }));
  }
});

// --- OTA Updates ---
let startupUpdateCheckDone = false;
let startupUpdateTimer = null;

function normalizeVersionLabel(raw) {
  return String(raw || "").trim().replace(/^v+/i, "");
}

function syncSettingsUpdateBadge() {
  const settingsBtn = $("btnTabSettings");
  if (!settingsBtn) return;
  if (state.updateAvailable) {
    settingsBtn.classList.add("has-update");
    const label = state.latestVersion
      ? t("settings_update_badge_tooltip", { version: state.latestVersion })
      : t("settings_title_tooltip");
    settingsBtn.setAttribute("title", label);
    settingsBtn.setAttribute("aria-label", label);
  } else {
    settingsBtn.classList.remove("has-update");
    settingsBtn.setAttribute("title", t("settings_title_tooltip"));
    settingsBtn.setAttribute("aria-label", t("settings_aria"));
  }
}

async function runUpdateCheck(silent = false) {
  const msg = $("updateStatusMsg");
  if (!silent && msg) {
    msg.classList.remove("hidden");
    msg.textContent = t("toast_checking_updates");
  }
  try {
    const res = await invoke("check_updates");
    if (!res) return;
    const isAvailable = res.update_available === true;
    const version = normalizeVersionLabel(res.latest_version);

    state.updateAvailable = isAvailable;
    state.latestVersion = isAvailable ? version : "";
    state.latestReleaseUrl = res.release_url || state.latestReleaseUrl;
    state.latestDownloadUrl = res.download_url || null;
    syncSettingsUpdateBadge();

    const installBtn = $("btnOpenUpdate");
    const releaseBtn = $("btnOpenRelease");
    if (installBtn) installBtn.classList.toggle("hidden", !isAvailable);
    if (releaseBtn) releaseBtn.classList.toggle("hidden", !isAvailable || !state.latestReleaseUrl);

    if (isAvailable) {
      if (msg) {
        msg.classList.remove("hidden");
        msg.textContent =
          res.message || (version ? t("toast_update_available", { version }) : "");
      }
      showToast(
        version
          ? t("toast_update_available", { version })
          : t("toast_update_available_hint", { msg: res.message || "" })
      );
    } else if (!silent) {
      if (msg) {
        msg.classList.remove("hidden");
        msg.textContent = res.message;
      }
      showToast(res.message);
    }
  } catch (err) {
    if (!silent && msg) msg.textContent = t("toast_error", { err });
  }
}

$("btnCheckUpdates").addEventListener("click", () => runUpdateCheck(false));

const btnOpenRelease = $("btnOpenRelease");
if (btnOpenRelease) {
  btnOpenRelease.addEventListener("click", () => {
    if (state.latestReleaseUrl) {
      invoke("open_release_url", { url: state.latestReleaseUrl }).catch(() => {});
    }
  });
}

$("btnOpenUpdate").addEventListener("click", async () => {
  const btn = $("btnOpenUpdate");
  const msg = $("updateStatusMsg");
  if (!state.latestDownloadUrl) {
    invoke("open_release_url", { url: state.latestReleaseUrl }).catch(() => {});
    return;
  }
  btn.disabled = true;
  msg.classList.remove("hidden");
  msg.textContent = t("toast_ota_downloading");
  showToast(t("toast_ota_downloading"));
  try {
    await invoke("install_ota_update");
  } catch (err) {
    btn.disabled = false;
    const errStr = String(err || "");
    const isProtectedDir = errStr.includes("PROTECTED_DIR:");
    const isChecksumErr = /sha-?256|checksum/i.test(errStr);
    const displayMsg = isProtectedDir
      ? t("toast_ota_protected_dir")
      : isChecksumErr
        ? t("toast_ota_no_checksum")
        : t("toast_ota_error", { err: errStr });
    msg.textContent = displayMsg;
    showToast(displayMsg);
  }
});

$("prefMinimizeTray").addEventListener("change", () => savePrefs());
$("prefRestoreStartup").addEventListener("change", () => savePrefs());
$("prefHideDisconnected").addEventListener("change", () => savePrefs());
$("prefHeadsetLowNotify").addEventListener("change", () => savePrefs());
$("prefHeadsetLowThreshold").addEventListener("change", () => savePrefs());
$("prefShowWidget").addEventListener("change", () => savePrefs());
$("prefTaskbarStrip").addEventListener("change", () => savePrefs());
$("prefTaskbarStripBg").addEventListener("change", () => savePrefs());
$("btnResetStripPos").addEventListener("click", () => savePrefs({ resetStripPos: true }));
$("prefTaskbarStripBtExtras").addEventListener("change", () => savePrefs());
$("prefTaskbarStripLaptop").addEventListener("change", () => savePrefs());
$("prefTaskbarStripMicMute").addEventListener("change", () => savePrefs());
$("prefTelemetryOverlay").addEventListener("change", () => savePrefs());
$("prefTelemetryGpuTemp").addEventListener("change", () => savePrefs());
$("prefTelemetryCpuRam").addEventListener("change", () => savePrefs());
$("prefTelemetryBg").addEventListener("change", () => savePrefs());
$("btnResetTelemetryPos").addEventListener("click", () => savePrefs({ resetTelemetryPos: true }));
$("settingCheckUpdatesOnStartup").addEventListener("change", () => savePrefs());
$("prefLanguage").addEventListener("change", () => savePrefs({ explicitLangChange: true }));
$("prefTheme").addEventListener("change", () => savePrefs());
$("settingPreferredHeadset").addEventListener("change", () => savePrefs({ headsetChanged: true }));

// =========================================================================
// DeviceHUB v1.0.0 Features
// =========================================================================

// --- 1. ASUS Laptop Battery Charge Limit ---
function renderAsusChargeLimitUI() {
  const card = $("asusChargeLimitCard");
  if (!card) return;
  const show =
    state.platform !== "macos" &&
    Boolean(state.presence?.tuf_connected && state.motherboard?.is_laptop);
  card.classList.toggle("hidden", !show);
  if (!show) return;

  const limit = state.batteryChargeLimit;
  const badge = $("badgeAsusChargeLimit");
  if (badge) {
    badge.textContent =
      typeof limit === "number"
        ? t("asus_charge_limit_badge", { limit })
        : t("asus_charge_limit_default");
  }
  document.querySelectorAll("#asusChargeLimitGroup button").forEach((btn) => {
    btn.classList.toggle("active", typeof limit === "number" && Number(btn.dataset.val) === limit);
  });
}

document.querySelectorAll("#asusChargeLimitGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const limit = Number(btn.dataset.val);
    try {
      const applied = await invoke("set_asus_charge_limit", { limit });
      state.batteryChargeLimit = typeof applied === "number" ? applied : limit;
      renderAsusChargeLimitUI();
      showToast(t("toast_charge_limit_set", { limit: state.batteryChargeLimit }));
    } catch (err) {
      showToast(t("toast_charge_limit_error", { err }));
    }
  });
});

// --- 2. Audio Quick Actions & Per-App Volume Mixer ---
function renderMicMuteUI() {
  const btn = $("btnToggleMicMute");
  if (!btn) return;
  const muted = Boolean(state.micMuted);
  btn.classList.toggle("is-muted", muted);
  btn.setAttribute("aria-pressed", muted ? "true" : "false");
  btn.textContent = muted ? t("audio_mic_muted_btn") : t("audio_mic_mute_btn");
}

async function refreshMicMuteStatus() {
  try {
    state.micMuted = Boolean(await invoke("get_mic_mute_status"));
    renderMicMuteUI();
  } catch (_) {}
}

$("btnCycleAudioOutput").addEventListener("click", async () => {
  try {
    const dev = await invoke("cycle_default_audio_output");
    if (dev?.name) {
      showToast(t("toast_audio_switched", { name: dev.name }));
    }
    await loadAudioDevices();
  } catch (err) {
    showToast(t("toast_audio_error", { err }));
  }
});

$("btnToggleMicMute").addEventListener("click", async () => {
  try {
    const muted = Boolean(await invoke("toggle_mic_mute"));
    state.micMuted = muted;
    renderMicMuteUI();
    showToast(muted ? t("toast_mic_muted") : t("toast_mic_unmuted"));
  } catch (err) {
    showToast(t("toast_audio_error", { err }));
  }
});

function renderAppAudioSessions(sessions) {
  const list = $("appAudioMixerList");
  const empty = $("appAudioMixerEmpty");
  if (!list) return;
  const rows = Array.isArray(sessions) ? sessions : [];
  if (empty) empty.classList.toggle("hidden", rows.length > 0);
  if (!rows.length) {
    list.replaceChildren();
    return;
  }

  const frag = document.createDocumentFragment();
  rows.forEach((sess) => {
    const row = document.createElement("div");
    row.className = "audio-mixer-row";

    const meta = document.createElement("div");
    meta.className = "audio-mixer-meta";
    const title = document.createElement("strong");
    title.textContent = sess.display_name || sess.exe_name || t("audio_mixer_system");
    title.title = title.textContent;
    const sub = document.createElement("small");
    sub.textContent = sess.is_system ? t("audio_mixer_system") : sess.exe_name || `PID ${sess.pid}`;
    meta.append(title, sub);

    const controls = document.createElement("div");
    controls.className = "audio-controls";

    let muted = Boolean(sess.muted);
    const muteBtn = document.createElement("button");
    muteBtn.type = "button";
    muteBtn.className = "f-btn ghost";
    const updateAppMuteBtn = () => {
      muteBtn.textContent = muted ? "🔇" : "🔊";
      muteBtn.setAttribute(
        "aria-label",
        t(muted ? "audio_mixer_unmute_aria" : "audio_mixer_mute_aria", {
          name: title.textContent,
        })
      );
    };
    updateAppMuteBtn();

    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = "0";
    slider.max = "100";
    slider.value = String(Math.max(0, Math.min(100, Number(sess.volume) || 0)));
    slider.setAttribute("aria-label", t("audio_mixer_vol_aria", { name: title.textContent }));

    const lbl = document.createElement("span");
    lbl.className = "audio-vol-label";
    lbl.textContent = `${slider.value}%`;

    let volTimer = null;
    slider.addEventListener("input", () => {
      const v = Number(slider.value);
      lbl.textContent = `${v}%`;
      clearTimeout(volTimer);
      volTimer = setTimeout(async () => {
        try {
          await invoke("set_audio_app_volume", { pid: sess.pid, volume: v });
        } catch (err) {
          showToast(t("toast_volume_error", { err }));
        }
      }, 40);
    });

    muteBtn.addEventListener("click", async () => {
      const nextMuted = !muted;
      try {
        await invoke("set_audio_app_mute", { pid: sess.pid, muted: nextMuted });
        muted = nextMuted;
        updateAppMuteBtn();
      } catch (err) {
        showToast(t("toast_mute_error", { err }));
      }
    });

    controls.append(muteBtn, slider, lbl);
    row.append(meta, controls);
    frag.appendChild(row);
  });

  list.replaceChildren(frag);
}

async function loadAppAudioSessions() {
  try {
    const sessions = await invoke("list_audio_app_sessions");
    state.appAudioSessions = Array.isArray(sessions) ? sessions : [];
    renderAppAudioSessions(state.appAudioSessions);
  } catch (err) {
    showToast(t("toast_audio_error", { err }));
  }
}

$("btnRefreshAppAudio").addEventListener("click", loadAppAudioSessions);

// --- 3. External Monitors (DDC/CI) ---
function createMonitorSliderControl(opts) {
  const wrap = document.createElement("div");
  wrap.className = "monitor-slider-block";

  const head = document.createElement("div");
  head.className = "slider-head";
  const lbl = document.createElement("label");
  lbl.textContent = opts.label;
  const valEl = document.createElement("strong");
  valEl.className = "num-readout";
  valEl.textContent = `${opts.value}%`;
  head.append(lbl, valEl);

  const slider = document.createElement("input");
  slider.type = "range";
  slider.min = "0";
  slider.max = "100";
  slider.step = "1";
  slider.value = String(opts.value);
  slider.setAttribute("aria-label", opts.ariaLabel);

  const presets = document.createElement("div");
  presets.className = "segmented";
  let timer = null;
  let lastSent = 0;

  const commit = (val) => {
    const clamped = Math.max(0, Math.min(100, Math.round(Number(val) || 0)));
    valEl.textContent = `${clamped}%`;
    slider.value = String(clamped);
    presets.querySelectorAll("button").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.val) === clamped);
    });
    const now = Date.now();
    const elapsed = now - lastSent;
    clearTimeout(timer);
    const send = async () => {
      lastSent = Date.now();
      try {
        await opts.onCommit(clamped);
      } catch (err) {
        showToast(t("toast_monitor_error", { err }));
      }
    };
    if (elapsed >= 120) {
      send();
    } else {
      timer = setTimeout(send, 120 - elapsed);
    }
  };

  slider.addEventListener("input", () => commit(slider.value));

  [25, 50, 75, 100].forEach((pct) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `seg-btn num-readout ${opts.value === pct ? "active" : ""}`;
    btn.dataset.val = String(pct);
    btn.textContent = `${pct}%`;
    btn.addEventListener("click", () => commit(pct));
    presets.appendChild(btn);
  });

  wrap.append(head, slider, presets);
  return wrap;
}

function renderMonitorsUI(monitors) {
  const list = $("monitorsList");
  const empty = $("monitorsEmptyState");
  if (!list) return;
  const entries = Array.isArray(monitors) ? monitors : [];
  if (empty) empty.classList.toggle("hidden", entries.length > 0);
  if (!entries.length) {
    list.replaceChildren();
    return;
  }

  const frag = document.createDocumentFragment();
  entries.forEach((mon) => {
    const card = document.createElement("div");
    card.className = "monitor-card";

    const head = document.createElement("div");
    head.className = "monitor-card-head";
    const title = document.createElement("div");
    title.className = "monitor-card-title";
    title.textContent = mon.name || mon.id;

    const badges = document.createElement("div");
    badges.className = "monitor-card-badges";
    if (mon.is_primary) {
      const pBadge = document.createElement("span");
      pBadge.className = "zone-pill";
      pBadge.textContent = t("monitors_primary_badge");
      badges.appendChild(pBadge);
    }
    const ddcBadge = document.createElement("span");
    ddcBadge.className = `support-badge ${mon.supports_ddc ? "sup-native-mouse" : "sup-openrgb-ready"}`;
    ddcBadge.textContent = mon.supports_ddc ? t("monitors_ddc_badge") : t("monitors_no_ddc_badge");
    badges.appendChild(ddcBadge);
    head.append(title, badges);
    card.appendChild(head);

    if (mon.supports_ddc) {
      const grid = document.createElement("div");
      grid.className = "monitor-controls-grid";
      grid.appendChild(
        createMonitorSliderControl({
          label: t("monitors_brightness_label"),
          ariaLabel: t("monitors_brightness_aria", { name: mon.name || mon.id }),
          value: Math.max(0, Math.min(100, Number(mon.brightness) || 0)),
          onCommit: async (val) => {
            await invoke("set_monitor_brightness", { monitorId: mon.id, brightness: val });
            mon.brightness = val;
          },
        })
      );
      if (mon.contrast !== null && mon.contrast !== undefined) {
        grid.appendChild(
          createMonitorSliderControl({
            label: t("monitors_contrast_label"),
            ariaLabel: t("monitors_contrast_aria", { name: mon.name || mon.id }),
            value: Math.max(0, Math.min(100, Number(mon.contrast) || 0)),
            onCommit: async (val) => {
              await invoke("set_monitor_contrast", { monitorId: mon.id, contrast: val });
              mon.contrast = val;
            },
          })
        );
      }
      card.appendChild(grid);
    } else {
      const note = document.createElement("p");
      note.className = "muted-text";
      note.textContent = t("monitors_no_ddc_note");
      card.appendChild(note);
    }

    frag.appendChild(card);
  });

  list.replaceChildren(frag);
}

async function loadMonitors() {
  try {
    const monitors = await invoke("list_monitors");
    state.monitors = Array.isArray(monitors) ? monitors : [];
    state.monitorsLoaded = true;
    renderMonitorsUI(state.monitors);
  } catch (err) {
    showToast(t("toast_monitor_error", { err }));
  }
}

$("btnRefreshMonitors").addEventListener("click", loadMonitors);

// --- 4. Mouse Polling Rate & Double-Click Tester (Raw Input, 0% Idle CPU) ---
const TESTER_BTN_KEYS = [
  { id: "left", labelKey: "tester_btn_left" },
  { id: "right", labelKey: "tester_btn_right" },
  { id: "middle", labelKey: "tester_btn_middle" },
  { id: "x1", labelKey: "tester_btn_x1" },
  { id: "x2", labelKey: "tester_btn_x2" },
];

function syncInputTesterStream() {
  const shouldEnable =
    state.activeTab === "hub" &&
    state.activeHubSub === "tester" &&
    isAppVisible();
  if (shouldEnable === state.inputTesterEnabled) return;
  state.inputTesterEnabled = shouldEnable;
  invoke("set_input_tester_enabled", { enabled: shouldEnable }).catch(() => {});
}

function renderInputTesterSnapshot(snap) {
  const s = snap || {
    current_hz: 0,
    peak_hz: 0,
    avg_hz: 0,
    sample_count: 0,
    double_click_threshold_ms: Number($("testerDblThreshold")?.value) || 80,
    double_click_detected: false,
    buttons: [],
  };
  state.inputTesterLast = s;

  if ($("testerCurrentHz")) $("testerCurrentHz").textContent = `${s.current_hz || 0} Hz`;
  if ($("testerPeakHz")) $("testerPeakHz").textContent = `${s.peak_hz || 0} Hz`;
  if ($("testerAvgHz")) $("testerAvgHz").textContent = `${s.avg_hz || 0} Hz`;
  if ($("testerSampleCount")) $("testerSampleCount").textContent = String(s.sample_count || 0);

  const barPct = Math.max(0, Math.min(100, ((Number(s.current_hz) || 0) / 8000) * 100));
  if ($("testerHzBarFill")) $("testerHzBarFill").style.width = `${barPct.toFixed(1)}%`;
  if ($("testerHzBar")) $("testerHzBar").setAttribute("aria-valuenow", String(s.current_hz || 0));

  if ($("testerDblWarning")) {
    $("testerDblWarning").classList.toggle("hidden", !s.double_click_detected);
  }
  if ($("lblTesterDblThreshold")) {
    $("lblTesterDblThreshold").textContent = t("tester_dbl_threshold_val", {
      ms: s.double_click_threshold_ms || 80,
    });
  }

  const grid = $("testerButtonsGrid");
  if (!grid) return;
  const statsMap = new Map();
  (Array.isArray(s.buttons) ? s.buttons : []).forEach((b) => {
    if (b && b.button) statsMap.set(b.button, b);
  });

  const frag = document.createDocumentFragment();
  TESTER_BTN_KEYS.forEach(({ id, labelKey }) => {
    const b = statsMap.get(id) || {
      clicks: 0,
      double_clicks: 0,
      last_interval_ms: null,
      min_interval_ms: null,
    };
    const card = document.createElement("div");
    card.className = `tester-btn-card ${b.double_clicks > 0 ? "has-dbl" : ""}`;

    const name = document.createElement("div");
    name.className = "tester-btn-name";
    name.textContent = t(labelKey);

    const makeStat = (lblText, valText, extraCls = "") => {
      const line = document.createElement("div");
      line.className = "tester-btn-stat";
      const l = document.createElement("span");
      l.textContent = lblText;
      const v = document.createElement("strong");
      if (extraCls) v.className = extraCls;
      v.textContent = valText;
      line.append(l, v);
      return line;
    };

    const lastStr = b.last_interval_ms != null ? `${b.last_interval_ms.toFixed(0)} ms` : "—";
    const minStr = b.min_interval_ms != null ? `${b.min_interval_ms.toFixed(0)} ms` : "—";

    card.append(
      name,
      makeStat(t("tester_clicks_lbl"), String(b.clicks || 0)),
      makeStat(t("tester_dbl_lbl"), String(b.double_clicks || 0), "tester-btn-dbl"),
      makeStat(t("tester_last_lbl"), lastStr),
      makeStat(t("tester_min_lbl"), minStr)
    );
    frag.appendChild(card);
  });
  grid.replaceChildren(frag);
}

$("btnResetInputTester").addEventListener("click", async () => {
  try {
    const snap = await invoke("reset_input_tester");
    renderInputTesterSnapshot(snap);
  } catch (err) {
    showToast(t("toast_error", { err }));
  }
});

let testerThreshTimer = null;
$("testerDblThreshold").addEventListener("input", () => {
  const ms = Number($("testerDblThreshold").value) || 80;
  $("lblTesterDblThreshold").textContent = t("tester_dbl_threshold_val", { ms });
  clearTimeout(testerThreshTimer);
  testerThreshTimer = setTimeout(async () => {
    try {
      const snap = await invoke("set_input_tester_threshold", { thresholdMs: ms });
      renderInputTesterSnapshot(snap);
    } catch (_) {}
  }, 100);
});

// --- 5. Keyboard NKRO & Chattering Tester (Pure DOM, 100% Anti-Cheat Safe) ---
const KB_TESTER_ROWS = [
  [
    ["Escape", "ESC"], ["F1", "F1"], ["F2", "F2"], ["F3", "F3"], ["F4", "F4"],
    ["F5", "F5"], ["F6", "F6"], ["F7", "F7"], ["F8", "F8"], ["F9", "F9"],
    ["F10", "F10"], ["F11", "F11"], ["F12", "F12"], ["Delete", "DEL"],
  ],
  [
    ["Backquote", "`"], ["Digit1", "1"], ["Digit2", "2"], ["Digit3", "3"], ["Digit4", "4"],
    ["Digit5", "5"], ["Digit6", "6"], ["Digit7", "7"], ["Digit8", "8"], ["Digit9", "9"],
    ["Digit0", "0"], ["Minus", "-"], ["Equal", "="], ["Backspace", "BKSP", 1.8],
  ],
  [
    ["Tab", "TAB", 1.4], ["KeyQ", "Q"], ["KeyW", "W"], ["KeyE", "E"], ["KeyR", "R"],
    ["KeyT", "T"], ["KeyY", "Y"], ["KeyU", "U"], ["KeyI", "I"], ["KeyO", "O"],
    ["KeyP", "P"], ["BracketLeft", "["], ["BracketRight", "]"], ["Backslash", "\\", 1.4],
  ],
  [
    ["CapsLock", "CAPS", 1.7], ["KeyA", "A"], ["KeyS", "S"], ["KeyD", "D"], ["KeyF", "F"],
    ["KeyG", "G"], ["KeyH", "H"], ["KeyJ", "J"], ["KeyK", "K"], ["KeyL", "L"],
    ["Semicolon", ";"], ["Quote", "'"], ["Enter", "ENTER", 2.1],
  ],
  [
    ["ShiftLeft", "LSHF", 2.2], ["KeyZ", "Z"], ["KeyX", "X"], ["KeyC", "C"], ["KeyV", "V"],
    ["KeyB", "B"], ["KeyN", "N"], ["KeyM", "M"], ["Comma", ","], ["Period", "."],
    ["Slash", "/"], ["ShiftRight", "RSHF", 2.2],
  ],
  [
    ["ControlLeft", "CTRL", 1.3], ["MetaLeft", "WIN", 1.2], ["AltLeft", "ALT", 1.2],
    ["Space", "SPACE", 5.2], ["AltRight", "ALT", 1.2], ["ControlRight", "CTRL", 1.3],
    ["ArrowLeft", "←"], ["ArrowUp", "↑"], ["ArrowDown", "↓"], ["ArrowRight", "→"],
  ],
];

const kbTestState = {
  keyEls: new Map(),
  pressed: new Set(),
  tested: new Set(),
  chatterKeys: new Set(),
  lastUpAt: new Map(),
  peakNkro: 0,
  chatterCount: 0,
};

function buildKbTesterGrid() {
  const grid = $("kbTesterGrid");
  if (!grid) return;
  kbTestState.keyEls.clear();
  const frag = document.createDocumentFragment();
  KB_TESTER_ROWS.forEach((row) => {
    const rowEl = document.createElement("div");
    rowEl.className = "kb-test-row";
    row.forEach(([code, label, flexGrow]) => {
      const k = document.createElement("div");
      k.className = "kb-test-key";
      k.dataset.code = code;
      k.textContent = label;
      if (flexGrow) k.style.flexGrow = String(flexGrow);
      kbTestState.keyEls.set(code, k);
      rowEl.appendChild(k);
    });
    frag.appendChild(rowEl);
  });
  grid.replaceChildren(frag);
  updateKbTesterCounters();
}

function updateKbTesterCounters() {
  if ($("kbTesterLive")) $("kbTesterLive").textContent = String(kbTestState.pressed.size);
  if ($("kbTesterPeak")) $("kbTesterPeak").textContent = String(kbTestState.peakNkro);
  if ($("kbTesterTested")) $("kbTesterTested").textContent = String(kbTestState.tested.size);
  const chatEl = $("kbTesterChatter");
  if (chatEl) {
    chatEl.textContent = String(kbTestState.chatterCount);
    chatEl.classList.toggle("warn", kbTestState.chatterCount > 0);
  }
}

function resetKbTester() {
  kbTestState.pressed.clear();
  kbTestState.tested.clear();
  kbTestState.chatterKeys.clear();
  kbTestState.lastUpAt.clear();
  kbTestState.peakNkro = 0;
  kbTestState.chatterCount = 0;
  kbTestState.keyEls.forEach((el) => {
    el.classList.remove("is-pressed", "is-tested", "is-chatter");
  });
  if ($("kbTesterStatusNote")) {
    $("kbTesterStatusNote").textContent = t("tester_kb_note");
  }
  updateKbTesterCounters();
}

$("btnResetKbTester").addEventListener("click", resetKbTester);

function isKbTesterActive() {
  if (state.activeTab !== "hub" || state.activeHubSub !== "tester") return false;
  if (state.recordingHotkeyAction) return false;
  const tag = document.activeElement?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return false;
  return true;
}

document.addEventListener("keydown", (e) => {
  if (!isKbTesterActive()) return;
  if (e.repeat) return;
  const code = e.code;
  if (!code) return;
  e.preventDefault();
  const now = performance.now();
  const lastUp = kbTestState.lastUpAt.get(code);
  if (lastUp !== undefined) {
    const dt = now - lastUp;
    if (dt >= 0 && dt < 35) {
      kbTestState.chatterCount++;
      kbTestState.chatterKeys.add(code);
      const el = kbTestState.keyEls.get(code);
      if (el) el.classList.add("is-chatter");
      if ($("kbTesterStatusNote")) {
        $("kbTesterStatusNote").textContent = t("tester_kb_chatter_tip", {
          key: code,
          ms: Math.round(dt),
        });
      }
    }
  }
  kbTestState.pressed.add(code);
  kbTestState.tested.add(code);
  if (kbTestState.pressed.size > kbTestState.peakNkro) {
    kbTestState.peakNkro = kbTestState.pressed.size;
  }
  const el = kbTestState.keyEls.get(code);
  if (el) {
    el.classList.add("is-pressed", "is-tested");
  }
  updateKbTesterCounters();
});

document.addEventListener("keyup", (e) => {
  if (state.activeTab !== "hub" || state.activeHubSub !== "tester") return;
  const code = e.code;
  if (!code) return;
  kbTestState.pressed.delete(code);
  kbTestState.lastUpAt.set(code, performance.now());
  const el = kbTestState.keyEls.get(code);
  if (el) el.classList.remove("is-pressed");
  updateKbTesterCounters();
});

// --- 6. Game Mode & Per-Game Auto-Profiles ---
function getPowerPlanLabel(plan) {
  switch (plan) {
    case "high_performance":
      return t("games_plan_high_perf");
    case "power_saver":
      return t("games_plan_power_saver");
    case "ultimate":
      return t("games_plan_ultimate");
    default:
      return t("games_plan_balanced");
  }
}

function renderGameModeUI() {
  const gm = state.gameMode || {};
  const plan = gm.power_plan || "balanced";
  document.querySelectorAll("#powerPlanGroup button").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.val === plan);
  });
  if ($("powerPlanCustomNote")) {
    $("powerPlanCustomNote").classList.toggle("hidden", plan !== "custom");
  }
  const stickyRisk = Boolean(gm.sticky_keys_hotkey || gm.filter_keys_hotkey);
  const badge = $("badgeStickyKeys");
  const fixBtn = $("btnFixStickyKeys");
  if (badge) {
    badge.textContent = stickyRisk ? t("games_sticky_enabled") : t("games_sticky_disabled");
    badge.classList.toggle("is-accel-on", stickyRisk);
  }
  if (fixBtn) {
    fixBtn.textContent = stickyRisk ? t("games_sticky_disable_btn") : t("games_sticky_enable_btn");
  }
}

async function loadGameModeStatus() {
  try {
    state.gameMode = await invoke("get_game_mode_status");
    renderGameModeUI();
  } catch (err) {
    showToast(t("toast_game_mode_error", { err }));
  }
}

document.querySelectorAll("#powerPlanGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const plan = btn.dataset.val;
    try {
      const active = await invoke("set_power_plan", { plan });
      state.gameMode.power_plan = active || plan;
      renderGameModeUI();
      showToast(t("toast_power_plan_set", { plan: getPowerPlanLabel(state.gameMode.power_plan) }));
    } catch (err) {
      showToast(t("toast_game_mode_error", { err }));
    }
  });
});

$("btnFixStickyKeys").addEventListener("click", async () => {
  const currentlyEnabled = Boolean(
    state.gameMode?.sticky_keys_hotkey || state.gameMode?.filter_keys_hotkey
  );
  try {
    const next = await invoke("set_sticky_filter_hotkeys_disabled", {
      disabled: currentlyEnabled,
    });
    state.gameMode = next || state.gameMode;
    renderGameModeUI();
    showToast(currentlyEnabled ? t("toast_sticky_disabled") : t("toast_sticky_enabled"));
  } catch (err) {
    showToast(t("toast_game_mode_error", { err }));
  }
});

function renderRunningAppsSelect() {
  const sel = $("gpRuleRunningApps");
  if (!sel) return;
  const frag = document.createDocumentFragment();
  const ph = document.createElement("option");
  ph.value = "";
  ph.textContent = t("games_running_app_ph");
  frag.appendChild(ph);

  (state.runningApps || []).forEach((app) => {
    const opt = document.createElement("option");
    opt.value = app.exe_name;
    opt.textContent = app.window_title
      ? `${app.window_title} (${app.exe_name})`
      : app.exe_name;
    opt.dataset.title = app.window_title || "";
    frag.appendChild(opt);
  });
  sel.replaceChildren(frag);
}

async function loadRunningApps() {
  try {
    const apps = await invoke("list_running_apps");
    state.runningApps = Array.isArray(apps) ? apps : [];
    renderRunningAppsSelect();
  } catch (_) {}
}

$("btnRefreshRunningApps").addEventListener("click", loadRunningApps);
$("gpRuleRunningApps").addEventListener("change", (e) => {
  const exe = e.target.value;
  if (!exe) return;
  $("gpRuleExe").value = exe;
  if (!$("gpRuleName").value.trim()) {
    const selOpt = e.target.selectedOptions?.[0];
    const clean = (selOpt?.dataset?.title || exe.replace(/\.exe$/i, "")).slice(0, 48);
    $("gpRuleName").value = clean;
  }
});

function populateGameRuleAudioOutputs() {
  const sel = $("gpRuleAudioOutput");
  if (!sel) return;
  const prev = sel.value;
  const frag = document.createDocumentFragment();
  const noneOpt = document.createElement("option");
  noneOpt.value = "";
  noneOpt.textContent = t("games_rule_none");
  frag.appendChild(noneOpt);

  (state.audioDevices || [])
    .filter((d) => d.kind === "output")
    .forEach((d) => {
      const opt = document.createElement("option");
      opt.value = d.id;
      opt.textContent = d.name;
      frag.appendChild(opt);
    });
  sel.replaceChildren(frag);
  if (prev && Array.from(sel.options).some((o) => o.value === prev)) {
    sel.value = prev;
  }
}

function renderActiveGameProfileBanner() {
  const banner = $("activeGameProfileBanner");
  const txt = $("activeGameProfileText");
  if (!banner || !txt) return;
  const ev = state.activeGameProfile;
  const show = Boolean(ev && ev.active);
  banner.classList.toggle("hidden", !show);
  if (show) {
    txt.textContent = t("games_active_banner_text", {
      name: ev.rule_name || ev.exe_name || "",
      exe: ev.exe_name || "",
    });
  }
}

async function loadActiveGameProfile() {
  try {
    state.activeGameProfile = await invoke("get_active_game_profile");
    renderActiveGameProfileBanner();
  } catch (_) {}
}

function renderGameProfilesList() {
  const list = $("gameProfilesList");
  const empty = $("gameProfilesEmpty");
  if (!list) return;
  const rules = Array.isArray(state.gameProfiles) ? state.gameProfiles : [];
  if (empty) empty.classList.toggle("hidden", rules.length > 0);
  if (!rules.length) {
    list.replaceChildren();
    return;
  }

  const audioMap = new Map();
  (state.audioDevices || []).forEach((d) => audioMap.set(d.id, d.name));

  const frag = document.createDocumentFragment();
  rules.forEach((rule) => {
    const card = document.createElement("div");
    card.className = `game-rule-card ${rule.enabled ? "" : "is-disabled"}`;

    const info = document.createElement("div");
    info.className = "game-rule-info";
    const titleRow = document.createElement("div");
    titleRow.className = "game-rule-title-row";
    const nameEl = document.createElement("strong");
    nameEl.textContent = rule.name;
    const exeBadge = document.createElement("code");
    exeBadge.setAttribute("translate", "no");
    exeBadge.textContent = rule.exe_name;
    titleRow.append(nameEl, exeBadge);

    const chips = document.createElement("div");
    chips.className = "game-rule-chips";
    const addChip = (text) => {
      const ch = document.createElement("span");
      ch.className = "game-rule-chip";
      ch.textContent = text;
      chips.appendChild(ch);
    };
    if (rule.keyboard_profile !== null && rule.keyboard_profile !== undefined) {
      addChip(t("games_rule_chip_kb", { num: Number(rule.keyboard_profile) + 1 }));
    }
    if (rule.monitor_brightness !== null && rule.monitor_brightness !== undefined) {
      addChip(t("games_rule_chip_bright", { pct: rule.monitor_brightness }));
    }
    if (rule.power_plan) addChip(getPowerPlanLabel(rule.power_plan));
    if (rule.gamepad_emulation) addChip(getGamepadEmulationLabel(rule.gamepad_emulation));
    if (rule.audio_output_id) addChip(audioMap.get(rule.audio_output_id) || "Audio");

    info.append(titleRow, chips);

    const actions = document.createElement("div");
    actions.className = "game-rule-actions";
    const toggleLbl = document.createElement("label");
    toggleLbl.className = "switch";
    toggleLbl.title = rule.enabled ? t("games_rule_toggle_disable") : t("games_rule_toggle_enable");
    const chk = document.createElement("input");
    chk.type = "checkbox";
    chk.checked = Boolean(rule.enabled);
    chk.setAttribute("aria-label", toggleLbl.title);
    const track = document.createElement("span");
    track.className = "switch-track";
    track.setAttribute("aria-hidden", "true");
    toggleLbl.append(chk, track);

    chk.addEventListener("change", async () => {
      try {
        const updated = { ...rule, enabled: chk.checked };
        state.gameProfiles = await invoke("save_game_profile", { rule: updated });
        renderGameProfilesList();
      } catch (err) {
        showToast(t("toast_game_mode_error", { err }));
      }
    });

    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "f-btn ghost";
    delBtn.textContent = t("games_rule_delete");
    delBtn.setAttribute("aria-label", t("games_rule_delete_aria", { name: rule.name }));
    delBtn.addEventListener("click", async () => {
      try {
        state.gameProfiles = await invoke("delete_game_profile", { id: rule.id });
        renderGameProfilesList();
        showToast(t("toast_game_rule_deleted"));
      } catch (err) {
        showToast(t("toast_game_mode_error", { err }));
      }
    });

    actions.append(toggleLbl, delBtn);
    card.append(info, actions);
    frag.appendChild(card);
  });

  list.replaceChildren(frag);
}

$("btnSaveGameProfile").addEventListener("click", async () => {
  const name = $("gpRuleName").value.trim();
  const exeName = $("gpRuleExe").value.trim();
  if (!name || !exeName) {
    showToast(t("games_rule_err_required"));
    return;
  }
  const kbVal = $("gpRuleKbProfile").value;
  const brRaw = $("gpRuleBrightness").value.trim();
  const brightVal = brRaw === "" ? null : Math.max(0, Math.min(100, Math.round(Number(brRaw) || 0)));
  const rule = {
    id: `rule-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
    name,
    exe_name: exeName,
    enabled: true,
    keyboard_profile: kbVal === "" ? null : Number(kbVal),
    monitor_brightness: brightVal,
    power_plan: $("gpRulePowerPlan").value || null,
    gamepad_emulation: $("gpRuleGamepadEmu").value || null,
    audio_output_id: $("gpRuleAudioOutput").value || null,
  };
  try {
    state.gameProfiles = await invoke("save_game_profile", { rule });
    $("gpRuleName").value = "";
    $("gpRuleExe").value = "";
    $("gpRuleBrightness").value = "";
    $("gpRuleKbProfile").value = "";
    $("gpRulePowerPlan").value = "";
    $("gpRuleGamepadEmu").value = "";
    $("gpRuleAudioOutput").value = "";
    $("gpRuleRunningApps").value = "";
    renderGameProfilesList();
    showToast(t("toast_game_rule_saved", { name }));
  } catch (err) {
    showToast(t("toast_game_mode_error", { err }));
  }
});

// --- 7. Backup & Restore (Config Export / Import) ---
$("btnExportConfig").addEventListener("click", async () => {
  try {
    const json = await invoke("export_config_json");
    const blob = new Blob([json], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "devicehub-config.json";
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast(t("toast_config_exported"));
  } catch (err) {
    showToast(t("toast_config_io_error", { err }));
  }
});

$("btnImportConfig").addEventListener("click", () => {
  const input = $("importConfigFile");
  if (input) {
    input.value = "";
    input.click();
  }
});

$("importConfigFile").addEventListener("change", async (e) => {
  const file = e.target.files?.[0];
  if (!file) return;
  try {
    const json = await file.text();
    const imported = await invoke("import_config_json", { json });
    await applyLoadedConfigToUI(imported);
    showToast(t("toast_config_imported"));
  } catch (err) {
    showToast(t("toast_config_io_error", { err }));
  }
});

async function applyLoadedConfigToUI(cfg) {
  if (!cfg) return;
  state.config = cfg;
  state.hideDisconnected = cfg.hide_disconnected ?? true;
  state.preferredHeadsetId = cfg.preferred_headset_id ?? "";
  state.kb = cfg.keyboard || state.kb;
  state.lastNonzeroBrightness =
    cfg.last_nonzero_brightness ?? (state.kb.brightness > 0 ? state.kb.brightness : 100);
  state.activeProfile = cfg.active_profile || 0;
  state.presets = cfg.presets || [];
  state.gameProfiles = Array.isArray(cfg.game_profiles) ? cfg.game_profiles : [];
  state.batteryChargeLimit = cfg.battery_charge_limit ?? null;
  if (cfg.hotkey_bindings) {
    state.hotkeyBindings = { ...state.hotkeyBindings, ...cfg.hotkey_bindings };
  }

  const theme = cfg.theme || "fusion";
  const lang = detectInitialLanguage(cfg.language);
  $("prefLanguage").value = lang;
  $("prefTheme").value = theme;
  applyTheme(theme);
  await applyLanguage(lang, false);

  $("prefHideDisconnected").checked = state.hideDisconnected;
  $("openrgbHost").value = cfg.openrgb_host || "127.0.0.1";
  $("openrgbPort").value = cfg.openrgb_port || 6742;
  $("prefMinimizeTray").checked = Boolean(cfg.minimize_to_tray);
  $("prefRestoreStartup").checked = Boolean(cfg.restore_on_startup);
  $("prefHeadsetLowNotify").checked = cfg.headset_low_battery_notify ?? true;
  $("prefHeadsetLowThreshold").value = String(cfg.headset_low_battery_threshold ?? 20);
  $("prefShowWidget").checked = cfg.show_taskbar_widget ?? true;
  $("prefTaskbarStrip").checked = cfg.taskbar_strip_enabled ?? true;
  if ($("prefTaskbarStripBg")) $("prefTaskbarStripBg").value = cfg.taskbar_strip_bg || "dark";
  $("prefTaskbarStripBtExtras").checked = cfg.taskbar_strip_show_bt_extras ?? true;
  $("prefTaskbarStripLaptop").checked = cfg.taskbar_strip_show_laptop ?? true;
  if ($("prefTaskbarStripMicMute")) {
    $("prefTaskbarStripMicMute").checked = cfg.taskbar_strip_show_mic_mute ?? true;
  }
  if ($("prefTelemetryOverlay")) {
    $("prefTelemetryOverlay").checked = Boolean(cfg.telemetry_overlay_enabled);
  }
  if ($("prefTelemetryGpuTemp")) {
    $("prefTelemetryGpuTemp").checked = Boolean(cfg.taskbar_strip_show_gpu_temp);
  }
  if ($("prefTelemetryCpuRam")) {
    $("prefTelemetryCpuRam").checked = Boolean(cfg.taskbar_strip_show_cpu_ram);
  }
  if ($("prefTelemetryBg")) {
    $("prefTelemetryBg").value = cfg.telemetry_overlay_bg || "dark";
  }
  $("settingCheckUpdatesOnStartup").checked = cfg.check_updates_on_startup !== false;

  $("pwrAwake").checked = Boolean(state.kb.power?.awake);
  $("pwrBoot").checked = Boolean(state.kb.power?.boot);
  $("pwrSleep").checked = Boolean(state.kb.power?.sleep);
  $("pwrShutdown").checked = Boolean(state.kb.power?.shutdown);

  document.querySelectorAll("#profilePills .prof-btn").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.profile) === state.activeProfile);
  });
  setActiveInGroup("kbEffectGroup", state.kb.brightness === 0 ? "off" : state.kb.effect);
  setActiveInGroup("kbSpeedGroup", state.kb.speed);

  refreshGamepadI18n();
  renderPresets();
  renderHotkeyStatus(state.hotkeyStatus);
  updateSidebarHotkeysUI();
  renderAsusChargeLimitUI();
  renderGameProfilesList();
  renderMainStageVisual();
  syncPresenceUI(state.presence);
  updateAccentUI();
}

// --- Lightweight Presence Polling & Visibility Pause ---
let windowVisible = true;
let presenceTimer = null;
let presenceInFlight = false;

function isAppVisible() {
  return windowVisible && !document.hidden;
}

async function pollPresence() {
  if (presenceInFlight || !isAppVisible()) return;
  presenceInFlight = true;
  try {
    const fresh = await invoke("get_presence");
    syncPresenceUI(fresh);
  } catch (_) {
    // Ignore transient polling failures
  } finally {
    presenceInFlight = false;
  }
}

function startPresencePolling() {
  if (presenceTimer !== null) return;
  presenceTimer = setInterval(pollPresence, PRESENCE_POLL_MS);
}

function stopPresencePolling() {
  if (presenceTimer !== null) {
    clearInterval(presenceTimer);
    presenceTimer = null;
  }
}

function handleVisibilityChange(visible) {
  if (visible) {
    pollPresence();
    startPresencePolling();
  } else {
    stopPresencePolling();
  }
  syncGamepadStream();
  syncInputTesterStream();
}

document.addEventListener("visibilitychange", () => {
  handleVisibilityChange(isAppVisible());
});

// --- Init (Parallelized startup eliminates sequential IPC waterfalls) ---
async function init() {
  buildKeyboardSvg();
  buildKbTesterGrid();
  drawColorWheel();
  bindGamepadSvgButtons();
  wireGamepadControls();
  setGamepadSkin(state.gamepad.skin);
  drawGamepadSticksFromState();
  renderGamepadGyro(state.gamepad.lastState.gyro);
  renderInputTesterSnapshot(null);

  try {
    // Pre-fetch browser-guess translations in parallel with backend startup calls
    const guessLang = getBrowserPreferredLang();
    const [overviewRes, , winMouseRes, peripheralsRes, nativeRgbRes] = await Promise.allSettled([
      invoke("get_overview"),
      loadTranslations(guessLang),
      invoke("get_windows_mouse_settings"),
      invoke("scan_connected_peripherals"),
      invoke("scan_native_rgb_devices"),
    ]);

    if (overviewRes.status !== "fulfilled") {
      throw overviewRes.reason;
    }
    const overview = overviewRes.value;

    state.platform = overview.platform || "windows";
    document.body.dataset.platform = state.platform;
    state.config = overview.config;
    state.hideDisconnected = overview.config.hide_disconnected ?? true;
    state.preferredHeadsetId =
      overview.preferred_headset_id ?? overview.config.preferred_headset_id ?? "";
    state.hotkeyStatus = overview.hotkey_status || [];
    if (overview.config.hotkey_bindings) {
      state.hotkeyBindings = { ...state.hotkeyBindings, ...overview.config.hotkey_bindings };
    }
    state.batteryChargeLimit = overview.config.battery_charge_limit ?? null;
    state.gameProfiles = Array.isArray(overview.config.game_profiles)
      ? overview.config.game_profiles
      : [];
    state.motherboard = overview.motherboard || null;
    state.systemModel = overview.system_model || null;
    state.kb = overview.config.keyboard;
    state.lastNonzeroBrightness =
      overview.config.last_nonzero_brightness ??
      (state.kb.brightness > 0 ? state.kb.brightness : 100);
    state.activeProfile = overview.config.active_profile || 0;
    state.presets = overview.config.presets || [];
    state.headsetBattery = overview.headset_battery || null;
    state.mouseBattery = overview.mouse_battery || null;
    state.presence = {
      tuf_connected: overview.tuf_connected,
      motospeed_connected: Boolean(overview.motospeed_connected),
      motospeed_model: overview.motospeed_model || "",
      mouse_connected: overview.mouse_connected,
      bloody_connected: overview.bloody_connected,
      headset_name: overview.headset_name,
      gamepad_connected: Boolean(overview.gamepad_connected),
      gamepad_count: Number(overview.gamepad_count) || 0,
    };

    const lang = detectInitialLanguage(overview.config.language);
    const theme = overview.config.theme || "fusion";
    $("prefLanguage").value = lang;
    $("prefTheme").value = theme;
    applyTheme(theme);
    await applyLanguage(lang, false);
    refreshGamepadI18n();

    $("prefHideDisconnected").checked = state.hideDisconnected;
    $("openrgbHost").value = overview.config.openrgb_host;
    $("openrgbPort").value = overview.config.openrgb_port;
    $("prefMinimizeTray").checked = overview.config.minimize_to_tray;
    $("prefRestoreStartup").checked = overview.config.restore_on_startup;
    $("prefHeadsetLowNotify").checked = overview.config.headset_low_battery_notify ?? true;
    $("prefHeadsetLowThreshold").value = String(
      overview.config.headset_low_battery_threshold ?? 20
    );
    $("prefShowWidget").checked = overview.config.show_taskbar_widget ?? true;
    $("prefTaskbarStrip").checked = overview.config.taskbar_strip_enabled ?? true;
    if ($("prefTaskbarStripBg")) {
      $("prefTaskbarStripBg").value = overview.config.taskbar_strip_bg || "dark";
    }
    $("prefTaskbarStripBtExtras").checked = overview.config.taskbar_strip_show_bt_extras ?? true;
    $("prefTaskbarStripLaptop").checked = overview.config.taskbar_strip_show_laptop ?? true;
    if ($("prefTaskbarStripMicMute")) {
      $("prefTaskbarStripMicMute").checked = overview.config.taskbar_strip_show_mic_mute ?? true;
    }
    if ($("prefTelemetryOverlay")) {
      $("prefTelemetryOverlay").checked = Boolean(overview.config.telemetry_overlay_enabled);
    }
    if ($("prefTelemetryGpuTemp")) {
      $("prefTelemetryGpuTemp").checked = Boolean(overview.config.taskbar_strip_show_gpu_temp);
    }
    if ($("prefTelemetryCpuRam")) {
      $("prefTelemetryCpuRam").checked = Boolean(overview.config.taskbar_strip_show_cpu_ram);
    }
    if ($("prefTelemetryBg")) {
      $("prefTelemetryBg").value = overview.config.telemetry_overlay_bg || "dark";
    }
    $("settingCheckUpdatesOnStartup").checked = overview.config.check_updates_on_startup !== false;
    $("prefAutostart").checked = Boolean(overview.autostart_enabled);

    const verEl = $("lblAppVersion");
    if (overview.app_version) {
      verEl.textContent = `v${overview.app_version}`;
      verEl.classList.remove("hidden");
    } else {
      verEl.textContent = "";
      verEl.classList.add("hidden");
    }

    $("pwrAwake").checked = state.kb.power.awake;
    $("pwrBoot").checked = state.kb.power.boot;
    $("pwrSleep").checked = state.kb.power.sleep;
    $("pwrShutdown").checked = state.kb.power.shutdown;

    document.querySelectorAll("#profilePills .prof-btn").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.profile) === state.activeProfile);
    });
    setActiveInGroup("kbEffectGroup", state.kb.brightness === 0 ? "off" : state.kb.effect);
    setActiveInGroup("kbSpeedGroup", state.kb.speed);

    if (winMouseRes.status === "fulfilled" && winMouseRes.value) {
      renderWindowsMouseUI(winMouseRes.value);
    } else {
      updateWinMouseLabels();
    }

    if (peripheralsRes.status === "fulfilled" && Array.isArray(peripheralsRes.value)) {
      renderConnectedPeripherals(peripheralsRes.value);
    }

    if (nativeRgbRes.status === "fulfilled" && Array.isArray(nativeRgbRes.value)) {
      renderNativeRgbDevices(nativeRgbRes.value);
    } else {
      updateNativeRgbCountBadge(0);
    }

    renderSystemModel(state.systemModel);
    syncPresenceUI(state.presence);
    applyPlatformUI();
    updateAccentUI();
    updateMotospeedLabels();
    renderPresets();
    renderHotkeyStatus(state.hotkeyStatus);
    updateSidebarHotkeysUI();
    renderAsusChargeLimitUI();
    renderGameProfilesList();
    renderActiveGameProfileBanner();
    renderMicMuteUI();
    if (state.headsetBattery) renderHeadsetBattery(state.headsetBattery);
    if (state.mouseBattery) renderMouseBattery(state.mouseBattery);

    if (overview.config.mouse) {
      renderMouseUI({
        connected: overview.mouse_connected,
        model: "Attack Shark",
        connection_mode: overview.mouse_connected ? "2.4GHz / USB" : "Disconnected",
        polling_rate_hz: overview.config.mouse.polling_rate_hz,
        battery_percent: overview.mouse_battery?.percent ?? null,
        battery_state: overview.mouse_battery?.state ?? null,
        dpi: overview.config.mouse.dpi,
        lighting: overview.config.mouse.lighting,
        from_cache: true,
      });
      if (overview.config.mouse.buttons) {
        renderMouseButtons(overview.config.mouse.buttons);
      }
    }

    // Smart Startup Auto-Tab: TUF/Motherboard -> Motospeed -> Mouse -> Bloody -> Hub
    const initialTab = chooseSmartStartupTab(overview);
    if (initialTab !== "keyboard") {
      const skipLoad =
        (initialTab === "hub" &&
          peripheralsRes.status === "fulfilled" &&
          nativeRgbRes.status === "fulfilled") ||
        (initialTab === "mouse" && !overview.mouse_connected && winMouseRes.status === "fulfilled");
      setActiveTab(initialTab, { skipLoad, hubSub: "devices" });
    }

    // Live sync events from Rust backend
    listen("brightness-changed", (event) => {
      const pct = Number(event.payload);
      if (!Number.isNaN(pct)) {
        const clamped = Math.max(0, Math.min(100, pct));
        state.kb.brightness = clamped;
        if (clamped > 0) state.lastNonzeroBrightness = clamped;
        setActiveInGroup("kbEffectGroup", clamped === 0 ? "off" : state.kb.effect);
        updateAccentUI();
      }
    });

    listen("battery-summary-changed", (event) => {
      if (event.payload?.headset) renderHeadsetBattery(event.payload.headset);
      if (event.payload?.mouse) renderMouseBattery(event.payload.mouse);
    });

    listen("widget-visibility-changed", (event) => {
      $("prefShowWidget").checked = Boolean(event.payload);
    });

    listen("taskbar-strip-changed", (event) => {
      if ($("prefTaskbarStrip")) $("prefTaskbarStrip").checked = Boolean(event.payload);
    });

    listen("window-visibility-changed", (event) => {
      windowVisible = Boolean(event.payload);
      handleVisibilityChange(isAppVisible());
    });

    listen("gamepad-state", (event) => {
      handleGamepadState(event.payload);
    });

    listen("mic-mute-changed", (event) => {
      state.micMuted = Boolean(event.payload);
      renderMicMuteUI();
    });

    listen("audio-output-changed", (event) => {
      if (event.payload?.name) {
        showToast(t("toast_audio_switched", { name: event.payload.name }));
      }
      loadAudioDevices().catch(() => {});
    });

    listen("input-tester-tick", (event) => {
      if (state.inputTesterEnabled) {
        renderInputTesterSnapshot(event.payload);
      }
    });

    listen("active-game-profile-changed", (event) => {
      state.activeGameProfile = event.payload || {
        active: false,
        rule_id: null,
        rule_name: null,
        exe_name: null,
      };
      renderActiveGameProfileBanner();
    });

    listen("preferences-updated", async () => {
      try {
        const freshOverview = await invoke("get_overview");
        if (freshOverview?.platform) {
          state.platform = freshOverview.platform;
          document.body.dataset.platform = state.platform;
        }
        if (freshOverview?.hotkey_status) state.hotkeyStatus = freshOverview.hotkey_status;
        if (freshOverview?.config) await applyLoadedConfigToUI(freshOverview.config);
        applyPlatformUI();
      } catch (_) {}
    });

    // Non-blocking background load for preferred headset selector, mic status, active game profile & gamepad status dot
    loadAudioDevices().catch(() => {});
    refreshMicMuteStatus().catch(() => {});
    loadActiveGameProfile().catch(() => {});
    loadGamepadStatus({ silent: true }).catch(() => {});

    // Silent background OTA update check once per session (~4s after launch)
    if (!startupUpdateCheckDone && state.config?.check_updates_on_startup !== false) {
      startupUpdateCheckDone = true;
      if (startupUpdateTimer !== null) clearTimeout(startupUpdateTimer);
      startupUpdateTimer = setTimeout(() => {
        startupUpdateTimer = null;
        if (state.config?.check_updates_on_startup !== false) {
          runUpdateCheck(true);
        }
      }, 4000);
    }

    // Start lightweight 6s presence polling when visible
    if (isAppVisible()) startPresencePolling();
  } catch (err) {
    showToast(t("toast_init_error", { err }));
  }
}

init();
